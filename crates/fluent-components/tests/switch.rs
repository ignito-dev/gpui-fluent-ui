//! UI integration tests for [`fluent_components::Switch`].

mod common;

use std::{
    cell::{Cell, OnceCell, RefCell},
    rc::Rc,
    time::Duration,
};

use common::{SMALL_WINDOW, bounds_of, mount, on, reference};
use fluent_components::{FluentSize, Sizable as _, Switch, SwitchLabelPosition, switch::part};
use gpui_kit::base::{LayoutDirection, TestSupportExt as _};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    AnyWindowHandle, InteractiveElement as _, IntoElement as _, ParentElement as _, Pixels, Role,
    StatefulInteractiveElement as _, Styled as _, TestAppContext, Window, div, point, px,
};

const SIZES: [(FluentSize, &str); 2] =
    [(FluentSize::Medium, "medium"), (FluentSize::Small, "small")];

const POSITIONS: [(Option<SwitchLabelPosition>, &str); 4] = [
    (Some(SwitchLabelPosition::After), "label-after"),
    (Some(SwitchLabelPosition::Before), "label-before"),
    (Some(SwitchLabelPosition::Above), "label-above"),
    (None, "no-label"),
];

/// What the owner of a switch does with a requested change.
#[derive(Clone, Copy)]
enum Owner {
    /// Stores the requested value, so the next frame renders it.
    Applies,
    /// Records the request and leaves its own value alone.
    Ignores,
}

struct Mounted {
    window: AnyWindowHandle,
    /// Every value `on_change` reported, in order.
    requests: Rc<RefCell<Vec<bool>>>,
    /// The value the owner passes to the switch.
    checked: Rc<Cell<bool>>,
}

/// Mounts one labelled switch, `"switch"`, owned by test state.
fn mount_switch(
    cx: &mut TestAppContext,
    initial: bool,
    owner: Owner,
    configure: impl Fn(Switch) -> Switch + 'static,
) -> Mounted {
    let requests = Rc::new(RefCell::new(Vec::new()));
    let checked = Rc::new(Cell::new(initial));
    let window = mount(cx, SMALL_WINDOW, {
        let (requests, checked) = (requests.clone(), checked.clone());
        move |_, _| {
            let (requests, owned) = (requests.clone(), checked.clone());
            vec![
                configure(Switch::new("switch").label("Wi-Fi").checked(checked.get()))
                    .on_change(move |next: &bool, window, _| {
                        requests.borrow_mut().push(*next);
                        if matches!(owner, Owner::Applies) {
                            owned.set(*next);
                            window.refresh();
                        }
                    })
                    .into_any_element(),
            ]
        }
    });
    Mounted {
        window,
        requests,
        checked,
    }
}

fn is_focused(window: &Window, id: &'static str) -> bool {
    window.find(id).focused() == Some(true)
}

#[gpui_kit::test]
fn click_turns_the_switch_on_and_off(cx: &mut TestAppContext) {
    let mounted = mount_switch(cx, false, Owner::Applies, |s| s);

    on(cx, mounted.window, |window, cx| {
        window.click("switch", cx);
        assert_eq!(window.find("switch").checked(), Some(true));
        window.click("switch", cx);
        assert_eq!(window.find("switch").checked(), Some(false));
    });

    assert_eq!(*mounted.requests.borrow(), [true, false]);
}

#[gpui_kit::test]
fn space_and_enter_toggle(cx: &mut TestAppContext) {
    let mounted = mount_switch(cx, false, Owner::Applies, |s| s);

    on(cx, mounted.window, |window, cx| {
        window.press("tab", cx);
        assert!(is_focused(window, "switch"));
        window.press("space", cx);
        window.press("enter", cx);
    });

    assert_eq!(*mounted.requests.borrow(), [true, false]);
}

