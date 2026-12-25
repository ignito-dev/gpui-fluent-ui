//! UI integration tests for [`fluent_components::Tooltip`].
//!
//! The waiting before a tooltip shows, the grace period after the pointer
//! leaves and the layout against the trigger are Base's; the tests here go
//! through them as a user does. Showing on keyboard focus, hiding on Escape,
//! what the text is to its trigger and the bubble's geometry are the styled
//! layer's own.

mod common;

use std::{cell::RefCell, rc::Rc, time::Duration};

use common::{SMALL_WINDOW, announced, bounds_of, mount, on};
use fluent_assets::IconName;
use fluent_components::tooltip::part;
use fluent_components::{
    Button, FluentSize, Sizable as _, SurfacePlacement, Text, Tooltip, TooltipAppearance,
    TooltipRelationship,
};
use fluent_theme::{ActiveFluentTheme as _, FluentTheme};
use gpui_kit::base::{
    LayoutDirection, LogicalStyledExt as _, TestSupportExt as _, TooltipDefaults,
};
use gpui_kit::test::{TestEventExt as _, TestWindowExt as _};
use gpui_kit::{
    AnyElement, AnyWindowHandle, Bounds, InteractiveElement as _, IntoElement, ParentElement as _,
    Pixels, Role, StatefulInteractiveElement as _, Styled as _, TestAppContext, VisualTestContext,
    Window, div, point, px, size,
};

/// What the tooltip asked for, in order.
type Asked = Rc<RefCell<Vec<bool>>>;

const TEXT: &str = "Tooltip text";

/// Mounts a tooltip (`"tooltip"`) about a button (`"trigger"`) in the middle
/// of the window, where a bubble has room on every side, under another
/// button (`"other"`). The box the tooltip is in is as wide as the window,
/// which is wider than the trigger.
fn mount_tooltip(
    cx: &mut TestAppContext,
    configure: impl Fn(Tooltip) -> Tooltip + 'static,
) -> (AnyWindowHandle, Asked) {
    let asked: Asked = Rc::default();
    let window = mount(cx, SMALL_WINDOW, {
        let asked = asked.clone();
        move |_, _| {
            let asked = asked.clone();
            vec![
                Button::new("other").label("Other").into_any_element(),
                div()
                    .w_full()
                    .pt(px(140.))
                    .pl(px(240.))
                    .child(configure(
                        Tooltip::new("tooltip", TEXT)
                            .trigger(Button::new("trigger").label("Trigger"))
                            .on_visible_change(move |visible, _, _| {
                                asked.borrow_mut().push(*visible)
                            }),
                    ))
                    .into_any_element(),
            ]
        }
    });
    // A window the keyboard is in is the active one, and only an active
    // window hears where its focus goes.
    on(cx, window, |window, _| window.activate_window());
    cx.run_until_parked();
    (window, asked)
}

fn unchanged(tooltip: Tooltip) -> Tooltip {
    tooltip
}

fn is_shown(window: &Window) -> bool {
    window.try_find(part::SURFACE).is_some()
}

/// Lets `duration` pass and draws the frame that follows.
fn wait(cx: &mut TestAppContext, window: AnyWindowHandle, duration: Duration) {
    cx.executor().advance_clock(duration);
    cx.run_until_parked();
    on(cx, window, |window, cx| window.render_frame(cx));
}

fn show_delay(cx: &mut TestAppContext) -> Duration {
    cx.update(|cx| TooltipDefaults::global(cx).show_delay())
}

fn grace_period(cx: &mut TestAppContext) -> Duration {
    cx.update(|cx| TooltipDefaults::global(cx).grace_period())
}

/// Moves the keyboard focus to the trigger: the second tab stop of the page.
fn focus_trigger(cx: &mut TestAppContext, window: AnyWindowHandle) {
    on(cx, window, |window, cx| {
        window.press("tab", cx);
        window.press("tab", cx);
        assert_eq!(window.find("trigger").focused(), Some(true));
        window.render_frame(cx);
    });
}

// --- the pointer -----------------------------------------------------------

#[gpui_kit::test]
fn a_tooltip_shows_once_the_pointer_has_rested_on_its_trigger(cx: &mut TestAppContext) {
    let (window, asked) = mount_tooltip(cx, unchanged);
    on(cx, window, |window, cx| {
        assert!(!is_shown(window));
        window.hover("trigger", cx);
        window.render_frame(cx);
        // Asked for at once, shown only after Base's delay.
        assert!(!is_shown(window));
    });
    assert_eq!(*asked.borrow(), [true]);

    let delay = show_delay(cx);
    wait(cx, window, delay - Duration::from_millis(1));
    on(cx, window, |window, _| assert!(!is_shown(window)));
    wait(cx, window, Duration::from_millis(1));
    on(cx, window, |window, _| assert!(is_shown(window)));
}

#[gpui_kit::test]
fn it_goes_after_the_grace_period_once_the_pointer_has_left(cx: &mut TestAppContext) {
    let (window, asked) = mount_tooltip(cx, |tooltip| tooltip.show_delay(Duration::ZERO));
    on(cx, window, |window, cx| {
        window.hover("trigger", cx);
        window.render_frame(cx);
        assert!(is_shown(window));
        window.hover("other", cx);
        window.render_frame(cx);
        assert!(is_shown(window));
    });
    assert_eq!(*asked.borrow(), [true, false]);

    let grace = grace_period(cx);
    wait(cx, window, grace);
    on(cx, window, |window, _| assert!(!is_shown(window)));
}

#[gpui_kit::test]
fn the_pointer_beside_the_trigger_in_the_same_row_is_not_on_it(cx: &mut TestAppContext) {
    let (window, asked) = mount_tooltip(cx, |tooltip| tooltip.show_delay(Duration::ZERO));
    on(cx, window, |window, cx| {
        let trigger = bounds_of(window, "trigger");
        let row = bounds_of(window, "tooltip");
        // The tooltip's own box is the whole row.
        assert!(row.right() > trigger.right() + px(100.));
        let beside = point(trigger.right() + px(60.), trigger.center().y);
        window.pointer_move(beside, None, cx);
        window.render_frame(cx);
        assert!(!is_shown(window));
    });
    assert!(asked.borrow().is_empty());

    // And going from the trigger to beside it is leaving it.
    on(cx, window, |window, cx| {
        window.hover("trigger", cx);
        window.render_frame(cx);
        assert!(is_shown(window));
        let trigger = bounds_of(window, "trigger");
        let beside = point(trigger.right() + px(60.), trigger.center().y);
        window.pointer_move(beside, None, cx);
        window.render_frame(cx);
    });
    assert_eq!(*asked.borrow(), [true, false]);
    let grace = grace_period(cx);
    wait(cx, window, grace);
    on(cx, window, |window, _| assert!(!is_shown(window)));
}

// --- the keyboard ----------------------------------------------------------

#[gpui_kit::test]
fn keyboard_focus_on_the_trigger_shows_it_at_once_and_leaving_hides_it(cx: &mut TestAppContext) {
    let (window, asked) = mount_tooltip(cx, unchanged);
    focus_trigger(cx, window);
    on(cx, window, |window, _| assert!(is_shown(window)));
    assert_eq!(*asked.borrow(), [true]);

    on(cx, window, |window, cx| {
        window.press("shift-tab", cx);
        window.render_frame(cx);
        assert_eq!(window.find("other").focused(), Some(true));
        // No grace period: the focus has gone somewhere else.
        assert!(!is_shown(window));
    });
    assert_eq!(*asked.borrow(), [true, false]);
}

// From one trigger to the next by the keyboard, as along a toolbar or a
// title bar: the bubble is the second one's, beside it, and the first one's
// is gone.
#[gpui_kit::test]
fn the_focus_moving_to_the_next_trigger_moves_the_bubble_with_it(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        let tipped = |id: &'static str, label: &'static str, tip: &'static str| {
            Tooltip::new(format!("{id}-tip"), tip)
                .with_placement(SurfacePlacement::Below)
                .trigger(Button::new(id).label(label))
        };
        vec![
            div()
                .flex()
                .gap(px(160.))
                .pt(px(40.))
                .pl(px(40.))
                .child(tipped("first", "First", "The first one"))
                .child(tipped("second", "Second", "The second one"))
                .into_any_element(),
        ]
    });
    on(cx, window, |window, _| window.activate_window());
    cx.run_until_parked();
    let centre = |bounds: gpui_kit::Bounds<Pixels>| bounds.center().x;
    on(cx, window, |window, cx| {
        window.press("tab", cx);
        window.render_frame(cx);
        assert_eq!(window.find("first").focused(), Some(true));
        assert!(is_shown(window));
        let first = window.find("first").bounds();
        assert!((centre(bounds_of(window, part::SURFACE)) - centre(first)).abs() <= px(1.));
    });
    on(cx, window, |window, cx| {
        window.press("tab", cx);
        window.render_frame(cx);
    });
    cx.run_until_parked();
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("second").focused(), Some(true));
        assert!(is_shown(window));
        let second = window.find("second").bounds();
        // Centred under it, to the half pixel the bubble rounds to.
        assert!((centre(bounds_of(window, part::SURFACE)) - centre(second)).abs() <= px(1.));
    });
}

