//! UI integration tests for [`fluent_components::Popover`].
//!
//! Opening and closing, where focus goes and the dialog role are Base's; the
//! tests here go through them as a user does, because the styled layer is
//! what an application mounts. The surface's geometry is the styled layer's
//! own: where it sits against its trigger, its padding and its arrow.

mod common;

use std::{cell::RefCell, rc::Rc, time::Duration};

use common::{SMALL_WINDOW, announced, bounds_of, mount, on};
use fluent_components::popover::part;
use fluent_components::{
    Button, FluentSize, Popover, PopoverAppearance, Sizable as _, SurfacePlacement,
};
use fluent_theme::ActiveFluentTheme as _;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::test::{TestEventExt as _, TestQueryExt as _, TestWindowExt as _};
use gpui_kit::{
    AnyWindowHandle, App, InteractiveElement as _, IntoElement as _, MouseButton,
    ParentElement as _, Pixels, Role, Styled as _, TestAppContext, VisualTestContext, Window, div,
    point, px,
};

/// The open states the popover asked for, in order.
type Asked = Rc<RefCell<Vec<bool>>>;

/// Mounts a popover (`"popover"`) with a trigger (`"trigger"`) in the middle
/// of the window, where a surface has room on every side, a button inside
/// the surface (`"inside"`) and a button elsewhere on the page (`"other"`).
fn mount_popover(
    cx: &mut TestAppContext,
    configure: impl Fn(Popover) -> Popover + 'static,
) -> (AnyWindowHandle, Asked) {
    let asked: Asked = Rc::default();
    let window = mount(cx, SMALL_WINDOW, {
        let asked = asked.clone();
        move |_, _| {
            let asked = asked.clone();
            vec![
                Button::new("other").label("Other").into_any_element(),
                div()
                    .pt(px(140.))
                    .pl(px(240.))
                    .child(configure(
                        Popover::new("popover")
                            .trigger(Button::new("trigger").label("Trigger"))
                            .on_open_change(move |open, _, _| asked.borrow_mut().push(*open))
                            .child(
                                div()
                                    .id("body")
                                    .test_support()
                                    .w(px(120.))
                                    .h(px(40.))
                                    .child(Button::new("inside").label("Inside")),
                            ),
                    ))
                    .into_any_element(),
            ]
        }
    });
    // The entrance is tested on its own; everywhere else the surface is
    // where it ends up.
    cx.update(|cx| cx.set_reduce_motion(true));
    (window, asked)
}

fn unchanged(popover: Popover) -> Popover {
    popover
}

fn is_open(window: &Window) -> bool {
    window.try_find(part::SURFACE).is_some()
}

fn is_focused(window: &Window, id: &'static str) -> bool {
    window
        .try_find(id)
        .is_some_and(|element| element.focused() == Some(true))
}

fn open(window: &mut Window, cx: &mut App) {
    window.click("trigger", cx);
    window.render_frame(cx);
    assert!(is_open(window));
}

// --- opening and closing ---------------------------------------------------

#[gpui_kit::test]
fn a_popover_starts_closed_and_its_trigger_says_so(cx: &mut TestAppContext) {
    let (window, asked) = mount_popover(cx, unchanged);
    on(cx, window, |window, _| {
        assert!(!is_open(window));
        let trigger = window.find("trigger");
        assert_eq!(trigger.role(), Some(Role::Button));
        assert_eq!(trigger.expanded(), Some(false));
    });
    assert!(asked.borrow().is_empty());
}

#[gpui_kit::test]
fn a_click_on_the_trigger_opens_it_and_a_second_closes_it(cx: &mut TestAppContext) {
    let (window, asked) = mount_popover(cx, unchanged);
    on(cx, window, |window, cx| {
        window.click("trigger", cx);
        window.render_frame(cx);
        assert!(is_open(window));
        assert_eq!(window.find("trigger").expanded(), Some(true));

        window.click("trigger", cx);
        window.render_frame(cx);
        assert!(!is_open(window));
        assert_eq!(window.find("trigger").expanded(), Some(false));
    });
    assert_eq!(*asked.borrow(), [true, false]);
}

#[gpui_kit::test]
fn enter_and_space_on_the_trigger_open_it(cx: &mut TestAppContext) {
    for key in ["enter", "space"] {
        let (window, asked) = mount_popover(cx, unchanged);
        on(cx, window, |window, cx| {
            // The page's first tab stop is the other button; the trigger is
            // the second.
            window.press("tab", cx);
            window.press("tab", cx);
            assert!(is_focused(window, "trigger"), "{key}");
            window.press(key, cx);
            window.render_frame(cx);
            assert!(is_open(window), "{key}");
        });
        assert_eq!(*asked.borrow(), [true], "{key}");
    }
}

#[gpui_kit::test]
fn opening_moves_focus_into_the_surface_and_escape_gives_it_back(cx: &mut TestAppContext) {
    let (window, asked) = mount_popover(cx, unchanged);
    on(cx, window, |window, cx| {
        window.press("tab", cx);
        window.press("tab", cx);
        window.press("enter", cx);
        window.render_frame(cx);
        assert!(is_open(window));
        // Focus is on the surface, not left on the trigger behind it.
        assert!(!is_focused(window, "trigger"));
        // The first Tab goes to the first control inside.
        window.press("tab", cx);
        assert!(is_focused(window, "inside"));

        window.press("escape", cx);
        window.render_frame(cx);
        assert!(!is_open(window));
        assert!(is_focused(window, "trigger"));
    });
    assert_eq!(*asked.borrow(), [true, false]);
}

#[gpui_kit::test]
fn a_press_outside_closes_it(cx: &mut TestAppContext) {
    let (window, asked) = mount_popover(cx, unchanged);
    on(cx, window, |window, cx| {
        open(window, cx);
        let outside = point(px(600.), px(440.));
        window.pointer_move(outside, None, cx);
        window.pointer_down(outside, MouseButton::Left, cx);
        window.pointer_up(outside, MouseButton::Left, cx);
        window.render_frame(cx);
        assert!(!is_open(window));
    });
    assert_eq!(*asked.borrow(), [true, false]);
}

#[gpui_kit::test]
fn a_press_inside_the_surface_leaves_it_open(cx: &mut TestAppContext) {
    let (window, asked) = mount_popover(cx, unchanged);
    on(cx, window, |window, cx| {
        open(window, cx);
        window.click("inside", cx);
        window.render_frame(cx);
        assert!(is_open(window));
    });
    assert_eq!(*asked.borrow(), [true]);
}

