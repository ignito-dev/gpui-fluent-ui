//! UI integration tests for [`fluent_components::TabList`].

mod common;

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::Duration,
};

use common::{SMALL_WINDOW, announced, announced_node, bounds_of, mount, on, painted_boxes_within};
use fluent_assets::IconName;
use fluent_components::{FluentSize, Sizable as _, Tab, TabList, TabListAppearance, tablist};
use fluent_theme::ActiveFluentTheme as _;
use gpui_kit::base::{LayoutDirection, ReduceMotionPreference, set_reduce_motion_preference};
use gpui_kit::test::{TestQueryExt as _, TestWindowExt as _};
use gpui_kit::{
    AnyWindowHandle, Axis, Bounds, InteractiveElement as _, IntoElement as _, ParentElement as _,
    Pixels, Role, SharedString, StatefulInteractiveElement as _, Styled as _, TestAppContext,
    Window, div, px,
};

/// What the owner of a tab list does with a chosen tab.
#[derive(Clone, Copy)]
enum Owner {
    /// Selects it, so the next frame renders it selected.
    Applies,
    /// Records the choice and leaves the selection alone.
    Ignores,
}

struct Mounted {
    window: AnyWindowHandle,
    /// Every value `on_select` reported, in order.
    chosen: Rc<RefCell<Vec<SharedString>>>,
    /// The value the owner passes as selected.
    selected: Rc<RefCell<SharedString>>,
}

/// Mounts a list, `"views"`, of three tabs, `"first"`, `"second"` and
/// `"third"`, with `"second"` selected.
fn mount_list(
    cx: &mut TestAppContext,
    owner: Owner,
    configure: impl Fn(TabList) -> TabList + 'static,
    configure_tab: impl Fn(Tab) -> Tab + 'static,
) -> Mounted {
    let chosen = Rc::new(RefCell::new(Vec::new()));
    let selected = Rc::new(RefCell::new(SharedString::from("second")));
    let window = mount(cx, SMALL_WINDOW, {
        let (chosen, selected) = (chosen.clone(), selected.clone());
        move |_, _| {
            let (chosen, owned) = (chosen.clone(), selected.clone());
            vec![
                configure(
                    TabList::new("views")
                        .selected_value(selected.borrow().clone())
                        .tab(configure_tab(Tab::new("first").label("First")))
                        .tab(Tab::new("second").label("Second"))
                        .tab(Tab::new("third").label("Third")),
                )
                .on_select(move |value, window, _| {
                    chosen.borrow_mut().push(value.clone());
                    if matches!(owner, Owner::Applies) {
                        *owned.borrow_mut() = value.clone();
                        window.refresh();
                    }
                })
                .into_any_element(),
            ]
        }
    });
    Mounted {
        window,
        chosen,
        selected,
    }
}

fn plain(cx: &mut TestAppContext, owner: Owner) -> Mounted {
    mount_list(cx, owner, |list| list, |tab| tab)
}

fn focused(window: &Window, id: &'static str) -> bool {
    window.find(id).focused() == Some(true)
}

fn chosen(mounted: &Mounted) -> Vec<&'static str> {
    mounted
        .chosen
        .borrow()
        .iter()
        .map(|value| match value.as_ref() {
            "first" => "first",
            "second" => "second",
            "third" => "third",
            _ => "other",
        })
        .collect()
}

// Roles and states.

// The list's own `Role::TabList` and orientation are Base `Tabs`'s, whose
// root is not observed by `gpui_kit::test`, so only its tabs are read here.
#[gpui_kit::test]
fn every_tab_is_exposed_as_a_tab(cx: &mut TestAppContext) {
    let mounted = plain(cx, Owner::Applies);

    on(cx, mounted.window, |window, _| {
        for id in ["first", "second", "third"] {
            assert_eq!(window.find(id).role(), Some(Role::Tab), "{id}");
        }
    });
}

#[gpui_kit::test]
fn only_the_selected_tab_is_exposed_as_selected(cx: &mut TestAppContext) {
    let mounted = plain(cx, Owner::Applies);

    on(cx, mounted.window, |window, _| {
        assert_eq!(window.find("first").selected(), Some(false));
        assert_eq!(window.find("second").selected(), Some(true));
        assert_eq!(window.find("third").selected(), Some(false));
    });
}

#[gpui_kit::test]
fn a_tab_is_named_by_its_label_unless_given_a_name(cx: &mut TestAppContext) {
    let mounted = mount_list(
        cx,
        Owner::Applies,
        |list| list,
        |tab| tab.accessibility_label("First view"),
    );

    on(cx, mounted.window, |window, _| {
        assert_eq!(window.find("first").label(), Some("First view"));
        assert_eq!(window.find("second").label(), Some("Second"));
    });
}

#[gpui_kit::test]
fn an_icon_only_tab_is_named_by_its_accessibility_label(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            TabList::new("views")
                .tab(
                    Tab::new("calendar")
                        .icon(IconName::CalendarMonth)
                        .accessibility_label("Calendar"),
                )
                .into_any_element(),
        ]
    });

    on(cx, window, |window, _| {
        assert_eq!(window.find("calendar").label(), Some("Calendar"));
    });
}

#[gpui_kit::test]
fn a_disabled_tab_is_exposed_as_disabled(cx: &mut TestAppContext) {
    let mounted = mount_list(cx, Owner::Applies, |list| list, |tab| tab.disabled(true));

    on(cx, mounted.window, |window, _| {
        assert_eq!(window.find("first").disabled(), Some(true));
        assert_ne!(window.find("second").disabled(), Some(true));
    });
}

