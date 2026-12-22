//! UI integration tests for [`fluent_components::Radio`] and
//! [`fluent_components::RadioGroup`].

mod common;

use std::{
    cell::{Cell, OnceCell, RefCell},
    rc::Rc,
};

use common::{SMALL_WINDOW, announced, announced_node, bounds_of, mount, on, reference};
use fluent_components::{
    Checkbox, Field, FluentSize, Radio, RadioGroup, RadioGroupLayout, RadioLabelPosition,
    Sizable as _, change_control_size, radio::part,
};
use gpui_kit::base::{LayoutDirection, TestSupportExt as _};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    AnyWindowHandle, InteractiveElement as _, IntoElement as _, ParentElement as _, Role,
    StatefulInteractiveElement as _, Styled as _, TestAppContext, Window, div, point, px,
};
use serde_json::Value;

/// What the owner of a radio does with a requested change.
#[derive(Clone, Copy)]
enum Owner {
    /// Stores the request, so the next frame renders it.
    Applies,
    /// Records the request and leaves its own state alone.
    Ignores,
}

struct Mounted {
    window: AnyWindowHandle,
    /// Every value `on_change` reported, in order.
    requests: Rc<RefCell<Vec<bool>>>,
    /// The value the owner passes to the radio.
    checked: Rc<Cell<bool>>,
}

