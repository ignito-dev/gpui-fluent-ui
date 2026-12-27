//! UI integration tests for [`fluent_components::StatusBar`].
//!
//! A status bar has no Fluent UI React reference, so the numbers of the
//! tokens table in `docs/components/statusbar.md` are asserted here, one by
//! one.

mod common;

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use common::{PaintedBox, SMALL_WINDOW, bounds_of, mount, on, painted_boxes};
use fluent_components::statusbar::part;
use fluent_components::{
    FluentSize, IconName, MenuItem, MenuList, Sizable as _, StatusBar, StatusItem,
    change_control_size,
};
use fluent_theme::ActiveFluentTheme as _;
use gpui_kit::test::{TestQueryExt as _, TestWindowExt as _};
use gpui_kit::{
    AnyWindowHandle, Bounds, InteractiveElement as _, IntoElement as _, ParentElement as _, Pixels,
    Role, SharedString, StatefulInteractiveElement as _, Styled as _, TestAppContext, Window, div,
    px,
};

/// The bar's width in every test: a window's, less the fixture's margins.
const BAR_WIDTH: f32 = 600.;

/// What was painted at exactly `bounds`: a box can be painted as more than
/// one quad, its fill and its border.
fn painted_at(window: &Window, bounds: Bounds<Pixels>) -> Vec<PaintedBox> {
    painted_boxes(window)
        .into_iter()
        .filter(|painted| painted.bounds == bounds)
        .collect()
}

/// A workspace status bar: item count and selection at the start; zoom, view
/// layout and sync status at the end, `pressed` counting clicks on `items`.
fn workspace_bar(separators: bool, pressed: Rc<Cell<usize>>) -> StatusBar {
    StatusBar::new("status")
        .start(
            StatusItem::new("items", "24 items")
                .accessibility_label("Show item summary")
                .on_click(move |_, _, _| pressed.set(pressed.get() + 1)),
        )
        .start(StatusItem::new("selection", "3 selected").icon(IconName::CheckmarkCircle))
        .end(
            StatusItem::new("zoom", "100%").menu(
                MenuList::new()
                    .entry(MenuItem::new("zoom-in", "Zoom in"))
                    .entry(MenuItem::new("zoom-out", "Zoom out")),
            ),
        )
        .end(StatusItem::new("layout", "Grid view"))
        .end(StatusItem::new("sync", "Synced").on_click(|_, _, _| {}))
        .separators(separators)
}

fn mount_bar(
    cx: &mut TestAppContext,
    separators: bool,
    pressed: Rc<Cell<usize>>,
) -> AnyWindowHandle {
    mount(cx, SMALL_WINDOW, move |_, _| {
        vec![
            workspace_bar(separators, pressed.clone())
                .w(px(BAR_WIDTH))
                .into_any_element(),
        ]
    })
}

/// The bar is 32px (a small control's 24px plus 4px spacingVerticalXS above
/// and below) of colorNeutralBackground2 under a 1px colorNeutralStroke2 top
/// line, padded spacingHorizontalXS (4px) at its ends.
#[gpui_kit::test]
fn the_bar_is_32px_of_background_2_under_a_stroke_2_line(cx: &mut TestAppContext) {
    let window = mount_bar(cx, false, Rc::default());
    on(cx, window, |window, cx| {
        let theme = cx.fluent();
        let colors = &theme.colors;
        let bar = bounds_of(window, "status");
        assert_eq!(bar.size.height, px(32.));
        assert_eq!(bar.size.width, px(BAR_WIDTH));
        let painted = painted_at(window, bar);
        assert!(
            painted
                .iter()
                .any(|quad| quad.has_background(colors.neutral_background_2)),
            "{painted:?}"
        );
        // The top hairline is a 1px strip spanning the bar's top edge.
        let top_line = Bounds::new(bar.origin, gpui_kit::size(bar.size.width, px(1.)));
        assert!(
            painted_at(window, top_line)
                .iter()
                .any(|quad| quad.has_background(colors.neutral_stroke_2)),
            "{:?}",
            painted_boxes(window)
        );
        assert_eq!(theme.stroke.thin, px(1.));
        assert_eq!(theme.spacing.horizontal.xs, px(4.));
        let start = window.within("status").find(part::START).bounds();
        let end = window.within("status").find(part::END).bounds();
        assert_eq!(start.left() - bar.left(), px(4.));
        assert_eq!(bar.right() - end.right(), px(4.));
        // The groups sit centred on whole pixels, 4px from both top and bottom.
        assert_eq!(start.center().y, end.center().y);
        assert_eq!(start.top() - bar.top(), px(4.));
        assert_eq!(bar.bottom() - start.bottom(), px(4.));
    });
}