#[gpui_kit::test]
fn a_click_focuses_the_trigger_without_bringing_the_tooltip_up(cx: &mut TestAppContext) {
    let (window, _) = mount_tooltip(cx, unchanged);
    on(cx, window, |window, cx| {
        window.click("trigger", cx);
        window.render_frame(cx);
        assert_eq!(window.find("trigger").focused(), Some(true));
        // The pointer has not rested for the delay, and the focus did not
        // come from the keyboard.
        assert!(!is_shown(window));
    });
}

#[gpui_kit::test]
fn escape_hides_a_tooltip_the_focus_brought_up(cx: &mut TestAppContext) {
    let (window, asked) = mount_tooltip(cx, unchanged);
    focus_trigger(cx, window);
    on(cx, window, |window, cx| {
        assert!(is_shown(window));
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(!is_shown(window));
        // The focus stays where it was.
        assert_eq!(window.find("trigger").focused(), Some(true));
    });
    assert_eq!(*asked.borrow(), [true, false]);
}

#[gpui_kit::test]
fn escape_hides_a_tooltip_the_pointer_brought_up(cx: &mut TestAppContext) {
    let (window, _) = mount_tooltip(cx, |tooltip| tooltip.show_delay(Duration::ZERO));
    on(cx, window, |window, cx| {
        window.hover("trigger", cx);
        window.render_frame(cx);
        assert!(is_shown(window));
        // The focus is nowhere near the trigger.
        assert_ne!(window.find("trigger").focused(), Some(true));
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(!is_shown(window));
    });
}

// A press somewhere that takes no focus leaves the focus on the trigger, but
// its ring goes, the input being the pointer's now: a bubble left up would be
// about a control nothing shows is focused. Seen on Windows, in the gallery's
// title bar.
#[gpui_kit::test]
fn a_press_elsewhere_hides_a_tooltip_the_focus_brought_up(cx: &mut TestAppContext) {
    let (window, asked) = mount_tooltip(cx, unchanged);
    focus_trigger(cx, window);
    let elsewhere = point(px(560.), px(400.));
    on(cx, window, |window, cx| {
        assert!(is_shown(window));
        window.pointer_move(elsewhere, None, cx);
        window.pointer_down(elsewhere, gpui_kit::MouseButton::Left, cx);
        window.pointer_up(elsewhere, gpui_kit::MouseButton::Left, cx);
        window.render_frame(cx);
        assert_eq!(window.find("trigger").focused(), Some(true));
        assert!(!is_shown(window));
    });
    assert_eq!(*asked.borrow(), [true, false]);

    // A press on the trigger is not elsewhere.
    on(cx, window, |window, cx| {
        window.press("tab", cx);
        window.press("shift-tab", cx);
        window.render_frame(cx);
        assert!(is_shown(window));
        let centre = bounds_of(window, "trigger").center();
        window.pointer_move(centre, None, cx);
        window.pointer_down(centre, gpui_kit::MouseButton::Left, cx);
        window.pointer_up(centre, gpui_kit::MouseButton::Left, cx);
        window.render_frame(cx);
        assert!(is_shown(window));
    });
}

// Nor does a press anywhere ask anything of a tooltip that is not up.
#[gpui_kit::test]
fn a_press_elsewhere_asks_nothing_of_a_tooltip_that_is_not_shown(cx: &mut TestAppContext) {
    let (window, asked) = mount_tooltip(cx, unchanged);
    let elsewhere = point(px(560.), px(400.));
    on(cx, window, |window, cx| {
        window.pointer_move(elsewhere, None, cx);
        window.pointer_down(elsewhere, gpui_kit::MouseButton::Left, cx);
        window.pointer_up(elsewhere, gpui_kit::MouseButton::Left, cx);
        window.render_frame(cx);
    });
    assert!(asked.borrow().is_empty());
}

// --- held by the caller ----------------------------------------------------

#[gpui_kit::test]
fn a_tooltip_held_visible_is_shown_whatever_the_pointer_does(cx: &mut TestAppContext) {
    let (window, asked) = mount_tooltip(cx, |tooltip| tooltip.visible(true));
    on(cx, window, |window, cx| {
        // It is laid out against where its trigger was drawn.
        window.render_frame(cx);
        assert!(is_shown(window));
        window.hover("trigger", cx);
        window.hover("other", cx);
        window.render_frame(cx);
    });
    let grace = grace_period(cx);
    wait(cx, window, grace);
    on(cx, window, |window, cx| {
        assert!(is_shown(window));
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(is_shown(window));
    });
    // It still says what the pointer asked for.
    assert_eq!(*asked.borrow(), [true, false]);
}

#[gpui_kit::test]
fn a_tooltip_held_hidden_never_shows(cx: &mut TestAppContext) {
    let (window, asked) = mount_tooltip(cx, |tooltip| tooltip.visible(false));
    on(cx, window, |window, cx| {
        window.hover("trigger", cx);
        window.render_frame(cx);
    });
    let delay = show_delay(cx);
    wait(cx, window, delay);
    on(cx, window, |window, _| assert!(!is_shown(window)));
    assert_eq!(*asked.borrow(), [true]);

    focus_trigger(cx, window);
    on(cx, window, |window, _| assert!(!is_shown(window)));
}

// --- accessibility ---------------------------------------------------------

/// A trigger that takes accessibility attributes directly: a button made of
/// a `div`.
fn plain_trigger() -> impl fluent_components::TooltipTarget + 'static {
    div()
        .id("plain")
        .test_support()
        .role(Role::Button)
        .aria_label("Bold")
        .child("B")
}

fn mount_plain(cx: &mut TestAppContext, relationship: TooltipRelationship) -> AnyWindowHandle {
    mount(cx, SMALL_WINDOW, move |_, _| {
        vec![
            Tooltip::new("tooltip", TEXT)
                .with_relationship(relationship)
                .trigger(plain_trigger())
                .into_any_element(),
        ]
    })
}

#[gpui_kit::test]
fn the_text_is_the_triggers_description(cx: &mut TestAppContext) {
    let window = mount_plain(cx, TooltipRelationship::Description);
    on(cx, window, |window, _| {
        let trigger = window.find("plain");
        assert_eq!(trigger.label(), Some("Bold"));
        assert_eq!(trigger.description(), Some(TEXT));
    });

    // A `Button` takes it as its accessibility description.
    let (window, _) = mount_tooltip(cx, |tooltip| tooltip);
    on(cx, window, |window, _| {
        let trigger = window.find("trigger");
        assert_eq!(trigger.description(), Some(TEXT));
        assert_ne!(trigger.label(), Some(TEXT));
    });
}

#[gpui_kit::test]
fn or_its_name_for_a_trigger_that_has_no_other(cx: &mut TestAppContext) {
    let window = mount_plain(cx, TooltipRelationship::Label);
    on(cx, window, |window, _| {
        let trigger = window.find("plain");
        assert_eq!(trigger.label(), Some(TEXT));
        assert_eq!(trigger.description(), None);
    });

    // A `Button` takes it as its accessibility label.
    let (window, _) = mount_tooltip(cx, |tooltip| {
        tooltip.with_relationship(TooltipRelationship::Label)
    });
    on(cx, window, |window, _| {
        assert_eq!(window.find("trigger").label(), Some(TEXT));
    });
}

#[gpui_kit::test]
fn or_nothing_to_assistive_technology(cx: &mut TestAppContext) {
    let window = mount_plain(cx, TooltipRelationship::Inaccessible);
    on(cx, window, |window, _| {
        let trigger = window.find("plain");
        assert_eq!(trigger.label(), Some("Bold"));
        assert_eq!(trigger.description(), None);
    });
}

#[gpui_kit::test]
fn the_bubble_is_a_tooltip_to_assistive_technology(cx: &mut TestAppContext) {
    let (window, _) = mount_tooltip(cx, |tooltip| tooltip.visible(true));
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        assert!(is_shown(window));
    });
    // The node with the role is Base's, inside the bubble.
    assert_eq!(roles_in_tree(cx, window, "fluent-tooltip"), ["Tooltip"]);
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