/// Mounts one labelled radio, `"radio"`, owned by test state.
fn mount_radio(
    cx: &mut TestAppContext,
    initial: bool,
    owner: Owner,
    configure: impl Fn(Radio) -> Radio + 'static,
) -> Mounted {
    let requests = Rc::new(RefCell::new(Vec::new()));
    let checked = Rc::new(Cell::new(initial));
    let window = mount(cx, SMALL_WINDOW, {
        let (requests, checked) = (requests.clone(), checked.clone());
        move |_, _| {
            let (requests, owned) = (requests.clone(), checked.clone());
            vec![
                configure(Radio::new("radio").label("Compact").checked(checked.get()))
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
fn click_asks_to_be_checked(cx: &mut TestAppContext) {
    let mounted = mount_radio(cx, false, Owner::Applies, |r| r);

    on(cx, mounted.window, |window, cx| {
        window.click("radio", cx);
        assert_eq!(window.find("radio").checked(), Some(true));
    });

    assert_eq!(*mounted.requests.borrow(), [true]);
}

#[gpui_kit::test]
fn checked_radio_cannot_be_unchecked_by_activating_it(cx: &mut TestAppContext) {
    let mounted = mount_radio(cx, true, Owner::Applies, |r| r);

    on(cx, mounted.window, |window, cx| {
        window.click("radio", cx);
        window.press("tab", cx);
        window.press("space", cx);
        assert_eq!(window.find("radio").checked(), Some(true));
    });

    assert!(mounted.requests.borrow().is_empty());
}

#[gpui_kit::test]
fn space_asks_to_be_checked(cx: &mut TestAppContext) {
    let mounted = mount_radio(cx, false, Owner::Applies, |r| r);

    on(cx, mounted.window, |window, cx| {
        window.press("tab", cx);
        assert!(is_focused(window, "radio"));
        window.press("space", cx);
    });

    assert_eq!(*mounted.requests.borrow(), [true]);
}

#[gpui_kit::test]
fn rendered_value_does_not_change_until_the_owner_applies_it(cx: &mut TestAppContext) {
    let mounted = mount_radio(cx, false, Owner::Ignores, |r| r);

    on(cx, mounted.window, |window, cx| {
        window.click("radio", cx);
        assert_eq!(window.find("radio").checked(), Some(false));
        // Still unchecked, so a second activation asks again.
        window.click("radio", cx);
        assert_eq!(window.find("radio").checked(), Some(false));
    });

    assert_eq!(*mounted.requests.borrow(), [true, true]);
    assert!(!mounted.checked.get());
}

#[gpui_kit::test]
fn label_click_checks(cx: &mut TestAppContext) {
    let mounted = mount_radio(cx, false, Owner::Applies, |r| r);

    on(cx, mounted.window, |window, cx| {
        let root = bounds_of(window, "radio");
        let indicator = window.within("radio").find(part::INDICATOR).bounds();
        // A point in the label, well clear of the circle and its margin.
        let in_label = point(root.size.width - px(12.), root.size.height / 2.);
        assert!(root.origin.x + in_label.x > indicator.right() + px(8.));
        window.click_at("radio", in_label, cx);
    });

    assert_eq!(*mounted.requests.borrow(), [true]);
}

#[gpui_kit::test]
fn label_below_click_checks(cx: &mut TestAppContext) {
    let mounted = mount_radio(cx, false, Owner::Applies, |r| {
        r.with_label_position(RadioLabelPosition::Below)
    });

    on(cx, mounted.window, |window, cx| {
        let root = bounds_of(window, "radio");
        let indicator = window.within("radio").find(part::INDICATOR).bounds();
        let in_label = point(root.size.width / 2., root.size.height - px(12.));
        assert!(root.origin.y + in_label.y > indicator.bottom() + px(4.));
        window.click_at("radio", in_label, cx);
    });

    assert_eq!(*mounted.requests.borrow(), [true]);
}

// ---------------------------------------------------------------------------
// Accessibility.
// ---------------------------------------------------------------------------

#[gpui_kit::test]
fn radio_is_exposed_with_the_radio_role_and_its_value(cx: &mut TestAppContext) {
    let unchecked = mount_radio(cx, false, Owner::Applies, |r| r);
    on(cx, unchecked.window, |window, _| {
        let radio = window.find("radio");
        assert_eq!(radio.role(), Some(Role::RadioButton));
        assert_eq!(radio.checked(), Some(false));
        assert_eq!(radio.selected(), Some(false));
    });

    let checked = mount_radio(cx, true, Owner::Applies, |r| r);
    on(cx, checked.window, |window, _| {
        let radio = window.find("radio");
        assert_eq!(radio.checked(), Some(true));
        assert_eq!(radio.selected(), Some(true));
    });
}

// A radio's visible label is its accessible name, unless the application
// gives it another.
#[gpui_kit::test]
fn radio_is_named_by_its_label_unless_given_a_name(cx: &mut TestAppContext) {
    let labelled = mount_radio(cx, false, Owner::Applies, |r| r);
    on(cx, labelled.window, |window, _| {
        assert_eq!(window.find("radio").label(), Some("Compact"));
    });

    let named = mount_radio(cx, false, Owner::Applies, |r| {
        r.accessibility_label("Compact density")
    });
    on(cx, named.window, |window, _| {
        assert_eq!(window.find("radio").label(), Some("Compact density"));
    });
}

#[gpui_kit::test]
fn radio_without_a_visible_label_takes_its_accessibility_label(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            Radio::new("radio")
                .accessibility_label("Compact")
                .into_any_element(),
        ]
    });

    on(cx, window, |window, _| {
        assert_eq!(window.find("radio").label(), Some("Compact"));
    });
}

#[gpui_kit::test]
fn disabled_radio_reports_nothing_on_click(cx: &mut TestAppContext) {
    let mounted = mount_radio(cx, false, Owner::Applies, |r| r.disabled(true));

    on(cx, mounted.window, |window, cx| {
        window.click("radio", cx);
        assert_eq!(window.find("radio").checked(), Some(false));
    });

    assert!(mounted.requests.borrow().is_empty());
}

#[gpui_kit::test]
fn disabled_radio_reports_nothing_on_space(cx: &mut TestAppContext) {
    let handle = Rc::new(OnceCell::new());
    let mounted = mount_radio(cx, false, Owner::Applies, {
        let handle = handle.clone();
        move |r| match handle.get() {
            Some(handle) => r.disabled(true).track_focus(handle),
            None => r.disabled(true),
        }
    });

    on(cx, mounted.window, |window, cx| {
        // The strongest attempt available: hand the radio focus directly,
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
fn disabled_radio_is_exposed_as_disabled_and_keeps_its_value(cx: &mut TestAppContext) {
    let mounted = mount_radio(cx, true, Owner::Applies, |r| r.disabled(true));

    on(cx, mounted.window, |window, _| {
        let radio = window.find("radio");
        assert_eq!(radio.disabled(), Some(true));
        assert_eq!(radio.checked(), Some(true));
    });
}

#[gpui_kit::test]
fn tab_skips_a_disabled_radio(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            Radio::new("first").label("First").into_any_element(),
            Radio::new("disabled")
                .label("Disabled")
                .disabled(true)
                .into_any_element(),
            Radio::new("last").label("Last").into_any_element(),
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
                Radio::new("radio")
                    .label("Compact")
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
// The group: one tab stop, arrows move the choice.
// ---------------------------------------------------------------------------

const ITEMS: [&str; 3] = ["first", "second", "third"];

struct MountedGroup {
    window: AnyWindowHandle,
    /// Every index the group's `on_change` reported, in order.
    requests: Rc<RefCell<Vec<usize>>>,
}

/// Mounts a group of three radios between two plain tab stops, `"before"` and
/// `"after"`. The owner applies every request.
fn mount_group(
    cx: &mut TestAppContext,
    initial: Option<usize>,
    configure: impl Fn(RadioGroup) -> RadioGroup + 'static,
    radio: impl Fn(usize, Radio) -> Radio + 'static,
) -> MountedGroup {
    let requests = Rc::new(RefCell::new(Vec::new()));
    let selected = Rc::new(Cell::new(initial));
    let window =
        mount(cx, SMALL_WINDOW, {
            let requests = requests.clone();
            move |_, _| {
                let (requests, owned) = (requests.clone(), selected.clone());
                // A checkbox is a plain tab stop whose focus a test can read.
                let stop = |id: &'static str| Checkbox::new(id).into_any_element();
                vec![
                    stop("before"),
                    configure(
                        RadioGroup::new("group")
                            .accessibility_label("Position")
                            .radios(ITEMS.iter().enumerate().map(|(index, id)| {
                                radio(index, Radio::new(*id).label(label_of(id)))
                            }))
                            .selected_index(selected.get()),
                    )
                    .on_change(move |index: &usize, window, _| {
                        requests.borrow_mut().push(*index);
                        owned.set(Some(*index));
                        window.refresh();
                    })
                    .into_any_element(),
                    stop("after"),
                ]
            }
        });
    MountedGroup { window, requests }
}

/// The label of a test radio: its id with a capital.
fn label_of(id: &str) -> String {
    let mut label = id.to_owned();
    label[..1].make_ascii_uppercase();
    label
}

fn checked(window: &Window) -> Vec<bool> {
    ITEMS
        .iter()
        .map(|id| window.find(*id).checked() == Some(true))
        .collect()
}

#[gpui_kit::test]
fn tab_enters_the_group_on_the_checked_radio_and_leaves_it(cx: &mut TestAppContext) {
    let mounted = mount_group(cx, Some(1), |g| g, |_, r| r);

    on(cx, mounted.window, |window, cx| {
        window.press("tab", cx);
        assert!(is_focused(window, "before"));
        window.press("tab", cx);
        assert!(is_focused(window, "second"));
        // One tab stop: the next Tab is out of the group, not to "third".
        window.press("tab", cx);
        assert!(is_focused(window, "after"));
        window.press("shift-tab", cx);
        assert!(is_focused(window, "second"));
        window.press("shift-tab", cx);
        assert!(is_focused(window, "before"));
    });

    assert!(mounted.requests.borrow().is_empty());
}

#[gpui_kit::test]
fn tab_enters_a_group_with_no_choice_on_its_first_radio(cx: &mut TestAppContext) {
    let mounted = mount_group(cx, None, |g| g, |_, r| r);

    on(cx, mounted.window, |window, cx| {
        window.press("tab", cx);
        window.press("tab", cx);
        assert!(is_focused(window, "first"));
        assert_eq!(checked(window), [false, false, false]);
        window.press("tab", cx);
        assert!(is_focused(window, "after"));
    });
}

#[gpui_kit::test]
fn arrows_move_the_choice_and_wrap(cx: &mut TestAppContext) {
    let mounted = mount_group(cx, Some(1), |g| g, |_, r| r);

    on(cx, mounted.window, |window, cx| {
        window.press("tab", cx);
        window.press("tab", cx);
        window.press("down", cx);
        assert!(is_focused(window, "third"));
        assert_eq!(checked(window), [false, false, true]);
        // Past the last radio is the first.
        window.press("down", cx);
        assert!(is_focused(window, "first"));
        assert_eq!(checked(window), [true, false, false]);
        // And before the first is the last.
        window.press("up", cx);
        assert!(is_focused(window, "third"));
        window.press("left", cx);
        assert!(is_focused(window, "second"));
        window.press("right", cx);
        assert!(is_focused(window, "third"));
        assert_eq!(checked(window), [false, false, true]);
    });

    assert_eq!(*mounted.requests.borrow(), [2, 0, 2, 1, 2]);
}

#[gpui_kit::test]
fn arrows_skip_a_disabled_radio(cx: &mut TestAppContext) {
    let mounted = mount_group(cx, Some(0), |g| g, |index, r| r.disabled(index == 1));

    on(cx, mounted.window, |window, cx| {
        window.press("tab", cx);
        window.press("tab", cx);
        assert!(is_focused(window, "first"));
        window.press("down", cx);
        assert!(is_focused(window, "third"));
        assert_eq!(checked(window), [false, false, true]);
        window.press("up", cx);
        assert!(is_focused(window, "first"));
    });

    assert_eq!(*mounted.requests.borrow(), [2, 0]);
}

#[gpui_kit::test]
fn the_group_stays_one_tab_stop_after_the_choice_moves(cx: &mut TestAppContext) {
    let mounted = mount_group(cx, Some(0), |g| g, |_, r| r);

    on(cx, mounted.window, |window, cx| {
        window.press("tab", cx);
        window.press("tab", cx);
        window.press("down", cx);
        assert!(is_focused(window, "second"));
        window.press("tab", cx);
        assert!(is_focused(window, "after"));
        // Back in, on the radio that is now checked.
        window.press("shift-tab", cx);
        assert!(is_focused(window, "second"));
    });
}

#[gpui_kit::test]
fn clicking_a_radio_of_a_group_reports_its_index(cx: &mut TestAppContext) {
    let mounted = mount_group(cx, Some(1), |g| g, |_, r| r);

    on(cx, mounted.window, |window, cx| {
        window.click("third", cx);
        assert_eq!(checked(window), [false, false, true]);
        // The checked radio asks for nothing.
        window.click("third", cx);
    });

    assert_eq!(*mounted.requests.borrow(), [2]);
}

#[gpui_kit::test]
fn a_radio_of_a_group_still_hears_its_own_change(cx: &mut TestAppContext) {
    let own = Rc::new(Cell::new(0));
    let mounted = mount_group(cx, Some(0), |g| g, {
        let own = own.clone();
        move |index, r| {
            let own = own.clone();
            match index {
                2 => r.on_change(move |_, _, _| own.set(own.get() + 1)),
                _ => r,
            }
        }
    });

    on(cx, mounted.window, |window, cx| window.click("third", cx));

    assert_eq!(own.get(), 1);
    assert_eq!(*mounted.requests.borrow(), [2]);
}

#[gpui_kit::test]
fn disabled_group_disables_every_radio_and_is_no_tab_stop(cx: &mut TestAppContext) {
    let mounted = mount_group(cx, Some(1), |g| g.disabled(true), |_, r| r);

    on(cx, mounted.window, |window, cx| {
        for id in ITEMS {
            assert_eq!(window.find(id).disabled(), Some(true), "{id}");
        }
        // The choice is kept and still read.
        assert_eq!(checked(window), [false, true, false]);
        window.click("third", cx);
        window.press("tab", cx);
        assert!(is_focused(window, "before"));
        window.press("tab", cx);
        assert!(is_focused(window, "after"));
    });

    assert!(mounted.requests.borrow().is_empty());
}

#[gpui_kit::test]
fn group_names_each_radio_by_its_label(cx: &mut TestAppContext) {
    let mounted = mount_group(cx, Some(1), |g| g, |_, r| r);

    on(cx, mounted.window, |window, _| {
        for (id, label) in ITEMS.iter().zip(["First", "Second", "Third"]) {
            let radio = window.find(*id);
            assert_eq!(radio.role(), Some(Role::RadioButton));
            assert_eq!(radio.label(), Some(label));
        }
    });
}

#[gpui_kit::test]
fn every_radio_says_its_place_from_zero_and_the_group_says_how_many(cx: &mut TestAppContext) {
    let mounted = mount_group(cx, Some(1), |g| g, |_, r| r);
    let nodes = announced(cx, mounted.window);

    // AccessKit counts places from 0 and reads the size from the group.
    assert_eq!(
        announced_node(&nodes, "group")["size_of_set"].as_u64(),
        Some(ITEMS.len() as u64)
    );
    for (place, id) in ITEMS.iter().enumerate() {
        let aria = announced_node(&nodes, id);
        assert_eq!(aria["position_in_set"].as_u64(), Some(place as u64), "{id}");
        // The group owns the size of the set. AccessKit ignores an item's
        // size inside a group, so the item must not carry one.
        assert_eq!(aria["size_of_set"], Value::Null, "{id}");
    }
}

#[gpui_kit::test]
fn a_standalone_radio_says_its_place_and_the_size_of_its_set(cx: &mut TestAppContext) {
    let mounted = mount_radio(cx, false, Owner::Applies, |r| r.with_position_in_set(2, 3));
    let nodes = announced(cx, mounted.window);
    let aria = announced_node(&nodes, "radio");
    assert_eq!(aria["position_in_set"].as_u64(), Some(1));
    assert_eq!(aria["size_of_set"].as_u64(), Some(3));
}

#[gpui_kit::test]
fn an_empty_radio_group_still_reports_size_of_set_zero(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            RadioGroup::new("empty-group")
                .accessibility_label("Empty choices")
                .into_any_element(),
        ]
    });
    let nodes = announced(cx, window);
    assert_eq!(
        announced_node(&nodes, "empty-group")["size_of_set"].as_u64(),
        Some(0)
    );
}

// ---------------------------------------------------------------------------
// Layout contract, against `reference/manifests/radio.json`.
// ---------------------------------------------------------------------------

fn mount_positions(cx: &mut TestAppContext, is_checked: bool) -> AnyWindowHandle {
    mount(cx, SMALL_WINDOW, move |_, _| {
        vec![
            Radio::new("label-after")
                .label("Radio")
                .checked(is_checked)
                .into_any_element(),
            Radio::new("label-below")
                .label("Radio")
                .with_label_position(RadioLabelPosition::Below)
                .checked(is_checked)
                .into_any_element(),
            Radio::new("no-label")
                .accessibility_label("Radio")
                .checked(is_checked)
                .into_any_element(),
        ]
    })
}

#[gpui_kit::test]
fn radio_size_prefers_explicit_then_group_then_application(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            Radio::new("standalone").label("Daily").into_any_element(),
            RadioGroup::new("inherited")
                .radio(Radio::new("unset").label("Daily"))
                .radio(Radio::new("fixed").medium().label("Weekly"))
                .into_any_element(),
            RadioGroup::new("compact")
                .small()
                .radio(Radio::new("small").label("Daily"))
                .radio(Radio::new("override").medium().label("Weekly"))
                .into_any_element(),
        ]
    });
    for (size, height) in [
        (FluentSize::Small, px(24.)),
        (FluentSize::Large, px(32.)),
        (FluentSize::Medium, px(32.)),
    ] {
        cx.update(|cx| change_control_size(size, cx));
        on(cx, window, |window, cx| {
            window.render_frame(cx);
            for id in ["standalone", "unset"] {
                assert_eq!(bounds_of(window, id).size.height, height);
            }
            for id in ["fixed", "override"] {
                assert_eq!(bounds_of(window, id).size.height, px(32.));
            }
            assert_eq!(bounds_of(window, "small").size.height, px(24.));
            assert_eq!(
                window
                    .within("small")
                    .find(part::LABEL)
                    .bounds()
                    .size
                    .height,
                px(16.)
            );
        });
    }
}