/// Items in a group are spacingHorizontalXS (4px) apart.
#[gpui_kit::test]
fn items_are_4px_apart(cx: &mut TestAppContext) {
    let window = mount_bar(cx, false, Rc::default());
    on(cx, window, |window, _| {
        let items = bounds_of(window, "items");
        let selection = bounds_of(window, "selection");
        assert_eq!(selection.left() - items.right(), px(4.));
        let zoom = bounds_of(window, "zoom");
        let layout = bounds_of(window, "layout");
        let sync = bounds_of(window, "sync");
        assert_eq!(layout.left() - zoom.right(), px(4.));
        assert_eq!(sync.left() - layout.right(), px(4.));
    });
}

/// A text item is caption1's 16px line, padded spacingHorizontalS (8px)
/// either side; its glyph is 12px, 4px before the text. (GPUI's test scene
/// does not record a text's colour: colorNeutralForeground2 is seen in the
/// pictures.)
#[gpui_kit::test]
fn a_text_item_is_caption1_padded_8px_with_a_12px_glyph(cx: &mut TestAppContext) {
    let window = mount_bar(cx, false, Rc::default());
    on(cx, window, |window, cx| {
        let theme = cx.fluent();
        assert_eq!(theme.typography.caption_1.size, px(12.));
        assert_eq!(theme.typography.caption_1.line_height, px(16.));
        assert_eq!(theme.spacing.horizontal.s, px(8.));

        let layout = bounds_of(window, "layout");
        let label = window.within("layout").find(part::LABEL).bounds();
        assert_eq!(label.size.height, px(16.));
        assert_eq!(label.left() - layout.left(), px(8.));
        assert_eq!(layout.right() - label.right(), px(8.));
        assert_eq!(label.center().y, layout.center().y);

        let selection = bounds_of(window, "selection");
        let icon = window.within("selection").find(part::ICON).bounds();
        let text = window.within("selection").find(part::LABEL).bounds();
        assert_eq!(icon.size.width, px(12.));
        assert_eq!(icon.size.height, px(12.));
        assert_eq!(icon.left() - selection.left(), px(8.));
        assert_eq!(text.left() - icon.right(), px(4.));
    });
}

/// A pressable item is a subtle small Button without its minimum width:
/// 24px tall, borderRadiusMedium, its text spacingHorizontalS inside the
/// button's 1px border, 9px from its sides.
#[gpui_kit::test]
fn a_pressable_item_is_a_subtle_small_button_as_wide_as_its_text(cx: &mut TestAppContext) {
    let window = mount_bar(cx, false, Rc::default());
    on(cx, window, |window, cx| {
        let sync = bounds_of(window, "sync");
        assert_eq!(sync.size.height, px(24.));
        // "Synced" in caption1 is narrower than a small button's 64px.
        assert!(sync.size.width < px(64.), "{sync:?}");
        let label = window
            .within("sync")
            .find(fluent_components::button::part::LABEL)
            .bounds();
        assert_eq!(label.left() - sync.left(), px(9.));
        assert_eq!(sync.right() - label.right(), px(9.));
        assert_eq!(cx.fluent().radius.medium, px(4.));
        assert_eq!(window.find("sync").role(), Some(Role::Button));
    });
}

/// Under the pointer a pressable item takes colorSubtleBackgroundHover with
/// borderRadiusMedium corners, as a subtle button does.
#[gpui_kit::test]
fn a_hovered_item_takes_the_subtle_hover_fill(cx: &mut TestAppContext) {
    let window = mount_bar(cx, false, Rc::default());
    on(cx, window, |window, cx| {
        window.hover("sync", cx);
        let colors = &cx.fluent().colors;
        let radius = cx.fluent().radius.medium;
        let painted = painted_at(window, bounds_of(window, "sync"));
        assert!(
            painted
                .iter()
                .any(|quad| quad.has_background(colors.subtle_background_hover)
                    && quad.has_uniform_radius(radius)),
            "{painted:?}"
        );
    });
}