// --- geometry --------------------------------------------------------------

const POSITIONS: [SurfacePlacement; 4] = [
    SurfacePlacement::Above,
    SurfacePlacement::Below,
    SurfacePlacement::Before,
    SurfacePlacement::After,
];

/// How far the bubble is from its trigger, and how far its centre is from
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
fn a_bubble_stands_4px_off_its_trigger_on_the_side_asked_for(cx: &mut TestAppContext) {
    for position in POSITIONS {
        let (window, _) = mount_tooltip(cx, move |tooltip| {
            tooltip.visible(true).with_placement(position)
        });
        on(cx, window, |window, cx| {
            window.render_frame(cx);
            let (gap, off_centre) = placement(window, position);
            assert_eq!(gap, px(4.), "{position:?}");
            assert!(off_centre.abs() <= px(0.5), "{position:?}: {off_centre:?}");
            assert!(window.try_find(part::ARROW).is_none(), "{position:?}");
        });
    }
}

#[gpui_kit::test]
fn an_arrow_stands_it_off_by_6px_more_and_points_at_the_trigger(cx: &mut TestAppContext) {
    for position in POSITIONS {
        let (window, _) = mount_tooltip(cx, move |tooltip| {
            tooltip
                .visible(true)
                .with_arrow(true)
                .with_placement(position)
        });
        on(cx, window, |window, cx| {
            window.render_frame(cx);
            let (gap, off_centre) = placement(window, position);
            assert_eq!(gap, px(10.), "{position:?}");
            assert!(off_centre.abs() <= px(0.5), "{position:?}: {off_centre:?}");

            // The arrow's box is 12px each way, centred on the bubble's
            // padding edge, one stroke inside its border box.
            let surface = bounds_of(window, part::SURFACE);
            let arrow = bounds_of(window, part::ARROW);
            let stroke = cx.fluent().stroke.thin;
            assert_eq!(arrow.size.width, px(12.), "{position:?}");
            assert_eq!(arrow.size.height, px(12.), "{position:?}");
            let (centre, edge) = match position {
                SurfacePlacement::Above => (arrow.center().y, surface.bottom() - stroke),
                SurfacePlacement::Below => (arrow.center().y, surface.top() + stroke),
                SurfacePlacement::Before => (arrow.center().x, surface.right() - stroke),
                SurfacePlacement::After => (arrow.center().x, surface.left() + stroke),
            };
            assert_eq!(centre, edge, "{position:?}");
        });
    }
}

#[gpui_kit::test]
fn a_bubble_with_no_room_above_shows_below_and_its_arrow_turns_with_it(cx: &mut TestAppContext) {
    // The trigger is the first thing in the window, with nothing above it.
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            Tooltip::new("tooltip", TEXT)
                .trigger(Button::new("trigger").label("Trigger"))
                .with_arrow(true)
                .visible(true)
                .into_any_element(),
        ]
    });
    on(cx, window, |window, cx| {
        // One frame to find the trigger, one to find where the bubble
        // landed, one to draw the arrow for that side.
        window.render_frame(cx);
        window.render_frame(cx);
        window.render_frame(cx);
        let trigger = bounds_of(window, "trigger");
        let surface = bounds_of(window, part::SURFACE);
        let arrow = bounds_of(window, part::ARROW);
        assert_eq!(surface.top() - trigger.bottom(), px(10.));
        assert_eq!(arrow.center().y, surface.top() + cx.fluent().stroke.thin);
    });
}

#[gpui_kit::test]
fn one_line_is_28px_tall_and_a_long_text_wraps_at_240px(cx: &mut TestAppContext) {
    let (window, _) = mount_tooltip(cx, |tooltip| tooltip.visible(true));
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        let surface = bounds_of(window, part::SURFACE);
        assert_eq!(surface.size.height, px(28.));
        assert!(surface.size.width < px(240.));
    });

    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            div()
                .pt(px(200.))
                .pl(px(240.))
                .child(
                    Tooltip::new(
                        "tooltip",
                        "A tooltip that says a good deal more than one line of it can hold, \
                         so that it has to wrap",
                    )
                    .trigger(Button::new("trigger").label("Trigger"))
                    .visible(true),
                )
                .into_any_element(),
        ]
    });
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        let surface = bounds_of(window, part::SURFACE);
        assert_eq!(surface.size.width, px(240.));
        // 5px above the first line and 7px below the last, of 16px lines.
        let lines = (surface.size.height - px(12.)) / px(16.);
        assert!(lines >= 2. && lines.fract() == 0., "{lines}");
    });
}

// --- following the trigger -------------------------------------------------

/// Mounts a tooltip (`"tooltip"`) shown below a button (`"trigger"`) at the
/// right-hand end of a row as wide as the window, under another button
/// (`"other"`): narrowing the window moves the trigger left.
fn mount_at_the_end(cx: &mut TestAppContext) -> AnyWindowHandle {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            Button::new("other").label("Other").into_any_element(),
            div()
                .w_full()
                .flex()
                .justify_end()
                .pt(px(140.))
                .pr(px(100.))
                .child(
                    Tooltip::new("tooltip", TEXT)
                        .with_placement(SurfacePlacement::Below)
                        .trigger(Button::new("trigger").label("Trigger")),
                )
                .into_any_element(),
        ]
    });
    on(cx, window, |window, _| window.activate_window());
    cx.run_until_parked();
    window
}

/// Resizes the window, and draws it until it has settled.
fn resize(cx: &mut TestAppContext, window: AnyWindowHandle, to: gpui_kit::Size<Pixels>) {
    cx.simulate_window_resize(window, to);
    for _ in 0..2 {
        cx.run_until_parked();
        on(cx, window, |window, cx| window.render_frame(cx));
    }
}

#[gpui_kit::test]
fn a_bubble_the_keyboard_brought_up_follows_its_trigger_when_the_window_resizes(
    cx: &mut TestAppContext,
) {
    let window = mount_at_the_end(cx);
    focus_trigger(cx, window);
    let was = on(cx, window, |window, _| {
        assert!(is_shown(window));
        assert_eq!(placement(window, SurfacePlacement::Below).0, px(4.));
        bounds_of(window, "trigger")
    });

    resize(cx, window, gpui_kit::size(px(480.), SMALL_WINDOW.height));
    on(cx, window, |window, _| {
        let trigger = bounds_of(window, "trigger");
        assert_eq!(trigger.left(), was.left() - px(160.), "the trigger moved");
        assert_eq!(window.find("trigger").focused(), Some(true));
        assert!(is_shown(window));
        // Under it where it is now, not where it was.
        let (gap, off_centre) = placement(window, SurfacePlacement::Below);
        assert_eq!(gap, px(4.));
        assert!(off_centre.abs() <= px(0.5), "{off_centre:?}");
    });

    // And back.
    resize(cx, window, SMALL_WINDOW);
    on(cx, window, |window, _| {
        assert_eq!(bounds_of(window, "trigger"), was);
        let (gap, off_centre) = placement(window, SurfacePlacement::Below);
        assert_eq!(gap, px(4.));
        assert!(off_centre.abs() <= px(0.5), "{off_centre:?}");
    });
}

// The pointer's tooltip goes with its trigger too; and a trigger that moves
// while another's tooltip is shown leaves that one where it is.
#[gpui_kit::test]
fn only_the_shown_tooltip_follows_its_trigger(cx: &mut TestAppContext) {
    let window = mount_at_the_end(cx);
    // Nothing is shown: the trigger moving brings nothing up.
    resize(cx, window, gpui_kit::size(px(480.), SMALL_WINDOW.height));
    on(cx, window, |window, _| assert!(!is_shown(window)));
    resize(cx, window, SMALL_WINDOW);

    let centre = on(cx, window, |window, _| {
        bounds_of(window, "trigger").center()
    });
    on(cx, window, |window, cx| {
        window.pointer_move(centre, None, cx)
    });
    let delay = show_delay(cx);
    wait(cx, window, delay);
    on(cx, window, |window, _| assert!(is_shown(window)));
    resize(cx, window, gpui_kit::size(px(480.), SMALL_WINDOW.height));
    on(cx, window, |window, _| {
        assert!(is_shown(window));
        let (gap, off_centre) = placement(window, SurfacePlacement::Below);
        assert_eq!(gap, px(4.));
        assert!(off_centre.abs() <= px(0.5), "{off_centre:?}");
    });
}

// --- builders --------------------------------------------------------------

