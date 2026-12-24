//! UI integration tests for [`fluent_components::dock`].
//!
//! The dock is upstream's. These prove it still works through this crate's
//! skin: a tab is chosen by pointer and by keyboard, a panel is closed, a tab
//! is dragged into another group and beside one, a split and a dock are
//! resized, a group is zoomed, a layout survives a save and a load, and
//! everything the skin draws is the Fluent theme's and follows it.

mod common;

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use common::{announced, bounds_of, mount, on, painted_boxes, painted_boxes_within};
use fluent_assets::IconName;
use fluent_components::dock::{
    self, DockArea, DockEvent, DockLayout, DockPanel, DockPlacement, DockSkin, Panel, PanelEvent,
    part,
};
use fluent_components::{
    Button, Dialog, FluentSize, Icon, List, ListRow, ListState, MenuItem, MenuList, Sizable as _,
    Tree, TreeItem, TreeState, change_control_size, documenttabs, menu, tooltip,
};
use fluent_theme::{ActiveFluentTheme as _, FluentAppearance, FluentTheme};
use fluent_tokens::BrandRamp;
use gpui_kit::base::{DialogHandle, LayoutDirection, TestSupportExt as _};
use gpui_kit::test::{TestEventExt as _, TestQueryExt as _, TestWindowExt as _};
use gpui_kit::{
    AnyElement, AnyWindowHandle, App, AppContext as _, Bounds, Context, Entity, EventEmitter,
    FocusHandle, Focusable, InputEvent as _, InteractiveElement as _, IntoElement, Keystroke,
    MouseButton, MouseMoveEvent, ParentElement as _, Pixels, Point, Render, Role, ScrollDelta,
    SharedString, Size, StatefulInteractiveElement as _, Styled as _, TestAppContext,
    VisualTestContext, Window, div, hsla, point, px, size,
};

/// The box the dock area is given.
const AREA: Size<Pixels> = size(px(720.), px(420.));
/// The window it is mounted in.
const WINDOW: Size<Pixels> = size(px(800.), px(520.));

/// A command that needs more than Fluent's 300px on one line.
const COMPARE: &str = "Compare this panel with the version saved before the last change";

const THEMES: [FluentAppearance; 3] = [
    FluentAppearance::Light,
    FluentAppearance::Dark,
    FluentAppearance::HighContrast,
];

/// A panel: its name on a surface the tests can find.
struct Page {
    name: &'static str,
    closable: bool,
    /// The words of its status icon, if it has one.
    status: Option<&'static str>,
    focus: FocusHandle,
}

impl Panel for Page {
    fn panel_name(&self) -> &'static str {
        self.name
    }

    fn closable(&self, _: &App) -> bool {
        self.closable
    }
}

impl DockPanel for Page {
    fn title(&self, _: &App) -> SharedString {
        SharedString::from(format!("{} page", self.name))
    }

    fn modified(&self, _: &App) -> bool {
        self.name == "Q3 budget"
    }

    fn status_icon(&self, _: &App) -> Option<(Icon, SharedString)> {
        self.status
            .map(|label| (Icon::new(IconName::LockClosed), label.into()))
    }

    fn tab_context_menu(&self, _: &mut Window, _: &App) -> MenuList {
        if self.name == "Q3 budget" {
            MenuList::new().entry(MenuItem::new("review-budget", "Review budget"))
        } else if self.name == "Wide menu" {
            MenuList::new()
                .with_max_width(px(600.))
                .entry(MenuItem::new("compare", COMPARE))
        } else {
            MenuList::new()
        }
    }
}

impl EventEmitter<PanelEvent> for Page {}

impl Focusable for Page {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .id(content(self.name))
            .test_support()
            .track_focus(&self.focus)
            .size_full()
            .child(self.name)
    }
}

/// The id of the surface the panel named `name` draws.
fn content(name: &str) -> SharedString {
    SharedString::from(format!("page-{name}"))
}

/// The key the skin gives the parts of `page`: its panel id.
fn key(page: &Entity<Page>) -> u64 {
    page.entity_id().as_u64()
}

fn tab(page: &Entity<Page>) -> (&'static str, u64) {
    (part::TAB, key(page))
}

/// A test window with a box for a dock area, and the area once there is one.
struct Stage {
    window: AnyWindowHandle,
    slot: Rc<RefCell<Option<Entity<DockArea>>>>,
}

impl Stage {
    fn open(cx: &mut TestAppContext) -> Self {
        let slot: Rc<RefCell<Option<Entity<DockArea>>>> = Rc::default();
        let window = mount(cx, WINDOW, {
            let slot = slot.clone();
            move |_, _| {
                vec![
                    div()
                        .id("stage")
                        .test_support()
                        .w(AREA.width)
                        .h(AREA.height)
                        .children(slot.borrow().clone())
                        .into_any_element(),
                ]
            }
        });
        Self { window, slot }
    }