#[gpui_kit::test]
fn a_disabled_list_disables_every_tab(cx: &mut TestAppContext) {
    let mounted = mount_list(cx, Owner::Applies, |list| list.disabled(true), |tab| tab);

    on(cx, mounted.window, |window, _| {
        for id in ["first", "second", "third"] {
            assert_eq!(window.find(id).disabled(), Some(true), "{id}");
        }
    });
}

// Keyboard.

#[gpui_kit::test]
fn tab_enters_the_list_on_the_selected_tab(cx: &mut TestAppContext) {
    let mounted = plain(cx, Owner::Applies);

    on(cx, mounted.window, |window, cx| {
        window.press("tab", cx);
        assert!(focused(window, "second"));
    });
}

#[gpui_kit::test]
fn arrows_move_focus_without_choosing_and_wrap(cx: &mut TestAppContext) {
    let mounted = plain(cx, Owner::Applies);

    on(cx, mounted.window, |window, cx| {
        window.press("tab", cx);
        window.press("right", cx);
        assert!(focused(window, "third"));
        window.press("right", cx);
        assert!(focused(window, "first"));
        window.press("left", cx);
        assert!(focused(window, "third"));
        // Moving focus selects nothing.
        assert_eq!(window.find("second").selected(), Some(true));
    });

    assert!(mounted.chosen.borrow().is_empty());
}

#[gpui_kit::test]
fn a_vertical_list_moves_focus_with_up_and_down(cx: &mut TestAppContext) {
    let mounted = mount_list(cx, Owner::Applies, |list| list.vertical(), |tab| tab);

    on(cx, mounted.window, |window, cx| {
        window.press("tab", cx);
        window.press("down", cx);
        assert!(focused(window, "third"));
        window.press("up", cx);
        assert!(focused(window, "second"));
        window.press("right", cx);
        assert!(focused(window, "second"));
    });
}

#[gpui_kit::test]
fn home_and_end_go_to_the_ends(cx: &mut TestAppContext) {
    let mounted = plain(cx, Owner::Applies);

    on(cx, mounted.window, |window, cx| {
        window.press("tab", cx);
        window.press("home", cx);
        assert!(focused(window, "first"));
        window.press("end", cx);
        assert!(focused(window, "third"));
    });
}

#[gpui_kit::test]
fn arrows_skip_a_disabled_tab(cx: &mut TestAppContext) {
    let mounted = mount_list(cx, Owner::Applies, |list| list, |tab| tab.disabled(true));

    on(cx, mounted.window, |window, cx| {
        window.press("tab", cx);
        window.press("left", cx);
        assert!(focused(window, "third"));
        window.press("home", cx);
        assert!(focused(window, "second"));
    });
}

#[gpui_kit::test]
fn enter_and_space_choose_the_focused_tab(cx: &mut TestAppContext) {
    let mounted = plain(cx, Owner::Applies);

    on(cx, mounted.window, |window, cx| {
        window.press("tab", cx);
        window.press("right", cx);
        window.press("enter", cx);
        assert_eq!(window.find("third").selected(), Some(true));
        window.press("home", cx);
        window.press("space", cx);
        assert_eq!(window.find("first").selected(), Some(true));
    });

    assert_eq!(chosen(&mounted), ["third", "first"]);
}

#[gpui_kit::test]
fn a_disabled_list_cannot_be_tabbed_into(cx: &mut TestAppContext) {
    let mounted = mount_list(cx, Owner::Applies, |list| list.disabled(true), |tab| tab);

    on(cx, mounted.window, |window, cx| {
        window.press("tab", cx);
        for id in ["first", "second", "third"] {
            assert!(!focused(window, id), "{id}");
        }
    });
}

// Pointer.

#[gpui_kit::test]
fn a_click_chooses_a_tab(cx: &mut TestAppContext) {
    let mounted = plain(cx, Owner::Applies);

    on(cx, mounted.window, |window, cx| {
        window.click("third", cx);
        assert_eq!(window.find("third").selected(), Some(true));
        assert_eq!(window.find("second").selected(), Some(false));
    });

    assert_eq!(chosen(&mounted), ["third"]);
    assert_eq!(mounted.selected.borrow().as_ref(), "third");
}

#[gpui_kit::test]
fn the_selection_does_not_change_until_the_owner_applies_it(cx: &mut TestAppContext) {
    let mounted = plain(cx, Owner::Ignores);

    on(cx, mounted.window, |window, cx| {
        window.click("third", cx);
        assert_eq!(window.find("second").selected(), Some(true));
        assert_eq!(window.find("third").selected(), Some(false));
        // Choosing the selected tab again reports it again.
        window.click("second", cx);
    });

    assert_eq!(chosen(&mounted), ["third", "second"]);
}

#[gpui_kit::test]
fn a_disabled_tab_ignores_a_click(cx: &mut TestAppContext) {
    let mounted = mount_list(cx, Owner::Applies, |list| list, |tab| tab.disabled(true));

    on(cx, mounted.window, |window, cx| {
        window.click("first", cx);
        assert!(!focused(window, "first"));
    });

    assert!(mounted.chosen.borrow().is_empty());
}

#[gpui_kit::test]
fn a_disabled_list_ignores_clicks(cx: &mut TestAppContext) {
    let mounted = mount_list(cx, Owner::Applies, |list| list.disabled(true), |tab| tab);

    on(cx, mounted.window, |window, cx| {
        window.click("third", cx);
    });

    assert!(mounted.chosen.borrow().is_empty());
}

// The focus indicator.