#[gpui_kit::test]
fn the_builders_can_be_read_back(_: &mut TestAppContext) {
    let tooltip = Tooltip::new("tooltip", TEXT);
    assert_eq!(tooltip.appearance(), TooltipAppearance::Normal);
    assert_eq!(tooltip.placement(), SurfacePlacement::Above);
    assert_eq!(tooltip.relationship(), TooltipRelationship::Description);
    assert!(!tooltip.has_arrow());

    let tooltip = Tooltip::new("tooltip", TEXT)
        .inverted()
        .with_placement(SurfacePlacement::Before)
        .with_arrow(true)
        .with_relationship(TooltipRelationship::Label);
    assert_eq!(tooltip.appearance(), TooltipAppearance::Inverted);
    assert_eq!(tooltip.placement(), SurfacePlacement::Before);
    assert_eq!(tooltip.relationship(), TooltipRelationship::Label);
    assert!(tooltip.has_arrow());
}

#[gpui_kit::test]
fn rtl_mirrors_before_and_after_tooltip_side_and_arrow(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::base::LayoutDirection::set_global(gpui_kit::base::LayoutDirection::Rtl, cx)
    });
    for (asked, physical) in [
        (SurfacePlacement::Before, SurfacePlacement::After),
        (SurfacePlacement::After, SurfacePlacement::Before),
    ] {
        let (window, _) = mount_tooltip(cx, move |tooltip| {
            tooltip.with_arrow(true).with_placement(asked).visible(true)
        });
        on(cx, window, |window, cx| {
            window.render_frame(cx);
            window.render_frame(cx);
            let (gap, off_centre) = placement(window, physical);
            assert_eq!(
                gap,
                px(10.),
                "RTL {asked:?} tooltip should sit on the {physical:?} side of the trigger"
            );
            assert!(off_centre.abs() <= px(0.5), "RTL {asked:?}: {off_centre:?}");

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
                "RTL {asked:?} tooltip arrow should sit on the edge facing the trigger"
            );
        });
    }
}

#[gpui_kit::test]
fn an_open_tooltip_follows_a_changed_label_without_pointer_motion(cx: &mut TestAppContext) {
    let handle =
        mount(cx, SMALL_WINDOW, {
            let expanded = Rc::new(std::cell::Cell::new(false));
            move |_, _| {
                let expanded = expanded.clone();
                let label = if expanded.get() {
                    "Hide navigation"
                } else {
                    "Show"
                };
                vec![
                    Tooltip::new("tip", label)
                        .with_relationship(TooltipRelationship::Label)
                        .show_delay(Duration::ZERO)
                        .trigger(Button::new("toggle").label("Toggle").on_click(
                            move |_, window, _| {
                                expanded.set(!expanded.get());
                                window.refresh();
                            },
                        ))
                        .into_any_element(),
                ]
            }
        });
    on(cx, handle, |window, cx| {
        window.hover("toggle", cx);
        window.render_frame(cx);
        let width = bounds_of(window, part::SURFACE).size.width;
        window.click("toggle", cx);
        window.render_frame(cx);
        assert_eq!(window.find("toggle").label(), Some("Hide navigation"));
        assert!(bounds_of(window, part::SURFACE).size.width > width);
        window.click("toggle", cx);
        window.render_frame(cx);
        assert_eq!(bounds_of(window, part::SURFACE).size.width, width);
    });
}

// --- the room in a row ------------------------------------------------------

const LONG: &str = "Quarterly household budget and travel expense summary for every region.xlsx";

/// The bounds of a row, of the name in it and of the button after that.
type RowBounds = (Bounds<Pixels>, Bounds<Pixels>, Bounds<Pixels>);

/// The bounds of `"name"` and of the `"close"` button after it, in a row as
/// wide as a 320px window, for two frames.
fn in_a_narrow_row(
    cx: &mut TestAppContext,
    tooltip: bool,
    (direction, scale): (LayoutDirection, f32),
    name: impl Fn() -> gpui_kit::Stateful<gpui_kit::Div> + 'static,
) -> [RowBounds; 2] {
    let window = mount(cx, size(px(320.), px(240.)), move |_, cx| {
        let name = name().test_support();
        let name = match tooltip {
            true => Tooltip::new("tip", LONG).trigger(name).into_any_element(),
            false => name.into_any_element(),
        };
        vec![
            div()
                .id("row")
                .test_support()
                .w_full()
                .flex_row_dir(cx)
                .child(name)
                .child(div().flex_none().child(Button::new("close").label("Close")))
                .into_any_element(),
        ]
    });
    cx.update(|cx| {
        direction.set_global(cx);
        FluentTheme::update(|theme| theme.set_text_scale(scale), cx);
    });
    [(); 2].map(|()| {
        on(cx, window, |window, cx| {
            window.render_frame(cx);
            (
                bounds_of(window, "row"),
                bounds_of(window, "name"),
                bounds_of(window, "close"),
            )
        })
    })
}

fn inside(inner: Bounds<Pixels>, outer: Bounds<Pixels>) -> bool {
    inner.left() >= outer.left() - px(0.5) && inner.right() <= outer.right() + px(0.5)
}

#[gpui_kit::test]
fn a_text_that_may_shrink_does_so_with_a_tooltip_too(cx: &mut TestAppContext) {
    for direction in [LayoutDirection::Ltr, LayoutDirection::Rtl] {
        for scale in [1., 2.] {
            // By a minimum of none, by a minimum of its own, and by cutting
            // off what does not fit.
            let names: [fn() -> gpui_kit::Stateful<gpui_kit::Div>; 3] = [
                || div().id("name").min_w_0().child(Text::new(LONG).truncate()),
                || {
                    div()
                        .id("name")
                        .min_w(px(60.))
                        .child(Text::new(LONG).truncate())
                },
                || {
                    div()
                        .id("name")
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .child(LONG)
                },
            ];
            for (which, name) in names.into_iter().enumerate() {
                let case = format!("{direction:?} at {scale}x, name {which}");
                let with = in_a_narrow_row(cx, true, (direction, scale), name);
                let without = in_a_narrow_row(cx, false, (direction, scale), name);
                let sides = |frames: [RowBounds; 2]| {
                    frames.map(|(_, name, close)| {
                        [name.left(), name.right(), close.left(), close.right()]
                    })
                };
                assert_eq!(sides(with), sides(without), "{case}");
                for (row, name, close) in with {
                    assert!(name.size.width > px(0.), "{case}");
                    assert!(inside(name, row) && inside(close, row), "{case}");
                    assert!(!name.intersects(&close), "{case}: {name:?} {close:?}");
                }
            }
        }
    }
}

#[gpui_kit::test]
fn a_trigger_with_a_least_width_keeps_it(cx: &mut TestAppContext) {
    let [(_, name, close), _] = in_a_narrow_row(cx, true, (LayoutDirection::Ltr, 1.), || {
        div()
            .id("name")
            .min_w(px(260.))
            .child(Text::new(LONG).truncate())
    });
    // The row has less than that left, and the button gives way.
    assert_eq!(name.size.width, px(260.));
    assert_eq!(close.left(), name.right());
}

#[gpui_kit::test]
fn a_trigger_that_keeps_its_size_is_not_drawn_over_by_its_neighbour(cx: &mut TestAppContext) {
    for direction in [LayoutDirection::Ltr, LayoutDirection::Rtl] {
        for control in [FluentSize::Small, FluentSize::Medium] {
            // The widths in a row with room, and in one with none.
            let [roomy, tight] = [600., 60.].map(|width| {
                let window = mount(cx, SMALL_WINDOW, move |_, cx| {
                    let tip = |id: &'static str, trigger: Button| -> AnyElement {
                        Tooltip::new(id, TEXT)
                            .trigger(trigger.with_size(control))
                            .into_any_element()
                    };
                    vec![
                        div()
                            .w(px(width))
                            .flex_row_dir(cx)
                            .child(tip("a", Button::new("save").icon(IconName::Save)))
                            .child(tip("b", Button::new("words").label("Save a copy")))
                            .child(tip("c", Button::new("plain").label("Print").disabled(true)))
                            .child(
                                Tooltip::new("d", TEXT).trigger(
                                    div()
                                        .id("fixed")
                                        .test_support()
                                        .flex_none()
                                        .overflow_hidden()
                                        .size(px(24.)),
                                ),
                            )
                            .child(div().id("last").test_support().flex_none().size(px(24.)))
                            .into_any_element(),
                    ]
                });
                cx.update(|cx| direction.set_global(cx));
                on(cx, window, |window, cx| {
                    window.render_frame(cx);
                    ["save", "words", "plain", "fixed", "last"].map(|id| bounds_of(window, id))
                })
            });
            for (roomy, tight) in roomy.iter().zip(&tight) {
                assert_eq!(roomy.size, tight.size, "{direction:?} {control:?}");
            }
            for pair in tight.windows(2) {
                assert!(!pair[0].intersects(&pair[1]), "{direction:?}: {pair:?}");
            }
        }
    }
}