/// Separators are 1px × 12px of colorNeutralStroke2, one between each two
/// items of a group and none after the last, 4px from the items beside
/// them.
#[gpui_kit::test]
fn separators_are_1_by_12_stroke_2_between_items(cx: &mut TestAppContext) {
    let window = mount_bar(cx, true, Rc::default());
    on(cx, window, |window, cx| {
        let theme = cx.fluent();
        assert_eq!(theme.spacing.vertical.m, px(12.));
        let mut start = window.within("status");
        let start = start.within(part::START);
        let line = start.find((part::SEPARATOR, 0usize)).bounds();
        assert!(start.try_find((part::SEPARATOR, 1usize)).is_none());
        assert_eq!(line.size.width, px(1.));
        assert_eq!(line.size.height, px(12.));
        let items = bounds_of(window, "items");
        let selection = bounds_of(window, "selection");
        assert_eq!(line.left() - items.right(), px(4.));
        assert_eq!(selection.left() - line.right(), px(4.));
        let bar = bounds_of(window, "status");
        // Centred on the bar below its top line.
        assert!((line.center().y - items.center().y).abs() < px(0.5));
        assert!(line.top() > bar.top());
        let painted = painted_at(window, line);
        assert!(
            painted
                .iter()
                .any(|quad| quad.has_background(theme.colors.neutral_stroke_2)),
            "{painted:?}"
        );
        // The end group's three items have two lines between them.
        let mut end = window.within("status");
        let end = end.within(part::END);
        assert!(end.try_find((part::SEPARATOR, 1usize)).is_some());
        assert!(end.try_find((part::SEPARATOR, 2usize)).is_none());
    });
}

/// Without separators there are no lines.
#[gpui_kit::test]
fn there_are_no_lines_unless_asked_for(cx: &mut TestAppContext) {
    let window = mount_bar(cx, false, Rc::default());
    on(cx, window, |window, _| {
        assert!(
            window
                .within("status")
                .try_find((part::SEPARATOR, 0usize))
                .is_none()
        );
    });
}

/// A bar with something to press is a toolbar named "Status bar"; Tab
/// reaches its first pressable item, Left and Right move between them and
/// wrap, and Enter and Space press.
#[gpui_kit::test]
fn a_bar_with_buttons_is_a_toolbar_the_arrows_move_through(cx: &mut TestAppContext) {
    let pressed = Rc::new(Cell::new(0));
    let window = mount_bar(cx, false, pressed.clone());
    on(cx, window, |window, cx| {
        let bar = window.find("status");
        assert_eq!(bar.role(), Some(Role::Toolbar));
        assert_eq!(bar.label(), Some("Status bar"));
        let focused = |window: &Window, id: &'static str| window.find(id).focused() == Some(true);

        window.press("tab", cx);
        assert!(focused(window, "items"));
        window.press("enter", cx);
        assert_eq!(pressed.get(), 1);
        window.press("space", cx);
        assert_eq!(pressed.get(), 2);
        // Text items are passed over.
        window.press("right", cx);
        assert!(focused(window, "zoom"));
        window.press("right", cx);
        assert!(focused(window, "sync"));
        window.press("right", cx);
        assert!(focused(window, "items"));
        window.press("left", cx);
        assert!(focused(window, "sync"));
    });
}

/// A pressable item's name is its accessibility label, in place of its
/// text; a text item is read as its text.
#[gpui_kit::test]
fn items_are_named_by_their_label_or_their_text(cx: &mut TestAppContext) {
    let window = mount_bar(cx, false, Rc::default());
    on(cx, window, |window, _| {
        assert_eq!(window.find("items").label(), Some("Show item summary"));
        assert_eq!(window.find("sync").label(), Some("Synced"));
        let layout = window.within("layout").find(part::LABEL);
        assert_eq!(layout.role(), Some(Role::Label));
        assert_eq!(layout.value(), Some("Grid view"));
    });
}