#[gpui_kit::test]
fn compact_radio_keeps_both_lines_inside_the_click_target(cx: &mut TestAppContext) {
    for position in [RadioLabelPosition::After, RadioLabelPosition::Below] {
        let mounted = mount_radio(cx, false, Owner::Applies, move |radio| {
            radio
                .small()
                .with_label_position(position)
                .subtext("Fits more rows")
        });
        on(cx, mounted.window, |window, cx| {
            let root = bounds_of(window, "radio");
            let indicator = window.within("radio").find(part::INDICATOR).bounds();
            let label = window.within("radio").find(part::LABEL).bounds();
            let subtext = window.within("radio").find(part::SUBTEXT).bounds();
            assert_eq!(indicator.size.height, px(16.));
            assert_eq!(label.size.height, px(32.));
            assert!(subtext.top() >= label.top() + px(16.));
            assert!(subtext.bottom() <= label.bottom() && label.bottom() <= root.bottom());
            match position {
                RadioLabelPosition::After => {
                    assert_eq!(root.size.height, px(40.));
                    assert_eq!(indicator.top(), label.top());
                }
                RadioLabelPosition::Below => assert!(label.top() > indicator.bottom()),
            }
            window.click_at("radio", subtext.center() - root.origin, cx);
        });
        assert_eq!(*mounted.requests.borrow(), [true]);
    }
}

