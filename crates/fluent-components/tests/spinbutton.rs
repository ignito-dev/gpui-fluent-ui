//! UI integration tests for [`fluent_components::SpinButton`].

mod common;

use std::time::Duration;
use std::{
    cell::{Cell, OnceCell},
    rc::Rc,
};

use common::{PaintedBox, SMALL_WINDOW, bounds_of, mount, on, painted_boxes_within, reference};
use fluent_components::spinbutton::{SpinButtonError, part};
use fluent_components::{FluentSize, Sizable as _, SpinButton, SpinButtonAppearance};
use gpui_kit::base::LayoutDirection;
use gpui_kit::base::input::InputState;
use gpui_kit::base::test_support::ElementSnapshot;
use gpui_kit::test::{TestQueryExt as _, TestWindowExt as _};
use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, Bounds, ElementId, Entity, IntoElement as _, Pixels,
    Role, TestAppContext, VisualTestContext, Window, px,
};
use serde_json::Value;

const APPEARANCES: [(SpinButtonAppearance, &str); 4] = [
    (SpinButtonAppearance::Outline, "outline"),
    (SpinButtonAppearance::Underline, "underline"),
    (SpinButtonAppearance::FilledDarker, "filled-darker"),
    (SpinButtonAppearance::FilledLighter, "filled-lighter"),
];

const SIZES: [(FluentSize, &str); 2] =
    [(FluentSize::Small, "small"), (FluentSize::Medium, "medium")];

/// Editor states the view under test retains, created on its first render.
#[derive(Clone, Default)]
struct States(Rc<OnceCell<Vec<Entity<InputState>>>>);