/// Whether the last frame painted the focus ring around `id`: a box a ring
/// width outside the tab, bordered in `stroke_focus_2`.
fn has_focus_ring(window: &Window, cx: &gpui_kit::App, id: &'static str) -> bool {
    let theme = cx.fluent();
    let tab = bounds_of(window, id);
    let ring = theme.stroke.thick;
    let outer = Bounds::new(
        tab.origin - gpui_kit::point(ring, ring),
        gpui_kit::size(tab.size.width + ring * 2., tab.size.height + ring * 2.),
    );
    painted_boxes_within(window, outer).iter().any(|painted| {
        painted.bounds == outer
            && painted.border_color == theme.colors.stroke_focus_2
            && painted.has_uniform_border(ring)
    })
}

#[gpui_kit::test]
fn keyboard_focus_shows_the_focus_ring(cx: &mut TestAppContext) {
    let mounted = plain(cx, Owner::Applies);

    on(cx, mounted.window, |window, cx| {
        assert!(!has_focus_ring(window, cx, "second"));
        window.press("tab", cx);
        assert!(has_focus_ring(window, cx, "second"));
        window.press("right", cx);
        assert!(!has_focus_ring(window, cx, "second"));
        assert!(has_focus_ring(window, cx, "third"));
    });
}

#[gpui_kit::test]
fn a_click_focuses_a_tab_without_the_focus_ring(cx: &mut TestAppContext) {
    let mounted = plain(cx, Owner::Applies);

    on(cx, mounted.window, |window, cx| {
        window.click("third", cx);
        assert!(focused(window, "third"));
        assert!(!has_focus_ring(window, cx, "third"));
    });
}

// Layout.

#[gpui_kit::test]
fn selecting_a_tab_does_not_move_its_neighbours(cx: &mut TestAppContext) {
    let mounted = plain(cx, Owner::Applies);

    let before = on(cx, mounted.window, |window, _| {
        ["first", "second", "third"].map(|id| bounds_of(window, id))
    });
    let after = on(cx, mounted.window, |window, cx| {
        window.click("first", cx);
        ["first", "second", "third"].map(|id| bounds_of(window, id))
    });

    assert_eq!(before, after);
}

#[gpui_kit::test]
fn a_vertical_list_gives_every_tab_the_widest_width(cx: &mut TestAppContext) {
    let mounted = mount_list(cx, Owner::Applies, |list| list.vertical(), |tab| tab);

    on(cx, mounted.window, |window, _| {
        let widths = ["first", "second", "third"].map(|id| bounds_of(window, id).size.width);
        assert_eq!(widths[0], widths[1]);
        assert_eq!(widths[1], widths[2]);
    });
}

#[gpui_kit::test]
fn sizes_step_the_tab_height(cx: &mut TestAppContext) {
    let heights: Vec<Pixels> = [FluentSize::Small, FluentSize::Medium, FluentSize::Large]
        .into_iter()
        .map(|size| {
            let mounted = mount_list(cx, Owner::Applies, move |list| list.with_size(size), |t| t);
            on(cx, mounted.window, |window, _| {
                bounds_of(window, "first").size.height
            })
        })
        .collect();

    // Horizontal: 32, 44 and 54 in the reference's measurements.
    assert_eq!(heights, [px(32.), px(44.), px(54.)]);
}

#[gpui_kit::test]
fn circular_appearances_draw_no_indicator(cx: &mut TestAppContext) {
    for appearance in [
        TabListAppearance::SubtleCircular,
        TabListAppearance::FilledCircular,
    ] {
        let mounted = mount_list(
            cx,
            Owner::Applies,
            move |list| list.with_appearance(appearance),
            |tab| tab,
        );
        on(cx, mounted.window, |window, _| {
            assert!(window.within("second").try_find("indicator").is_none());
        });
    }
}

// Motion.

/// The selection indicator's box in the window, which is inside the
/// selected tab.
fn indicator(window: &mut Window, tab: &'static str) -> Bounds<Pixels> {
    window.within(tab).find("indicator").bounds()
}

#[gpui_kit::test]
fn the_indicator_slides_to_a_newly_selected_tab(cx: &mut TestAppContext) {
    cx.update(|cx| set_reduce_motion_preference(ReduceMotionPreference::Allow, cx));
    let mounted = plain(cx, Owner::Applies);

    let (from, to) = on(cx, mounted.window, |window, cx| {
        let from = indicator(window, "second");
        window.click("third", cx);
        (from, bounds_of(window, "third"))
    });
    // The frame the selection changes in draws the indicator where it was.
    let start = on(cx, mounted.window, |window, _| indicator(window, "third"));
    assert_eq!(start.origin.x, from.origin.x);

    cx.executor().advance_clock(Duration::from_millis(400));
    let end = on(cx, mounted.window, |window, cx| {
        window.render_frame(cx);
        indicator(window, "third")
    });
    assert!(end.origin.x > to.origin.x && end.right() < to.right());
}

#[gpui_kit::test]
fn under_reduced_motion_the_indicator_moves_at_once(cx: &mut TestAppContext) {
    cx.update(|cx| set_reduce_motion_preference(ReduceMotionPreference::Reduce, cx));
    let mounted = plain(cx, Owner::Applies);

    on(cx, mounted.window, |window, cx| {
        window.click("third", cx);
        let to = bounds_of(window, "third");
        let now = indicator(window, "third");
        assert!(now.origin.x > to.origin.x && now.right() < to.right());
    });
}

// -- Inside something clickable -----------------------------------------------