#[gpui_kit::test]
fn a_popover_told_not_to_stays_open_on_a_press_outside(cx: &mut TestAppContext) {
    let (window, asked) = mount_popover(cx, |popover| popover.overlay_closable(false));
    on(cx, window, |window, cx| {
        open(window, cx);
        window.click("other", cx);
        window.render_frame(cx);
        assert!(is_open(window));
        // Escape still closes it.
        window.click("inside", cx);
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(!is_open(window));
    });
    assert_eq!(*asked.borrow(), [true, false]);
}

#[gpui_kit::test]
fn a_popover_can_start_open(cx: &mut TestAppContext) {
    let (window, asked) = mount_popover(cx, |popover| popover.default_open(true));
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        assert!(is_open(window));
        assert_eq!(window.find("trigger").expanded(), Some(true));
    });
    assert!(asked.borrow().is_empty());
}

#[gpui_kit::test]
fn a_controlled_popover_reports_what_it_would_like_and_stays_as_it_is_told(
    cx: &mut TestAppContext,
) {
    let (window, asked) = mount_popover(cx, |popover| popover.open(true));
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        assert!(is_open(window));
        window.click("inside", cx);
        window.press("escape", cx);
        window.render_frame(cx);
        // The caller still says open.
        assert!(is_open(window));
    });
    assert_eq!(*asked.borrow(), [false]);
}

// --- focus -----------------------------------------------------------------

#[gpui_kit::test]
fn tab_stays_inside_a_popover_that_traps_focus(cx: &mut TestAppContext) {
    let (window, _) = mount_popover(cx, |popover| popover.trap_focus(true));
    on(cx, window, |window, cx| {
        open(window, cx);
        window.press("tab", cx);
        assert!(is_focused(window, "inside"));
        // There is one control inside; Tab and Shift-Tab come back to it.
        window.press("tab", cx);
        assert!(is_focused(window, "inside"));
        window.press("shift-tab", cx);
        assert!(is_focused(window, "inside"));
        assert!(is_open(window));
    });
}

// --- accessibility ---------------------------------------------------------

#[gpui_kit::test]
fn the_surface_is_a_dialog_to_assistive_technology(cx: &mut TestAppContext) {
    let (window, _) = mount_popover(cx, unchanged);
    // The node with the role is Base's, around the surface
    // (`gpui-base-0.13.0/src/popover.rs:432`).
    assert!(roles_in_tree(cx, window, "content").is_empty());
    on(cx, window, open);
    assert_eq!(roles_in_tree(cx, window, "content"), ["Dialog"]);
}

/// The roles of the nodes of the accessibility tree whose element id is
/// `id`, read from the tree GPUI builds once assistive technology has
/// connected. This reaches nodes Base does not make observable.
fn roles_in_tree(cx: &mut TestAppContext, window: AnyWindowHandle, id: &str) -> Vec<String> {
    VisualTestContext::from_window(window, cx).simulate_accessibility_activation();
    let tree = on(cx, window, |window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
        window
            .debug_a11y_tree_json()
            .expect("an accessibility tree once assistive technology is connected")
    });
    let tree: serde_json::Value = serde_json::from_str(&tree).expect("the tree is JSON");
    let wanted = format!("Name({id:?})");
    let mut roles = Vec::new();
    let mut pending = vec![&tree];
    while let Some(value) = pending.pop() {
        match value {
            serde_json::Value::Object(node) => {
                if node.get("element_id").and_then(|id| id.as_str()) == Some(wanted.as_str())
                    && let Some(role) = node
                        .get("aria")
                        .and_then(|aria| aria.get("role"))
                        .and_then(|role| role.as_str())
                {
                    roles.push(role.to_owned());
                }
                pending.extend(node.values());
            }
            serde_json::Value::Array(items) => pending.extend(items),
            _ => {}
        }
    }
    roles
}

// Base's dialog node takes no name, so a name the caller gives is on a group
// directly inside it.

#[gpui_kit::test]
fn a_named_surface_is_a_group_with_that_name(cx: &mut TestAppContext) {
    let (window, _) = mount_popover(cx, |popover| popover.accessibility_label("Filters"));
    on(cx, window, |window, cx| {
        assert!(window.find_all_by_role(Role::Group).is_empty());
        open(window, cx);
        let surface = window.find(part::SURFACE);
        assert_eq!(surface.role(), Some(Role::Group));
        assert_eq!(surface.label(), Some("Filters"));
    });
}

#[gpui_kit::test]
fn a_surface_without_a_name_adds_no_group(cx: &mut TestAppContext) {
    let (window, _) = mount_popover(cx, unchanged);
    on(cx, window, |window, cx| {
        open(window, cx);
        assert_eq!(window.find(part::SURFACE).role(), None);
        assert!(window.find_all_by_role(Role::Group).is_empty());
    });
}

// --- geometry --------------------------------------------------------------

const POSITIONS: [SurfacePlacement; 4] = [
    SurfacePlacement::Above,
    SurfacePlacement::Below,
    SurfacePlacement::Before,
    SurfacePlacement::After,
];

/// How far the surface is from its trigger, and how far its centre is from
/// the trigger's along the side it is on.
fn placement(window: &Window, position: SurfacePlacement) -> (Pixels, Pixels) {
    let trigger = bounds_of(window, "trigger");
    let surface = bounds_of(window, part::SURFACE);
    match position {
        SurfacePlacement::Above => (
            trigger.top() - surface.bottom(),
            surface.center().x - trigger.center().x,
        ),
        SurfacePlacement::Below => (
            surface.top() - trigger.bottom(),
            surface.center().x - trigger.center().x,
        ),
        SurfacePlacement::Before => (
            trigger.left() - surface.right(),
            surface.center().y - trigger.center().y,
        ),
        SurfacePlacement::After => (
            surface.left() - trigger.right(),
            surface.center().y - trigger.center().y,
        ),
    }
}

#[gpui_kit::test]
fn a_surface_without_an_arrow_touches_its_trigger_on_the_side_asked_for(cx: &mut TestAppContext) {
    for position in POSITIONS {
        let (window, _) = mount_popover(cx, move |popover| popover.with_placement(position));
        on(cx, window, |window, cx| {
            open(window, cx);
            let (gap, off_centre) = placement(window, position);
            assert_eq!(gap, px(0.), "{position:?}");
            assert_eq!(off_centre, px(0.), "{position:?}");
            assert!(window.try_find(part::ARROW).is_none(), "{position:?}");
        });
    }
}