    /// Panels named as given, each closable.
    fn pages<const N: usize>(
        &self,
        cx: &mut TestAppContext,
        names: [&'static str; N],
    ) -> [Entity<Page>; N] {
        on(cx, self.window, |_, cx| {
            names.map(|name| {
                cx.new(|cx| Page {
                    name,
                    closable: true,
                    status: None,
                    focus: cx.focus_handle(),
                })
            })
        })
    }

    /// A Fluent dock area laid out by `layout`, drawn in the stage.
    fn area(
        &self,
        cx: &mut TestAppContext,
        layout: impl FnOnce(&mut DockArea, &mut Window, &mut Context<DockArea>),
    ) -> Entity<DockArea> {
        let area = on(cx, self.window, |window, cx| {
            let area = cx.new(|cx| dock::dock_area("test", Some(1), window, cx));
            area.update(cx, |area, cx| layout(area, window, cx));
            area
        });
        *self.slot.borrow_mut() = Some(area.clone());
        self.settle(cx);
        area
    }

    /// Draws until the layout the area reconciled is on screen.
    fn settle(&self, cx: &mut TestAppContext) {
        cx.run_until_parked();
        on(cx, self.window, |window, cx| {
            window.render_frame(cx);
            window.render_frame(cx);
        });
        cx.run_until_parked();
        on(cx, self.window, |window, cx| window.render_frame(cx));
    }

    fn bounds(
        &self,
        cx: &mut TestAppContext,
        id: impl Into<gpui_kit::ElementId>,
    ) -> Bounds<Pixels> {
        on(cx, self.window, |window, _| bounds_of(window, id))
    }

    fn shows(&self, cx: &mut TestAppContext, name: &str) -> bool {
        on(cx, self.window, |window, _| {
            window
                .try_find(content(name))
                .is_some_and(|page| page.visible())
        })
    }

    fn selected(&self, cx: &mut TestAppContext, page: &Entity<Page>) -> bool {
        on(cx, self.window, |window, _| {
            window.find(tab(page)).selected() == Some(true)
        })
    }

    fn has_tab(&self, cx: &mut TestAppContext, page: &Entity<Page>) -> bool {
        on(cx, self.window, |window, _| {
            window.try_find(tab(page)).is_some()
        })
    }

    fn click(&self, cx: &mut TestAppContext, id: impl Into<gpui_kit::ElementId>) {
        on(cx, self.window, |window, cx| window.click(id, cx));
        self.settle(cx);
    }

    fn press(&self, cx: &mut TestAppContext, key: &str) {
        on(cx, self.window, |window, cx| window.press(key, cx));
        self.settle(cx);
    }

    fn drag(&self, cx: &mut TestAppContext, from: Point<Pixels>, to: Point<Pixels>) {
        on(cx, self.window, |window, cx| window.drag(from, to, cx));
        self.settle(cx);
    }
}

/// One group of `pages` in the centre.
fn one_group(stage: &Stage, cx: &mut TestAppContext, pages: &[&Entity<Page>]) -> Entity<DockArea> {
    stage.area(cx, |area, window, cx| {
        let mut tabs = DockLayout::tabs();
        for page in pages {
            tabs = tabs.panel_view(dock::panel((*page).clone()), cx);
        }
        area.set_center(tabs, window, cx);
    })
}

/// `left` and `right` side by side in the centre, the left one `width` wide.
fn two_groups(
    stage: &Stage,
    cx: &mut TestAppContext,
    left: &[&Entity<Page>],
    right: &[&Entity<Page>],
    width: Pixels,
) -> Entity<DockArea> {
    stage.area(cx, |area, window, cx| {
        let group = |pages: &[&Entity<Page>], cx: &mut Context<DockArea>| {
            let mut tabs = DockLayout::tabs();
            for page in pages {
                tabs = tabs.panel_view(dock::panel((*page).clone()), cx);
            }
            tabs
        };
        let layout = DockLayout::h_split()
            .child(group(left, cx), Some(width))
            .child(group(right, cx), None);
        area.set_center(layout, window, cx);
    })
}

#[gpui_kit::test]
fn clicking_a_tab_shows_its_panel(cx: &mut TestAppContext) {
    let stage = Stage::open(cx);
    let [alpha, beta] = stage.pages(cx, ["Alpha", "Beta"]);
    one_group(&stage, cx, &[&alpha, &beta]);

    assert!(stage.selected(cx, &alpha) && !stage.selected(cx, &beta));
    assert!(stage.shows(cx, "Alpha") && !stage.shows(cx, "Beta"));

    stage.click(cx, tab(&beta));
    assert!(stage.selected(cx, &beta) && !stage.selected(cx, &alpha));
    assert!(stage.shows(cx, "Beta") && !stage.shows(cx, "Alpha"));
    // The panel is told, which is upstream's doing: choosing a tab moves
    // focus into the panel it shows.
    let focused = on(cx, stage.window, |window, cx| {
        beta.read(cx).focus.is_focused(window)
    });
    assert!(focused, "choosing a tab focuses its panel");
}

#[gpui_kit::test]
fn the_keyboard_moves_between_tabs_chooses_one_and_closes_it(cx: &mut TestAppContext) {
    let stage = Stage::open(cx);
    let [alpha, beta, gamma] = stage.pages(cx, ["Alpha", "Beta", "Gamma"]);
    one_group(&stage, cx, &[&alpha, &beta, &gamma]);
    let focused = |stage: &Stage, cx: &mut TestAppContext, page: &Entity<Page>| {
        on(cx, stage.window, |window, _| {
            window.find(tab(page)).focused() == Some(true)
        })
    };

    // The first tab stop in the window is the first tab.
    on(cx, stage.window, |window, cx| window.focus_next(cx));
    stage.settle(cx);
    assert!(focused(&stage, cx, &alpha));

    stage.press(cx, "right");
    assert!(focused(&stage, cx, &beta));
    assert!(
        stage.selected(cx, &beta),
        "moving focus also selects the tab"
    );
    stage.press(cx, "end");
    assert!(focused(&stage, cx, &gamma));
    stage.press(cx, "right");
    assert!(focused(&stage, cx, &alpha), "focus wraps past the last tab");
    stage.press(cx, "left");
    assert!(
        focused(&stage, cx, &gamma),
        "focus wraps before the first tab"
    );
    stage.press(cx, "home");
    assert!(focused(&stage, cx, &alpha));
    stage.press(cx, "right");

    // Keyboard focus is ringed in Fluent's double-stroke indicator, inside the tab.
    let (ring, width) = cx.update(|cx| {
        let theme = cx.fluent();
        (theme.colors.stroke_focus_2, theme.stroke.thick)
    });
    let within = stage.bounds(cx, tab(&beta));
    on(cx, stage.window, |window, _| {
        assert!(
            painted_boxes_within(window, within)
                .iter()
                .any(|painted| painted.bounds == within
                    && painted.border_color == ring
                    && painted.has_uniform_border(width)),
            "the focused tab is ringed in colorStrokeFocus2"
        );
    });

    assert!(stage.selected(cx, &beta) && stage.shows(cx, "Beta"));
    stage.press(cx, "enter");
    assert!(on(cx, stage.window, |window, cx| beta
        .read(cx)
        .focus
        .is_focused(window)));
    stage.press(cx, "tab");
    assert!(focused(&stage, cx, &beta));
    stage.press(cx, "delete");
    assert!(!stage.has_tab(cx, &beta), "Delete closes the focused tab");
    assert!(stage.has_tab(cx, &alpha) && stage.has_tab(cx, &gamma));
}

#[gpui_kit::test]
fn the_close_button_removes_the_panel_from_the_area(cx: &mut TestAppContext) {
    let stage = Stage::open(cx);
    let [alpha, beta] = stage.pages(cx, ["Alpha", "Beta"]);
    let area = one_group(&stage, cx, &[&alpha, &beta]);
    let removed = |cx: &mut TestAppContext, page: &Entity<Page>| {
        let id = dock::PanelId::from(page.entity_id());
        cx.update(|cx| area.read(cx).panel(id).is_none())
    };

    let hover = stage.bounds(cx, tab(&beta)).center();
    on(cx, stage.window, |window, cx| {
        window.pointer_move(hover, None, cx)
    });
    stage.settle(cx);
    stage.click(cx, (part::CLOSE, key(&beta)));
    assert!(!stage.has_tab(cx, &beta));
    assert!(removed(cx, &beta));
    // Closing a tab that was not shown leaves the shown one alone.
    assert!(stage.selected(cx, &alpha) && stage.shows(cx, "Alpha"));
    assert!(!removed(cx, &alpha));
}

#[gpui_kit::test]
fn a_panel_that_may_not_be_closed_has_no_close_button(cx: &mut TestAppContext) {
    let stage = Stage::open(cx);
    let [alpha, beta] = stage.pages(cx, ["Alpha", "Beta"]);
    cx.update(|cx| beta.update(cx, |page, _| page.closable = false));
    one_group(&stage, cx, &[&alpha, &beta]);

    on(cx, stage.window, |window, _| {
        assert!(window.try_find((part::CLOSE, key(&alpha))).is_some());
        assert!(window.try_find((part::CLOSE, key(&beta))).is_none());
    });
    // Delete does not close it either.
    on(cx, stage.window, |window, cx| window.focus_next(cx));
    stage.settle(cx);
    stage.press(cx, "right");
    stage.press(cx, "delete");
    assert!(stage.has_tab(cx, &beta));
}

#[gpui_kit::test]
fn keyboard_and_pointer_reorder_a_group_without_changing_selection(cx: &mut TestAppContext) {
    let stage = Stage::open(cx);
    let [alpha, beta, gamma] = stage.pages(cx, ["Alpha", "Beta", "Gamma"]);
    one_group(&stage, cx, &[&alpha, &beta, &gamma]);
    let before = |cx: &mut TestAppContext, left, right| {
        stage.bounds(cx, tab(left)).left() < stage.bounds(cx, tab(right)).left()
    };

    stage.press(cx, "tab");
    stage.press(cx, "ctrl-shift-pagedown");
    assert!(before(cx, &beta, &alpha));
    assert!(stage.selected(cx, &alpha));
    stage.press(cx, "ctrl-shift-pageup");
    assert!(before(cx, &alpha, &beta));

    let from = stage.bounds(cx, tab(&gamma)).center();
    let to = stage.bounds(cx, tab(&beta)).center();
    stage.drag(cx, from, to);
    assert!(before(cx, &gamma, &beta));
    assert!(stage.selected(cx, &alpha));
}

#[gpui_kit::test]
fn reordering_back_to_the_start_in_rtl_keeps_the_tab_visible(cx: &mut TestAppContext) {
    let stage = Stage::open(cx);
    cx.update(|cx| LayoutDirection::Rtl.set_global(cx));
    let pages = stage.pages(cx, ["A", "B", "C", "D", "E", "F", "G", "H"]);
    one_group(&stage, cx, &pages.iter().collect::<Vec<_>>());
    stage.press(cx, "tab");
    stage.press(cx, "ctrl-shift-pageup");
    assert!(stage.bounds(cx, tab(&pages[0])).left() < stage.bounds(cx, tab(&pages[1])).left());
    stage.press(cx, "ctrl-shift-pagedown");
    assert_eq!(
        stage.bounds(cx, tab(&pages[0])).right(),
        stage.bounds(cx, documenttabs::part::LIST).right()
    );
}

#[gpui_kit::test]
fn a_modified_panel_is_announced_and_supplies_its_context_menu(cx: &mut TestAppContext) {
    let stage = Stage::open(cx);
    let [budget, photos] = stage.pages(cx, ["Q3 budget", "Holiday photos"]);
    one_group(&stage, cx, &[&budget, &photos]);

    on(cx, stage.window, |window, _| {
        // Its tab shows no dot, and keeps its close button.
        assert!(window.try_find(documenttabs::part::UNSAVED).is_none());
        for page in [&budget, &photos] {
            let id = documenttabs::part::unsaved(&key(page).to_string());
            assert!(window.try_find(id).is_none());
            assert!(window.try_find((part::CLOSE, key(page))).is_some());
        }
        for (page, expected) in [(&budget, Some("Modified")), (&photos, None)] {
            assert_eq!(window.find(tab(page)).description(), expected);
        }
    });
    stage.press(cx, "tab");
    stage.press(cx, "shift-f10");
    on(cx, stage.window, |window, _| {
        assert!(
            window
                .find_all_by_role(Role::MenuItem)
                .iter()
                .any(|item| item.label() == Some("Review budget"))
        );
    });
}

fn set_status(cx: &mut TestAppContext, page: &Entity<Page>, status: Option<&'static str>) {
    cx.update(|cx| {
        page.update(cx, |page, cx| {
            page.status = status;
            cx.notify();
        })
    });
}

/// Checks that the tab of `page` has a status icon that stands for `status`, or
/// none.
#[track_caller]
fn assert_status(
    stage: &Stage,
    cx: &mut TestAppContext,
    page: &Entity<Page>,
    status: Option<&str>,
    case: &str,
) {
    on(cx, stage.window, |window, _| {
        let icon = window
            .within(tab(page))
            .try_find(documenttabs::part::STATUS_ICON)
            .map(|icon| icon.bounds().size);
        assert_eq!(icon, status.map(|_| size(px(16.), px(16.))), "{case}");
        assert_eq!(window.find(tab(page)).description(), status, "{case}");
    });
}

/// The icon a panel gives is on its tab, between the title and the close button,
/// and its words are in the description and the all-tabs menu. A panel that
/// gives none has a tab as it was.
#[gpui_kit::test]
fn a_panels_status_icon_is_on_its_tab_and_in_the_all_tabs_menu(cx: &mut TestAppContext) {
    for tier in [FluentSize::Medium, FluentSize::Small] {
        cx.update(|cx| change_control_size(tier, cx));
        let stage = Stage::open(cx);
        let [budget, notes, photos] = stage.pages(cx, ["Q3 budget", "Notes", "Photos"]);
        one_group(&stage, cx, &[&budget, &notes, &photos]);
        let plain = [&budget, &notes, &photos].map(|page| stage.bounds(cx, tab(page)).size);
        for page in [&budget, &notes] {
            set_status(cx, page, Some("Read-only"));
        }
        stage.settle(cx);

        assert_status(&stage, cx, &notes, Some("Read-only"), "Notes");
        assert_status(&stage, cx, &photos, None, "Photos");
        assert_eq!(stage.bounds(cx, tab(&photos)).size, plain[2]);
        let gap = if tier == FluentSize::Small { 4. } else { 6. };
        for (page, before) in [(&budget, plain[0]), (&notes, plain[1])] {
            let after = stage.bounds(cx, tab(page)).size;
            assert_eq!(after.width, before.width + px(16. + gap), "{tier:?}");
            assert_eq!(after.height, before.height, "{tier:?}");
            on(cx, stage.window, |window, _| {
                let title = window.within(tab(page)).find(documenttabs::part::TITLE);
                let icon = window
                    .within(tab(page))
                    .find(documenttabs::part::STATUS_ICON);
                let close = window.find((part::CLOSE, key(page)));
                assert!(title.bounds().right() <= icon.bounds().left(), "{tier:?}");
                assert!(icon.bounds().right() <= close.bounds().left(), "{tier:?}");
            });
        }

        on(cx, stage.window, |window, _| {
            assert_eq!(
                window.find(tab(&budget)).description(),
                Some("Modified. Read-only")
            );
        });
        // The menu's text is not observed, but right to left its box is as wide
        // as its words.
        cx.update(|cx| LayoutDirection::Rtl.set_global(cx));
        stage.settle(cx);
        stage.click(cx, documenttabs::part::ALL_TABS);
        on(cx, stage.window, |window, cx| {
            let size = cx.fluent().typography.caption_2.size;
            for (page, words) in [
                (&budget, Some("Modified · Read-only")),
                (&notes, Some("Read-only")),
                (&photos, None),
            ] {
                let shown = window
                    .within(documenttabs::part::all_tabs_item(&key(page).to_string()))
                    .try_find(menu::part::SUB_TEXT)
                    .map(|text| text.bounds().size.width);
                let words = words.map(|words| {
                    let run = window.text_style().to_run(words.len());
                    let line = window.text_system().layout_line(words, size, &[run], None);
                    line.width.ceil()
                });
                assert_eq!(shown, words, "{tier:?}");
            }
        });
        cx.update(|cx| LayoutDirection::Ltr.set_global(cx));
    }
}

/// In a narrow pane the title gives way, not the icon.
#[gpui_kit::test]
fn a_narrow_pane_keeps_a_status_icon_whole(cx: &mut TestAppContext) {
    for tier in [FluentSize::Medium, FluentSize::Small] {
        cx.update(|cx| change_control_size(tier, cx));
        for width in [240., 160., 100.] {
            let stage = Stage::open(cx);
            let [long, other] =
                stage.pages(cx, ["Household spending of the last three years", "Other"]);
            two_groups(&stage, cx, &[&long], &[&other], px(width));
            set_status(cx, &long, Some("Read-only"));
            stage.settle(cx);

            let case = format!("{tier:?} at {width}px");
            assert_status(&stage, cx, &long, Some("Read-only"), &case);
            on(cx, stage.window, |window, _| {
                let tab_box = bounds_of(window, tab(&long));
                let within = window.within(tab(&long));
                let title = within.find(documenttabs::part::TITLE).bounds();
                let icon = within.find(documenttabs::part::STATUS_ICON).bounds();
                let close = bounds_of(window, (part::CLOSE, key(&long)));
                assert!(tab_box.left() <= title.left(), "{case}");
                assert!(title.right() <= icon.left(), "{case}");
                assert!(icon.right() <= close.left(), "{case}");
                assert!(close.right() <= tab_box.right(), "{case}");
            });
        }
    }
}

/// A panel that notifies brings the frame its tab changes in, whether it is the
/// one shown, which is drawn as a cached view, or one behind it, which is not
/// drawn at all.
#[gpui_kit::test]
fn a_changed_status_icon_is_drawn_without_anything_else(cx: &mut TestAppContext) {
    let stage = Stage::open(cx);
    let [shown, hidden] = stage.pages(cx, ["Shown", "Hidden"]);
    one_group(&stage, cx, &[&shown, &hidden]);
    // From here on no frame is asked for: the change has to bring its own.
    for page in [&shown, &hidden] {
        for status in [Some("Read-only"), Some("Offline"), None] {
            set_status(cx, page, status);
            cx.run_until_parked();
            assert_status(&stage, cx, page, status, &format!("{status:?}"));
        }
    }
}

/// The tab keeps its icon while it is dragged and in the pane it is dropped in,
/// where it follows the panel as before.
#[gpui_kit::test]
fn a_status_icon_goes_with_its_panel_to_another_pane(cx: &mut TestAppContext) {
    let stage = Stage::open(cx);
    let [alpha, beta, gamma] = stage.pages(cx, ["Alpha", "Beta", "Gamma"]);
    two_groups(&stage, cx, &[&alpha, &beta], &[&gamma], px(360.));
    set_status(cx, &beta, Some("Read-only"));
    stage.settle(cx);

    let target = stage.bounds(cx, tab(&gamma));
    let from = stage.bounds(cx, tab(&beta)).center();
    let to = target.center();
    on(cx, stage.window, |window, cx| {
        window.pointer_move(from, None, cx);
        window.pointer_down(from, MouseButton::Left, cx);
        for step in 1..=6 {
            let along = step as f32 / 6.;
            let at = point(
                from.x + (to.x - from.x) * along,
                from.y + (to.y - from.y) * along,
            );
            window.pointer_move(at, Some(MouseButton::Left), cx);
            window.render_frame(cx);
        }
        assert!(cx.has_active_drag());
    });
    assert_status(&stage, cx, &beta, Some("Read-only"), "while dragged");

    on(cx, stage.window, |window, cx| {
        window.pointer_up(to, MouseButton::Left, cx);
    });
    stage.settle(cx);
    assert_eq!(stage.bounds(cx, tab(&beta)).left(), target.left());
    assert_status(&stage, cx, &beta, Some("Read-only"), "dropped");
    assert_status(&stage, cx, &alpha, None, "Alpha");
    assert_status(&stage, cx, &gamma, None, "Gamma");

    set_status(cx, &beta, None);
    cx.run_until_parked();
    assert_status(&stage, cx, &beta, None, "changed there");
}

#[gpui_kit::test]
fn a_tabs_context_menu_has_the_maximum_width_of_its_list(cx: &mut TestAppContext) {
    let stage = Stage::open(cx);
    let [page] = stage.pages(cx, ["Wide menu"]);
    one_group(&stage, cx, &[&page]);
    stage.press(cx, "tab");
    stage.press(cx, "shift-f10");

    let surface = stage.bounds(cx, menu::part::SURFACE);
    assert!(
        surface.size.width > px(300.) && surface.size.width <= px(600.),
        "{surface:?}"
    );
    assert_eq!(stage.bounds(cx, "compare").size.height, px(32.));
}

#[gpui_kit::test]
fn adding_a_panel_that_overflows_reveals_its_tab(cx: &mut TestAppContext) {
    let stage = Stage::open(cx);
    let pages = stage.pages(cx, ["A", "B", "C", "D", "E", "F", "G", "H"]);
    let area = one_group(&stage, cx, &[&pages[0], &pages[1]]);
    for page in &pages[2..] {
        on(cx, stage.window, |window, cx| {
            area.update(cx, |area, cx| {
                area.add_panel_view(
                    dock::panel(page.clone()),
                    DockPlacement::Center,
                    None,
                    window,
                    cx,
                )
            });
        });
        stage.settle(cx);
        if on(cx, stage.window, |window, _| {
            window.try_find(documenttabs::part::SCROLL_END).is_some()
        }) {
            assert!(stage.selected(cx, page));
            let list = stage.bounds(cx, documenttabs::part::LIST);
            let selected = stage.bounds(cx, tab(page));
            assert!(
                selected.right() <= list.right() + px(0.5),
                "{selected:?} must fit {list:?}"
            );
            return;
        }
    }
    panic!("the added panels must overflow the group");
}

#[gpui_kit::test]
fn the_all_tabs_menu_selects_a_panel_outside_the_viewport(cx: &mut TestAppContext) {
    let stage = Stage::open(cx);
    let pages = stage.pages(
        cx,
        [
            "Q3 budget",
            "Holiday photos",
            "Upcoming trips",
            "Shared collections",
            "Household spending",
            "Reservations",
            "Downloads",
            "Activity",
        ],
    );
    one_group(&stage, cx, &pages.iter().collect::<Vec<_>>());

    on(cx, stage.window, |window, _| {
        assert!(window.try_find(documenttabs::part::SCROLL_END).is_some());
    });
    stage.click(cx, documenttabs::part::ALL_TABS);
    let activity = pages.last().unwrap();
    stage.click(
        cx,
        documenttabs::part::all_tabs_item(&key(activity).to_string()),
    );
    assert!(stage.selected(cx, activity));
    assert!(stage.shows(cx, "Activity"));
}

#[gpui_kit::test]
fn a_cut_tab_is_chosen_where_its_close_button_was(cx: &mut TestAppContext) {
    for direction in [LayoutDirection::Ltr, LayoutDirection::Rtl] {
        cx.update(|cx| LayoutDirection::set_global(direction, cx));
        let stage = Stage::open(cx);
        let pages = stage.pages(
            cx,
            [
                "Holiday photos",
                "Upcoming trips",
                "Shared collections",
                "Household spending",
                "Reservations",
                "Downloads",
                "Activity",
                "Recipes",
            ],
        );
        one_group(&stage, cx, &pages.iter().collect::<Vec<_>>());
        let page = &pages[1];
        let close = (part::CLOSE, key(page));

        // Scrolls until the title starts a little outside the strip.
        on(cx, stage.window, |window, cx| {
            let list = bounds_of(window, documenttabs::part::LIST);
            let title = window.within(tab(page)).find(documenttabs::part::TITLE);
            let step = if direction.is_rtl() {
                list.right() + px(6.) - title.bounds().right()
            } else {
                list.left() - px(6.) - title.bounds().left()
            };
            window.scroll(
                documenttabs::part::LIST,
                ScrollDelta::Pixels(point(step, px(0.))),
                cx,
            );
        });
        stage.settle(cx);
        let place = stage.bounds(cx, close).center();
        on(cx, stage.window, |window, cx| {
            window.pointer_move(place, None, cx);
        });
        stage.settle(cx);
        on(cx, stage.window, |window, _| {
            assert!(!window.find(close).visible(), "{direction:?}");
        });

        on(cx, stage.window, |window, cx| {
            window.pointer_down(place, MouseButton::Left, cx);
            window.pointer_up(place, MouseButton::Left, cx);
        });
        stage.settle(cx);
        assert!(stage.has_tab(cx, page), "{direction:?}");
        assert!(stage.selected(cx, page), "{direction:?}");
        on(cx, stage.window, |window, _| {
            assert!(window.find(close).visible(), "{direction:?}");
        });
    }
}

#[gpui_kit::test]
fn dragging_a_tab_onto_another_groups_tab_moves_the_panel_there(cx: &mut TestAppContext) {
    let stage = Stage::open(cx);
    let [alpha, beta, gamma] = stage.pages(cx, ["Alpha", "Beta", "Gamma"]);
    two_groups(&stage, cx, &[&alpha, &beta], &[&gamma], px(360.));
    let before = stage.bounds(cx, tab(&gamma));
    assert!(stage.bounds(cx, tab(&beta)).right() < before.left());

    let from = stage.bounds(cx, tab(&beta)).center();
    stage.drag(cx, from, before.center());

    // Beta took Gamma's slot in the right group, and is the one shown there.
    let (beta_tab, gamma_tab) = (stage.bounds(cx, tab(&beta)), stage.bounds(cx, tab(&gamma)));
    assert_eq!(beta_tab.origin, before.origin);
    assert!(gamma_tab.left() >= beta_tab.right());
    assert!(stage.selected(cx, &beta) && stage.shows(cx, "Beta"));
    assert!(!stage.shows(cx, "Gamma"));
    // The left group is left with Alpha.
    assert!(stage.selected(cx, &alpha) && stage.shows(cx, "Alpha"));
}

#[gpui_kit::test]
fn dragging_a_tab_over_a_panels_edge_outlines_the_split_and_makes_it(cx: &mut TestAppContext) {
    let stage = Stage::open(cx);
    let [alpha, beta, gamma] = stage.pages(cx, ["Alpha", "Beta", "Gamma"]);
    two_groups(&stage, cx, &[&alpha, &beta], &[&gamma], px(360.));
    let target = stage.bounds(cx, content("Gamma"));
    let from = stage.bounds(cx, tab(&beta)).center();
    // Well inside the right edge of Gamma's panel: a split to its right.
    let to = point(target.right() - px(20.), target.center().y);

    on(cx, stage.window, |window, cx| {
        window.pointer_move(from, None, cx);
        window.pointer_down(from, MouseButton::Left, cx);
        for step in 1..=8 {
            let fraction = step as f32 / 8.;
            window.pointer_move(
                point(
                    from.x + (to.x - from.x) * fraction,
                    from.y + (to.y - from.y) * fraction,
                ),
                Some(MouseButton::Left),
                cx,
            );
            window.render_frame(cx);
        }
    });

    // While the tab is held there, the half it would take is outlined.
    let (stroke, width, radius) = cx.update(|cx| {
        let theme = cx.fluent();
        (
            theme.colors.brand_stroke_1,
            theme.stroke.thicker,
            theme.radius.medium,
        )
    });
    let outline = stage.bounds(cx, part::DROP_INDICATOR);
    assert!(
        outline.left() >= target.center().x - px(1.) && outline.right() <= target.right() + px(1.),
        "the outline is the right half of the panel: {outline:?} in {target:?}"
    );
    on(cx, stage.window, |window, _| {
        assert!(
            painted_boxes(window)
                .iter()
                .any(|painted| painted.bounds == outline
                    && painted.border_color == stroke
                    && painted.has_uniform_border(width)
                    && painted.has_uniform_radius(radius)
                    && painted.background == gpui_kit::Hsla { a: 0., ..stroke }.into()),
            "the outline is colorBrandStroke1 at strokeWidthThicker, with no fill"
        );
    });

    on(cx, stage.window, |window, cx| {
        window.pointer_up(to, MouseButton::Left, cx);
    });
    stage.settle(cx);

    // Beta is now its own group to the right of Gamma, and both are shown.
    assert!(on(cx, stage.window, |window, _| window
        .try_find(part::DROP_INDICATOR)
        .is_none()));
    assert!(stage.shows(cx, "Gamma") && stage.shows(cx, "Beta") && stage.shows(cx, "Alpha"));
    let (gamma_page, beta_page) = (
        stage.bounds(cx, content("Gamma")),
        stage.bounds(cx, content("Beta")),
    );
    assert!(beta_page.left() >= gamma_page.right());
    assert!(stage.bounds(cx, tab(&beta)).left() >= gamma_page.right());
}

#[gpui_kit::test]
fn dragging_a_divider_resizes_the_split(cx: &mut TestAppContext) {
    let stage = Stage::open(cx);
    let [alpha, gamma] = stage.pages(cx, ["Alpha", "Gamma"]);
    two_groups(&stage, cx, &[&alpha], &[&gamma], px(300.));
    let before = (
        stage.bounds(cx, content("Alpha")),
        stage.bounds(cx, content("Gamma")),
    );
    assert_eq!(before.0.size.width, px(300.));

    let divider = on(cx, stage.window, |window, _| {
        let dividers = window.find_all(part::DIVIDER);
        assert_eq!(dividers.len(), 1, "one divider between two groups");
        dividers[0].bounds()
    });
    assert_eq!(divider.size.width, px(1.), "the divider is a hairline");
    // The split follows the pointer, so start on the line's own edge.
    let from = point(divider.left(), divider.center().y);
    stage.drag(cx, from, point(from.x + px(60.), from.y));

    let after = (
        stage.bounds(cx, content("Alpha")),
        stage.bounds(cx, content("Gamma")),
    );
    assert_eq!(after.0.size.width, px(360.));
    assert_eq!(after.1.size.width, before.1.size.width - px(60.));
}

#[gpui_kit::test]
fn dragging_a_docks_edge_resizes_it_and_says_the_layout_changed(cx: &mut TestAppContext) {
    let stage = Stage::open(cx);
    let [main, side] = stage.pages(cx, ["Main", "Side"]);
    let area = stage.area(cx, |area, window, cx| {
        area.set_center(
            DockLayout::tabs().panel_view(dock::panel(main.clone()), cx),
            window,
            cx,
        );
        area.set_dock(
            DockPlacement::Left,
            DockLayout::tabs().panel_view(dock::panel(side.clone()), cx),
            window,
            cx,
        );
        area.set_dock_size(DockPlacement::Left, px(200.), window, cx);
    });
    let changes = Rc::new(Cell::new(0));
    cx.update(|cx| {
        let changes = changes.clone();
        cx.subscribe(&area, move |_, event: &DockEvent, _| {
            if matches!(event, DockEvent::LayoutChanged) {
                changes.set(changes.get() + 1);
            }
        })
        .detach();
    });
    assert_eq!(stage.bounds(cx, content("Side")).size.width, px(200.));

    // The dock's edge follows the pointer, which starts inside the band the
    // edge is grabbed by.
    let edge = stage.bounds(cx, "dock-edge-left");
    let from = edge.center();
    let to = point(from.x + px(48.), from.y);
    let heard = changes.get();
    stage.drag(cx, from, to);

    let width = to.x - stage.bounds(cx, "stage").left();
    assert!(width > px(240.) && width < px(250.));
    assert_eq!(stage.bounds(cx, content("Side")).size.width, width);
    assert_eq!(
        cx.update(|cx| area.read(cx).dock_size(DockPlacement::Left)),
        Some(width)
    );
    assert_eq!(
        changes.get(),
        heard + 1,
        "ending a dock resize must tell subscribers once that there is a new size to save"
    );

    // Closing the dock leaves nothing of it; opening it restores the size.
    on(cx, stage.window, |window, cx| {
        area.update(cx, |area, cx| {
            area.toggle_dock(DockPlacement::Left, window, cx)
        })
    });
    stage.settle(cx);
    assert!(!stage.shows(cx, "Side"));
    assert_eq!(
        stage.bounds(cx, content("Main")).size.width,
        AREA.width,
        "a closed dock keeps no strip"
    );
    on(cx, stage.window, |window, cx| {
        area.update(cx, |area, cx| {
            area.toggle_dock(DockPlacement::Left, window, cx)
        })
    });
    stage.settle(cx);
    assert_eq!(stage.bounds(cx, content("Side")).size.width, width);
}

#[gpui_kit::test]
fn the_zoom_button_fills_the_area_with_the_group_and_restores_it(cx: &mut TestAppContext) {
    let stage = Stage::open(cx);
    let [alpha, gamma] = stage.pages(cx, ["Alpha", "Gamma"]);
    let area = two_groups(&stage, cx, &[&alpha], &[&gamma], px(300.));
    let button = |cx: &mut TestAppContext, label: &str| {
        on(cx, stage.window, |window, _| {
            window
                .find_all_by_role(Role::Button)
                .into_iter()
                .filter(|button| button.label() == Some(label))
                .map(|button| button.path().last().expect("an id").clone())
                .collect::<Vec<_>>()
        })
    };

    let maximize = button(cx, "Maximize");
    assert_eq!(maximize.len(), 2, "each group offers to fill the area");
    stage.click(cx, maximize[0].clone());
    assert!(cx.update(|cx| area.read(cx).is_zoomed()));
    assert!(stage.shows(cx, "Alpha") && !stage.shows(cx, "Gamma"));
    assert_eq!(stage.bounds(cx, content("Alpha")).size.width, AREA.width);

    let restore = button(cx, "Restore");
    assert_eq!(restore.len(), 1);
    stage.click(cx, restore[0].clone());
    assert!(!cx.update(|cx| area.read(cx).is_zoomed()));
    assert!(stage.shows(cx, "Alpha") && stage.shows(cx, "Gamma"));
    assert_eq!(stage.bounds(cx, content("Alpha")).size.width, px(300.));
}

#[gpui_kit::test]
fn a_layout_survives_a_save_and_a_load(cx: &mut TestAppContext) {
    let stage = Stage::open(cx);
    let [alpha, gamma] = stage.pages(cx, ["Alpha", "Gamma"]);
    let area = two_groups(&stage, cx, &[&alpha], &[&gamma], px(300.));
    cx.update(|cx| {
        for name in ["Alpha", "Gamma"] {
            dock::register_panel(cx, name, move |_, _, cx| {
                dock::panel(cx.new(|cx| Page {
                    name,
                    closable: true,
                    status: None,
                    focus: cx.focus_handle(),
                }))
            });
        }
    });

    let saved = cx.update(|cx| area.read(cx).dump(cx));
    // Empty the area, then put the saved layout back.
    on(cx, stage.window, |window, cx| {
        area.update(cx, |area, cx| {
            area.set_center(DockLayout::tabs(), window, cx)
        })
    });
    stage.settle(cx);
    assert!(!stage.shows(cx, "Alpha") && !stage.shows(cx, "Gamma"));

    on(cx, stage.window, |window, cx| {
        area.update(cx, |area, cx| area.load(saved, window, cx))
            .expect("the saved layout loads")
    });
    stage.settle(cx);
    assert!(stage.shows(cx, "Alpha") && stage.shows(cx, "Gamma"));
    assert_eq!(stage.bounds(cx, content("Alpha")).size.width, px(300.));
    // The rebuilt panels came through `dock::panel`, so their tabs are titled.
    on(cx, stage.window, |window, _| {
        let labels: Vec<_> = window
            .find_all_by_role(Role::Tab)
            .iter()
            .map(|tab| tab.label().unwrap_or_default().to_owned())
            .collect();
        assert_eq!(labels, ["Alpha page", "Gamma page"]);
    });
}

#[gpui_kit::test]
fn a_panel_without_the_handle_is_titled_by_its_name(cx: &mut TestAppContext) {
    let stage = Stage::open(cx);
    let [alpha, beta] = stage.pages(cx, ["Alpha", "Beta"]);
    stage.area(cx, |area, window, cx| {
        area.set_center(
            DockLayout::tabs()
                .panel_view(dock::panel(alpha.clone()), cx)
                // Base's own way in: the bare entity, with no presentation.
                .panel(beta.clone()),
            window,
            cx,
        );
    });
    on(cx, stage.window, |window, _| {
        assert_eq!(window.find(tab(&alpha)).label(), Some("Alpha page"));
        assert_eq!(window.find(tab(&beta)).label(), Some("Beta"));
    });
    // It still behaves as a tab.
    stage.click(cx, tab(&beta));
    assert!(stage.shows(cx, "Beta"));
}

#[gpui_kit::test]
fn the_tabs_and_the_panel_are_named_for_assistive_technology(cx: &mut TestAppContext) {
    let stage = Stage::open(cx);
    let [alpha, beta] = stage.pages(cx, ["Alpha", "Beta"]);
    one_group(&stage, cx, &[&alpha, &beta]);

    on(cx, stage.window, |window, _| {
        let tabs = window.find_all_by_role(Role::Tab);
        let read: Vec<_> = tabs
            .iter()
            .map(|tab| (tab.label().unwrap_or_default().to_owned(), tab.selected()))
            .collect();
        assert_eq!(
            read,
            [
                ("Alpha page".to_owned(), Some(true)),
                ("Beta page".to_owned(), Some(false)),
            ]
        );
        let close = window.find((part::CLOSE, key(&beta)));
        assert_eq!(close.role(), Some(Role::Button));
        assert_eq!(close.label(), Some("Close Beta page"));
    });

    // The tab list and the panel are not observed elements, so read the tree
    // assistive technology is given.
    VisualTestContext::from_window(stage.window, cx).simulate_accessibility_activation();
    let tree = on(cx, stage.window, |window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
        window
            .debug_a11y_tree_json()
            .expect("an accessibility tree once assistive technology is connected")
    });
    let tree: serde_json::Value = serde_json::from_str(&tree).expect("the tree is JSON");
    let mut roles = Vec::new();
    let mut pending = vec![&tree];
    while let Some(value) = pending.pop() {
        match value {
            serde_json::Value::Object(node) => {
                if let Some(aria) = node.get("aria")
                    && let Some(role) = aria.get("role").and_then(|role| role.as_str())
                {
                    let label = aria
                        .get("label")
                        .and_then(|label| label.as_str())
                        .unwrap_or_default();
                    roles.push((role.to_owned(), label.to_owned()));
                }
                pending.extend(node.values());
            }
            serde_json::Value::Array(items) => pending.extend(items),
            _ => {}
        }
    }
    let has = |role: &str, label: &str| {
        roles
            .iter()
            .any(|(found, name)| found == role && name == label)
    };
    assert!(
        has("TabList", "Panel tabs"),
        "the strip is a tab list: {roles:?}"
    );
    assert!(
        has("TabPanel", "Alpha page"),
        "the shown panel is a tab panel named for its tab: {roles:?}"
    );
    assert!(has("Button", "Maximize"), "{roles:?}");
}