// Focusing the trigger shows the tooltip, with a focused accessible trigger
// and a screen reader attached: one claim a frame.
#[gpui_kit::test]
fn showing_and_hiding_under_a11y_claims_focus_once(cx: &mut TestAppContext) {
    let (window, _) = mount_tooltip(cx, unchanged);
    let _ = announced(cx, window);
    focus_trigger(cx, window);
    on(cx, window, |window, _| {
        common::assert_accessible_focus(window);
    });
    let delay = show_delay(cx);
    wait(cx, window, delay);
    on(cx, window, |window, cx| {
        assert!(is_shown(window));
        window.press("escape", cx);
        window.draw(cx).clear(cx);
        assert!(!is_shown(window));
    });
    cx.run_until_parked();
}

// --- shown tooltip bounds & observation ------------------------------------

#[gpui_kit::test]
fn shown_bounds_tracks_uncontrolled_hover_focus_arrow_and_closing(cx: &mut TestAppContext) {
    let (window, _) = mount_tooltip(cx, unchanged);
    let log: Rc<RefCell<Vec<Vec<Bounds<Pixels>>>>> = Rc::default();
    let _sub = on(cx, window, {
        let log = log.clone();
        move |window, cx| {
            assert!(Tooltip::shown_bounds(window, cx).is_empty());
            Tooltip::observe_shown(
                move |bounds, _, _| log.borrow_mut().push(bounds.to_vec()),
                window,
                cx,
            )
        }
    });

    // Hover: still empty before show_delay expires.
    on(cx, window, |window, cx| {
        window.hover("trigger", cx);
        window.render_frame(cx);
        assert!(Tooltip::shown_bounds(window, cx).is_empty());
    });
    assert!(log.borrow().is_empty());

    // After show_delay: shown_bounds matches surface on the frame it appears,
    // and observe_shown fires with the same bounds.
    let delay = show_delay(cx);
    wait(cx, window, delay);
    let shown = on(cx, window, |window, cx| {
        let expected = bounds_of(window, part::SURFACE);
        let bounds = Tooltip::shown_bounds(window, cx);
        assert_eq!(bounds, vec![expected]);
        expected
    });
    cx.run_until_parked();
    assert_eq!(log.borrow().last(), Some(&vec![shown]));

    // Pointer leaves: still shown during grace period, gone once grace expires.
    on(cx, window, |window, cx| {
        window.hover("other", cx);
        window.render_frame(cx);
        assert_eq!(Tooltip::shown_bounds(window, cx), vec![shown]);
    });
    let grace = grace_period(cx);
    wait(cx, window, grace);
    on(cx, window, |window, cx| {
        assert!(Tooltip::shown_bounds(window, cx).is_empty());
    });
    cx.run_until_parked();
    assert_eq!(log.borrow().last(), Some(&Vec::new()));

    // Keyboard focus shows immediately on that frame; Escape hides it.
    focus_trigger(cx, window);
    let focused_bounds = on(cx, window, |window, cx| {
        let expected = bounds_of(window, part::SURFACE);
        assert_eq!(Tooltip::shown_bounds(window, cx), vec![expected]);
        expected
    });
    cx.run_until_parked();
    assert_eq!(log.borrow().last(), Some(&vec![focused_bounds]));

    on(cx, window, |window, cx| {
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(Tooltip::shown_bounds(window, cx).is_empty());
    });
    cx.run_until_parked();
    assert_eq!(log.borrow().last(), Some(&Vec::new()));

    // Focus out (Shift+Tab) also clears shown_bounds immediately.
    on(cx, window, |window, cx| {
        window.press("shift-tab", cx);
        window.press("tab", cx);
        window.render_frame(cx);
        assert_eq!(Tooltip::shown_bounds(window, cx).len(), 1);
        window.press("shift-tab", cx);
        window.render_frame(cx);
        assert!(Tooltip::shown_bounds(window, cx).is_empty());
    });

    // Tooltip with arrow includes both bubble surface and arrow footprint.
    let (arrow_window, _) = mount_tooltip(cx, |tip| tip.with_arrow(true).visible(true));
    on(cx, arrow_window, |window, cx| {
        window.render_frame(cx);
        let surface = bounds_of(window, part::SURFACE);
        let arrow = bounds_of(window, part::ARROW);
        let reported = Tooltip::shown_bounds(window, cx);
        assert_eq!(reported.len(), 1);
        assert!(
            reported[0].contains(&surface.origin)
                && reported[0].right() >= surface.right()
                && reported[0].bottom() >= arrow.bottom(),
            "arrow tooltip bounds {:?} must cover surface {:?} and arrow {:?}",
            reported[0],
            surface,
            arrow
        );
    });

    // Moving the trigger (via window resize) updates shown_bounds and fires observe_shown.
    let moving_window = mount_at_the_end(cx);
    let move_log: Rc<RefCell<Vec<Vec<Bounds<Pixels>>>>> = Rc::default();
    let _move_sub = on(cx, moving_window, {
        let move_log = move_log.clone();
        move |window, cx| {
            Tooltip::observe_shown(
                move |bounds, _, _| move_log.borrow_mut().push(bounds.to_vec()),
                window,
                cx,
            )
        }
    });
    focus_trigger(cx, moving_window);
    let before_move = on(cx, moving_window, |window, cx| {
        let bounds = Tooltip::shown_bounds(window, cx);
        assert_eq!(bounds.len(), 1);
        bounds[0]
    });
    resize(cx, moving_window, size(px(480.), SMALL_WINDOW.height));
    let after_move = on(cx, moving_window, |window, cx| {
        let bounds = Tooltip::shown_bounds(window, cx);
        assert_eq!(bounds.len(), 1);
        assert_eq!(bounds[0], bounds_of(window, part::SURFACE));
        assert_ne!(bounds[0].origin.x, before_move.origin.x);
        bounds[0]
    });
    cx.run_until_parked();
    assert_eq!(move_log.borrow().last(), Some(&vec![after_move]));
}

#[gpui_kit::test]
fn shown_bounds_reports_multiple_controlled_and_uncontrolled_tooltips(cx: &mut TestAppContext) {
    let show_a = Rc::new(std::cell::Cell::new(true));
    let show_b = Rc::new(std::cell::Cell::new(true));
    let window = mount(cx, SMALL_WINDOW, {
        let (show_a, show_b) = (show_a.clone(), show_b.clone());
        move |_, _| {
            vec![
                div()
                    .w_full()
                    .flex()
                    .justify_between()
                    .pt(px(80.))
                    .px(px(40.))
                    .child(
                        Tooltip::new("tip-a", "First tip")
                            .visible(show_a.get())
                            .trigger(Button::new("btn-a").label("First")),
                    )
                    .child(
                        Tooltip::new("tip-b", "Second tip")
                            .visible(show_b.get())
                            .trigger(Button::new("btn-b").label("Second")),
                    )
                    .child(
                        Tooltip::new("tip-c", "Hovered tip")
                            .show_delay(Duration::ZERO)
                            .trigger(Button::new("btn-c").label("Third")),
                    )
                    .into_any_element(),
            ]
        }
    });

    // Two controlled tooltips at once, reported individually (not merged into one wide rect).
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        let bounds = Tooltip::shown_bounds(window, cx);
        assert_eq!(bounds.len(), 2, "both controlled tooltips: {bounds:?}");
        assert!(
            bounds[0].size.width < px(120.) && bounds[1].size.width < px(120.),
            "bounds must stay separate, not one merged box: {bounds:?}"
        );
        // Hover the third (uncontrolled) trigger: now all three are shown at once.
        window.hover("btn-c", cx);
        window.render_frame(cx);
        let bounds = Tooltip::shown_bounds(window, cx);
        assert_eq!(bounds.len(), 3, "two controlled + one hovered: {bounds:?}");
    });

    // Hiding one controlled tooltip leaves the other two.
    show_a.set(false);
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        assert_eq!(Tooltip::shown_bounds(window, cx).len(), 2);
    });

    // Hiding the second leaves only the hovered one; Escape clears that too.
    show_b.set(false);
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        assert_eq!(Tooltip::shown_bounds(window, cx).len(), 1);
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(Tooltip::shown_bounds(window, cx).is_empty());
    });
}