/// Base's tab stops the press itself, so nothing was added for this: the
/// test holds the behaviour in place.
#[gpui_kit::test]
fn a_click_on_a_tab_does_not_reach_a_clickable_parent(cx: &mut TestAppContext) {
    let chosen: Rc<RefCell<Vec<SharedString>>> = Rc::default();
    let reached = Rc::new(Cell::new(0));
    let window = mount(cx, SMALL_WINDOW, {
        let (chosen, reached) = (chosen.clone(), reached.clone());
        move |_, _| {
            let (chosen, reached) = (chosen.clone(), reached.clone());
            vec![
                div()
                    .id("row")
                    .on_click(move |_, _, _| reached.set(reached.get() + 1))
                    .child(
                        TabList::new("views")
                            .selected_value("first")
                            .tab(Tab::new("first").label("First"))
                            .tab(Tab::new("second").label("Second"))
                            .on_select(move |value, _, _| chosen.borrow_mut().push(value.clone())),
                    )
                    .into_any_element(),
            ]
        }
    });

    on(cx, window, |window, cx| window.click("second", cx));
    assert_eq!(*chosen.borrow(), ["second"]);
    assert_eq!(reached.get(), 0);
}

// -- Orientation --------------------------------------------------------------

#[test]
fn a_list_is_laid_out_along_the_axis_it_is_given() {
    assert!(!TabList::new("views").is_vertical());
    assert!(TabList::new("views").vertical().is_vertical());
    assert!(TabList::new("views").axis(Axis::Vertical).is_vertical());
    assert!(
        !TabList::new("views")
            .vertical()
            .axis(Axis::Horizontal)
            .is_vertical()
    );
}

#[test]
fn builders_set_what_the_readers_report() {
    let list = TabList::new("views");
    assert_eq!(list.selection(), None);
    assert_eq!(list.appearance(), TabListAppearance::Transparent);

    let list = list
        .selected_value("second")
        .with_appearance(TabListAppearance::Subtle);
    assert_eq!(list.selection().map(AsRef::as_ref), Some("second"));
    assert_eq!(list.appearance(), TabListAppearance::Subtle);
}

// Overflow.
//
// The lists below hold icon-only tabs, each 40px wide at the medium size
// (10px of padding either side of a 20px glyph), so what fits does not
// depend on the test font. An overflowing list keeps 10px free at its end
// for the gaps Fluent does not count, and its "more" tab is 32px square.

/// The values of the eight tabs of an overflowing list.
const MANY: [&str; 8] = ["t1", "t2", "t3", "t4", "t5", "t6", "t7", "t8"];

/// What an overflowing list's owner holds: the list's length, the selected
/// tab, and every tab it was told was chosen.
#[derive(Clone)]
struct Overflowing {
    length: Rc<Cell<f32>>,
    vertical: bool,
    selected: Rc<RefCell<SharedString>>,
    chosen: Rc<RefCell<Vec<SharedString>>>,
}

impl Overflowing {
    fn new(length: f32, selected: &'static str) -> Self {
        Self {
            length: Rc::new(Cell::new(length)),
            vertical: false,
            selected: Rc::new(RefCell::new(selected.into())),
            chosen: Rc::default(),
        }
    }

    fn vertical(self) -> Self {
        Self {
            vertical: true,
            ..self
        }
    }
}

/// Mounts `"views"`, eight icon-only tabs that hide what does not fit, and
/// applies whatever tab is chosen.
fn mount_overflowing(
    cx: &mut TestAppContext,
    model: Overflowing,
    configure: impl Fn(TabList) -> TabList + 'static,
) -> AnyWindowHandle {
    mount(cx, SMALL_WINDOW, move |_, _| {
        let model = model.clone();
        let length = px(model.length.get());
        let selected = model.selected.borrow().clone();
        let vertical = model.vertical;
        let list = TabList::new("views")
            .overflow(true)
            .selected_value(selected)
            .tabs(MANY.iter().map(|value| {
                Tab::new(*value)
                    .icon(IconName::CalendarMonth)
                    .accessibility_label(format!("Tab {value}"))
            }))
            .on_select(move |value, window, _| {
                model.chosen.borrow_mut().push(value.clone());
                *model.selected.borrow_mut() = value.clone();
                window.refresh();
            });
        let list = if vertical {
            list.vertical().h(length)
        } else {
            list.w(length)
        };
        vec![configure(list).into_any_element()]
    })
}

/// The tabs the list shows, in its order.
fn shown_tabs(window: &Window) -> Vec<&'static str> {
    MANY.into_iter()
        .filter(|value| window.try_find(*value).is_some())
        .collect()
}

/// The id of the element with focus, among the tabs and the "more" tab.
fn focused_tab(window: &Window) -> Option<&'static str> {
    MANY.into_iter().chain([tablist::part::MORE]).find(|id| {
        window
            .try_find(*id)
            .is_some_and(|tab| tab.focused() == Some(true))
    })
}

#[gpui_kit::test]
fn a_long_enough_list_shows_every_tab_and_no_more_tab(cx: &mut TestAppContext) {
    let window = mount_overflowing(cx, Overflowing::new(400., "t1"), |list| list);

    on(cx, window, |window, _| {
        assert_eq!(shown_tabs(window), MANY);
        assert!(window.try_find(tablist::part::MORE).is_none());
    });
}

#[gpui_kit::test]
fn a_short_list_hides_its_last_tabs_behind_a_more_tab(cx: &mut TestAppContext) {
    // 200px less 10px kept free: three tabs and the "more" tab (152px) fit,
    // a fourth (192px) does not.
    let window = mount_overflowing(cx, Overflowing::new(200., "t1"), |list| list);

    on(cx, window, |window, _| {
        assert_eq!(shown_tabs(window), ["t1", "t2", "t3"]);
        let more = window.find(tablist::part::MORE);
        assert_eq!(more.role(), Some(Role::Tab));
        assert_eq!(more.label(), Some("5 more tabs"));
        assert_eq!(more.selected(), Some(false));
        assert_eq!(more.expanded(), Some(false));
        // It follows the last tab shown, centred across the list, which is
        // as deep as its tabs.
        let third = bounds_of(window, "t3");
        let more = bounds_of(window, tablist::part::MORE);
        assert_eq!(more.origin.x, third.origin.x + third.size.width);
        assert_eq!(more.size, gpui_kit::size(px(32.), px(32.)));
        assert_eq!(
            more.origin.y - third.origin.y,
            (third.size.height - more.size.height) / 2.
        );
    });
}