// AccessKit counts places from 0, and the platforms add one; they read the
// set's size from the tab's list, never from the tab.
#[gpui_kit::test]
fn a_screen_reader_hears_each_tabs_place_in_its_group(cx: &mut TestAppContext) {
    let stage = Stage::open(cx);
    let [alpha, beta, gamma, delta] = stage.pages(cx, ["Alpha", "Beta", "Gamma", "Delta"]);
    two_groups(&stage, cx, &[&alpha, &beta, &gamma], &[&delta], px(400.));

    let nodes = announced(cx, stage.window);
    let mut sizes: Vec<Option<u64>> = nodes
        .iter()
        .filter(|(_, aria)| aria["role"] == "TabList")
        .map(|(_, aria)| aria["size_of_set"].as_u64())
        .collect();
    sizes.sort();
    assert_eq!(
        sizes,
        [Some(1), Some(3)],
        "each tab list says how many tabs"
    );

    let place = |name: &str| {
        let found: Vec<Option<u64>> = nodes
            .iter()
            .filter(|(_, aria)| aria["role"] == "Tab" && aria["label"] == format!("{name} page"))
            .map(|(_, aria)| aria["position_in_set"].as_u64())
            .collect();
        assert_eq!(found.len(), 1, "one tab is {name}");
        found[0]
    };
    assert_eq!(place("Alpha"), Some(0));
    assert_eq!(place("Beta"), Some(1));
    assert_eq!(place("Gamma"), Some(2));
    assert_eq!(place("Delta"), Some(0), "a group counts its own tabs");
}

// A zoomed group is drawn under the area, not under its split, so its parts
// are other elements than before. The zoom button must still be the one with
// the keyboard, or Tab has nowhere to go from.
#[gpui_kit::test]
fn zooming_from_the_keyboard_leaves_the_focus_on_the_zoom_button(cx: &mut TestAppContext) {
    let stage = Stage::open(cx);
    let [alpha, gamma] = stage.pages(cx, ["Alpha", "Gamma"]);
    let area = two_groups(&stage, cx, &[&alpha], &[&gamma], px(300.));
    let focused_button = |cx: &mut TestAppContext| {
        on(cx, stage.window, |window, _| {
            window
                .find_all_by_role(Role::Button)
                .into_iter()
                .find(|button| button.focused() == Some(true))
                .and_then(|button| button.label().map(str::to_owned))
        })
    };
    let tab_focused = |cx: &mut TestAppContext, page: &Entity<Page>| {
        on(cx, stage.window, |window, _| {
            window.find(tab(page)).focused() == Some(true)
        })
    };

    // Alpha's tab, its all-tabs menu, then the zoom button.
    stage.press(cx, "tab");
    assert!(tab_focused(cx, &alpha));
    stage.press(cx, "tab");
    assert_eq!(focused_button(cx).as_deref(), Some("All tabs"));
    stage.press(cx, "tab");
    assert_eq!(focused_button(cx).as_deref(), Some("Maximize"));

    stage.press(cx, "enter");
    assert!(cx.update(|cx| area.read(cx).is_zoomed()));
    assert_eq!(
        focused_button(cx).as_deref(),
        Some("Restore"),
        "the button that zoomed the group is the one that restores it"
    );
    // Tab wraps to the group's tab and then its all-tabs menu.
    stage.press(cx, "tab");
    assert!(tab_focused(cx, &alpha), "Tab leaves the zoom button");

    stage.press(cx, "tab");
    assert_eq!(focused_button(cx).as_deref(), Some("All tabs"));
    stage.press(cx, "tab");
    assert_eq!(focused_button(cx).as_deref(), Some("Restore"));
    stage.press(cx, "enter");
    assert!(!cx.update(|cx| area.read(cx).is_zoomed()));
    assert_eq!(focused_button(cx).as_deref(), Some("Maximize"));
    stage.press(cx, "tab");
    assert!(tab_focused(cx, &gamma), "Tab goes on to the next group");
}