#[gpui_kit::test]
fn radio_indicator_sits_where_the_reference_puts_it(cx: &mut TestAppContext) {
    let window = mount_positions(cx, false);

    on(cx, window, |window, _| {
        for position in ["label-after", "label-below", "no-label"] {
            let case = reference().case(&format!("radio/unchecked/{position}/rest"));
            let expected = case.part("indicator");
            let offset = expected.offset().expect("the indicator's place");
            let root = bounds_of(window, position);
            let indicator = window.within(position).find(part::INDICATOR).bounds();

            assert_eq!(
                root.size.height,
                case.rendered().height,
                "{position} height"
            );
            assert_eq!(indicator.size, expected.rendered(), "{position} circle");
            assert_eq!(
                indicator.top() - root.top(),
                offset.y,
                "{position} circle top"
            );
            // The label's measured width is the browser's; the circle is
            // centred on whatever width the label has here.
            let left = match position {
                "label-below" => (root.size.width - indicator.size.width) / 2.,
                _ => offset.x,
            };
            assert_eq!(indicator.left() - root.left(), left, "{position} left");
        }
    });
}

#[gpui_kit::test]
fn radio_without_a_label_is_the_circle_and_its_margins(cx: &mut TestAppContext) {
    let window = mount_positions(cx, false);

    on(cx, window, |window, _| {
        let expected = reference().case("radio/unchecked/no-label/rest");
        assert_eq!(bounds_of(window, "no-label").size, expected.rendered());
    });
}