impl States {
    fn retained(
        &self,
        values: &[&'static str],
        window: &mut Window,
        cx: &mut App,
    ) -> Vec<Entity<InputState>> {
        self.0
            .get_or_init(|| {
                values
                    .iter()
                    .map(|value| cx.new(|cx| InputState::new(window, cx).default_value(*value)))
                    .collect()
            })
            .clone()
    }

    fn get(&self, ix: usize) -> Entity<InputState> {
        self.0.get().expect("the view has rendered")[ix].clone()
    }
}

/// The id the spin button gives its frame, which is how a test reaches it.
fn frame_id(state: &Entity<InputState>) -> ElementId {
    ("fluent-spinbutton", state.entity_id()).into()
}

fn is_focused(state: &Entity<InputState>, window: &Window, cx: &App) -> bool {
    state
        .read(cx)
        .presentation()
        .focus_handle()
        .is_focused(window)
}

fn value(state: &Entity<InputState>, cx: &App) -> String {
    state.read(cx).value().to_string()
}

/// Mounts one spin button holding `value`, built by `configure`.
fn mount_spin(
    cx: &mut TestAppContext,
    value: &'static str,
    configure: impl Fn(SpinButton) -> SpinButton + 'static,
) -> (AnyWindowHandle, Entity<InputState>) {
    let states = States::default();
    let window = mount(cx, SMALL_WINDOW, {
        let states = states.clone();
        move |window, cx| {
            let state = &states.retained(&[value], window, cx)[0];
            vec![configure(SpinButton::new(state)).into_any_element()]
        }
    });
    (window, states.get(0))
}

/// A spin button from 0 to 10, named "Quantity".
fn bounded(spin: SpinButton) -> SpinButton {
    spin.min(0.).max(10.).accessibility_label("Quantity")
}

// ---------------------------------------------------------------------------
// The step buttons.
// ---------------------------------------------------------------------------

// Pressing a step button steps the value and leaves the field focused, as
// Fluent's does: the button is not a tab stop, and typing goes on in the
// field.
#[gpui_kit::test]
fn step_buttons_step_the_value_and_focus_the_field(cx: &mut TestAppContext) {
    let (window, state) = mount_spin(cx, "5", bounded);

    on(cx, window, |window, cx| {
        assert!(!is_focused(&state, window, cx));
        window.click(part::INCREMENT, cx);
        assert_eq!(value(&state, cx), "6");
        assert!(is_focused(&state, window, cx));

        window.click(part::DECREMENT, cx);
        window.click(part::DECREMENT, cx);
        assert_eq!(value(&state, cx), "4");
        assert!(is_focused(&state, window, cx));
    });
}

#[gpui_kit::test]
fn a_step_goes_by_the_step_and_stops_at_the_bound(cx: &mut TestAppContext) {
    let (window, state) = mount_spin(cx, "4", |spin| bounded(spin).step(4.));

    on(cx, window, |window, cx| {
        window.click(part::INCREMENT, cx);
        assert_eq!(value(&state, cx), "8");
        // Four more would pass the maximum, so the step ends on it.
        window.click(part::INCREMENT, cx);
        assert_eq!(value(&state, cx), "10");
    });
}

// At a bound only the button that would pass it is disabled; the other one
// still steps back.
#[gpui_kit::test]
fn at_the_maximum_only_the_increment_button_is_disabled(cx: &mut TestAppContext) {
    let (window, state) = mount_spin(cx, "10", bounded);

    on(cx, window, |window, cx| {
        assert_eq!(window.find(part::INCREMENT).disabled(), Some(true));
        assert_ne!(window.find(part::DECREMENT).disabled(), Some(true));
        window.click(part::INCREMENT, cx);
        assert_eq!(value(&state, cx), "10");
        window.click(part::DECREMENT, cx);
        assert_eq!(value(&state, cx), "9");
        window.render_frame(cx);
        assert_ne!(window.find(part::INCREMENT).disabled(), Some(true));
    });
}

#[gpui_kit::test]
fn at_the_minimum_only_the_decrement_button_is_disabled(cx: &mut TestAppContext) {
    let (window, state) = mount_spin(cx, "0", bounded);

    on(cx, window, |window, cx| {
        assert_eq!(window.find(part::DECREMENT).disabled(), Some(true));
        assert_ne!(window.find(part::INCREMENT).disabled(), Some(true));
        window.click(part::DECREMENT, cx);
        assert_eq!(value(&state, cx), "0");
        window.click(part::INCREMENT, cx);
        assert_eq!(value(&state, cx), "1");
    });
}

// ---------------------------------------------------------------------------
// The keyboard.
// ---------------------------------------------------------------------------

#[gpui_kit::test]
fn arrow_and_page_keys_step_and_home_and_end_go_to_the_bounds(cx: &mut TestAppContext) {
    let (window, state) = mount_spin(cx, "5", |spin| bounded(spin).page_step(3.));

    on(cx, window, |window, cx| {
        window.press("tab", cx);
        assert!(is_focused(&state, window, cx));

        window.press("up", cx);
        assert_eq!(value(&state, cx), "6");
        window.press("down", cx);
        window.press("down", cx);
        assert_eq!(value(&state, cx), "4");
        window.press("pageup", cx);
        assert_eq!(value(&state, cx), "7");
        window.press("pagedown", cx);
        assert_eq!(value(&state, cx), "4");
        window.press("end", cx);
        assert_eq!(value(&state, cx), "10");
        window.press("up", cx);
        assert_eq!(value(&state, cx), "10", "the maximum holds");
        window.press("home", cx);
        assert_eq!(value(&state, cx), "0");
        window.press("down", cx);
        assert_eq!(value(&state, cx), "0", "the minimum holds");
        assert!(is_focused(&state, window, cx));
    });
}

#[gpui_kit::test]
fn page_keys_step_by_the_step_unless_given_a_page_step(cx: &mut TestAppContext) {
    let (window, state) = mount_spin(cx, "5", |spin| bounded(spin).step(2.));

    on(cx, window, |window, cx| {
        window.press("tab", cx);
        window.press("pageup", cx);
        assert_eq!(value(&state, cx), "7");
    });
}

// Without a bound to go to, Home and End are the editor's again, and move
// the caret.
#[gpui_kit::test]
fn home_and_end_move_the_caret_where_there_is_no_bound(cx: &mut TestAppContext) {
    let (window, state) = mount_spin(cx, "23", |spin| spin);

    on(cx, window, |window, cx| {
        window.press("tab", cx);
        window.press("home", cx);
        window.input("1", cx);
        window.press("end", cx);
        window.input("4", cx);
        assert_eq!(value(&state, cx), "1234");
    });
}

#[gpui_kit::test]
fn typing_edits_the_number(cx: &mut TestAppContext) {
    let (window, state) = mount_spin(cx, "", bounded);

    on(cx, window, |window, cx| {
        window.click(frame_id(&state), cx);
        window.input("7", cx);
        assert_eq!(value(&state, cx), "7");
        window.press("up", cx);
        assert_eq!(value(&state, cx), "8");
    });
}

#[gpui_kit::test]
fn commit_validates_decimal_comma_input_on_enter_and_blur(cx: &mut TestAppContext) {
    let heard = Rc::new(std::cell::RefCell::new(Vec::new()));
    let (window, state) = mount_spin(cx, "", {
        let heard = heard.clone();
        move |spin| {
            let heard = heard.clone();
            bounded(spin)
                .step(0.25)
                .number_format(
                    |text| {
                        if text.contains('.') {
                            return None;
                        }
                        text.replace(',', ".").parse().ok()
                    },
                    |number| number.to_string().replace('.', ",").into(),
                )
                .on_commit(move |result, _, _| heard.borrow_mut().push(*result))
        }
    });
    common::activate(cx, window);
    on(cx, window, |window, cx| {
        window.click(frame_id(&state), cx);
        window.input("1,5", cx);
    });
    assert!(heard.borrow().is_empty());
    on(cx, window, |window, cx| window.press("enter", cx));
    assert_eq!(*heard.borrow(), [Ok(1.5)]);
    // GPUI reports focus changes between completed frames.
    let blur = |cx: &mut TestAppContext| {
        on(cx, window, |window, cx| {
            window.render_frame(cx);
            window.blur(cx);
            window.render_frame(cx);
        });
        cx.run_until_parked();
    };
    blur(cx);
    assert_eq!(heard.borrow().len(), 1, "Enter consumed this edit");

    on(cx, window, |window, cx| {
        window.click(part::INCREMENT, cx);
        assert_eq!(value(&state, cx), "1,75");
    });
    blur(cx);
    assert_eq!(*heard.borrow(), [Ok(1.5), Ok(1.75)]);

    for (draft, error) in [
        ("1.500,5", SpinButtonError::InvalidInput),
        ("NaN", SpinButtonError::InvalidInput),
        ("11,5", SpinButtonError::OutOfBounds),
    ] {
        on(cx, window, |window, cx| {
            state.update(cx, |input, cx| {
                input.set_value("", window, cx);
                input.focus(window, cx);
            });
            window.input(draft, cx);
        });
        blur(cx);
        assert_eq!(heard.borrow().last(), Some(&Err(error)));
        on(cx, window, |_, cx| assert_eq!(value(&state, cx), draft));
    }
}

#[gpui_kit::test]
fn commits_use_current_bounds_and_ignore_readonly_input(cx: &mut TestAppContext) {
    let max = Rc::new(Cell::new(10.));
    let heard = Rc::new(std::cell::RefCell::new(Vec::new()));
    let (window, state) = mount_spin(cx, "5", {
        let heard = heard.clone();
        let max = max.clone();
        move |spin| {
            let heard = heard.clone();
            spin.max(max.get())
                .on_commit(move |result, _, _| heard.borrow_mut().push(*result))
        }
    });
    on(cx, window, |window, cx| window.click(frame_id(&state), cx));
    max.set(4.);
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        window.press("enter", cx);
    });
    assert_eq!(*heard.borrow(), [Err(SpinButtonError::OutOfBounds)]);
    on(cx, window, |window, cx| {
        state.update(cx, |state, cx| state.set_readonly(true, cx));
        window.render_frame(cx);
        window.press("enter", cx);
    });
    assert_eq!(heard.borrow().len(), 1);
}