#[gpui_kit::test]
fn every_part_is_the_themes_in_each_appearance(cx: &mut TestAppContext) {
    let stage = Stage::open(cx);
    let [alpha, beta, gamma] = stage.pages(cx, ["Alpha", "Beta", "Gamma"]);
    two_groups(&stage, cx, &[&alpha, &beta], &[&gamma], px(360.));

    for appearance in THEMES {
        cx.update(|cx| FluentTheme::change(appearance, cx));
        stage.settle(cx);
        let theme = cx.update(|cx| cx.fluent().clone());
        let colors = &theme.colors;
        let indicator = stage.bounds(cx, (part::INDICATOR, key(&alpha)));
        let alpha_tab = stage.bounds(cx, tab(&alpha));
        let beta_tab = stage.bounds(cx, tab(&beta));
        let page = stage.bounds(cx, content("Alpha"));
        let divider = on(cx, stage.window, |window, _| {
            window.find_all(part::DIVIDER)[0].bounds()
        });

        assert_eq!(
            alpha_tab.size.height,
            theme.typography.body_1.line_height + theme.spacing.vertical.s_nudge * 2.,
            "{appearance:?}: a tab is a line of body text and its padding"
        );
        assert_eq!(indicator.size.height, theme.stroke.thick);
        assert_eq!(indicator.bottom(), alpha_tab.bottom());
        assert_eq!(beta_tab.left(), alpha_tab.right(), "tabs sit edge to edge");

        on(cx, stage.window, |window, _| {
            let boxes = painted_boxes(window);
            let painted = |what: &str, test: &dyn Fn(&common::PaintedBox) -> bool| {
                assert!(boxes.iter().any(test), "{appearance:?}: {what}");
            };
            painted("the area is colorNeutralBackground2", &|painted| {
                painted.bounds.size == AREA && painted.has_background(colors.neutral_background_2)
            });
            // GPUI paints a one-sided border as a second box of the border's
            // colour, clipped to the border.
            let bar = Bounds::new(
                alpha_tab.origin,
                size(px(360.), alpha_tab.size.height + theme.stroke.thin),
            );
            painted("a tab bar is colorNeutralBackground2", &|painted| {
                painted.bounds == bar && painted.has_background(colors.neutral_background_2)
            });
            painted(
                "a tab bar sits on a colorNeutralStroke2 hairline",
                &|painted| painted.bounds == bar && painted.has_background(colors.neutral_stroke_2),
            );
            painted("a group is colorNeutralBackground1", &|painted| {
                painted.bounds.origin == alpha_tab.origin
                    && painted.bounds.size.width == px(360.)
                    && painted.bounds.size.height == AREA.height
                    && painted.has_background(colors.neutral_background_1)
            });
            painted(
                "the selected tab's line is colorCompoundBrandStroke, rounded",
                &|painted| {
                    painted.bounds == indicator
                        && painted.has_background(colors.compound_brand_stroke)
                        && painted.has_uniform_radius(
                            theme.radius.circular.min(indicator.size.height / 2.),
                        )
                },
            );
            painted("a divider at rest is colorNeutralStroke2", &|painted| {
                painted.bounds == divider && painted.has_background(colors.neutral_stroke_2)
            });
            assert!(
                page.top() > alpha_tab.bottom(),
                "{appearance:?}: the panel is under the tab bar"
            );
        });
    }
}

#[gpui_kit::test]
fn the_parts_follow_the_pointer_and_a_change_of_brand(cx: &mut TestAppContext) {
    let stage = Stage::open(cx);
    let [alpha, beta, gamma] = stage.pages(cx, ["Alpha", "Beta", "Gamma"]);
    two_groups(&stage, cx, &[&alpha, &beta], &[&gamma], px(360.));
    let fill_of = |cx: &mut TestAppContext, bounds: Bounds<Pixels>| {
        on(cx, stage.window, |window, _| {
            painted_boxes(window)
                .into_iter()
                .filter(|painted| painted.bounds == bounds)
                .map(|painted| painted.background)
                .next_back()
        })
    };

    // A tab under the pointer takes the subtle hover fill.
    let beta_tab = stage.bounds(cx, tab(&beta));
    on(cx, stage.window, |window, cx| {
        window.pointer_move(beta_tab.center(), None, cx);
        window.render_frame(cx);
    });
    let hover = cx.update(|cx| cx.fluent().colors.subtle_background_hover);
    assert_eq!(fill_of(cx, beta_tab), Some(hover.into()));

    // A divider under the pointer darkens, and a held one is the brand's.
    let divider = on(cx, stage.window, |window, _| {
        window.find_all(part::DIVIDER)[0].bounds()
    });
    on(cx, stage.window, |window, cx| {
        window.pointer_move(divider.center(), None, cx);
        window.render_frame(cx);
        window.render_frame(cx);
    });
    let hovered = cx.update(|cx| cx.fluent().colors.neutral_stroke_1_hover);
    assert_eq!(fill_of(cx, divider), Some(hovered.into()));
    on(cx, stage.window, |window, cx| {
        window.pointer_down(divider.center(), MouseButton::Left, cx);
        window.render_frame(cx);
        window.render_frame(cx);
    });
    let held = cx.update(|cx| cx.fluent().colors.compound_brand_stroke);
    assert_eq!(fill_of(cx, divider), Some(held.into()));
    on(cx, stage.window, |window, cx| {
        window.pointer_up(divider.center(), MouseButton::Left, cx);
        window.pointer_move(point(px(1.), px(1.)), None, cx);
    });
    stage.settle(cx);

    // The selected tab's line is the brand's, and follows a new brand.
    let indicator = stage.bounds(cx, (part::INDICATOR, key(&alpha)));
    let before = fill_of(cx, indicator);
    let mut ramp = BrandRamp::web();
    for slot in [
        &mut ramp.slot_60,
        &mut ramp.slot_70,
        &mut ramp.slot_80,
        &mut ramp.slot_90,
        &mut ramp.slot_100,
        &mut ramp.slot_110,
    ] {
        *slot = hsla(0.33, 0.9, 0.3, 1.);
    }
    cx.update(|cx| FluentTheme::change_brand(ramp, cx));
    stage.settle(cx);
    let brand = cx.update(|cx| cx.fluent().colors.compound_brand_stroke);
    assert_eq!(fill_of(cx, indicator), Some(brand.into()));
    assert_ne!(fill_of(cx, indicator), before);
}

#[gpui_kit::test]
fn tab_enters_a_tab_strip_on_the_selected_tab_and_leaves_in_one_press(cx: &mut TestAppContext) {
    let stage = Stage::open(cx);
    let [alpha, beta, gamma] = stage.pages(cx, ["Alpha", "Beta", "Gamma"]);
    one_group(&stage, cx, &[&alpha, &beta, &gamma]);
    let tab_focused = |cx: &mut TestAppContext, page: &Entity<Page>| {
        on(cx, stage.window, |window, _| {
            window.find(tab(page)).focused() == Some(true)
        })
    };
    let focused_button = |cx: &mut TestAppContext| {
        on(cx, stage.window, |window, _| {
            window
                .find_all_by_role(Role::Button)
                .into_iter()
                .find(|button| button.focused() == Some(true))
                .and_then(|button| button.label().map(str::to_owned))
        })
    };

    // Select Beta; clicking puts focus in Beta's panel, so the next Tab wraps
    // back to the tab strip's single tab stop — which must be Beta.
    stage.click(cx, tab(&beta));
    assert!(stage.selected(cx, &beta));
    stage.press(cx, "tab");
    assert!(
        tab_focused(cx, &beta),
        "Tab must enter the tab strip on the selected tab"
    );

    // The all-tabs menu follows the strip's one roving stop.
    stage.press(cx, "tab");
    assert_eq!(focused_button(cx).as_deref(), Some("All tabs"));

    // Moving focus inside the strip with an arrow keeps it a single stop.
    stage.press(cx, "shift-tab");
    assert!(tab_focused(cx, &beta));
    stage.press(cx, "right");
    assert!(tab_focused(cx, &gamma));
    stage.press(cx, "tab");
    assert_eq!(focused_button(cx).as_deref(), Some("All tabs"));
}

#[gpui_kit::test]
fn arrows_wrap_across_the_ends_respect_rtl_and_ignore_modifiers(cx: &mut TestAppContext) {
    let stage = Stage::open(cx);
    let [alpha, beta, gamma] = stage.pages(cx, ["Alpha", "Beta", "Gamma"]);
    one_group(&stage, cx, &[&alpha, &beta, &gamma]);
    let tab_focused = |cx: &mut TestAppContext, page: &Entity<Page>| {
        on(cx, stage.window, |window, _| {
            window.find(tab(page)).focused() == Some(true)
        })
    };

    stage.press(cx, "tab");
    assert!(tab_focused(cx, &alpha));

    // Left on the first tab wraps to the last; right on the last wraps to the first.
    stage.press(cx, "left");
    assert!(
        tab_focused(cx, &gamma),
        "Left on the first tab wraps to the last"
    );
    stage.press(cx, "right");
    assert!(
        tab_focused(cx, &alpha),
        "Right on the last tab wraps to the first"
    );

    // Modified arrow keys are ignored by the tab strip.
    stage.press(cx, "ctrl-right");
    assert!(
        tab_focused(cx, &alpha),
        "modified arrow keys must not move tab focus"
    );

    // In RTL, Left moves forward and Right moves backward.
    cx.update(|cx| LayoutDirection::Rtl.set_global(cx));
    stage.settle(cx);
    stage.press(cx, "left");
    assert!(tab_focused(cx, &beta), "RTL Left moves to the next tab");
    stage.press(cx, "right");
    assert!(
        tab_focused(cx, &alpha),
        "RTL Right moves to the previous tab"
    );
    cx.update(|cx| LayoutDirection::Ltr.set_global(cx));
}

#[gpui_kit::test]
fn the_close_button_meets_minimum_target_size_and_shows_high_contrast_hover(
    cx: &mut TestAppContext,
) {
    let stage = Stage::open(cx);
    let [alpha, beta] = stage.pages(cx, ["Alpha", "Beta"]);
    cx.update(|cx| alpha.update(cx, |page, _| page.closable = false));
    two_groups(&stage, cx, &[&alpha], &[&beta], px(360.));

    let close = stage.bounds(cx, (part::CLOSE, key(&beta)));
    let minimum = FluentSize::Small.control_height();
    assert!(
        close.size.width >= minimum && close.size.height >= minimum,
        "close button must be at least 24x24px, got {:?}",
        close.size
    );

    let alpha_tab = stage.bounds(cx, tab(&alpha));
    let beta_tab = stage.bounds(cx, tab(&beta));
    assert_eq!(
        alpha_tab.size.height, beta_tab.size.height,
        "closable and non-closable tabs keep the same bar height"
    );

    // In High Contrast the hovered tab and close button share the cyan fill, so
    // the close button draws a contrasting stroke when hovered.
    cx.update(|cx| FluentTheme::change(FluentAppearance::HighContrast, cx));
    stage.settle(cx);
    on(cx, stage.window, |window, cx| {
        window.pointer_move(close.center(), None, cx);
        window.render_frame(cx);
    });
    let (hover_bg, stroke, width) = cx.update(|cx| {
        let theme = cx.fluent();
        (
            theme.colors.subtle_background_hover,
            theme.colors.neutral_stroke_on_brand,
            theme.stroke.thin,
        )
    });
    assert_ne!(stroke, hover_bg);
    on(cx, stage.window, |window, _| {
        assert!(
            painted_boxes_within(window, close)
                .iter()
                .any(|painted| painted.bounds == close
                    && painted.border_color == stroke
                    && painted.has_uniform_border(width)),
            "hovered close button in High Contrast must draw a contrasting border"
        );
    });
}

#[gpui_kit::test]
fn keyboard_focus_draws_the_double_stroke_focus_indicator_in_every_theme(cx: &mut TestAppContext) {
    let stage = Stage::open(cx);
    let [alpha, beta] = stage.pages(cx, ["Alpha", "Beta"]);
    one_group(&stage, cx, &[&alpha, &beta]);

    stage.press(cx, "tab");
    stage.press(cx, "right");

    for appearance in THEMES {
        cx.update(|cx| FluentTheme::change(appearance, cx));
        stage.settle(cx);
        let (outer_color, outer_width, inner_color, inner_width) = cx.update(|cx| {
            let theme = cx.fluent();
            (
                theme.colors.stroke_focus_2,
                theme.stroke.thick,
                theme.colors.stroke_focus_1,
                theme.stroke.thin,
            )
        });
        let within = stage.bounds(cx, tab(&beta));
        let inset = Bounds::new(
            point(within.origin.x + outer_width, within.origin.y + outer_width),
            size(
                within.size.width - outer_width * 2.,
                within.size.height - outer_width * 2.,
            ),
        );
        on(cx, stage.window, |window, _| {
            let boxes = painted_boxes_within(window, within);
            assert!(
                boxes.iter().any(|painted| painted.bounds == within
                    && painted.border_color == outer_color
                    && painted.has_uniform_border(outer_width)),
                "{appearance:?}: focused tab needs outer stroke_focus_2 ring"
            );
            assert!(
                boxes.iter().any(|painted| painted.bounds == inset
                    && painted.border_color == inner_color
                    && painted.has_uniform_border(inner_width)),
                "{appearance:?}: focused tab needs inner stroke_focus_1 contrast ring"
            );
        });
    }
}

#[gpui_kit::test]
fn the_zoom_button_shows_a_tooltip_on_keyboard_focus(cx: &mut TestAppContext) {
    let stage = Stage::open(cx);
    let [alpha, gamma] = stage.pages(cx, ["Alpha", "Gamma"]);
    two_groups(&stage, cx, &[&alpha], &[&gamma], px(300.));

    // Only an active window dispatches focus_in to Tooltip.
    on(cx, stage.window, |window, _| window.activate_window());
    stage.settle(cx);

    // Alpha's tab, its all-tabs menu, then the zoom button.
    stage.press(cx, "tab");
    stage.press(cx, "tab");
    stage.press(cx, "tab");

    on(cx, stage.window, |window, _| {
        assert!(
            window.try_find(tooltip::part::SURFACE).is_some(),
            "keyboard focus on the zoom button must show its tooltip"
        );
    });
}

#[gpui_kit::test]
fn dock_edge_resize_stops_when_pointer_moves_without_left_button_held(cx: &mut TestAppContext) {
    let stage = Stage::open(cx);
    let [main, side] = stage.pages(cx, ["Main", "Side"]);
    let area = stage.area(cx, |area, window, cx| {
        area.set_center(
            DockLayout::tabs().panel_view(dock::panel(main.clone()), cx),
            window,
            cx,
        );
        area.set_dock(
            DockPlacement::Left,
            DockLayout::tabs().panel_view(dock::panel(side.clone()), cx),
            window,
            cx,
        );
        area.set_dock_size(DockPlacement::Left, px(200.), window, cx);
    });
    let changes = Rc::new(Cell::new(0));
    cx.update(|cx| {
        let changes = changes.clone();
        cx.subscribe(&area, move |_, event: &DockEvent, _| {
            if matches!(event, DockEvent::LayoutChanged) {
                changes.set(changes.get() + 1);
            }
        })
        .detach();
    });

    let edge = stage.bounds(cx, "dock-edge-left");
    let from = edge.center();
    let mid = point(from.x + px(40.), from.y);
    let after_release = point(from.x + px(120.), from.y);
    let even_further = point(from.x + px(180.), from.y);

    // Start dragging the dock edge with Left held down.
    on(cx, stage.window, |window, cx| {
        window.pointer_move(from, None, cx);
        window.pointer_down(from, MouseButton::Left, cx);
        window.pointer_move(mid, Some(MouseButton::Left), cx);
        window.render_frame(cx);
        window.pointer_move(mid, Some(MouseButton::Left), cx);
        window.render_frame(cx);
    });
    stage.settle(cx);

    let mid_width = stage.bounds(cx, content("Side")).size.width;
    assert!(
        mid_width > px(220.),
        "edge drag should resize the dock before release, got {mid_width:?}"
    );
    let heard_before = changes.get();

    // Simulate releasing the mouse outside the window: pointer moves back in
    // with `pressed_button: None` and no MouseUpEvent. Resize must stop and
    // clear `resizing` instead of following the pointer.
    on(cx, stage.window, |window, cx| {
        window.pointer_move(after_release, None, cx);
        window.render_frame(cx);
    });
    stage.settle(cx);

    assert_eq!(
        stage.bounds(cx, content("Side")).size.width,
        mid_width,
        "moving without Left pressed must not continue resizing the dock"
    );
    assert_eq!(
        changes.get(),
        heard_before + 1,
        "stopping a stuck resize must still finish the resize and emit LayoutChanged once"
    );

    // Further pointer movement with no button pressed must remain ignored.
    on(cx, stage.window, |window, cx| {
        window.pointer_move(even_further, None, cx);
        window.render_frame(cx);
    });
    stage.settle(cx);
    assert_eq!(
        stage.bounds(cx, content("Side")).size.width,
        mid_width,
        "resizing must stay cleared on subsequent pointer moves"
    );
}