#[gpui_kit::test]
fn rendered_value_does_not_change_until_the_owner_applies_it(cx: &mut TestAppContext) {
    let mounted = mount_switch(cx, false, Owner::Ignores, |s| s);

    on(cx, mounted.window, |window, cx| {
        window.click("switch", cx);
        assert_eq!(window.find("switch").checked(), Some(false));
        window.click("switch", cx);
        assert_eq!(window.find("switch").checked(), Some(false));
    });

    assert_eq!(*mounted.requests.borrow(), [true, true]);
    assert!(!mounted.checked.get());
}

#[gpui_kit::test]
fn label_click_toggles_from_either_side(cx: &mut TestAppContext) {
    for position in [SwitchLabelPosition::After, SwitchLabelPosition::Before] {
        let mounted = mount_switch(cx, false, Owner::Applies, move |s| {
            s.with_label_position(position)
        });

        on(cx, mounted.window, |window, cx| {
            let root = bounds_of(window, "switch");
            let label = window.within("switch").find(part::LABEL).bounds();
            let in_label = point(
                label.center().x - root.origin.x,
                label.center().y - root.origin.y,
            );
            let track = window.within("switch").find(part::INDICATOR).bounds();
            assert!(!track.contains(&label.center()));
            window.click_at("switch", in_label, cx);
        });

        assert_eq!(*mounted.requests.borrow(), [true], "{position:?}");
    }
}

// ---------------------------------------------------------------------------
// Accessibility.
// ---------------------------------------------------------------------------

#[gpui_kit::test]
fn switch_is_exposed_with_the_switch_role_and_its_value(cx: &mut TestAppContext) {
    let off = mount_switch(cx, false, Owner::Applies, |s| s);
    on(cx, off.window, |window, _| {
        let switch = window.find("switch");
        assert_eq!(switch.role(), Some(Role::Switch));
        assert_eq!(switch.checked(), Some(false));
    });

    let on_ = mount_switch(cx, true, Owner::Applies, |s| s);
    on(cx, on_.window, |window, _| {
        assert_eq!(window.find("switch").checked(), Some(true));
    });
}

// A switch's visible label is its accessible name, unless the application
// gives it another.
#[gpui_kit::test]
fn switch_is_named_by_its_label_unless_given_a_name(cx: &mut TestAppContext) {
    let labelled = mount_switch(cx, false, Owner::Applies, |s| s);
    on(cx, labelled.window, |window, _| {
        assert_eq!(window.find("switch").label(), Some("Wi-Fi"));
    });

    let named = mount_switch(cx, false, Owner::Applies, |s| {
        s.accessibility_label("Wireless networking")
    });
    on(cx, named.window, |window, _| {
        assert_eq!(window.find("switch").label(), Some("Wireless networking"));
    });
}

#[gpui_kit::test]
fn switch_without_a_visible_label_takes_its_accessibility_label(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            Switch::new("switch")
                .accessibility_label("Wi-Fi")
                .into_any_element(),
        ]
    });

    on(cx, window, |window, _| {
        assert_eq!(window.find("switch").label(), Some("Wi-Fi"));
    });
}

#[gpui_kit::test]
fn disabled_switch_reports_nothing_on_click(cx: &mut TestAppContext) {
    let mounted = mount_switch(cx, false, Owner::Applies, |s| s.disabled(true));

    on(cx, mounted.window, |window, cx| {
        window.click("switch", cx);
        assert_eq!(window.find("switch").checked(), Some(false));
    });

    assert!(mounted.requests.borrow().is_empty());
}

#[gpui_kit::test]
fn disabled_switch_reports_nothing_on_space(cx: &mut TestAppContext) {
    let handle = Rc::new(OnceCell::new());
    let mounted = mount_switch(cx, false, Owner::Applies, {
        let handle = handle.clone();
        move |s| match handle.get() {
            Some(handle) => s.disabled(true).track_focus(handle),
            None => s.disabled(true),
        }
    });

    on(cx, mounted.window, |window, cx| {
        // The strongest attempt available: hand the switch focus directly,
        // which a user cannot do, then press the keys.
        let focus = cx.focus_handle();
        handle.set(focus.clone()).expect("set once");
        window.render_frame(cx);
        focus.focus(window, cx);
        window.press("space", cx);
        window.press("enter", cx);
    });

    assert!(mounted.requests.borrow().is_empty());
}