#[gpui_kit::test]
fn checked_radio_draws_a_centred_dot_and_an_unchecked_one_none(cx: &mut TestAppContext) {
    let unchecked = mount_positions(cx, false);
    on(cx, unchecked, |window, _| {
        assert!(window.within("label-after").try_find(part::DOT).is_none());
    });

    let window = mount_positions(cx, true);
    on(cx, window, |window, _| {
        for position in ["label-after", "label-below", "no-label"] {
            let indicator = window.within(position).find(part::INDICATOR).bounds();
            let dot = window.within(position).find(part::DOT).bounds();
            // The reference's dot is the circle's own box scaled by 0.625
            // about its centre: 10px in 16px.
            assert_eq!(dot.size.width, px(10.), "{position} dot width");
            assert_eq!(dot.size.height, px(10.), "{position} dot height");
            assert_eq!(dot.center(), indicator.center(), "{position} dot centre");
        }
    });
}

#[gpui_kit::test]
fn group_layouts_place_the_radios_as_the_reference_does(cx: &mut TestAppContext) {
    let layouts = [
        (RadioGroupLayout::Vertical, "vertical"),
        (RadioGroupLayout::Horizontal, "horizontal"),
        (RadioGroupLayout::HorizontalStacked, "horizontal-stacked"),
    ];
    for (layout, name) in layouts {
        let mounted = mount_group(cx, Some(1), move |g| g.with_layout(layout), |_, r| r);

        on(cx, mounted.window, |window, _| {
            let case = reference().case(&format!("radio/group/{name}/rest"));
            let first = bounds_of(window, "first");
            let mut previous = first;
            for (index, id) in ITEMS.iter().enumerate() {
                let expected = case.part(&format!("item{}", index + 1));
                let radio = bounds_of(window, *id);
                assert_eq!(
                    radio.size.height,
                    expected.rendered().height,
                    "{name} {id} height"
                );
                // The radios touch, along the layout's axis.
                if index > 0 {
                    match layout {
                        RadioGroupLayout::Vertical => {
                            assert_eq!(radio.top(), previous.bottom(), "{name} {id} top");
                            assert_eq!(radio.left(), first.left(), "{name} {id} left");
                        }
                        _ => {
                            assert_eq!(radio.left(), previous.right(), "{name} {id} left");
                            assert_eq!(radio.top(), first.top(), "{name} {id} top");
                        }
                    }
                }
                previous = radio;
            }
        });
    }
}

