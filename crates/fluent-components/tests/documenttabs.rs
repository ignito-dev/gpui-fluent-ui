//! UI integration tests for [`fluent_components::DocumentTabs`].
//!
//! Asserts every number in the "Parts and tokens" table of
//! `docs/components/documenttabs.md` and verifies focus, keyboard, actions,
//! pinned ordering, unsaved mark hover swap, middle-click and Delete closing,
//! overflow scrolling, all-tabs menu, context menus (right-click and
//! Shift+F10), drag-to-reorder within the strip, `in_title_bar()` press
//! handling and accessibility attributes.

mod common;

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use common::{SMALL_WINDOW, bounds_of, mount, on, painted_boxes};
use fluent_assets::IconName;
use fluent_components::documenttabs::part;
use fluent_components::menu::part as menu_part;
use fluent_components::{
    ActivateTab, Button, CloseTab, DocumentTab, DocumentTabs, DocumentTabsAppearance,
    DocumentTabsCloseButtonOverlayMode, DocumentTabsState, FluentSize, Icon, MenuItem, MenuList,
    MoveTabLeft, MoveTabRight, NewTab, NextTab, PreviousTab, Sizable as _, TITLE_BAR_HEIGHT,
    TITLE_BAR_TALL_HEIGHT, TabMove, TitleBar, change_control_size,
};
use fluent_theme::ActiveFluentTheme as _;
use gpui_kit::test::{ClickOptions, TestEventExt as _, TestQueryExt as _, TestWindowExt as _};
use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, Context, Entity, Focusable as _, InputEvent as _,
    IntoElement as _, KeyBinding, KeyDownEvent, KeyUpEvent, Keystroke, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, OperatingSystem, ParentElement as _, Pixels, PlatformInfo, Point,
    Render, Role, ScrollDelta, ScrollEvent, ScrollHandle, SharedString, StyleRefinement,
    Styled as _, TestAppContext, VisualTestContext, Window, div, point, px, size,
};

type Log = Rc<RefCell<Vec<String>>>;

#[derive(Clone)]
struct Doc {
    id: SharedString,
    title: SharedString,
    icon: Option<IconName>,
    modified: bool,
    pinned: bool,
    compact: bool,
    closable: bool,
    tooltip: Option<SharedString>,
    status: Option<&'static str>,
}

impl Doc {
    fn new(id: &str, title: &str) -> Self {
        Self {
            id: id.to_owned().into(),
            title: title.to_owned().into(),
            icon: Some(IconName::Document),
            modified: false,
            pinned: false,
            compact: false,
            closable: true,
            tooltip: None,
            status: None,
        }
    }

    fn to_tab(&self) -> DocumentTab {
        let mut tab = DocumentTab::new(self.id.clone(), self.title.clone())
            .modified(self.modified)
            .pinned(self.pinned)
            .compact(self.compact)
            .closable(self.closable);
        if let Some(icon) = self.icon {
            tab = tab.icon(icon);
        }
        if let Some(tip) = &self.tooltip {
            tab = tab.tooltip(tip.clone());
        }
        if let Some(label) = self.status {
            tab = tab.status_icon(IconName::LockClosed, label);
        }
        tab
    }
}

struct StripHarness {
    window: AnyWindowHandle,
    docs: Rc<RefCell<Vec<Doc>>>,
    active: Rc<RefCell<SharedString>>,
    log: Log,
    #[allow(dead_code)]
    state: Entity<DocumentTabsState>,
}

fn settle(cx: &mut TestAppContext, window: AnyWindowHandle) {
    cx.update(|cx| cx.set_reduce_motion(true));
    on(cx, window, |window, _| window.activate_window());
    cx.run_until_parked();
    on(cx, window, |window, cx| window.render_frame(cx));
    on(cx, window, |window, cx| window.render_frame(cx));
}

fn press(window: &mut Window, key: &str, cx: &mut App) {
    window.press(key, cx);
    window.render_frame(cx);
    window.render_frame(cx);
}

fn is_focused(window: &Window, id: impl Into<gpui_kit::ElementId>) -> bool {
    window
        .try_find(id)
        .is_some_and(|el| el.focused() == Some(true))
}

fn mount_strip(
    cx: &mut TestAppContext,
    viewport: gpui_kit::Size<Pixels>,
    initial_docs: Vec<Doc>,
    initial_active: &str,
    configure: impl Fn(DocumentTabs) -> DocumentTabs + 'static,
) -> StripHarness {
    let docs = Rc::new(RefCell::new(initial_docs));
    let active: Rc<RefCell<SharedString>> = Rc::new(RefCell::new(initial_active.to_owned().into()));
    let log: Log = Rc::default();
    let state_slot: Rc<RefCell<Option<Entity<DocumentTabsState>>>> = Rc::default();

    let window = mount(cx, viewport, {
        let docs = docs.clone();
        let active = active.clone();
        let log = log.clone();
        let state_slot = state_slot.clone();
        move |window, cx| {
            let state = window
                .use_keyed_state("test-doc-tabs-state", cx, |_, cx| {
                    cx.new(DocumentTabsState::new)
                })
                .read(cx)
                .clone();
            *state_slot.borrow_mut() = Some(state.clone());

            let (docs_sel, active_sel, log_sel) = (docs.clone(), active.clone(), log.clone());
            let (docs_close, log_close) = (docs.clone(), log.clone());
            let (docs_reorder, log_reorder) = (docs.clone(), log.clone());
            let log_new = log.clone();

            let tabs = docs.borrow().iter().map(Doc::to_tab).collect::<Vec<_>>();
            let current = active.borrow().clone();

            let strip = configure(
                DocumentTabs::new("strip", &state)
                    .tabs(tabs)
                    .selected_value(current)
                    .on_select(move |id, _, _| {
                        let _ = &docs_sel;
                        *active_sel.borrow_mut() = id.clone();
                        log_sel.borrow_mut().push(format!("select {id}"));
                    })
                    .on_close(move |id, _, _| {
                        docs_close.borrow_mut().retain(|d| d.id != *id);
                        log_close.borrow_mut().push(format!("close {id}"));
                    })
                    .on_reorder(move |mv: &TabMove, _, _| {
                        log_reorder.borrow_mut().push(format!(
                            "move {}:{}->{}",
                            mv.id(),
                            mv.from(),
                            mv.to()
                        ));
                        let mut list = docs_reorder.borrow_mut();
                        // Apply move in visual order (pinned first, then unpinned).
                        let mut ordered: Vec<Doc> =
                            list.iter().filter(|d| d.pinned).cloned().collect();
                        ordered.extend(list.iter().filter(|d| !d.pinned).cloned());
                        if mv.from() < ordered.len() && mv.to() < ordered.len() {
                            let item = ordered.remove(mv.from());
                            ordered.insert(mv.to(), item);
                            *list = ordered;
                        }
                    })
                    .on_new_tab(move |_, _, _| {
                        log_new.borrow_mut().push("new-tab".into());
                    })
                    .all_tabs_menu(true),
            );

            vec![
                Button::new("before").label("Before").into_any_element(),
                div().w_full().child(strip).into_any_element(),
                Button::new("after").label("After").into_any_element(),
            ]
        }
    });

    settle(cx, window);
    let state = state_slot.borrow().clone().expect("state initialized");
    StripHarness {
        window,
        docs,
        active,
        log,
        state,
    }
}

fn default_docs() -> Vec<Doc> {
    vec![
        Doc::new("roadmap", "Team roadmap"),
        Doc::new("budget", "Q3 budget"),
        Doc::new("photos", "Holiday photos"),
    ]
}

// --- Geometry: every number in the tokens table ------------------------------

#[gpui_kit::test]
fn connected_geometry_matches_tokens_table(cx: &mut TestAppContext) {
    let mut docs = vec![
        Doc::new("pin", "Overview"),
        Doc::new("short", "Q3"),
        Doc::new(
            "long",
            "Quarterly household budget and travel expense summary for every region",
        ),
        Doc::new("dirty", "Invoice 1042"),
    ];
    docs[0].pinned = true;
    docs[3].modified = true;

    let h = mount_strip(cx, size(px(900.), px(320.)), docs, "short", |s| s);
    on(cx, h.window, |window, cx| {
        let theme = cx.fluent();
        let strip = bounds_of(window, "strip");
        // Connected standalone height: 8px top padding + 32px tab = 40px.
        assert_eq!(strip.size.height, px(40.));

        // Tab heights are 32px and aligned to the bottom of the strip (8px below strip top).
        for id in ["pin", "short", "long", "dirty"] {
            let tab = bounds_of(window, part::tab(id));
            assert_eq!(tab.size.height, px(32.), "{id} height");
            assert_eq!(tab.top() - strip.top(), px(8.), "{id} top offset");
        }

        // Width bounds: 100px minimum, 240px maximum.
        let short_tab = bounds_of(window, part::tab("short"));
        assert!(
            short_tab.size.width >= px(100.),
            "short tab width {:?}",
            short_tab.size.width
        );
        let long_tab = bounds_of(window, part::tab("long"));
        assert!(
            long_tab.size.width <= px(240.5),
            "long tab width {:?}",
            long_tab.size.width
        );

        // Close button, unsaved mark square and pin square are 24×24.
        let close = bounds_of(window, part::close("short"));
        assert_eq!(close.size, size(px(24.), px(24.)));
        let unsaved = bounds_of(window, part::unsaved("dirty"));
        assert_eq!(unsaved.size, size(px(24.), px(24.)));
        let pin = bounds_of(window, part::pin("pin"));
        assert_eq!(pin.size, size(px(24.), px(24.)));

        // New-tab button is 32×32 right after the last tab (`spacingHorizontalXS` 4px);
        // all-tabs button is 24×24 anchored at the trailing edge.
        let new_tab = bounds_of(window, part::NEW_TAB);
        assert_eq!(new_tab.size, size(px(32.), px(32.)));
        let last_tab = bounds_of(window, part::tab("dirty"));
        assert_eq!(
            new_tab.left() - last_tab.right(),
            theme.spacing.horizontal.xs,
            "new-tab button should sit spacingHorizontalXS after the last tab"
        );
        let all_tabs = bounds_of(window, part::ALL_TABS);
        assert_eq!(all_tabs.size, size(px(24.), px(24.)));

        // Separator between unselected tabs ("long" and "dirty") is 1×16 in neutral_stroke_2.
        let sep = bounds_of(window, (part::SEPARATOR, 3usize));
        assert_eq!(sep.size, size(px(1.), px(16.)));
        let painted = painted_boxes(window);
        assert!(
            painted
                .iter()
                .any(|b| b.bounds == sep && b.has_background(theme.colors.neutral_stroke_2)),
            "separator between two unselected tabs should paint neutral_stroke_2"
        );

        // Strip paints colorNeutralBackground3; selected tab paints colorNeutralBackground1
        // with borderRadiusXLarge (8px) top corners and 0px bottom corners.
        assert!(
            painted
                .iter()
                .any(|b| b.bounds == strip && b.has_background(theme.colors.neutral_background_3)),
            "connected strip should paint neutral_background_3"
        );
        assert!(
            painted.iter().any(|b| {
                b.bounds == short_tab
                    && b.has_background(theme.colors.neutral_background_1)
                    && b.corner_radii == [px(8.), px(8.), px(0.), px(0.)]
            }),
            "selected connected tab should paint neutral_background_1 with 8px top corners"
        );

        // Leading icon slot is 16×16.
        let icons = window.find_all(part::ICON);
        assert!(!icons.is_empty(), "leading icons should be observed");
        assert_eq!(icons[0].bounds().size, size(px(16.), px(16.)));
    });
}

#[gpui_kit::test]
fn underline_geometry_matches_tablist_small(cx: &mut TestAppContext) {
    let h = mount_strip(cx, SMALL_WINDOW, default_docs(), "budget", |s| {
        s.with_appearance(DocumentTabsAppearance::Underline)
    });
    on(cx, h.window, |window, cx| {
        let theme = cx.fluent();
        let strip = bounds_of(window, "strip");
        assert_eq!(strip.size.height, px(32.));

        let selected = bounds_of(window, part::tab("budget"));
        assert_eq!(selected.size.height, px(32.));

        // Selection indicator: 2px tall, inset 6px from left & right, compound_brand_stroke.
        let ind = bounds_of(window, part::INDICATOR);
        assert_eq!(ind.size.height, px(2.));
        assert_eq!(ind.left() - selected.left(), px(6.));
        assert_eq!(selected.right() - ind.right(), px(6.));
        assert_eq!(ind.bottom(), selected.bottom());

        let painted = painted_boxes(window);
        assert!(
            painted
                .iter()
                .any(|b| b.bounds == ind && b.has_background(theme.colors.compound_brand_stroke)),
            "underline indicator should paint compound_brand_stroke"
        );

        // No separators in Underline appearance.
        assert!(window.try_find((part::SEPARATOR, 1usize)).is_none());
    });
}

#[gpui_kit::test]
fn compact_pinned_tab_is_a_32px_square(cx: &mut TestAppContext) {
    let mut docs = default_docs();
    docs[0].pinned = true;
    let h = mount_strip(cx, SMALL_WINDOW, docs, "budget", |s| s.compact_pinned(true));
    on(cx, h.window, |window, _| {
        let pinned = bounds_of(window, part::tab("roadmap"));
        assert_eq!(pinned.size, size(px(32.), px(32.)));
        // No pin square or close button inside compact pinned tab.
        assert!(window.try_find(part::pin("roadmap")).is_none());
        assert!(window.try_find(part::close("roadmap")).is_none());
    });
}

#[gpui_kit::test]
fn single_tab_shrinks_without_scroll_buttons_in_narrow_container(cx: &mut TestAppContext) {
    let docs = vec![Doc::new("inspector", "Inspector")];
    let h = mount_strip(cx, size(px(140.), px(240.)), docs, "inspector", |s| {
        s.with_appearance(DocumentTabsAppearance::Underline)
    });
    on(cx, h.window, |window, _| {
        assert!(window.try_find(part::SCROLL_START).is_none());
        assert!(window.try_find(part::SCROLL_END).is_none());
        let strip = bounds_of(window, "strip");
        let tab = bounds_of(window, part::tab("inspector"));
        assert!(
            tab.size.width < strip.size.width,
            "lone tab ({:?}) should shrink inside narrow strip ({:?})",
            tab.size.width,
            strip.size.width
        );
    });
}

#[gpui_kit::test]
fn a_lone_tab_shrinks_with_a_tooltip_too(cx: &mut TestAppContext) {
    let title = "Quarterly household budget and travel expense summary";
    let widths = [None, Some("/home/documents/budget.xlsx".into())].map(|tooltip| {
        let mut doc = Doc::new("budget", title);
        doc.tooltip = tooltip;
        let h = mount_strip(cx, size(px(180.), px(240.)), vec![doc], "budget", |s| s);
        on(cx, h.window, |window, _| {
            let strip = bounds_of(window, "strip");
            let tab = bounds_of(window, part::tab("budget"));
            assert!(tab.right() <= strip.right(), "{tab:?} in {strip:?}");
            tab.size.width
        })
    });
    assert_eq!(widths[0], widths[1]);
}

// --- Selection, closing and middle-click -------------------------------------

#[gpui_kit::test]
fn clicking_selects_and_close_button_or_middle_click_closes(cx: &mut TestAppContext) {
    let h = mount_strip(cx, SMALL_WINDOW, default_docs(), "roadmap", |s| s);
    on(cx, h.window, |window, cx| {
        window.click(part::tab("photos"), cx);
        window.render_frame(cx);
    });
    assert_eq!(h.active.borrow().as_ref(), "photos");

    // Clicking the close button closes without firing on_select.
    h.log.borrow_mut().clear();
    on(cx, h.window, |window, cx| {
        window.click(part::close("photos"), cx);
        window.render_frame(cx);
    });
    assert_eq!(h.log.borrow().as_slice(), ["close photos"]);
    assert_eq!(h.docs.borrow().len(), 2);

    // Middle-click closes an unpinned closable tab.
    h.log.borrow_mut().clear();
    on(cx, h.window, |window, cx| {
        let center = bounds_of(window, part::tab("budget")).center();
        window.pointer_move(center, None, cx);
        window.pointer_down(center, MouseButton::Middle, cx);
        window.pointer_up(center, MouseButton::Middle, cx);
        window.render_frame(cx);
    });
    assert_eq!(h.log.borrow().as_slice(), ["close budget"]);
    assert_eq!(h.docs.borrow().len(), 1);
}

// --- Pinned tabs come first and cannot be closed -----------------------------

#[gpui_kit::test]
fn pinned_tabs_come_first_and_resist_closing(cx: &mut TestAppContext) {
    // Put the pinned tab LAST in caller order to prove visual partitioning.
    let mut docs = vec![
        Doc::new("a", "Q3 budget"),
        Doc::new("b", "Holiday photos"),
        Doc::new("p", "Team roadmap"),
    ];
    docs[2].pinned = true;

    let h = mount_strip(cx, SMALL_WINDOW, docs, "p", |s| s);
    on(cx, h.window, |window, cx| {
        let p_box = bounds_of(window, part::tab("p"));
        let a_box = bounds_of(window, part::tab("a"));
        let b_box = bounds_of(window, part::tab("b"));
        assert!(p_box.left() < a_box.left(), "pinned tab must come first");
        assert!(a_box.left() < b_box.left());

        // No close button on a pinned tab; middle-click and Delete do nothing.
        assert!(window.try_find(part::close("p")).is_none());
        let center = p_box.center();
        window.pointer_move(center, None, cx);
        window.pointer_down(center, MouseButton::Middle, cx);
        window.pointer_up(center, MouseButton::Middle, cx);
        window.click(part::tab("p"), cx);
        press(window, "delete", cx);
    });
    assert!(
        !h.log
            .borrow()
            .iter()
            .any(|entry| entry.starts_with("close")),
        "pinned tab must not close: {:?}",
        h.log.borrow()
    );
}

// --- Unsaved mark becomes the close button on hover --------------------------