// The step buttons are not tab stops: Tab goes from one field to the next.
#[gpui_kit::test]
fn tab_passes_the_step_buttons_by(cx: &mut TestAppContext) {
    let states = States::default();
    let window = mount(cx, SMALL_WINDOW, {
        let states = states.clone();
        move |window, cx| {
            states
                .retained(&["1", "2"], window, cx)
                .iter()
                .map(|state| SpinButton::new(state).into_any_element())
                .collect()
        }
    });
    let (first, second) = (states.get(0), states.get(1));

    on(cx, window, |window, cx| {
        window.press("tab", cx);
        assert!(is_focused(&first, window, cx));
        window.press("tab", cx);
        assert!(is_focused(&second, window, cx));
    });
}

// ---------------------------------------------------------------------------
// Disabled and read-only.
// ---------------------------------------------------------------------------

#[gpui_kit::test]
fn disabled_spin_button_does_not_step(cx: &mut TestAppContext) {
    let (window, state) = mount_spin(cx, "5", bounded);

    on(cx, window, |window, cx| {
        state.update(cx, |state, cx| state.set_disabled(true, cx));
        window.render_frame(cx);
        assert_eq!(window.find(part::INCREMENT).disabled(), Some(true));
        assert_eq!(window.find(part::DECREMENT).disabled(), Some(true));

        window.click(part::INCREMENT, cx);
        window.click(frame_id(&state), cx);
        window.press("up", cx);
        window.press("end", cx);
        window.input("1", cx);
        assert_eq!(value(&state, cx), "5");
        assert!(!is_focused(&state, window, cx));
    });
}