// A change the radio reports is the radio's alone: a clickable element
// around it does not act on the click as well.
#[gpui_kit::test]
fn a_click_on_a_radio_does_not_reach_a_clickable_parent(cx: &mut TestAppContext) {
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
                        Radio::new("control")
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

// A radio taken out of the Tab order is passed by, and still answers the
// pointer.
#[gpui_kit::test]
fn a_radio_that_is_no_tab_stop_is_passed_by(cx: &mut TestAppContext) {
    let changes = Rc::new(Cell::new(0));
    let window = mount(cx, SMALL_WINDOW, {
        let changes = changes.clone();
        move |_, _| {
            let changes = changes.clone();
            vec![
                Radio::new("skipped")
                    .label("Skipped")
                    .tab_stop(false)
                    .on_change(move |_, _, _| changes.set(changes.get() + 1))
                    .into_any_element(),
                Radio::new("next").label("Next").into_any_element(),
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

// ---------------------------------------------------------------------------
// A second line under the label.
// ---------------------------------------------------------------------------

/// Mounts the radios of the reference's `radio/subtext/…` cases, with the
/// label after and below the circle, beside a radio with one line.
fn mount_subtexts(cx: &mut TestAppContext) -> AnyWindowHandle {
    mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            Radio::new("label-after")
                .label("Radio")
                .subtext("A second line of text")
                .into_any_element(),
            Radio::new("label-below")
                .label("Radio")
                .subtext("A second line of text")
                .with_label_position(RadioLabelPosition::Below)
                .into_any_element(),
            Radio::new("one-line").label("Radio").into_any_element(),
        ]
    })
}

// The second line makes the radio one line taller; the circle stays where
// it is beside the first line.
#[gpui_kit::test]
fn a_second_line_sits_under_the_label_where_the_reference_puts_it(cx: &mut TestAppContext) {
    let window = mount_subtexts(cx);

    on(cx, window, |window, _| {
        for position in ["label-after", "label-below"] {
            let case = reference().case(&format!("radio/subtext/unchecked/{position}/rest"));
            let root = bounds_of(window, position);
            assert_eq!(root.size.height, case.rendered().height, "{position}");

            let wanted = case.part("subtext");
            let offset = wanted.offset().expect("the second line's place");
            let subtext = window.within(position).find(part::SUBTEXT).bounds();
            // The reference's box is the font's, 15px in a 16px line that
            // starts where it does.
            assert_eq!(subtext.top() - root.top(), offset.y, "{position} top");
            assert_eq!(subtext.size.height, wanted.length("lineHeight"));
            // The second line is the wider of the two here, so it starts at
            // the label's padding wherever the label is. How wide it is
            // depends on the font, which the reference suite checks.
            assert_eq!(subtext.left() - root.left(), offset.x, "{position} left");

            // The label's part holds both lines.
            let label = window.within(position).find(part::LABEL).bounds();
            assert_eq!(label.size.height, px(40.), "{position} label");
            assert!(subtext.top() >= label.top() + px(20.));
            assert!(subtext.bottom() <= label.bottom());

            // The circle is where a radio with one line has it.
            let indicator = window.within(position).find(part::INDICATOR).bounds();
            let expected = case.part("indicator").offset().expect("the circle's place");
            assert_eq!(indicator.top() - root.top(), expected.y, "{position}");
        }

        let one_line = bounds_of(window, "one-line");
        let two_lines = bounds_of(window, "label-after");
        assert_eq!(two_lines.size.height - one_line.size.height, px(20.));
        assert!(window.within("one-line").try_find(part::SUBTEXT).is_none());
        // One line's label part is still its one line.
        assert_eq!(
            window
                .within("one-line")
                .find(part::LABEL)
                .bounds()
                .size
                .height,
            px(20.)
        );
    });
}

// The second line is the radio's description: heard after its name, which
// stays the label alone.
#[gpui_kit::test]
fn a_second_line_is_the_radio_s_description(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            Radio::new("described")
                .label("Compact")
                .subtext("Fits more rows on a page")
                .into_any_element(),
            Radio::new("plain").label("Compact").into_any_element(),
            // With no label nothing is drawn of it; it is still said.
            Radio::new("bare")
                .accessibility_label("Compact")
                .subtext("Fits more rows on a page")
                .into_any_element(),
        ]
    });

    on(cx, window, |window, _| {
        let described = window.find("described");
        assert_eq!(described.role(), Some(Role::RadioButton));
        assert_eq!(described.label(), Some("Compact"));
        assert_eq!(described.description(), Some("Fits more rows on a page"));
        assert_eq!(window.find("plain").description(), None);
        assert_eq!(
            window.find("bare").description(),
            Some("Fits more rows on a page")
        );
        assert!(window.within("bare").try_find(part::SUBTEXT).is_none());
    });

    let radio = Radio::new("a").subtext("More");
    assert_eq!(radio.subtext_text().map(|text| text.as_ref()), Some("More"));
    assert!(Radio::new("b").subtext_text().is_none());
}