#[gpui_kit::test]
fn an_arrow_stands_the_surface_off_by_its_height_and_points_at_the_trigger(
    cx: &mut TestAppContext,
) {
    for (size, height) in [
        (FluentSize::Small, px(6.)),
        (FluentSize::Medium, px(8.)),
        (FluentSize::Large, px(8.)),
    ] {
        for position in POSITIONS {
            let (window, _) = mount_popover(cx, move |popover| {
                popover
                    .with_arrow(true)
                    .with_size(size)
                    .with_placement(position)
            });
            on(cx, window, |window, cx| {
                open(window, cx);
                let (gap, off_centre) = placement(window, position);
                assert_eq!(gap, height, "{size:?} {position:?}");
                assert_eq!(off_centre, px(0.), "{size:?} {position:?}");

                // The arrow's box is the bounds of the rotated square: twice
                // the arrow's height each way, centred on the surface's
                // padding edge, one stroke inside its border box.
                let surface = bounds_of(window, part::SURFACE);
                let arrow = bounds_of(window, part::ARROW);
                let stroke = cx.fluent().stroke.thin;
                assert_eq!(arrow.size.width, height * 2., "{size:?} {position:?}");
                assert_eq!(arrow.size.height, height * 2., "{size:?} {position:?}");
                let (centre, edge) = match position {
                    SurfacePlacement::Above => (arrow.center().y, surface.bottom() - stroke),
                    SurfacePlacement::Below => (arrow.center().y, surface.top() + stroke),
                    SurfacePlacement::Before => (arrow.center().x, surface.right() - stroke),
                    SurfacePlacement::After => (arrow.center().x, surface.left() + stroke),
                };
                assert_eq!(centre, edge, "{size:?} {position:?}");
                let trigger = bounds_of(window, "trigger");
                match position {
                    SurfacePlacement::Above | SurfacePlacement::Below => {
                        assert_eq!(
                            arrow.center().x,
                            trigger.center().x,
                            "{size:?} {position:?}"
                        )
                    }
                    SurfacePlacement::Before | SurfacePlacement::After => {
                        assert_eq!(
                            arrow.center().y,
                            trigger.center().y,
                            "{size:?} {position:?}"
                        )
                    }
                }
            });
        }
    }
}

#[gpui_kit::test]
fn the_size_is_the_padding_around_the_content(cx: &mut TestAppContext) {
    for (size, padding) in [
        (FluentSize::Small, px(12.)),
        (FluentSize::Medium, px(16.)),
        (FluentSize::Large, px(20.)),
    ] {
        let (window, _) = mount_popover(cx, move |popover| popover.with_size(size));
        on(cx, window, |window, cx| {
            open(window, cx);
            let surface = bounds_of(window, part::SURFACE);
            let content = bounds_of(window, "body");
            let inset = padding + cx.fluent().stroke.thin;
            assert_eq!(content.left() - surface.left(), inset, "{size:?}");
            assert_eq!(content.top() - surface.top(), inset, "{size:?}");
            assert_eq!(surface.right() - content.right(), inset, "{size:?}");
            assert_eq!(surface.bottom() - content.bottom(), inset, "{size:?}");
        });
    }
}

// --- motion ----------------------------------------------------------------

#[gpui_kit::test]
fn the_surface_slides_into_place_and_under_reduced_motion_is_simply_there(cx: &mut TestAppContext) {
    let (window, _) = mount_popover(cx, unchanged);
    let settled = on(cx, window, |window, cx| {
        open(window, cx);
        let settled = bounds_of(window, part::SURFACE);
        window.click("trigger", cx);
        window.render_frame(cx);
        assert!(!is_open(window));
        settled
    });

    cx.update(|cx| cx.set_reduce_motion(false));
    on(cx, window, |window, cx| {
        open(window, cx);
        // The first frame of the entrance: 10px nearer the trigger, which is
        // below a surface that opens above it.
        let first = bounds_of(window, part::SURFACE);
        assert_eq!(first.top() - settled.top(), px(10.));
        assert_eq!(first.left(), settled.left());
    });
    cx.executor().advance_clock(Duration::from_millis(400));
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        assert_eq!(bounds_of(window, part::SURFACE), settled);
    });
}

// --- builders --------------------------------------------------------------

#[gpui_kit::test]
fn the_builders_can_be_read_back(_: &mut TestAppContext) {
    let popover = Popover::new("popover");
    assert_eq!(popover.appearance(), PopoverAppearance::Default);
    assert_eq!(popover.placement(), SurfacePlacement::Above);
    assert!(!popover.has_arrow());
    assert!(!popover.is_focus_trapped());

    let popover = Popover::new("popover")
        .brand()
        .with_placement(SurfacePlacement::After)
        .with_arrow(true)
        .trap_focus(true);
    assert_eq!(popover.appearance(), PopoverAppearance::Brand);
    assert_eq!(popover.placement(), SurfacePlacement::After);
    assert!(popover.has_arrow());
    assert!(popover.is_focus_trapped());
    assert_eq!(
        Popover::new("popover").inverted().appearance(),
        PopoverAppearance::Inverted
    );
}

#[gpui_kit::test]
fn the_trigger_keeps_its_own_width_in_a_wider_box(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, move |_, _| {
        vec![
            div()
                .w_full()
                .pt(px(140.))
                .pl(px(240.))
                .child(
                    Popover::new("popover")
                        .trigger(Button::new("trigger").label("Trigger"))
                        .default_open(true)
                        .child(div().w(px(120.)).h(px(40.))),
                )
                .into_any_element(),
        ]
    });
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
        // The box is the window's width; the button is its own 96px.
        let trigger = bounds_of(window, "trigger");
        assert_eq!(trigger.size.width, px(96.));
        // And the surface is centred on the button, not on the box.
        let surface = bounds_of(window, part::SURFACE);
        assert_eq!(surface.center().x, trigger.center().x);
    });
}

#[gpui_kit::test]
fn rtl_mirrors_before_and_after_popover_surface_and_arrow(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::base::LayoutDirection::set_global(gpui_kit::base::LayoutDirection::Rtl, cx)
    });
    for (asked, physical) in [
        (SurfacePlacement::Before, SurfacePlacement::After),
        (SurfacePlacement::After, SurfacePlacement::Before),
    ] {
        let (window, _) = mount_popover(cx, move |popover| {
            popover.with_arrow(true).with_placement(asked)
        });
        on(cx, window, |window, cx| {
            open(window, cx);
            let (gap, off_centre) = placement(window, physical);
            assert_eq!(
                gap,
                px(8.),
                "RTL {asked:?} should open on the {physical:?} side"
            );
            assert_eq!(off_centre, px(0.), "RTL {asked:?}");

            let surface = bounds_of(window, part::SURFACE);
            let arrow = bounds_of(window, part::ARROW);
            let stroke = cx.fluent().stroke.thin;
            let (centre, edge) = match physical {
                SurfacePlacement::After => (arrow.center().x, surface.left() + stroke),
                SurfacePlacement::Before => (arrow.center().x, surface.right() - stroke),
                _ => unreachable!(),
            };
            assert_eq!(
                centre, edge,
                "RTL {asked:?} arrow should sit on the edge facing the trigger"
            );
        });
    }
}