/// A click on an item is the item's: a clickable row around the bar is
/// not activated by it.
#[gpui_kit::test]
fn a_click_on_an_item_calls_it_and_stops_there(cx: &mut TestAppContext) {
    let pressed = Rc::new(Cell::new(0));
    let row = Rc::new(Cell::new(0));
    let window = mount(cx, SMALL_WINDOW, {
        let (pressed, row) = (pressed.clone(), row.clone());
        move |_, _| {
            let row = row.clone();
            vec![
                div()
                    .id("row")
                    .on_click(move |_, _, _| row.set(row.get() + 1))
                    .child(workspace_bar(false, pressed.clone()).w(px(BAR_WIDTH)))
                    .into_any_element(),
            ]
        }
    });
    on(cx, window, |window, cx| {
        window.click("items", cx);
        assert_eq!(pressed.get(), 1);
        assert_eq!(row.get(), 0);
    });
}

/// An item with a menu opens it above the bar without covering the bar, is
/// announced expanded while it is open, and its items are reached.
#[gpui_kit::test]
fn an_item_with_a_menu_opens_it_above_the_bar(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_reduce_motion(true));
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            div()
                .w(px(BAR_WIDTH))
                .h(px(300.))
                .flex()
                .flex_col()
                .justify_end()
                .child(workspace_bar(true, Rc::default()).w_full())
                .into_any_element(),
        ]
    });
    on(cx, window, |window, cx| {
        assert_eq!(window.find("zoom").expanded(), Some(false));
        window.click("zoom", cx);
        assert_eq!(window.find("zoom").expanded(), Some(true));
        assert!(window.try_find_by_label("Zoom in").is_some());
        let bar = bounds_of(window, "status");
        let surface = bounds_of(window, fluent_components::menu::part::SURFACE);
        assert!(
            surface.bottom() <= bar.top(),
            "menu surface {surface:?} should open above status bar {bar:?}"
        );
        window.press("escape", cx);
        assert_eq!(window.find("zoom").expanded(), Some(false));
    });
}

/// A disabled item cannot be pressed or reached by Tab.
#[gpui_kit::test]
fn a_disabled_item_is_neither_pressed_nor_focused(cx: &mut TestAppContext) {
    let pressed = Rc::new(Cell::new(0));
    let window = mount(cx, SMALL_WINDOW, {
        let pressed = pressed.clone();
        move |_, _| {
            let pressed = pressed.clone();
            vec![
                StatusBar::new("status")
                    .start(
                        StatusItem::new("items", "24 items")
                            .disabled(true)
                            .on_click(move |_, _, _| pressed.set(pressed.get() + 1)),
                    )
                    .end(StatusItem::new("sync", "Synced").on_click(|_, _, _| {}))
                    .w(px(BAR_WIDTH))
                    .into_any_element(),
            ]
        }
    });
    on(cx, window, |window, cx| {
        window.click("items", cx);
        assert_eq!(pressed.get(), 0);
        assert_eq!(window.find("items").disabled(), Some(true));
        window.press("tab", cx);
        assert_eq!(window.find("sync").focused(), Some(true));
    });
}

/// A bar of text alone is a group named "Status bar", with no tab stop.
#[gpui_kit::test]
fn a_bar_of_text_is_a_named_group(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            StatusBar::new("status")
                .start(StatusItem::new("ready", "Ready"))
                .end(StatusItem::new("sync", "Synced"))
                .accessibility_label("Workspace status")
                .w(px(BAR_WIDTH))
                .into_any_element(),
        ]
    });
    on(cx, window, |window, _| {
        let bar = window.find("status");
        assert_eq!(bar.role(), Some(Role::Group));
        assert_eq!(bar.label(), Some("Workspace status"));
        assert_eq!(bar.bounds().size.height, px(32.));
    });
}

#[test]
fn readers_report_what_the_builders_set() {
    let item = StatusItem::new("zoom", "100%");
    assert_eq!(item.text().as_ref(), "100%");
    assert!(!item.is_pressable());
    assert!(!item.has_menu());
    assert!(!item.is_disabled());
    let item = item.menu(MenuList::new()).disabled(true);
    assert!(item.is_pressable());
    assert!(item.has_menu());
    assert!(item.is_disabled());
    assert!(
        StatusItem::new("a", "b")
            .on_click(|_, _, _| {})
            .is_pressable()
    );

    let bar = StatusBar::new("status").start(StatusItem::new("ready", "Ready"));
    assert!(!bar.has_separators());
    assert!(!bar.has_pressable_items());
    let bar = bar
        .separators(true)
        .end(StatusItem::new("sync", "Synced").on_click(|_, _, _| {}));
    assert!(bar.has_separators());
    assert!(bar.has_pressable_items());
}