// A read-only spin button can be focused, so its number can be selected and
// read, and cannot be changed by a key or a button.
#[gpui_kit::test]
fn readonly_spin_button_takes_focus_and_does_not_step(cx: &mut TestAppContext) {
    let (window, state) = mount_spin(cx, "5", bounded);

    on(cx, window, |window, cx| {
        state.update(cx, |state, cx| state.set_readonly(true, cx));
        window.render_frame(cx);
        window.click(frame_id(&state), cx);
        assert!(is_focused(&state, window, cx));
        window.press("up", cx);
        window.press("pageup", cx);
        window.press("end", cx);
        window.click(part::INCREMENT, cx);
        window.input("1", cx);
        assert_eq!(value(&state, cx), "5");
    });
}

#[gpui_kit::test]
fn every_appearance_and_an_invalid_spin_button_step(cx: &mut TestAppContext) {
    for (appearance, name) in APPEARANCES {
        let (window, state) = mount_spin(cx, "5", move |spin| {
            bounded(spin).with_appearance(appearance).invalid(true)
        });
        on(cx, window, |window, cx| {
            window.click(part::INCREMENT, cx);
            window.press("up", cx);
            assert_eq!(value(&state, cx), "7", "{name}");
        });
    }
}

// ---------------------------------------------------------------------------
// Accessibility.
// ---------------------------------------------------------------------------

/// The one spin button in the tree. An enabled spin button's semantics are
/// on the editor, which holds the keyboard focus, and a disabled one's on
/// the frame; never both.
fn field(window: &Window) -> ElementSnapshot {
    let mut fields = window.find_all_by_role(Role::SpinButton);
    assert_eq!(fields.len(), 1, "expected one spin button: {fields:?}");
    fields.remove(0)
}

#[gpui_kit::test]
fn spin_button_is_announced_with_its_name_and_value(cx: &mut TestAppContext) {
    let (window, state) = mount_spin(cx, "5", bounded);

    on(cx, window, |window, cx| {
        let spin = field(window);
        assert_eq!(spin.label(), Some("Quantity"));
        assert_eq!(spin.value(), Some("5"));
        assert!(window.find_all_by_role(Role::TextInput).is_empty());

        window.click(part::INCREMENT, cx);
        window.render_frame(cx);
        assert_eq!(field(window).value(), Some("6"));

        // The frame is layout only.
        assert_eq!(window.find(frame_id(&state)).role(), None);
    });
}

