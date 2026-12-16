//! UI integration tests for [`fluent_components::Overflow`].

mod common;

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use common::{SMALL_WINDOW, bounds_of, mount, on};
use fluent_assets::IconName;
use fluent_components::{
    Button, Menu, MenuItem, Overflow, OverflowDirection, OverflowDivider, OverflowItem,
    ToolbarDivider,
};
use gpui_kit::test::{TestQueryExt as _, TestWindowExt as _};
use gpui_kit::{
    AnyWindowHandle, Axis, ElementId, IntoElement as _, Pixels, Role, Styled as _, TestAppContext,
    Window, px,
};

/// The five actions of the reference page's bar.
const ACTIONS: [&str; 5] = ["New", "Open", "Save", "Print", "Share"];

/// What the bar under test is given, and what it reports back.
#[derive(Clone)]
struct Model {
    axis: Axis,
    direction: OverflowDirection,
    /// The bar's length along its axis, which a test may change.
    length: Rc<Cell<f32>>,
    /// The actions run, by label, from the bar or its menu.
    ran: Rc<RefCell<Vec<&'static str>>>,
}

impl Model {
    fn new(axis: Axis, direction: OverflowDirection, length: f32) -> Self {
        Self {
            axis,
            direction,
            length: Rc::new(Cell::new(length)),
            ran: Rc::default(),
        }
    }
}

/// The reference page's bar: New (pinned) and Open, a divider, Save (of
/// higher priority), Print and Share, 4px apart with 4px kept free, and a
/// menu of whatever is hidden.
fn mount_bar(cx: &mut TestAppContext, model: Model) -> AnyWindowHandle {
    mount(cx, SMALL_WINDOW, move |_, _| {
        let Model {
            axis,
            direction,
            length,
            ran,
        } = model.clone();
        let mut bar = Overflow::new("bar")
            .axis(axis)
            .direction(direction)
            .padding(px(4.))
            .minimum_visible(1)
            .item_gap(px(4.))
            .role(Role::Group)
            .accessibility_label("File actions");
        bar = match axis {
            Axis::Horizontal => bar.w(px(length.get())).h(px(36.)),
            Axis::Vertical => bar.w(px(130.)).h(px(length.get())),
        };
        for (index, label) in ACTIONS.into_iter().enumerate() {
            if index == 2 {
                let divider = ToolbarDivider::new("divider").axis(axis);
                let divider = match axis {
                    Axis::Horizontal => divider,
                    Axis::Vertical => divider.w_auto(),
                };
                bar = bar.divider(OverflowDivider::new("output", divider));
            }
            let ran = ran.clone();
            let item = OverflowItem::new(
                label,
                Button::new(label)
                    .label(label)
                    .on_click(move |_, _, _| ran.borrow_mut().push(label)),
            )
            .group(if index < 2 { "source" } else { "output" });
            bar = bar.item(match index {
                0 => item.pinned(true),
                2 => item.priority(2),
                _ => item.priority(1),
            });
        }
        let ran = ran.clone();
        vec![
            bar.menu(move |hidden| {
                let items = hidden.iter().filter_map(|id| {
                    let label = ACTIONS
                        .into_iter()
                        .find(|label| ElementId::from(*label) == *id)?;
                    let ran = ran.clone();
                    Some(
                        MenuItem::new(format!("menu-{label}"), label)
                            .on_click(move |_, _, _| ran.borrow_mut().push(label)),
                    )
                });
                Menu::new("menu")
                    .trigger(
                        Button::new("trigger")
                            .icon(IconName::MoreHorizontal)
                            .accessibility_label(format!("{} more actions", hidden.len())),
                    )
                    .entries(items)
                    .into_any_element()
            })
            .into_any_element(),
        ]
    })
}

/// The labels of the actions the bar shows, in its order.
fn shown(window: &Window) -> Vec<&'static str> {
    ACTIONS
        .into_iter()
        .filter(|label| window.try_find(*label).is_some())
        .collect()
}