#[gpui_kit::test]
fn disabled_switch_is_exposed_as_disabled_and_keeps_its_value(cx: &mut TestAppContext) {
    let mounted = mount_switch(cx, true, Owner::Applies, |s| s.disabled(true));

    on(cx, mounted.window, |window, _| {
        let switch = window.find("switch");
        assert_eq!(switch.disabled(), Some(true));
        assert_eq!(switch.checked(), Some(true));
    });
}

#[gpui_kit::test]
fn tab_skips_a_disabled_switch(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            Switch::new("first").label("First").into_any_element(),
            Switch::new("disabled")
                .label("Disabled")
                .disabled(true)
                .into_any_element(),
            Switch::new("last").label("Last").into_any_element(),
        ]
    });

    on(cx, window, |window, cx| {
        window.press("tab", cx);
        assert!(is_focused(window, "first"));
        window.press("tab", cx);
        assert!(is_focused(window, "last"));
        assert_ne!(window.find("disabled").focused(), Some(true));
    });
}

#[gpui_kit::test]
fn tracked_focus_handle_receives_focus(cx: &mut TestAppContext) {
    let handle = Rc::new(OnceCell::new());
    let window = mount(cx, SMALL_WINDOW, {
        let handle = handle.clone();
        move |_, cx| {
            let handle = handle.get_or_init(|| cx.focus_handle()).clone();
            vec![
                Switch::new("switch")
                    .label("Wi-Fi")
                    .track_focus(&handle)
                    .into_any_element(),
            ]
        }
    });

    on(cx, window, |window, cx| {
        window.press("tab", cx);
        assert_eq!(window.focused(cx).as_ref(), handle.get());
    });
}

// ---------------------------------------------------------------------------
// Motion: the thumb slides over the theme's normal duration, and not at all
// under reduced motion.
// ---------------------------------------------------------------------------

/// Where the thumb is from the track's left edge.
fn thumb_offset(window: &mut Window) -> Pixels {
    let track = window.within("switch").find(part::INDICATOR).bounds();
    let thumb = window.within("switch").find(part::THUMB).bounds();
    thumb.left() - track.left()
}

fn frame_after(cx: &mut TestAppContext, window: AnyWindowHandle, elapsed: Duration) -> Pixels {
    cx.executor().advance_clock(elapsed);
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        thumb_offset(window)
    })
}

#[gpui_kit::test]
fn thumb_slides_to_the_far_end_over_the_normal_duration(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_reduce_motion(false));
    let mounted = mount_switch(cx, false, Owner::Applies, |s| s);
    let (start, end) = (px(1.), px(21.));
    let at_rest = on(cx, mounted.window, |window, _| thumb_offset(window));
    assert_eq!(at_rest, start);

    on(cx, mounted.window, |window, cx| window.click("switch", cx));
    // Part of the way through the theme's 200ms, the thumb is between its
    // two places...
    let midway = frame_after(cx, mounted.window, Duration::from_millis(100));
    assert!(
        midway > start && midway < end,
        "the thumb at 100ms is at {midway:?}"
    );
    // ...and once it is over, at the far end.
    let settled = frame_after(cx, mounted.window, Duration::from_millis(150));
    assert_eq!(settled, end);
}

#[gpui_kit::test]
fn thumb_moves_at_once_under_reduced_motion(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_reduce_motion(true));
    let mounted = mount_switch(cx, false, Owner::Applies, |s| s);

    on(cx, mounted.window, |window, cx| window.click("switch", cx));
    let first = frame_after(cx, mounted.window, Duration::ZERO);
    assert_eq!(first, px(21.));
}