#[gpui_kit::test]
fn the_selected_tab_is_the_last_to_go(cx: &mut TestAppContext) {
    let window = mount_overflowing(cx, Overflowing::new(200., "t8"), |list| list);

    on(cx, window, |window, _| {
        assert_eq!(shown_tabs(window), ["t1", "t2", "t8"]);
        assert_eq!(window.find("t8").selected(), Some(true));
    });
}

#[gpui_kit::test]
fn two_tabs_stay_however_short_the_list(cx: &mut TestAppContext) {
    let window = mount_overflowing(cx, Overflowing::new(20., "t5"), |list| list);

    on(cx, window, |window, _| {
        assert_eq!(shown_tabs(window), ["t1", "t5"]);
        assert_eq!(
            window.find(tablist::part::MORE).label(),
            Some("6 more tabs")
        );
    });
}

#[gpui_kit::test]
fn the_list_decides_again_when_its_length_changes(cx: &mut TestAppContext) {
    let model = Overflowing::new(400., "t1");
    let window = mount_overflowing(cx, model.clone(), |list| list);

    on(cx, window, |window, cx| {
        assert_eq!(shown_tabs(window).len(), 8);
        model.length.set(200.);
        window.render_frame(cx);
        assert_eq!(shown_tabs(window), ["t1", "t2", "t3"]);
        model.length.set(280.);
        window.render_frame(cx);
        assert_eq!(shown_tabs(window), ["t1", "t2", "t3", "t4", "t5"]);
        model.length.set(400.);
        window.render_frame(cx);
        assert_eq!(shown_tabs(window).len(), 8);
        assert!(window.try_find(tablist::part::MORE).is_none());
    });
}

#[gpui_kit::test]
fn the_arrow_keys_never_reach_a_hidden_tab(cx: &mut TestAppContext) {
    let window = mount_overflowing(cx, Overflowing::new(200., "t1"), |list| list);

    on(cx, window, |window, cx| {
        window.press("tab", cx);
        let mut order = vec![focused_tab(window)];
        for _ in 0..5 {
            window.press("right", cx);
            order.push(focused_tab(window));
        }
        // The tabs shown, the "more" tab, and round to the first again.
        let expected = ["t1", "t2", "t3", tablist::part::MORE, "t1", "t2"];
        assert_eq!(order, expected.map(Some));
        window.press("end", cx);
        assert_eq!(focused_tab(window), Some(tablist::part::MORE));
        window.press("left", cx);
        assert_eq!(focused_tab(window), Some("t3"));
        window.press("home", cx);
        assert_eq!(focused_tab(window), Some("t1"));
    });
}

#[gpui_kit::test]
fn an_overflowing_list_is_one_tab_stop(cx: &mut TestAppContext) {
    let window = mount_overflowing(cx, Overflowing::new(200., "t2"), |list| list);

    // The list is all the window holds: Tab enters it on the selected tab,
    // and the next Tab comes round to the same stop.
    on(cx, window, |window, cx| {
        window.press("tab", cx);
        assert_eq!(focused_tab(window), Some("t2"));
        window.press("tab", cx);
        assert_eq!(focused_tab(window), Some("t2"));
    });
}

#[gpui_kit::test]
fn the_more_tab_opens_a_menu_of_the_hidden_tabs(cx: &mut TestAppContext) {
    let model = Overflowing::new(200., "t1");
    let window = mount_overflowing(cx, model.clone(), |list| list);

    on(cx, window, |window, cx| {
        window.click(tablist::part::MORE, cx);
        window.render_frame(cx);
        assert_eq!(window.find(tablist::part::MORE).expanded(), Some(true));
        let items: Vec<String> = window
            .find_all_by_role(Role::MenuItem)
            .iter()
            .filter_map(|item| item.label().map(str::to_string))
            .collect();
        assert_eq!(items, ["Tab t4", "Tab t5", "Tab t6", "Tab t7", "Tab t8"]);
        // Choosing one selects it, and the selected tab is the last to go.
        window.click(tablist::part::menu_item("t6"), cx);
        window.render_frame(cx);
        assert_eq!(model.chosen.borrow().as_slice(), ["t6"]);
        assert_eq!(shown_tabs(window), ["t1", "t2", "t6"]);
        assert_eq!(window.find("t6").selected(), Some(true));
        assert!(window.find_all_by_role(Role::MenuItem).is_empty());
    });
}