// A screen reader follows focus, so the spin button it is told about is the
// element that takes the focus.
#[gpui_kit::test]
fn exposed_spin_button_is_the_one_that_takes_focus(cx: &mut TestAppContext) {
    let (window, state) = mount_spin(cx, "5", bounded);

    on(cx, window, |window, cx| {
        assert_eq!(field(window).focused(), Some(false));
        window.click(frame_id(&state), cx);
        assert_eq!(field(window).focused(), Some(true));
    });
}

#[gpui_kit::test]
fn step_buttons_are_named_buttons(cx: &mut TestAppContext) {
    let (window, _) = mount_spin(cx, "5", bounded);

    on(cx, window, |window, _| {
        assert_eq!(window.find_by_label("Increment").role(), Some(Role::Button));
        assert_eq!(window.find_by_label("Decrement").role(), Some(Role::Button));
        assert_eq!(window.find(part::INCREMENT).label(), Some("Increment"));
        assert_eq!(window.find(part::DECREMENT).label(), Some("Decrement"));
    });
}

/// The nodes of the tree a connected screen reader was last sent, with the
/// given role, as `debug_a11y_tree_json` records them: the numeric facts
/// are there, and not in an `ElementSnapshot`.
fn announced(cx: &mut TestAppContext, window: AnyWindowHandle, role: &str) -> Vec<Value> {
    VisualTestContext::from_window(window, cx).simulate_accessibility_activation();
    let json = on(cx, window, |window, cx| {
        window.render_frame(cx);
        window
            .debug_a11y_tree_json()
            .expect("a tree was sent to assistive technology")
    });
    let tree: Value = serde_json::from_str(&json).expect("the tree is JSON");
    tree["nodes"]
        .as_object()
        .expect("the tree has nodes")
        .values()
        .filter(|node| node["aria"]["role"] == role)
        .map(|node| node["aria"].clone())
        .collect()
}

// A disabled spin button leaves the editor out of the tree, so the frame
// says everything: its name, its value as text and as a number, its bounds
// and its step.
#[gpui_kit::test]
fn disabled_spin_button_keeps_its_name_value_bounds_and_step(cx: &mut TestAppContext) {
    let (window, state) = mount_spin(cx, "5", |spin| bounded(spin).step(0.5));

    on(cx, window, |window, cx| {
        state.update(cx, |state, cx| state.set_disabled(true, cx));
        window.render_frame(cx);
        let spin = field(window);
        assert_eq!(spin.label(), Some("Quantity"));
        assert_eq!(spin.value(), Some("5"));
        assert_eq!(spin.disabled(), Some(true));
        assert_eq!(spin.bounds(), window.find(frame_id(&state)).bounds());
    });

    let nodes = announced(cx, window, "SpinButton");
    assert_eq!(nodes.len(), 1, "{nodes:?}");
    let spin = &nodes[0];
    assert_eq!(spin["label"], "Quantity");
    assert_eq!(spin["numeric_value"], 5.0);
    assert_eq!(spin["min_numeric_value"], 0.0);
    assert_eq!(spin["max_numeric_value"], 10.0);
    assert_eq!(spin["numeric_value_step"], 0.5);
}

// What an enabled spin button sends a screen reader: one spin button, the
// focused editor, with its name and its value as text. Base's editor node
// takes only what `InputAccessibility` holds (a role, a name, a placeholder,
// an id), so the number, bounds and step are not on it: see
// `docs/accessibility.md`.
#[gpui_kit::test]
fn enabled_spin_button_sends_one_named_node_with_its_value(cx: &mut TestAppContext) {
    let (window, _) = mount_spin(cx, "5", bounded);

    let nodes = announced(cx, window, "SpinButton");
    assert_eq!(nodes.len(), 1, "{nodes:?}");
    assert_eq!(nodes[0]["label"], "Quantity");
    assert_eq!(nodes[0]["value"], "5");
}