#[gpui_kit::test]
fn shown_bounds_includes_tooltips_built_by_library_controls(cx: &mut TestAppContext) {
    use fluent_components::{
        AvatarGroup, AvatarGroupItem, Breadcrumb, BreadcrumbItem, DocumentTab, DocumentTabs,
        DocumentTabsState, FindBar, FindState, Hamburger, Menu, MenuItem, avatargroup,
        documenttabs, findbar,
    };
    use gpui_kit::AppContext as _;

    // 1. DocumentTabs (tab tooltip + new-tab button tooltip).
    let doc_window = mount(cx, SMALL_WINDOW, |window, cx| {
        let state = window
            .use_keyed_state("dt-tip-state", cx, |_, cx| cx.new(DocumentTabsState::new))
            .read(cx)
            .clone();
        vec![
            div()
                .w_full()
                .pt(px(60.))
                .child(
                    DocumentTabs::new("dt", &state)
                        .tab(DocumentTab::new("a", "Notes").tooltip("Full path to Notes"))
                        .selected_value("a")
                        .on_new_tab(|_, _, _| {}),
                )
                .into_any_element(),
        ]
    });
    let delay = show_delay(cx);
    on(cx, doc_window, |window, cx| {
        window.hover(documenttabs::part::tab("a"), cx);
        window.render_frame(cx);
    });
    wait(cx, doc_window, delay);
    on(cx, doc_window, |window, cx| {
        let expected = bounds_of(window, part::SURFACE);
        assert_eq!(Tooltip::shown_bounds(window, cx), vec![expected]);
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(Tooltip::shown_bounds(window, cx).is_empty());
        window.hover(documenttabs::part::NEW_TAB, cx);
        window.render_frame(cx);
    });
    wait(cx, doc_window, delay);
    on(cx, doc_window, |window, cx| {
        let expected = bounds_of(window, part::SURFACE);
        assert_eq!(Tooltip::shown_bounds(window, cx), vec![expected]);
    });

    // 2. Menu::trigger_with_tooltip (shown on hover, hidden when menu opens).
    let menu_window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            div()
                .pt(px(60.))
                .pl(px(60.))
                .child(
                    Menu::new("m")
                        .trigger_with_tooltip(
                            Button::new("more").icon(IconName::MoreHorizontal),
                            Tooltip::new("more-tip", "More actions")
                                .with_relationship(TooltipRelationship::Label)
                                .show_delay(Duration::ZERO),
                        )
                        .item(MenuItem::new("x", "Action")),
                )
                .into_any_element(),
        ]
    });
    on(cx, menu_window, |window, cx| {
        window.hover("more", cx);
        window.render_frame(cx);
        let expected = bounds_of(window, part::SURFACE);
        assert_eq!(Tooltip::shown_bounds(window, cx), vec![expected]);
        window.click("more", cx);
        window.render_frame(cx);
    });
    cx.run_until_parked();
    on(cx, menu_window, |window, cx| {
        window.render_frame(cx);
        assert!(Tooltip::shown_bounds(window, cx).is_empty());
    });

    // 3. Breadcrumb truncated item tooltip (rendered with an arrow).
    let bc_window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            div()
                .pt(px(60.))
                .child(
                    Breadcrumb::new("bc")
                        .max_name_length(16)
                        .item(BreadcrumbItem::new("home", "Home"))
                        .item(BreadcrumbItem::new(
                            "long",
                            "Quarterly financial review and forecast for every department",
                        )),
                )
                .into_any_element(),
        ]
    });
    on(cx, bc_window, |window, cx| {
        window.hover("long", cx);
        window.render_frame(cx);
    });
    wait(cx, bc_window, delay);
    on(cx, bc_window, |window, cx| {
        let surface = bounds_of(window, part::SURFACE);
        let arrow = bounds_of(window, part::ARROW);
        let reported = Tooltip::shown_bounds(window, cx);
        assert_eq!(reported.len(), 1);
        assert!(
            reported[0].contains(&surface.origin)
                && reported[0].right() >= surface.right()
                && reported[0].bottom() >= arrow.bottom(),
            "breadcrumb arrow tooltip bounds {:?} must cover surface {:?} and arrow {:?}",
            reported[0],
            surface,
            arrow
        );
    });

    // 4. AvatarGroup overflow tooltip (both controlled and hover).
    let ag_window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            div()
                .pt(px(60.))
                .pl(px(60.))
                .child(
                    AvatarGroup::new("ag")
                        .max_inline_items(2)
                        .tooltip_visible(true)
                        .item(AvatarGroupItem::new().name("Ada Lovelace"))
                        .item(AvatarGroupItem::new().name("Grace Hopper"))
                        .item(AvatarGroupItem::new().name("Alan Turing")),
                )
                .into_any_element(),
        ]
    });
    on(cx, ag_window, |window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
        let expected = bounds_of(window, part::SURFACE);
        assert_eq!(Tooltip::shown_bounds(window, cx), vec![expected]);
        assert!(window.try_find(avatargroup::part::OVERFLOW).is_some());
    });

    // 5. FindBar icon button tooltip.
    let fb_window = mount(cx, SMALL_WINDOW, |window, cx| {
        let state = window
            .use_keyed_state("fb-tip-state", cx, |window, cx| {
                cx.new(|cx| FindState::new(window, cx))
            })
            .read(cx)
            .clone();
        vec![
            div()
                .pt(px(60.))
                .child(FindBar::new("fb", &state).tooltips(true))
                .into_any_element(),
        ]
    });
    on(cx, fb_window, |window, cx| {
        window.hover(findbar::part::MATCH_CASE, cx);
        window.render_frame(cx);
    });
    wait(cx, fb_window, delay);
    on(cx, fb_window, |window, cx| {
        let expected = bounds_of(window, part::SURFACE);
        assert_eq!(Tooltip::shown_bounds(window, cx), vec![expected]);
    });

    // 6. Nav hamburger tooltip.
    let nav_window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            div()
                .pt(px(60.))
                .child(Hamburger::new("nav-hamburger").tooltip("Close navigation"))
                .into_any_element(),
        ]
    });
    on(cx, nav_window, |window, cx| {
        window.hover("nav-hamburger", cx);
        window.render_frame(cx);
    });
    wait(cx, nav_window, delay);
    on(cx, nav_window, |window, cx| {
        let expected = bounds_of(window, part::SURFACE);
        assert_eq!(Tooltip::shown_bounds(window, cx), vec![expected]);
    });

    // 7. AppFrame NavigationToggle tooltip.
    let toggle_window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            div()
                .pt(px(20.))
                .pl(px(20.))
                .child(fluent_components::layout::NavigationToggle::new())
                .into_any_element(),
        ]
    });
    on(cx, toggle_window, |window, cx| {
        window.hover(fluent_components::layout::part::NAVIGATION_TOGGLE, cx);
        window.render_frame(cx);
    });
    wait(cx, toggle_window, delay);
    on(cx, toggle_window, |window, cx| {
        let expected = bounds_of(window, part::SURFACE);
        assert_eq!(Tooltip::shown_bounds(window, cx), vec![expected]);
    });

    // 8. Dock zoom button tooltip.
    use fluent_components::dock::{
        self, DockArea, DockLayout, DockPanel, DockSkin, Panel, PanelEvent,
    };
    use gpui_kit::test::TestQueryExt as _;
    use gpui_kit::{Context, EventEmitter, FocusHandle, Focusable, Render};
    struct ZoomPage(FocusHandle);
    impl Panel for ZoomPage {
        fn panel_name(&self) -> &'static str {
            "zoom-page"
        }
        fn zoomable(&self, _: &gpui_kit::App) -> bool {
            true
        }
    }
    impl DockPanel for ZoomPage {
        fn title(&self, _: &gpui_kit::App) -> gpui_kit::SharedString {
            "Zoom page".into()
        }
    }
    impl EventEmitter<PanelEvent> for ZoomPage {}
    impl Focusable for ZoomPage {
        fn focus_handle(&self, _: &gpui_kit::App) -> FocusHandle {
            self.0.clone()
        }
    }
    impl Render for ZoomPage {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().track_focus(&self.0).size_full().child("Body")
        }
    }
    let dock_slot: Rc<RefCell<Option<gpui_kit::Entity<DockArea>>>> = Rc::default();
    let dock_window = mount(cx, size(px(500.), px(320.)), {
        let dock_slot = dock_slot.clone();
        move |_, _| {
            vec![
                div()
                    .pt(px(40.))
                    .w(px(440.))
                    .h(px(240.))
                    .children(dock_slot.borrow().clone())
                    .into_any_element(),
            ]
        }
    });
    on(cx, dock_window, |window, cx| {
        let page = cx.new(|cx| ZoomPage(cx.focus_handle()));
        let area = cx.new(|cx| {
            let skin = Rc::new(DockSkin::new(cx.weak_entity()));
            DockArea::new("dock-tip-area", Some(1), window, cx).with_renderer(skin)
        });
        area.update(cx, |area, cx| {
            let tabs = DockLayout::tabs().panel_view(dock::panel(page), cx);
            area.set_center(tabs, window, cx);
        });
        *dock_slot.borrow_mut() = Some(area);
        window.render_frame(cx);
    });
    let zoom_btn = on(cx, dock_window, |window, _| {
        window
            .find_all_by_role(Role::Button)
            .into_iter()
            .find(|b| b.label() == Some("Maximize"))
            .expect("dock zoom button")
            .path()
            .last()
            .expect("zoom id")
            .clone()
    });
    on(cx, dock_window, |window, cx| {
        window.hover(zoom_btn, cx);
        window.render_frame(cx);
    });
    wait(cx, dock_window, delay);
    on(cx, dock_window, |window, cx| {
        let expected = bounds_of(window, part::SURFACE);
        assert_eq!(Tooltip::shown_bounds(window, cx), vec![expected]);
    });
}