// Opening moves focus into the surface, and closing gives it back, with a
// focused accessible trigger and a screen reader attached: one claim a frame.
#[gpui_kit::test]
fn opening_and_closing_under_a11y_claims_focus_once(cx: &mut TestAppContext) {
    let (window, _) = mount_popover(cx, unchanged);
    let _ = announced(cx, window);
    on(cx, window, |window, cx| {
        window.press("tab", cx);
        window.press("tab", cx);
        assert!(is_focused(window, "trigger"));
        common::assert_accessible_focus(window);
        open(window, cx);
    });
    on(cx, window, |window, cx| {
        window.draw(cx).clear(cx);
    });
    on(cx, window, |window, cx| {
        window.press("escape", cx);
        window.draw(cx).clear(cx);
        assert!(!is_open(window));
    });
    cx.run_until_parked();
}

/// A popup opened from inside a popover is drawn outside its bounds, and is
/// part of it all the same.
mod popups_inside {
    use super::*;
    use fluent_components::{
        AutoSuggestBox, AutoSuggestBoxState, Combobox, ComboboxState, CommandPalette,
        CommandPaletteEvent, CommandPaletteState, ContextMenu, DatePicker, DatePickerState,
        Dropdown, DropdownState, FontPicker, FontPickerState, ListboxOption, Menu, MenuItem,
        MenuList, PaletteGroup, PaletteItem, Select, SplitButton, TagPicker, TagPickerOption,
        TagPickerState, datepicker, dropdown, menu,
    };
    use gpui_kit::base::GlobalState;
    use gpui_kit::{
        AnyElement, AppContext as _, Context, Entity, InputEvent as _, MouseDownEvent, Point,
        Render, Subscription,
    };

    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Kind {
        Menu,
        SplitButton,
        ContextMenu,
        Dropdown,
        Combobox,
        Select,
        AutoSuggestBox,
        TagPicker,
        FontPicker,
        DatePicker,
    }

    use Kind as K;

    const MENUS: [Kind; 3] = [K::Menu, K::SplitButton, K::ContextMenu];
    const LISTS: [Kind; 6] = [
        K::Dropdown,
        K::Combobox,
        K::Select,
        K::AutoSuggestBox,
        K::TagPicker,
        K::FontPicker,
    ];

    /// What was chosen and what the popover asked for, in order.
    type Log = Rc<RefCell<Vec<String>>>;

    /// A point of the page outside everything.
    const ELSEWHERE: Point<Pixels> = point(px(620.), px(20.));