// ---------------------------------------------------------------------------
// The focus underline.
// ---------------------------------------------------------------------------

/// The focus underline the last frame painted in a spin button: the one box
/// there with Fluent's thick stroke along its bottom and any width. While
/// hidden it is in the tree with no width, and is not this.
fn underline(window: &Window, state: &Entity<InputState>) -> Option<PaintedBox> {
    let frame = bounds_of(window, frame_id(state));
    painted_boxes_within(window, frame)
        .into_iter()
        .find(|painted| painted.border_widths[2] == px(2.) && painted.bounds.size.width > px(0.))
}

/// The duration of the underline's growth and of its withdrawal, as the
/// reference's motion record has them.
const UNDERLINE_IN: Duration = Duration::from_millis(200);
const UNDERLINE_OUT: Duration = Duration::from_millis(50);

/// Moves the app's clock on and draws the frame that follows.
fn advance(cx: &mut TestAppContext, window: AnyWindowHandle, duration: Duration) {
    cx.executor().advance_clock(duration);
    on(cx, window, |window, cx| window.render_frame(cx));
}

#[gpui_kit::test]
fn underline_grows_from_the_centre_and_withdraws_quickly(cx: &mut TestAppContext) {
    let (window, state) = mount_spin(cx, "5", bounded);
    let frame = on(cx, window, |window, cx| {
        assert!(underline(window, &state).is_none(), "at rest");
        window.click(frame_id(&state), cx);
        window.render_frame(cx);
        bounds_of(window, frame_id(&state))
    });

    advance(cx, window, UNDERLINE_IN / 2);
    on(cx, window, |window, _| {
        let part_way = underline(window, &state).expect("an underline, growing");
        assert!(part_way.bounds.size.width < frame.size.width);
        let (left, right) = (
            part_way.bounds.left() - frame.left(),
            frame.right() - part_way.bounds.right(),
        );
        assert!(
            (left - right).abs() < px(0.01),
            "{left:?} against {right:?}"
        );
        assert_eq!(part_way.bounds.bottom(), frame.bottom());
    });

    advance(cx, window, UNDERLINE_IN / 2);
    on(cx, window, |window, cx| {
        let whole = underline(window, &state).expect("an underline");
        assert_eq!(whole.bounds, frame);
        window.blur(cx);
        window.render_frame(cx);
    });

    advance(cx, window, UNDERLINE_OUT / 2);
    on(cx, window, |window, _| {
        let part_way = underline(window, &state).expect("an underline, withdrawing");
        assert!(part_way.bounds.size.width < frame.size.width);
    });

    advance(cx, window, UNDERLINE_OUT / 2);
    on(cx, window, |window, _| {
        assert!(underline(window, &state).is_none(), "withdrawn");
    });
}

#[gpui_kit::test]
fn underline_does_not_animate_under_reduced_motion(cx: &mut TestAppContext) {
    let (window, state) = mount_spin(cx, "5", bounded);
    cx.update(|cx| cx.set_reduce_motion(true));

    on(cx, window, |window, cx| {
        let frame = bounds_of(window, frame_id(&state));
        window.click(frame_id(&state), cx);
        window.render_frame(cx);
        assert_eq!(
            underline(window, &state).map(|whole| whole.bounds),
            Some(frame)
        );
        window.blur(cx);
        window.render_frame(cx);
        assert!(underline(window, &state).is_none());
    });
}

// ---------------------------------------------------------------------------
// Geometry.
// ---------------------------------------------------------------------------

fn part_bounds(window: &Window, state: &Entity<InputState>, id: &'static str) -> Bounds<Pixels> {
    let frame = bounds_of(window, frame_id(state));
    window
        .find_all(id)
        .into_iter()
        .map(|found| found.bounds())
        .find(|bounds| frame.contains(&bounds.center()))
        .unwrap_or_else(|| panic!("the spin button has no `{id}`"))
}