/// At a narrow width (~200px), groups and items shrink on a single line and no
/// child overflows the status bar bounds.
#[gpui_kit::test]
fn narrow_status_bar_shrinks_without_overflow(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            StatusBar::new("narrow")
                .start(StatusItem::new("items", "124 items in workspace").on_click(|_, _, _| {}))
                .start(StatusItem::new("selection", "18 items currently selected"))
                .end(
                    StatusItem::new("zoom", "100%").menu(
                        MenuList::new()
                            .entry(MenuItem::new("zoom-in", "Zoom in"))
                            .entry(MenuItem::new("zoom-out", "Zoom out")),
                    ),
                )
                .end(StatusItem::new("sync", "Synchronized"))
                .separators(true)
                .w(px(200.))
                .into_any_element(),
        ]
    });
    on(cx, window, |window, _| {
        let bar = bounds_of(window, "narrow");
        assert_eq!(bar.size.width, px(200.));
        assert_eq!(bar.size.height, px(32.));
        for id in [part::START, part::END] {
            let group = window.within("narrow").find(id).bounds();
            assert!(
                group.left() >= bar.left() && group.right() <= bar.right(),
                "group {id} {group:?} overflowed bar {bar:?}"
            );
            assert!(
                group.size.height <= bar.size.height,
                "group {id} {group:?} wrapped vertically beyond bar {bar:?}"
            );
        }
        for id in ["items", "selection", "zoom", "sync"] {
            let item = bounds_of(window, id);
            assert!(
                item.left() >= bar.left() && item.right() <= bar.right(),
                "item {id} {item:?} overflowed bar {bar:?}"
            );
            assert!(
                item.size.height <= px(24.),
                "item {id} {item:?} should remain single-line"
            );
        }
    });
}

/// A text status item with `accessibility_label` announces it as its value:
/// AccessKit names a `Role::Label` by its value on Windows and Linux.
#[gpui_kit::test]
fn text_item_accessibility_label_is_its_value(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            StatusBar::new("status")
                .start(
                    StatusItem::new("branch", "main")
                        .accessibility_label("Current Git branch: main"),
                )
                .w(px(BAR_WIDTH))
                .into_any_element(),
        ]
    });
    on(cx, window, |window, _| {
        let branch = window.find("branch");
        assert_eq!(branch.role(), Some(Role::Label));
        assert_eq!(branch.value(), Some("Current Git branch: main"));
        assert_eq!(branch.label(), None);
    });
}

/// `StatusItem::with_min_width` holds an item to at least the given width so
/// shorter and longer text inside that minimum leave its neighbour's bounds
/// unchanged, while keeping the item's text alignment and letting longer text
/// grow past the minimum.
#[gpui_kit::test]
fn min_width_keeps_next_item_bounds_unchanged_and_preserves_alignment(cx: &mut TestAppContext) {
    let text: Rc<RefCell<SharedString>> = Rc::new(RefCell::new("5%".into()));
    let text_render = text.clone();
    let window = mount(cx, SMALL_WINDOW, move |_, _| {
        let current = text_render.borrow().clone();
        vec![
            StatusBar::new("text-bar")
                .start(StatusItem::new("readout", current.clone()).with_min_width(px(96.)))
                .start(StatusItem::new("after-text", "Synced"))
                .separators(true)
                .w(px(BAR_WIDTH))
                .into_any_element(),
            StatusBar::new("button-bar")
                .start(
                    StatusItem::new("zoom", current.clone())
                        .with_min_width(px(96.))
                        .on_click(|_, _, _| {}),
                )
                .start(StatusItem::new("after-click", "Grid view"))
                .end(
                    StatusItem::new("scale", current)
                        .with_min_width(px(96.))
                        .menu(MenuList::new().entry(MenuItem::new("fit", "Fit"))),
                )
                .end(StatusItem::new("after-menu", "Ready"))
                .w(px(BAR_WIDTH))
                .into_any_element(),
        ]
    });

    // First render: shorter text ("5%").
    let (after_text_1, after_click_1, after_menu_1) = on(cx, window, |window, _| {
        let readout = bounds_of(window, "readout");
        assert_eq!(readout.size.width, px(96.));
        let readout_label = window.within("readout").find(part::LABEL).bounds();
        assert_eq!(readout_label.left() - readout.left(), px(8.));

        let zoom = bounds_of(window, "zoom");
        assert_eq!(zoom.size.width, px(96.));
        let zoom_label = window
            .within("zoom")
            .find(fluent_components::button::part::LABEL)
            .bounds();
        assert!(
            (zoom_label.center().x - zoom.center().x).abs() <= px(1.),
            "pressable item label should stay centred within min_width"
        );

        let scale = bounds_of(window, "scale");
        assert_eq!(scale.size.width, px(96.));

        (
            bounds_of(window, "after-text"),
            bounds_of(window, "after-click"),
            bounds_of(window, "after-menu"),
        )
    });

    // Second render: longer text ("125%"), still inside 96px minimum.
    *text.borrow_mut() = "125%".into();
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        let readout = bounds_of(window, "readout");
        assert_eq!(readout.size.width, px(96.));
        let readout_label = window.within("readout").find(part::LABEL).bounds();
        assert_eq!(readout_label.left() - readout.left(), px(8.));
        assert_eq!(bounds_of(window, "after-text"), after_text_1);

        let zoom = bounds_of(window, "zoom");
        assert_eq!(zoom.size.width, px(96.));
        let zoom_label = window
            .within("zoom")
            .find(fluent_components::button::part::LABEL)
            .bounds();
        assert!((zoom_label.center().x - zoom.center().x).abs() <= px(1.));
        assert_eq!(bounds_of(window, "after-click"), after_click_1);

        let scale = bounds_of(window, "scale");
        assert_eq!(scale.size.width, px(96.));
        assert_eq!(bounds_of(window, "after-menu"), after_menu_1);
    });

    // Third render: text wider than 96px expands past the minimum.
    *text.borrow_mut() = "100% full preview readout".into();
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        assert!(bounds_of(window, "readout").size.width > px(96.));
        assert!(bounds_of(window, "zoom").size.width > px(96.));
        assert!(bounds_of(window, "scale").size.width > px(96.));
    });
}