#[gpui_kit::test]
fn selected_panel_tab_aligns_with_its_neighbor_at_every_scale(cx: &mut TestAppContext) {
    let stage = Stage::open(cx);
    let [alpha, beta] = stage.pages(cx, ["Alpha", "Beta"]);
    one_group(&stage, cx, &[&alpha, &beta]);
    assert!(stage.selected(cx, &alpha) && !stage.selected(cx, &beta));

    for tier in [FluentSize::Small, FluentSize::Medium] {
        cx.update(|cx| fluent_components::change_control_size(tier, cx));
        stage.settle(cx);
        on(cx, stage.window, |window, cx| {
            for scale in [1., 1.25, 1.5, 1.75, 2.] {
                window.set_scale_factor(scale);
                window.render_frame(cx);
                let mut origins = |page| {
                    let tab = window.within(tab(page));
                    [
                        tab.find(documenttabs::part::TITLE).bounds().top(),
                        tab.find((part::CLOSE, key(page))).bounds().top(),
                    ]
                };
                let selected = origins(&alpha);
                let neighbor = origins(&beta);
                assert_eq!(selected, neighbor, "{tier:?} at {scale}×");
            }
        });
    }
}

#[gpui_kit::test]
fn dock_tab_strip_and_drag_preview_follow_global_control_size(cx: &mut TestAppContext) {
    let stage = Stage::open(cx);
    let [alpha, beta, gamma] = stage.pages(cx, ["Alpha", "Beta", "Gamma"]);
    two_groups(&stage, cx, &[&alpha, &beta], &[&gamma], px(360.));

    for (tier, scale, expected_height, expected_line_height) in [
        (FluentSize::Medium, 1., px(32.), px(20.)),
        (FluentSize::Small, 1., px(24.), px(16.)),
        (FluentSize::Large, 1., px(32.), px(20.)),
        (FluentSize::Medium, 2., px(52.), px(40.)),
        (FluentSize::Small, 2., px(40.), px(32.)),
    ] {
        cx.update(|cx| {
            change_control_size(tier, cx);
            FluentTheme::update(|theme| theme.set_text_scale(scale), cx);
        });
        stage.settle(cx);
        // The panel starts under the taller tabs and the band's own stroke.
        let shown = stage.bounds(cx, tab(&alpha));
        assert_eq!(
            stage.bounds(cx, content("Alpha")).top(),
            shown.top() + expected_height + px(1.),
            "{tier:?} at {scale}x: the tab band should be as tall as its tabs"
        );

        let beta_bounds = stage.bounds(cx, tab(&beta));
        assert_eq!(
            beta_bounds.size.height, expected_height,
            "{tier:?}: dock tab height should match resolved control_size"
        );

        // At 2x the second tab is partly scrolled out of the group.
        let from = shown.center();
        let target = stage.bounds(cx, content("Gamma"));
        let to = point(target.right() - px(20.), target.center().y);

        on(cx, stage.window, |window, cx| {
            window.pointer_move(from, None, cx);
            window.pointer_down(from, MouseButton::Left, cx);
            for step in 1..=6 {
                let fraction = step as f32 / 6.;
                window.pointer_move(
                    point(
                        from.x + (to.x - from.x) * fraction,
                        from.y + (to.y - from.y) * fraction,
                    ),
                    Some(MouseButton::Left),
                    cx,
                );
                window.render_frame(cx);
            }

            assert!(
                cx.has_active_drag(),
                "{tier:?}: dragging Alpha tab should start a panel drag"
            );
            let preview = window.find("dock-drag-preview").bounds();
            let preview_title = window.find("dock-drag-preview-title").bounds();
            assert_eq!(
                preview.size.height, expected_height,
                "{tier:?}: drag preview height should follow control_size"
            );
            assert_eq!(
                preview_title.size.height, expected_line_height,
                "{tier:?}: drag preview title line height should match body_1/caption_1"
            );

            // Cancel the drag back on origin so layout stays intact for the next tier.
            window.pointer_up(from, MouseButton::Left, cx);
            window.render_frame(cx);
        });
        stage.settle(cx);
    }

    cx.update(|cx| change_control_size(FluentSize::Medium, cx));
}

// Panels and assistive technology.
//
// The dock draws a panel as a cached view, which GPUI replays on a frame
// that nothing in the panel changed for. GPUI makes the nodes it sends to
// assistive technology as it lays elements out, and lays none out for a
// view it replays: the tree of such a frame has no node of the panel, and
// focus inside the panel is reported as the window. So the dock does not
// cache a panel while assistive technology is reading the window.

/// A panel that holds one button, and counts the times it is drawn.
struct Counted {
    name: &'static str,
    focus: FocusHandle,
    button: FocusHandle,
    renders: Rc<Cell<usize>>,
    /// The presses its button took.
    presses: Rc<Cell<usize>>,
    /// Whether its root asks for the whole of the region it is given.
    fills: bool,
}

impl Panel for Counted {
    fn panel_name(&self) -> &'static str {
        self.name
    }
}

impl DockPanel for Counted {
    fn title(&self, _: &App) -> SharedString {
        SharedString::from(format!("{} page", self.name))
    }
}

impl EventEmitter<PanelEvent> for Counted {}

impl Focusable for Counted {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for Counted {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.renders.set(self.renders.get() + 1);
        let root = div()
            .id(content(self.name))
            .test_support()
            .track_focus(&self.focus);
        let root = if self.fills {
            root.size_full()
        } else {
            // An auto-width flex root fits its button. As a block's child it
            // would stretch and move the button to the far end of the panel.
            root.flex().justify_end()
        };
        let presses = self.presses.clone();
        root.child(
            div()
                .id(action(self.name))
                .test_support()
                .role(Role::Button)
                .aria_label(format!("{} action", self.name))
                .track_focus(&self.button)
                .on_click(move |_, _, _| presses.set(presses.get() + 1))
                .w(px(80.))
                .h(px(24.)),
        )
    }
}

/// The id of the button in the panel named `name`.
fn action(name: &str) -> SharedString {
    SharedString::from(format!("action-{name}"))
}

/// What the button in the panel named `name` is to assistive technology.
fn button(name: &str) -> String {
    format!("Button {name} action")
}

/// A [`Counted`] panel as a test holds it.
struct Probe {
    panel: Entity<Counted>,
    button: FocusHandle,
    renders: Rc<Cell<usize>>,
    presses: Rc<Cell<usize>>,
}

fn counted(stage: &Stage, cx: &mut TestAppContext, name: &'static str, fills: bool) -> Probe {
    let (renders, presses) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(0)));
    on(cx, stage.window, |_, cx| {
        let button = cx.focus_handle();
        let panel = cx.new(|cx| Counted {
            name,
            focus: cx.focus_handle(),
            button: button.clone(),
            renders: renders.clone(),
            presses: presses.clone(),
            fills,
        });
        Probe {
            panel,
            button,
            renders: renders.clone(),
            presses: presses.clone(),
        }
    })
}

/// A view beside the dock area that is drawn again on its own, as a clock
/// in a status bar is, and that shows the pointer over it.
struct Ticker {
    ticks: usize,
}

impl Render for Ticker {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("beside")
            .test_support()
            .w(px(120.))
            .h(px(24.))
            .hover(|style| style.bg(hsla(0., 0., 0.5, 1.)))
            .child(format!("{} ticks", self.ticks))
    }
}

/// A point over the view beside the dock.
fn beside(stage: &Stage, cx: &mut TestAppContext) -> Point<Pixels> {
    stage.bounds(cx, "beside").center()
}

/// A stage with a [`Ticker`] under the dock area's box.
fn stage_with_ticker(cx: &mut TestAppContext) -> (Stage, Entity<Ticker>) {
    let ticker = cx.update(|cx| cx.new(|_| Ticker { ticks: 0 }));
    let slot: Rc<RefCell<Option<Entity<DockArea>>>> = Rc::default();
    let window = mount(cx, WINDOW, {
        let (slot, ticker) = (slot.clone(), ticker.clone());
        move |_, _| {
            vec![
                div()
                    .id("stage")
                    .test_support()
                    .w(AREA.width)
                    .h(AREA.height)
                    .children(slot.borrow().clone())
                    .into_any_element(),
                ticker.clone().into_any_element(),
            ]
        }
    });
    (Stage { window, slot }, ticker)
}

/// `panels`, each in a group of its own, side by side in the centre.
fn side_by_side(stage: &Stage, cx: &mut TestAppContext, panels: &[&Probe]) -> Entity<DockArea> {
    stage.area(cx, |area, window, cx| {
        let mut layout = DockLayout::h_split();
        for probe in panels {
            let tabs = DockLayout::tabs().panel_view(dock::panel(probe.panel.clone()), cx);
            layout = layout.child(tabs, None);
        }
        area.set_center(layout, window, cx);
    })
}

/// Draws one frame as the window stands: nothing is asked to be drawn again.
fn frame(window: &mut Window, cx: &mut App) {
    window.draw(cx).clear(cx);
}

/// Something that ends with a frame drawn.
type Draw = Box<dyn Fn(&mut Window, &mut App)>;

/// A frame that nothing in a panel changed for, in each of the ways a window
/// comes to draw one: for nothing at all, for a view beside the dock that
/// changed, and for the pointer over that view, at `over`.
fn unchanged_frames(ticker: &Entity<Ticker>, over: Point<Pixels>) -> [(&'static str, Draw); 3] {
    let ticker = ticker.clone();
    [
        ("a frame for nothing", Box::new(frame)),
        (
            "a frame for a view beside the dock",
            Box::new(move |window, cx| {
                ticker.update(cx, |ticker, cx| {
                    ticker.ticks += 1;
                    cx.notify();
                });
                frame(window, cx);
            }),
        ),
        (
            "a frame for the pointer over a view beside the dock",
            Box::new(move |window, cx| {
                // The move alone: the test helper for it draws every view
                // again before and after.
                let moved = MouseMoveEvent {
                    position: over,
                    pressed_button: None,
                    modifiers: window.modifiers(),
                };
                window.dispatch_event(moved.to_platform_input(), cx);
                frame(window, cx);
            }),
        ),
    ]
}

/// The tree the last frame sent to assistive technology: what it says has
/// focus, and every node in it, each as its role and its name.
fn read(window: &Window) -> (String, Vec<String>) {
    let json = window
        .debug_a11y_tree_json()
        .expect("a tree was sent to assistive technology");
    let tree: serde_json::Value = serde_json::from_str(&json).expect("the tree is JSON");
    let said = |node: &serde_json::Value| {
        format!(
            "{} {}",
            node["aria"]["role"].as_str().unwrap_or("no role"),
            node["aria"]["label"].as_str().unwrap_or("with no name")
        )
    };
    // What GPUI reports: the active descendant, else the focused node, else
    // the window.
    let focused = tree["active_descendant_focus"]
        .as_str()
        .or_else(|| tree["gpui_focus"].as_str())
        .map_or("the window".to_owned(), |node| said(&tree["nodes"][node]));
    let nodes = tree["nodes"]
        .as_object()
        .expect("the tree has nodes")
        .values()
        .map(said)
        .collect();
    (focused, nodes)
}

fn connect(stage: &Stage, cx: &mut TestAppContext) {
    VisualTestContext::from_window(stage.window, cx).simulate_accessibility_activation();
}

#[gpui_kit::test]
fn a_focused_button_in_a_panel_is_reported_while_the_panel_is_unchanged(cx: &mut TestAppContext) {
    let (stage, ticker) = stage_with_ticker(cx);
    let alpha = counted(&stage, cx, "Alpha", true);
    side_by_side(&stage, cx, &[&alpha]);
    connect(&stage, cx);
    let over = beside(&stage, cx);

    on(cx, stage.window, |window, cx| {
        alpha.button.focus(window, cx);
        frame(window, cx);
        assert_eq!(read(window).0, button("Alpha"), "as focus moves to it");
        for (what, draw) in unchanged_frames(&ticker, over) {
            draw(window, cx);
            assert!(alpha.button.is_focused(window));
            assert_eq!(read(window).0, button("Alpha"), "{what}");
        }
    });
}

#[gpui_kit::test]
fn a_panel_without_focus_stays_in_the_tree_while_it_is_unchanged(cx: &mut TestAppContext) {
    let (stage, ticker) = stage_with_ticker(cx);
    let alpha = counted(&stage, cx, "Alpha", true);
    let beta = counted(&stage, cx, "Beta", true);
    side_by_side(&stage, cx, &[&alpha, &beta]);
    connect(&stage, cx);
    let over = beside(&stage, cx);

    on(cx, stage.window, |window, cx| {
        beta.button.focus(window, cx);
        frame(window, cx);
        for (what, draw) in unchanged_frames(&ticker, over) {
            draw(window, cx);
            let (focused, nodes) = read(window);
            assert!(
                nodes.contains(&button("Alpha")),
                "{what}: the panel without focus, in {nodes:?}"
            );
            assert!(nodes.contains(&button("Beta")), "{what}: {nodes:?}");
            assert_eq!(focused, button("Beta"), "{what}");
        }
    });
}

// With no assistive technology reading the window a panel is cached as it
// was: a frame that nothing in it changed for does not draw it.
#[gpui_kit::test]
fn a_panel_is_replayed_while_the_window_is_not_read(cx: &mut TestAppContext) {
    let (stage, ticker) = stage_with_ticker(cx);
    let alpha = counted(&stage, cx, "Alpha", true);
    let beta = counted(&stage, cx, "Beta", true);
    side_by_side(&stage, cx, &[&alpha, &beta]);
    let over = beside(&stage, cx);

    on(cx, stage.window, |window, cx| {
        assert!(!window.is_a11y_active());
        alpha.button.focus(window, cx);
        frame(window, cx);
        frame(window, cx);
        let drawn = (alpha.renders.get(), beta.renders.get());
        for (what, draw) in unchanged_frames(&ticker, over) {
            draw(window, cx);
            assert_eq!((alpha.renders.get(), beta.renders.get()), drawn, "{what}");
        }
    });
}

// What reading the window costs: each panel that is shown is drawn once for
// each frame the window draws, where a cached one is drawn for none of the
// frames it did not change for.
#[gpui_kit::test]
fn a_panel_is_drawn_once_for_each_frame_while_the_window_is_read(cx: &mut TestAppContext) {
    let (stage, ticker) = stage_with_ticker(cx);
    let alpha = counted(&stage, cx, "Alpha", true);
    let beta = counted(&stage, cx, "Beta", true);
    side_by_side(&stage, cx, &[&alpha, &beta]);
    connect(&stage, cx);
    let over = beside(&stage, cx);

    on(cx, stage.window, |window, cx| {
        assert!(window.is_a11y_active());
        frame(window, cx);
        for (what, draw) in unchanged_frames(&ticker, over) {
            let drawn = (alpha.renders.get(), beta.renders.get());
            draw(window, cx);
            assert_eq!(
                (alpha.renders.get(), beta.renders.get()),
                (drawn.0 + 1, drawn.1 + 1),
                "{what}"
            );
        }
    });
}

// Assistive technology connects to a window whose panels are cached and
// were last replayed. The first tree it is sent has them, and so has every
// one after it.
#[gpui_kit::test]
fn a_panel_cached_before_the_window_is_read_is_in_the_tree_from_then_on(cx: &mut TestAppContext) {
    let (stage, ticker) = stage_with_ticker(cx);
    let alpha = counted(&stage, cx, "Alpha", true);
    side_by_side(&stage, cx, &[&alpha]);
    let over = beside(&stage, cx);
    on(cx, stage.window, |window, cx| {
        alpha.button.focus(window, cx);
        frame(window, cx);
        frame(window, cx);
        let drawn = alpha.renders.get();
        frame(window, cx);
        assert_eq!(alpha.renders.get(), drawn, "replayed");
        assert!(window.debug_a11y_tree_json().is_none(), "nothing was sent");
    });

    connect(&stage, cx);
    on(cx, stage.window, |window, cx| {
        // GPUI draws the window again as assistive technology connects.
        if window.debug_a11y_tree_json().is_none() {
            frame(window, cx);
        }
        let (focused, nodes) = read(window);
        assert_eq!(focused, button("Alpha"), "the first tree sent: {nodes:?}");
        for (what, draw) in unchanged_frames(&ticker, over) {
            draw(window, cx);
            assert_eq!(read(window).0, button("Alpha"), "{what}");
        }
    });
}

// Cached or not, a panel is given the same box: the region under the strip,
// whatever its own root asks for.
#[gpui_kit::test]
fn a_panel_has_the_same_box_whether_the_window_is_read_or_not(cx: &mut TestAppContext) {
    for fills in [true, false] {
        let (stage, _ticker) = stage_with_ticker(cx);
        let alpha = counted(&stage, cx, "Alpha", fills);
        side_by_side(&stage, cx, &[&alpha]);
        let boxes = |stage: &Stage, cx: &mut TestAppContext| {
            (
                stage.bounds(cx, content("Alpha")),
                stage.bounds(cx, action("Alpha")),
            )
        };
        let cached = boxes(&stage, cx);
        assert!(cached.0.size.width > px(0.) && cached.1.size.height == px(24.));
        connect(&stage, cx);
        stage.settle(cx);
        on(cx, stage.window, |window, _| {
            assert!(window.is_a11y_active())
        });
        assert_eq!(boxes(&stage, cx), cached, "a root that fills: {fills}");
    }
}

// A modal dialog over the dock has the presses on a panel under it, and the
// panel has them again once the dialog has closed: a cached panel, which
// the dialog has drawn again as it opens and closes, and one that is drawn
// for every frame because the window is read.
#[gpui_kit::test]
fn a_modal_dialog_has_the_presses_on_a_panel_whether_the_window_is_read_or_not(
    cx: &mut TestAppContext,
) {
    for read in [false, true] {
        let dialog = DialogHandle::new(false);
        let slot: Rc<RefCell<Option<Entity<DockArea>>>> = Rc::default();
        let window = mount(cx, WINDOW, {
            let (slot, dialog) = (slot.clone(), dialog.clone());
            move |_, _| {
                vec![
                    div()
                        .id("stage")
                        .test_support()
                        .w(AREA.width)
                        .h(AREA.height)
                        .children(slot.borrow().clone())
                        .into_any_element(),
                    Dialog::new("over", &dialog)
                        .title("Over the dock")
                        .child(Button::new("over-ok").label("OK"))
                        .into_any_element(),
                ]
            }
        });
        let stage = Stage { window, slot };
        let alpha = counted(&stage, cx, "Alpha", true);
        side_by_side(&stage, cx, &[&alpha]);
        if read {
            connect(&stage, cx);
        }
        let at = stage.bounds(cx, action("Alpha")).center();
        let press = |window: &mut Window, cx: &mut App| {
            window.pointer_move(at, None, cx);
            window.pointer_down(at, MouseButton::Left, cx);
            window.pointer_up(at, MouseButton::Left, cx);
        };
        let draw = |cx: &mut TestAppContext| {
            on(cx, stage.window, frame);
            cx.run_until_parked();
        };

        on(cx, stage.window, |window, cx| {
            assert_eq!(window.is_a11y_active(), read);
            press(window, cx);
            assert_eq!(alpha.presses.get(), 1, "read: {read}");
            dialog.open(window, cx);
        });
        draw(cx);
        on(cx, stage.window, |window, cx| {
            press(window, cx);
            assert_eq!(alpha.presses.get(), 1, "under the dialog, read: {read}");
            // The press on the scrim may have closed the dialog.
            dialog.open(window, cx);
        });
        draw(cx);
        on(cx, stage.window, |window, cx| dialog.close(window, cx));
        draw(cx);
        on(cx, stage.window, |window, cx| {
            press(window, cx);
            assert_eq!(alpha.presses.get(), 2, "the dialog closed, read: {read}");
        });
    }
}

// A panel that draws a collection.
//
// A key in a List or a Tree moves the keyboard in its state, and the view
// that drew it has to be drawn again to show that. The dock replays a panel
// that nothing told it had changed, so the collection tells the view that
// drew it: an application need not observe the state for it.

/// What a [`Drawn`] panel draws.
type Drawing = Box<dyn Fn(&mut Window, &mut App) -> Vec<AnyElement>>;

/// A panel that draws what `drawing` gives, and observes nothing.
struct Drawn {
    focus: FocusHandle,
    drawing: Drawing,
}

impl Panel for Drawn {
    fn panel_name(&self) -> &'static str {
        "drawn"
    }
}