#[gpui_kit::test]
fn shown_bounds_clears_when_owner_is_removed_or_blocked_and_survives_cached_reuse(
    cx: &mut TestAppContext,
) {
    use fluent_components::{Dialog, DialogHandle};
    use gpui_kit::{AppContext as _, Context, Entity, Render, StyleRefinement};

    // 1. Uncontrolled owner removed while shown.
    let present = Rc::new(std::cell::Cell::new(true));
    let window = mount(cx, SMALL_WINDOW, {
        let present = present.clone();
        move |_, _| {
            if present.get() {
                vec![
                    div()
                        .pt(px(80.))
                        .pl(px(80.))
                        .child(
                            Tooltip::new("tip", "Gone soon")
                                .show_delay(Duration::ZERO)
                                .trigger(Button::new("trigger").label("Trigger")),
                        )
                        .into_any_element(),
                ]
            } else {
                vec![Button::new("other").label("Other").into_any_element()]
            }
        }
    });
    let log: Rc<RefCell<Vec<Vec<Bounds<Pixels>>>>> = Rc::default();
    let _sub = on(cx, window, {
        let log = log.clone();
        move |window, cx| {
            Tooltip::observe_shown(
                move |bounds, _, _| log.borrow_mut().push(bounds.to_vec()),
                window,
                cx,
            )
        }
    });
    on(cx, window, |window, cx| {
        window.hover("trigger", cx);
        window.render_frame(cx);
        assert_eq!(Tooltip::shown_bounds(window, cx).len(), 1);
    });
    present.set(false);
    on(cx, window, |window, cx| window.render_frame(cx));
    cx.run_until_parked();
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        assert!(!is_shown(window));
        assert!(Tooltip::shown_bounds(window, cx).is_empty());
    });
    cx.run_until_parked();
    assert_eq!(log.borrow().last(), Some(&Vec::new()));

    // 2. Controlled visible(true) owner inside a cached view: stays reported
    // across reused frames and clears immediately when the cached view is removed.
    struct CachedTip;
    impl Render for CachedTip {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().pt(px(80.)).pl(px(80.)).child(
                Tooltip::new("cached-tip", "Always on")
                    .visible(true)
                    .trigger(Button::new("cached-trigger").label("Cached")),
            )
        }
    }
    let show_cached = Rc::new(std::cell::Cell::new(true));
    let tick = Rc::new(std::cell::Cell::new(0usize));
    let cached_entity: Rc<RefCell<Option<Entity<CachedTip>>>> = Rc::default();
    let cached_window = mount(cx, SMALL_WINDOW, {
        let (show_cached, tick, cached_entity) =
            (show_cached.clone(), tick.clone(), cached_entity.clone());
        move |_, cx| {
            let mut items = vec![Text::new(format!("tick {}", tick.get())).into_any_element()];
            if show_cached.get() {
                let entity = cached_entity
                    .borrow_mut()
                    .get_or_insert_with(|| cx.new(|_| CachedTip))
                    .clone();
                items.push(
                    entity
                        .cached(StyleRefinement::default().w(px(300.)).h(px(200.)))
                        .into_any_element(),
                );
            }
            items
        }
    });
    let cached_log: Rc<RefCell<Vec<Vec<Bounds<Pixels>>>>> = Rc::default();
    let _cached_sub = on(cx, cached_window, {
        let cached_log = cached_log.clone();
        move |window, cx| {
            Tooltip::observe_shown(
                move |bounds, _, _| cached_log.borrow_mut().push(bounds.to_vec()),
                window,
                cx,
            )
        }
    });
    let initial = on(cx, cached_window, |window, cx| {
        window.render_frame(cx);
        let bounds = Tooltip::shown_bounds(window, cx);
        assert_eq!(bounds.len(), 1);
        bounds[0]
    });
    // Redraw parent without dirtying the cached child (exercises reuse_prepaint).
    tick.set(1);
    on(cx, cached_window, |window, cx| {
        window.draw(cx).clear(cx);
        assert_eq!(
            Tooltip::shown_bounds(window, cx),
            vec![initial],
            "cached controlled tooltip must stay reported across reused frames"
        );
    });
    // Remove the cached view from the tree (even while keeping its Entity alive):
    // shown_bounds clears synchronously on that draw, and observe_shown notifies.
    show_cached.set(false);
    on(cx, cached_window, |window, cx| {
        window.render_frame(cx);
        assert!(
            Tooltip::shown_bounds(window, cx).is_empty(),
            "removed controlled tooltip must clear immediately"
        );
    });
    cx.run_until_parked();
    assert_eq!(cached_log.borrow().last(), Some(&Vec::new()));

    // 3. Opening a modal dialog dismisses an uncontrolled tooltip underneath.
    let modal = DialogHandle::new(false);
    let modal_window = mount(cx, SMALL_WINDOW, {
        let modal = modal.clone();
        move |_, _| {
            vec![
                div()
                    .pt(px(80.))
                    .pl(px(80.))
                    .child(
                        Tooltip::new("modal-tip", "Under dialog")
                            .show_delay(Duration::ZERO)
                            .trigger(Button::new("under").label("Under")),
                    )
                    .into_any_element(),
                Dialog::new("confirm-modal", &modal)
                    .title("Confirm")
                    .action(Button::new("ok").label("OK"))
                    .into_any_element(),
            ]
        }
    });
    on(cx, modal_window, |window, cx| {
        window.hover("under", cx);
        window.render_frame(cx);
        assert_eq!(Tooltip::shown_bounds(window, cx).len(), 1);
    });
    on(cx, modal_window, |window, cx| {
        modal.open(window, cx);
        window.render_frame(cx);
        assert!(
            !is_shown(window),
            "tooltip blocked by modal dialog must not be drawn over the modal"
        );
        assert!(
            Tooltip::shown_bounds(window, cx).is_empty(),
            "tooltip blocked by modal dialog must report empty"
        );
    });
}

#[gpui_kit::test]
fn shown_bounds_and_observe_shown_are_scoped_per_window(cx: &mut TestAppContext) {
    let (win_a, _) = mount_tooltip(cx, |tip| tip.show_delay(Duration::ZERO));
    let (win_b, _) = mount_tooltip(cx, |tip| tip.show_delay(Duration::ZERO));
    let log_a: Rc<RefCell<Vec<Vec<Bounds<Pixels>>>>> = Rc::default();
    let log_b: Rc<RefCell<Vec<Vec<Bounds<Pixels>>>>> = Rc::default();
    let _sub_a = on(cx, win_a, {
        let log_a = log_a.clone();
        move |window, cx| {
            Tooltip::observe_shown(
                move |bounds, _, _| log_a.borrow_mut().push(bounds.to_vec()),
                window,
                cx,
            )
        }
    });
    let _sub_b = on(cx, win_b, {
        let log_b = log_b.clone();
        move |window, cx| {
            Tooltip::observe_shown(
                move |bounds, _, _| log_b.borrow_mut().push(bounds.to_vec()),
                window,
                cx,
            )
        }
    });

    // Showing in window A reports only in window A and notifies only window A.
    let bounds_a = on(cx, win_a, |window, cx| {
        window.hover("trigger", cx);
        window.render_frame(cx);
        let bounds = Tooltip::shown_bounds(window, cx);
        assert_eq!(bounds.len(), 1);
        bounds[0]
    });
    cx.run_until_parked();
    assert_eq!(log_a.borrow().len(), 1);
    assert!(log_b.borrow().is_empty());
    on(cx, win_b, |window, cx| {
        assert!(Tooltip::shown_bounds(window, cx).is_empty());
    });

    // Showing in window B keeps both independent.
    let bounds_b = on(cx, win_b, |window, cx| {
        window.hover("trigger", cx);
        window.render_frame(cx);
        let bounds = Tooltip::shown_bounds(window, cx);
        assert_eq!(bounds.len(), 1);
        bounds[0]
    });
    cx.run_until_parked();
    assert_eq!(log_a.borrow().len(), 1);
    assert_eq!(log_b.borrow().len(), 1);
    on(cx, win_a, |window, cx| {
        assert_eq!(Tooltip::shown_bounds(window, cx), vec![bounds_a]);
    });
    on(cx, win_b, |window, cx| {
        assert_eq!(Tooltip::shown_bounds(window, cx), vec![bounds_b]);
    });

    // Closing window A leaves window B intact.
    on(cx, win_a, |window, _| window.remove_window());
    cx.run_until_parked();
    on(cx, win_b, |window, cx| {
        assert_eq!(Tooltip::shown_bounds(window, cx), vec![bounds_b]);
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(Tooltip::shown_bounds(window, cx).is_empty());
    });
    cx.run_until_parked();
    assert_eq!(log_b.borrow().last(), Some(&Vec::new()));
}