    fn commands(log: &Log) -> MenuList {
        let say = |what: &'static str| {
            let log = log.clone();
            move |_: &_, _: &mut Window, _: &mut App| log.borrow_mut().push(what.into())
        };
        MenuList::new()
            .entry(MenuItem::new("first", "First").on_click(say("first")))
            .entry(MenuItem::new("disabled", "Disabled").disabled(true))
            .entry(
                MenuItem::new("more", "More").submenu(
                    MenuList::new()
                        .entry(MenuItem::new("inner", "Inner").on_click(say("inner")))
                        .entry(MenuItem::new("inner-disabled", "Inner disabled").disabled(true)),
                ),
            )
            .entry(MenuItem::new("last", "Last").on_click(say("last")))
    }

    fn id(at: usize) -> String {
        format!("o{at}")
    }

    fn options() -> impl Iterator<Item = ListboxOption> {
        (0..4).map(|at| ListboxOption::new(id(at), format!("{at}. option")))
    }

    impl Kind {
        fn build(self, log: &Log, window: &mut Window, cx: &mut App) -> AnyElement {
            let list = commands(log);
            let log = log.clone();
            match self {
                K::Menu => Menu::new("control")
                    .trigger(Button::new("opener").label("Open"))
                    .list(list)
                    .into_any_element(),
                K::SplitButton => Menu::new("control")
                    .trigger(SplitButton::new("opener").label("Open"))
                    .list(list)
                    .into_any_element(),
                K::ContextMenu => ContextMenu::new("control")
                    .target(Button::new("opener").label("Open"))
                    .list(list)
                    .into_any_element(),
                K::Dropdown => {
                    let state = window.use_keyed_state("state", cx, DropdownState::new);
                    Dropdown::new("opener", &state)
                        .options(options())
                        .on_change(move |values, _, _| log.borrow_mut().push(values.join(" ")))
                        .into_any_element()
                }
                K::Combobox => {
                    let state = window.use_keyed_state("state", cx, ComboboxState::new);
                    Combobox::new("opener", &state)
                        .options(options())
                        .on_change(move |values, _, _| log.borrow_mut().push(values.join(" ")))
                        .into_any_element()
                }
                K::Select => {
                    let state = window.use_keyed_state("state", cx, DropdownState::new);
                    Select::new("opener", &state)
                        .options(options())
                        .on_change(move |value, _, _| log.borrow_mut().push(value.to_string()))
                        .into_any_element()
                }
                K::AutoSuggestBox => {
                    let state = window.use_keyed_state("state", cx, AutoSuggestBoxState::new);
                    AutoSuggestBox::new("opener", &state)
                        .suggestions(options())
                        .on_suggestion_chosen(move |option, _, _| {
                            log.borrow_mut().push(option.value().to_string());
                        })
                        .into_any_element()
                }
                K::TagPicker => {
                    let state = window.use_keyed_state("state", cx, TagPickerState::new);
                    TagPicker::new("opener", &state)
                        .options(
                            (0..4).map(|at| TagPickerOption::new(id(at), format!("{at}. option"))),
                        )
                        .on_change(move |values, _, _| log.borrow_mut().push(values.join(" ")))
                        .into_any_element()
                }
                K::FontPicker => {
                    let state = window.use_keyed_state("state", cx, FontPickerState::new);
                    FontPicker::new("opener", &state)
                        .families((0..4).map(id))
                        .on_change(move |family, _, _| log.borrow_mut().push(family.to_string()))
                        .into_any_element()
                }
                K::DatePicker => {
                    let state = window.use_keyed_state("state", cx, DatePickerState::new);
                    DatePicker::new("opener", &state)
                        .on_change(move |_, _, _| log.borrow_mut().push("date".into()))
                        .into_any_element()
                }
            }
        }

        fn popup(self) -> &'static str {
            match self {
                K::Menu | K::SplitButton | K::ContextMenu => menu::part::SURFACE,
                K::DatePicker => datepicker::part::POPUP,
                _ => dropdown::part::LISTBOX,
            }
        }

        /// The popover with the control in it.
        fn popover(self, log: &Log, window: &mut Window, cx: &mut App) -> Popover {
            let asked = log.clone();
            Popover::new("popover")
                .trigger(Button::new("trigger").label("Trigger"))
                .with_placement(SurfacePlacement::Below)
                .default_open(true)
                .on_open_change(move |open, _, _| {
                    asked.borrow_mut().push(format!("popover {open}"));
                })
                .child(self.build(log, window, cx))
        }

        /// Mounts the popover and opens the popup of the control in it.
        fn open(self, cx: &mut TestAppContext) -> (AnyWindowHandle, Log) {
            let log = Log::default();
            let window = mount(cx, SMALL_WINDOW, {
                let log = log.clone();
                move |window, cx| vec![self.popover(&log, window, cx).into_any_element()]
            });
            self.open_in(window, cx);
            (window, log)
        }

        fn open_in(self, window: AnyWindowHandle, cx: &mut TestAppContext) {
            cx.update(|cx| cx.set_reduce_motion(true));
            on(cx, window, |window, _| window.activate_window());
            cx.run_until_parked();
            on(cx, window, |window, cx| window.render_frame(cx));
            match self {
                K::SplitButton => {
                    // The menu half is at the end.
                    let at = on(cx, window, |window, _| {
                        bounds_of(window, "opener").bottom_right() - point(px(8.), px(8.))
                    });
                    press(cx, window, at, MouseButton::Left);
                }
                K::ContextMenu => press_on(cx, window, "opener", MouseButton::Right),
                K::DatePicker => {
                    press_on(cx, window, datepicker::part::ICON, MouseButton::Left);
                }
                _ => press_on(cx, window, "opener", MouseButton::Left),
            }
            if !on(cx, window, |window, _| self.is_shown(window)) {
                on(cx, window, |window, cx| window.press("down", cx));
                settle(cx, window);
            }
            on(cx, window, |window, _| {
                assert!(is_open(window), "{self:?}: the popover is open");
                assert!(self.is_shown(window), "{self:?}: the popup is open");
            });
        }

        fn is_shown(self, window: &Window) -> bool {
            window.try_find(self.popup()).is_some()
        }
    }

    fn settle(cx: &mut TestAppContext, window: AnyWindowHandle) {
        cx.run_until_parked();
        for _ in 0..2 {
            on(cx, window, |window, cx| window.render_frame(cx));
        }
    }

    /// A press with the frames in between that a person's press has.
    fn press(
        cx: &mut TestAppContext,
        window: AnyWindowHandle,
        at: Point<Pixels>,
        button: MouseButton,
    ) {
        on(cx, window, |window, cx| window.pointer_move(at, None, cx));
        settle(cx, window);
        // `pointer_down` draws a frame before what the press defers runs, which
        // no platform does.
        let down = MouseDownEvent {
            button,
            position: at,
            click_count: 1,
            ..Default::default()
        };
        on(cx, window, |window, cx| {
            window.dispatch_event(down.to_platform_input(), cx);
        });
        settle(cx, window);
        on(cx, window, |window, cx| window.pointer_up(at, button, cx));
        settle(cx, window);
    }

    fn press_on(
        cx: &mut TestAppContext,
        window: AnyWindowHandle,
        id: impl Into<gpui_kit::ElementId>,
        button: MouseButton,
    ) {
        let id = id.into();
        let at = on(cx, window, |window, _| bounds_of(window, id).center());
        press(cx, window, at, button);
    }

    /// Presses `id`, which is not over the popover's own surface.
    fn press_outside_the_surface(
        cx: &mut TestAppContext,
        window: AnyWindowHandle,
        id: impl Into<gpui_kit::ElementId>,
    ) {
        let id = id.into();
        let at = on(cx, window, |window, _| {
            let at = bounds_of(window, id.clone()).center();
            assert!(!bounds_of(window, part::SURFACE).contains(&at), "{id:?}");
            at
        });
        press(cx, window, at, MouseButton::Left);
    }

    #[gpui_kit::test]
    fn a_press_on_any_item_of_a_menu_leaves_the_popover_open(cx: &mut TestAppContext) {
        for kind in MENUS {
            let (window, log) = kind.open(cx);
            // Nothing happens on a disabled item, and "More" opens its menu.
            for item in ["disabled", "more", "inner-disabled"] {
                press_outside_the_surface(cx, window, item);
                on(cx, window, |window, _| {
                    assert!(is_open(window), "{kind:?}: {item} closed the popover");
                    assert!(kind.is_shown(window), "{kind:?}: {item} closed the menu");
                });
            }
            press_outside_the_surface(cx, window, "inner");
            on(cx, window, |window, _| {
                assert!(is_open(window), "{kind:?}");
                assert!(!kind.is_shown(window), "{kind:?}");
            });
            assert_eq!(*log.borrow(), ["inner"], "{kind:?}");

            // The popover closes as ever once the menu has.
            press(cx, window, ELSEWHERE, MouseButton::Left);
            on(cx, window, |window, _| {
                assert!(!is_open(window), "{kind:?}")
            });
            assert_eq!(*log.borrow(), ["inner", "popover false"], "{kind:?}");
        }
    }

    #[gpui_kit::test]
    fn a_press_in_a_list_or_a_calendar_leaves_the_popover_open(cx: &mut TestAppContext) {
        for kind in LISTS.into_iter().chain([K::DatePicker]) {
            let (window, log) = kind.open(cx);
            // Beside what can be chosen: the padding in the popup's corner.
            let corner = on(cx, window, |window, _| {
                let at = bounds_of(window, kind.popup()).bottom_left() + point(px(2.), px(-2.));
                assert!(!bounds_of(window, part::SURFACE).contains(&at), "{kind:?}");
                at
            });
            press(cx, window, corner, MouseButton::Left);
            on(cx, window, |window, _| {
                assert!(is_open(window), "{kind:?}: the popup's edge closed it");
                assert!(kind.is_shown(window), "{kind:?}");
            });
            if kind == K::DatePicker {
                continue;
            }
            press_outside_the_surface(cx, window, id(2));
            on(cx, window, |window, _| {
                assert!(is_open(window), "{kind:?}: an option closed it");
            });
            assert_eq!(*log.borrow(), [id(2)], "{kind:?}");
        }
    }

    // A primary press outside both is the popup's alone, as over a page. One
    // that passes through closes both.
    #[gpui_kit::test]
    fn a_press_outside_both_still_closes_them(cx: &mut TestAppContext) {
        for kind in MENUS.into_iter().chain(LISTS).chain([K::DatePicker]) {
            let (window, _) = kind.open(cx);
            press(cx, window, ELSEWHERE, MouseButton::Left);
            on(cx, window, |window, _| {
                assert!(!kind.is_shown(window), "{kind:?}");
                assert!(is_open(window), "{kind:?}");
            });
            press(cx, window, ELSEWHERE, MouseButton::Left);
            on(cx, window, |window, _| {
                assert!(!is_open(window), "{kind:?}")
            });

            let (window, _) = kind.open(cx);
            press(cx, window, ELSEWHERE, MouseButton::Right);
            on(cx, window, |window, _| {
                assert!(!kind.is_shown(window), "{kind:?}");
                assert!(!is_open(window), "{kind:?}");
            });
        }
    }

    // A menu that was open before the popover is not one opened from inside it.
    #[gpui_kit::test]
    fn a_popup_from_before_the_popover_is_not_part_of_it(cx: &mut TestAppContext) {
        let shown = Rc::new(std::cell::Cell::new(false));
        let window = mount(cx, SMALL_WINDOW, {
            let shown = shown.clone();
            move |_, _| {
                vec![
                    div()
                        .pl(px(300.))
                        .child(
                            Menu::new("menu")
                                .trigger(Button::new("menu-trigger").label("Menu"))
                                .default_open(true)
                                .list(commands(&Log::default())),
                        )
                        .into_any_element(),
                    Popover::new("popover")
                        .trigger(Button::new("trigger").label("Trigger"))
                        .with_placement(SurfacePlacement::Below)
                        .open(shown.get())
                        .on_open_change({
                            let shown = shown.clone();
                            move |open, _, _| shown.set(*open)
                        })
                        .child("Content")
                        .into_any_element(),
                ]
            }
        });
        cx.update(|cx| cx.set_reduce_motion(true));
        settle(cx, window);
        shown.set(true);
        for _ in 0..3 {
            settle(cx, window);
        }
        on(cx, window, |window, _| {
            assert!(is_open(window));
            assert!(window.try_find("disabled").is_some());
        });
        press_outside_the_surface(cx, window, "disabled");
        on(cx, window, |window, _| assert!(!is_open(window)));
    }

    /// A window whose view is the popover itself, with no root of ours.
    struct Rootless {
        log: Log,
    }

    impl Render for Rootless {
        fn render(
            &mut self,
            window: &mut Window,
            cx: &mut Context<Self>,
        ) -> impl gpui_kit::IntoElement {
            K::Menu.popover(&self.log, window, cx)
        }
    }

    #[gpui_kit::test]
    fn a_window_without_our_root_keeps_the_popover_too(cx: &mut TestAppContext) {
        cx.update(fluent_components::init);
        let log = Log::default();
        let window: AnyWindowHandle = cx
            .open_window(SMALL_WINDOW, |_, _| Rootless { log: log.clone() })
            .into();
        K::Menu.open_in(window, cx);
        for item in ["disabled", "more"] {
            press_outside_the_surface(cx, window, item);
            on(cx, window, |window, _| assert!(is_open(window), "{item}"));
        }
        press(cx, window, ELSEWHERE, MouseButton::Left);
        on(cx, window, |window, _| assert!(!K::Menu.is_shown(window)));
        assert!(log.borrow().iter().all(|entry| entry == "popover false"));
    }

    // A text field's own context menu steps aside for an open popup, and must
    // not after the popup has gone.
    #[gpui_kit::test]
    fn a_closed_popup_leaves_nothing_open_behind(cx: &mut TestAppContext) {
        for kind in MENUS.into_iter().chain(LISTS).chain([K::DatePicker]) {
            let (window, _) = kind.open(cx);
            press(cx, window, ELSEWHERE, MouseButton::Left);
            press(cx, window, ELSEWHERE, MouseButton::Left);
            cx.update(|cx| {
                assert!(!GlobalState::is_in_deferred_context(cx), "{kind:?}");
            });
            on(cx, window, |window, _| window.remove_window());
        }
    }

    // Escape closes the innermost of them, and focus goes back a step at a time.
    #[gpui_kit::test]
    fn escape_closes_one_at_a_time(cx: &mut TestAppContext) {
        for kind in MENUS.into_iter().chain(LISTS).chain([K::DatePicker]) {
            let (window, log) = kind.open(cx);
            on(cx, window, |window, cx| window.press("escape", cx));
            settle(cx, window);
            on(cx, window, |window, _| {
                assert!(!kind.is_shown(window), "{kind:?}");
                assert!(is_open(window), "{kind:?}");
            });
            assert!(log.borrow().is_empty(), "{kind:?}: {:?}", log.borrow());
            on(cx, window, |window, cx| window.press("escape", cx));
            settle(cx, window);
            on(cx, window, |window, _| {
                assert!(!is_open(window), "{kind:?}")
            });
        }
    }

    fn is_registered(cx: &mut TestAppContext) -> bool {
        cx.update(|cx| GlobalState::is_in_deferred_context(cx))
    }

    /// What is taken off the page while a popup is open in the popover.
    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Gone {
        Nothing,
        Control,
        Popover,
    }

    // A popup that goes without being closed keeps nothing open.
    #[gpui_kit::test]
    fn a_popup_that_is_gone_no_longer_holds_the_popover(cx: &mut TestAppContext) {
        for kind in MENUS.into_iter().chain(LISTS).chain([K::DatePicker]) {
            for what in [Gone::Control, Gone::Popover, Gone::Nothing] {
                let gone = Rc::new(std::cell::Cell::new(Gone::Nothing));
                let log = Log::default();
                let window = mount(cx, SMALL_WINDOW, {
                    let (gone, log) = (gone.clone(), log.clone());
                    move |window, cx| {
                        if gone.get() == Gone::Popover {
                            return Vec::new();
                        }
                        let control =
                            (gone.get() == Gone::Nothing).then(|| kind.build(&log, window, cx));
                        vec![
                            Popover::new("popover")
                                .trigger(Button::new("trigger").label("Trigger"))
                                .with_placement(SurfacePlacement::Below)
                                .default_open(true)
                                .child(div().w(px(40.)).h(px(20.)))
                                .children(control)
                                .into_any_element(),
                        ]
                    }
                });
                kind.open_in(window, cx);
                assert!(is_registered(cx), "{kind:?}");
                gone.set(what);
                settle(cx, window);
                match what {
                    Gone::Control => {
                        on(cx, window, |window, _| {
                            assert!(!kind.is_shown(window), "{kind:?}");
                            assert!(is_open(window), "{kind:?}");
                        });
                        press(cx, window, ELSEWHERE, MouseButton::Left);
                        on(cx, window, |window, _| {
                            assert!(!is_open(window), "{kind:?}")
                        });
                    }
                    Gone::Popover => {}
                    Gone::Nothing => on(cx, window, |window, _| window.remove_window()),
                }
                cx.run_until_parked();
                assert!(!is_registered(cx), "{kind:?}, gone: {what:?}");
                if what != Gone::Nothing {
                    on(cx, window, |window, _| window.remove_window());
                    cx.run_until_parked();
                }
            }
        }
    }

    // A menu in a popover in a popover belongs to both.
    #[gpui_kit::test]
    fn a_press_in_a_menu_leaves_every_popover_around_it_open(cx: &mut TestAppContext) {
        for button in [MouseButton::Left, MouseButton::Right] {
            let log = Log::default();
            let window = mount(cx, SMALL_WINDOW, {
                let log = log.clone();
                move |window, cx| {
                    vec![
                        Popover::new("outer")
                            .trigger(Button::new("outer-trigger").label("Outer"))
                            .with_placement(SurfacePlacement::Below)
                            .default_open(true)
                            .child(div().id("in-outer").test_support().w(px(40.)).h(px(20.)))
                            .child(
                                Popover::new("inner")
                                    .trigger(Button::new("inner-trigger").label("Inner"))
                                    .with_placement(SurfacePlacement::Below)
                                    .child(
                                        div().id("in-inner").test_support().w(px(40.)).h(px(20.)),
                                    )
                                    .child(K::Menu.build(&log, window, cx)),
                            )
                            .into_any_element(),
                    ]
                }
            });
            cx.update(|cx| cx.set_reduce_motion(true));
            settle(cx, window);
            press_on(cx, window, "inner-trigger", MouseButton::Left);
            press_on(cx, window, "opener", MouseButton::Left);
            let shown = |cx: &mut TestAppContext| {
                on(cx, window, |window, _| {
                    ["in-outer", "in-inner", "disabled"].map(|id| window.try_find(id).is_some())
                })
            };
            assert_eq!(shown(cx), [true; 3]);
            for item in ["disabled", "more", "inner-disabled"] {
                press_on(cx, window, item, MouseButton::Left);
                assert_eq!(shown(cx), [true; 3], "{item}");
            }
            // In the inner popover, outside its menu: the menu alone closes.
            press_on(cx, window, "in-inner", button);
            assert_eq!(shown(cx), [true, true, false], "{button:?}");
            press_on(cx, window, "opener", MouseButton::Left);
            assert_eq!(shown(cx), [true; 3]);
            for left in [[true, true, false], [true, false, false], [false; 3]] {
                on(cx, window, |window, cx| window.press("escape", cx));
                settle(cx, window);
                assert_eq!(shown(cx), left, "escape");
            }
            assert!(!is_registered(cx));
        }
    }

    /// A command palette, once its state is there, and what it said.
    struct Palette {
        state: Entity<CommandPaletteState>,
        events: Rc<RefCell<Vec<CommandPaletteEvent>>>,
        _subscription: Subscription,
    }

    type PaletteSlot = Rc<RefCell<Option<Entity<CommandPaletteState>>>>;

    fn draw_palette(slot: &PaletteSlot) -> Option<AnyElement> {
        let state = slot.borrow();
        Some(CommandPalette::new("palette", state.as_ref()?).into_any_element())
    }

    impl Palette {
        fn new(cx: &mut TestAppContext, window: AnyWindowHandle, slot: &PaletteSlot) -> Self {
            on(cx, window, |window, cx| {
                let state = cx.new(|cx| CommandPaletteState::new(window, cx));
                let events = Rc::new(RefCell::new(Vec::new()));
                let subscription = window.subscribe(&state, cx, {
                    let events = events.clone();
                    move |_, event: &CommandPaletteEvent, _, _| {
                        events.borrow_mut().push(event.clone());
                    }
                });
                state.update(cx, |state, cx| {
                    state.set_results(
                        [PaletteGroup::new("Commands")
                            .item(PaletteItem::new("off", "Off").disabled(true))
                            .item(PaletteItem::new("command", "Command"))],
                        cx,
                    );
                });
                *slot.borrow_mut() = Some(state.clone());
                Self {
                    state,
                    events,
                    _subscription: subscription,
                }
            })
        }

        fn open(&self, cx: &mut TestAppContext, window: AnyWindowHandle) {
            on(cx, window, |window, cx| {
                self.state.update(cx, |state, cx| state.open(window, cx));
            });
            settle(cx, window);
        }

        fn is_open(&self, cx: &mut TestAppContext) -> bool {
            cx.update(|cx| self.state.read(cx).is_open())
        }
    }

    // The palette may be drawn in the popover, and goes when that closes: a
    // command in it could not be clicked.
    #[gpui_kit::test]
    fn a_command_palette_opened_from_a_popover_is_part_of_it(cx: &mut TestAppContext) {
        for inside in [true, false] {
            let slot = PaletteSlot::default();
            let window = mount(cx, SMALL_WINDOW, {
                let slot = slot.clone();
                move |_, _| {
                    let popover = Popover::new("popover")
                        .trigger(Button::new("trigger").label("Trigger"))
                        .with_placement(SurfacePlacement::Below)
                        .default_open(true)
                        .child(div().w(px(40.)).h(px(20.)))
                        .children(inside.then(|| draw_palette(&slot)).flatten());
                    std::iter::once(popover.into_any_element())
                        .chain((!inside).then(|| draw_palette(&slot)).flatten())
                        .collect()
                }
            });
            cx.update(|cx| cx.set_reduce_motion(true));
            let palette = Palette::new(cx, window, &slot);
            let popover_is_open =
                |cx: &mut TestAppContext| on(cx, window, |window, _| is_open(window));

            palette.open(cx, window);
            press_on(cx, window, "off", MouseButton::Left);
            assert!(palette.is_open(cx) && popover_is_open(cx), "{inside}");
            press_on(cx, window, "command", MouseButton::Left);
            assert!(!palette.is_open(cx) && popover_is_open(cx), "{inside}");
            assert!(
                palette
                    .events
                    .borrow()
                    .contains(&CommandPaletteEvent::Run("command".into())),
                "{inside}"
            );

            // Escape and a press outside close the palette before the popover.
            palette.open(cx, window);
            on(cx, window, |window, cx| window.press("escape", cx));
            settle(cx, window);
            assert!(!palette.is_open(cx) && popover_is_open(cx), "{inside}");
            palette.open(cx, window);
            // Beside the palette, which is up to 620px.
            let beside = point(px(632.), px(200.));
            press(cx, window, beside, MouseButton::Left);
            assert!(!palette.is_open(cx) && popover_is_open(cx), "{inside}");
            press(cx, window, beside, MouseButton::Left);
            assert!(!popover_is_open(cx), "{inside}");
            assert!(!is_registered(cx), "{inside}");
            on(cx, window, |window, _| window.remove_window());
        }
    }

    // Base leaves out the context menu of the palette's field while a popup is
    // open. The palette alone is not to count as one, and neither is the menu
    // it was opened from.
    #[gpui_kit::test]
    fn a_command_palette_alone_keeps_the_context_menu_of_its_field(cx: &mut TestAppContext) {
        let slot = PaletteSlot::default();
        let shown = Rc::new(std::cell::Cell::new(false));
        let window = mount(cx, SMALL_WINDOW, {
            let (slot, shown) = (slot.clone(), shown.clone());
            move |_, _| {
                let opener = slot.clone();
                let menu =
                    Menu::new("control")
                        .trigger(Button::new("opener").label("Open"))
                        .list(MenuList::new().entry(
                            MenuItem::new("commands", "Commands").on_click(move |_, window, cx| {
                                if let Some(state) = opener.borrow().clone() {
                                    state.update(cx, |state, cx| state.open(window, cx));
                                }
                            }),
                        ));
                let popover = Popover::new("popover")
                    .trigger(Button::new("trigger").label("Trigger"))
                    .open(shown.get())
                    .child("Content");
                [menu.into_any_element(), popover.into_any_element()]
                    .into_iter()
                    .chain(draw_palette(&slot))
                    .collect()
            }
        });
        cx.update(|cx| cx.set_reduce_motion(true));
        let palette = Palette::new(cx, window, &slot);
        settle(cx, window);
        press_on(cx, window, "opener", MouseButton::Left);
        on(cx, window, |window, cx| {
            assert!(window.try_find("commands").is_some());
            window.click("commands", cx);
            // The first frame that has the palette, drawn while the one before
            // it still has the menu.
            assert!(window.try_find("palette").is_some());
            assert!(!GlobalState::is_in_deferred_context(cx));
        });
        assert!(palette.is_open(cx));

        // Nor does it after a popover that was open too.
        shown.set(true);
        settle(cx, window);
        assert!(is_registered(cx));
        shown.set(false);
        settle(cx, window);
        assert!(palette.is_open(cx));
        assert!(!is_registered(cx));
    }
}