#[gpui_kit::test]
fn rtl_mirrors_status_bar_groups_items_text_icon_and_arrows(cx: &mut TestAppContext) {
    let measure = |cx: &mut TestAppContext, dir: gpui_kit::base::LayoutDirection| {
        cx.update(|cx| gpui_kit::base::LayoutDirection::set_global(dir, cx));
        let interactive = mount_bar(cx, true, Rc::default());
        let inter_bounds = on(cx, interactive, |window, _| {
            (
                bounds_of(window, part::START),
                bounds_of(window, part::END),
                bounds_of(window, "items"),
                bounds_of(window, "selection"),
                window.within("selection").find(part::ICON).bounds(),
                window.within("selection").find(part::LABEL).bounds(),
            )
        });
        let text_only = mount(cx, SMALL_WINDOW, |_, _| {
            vec![
                StatusBar::new("status-text")
                    .start(StatusItem::new("left-item", "Start"))
                    .end(StatusItem::new("right-item", "End"))
                    .w(px(400.))
                    .into_any_element(),
            ]
        });
        let text_bounds = on(cx, text_only, |window, _| {
            (
                bounds_of(window, "left-item"),
                bounds_of(window, "right-item"),
            )
        });
        (inter_bounds, text_bounds)
    };

    let ((ltr_start, ltr_end, ltr_items, ltr_sel, ltr_icon, ltr_label), (ltr_t_start, ltr_t_end)) =
        measure(cx, gpui_kit::base::LayoutDirection::Ltr);
    let ((rtl_start, rtl_end, rtl_items, rtl_sel, rtl_icon, rtl_label), (rtl_t_start, rtl_t_end)) =
        measure(cx, gpui_kit::base::LayoutDirection::Rtl);

    assert!(ltr_start.right() <= ltr_end.left());
    assert!(ltr_items.right() <= ltr_sel.left());
    assert!(ltr_icon.right() <= ltr_label.left());
    assert!(ltr_t_start.right() <= ltr_t_end.left());

    assert!(
        rtl_end.right() <= rtl_start.left(),
        "StatusBar START group should sit on the right in RTL"
    );
    assert!(
        rtl_sel.right() <= rtl_items.left(),
        "items inside StatusBar group should mirror in RTL"
    );
    assert!(
        rtl_label.right() <= rtl_icon.left(),
        "text StatusItem icon should sit to the right of its label in RTL"
    );
    assert!(
        rtl_t_end.right() <= rtl_t_start.left(),
        "text-only StatusBar should mirror START to the right in RTL"
    );

    // Arrow keys in RTL move visually Left through pressable items.
    let window = mount_bar(cx, false, Rc::default());
    on(cx, window, |window, cx| {
        let focused = |window: &Window, id: &'static str| window.find(id).focused() == Some(true);
        window.press("tab", cx);
        assert!(focused(window, "items"));
        window.press("left", cx);
        assert!(focused(window, "zoom"));
        window.press("left", cx);
        assert!(focused(window, "sync"));
        window.press("right", cx);
        assert!(focused(window, "zoom"));
    });
}