// ---------------------------------------------------------------------------
// Layout contract, against `reference/manifests/switch.json`.
// ---------------------------------------------------------------------------

/// Asserts a length is the reference's, which the manifest writes to two
/// decimal places.
fn assert_near(found: Pixels, want: Pixels, context: &str) {
    assert!(
        (found - want).abs() < px(0.01),
        "{context}: {found:?}, want {want:?}"
    );
}

fn case_name(value: &str, size: &str, position: &str) -> String {
    format!("switch/{value}/{size}/{position}/rest")
}

fn mount_layouts(cx: &mut TestAppContext, checked: bool) -> AnyWindowHandle {
    mount(cx, SMALL_WINDOW, move |_, _| {
        SIZES
            .iter()
            .flat_map(|(size, size_name)| {
                POSITIONS.iter().map(move |(position, position_name)| {
                    let switch = Switch::new(format!("{size_name}/{position_name}"))
                        .checked(checked)
                        .with_size(*size);
                    match position {
                        Some(position) => switch.label("Switch").with_label_position(*position),
                        None => switch.accessibility_label("Switch"),
                    }
                    .into_any_element()
                })
            })
            .collect()
    })
}

#[gpui_kit::test]
fn track_and_thumb_sit_where_the_reference_puts_them(cx: &mut TestAppContext) {
    for (checked, value) in [(false, "unchecked"), (true, "checked")] {
        let window = mount_layouts(cx, checked);

        on(cx, window, |window, _| {
            for (_, size) in SIZES {
                for (_, position) in POSITIONS {
                    let id = format!("{size}/{position}");
                    let case = reference().case(&case_name(value, size, position));
                    let root = bounds_of(window, id.clone());
                    let track = window.within(id.clone()).find(part::INDICATOR).bounds();
                    let thumb = window.within(id.clone()).find(part::THUMB).bounds();
                    let context = format!("{value} {id}");

                    assert_eq!(root.size.height, case.rendered().height, "{context} height");

                    let expected = case.part("indicator");
                    let offset = expected.offset().expect("the track's place");
                    assert_eq!(track.size, expected.rendered(), "{context} track");
                    assert_eq!(track.top() - root.top(), offset.y, "{context} track top");
                    // Before a label, the track's place follows the label's
                    // width, which is the browser's in the reference: it is
                    // checked from the root's far end instead.
                    let left = if position == "label-before" {
                        root.size.width - (case.rendered().width - offset.x)
                    } else {
                        offset.x
                    };
                    assert_near(
                        track.left() - root.left(),
                        left,
                        &format!("{context} track left"),
                    );

                    let expected = case.part("thumb");
                    let thumb_offset = expected.offset().expect("the thumb's place");
                    assert_eq!(thumb.size, expected.rendered(), "{context} thumb");
                    assert_near(
                        thumb.left() - track.left(),
                        thumb_offset.x - offset.x,
                        &format!("{context} thumb along the track"),
                    );
                    assert_near(
                        thumb.top() - track.top(),
                        thumb_offset.y - offset.y,
                        &format!("{context} thumb across the track"),
                    );
                }
            }
        });
    }
}

#[gpui_kit::test]
fn switch_without_a_label_is_the_track_and_its_margins(cx: &mut TestAppContext) {
    let window = mount_layouts(cx, false);

    on(cx, window, |window, _| {
        for (_, size) in SIZES {
            let expected = reference().case(&case_name("unchecked", size, "no-label"));
            assert_eq!(
                bounds_of(window, format!("{size}/no-label")).size,
                expected.rendered(),
                "{size}"
            );
        }
    });
}