#[gpui_kit::test]
fn a_long_label_in_a_popovers_button_shrinks_in_a_narrow_row(cx: &mut TestAppContext) {
    use fluent_components::button::part as button_part;
    use gpui_kit::base::{LayoutDirection, LogicalStyledExt as _};
    use gpui_kit::size;

    const EMAIL: &str = "a.very.long.name@example.com";
    for direction in [LayoutDirection::Ltr, LayoutDirection::Rtl] {
        for control in [FluentSize::Small, FluentSize::Medium] {
            cx.update(|cx| direction.set_global(cx));
            let measure = |cx: &mut TestAppContext, wrapped: bool| {
                let window = mount(cx, size(px(320.), px(240.)), move |_, cx| {
                    let button = Button::new("name")
                        .with_size(control)
                        .max_w_full()
                        .label(EMAIL);
                    let item = if wrapped {
                        Popover::new("account")
                            .trigger(button)
                            .child("Details")
                            .into_any_element()
                    } else {
                        button.into_any_element()
                    };
                    vec![
                        div()
                            .id("row")
                            .test_support()
                            .w(px(200.))
                            .flex_row_dir(cx)
                            .child(item)
                            .into_any_element(),
                    ]
                });
                on(cx, window, |window, cx| {
                    window.render_frame(cx);
                    (
                        bounds_of(window, "row"),
                        bounds_of(window, "name"),
                        bounds_of(window, button_part::LABEL),
                    )
                })
            };
            let (row, btn, label) = measure(cx, true);
            let (_, bare_btn, bare_label) = measure(cx, false);
            assert_eq!(btn.size, bare_btn.size, "{direction:?} {control:?}");
            assert_eq!(label.size, bare_label.size, "{direction:?} {control:?}");
            assert!(btn.size.width <= row.size.width + px(0.5));
        }
    }
    cx.update(|cx| LayoutDirection::Ltr.set_global(cx));
}