/// Where an element is along the bar, from the bar's start.
fn offset(window: &Window, id: &'static str, axis: Axis) -> Pixels {
    let bar = bounds_of(window, "bar").origin;
    let element = bounds_of(window, id).origin;
    match axis {
        Axis::Horizontal => element.x - bar.x,
        Axis::Vertical => element.y - bar.y,
    }
}

fn focused_label(window: &Window) -> Option<String> {
    window
        .elements()
        .into_iter()
        .find(|element| element.focused() == Some(true) && element.role() == Some(Role::Button))
        .and_then(|element| element.label().map(str::to_string))
}

#[gpui_kit::test]
fn a_long_enough_bar_shows_everything_and_no_menu(cx: &mut TestAppContext) {
    let window = mount_bar(
        cx,
        Model::new(Axis::Horizontal, OverflowDirection::End, 570.),
    );

    on(cx, window, |window, _| {
        assert_eq!(
            window.find_by_label("File actions").role(),
            Some(Role::Group)
        );
        assert_eq!(shown(window), ACTIONS);
        assert!(window.try_find("trigger").is_none());
        // `reference/manifests/overflow.json`, the full row.
        let expected = [
            ("New", 0.),
            ("Open", 100.),
            ("divider", 200.),
            ("Save", 228.),
            ("Print", 328.),
            ("Share", 428.),
        ];
        for (id, x) in expected {
            assert_eq!(offset(window, id, Axis::Horizontal), px(x), "{id}");
        }
    });
}

#[gpui_kit::test]
fn a_short_row_hides_its_last_actions_behind_the_menu(cx: &mut TestAppContext) {
    let window = mount_bar(
        cx,
        Model::new(Axis::Horizontal, OverflowDirection::End, 375.),
    );

    on(cx, window, |window, _| {
        assert_eq!(shown(window), ["New", "Open", "Save"]);
        assert_eq!(
            window.find_by_label("2 more actions").role(),
            Some(Role::Button)
        );
        for (id, x) in [
            ("New", 0.),
            ("Open", 100.),
            ("divider", 200.),
            ("Save", 228.),
            ("trigger", 328.),
        ] {
            assert_eq!(offset(window, id, Axis::Horizontal), px(x), "{id}");
        }
    });
}

#[gpui_kit::test]
fn overflowing_from_the_start_hides_the_first_actions_but_the_pinned(cx: &mut TestAppContext) {
    let window = mount_bar(
        cx,
        Model::new(Axis::Horizontal, OverflowDirection::Start, 375.),
    );

    on(cx, window, |window, _| {
        // New is pinned and Save outranks the rest, so Open and Print go.
        assert_eq!(shown(window), ["New", "Save", "Share"]);
        for (id, x) in [
            ("New", 0.),
            ("divider", 100.),
            ("Save", 128.),
            ("Share", 228.),
            ("trigger", 328.),
        ] {
            assert_eq!(offset(window, id, Axis::Horizontal), px(x), "{id}");
        }
    });
}

#[gpui_kit::test]
fn a_short_column_keeps_the_pinned_and_the_higher_priority(cx: &mut TestAppContext) {
    for direction in [OverflowDirection::Start, OverflowDirection::End] {
        let window = mount_bar(cx, Model::new(Axis::Vertical, direction, 120.));
        on(cx, window, |window, _| {
            assert_eq!(shown(window), ["New", "Save"], "{direction:?}");
            assert!(window.try_find_by_label("3 more actions").is_some());
            for (id, y) in [
                ("New", 0.),
                ("divider", 36.),
                ("Save", 41.),
                ("trigger", 77.),
            ] {
                assert_eq!(offset(window, id, Axis::Vertical), px(y), "{id}");
            }
            // The column is as wide as its widest item, and the divider is
            // stretched across it.
            let divider = bounds_of(window, "divider").size;
            assert_eq!((divider.width, divider.height), (px(96.), px(1.)));
        });
    }
}