// A change the switch reports is the switch's alone: a clickable element
// around it does not act on the click as well.
#[gpui_kit::test]
fn a_click_on_a_switch_does_not_reach_a_clickable_parent(cx: &mut TestAppContext) {
    let changes = Rc::new(Cell::new(0));
    let parent_clicks = Rc::new(Cell::new(0));
    let window = mount(cx, SMALL_WINDOW, {
        let (changes, parent_clicks) = (changes.clone(), parent_clicks.clone());
        move |_, _| {
            let (changes, parent_clicks) = (changes.clone(), parent_clicks.clone());
            vec![
                div()
                    .id("row")
                    .test_support()
                    .p(px(8.))
                    .on_click(move |_, _, _| parent_clicks.set(parent_clicks.get() + 1))
                    .child(
                        Switch::new("control")
                            .label("Label")
                            .on_change(move |_, _, _| changes.set(changes.get() + 1)),
                    )
                    .into_any_element(),
            ]
        }
    });

    on(cx, window, |window, cx| window.click("control", cx));
    assert_eq!((changes.get(), parent_clicks.get()), (1, 0));

    // The parent still hears a click on itself.
    on(cx, window, |window, cx| {
        window.click_at("row", point(px(2.), px(2.)), cx)
    });
    assert_eq!((changes.get(), parent_clicks.get()), (1, 1));
}

// A switch taken out of the Tab order is passed by, and still answers the
// pointer.
#[gpui_kit::test]
fn a_switch_that_is_no_tab_stop_is_passed_by(cx: &mut TestAppContext) {
    let changes = Rc::new(Cell::new(0));
    let window = mount(cx, SMALL_WINDOW, {
        let changes = changes.clone();
        move |_, _| {
            let changes = changes.clone();
            vec![
                Switch::new("skipped")
                    .label("Skipped")
                    .tab_stop(false)
                    .on_change(move |_, _, _| changes.set(changes.get() + 1))
                    .into_any_element(),
                Switch::new("next").label("Next").into_any_element(),
            ]
        }
    });

    on(cx, window, |window, cx| {
        window.press("tab", cx);
        assert!(!is_focused(window, "skipped"));
        assert!(is_focused(window, "next"));
        window.click("skipped", cx);
    });
    assert_eq!(changes.get(), 1);
}

// Fluent's LabelWrapping story: a label too long for the width the switch
// may take wraps under itself, and the track stays at the first line.
#[gpui_kit::test]
fn a_label_wider_than_the_switch_wraps(cx: &mut TestAppContext) {
    use fluent_components::switch::part;
    use gpui_kit::{ParentElement as _, Styled as _, div, px};

    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            div()
                .flex()
                .child(
                    Switch::new("wrapping")
                        .label("Here is an example of a Switch with a long label")
                        .max_w(px(200.)),
                )
                .into_any_element(),
        ]
    });
    on(cx, window, |window, _| {
        let switch = bounds_of(window, "wrapping");
        let label = bounds_of(window, part::LABEL);
        assert_eq!(switch.size.width, px(200.));
        assert!(label.right() <= switch.right(), "the label stays inside");
        assert!(
            label.size.height >= px(40.),
            "the label is two lines or more"
        );
    });
}

// ---------------------------------------------------------------------------
// Required.
// ---------------------------------------------------------------------------