impl DockPanel for Drawn {
    fn title(&self, _: &App) -> SharedString {
        "Documents".into()
    }
}

impl EventEmitter<PanelEvent> for Drawn {}

impl Focusable for Drawn {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for Drawn {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .track_focus(&self.focus)
            .size_full()
            .children((self.drawing)(window, cx))
    }
}

/// Panels that each draw what the drawing at their place gives, side by
/// side in the stage's dock area.
fn drawn(stage: &Stage, cx: &mut TestAppContext, drawings: Vec<Drawing>) {
    let panels: Vec<Entity<Drawn>> = on(cx, stage.window, |_, cx| {
        drawings
            .into_iter()
            .map(|drawing| {
                cx.new(|cx| Drawn {
                    focus: cx.focus_handle(),
                    drawing,
                })
            })
            .collect()
    });
    stage.area(cx, |area, window, cx| {
        let mut layout = DockLayout::h_split();
        for panel in panels {
            let tabs = DockLayout::tabs().panel_view(dock::panel(panel), cx);
            layout = layout.child(tabs, None);
        }
        area.set_center(layout, window, cx);
    });
}

fn keystroke(cx: &mut TestAppContext, window: AnyWindowHandle, key: &'static str) {
    on(cx, window, |window, cx| {
        window.dispatch_keystroke(Keystroke::parse(key).expect("a keystroke"), cx);
    });
    cx.run_until_parked();
    on(cx, window, frame);
}

fn two_rows(cx: &mut TestAppContext) -> Entity<ListState> {
    cx.new(|cx| ListState::new(cx).with_rows([ListRow::new("a", "A"), ListRow::new("b", "B")]))
}

/// A drawing of `state` as a composite list with a button in each row,
/// `<name>-a` and `<name>-b`, that notes in `shown` the row the keyboard
/// was on as it was drawn.
fn list_drawing(state: &Entity<ListState>, name: &'static str, shown: &Rc<Cell<usize>>) -> Drawing {
    let (state, shown) = (state.clone(), shown.clone());
    Box::new(move |_, cx| {
        shown.set(state.read(cx).cursor());
        vec![
            List::new(name, &state)
                .composite(true)
                .w(px(300.))
                .content(move |index, _, _, _| {
                    let row = if index == 0 { "a" } else { "b" };
                    Button::new(gpui_kit::ElementId::Name(format!("{name}-{row}").into()))
                        .label("Do")
                })
                .into_any_element(),
        ]
    })
}

// A composite List in a panel that does not observe its state, with no
// assistive technology reading the window: each arrow shows in the frame
// after it, and Tab then goes into the row the panel shows.
#[gpui_kit::test]
fn a_list_in_a_panel_that_observes_nothing_is_drawn_again_for_a_key(cx: &mut TestAppContext) {
    let stage = Stage::open(cx);
    let state = two_rows(cx);
    let shown = Rc::new(Cell::new(usize::MAX));
    drawn(&stage, cx, vec![list_drawing(&state, "documents", &shown)]);
    on(cx, stage.window, |window, cx| {
        assert!(!window.is_a11y_active());
        state.read(cx).focus_handle(cx).focus(window, cx);
    });
    for _ in 0..5 {
        on(cx, stage.window, frame);
    }
    assert_eq!(shown.get(), 0);
    for (key, row) in [("down", 1), ("up", 0), ("down", 1)] {
        keystroke(cx, stage.window, key);
        assert_eq!(state.read_with(cx, |state, _| state.cursor()), row, "{key}");
        assert_eq!(shown.get(), row, "the panel shows where {key} went");
    }
    keystroke(cx, stage.window, "tab");
    on(cx, stage.window, |window, _| {
        assert!(common::is_focused(window, "documents-b"));
    });
}

// The same for a Tree.
#[gpui_kit::test]
fn a_tree_in_a_panel_that_observes_nothing_is_drawn_again_for_a_key(cx: &mut TestAppContext) {
    let stage = Stage::open(cx);
    let state = cx.new(|cx| {
        TreeState::new(cx).with_items(
            [
                TreeItem::new("first", "First"),
                TreeItem::new("second", "Second"),
            ],
            cx,
        )
    });
    let shown = Rc::new(Cell::new(usize::MAX));
    drawn(
        &stage,
        cx,
        vec![Box::new({
            let (state, shown) = (state.clone(), shown.clone());
            move |_, cx| {
                shown.set(state.read(cx).cursor(cx));
                vec![Tree::new("tree", &state).w(px(300.)).into_any_element()]
            }
        })],
    );
    on(cx, stage.window, |window, cx| {
        assert!(!window.is_a11y_active());
        state.read(cx).focus_handle(cx).focus(window, cx);
    });
    for _ in 0..5 {
        on(cx, stage.window, frame);
    }
    assert_eq!(shown.get(), 0);
    for (key, row) in [("down", 1), ("up", 0), ("down", 1)] {
        keystroke(cx, stage.window, key);
        assert_eq!(
            state.read_with(cx, |state, cx| state.cursor(cx)),
            row,
            "{key}"
        );
        assert_eq!(shown.get(), row, "the panel shows where {key} went");
    }
}

// One state drawn by two panels of a window and by a panel of a second
// window: a key in one of them is shown by all three, and so is a change
// the application makes to the state. A frame that nothing changed for
// draws none of them again.
#[gpui_kit::test]
fn every_panel_that_draws_a_list_s_state_is_drawn_again_when_it_changes(cx: &mut TestAppContext) {
    let (stage, other) = (Stage::open(cx), Stage::open(cx));
    let state = two_rows(cx);
    let shown: [Rc<Cell<usize>>; 3] = std::array::from_fn(|_| Rc::new(Cell::new(usize::MAX)));
    drawn(
        &stage,
        cx,
        vec![
            list_drawing(&state, "left", &shown[0]),
            list_drawing(&state, "right", &shown[1]),
        ],
    );
    drawn(&other, cx, vec![list_drawing(&state, "far", &shown[2])]);
    on(cx, stage.window, |window, cx| {
        state.read(cx).focus_handle(cx).focus(window, cx);
    });
    let draw = |cx: &mut TestAppContext| {
        for window in [stage.window, other.window] {
            on(cx, window, frame);
        }
    };
    for _ in 0..5 {
        draw(cx);
    }
    let rows = |shown: &[Rc<Cell<usize>>; 3]| shown.clone().map(|shown| shown.get());
    assert_eq!(rows(&shown), [0, 0, 0]);
    keystroke(cx, stage.window, "down");
    draw(cx);
    assert_eq!(rows(&shown), [1, 1, 1], "a key");
    state.update(cx, |state, cx| state.set_cursor(0, cx));
    cx.run_until_parked();
    draw(cx);
    assert_eq!(rows(&shown), [0, 0, 0], "a change the application made");
    // Nothing changed: the panels are replayed.
    draw(cx);
    for shown in &shown {
        shown.set(usize::MAX);
    }
    draw(cx);
    assert_eq!(rows(&shown), [usize::MAX; 3], "an idle frame");
}

#[gpui_kit::test]
fn hidden_dock_tab_resets_input_alignment_when_direction_changes(cx: &mut TestAppContext) {
    use fluent_components::{Input, InputState};
    use gpui_kit::TextAlign;

    struct InputPage {
        name: &'static str,
        state: Entity<InputState>,
        focus: FocusHandle,
    }

    impl Panel for InputPage {
        fn panel_name(&self) -> &'static str {
            self.name
        }
    }

    impl DockPanel for InputPage {
        fn title(&self, _: &App) -> SharedString {
            SharedString::from(self.name)
        }
    }

    impl EventEmitter<PanelEvent> for InputPage {}

    impl Focusable for InputPage {
        fn focus_handle(&self, _: &App) -> FocusHandle {
            self.focus.clone()
        }
    }

    impl Render for InputPage {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .id(content(self.name))
                .test_support()
                .track_focus(&self.focus)
                .size_full()
                .child(Input::new(&self.state).w(px(240.)))
        }
    }

    cx.update(|cx| LayoutDirection::Rtl.set_global(cx));
    let stage = Stage::open(cx);
    let [alpha, beta] = on(cx, stage.window, |w, cx| {
        ["Alpha", "Beta"].map(|name| {
            cx.new(|cx| InputPage {
                name,
                state: cx.new(|cx| InputState::new(w, cx).default_value("Test")),
                focus: cx.focus_handle(),
            })
        })
    });
    stage.area(cx, |area, window, cx| {
        let tabs = DockLayout::tabs()
            .panel_view(dock::panel(alpha.clone()), cx)
            .panel_view(dock::panel(beta.clone()), cx);
        area.set_center(tabs, window, cx);
    });

    let alpha_input = alpha.read_with(cx, |p, _| p.state.clone());
    assert_eq!(
        alpha_input.read_with(cx, |i, _| i.presentation().text_align()),
        TextAlign::Right
    );

    // Switch to Beta (unmounting Alpha), switch direction to LTR, switch back to Alpha.
    stage.click(cx, (part::TAB, beta.entity_id().as_u64()));
    assert!(stage.shows(cx, "Beta"));
    cx.update(|cx| LayoutDirection::Ltr.set_global(cx));
    stage.settle(cx);
    stage.click(cx, (part::TAB, alpha.entity_id().as_u64()));
    assert!(stage.shows(cx, "Alpha"));

    let (align, start_x) = on(cx, stage.window, |_, cx| {
        let i = alpha_input.read(cx);
        let b = i.input_bounds();
        (
            i.presentation().text_align(),
            i.range_to_bounds(&(0..0)).unwrap().left() - b.left(),
        )
    });
    assert_eq!(
        align,
        TextAlign::Left,
        "hidden Dock tab Input must return to Left in LTR (start={start_x:?})"
    );
    assert_eq!(start_x, px(0.));

    // Zero steady-state notifications observed from a second window.
    let notifies = Rc::new(Cell::new(0usize));
    let _reader = mount(cx, WINDOW, {
        let s = alpha_input.clone();
        move |_, cx| {
            let _ = s.read(cx).value();
            Vec::new()
        }
    });
    let _sub = cx.update({
        let n = notifies.clone();
        let s = alpha_input.clone();
        move |cx| cx.observe(&s, move |_, _| n.set(n.get() + 1))
    });
    for _ in 0..5 {
        on(cx, stage.window, |w, cx| w.render_frame(cx));
        cx.run_until_parked();
    }
    assert_eq!(notifies.get(), 0, "Dock tab steady-state notifies");

    cx.update(|cx| LayoutDirection::Ltr.set_global(cx));
}