#[gpui_kit::test]
fn the_application_can_hold_the_more_tab_s_menu_open(cx: &mut TestAppContext) {
    // Fluent's WithOverflow story builds the menu itself, so its `open` and
    // `onOpenChange` are the application's: here, on the list.
    let open = Rc::new(Cell::new(true));
    let asked = Rc::new(RefCell::new(Vec::new()));
    let window = mount_overflowing(cx, Overflowing::new(200., "t1"), {
        let (open, asked) = (open.clone(), asked.clone());
        move |list| {
            let (open_now, open, asked) = (open.get(), open.clone(), asked.clone());
            list.overflow_menu_open(open_now)
                .on_overflow_menu_open_change(move |wanted, window, _| {
                    asked.borrow_mut().push(*wanted);
                    open.set(*wanted);
                    window.refresh();
                })
        }
    });

    on(cx, window, |window, cx| {
        window.render_frame(cx);
        // Open from the first frame, with no click.
        assert_eq!(window.find(tablist::part::MORE).expanded(), Some(true));
        assert_eq!(window.find_all_by_role(Role::MenuItem).len(), 5);
        // Choosing a hidden tab asks to close it, and the application does.
        window.click(tablist::part::menu_item("t6"), cx);
        window.render_frame(cx);
        assert_eq!(asked.borrow().as_slice(), [false]);
        assert!(window.find_all_by_role(Role::MenuItem).is_empty());
        // A click on the "more" tab asks to open it again.
        window.click(tablist::part::MORE, cx);
        window.render_frame(cx);
        assert_eq!(asked.borrow().as_slice(), [false, true]);
        assert_eq!(window.find_all_by_role(Role::MenuItem).len(), 5);
    });
}

#[gpui_kit::test]
fn enter_on_the_more_tab_opens_its_menu(cx: &mut TestAppContext) {
    let window = mount_overflowing(cx, Overflowing::new(200., "t1"), |list| list);

    on(cx, window, |window, cx| {
        window.press("tab", cx);
        window.press("end", cx);
        window.press("enter", cx);
        window.render_frame(cx);
        assert_eq!(window.find_all_by_role(Role::MenuItem).len(), 5);
        // Escape closes it and gives the focus back to the "more" tab.
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(window.find_all_by_role(Role::MenuItem).is_empty());
        assert_eq!(focused_tab(window), Some(tablist::part::MORE));
    });
}

#[gpui_kit::test]
fn every_tab_says_its_place_from_zero_and_the_list_says_how_many(cx: &mut TestAppContext) {
    let mounted = plain(cx, Owner::Applies);
    let nodes = announced(cx, mounted.window);

    // AccessKit counts places from 0 and reads the size from the list.
    assert_eq!(
        announced_node(&nodes, "views")["size_of_set"].as_u64(),
        Some(3)
    );
    for (place, id) in ["first", "second", "third"].iter().enumerate() {
        let aria = announced_node(&nodes, id);
        assert_eq!(aria["position_in_set"].as_u64(), Some(place as u64), "{id}");
        assert!(
            aria["size_of_set"].is_null(),
            "{id}: the list says the size"
        );
    }
}

#[gpui_kit::test]
fn an_empty_tab_list_still_reports_size_of_set_zero(cx: &mut TestAppContext) {
    for overflow in [false, true] {
        let window = mount(cx, SMALL_WINDOW, move |_, _| {
            vec![
                TabList::new("empty-views")
                    .overflow(overflow)
                    .w(px(200.))
                    .into_any_element(),
            ]
        });
        let nodes = announced(cx, window);
        assert_eq!(
            announced_node(&nodes, "empty-views")["size_of_set"].as_u64(),
            Some(0),
            "overflow={overflow}"
        );
    }
}

#[gpui_kit::test]
fn every_shown_tab_and_the_more_tab_say_where_they_are_in_the_list(cx: &mut TestAppContext) {
    let window = mount_overflowing(cx, Overflowing::new(200., "t1"), |list| list);

    // One node a tab: the copies measured outside the list are not
    // announced, and neither are the hidden tabs.
    let nodes = announced(cx, window);
    assert_eq!(
        announced_node(&nodes, "views")["size_of_set"].as_u64(),
        Some(4),
        "the list says how many tabs there are"
    );
    for (place, id) in ["t1", "t2", "t3", tablist::part::MORE].iter().enumerate() {
        let aria = announced_node(&nodes, id);
        assert_eq!(aria["position_in_set"].as_u64(), Some(place as u64), "{id}");
    }
    for hidden in ["t4", "t8"] {
        let name = format!("Name({hidden:?})");
        assert!(
            nodes.iter().all(|(element, _)| *element != name),
            "{hidden}"
        );
    }
}

#[gpui_kit::test]
fn the_more_tab_is_named_by_the_overflow_label(cx: &mut TestAppContext) {
    let window = mount_overflowing(cx, Overflowing::new(200., "t1"), |list| {
        list.overflow_label(|count| format!("{count} other views").into())
    });

    on(cx, window, |window, _| {
        assert_eq!(
            window.find(tablist::part::MORE).label(),
            Some("5 other views")
        );
    });
}

#[gpui_kit::test]
fn a_disabled_overflowing_list_disables_its_more_tab(cx: &mut TestAppContext) {
    let window = mount_overflowing(cx, Overflowing::new(200., "t1"), |list| list.disabled(true));

    on(cx, window, |window, cx| {
        assert_eq!(window.find(tablist::part::MORE).disabled(), Some(true));
        window.click(tablist::part::MORE, cx);
        window.render_frame(cx);
        assert!(window.find_all_by_role(Role::MenuItem).is_empty());
    });
}

#[gpui_kit::test]
fn a_short_vertical_list_hides_its_last_tabs_and_moves_with_up_and_down(cx: &mut TestAppContext) {
    // A vertical icon-only tab is 32px tall (6px of padding either side of
    // the glyph): 150px less 10px fits three and the "more" tab.
    let window = mount_overflowing(cx, Overflowing::new(150., "t1").vertical(), |list| list);

    on(cx, window, |window, cx| {
        assert_eq!(shown_tabs(window), ["t1", "t2", "t3"]);
        // The column is as wide as its tabs, and the "more" tab is centred
        // across it, as the story centres its button.
        let first = bounds_of(window, "t1");
        let more = bounds_of(window, tablist::part::MORE);
        assert_eq!(first.size.width, px(40.));
        assert_eq!(more.origin.x - first.origin.x, px(4.));
        window.press("tab", cx);
        window.press("up", cx);
        assert_eq!(focused_tab(window), Some(tablist::part::MORE));
        window.press("up", cx);
        assert_eq!(focused_tab(window), Some("t3"));
    });
}