// The mark is the label's: a `*` after the text, which makes the switch
// wider by the mark and its gap and changes nothing else. How wide a text is
// depends on the font, which the reference suite checks.
#[gpui_kit::test]
fn a_required_switch_marks_its_label(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            Switch::new("needed")
                .label("Switch")
                .required(true)
                .into_any_element(),
            Switch::new("plain").label("Switch").into_any_element(),
        ]
    });

    on(cx, window, |window, _| {
        let required = bounds_of(window, "needed");
        let plain = bounds_of(window, "plain");
        let wanted = reference().case("switch/required/medium/label-after/rest");
        assert_eq!(required.size.height, wanted.rendered().height);
        assert_eq!(required.size.height, plain.size.height);

        let label = window.within("needed").find(part::LABEL).bounds();
        let marker = window.within("needed").find(part::REQUIRED).bounds();
        assert!(marker.left() > label.left() && marker.right() <= label.right() + px(1.));
        // The switch is wider by the mark, to the pixel a label's width is
        // rounded up to.
        let wider = required.size.width - plain.size.width;
        assert!((wider - marker.size.width).abs() <= px(1.), "{wider:?}");
        // The mark is on the label's line.
        assert_eq!(marker.top(), label.top());
        assert_eq!(
            marker.size.height,
            wanted.part("required").length("lineHeight")
        );
        // The track is where the plain switch's is.
        assert_eq!(
            window
                .within("needed")
                .find(part::INDICATOR)
                .bounds()
                .origin
                - required.origin,
            window.within("plain").find(part::INDICATOR).bounds().origin - plain.origin,
        );
        assert!(window.within("plain").try_find(part::REQUIRED).is_none());
    });
}

// GPUI has no required flag, so a required switch says it in its
// description, as a Field does for its control; a switch that is not
// required has no description.
#[gpui_kit::test]
fn a_required_switch_says_so_in_its_description(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            Switch::new("needed")
                .label("Wi-Fi")
                .required(true)
                .into_any_element(),
            Switch::new("plain").label("Wi-Fi").into_any_element(),
            // With no label there is no mark to draw; it is still said.
            Switch::new("bare")
                .accessibility_label("Wi-Fi")
                .required(true)
                .into_any_element(),
        ]
    });

    on(cx, window, |window, _| {
        let required = window.find("needed");
        assert_eq!(required.role(), Some(Role::Switch));
        assert_eq!(required.label(), Some("Wi-Fi"));
        assert_eq!(required.description(), Some("Required"));
        assert_eq!(window.find("plain").description(), None);
        assert_eq!(window.find("bare").description(), Some("Required"));
        assert!(window.within("bare").try_find(part::REQUIRED).is_none());
    });

    assert!(Switch::new("a").required(true).is_required());
    assert!(!Switch::new("b").is_required());
}

// A required label is still part of the switch: a click on it, or on its
// mark, toggles.
#[gpui_kit::test]
fn a_click_on_a_required_label_toggles(cx: &mut TestAppContext) {
    let mounted = mount_switch(cx, false, Owner::Applies, |s| s.required(true));

    on(cx, mounted.window, |window, cx| {
        let root = bounds_of(window, "switch");
        let marker = window.within("switch").find(part::REQUIRED).bounds();
        window.click_at("switch", marker.center() - root.origin, cx);
        assert_eq!(window.find("switch").checked(), Some(true));
        let label = window.within("switch").find(part::LABEL).bounds();
        window.click_at(
            "switch",
            point(label.left() - root.left() + px(2.), px(18.)),
            cx,
        );
        assert_eq!(window.find("switch").checked(), Some(false));
    });
    assert_eq!(*mounted.requests.borrow(), [true, false]);
}

// The mark greys with a disabled switch's label.
#[gpui_kit::test]
fn a_disabled_required_switch_keeps_its_mark_and_refuses_the_click(cx: &mut TestAppContext) {
    let mounted = mount_switch(cx, false, Owner::Applies, |s| {
        s.required(true).disabled(true)
    });

    on(cx, mounted.window, |window, cx| {
        assert!(window.within("switch").try_find(part::REQUIRED).is_some());
        assert_eq!(window.find("switch").description(), Some("Required"));
        window.click("switch", cx);
    });
    assert!(mounted.requests.borrow().is_empty());
}