#[gpui_kit::test]
fn boxes_match_reference_in_every_appearance_and_size(cx: &mut TestAppContext) {
    for (appearance, appearance_name) in APPEARANCES {
        let states = States::default();
        let window = mount(cx, SMALL_WINDOW, {
            let states = states.clone();
            move |window, cx| {
                states
                    .retained(&["5", "5"], window, cx)
                    .iter()
                    .zip(SIZES)
                    .map(|(state, (size, _))| {
                        bounded(SpinButton::new(state))
                            .with_appearance(appearance)
                            .with_size(size)
                            .into_any_element()
                    })
                    .collect()
            }
        });

        on(cx, window, |window, _| {
            for (ix, (_, size_name)) in SIZES.iter().enumerate() {
                let state = states.get(ix);
                let name = format!("spinbutton/{appearance_name}/{size_name}/rest");
                let expected = reference().case(&name);
                let frame = bounds_of(window, frame_id(&state));
                assert_eq!(frame.size, expected.rendered(), "{name}");
                for (part_name, id) in [
                    ("input", part::INPUT),
                    ("incrementButton", part::INCREMENT),
                    ("decrementButton", part::DECREMENT),
                ] {
                    let record = expected.part(part_name);
                    let found = part_bounds(window, &state, id);
                    assert_eq!(found.size, record.rendered(), "{name}, {part_name}");
                    assert_eq!(
                        Some(found.origin - frame.origin),
                        record.offset(),
                        "{name}, where the {part_name} is"
                    );
                }
            }
        });
    }
}

// Large is not a Fluent SpinButton size; it is drawn as medium.
#[gpui_kit::test]
fn large_is_drawn_as_medium(cx: &mut TestAppContext) {
    let states = States::default();
    let window = mount(cx, SMALL_WINDOW, {
        let states = states.clone();
        move |window, cx| {
            states
                .retained(&["5", "5"], window, cx)
                .iter()
                .zip([FluentSize::Medium, FluentSize::Large])
                .map(|(state, size)| SpinButton::new(state).with_size(size).into_any_element())
                .collect()
        }
    });

    on(cx, window, |window, _| {
        assert_eq!(
            bounds_of(window, frame_id(&states.get(0))).size,
            bounds_of(window, frame_id(&states.get(1))).size
        );
    });
}

// `on_change` is told the field's text on every change, stepped or typed; an
// id names the frame.
#[gpui_kit::test]
fn on_change_is_told_each_new_value_and_an_id_names_the_frame(cx: &mut TestAppContext) {
    let heard: Rc<std::cell::RefCell<Vec<String>>> = Rc::default();
    let (window, state) = mount_spin(cx, "5", {
        let heard = heard.clone();
        move |spin| {
            let heard = heard.clone();
            bounded(spin)
                .id("quantity")
                .on_change(move |value, _, _| heard.borrow_mut().push(value.to_string()))
        }
    });

    on(cx, window, |window, _| {
        assert!(window.try_find(frame_id(&state)).is_none());
        assert!(window.try_find("quantity").is_some());
    });
    // The state's events are delivered when the update that caused them
    // ends, so each step is an update of its own.
    on(cx, window, |window, cx| window.click(part::INCREMENT, cx));
    assert_eq!(*heard.borrow(), ["6"]);
    on(cx, window, |window, cx| window.press("down", cx));
    assert_eq!(*heard.borrow(), ["6", "5"]);
    let typed = on(cx, window, |window, cx| {
        window.input("0", cx);
        value(&state, cx)
    });
    assert_eq!(heard.borrow().len(), 3);
    assert_eq!(heard.borrow()[2], typed);
}