#[gpui_kit::test]
fn the_bar_measures_again_when_its_length_changes(cx: &mut TestAppContext) {
    let model = Model::new(Axis::Horizontal, OverflowDirection::End, 570.);
    let window = mount_bar(cx, model.clone());

    on(cx, window, |window, cx| {
        assert_eq!(shown(window).len(), 5);
        model.length.set(375.);
        window.render_frame(cx);
        assert_eq!(shown(window), ["New", "Open", "Save"]);
        assert!(window.try_find_by_label("2 more actions").is_some());
        // Too short for anything but the pinned action and the menu.
        model.length.set(140.);
        window.render_frame(cx);
        assert_eq!(shown(window), ["New"]);
        assert!(window.try_find_by_label("4 more actions").is_some());
        model.length.set(570.);
        window.render_frame(cx);
        assert_eq!(shown(window).len(), 5);
        assert!(window.try_find("trigger").is_none());
    });
}

#[gpui_kit::test]
fn the_menu_lists_and_runs_the_hidden_actions(cx: &mut TestAppContext) {
    let model = Model::new(Axis::Horizontal, OverflowDirection::End, 375.);
    let window = mount_bar(cx, model.clone());

    on(cx, window, |window, cx| {
        assert!(window.try_find_by_label("Print").is_none());
        window.click("trigger", cx);
        window.render_frame(cx);
        let items: Vec<String> = window
            .find_all_by_role(Role::MenuItem)
            .iter()
            .filter_map(|item| item.label().map(str::to_string))
            .collect();
        assert_eq!(items, ["Print", "Share"]);
        window.click("menu-Share", cx);
        assert_eq!(*model.ran.borrow(), ["Share"]);
    });
}

#[gpui_kit::test]
fn tab_skips_the_hidden_actions(cx: &mut TestAppContext) {
    let window = mount_bar(
        cx,
        Model::new(Axis::Horizontal, OverflowDirection::Start, 375.),
    );

    on(cx, window, |window, cx| {
        let mut order = Vec::new();
        for _ in 0..4 {
            window.press("tab", cx);
            order.push(focused_label(window).unwrap_or_default());
        }
        assert_eq!(order, ["New", "Save", "Share", "2 more actions"]);
    });
}

#[gpui_kit::test]
fn rtl_lays_out_overflow_items_from_right_and_menu_on_left(cx: &mut TestAppContext) {
    let model = Model::new(Axis::Horizontal, OverflowDirection::End, 375.);
    let window = mount_bar(cx, model);
    cx.update(|cx| {
        gpui_kit::base::LayoutDirection::set_global(gpui_kit::base::LayoutDirection::Rtl, cx)
    });
    on(cx, window, |window, cx| window.render_frame(cx));

    on(cx, window, |window, _| {
        assert_eq!(shown(window), ["New", "Open", "Save"]);
        let bar = window.find("bar").bounds();
        let new_b = window.find("New").bounds();
        let open_b = window.find("Open").bounds();
        let save_b = window.find("Save").bounds();
        let trigger_b = window.find("trigger").bounds();

        // First item sits flush at the right edge; subsequent items flow left; overflow trigger is leftmost.
        assert_eq!(new_b.right(), bar.right());
        assert!(
            new_b.left() >= open_b.right()
                && open_b.left() >= save_b.right()
                && save_b.left() >= trigger_b.right(),
            "RTL overflow positions: new={new_b:?}, open={open_b:?}, save={save_b:?}, trigger={trigger_b:?}"
        );
    });
}