// Large is not a Fluent Switch size (its sizes are small and medium); it is
// drawn as medium.
#[gpui_kit::test]
fn large_is_drawn_as_medium(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        [("medium", FluentSize::Medium), ("large", FluentSize::Large)]
            .map(|(id, size)| {
                Switch::new(id)
                    .label("Wi-Fi")
                    .with_size(size)
                    .into_any_element()
            })
            .into()
    });
    on(cx, window, |window, _| {
        let mut track = |id: &'static str| window.within(id).find(part::INDICATOR).bounds().size;
        assert_eq!(track("large"), track("medium"));
        assert_eq!(track("large").width, px(40.));
        assert_eq!(
            bounds_of(window, "large").size,
            bounds_of(window, "medium").size
        );
    });
}

#[gpui_kit::test]
fn rtl_mirrors_switch_label_order_above_alignment_and_thumb_travel(cx: &mut TestAppContext) {
    // Label After + unchecked vs checked: track starts on the right in RTL,
    // label on the left; thumb sits on the right when off and moves left when on.
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            Switch::new("after-off")
                .label("Wi-Fi")
                .with_label_position(SwitchLabelPosition::After)
                .checked(false)
                .into_any_element(),
            Switch::new("after-on")
                .label("Wi-Fi")
                .with_label_position(SwitchLabelPosition::After)
                .checked(true)
                .into_any_element(),
            Switch::new("before-off")
                .label("Bluetooth")
                .with_label_position(SwitchLabelPosition::Before)
                .checked(false)
                .into_any_element(),
            Switch::new("above")
                .label("Airplane mode")
                .with_label_position(SwitchLabelPosition::Above)
                .checked(false)
                .w(px(200.))
                .into_any_element(),
        ]
    });

    // Verify LTR baseline first.
    on(cx, window, |window, _| {
        let track = window.within("after-off").find(part::INDICATOR).bounds();
        let label = window.within("after-off").find(part::LABEL).bounds();
        let thumb_off = window.within("after-off").find(part::THUMB).bounds();
        let thumb_on = window.within("after-on").find(part::THUMB).bounds();
        assert!(track.left() < label.left());
        assert!(thumb_off.left() < thumb_on.left());
    });

    cx.update(|cx| LayoutDirection::Rtl.set_global(cx));
    on(cx, window, |window, cx| {
        window.render_frame(cx);

        // After: track moves to the right of the label.
        let track_after = window.within("after-off").find(part::INDICATOR).bounds();
        let label_after = window.within("after-off").find(part::LABEL).bounds();
        assert!(
            track_after.left() > label_after.left(),
            "After label should sit to the left of the track in RTL: track={track_after:?}, label={label_after:?}"
        );

        // Before: label moves to the right of the track.
        let track_before = window.within("before-off").find(part::INDICATOR).bounds();
        let label_before = window.within("before-off").find(part::LABEL).bounds();
        assert!(
            label_before.left() > track_before.left(),
            "Before label should sit to the right of the track in RTL: track={track_before:?}, label={label_before:?}"
        );

        // Thumb starts on the right when off and moves left when on.
        let track_off = window.within("after-off").find(part::INDICATOR).bounds();
        let thumb_off = window.within("after-off").find(part::THUMB).bounds();
        let track_on = window.within("after-on").find(part::INDICATOR).bounds();
        let thumb_on = window.within("after-on").find(part::THUMB).bounds();
        assert!(
            thumb_off.center().x > track_off.center().x,
            "unchecked thumb should rest on the right half in RTL: track={track_off:?}, thumb={thumb_off:?}"
        );
        assert!(
            thumb_on.center().x < track_on.center().x,
            "checked thumb should move to the left half in RTL: track={track_on:?}, thumb={thumb_on:?}"
        );

        // Above: both label and track align to the right edge of the wide switch.
        let root_above = bounds_of(window, "above");
        let track_above = window.within("above").find(part::INDICATOR).bounds();
        assert!(
            track_above.center().x > root_above.center().x,
            "Above switch track should align to the right edge in RTL: root={root_above:?}, track={track_above:?}"
        );
    });
    cx.update(|cx| LayoutDirection::Ltr.set_global(cx));
}