#[gpui_kit::test]
fn rtl_mirrors_step_buttons_to_the_left_and_swaps_start_padding(cx: &mut TestAppContext) {
    let (window, state) = mount_spin(cx, "42", |spin| spin.id("qty"));

    let (ltr_frame, ltr_input, ltr_inc, ltr_dec) = on(cx, window, |window, _| {
        (
            bounds_of(window, "qty"),
            window.within("qty").find(part::INPUT).bounds(),
            window.within("qty").find(part::INCREMENT).bounds(),
            window.within("qty").find(part::DECREMENT).bounds(),
        )
    });
    assert!(ltr_input.right() <= ltr_inc.left());
    assert!(ltr_input.left() > ltr_frame.left());
    assert_eq!(ltr_inc.left(), ltr_dec.left());

    cx.update(|cx| LayoutDirection::Rtl.set_global(cx));
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        let frame = bounds_of(window, "qty");
        let input = window.within("qty").find(part::INPUT).bounds();
        let inc = window.within("qty").find(part::INCREMENT).bounds();
        let dec = window.within("qty").find(part::DECREMENT).bounds();

        // Step buttons move to the left (end) edge, input sits to their right.
        assert!(
            inc.right() <= input.left(),
            "increment button should sit to the left of the input in RTL: inc={inc:?}, input={input:?}"
        );
        assert_eq!(inc.left(), dec.left());
        assert_eq!(inc.left(), frame.left());
        // Start padding now sits between the input's right edge and the frame's right edge.
        let right_inset = frame.right() - input.right();
        let ltr_left_inset = ltr_input.left() - ltr_frame.left();
        assert_eq!(
            right_inset, ltr_left_inset,
            "start padding should mirror to the right edge in RTL"
        );
        // Step buttons still step the value.
        window.click(part::INCREMENT, cx);
        assert_eq!(value(&state, cx), "43");
    });
    cx.update(|cx| LayoutDirection::Ltr.set_global(cx));
}

// Two SpinButtons sharing one state in one parent keep their own on_change.
#[gpui_kit::test]
fn two_spinbuttons_sharing_a_state_both_hear_on_change(cx: &mut TestAppContext) {
    let h1 = Rc::new(Cell::new(0));
    let h2 = Rc::new(Cell::new(0));
    let state_slot: Rc<OnceCell<Entity<InputState>>> = Rc::default();
    let window = mount(cx, SMALL_WINDOW, {
        let h1 = h1.clone();
        let h2 = h2.clone();
        let state_slot = state_slot.clone();
        move |window, cx| {
            let state = state_slot
                .get_or_init(|| cx.new(|cx| InputState::new(window, cx).default_value("1")))
                .clone();
            let h1 = h1.clone();
            let h2 = h2.clone();
            vec![
                SpinButton::new(&state)
                    .id("sb-1")
                    .on_change(move |_, _, _| h1.set(h1.get() + 1))
                    .into_any_element(),
                SpinButton::new(&state)
                    .id("sb-2")
                    .on_change(move |_, _, _| h2.set(h2.get() + 1))
                    .into_any_element(),
            ]
        }
    });
    let state = state_slot.get().unwrap().clone();
    on(cx, window, |window, cx| {
        state.update(cx, |state, cx| state.insert("2", window, cx));
    });
    assert_eq!((h1.get(), h2.get()), (1, 1));
}

#[gpui_kit::test]
fn invalid_localized_drafts_need_an_explicit_bound_to_recover(cx: &mut TestAppContext) {
    let (window, state) = mount_spin(cx, "?", |spin| {
        bounded(spin).number_format(
            |s| s.replace(',', ".").parse().ok(),
            |n| format!("{n:.1}").replace('.', ",").into(),
        )
    });
    on(cx, window, |window, cx| {
        window.press("tab", cx);
        for id in [part::INCREMENT, part::DECREMENT] {
            assert_eq!(window.find(id).disabled(), Some(true));
        }
        for key in ["up", "down"] {
            window.press(key, cx);
            assert_eq!(value(&state, cx), "?");
        }
        window.press("home", cx);
        assert_eq!(value(&state, cx), "0,0");
        window.press("end", cx);
        assert_eq!(value(&state, cx), "10,0");
    });
}