#[gpui_kit::test]
fn horizontal_overflow_centers_shorter_items_and_honors_align_items(cx: &mut TestAppContext) {
    use fluent_components::Sizable as _;
    use gpui_kit::base::LayoutDirection;

    // Default horizontal alignment centers a 20px ToolbarDivider and shorter
    // items/trigger vertically against 24px small toolbar buttons, in LTR and RTL.
    for direction in [LayoutDirection::Ltr, LayoutDirection::Rtl] {
        let cx = &mut cx.new_app();
        cx.update(|cx| LayoutDirection::set_global(direction, cx));
        let window = mount(cx, SMALL_WINDOW, move |_, _| {
            vec![
                Overflow::new("bar")
                    .padding(px(4.))
                    .minimum_visible(1)
                    .item_gap(px(4.))
                    .w(px(140.))
                    .h(px(28.))
                    .item(
                        OverflowItem::new(
                            "print",
                            Button::new("print").small().icon(IconName::Document),
                        )
                        .pinned(true)
                        .group("a"),
                    )
                    .divider(OverflowDivider::new("b", ToolbarDivider::new("divider")))
                    .item(
                        OverflowItem::new("cut", Button::new("cut").small().icon(IconName::Cut))
                            .priority(2)
                            .group("b"),
                    )
                    .item(
                        OverflowItem::new("copy", Button::new("copy").small().icon(IconName::Copy))
                            .group("b"),
                    )
                    .item(
                        OverflowItem::new(
                            "extra-1",
                            Button::new("extra-1").small().label("Extra 1"),
                        )
                        .group("b"),
                    )
                    .item(
                        OverflowItem::new(
                            "extra-2",
                            Button::new("extra-2").small().label("Extra 2"),
                        )
                        .group("b"),
                    )
                    .menu(|_| {
                        Button::new("trigger")
                            .small()
                            .icon(IconName::MoreHorizontal)
                            .into_any_element()
                    })
                    .into_any_element(),
            ]
        });

        on(cx, window, |window, _| {
            let bar = bounds_of(window, "bar");
            let print_b = bounds_of(window, "print");
            let divider_b = bounds_of(window, "divider");
            let trigger_b = bounds_of(window, "trigger");

            assert_eq!(print_b.size.height, px(24.), "{direction:?}");
            assert_eq!(divider_b.size.height, px(20.), "{direction:?}");
            assert_eq!(
                print_b.center().y,
                bar.center().y,
                "{direction:?}: button centered"
            );
            assert_eq!(
                divider_b.center().y,
                bar.center().y,
                "{direction:?}: divider centered"
            );
            assert_eq!(
                trigger_b.center().y,
                bar.center().y,
                "{direction:?}: trigger centered"
            );
        });
        cx.update(|cx| LayoutDirection::set_global(LayoutDirection::Ltr, cx));
    }

    // Explicit `items_start()` and `items_end()` override the default centering.
    for (start, expected_button_top, expected_divider_top) in
        [(true, px(0.), px(0.)), (false, px(4.), px(16.))]
    {
        let cx = &mut cx.new_app();
        let window = mount(cx, SMALL_WINDOW, move |_, _| {
            let bar = Overflow::new("bar")
                .padding(px(4.))
                .item_gap(px(4.))
                .w(px(300.))
                .h(px(36.))
                .item(OverflowItem::new("a", Button::new("a").label("New")).group("g1"))
                .divider(OverflowDivider::new("g2", ToolbarDivider::new("divider")))
                .item(OverflowItem::new("b", Button::new("b").label("Save")).group("g2"));
            let bar = if start {
                bar.items_start()
            } else {
                bar.items_end()
            };
            vec![bar.into_any_element()]
        });
        on(cx, window, |window, _| {
            let bar = bounds_of(window, "bar");
            let btn = bounds_of(window, "a");
            let div_b = bounds_of(window, "divider");
            assert_eq!(btn.top() - bar.top(), expected_button_top, "start={start}");
            assert_eq!(
                div_b.top() - bar.top(),
                expected_divider_top,
                "start={start}"
            );
        });
    }
}