#[gpui_kit::test]
fn a_narrow_row_keeps_popover_trigger_disjoint_from_siblings_and_preserves_margins(
    cx: &mut TestAppContext,
) {
    use gpui_kit::size;

    const EMAIL: &str = "a.very.long.name@example.com";
    let measure = |cx: &mut TestAppContext, wrapped: bool| {
        let window = mount(cx, size(px(400.), px(240.)), move |_, _| {
            let tight = Button::new("tight").max_w_full().label(EMAIL);
            let margined = Button::new("margined")
                .max_w(px(120.))
                .mx(px(10.))
                .label("Medium label");
            let (first, second) = if wrapped {
                (
                    Popover::new("p-tight")
                        .trigger(tight)
                        .child("Body")
                        .into_any_element(),
                    Popover::new("p-margin")
                        .trigger(margined)
                        .child("Body")
                        .into_any_element(),
                )
            } else {
                (tight.into_any_element(), margined.into_any_element())
            };
            vec![
                div()
                    .w(px(120.))
                    .flex()
                    .child(first)
                    .child(
                        div()
                            .id("side")
                            .test_support()
                            .flex_none()
                            .w(px(40.))
                            .h(px(32.)),
                    )
                    .into_any_element(),
                div().w(px(360.)).flex().child(second).into_any_element(),
            ]
        });
        on(cx, window, |window, cx| {
            window.render_frame(cx);
            (
                bounds_of(window, "tight"),
                bounds_of(window, "side"),
                bounds_of(window, "margined"),
            )
        })
    };
    let (bare_tight, bare_side, bare_margined) = measure(cx, false);
    let (wrap_tight, wrap_side, wrap_margined) = measure(cx, true);
    assert!(
        !wrap_tight.intersects(&wrap_side),
        "wrapped popover trigger {wrap_tight:?} must not overlap sibling {wrap_side:?}"
    );
    assert_eq!(wrap_tight.size, bare_tight.size);
    assert_eq!(wrap_side.left(), bare_side.left());
    assert_eq!(wrap_margined.size, bare_margined.size);
}