// The second line is part of the radio: a click on it checks.
#[gpui_kit::test]
fn a_click_on_the_second_line_checks(cx: &mut TestAppContext) {
    let mounted = mount_radio(cx, false, Owner::Applies, |r| {
        r.subtext("A second line of text")
    });

    on(cx, mounted.window, |window, cx| {
        let root = bounds_of(window, "radio");
        let subtext = window.within("radio").find(part::SUBTEXT).bounds();
        window.click_at("radio", subtext.center() - root.origin, cx);
        assert_eq!(window.find("radio").checked(), Some(true));
    });
    assert_eq!(*mounted.requests.borrow(), [true]);
}

// A disabled radio keeps its second line and its description, and refuses
// a click on it.
#[gpui_kit::test]
fn a_disabled_radio_keeps_its_second_line(cx: &mut TestAppContext) {
    let mounted = mount_radio(cx, false, Owner::Applies, |r| {
        r.subtext("A second line of text").disabled(true)
    });

    on(cx, mounted.window, |window, cx| {
        let root = bounds_of(window, "radio");
        let subtext = window.within("radio").find(part::SUBTEXT).bounds();
        assert_eq!(
            window.find("radio").description(),
            Some("A second line of text")
        );
        window.click_at("radio", subtext.center() - root.origin, cx);
    });
    assert!(mounted.requests.borrow().is_empty());
}

// In a group each radio is as tall as its own lines, and the group's keys
// work as before.
#[gpui_kit::test]
fn a_group_stacks_radios_with_a_second_line(cx: &mut TestAppContext) {
    let mounted = mount_group(
        cx,
        Some(0),
        |group| group,
        |index, radio| match index {
            1 => radio,
            _ => radio.subtext("More about it"),
        },
    );

    on(cx, mounted.window, |window, cx| {
        let top = bounds_of(window, ITEMS[0]).top();
        let tops: Vec<_> = ITEMS
            .iter()
            .map(|id| bounds_of(window, *id))
            .map(|bounds| (bounds.top() - top, bounds.size.height))
            .collect();
        assert_eq!(
            tops,
            [(px(0.), px(52.)), (px(52.), px(32.)), (px(84.), px(52.))]
        );

        window.press("tab", cx);
        window.press("tab", cx);
        window.press("down", cx);
        assert_eq!(checked(window), [false, true, false]);
    });
    assert_eq!(*mounted.requests.borrow(), [1]);
}

// ---------------------------------------------------------------------------
// A required group.
// ---------------------------------------------------------------------------

// GPUI has no required flag, so a required group says it in its description,
// as a Field does for its control. It draws nothing: the group is the size
// it was.
#[gpui_kit::test]
fn a_required_group_says_so_in_its_description_and_draws_nothing(cx: &mut TestAppContext) {
    let group = |id: &'static str, prefix: &'static str| {
        RadioGroup::new(id)
            .accessibility_label("Position")
            .radios(ITEMS.iter().map(move |item| {
                Radio::new(gpui_kit::SharedString::from(format!("{prefix}{item}")))
                    .label(label_of(item))
            }))
    };
    let window = mount(cx, SMALL_WINDOW, move |_, _| {
        vec![
            group("required", "r-").required(true).into_any_element(),
            group("plain", "p-").into_any_element(),
        ]
    });

    // The radios of the required group are laid out as the plain group's.
    on(cx, window, |window, _| {
        let place = |prefix: &str| -> Vec<_> {
            let first = bounds_of(window, format!("{prefix}{}", ITEMS[0])).origin;
            ITEMS
                .iter()
                .map(|item| bounds_of(window, format!("{prefix}{item}")))
                .map(|bounds| (bounds.origin - first, bounds.size))
                .collect()
        };
        assert_eq!(place("r-"), place("p-"));
    });

    let nodes = announced(cx, window);
    let required = announced_node(&nodes, "required");
    assert_eq!(required["role"], "RadioGroup");
    assert_eq!(required["label"], "Position");
    assert_eq!(required["description"], "Required");
    let plain = announced_node(&nodes, "plain");
    assert_eq!(plain["role"], "RadioGroup");
    assert!(plain["description"].is_null(), "{plain}");

    assert!(RadioGroup::new("a").required(true).is_required());
    assert!(!RadioGroup::new("b").is_required());
}

// Fluent's Required story: the mark is the label's of the field the group is
// in, and the group takes the field's name.
#[gpui_kit::test]
fn a_required_group_in_a_required_field_is_marked_by_the_field(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        let field = Field::new("field", "Choice").required(true).w(px(280.));
        let group = RadioGroup::new("group")
            .accessibility_label(field.accessible_name())
            .required(true)
            .radios(ITEMS.iter().map(|id| Radio::new(*id).label(label_of(id))))
            .selected_index(Some(1));
        vec![field.child(group).into_any_element()]
    });

    on(cx, window, |window, _| {
        let case = reference().case("radio/group/required/rest");
        let field = bounds_of(window, "field");
        assert_eq!(field.size, case.rendered());
        // The mark is on the field's label's line, after its text.
        let mark = window
            .find(fluent_components::field::part::REQUIRED)
            .bounds();
        let label = window.find("field-label").bounds();
        assert!(mark.left() > label.left() && mark.right() <= label.right() + px(1.));
        assert!(mark.top() >= label.top() && mark.bottom() <= label.bottom());
        // The radios start under the label, where the reference has them.
        let first = case
            .part("item1")
            .offset()
            .expect("the first radio's place");
        assert_eq!(bounds_of(window, ITEMS[0]).top() - field.top(), first.y);

        assert_eq!(checked(window), [false, true, false]);
    });

    let nodes = announced(cx, window);
    let group = announced_node(&nodes, "group");
    assert_eq!(group["label"], "Choice");
    assert_eq!(group["description"], "Required");
}