#[gpui_kit::test]
fn unsaved_mark_becomes_close_button_on_hover(cx: &mut TestAppContext) {
    let mut docs = default_docs();
    docs[1].modified = true;

    let h = mount_strip(cx, SMALL_WINDOW, docs, "budget", |s| s);
    on(cx, h.window, |window, cx| {
        // At rest, modified tab shows the unsaved dot and not the close button.
        assert!(window.try_find(part::unsaved("budget")).is_some());
        assert!(window.try_find(part::close("budget")).is_none());

        // Hovering the modified tab swaps the dot for the close button.
        let center = bounds_of(window, part::tab("budget")).center();
        window.pointer_move(center, None, cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(window.try_find(part::unsaved("budget")).is_none());
        assert!(window.try_find(part::close("budget")).is_some());

        // Clicking the revealed close button closes the tab.
        window.click(part::close("budget"), cx);
        window.render_frame(cx);
    });
    assert!(h.log.borrow().iter().any(|e| e == "close budget"));
}

// --- Keyboard: roving tabindex, arrows, Home/End, Delete, reorder, actions ---

#[gpui_kit::test]
fn keyboard_roving_tabindex_arrows_home_end_and_delete(cx: &mut TestAppContext) {
    let h = mount_strip(cx, SMALL_WINDOW, default_docs(), "budget", |s| s);
    on(cx, h.window, |window, cx| {
        // Tab into "before", then into the strip (lands on the selected tab "budget").
        press(window, "tab", cx);
        assert!(is_focused(window, "before"));
        press(window, "tab", cx);
        assert!(is_focused(window, part::tab("budget")));

        // Right arrow moves focus AND selects "photos".
        press(window, "right", cx);
        assert!(is_focused(window, part::tab("photos")));
    });
    assert_eq!(*h.log.borrow(), ["select photos"]);
    assert_eq!(h.active.borrow().as_ref(), "photos");

    on(cx, h.window, |window, cx| {
        // Right wraps around to "roadmap".
        press(window, "right", cx);
        assert!(is_focused(window, part::tab("roadmap")));
    });
    assert_eq!(*h.log.borrow(), ["select photos", "select roadmap"]);
    assert_eq!(h.active.borrow().as_ref(), "roadmap");

    on(cx, h.window, |window, cx| {
        // End jumps to last ("photos"), Home jumps to first ("roadmap").
        press(window, "end", cx);
        assert!(is_focused(window, part::tab("photos")));
        press(window, "home", cx);
        assert!(is_focused(window, part::tab("roadmap")));

        // Tab leaves the strip (to new-tab button, then all-tabs, then "after")
        // rather than stepping through every tab or close button.
        press(window, "tab", cx);
        assert!(is_focused(window, part::NEW_TAB));
        press(window, "tab", cx);
        assert!(is_focused(window, part::ALL_TABS));
        press(window, "tab", cx);
        assert!(is_focused(window, "after"));
    });

    // Focus "budget" and press Delete to close it.
    h.log.borrow_mut().clear();
    on(cx, h.window, |window, cx| {
        window.click(part::tab("budget"), cx);
        window.render_frame(cx);
        press(window, "delete", cx);
    });
    assert!(h.log.borrow().iter().any(|e| e == "close budget"));
}

#[gpui_kit::test]
fn ctrl_shift_page_keys_and_actions_switch_reorder_and_close(cx: &mut TestAppContext) {
    let mut docs = vec![
        Doc::new("p1", "Overview"),
        Doc::new("a", "Q3 budget"),
        Doc::new("b", "Holiday photos"),
        Doc::new("c", "Invoice 1042"),
    ];
    docs[0].pinned = true;

    let h = mount_strip(cx, SMALL_WINDOW, docs, "a", |s| s);

    // MoveTabRight via Ctrl+Shift+PageDown moves "a" from index 1 to 2.
    on(cx, h.window, |window, cx| {
        window.click(part::tab("a"), cx);
        window.render_frame(cx);
        press(window, "ctrl-shift-pagedown", cx);
    });
    assert!(h.log.borrow().iter().any(|e| e == "move a:1->2"));

    // MoveTabLeft moves "a" back from 2 to 1, and another MoveTabLeft does NOT
    // cross into pinned slot 0.
    h.log.borrow_mut().clear();
    on(cx, h.window, |window, cx| {
        window.click(part::tab("a"), cx);
        window.render_frame(cx);
        press(window, "ctrl-shift-pageup", cx);
        press(window, "ctrl-shift-pageup", cx);
    });
    assert_eq!(
        h.log
            .borrow()
            .iter()
            .filter(|e| e.starts_with("move "))
            .cloned()
            .collect::<Vec<_>>(),
        vec!["move a:2->1"]
    );

    // Strip actions: NextTab, PreviousTab, ActivateTab, CloseTab, NewTab.
    h.log.borrow_mut().clear();
    on(cx, h.window, |window, cx| {
        window.click(part::tab("a"), cx);
        window.render_frame(cx);
        window.dispatch_action(Box::new(NextTab), cx);
        window.render_frame(cx);
        window.dispatch_action(Box::new(PreviousTab), cx);
        window.render_frame(cx);
        window.dispatch_action(Box::new(ActivateTab(3)), cx);
        window.render_frame(cx);
        window.dispatch_action(Box::new(CloseTab), cx);
        window.render_frame(cx);
        window.dispatch_action(Box::new(MoveTabLeft), cx);
        window.render_frame(cx);
        window.dispatch_action(Box::new(MoveTabRight), cx);
        window.render_frame(cx);
        window.dispatch_action(Box::new(NewTab), cx);
        window.render_frame(cx);
    });
    let log = h.log.borrow();
    assert!(log.iter().any(|e| e == "select b"), "{log:?}");
    assert!(log.iter().any(|e| e == "select c"), "{log:?}");
    assert!(log.iter().any(|e| e == "close c"), "{log:?}");
    assert!(log.iter().any(|e| e == "new-tab"), "{log:?}");
}

// --- Drag-to-reorder within the strip (and not across strips/groups) ---------

#[gpui_kit::test]
fn dragging_reorders_within_strip_and_respects_pinned_boundary(cx: &mut TestAppContext) {
    let mut docs = vec![
        Doc::new("p", "Overview"),
        Doc::new("a", "Q3 budget"),
        Doc::new("b", "Holiday photos"),
        Doc::new("c", "Invoice 1042"),
    ];
    docs[0].pinned = true;

    let h = mount_strip(cx, size(px(800.), px(300.)), docs, "a", |s| s);

    // Drag "a" (index 1) onto "c" (index 3).
    on(cx, h.window, |window, cx| {
        let from = bounds_of(window, part::tab("a")).center();
        let to = bounds_of(window, part::tab("c")).center();
        window.drag(from, to, cx);
        window.render_frame(cx);
    });
    assert!(
        h.log.borrow().iter().any(|e| e == "move a:1->3"),
        "expected move a:1->3, got {:?}",
        h.log.borrow()
    );

    // Dragging an unpinned tab onto the pinned tab is ignored.
    h.log.borrow_mut().clear();
    on(cx, h.window, |window, cx| {
        let from = bounds_of(window, part::tab("b")).center();
        let to = bounds_of(window, part::tab("p")).center();
        window.drag(from, to, cx);
        window.render_frame(cx);
    });
    assert!(
        !h.log.borrow().iter().any(|e| e.starts_with("move ")),
        "drag across pinned boundary should be ignored: {:?}",
        h.log.borrow()
    );
}

#[gpui_kit::test]
fn dragging_between_two_strips_does_not_reorder_the_other_strip(cx: &mut TestAppContext) {
    let moved = Rc::new(Cell::new(false));
    let moved_cb = moved.clone();
    let window = mount(cx, size(px(700.), px(300.)), move |window, cx| {
        let s1 = window
            .use_keyed_state("s1", cx, |_, cx| cx.new(DocumentTabsState::new))
            .read(cx)
            .clone();
        let s2 = window
            .use_keyed_state("s2", cx, |_, cx| cx.new(DocumentTabsState::new))
            .read(cx)
            .clone();
        let m1 = moved_cb.clone();
        let m2 = moved_cb.clone();
        vec![
            div()
                .w_full()
                .child(
                    DocumentTabs::new("strip-one", &s1)
                        .tab(DocumentTab::new("one-a", "Q3 budget"))
                        .tab(DocumentTab::new("one-b", "Holiday photos"))
                        .selected_value("one-a")
                        .on_reorder(move |_, _, _| m1.set(true)),
                )
                .into_any_element(),
            div()
                .w_full()
                .child(
                    DocumentTabs::new("strip-two", &s2)
                        .tab(DocumentTab::new("two-a", "Team roadmap"))
                        .tab(DocumentTab::new("two-b", "Invoice 1042"))
                        .selected_value("two-a")
                        .on_reorder(move |_, _, _| m2.set(true)),
                )
                .into_any_element(),
        ]
    });
    settle(cx, window);

    on(cx, window, |window, cx| {
        let from = bounds_of(window, part::tab("one-a")).center();
        let to = bounds_of(window, part::tab("two-b")).center();
        window.drag(from, to, cx);
        window.render_frame(cx);
    });
    assert!(!moved.get(), "dragging onto another strip must be ignored");
}

// --- Context menu (right-click and Shift+F10) --------------------------------

#[gpui_kit::test]
fn tab_context_menu_opens_on_right_click_and_shift_f10(cx: &mut TestAppContext) {
    let h = mount_strip(cx, SMALL_WINDOW, default_docs(), "budget", |s| {
        s.context_menu(|tab, _, _| {
            MenuList::new()
                .entry(MenuItem::new("ctx-close", "Close"))
                .entry(MenuItem::new(
                    "ctx-pin",
                    if tab.is_pinned() { "Unpin" } else { "Pin" },
                ))
        })
    });

    common::enable_a11y(cx, h.window);
    // Right-click opens context menu.
    on(cx, h.window, |window, cx| {
        window.click_with_options(
            part::tab("budget"),
            ClickOptions::new().with_button(MouseButton::Right),
            cx,
        );
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(window.try_find(menu_part::SURFACE).is_some());
        press(window, "escape", cx);
        assert!(window.try_find(menu_part::SURFACE).is_none());
    });

    // Shift+F10 on focused tab opens context menu under the tab and Escape
    // restores focus to the tab.
    on(cx, h.window, |window, cx| {
        window.click(part::tab("budget"), cx);
        window.render_frame(cx);
        assert!(is_focused(window, part::tab("budget")));
        let tab_bounds = bounds_of(window, part::tab("budget"));

        press(window, "shift-f10", cx);
        let surface = bounds_of(window, menu_part::SURFACE);
        assert_eq!(surface.origin, tab_bounds.bottom_left());
        common::assert_menu_active(window, "ctx-close");

        press(window, "escape", cx);
        assert!(window.try_find(menu_part::SURFACE).is_none());
        assert!(is_focused(window, part::tab("budget")));
    });
}

// --- Overflow scrolling and all-tabs menu ------------------------------------

#[gpui_kit::test]
fn overflow_shows_scroll_buttons_and_all_tabs_menu_selects_and_scrolls(cx: &mut TestAppContext) {
    let docs: Vec<Doc> = (1..=10)
        .map(|i| Doc::new(&format!("doc{i}"), &format!("Project {i}")))
        .collect();
    let h = mount_strip(cx, size(px(460.), px(360.)), docs, "doc1", |s| s);

    on(cx, h.window, |window, cx| {
        // Scroll buttons appear at 24×24 when overflowing. At scroll offset 0,
        // `SCROLL_START` is `disabled_focusable` (refuses clicks while staying
        // focusable so reaching an end never drops keyboard focus).
        let start_btn = window.find(part::SCROLL_START);
        let end_btn = window.find(part::SCROLL_END);
        assert_eq!(start_btn.bounds().size, size(px(24.), px(24.)));
        assert_eq!(end_btn.bounds().size, size(px(24.), px(24.)));
        assert_eq!(h.state.read(cx).scroll_handle().offset().x, px(0.));
        window.click(part::SCROLL_START, cx);
        window.render_frame(cx);
        assert_eq!(
            h.state.read(cx).scroll_handle().offset().x,
            px(0.),
            "disabled_focusable scroll-start must not scroll at offset 0"
        );

        // Clicking scroll-end scrolls forward and enables scroll-start.
        window.click(part::SCROLL_END, cx);
        window.render_frame(cx);
        window.render_frame(cx);
        let scrolled_x = h.state.read(cx).scroll_handle().offset().x;
        assert!(scrolled_x < px(0.), "scroll-end should scroll forward");
        window.click(part::SCROLL_START, cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(
            h.state.read(cx).scroll_handle().offset().x > scrolled_x,
            "scroll-start should scroll back once enabled"
        );

        // Open the all-tabs menu and pick doc9.
        window.click(part::ALL_TABS, cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(window.try_find(menu_part::SURFACE).is_some());
        window.click(part::all_tabs_item("doc9"), cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(window.try_find(menu_part::SURFACE).is_none());
    });
    assert_eq!(h.active.borrow().as_ref(), "doc9");
}

// --- New-tab button shortcut tooltip (from X1) -------------------------------

#[gpui_kit::test]
fn new_tab_tooltip_includes_bound_shortcut(cx: &mut TestAppContext) {
    let h = mount_strip(cx, SMALL_WINDOW, default_docs(), "roadmap", |s| s);
    cx.update(|cx| {
        cx.bind_keys([KeyBinding::new("ctrl-t", NewTab, None)]);
    });
    on(cx, h.window, |window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
        let new_tab = window.find(part::NEW_TAB);
        let label = new_tab.label().unwrap_or_default();
        assert!(
            label.contains("New tab ("),
            "expected NewTab shortcut in tooltip label, got `{label}`"
        );
        window.click(part::NEW_TAB, cx);
    });
    assert!(h.log.borrow().iter().any(|e| e == "new-tab"));
}

// --- TitleBar integration: tabs stop presses; drag area stays draggable ------

fn press_goes_on(
    window: &mut Window,
    button: MouseButton,
    pos: Point<Pixels>,
    cx: &mut App,
) -> bool {
    window.pointer_move(pos, None, cx);
    let result = window.dispatch_event(
        MouseDownEvent {
            button,
            position: pos,
            modifiers: window.modifiers(),
            click_count: 1,
            first_mouse: false,
        }
        .to_platform_input(),
        cx,
    );
    window.pointer_up(pos, button, cx);
    result.propagate
}

#[gpui_kit::test]
fn in_title_bar_tabs_and_buttons_stop_presses_while_drag_area_stays_draggable(
    cx: &mut TestAppContext,
) {
    let reordered = Rc::new(Cell::new(false));
    let reordered_cb = reordered.clone();
    let window = mount(cx, size(px(760.), px(300.)), move |window, cx| {
        let state = window
            .use_keyed_state("tb-tabs-state", cx, |_, cx| cx.new(DocumentTabsState::new))
            .read(cx)
            .clone();
        let bg = cx.fluent().colors.neutral_background_3;
        let reordered_cb = reordered_cb.clone();
        vec![
            div()
                .w_full()
                .child(
                    TitleBar::new().tall().bg(bg).child(
                        DocumentTabs::new("tb-tabs", &state)
                            .in_title_bar()
                            .tab(DocumentTab::new("a", "Q3 budget").icon(IconName::Document))
                            .tab(DocumentTab::new("b", "Holiday photos").icon(IconName::Document))
                            .selected_value("a")
                            .on_reorder(move |_, _, _| reordered_cb.set(true))
                            .on_new_tab(|_, _, _| {})
                            .all_tabs_menu(true),
                    ),
                )
                .into_any_element(),
        ]
    });
    settle(cx, window);

    on(cx, window, |window, cx| {
        // Strip fills the tall title bar (48px), tabs aligned to bottom (32px).
        let strip = bounds_of(window, "tb-tabs");
        assert_eq!(strip.size.height, TITLE_BAR_TALL_HEIGHT);
        let tab_a = bounds_of(window, part::tab("a"));
        assert_eq!(tab_a.size.height, px(32.));
        assert_eq!(tab_a.bottom(), strip.bottom());
        let tab = window.within(part::tab("a"));
        let icon = tab.find(part::ICON).bounds();
        let title = tab.find(part::TITLE).bounds();
        let close = tab.find(part::close("a")).bounds();
        assert_eq!(title.left() - icon.right(), px(10.));
        assert_eq!(close.left() - title.right(), px(10.));

        // Drag area is at least 40px wide, separating the tab controls from
        // the caption buttons (`all-tabs` sits on the 32px tab band before it).
        let drag_area = bounds_of(window, part::DRAG_AREA);
        assert!(drag_area.size.width >= px(40.));
        let all_tabs = bounds_of(window, part::ALL_TABS);
        assert!(
            all_tabs.right() <= drag_area.left(),
            "in title bar, all-tabs button should sit before the drag area"
        );

        // Left press on tabs, close button, new-tab and all-tabs does NOT propagate to TitleBar.
        for id in [
            gpui_kit::ElementId::from(part::tab("a")),
            gpui_kit::ElementId::from(part::close("a")),
            gpui_kit::ElementId::from(part::NEW_TAB),
            gpui_kit::ElementId::from(part::ALL_TABS),
        ] {
            let center = bounds_of(window, id.clone()).center();
            assert!(
                !press_goes_on(window, MouseButton::Left, center, cx),
                "left press on `{id:?}` must not propagate to TitleBar"
            );
        }

        // Right press on a tab without a context menu still stops before TitleBar's window menu.
        let tab_b = bounds_of(window, part::tab("b")).center();
        assert!(
            !press_goes_on(window, MouseButton::Right, tab_b, cx),
            "right press on tab in title bar must not reach TitleBar"
        );

        // Left press on DRAG_AREA propagates to TitleBar (window drag / double-click maximize).
        let empty = drag_area.center();
        assert!(
            press_goes_on(window, MouseButton::Left, empty, cx),
            "left press on DRAG_AREA must reach TitleBar"
        );

        // Dragging a tab inside TitleBar reorders instead of dragging the window.
        let from = bounds_of(window, part::tab("a")).center();
        let to = bounds_of(window, part::tab("b")).center();
        window.drag(from, to, cx);
        window.render_frame(cx);
    });
    assert!(reordered.get(), "dragging a tab in title bar must reorder");
}

// --- Accessibility roles, names, descriptions and zero-based positions -------

#[gpui_kit::test]
fn accessibility_roles_names_descriptions_and_positions(cx: &mut TestAppContext) {
    let mut docs = vec![
        Doc::new("p", "Team roadmap"),
        Doc::new("d", "Q3 budget"),
        Doc::new("n", "Holiday photos"),
    ];
    docs[0].pinned = true;
    docs[1].modified = true;

    let h = mount_strip(cx, SMALL_WINDOW, docs, "d", |s| s);
    let mut vcx = VisualTestContext::from_window(h.window, cx);
    vcx.simulate_accessibility_activation();
    vcx.update(|window, cx| window.render_frame(cx));

    vcx.update(|window, _| {
        let list = window.find(part::LIST);
        assert_eq!(list.role(), Some(Role::TabList));

        let tab_p = window.find(part::tab("p"));
        assert_eq!(tab_p.role(), Some(Role::Tab));
        assert_eq!(tab_p.label(), Some("Team roadmap"));
        assert_eq!(tab_p.description(), Some("Pinned"));
        assert_eq!(tab_p.selected(), Some(false));

        let tab_d = window.find(part::tab("d"));
        assert_eq!(tab_d.role(), Some(Role::Tab));
        assert_eq!(tab_d.label(), Some("Q3 budget"));
        assert_eq!(tab_d.description(), Some("Modified"));
        assert_eq!(tab_d.selected(), Some(true));

        let tab_n = window.find(part::tab("n"));
        assert_eq!(tab_n.role(), Some(Role::Tab));
        assert_eq!(tab_n.label(), Some("Holiday photos"));
        assert_eq!(tab_n.description(), None);
        assert_eq!(tab_n.selected(), Some(false));

        let close_n = window.find(part::close("n"));
        assert_eq!(close_n.role(), Some(Role::Button));
        assert_eq!(close_n.label(), Some("Close Holiday photos"));

        // Verify AccessKit JSON has zero-based positions and container set_size = 3.
        let json = window
            .debug_a11y_tree_json()
            .expect("a11y tree available after activation");
        let parsed: serde_json::Value = serde_json::from_str(&json).expect("valid a11y JSON");
        let nodes = parsed["nodes"].as_object().expect("nodes map");
        let tablist_node = nodes
            .values()
            .find(|n| n["aria"]["role"] == "TabList")
            .expect("TabList node");
        assert_eq!(tablist_node["aria"]["size_of_set"], 3);
        let mut positions: Vec<i64> = nodes
            .values()
            .filter(|n| n["aria"]["role"] == "Tab")
            .filter_map(|n| n["aria"]["position_in_set"].as_i64())
            .collect();
        positions.sort();
        assert_eq!(positions, vec![0, 1, 2]);

        // All three tabs are discoverable by Role::Tab.
        assert_eq!(window.find_all_by_role(Role::Tab).len(), 3);
    });

    vcx.update(|window, cx| {
        press(window, "tab", cx);
        press(window, "tab", cx);
        for (key, label) in [("right", "Holiday photos"), ("left", "Q3 budget")] {
            press(window, key, cx);
            let json = window.debug_a11y_tree_json().unwrap();
            let tree: serde_json::Value = serde_json::from_str(&json).unwrap();
            let focused = tree["gpui_focus"].as_str().expect("focused tab");
            let selected: Vec<_> = tree["nodes"]
                .as_object()
                .unwrap()
                .iter()
                .filter(|(_, node)| {
                    node["aria"]["role"] == "Tab" && node["aria"]["selected"] == true
                })
                .map(|(id, _)| id.as_str())
                .collect();
            assert_eq!(selected, [focused]);
            assert_eq!(tree["nodes"][focused]["aria"]["label"], label);
        }
    });
    assert_eq!(*h.log.borrow(), ["select n", "select d"]);
}

// --- Regression tests for review findings ------------------------------------

#[gpui_kit::test]
fn closing_focused_tab_moves_focus_to_successor_and_keeps_arrows_working(cx: &mut TestAppContext) {
    let h = mount_strip(cx, SMALL_WINDOW, default_docs(), "budget", |s| s);

    // Tab into the strip (lands on selected tab "budget"), press Delete:
    // focus must move to the next tab in visual order ("photos") and arrow
    // keys must keep navigating immediately without extra settle hacks.
    on(cx, h.window, |window, cx| {
        press(window, "tab", cx);
        press(window, "tab", cx);
        assert!(is_focused(window, part::tab("budget")));

        window.press("delete", cx);
        window.render_frame(cx);
        assert!(window.try_find(part::tab("budget")).is_none());
        assert!(
            is_focused(window, part::tab("photos")),
            "Delete on middle tab must move focus to the next visual tab"
        );

        // Arrow navigation continues working right away.
        window.press("left", cx);
        window.render_frame(cx);
        assert!(is_focused(window, part::tab("roadmap")));

        // Move back to last tab ("photos") and close via CloseTab action:
        // focus must fall back to previous tab ("roadmap").
        window.press("right", cx);
        window.render_frame(cx);
        assert!(is_focused(window, part::tab("photos")));
        window.dispatch_action(Box::new(CloseTab), cx);
    });
    on(cx, h.window, |window, cx| {
        window.render_frame(cx);
        assert!(window.try_find(part::tab("photos")).is_none());
        assert!(
            is_focused(window, part::tab("roadmap")),
            "CloseTab on last tab must move focus to the previous tab"
        );

        // Close the final tab via CloseTab: focus moves to the strip's
        // container_focus so NewTab still works on an empty strip.
        window.dispatch_action(Box::new(CloseTab), cx);
    });
    on(cx, h.window, |window, cx| {
        window.render_frame(cx);
        assert!(window.try_find(part::tab("roadmap")).is_none());
        assert!(
            h.state.read(cx).focus_handle(cx).is_focused(window),
            "closing the last tab must move focus to container_focus"
        );

        window.dispatch_action(Box::new(NewTab), cx);
    });
    assert!(
        h.log.borrow().iter().any(|e| e == "new-tab"),
        "NewTab must work when container_focus holds focus on an empty strip"
    );
}

#[gpui_kit::test]
fn wheel_scroll_applies_delta_once_on_overflowing_strip(cx: &mut TestAppContext) {
    let docs: Vec<Doc> = (1..=10)
        .map(|i| Doc::new(&format!("doc{i}"), &format!("Project {i}")))
        .collect();
    let h = mount_strip(cx, size(px(460.), px(360.)), docs, "doc1", |s| s);

    on(cx, h.window, |window, cx| {
        assert_eq!(h.state.read(cx).scroll_handle().offset().x, px(0.));

        // Vertical wheel delta over a horizontal-only overflowing strip must
        // scroll horizontally by one delta (not doubled).
        window.scroll(part::LIST, ScrollDelta::Pixels(point(px(0.), px(-40.))), cx);
        window.render_frame(cx);
        assert_eq!(
            h.state.read(cx).scroll_handle().offset().x,
            px(-40.),
            "vertical wheel delta must be applied exactly once"
        );

        // Horizontal wheel delta must likewise be applied once.
        window.scroll(part::LIST, ScrollDelta::Pixels(point(px(-30.), px(0.))), cx);
        window.render_frame(cx);
        assert_eq!(
            h.state.read(cx).scroll_handle().offset().x,
            px(-70.),
            "horizontal wheel delta must be applied exactly once"
        );
    });
}

fn add_first_overflowing_tab(cx: &mut TestAppContext) -> StripHarness {
    let docs: Vec<Doc> = ["a", "b", "c"]
        .into_iter()
        .map(|id| Doc::new(id, &id.to_uppercase()))
        .collect();
    let h = mount_strip(cx, size(px(460.), px(360.)), docs, "a", |s| s);

    on(cx, h.window, |window, cx| {
        assert!(
            window.try_find(part::SCROLL_END).is_none(),
            "the starting strip must fit without overflow"
        );

        h.docs.borrow_mut().push(Doc::new("d", "D"));
        *h.active.borrow_mut() = "d".into();
        for _ in 0..4 {
            window.render_frame(cx);
        }

        assert!(window.try_find(part::SCROLL_END).is_some());
        assert_tab_in_view(window, "d");
    });
    h
}

#[track_caller]
fn assert_tab_in_view(window: &Window, id: &str) {
    let list = bounds_of(window, part::LIST);
    for part in [part::tab(id), part::close(id)] {
        let bounds = bounds_of(window, part);
        assert!(
            bounds.left() >= list.left() - px(0.5) && bounds.right() <= list.right() + px(0.5),
            "the selected tab and close button must fit the viewport {list:?}, got {bounds:?}"
        );
    }
}

#[gpui_kit::test]
fn first_overflow_reveals_the_selected_tab(cx: &mut TestAppContext) {
    add_first_overflowing_tab(cx);
}

#[gpui_kit::test]
fn first_overflow_reveals_the_selected_tab_in_rtl(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::base::LayoutDirection::set_global(gpui_kit::base::LayoutDirection::Rtl, cx)
    });
    let h = add_first_overflowing_tab(cx);

    // Keep the selected tab visible as the viewport shrinks.
    *h.active.borrow_mut() = "a".into();
    settle(cx, h.window);
    cx.simulate_window_resize(h.window, size(px(390.), px(360.)));
    settle(cx, h.window);
    on(cx, h.window, |window, _| assert_tab_in_view(window, "a"));
}

#[gpui_kit::test]
fn resizing_keeps_a_visible_selection_in_view_but_respects_manual_scrolling(
    cx: &mut TestAppContext,
) {
    let docs = (1..=10)
        .map(|i| Doc::new(&format!("doc{i}"), &format!("Project {i}")))
        .collect();
    let h = mount_strip(cx, size(px(460.), px(360.)), docs, "doc1", |s| s);
    on(cx, h.window, |window, cx| {
        window.scroll(
            part::LIST,
            ScrollDelta::Pixels(point(px(-300.), px(0.))),
            cx,
        );
        window.render_frame(cx);
        assert_eq!(h.state.read(cx).scroll_handle().offset().x, px(-300.));
    });
    cx.simulate_window_resize(h.window, size(px(420.), px(360.)));
    settle(cx, h.window);
    on(cx, h.window, |_, cx| {
        assert_eq!(h.state.read(cx).scroll_handle().offset().x, px(-300.))
    });

    // A new selection restores automatic reveal, including on the next resize.
    *h.active.borrow_mut() = "doc10".into();
    settle(cx, h.window);
    cx.simulate_window_resize(h.window, size(px(390.), px(360.)));
    settle(cx, h.window);
    on(cx, h.window, |window, _| {
        assert_tab_in_view(window, "doc10")
    });
}

#[gpui_kit::test]
fn overflow_schedules_next_frame_to_reveal_scroll_buttons(cx: &mut TestAppContext) {
    let docs: Vec<Doc> = (1..=10)
        .map(|i| Doc::new(&format!("doc{i}"), &format!("Project {i}")))
        .collect();

    // Mount renders only the first frame (no `settle`, no unrelated input).
    let window = mount(cx, size(px(460.), px(360.)), move |window, cx| {
        let state = window
            .use_keyed_state("overflow-first-frame-state", cx, |_, cx| {
                cx.new(DocumentTabsState::new)
            })
            .read(cx)
            .clone();
        vec![
            div()
                .w_full()
                .child(
                    DocumentTabs::new("strip", &state)
                        .tabs(docs.iter().map(Doc::to_tab))
                        .selected_value("doc1"),
                )
                .into_any_element(),
        ]
    });

    on(cx, window, |window, cx| {
        // First-frame prepaint discovered overflow and must have scheduled a
        // next-frame callback to notify the view.
        let ran = window.simulate_next_frame(cx);
        assert!(
            ran > 0,
            "discovering overflow during prepaint must schedule a next-frame redraw"
        );
        // Draw WITHOUT calling `window.refresh()` or dispatching any input:
        // the notified view alone must re-render and reveal the scroll buttons.
        window.draw(cx).clear(cx);
        assert!(
            window.try_find(part::SCROLL_START).is_some(),
            "SCROLL_START must appear on the scheduled follow-up frame"
        );
        assert!(
            window.try_find(part::SCROLL_END).is_some(),
            "SCROLL_END must appear on the scheduled follow-up frame"
        );
    });
}

#[gpui_kit::test]
fn macos_backspace_closes_focused_tab_and_non_mac_ignores_it(cx: &mut TestAppContext) {
    let set_os = |cx: &mut TestAppContext, os: OperatingSystem| {
        let info = cx.read(|cx| cx.platform_info());
        cx.set_platform_info(PlatformInfo { os, ..info });
    };

    set_os(cx, OperatingSystem::Linux);
    let h = mount_strip(cx, SMALL_WINDOW, default_docs(), "budget", |s| s);

    // On Linux/Windows, Backspace must not close the focused tab.
    on(cx, h.window, |window, cx| {
        window.click(part::tab("budget"), cx);
        window.render_frame(cx);
        press(window, "backspace", cx);
        assert!(
            window.try_find(part::tab("budget")).is_some(),
            "Backspace must not close a tab on non-macOS"
        );
    });

    // On macOS, Backspace (the physical Delete key) closes the focused tab
    // and transfers focus to its successor; forward Delete continues to work.
    set_os(cx, OperatingSystem::Mac);
    on(cx, h.window, |window, cx| {
        press(window, "backspace", cx);
        assert!(
            window.try_find(part::tab("budget")).is_none(),
            "Backspace must close the focused tab on macOS"
        );
        assert!(is_focused(window, part::tab("photos")));

        press(window, "delete", cx);
        assert!(
            window.try_find(part::tab("photos")).is_none(),
            "Delete must still close the focused tab on macOS"
        );
    });
}

#[gpui_kit::test]
fn next_and_previous_tab_without_selection_start_at_ends_and_empty_strip_tracks_root_focus(
    cx: &mut TestAppContext,
) {
    let log: Log = Rc::default();
    let log_sel = log.clone();
    let log_new = log.clone();
    let state_slot: Rc<RefCell<Option<Entity<DocumentTabsState>>>> = Rc::default();
    let docs = Rc::new(RefCell::new(default_docs()));

    let window = mount(cx, SMALL_WINDOW, {
        let docs = docs.clone();
        let state_slot = state_slot.clone();
        move |window, cx| {
            let state = window
                .use_keyed_state("no-sel-state", cx, |_, cx| cx.new(DocumentTabsState::new))
                .read(cx)
                .clone();
            *state_slot.borrow_mut() = Some(state.clone());
            let log_sel = log_sel.clone();
            let log_new = log_new.clone();
            vec![
                div()
                    .w_full()
                    .child(
                        DocumentTabs::new("strip", &state)
                            .tabs(docs.borrow().iter().map(Doc::to_tab))
                            .on_select(move |id, _, _| {
                                log_sel.borrow_mut().push(format!("select {id}"));
                            })
                            .on_new_tab(move |_, _, _| {
                                log_new.borrow_mut().push("new-tab".into());
                            }),
                    )
                    .into_any_element(),
            ]
        }
    });
    settle(cx, window);

    // Focus the strip's new-tab button (inside root, so actions bubble to root,
    // while neither a tab nor a selection is active).
    on(cx, window, |window, cx| {
        press(window, "tab", cx); // enters strip on tab 0
        press(window, "tab", cx); // moves to NEW_TAB inside root
        assert!(is_focused(window, part::NEW_TAB));

        window.dispatch_action(Box::new(NextTab), cx);
        window.render_frame(cx);
        window.dispatch_action(Box::new(PreviousTab), cx);
        window.render_frame(cx);
    });
    assert_eq!(
        log.borrow().as_slice(),
        ["select roadmap", "select photos"],
        "NextTab with no current tab must select index 0 and PreviousTab must select len - 1"
    );

    // Empty strip: focus_handle() returns the mounted container_focus.
    log.borrow_mut().clear();
    docs.borrow_mut().clear();
    let state = state_slot.borrow().clone().expect("state initialized");
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        let handle = state.read(cx).focus_handle(cx);
        handle.focus(window, cx);
        window.render_frame(cx);
        assert!(handle.is_focused(window));
        window.dispatch_action(Box::new(NewTab), cx);
    });
    assert_eq!(log.borrow().as_slice(), ["new-tab"]);
}

#[gpui_kit::test]
fn middle_release_outside_strip_clears_middle_pressed(cx: &mut TestAppContext) {
    let h = mount_strip(cx, SMALL_WINDOW, default_docs(), "roadmap", |s| s);

    on(cx, h.window, |window, cx| {
        let tab_center = bounds_of(window, part::tab("budget")).center();
        let outside = bounds_of(window, "after").center();

        // Press middle button on "budget", move outside the strip and release.
        window.pointer_move(tab_center, None, cx);
        window.pointer_down(tab_center, MouseButton::Middle, cx);
        window.pointer_move(outside, Some(MouseButton::Middle), cx);
        window.pointer_up(outside, MouseButton::Middle, cx);
        window.render_frame(cx);

        // A later stray middle release over "budget" must not close it.
        window.pointer_move(tab_center, None, cx);
        window.pointer_up(tab_center, MouseButton::Middle, cx);
        window.render_frame(cx);
        assert!(
            window.try_find(part::tab("budget")).is_some(),
            "releasing middle button outside the strip must clear middle_pressed"
        );
    });
}

// --- Close button overlay mode -----------------------------------------------