#[gpui_kit::test]
fn small_status_bar_metrics_min_width_menu_and_keyboard(cx: &mut TestAppContext) {
    assert_eq!(StatusBar::size(&StatusBar::new("s")), None);
    assert_eq!(
        StatusBar::size(&StatusBar::new("s").small()),
        Some(FluentSize::Small)
    );

    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            div()
                .size_full()
                .flex()
                .flex_col()
                .justify_end()
                .child(
                    StatusBar::new("status")
                        .small()
                        .start(
                            StatusItem::new("items", "24 items")
                                .with_min_width(px(88.))
                                .on_click(|_, _, _| {}),
                        )
                        .start(
                            StatusItem::new("selection", "3 selected")
                                .icon(IconName::CheckmarkCircle),
                        )
                        .end(
                            StatusItem::new("zoom", "100%").menu(
                                MenuList::new()
                                    .entry(MenuItem::new("zoom-in", "Zoom in"))
                                    .entry(MenuItem::new("zoom-out", "Zoom out")),
                            ),
                        )
                        .end(StatusItem::new("sync", "Synced").on_click(|_, _, _| {}))
                        .separators(true)
                        .w(px(BAR_WIDTH)),
                )
                .into_any_element(),
        ]
    });

    on(cx, window, |window, cx| {
        let bar = bounds_of(window, "status");
        let items = bounds_of(window, "items");
        let selection = bounds_of(window, "selection");
        let sel_label = window.within("selection").find(part::LABEL).bounds();
        let sel_icon = window.within("selection").find(part::ICON).bounds();
        let sync = bounds_of(window, "sync");
        let sync_label = window
            .within("sync")
            .find(fluent_components::button::part::LABEL)
            .bounds();

        // 28px outer height (24px control + 2px top + 2px bottom), 24px pressable items
        // sitting 2px clear of the 1px top hairline and unclipped by overflow_hidden.
        assert_eq!(bar.size.height, px(28.));
        assert_eq!(items.size.height, px(24.));
        assert_eq!(items.top() - bar.top(), px(2.));
        assert_eq!(bar.bottom() - items.bottom(), px(2.));
        assert_eq!(items.size.width, px(88.));

        // Small padding: 6px on text items, 6px + 1px border = 7px on pressable items.
        assert_eq!(sel_icon.left() - selection.left(), px(6.));
        assert_eq!(sel_icon.size, gpui_kit::size(px(12.), px(12.)));
        assert_eq!(sel_label.size.height, px(16.));
        assert_eq!(sync_label.left() - sync.left(), px(7.));

        // Item gap is 2px (spacingHorizontalXXS) around the 1x12 separator.
        let sep = window
            .within(part::START)
            .find((part::SEPARATOR, 0usize))
            .bounds();
        assert_eq!(sep.size, gpui_kit::size(px(1.), px(12.)));
        assert_eq!(sep.left() - items.right(), px(2.));
        assert_eq!(selection.left() - sep.right(), px(2.));

        // Keyboard focus moves across items cleanly inside the 28px bar.
        window.press("tab", cx);
        assert_eq!(window.find("items").focused(), Some(true));
        window.press("right", cx);
        assert_eq!(window.find("zoom").focused(), Some(true));

        // Opening the zoom menu inherits Small (24px rows).
        window.press("down", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert_eq!(bounds_of(window, "zoom-in").size.height, px(24.));
    });
}