#[gpui_kit::test]
fn rtl_mirrors_radio_and_horizontal_radio_group_order_and_arrows(cx: &mut TestAppContext) {
    let selected = Rc::new(Cell::new(Some(1usize)));
    let window = mount(cx, SMALL_WINDOW, {
        let selected = selected.clone();
        move |_, _| {
            let owned = selected.clone();
            vec![
                RadioGroup::new("choice")
                    .with_layout(RadioGroupLayout::Horizontal)
                    .selected_index(selected.get())
                    .on_change(move |ix, window, _| {
                        owned.set(Some(*ix));
                        window.refresh();
                    })
                    .radio(Radio::new("first").label("First"))
                    .radio(Radio::new("second").label("Second"))
                    .radio(Radio::new("third").label("Third"))
                    .into_any_element(),
            ]
        }
    });

    on(cx, window, |window, _| {
        let first = bounds_of(window, "first");
        let second = bounds_of(window, "second");
        let third = bounds_of(window, "third");
        assert!(first.left() < second.left() && second.left() < third.left());
        let ind = window.within("first").find(part::INDICATOR).bounds();
        let lbl = window.within("first").find(part::LABEL).bounds();
        assert!(ind.left() < lbl.left());
    });

    cx.update(|cx| LayoutDirection::Rtl.set_global(cx));
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        let first = bounds_of(window, "first");
        let second = bounds_of(window, "second");
        let third = bounds_of(window, "third");
        assert!(
            first.left() > second.left() && second.left() > third.left(),
            "horizontal radios should run right to left in RTL: first={first:?}, second={second:?}, third={third:?}"
        );
        let ind = window.within("first").find(part::INDICATOR).bounds();
        let lbl = window.within("first").find(part::LABEL).bounds();
        assert!(
            ind.left() > lbl.left(),
            "radio indicator should sit to the right of its label in RTL: ind={ind:?}, lbl={lbl:?}"
        );

        // Arrow keys follow visual direction: Left moves to visual left (second -> third).
        window.press("tab", cx);
        assert_eq!(window.find("second").focused(), Some(true));
        window.press("left", cx);
        assert_eq!(window.find("third").focused(), Some(true));
        window.press("right", cx);
        assert_eq!(window.find("second").focused(), Some(true));
        window.press("right", cx);
        assert_eq!(window.find("first").focused(), Some(true));
    });
    cx.update(|cx| LayoutDirection::Ltr.set_global(cx));
}

#[gpui_kit::test]
fn a_long_option_wraps_beside_its_circle(cx: &mut TestAppContext) {
    for direction in [LayoutDirection::Ltr, LayoutDirection::Rtl] {
        for (size, disabled) in [
            (FluentSize::Medium, false),
            (FluentSize::Small, false),
            (FluentSize::Medium, true),
        ] {
            let at = format!("{direction:?} {size:?} disabled={disabled}");
            let window = mount(cx, SMALL_WINDOW, move |_, _| {
                vec![
                    RadioGroup::new("choices")
                        .with_layout(RadioGroupLayout::Horizontal)
                        .with_size(size)
                        .disabled(disabled)
                        .w(px(180.))
                        .flex_wrap()
                        .radio(Radio::new("first").label("Light"))
                        .radio(Radio::new("second").label("High contrast"))
                        .into_any_element(),
                ]
            });
            cx.update(|cx| {
                direction.set_global(cx);
                fluent_theme::FluentTheme::update(|theme| theme.set_text_scale(2.), cx);
            });
            on(cx, window, |window, cx| {
                window.render_frame(cx);
                let choice = bounds_of(window, "second");
                let label = window.within("second").find(part::LABEL).bounds();
                let indicator = window.within("second").find(part::INDICATOR).bounds();
                let first = window.within("first").find(part::LABEL).bounds();
                assert!(choice.size.width <= px(180.), "{at}: {choice:?}");
                assert!(
                    label.left() >= choice.left() && label.right() <= choice.right(),
                    "{at}: {label:?} in {choice:?}"
                );
                assert!(
                    label.top() >= choice.top() && label.bottom() <= choice.bottom(),
                    "{at}: {label:?} in {choice:?}"
                );
                assert!(
                    label.size.height > first.size.height,
                    "{at}: {label:?} vs {first:?}"
                );
                match direction {
                    LayoutDirection::Ltr => assert!(
                        indicator.right() <= label.left(),
                        "{at}: {indicator:?} before {label:?}"
                    ),
                    LayoutDirection::Rtl => assert!(
                        label.right() <= indicator.left(),
                        "{at}: {label:?} before {indicator:?}"
                    ),
                }
            });
        }
    }
    cx.update(|cx| {
        LayoutDirection::Ltr.set_global(cx);
        fluent_theme::FluentTheme::update(|theme| theme.set_text_scale(1.), cx);
    });
}