#[gpui_kit::test]
fn close_button_overlay_mode_default_hides_unselected_close_until_hover(cx: &mut TestAppContext) {
    let h = mount_strip(cx, SMALL_WINDOW, default_docs(), "roadmap", |s| {
        assert_eq!(
            s.close_button_overlay_mode(),
            DocumentTabsCloseButtonOverlayMode::OnPointerOver
        );
        s
    });

    on(cx, h.window, |window, cx| {
        // Selected tab shows its close button; unselected unhovered tabs hide theirs.
        assert!(window.find(part::close("roadmap")).visible());
        assert!(
            !window.find(part::close("budget")).visible(),
            "default OnPointerOver must hide close button on unselected unhovered tab"
        );
        assert!(!window.find(part::close("photos")).visible());

        // Hovering an unselected tab reveals its close button.
        let center = bounds_of(window, part::tab("budget")).center();
        window.pointer_move(center, None, cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(window.find(part::close("budget")).visible());
    });
}

#[gpui_kit::test]
fn close_button_overlay_mode_always_shows_clickable_close_on_unselected_unhovered_tabs(
    cx: &mut TestAppContext,
) {
    let mut docs = vec![
        Doc::new("pin", "Overview"),
        Doc::new("active", "Team roadmap"),
        Doc::new(
            "long",
            "Quarterly household budget and travel expense summary for every region",
        ),
        Doc::new("fixed", "Read-only archive"),
        Doc::new("dirty", "Invoice 1042"),
    ];
    docs[0].pinned = true;
    docs[3].closable = false;
    docs[4].modified = true;

    let h = mount_strip(cx, size(px(1100.), px(320.)), docs, "active", |s| {
        let s = s.with_close_button_overlay_mode(DocumentTabsCloseButtonOverlayMode::Always);
        assert_eq!(
            s.close_button_overlay_mode(),
            DocumentTabsCloseButtonOverlayMode::Always
        );
        s
    });

    on(cx, h.window, |window, cx| {
        // Selected and unselected closable unmodified tabs both show their close button at rest.
        let active_close = window.find(part::close("active"));
        assert!(active_close.visible());

        let long_close = window.find(part::close("long"));
        assert!(
            long_close.visible(),
            "Always mode must show close button on unselected unhovered tab"
        );
        assert_eq!(long_close.role(), Some(Role::Button));
        assert_eq!(
            long_close.label(),
            Some("Close Quarterly household budget and travel expense summary for every region")
        );
        assert_eq!(long_close.bounds().size, size(px(24.), px(24.)));

        // Long title still respects the 240px max tab width with close button inside bounds.
        let long_tab = bounds_of(window, part::tab("long"));
        assert!(
            long_tab.size.width <= px(240.5),
            "long tab width {:?}",
            long_tab.size.width
        );
        assert!(long_close.bounds().right() <= long_tab.right());

        // Pinned and non-closable tabs still have no close button; modified tab keeps its unsaved dot at rest.
        assert!(window.try_find(part::close("pin")).is_none());
        assert!(window.try_find(part::close("fixed")).is_none());
        assert!(window.try_find(part::unsaved("dirty")).is_some());
        assert!(window.try_find(part::close("dirty")).is_none());

        // Keyboard focus still skips close buttons (single roving stop for tabs).
        press(window, "tab", cx);
        assert!(is_focused(window, "before"));
        press(window, "tab", cx);
        assert!(is_focused(window, part::tab("active")));
        press(window, "tab", cx);
        assert!(is_focused(window, part::NEW_TAB));

        // Clicking the visible close button on the unselected tab closes it without selecting it.
        window.click(part::close("long"), cx);
        window.render_frame(cx);
    });

    assert_eq!(h.log.borrow().as_slice(), ["close long"]);
    assert_eq!(h.active.borrow().as_ref(), "active");
    assert!(h.docs.borrow().iter().all(|d| d.id.as_ref() != "long"));
}

#[gpui_kit::test]
fn close_button_overlay_mode_always_works_with_overflowing_strip(cx: &mut TestAppContext) {
    let docs: Vec<Doc> = (1..=8)
        .map(|i| Doc::new(&format!("doc{i}"), &format!("Project {i}")))
        .collect();
    let h = mount_strip(cx, size(px(460.), px(320.)), docs, "doc1", |s| {
        s.with_close_button_overlay_mode(DocumentTabsCloseButtonOverlayMode::Always)
    });

    on(cx, h.window, |window, cx| {
        assert!(window.try_find(part::SCROLL_START).is_some());
        assert!(window.try_find(part::SCROLL_END).is_some());
        assert!(window.find(part::close("doc2")).visible());
        window.click(part::close("doc2"), cx);
        window.render_frame(cx);
    });
    assert_eq!(h.log.borrow().as_slice(), ["close doc2"]);
}

// --- Double-click on tabs ----------------------------------------------------

#[gpui_kit::test]
fn double_click_fires_once_with_tab_id_and_selects_on_first_click(cx: &mut TestAppContext) {
    let dbl_log: Log = Rc::default();
    let dbl_cb = dbl_log.clone();
    let h = mount_strip(cx, SMALL_WINDOW, default_docs(), "roadmap", move |s| {
        let dbl_cb = dbl_cb.clone();
        s.on_double_click(move |id, _, _| {
            dbl_cb.borrow_mut().push(id.to_string());
        })
    });

    on(cx, h.window, |window, cx| {
        window.double_click(part::tab("budget"), cx);
        window.render_frame(cx);
    });

    assert_eq!(h.active.borrow().as_ref(), "budget");
    assert!(
        h.log.borrow().first().map(String::as_str) == Some("select budget"),
        "first click must select the tab: {:?}",
        h.log.borrow()
    );
    assert_eq!(
        dbl_log.borrow().as_slice(),
        ["budget"],
        "double-click must fire once with the tab's id"
    );
    assert_eq!(
        h.log
            .borrow()
            .iter()
            .filter(|e| e.as_str() == "select budget")
            .count(),
        1,
        "a double-click selects once, on its first click: {:?}",
        h.log.borrow()
    );

    // Drag-to-reorder remains unaffected when on_double_click is set.
    dbl_log.borrow_mut().clear();
    h.log.borrow_mut().clear();
    on(cx, h.window, |window, cx| {
        let from = bounds_of(window, part::tab("roadmap")).center();
        let to = bounds_of(window, part::tab("photos")).center();
        window.drag(from, to, cx);
        window.render_frame(cx);
    });
    assert!(
        h.log.borrow().iter().any(|e| e == "move roadmap:0->2"),
        "drag-to-reorder must still work: {:?}",
        h.log.borrow()
    );
    assert!(dbl_log.borrow().is_empty());
}

#[gpui_kit::test]
fn every_second_click_of_a_run_fires_double_click(cx: &mut TestAppContext) {
    let dbl_log: Log = Rc::default();
    let dbl_cb = dbl_log.clone();
    let h = mount_strip(cx, SMALL_WINDOW, default_docs(), "roadmap", move |s| {
        let dbl_cb = dbl_cb.clone();
        s.on_double_click(move |id, _, _| {
            dbl_cb.borrow_mut().push(id.to_string());
        })
    });

    // Four quick clicks on one tab arrive counted 1, 2, 3, 4 where the
    // platform keeps counting: two double-clicks.
    on(cx, h.window, |window, cx| {
        let position = bounds_of(window, part::tab("budget")).center();
        let modifiers = window.modifiers();
        window.pointer_move(position, None, cx);
        for click_count in 1..=4 {
            window.dispatch_event(
                MouseDownEvent {
                    button: MouseButton::Left,
                    position,
                    modifiers,
                    click_count,
                    first_mouse: false,
                }
                .to_platform_input(),
                cx,
            );
            window.dispatch_event(
                MouseUpEvent {
                    button: MouseButton::Left,
                    position,
                    modifiers,
                    click_count,
                }
                .to_platform_input(),
                cx,
            );
            window.render_frame(cx);
        }
    });

    assert_eq!(
        dbl_log.borrow().as_slice(),
        ["budget", "budget"],
        "the second and the fourth click each end a double-click"
    );
    assert_eq!(
        h.log
            .borrow()
            .iter()
            .filter(|e| e.as_str() == "select budget")
            .count(),
        2,
        "the first and the third click each select: {:?}",
        h.log.borrow()
    );
}

#[gpui_kit::test]
fn two_single_clicks_on_different_tabs_do_not_fire_double_click(cx: &mut TestAppContext) {
    let dbl_log: Log = Rc::default();
    let dbl_cb = dbl_log.clone();
    let h = mount_strip(cx, SMALL_WINDOW, default_docs(), "roadmap", move |s| {
        let dbl_cb = dbl_cb.clone();
        s.on_double_click(move |id, _, _| {
            dbl_cb.borrow_mut().push(id.to_string());
        })
    });

    on(cx, h.window, |window, cx| {
        // Two ordinary single clicks on different tabs.
        window.click(part::tab("roadmap"), cx);
        window.click(part::tab("budget"), cx);

        // Even if the platform delivers click_count == 2 on a second tab right
        // after click_count == 1 on the first tab, different tabs must not fire
        // on_double_click.
        let pos_a = bounds_of(window, part::tab("roadmap")).center();
        let pos_b = bounds_of(window, part::tab("photos")).center();
        let mods = window.modifiers();
        window.pointer_move(pos_a, None, cx);
        window.dispatch_event(
            MouseDownEvent {
                button: MouseButton::Left,
                position: pos_a,
                modifiers: mods,
                click_count: 1,
                first_mouse: false,
            }
            .to_platform_input(),
            cx,
        );
        window.dispatch_event(
            MouseUpEvent {
                button: MouseButton::Left,
                position: pos_a,
                modifiers: mods,
                click_count: 1,
            }
            .to_platform_input(),
            cx,
        );
        window.render_frame(cx);
        window.pointer_move(pos_b, None, cx);
        window.dispatch_event(
            MouseDownEvent {
                button: MouseButton::Left,
                position: pos_b,
                modifiers: mods,
                click_count: 2,
                first_mouse: false,
            }
            .to_platform_input(),
            cx,
        );
        window.dispatch_event(
            MouseUpEvent {
                button: MouseButton::Left,
                position: pos_b,
                modifiers: mods,
                click_count: 2,
            }
            .to_platform_input(),
            cx,
        );
        window.render_frame(cx);
    });

    assert!(
        dbl_log.borrow().is_empty(),
        "clicks on different tabs must not fire on_double_click: {:?}",
        dbl_log.borrow()
    );
}

#[gpui_kit::test]
fn double_click_on_close_button_or_empty_strip_does_not_fire_double_click(cx: &mut TestAppContext) {
    // Case 1: close button when tab stays open (on_close does not remove it).
    let dbl_log: Log = Rc::default();
    let dbl_cb = dbl_log.clone();
    let window = mount(cx, SMALL_WINDOW, move |window, cx| {
        let state = window
            .use_keyed_state("dbl-close-keep-state", cx, |_, cx| {
                cx.new(DocumentTabsState::new)
            })
            .read(cx)
            .clone();
        let dbl_cb = dbl_cb.clone();
        vec![
            div()
                .w_full()
                .child(
                    DocumentTabs::new("strip", &state)
                        .tab(DocumentTab::new("a", "Q3 budget"))
                        .tab(DocumentTab::new("b", "Holiday photos"))
                        .selected_value("a")
                        .on_double_click(move |id, _, _| {
                            dbl_cb.borrow_mut().push(id.to_string());
                        }),
                )
                .into_any_element(),
        ]
    });
    settle(cx, window);

    on(cx, window, |window, cx| {
        window.double_click(part::close("a"), cx);
        window.render_frame(cx);

        // Also double-click the empty trailing strip area.
        let strip = bounds_of(window, "strip");
        let empty_pos = point(strip.right() - px(10.), strip.center().y);
        let mods = window.modifiers();
        window.pointer_move(empty_pos, None, cx);
        for click_count in 1..=2 {
            window.dispatch_event(
                MouseDownEvent {
                    button: MouseButton::Left,
                    position: empty_pos,
                    modifiers: mods,
                    click_count,
                    first_mouse: false,
                }
                .to_platform_input(),
                cx,
            );
            window.dispatch_event(
                MouseUpEvent {
                    button: MouseButton::Left,
                    position: empty_pos,
                    modifiers: mods,
                    click_count,
                }
                .to_platform_input(),
                cx,
            );
            window.render_frame(cx);
        }
    });
    assert!(
        dbl_log.borrow().is_empty(),
        "double-clicking close button or empty strip must not fire on_double_click: {:?}",
        dbl_log.borrow()
    );

    // Case 2: close button that removes the tab so the next tab slides under the cursor before click 2.
    let dbl_log2: Log = Rc::default();
    let dbl_cb2 = dbl_log2.clone();
    let h = mount_strip(cx, SMALL_WINDOW, default_docs(), "roadmap", move |s| {
        let dbl_cb2 = dbl_cb2.clone();
        s.on_double_click(move |id, _, _| {
            dbl_cb2.borrow_mut().push(id.to_string());
        })
    });
    on(cx, h.window, |window, cx| {
        let close_pos = bounds_of(window, part::close("roadmap")).center();
        let mods = window.modifiers();
        window.pointer_move(close_pos, None, cx);
        for click_count in 1..=2 {
            window.dispatch_event(
                MouseDownEvent {
                    button: MouseButton::Left,
                    position: close_pos,
                    modifiers: mods,
                    click_count,
                    first_mouse: false,
                }
                .to_platform_input(),
                cx,
            );
            window.dispatch_event(
                MouseUpEvent {
                    button: MouseButton::Left,
                    position: close_pos,
                    modifiers: mods,
                    click_count,
                }
                .to_platform_input(),
                cx,
            );
            window.render_frame(cx);
        }
    });
    assert!(h.log.borrow().iter().any(|e| e == "close roadmap"));
    assert!(
        dbl_log2.borrow().is_empty(),
        "double-clicking a close button that removes the tab must not fire on_double_click: {:?}",
        dbl_log2.borrow()
    );
}

#[gpui_kit::test]
fn rtl_mirrors_document_tabs_strip_internals_and_overflow_scroll(cx: &mut TestAppContext) {
    // 1. Standard strip: tabs flow right-to-left, new-tab sits to the left of last tab,
    // all-tabs sits at far left; inside each tab, icon is on the right and close on the left.
    let h = mount_strip(cx, SMALL_WINDOW, default_docs(), "roadmap", |s| {
        s.all_tabs_menu(true)
            .with_close_button_overlay_mode(DocumentTabsCloseButtonOverlayMode::Always)
            .on_new_tab(|_, _, _| {})
    });
    cx.update(|cx| {
        gpui_kit::base::LayoutDirection::set_global(gpui_kit::base::LayoutDirection::Rtl, cx)
    });
    settle(cx, h.window);

    on(cx, h.window, |window, _| {
        let t_road = bounds_of(window, part::tab("roadmap"));
        let t_budget = bounds_of(window, part::tab("budget"));
        let t_photos = bounds_of(window, part::tab("photos"));
        let new_tab = bounds_of(window, part::NEW_TAB);
        let all_tabs = bounds_of(window, part::ALL_TABS);

        assert!(
            t_road.left() > t_budget.left() && t_budget.left() > t_photos.left(),
            "RTL tab order: roadmap={t_road:?}, budget={t_budget:?}, photos={t_photos:?}"
        );
        assert!(
            t_photos.left() >= new_tab.right() && new_tab.left() >= all_tabs.right(),
            "RTL strip controls: photos={t_photos:?}, new_tab={new_tab:?}, all_tabs={all_tabs:?}"
        );

        // Inside a tab: icon on the right, title in the middle, close on the left.
        let icon = window
            .within(part::tab("roadmap"))
            .find(part::ICON)
            .bounds();
        let title = window
            .within(part::tab("roadmap"))
            .find(part::TITLE)
            .bounds();
        let close = bounds_of(window, part::close("roadmap"));
        assert!(
            icon.left() >= title.right() && title.left() >= close.right(),
            "tab internals in RTL: icon={icon:?}, title={title:?}, close={close:?}"
        );
    });

    use fluent_components::{BuiltinText, TextOverrides};
    cx.update(|cx| {
        TextOverrides::new(|key| match key {
            BuiltinText::ScrollTabsRight => Some("Droite".into()),
            BuiltinText::ScrollTabsLeft => Some("Gauche".into()),
            _ => None,
        })
        .install(cx)
    });

    // 2. Overflowing strip: starts scrolled to the right edge (tab 0 visible on right,
    // scroll_start disabled on right, scroll_end enabled on left), and clicking scroll_end
    // brings trailing tabs into view from the left.
    let many: Vec<Doc> = (0..10)
        .map(|i| Doc::new(&format!("t{i}"), &format!("Document {i}")))
        .collect();
    let ho = mount_strip(cx, gpui_kit::size(px(420.), px(240.)), many, "t0", |s| s);
    cx.update(|cx| {
        gpui_kit::base::LayoutDirection::set_global(gpui_kit::base::LayoutDirection::Rtl, cx)
    });
    settle(cx, ho.window);
    settle(cx, ho.window);

    on(cx, ho.window, |window, cx| {
        let list = bounds_of(window, part::LIST);
        let scroll_start = bounds_of(window, part::SCROLL_START);
        let scroll_end = bounds_of(window, part::SCROLL_END);
        assert!(
            scroll_start.left() >= list.right() && list.left() >= scroll_end.right(),
            "RTL scroll buttons: start={scroll_start:?}, list={list:?}, end={scroll_end:?}"
        );
        assert_eq!(window.find(part::SCROLL_START).label(), Some("Droite"));
        assert_eq!(window.find(part::SCROLL_END).label(), Some("Gauche"));
        // At initial RTL start: tab 0 is flush at the right edge of the viewport.
        let t0 = bounds_of(window, part::tab("t0"));
        assert!(
            (t0.right() - list.right()).abs() <= px(2.),
            "tab 0 ({t0:?}) should start at right edge of list ({list:?}) in RTL"
        );
        // Clicking scroll_end scrolls leftward to reveal later tabs (moving t0 rightward off-screen).
        let t0_x_before = t0.left();
        window.click(part::SCROLL_END, cx);
        window.render_frame(cx);
        let t0_x_after = bounds_of(window, part::tab("t0")).left();
        assert!(
            t0_x_after > t0_x_before,
            "clicking scroll_end in RTL should shift tabs rightward to reveal left overflow: before={t0_x_before:?}, after={t0_x_after:?}"
        );
    });
}

#[gpui_kit::test]
fn rtl_preserves_logical_accessibility_tab_order_overflow_scroll_into_view_and_drag(
    cx: &mut TestAppContext,
) {
    // 1. Accessibility children order & Tab-stop order stay logical (Alpha, Beta, Gamma)
    // while visual layout runs right-to-left (Alpha rightmost, Gamma leftmost).
    let docs = vec![
        Doc::new("alpha", "Alpha"),
        Doc::new("beta", "Beta"),
        Doc::new("gamma", "Gamma"),
    ];
    let h = mount_strip(cx, SMALL_WINDOW, docs, "alpha", |s| {
        s.on_new_tab(|_, _, _| {}).all_tabs_menu(true)
    });
    cx.update(|cx| {
        gpui_kit::base::LayoutDirection::set_global(gpui_kit::base::LayoutDirection::Rtl, cx)
    });
    settle(cx, h.window);

    let mut vcx = VisualTestContext::from_window(h.window, cx);
    vcx.simulate_accessibility_activation();
    vcx.update(|window, cx| window.render_frame(cx));

    vcx.update(|window, cx| {
        // Visual order: Alpha > Beta > Gamma.
        let alpha = bounds_of(window, part::tab("alpha"));
        let beta = bounds_of(window, part::tab("beta"));
        let gamma = bounds_of(window, part::tab("gamma"));
        assert!(
            alpha.left() > beta.left() && beta.left() > gamma.left(),
            "RTL visual order must be right-to-left: alpha={alpha:?}, beta={beta:?}, gamma={gamma:?}"
        );

        // AccessKit TabList children must be in logical order: Alpha(0), Beta(1), Gamma(2).
        let json = window
            .debug_a11y_tree_json()
            .expect("a11y tree available after activation");
        let parsed: serde_json::Value = serde_json::from_str(&json).expect("valid a11y JSON");
        let nodes = parsed["nodes"].as_object().expect("nodes map");
        let tablist = nodes
            .values()
            .find(|n| n["aria"]["role"] == "TabList")
            .expect("TabList node");
        let child_ids = tablist["children"]
            .as_array()
            .expect("TabList children array");
        let tab_order: Vec<(String, i64)> = child_ids
            .iter()
            .filter_map(|id| nodes.get(id.as_str()?))
            .filter(|n| n["aria"]["role"] == "Tab")
            .map(|n| {
                (
                    n["aria"]["label"].as_str().unwrap_or_default().to_string(),
                    n["aria"]["position_in_set"].as_i64().unwrap_or(-1),
                )
            })
            .collect();
        assert_eq!(
            tab_order,
            vec![
                ("Alpha".to_string(), 0),
                ("Beta".to_string(), 1),
                ("Gamma".to_string(), 2),
            ],
            "TabList a11y children in RTL must stay in logical order"
        );

        // Tab-stop order in RTL stays logical: first Tab lands on the sentinel
        // `before` button, second Tab lands on Alpha, visual Left arrow steps
        // Alpha -> Beta -> Gamma, and Tab leaves to NewTab -> AllTabs
        // (and Shift-Tab returns in reverse).
        assert_eq!(window.find_all_by_role(Role::Tab).len(), 3);
        press(window, "tab", cx);
        assert!(is_focused(window, "before"));
        press(window, "tab", cx);
        assert!(is_focused(window, part::tab("alpha")));
        press(window, "left", cx);
        assert!(is_focused(window, part::tab("beta")));
        press(window, "left", cx);
        assert!(is_focused(window, part::tab("gamma")));
        press(window, "tab", cx);
        assert!(is_focused(window, part::NEW_TAB));
        press(window, "tab", cx);
        assert!(is_focused(window, part::ALL_TABS));
        press(window, "shift-tab", cx);
        assert!(is_focused(window, part::NEW_TAB));
        press(window, "shift-tab", cx);
        assert!(is_focused(window, part::tab("gamma")));
    });

    // 2. Drag-to-reorder in RTL preserves logical indices (alpha:0 -> gamma:2) and
    // paints the insertion indicator on the trailing (left) edge when dragging 0 -> 2.
    h.log.borrow_mut().clear();
    on(cx, h.window, |window, cx| {
        let from = bounds_of(window, part::tab("alpha")).center();
        let to = bounds_of(window, part::tab("gamma")).center();
        // Start drag and hover over gamma to verify drop indicator on gamma's left edge.
        window.pointer_down(from, MouseButton::Left, cx);
        window.pointer_move(to, Some(MouseButton::Left), cx);
        window.render_frame(cx);
        let gamma_box = bounds_of(window, part::tab("gamma"));
        let brand = cx.fluent().colors.compound_brand_stroke;
        let has_left_edge_indicator = common::painted_boxes(window).into_iter().any(|b| {
            b.border_color == brand
                && (b.bounds.left() - gamma_box.left()).abs() <= px(2.)
                && (b.bounds.right() - gamma_box.right()).abs() <= px(2.)
        });
        assert!(
            has_left_edge_indicator,
            "dragging alpha(0) over gamma(2) in RTL should paint the insertion indicator on gamma"
        );
        window.pointer_up(to, MouseButton::Left, cx);
        window.render_frame(cx);
    });
    assert!(
        h.log.borrow().iter().any(|e| e == "move alpha:0->2"),
        "expected move alpha:0->2 in RTL, got {:?}",
        h.log.borrow()
    );

    // 3. Overflowing RTL strip: tab 0 pinned at right edge, clicking scroll_end reaches
    // the last tab (t9), and selecting an off-screen tab via All tabs scrolls it into view.
    let many: Vec<Doc> = (0..10)
        .map(|i| Doc::new(&format!("t{i}"), &format!("Document {i}")))
        .collect();
    let ho = mount_strip(cx, gpui_kit::size(px(420.), px(480.)), many, "t0", |s| {
        s.all_tabs_menu(true)
    });
    cx.update(|cx| {
        gpui_kit::base::LayoutDirection::set_global(gpui_kit::base::LayoutDirection::Rtl, cx)
    });
    settle(cx, ho.window);
    settle(cx, ho.window);

    on(cx, ho.window, |window, cx| {
        let list = bounds_of(window, part::LIST);
        let t0 = bounds_of(window, part::tab("t0"));
        assert!(
            (t0.right() - list.right()).abs() <= px(2.),
            "tab 0 ({t0:?}) should be pinned at right edge of {list:?} in RTL"
        );
        let t9_initial = bounds_of(window, part::tab("t9"));
        assert!(
            t9_initial.left() < list.left(),
            "last tab t9 ({t9_initial:?}) should initially overflow past left edge of {list:?}"
        );

        // Step scroll_end until t9 is fully inside the viewport.
        for _ in 0..10 {
            window.click(part::SCROLL_END, cx);
            window.render_frame(cx);
        }
        let t9_after = bounds_of(window, part::tab("t9"));
        assert!(
            t9_after.left() >= list.left() - px(2.) && t9_after.right() <= list.right() + px(2.),
            "clicking scroll_end in RTL must reach last tab t9 ({t9_after:?}) inside {list:?}"
        );
    });

    // Scroll back to t0, then select off-screen t9 from All tabs menu and verify scroll-into-view.
    on(cx, ho.window, |window, cx| {
        window.click(part::ALL_TABS, cx);
        window.render_frame(cx);
        window.render_frame(cx);
        window.click(part::all_tabs_item("t0"), cx);
        window.render_frame(cx);
        window.render_frame(cx);
    });
    on(cx, ho.window, |window, cx| {
        let list = bounds_of(window, part::LIST);
        let t0 = bounds_of(window, part::tab("t0"));
        assert!(
            t0.left() >= list.left() - px(2.) && t0.right() <= list.right() + px(2.),
            "selecting off-screen t0 ({t0:?}) in RTL should scroll it back into {list:?}"
        );
        window.click(part::ALL_TABS, cx);
        window.render_frame(cx);
        window.render_frame(cx);
        window.click(part::all_tabs_item("t9"), cx);
        window.render_frame(cx);
        window.render_frame(cx);
    });
    on(cx, ho.window, |window, _| {
        let list = bounds_of(window, part::LIST);
        let t9 = bounds_of(window, part::tab("t9"));
        assert!(
            t9.left() >= list.left() - px(2.) && t9.right() <= list.right() + px(2.),
            "selecting off-screen t9 ({t9:?}) in RTL should scroll it into {list:?}"
        );
    });

    cx.update(|cx| {
        gpui_kit::base::LayoutDirection::set_global(gpui_kit::base::LayoutDirection::Ltr, cx)
    });
}

#[gpui_kit::test]
fn small_document_tabs_metrics_menus_and_keyboard(cx: &mut TestAppContext) {
    let state = cx.update(|cx| cx.new(DocumentTabsState::new));
    assert_eq!(DocumentTabs::size(&DocumentTabs::new("dt", &state)), None);
    assert_eq!(
        DocumentTabs::size(&DocumentTabs::new("dt", &state).small()),
        Some(FluentSize::Small)
    );

    // Connected Small strip: 28px strip (4px pt + 24px tab), 24px tab, 16px caption_1 title,
    // 16px icon, 20x20 close button, 24x24 compact pinned, 24x24 new-tab & all-tabs, 1x12 separator,
    // Small all-tabs menu and Small per-tab context menu.
    let docs = vec![
        Doc {
            pinned: true,
            compact: true,
            ..Doc::new("pin", "Pinned")
        },
        Doc::new("roadmap", "Team roadmap"),
        Doc::new("budget", "Q3 budget"),
        Doc::new("photos", "Holiday photos"),
    ];
    let h = mount_strip(cx, SMALL_WINDOW, docs, "roadmap", |s| {
        s.small()
            .all_tabs_menu(true)
            .on_new_tab(|_, _, _| {})
            .context_menu(|_, _, _| MenuList::new().entry(MenuItem::new("ctx-close", "Close")))
    });
    on(cx, h.window, |window, cx| {
        let strip = bounds_of(window, "strip");
        let pin = bounds_of(window, part::tab("pin"));
        let roadmap = bounds_of(window, part::tab("roadmap"));
        let close = bounds_of(window, part::close("roadmap"));
        let new_tab = bounds_of(window, part::NEW_TAB);
        let all_tabs = bounds_of(window, part::ALL_TABS);
        let title = window
            .within(part::tab("roadmap"))
            .find(part::TITLE)
            .bounds();
        let icon = window
            .within(part::tab("roadmap"))
            .find(part::ICON)
            .bounds();
        let sep = bounds_of(window, (part::SEPARATOR, 3usize));

        assert_eq!(strip.size.height, px(28.));
        assert_eq!(roadmap.top() - strip.top(), px(4.));
        assert_eq!(roadmap.size.height, px(24.));
        assert_eq!(pin.size, size(px(24.), px(24.)));
        assert_eq!(title.size.height, px(16.));
        assert_eq!(icon.size, size(px(16.), px(16.)));
        assert_eq!(close.size, size(px(20.), px(20.)));
        assert_eq!(new_tab.size, size(px(24.), px(24.)));
        assert_eq!(all_tabs.size, size(px(24.), px(24.)));
        assert_eq!(sep.size, size(px(1.), px(12.)));

        // Focus ring on the selected small tab sits inside the tab bounds (not clipped by strip).
        press(window, "tab", cx);
        press(window, "tab", cx);
        assert!(is_focused(window, part::tab("roadmap")));
        assert!(roadmap.top() >= strip.top() && roadmap.bottom() <= strip.bottom());
        press(window, "right", cx);
        assert!(is_focused(window, part::tab("budget")));
        assert_eq!(*h.active.borrow(), "budget");

        // All-tabs menu inherits Small (24px rows).
        window.click(part::ALL_TABS, cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert_eq!(
            bounds_of(window, part::all_tabs_item("roadmap"))
                .size
                .height,
            px(24.)
        );
        window.press("escape", cx);
        window.render_frame(cx);

        // Per-tab context menu inherits Small (24px rows).
        let center = bounds_of(window, part::tab("budget")).center();
        window.pointer_move(center, None, cx);
        window.pointer_down(center, MouseButton::Right, cx);
        window.pointer_up(center, MouseButton::Right, cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert_eq!(bounds_of(window, "ctx-close").size.height, px(24.));
    });

    // Underline Small strip: 24px strip and 24px tabs, 16px caption_1 title.
    let hu = mount_strip(cx, SMALL_WINDOW, default_docs(), "roadmap", |s| {
        s.small().with_appearance(DocumentTabsAppearance::Underline)
    });
    on(cx, hu.window, |window, _| {
        assert_eq!(bounds_of(window, "strip").size.height, px(24.));
        assert_eq!(bounds_of(window, part::tab("roadmap")).size.height, px(24.));
        assert_eq!(
            window
                .within(part::tab("roadmap"))
                .find(part::TITLE)
                .bounds()
                .size
                .height,
            px(16.)
        );
    });
}

#[gpui_kit::test]
fn small_document_tabs_title_bar_rtl_high_contrast_and_control_size(cx: &mut TestAppContext) {
    use fluent_theme::{FluentAppearance, FluentTheme};
    use gpui_kit::base::LayoutDirection;

    // 1. Small DocumentTabs inside a standard 32px TitleBar and a 48px TitleBar::tall():
    // tabs sit flush at the bottom and the trailing drag area starts below the 4px inset.
    for (tall, expected_bar_h) in [(false, TITLE_BAR_HEIGHT), (true, TITLE_BAR_TALL_HEIGHT)] {
        let state = cx.update(|cx| cx.new(DocumentTabsState::new));
        let win = mount(cx, SMALL_WINDOW, move |_, _| {
            let bar = if tall {
                TitleBar::new().tall()
            } else {
                TitleBar::new()
            };
            vec![
                bar.window_controls(false)
                    .child(
                        DocumentTabs::new("tb-tabs", &state)
                            .small()
                            .in_title_bar()
                            .tab(DocumentTab::new("a", "Doc A").icon(IconName::Document))
                            .tab(DocumentTab::new("b", "Doc B").icon(IconName::Document))
                            .selected_value("a")
                            .on_new_tab(|_, _, _| {}),
                    )
                    .into_any_element(),
            ]
        });
        on(cx, win, |window, cx| {
            window.render_frame(cx);
            let strip = bounds_of(window, "tb-tabs");
            let tab_a = bounds_of(window, part::tab("a"));
            let drag = bounds_of(window, part::DRAG_AREA);
            assert_eq!(strip.size.height, expected_bar_h);
            assert_eq!(tab_a.size.height, px(24.));
            assert_eq!(tab_a.bottom(), strip.bottom());
            assert_eq!(tab_a.top() - strip.top(), expected_bar_h - px(24.));
            assert_eq!(drag.size.height, expected_bar_h - px(4.));
            assert!(drag.size.width >= px(40.));
            assert!(!press_goes_on(
                window,
                MouseButton::Left,
                tab_a.center(),
                cx
            ));
            assert!(press_goes_on(window, MouseButton::Left, drag.center(), cx));
        });
    }

    // 2. Large maps to Medium (40px Connected strip, 32px tabs).
    let hl = mount_strip(cx, SMALL_WINDOW, default_docs(), "roadmap", |s| s.large());
    on(cx, hl.window, |window, _| {
        assert_eq!(bounds_of(window, "strip").size.height, px(40.));
        assert_eq!(bounds_of(window, part::tab("roadmap")).size.height, px(32.));
    });

    // 3. RTL + High Contrast at Small: tabs mirror right-to-left and HC border paints on selected Connected tab.
    cx.update(|cx| {
        LayoutDirection::Rtl.set_global(cx);
        FluentTheme::change(FluentAppearance::HighContrast, cx);
    });
    let h_rtl = mount_strip(cx, SMALL_WINDOW, default_docs(), "roadmap", |s| s.small());
    on(cx, h_rtl.window, |window, cx| {
        let road = bounds_of(window, part::tab("roadmap"));
        let budget = bounds_of(window, part::tab("budget"));
        assert_eq!(road.size.height, px(24.));
        assert!(road.left() > budget.left());
        let hc_border = cx.fluent().colors.transparent_stroke;
        assert!(
            painted_boxes(window).iter().any(|quad| {
                quad.bounds == road
                    && quad.border_widths[0] == px(1.)
                    && quad.border_color == hc_border
            }),
            "high contrast small selected Connected tab must paint its top/side border"
        );
    });
    cx.update(|cx| {
        LayoutDirection::Ltr.set_global(cx);
        FluentTheme::change(FluentAppearance::Light, cx);
    });

    // 4. Global control_size: unset follows Small and maps Large to Medium; explicit Medium wins.
    let h_unset = mount_strip(cx, SMALL_WINDOW, default_docs(), "roadmap", |s| s);
    let h_med = mount_strip(cx, SMALL_WINDOW, default_docs(), "roadmap", |s| s.medium());
    on(cx, h_unset.window, |window, _| {
        assert_eq!(bounds_of(window, "strip").size.height, px(40.));
    });
    cx.update(|cx| change_control_size(FluentSize::Small, cx));
    on(cx, h_unset.window, |window, cx| {
        window.render_frame(cx);
        assert_eq!(bounds_of(window, "strip").size.height, px(28.));
        assert_eq!(bounds_of(window, part::tab("roadmap")).size.height, px(24.));
    });
    on(cx, h_med.window, |window, cx| {
        window.render_frame(cx);
        assert_eq!(bounds_of(window, "strip").size.height, px(40.));
        assert_eq!(bounds_of(window, part::tab("roadmap")).size.height, px(32.));
    });
    cx.update(|cx| change_control_size(FluentSize::Large, cx));
    on(cx, h_unset.window, |window, cx| {
        window.render_frame(cx);
        assert_eq!(bounds_of(window, "strip").size.height, px(40.));
        assert_eq!(bounds_of(window, part::tab("roadmap")).size.height, px(32.));
    });
    cx.update(|cx| change_control_size(FluentSize::Medium, cx));
}

#[gpui_kit::test]
fn selected_tab_aligns_with_its_neighbor_at_every_scale(cx: &mut TestAppContext) {
    use DocumentTabsAppearance::{Connected, Underline};
    use gpui_kit::InteractiveElement as _;
    use gpui_kit::base::{LayoutDirection, TestSupportExt as _};

    fn origins(window: &mut Window, cx: &mut App, id: &str) -> [Pixels; 4] {
        // An Underline tab has its close button there from the start.
        let mark = match window.try_find(part::unsaved(id)) {
            Some(dot) => dot.bounds(),
            None => bounds_of(window, part::close(id)),
        };
        window.pointer_move(mark.center(), None, cx);
        window.render_frame(cx);
        // Hover swaps the mark for the close button. Measure the painted
        // square independently of its pointer target.
        let close = bounds_of(window, part::close(id));
        let square = painted_boxes(window)
            .into_iter()
            .find(|b| b.bounds.size == close.size && b.bounds.contains(&close.center()))
            .expect("hover paints a close square");
        assert_eq!(
            close,
            square.bounds,
            "close {id} at {}×",
            window.scale_factor()
        );
        let tab = window.within(part::tab(id));
        [
            tab.find(part::TITLE).bounds().top(),
            tab.find(part::ICON).bounds().top(),
            mark.top(),
            square.bounds.top(),
        ]
    }

    for tier in [FluentSize::Small, FluentSize::Medium] {
        for appearance in [Connected, Underline] {
            for title_bar in [false, true] {
                let state = cx.update(|cx| cx.new(DocumentTabsState::new));
                let win = mount(cx, SMALL_WINDOW, move |_, cx| {
                    let strip = DocumentTabs::new("strip", &state)
                        .with_size(tier)
                        .with_appearance(appearance)
                        .tabs(["a", "b"].map(|id| {
                            DocumentTab::new(id, id)
                                .icon(IconName::Document)
                                .modified(true)
                        }))
                        .selected_value("a");
                    let header = if title_bar {
                        let bar = if tier == FluentSize::Small {
                            TitleBar::new()
                        } else {
                            TitleBar::new().tall()
                        };
                        bar.window_controls(false)
                            .child(strip.in_title_bar())
                            .into_any_element()
                    } else {
                        strip.into_any_element()
                    };
                    vec![
                        div()
                            .flex()
                            .flex_col()
                            .w_full()
                            .child(header)
                            .child(
                                div()
                                    .id("content-panel")
                                    .test_support()
                                    .h(px(40.))
                                    .bg(cx.fluent().colors.neutral_background_1),
                            )
                            .into_any_element(),
                    ]
                });
                on(cx, win, |window, cx| {
                    for direction in [LayoutDirection::Ltr, LayoutDirection::Rtl] {
                        direction.set_global(cx);
                        for scale in [1., 1.25, 1.5, 1.75, 2.] {
                            window.set_scale_factor(scale);
                            window.pointer_move(Point::default(), None, cx);
                            window.render_frame(cx);
                            let selected = origins(window, cx, "a");
                            let neighbor = origins(window, cx, "b");
                            let case = format!(
                                "{tier:?} {appearance:?}, title bar {title_bar}, {direction:?}, {scale}×"
                            );
                            assert_eq!(selected, neighbor, "{case}");
                            let tab = bounds_of(window, part::tab("a"));
                            if appearance == Connected {
                                let join = bounds_of(window, "content-panel").top();
                                assert_eq!(tab.bottom(), join, "{case}");
                                assert_eq!(bounds_of(window, "strip").bottom(), join, "{case}");
                            }
                            let offsets = if tier == FluentSize::Small {
                                [4., 4., 2., 2.]
                            } else {
                                [6., 8., 4., 4.]
                            };
                            assert_eq!(
                                selected,
                                offsets.map(|y| window.pixel_snap(tab.top() + px(y))),
                                "{case}"
                            );
                        }
                    }
                });
            }
        }
    }
}

#[gpui_kit::test]
fn selected_pinned_tab_aligns_with_its_neighbor_at_every_scale(cx: &mut TestAppContext) {
    use gpui_kit::base::LayoutDirection;

    for tier in [FluentSize::Small, FluentSize::Medium] {
        for compact in [false, true] {
            let mut docs = default_docs();
            docs[0].pinned = true;
            docs[1].pinned = true;
            let h = mount_strip(cx, SMALL_WINDOW, docs, "roadmap", move |strip| {
                strip.with_size(tier).compact_pinned(compact)
            });
            on(cx, h.window, |window, cx| {
                for direction in [LayoutDirection::Ltr, LayoutDirection::Rtl] {
                    direction.set_global(cx);
                    for scale in [1., 1.25, 1.5, 1.75, 2.] {
                        window.set_scale_factor(scale);
                        window.render_frame(cx);
                        let mut origins = |id| {
                            let tab = window.within(part::tab(id));
                            let icon = tab.find(part::ICON).bounds();
                            if compact {
                                assert!(tab.try_find(part::TITLE).is_none());
                                assert!(tab.try_find(part::pin(id)).is_none());
                                vec![icon.top()]
                            } else {
                                vec![
                                    icon.top(),
                                    tab.find(part::TITLE).bounds().top(),
                                    tab.find(part::pin(id)).bounds().top(),
                                ]
                            }
                        };
                        assert_eq!(
                            origins("roadmap"),
                            origins("budget"),
                            "{tier:?} compact {compact} {direction:?} {scale}×"
                        );
                    }
                }
            });
        }
    }
}

#[gpui_kit::test]
fn close_button_hits_match_the_painted_square_at_every_scale(cx: &mut TestAppContext) {
    for (tier, tab_y, height, edge) in [
        (FluentSize::Small, 24., 24., 20.),
        (FluentSize::Medium, 28., 32., 24.),
    ] {
        let result = Rc::new(Cell::new(""));
        let state = cx.update(|cx| cx.new(DocumentTabsState::new));
        let win = mount(cx, SMALL_WINDOW, {
            let result = result.clone();
            move |_, _| {
                let select = result.clone();
                let close = result.clone();
                vec![
                    DocumentTabs::new("strip", &state)
                        .with_size(tier)
                        .tab(DocumentTab::new("a", "A"))
                        .tab(DocumentTab::new("b", "B"))
                        .selected_value("a")
                        .on_select(move |_, _, _| select.set("select"))
                        .on_close(move |_, _, _| close.set("close"))
                        .into_any_element(),
                ]
            }
        });
        on(cx, win, |window, cx| {
            for scale in [1., 1.25, 1.5, 1.75, 2.] {
                window.set_scale_factor(scale);
                window.render_frame(cx);
                let tab = bounds_of(window, part::tab("a"));
                assert_eq!(tab.origin, point(px(24.), px(tab_y)));
                assert_eq!(tab.size, size(px(100.), px(height)));
                let button = window.find(part::close("a"));
                assert_eq!(button.role(), Some(Role::Button));
                let close = button.bounds();
                assert_eq!(close.size, size(px(edge), px(edge)));
                if tier == FluentSize::Medium {
                    assert_eq!(
                        close.right(),
                        tab.right() - px(4.) - window.pixel_snap(px(1.))
                    );
                }

                // Probe the painted edges, even if the hit target is misaligned.
                window.pointer_move(close.center(), None, cx);
                let colors = &cx.fluent().colors;
                let hover = colors.subtle_background_hover;
                let pressed = colors.subtle_background_pressed;
                let square = |window: &Window, fill| {
                    painted_boxes(window)
                        .into_iter()
                        .find(|b| {
                            b.bounds.size == close.size
                                && b.has_background(fill)
                                && b.bounds.contains(&close.center())
                        })
                        .expect("close square is painted")
                        .bounds
                };
                let painted = square(window, hover);
                let half = px(0.5 / scale);
                for (y, expected) in [
                    (painted.top() + half, "close"),
                    (painted.bottom() - half, "close"),
                    (painted.top() - half, "select"),
                    (painted.bottom() + half, "select"),
                    (tab.top() - half, ""),
                    (tab.top() + half, "select"),
                    (tab.bottom() - half, "select"),
                    (tab.bottom() + half, ""),
                ] {
                    let p = point(painted.center().x, y);
                    window.pointer_move(p, None, cx);
                    window.pointer_down(p, MouseButton::Left, cx);
                    window.pointer_up(p, MouseButton::Left, cx);
                    assert_eq!(result.replace(""), expected, "{tier:?} {scale}× at {p:?}");
                }
                assert_eq!(close, painted, "{tier:?} {scale}×");
                window.pointer_move(painted.center(), None, cx);
                window.pointer_down(painted.center(), MouseButton::Left, cx);
                assert_eq!(square(window, pressed), close, "{tier:?} {scale}× pressed");
                window.pointer_up(painted.center(), MouseButton::Left, cx);
                assert_eq!(result.replace(""), "close");
            }
        });
    }
}

#[gpui_kit::test]
fn document_tabs_explicit_context_menu_list_size_wins_over_strip(cx: &mut TestAppContext) {
    // Medium MenuList inside Small DocumentTabs stays 32px.
    let h_med_in_small = mount_strip(cx, SMALL_WINDOW, default_docs(), "roadmap", |s| {
        s.small().context_menu(|_, _, _| {
            MenuList::new()
                .medium()
                .entry(MenuItem::new("ctx-med", "Medium action"))
        })
    });
    on(cx, h_med_in_small.window, |window, cx| {
        let center = bounds_of(window, part::tab("roadmap")).center();
        window.pointer_down(center, MouseButton::Right, cx);
        window.pointer_up(center, MouseButton::Right, cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert_eq!(bounds_of(window, "ctx-med").size.height, px(32.));
    });

    // Small MenuList inside Medium DocumentTabs stays 24px.
    let h_small_in_med = mount_strip(cx, SMALL_WINDOW, default_docs(), "roadmap", |s| {
        s.medium().context_menu(|_, _, _| {
            MenuList::new()
                .small()
                .entry(MenuItem::new("ctx-small", "Small action"))
        })
    });
    on(cx, h_small_in_med.window, |window, cx| {
        let center = bounds_of(window, part::tab("roadmap")).center();
        window.pointer_down(center, MouseButton::Right, cx);
        window.pointer_up(center, MouseButton::Right, cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert_eq!(bounds_of(window, "ctx-small").size.height, px(24.));
    });
}

#[gpui_kit::test]
fn highlighted_rows_show_the_selected_document_indicator(cx: &mut TestAppContext) {
    cx.update(|cx| {
        fluent_theme::FluentTheme::change(fluent_theme::FluentAppearance::HighContrast, cx)
    });
    let mounted = mount_strip(
        cx,
        SMALL_WINDOW,
        vec![Doc::new("home", "Home")],
        "home",
        |s| s.with_appearance(DocumentTabsAppearance::Underline),
    );
    on(cx, mounted.window, |window, cx| {
        window.hover(part::tab("home"), cx);
        window.render_frame(cx);
        let bar = bounds_of(window, part::INDICATOR);
        assert!(
            painted_boxes(window).iter().any(|b| b.bounds == bar
                && b.has_background(cx.fluent().colors.neutral_foreground_1_hover))
        );
    });
}

/// A press on a tab shows its pressed indicator, and a press on its close
/// button shows the button's pressed fill. The indicators follow the tab's
/// press through its group, so each needs a hitbox of its own to hear it.
#[gpui_kit::test]
fn pressing_a_tab_or_its_close_button_shows_the_pressed_look(cx: &mut TestAppContext) {
    use fluent_theme::{FluentAppearance, FluentTheme};

    for appearance in [FluentAppearance::Light, FluentAppearance::HighContrast] {
        cx.update(|cx| FluentTheme::change(appearance, cx));
        for tier in [FluentSize::Medium, FluentSize::Small] {
            let mounted = mount_strip(cx, SMALL_WINDOW, default_docs(), "roadmap", move |s| {
                s.with_appearance(DocumentTabsAppearance::Underline)
                    .with_size(tier)
            });
            on(cx, mounted.window, |window, cx| {
                let theme = cx.fluent().clone();
                let colors = &theme.colors;
                let high_contrast = appearance == FluentAppearance::HighContrast;
                let bar = |window: &Window, tab: &str, fill| {
                    let tab = bounds_of(window, part::tab(tab));
                    painted_boxes(window).into_iter().any(|b| {
                        b.bounds.size.height == theme.stroke.thick
                            && b.bounds.bottom() == tab.bottom()
                            && b.bounds.left() >= tab.left()
                            && b.bounds.right() <= tab.right()
                            && b.has_background(fill)
                    })
                };

                // The selected tab's indicator.
                let (hover, pressed) = if high_contrast {
                    (
                        colors.neutral_foreground_1_hover,
                        colors.neutral_foreground_1_pressed,
                    )
                } else {
                    (
                        colors.compound_brand_stroke_hover,
                        colors.compound_brand_stroke_pressed,
                    )
                };
                let center = bounds_of(window, part::tab("roadmap")).center();
                window.pointer_move(center, None, cx);
                assert!(
                    bar(window, "roadmap", hover),
                    "{appearance:?} {tier:?}: hovered selected indicator"
                );
                window.pointer_down(center, MouseButton::Left, cx);
                assert!(
                    bar(window, "roadmap", pressed),
                    "{appearance:?} {tier:?}: pressed selected indicator"
                );
                window.pointer_up(center, MouseButton::Left, cx);

                // An unselected tab's hover indicator.
                let (hover, pressed) = if high_contrast {
                    (
                        colors.neutral_foreground_2_hover,
                        colors.neutral_foreground_2_pressed,
                    )
                } else {
                    (
                        colors.neutral_stroke_1_hover,
                        colors.neutral_stroke_1_pressed,
                    )
                };
                let center = bounds_of(window, part::tab("budget")).center();
                window.pointer_move(center, None, cx);
                assert!(
                    bar(window, "budget", hover),
                    "{appearance:?} {tier:?}: hovered tab's indicator"
                );
                window.pointer_down(center, MouseButton::Left, cx);
                assert!(
                    bar(window, "budget", pressed),
                    "{appearance:?} {tier:?}: pressed tab's indicator"
                );
                window.pointer_up(center, MouseButton::Left, cx);

                // The close button of an unselected tab.
                let close = bounds_of(window, part::close("photos"));
                let square = |window: &Window, fill| {
                    painted_boxes(window)
                        .into_iter()
                        .any(|b| b.bounds == close && b.has_background(fill))
                };
                window.pointer_move(close.center(), None, cx);
                assert!(
                    square(window, colors.subtle_background_pressed),
                    "{appearance:?} {tier:?}: hovered close button"
                );
                window.pointer_down(close.center(), MouseButton::Left, cx);
                assert!(
                    square(window, colors.neutral_background_3_pressed),
                    "{appearance:?} {tier:?}: pressed close button"
                );
                window.pointer_up(close.center(), MouseButton::Left, cx);
            });
        }
    }
    cx.update(|cx| FluentTheme::change(FluentAppearance::Light, cx));
}

#[gpui_kit::test]
fn many_tabs_scale_and_preserve_close_reorder_and_focus(cx: &mut TestAppContext) {
    use std::time::Instant;

    use gpui_kit::base::LayoutDirection;

    for count in [50usize, 500usize] {
        let cx = &mut cx.new_app();
        let mut docs: Vec<Doc> = (0..count)
            .map(|i| Doc::new(&format!("tab-{i}"), &format!("Document {i}")))
            .collect();
        docs[0].pinned = true;
        docs[1].pinned = true;

        let mount_start = Instant::now();
        let h = mount_strip(cx, size(px(900.), px(320.)), docs, "tab-0", |s| s);
        let mount_elapsed = mount_start.elapsed();

        let frames = 10u32;
        let render_start = Instant::now();
        on(cx, h.window, |window, cx| {
            for _ in 0..frames {
                window.render_frame(cx);
            }
        });
        let render_elapsed = render_start.elapsed();
        println!(
            "DocumentTabs timing ({count} tabs): mount={:.2}ms, {frames} render_frames={:.2}ms ({:.2}ms/frame)",
            mount_elapsed.as_secs_f64() * 1000.,
            render_elapsed.as_secs_f64() * 1000.,
            render_elapsed.as_secs_f64() * 1000. / f64::from(frames),
        );

        let last_id = format!("tab-{}", count - 1);

        // Overflow scroll buttons appear and keyboard navigation spans the strip.
        on(cx, h.window, |window, cx| {
            assert!(
                window.try_find(part::SCROLL_START).is_some(),
                "{count} tabs should show scroll-start"
            );
            assert!(
                window.try_find(part::SCROLL_END).is_some(),
                "{count} tabs should show scroll-end"
            );

            window.click(part::tab("tab-0"), cx);
            window.render_frame(cx);
            assert!(is_focused(window, part::tab("tab-0")));

            press(window, "right", cx);
            assert!(is_focused(window, part::tab("tab-1")));
            assert_eq!(h.active.borrow().as_ref(), "tab-1");

            press(window, "end", cx);
            assert!(is_focused(window, part::tab(&last_id)));
            assert_eq!(h.active.borrow().as_ref(), last_id);

            press(window, "home", cx);
            assert!(is_focused(window, part::tab("tab-0")));
            assert_eq!(h.active.borrow().as_ref(), "tab-0");
        });

        // Jump to the first unpinned tab (index 2) and reorder within the unpinned group.
        on(cx, h.window, |window, cx| {
            window.dispatch_action(Box::new(ActivateTab(2)), cx);
        });
        on(cx, h.window, |window, cx| {
            window.render_frame(cx);
            assert!(is_focused(window, part::tab("tab-2")));
            window.dispatch_action(Box::new(MoveTabRight), cx);
        });
        on(cx, h.window, |window, cx| {
            window.render_frame(cx);
            assert_eq!(h.docs.borrow()[2].id.as_ref(), "tab-3");
            assert_eq!(h.docs.borrow()[3].id.as_ref(), "tab-2");
            assert!(is_focused(window, part::tab("tab-2")));
            window.dispatch_action(Box::new(MoveTabLeft), cx);
        });
        on(cx, h.window, |window, cx| {
            window.render_frame(cx);
            assert_eq!(h.docs.borrow()[2].id.as_ref(), "tab-2");
            assert_eq!(h.docs.borrow()[3].id.as_ref(), "tab-3");
            // Another MoveTabLeft stops at the pinned group boundary.
            window.dispatch_action(Box::new(MoveTabLeft), cx);
        });
        on(cx, h.window, |window, cx| {
            window.render_frame(cx);
            assert_eq!(h.docs.borrow()[1].id.as_ref(), "tab-1");
            assert_eq!(h.docs.borrow()[2].id.as_ref(), "tab-2");
            // Close via CloseTab action: focus moves to the visual successor ("tab-3").
            window.dispatch_action(Box::new(CloseTab), cx);
        });
        on(cx, h.window, |window, cx| {
            window.render_frame(cx);
            assert_eq!(h.docs.borrow().len(), count - 1);
            assert!(is_focused(window, part::tab("tab-3")));

            // Close via Delete key: focus moves to "tab-4".
            press(window, "delete", cx);
            assert_eq!(h.docs.borrow().len(), count - 2);
            assert!(is_focused(window, part::tab("tab-4")));
        });

        // External removal of the focused tab reconciles focus without stranding it.
        h.docs.borrow_mut().retain(|d| d.id.as_ref() != "tab-4");
        *h.active.borrow_mut() = SharedString::new_static("tab-5");
        on(cx, h.window, |window, cx| {
            window.render_frame(cx);
            window.render_frame(cx);
            assert!(
                is_focused(window, part::tab("tab-5")),
                "{count} tabs: external removal of focused tab should reconcile focus to selected tab"
            );
        });

        // RTL keyboard navigation and reveal remain intact at scale.
        if count == 50 {
            cx.update(|cx| LayoutDirection::set_global(LayoutDirection::Rtl, cx));
            on(cx, h.window, |window, cx| {
                window.render_frame(cx);
                window.render_frame(cx);
                for (key, id) in [("end", last_id.as_str()), ("home", "tab-0")] {
                    press(window, key, cx);
                    assert!(is_focused(window, part::tab(id)));
                    let list = bounds_of(window, part::LIST);
                    let tab = bounds_of(window, part::tab(id));
                    assert!(
                        tab.left() >= list.left() - px(2.) && tab.right() <= list.right() + px(2.),
                        "RTL {key} should reveal {id} ({tab:?}) inside {list:?}"
                    );
                }
            });
            cx.update(|cx| LayoutDirection::set_global(LayoutDirection::Ltr, cx));
        }
    }
}

#[gpui_kit::test]
fn moving_first_tab_toward_start_edge_is_a_noop_in_ltr_and_rtl(cx: &mut TestAppContext) {
    use gpui_kit::base::LayoutDirection;

    for direction in [LayoutDirection::Ltr, LayoutDirection::Rtl] {
        let cx = &mut cx.new_app();
        let h = mount_strip(cx, SMALL_WINDOW, default_docs(), "roadmap", |s| s);
        cx.update(|cx| LayoutDirection::set_global(direction, cx));
        on(cx, h.window, |window, cx| {
            window.render_frame(cx);
            window.click(part::tab("roadmap"), cx);
            window.render_frame(cx);
            assert!(is_focused(window, part::tab("roadmap")));
        });
        h.log.borrow_mut().clear();

        // Keyboard binding toward the start edge (`MoveTabLeft` in LTR,
        // `MoveTabRight` in RTL) must not underflow or reorder.
        let key = match direction {
            LayoutDirection::Ltr => "ctrl-shift-pageup",
            LayoutDirection::Rtl => "ctrl-shift-pagedown",
        };
        on(cx, h.window, |window, cx| {
            press(window, key, cx);
        });

        // Direct action dispatch toward the start edge must also be a no-op.
        on(cx, h.window, |window, cx| match direction {
            LayoutDirection::Ltr => window.dispatch_action(Box::new(MoveTabLeft), cx),
            LayoutDirection::Rtl => window.dispatch_action(Box::new(MoveTabRight), cx),
        });
        on(cx, h.window, |window, cx| {
            window.render_frame(cx);
            assert!(
                is_focused(window, part::tab("roadmap")),
                "{direction:?}: focus should stay on first tab"
            );
        });

        assert!(
            h.log.borrow().iter().all(|e| !e.starts_with("move ")),
            "{direction:?}: moving first tab toward start should not reorder: {:?}",
            h.log.borrow()
        );
        let order: Vec<_> = h.docs.borrow().iter().map(|d| d.id.to_string()).collect();
        assert_eq!(order, vec!["roadmap", "budget", "photos"], "{direction:?}");

        cx.update(|cx| LayoutDirection::set_global(LayoutDirection::Ltr, cx));
    }
}

#[gpui_kit::test]
fn in_title_bar_connected_strip_inherits_title_bar_backdrop(cx: &mut TestAppContext) {
    use fluent_theme::{FluentAppearance, FluentTheme};

    let state = cx.update(|cx| cx.new(DocumentTabsState::new));
    let window = mount(cx, SMALL_WINDOW, move |_, _| {
        vec![
            div()
                .w_full()
                .child(
                    TitleBar::new().tall().translucent(true).child(
                        DocumentTabs::new("tb-tabs", &state)
                            .with_appearance(DocumentTabsAppearance::Connected)
                            .in_title_bar()
                            .tab(DocumentTab::new("a", "new 1").icon(IconName::Document))
                            .tab(DocumentTab::new("b", "gate9").icon(IconName::Document))
                            .selected_value("b"),
                    ),
                )
                .into_any_element(),
        ]
    });
    settle(cx, window);

    for appearance in [FluentAppearance::Light, FluentAppearance::Dark] {
        cx.update(|cx| FluentTheme::change(appearance, cx));
        on(cx, window, |window, cx| {
            window.render_frame(cx);
            let theme = cx.fluent();
            let strip = bounds_of(window, "tb-tabs");
            let selected = bounds_of(window, part::tab("b"));
            let painted = painted_boxes(window);

            assert!(
                !painted
                    .iter()
                    .any(|b| b.bounds == strip
                        && b.has_background(theme.colors.neutral_background_3)),
                "{appearance:?}: connected in_title_bar strip must not paint opaque neutral_background_3 over the title bar"
            );
            assert!(
                !painted.iter().any(|b| {
                    b.bounds == strip && !b.has_background(gpui_kit::transparent_black())
                }),
                "{appearance:?}: connected in_title_bar strip must stay transparent so it inherits the title bar backdrop"
            );
            assert!(
                painted.iter().any(|b| {
                    b.bounds == selected && b.has_background(theme.colors.neutral_background_1)
                }),
                "{appearance:?}: selected connected tab inside a title bar should still paint neutral_background_1"
            );
        });
    }
    cx.update(|cx| FluentTheme::change(FluentAppearance::Light, cx));
}

// --- Text scale --------------------------------------------------------------

fn scale_text(cx: &mut TestAppContext, scale: f32) {
    cx.update(|cx| {
        fluent_theme::FluentTheme::update(|theme| theme.set_text_scale(scale), cx);
    });
}

#[gpui_kit::test]
fn tabs_grow_with_the_text_and_keep_their_glyphs(cx: &mut TestAppContext) {
    let mut docs = default_docs();
    docs[0].pinned = true;
    docs[0].compact = true;
    docs[2].modified = true;
    docs[2].closable = false;
    for (tier, heights, trailing) in [
        (FluentSize::Small, [24., 32., 40., 44.], 20.),
        (FluentSize::Medium, [32., 42., 52., 57.], 24.),
        (FluentSize::Large, [32., 42., 52., 57.], 24.),
    ] {
        for appearance in [
            DocumentTabsAppearance::Connected,
            DocumentTabsAppearance::Underline,
        ] {
            let h = mount_strip(cx, SMALL_WINDOW, docs.clone(), "budget", move |s| {
                s.with_size(tier).with_appearance(appearance)
            });
            let inset = match (appearance, tier) {
                (DocumentTabsAppearance::Underline, _) => 0.,
                (_, FluentSize::Small) => 4.,
                _ => 8.,
            };
            for rtl in [false, true] {
                set_rtl(cx, rtl);
                for (scale, height) in [1., 1.5, 2., 2.25].into_iter().zip(heights) {
                    scale_text(cx, scale);
                    settle(cx, h.window);
                    let case = format!("{tier:?} {appearance:?} rtl {rtl} at {scale}x");
                    on(cx, h.window, |window, cx| {
                        let strip = bounds_of(window, "strip");
                        let tab = bounds_of(window, part::tab("budget"));
                        assert_eq!(tab.size.height, px(height), "{case}");
                        assert_eq!(strip.size.height, px(height + inset), "{case}");
                        assert_eq!(tab.bottom(), strip.bottom(), "{case}");
                        assert_eq!(bounds_of(window, part::LIST).size.height, tab.size.height);
                        assert_eq!(
                            bounds_of(window, part::tab("roadmap")).size,
                            size(tab.size.height, tab.size.height),
                            "{case}: a compact tab stays square"
                        );

                        // The title's line has room for the indicator under it.
                        let typography = &cx.fluent().typography;
                        let line = if tier == FluentSize::Small {
                            typography.caption_1.line_height
                        } else {
                            typography.body_1.line_height
                        };
                        let title = window.within(part::tab("budget")).find(part::TITLE);
                        let title = title.bounds();
                        assert!((title.size.height - line).abs() <= px(1.), "{case}");
                        assert!(title.top() >= tab.top() + px(3.5), "{case}: {title:?}");
                        assert!(
                            title.bottom() + px(2.) <= tab.bottom() - px(2.),
                            "{case}: {title:?} touches the indicator of {tab:?}"
                        );
                        if appearance == DocumentTabsAppearance::Underline {
                            let ink = bounds_of(window, part::INDICATOR);
                            assert_eq!(ink.size.height, px(2.), "{case}");
                            assert_eq!(ink.bottom(), tab.bottom(), "{case}");
                        }

                        // Glyphs and buttons keep their size, centred.
                        let icon = window.within(part::tab("budget")).find(part::ICON);
                        let dot = window.try_find(part::unsaved("photos"));
                        assert_eq!(
                            dot.is_some(),
                            appearance == DocumentTabsAppearance::Connected,
                            "{case}"
                        );
                        for (bounds, edge) in [
                            (icon.bounds(), 16.),
                            (bounds_of(window, part::close("budget")), trailing),
                            (bounds_of(window, part::ALL_TABS), 24.),
                            (
                                bounds_of(window, part::NEW_TAB),
                                if tier == FluentSize::Small { 24. } else { 32. },
                            ),
                        ]
                        .into_iter()
                        .chain(dot.map(|dot| (dot.bounds(), trailing)))
                        {
                            assert_eq!(bounds.size, size(px(edge), px(edge)), "{case}");
                            assert!(
                                (bounds.center().y - tab.center().y).abs() <= px(1.),
                                "{case}: {bounds:?} is not centred in {tab:?}"
                            );
                        }
                    });
                }
            }
            scale_text(cx, 1.);
        }
    }
}

#[gpui_kit::test]
fn the_drag_preview_is_as_tall_as_the_tab(cx: &mut TestAppContext) {
    for (tier, height) in [(FluentSize::Small, 40.), (FluentSize::Medium, 52.)] {
        let h = mount_strip(cx, SMALL_WINDOW, default_docs(), "roadmap", move |s| {
            s.with_size(tier)
        });
        scale_text(cx, 2.);
        settle(cx, h.window);
        on(cx, h.window, |window, cx| {
            let from = bounds_of(window, part::tab("roadmap")).center();
            window.pointer_move(from, None, cx);
            window.pointer_down(from, MouseButton::Left, cx);
            window.pointer_move(from + point(px(30.), px(60.)), Some(MouseButton::Left), cx);
            window.render_frame(cx);
            let border = cx.fluent().colors.neutral_stroke_1;
            let radius = cx.fluent().radius.medium;
            assert!(
                painted_boxes(window).iter().any(|b| {
                    b.border_color == border
                        && b.has_uniform_border(px(1.))
                        && b.has_uniform_radius(radius)
                        && b.bounds.size.height == px(height)
                }),
                "{tier:?}: the lifted tab is not {height}px tall"
            );
            window.pointer_up(from, MouseButton::Left, cx);
        });
        scale_text(cx, 1.);
    }
}

#[gpui_kit::test]
fn a_title_bar_grows_with_the_tabs_in_it(cx: &mut TestAppContext) {
    for rtl in [false, true] {
        for (tier, tall, heights) in [
            // At 1x the bar's own height leaves room above the tabs.
            (FluentSize::Small, false, [32., 44.]),
            (FluentSize::Small, true, [48., 48.]),
            (FluentSize::Medium, true, [48., 60.]),
        ] {
            let state = cx.update(|cx| cx.new(DocumentTabsState::new));
            let win = mount(cx, SMALL_WINDOW, move |_, _| {
                let bar = if tall {
                    TitleBar::new().tall()
                } else {
                    TitleBar::new()
                };
                vec![
                    div()
                        .w_full()
                        .child(
                            bar.child(
                                DocumentTabs::new("tb-tabs", &state)
                                    .with_size(tier)
                                    .in_title_bar()
                                    .tab(DocumentTab::new("a", "Doc A").icon(IconName::Document))
                                    .tab(DocumentTab::new("b", "Doc B").icon(IconName::Document))
                                    .selected_value("a")
                                    .on_new_tab(|_, _, _| {}),
                            ),
                        )
                        .into_any_element(),
                    Button::new("below").label("Below").into_any_element(),
                ]
            });
            set_rtl(cx, rtl);
            // Back to 1x as well: the bar must not stay grown.
            for (scale, height) in [(1., heights[0]), (2., heights[1]), (1., heights[0])] {
                scale_text(cx, scale);
                settle(cx, win);
                let case = format!("{tier:?} tall {tall} rtl {rtl} at {scale}x");
                on(cx, win, |window, cx| {
                    let strip = bounds_of(window, "tb-tabs");
                    let tab = bounds_of(window, part::tab("a"));
                    let drag = bounds_of(window, part::DRAG_AREA);
                    assert_eq!(strip.size.height, px(height), "{case}");
                    assert_eq!(strip.top(), common::MARGIN, "{case}");
                    assert_eq!(tab.bottom(), strip.bottom(), "{case}");
                    let inset = if tier == FluentSize::Small { 4. } else { 8. };
                    assert!(tab.top() - strip.top() >= px(inset), "{case}");
                    assert_eq!(drag.top() - strip.top(), px(inset), "{case}");
                    assert_eq!(drag.bottom(), strip.bottom(), "{case}");
                    assert!(drag.size.width >= px(40.), "{case}");
                    assert_eq!(
                        bounds_of(window, "below").top(),
                        strip.bottom() + px(12.),
                        "{case}: what is under the bar must move with it"
                    );
                    assert_eq!(TitleBar::content_bounds(window).top(), px(height), "{case}");
                    assert!(!press_goes_on(window, MouseButton::Left, tab.center(), cx));
                    assert!(press_goes_on(
                        window,
                        MouseButton::Left,
                        point(drag.center().x, drag.bottom() - px(2.)),
                        cx
                    ));
                    // Nothing left to draw once the bar has its height.
                    window.render_frame(cx);
                    window.simulate_next_frame(cx);
                    window.draw(cx).clear(cx);
                    assert_eq!(window.simulate_next_frame(cx), 0, "{case}");
                });
            }
        }
    }
}

// --- Keeping the selected tab in view ----------------------------------------

/// A strip in a box whose width, tabs and selection a test can change.
struct Boxed {
    window: AnyWindowHandle,
    width: Rc<Cell<Pixels>>,
    docs: Rc<RefCell<Vec<Doc>>>,
    active: Rc<RefCell<SharedString>>,
    state: Entity<DocumentTabsState>,
}

fn mount_boxed(
    cx: &mut TestAppContext,
    width: Pixels,
    docs: Vec<Doc>,
    active: &str,
    configure: impl Fn(DocumentTabs) -> DocumentTabs + 'static,
) -> Boxed {
    let state = cx.update(|cx| cx.new(DocumentTabsState::new));
    let width = Rc::new(Cell::new(width));
    let docs = Rc::new(RefCell::new(docs));
    let active = Rc::new(RefCell::new(SharedString::from(active.to_owned())));
    let window = mount(cx, size(px(1200.), px(300.)), {
        let (width, docs, active) = (width.clone(), docs.clone(), active.clone());
        let state = state.clone();
        move |_, _| {
            let strip = DocumentTabs::new("strip", &state)
                .tabs(docs.borrow().iter().map(Doc::to_tab))
                .selected_value(active.borrow().clone());
            vec![
                div()
                    .w(width.get())
                    .child(configure(strip))
                    .into_any_element(),
            ]
        }
    });
    cx.update(|cx| cx.set_reduce_motion(true));
    let boxed = Boxed {
        window,
        width,
        docs,
        active,
        state,
    };
    boxed.settle(cx);
    boxed
}

impl Boxed {
    /// Draws the frames the strip asks for, and no other, until it asks for
    /// none.
    fn settle(&self, cx: &mut TestAppContext) {
        on(cx, self.window, |window, cx| {
            window.render_frame(cx);
            for _ in 0..8 {
                if window.simulate_next_frame(cx) == 0 {
                    return;
                }
                window.draw(cx).clear(cx);
            }
            panic!("the strip keeps asking for frames");
        });
    }

    fn resize(&self, cx: &mut TestAppContext, width: f32) {
        self.width.set(px(width));
        self.settle(cx);
    }

    /// What a strip looks like: its scroll buttons and how wide each tab is.
    fn look(&self, cx: &mut TestAppContext) -> (bool, Vec<Pixels>) {
        let docs = self.docs.borrow();
        on(cx, self.window, |window, _| {
            (
                window.try_find(part::SCROLL_END).is_some(),
                docs.iter()
                    .map(|doc| bounds_of(window, part::tab(&doc.id)).size.width)
                    .collect(),
            )
        })
    }
}

fn set_rtl(cx: &mut TestAppContext, rtl: bool) {
    use gpui_kit::base::LayoutDirection;
    cx.update(|cx| {
        LayoutDirection::set_global(
            if rtl {
                LayoutDirection::Rtl
            } else {
                LayoutDirection::Ltr
            },
            cx,
        )
    });
}

const LONG: &str = "Quarterly household budget and travel expense summary for every region";

/// A change to a strip that is not a new selection.
type Change = (&'static str, fn(&Boxed, &mut TestAppContext));

/// Each makes room short around the third of six tabs, or moves it.
const CHANGES: [Change; 11] = [
    ("the strip narrows", |strip, _| strip.width.set(px(330.))),
    ("titles before it grow", |strip, _| {
        for doc in &mut strip.docs.borrow_mut()[..2] {
            doc.title = LONG.into();
        }
    }),
    ("its own title grows", |strip, _| {
        strip.docs.borrow_mut()[2].title = LONG.into();
    }),
    ("tabs open before it", |strip, _| {
        for id in ["x", "y", "z"] {
            strip
                .docs
                .borrow_mut()
                .insert(0, Doc::new(id, "Invoice 1042"));
        }
    }),
    ("it moves to the end", |strip, _| {
        let doc = strip.docs.borrow_mut().remove(2);
        strip.docs.borrow_mut().push(doc);
    }),
    ("it is pinned", |strip, _| {
        strip.docs.borrow_mut()[2].pinned = true;
    }),
    ("icons come", |strip, _| {
        for doc in &mut *strip.docs.borrow_mut() {
            doc.icon = Some(IconName::Document);
        }
    }),
    ("close buttons go", |strip, _| {
        for doc in &mut *strip.docs.borrow_mut() {
            doc.closable = false;
        }
    }),
    ("a tab closes", |strip, _| {
        strip.docs.borrow_mut().remove(1);
    }),
    ("density changes", |_, cx| {
        cx.update(|cx| change_control_size(FluentSize::Small, cx))
    }),
    ("the text grows", |_, cx| scale_text(cx, 2.)),
];

fn six_docs() -> Vec<Doc> {
    ["a", "b", "c", "d", "e", "f"]
        .map(|id| Doc {
            icon: None,
            ..Doc::new(id, "Holiday photos")
        })
        .to_vec()
}

fn wheel(cx: &mut TestAppContext, window: AnyWindowHandle, delta: f32) {
    on(cx, window, |window, cx| {
        window.scroll(
            part::LIST,
            ScrollDelta::Pixels(point(px(delta), px(0.))),
            cx,
        );
    });
}

fn offset(cx: &mut TestAppContext, strip: &Boxed) -> Pixels {
    cx.update(|cx| strip.state.read(cx).scroll_handle().offset().x)
}

fn is_in_view(cx: &mut TestAppContext, strip: &Boxed, id: &str) -> bool {
    on(cx, strip.window, |window, _| {
        let list = bounds_of(window, part::LIST);
        let tab = bounds_of(window, part::tab(id));
        tab.left() >= list.left() - px(0.5) && tab.right() <= list.right() + px(0.5)
    })
}

#[gpui_kit::test]
fn any_change_keeps_a_visible_selection_in_view(cx: &mut TestAppContext) {
    for rtl in [false, true] {
        for appearance in [
            DocumentTabsAppearance::Connected,
            DocumentTabsAppearance::Underline,
        ] {
            // The strip starts with and without room for all its tabs.
            for width in [470., 900.] {
                for (name, change) in CHANGES {
                    set_rtl(cx, rtl);
                    let strip = mount_boxed(cx, px(width), six_docs(), "c", move |s| {
                        s.with_appearance(appearance).on_new_tab(|_, _, _| {})
                    });
                    let case = format!("{appearance:?} rtl {rtl}, {width}px: {name}");
                    assert!(is_in_view(cx, &strip, "c"), "{case}: before");
                    change(&strip, cx);
                    strip.settle(cx);
                    assert!(is_in_view(cx, &strip, "c"), "{case}");
                    // And back, which hides nothing either.
                    scale_text(cx, 1.);
                    cx.update(|cx| change_control_size(FluentSize::Medium, cx));
                    strip.settle(cx);
                    assert!(is_in_view(cx, &strip, "c"), "{case}: after");
                    on(cx, strip.window, |window, _| window.remove_window());
                }
            }
        }
    }
}

#[gpui_kit::test]
fn a_change_leaves_a_strip_the_user_scrolled(cx: &mut TestAppContext) {
    for rtl in [false, true] {
        // GPUI Kit draws a frame after a wheel event. Use the handle to
        // exercise a scroll and a layout change in the same frame too.
        for at_once in [false, true] {
            for (name, change) in CHANGES {
                set_rtl(cx, rtl);
                let strip = mount_boxed(cx, px(470.), six_docs(), "c", |s| s);
                // Scroll "c" off the start of the list.
                let handle = cx.update(|cx| strip.state.read(cx).scroll_handle().clone());
                let scrolled = if rtl { px(0.) } else { -handle.max_offset().x };
                if at_once {
                    handle.set_offset(point(scrolled, px(0.)));
                } else {
                    wheel(cx, strip.window, if rtl { 1000. } else { -1000. });
                    assert!(!is_in_view(cx, &strip, "c"));
                }
                change(&strip, cx);
                strip.settle(cx);
                let case = format!("rtl {rtl}, at once {at_once}: {name}");
                assert_eq!(
                    handle.offset().x,
                    scrolled.max(-handle.max_offset().x),
                    "{case}"
                );

                // A new selection is always shown, this one again as well.
                for id in ["a", "c"] {
                    *strip.active.borrow_mut() = id.into();
                    strip.settle(cx);
                    assert!(is_in_view(cx, &strip, id), "{case}: selecting {id}");
                }
                on(cx, strip.window, |window, _| window.remove_window());
                scale_text(cx, 1.);
                cx.update(|cx| change_control_size(FluentSize::Medium, cx));
            }
        }
    }
}

#[gpui_kit::test]
fn scrolling_while_the_strip_settles_wins(cx: &mut TestAppContext) {
    for rtl in [false, true] {
        set_rtl(cx, rtl);
        let strip = mount_boxed(cx, px(900.), six_docs(), "a", |s| s);
        strip.width.set(px(470.));
        // The scroll buttons are not drawn yet in this frame.
        on(cx, strip.window, |window, cx| window.render_frame(cx));
        wheel(cx, strip.window, if rtl { 1000. } else { -1000. });
        strip.settle(cx);
        assert!(!is_in_view(cx, &strip, "a"), "rtl {rtl}");
    }
}

#[gpui_kit::test]
fn the_scroll_buttons_and_the_scroll_handle_count_as_scrolling(cx: &mut TestAppContext) {
    for rtl in [false, true] {
        for by_handle in [false, true] {
            set_rtl(cx, rtl);
            let strip = mount_boxed(cx, px(470.), six_docs(), "a", |s| s);
            on(cx, strip.window, |window, cx| {
                if by_handle {
                    let handle = strip.state.read(cx).scroll_handle().clone();
                    if rtl {
                        handle.set_offset(point(px(0.), px(0.)));
                    } else {
                        handle.scroll_to_item(5);
                    }
                } else {
                    window.click(part::SCROLL_END, cx);
                }
            });
            strip.settle(cx);
            let scrolled = offset(cx, &strip);
            assert!(!is_in_view(cx, &strip, "a"));
            strip.docs.borrow_mut()[5].title = "Holiday photos 2".into();
            strip.resize(cx, 460.);
            assert_eq!(
                offset(cx, &strip),
                scrolled,
                "rtl {rtl} by handle {by_handle}"
            );
        }
    }
}

#[gpui_kit::test]
fn turning_the_layout_around_keeps_the_place(cx: &mut TestAppContext) {
    set_rtl(cx, false);
    let strip = mount_boxed(cx, px(470.), six_docs(), "c", |s| s);
    for rtl in [true, false] {
        set_rtl(cx, rtl);
        strip.settle(cx);
        assert!(is_in_view(cx, &strip, "c"), "to rtl {rtl}");
    }
    wheel(cx, strip.window, -1000.);
    strip.settle(cx);
    for rtl in [true, false] {
        set_rtl(cx, rtl);
        strip.settle(cx);
        assert!(!is_in_view(cx, &strip, "c"), "to rtl {rtl}");
        assert!(is_in_view(cx, &strip, "f"), "to rtl {rtl}");
    }
}

#[gpui_kit::test]
fn a_strip_without_a_selection_stays_at_its_start(cx: &mut TestAppContext) {
    for rtl in [false, true] {
        set_rtl(cx, rtl);
        let strip = mount_boxed(cx, px(900.), six_docs(), "none", |s| s);
        for width in [600., 470., 330.] {
            strip.resize(cx, width);
            assert!(is_in_view(cx, &strip, "a"), "rtl {rtl} at {width}px");
        }
    }
}

// --- Narrow strips -----------------------------------------------------------

#[gpui_kit::test]
fn a_tab_fits_the_room_a_narrow_strip_has(cx: &mut TestAppContext) {
    use DocumentTabsAppearance::{Connected, Underline};
    let docs = vec![
        Doc::new("first", LONG),
        Doc::new("middle", LONG),
        Doc::new("last", LONG),
    ];
    for (appearance, tier, beside, separator, least) in [
        // Beside the list: two 24px scroll buttons with 4px each, and the
        // strip's own 4px at both ends. The least is the padding, the icon,
        // the close button and a gap at both sides of the title.
        (Connected, FluentSize::Medium, 64., 1., 64.),
        (Connected, FluentSize::Small, 64., 1., 52.),
        (Underline, FluentSize::Medium, 60., 0., 66.),
        (Underline, FluentSize::Small, 60., 0., 54.),
    ] {
        for rtl in [false, true] {
            set_rtl(cx, rtl);
            let strip = mount_boxed(cx, px(900.), docs.clone(), "last", move |s| {
                s.with_size(tier).with_appearance(appearance)
            });
            assert_eq!(strip.look(cx), (false, vec![px(240.); 3]));
            for room in [320., 241., 240., 239., 100., 99., 66., 65., 52., 40.] {
                strip.resize(cx, room + beside);
                let case = format!("{appearance:?} {tier:?} rtl {rtl}, {room}px of room");
                on(cx, strip.window, |window, cx| {
                    let list = bounds_of(window, part::LIST);
                    assert_eq!(list.size.width, px(room), "{case}");
                    for id in ["first", "middle", "last"] {
                        *strip.active.borrow_mut() = id.into();
                        for _ in 0..4 {
                            window.render_frame(cx);
                        }
                        // A selected Medium Connected tab has a 1px border.
                        let border = if (appearance, tier) == (Connected, FluentSize::Medium) {
                            2.
                        } else {
                            0.
                        };
                        let expected = f32::max(least + border, f32::min(240., room - separator));
                        let tab = bounds_of(window, part::tab(id));
                        assert_eq!(tab.size.width, px(expected), "{case}: {id}");
                        let icon = window.within(part::tab(id)).find(part::ICON).bounds();
                        for part in [icon, bounds_of(window, part::close(id))] {
                            assert!(
                                part.left() >= tab.left() && part.right() <= tab.right(),
                                "{case}: {part:?} leaves {tab:?}"
                            );
                        }
                        if expected <= room {
                            assert_tab_in_view(window, id);
                        }
                        assert_eq!(
                            window.find(part::tab(id)).label(),
                            Some(LONG),
                            "{case}: a shortened title is still announced in full"
                        );
                    }
                });
                *strip.active.borrow_mut() = "last".into();
            }
        }
    }
}

#[gpui_kit::test]
fn a_strip_that_was_narrow_widens_again(cx: &mut TestAppContext) {
    let compact = Doc {
        pinned: true,
        compact: true,
        ..Doc::new("pin", "Pinned")
    };
    for docs in [
        vec![Doc::new("a", LONG), Doc::new("b", LONG)],
        vec![Doc::new("a", "A"), Doc::new("b", "B"), Doc::new("c", "C")],
        vec![compact.clone(), Doc::new("b", "B")],
        vec![compact, Doc::new("b", LONG)],
    ] {
        for (appearance, rtl) in [
            (DocumentTabsAppearance::Connected, false),
            (DocumentTabsAppearance::Underline, true),
        ] {
            set_rtl(cx, rtl);
            let configure = move |s: DocumentTabs| s.with_appearance(appearance);
            let used = mount_boxed(cx, px(90.), docs.clone(), "b", configure);
            // At 285px a compact tab and a wide one fit only without the
            // scroll buttons.
            for width in [150., 180., 285., 320., 520.] {
                used.resize(cx, 70.);
                used.resize(cx, width);
                let fresh = mount_boxed(cx, px(width), docs.clone(), "b", configure);
                assert_eq!(
                    used.look(cx),
                    fresh.look(cx),
                    "{appearance:?} rtl {rtl}: {width}px after being narrow"
                );
                on(cx, fresh.window, |window, _| window.remove_window());
            }
        }
    }
}

#[gpui_kit::test]
fn a_strip_with_no_room_settles_and_recovers(cx: &mut TestAppContext) {
    for in_title_bar in [false, true] {
        for rtl in [false, true] {
            set_rtl(cx, rtl);
            let strip = mount_boxed(cx, px(700.), default_docs(), "photos", move |s| {
                let s = s.on_new_tab(|_, _, _| {}).all_tabs_menu(true);
                if in_title_bar { s.in_title_bar() } else { s }
            });
            let before = strip.look(cx);
            for width in [0., 1., 8., 30., 90., 0., 60.] {
                strip.resize(cx, width);
                for tab in strip.look(cx).1 {
                    assert!(tab >= px(64.), "{width}px strip: a tab is {tab:?} wide");
                }
            }
            strip.resize(cx, 700.);
            assert_eq!(
                strip.look(cx),
                before,
                "in_title_bar {in_title_bar} rtl {rtl}"
            );
        }
    }
}

#[gpui_kit::test]
fn a_title_bars_drag_area_is_not_room_for_tabs(cx: &mut TestAppContext) {
    let docs = vec![Doc::new("a", LONG), Doc::new("b", LONG)];
    let strip = mount_boxed(cx, px(260.), docs, "a", |s| {
        s.in_title_bar()
            .on_new_tab(|_, _, _| {})
            .all_tabs_menu(true)
    });
    on(cx, strip.window, |window, _| {
        // 260 less the scroll buttons (56), new-tab (36), all-tabs (28) and
        // the 40px drag area.
        assert_eq!(bounds_of(window, part::LIST).size.width, px(100.));
        assert_eq!(bounds_of(window, part::tab("a")).size.width, px(99.));
        assert_eq!(bounds_of(window, part::DRAG_AREA).size.width, px(40.));
    });
}

#[gpui_kit::test]
fn a_lone_tab_left_in_a_narrow_strip_is_not_held_to_an_old_limit(cx: &mut TestAppContext) {
    let docs = vec![Doc::new("a", LONG), Doc::new("b", LONG)];
    let strip = mount_boxed(cx, px(160.), docs, "a", |s| s);
    let gone = strip.docs.borrow_mut().pop().unwrap();
    strip.resize(cx, 500.);
    assert_eq!(strip.look(cx), (false, vec![px(240.)]));
    // It keeps its icon and close button whole when there is no room.
    strip.resize(cx, 40.);
    assert_eq!(strip.look(cx).1, vec![px(66.)]);
    strip.docs.borrow_mut().push(gone);
    strip.resize(cx, 600.);
    assert_eq!(strip.look(cx), (false, vec![px(240.); 2]));
}

#[gpui_kit::test]
fn a_selection_squeezed_out_is_back_when_there_is_room(cx: &mut TestAppContext) {
    for rtl in [false, true] {
        set_rtl(cx, rtl);
        let strip = mount_boxed(cx, px(900.), six_docs(), "d", |s| s);
        for width in [70., 0., 90., 120., 300., 420.] {
            strip.resize(cx, width);
        }
        assert!(is_in_view(cx, &strip, "d"), "rtl {rtl}");
    }
}

#[gpui_kit::test]
fn widening_does_not_clamp_a_manual_scroll_to_temporary_widths(cx: &mut TestAppContext) {
    for rtl in [false, true] {
        set_rtl(cx, rtl);
        let mut docs = six_docs();
        for doc in &mut docs {
            doc.title = LONG.into();
        }
        let selected = if rtl { "f" } else { "a" };
        let strip = mount_boxed(cx, px(160.), docs, selected, |s| s);
        wheel(cx, strip.window, -1000.);
        strip.settle(cx);
        let scrolled = offset(cx, &strip);
        assert!(!is_in_view(cx, &strip, selected));
        strip.resize(cx, 300.);
        assert_eq!(offset(cx, &strip), scrolled);
    }
}

// --- Choosing a tab brings it into view --------------------------------------

/// The owner of a strip. It is drawn in a cached view, so nothing but its own
/// notifications and the strip's draw it again.
struct Owner {
    id: &'static str,
    state: Entity<DocumentTabsState>,
    docs: Vec<Doc>,
    active: SharedString,
    /// Whether it takes over the selection the strip reports.
    follows: bool,
    /// Whether closing removes the tab from `docs`.
    remove_on_close: bool,
    chosen: Vec<SharedString>,
    double_clicked: Vec<SharedString>,
    closed: Vec<SharedString>,
    configure: fn(DocumentTabs) -> DocumentTabs,
}

impl Render for Owner {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl gpui_kit::IntoElement {
        (self.configure)(
            DocumentTabs::new(self.id, &self.state)
                .tabs(self.docs.iter().map(Doc::to_tab))
                .selected_value(self.active.clone())
                .all_tabs_menu(true)
                .on_select(cx.listener(|this, id: &SharedString, _, cx| {
                    this.chosen.push(id.clone());
                    if this.follows && this.active != *id {
                        this.active = id.clone();
                        cx.notify();
                    }
                }))
                .on_double_click(cx.listener(|this, id: &SharedString, _, _| {
                    this.double_clicked.push(id.clone());
                }))
                // Every tab stays unless `remove_on_close` is set, so that a
                // test can go on with it.
                .on_close(cx.listener(|this, id: &SharedString, _, cx| {
                    this.closed.push(id.clone());
                    if this.remove_on_close
                        && let Some(pos) = this.docs.iter().position(|doc| doc.id == *id)
                    {
                        this.docs.remove(pos);
                        if this.active == *id {
                            this.active = this
                                .docs
                                .get(pos)
                                .or_else(|| this.docs.last())
                                .map(|doc| doc.id.clone())
                                .unwrap_or_default();
                        }
                        cx.notify();
                    }
                })),
        )
    }
}

/// How a user picks a tab.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Pick {
    Menu,
    MenuKeyboard,
}

struct Owned {
    window: AnyWindowHandle,
    owners: Vec<Entity<Owner>>,
    width: Rc<Cell<f32>>,
}

impl Owned {
    fn new(
        cx: &mut TestAppContext,
        ids: &[&'static str],
        width: f32,
        docs: &[Doc],
        active: &str,
        configure: fn(DocumentTabs) -> DocumentTabs,
    ) -> Self {
        Self::prepared(cx, ids, width, docs, active, configure, |_, _| {})
    }

    /// As [`new`](Self::new), with something done to each strip's state before
    /// it is first drawn.
    fn prepared(
        cx: &mut TestAppContext,
        ids: &[&'static str],
        width: f32,
        docs: &[Doc],
        active: &str,
        configure: fn(DocumentTabs) -> DocumentTabs,
        prepare: impl Fn(&mut DocumentTabsState, &mut Context<DocumentTabsState>),
    ) -> Self {
        let owners: Vec<_> = ids
            .iter()
            .map(|id| {
                cx.new(|cx| Owner {
                    id,
                    state: cx.new(DocumentTabsState::new),
                    docs: docs.to_vec(),
                    active: active.to_owned().into(),
                    follows: true,
                    remove_on_close: false,
                    chosen: Vec::new(),
                    double_clicked: Vec::new(),
                    closed: Vec::new(),
                    configure,
                })
            })
            .collect();
        for owner in &owners {
            let state = owner.read_with(cx, |owner, _| owner.state.clone());
            state.update(cx, &prepare);
        }
        let width = Rc::new(Cell::new(width));
        let window = mount(cx, size(px(1200.), px(700.)), {
            let (owners, width) = (owners.clone(), width.clone());
            move |_, _| {
                let style = StyleRefinement::default().w(px(width.get())).h(px(80.));
                owners
                    .iter()
                    .map(|owner| owner.clone().cached(style.clone()).into_any_element())
                    .collect()
            }
        });
        cx.update(|cx| cx.set_reduce_motion(true));
        let this = Self {
            window,
            owners,
            width,
        };
        on(cx, window, |window, _| window.activate_window());
        this.settle(cx);
        this
    }

    /// Runs the frames that were asked for, and no other.
    fn settle(&self, cx: &mut TestAppContext) {
        cx.run_until_parked();
        for _ in 0..12 {
            if on(cx, self.window, |window, cx| window.simulate_next_frame(cx)) == 0 {
                return;
            }
            cx.run_until_parked();
        }
        panic!("the window keeps asking for frames");
    }

    fn send(&self, cx: &mut TestAppContext, event: impl gpui_kit::InputEvent) {
        on(cx, self.window, |window, cx| {
            window.dispatch_event(event.to_platform_input(), cx);
        });
        self.settle(cx);
    }

    fn hover(&self, cx: &mut TestAppContext, position: Point<Pixels>) {
        self.send(
            cx,
            MouseMoveEvent {
                position,
                pressed_button: None,
                modifiers: Default::default(),
            },
        );
    }

    fn click(&self, cx: &mut TestAppContext, position: Point<Pixels>) {
        self.click_with(cx, MouseButton::Left, position);
    }

    fn click_with(&self, cx: &mut TestAppContext, button: MouseButton, position: Point<Pixels>) {
        self.click_count(cx, button, position, 1);
    }

    fn click_count(
        &self,
        cx: &mut TestAppContext,
        button: MouseButton,
        position: Point<Pixels>,
        click_count: usize,
    ) {
        self.hover(cx, position);
        self.send(
            cx,
            MouseDownEvent {
                button,
                position,
                modifiers: Default::default(),
                click_count,
                first_mouse: false,
            },
        );
        self.send(
            cx,
            MouseUpEvent {
                button,
                position,
                modifiers: Default::default(),
                click_count,
            },
        );
    }

    fn key(&self, cx: &mut TestAppContext, key: &'static str) {
        let keystroke = Keystroke::parse(key).unwrap();
        self.send(
            cx,
            KeyDownEvent {
                keystroke: keystroke.clone(),
                is_held: false,
                prefer_character_input: false,
            },
        );
        self.send(cx, KeyUpEvent { keystroke });
    }

    fn pick(&self, cx: &mut TestAppContext, strip: usize, id: &str, how: Pick) {
        let name = self.owners[strip].read_with(cx, |owner, _| owner.id);
        let button = on(cx, self.window, |window, _| {
            window.within(name).find(part::ALL_TABS).bounds().center()
        });
        self.click(cx, button);
        let item = on(cx, self.window, |window, _| {
            bounds_of(window, part::all_tabs_item(id)).center()
        });
        match how {
            Pick::Menu => self.click(cx, item),
            _ => {
                let ix = self.owners[strip].read_with(cx, |owner, _| {
                    owner.docs.iter().position(|doc| doc.id == id).unwrap()
                });
                self.key(cx, "home");
                for _ in 0..ix {
                    self.key(cx, "down");
                }
                self.key(cx, "enter");
            }
        }
        on(cx, self.window, |window, _| {
            assert!(
                window.try_find(menu_part::SURFACE).is_none(),
                "{how:?} leaves the menu open"
            );
        });
    }

    /// Calls `reveal` as an application does from a list of its own.
    fn reveal(&self, cx: &mut TestAppContext, strip: usize, id: &str) {
        let state = self.owners[strip].read_with(cx, |owner, _| owner.state.clone());
        state.update(cx, |state, cx| state.reveal(id, cx));
        self.settle(cx);
    }

    fn resize(&self, cx: &mut TestAppContext, width: f32) {
        self.width.set(width);
        on(cx, self.window, |window, _| window.refresh());
        self.settle(cx);
    }

    fn close(self, cx: &mut TestAppContext) {
        on(cx, self.window, |window, _| window.remove_window());
    }

    fn handle(&self, cx: &mut TestAppContext, strip: usize) -> ScrollHandle {
        self.owners[strip].read_with(cx, |owner, cx| owner.state.read(cx).scroll_handle().clone())
    }

    /// Scrolls a strip by the wheel to `offset`.
    fn scroll_to(&self, cx: &mut TestAppContext, strip: usize, offset: Pixels) {
        let handle = self.handle(cx, strip);
        self.send(
            cx,
            ScrollEvent {
                position: handle.bounds().center(),
                delta: ScrollDelta::Pixels(point(offset - handle.offset().x, px(0.))),
                ..Default::default()
            },
        );
        assert!((handle.offset().x - offset).abs() < px(0.1));
    }

    /// The box of a tab, and of the list it scrolls in.
    fn boxes(
        &self,
        cx: &mut TestAppContext,
        strip: usize,
        id: &str,
    ) -> (gpui_kit::Bounds<Pixels>, gpui_kit::Bounds<Pixels>) {
        let name = self.owners[strip].read_with(cx, |owner, _| owner.id);
        on(cx, self.window, |window, _| {
            let strip = window.within(name);
            (
                strip.find(part::tab(id)).bounds(),
                strip.find(part::LIST).bounds(),
            )
        })
    }

    fn shows(&self, cx: &mut TestAppContext, strip: usize, id: &str) -> bool {
        let (tab, list) = self.boxes(cx, strip, id);
        tab.left() >= list.left() - px(0.5) && tab.right() <= list.right() + px(0.5)
    }
}

fn twelve_docs() -> Vec<Doc> {
    (0..12)
        .map(|ix| Doc::new(&format!("t{ix}"), &format!("Project {ix}")))
        .collect()
}

/// Where a test scrolls the strip to before it picks "t5".
const PLACES: [&str; 6] = [
    "at the start",
    "at the end",
    "cut at the left",
    "cut at the right",
    "flush left",
    "flush right",
];

/// The offset for a place, from the boxes of "t5" and its list.
fn place(strips: &Owned, cx: &mut TestAppContext, strip: usize, place: &str) -> Pixels {
    let handle = strips.handle(cx, strip);
    let (tab, list) = strips.boxes(cx, strip, "t5");
    let left = handle.offset().x + list.left() - tab.left();
    let right = handle.offset().x + list.right() - tab.right();
    match place {
        "at the start" => px(0.),
        "at the end" => -handle.max_offset().x,
        "cut at the left" => left - px(20.),
        "cut at the right" => right + px(20.),
        "flush left" => left,
        "flush right" => right,
        _ => unreachable!(),
    }
}

/// Every place and way, for one strip. Returns what went wrong.
fn try_places(cx: &mut TestAppContext, strips: &Owned, strip: usize, case: &str) -> Vec<String> {
    let mut wrong = Vec::new();
    for name in PLACES {
        for how in [Pick::Menu, Pick::MenuKeyboard] {
            let to = place(strips, cx, strip, name);
            strips.scroll_to(cx, strip, to);
            let case = format!("{case}, {name}, {how:?}");
            let in_view = name.starts_with("flush");
            assert_eq!(strips.shows(cx, strip, "t5"), in_view, "{case}: before");
            let handle = strips.handle(cx, strip);
            let before = handle.offset().x;
            strips.owners[strip].update(cx, |owner, _| owner.chosen.clear());
            strips.pick(cx, strip, "t5", how);
            if !strips.shows(cx, strip, "t5") {
                wrong.push(format!("{case}: out of view"));
            }
            if in_view && handle.offset().x != before {
                wrong.push(format!(
                    "{case}: moved {before:?} to {:?}",
                    handle.offset().x
                ));
            }
            let chosen = strips.owners[strip].read_with(cx, |owner, _| owner.chosen.clone());
            if chosen != ["t5"] {
                wrong.push(format!("{case}: reported {chosen:?}"));
            }
        }
    }
    wrong
}

type Look = (&'static str, f32, fn(DocumentTabs) -> DocumentTabs);

const LOOKS: [Look; 4] = [
    ("Connected", 470., |s| s),
    ("Connected Small", 470., |s| s.with_size(FluentSize::Small)),
    ("Underline", 470., |s| {
        s.with_appearance(DocumentTabsAppearance::Underline)
    }),
    ("title bar", 470., |s| {
        s.in_title_bar().on_new_tab(|_, _, _| {})
    }),
];

#[gpui_kit::test]
fn choosing_the_selected_tab_in_the_menu_brings_it_back(cx: &mut TestAppContext) {
    let mut wrong = Vec::new();
    for rtl in [false, true] {
        for scale in [1., 2.] {
            for (look, width, configure) in LOOKS {
                set_rtl(cx, rtl);
                let strips = Owned::new(cx, &["one"], width, &twelve_docs(), "t5", configure);
                scale_text(cx, scale);
                strips.settle(cx);
                for follows in [true, false] {
                    strips.owners[0].update(cx, |owner, _| owner.follows = follows);
                    let case = format!("{look}, rtl {rtl}, {scale}x text, follows {follows}");
                    wrong.extend(try_places(cx, &strips, 0, &case));
                }
                scale_text(cx, 1.);
                on(cx, strips.window, |window, _| window.remove_window());
            }
        }
    }
    assert!(wrong.is_empty(), "{} wrong: {wrong:#?}", wrong.len());
}

#[gpui_kit::test]
fn choosing_the_selected_tab_by_keyboard_brings_it_back(cx: &mut TestAppContext) {
    let mut wrong = Vec::new();
    for rtl in [false, true] {
        for (selected, key) in [
            ("t5", "enter"),
            ("t5", "space"),
            ("t0", "home"),
            ("t11", "end"),
            ("t5", "action"),
        ] {
            for focused in [true, false] {
                if !focused && key != "action" {
                    continue;
                }
                set_rtl(cx, rtl);
                let strips = Owned::new(cx, &["one"], 470., &twelve_docs(), selected, |s| s);
                let case = format!("rtl {rtl}, {key}, tab focused {focused}");
                on(cx, strips.window, |window, cx| {
                    let state = strips.owners[0].read(cx).state.clone();
                    if focused {
                        state.focus_handle(cx).focus(window, cx);
                    } else {
                        window.find(part::ALL_TABS);
                    }
                });
                strips.settle(cx);
                if !focused {
                    // Leaves the focus on the strip's own button.
                    let button = on(cx, strips.window, |window, _| {
                        bounds_of(window, part::ALL_TABS).center()
                    });
                    strips.click(cx, button);
                    strips.key(cx, "escape");
                }
                let max = strips.handle(cx, 0).max_offset().x;
                let away = if (selected == "t11") != rtl {
                    px(0.)
                } else {
                    -max
                };
                strips.scroll_to(cx, 0, away);
                assert!(!strips.shows(cx, 0, selected), "{case}: before");
                if key == "action" {
                    on(cx, strips.window, |window, cx| {
                        window.dispatch_action(Box::new(ActivateTab(5)), cx)
                    });
                    strips.settle(cx);
                } else {
                    strips.key(cx, key);
                }
                if !strips.shows(cx, 0, selected) {
                    wrong.push(format!("{case}: out of view"));
                }
                let chosen = strips.owners[0].read_with(cx, |owner, _| owner.chosen.clone());
                if chosen != [selected] {
                    wrong.push(format!("{case}: reported {chosen:?}"));
                }
                on(cx, strips.window, |window, _| window.remove_window());
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[gpui_kit::test]
fn clicking_the_selected_tab_where_it_is_cut_shows_it_whole(cx: &mut TestAppContext) {
    let mut wrong = Vec::new();
    for rtl in [false, true] {
        for name in [
            "cut at the left",
            "cut at the right",
            "flush left",
            "flush right",
        ] {
            set_rtl(cx, rtl);
            let strips = Owned::new(cx, &["one"], 470., &twelve_docs(), "t5", |s| s);
            let to = place(&strips, cx, 0, name);
            strips.scroll_to(cx, 0, to);
            let (tab, _) = strips.boxes(cx, 0, "t5");
            strips.click(cx, tab.center());
            if !strips.shows(cx, 0, "t5") {
                wrong.push(format!("rtl {rtl}, {name}: out of view"));
            }
            let after = strips.handle(cx, 0).offset().x;
            if name.starts_with("flush") && after != to {
                wrong.push(format!("rtl {rtl}, {name}: moved {to:?} to {after:?}"));
            }
            on(cx, strips.window, |window, _| window.remove_window());
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[gpui_kit::test]
fn choosing_another_tab_in_the_menu_shows_it(cx: &mut TestAppContext) {
    let mut wrong = Vec::new();
    for rtl in [false, true] {
        for follows in [true, false] {
            for (look, width, configure) in LOOKS {
                set_rtl(cx, rtl);
                let strips = Owned::new(cx, &["one"], width, &twelve_docs(), "t5", configure);
                strips.owners[0].update(cx, |owner, _| owner.follows = follows);
                for id in ["t11", "t0", "t6"] {
                    strips.pick(cx, 0, id, Pick::Menu);
                    if !strips.shows(cx, 0, id) {
                        wrong.push(format!("{look}, rtl {rtl}, follows {follows}: {id}"));
                    }
                }
                on(cx, strips.window, |window, _| window.remove_window());
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[gpui_kit::test]
fn a_tab_as_wide_as_the_room_between_the_arrows_is_shown_whole(cx: &mut TestAppContext) {
    let mut wrong = Vec::new();
    let docs: Vec<Doc> = twelve_docs()
        .into_iter()
        .map(|doc| Doc {
            title: LONG.into(),
            ..doc
        })
        .collect();
    for rtl in [false, true] {
        set_rtl(cx, rtl);
        let strips = Owned::new(cx, &["one"], 220., &docs, "t5", |s| s);
        for away in [
            "at the start",
            "at the end",
            "cut at the left",
            "cut at the right",
        ] {
            let to = place(&strips, cx, 0, away);
            strips.scroll_to(cx, 0, to);
            strips.pick(cx, 0, "t5", Pick::Menu);
            let (tab, list) = strips.boxes(cx, 0, "t5");
            if !strips.shows(cx, 0, "t5") {
                wrong.push(format!("rtl {rtl}, {away}: {tab:?} in {list:?}"));
            }
        }
        on(cx, strips.window, |window, _| window.remove_window());
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[gpui_kit::test]
fn a_choice_moves_only_its_own_strip(cx: &mut TestAppContext) {
    for rtl in [false, true] {
        set_rtl(cx, rtl);
        let strips = Owned::new(cx, &["one", "two"], 470., &twelve_docs(), "t5", |s| s);
        for strip in [0, 1] {
            strips.scroll_to(cx, strip, px(0.));
        }
        strips.pick(cx, 1, "t5", Pick::Menu);
        assert!(strips.shows(cx, 1, "t5"), "rtl {rtl}");
        assert!(!strips.shows(cx, 0, "t5"), "rtl {rtl}");
        assert_eq!(strips.handle(cx, 0).offset().x, px(0.));
        on(cx, strips.window, |window, _| window.remove_window());
    }
}

#[gpui_kit::test]
fn the_last_of_two_choices_in_one_frame_is_shown(cx: &mut TestAppContext) {
    for rtl in [false, true] {
        set_rtl(cx, rtl);
        // The owner keeps "t5", so only the strip itself scrolls.
        let strips = Owned::new(cx, &["one"], 470., &twelve_docs(), "t5", |s| s);
        strips.owners[0].update(cx, |owner, _| owner.follows = false);
        on(cx, strips.window, |window, cx| {
            let state = strips.owners[0].read(cx).state.clone();
            state.focus_handle(cx).focus(window, cx);
        });
        strips.settle(cx);
        for ix in [11, 0] {
            on(cx, strips.window, |window, cx| {
                window.dispatch_action(Box::new(ActivateTab(ix)), cx);
                window.dispatch_action(Box::new(ActivateTab(5)), cx);
            });
            strips.settle(cx);
            assert!(strips.shows(cx, 0, "t5"), "rtl {rtl}, after {ix}");
        }
        // One that the owner does not select is shown by the keyboard too.
        on(cx, strips.window, |window, cx| {
            window.dispatch_action(Box::new(ActivateTab(11)), cx)
        });
        strips.settle(cx);
        assert!(strips.shows(cx, 0, "t11"), "rtl {rtl}");
        on(cx, strips.window, |window, _| window.remove_window());
    }
}

// --- Showing a tab from the application's own list ---------------------------

#[gpui_kit::test]
fn reveal_shows_a_tab_and_does_nothing_else(cx: &mut TestAppContext) {
    let mut wrong = Vec::new();
    for rtl in [false, true] {
        for scale in [1., 2.] {
            for (look, width, configure) in LOOKS {
                set_rtl(cx, rtl);
                let strips = Owned::new(cx, &["one"], width, &twelve_docs(), "t5", configure);
                scale_text(cx, scale);
                // The keyboard is on another tab than any that is shown.
                on(cx, strips.window, |window, cx| {
                    let state = strips.owners[0].read(cx).state.clone();
                    state.focus_handle(cx).focus(window, cx);
                });
                strips.settle(cx);
                let focus = on(cx, strips.window, |window, cx| window.focused(cx));
                assert!(focus.is_some());
                let case = format!("{look}, rtl {rtl}, {scale}x text");
                for name in PLACES {
                    let to = place(&strips, cx, 0, name);
                    strips.scroll_to(cx, 0, to);
                    strips.reveal(cx, 0, "t5");
                    if !strips.shows(cx, 0, "t5") {
                        wrong.push(format!("{case}, {name}: out of view"));
                    }
                    let after = strips.handle(cx, 0).offset().x;
                    if name.starts_with("flush") && after != to {
                        wrong.push(format!("{case}, {name}: moved {to:?} to {after:?}"));
                    }
                }
                for id in ["t11", "t0", "t7"] {
                    strips.reveal(cx, 0, id);
                    if !strips.shows(cx, 0, id) {
                        wrong.push(format!("{case}: {id} out of view"));
                    }
                }
                assert_eq!(
                    on(cx, strips.window, |window, cx| window.focused(cx)),
                    focus
                );
                strips.owners[0].read_with(cx, |owner, _| {
                    assert!(owner.chosen.is_empty(), "{case}: {:?}", owner.chosen);
                    assert_eq!(owner.active, "t5", "{case}");
                });
                scale_text(cx, 1.);
                strips.close(cx);
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[gpui_kit::test]
fn reveal_waits_for_the_tab_to_be_laid_out(cx: &mut TestAppContext) {
    let docs = twelve_docs();
    let mut wrong = Vec::new();
    for rtl in [false, true] {
        for id in ["t0", "t4", "t11"] {
            set_rtl(cx, rtl);
            // Before the strip is drawn at all.
            let strips = Owned::prepared(
                cx,
                &["one"],
                470.,
                &docs,
                "t5",
                |s| s,
                move |state, cx| state.reveal(id, cx),
            );
            if !strips.shows(cx, 0, id) {
                wrong.push(format!("rtl {rtl}, {id}: before the first draw"));
            }
            // In a pane that has no room yet.
            strips.reveal(cx, 0, "t6");
            strips.resize(cx, 0.);
            strips.reveal(cx, 0, id);
            strips.resize(cx, 470.);
            if !strips.shows(cx, 0, id) {
                wrong.push(format!("rtl {rtl}, {id}: in a closed pane"));
            }
            strips.close(cx);

            // With the tabs that make the strip overflow, before and after
            // the owner has them.
            for first in [true, false] {
                let few = [docs[5].clone(), docs[6].clone()];
                let strips = Owned::new(cx, &["one"], 470., &few, "t5", |s| s);
                strips.owners[0].update(cx, |owner, cx| {
                    let state = owner.state.clone();
                    if first {
                        state.update(cx, |state, cx| state.reveal(id, cx));
                    }
                    owner.docs = docs.clone();
                    cx.notify();
                    if !first {
                        state.update(cx, |state, cx| state.reveal(id, cx));
                    }
                });
                strips.settle(cx);
                if !strips.shows(cx, 0, id) {
                    wrong.push(format!("rtl {rtl}, {id}: added, asked first {first}"));
                }
                strips.close(cx);
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[gpui_kit::test]
fn reveal_forgets_a_tab_that_is_not_there(cx: &mut TestAppContext) {
    for rtl in [false, true] {
        set_rtl(cx, rtl);
        let strips = Owned::new(cx, &["one"], 470., &twelve_docs(), "t5", |s| s);
        let before = strips.handle(cx, 0).offset().x;
        strips.reveal(cx, 0, "later");
        assert_eq!(strips.handle(cx, 0).offset().x, before, "rtl {rtl}");
        strips.owners[0].update(cx, |owner, cx| {
            owner.docs.push(Doc::new("later", "Later"));
            cx.notify();
        });
        strips.settle(cx);
        assert!(!strips.shows(cx, 0, "later"), "rtl {rtl}");
        assert!(strips.shows(cx, 0, "t5"), "rtl {rtl}");
        strips.close(cx);
    }
}

#[gpui_kit::test]
fn what_the_user_does_after_a_reveal_wins(cx: &mut TestAppContext) {
    for rtl in [false, true] {
        set_rtl(cx, rtl);
        let strips = Owned::new(cx, &["one"], 470., &twelve_docs(), "t5", |s| s);
        let state = strips.owners[0].read_with(cx, |owner, _| owner.state.clone());
        // A choice in the same frame.
        on(cx, strips.window, |window, cx| {
            state.focus_handle(cx).focus(window, cx);
        });
        strips.settle(cx);
        on(cx, strips.window, |window, cx| {
            state.update(cx, |state, cx| state.reveal("t11", cx));
            window.dispatch_action(Box::new(ActivateTab(0)), cx);
        });
        strips.settle(cx);
        assert!(strips.shows(cx, 0, "t0"), "rtl {rtl}");
        // A scroll in a later one, also when the strip is drawn again.
        strips.reveal(cx, 0, "t11");
        assert!(strips.shows(cx, 0, "t11"), "rtl {rtl}");
        let max = strips.handle(cx, 0).max_offset().x;
        strips.scroll_to(cx, 0, if rtl { -max } else { px(0.) });
        strips.owners[0].update(cx, |_, cx| cx.notify());
        strips.settle(cx);
        assert!(!strips.shows(cx, 0, "t11"), "rtl {rtl}");
        strips.close(cx);
    }
}

#[gpui_kit::test]
fn one_press_or_click_selects_once(cx: &mut TestAppContext) {
    let mut wrong = Vec::new();
    for id in ["t5", "t6"] {
        for way in ["enter", "space", "held enter", "held space", "click"] {
            let strips = Owned::new(cx, &["one"], 1100., &twelve_docs(), "t5", |s| s);
            // An owner that keeps its selection, so that the focused tab need
            // not be the selected one.
            strips.owners[0].update(cx, |owner, _| owner.follows = false);
            strips.reveal(cx, 0, id);
            let (tab, _) = strips.boxes(cx, 0, id);
            strips.click(cx, tab.center());
            let chosen = |cx: &mut TestAppContext| {
                strips.owners[0].update(cx, |owner, _| std::mem::take(&mut owner.chosen))
            };
            assert_eq!(chosen(cx), [id]);
            if way == "click" {
                // What GPUI makes of a click by an assistive tool: a press
                // and a release on the tab, with no pointer moved to it.
                for down in [true, false] {
                    let (button, position) = (MouseButton::Left, tab.center());
                    let modifiers = Default::default();
                    if down {
                        strips.send(
                            cx,
                            MouseDownEvent {
                                button,
                                position,
                                modifiers,
                                click_count: 1,
                                first_mouse: false,
                            },
                        );
                    } else {
                        strips.send(
                            cx,
                            MouseUpEvent {
                                button,
                                position,
                                modifiers,
                                click_count: 1,
                            },
                        );
                    }
                }
            } else {
                let keystroke = Keystroke::parse(if way.ends_with("enter") {
                    "enter"
                } else {
                    "space"
                })
                .unwrap();
                let repeats = if way.starts_with("held") { 4 } else { 1 };
                for press in 0..repeats {
                    strips.send(
                        cx,
                        KeyDownEvent {
                            keystroke: keystroke.clone(),
                            is_held: press > 0,
                            prefer_character_input: false,
                        },
                    );
                }
                strips.send(cx, KeyUpEvent { keystroke });
            }
            let calls = chosen(cx);
            if calls != [id] {
                wrong.push(format!("{way} on {id}: {calls:?}"));
            }
            strips.close(cx);
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[gpui_kit::test]
fn enter_on_a_tab_is_not_also_its_parents(cx: &mut TestAppContext) {
    use gpui_kit::InteractiveElement as _;

    let heard = Rc::new(Cell::new(0));
    let state = cx.update(|cx| cx.new(DocumentTabsState::new));
    let window = mount(cx, SMALL_WINDOW, {
        let (heard, state) = (heard.clone(), state.clone());
        move |_, _| {
            let heard = heard.clone();
            vec![
                div()
                    .w(px(400.))
                    .on_key_down(move |_, _, _| heard.set(heard.get() + 1))
                    .child(
                        DocumentTabs::new("strip", &state)
                            .tabs(default_docs().iter().map(Doc::to_tab))
                            .selected_value("budget"),
                    )
                    .into_any_element(),
            ]
        }
    });
    settle(cx, window);
    on(cx, window, |window, cx| {
        state.focus_handle(cx).focus(window, cx);
        window.render_frame(cx);
        for key in ["enter", "space"] {
            press(window, key, cx);
        }
        assert_eq!(heard.get(), 0);
        press(window, "x", cx);
        assert_eq!(heard.get(), 1);
    });
}

#[gpui_kit::test]
fn reveal_tracks_its_tab_by_id_when_tabs_change_while_collapsed(cx: &mut TestAppContext) {
    for rtl in [false, true] {
        set_rtl(cx, rtl);
        // Closing earlier tabs while collapsed shifts the revealed tab's index.
        let strips = Owned::new(cx, &["one"], 470., &twelve_docs(), "t11", |s| s);
        strips.reveal(cx, 0, "t11");
        strips.resize(cx, 0.);
        strips.reveal(cx, 0, "t6");
        strips.owners[0].update(cx, |owner, cx| {
            owner.docs.drain(0..5);
            cx.notify();
        });
        strips.settle(cx);
        strips.resize(cx, 470.);
        assert!(strips.shows(cx, 0, "t6"), "rtl {rtl}: shifted tab");
        strips.close(cx);

        // Replacing the revealed tab with another at the same index while
        // collapsed must forget the closed tab instead of revealing the new one.
        let strips = Owned::new(cx, &["one"], 470., &twelve_docs(), "t5", |s| s);
        strips.reveal(cx, 0, "t0");
        strips.resize(cx, 0.);
        strips.reveal(cx, 0, "t11");
        strips.owners[0].update(cx, |owner, cx| {
            owner.docs.pop();
            owner.docs.push(Doc::new("t12", "Project 12"));
            cx.notify();
        });
        strips.settle(cx);
        strips.resize(cx, 470.);
        assert!(!strips.shows(cx, 0, "t12"), "rtl {rtl}: replacement tab");
        strips.close(cx);
    }
}

#[gpui_kit::test]
fn picking_a_new_selection_flush_with_the_edge_does_not_shift_it(cx: &mut TestAppContext) {
    for rtl in [false, true] {
        for with_reveal in [false, true] {
            set_rtl(cx, rtl);
            // "t11" sits after "t5" in reading order so unselecting it does
            // not shift "t5"'s leading edge.
            let strips = Owned::new(cx, &["one"], 470., &twelve_docs(), "t11", |s| s);
            let edge = if rtl { "flush right" } else { "flush left" };
            let to = place(&strips, cx, 0, edge);
            strips.scroll_to(cx, 0, to);
            assert!(strips.shows(cx, 0, "t5"), "rtl {rtl}: before");
            strips.owners[0].update(cx, |owner, cx| {
                owner.active = "t5".into();
                if with_reveal {
                    owner.state.update(cx, |state, cx| state.reveal("t5", cx));
                }
                cx.notify();
            });
            strips.settle(cx);
            assert_eq!(
                strips.handle(cx, 0).offset().x,
                to,
                "rtl {rtl}, with_reveal {with_reveal}: shifted by separator"
            );
            strips.close(cx);
        }
    }
}

#[gpui_kit::test]
fn reveal_handles_two_calls_resize_wide_tab_stale_view_and_callbacks(cx: &mut TestAppContext) {
    use fluent_components::Menu;

    // Two calls in one frame (last wins) and a resize in the same frame.
    for rtl in [false, true] {
        set_rtl(cx, rtl);
        let strips = Owned::new(cx, &["one"], 470., &twelve_docs(), "t5", |s| s);
        let state = strips.owners[0].read_with(cx, |owner, _| owner.state.clone());
        state.update(cx, |state, cx| {
            state.reveal("t0", cx);
            state.reveal("t11", cx);
        });
        strips.settle(cx);
        assert!(
            strips.shows(cx, 0, "t11"),
            "rtl {rtl}: two calls in one frame"
        );

        strips.width.set(220.);
        on(cx, strips.window, |window, _| window.refresh());
        state.update(cx, |state, cx| state.reveal("t0", cx));
        strips.settle(cx);
        assert!(strips.shows(cx, 0, "t0"), "rtl {rtl}: resize in same frame");
        strips.close(cx);
    }

    // A tab wider than the strip aligns its leading edge and does not shift when
    // revealed again.
    let long_docs: Vec<Doc> = twelve_docs()
        .into_iter()
        .map(|doc| Doc {
            title: LONG.into(),
            ..doc
        })
        .collect();
    for rtl in [false, true] {
        set_rtl(cx, rtl);
        let strips = Owned::new(cx, &["one"], 120., &long_docs, "t0", |s| s);
        scale_text(cx, 2.);
        strips.settle(cx);
        strips.reveal(cx, 0, "t5");
        let (tab, list) = strips.boxes(cx, 0, "t5");
        assert!(
            tab.size.width > list.size.width,
            "rtl {rtl}: expected tab wider than list ({tab:?} vs {list:?})"
        );
        if rtl {
            assert!(
                (tab.right() - list.right()).abs() <= px(0.5),
                "rtl: leading edge {tab:?} in {list:?}"
            );
        } else {
            assert!(
                (tab.left() - list.left()).abs() <= px(0.5),
                "ltr: leading edge {tab:?} in {list:?}"
            );
        }
        let settled = strips.handle(cx, 0).offset().x;
        strips.reveal(cx, 0, "t5");
        assert_eq!(strips.handle(cx, 0).offset().x, settled, "rtl {rtl}");
        scale_text(cx, 1.);
        strips.close(cx);
    }
    set_rtl(cx, false);

    // Calling reveal after the view that last drew the strip is dropped (stale
    // view id) does not panic and takes effect when a new view mounts the state.
    {
        struct StripView {
            state: Entity<DocumentTabsState>,
            docs: Vec<Doc>,
        }
        impl Render for StripView {
            fn render(
                &mut self,
                _: &mut Window,
                _: &mut Context<Self>,
            ) -> impl gpui_kit::IntoElement {
                DocumentTabs::new("reused", &self.state)
                    .tabs(self.docs.iter().map(Doc::to_tab))
                    .selected_value("t0")
            }
        }

        let state = cx.new(DocumentTabsState::new);
        let docs = twelve_docs();
        let first = cx.new(|_| StripView {
            state: state.clone(),
            docs: docs.clone(),
        });
        let slot: Rc<RefCell<Option<Entity<StripView>>>> = Rc::new(RefCell::new(Some(first)));
        let window = mount(cx, size(px(800.), px(400.)), {
            let slot = slot.clone();
            move |_, _| {
                let style = StyleRefinement::default().w(px(470.)).h(px(80.));
                slot.borrow()
                    .as_ref()
                    .map(|view| view.clone().cached(style).into_any_element())
                    .into_iter()
                    .collect()
            }
        });
        settle(cx, window);

        // Unmount and drop the first view, then reveal while no strip is mounted.
        slot.borrow_mut().take();
        on(cx, window, |window, cx| window.render_frame(cx));
        cx.run_until_parked();
        state.update(cx, |s, cx| s.reveal("t11", cx));
        cx.run_until_parked();

        // Mount a new view with the same state: the pending reveal must land.
        let second = cx.new(|_| StripView {
            state: state.clone(),
            docs,
        });
        *slot.borrow_mut() = Some(second);
        on(cx, window, |window, cx| window.render_frame(cx));
        settle(cx, window);
        on(cx, window, |window, _| {
            let tab = window.find(part::tab("t11")).bounds();
            let list = window.find(part::LIST).bounds();
            assert!(tab.left() >= list.left() - px(0.5) && tab.right() <= list.right() + px(0.5));
        });
        on(cx, window, |window, _| window.remove_window());
    }

    // Calling reveal inside on_select and inside a MenuItem::on_click callback
    // must not panic on re-entrant borrows.
    {
        struct AppWithMenu {
            state: Entity<DocumentTabsState>,
            docs: Vec<Doc>,
            active: SharedString,
        }
        impl Render for AppWithMenu {
            fn render(
                &mut self,
                _: &mut Window,
                cx: &mut Context<Self>,
            ) -> impl gpui_kit::IntoElement {
                let mut list = MenuList::new();
                for doc in &self.docs {
                    let id = doc.id.clone();
                    list = list.entry(
                        MenuItem::new(
                            SharedString::from(format!("app-open-{id}")),
                            doc.title.clone(),
                        )
                        .persist_on_click(false)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.active = id.clone();
                            this.state.update(cx, |s, cx| s.reveal(&id, cx));
                            cx.notify();
                        })),
                    );
                }
                div()
                    .flex()
                    .w(px(560.))
                    .child(
                        DocumentTabs::new("cb-strip", &self.state)
                            .flex_1()
                            .tabs(self.docs.iter().map(Doc::to_tab))
                            .selected_value(self.active.clone())
                            .on_select(cx.listener(|this, id: &SharedString, _, cx| {
                                this.active = id.clone();
                                this.state.update(cx, |s, cx| s.reveal("t11", cx));
                                cx.notify();
                            })),
                    )
                    .child(
                        Menu::new("app-open-menu")
                            .trigger(Button::new("app-open-trigger").label("Open"))
                            .list(list),
                    )
            }
        }

        let view = cx.new(|cx| AppWithMenu {
            state: cx.new(DocumentTabsState::new),
            docs: twelve_docs(),
            active: "t0".into(),
        });
        let window = mount(cx, size(px(800.), px(600.)), {
            let view = view.clone();
            move |_, _| vec![view.clone().into_any_element()]
        });
        on(cx, window, |window, _| window.activate_window());
        settle(cx, window);

        // Trigger on_select via click -> calls reveal("t11") inside on_select.
        on(cx, window, |window, cx| window.click(part::tab("t1"), cx));
        settle(cx, window);
        on(cx, window, |window, _| {
            let tab = window.find(part::tab("t11")).bounds();
            let list = window.find(part::LIST).bounds();
            assert!(tab.left() >= list.left() - px(0.5) && tab.right() <= list.right() + px(0.5));
        });

        // Open the app's own menu and pick "t0" -> calls reveal("t0") inside menu callback.
        on(cx, window, |window, cx| {
            window.click("app-open-trigger", cx)
        });
        settle(cx, window);
        on(cx, window, |window, cx| window.click("app-open-t0", cx));
        settle(cx, window);
        on(cx, window, |window, _| {
            let tab = window.find(part::tab("t0")).bounds();
            let list = window.find(part::LIST).bounds();
            assert!(tab.left() >= list.left() - px(0.5) && tab.right() <= list.right() + px(0.5));
        });
        on(cx, window, |window, _| window.remove_window());
    }
}

#[gpui_kit::test]
fn keyboard_activation_edge_cases_match_other_controls(cx: &mut TestAppContext) {
    use fluent_components::Dialog;
    use gpui_kit::InteractiveElement as _;
    use gpui_kit::base::DialogHandle;

    // 1. Key pressed on a tab, then focus moves before release -> no select.
    for key in ["enter", "space"] {
        let strips = Owned::new(cx, &["one"], 1100., &twelve_docs(), "t5", |s| s);
        let state = strips.owners[0].read_with(cx, |owner, _| owner.state.clone());
        on(cx, strips.window, |window, cx| {
            state.focus_handle(cx).focus(window, cx);
        });
        strips.settle(cx);
        let keystroke = Keystroke::parse(key).unwrap();
        strips.send(
            cx,
            KeyDownEvent {
                keystroke: keystroke.clone(),
                is_held: false,
                prefer_character_input: false,
            },
        );
        on(cx, strips.window, |window, cx| window.blur(cx));
        strips.settle(cx);
        strips.send(cx, KeyUpEvent { keystroke });
        let chosen = strips.owners[0].read_with(cx, |owner, _| owner.chosen.clone());
        assert!(chosen.is_empty(), "{key} after blur selected {chosen:?}");
        strips.close(cx);
    }

    // 2. Key pressed on a tab, then the tab closes before release -> no select.
    {
        let strips = Owned::new(cx, &["one"], 1100., &twelve_docs(), "t5", |s| s);
        let state = strips.owners[0].read_with(cx, |owner, _| owner.state.clone());
        on(cx, strips.window, |window, cx| {
            state.focus_handle(cx).focus(window, cx);
        });
        strips.settle(cx);
        let keystroke = Keystroke::parse("enter").unwrap();
        strips.send(
            cx,
            KeyDownEvent {
                keystroke: keystroke.clone(),
                is_held: false,
                prefer_character_input: false,
            },
        );
        strips.owners[0].update(cx, |owner, cx| {
            owner.docs.retain(|doc| doc.id != "t5");
            cx.notify();
        });
        strips.settle(cx);
        strips.send(cx, KeyUpEvent { keystroke });
        let chosen = strips.owners[0].read_with(cx, |owner, _| owner.chosen.clone());
        assert!(
            chosen.is_empty(),
            "enter after tab closed selected {chosen:?}"
        );
        strips.close(cx);
    }

    // 3. Key pressed elsewhere (which focuses the tab) and released on the tab,
    // plus modified Enter/Space propagating without selecting.
    {
        let state = cx.update(|cx| cx.new(DocumentTabsState::new));
        let other = cx.update(|cx| cx.focus_handle());
        let selected: Rc<RefCell<Vec<SharedString>>> = Rc::default();
        let parent_keys: Rc<RefCell<Vec<String>>> = Rc::default();
        let window = mount(cx, SMALL_WINDOW, {
            let (state, other, selected, parent_keys) = (
                state.clone(),
                other.clone(),
                selected.clone(),
                parent_keys.clone(),
            );
            move |_, _| {
                let state_for_btn = state.clone();
                let selected = selected.clone();
                let parent_keys = parent_keys.clone();
                vec![
                    div()
                        .w(px(400.))
                        .on_key_down(move |event: &KeyDownEvent, _, _| {
                            parent_keys.borrow_mut().push(event.keystroke.key.clone());
                        })
                        .child(
                            div()
                                .id("other")
                                .track_focus(&other)
                                .on_key_down(move |event: &KeyDownEvent, window, cx| {
                                    if event.keystroke.key == "enter" {
                                        state_for_btn.focus_handle(cx).focus(window, cx);
                                        cx.stop_propagation();
                                    }
                                })
                                .child("Other"),
                        )
                        .child(
                            DocumentTabs::new("strip", &state)
                                .tabs(default_docs().iter().map(Doc::to_tab))
                                .selected_value("budget")
                                .on_select(move |id, _, _| selected.borrow_mut().push(id.clone())),
                        )
                        .into_any_element(),
                ]
            }
        });
        on(cx, window, |window, _| window.activate_window());
        settle(cx, window);

        // Press Enter on `other` (which moves focus to the tab), then release.
        on(cx, window, |window, cx| {
            other.focus(window, cx);
            window.render_frame(cx);
            let keystroke = Keystroke::parse("enter").unwrap();
            window.dispatch_event(
                KeyDownEvent {
                    keystroke: keystroke.clone(),
                    is_held: false,
                    prefer_character_input: false,
                }
                .to_platform_input(),
                cx,
            );
            window.render_frame(cx);
            window.dispatch_event(KeyUpEvent { keystroke }.to_platform_input(), cx);
            window.render_frame(cx);
        });
        assert!(selected.borrow().is_empty());

        // Modified Enter and Space do not select and still reach the parent.
        on(cx, window, |window, cx| {
            for stroke in ["ctrl-enter", "shift-enter", "alt-space"] {
                let keystroke = Keystroke::parse(stroke).unwrap();
                window.dispatch_event(
                    KeyDownEvent {
                        keystroke: keystroke.clone(),
                        is_held: false,
                        prefer_character_input: false,
                    }
                    .to_platform_input(),
                    cx,
                );
                window.dispatch_event(KeyUpEvent { keystroke }.to_platform_input(), cx);
            }
        });
        assert!(selected.borrow().is_empty());
        assert_eq!(*parent_keys.borrow(), ["enter", "enter", "space"]);
        on(cx, window, |window, _| window.remove_window());
    }

    // 4. Inside a Dialog with a default button, Enter on a focused tab chooses
    // the tab once and does not fire the dialog's default button.
    {
        let dialog = DialogHandle::new(true);
        let state = cx.update(|cx| cx.new(DocumentTabsState::new));
        let selected: Rc<RefCell<Vec<SharedString>>> = Rc::default();
        let default_clicks = Rc::new(Cell::new(0usize));
        let window = mount(cx, SMALL_WINDOW, {
            let (dialog, state, selected, default_clicks) = (
                dialog.clone(),
                state.clone(),
                selected.clone(),
                default_clicks.clone(),
            );
            move |_, _| {
                let selected = selected.clone();
                let default_clicks = default_clicks.clone();
                vec![
                    Dialog::new("dlg", &dialog)
                        .title("Documents")
                        .child(
                            DocumentTabs::new("dlg-strip", &state)
                                .tabs(default_docs().iter().map(Doc::to_tab))
                                .selected_value("budget")
                                .on_select(move |id, _, _| selected.borrow_mut().push(id.clone())),
                        )
                        .default_action(Button::new("dlg-save").primary().label("Save").on_click(
                            move |_, _, _| {
                                default_clicks.set(default_clicks.get() + 1);
                            },
                        ))
                        .into_any_element(),
                ]
            }
        });
        on(cx, window, |window, _| window.activate_window());
        on(cx, window, |window, cx| dialog.open(window, cx));
        settle(cx, window);
        on(cx, window, |window, cx| {
            state.focus_handle(cx).focus(window, cx);
            window.render_frame(cx);
            press(window, "enter", cx);
        });
        assert_eq!(*selected.borrow(), ["budget"]);
        assert_eq!(default_clicks.get(), 0);
        on(cx, window, |window, _| window.remove_window());
    }
}

// --- Status icons and unsaved dots -------------------------------------------

const SCALES: [f32; 5] = [1., 1.25, 1.5, 1.75, 2.];

/// Four tabs of one title, each with another trailing part: a close button,
/// an unsaved dot (a close button too on an Underline strip), none and a pin,
/// which comes first.
fn four_kinds() -> Vec<Doc> {
    let doc = |id| Doc::new(id, "Q3 budget");
    vec![
        doc("close"),
        Doc {
            modified: true,
            ..doc("dot")
        },
        Doc {
            closable: false,
            ..doc("none")
        },
        Doc {
            pinned: true,
            ..doc("pin")
        },
    ]
}

/// Two strips of the same tabs, one above the other. Only the second has the
/// options under test, so whatever differs is theirs.
struct Pair {
    window: AnyWindowHandle,
    active: Rc<RefCell<SharedString>>,
}

impl Pair {
    fn mount(
        cx: &mut TestAppContext,
        docs: Vec<Doc>,
        marked: Vec<Doc>,
        active: &str,
        configure: impl Fn(DocumentTabs) -> DocumentTabs + 'static,
    ) -> Self {
        let states = [(); 2].map(|_| cx.update(|cx| cx.new(DocumentTabsState::new)));
        let active = Rc::new(RefCell::new(SharedString::from(active.to_owned())));
        let window = mount(cx, size(px(1400.), px(300.)), {
            let active = active.clone();
            move |_, _| {
                [("plain", &docs), ("marked", &marked)]
                    .into_iter()
                    .zip(&states)
                    .map(|((id, docs), state)| {
                        let active_sel = active.clone();
                        configure(
                            DocumentTabs::new(id, state)
                                .tabs(docs.iter().map(Doc::to_tab))
                                .selected_value(active.borrow().clone())
                                .on_select(move |id, _, _| *active_sel.borrow_mut() = id.clone())
                                .on_close(|_, _, _| {}),
                        )
                        .into_any_element()
                    })
                    .collect()
            }
        });
        settle(cx, window);
        Self { window, active }
    }

    fn select(&self, window: &mut Window, id: &str, cx: &mut App) {
        *self.active.borrow_mut() = id.to_owned().into();
        window.render_frame(cx);
        window.render_frame(cx);
    }

    fn tab(window: &mut Window, strip: &'static str, id: &str) -> gpui_kit::Bounds<Pixels> {
        window.within(strip).find(part::tab(id)).bounds()
    }
}

const BOTH: [DocumentTabsAppearance; 2] = [
    DocumentTabsAppearance::Connected,
    DocumentTabsAppearance::Underline,
];

/// The status icon follows the title and comes before the pin, dot or close
/// button. It is 16px like the leading icon and centred like it.
#[gpui_kit::test]
fn a_status_icon_sits_between_the_title_and_the_trailing_part(cx: &mut TestAppContext) {
    for appearance in BOTH {
        for (tier, gap) in [(FluentSize::Medium, 6.), (FluentSize::Small, 4.)] {
            for (rtl, text_scale) in [(false, 1.), (true, 1.), (false, 2.)] {
                set_rtl(cx, rtl);
                scale_text(cx, text_scale);
                let marked = four_kinds()
                    .into_iter()
                    .map(|doc| Doc {
                        status: Some("Read-only"),
                        ..doc
                    })
                    .collect();
                let pair = Pair::mount(cx, four_kinds(), marked, "close", move |s| {
                    s.with_appearance(appearance).with_size(tier)
                });
                on(cx, pair.window, |window, cx| {
                    for scale in SCALES {
                        window.set_scale_factor(scale);
                        for selected in ["close", "none"] {
                            pair.select(window, selected, cx);
                            for id in ["close", "dot", "none", "pin"] {
                                let case = format!(
                                    "{appearance:?} {tier:?} rtl {rtl} text {text_scale} \
                                     {scale}x: {id} with {selected} selected"
                                );
                                let glyph = window.pixel_snap(px(16.));
                                let mut strip = window.within("marked");
                                let tab = strip.within(part::tab(id));
                                let icon = tab.find(part::ICON).bounds();
                                let title = tab.find(part::TITLE).bounds();
                                let status = tab.find(part::STATUS_ICON).bounds();
                                assert_eq!(status.size, icon.size, "{case}");
                                assert_eq!(status.top(), icon.top(), "{case}");
                                assert_eq!(status.size.width, glyph, "{case}");
                                assert_eq!(
                                    tab.find("status-glyph").bounds().size.width,
                                    glyph,
                                    "{case}"
                                );
                                let after = |first: gpui_kit::Bounds<Pixels>,
                                             second: gpui_kit::Bounds<Pixels>| {
                                    if rtl {
                                        first.left() - second.right()
                                    } else {
                                        second.left() - first.right()
                                    }
                                };
                                let near =
                                    |a: Pixels, b: f32| (a - px(b)).abs() <= px(1.01 / scale);
                                assert!(
                                    near(after(title, status), gap),
                                    "{case}: {title:?} {status:?}"
                                );
                                let trailing = match id {
                                    "close" => Some(part::close(id)),
                                    "dot" if appearance == DocumentTabsAppearance::Connected => {
                                        Some(part::unsaved(id))
                                    }
                                    "dot" => Some(part::close(id)),
                                    "pin" => Some(part::pin(id)),
                                    _ => None,
                                };
                                if let Some(trailing) = trailing {
                                    let trailing = tab.find(trailing).bounds();
                                    assert!(
                                        near(after(status, trailing), gap),
                                        "{case}: {status:?} {trailing:?}"
                                    );
                                }
                                // The tab grows by the icon and its gap where
                                // neither tab is at the 100px least width.
                                let plain = Pair::tab(window, "plain", id);
                                let wider = tab_width(window, id) - plain.size.width;
                                if plain.size.width > px(100.) {
                                    assert!(near(wider, 16. + gap), "{case}: {wider:?}");
                                }
                                assert_eq!(
                                    Pair::tab(window, "marked", id).size.height,
                                    plain.size.height,
                                    "{case}"
                                );
                            }
                        }
                    }
                });
            }
        }
    }
}

fn tab_width(window: &mut Window, id: &str) -> Pixels {
    Pair::tab(window, "marked", id).size.width
}

/// Room runs out for the title first: both icons and the close button stay
/// whole inside their tab, alone in the strip or not.
#[gpui_kit::test]
fn a_narrow_tab_keeps_its_status_icon_whole(cx: &mut TestAppContext) {
    let doc = |id: &str| Doc {
        status: Some("Read-only"),
        ..Doc::new(id, LONG)
    };
    for appearance in BOTH {
        for (tier, gap) in [(FluentSize::Medium, 6.), (FluentSize::Small, 4.)] {
            for docs in [vec![doc("a")], vec![doc("a"), doc("b"), doc("c")]] {
                for rtl in [false, true] {
                    set_rtl(cx, rtl);
                    let count = docs.len();
                    let configure =
                        move |s: DocumentTabs| s.with_appearance(appearance).with_size(tier);
                    let strip = mount_boxed(cx, px(900.), docs.clone(), "a", configure);
                    let bare = docs
                        .iter()
                        .cloned()
                        .map(|doc| Doc {
                            status: None,
                            ..doc
                        })
                        .collect();
                    let plain = mount_boxed(cx, px(900.), bare, "a", configure);
                    for width in [300., 160., 120., 40.] {
                        strip.resize(cx, width);
                        plain.resize(cx, width);
                        let case =
                            format!("{appearance:?} {tier:?} rtl {rtl} {count} tabs {width}px");
                        let widths = on(cx, strip.window, |window, _| {
                            for id in ["a", "b", "c"].into_iter().take(count) {
                                let tab = bounds_of(window, part::tab(id));
                                let within = window.within(part::tab(id));
                                let mut row = [
                                    within.find(part::ICON).bounds(),
                                    within.find(part::TITLE).bounds(),
                                    within.find(part::STATUS_ICON).bounds(),
                                    within.find(part::close(id)).bounds(),
                                ];
                                assert_eq!(row[0].size.width, px(16.), "{case}");
                                assert_eq!(row[2].size.width, px(16.), "{case}");
                                if rtl {
                                    row.reverse();
                                }
                                assert!(
                                    tab.left() <= row[0].left() && row[3].right() <= tab.right(),
                                    "{case}: {row:?} leaves {tab:?}"
                                );
                                for pair in row.windows(2) {
                                    assert!(
                                        pair[0].right() <= pair[1].left(),
                                        "{case}: {pair:?} overlap"
                                    );
                                }
                            }
                            bounds_of(window, part::tab("a")).size.width
                        });
                        if width == 40. {
                            let bare = on(cx, plain.window, |window, _| {
                                bounds_of(window, part::tab("a")).size.width
                            });
                            assert_eq!(widths - bare, px(16. + gap), "{case}");
                        }
                    }
                }
            }
        }
    }
}

/// One ordinary tab beside compact pins decides whether the scroll buttons can
/// go again, and its status icon counts in that.
#[gpui_kit::test]
fn a_status_icon_counts_when_a_strip_widens_again(cx: &mut TestAppContext) {
    let compact = Doc {
        pinned: true,
        compact: true,
        status: Some("Read-only"),
        ..Doc::new("pin", "Pinned")
    };
    let docs = vec![
        compact,
        Doc {
            status: Some("Read-only"),
            ..Doc::new("b", "Holiday photos")
        },
    ];
    for appearance in BOTH {
        for tier in [FluentSize::Medium, FluentSize::Small] {
            let configure = move |s: DocumentTabs| s.with_appearance(appearance).with_size(tier);
            let used = mount_boxed(cx, px(90.), docs.clone(), "b", configure);
            for width in (150..=320).step_by(10) {
                used.resize(cx, 70.);
                used.resize(cx, width as f32);
                let fresh = mount_boxed(cx, px(width as f32), docs.clone(), "b", configure);
                assert_eq!(
                    used.look(cx),
                    fresh.look(cx),
                    "{appearance:?} {tier:?}: {width}px after being narrow"
                );
                on(cx, fresh.window, |window, _| window.remove_window());
            }
        }
    }
}

/// A compact pinned tab has room for one glyph. It stays a square, and says
/// what the icon would have.
#[gpui_kit::test]
fn a_compact_tab_announces_its_status_without_drawing_it(cx: &mut TestAppContext) {
    let docs = vec![
        Doc {
            pinned: true,
            compact: true,
            status: Some("Read-only"),
            ..Doc::new("pin", "Pinned")
        },
        Doc::new("b", "Q3 budget"),
    ];
    for (tier, edge) in [(FluentSize::Medium, 32.), (FluentSize::Small, 24.)] {
        for appearance in BOTH {
            let h = mount_strip(cx, SMALL_WINDOW, docs.clone(), "b", move |s| {
                s.with_appearance(appearance).with_size(tier)
            });
            on(cx, h.window, |window, _| {
                let tab = bounds_of(window, part::tab("pin"));
                assert_eq!(tab.size.width, px(edge), "{appearance:?} {tier:?}");
                assert!(window.try_find(part::STATUS_ICON).is_none());
                assert_eq!(
                    window.find(part::tab("pin")).description(),
                    Some("Pinned. Read-only")
                );
            });
        }
    }
}

/// A tab of an Underline strip has the same parts in the same places with and
/// without unsaved changes, and says it has them. On a Connected strip the dot
/// takes the place of the close button, or makes room for itself without one.
#[gpui_kit::test]
fn only_connected_tabs_show_unsaved_changes(cx: &mut TestAppContext) {
    use fluent_components::DocumentTabsCloseButtonOverlayMode::{Always, OnPointerOver};

    let doc = |id: &str| Doc::new(id, "Q3 budget");
    let docs = vec![
        doc("close"),
        doc("other"),
        Doc {
            closable: false,
            ..doc("fixed")
        },
        Doc {
            pinned: true,
            ..doc("pin")
        },
        Doc {
            pinned: true,
            compact: true,
            ..doc("small")
        },
    ];
    let modified: Vec<Doc> = docs
        .iter()
        .cloned()
        .map(|doc| Doc {
            modified: true,
            ..doc
        })
        .collect();
    let ids = ["close", "other", "fixed", "pin", "small"];
    for appearance in BOTH {
        let is_connected = appearance == DocumentTabsAppearance::Connected;
        for tier in [FluentSize::Medium, FluentSize::Small] {
            for (mode, brand) in [(OnPointerOver, true), (Always, true), (Always, false)] {
                for rtl in [false, true] {
                    set_rtl(cx, rtl);
                    let pair =
                        Pair::mount(cx, docs.clone(), modified.clone(), "close", move |strip| {
                            strip
                                .with_appearance(appearance)
                                .with_size(tier)
                                .with_close_button_overlay_mode(mode)
                                .brand_unsaved_marks(brand)
                        });
                    on(cx, pair.window, |window, cx| {
                        for selected in ["close", "fixed"] {
                            pair.select(window, selected, cx);
                            let [plain, marked] = ["plain", "marked"].map(|strip| {
                                let origin = bounds_of(window, strip).origin;
                                ids.map(|id| {
                                    let mut strip = window.within(strip);
                                    let tab = strip.find(part::tab(id)).bounds();
                                    let tab_parts = strip.within(part::tab(id));
                                    let parts = [
                                        Some(part::TITLE.into()),
                                        Some(part::ICON.into()),
                                        Some(part::close(id)),
                                        Some(part::pin(id)),
                                        Some(part::unsaved(id)),
                                    ]
                                    .map(
                                        |part: Option<SharedString>| {
                                            let part = tab_parts.try_find(part?)?;
                                            Some(part.bounds() - origin)
                                        },
                                    );
                                    (id, tab - origin, parts)
                                })
                            });
                            let case = format!(
                                "{appearance:?} {tier:?} {mode:?} rtl {rtl}, {selected} selected"
                            );
                            for (id, _, [.., dot]) in &marked {
                                let has_dot =
                                    is_connected && ["close", "other", "fixed"].contains(id);
                                assert_eq!(dot.is_some(), has_dot, "{case}: {id}");
                            }
                            if !is_connected {
                                assert_eq!(marked, plain, "{case}");
                            }
                            for (id, expected) in [
                                ("close", "Modified"),
                                ("fixed", "Modified"),
                                ("pin", "Pinned, Modified"),
                            ] {
                                let strip = window.within("marked");
                                let tab = strip.find(part::tab(id));
                                assert_eq!(tab.description(), Some(expected), "{case}: {id}");
                            }
                        }
                    });
                }
            }
        }
    }
}

/// Underline tabs keep their widths, and with them the scroll position, when
/// one gets unsaved changes. The all-tabs menu names those.
#[gpui_kit::test]
fn an_underline_tab_keeps_its_width_when_it_is_modified(cx: &mut TestAppContext) {
    let docs: Vec<Doc> = (0..8)
        .map(|ix| Doc {
            closable: ix % 2 == 0,
            ..Doc::new(&format!("doc-{ix}"), "Holiday photos")
        })
        .collect();
    let h = mount_strip(cx, SMALL_WINDOW, docs, "doc-3", |strip| {
        strip.with_appearance(DocumentTabsAppearance::Underline)
    });
    let tabs = |cx: &mut TestAppContext| {
        on(cx, h.window, |window: &mut Window, cx: &mut App| {
            window.render_frame(cx);
            window.render_frame(cx);
            (0..8)
                .map(|ix| bounds_of(window, part::tab(&format!("doc-{ix}"))))
                .collect::<Vec<_>>()
        })
    };
    let before = tabs(cx);
    for ix in [2, 3, 4] {
        h.docs.borrow_mut()[ix].modified = true;
        assert_eq!(tabs(cx), before, "doc-{ix} modified");
    }
    on(cx, h.window, |window, cx| {
        window.click(part::ALL_TABS, cx);
        window.render_frame(cx);
        window.render_frame(cx);
        for (id, is_listed) in [("doc-1", false), ("doc-2", true), ("doc-3", true)] {
            let entry = window.within(part::all_tabs_item(id));
            let note = entry.try_find(menu_part::SUB_TEXT);
            assert_eq!(note.is_some(), is_listed, "{id}");
        }
    });
}

/// Screen readers get the label of a status icon, after Pinned and Modified and
/// before the tooltip, and the all-tabs menu shows it.
#[gpui_kit::test]
fn labels_of_status_icons_are_announced_and_listed(cx: &mut TestAppContext) {
    let doc = |id: &str| Doc::new(id, "Q3 budget");
    let docs = vec![
        Doc {
            pinned: true,
            modified: true,
            status: Some("Locked"),
            tooltip: Some("C:/budget.xlsx".into()),
            ..doc("all")
        },
        Doc {
            status: Some("Locked"),
            ..doc("status")
        },
        Doc {
            status: Some(" "),
            ..doc("blank")
        },
        Doc {
            status: Some(" Locked "),
            ..doc("padded")
        },
        Doc {
            modified: true,
            ..doc("plain")
        },
    ];
    set_rtl(cx, true);
    let h = mount_strip(cx, size(px(1200.), px(500.)), docs, "plain", |s| s);
    on(cx, h.window, |window, _| {
        for (id, expected) in [
            ("all", Some("Pinned, Modified. Locked. C:/budget.xlsx")),
            ("status", Some("Locked")),
            ("blank", None),
            ("padded", Some("Locked")),
            ("plain", Some("Modified")),
        ] {
            let tab = window.find(part::tab(id));
            assert_eq!(tab.label(), Some("Q3 budget"), "{id}");
            assert_eq!(tab.description(), expected, "{id}");
        }
    });
    on(cx, h.window, |window, cx| {
        window.click(part::ALL_TABS, cx);
        window.render_frame(cx);
        window.render_frame(cx);
        let size = cx.fluent().typography.caption_2.size;
        for (id, expected) in [
            ("all", Some("Pinned · Modified · Locked")),
            ("status", Some("Locked")),
            ("blank", None),
            ("padded", Some("Locked")),
            ("plain", Some("Modified")),
        ] {
            let shown = window
                .within(part::all_tabs_item(id))
                .try_find(menu_part::SUB_TEXT)
                .map(|text| text.bounds().size.width);
            // The text is not observed, but right to left its box is as wide
            // as its words.
            let words = expected.map(|text| {
                let run = window.text_style().to_run(text.len());
                let line = window.text_system().layout_line(text, size, &[run], None);
                line.width.ceil()
            });
            assert_eq!(shown, words, "{id}");
        }
    });
}

#[gpui_kit::test]
fn marks_have_their_defaults_and_can_be_read_back(cx: &mut TestAppContext) {
    let tab = DocumentTab::new("a", "A");
    assert_eq!(tab.status_icon_label(), None);
    let tab = tab.status_icon(IconName::LockClosed, "Read-only");
    assert_eq!(
        tab.status_icon_label().map(|l| l.as_ref()),
        Some("Read-only")
    );
    let state = cx.update(|cx| cx.new(DocumentTabsState::new));
    let strip = DocumentTabs::new("strip", &state);
    assert!(strip.has_brand_unsaved_marks());
    let strip = strip.brand_unsaved_marks(false);
    assert!(!strip.has_brand_unsaved_marks());
    assert!(strip.brand_unsaved_marks(true).has_brand_unsaved_marks());
}

/// A status icon given a larger edge of its own stays inside its 16×16 slot
/// without overlapping the title or trailing button, while a smaller edge
/// stays centred in the slot.
#[gpui_kit::test]
fn a_status_icon_stays_within_its_slot_when_given_its_own_edge(cx: &mut TestAppContext) {
    for tier in [FluentSize::Medium, FluentSize::Small] {
        let state = cx.update(|cx| cx.new(DocumentTabsState::new));
        let window = mount(cx, SMALL_WINDOW, move |_, _| {
            vec![
                DocumentTabs::new("strip", &state)
                    .with_size(tier)
                    .tab(
                        DocumentTab::new("big", "Q3 budget")
                            .status_icon(Icon::new(IconName::LockClosed).with_edge(px(28.)), "Big"),
                    )
                    .tab(
                        DocumentTab::new("small", "Invoice").status_icon(
                            Icon::new(IconName::LockClosed).with_edge(px(12.)),
                            "Small",
                        ),
                    )
                    .selected_value("big")
                    .on_select(|_, _, _| {})
                    .on_close(|_, _, _| {})
                    .into_any_element(),
            ]
        });
        settle(cx, window);
        on(cx, window, |window, _| {
            for (id, expected) in [("big", px(16.)), ("small", px(12.))] {
                let within = window.within(part::tab(id));
                let slot = within.find(part::STATUS_ICON).bounds();
                let glyph = within.find("status-glyph").bounds();
                let title = within.find(part::TITLE).bounds();
                let close = within.find(part::close(id)).bounds();
                assert_eq!(slot.size, size(px(16.), px(16.)), "{tier:?} {id}");
                assert_eq!(glyph.size, size(expected, expected), "{tier:?} {id}");
                assert!(
                    slot.left() <= glyph.left()
                        && glyph.right() <= slot.right()
                        && slot.top() <= glyph.top()
                        && glyph.bottom() <= slot.bottom(),
                    "{tier:?} {id}: {glyph:?} leaves {slot:?}"
                );
                assert!(
                    title.right() <= glyph.left() && glyph.right() <= close.left(),
                    "{tier:?} {id}: {glyph:?} overlaps {title:?} or {close:?}"
                );
            }
        });
    }
}

/// Dragging over a selected small Connected tab in High Contrast paints the
/// 2px insertion line after the selected border overlay, so the 1px border does
/// not cover half the insertion line.
#[gpui_kit::test]
fn the_insertion_line_paints_over_a_small_selected_tabs_border_in_high_contrast(
    cx: &mut TestAppContext,
) {
    use fluent_theme::{FluentAppearance, FluentTheme};

    cx.update(|cx| FluentTheme::change(FluentAppearance::HighContrast, cx));
    let docs = ["a", "b"].map(|id| Doc::new(id, "Holiday photos")).to_vec();
    let h = mount_strip(cx, SMALL_WINDOW, docs, "b", |s| {
        s.with_appearance(DocumentTabsAppearance::Connected).small()
    });
    on(cx, h.window, |window, cx| {
        let brand = cx.fluent().colors.compound_brand_stroke;
        let border = cx.fluent().colors.transparent_stroke;
        let from = bounds_of(window, part::tab("a")).center();
        let target = bounds_of(window, part::tab("b"));
        window.pointer_down(from, MouseButton::Left, cx);
        for _ in 0..2 {
            window.pointer_move(target.center(), Some(MouseButton::Left), cx);
        }
        window.render_frame(cx);
        let quads = window.painted_quads();
        let insertion_ix = quads
            .iter()
            .rposition(|quad| {
                quad.background == gpui_kit::Background::from(brand) && {
                    let edge = quad.content_mask.bounds.intersect(&quad.bounds);
                    edge.size.height > edge.size.width
                }
            })
            .expect("an insertion quad");
        let scaled_target = target.scale(window.scale_factor());
        let border_ix = quads
            .iter()
            .rposition(|quad| quad.border_color == border && quad.bounds == scaled_target)
            .expect("a selected border quad");
        assert!(
            insertion_ix > border_ix,
            "insertion ({insertion_ix}) painted before selected border ({border_ix})"
        );
        window.pointer_up(target.center(), MouseButton::Left, cx);
    });
    cx.update(|cx| FluentTheme::change(FluentAppearance::Light, cx));
}

/// The all-tabs menu of a small strip has no gap between its rows in a compact
/// application, open or not when the density changes.
#[gpui_kit::test]
fn the_all_tabs_menu_is_gapless_in_a_compact_application(cx: &mut TestAppContext) {
    let docs = || ["a", "b"].map(|id| Doc::new(id, "Holiday photos")).to_vec();
    let open = |cx: &mut TestAppContext, window| {
        on(cx, window, |window: &mut Window, cx: &mut App| {
            window.click(part::ALL_TABS, cx)
        })
    };
    let gap = |cx: &mut TestAppContext, window| {
        on(cx, window, |window: &mut Window, cx: &mut App| {
            window.render_frame(cx);
            window.render_frame(cx);
            let [a, b] = ["a", "b"].map(|id| bounds_of(window, part::all_tabs_item(id)));
            b.top() - a.bottom()
        })
    };
    let unset = mount_strip(cx, SMALL_WINDOW, docs(), "a", |s| s);
    let small = mount_strip(cx, SMALL_WINDOW, docs(), "a", |s| s.small());
    let medium = mount_strip(cx, SMALL_WINDOW, docs(), "a", |s| s.medium());
    for strip in [&unset, &small, &medium] {
        open(cx, strip.window);
        assert_eq!(gap(cx, strip.window), px(2.));
    }
    cx.update(|cx| change_control_size(FluentSize::Small, cx));
    for (strip, expected) in [(&unset, 0.), (&small, 0.), (&medium, 2.)] {
        assert_eq!(gap(cx, strip.window), px(expected));
    }
    let later = mount_strip(cx, SMALL_WINDOW, docs(), "a", |s| s);
    open(cx, later.window);
    assert_eq!(gap(cx, later.window), px(0.));
    cx.update(|cx| change_control_size(FluentSize::Medium, cx));
    assert_eq!(gap(cx, unset.window), px(2.));
}

// --- Tabs cut by the edge of the strip ---------------------------------------

/// What a test sees of the tab "t5" of the strip "one".
#[derive(Clone, Copy, Debug)]
struct Seen {
    list: gpui_kit::Bounds<Pixels>,
    tab: gpui_kit::Bounds<Pixels>,
    title: gpui_kit::Bounds<Pixels>,
    trailing: gpui_kit::Bounds<Pixels>,
    /// Whether the trailing part is drawn.
    drawn: bool,
}

fn seen(cx: &mut TestAppContext, strips: &Owned, trailing: fn(&str) -> SharedString) -> Seen {
    on(cx, strips.window, |window, _| {
        let trailing = window.find(trailing("t5"));
        Seen {
            list: bounds_of(window, part::LIST),
            tab: bounds_of(window, part::tab("t5")),
            title: window.within(part::tab("t5")).find(part::TITLE).bounds(),
            trailing: trailing.bounds(),
            drawn: trailing.visible(),
        }
    })
}

/// Scrolls so that the box of "t5"'s title starts `by` outside the strip.
fn cut_title(
    cx: &mut TestAppContext,
    strips: &Owned,
    rtl: bool,
    by: Pixels,
    trailing: fn(&str) -> SharedString,
) -> Seen {
    let now = seen(cx, strips, trailing);
    let step = if rtl {
        now.list.right() + by - now.title.right()
    } else {
        now.list.left() - by - now.title.left()
    };
    let offset = strips.handle(cx, 0).offset().x;
    strips.scroll_to(cx, 0, offset + step);
    seen(cx, strips, trailing)
}

/// Scrolls so that the strip's end goes through the middle of the trailing
/// part of "t5", whose title is in view.
fn cut_trailing(
    cx: &mut TestAppContext,
    strips: &Owned,
    rtl: bool,
    trailing: fn(&str) -> SharedString,
) -> Seen {
    let now = seen(cx, strips, trailing);
    let edge = if rtl {
        now.list.left()
    } else {
        now.list.right()
    };
    let offset = strips.handle(cx, 0).offset().x;
    strips.scroll_to(cx, 0, offset + edge - now.trailing.center().x);
    seen(cx, strips, trailing)
}

fn take_log(cx: &mut TestAppContext, strips: &Owned) -> (Vec<SharedString>, Vec<SharedString>) {
    strips.owners[0].update(cx, |owner, _| {
        (
            std::mem::take(&mut owner.chosen),
            std::mem::take(&mut owner.closed),
        )
    })
}

const CUT: Pixels = px(4.);

/// The looks of a strip, each with the tab that is selected: "t5" where only
/// that one shows its close button.
const CUT_LOOKS: [(Look, &str); 7] = [
    (LOOKS[0], "t5"),
    (LOOKS[1], "t5"),
    (LOOKS[2], "t5"),
    (LOOKS[3], "t5"),
    (("Connected, always", 470., always), "t0"),
    (
        ("Underline, always", 470., |s| {
            always(s).with_appearance(DocumentTabsAppearance::Underline)
        }),
        "t0",
    ),
    (
        ("title bar, always", 470., |s| always(s).in_title_bar()),
        "t0",
    ),
];

fn always(strip: DocumentTabs) -> DocumentTabs {
    strip.with_close_button_overlay_mode(DocumentTabsCloseButtonOverlayMode::Always)
}

#[gpui_kit::test]
fn a_tab_without_the_start_of_its_title_has_no_close_button(cx: &mut TestAppContext) {
    let mut wrong = Vec::new();
    for rtl in [false, true] {
        for scale in [1., 2.] {
            for ((look, width, configure), active) in CUT_LOOKS {
                let case = format!("{look}, rtl {rtl}, {scale}x text");
                set_rtl(cx, rtl);
                let strips = Owned::new(cx, &["one"], width, &twelve_docs(), active, configure);
                scale_text(cx, scale);
                strips.settle(cx);

                let whole = cut_title(cx, &strips, rtl, px(0.), part::close);
                if !whole.drawn {
                    wrong.push(format!("{case}: gone with its title in view"));
                }
                let cut = cut_title(cx, &strips, rtl, CUT, part::close);
                if cut.drawn {
                    wrong.push(format!("{case}: drawn without the start of the title"));
                }
                // Nothing moves in the tab.
                assert_eq!(cut.tab.size, whole.tab.size, "{case}");
                assert_eq!(
                    cut.trailing.origin - cut.tab.origin,
                    whole.trailing.origin - whole.tab.origin,
                    "{case}"
                );
                // A press there selects the tab, which scrolls it into view.
                take_log(cx, &strips);
                strips.click(cx, cut.trailing.center());
                let (chosen, closed) = take_log(cx, &strips);
                if chosen != ["t5"] || !closed.is_empty() {
                    wrong.push(format!("{case}: chose {chosen:?}, closed {closed:?}"));
                }
                if !strips.shows(cx, 0, "t5") || !seen(cx, &strips, part::close).drawn {
                    wrong.push(format!("{case}: not whole after the press"));
                }

                // Cut at its other end, the tab keeps the button.
                let cut = cut_trailing(cx, &strips, rtl, part::close);
                assert!(cut.drawn, "{case}: gone at the other end");
                let inside = if rtl { px(4.) } else { px(-4.) };
                strips.click(cx, cut.trailing.center() + point(inside, px(0.)));
                let (chosen, closed) = take_log(cx, &strips);
                assert_eq!((chosen.len(), closed), (0, vec!["t5".into()]), "{case}");

                scale_text(cx, 1.);
                strips.close(cx);
            }
        }
    }
    assert!(wrong.is_empty(), "{} wrong: {wrong:#?}", wrong.len());
}

#[gpui_kit::test]
fn a_cut_tab_keeps_its_marks_but_no_pin_and_no_button_under_the_pointer(cx: &mut TestAppContext) {
    for rtl in [false, true] {
        set_rtl(cx, rtl);

        let pinned: Vec<Doc> = twelve_docs()
            .into_iter()
            .map(|doc| Doc {
                pinned: true,
                status: Some("Read-only"),
                ..doc
            })
            .collect();
        let strips = Owned::new(cx, &["one"], 470., &pinned, "t0", |s| s);
        let whole = cut_title(cx, &strips, rtl, px(0.), part::pin);
        assert!(whole.drawn, "rtl {rtl}: the pin beside its title");
        let cut = cut_title(cx, &strips, rtl, CUT, part::pin);
        assert!(!cut.drawn, "rtl {rtl}: a pin without its title");
        assert_eq!(cut.tab.size, whole.tab.size);
        on(cx, strips.window, |window, _| {
            let status = window.within(part::tab("t5")).find(part::STATUS_ICON);
            assert!(status.visible(), "rtl {rtl}: the status icon stays");
        });
        strips.close(cx);

        // Under the pointer an unselected tab has its button only with its
        // title, and a modified one keeps its dot without.
        for modified in [false, true] {
            let docs: Vec<Doc> = twelve_docs()
                .into_iter()
                .map(|doc| Doc { modified, ..doc })
                .collect();
            let strips = Owned::new(cx, &["one"], 470., &docs, "t0", |s| s);
            let (tab, _) = strips.boxes(cx, 0, "t5");
            let rest = if modified { part::unsaved } else { part::close };
            let place = cut_title(cx, &strips, rtl, CUT, rest);
            assert_eq!(place.drawn, modified, "rtl {rtl}: at rest");
            strips.hover(cx, place.trailing.center());
            assert!(!seen(cx, &strips, part::close).drawn, "rtl {rtl}: hovered");
            if modified {
                let dot = seen(cx, &strips, part::unsaved);
                assert!(dot.drawn, "rtl {rtl}: the dot stays");
                assert_eq!(dot.trailing, place.trailing);
            }
            let whole = cut_title(cx, &strips, rtl, px(0.), rest);
            strips.hover(cx, whole.trailing.center());
            assert!(seen(cx, &strips, part::close).drawn, "rtl {rtl}: hovered");
            assert_eq!(whole.tab.size, tab.size);
            strips.close(cx);
        }
    }
}

/// The tabs that show a close button without the start of their title.
fn unread(cx: &mut TestAppContext, strips: &Owned, rtl: bool) -> Vec<String> {
    on(cx, strips.window, |window, _| {
        let list = bounds_of(window, part::LIST);
        (0..12)
            .map(|ix| format!("t{ix}"))
            .filter(|id| {
                let title = window.within(part::tab(id)).find(part::TITLE).bounds();
                let cut = if rtl {
                    title.right() > list.right() + px(0.5)
                } else {
                    title.left() < list.left() - px(0.5)
                };
                cut && window.find(part::close(id)).visible()
            })
            .collect()
    })
}

#[gpui_kit::test]
fn no_frame_shows_a_close_button_without_its_title(cx: &mut TestAppContext) {
    for rtl in [false, true] {
        set_rtl(cx, rtl);
        let strips = Owned::new(cx, &["one"], 600., &twelve_docs(), "", always);

        // Every frame of a scroll, and the first after each step of it.
        let handle = strips.handle(cx, 0);
        let end = if rtl { px(0.) } else { -handle.max_offset().x };
        strips.scroll_to(cx, 0, -handle.max_offset().x - end);
        while handle.offset().x != end {
            on(cx, strips.window, |window, cx| {
                let event = ScrollEvent {
                    position: handle.bounds().center(),
                    delta: ScrollDelta::Pixels(point(px(if rtl { 13. } else { -13. }), px(0.))),
                    ..Default::default()
                };
                window.dispatch_event(event.to_platform_input(), cx);
                window.draw(cx).clear(cx);
            });
            assert_eq!(unread(cx, &strips, rtl), [""; 0], "rtl {rtl}, scrolling");
        }

        // Every frame while the window narrows and widens again.
        cut_title(cx, &strips, rtl, CUT, part::close);
        for step in 0..80 {
            let narrower = if step < 40 { step } else { 80 - step };
            strips.width.set(600. - narrower as f32 * 9.);
            on(cx, strips.window, |window, _| window.refresh());
            for _ in 0..12 {
                cx.run_until_parked();
                let width = strips.width.get();
                assert_eq!(unread(cx, &strips, rtl), [""; 0], "rtl {rtl}, {width}");
                if on(cx, strips.window, |window, cx| {
                    window.simulate_next_frame(cx)
                }) == 0
                {
                    break;
                }
            }
        }
        strips.close(cx);
    }
}

/// Without room for any title there is none to bring into view, and the
/// button is all a pointer has to close the tab with.
#[gpui_kit::test]
fn a_tab_wider_than_the_strip_can_be_closed_by_pointer(cx: &mut TestAppContext) {
    for rtl in [false, true] {
        for (width, button) in [
            (120., MouseButton::Left),
            (140., MouseButton::Left),
            (140., MouseButton::Middle),
        ] {
            set_rtl(cx, rtl);
            let strips = Owned::new(cx, &["one"], width, &twelve_docs(), "t5", always);
            let now = seen(cx, &strips, part::close);
            assert!(now.tab.size.width > now.list.size.width, "{now:?}");
            // As far as the button stays in view, and the title does not.
            let step = if rtl {
                now.list.right() - now.trailing.right()
            } else {
                now.list.left() - now.trailing.left()
            };
            let offset = strips.handle(cx, 0).offset().x;
            strips.scroll_to(cx, 0, offset + step);
            let now = seen(cx, &strips, part::close);
            assert!(now.drawn, "rtl {rtl}, {width}");
            strips.click_with(cx, button, now.trailing.center());
            let closed = take_log(cx, &strips).1;
            assert_eq!(closed, ["t5"], "rtl {rtl}, {width}, {button:?}");
            strips.close(cx);
        }

        // With a little more, choosing the tab shows title and button.
        let strips = Owned::new(cx, &["one"], 170., &twelve_docs(), "t5", always);
        let cut = cut_title(cx, &strips, rtl, CUT, part::close);
        assert!(cut.tab.size.width <= cut.list.size.width, "{cut:?}");
        assert!(!cut.drawn, "rtl {rtl}");
        strips.click(cx, cut.trailing.center());
        assert!(strips.shows(cx, 0, "t5"));
        let now = seen(cx, &strips, part::close);
        assert!(now.drawn, "rtl {rtl}");
        strips.click(cx, now.trailing.center());
        assert_eq!(take_log(cx, &strips).1, ["t5"], "rtl {rtl}");
        strips.close(cx);
    }
}

#[gpui_kit::test]
fn a_middle_press_shows_a_cut_tab_before_it_closes_it(cx: &mut TestAppContext) {
    for rtl in [false, true] {
        set_rtl(cx, rtl);
        let strips = Owned::new(cx, &["one"], 470., &twelve_docs(), "t0", |s| s);
        let cut = cut_title(cx, &strips, rtl, CUT, part::close);
        strips.click_with(cx, MouseButton::Middle, cut.tab.center());
        assert_eq!(take_log(cx, &strips), (vec![], vec![]), "rtl {rtl}");
        assert!(strips.shows(cx, 0, "t5"), "rtl {rtl}");
        let (tab, _) = strips.boxes(cx, 0, "t5");
        strips.click_with(cx, MouseButton::Middle, tab.center());
        assert_eq!(take_log(cx, &strips), (vec![], vec!["t5".into()]));

        // At the other end an icon alone does not tell which tab it is.
        let now = seen(cx, &strips, part::close);
        let (step, icon) = if rtl {
            (now.list.left() - now.title.right(), px(-8.))
        } else {
            (now.list.right() - now.title.left(), px(8.))
        };
        let offset = strips.handle(cx, 0).offset().x;
        strips.scroll_to(cx, 0, offset + step);
        let now = seen(cx, &strips, part::close);
        let edge = if rtl { now.tab.right() } else { now.tab.left() };
        strips.click_with(
            cx,
            MouseButton::Middle,
            point(edge + icon, now.tab.center().y),
        );
        assert_eq!(take_log(cx, &strips), (vec![], vec![]), "rtl {rtl}");
        assert!(strips.shows(cx, 0, "t5"), "rtl {rtl}");
        strips.close(cx);
    }
}

#[gpui_kit::test]
fn a_cut_tab_closes_by_keyboard_and_assistive_technology(cx: &mut TestAppContext) {
    for rtl in [false, true] {
        set_rtl(cx, rtl);
        let strips = Owned::new(cx, &["one"], 470., &twelve_docs(), "t5", |s| s);
        on(cx, strips.window, |window, cx| {
            let state = strips.owners[0].read(cx).state.clone();
            state.focus_handle(cx).focus(window, cx);
        });
        strips.settle(cx);
        cut_title(cx, &strips, rtl, CUT, part::close);
        strips.key(cx, "delete");
        assert_eq!(take_log(cx, &strips).1, ["t5"], "rtl {rtl}, Delete");
        strips.owners[0].update(cx, |owner, _| owner.active = "t5".into());

        cut_title(cx, &strips, rtl, CUT, part::close);
        on(cx, strips.window, |window, cx| {
            let state = strips.owners[0].read(cx).state.clone();
            state.focus_handle(cx).focus(window, cx);
            window.dispatch_action(Box::new(CloseTab), cx);
        });
        strips.settle(cx);
        assert_eq!(take_log(cx, &strips).1.len(), 1, "rtl {rtl}, CloseTab");

        cut_title(cx, &strips, rtl, CUT, part::close);
        let nodes = common::announced(cx, strips.window);
        let close = common::announced_node(&nodes, &part::close("t5"));
        assert_eq!(close["role"], "Button", "{close}");
        assert_eq!(close["label"], "Close Project 5", "{close}");
        assert!(close.to_string().contains("Click"), "{close}");
        assert!(!seen(cx, &strips, part::close).drawn);
        strips.close(cx);
    }
}

#[gpui_kit::test]
fn a_fast_double_click_on_a_slightly_cut_tab_does_not_close_it(cx: &mut TestAppContext) {
    let plain: Vec<Doc> = twelve_docs()
        .into_iter()
        .map(|doc| Doc { icon: None, ..doc })
        .collect();
    for rtl in [false, true] {
        for (name, configure) in [
            ("Connected", always as fn(DocumentTabs) -> DocumentTabs),
            ("Underline", |s| {
                always(s).with_appearance(DocumentTabsAppearance::Underline)
            }),
        ] {
            set_rtl(cx, rtl);
            let strips = Owned::new(cx, &["one"], 470., &plain, "t0", configure);
            let cut = cut_title(cx, &strips, rtl, CUT, part::close);
            assert!(!cut.drawn, "{name}, rtl {rtl}: cut at start");
            // On the trailing side of the withheld square so scrolling the tab
            // into view leaves its newly drawn close button under the pointer.
            let spot = point(
                if rtl {
                    cut.trailing.left() + px(4.)
                } else {
                    cut.trailing.right() - px(4.)
                },
                cut.trailing.center().y,
            );
            take_log(cx, &strips);
            strips.owners[0].update(cx, |owner, _| owner.double_clicked.clear());

            strips.click_count(cx, MouseButton::Left, spot, 1);
            let (chosen, closed) = take_log(cx, &strips);
            assert_eq!(chosen, ["t5"], "{name}, rtl {rtl}: first click selects");
            assert!(closed.is_empty(), "{name}, rtl {rtl}: first click closes");
            let revealed = seen(cx, &strips, part::close);
            assert!(revealed.drawn, "{name}, rtl {rtl}: revealed");
            assert!(
                revealed.trailing.contains(&spot),
                "{name}, rtl {rtl}: close button slid under the pointer"
            );

            // Second and third clicks of the same multi-click must not close it.
            strips.click_count(cx, MouseButton::Left, spot, 2);
            let (_, closed) = take_log(cx, &strips);
            assert!(closed.is_empty(), "{name}, rtl {rtl}: second click closed");
            let doubled = strips.owners[0].update(cx, |o, _| std::mem::take(&mut o.double_clicked));
            assert_eq!(doubled, ["t5"], "{name}, rtl {rtl}: double-click fires");

            strips.click_count(cx, MouseButton::Left, spot, 3);
            assert!(
                take_log(cx, &strips).1.is_empty(),
                "{name}, rtl {rtl}: third click closed"
            );

            // A fresh click once the multi-click ends closes the revealed tab.
            strips.click_count(cx, MouseButton::Left, spot, 1);
            assert_eq!(
                take_log(cx, &strips).1,
                ["t5"],
                "{name}, rtl {rtl}: fresh click closes"
            );
            strips.close(cx);
        }
    }
}

#[gpui_kit::test]
fn closing_several_tabs_in_a_row_at_one_place_still_works(cx: &mut TestAppContext) {
    for rtl in [false, true] {
        set_rtl(cx, rtl);
        let strips = Owned::new(cx, &["one"], 470., &twelve_docs(), "t0", always);
        strips.owners[0].update(cx, |owner, _| owner.remove_on_close = true);
        let whole = cut_title(cx, &strips, rtl, px(0.), part::close);
        assert!(whole.drawn, "rtl {rtl}");
        let spot = whole.trailing.center();
        take_log(cx, &strips);

        // In LTR later tabs slide left into the closed slot; in RTL the row is
        // anchored at its trailing end so earlier tabs slide leftward into it.
        let expected = if rtl {
            ["t5", "t4", "t3"]
        } else {
            ["t5", "t6", "t7"]
        };
        for (ix, id) in expected.into_iter().enumerate() {
            let count = ix + 1;
            strips.click_count(cx, MouseButton::Left, spot, count);
            let closed = take_log(cx, &strips).1;
            assert_eq!(closed, [id], "rtl {rtl}, click {count}");
        }
        strips.close(cx);
    }
}

#[gpui_kit::test]
fn a_press_that_started_before_a_scroll_cannot_close_a_cut_tab(cx: &mut TestAppContext) {
    for rtl in [false, true] {
        set_rtl(cx, rtl);
        let strips = Owned::new(cx, &["one"], 470., &twelve_docs(), "t5", always);

        // Left press starts on the visible close button, then the strip scrolls
        // so the title is cut before release.
        let whole = cut_title(cx, &strips, rtl, px(0.), part::close);
        assert!(whole.drawn, "rtl {rtl}");
        strips.hover(cx, whole.trailing.center());
        strips.send(
            cx,
            MouseDownEvent {
                button: MouseButton::Left,
                position: whole.trailing.center(),
                modifiers: Default::default(),
                click_count: 1,
                first_mouse: false,
            },
        );
        let cut = cut_title(cx, &strips, rtl, CUT, part::close);
        assert!(!cut.drawn, "rtl {rtl}");
        strips.send(
            cx,
            MouseUpEvent {
                button: MouseButton::Left,
                position: cut.trailing.center(),
                modifiers: Default::default(),
                click_count: 1,
            },
        );
        assert!(
            take_log(cx, &strips).1.is_empty(),
            "rtl {rtl}: left press started before scroll"
        );

        // Middle press starts while the title is in view, then the strip
        // scrolls so the title is cut before release.
        let whole = cut_title(cx, &strips, rtl, px(0.), part::close);
        strips.hover(cx, whole.tab.center());
        strips.send(
            cx,
            MouseDownEvent {
                button: MouseButton::Middle,
                position: whole.tab.center(),
                modifiers: Default::default(),
                click_count: 1,
                first_mouse: false,
            },
        );
        let cut = cut_title(cx, &strips, rtl, CUT, part::close);
        strips.send(
            cx,
            MouseUpEvent {
                button: MouseButton::Middle,
                position: cut.tab.center(),
                modifiers: Default::default(),
                click_count: 1,
            },
        );
        assert!(
            take_log(cx, &strips).1.is_empty(),
            "rtl {rtl}: middle press started before scroll"
        );
        assert!(
            strips.shows(cx, 0, "t5"),
            "rtl {rtl}: middle release reveals"
        );
        strips.close(cx);
    }
}

#[gpui_kit::test]
fn fractional_edges_idle_frames_and_a11y_tree_while_scrolling(cx: &mut TestAppContext) {
    for rtl in [false, true] {
        set_rtl(cx, rtl);
        let strips = Owned::new(cx, &["one"], 470., &twelve_docs(), "t5", always);

        // At the edge and within the half-pixel tolerance the button stays;
        // past it the button goes.
        for (by, expected) in [
            (px(0.), true),
            (px(0.25), true),
            (px(0.5), true),
            (px(1.), false),
        ] {
            let state = cut_title(cx, &strips, rtl, by, part::close);
            assert_eq!(state.drawn, expected, "rtl {rtl}, by {by:?}");
            assert_eq!(
                on(cx, strips.window, |window, cx| {
                    window.simulate_next_frame(cx)
                }),
                0,
                "rtl {rtl}, by {by:?}: idle frames"
            );
        }

        // Accessibility tree semantics stay unchanged across uncut -> cut ->
        // uncut, so scrolling does not cause screen-reader churn.
        let a11y_snapshot = |cx: &mut TestAppContext| {
            let mut nodes = common::announced(cx, strips.window);
            nodes.sort_by(|a, b| a.0.cmp(&b.0));
            nodes
        };
        cut_title(cx, &strips, rtl, px(0.), part::close);
        let before = a11y_snapshot(cx);
        let close_before = common::announced_node(&before, &part::close("t5"));
        assert!(close_before["on_action"].to_string().contains("Click"));
        cut_title(cx, &strips, rtl, CUT, part::close);
        let during = a11y_snapshot(cx);
        cut_title(cx, &strips, rtl, px(0.), part::close);
        let after = a11y_snapshot(cx);
        assert_eq!(before, during, "rtl {rtl}: a11y changed when cut");
        assert_eq!(before, after, "rtl {rtl}: a11y changed after uncut");
        strips.close(cx);

        // Compact pinned tabs have no title or close button and stay
        // selectable alongside cut ordinary tabs; hovering a cut modified tab
        // in High Contrast also settles with no idle frames.
        cx.update(|cx| {
            fluent_theme::FluentTheme::change(fluent_theme::FluentAppearance::HighContrast, cx)
        });
        let mut docs = twelve_docs();
        docs[0].pinned = true;
        docs[0].compact = true;
        docs[5].modified = true;
        let strips = Owned::new(cx, &["one"], 470., &docs, "t0", always);
        let cut = cut_title(cx, &strips, rtl, CUT, part::unsaved);
        assert!(cut.drawn, "rtl {rtl}: modified dot stays in High Contrast");
        strips.hover(cx, cut.trailing.center());
        assert!(!seen(cx, &strips, part::close).drawn, "rtl {rtl}: hovered");
        assert!(seen(cx, &strips, part::unsaved).drawn, "rtl {rtl}: dot");
        assert_eq!(
            on(cx, strips.window, |window, cx| {
                window.simulate_next_frame(cx)
            }),
            0,
            "rtl {rtl}: idle frames after hovering cut modified tab"
        );
        cx.update(|cx| {
            fluent_theme::FluentTheme::change(fluent_theme::FluentAppearance::Light, cx)
        });
        strips.close(cx);
    }
}

// --- External drop target with public TabDrag payload -----------------------

#[gpui_kit::test]
fn dragging_a_tab_outside_reports_strip_and_tab_ids_without_reordering(cx: &mut TestAppContext) {
    use fluent_components::TabDrag;
    use gpui_kit::base::TestSupportExt as _;
    use gpui_kit::{ElementId, InteractiveElement as _};

    let dropped: Rc<RefCell<Vec<(ElementId, SharedString)>>> = Rc::default();
    let reordered: Rc<RefCell<Vec<(String, usize, usize)>>> = Rc::default();
    let dropped_cb = dropped.clone();
    let reordered_1 = reordered.clone();
    let reordered_2 = reordered.clone();

    let window = mount(cx, size(px(700.), px(360.)), move |window, cx| {
        let s1 = window
            .use_keyed_state("ext-drop-s1", cx, |_, cx| cx.new(DocumentTabsState::new))
            .read(cx)
            .clone();
        let s2 = window
            .use_keyed_state("ext-drop-s2", cx, |_, cx| cx.new(DocumentTabsState::new))
            .read(cx)
            .clone();
        let dropped_cb = dropped_cb.clone();
        let r1 = reordered_1.clone();
        let r2 = reordered_2.clone();
        vec![
            div()
                .w_full()
                .child(
                    DocumentTabs::new("strip-one", &s1)
                        .tab(DocumentTab::new("pin-a", "Pinned").pinned(true))
                        .tab(DocumentTab::new("doc-a", "Q3 budget"))
                        .tab(DocumentTab::new("doc-b", "Holiday photos"))
                        .selected_value("doc-a")
                        .on_reorder(move |mv: &TabMove, _, _| {
                            r1.borrow_mut()
                                .push((mv.id().to_string(), mv.from(), mv.to()));
                        }),
                )
                .into_any_element(),
            div()
                .w_full()
                .child(
                    DocumentTabs::new("strip-two", &s2)
                        .tab(DocumentTab::new("other-a", "Team roadmap"))
                        .selected_value("other-a")
                        .on_reorder(move |mv: &TabMove, _, _| {
                            r2.borrow_mut()
                                .push((mv.id().to_string(), mv.from(), mv.to()));
                        }),
                )
                .into_any_element(),
            div()
                .id("drop-zone")
                .test_support()
                .w(px(240.))
                .h(px(100.))
                .on_drop(move |drag: &TabDrag, _, _| {
                    dropped_cb
                        .borrow_mut()
                        .push((drag.strip_id().clone(), drag.tab_id().clone()));
                })
                .into_any_element(),
        ]
    });
    settle(cx, window);

    // Drag an unpinned tab from strip-one onto the external drop target.
    on(cx, window, |window, cx| {
        let from = bounds_of(window, part::tab("doc-b")).center();
        let to = bounds_of(window, "drop-zone").center();
        window.drag(from, to, cx);
        window.render_frame(cx);
        assert!(
            !cx.has_active_drag(),
            "active drag must be cleared after dropping outside the strip"
        );
        // No insertion indicator border remains painted on any tab.
        let brand = cx.fluent().colors.compound_brand_stroke;
        let thick = cx.fluent().stroke.thick;
        assert!(
            !painted_boxes(window).iter().any(|box_| {
                box_.border_color == brand
                    && (box_.border_widths[1] == thick || box_.border_widths[3] == thick)
            }),
            "insertion indicator must be cleared after dropping outside"
        );
        // The unselected dragged tab is not stuck hovered (rest fill, not hover fill).
        let doc_b = bounds_of(window, part::tab("doc-b"));
        let hover_bg = cx.fluent().colors.neutral_background_3_hover;
        assert!(
            !painted_boxes(window)
                .iter()
                .any(|box_| box_.bounds == doc_b && box_.has_background(hover_bg)),
            "dropped unselected tab must not remain stuck in hovered state"
        );
    });
    assert_eq!(
        *dropped.borrow(),
        vec![(ElementId::from("strip-one"), SharedString::from("doc-b"))]
    );
    assert!(
        reordered.borrow().is_empty(),
        "dropping outside must not fire on_reorder"
    );

    // Drag a pinned tab from strip-one onto the external drop target.
    dropped.borrow_mut().clear();
    on(cx, window, |window, cx| {
        let from = bounds_of(window, part::tab("pin-a")).center();
        let to = bounds_of(window, "drop-zone").center();
        window.drag(from, to, cx);
        window.render_frame(cx);
    });
    assert_eq!(
        *dropped.borrow(),
        vec![(ElementId::from("strip-one"), SharedString::from("pin-a"))]
    );
    assert!(reordered.borrow().is_empty());

    // Drag a tab from strip-two to confirm distinct strip ids.
    dropped.borrow_mut().clear();
    on(cx, window, |window, cx| {
        let from = bounds_of(window, part::tab("other-a")).center();
        let to = bounds_of(window, "drop-zone").center();
        window.drag(from, to, cx);
        window.render_frame(cx);
    });
    assert_eq!(
        *dropped.borrow(),
        vec![(ElementId::from("strip-two"), SharedString::from("other-a"))]
    );
    assert!(reordered.borrow().is_empty());

    // Subsequent in-strip reordering still works cleanly.
    on(cx, window, |window, cx| {
        let from = bounds_of(window, part::tab("doc-a")).center();
        let to = bounds_of(window, part::tab("doc-b")).center();
        window.drag(from, to, cx);
        window.render_frame(cx);
    });
    assert_eq!(*reordered.borrow(), vec![("doc-a".to_owned(), 1, 2)]);
}

#[gpui_kit::test]
fn a_strip_without_on_reorder_cannot_be_dragged_onto_an_external_target(cx: &mut TestAppContext) {
    use fluent_components::TabDrag;
    use gpui_kit::InteractiveElement as _;
    use gpui_kit::base::TestSupportExt as _;

    let dropped = Rc::new(Cell::new(false));
    let dropped_cb = dropped.clone();
    let window = mount(cx, size(px(600.), px(300.)), move |window, cx| {
        let state = window
            .use_keyed_state("no-reorder-s", cx, |_, cx| cx.new(DocumentTabsState::new))
            .read(cx)
            .clone();
        let dropped_cb = dropped_cb.clone();
        vec![
            div()
                .w_full()
                .child(
                    DocumentTabs::new("plain-strip", &state)
                        .tab(DocumentTab::new("a", "First"))
                        .tab(DocumentTab::new("b", "Second"))
                        .selected_value("a"),
                )
                .into_any_element(),
            div()
                .id("drop-zone")
                .test_support()
                .w(px(200.))
                .h(px(80.))
                .on_drop(move |_: &TabDrag, _, _| dropped_cb.set(true))
                .into_any_element(),
        ]
    });
    settle(cx, window);

    on(cx, window, |window, cx| {
        let from = bounds_of(window, part::tab("a")).center();
        let to = bounds_of(window, "drop-zone").center();
        window.drag(from, to, cx);
        window.render_frame(cx);
    });
    assert!(
        !dropped.get(),
        "a strip without on_reorder must not start a tab drag"
    );
}

#[gpui_kit::test]
fn closing_a_tab_during_a_drag_does_not_reorder_stale_indices(cx: &mut TestAppContext) {
    use gpui_kit::MouseButton;

    let tabs: Rc<RefCell<Vec<(&'static str, &'static str)>>> = Rc::new(RefCell::new(vec![
        ("doc-a", "First"),
        ("doc-b", "Second"),
        ("doc-c", "Third"),
    ]));
    let reordered: Rc<RefCell<Vec<(String, usize, usize)>>> = Rc::default();
    let tabs_render = tabs.clone();
    let reordered_cb = reordered.clone();

    let window = mount(cx, size(px(600.), px(240.)), move |window, cx| {
        let state = window
            .use_keyed_state("mid-drag-s", cx, |_, cx| cx.new(DocumentTabsState::new))
            .read(cx)
            .clone();
        let reordered_cb = reordered_cb.clone();
        let mut strip = DocumentTabs::new("mid-drag", &state)
            .selected_value("doc-a")
            .on_reorder(move |mv: &TabMove, _, _| {
                reordered_cb
                    .borrow_mut()
                    .push((mv.id().to_string(), mv.from(), mv.to()));
            });
        for (id, title) in tabs_render.borrow().iter() {
            strip = strip.tab(DocumentTab::new(*id, *title));
        }
        vec![div().w_full().child(strip).into_any_element()]
    });
    settle(cx, window);

    // 1. Start dragging doc-b (index 1), close doc-b mid-drag, then drop on doc-a.
    on(cx, window, |window, cx| {
        let from = bounds_of(window, part::tab("doc-b")).center();
        let mid = point(from.x - px(24.), from.y);
        window.pointer_move(from, None, cx);
        window.pointer_down(from, MouseButton::Left, cx);
        window.pointer_move(mid, Some(MouseButton::Left), cx);
        window.render_frame(cx);
        assert!(cx.has_active_drag(), "drag must be active before closing");
    });
    tabs.borrow_mut().retain(|(id, _)| *id != "doc-b");
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        let to = bounds_of(window, part::tab("doc-a")).center();
        window.pointer_move(to, Some(MouseButton::Left), cx);
        window.pointer_up(to, MouseButton::Left, cx);
        window.render_frame(cx);
    });
    assert!(
        reordered.borrow().is_empty(),
        "dropping a closed tab back on the strip must not emit on_reorder: {:?}",
        reordered.borrow()
    );

    // 2. Start dragging doc-b (index 1), close doc-a (index 0) mid-drag so doc-b
    // shifts to index 0, then drop on doc-c (now index 1): from must be 0, not stale 1.
    *tabs.borrow_mut() = vec![("doc-a", "First"), ("doc-b", "Second"), ("doc-c", "Third")];
    settle(cx, window);
    on(cx, window, |window, cx| {
        let from = bounds_of(window, part::tab("doc-b")).center();
        let mid = point(from.x + px(24.), from.y);
        window.pointer_move(from, None, cx);
        window.pointer_down(from, MouseButton::Left, cx);
        window.pointer_move(mid, Some(MouseButton::Left), cx);
        window.render_frame(cx);
        assert!(cx.has_active_drag());
    });
    tabs.borrow_mut().retain(|(id, _)| *id != "doc-a");
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        let to = bounds_of(window, part::tab("doc-c")).center();
        window.pointer_move(to, Some(MouseButton::Left), cx);
        window.pointer_up(to, MouseButton::Left, cx);
        window.render_frame(cx);
    });
    assert_eq!(
        *reordered.borrow(),
        vec![("doc-b".to_owned(), 0, 1)],
        "on_reorder must use the dragged tab's current index after an earlier tab closes"
    );
}