#[gpui_kit::test]
fn down_on_the_more_tab_opens_its_menu_in_either_direction(cx: &mut TestAppContext) {
    // As Fluent's MenuTrigger does: Down opens a menu from its trigger, so
    // in a column it does not go on round to the first tab.
    for (vertical, hidden) in [(false, 6), (true, 5)] {
        let model = Overflowing::new(150., "t1");
        let model = if vertical { model.vertical() } else { model };
        let window = mount_overflowing(cx, model, |list| list);
        on(cx, window, |window, cx| {
            window.press("tab", cx);
            window.press("end", cx);
            window.press("down", cx);
            window.render_frame(cx);
            assert_eq!(window.find_all_by_role(Role::MenuItem).len(), hidden);
            assert_eq!(focused_tab(window), None, "the focus is in the menu");
        });
    }
}

#[test]
fn overflow_is_off_until_asked_for() {
    assert!(!TabList::new("views").has_overflow());
    assert!(TabList::new("views").overflow(true).has_overflow());
}

#[gpui_kit::test]
fn rtl_mirrors_tab_order_icon_placement_vertical_indicator_and_arrows(cx: &mut TestAppContext) {
    // Horizontal list: tab order, icon-before-label order, and arrow keys.
    let mounted = mount_list(
        cx,
        Owner::Applies,
        |list| list,
        |tab| tab.icon(IconName::Star),
    );
    let (ltr_first, ltr_second, ltr_third, ltr_icon, ltr_content) =
        on(cx, mounted.window, |window, _| {
            let first = bounds_of(window, "first");
            let second = bounds_of(window, "second");
            let third = bounds_of(window, "third");
            let icon = window.within("first").find(tablist::part::ICON).bounds();
            let content = window.within("first").find(tablist::part::CONTENT).bounds();
            (first, second, third, icon, content)
        });
    assert!(ltr_first.left() < ltr_second.left());
    assert!(ltr_second.left() < ltr_third.left());
    assert!(ltr_icon.left() < ltr_content.left());

    cx.update(|cx| LayoutDirection::Rtl.set_global(cx));
    on(cx, mounted.window, |window, cx| {
        window.render_frame(cx);
        let first = bounds_of(window, "first");
        let second = bounds_of(window, "second");
        let third = bounds_of(window, "third");
        assert!(
            first.left() > second.left() && second.left() > third.left(),
            "horizontal tabs should order right to left in RTL: first={first:?}, second={second:?}, third={third:?}"
        );
        let icon = window.within("first").find(tablist::part::ICON).bounds();
        let content = window.within("first").find(tablist::part::CONTENT).bounds();
        assert!(
            icon.left() > content.left(),
            "leading icon should sit to the right of label in RTL: icon={icon:?}, content={content:?}"
        );

        // Arrow keys follow visual direction: Left moves toward visual left
        // (second -> third), Right moves toward visual right (third -> second -> first).
        window.press("tab", cx);
        assert!(focused(window, "second"));
        window.press("left", cx);
        assert!(focused(window, "third"));
        window.press("right", cx);
        assert!(focused(window, "second"));
        window.press("right", cx);
        assert!(focused(window, "first"));
    });

    // Vertical list: selection indicator moves to the right (start) edge in RTL.
    let vertical = mount_list(
        cx,
        Owner::Applies,
        |list| list.vertical(),
        |tab| tab.icon(IconName::Star),
    );
    on(cx, vertical.window, |window, cx| {
        window.render_frame(cx);
        let tab = bounds_of(window, "second");
        let indicator = window
            .within("second")
            .find(tablist::part::INDICATOR)
            .bounds();
        assert!(
            indicator.left() > tab.center().x,
            "vertical indicator should sit on the right edge in RTL: tab={tab:?}, indicator={indicator:?}"
        );
        let icon = window.within("first").find(tablist::part::ICON).bounds();
        let content = window.within("first").find(tablist::part::CONTENT).bounds();
        assert!(
            icon.left() > content.left(),
            "vertical tab icon should sit to the right of label in RTL: icon={icon:?}, content={content:?}"
        );
    });
    cx.update(|cx| LayoutDirection::Ltr.set_global(cx));
}

#[gpui_kit::test]
fn highlighted_rows_show_the_selected_tab_indicator(cx: &mut TestAppContext) {
    cx.update(|cx| {
        fluent_theme::FluentTheme::change(fluent_theme::FluentAppearance::HighContrast, cx)
    });
    let mounted = plain(cx, Owner::Applies);
    on(cx, mounted.window, |window, cx| {
        window.hover("second", cx);
        window.render_frame(cx);
        let bar = window
            .within("second")
            .find(tablist::part::INDICATOR)
            .bounds();
        assert!(
            painted_boxes_within(window, bar)
                .iter()
                .any(|b| b.has_background(cx.fluent().colors.neutral_foreground_1_hover))
        );
    });
}

#[gpui_kit::test]
fn overflow_menu_inherits_the_explicit_tab_size(cx: &mut TestAppContext) {
    for tier in [FluentSize::Small, FluentSize::Medium] {
        let window = mount_overflowing(cx, Overflowing::new(200., "t1"), move |list| {
            list.with_size(tier)
        });
        on(cx, window, |window, cx| {
            let global = if tier == FluentSize::Small {
                FluentSize::Medium
            } else {
                FluentSize::Small
            };
            fluent_components::change_control_size(global, cx);
            window.render_frame(cx);
            window.click(tablist::part::MORE, cx);
            window.render_frame(cx);
            assert_eq!(
                window
                    .find(tablist::part::menu_item("t8"))
                    .bounds()
                    .size
                    .height,
                tier.control_height()
            );
        });
    }
}