#[gpui_kit::test]
fn a_side_docks_edge_is_the_seam_and_follows_the_pointer_in_both_directions(
    cx: &mut TestAppContext,
) {
    let stage = Stage::open(cx);
    let [main, left, inner, right] = stage.pages(cx, ["Main", "Left", "Inner", "Right"]);
    stage.area(cx, |area, window, cx| {
        let tabs = |page: &Entity<Page>, cx: &mut Context<DockArea>| {
            DockLayout::tabs().panel_view(dock::panel(page.clone()), cx)
        };
        area.set_center(tabs(&main, cx), window, cx);
        let split = DockLayout::h_split()
            .child(tabs(&left, cx), Some(px(120.)))
            .child(tabs(&inner, cx), None);
        area.set_dock(DockPlacement::Left, split, window, cx);
        area.set_dock(DockPlacement::Right, tabs(&right, cx), window, cx);
        area.set_dock_size(DockPlacement::Left, px(240.), window, cx);
        area.set_dock_size(DockPlacement::Right, px(140.), window, cx);
    });
    // The seam of a dock with the centre, and which way the centre is.
    let seam = |cx: &mut TestAppContext, names: [&str; 2]| {
        let dock = stage
            .bounds(cx, content(names[0]))
            .union(&stage.bounds(cx, content(names[1])));
        if dock.right() <= stage.bounds(cx, content("Main")).left() {
            (dock.right(), 1.)
        } else {
            (dock.left(), -1.)
        }
    };

    for direction in [LayoutDirection::Ltr, LayoutDirection::Rtl] {
        cx.update(|cx| direction.set_global(cx));
        stage.settle(cx);

        for (edge, names) in [
            ("dock-edge-left", ["Left", "Inner"]),
            ("dock-edge-right", ["Right", "Right"]),
        ] {
            let (at, inward) = seam(cx, names);
            assert_eq!(
                (inward > 0.) == (edge == "dock-edge-left"),
                !direction.is_rtl()
            );
            let handle = stage.bounds(cx, edge);
            let hugged = if inward > 0. {
                handle.right()
            } else {
                handle.left()
            };
            assert_eq!(hugged, at, "{direction:?}: {edge}");

            let to = point(handle.center().x + px(30.) * inward, handle.center().y);
            stage.drag(cx, handle.center(), to);
            assert_eq!(seam(cx, names).0, to.x, "{direction:?}: {edge}");
        }

        // Base lays a split out from the left in both directions.
        let from = stage.bounds(cx, content("Inner")).origin;
        let to = point(from.x + px(10.), from.y);
        stage.drag(cx, from, to);
        assert_eq!(stage.bounds(cx, content("Left")).right(), to.x);
    }
}

/// One divider of [`stage_with_every_divider`], by its place among them.
struct Divider {
    name: &'static str,
    index: usize,
    /// Between columns, not rows.
    vertical: bool,
    /// The seam is on the line's right, not on its left or top.
    far: bool,
}

/// An area with a divider of each kind, at `scale`: the edges of three docks
/// and a split along each axis. The left dock's line starts `start` into the
/// area, and the others move with it.
fn stage_with_every_divider(
    cx: &mut TestAppContext,
    direction: LayoutDirection,
    start: Pixels,
    scale: f32,
) -> (Stage, [Divider; 5]) {
    let stage = Stage::open(cx);
    cx.update(|cx| direction.set_global(cx));
    let [left, right, bottom, first, second, third] =
        stage.pages(cx, ["Left", "Right", "Bottom", "First", "Second", "Third"]);
    let left_width = start + px(1.);
    let across = px(220.) - start;
    stage.area(cx, |area, window, cx| {
        let tabs = |page: &Entity<Page>, cx: &mut Context<DockArea>| {
            DockLayout::tabs().panel_view(dock::panel(page.clone()), cx)
        };
        let rows = DockLayout::v_split()
            .child(tabs(&second, cx), Some(start + px(20.)))
            .child(tabs(&third, cx), None);
        let columns = DockLayout::h_split()
            .child(tabs(&first, cx), Some(px(199.)))
            .child(rows, None);
        area.set_center(columns, window, cx);
        for (placement, page, size) in [
            (DockPlacement::Left, &left, left_width),
            (DockPlacement::Right, &right, across),
            (DockPlacement::Bottom, &bottom, across),
        ] {
            area.set_dock(placement, tabs(page, cx), window, cx);
            area.set_dock_size(placement, size, window, cx);
        }
    });
    on(cx, stage.window, |window, _| window.set_scale_factor(scale));
    stage.settle(cx);

    let rtl = direction.is_rtl();
    let (left_line, right_line, columns) = if rtl {
        (AREA.width - left_width, across - px(1.), across)
    } else {
        (start, AREA.width - across, left_width)
    };
    let origin = stage.bounds(cx, "stage").origin;
    let dividers = on(cx, stage.window, |window, _| {
        let found = window.find_all(part::DIVIDER);
        assert_eq!(found.len(), 5);
        [
            ("left dock", left_line, true, !rtl),
            ("right dock", right_line, true, rtl),
            ("bottom dock", AREA.height - across, false, false),
            ("columns", columns + px(199.), true, false),
            ("rows", start + px(20.), false, false),
        ]
        .map(|(name, at, vertical, far)| Divider {
            name,
            index: found
                .iter()
                .position(|divider| {
                    let bounds = divider.bounds();
                    let is_vertical = bounds.size.width < bounds.size.height;
                    let from = if vertical {
                        bounds.left() - origin.x
                    } else {
                        bounds.top() - origin.y
                    };
                    is_vertical == vertical && (from - at).abs() < px(2.)
                })
                .unwrap_or_else(|| panic!("{direction:?} {scale}x: no {name} line at {at:?}")),
            vertical,
            far,
        })
    });
    (stage, dividers)
}

/// What is wrong with the line `divider` is painted as in `color`: it should
/// be as wide in device pixels as any thin border, and on the seam.
fn divider_fault(window: &Window, divider: &Divider, color: gpui_kit::Hsla) -> Option<String> {
    let scale = window.scale_factor();
    // GPUI rounds a stroke down at a half, and never to nothing.
    let device = |length: Pixels| (length.as_f32() * scale - 0.5).ceil();
    let expected = device(px(1.)).max(1.);
    let within = window.find_all(part::DIVIDER)[divider.index].bounds();
    let lines: Vec<_> = window
        .painted_quads()
        .into_iter()
        .filter(|quad| quad.background == color.into())
        // A border is painted as its whole box, masked to the border.
        .map(|quad| quad.bounds.intersect(&quad.content_mask.bounds))
        .filter(|painted| {
            painted.size.width.as_f32() > 0.
                && painted.size.height.as_f32() > 0.
                && painted.left().as_f32() >= device(within.left())
                && painted.right().as_f32() <= device(within.right())
                && painted.top().as_f32() >= device(within.top())
                && painted.bottom().as_f32() <= device(within.bottom())
        })
        .collect();
    let [line] = lines.as_slice() else {
        return Some(format!("{} lines painted", lines.len()));
    };
    let (from, to, near, far, length, seam) = if divider.vertical {
        (
            line.left(),
            line.right(),
            within.left(),
            within.right(),
            line.size.height,
            within.size.height,
        )
    } else {
        (
            line.top(),
            line.bottom(),
            within.top(),
            within.bottom(),
            line.size.width,
            within.size.width,
        )
    };
    let (from, to) = (from.as_f32(), to.as_f32());
    if to - from != expected {
        return Some(format!("{} device pixels, not {expected}", to - from));
    }
    let on_seam = if divider.far {
        to == device(far)
    } else {
        from == device(near)
    };
    if !on_seam {
        return Some(format!("{from}..{to} is off the seam"));
    }
    (length.as_f32() != device(seam)).then(|| "shorter than the seam".to_owned())
}