#[gpui_kit::test]
fn decision_card_blocks_acceptance_on_the_frame_a_tooltip_covers_its_question(
    cx: &mut TestAppContext,
) {
    use gpui_kit::{AppContext as _, Context, Render, Subscription, canvas};

    struct DecisionCard {
        question_bounds: Rc<std::cell::Cell<Option<Bounds<Pixels>>>>,
        covered: bool,
        accepted: usize,
        rejected: usize,
        _tooltips: Subscription,
    }

    impl DecisionCard {
        fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
            let question_bounds: Rc<std::cell::Cell<Option<Bounds<Pixels>>>> = Rc::default();
            let q = question_bounds.clone();
            let _tooltips = Tooltip::observe_shown(
                cx.listener(move |this, bounds: &[Bounds<Pixels>], _, cx| {
                    let covered = q
                        .get()
                        .is_some_and(|question| bounds.iter().any(|b| b.intersects(&question)));
                    if this.covered != covered {
                        this.covered = covered;
                        cx.notify();
                    }
                }),
                window,
                cx,
            );
            Self {
                question_bounds,
                covered: false,
                accepted: 0,
                rejected: 0,
                _tooltips,
            }
        }
    }

    impl Render for DecisionCard {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let question_bounds = self.question_bounds.clone();
            let question_check = self.question_bounds.clone();
            div()
                .p(px(20.))
                .flex()
                .items_start()
                .gap(px(4.))
                .child(
                    // Card with a question and two buttons below it.
                    div()
                        .id("card")
                        .test_support()
                        .w(px(220.))
                        .flex()
                        .flex_col()
                        .gap(px(20.))
                        .child(
                            div()
                                .id("question")
                                .test_support()
                                .relative()
                                .child(Text::new("Delete 3 files?"))
                                .child(
                                    canvas(
                                        move |bounds, _, _| question_bounds.set(Some(bounds)),
                                        |_, _, _, _| {},
                                    )
                                    .absolute()
                                    .inset_0(),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .gap(px(8.))
                                .child(Button::new("delete").primary().label("Delete").on_click(
                                    cx.listener(move |this, _, window, cx| {
                                        let occluded = question_check.get().is_some_and(|q| {
                                            Tooltip::shown_bounds(window, cx)
                                                .iter()
                                                .any(|b| b.intersects(&q))
                                        });
                                        if occluded {
                                            this.rejected += 1;
                                        } else {
                                            this.accepted += 1;
                                        }
                                        cx.notify();
                                    }),
                                ))
                                .child(Button::new("cancel").label("Cancel")),
                        ),
                )
                // A control beside the card whose tooltip opens to the left,
                // directly over the "Delete 3 files?" question line.
                .child(
                    Tooltip::new(
                        "beside-tip",
                        "Long explanation covering the question line beside it",
                    )
                    .with_placement(SurfacePlacement::Before)
                    .trigger(Button::new("beside").label("Details")),
                )
        }
    }

    cx.update(fluent_components::init);
    let card_slot: Rc<RefCell<Option<gpui_kit::Entity<DecisionCard>>>> = Rc::default();
    let window: AnyWindowHandle = cx
        .open_window(SMALL_WINDOW, {
            let card_slot = card_slot.clone();
            move |window, cx| {
                let card = cx.new(|cx| DecisionCard::new(window, cx));
                *card_slot.borrow_mut() = Some(card.clone());
                gpui_kit::base::Root::new(card, window, cx)
            }
        })
        .into();
    let card = card_slot.borrow().clone().unwrap();
    on(cx, window, |window, cx| {
        window.activate_window();
        window.render_frame(cx);
    });
    cx.run_until_parked();

    // No tooltip yet: accepting works.
    on(cx, window, |window, cx| {
        window.click("delete", cx);
        window.render_frame(cx);
    });
    cx.update(|cx| {
        assert_eq!(card.read(cx).accepted, 1);
        assert_eq!(card.read(cx).rejected, 0);
        assert!(!card.read(cx).covered);
    });

    // Hover the neighbouring control; before delay expires, nothing covers the question.
    on(cx, window, |window, cx| {
        window.hover("beside", cx);
        window.render_frame(cx);
    });
    cx.update(|cx| assert!(!card.read(cx).covered));

    // Advance past the hover delay: draw ONLY the single frame in which the tooltip appears.
    let delay = show_delay(cx);
    cx.executor().advance_clock(delay);
    cx.run_until_parked();
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        let question = bounds_of(window, "question");
        let tip = Tooltip::shown_bounds(window, cx);
        assert_eq!(tip.len(), 1, "tooltip must be reported on its first frame");
        assert!(
            tip[0].intersects(&question),
            "test setup: tooltip {:?} must cover question {:?}",
            tip[0],
            question
        );
        // Immediately clicking Delete on that very frame must be rejected!
        let delete = bounds_of(window, "delete").center();
        window.pointer_move(delete, None, cx);
        window.pointer_down(delete, gpui_kit::MouseButton::Left, cx);
        window.pointer_up(delete, gpui_kit::MouseButton::Left, cx);
    });
    cx.run_until_parked();
    cx.update(|cx| {
        assert_eq!(
            card.read(cx).accepted,
            1,
            "decision must NOT be accepted while tooltip covers question"
        );
        assert_eq!(card.read(cx).rejected, 1);
        assert!(
            card.read(cx).covered,
            "observe_shown must notify the card that a tooltip appeared over it"
        );
    });

    // Dismissing with Escape clears coverage and lets the decision succeed again.
    on(cx, window, |window, cx| {
        window.press("escape", cx);
        window.render_frame(cx);
    });
    cx.run_until_parked();
    cx.update(|cx| assert!(!card.read(cx).covered));
    on(cx, window, |window, cx| {
        window.click("delete", cx);
        window.render_frame(cx);
    });
    cx.update(|cx| assert_eq!(card.read(cx).accepted, 2));
}

#[gpui_kit::test]
fn a_max_w_full_button_trigger_shrinks_with_a_tooltip_too(cx: &mut TestAppContext) {
    use fluent_components::button::part as button_part;

    const EMAIL: &str = "a.very.long.name@example.com";
    for direction in [LayoutDirection::Ltr, LayoutDirection::Rtl] {
        for control in [FluentSize::Small, FluentSize::Medium] {
            cx.update(|cx| direction.set_global(cx));
            let measure = |cx: &mut TestAppContext, wrapped: bool| {
                let window = mount(cx, size(px(320.), px(240.)), move |_, cx| {
                    let button = Button::new("name")
                        .with_size(control)
                        .menu_button()
                        .max_w_full()
                        .label(EMAIL);
                    let item = if wrapped {
                        Tooltip::new("tip", EMAIL)
                            .trigger(button)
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
            let (row, wrapped_btn, wrapped_label) = measure(cx, true);
            let (_, bare_btn, bare_label) = measure(cx, false);
            assert_eq!(
                wrapped_btn.size, bare_btn.size,
                "{direction:?} {control:?}: wrapped button must match bare button"
            );
            assert_eq!(wrapped_label.size, bare_label.size);
            assert!(
                wrapped_btn.size.width <= row.size.width + px(0.5),
                "{direction:?} {control:?}: button {:?} must fit in 200px row {:?}",
                wrapped_btn,
                row
            );
        }
    }
    cx.update(|cx| LayoutDirection::Ltr.set_global(cx));
}