// Counts.

/// Mounts `"views"` with a count on the selected, a disabled and the last tab.
fn mount_counts(cx: &mut TestAppContext, configure: fn(TabList) -> TabList) -> AnyWindowHandle {
    mount(cx, SMALL_WINDOW, move |_, _| {
        vec![
            configure(
                TabList::new("views")
                    .selected_value("first")
                    .tab(Tab::new("first").label("First").count(3))
                    .tab(Tab::new("second").label("Second").count(0).disabled(true))
                    .tab(Tab::new("third").label("Third")),
            )
            .into_any_element(),
        ]
    })
}

#[gpui_kit::test]
fn a_count_is_part_of_the_tabs_name(cx: &mut TestAppContext) {
    let window = mount_counts(cx, |list| list);

    on(cx, window, |window, _| {
        assert_eq!(window.find("first").label(), Some("First, 3"));
        assert_eq!(window.find("second").label(), Some("Second, 0"));
        assert_eq!(window.find("third").label(), Some("Third"));
    });
}

#[gpui_kit::test]
fn a_given_name_replaces_the_label_and_count(cx: &mut TestAppContext) {
    let mounted = mount_list(
        cx,
        Owner::Applies,
        |list| list,
        |tab| tab.count(2).accessibility_label("First, 2 warnings"),
    );

    on(cx, mounted.window, |window, _| {
        assert_eq!(window.find("first").label(), Some("First, 2 warnings"));
    });
}

#[gpui_kit::test]
fn a_count_stands_after_the_label_inside_the_tab(cx: &mut TestAppContext) {
    for size in [FluentSize::Small, FluentSize::Medium, FluentSize::Large] {
        for vertical in [false, true] {
            for appearance in [
                TabListAppearance::Transparent,
                TabListAppearance::Subtle,
                TabListAppearance::SubtleCircular,
                TabListAppearance::FilledCircular,
            ] {
                let window = mount(cx, SMALL_WINDOW, move |_, _| {
                    let list = TabList::new("views")
                        .with_size(size)
                        .with_appearance(appearance)
                        .tab(Tab::new("first").label("First").count(12))
                        .tab(Tab::new("plain").label("First"));
                    let list = if vertical { list.vertical() } else { list };
                    vec![list.into_any_element()]
                });
                on(cx, window, |window, _| {
                    let tab = bounds_of(window, "first");
                    let content = window.within("first").find(tablist::part::CONTENT).bounds();
                    let count = window.within("first").find(tablist::part::COUNT).bounds();
                    let case = format!("{size:?} {vertical} {appearance:?}");
                    assert!(count.left() >= content.right(), "{case}");
                    assert!(count.right() <= tab.right(), "{case}");
                    assert!(count.top() >= tab.top(), "{case}");
                    assert!(count.bottom() <= tab.bottom(), "{case}");
                    // A count makes no tab taller.
                    let plain = bounds_of(window, "plain");
                    assert_eq!(tab.size.height, plain.size.height, "{case}");
                });
            }
        }
    }
}

#[gpui_kit::test]
fn a_count_leads_the_label_from_the_left_in_right_to_left(cx: &mut TestAppContext) {
    cx.update(|cx| LayoutDirection::Rtl.set_global(cx));
    let window = mount_counts(cx, |list| list);

    on(cx, window, |window, _| {
        let content = window.within("first").find(tablist::part::CONTENT).bounds();
        let count = window.within("first").find(tablist::part::COUNT).bounds();
        assert!(count.right() <= content.left());
    });
}

#[gpui_kit::test]
fn a_hidden_tabs_count_is_in_the_overflow_menu(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            TabList::new("views")
                .overflow(true)
                .overflow_menu_open(true)
                .selected_value("first")
                .w(px(180.))
                .tab(Tab::new("first").label("First tab"))
                .tab(Tab::new("second").label("Second tab"))
                .tab(Tab::new("third").label("Third tab").count(7))
                .into_any_element(),
        ]
    });

    on(cx, window, |window, _| {
        let item = window.find(tablist::part::menu_item("third"));
        assert_eq!(item.label(), Some("Third tab, 7"));
    });
}

#[gpui_kit::test]
fn a_hidden_tab_keeps_its_given_name_in_the_menu(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        let icon_only = |value| Tab::new(value).icon(IconName::CalendarMonth);
        vec![
            TabList::new("views")
                .overflow(true)
                .selected_value("first")
                .w(px(120.))
                .tab(Tab::new("first").label("First"))
                .tab(Tab::new("second").label("Second"))
                .tab(
                    Tab::new("labelled")
                        .label("Problems")
                        .count(3)
                        .accessibility_label("Problems, 3 warnings"),
                )
                .tab(
                    icon_only("counted")
                        .count(3)
                        .accessibility_label("Errors, 3 new"),
                )
                .tab(icon_only("named").count(13).accessibility_label("Build 3"))
                .into_any_element(),
        ]
    });
    on(cx, window, |window, cx| {
        window.click(tablist::part::MORE, cx);
        window.render_frame(cx);
        let name = |value| {
            window
                .find(tablist::part::menu_item(value))
                .label()
                .map(str::to_string)
        };
        assert_eq!(name("labelled").as_deref(), Some("Problems, 3 warnings"));
        assert_eq!(name("counted").as_deref(), Some("Errors, 3 new"));
        assert_eq!(name("named").as_deref(), Some("Build 3"));
    });
}