#[gpui_kit::test]
fn dividers_are_as_wide_as_a_thin_border_at_every_scale(cx: &mut TestAppContext) {
    let mut faults = Vec::new();
    for direction in [LayoutDirection::Ltr, LayoutDirection::Rtl] {
        for scale in [
            1., 1.1, 1.15, 1.25, 1.3, 1.35, 1.5, 1.65, 1.7, 1.75, 1.9, 2., 2.25,
        ] {
            // At 1.5x the first starts on a device pixel and the second
            // halfway into one.
            for start in [px(100.), px(101.)] {
                let (stage, dividers) = stage_with_every_divider(cx, direction, start, scale);
                let color = cx.update(|cx| cx.fluent().colors.neutral_stroke_2);
                on(cx, stage.window, |window, _| {
                    for divider in &dividers {
                        if let Some(fault) = divider_fault(window, divider, color) {
                            let name = divider.name;
                            faults
                                .push(format!("{direction:?} {scale}x {start:?} {name}: {fault}"));
                        }
                    }
                });
            }
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

#[gpui_kit::test]
fn a_divider_keeps_its_width_under_the_pointer_and_while_dragged(cx: &mut TestAppContext) {
    let mut faults = Vec::new();
    for direction in [LayoutDirection::Ltr, LayoutDirection::Rtl] {
        let (stage, dividers) = stage_with_every_divider(cx, direction, px(110.), 1.35);
        for appearance in THEMES {
            cx.update(|cx| FluentTheme::change(appearance, cx));
            stage.settle(cx);
            let [rest, hover, held] = cx.update(|cx| {
                let colors = &cx.fluent().colors;
                [
                    colors.neutral_stroke_2,
                    colors.neutral_stroke_1_hover,
                    colors.compound_brand_stroke,
                ]
            });
            for divider in &dividers {
                on(cx, stage.window, |window, cx| {
                    let mut check = |window: &Window, state: &str, color| {
                        if let Some(fault) = divider_fault(window, divider, color) {
                            let name = divider.name;
                            faults.push(format!(
                                "{direction:?} {appearance:?} {name}, {state}: {fault}"
                            ));
                        }
                    };
                    let draw = |window: &mut Window, cx: &mut App| {
                        window.render_frame(cx);
                        window.render_frame(cx);
                    };
                    check(window, "at rest", rest);

                    let mut at = window.find_all(part::DIVIDER)[divider.index]
                        .bounds()
                        .center();
                    window.pointer_move(at, None, cx);
                    draw(window, cx);
                    check(window, "under the pointer", hover);

                    window.pointer_down(at, MouseButton::Left, cx);
                    draw(window, cx);
                    check(window, "pressed", held);

                    for by in [px(5.), px(1.), px(-6.)] {
                        at = if divider.vertical {
                            point(at.x + by, at.y)
                        } else {
                            point(at.x, at.y + by)
                        };
                        window.pointer_move(at, Some(MouseButton::Left), cx);
                        draw(window, cx);
                        check(window, "dragged", held);
                    }
                    window.pointer_up(at, MouseButton::Left, cx);
                    window.pointer_move(point(px(1.), px(1.)), None, cx);
                });
                stage.settle(cx);
            }
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

#[gpui_kit::test]
fn divider_hit_areas_hover_and_drag_work_on_every_side_in_both_directions(cx: &mut TestAppContext) {
    for direction in [LayoutDirection::Ltr, LayoutDirection::Rtl] {
        let (stage, dividers) = stage_with_every_divider(cx, direction, px(120.), 1.65);
        let [rest, hover] = cx.update(|cx| {
            let colors = &cx.fluent().colors;
            [colors.neutral_stroke_2, colors.neutral_stroke_1_hover]
        });

        for (id, vertical, divider) in [
            ("dock-edge-left", true, &dividers[0]),
            ("dock-edge-right", true, &dividers[1]),
            ("dock-edge-bottom", false, &dividers[2]),
        ] {
            let band = stage.bounds(cx, id);
            let extent = if vertical {
                band.size.width
            } else {
                band.size.height
            };
            let device = |length: Pixels| (length.as_f32() * 1.65 - 0.5).ceil();
            assert_eq!(
                device(extent),
                device(px(5.)),
                "{direction:?} {id}: 5px grab band"
            );

            // Point inside the inner grab padding (away from the 1px hairline).
            let grab = if !vertical {
                point(band.center().x, band.bottom() - px(1.))
            } else if divider.far {
                point(band.left() + px(1.), band.center().y)
            } else {
                point(band.right() - px(1.), band.center().y)
            };
            on(cx, stage.window, |window, cx| {
                assert_eq!(
                    divider_fault(window, divider, rest),
                    None,
                    "{direction:?} {id}: at rest"
                );
                window.pointer_move(grab, None, cx);
                window.render_frame(cx);
                window.render_frame(cx);
                assert_eq!(
                    divider_fault(window, divider, hover),
                    None,
                    "{direction:?} {id}: hovered in grab padding"
                );
            });

            let before = stage.bounds(cx, id);
            let delta = if !vertical {
                point(px(0.), px(-16.))
            } else if divider.far {
                point(px(16.), px(0.))
            } else {
                point(px(-16.), px(0.))
            };
            let to = point(grab.x + delta.x, grab.y + delta.y);
            stage.drag(cx, grab, to);
            let after = stage.bounds(cx, id);
            let moved = if vertical {
                (after.origin.x - before.origin.x).abs()
            } else {
                (after.origin.y - before.origin.y).abs()
            };
            let seam = if !vertical {
                after.top()
            } else if divider.far {
                after.right()
            } else {
                after.left()
            };
            let target = if vertical { to.x } else { to.y };
            assert!(
                (seam - target).abs() <= px(1.) && moved >= px(8.),
                "{direction:?} {id}: drag from grab padding resized (seam {seam:?}, target {target:?}, moved {moved:?})"
            );
            on(cx, stage.window, |window, cx| {
                window.pointer_move(point(px(1.), px(1.)), None, cx);
            });
            stage.settle(cx);
        }

        // Split dividers still drag along both axes from their grab band.
        for (panel, vertical, delta) in [
            ("First", true, point(px(14.), px(0.))),
            ("Second", false, point(px(0.), px(14.))),
        ] {
            let before = stage.bounds(cx, content(panel));
            let grab = if vertical {
                point(before.right() - px(2.), before.center().y)
            } else {
                point(before.center().x, before.bottom() - px(2.))
            };
            stage.drag(cx, grab, point(grab.x + delta.x, grab.y + delta.y));
            let after = stage.bounds(cx, content(panel));
            let grew = if vertical {
                after.size.width - before.size.width
            } else {
                after.size.height - before.size.height
            };
            assert!(
                grew >= px(8.),
                "{direction:?} split {panel}: drag from grab band resized (grew {grew:?})"
            );
        }
    }
}

/// A dock whose skin `configure` sets up, with one group of `pages`, and the
/// handle an application keeps to its skin.
fn sized_dock(
    window: &mut Window,
    cx: &mut App,
    pages: &[&Entity<Page>],
    configure: impl FnOnce(DockSkin) -> DockSkin,
) -> (Entity<DockArea>, Rc<DockSkin>) {
    let mut kept = None;
    let area = cx.new(|cx| {
        let skin = Rc::new(configure(DockSkin::new(cx.weak_entity())));
        kept = Some(skin.clone());
        DockArea::new("sized", Some(1), window, cx).with_renderer(skin)
    });
    area.update(cx, |area, cx| {
        let mut tabs = DockLayout::tabs();
        for page in pages {
            tabs = tabs.panel_view(dock::panel((*page).clone()), cx);
        }
        area.set_center(tabs, window, cx);
    });
    (area, kept.expect("the area was built"))
}

/// The heights of a page's tab, of the band it is in, and of the preview that
/// follows the pointer when the tab is dragged.
fn tab_heights(stage: &Stage, cx: &mut TestAppContext, page: &Entity<Page>) -> [Pixels; 3] {
    let shown = stage.bounds(cx, tab(page));
    let band = stage.bounds(cx, content(page.read_with(cx, |page, _| page.name))).top()
        - shown.top()
        // The band's own stroke, under the tabs.
        - px(1.);
    let from = shown.center();
    let preview = on(cx, stage.window, |window, cx| {
        window.pointer_move(from, None, cx);
        window.pointer_down(from, MouseButton::Left, cx);
        for by in [px(4.), px(8.)] {
            let to = point(from.x + by, from.y);
            window.pointer_move(to, Some(MouseButton::Left), cx);
            window.render_frame(cx);
        }
        assert!(cx.has_active_drag(), "a tab is being dragged");
        let preview = window.find("dock-drag-preview").bounds().size.height;
        window.pointer_up(from, MouseButton::Left, cx);
        window.pointer_move(point(px(1.), px(1.)), None, cx);
        preview
    });
    stage.settle(cx);
    [shown.size.height, band, preview]
}

#[gpui_kit::test]
fn two_docks_in_one_window_have_their_own_sizes(cx: &mut TestAppContext) {
    type Areas = Rc<RefCell<Vec<Entity<DockArea>>>>;
    let areas = Areas::default();
    let window = mount(cx, WINDOW, {
        let areas = areas.clone();
        move |_, _| {
            areas
                .borrow()
                .iter()
                .map(|area| {
                    div()
                        .w(AREA.width)
                        .h(AREA.height / 2.)
                        .child(area.clone())
                        .into_any_element()
                })
                .collect()
        }
    });
    let stage = Stage {
        window,
        slot: Rc::default(),
    };
    // Two panels each: Base does not let the only panel of an area be dragged.
    let [alpha, beta, gamma, delta] = stage.pages(cx, ["Alpha", "Beta", "Gamma", "Delta"]);
    let (own, follows) = on(cx, window, |window, cx| {
        let (first, own) = sized_dock(window, cx, &[&alpha, &gamma], |skin| skin.small());
        let (second, follows) = sized_dock(window, cx, &[&beta, &delta], |skin| skin);
        areas.borrow_mut().extend([first, second]);
        (own, follows)
    });
    stage.settle(cx);
    assert_eq!(own.size(), Some(FluentSize::Small));
    assert_eq!(follows.size(), None);

    for (scale, small, medium) in [(1., px(24.), px(32.)), (2., px(40.), px(52.))] {
        cx.update(|cx| FluentTheme::update(|theme| theme.set_text_scale(scale), cx));
        // The application's own size reaches the dock that has none, and only
        // that one.
        for (tier, followed) in [(FluentSize::Medium, medium), (FluentSize::Small, small)] {
            cx.update(|cx| {
                change_control_size(tier, cx);
                own.set_size(Some(FluentSize::Small), cx);
            });
            stage.settle(cx);
            assert_eq!(tab_heights(&stage, cx, &alpha), [small; 3], "{scale}x");
            assert_eq!(tab_heights(&stage, cx, &beta), [followed; 3], "{scale}x");

            // Large has the height of Medium here, as in DocumentTabs.
            cx.update(|cx| own.set_size(Some(FluentSize::Large), cx));
            stage.settle(cx);
            assert_eq!(tab_heights(&stage, cx, &alpha), [medium; 3], "{scale}x");
            assert_eq!(tab_heights(&stage, cx, &beta), [followed; 3], "{scale}x");
        }
    }
}

#[gpui_kit::test]
fn a_new_size_redraws_a_dock_that_nothing_else_changed(cx: &mut TestAppContext) {
    let stage = Stage::open(cx);
    let [alpha, beta] = stage.pages(cx, ["Alpha", "Beta"]);
    let (area, skin) = on(cx, stage.window, |window, cx| {
        sized_dock(window, cx, &[&alpha], |skin| skin)
    });
    *stage.slot.borrow_mut() = Some(area.clone());
    stage.settle(cx);
    // Read without asking for a frame: the change has to bring its own.
    let drawn = |cx: &mut TestAppContext, page: &Entity<Page>| {
        cx.run_until_parked();
        let shown = stage.bounds(cx, tab(page));
        let panel = stage.bounds(cx, content(page.read_with(cx, |page, _| page.name)));
        (shown.size.height, panel.top() - shown.top())
    };
    let small = (px(24.), px(25.));
    let medium = (px(32.), px(33.));
    assert_eq!(drawn(cx, &alpha), medium);

    cx.update(|cx| skin.set_size(Some(FluentSize::Small), cx));
    assert_eq!(skin.size(), Some(FluentSize::Small));
    assert_eq!(drawn(cx, &alpha), small);

    // From code that is updating the area itself.
    cx.update(|cx| area.update(cx, |_, cx| skin.set_size(Some(FluentSize::Medium), cx)));
    assert_eq!(drawn(cx, &alpha), medium);

    // No size follows the application's again.
    cx.update(|cx| change_control_size(FluentSize::Small, cx));
    assert_eq!(drawn(cx, &alpha), medium);
    cx.update(|cx| skin.set_size(None, cx));
    assert_eq!(skin.size(), None);
    assert_eq!(drawn(cx, &alpha), small);

    // A group made later has the dock's size too.
    cx.update(|cx| skin.set_size(Some(FluentSize::Medium), cx));
    on(cx, stage.window, |window, cx| {
        area.update(cx, |area, cx| {
            let tabs = DockLayout::tabs().panel_view(dock::panel(beta.clone()), cx);
            area.set_center(tabs, window, cx);
        });
    });
    stage.settle(cx);
    assert_eq!(drawn(cx, &beta), medium);
}

#[gpui_kit::test]
fn a_size_set_after_the_dock_is_gone_does_nothing(cx: &mut TestAppContext) {
    let stage = Stage::open(cx);
    let [alpha] = stage.pages(cx, ["Alpha"]);
    let (area, skin) = on(cx, stage.window, |window, cx| {
        sized_dock(window, cx, &[&alpha], |skin| skin)
    });
    *stage.slot.borrow_mut() = Some(area.clone());
    stage.settle(cx);

    let gone = area.downgrade();
    drop(area);
    stage.slot.borrow_mut().take();
    stage.settle(cx);
    assert!(gone.upgrade().is_none(), "the skin does not keep its area");

    cx.update(|cx| skin.set_size(Some(FluentSize::Small), cx));
    stage.settle(cx);
    assert_eq!(skin.size(), Some(FluentSize::Small));
}

#[gpui_kit::test]
fn setting_the_same_size_does_not_notify_and_setting_during_render_works(cx: &mut TestAppContext) {
    struct SyncPanel {
        focus: FocusHandle,
        skin: Rc<DockSkin>,
        target: Rc<Cell<Option<Option<FluentSize>>>>,
    }
    impl Panel for SyncPanel {
        fn panel_name(&self) -> &'static str {
            "sync"
        }
    }
    impl DockPanel for SyncPanel {
        fn title(&self, _: &App) -> SharedString {
            "Sync".into()
        }
    }
    impl EventEmitter<PanelEvent> for SyncPanel {}
    impl Focusable for SyncPanel {
        fn focus_handle(&self, _: &App) -> FocusHandle {
            self.focus.clone()
        }
    }
    impl Render for SyncPanel {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            if let Some(size) = self.target.take() {
                self.skin.set_size(size, cx);
            }
            div()
                .id(content("Sync"))
                .test_support()
                .track_focus(&self.focus)
                .size_full()
        }
    }

    let desired_in_parent: Rc<Cell<Option<Option<FluentSize>>>> = Rc::default();
    let area_slot: Rc<RefCell<Option<Entity<DockArea>>>> = Rc::default();
    let skin_slot: Rc<RefCell<Option<Rc<DockSkin>>>> = Rc::default();
    let window = mount(cx, WINDOW, {
        let desired_in_parent = desired_in_parent.clone();
        let area_slot = area_slot.clone();
        let skin_slot = skin_slot.clone();
        move |_, cx| {
            if let (Some(size), Some(skin)) = (
                desired_in_parent.get(),
                skin_slot.borrow().as_ref().cloned(),
            ) {
                skin.set_size(size, cx);
            }
            area_slot
                .borrow()
                .iter()
                .map(|area| {
                    div()
                        .w(AREA.width)
                        .h(AREA.height)
                        .child(area.clone())
                        .into_any_element()
                })
                .collect()
        }
    });
    let stage = Stage {
        window,
        slot: Rc::default(),
    };
    let panel_target: Rc<Cell<Option<Option<FluentSize>>>> = Rc::default();
    let (area, skin, sync_panel) = on(cx, window, |window, cx| {
        let mut kept = None;
        let area = cx.new(|cx| {
            let skin = Rc::new(DockSkin::new(cx.weak_entity()));
            kept = Some(skin.clone());
            DockArea::new("sync-area", Some(1), window, cx).with_renderer(skin)
        });
        let skin = kept.expect("the area was built");
        let sync_panel = cx.new(|cx| SyncPanel {
            focus: cx.focus_handle(),
            skin: skin.clone(),
            target: panel_target.clone(),
        });
        area.update(cx, |area, cx| {
            area.set_center(
                DockLayout::tabs().panel_view(dock::panel(sync_panel.clone()), cx),
                window,
                cx,
            );
        });
        (area, skin, sync_panel)
    });
    *area_slot.borrow_mut() = Some(area.clone());
    *skin_slot.borrow_mut() = Some(skin.clone());
    stage.settle(cx);

    let notifications = Rc::new(Cell::new(0usize));
    let _observer = cx.update(|cx| {
        let notifications = notifications.clone();
        cx.observe(&area, move |_, _| {
            notifications.set(notifications.get() + 1);
        })
    });

    // Setting the same value (`None` -> `None`) does not notify.
    cx.update(|cx| skin.set_size(None, cx));
    cx.run_until_parked();
    assert_eq!(notifications.get(), 0);

    // Changing to `Small` notifies once; repeating `Small` does not.
    cx.update(|cx| skin.set_size(Some(FluentSize::Small), cx));
    cx.run_until_parked();
    assert_eq!(notifications.get(), 1);
    let sync_tab = (part::TAB, sync_panel.entity_id().as_u64());
    assert_eq!(stage.bounds(cx, sync_tab).size.height, px(24.));

    cx.update(|cx| skin.set_size(Some(FluentSize::Small), cx));
    cx.run_until_parked();
    assert_eq!(notifications.get(), 1);

    // Setting during the parent's render takes effect on the same frame and
    // repeating on later renders does not keep notifying.
    desired_in_parent.set(Some(Some(FluentSize::Medium)));
    stage.settle(cx);
    assert_eq!(stage.bounds(cx, sync_tab).size.height, px(32.));
    let after_parent_sync = notifications.get();
    stage.settle(cx);
    assert_eq!(notifications.get(), after_parent_sync);
    desired_in_parent.set(None);

    // Setting from inside a panel's render does not panic and applies cleanly.
    panel_target.set(Some(Some(FluentSize::Small)));
    cx.update(|cx| sync_panel.update(cx, |_, cx| cx.notify()));
    stage.settle(cx);
    assert_eq!(skin.size(), Some(FluentSize::Small));
    assert_eq!(stage.bounds(cx, sync_tab).size.height, px(24.));
}

#[gpui_kit::test]
fn a_docks_size_reaches_nested_splits_overflow_menus_and_moved_panels(cx: &mut TestAppContext) {
    type Areas = Rc<RefCell<Vec<Entity<DockArea>>>>;
    let areas = Areas::default();
    let area_size = size(AREA.width, px(320.));
    let window = mount(cx, size(AREA.width + px(40.), px(680.)), {
        let areas = areas.clone();
        move |_, _| {
            areas
                .borrow()
                .iter()
                .map(|area| {
                    div()
                        .w(area_size.width)
                        .h(area_size.height)
                        .child(area.clone())
                        .into_any_element()
                })
                .collect()
        }
    });
    let stage = Stage {
        window,
        slot: Rc::default(),
    };
    cx.update(|cx| change_control_size(FluentSize::Medium, cx));

    let [
        left,
        right,
        bottom,
        nested_top,
        nested_bottom,
        target_a,
        target_b,
    ] = stage.pages(
        cx,
        [
            "Left", "Right", "Bottom", "Top", "Lower", "TargetA", "TargetB",
        ],
    );
    let overflow = stage.pages(
        cx,
        [
            "Budget",
            "Photos",
            "Trips",
            "Collections",
            "Spending",
            "Reservations",
            "Activity",
        ],
    );
    let (small_area, medium_area) = on(cx, window, |window, cx| {
        let small_area = cx.new(|cx| {
            let skin = Rc::new(DockSkin::new(cx.weak_entity()).small());
            DockArea::new("small-nested", Some(1), window, cx).with_renderer(skin)
        });
        small_area.update(cx, |area, cx| {
            let tabs = |page: &Entity<Page>, cx: &mut Context<DockArea>| {
                DockLayout::tabs().panel_view(dock::panel(page.clone()), cx)
            };
            let mut crowded = DockLayout::tabs();
            for page in &overflow {
                crowded = crowded.panel_view(dock::panel(page.clone()), cx);
            }
            let nested = DockLayout::v_split()
                .child(tabs(&nested_top, cx), Some(px(120.)))
                .child(tabs(&nested_bottom, cx), None);
            let center = DockLayout::h_split()
                .child(crowded, Some(px(260.)))
                .child(nested, None);
            area.set_center(center, window, cx);
            area.set_dock(DockPlacement::Left, tabs(&left, cx), window, cx);
            area.set_dock(DockPlacement::Right, tabs(&right, cx), window, cx);
            area.set_dock(DockPlacement::Bottom, tabs(&bottom, cx), window, cx);
            area.set_dock_size(DockPlacement::Left, px(120.), window, cx);
            area.set_dock_size(DockPlacement::Right, px(120.), window, cx);
            area.set_dock_size(DockPlacement::Bottom, px(80.), window, cx);
        });

        let (medium_area, _) =
            sized_dock(window, cx, &[&target_a, &target_b], |skin| skin.medium());
        areas
            .borrow_mut()
            .extend([small_area.clone(), medium_area.clone()]);
        (small_area, medium_area)
    });
    stage.settle(cx);

    // Every tab strip across side docks, bottom dock, nested splits and
    // overflowing group follows the dock's Small size (24px).
    for page in [
        &left,
        &right,
        &bottom,
        &nested_top,
        &nested_bottom,
        &overflow[0],
    ] {
        assert_eq!(stage.bounds(cx, tab(page)).size.height, px(24.));
    }
    // The Maximize button stays 24px across every group.
    let zoom_heights: Vec<_> = on(cx, window, |window, _| {
        window
            .find_all_by_label("Maximize")
            .into_iter()
            .map(|el| el.bounds().size.height)
            .collect()
    });
    assert!(!zoom_heights.is_empty());
    assert!(zoom_heights.iter().all(|&h| h == px(24.)));

    // Overflow scroll buttons appear and the All tabs menu follows Small (24px rows).
    let crowded_tab = stage.bounds(cx, tab(&overflow[0]));
    let nested_tab = stage.bounds(cx, tab(&nested_top));
    let all_tabs_at = on(cx, window, |window, _| {
        assert!(window.try_find(documenttabs::part::SCROLL_END).is_some());
        window
            .find_all(documenttabs::part::ALL_TABS)
            .into_iter()
            .map(|el| el.bounds())
            .find(|bounds| {
                (bounds.center().y - crowded_tab.center().y).abs() < px(4.)
                    && bounds.left() >= crowded_tab.left()
                    && bounds.right() <= nested_tab.left()
            })
            .expect("crowded group's All tabs button")
            .center()
    });
    on(cx, window, |window, cx| {
        window.pointer_move(all_tabs_at, None, cx);
        window.pointer_down(all_tabs_at, MouseButton::Left, cx);
        window.pointer_up(all_tabs_at, MouseButton::Left, cx);
    });
    stage.settle(cx);
    let menu_item_id = documenttabs::part::all_tabs_item(&key(&overflow[0]).to_string());
    assert_eq!(stage.bounds(cx, menu_item_id.clone()).size.height, px(24.));
    // Dismiss the All tabs menu by selecting the first tab.
    stage.click(cx, menu_item_id);

    // Moving a panel from the Small dock to the Medium dock makes it adopt the
    // Medium dock's tab, band and drag preview heights.
    assert_eq!(tab_heights(&stage, cx, &overflow[0]), [px(24.); 3]);
    on(cx, window, |window, cx| {
        small_area.update(cx, |area, cx| {
            area.remove_panel(nested_bottom.clone(), window, cx);
        });
        medium_area.update(cx, |area, cx| {
            area.add_panel_view(
                dock::panel(nested_bottom.clone()),
                DockPlacement::Center,
                None,
                window,
                cx,
            );
        });
    });
    stage.settle(cx);
    assert_eq!(tab_heights(&stage, cx, &nested_bottom), [px(32.); 3]);
    assert_eq!(tab_heights(&stage, cx, &overflow[0]), [px(24.); 3]);
}