#[gpui_kit::test]
fn small_status_bar_rtl_high_contrast_large_and_control_size(cx: &mut TestAppContext) {
    use fluent_theme::{FluentAppearance, FluentTheme};
    use gpui_kit::base::LayoutDirection;

    // 1. Large maps to Medium (32px strip, 32px menu rows).
    let large_win = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            div()
                .size_full()
                .flex()
                .flex_col()
                .justify_end()
                .child(workspace_bar(true, Rc::default()).large().w(px(BAR_WIDTH)))
                .into_any_element(),
        ]
    });
    on(cx, large_win, |window, cx| {
        assert_eq!(bounds_of(window, "status").size.height, px(32.));
        window.click("zoom", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert_eq!(bounds_of(window, "zoom-in").size.height, px(32.));
    });

    // 2. RTL + High Contrast at Small: groups mirror and HC top hairline paints.
    cx.update(|cx| {
        LayoutDirection::Rtl.set_global(cx);
        FluentTheme::change(FluentAppearance::HighContrast, cx);
    });
    let rtl_win = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            workspace_bar(true, Rc::default())
                .small()
                .w(px(BAR_WIDTH))
                .into_any_element(),
        ]
    });
    on(cx, rtl_win, |window, cx| {
        let bar = bounds_of(window, "status");
        assert_eq!(bar.size.height, px(28.));
        assert!(bounds_of(window, part::END).right() <= bounds_of(window, part::START).left());
        let border = cx.fluent().colors.neutral_stroke_2;
        assert!(
            painted_boxes(window)
                .iter()
                .any(|quad| quad.bounds.size.height == px(1.) && quad.has_background(border)),
            "high contrast small StatusBar must paint its 1px top hairline"
        );
    });
    cx.update(|cx| {
        LayoutDirection::Ltr.set_global(cx);
        FluentTheme::change(FluentAppearance::Light, cx);
    });

    // 3. Global control_size: unset follows Small and maps Large to Medium; explicit Medium wins.
    let unset_win = mount_bar(cx, true, Rc::default());
    let explicit_win = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            workspace_bar(true, Rc::default())
                .medium()
                .w(px(BAR_WIDTH))
                .into_any_element(),
        ]
    });
    on(cx, unset_win, |window, _| {
        assert_eq!(bounds_of(window, "status").size.height, px(32.));
    });
    cx.update(|cx| change_control_size(FluentSize::Small, cx));
    on(cx, unset_win, |window, cx| {
        window.render_frame(cx);
        assert_eq!(bounds_of(window, "status").size.height, px(28.));
    });
    on(cx, explicit_win, |window, cx| {
        window.render_frame(cx);
        assert_eq!(bounds_of(window, "status").size.height, px(32.));
    });
    cx.update(|cx| change_control_size(FluentSize::Large, cx));
    on(cx, unset_win, |window, cx| {
        window.render_frame(cx);
        assert_eq!(bounds_of(window, "status").size.height, px(32.));
    });
    cx.update(|cx| change_control_size(FluentSize::Medium, cx));
}

#[gpui_kit::test]
fn status_bar_explicit_menu_list_size_wins_over_bar(cx: &mut TestAppContext) {
    // Medium MenuList inside Small StatusBar stays 32px.
    let med_in_small = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            div()
                .size_full()
                .flex()
                .flex_col()
                .justify_end()
                .child(
                    StatusBar::new("status-med-in-small")
                        .small()
                        .end(
                            StatusItem::new("zoom-med", "100%").menu(
                                MenuList::new()
                                    .medium()
                                    .entry(MenuItem::new("zoom-med-in", "Zoom in")),
                            ),
                        )
                        .w(px(BAR_WIDTH)),
                )
                .into_any_element(),
        ]
    });
    on(cx, med_in_small, |window, cx| {
        window.click("zoom-med", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert_eq!(bounds_of(window, "zoom-med-in").size.height, px(32.));
    });

    // Small MenuList inside Medium StatusBar stays 24px.
    let small_in_med = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            div()
                .size_full()
                .flex()
                .flex_col()
                .justify_end()
                .child(
                    StatusBar::new("status-small-in-med")
                        .medium()
                        .end(
                            StatusItem::new("zoom-small", "100%").menu(
                                MenuList::new()
                                    .small()
                                    .entry(MenuItem::new("zoom-small-in", "Zoom in")),
                            ),
                        )
                        .w(px(BAR_WIDTH)),
                )
                .into_any_element(),
        ]
    });
    on(cx, small_in_med, |window, cx| {
        window.click("zoom-small", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert_eq!(bounds_of(window, "zoom-small-in").size.height, px(24.));
    });
}
