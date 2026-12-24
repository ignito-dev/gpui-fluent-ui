//! UI integration tests for [`fluent_components::Input`].

mod common;

use std::{
    cell::{Cell, OnceCell, RefCell},
    rc::Rc,
};

use common::{SMALL_WINDOW, bounds_of, mount, on, reference};
use fluent_components::{
    Button, Dialog, DialogHandle, FluentSize, Input, InputAppearance, Sizable as _,
};
use gpui_kit::base::input::{InputEvent, InputState};
use gpui_kit::base::test_support::ElementSnapshot;
use gpui_kit::test::{TestInput, TestQueryExt as _, TestWindowExt as _};
use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, ElementId, ElementInputHandler, Entity, Focusable as _,
    IntoElement as _, ParentElement as _, Pixels, Role, Styled as _, TestAppContext, Window, px,
};

const SIZES: [(FluentSize, &str); 3] = [
    (FluentSize::Small, "small"),
    (FluentSize::Medium, "medium"),
    (FluentSize::Large, "large"),
];

const APPEARANCES: [(InputAppearance, &str); 4] = [
    (InputAppearance::Outline, "outline"),
    (InputAppearance::Underline, "underline"),
    (InputAppearance::FilledDarker, "filled-darker"),
    (InputAppearance::FilledLighter, "filled-lighter"),
];

/// Editor states the view under test retains, created on its first render.
#[derive(Clone, Default)]
struct States(Rc<OnceCell<Vec<Entity<InputState>>>>);

impl States {
    fn retained(&self, count: usize, window: &mut Window, cx: &mut App) -> Vec<Entity<InputState>> {
        self.0
            .get_or_init(|| {
                (0..count)
                    .map(|_| cx.new(|cx| InputState::new(window, cx)))
                    .collect()
            })
            .clone()
    }

    fn get(&self, ix: usize) -> Entity<InputState> {
        self.0.get().expect("the view has rendered")[ix].clone()
    }
}

/// The id the styled input gives its frame, which is how a test reaches it.
fn frame_id(state: &Entity<InputState>) -> ElementId {
    ("fluent-input", state.entity_id()).into()
}

fn is_focused(state: &Entity<InputState>, window: &Window, cx: &App) -> bool {
    state
        .read(cx)
        .presentation()
        .focus_handle()
        .is_focused(window)
}

/// Mounts one 240px-wide input built by `configure`.
fn mount_input(
    cx: &mut TestAppContext,
    configure: impl Fn(Input) -> Input + 'static,
) -> (AnyWindowHandle, Entity<InputState>) {
    let states = States::default();
    let window = mount(cx, SMALL_WINDOW, {
        let states = states.clone();
        move |window, cx| {
            let state = &states.retained(1, window, cx)[0];
            vec![configure(Input::new(state)).w(px(240.)).into_any_element()]
        }
    });
    (window, states.get(0))
}

/// Mounts one input inside an open `Dialog` that has a default action, built
/// by `configure`. Returns the window, the field's state and how often the
/// default action ran.
fn mount_input_in_dialog(
    cx: &mut TestAppContext,
    configure: impl Fn(Input) -> Input + 'static,
) -> (AnyWindowHandle, Entity<InputState>, Rc<Cell<usize>>) {
    let dialog = DialogHandle::new(true);
    let input_state: Rc<RefCell<Option<Entity<InputState>>>> = Rc::default();
    let default_runs = Rc::new(Cell::new(0));
    let configure = Rc::new(configure);
    let window = mount(cx, SMALL_WINDOW, {
        let dialog = dialog.clone();
        let input_state = input_state.clone();
        let default_runs = default_runs.clone();
        move |window, cx| {
            let state = input_state
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| InputState::new(window, cx)))
                .clone();
            let default_runs = default_runs.clone();
            let configure = configure.clone();
            vec![
                Dialog::new("dialog", &dialog)
                    .title("Rename")
                    .child(configure(Input::new(&state).id("name")))
                    .default_action(
                        Button::new("save")
                            .primary()
                            .label("Save")
                            .on_click(move |_, _, _| default_runs.set(default_runs.get() + 1)),
                    )
                    .into_any_element(),
            ]
        }
    });
    let state = input_state.borrow().clone().expect("the view has rendered");
    (window, state, default_runs)
}

#[gpui_kit::test]
fn clicking_focuses_the_input(cx: &mut TestAppContext) {
    let (window, state) = mount_input(cx, |input| input);

    on(cx, window, |window, cx| {
        assert!(!is_focused(&state, window, cx));
        window.click(frame_id(&state), cx);
        assert!(is_focused(&state, window, cx));
    });
}

#[gpui_kit::test]
fn typing_changes_the_value(cx: &mut TestAppContext) {
    let (window, state) = mount_input(cx, |input| input);

    on(cx, window, |window, cx| {
        assert_eq!(state.read(cx).value(), "");
        window.click(frame_id(&state), cx);
        window.input("Ada 中文", cx);
        assert_eq!(state.read(cx).value(), "Ada 中文");
    });
}

#[gpui_kit::test]
fn backspace_removes_the_last_character(cx: &mut TestAppContext) {
    let (window, state) = mount_input(cx, |input| input);

    on(cx, window, |window, cx| {
        window.click(frame_id(&state), cx);
        window.input("Ada", cx);
        window.press("backspace", cx);
        assert_eq!(state.read(cx).value(), "Ad");
    });
}

#[gpui_kit::test]
fn tab_focuses_the_input_for_typing(cx: &mut TestAppContext) {
    let (window, state) = mount_input(cx, |input| input);

    on(cx, window, |window, cx| {
        window.press("tab", cx);
        assert!(is_focused(&state, window, cx));
        window.input("Ada", cx);
        assert_eq!(state.read(cx).value(), "Ada");
    });
}

#[gpui_kit::test]
fn unfocused_input_takes_no_text(cx: &mut TestAppContext) {
    let (window, state) = mount_input(cx, |input| input);

    on(cx, window, |window, cx| {
        window.input("Ada", cx);
        assert_eq!(state.read(cx).value(), "");
    });
}

#[gpui_kit::test]
fn typing_reaches_only_the_focused_input(cx: &mut TestAppContext) {
    let states = States::default();
    let window = mount(cx, SMALL_WINDOW, {
        let states = states.clone();
        move |window, cx| {
            states
                .retained(2, window, cx)
                .iter()
                .map(|state| Input::new(state).w(px(240.)).into_any_element())
                .collect()
        }
    });
    let (first, second) = (states.get(0), states.get(1));

    on(cx, window, |window, cx| {
        window.click(frame_id(&second), cx);
        window.input("second", cx);
        assert_eq!(first.read(cx).value(), "");
        assert_eq!(second.read(cx).value(), "second");

        window.click(frame_id(&first), cx);
        window.input("first", cx);
        assert_eq!(first.read(cx).value(), "first");
        assert_eq!(second.read(cx).value(), "second");
    });
}

#[gpui_kit::test]
fn disabled_input_takes_no_text_after_a_click(cx: &mut TestAppContext) {
    let (window, state) = mount_input(cx, |input| input);

    on(cx, window, |window, cx| {
        state.update(cx, |state, cx| state.set_disabled(true, cx));
        window.render_frame(cx);
        window.click(frame_id(&state), cx);
        window.input("Ada", cx);
        assert_eq!(state.read(cx).value(), "");
    });
}

#[gpui_kit::test]
fn disabled_input_takes_no_text_when_handed_focus(cx: &mut TestAppContext) {
    let (window, state) = mount_input(cx, |input| input);

    on(cx, window, |window, cx| {
        state.update(cx, |state, cx| state.set_disabled(true, cx));
        window.render_frame(cx);
        // The strongest attempt available: hand the editor focus directly.
        let focus = state.read(cx).presentation().focus_handle().clone();
        focus.focus(window, cx);
        window.input("Ada", cx);
        window.press("backspace", cx);
        assert_eq!(state.read(cx).value(), "");
    });
}

#[gpui_kit::test]
fn disabling_keeps_the_value_and_enabling_restores_editing(cx: &mut TestAppContext) {
    let (window, state) = mount_input(cx, |input| input);

    on(cx, window, |window, cx| {
        window.click(frame_id(&state), cx);
        window.input("Ada", cx);

        state.update(cx, |state, cx| state.set_disabled(true, cx));
        window.render_frame(cx);
        window.input("!", cx);
        assert_eq!(state.read(cx).value(), "Ada");

        state.update(cx, |state, cx| state.set_disabled(false, cx));
        window.render_frame(cx);
        window.click(frame_id(&state), cx);
        window.input("!", cx);
        assert_eq!(state.read(cx).value(), "Ada!");
    });
}

#[gpui_kit::test]
fn invalid_input_still_accepts_typing(cx: &mut TestAppContext) {
    let (window, state) = mount_input(cx, |input| input.invalid(true));

    on(cx, window, |window, cx| {
        window.click(frame_id(&state), cx);
        window.input("Ada", cx);
        window.press("backspace", cx);
        assert_eq!(state.read(cx).value(), "Ad");
    });
}

#[gpui_kit::test]
fn every_appearance_accepts_typing(cx: &mut TestAppContext) {
    let states = States::default();
    let window = mount(cx, SMALL_WINDOW, {
        let states = states.clone();
        move |window, cx| {
            states
                .retained(APPEARANCES.len(), window, cx)
                .iter()
                .zip(APPEARANCES)
                .map(|(state, (appearance, _))| {
                    Input::new(state)
                        .with_appearance(appearance)
                        .w(px(240.))
                        .into_any_element()
                })
                .collect()
        }
    });

    on(cx, window, |window, cx| {
        for (ix, (_, name)) in APPEARANCES.iter().enumerate() {
            let state = states.get(ix);
            window.click(frame_id(&state), cx);
            window.input(name, cx);
            assert_eq!(state.read(cx).value(), *name);
        }
    });
}

/// The one text field in the window, as assistive technology is given it.
///
/// An enabled field's semantics are on the editor, which holds the keyboard
/// focus, and a disabled field's are on the frame. Either way there must be
/// exactly one, so this is also the check that the frame and the editor are
/// not both announced.
fn field(window: &Window, role: Role) -> ElementSnapshot {
    let mut fields = window.find_all_by_role(role);
    assert_eq!(fields.len(), 1, "expected one {role:?}: {fields:?}");
    fields.remove(0)
}

#[gpui_kit::test]
fn accessibility_label_is_exposed(cx: &mut TestAppContext) {
    let (window, _) = mount_input(cx, |input| input.accessibility_label("Project name"));

    on(cx, window, |window, _| {
        assert_eq!(field(window, Role::TextInput).label(), Some("Project name"));
        assert_eq!(field(window, Role::TextInput).expanded(), None);
        assert_eq!(
            window.find_by_label("Project name").role(),
            Some(Role::TextInput)
        );
    });
}

// The field assistive technology is given is the element that holds the
// keyboard focus, so a screen reader following focus lands on it.
#[gpui_kit::test]
fn exposed_field_is_the_one_that_takes_focus(cx: &mut TestAppContext) {
    let (window, state) = mount_input(cx, |input| input.accessibility_label("Project name"));

    on(cx, window, |window, cx| {
        assert_eq!(field(window, Role::TextInput).focused(), Some(false));
        window.click(frame_id(&state), cx);
        assert_eq!(field(window, Role::TextInput).focused(), Some(true));
        // The frame is layout only.
        assert_eq!(window.find(frame_id(&state)).role(), None);
    });
}

#[gpui_kit::test]
fn typed_text_is_exposed_as_the_value(cx: &mut TestAppContext) {
    let (window, state) = mount_input(cx, |input| input.accessibility_label("Name"));

    on(cx, window, |window, cx| {
        assert_eq!(field(window, Role::TextInput).value(), Some(""));
        window.click(frame_id(&state), cx);
        window.input("Ada 中文", cx);
        assert_eq!(field(window, Role::TextInput).value(), Some("Ada 中文"));
        window.press("backspace", cx);
        assert_eq!(field(window, Role::TextInput).value(), Some("Ada 中"));

        // A value the owner sets is exposed the same way.
        state.update(cx, |state, cx| state.set_value("Grace", window, cx));
        window.render_frame(cx);
        assert_eq!(field(window, Role::TextInput).value(), Some("Grace"));
    });
}

// A field nobody named is named by its placeholder, as a browser names one,
// and a name the application gives wins.
#[gpui_kit::test]
fn placeholder_is_exposed_and_names_an_unnamed_field(cx: &mut TestAppContext) {
    let (window, state) = mount_input(cx, |input| input);

    on(cx, window, |window, cx| {
        assert_eq!(field(window, Role::TextInput).label(), None);
        assert_eq!(field(window, Role::TextInput).placeholder(), None);

        state.update(cx, |state, cx| state.set_placeholder("Search", window, cx));
        window.render_frame(cx);
        let field = field(window, Role::TextInput);
        assert_eq!(field.placeholder(), Some("Search"));
        assert_eq!(field.label(), Some("Search"));
    });

    let (window, state) = mount_input(cx, |input| input.accessibility_label("Find a file"));
    on(cx, window, |window, cx| {
        state.update(cx, |state, cx| state.set_placeholder("Search", window, cx));
        window.render_frame(cx);
        let field = field(window, Role::TextInput);
        assert_eq!(field.placeholder(), Some("Search"));
        assert_eq!(field.label(), Some("Find a file"));
    });
}

// A masked field is a password field, and what was typed is never exposed.
#[gpui_kit::test]
fn masked_input_is_a_password_field_with_no_value(cx: &mut TestAppContext) {
    let (window, state) = mount_input(cx, |input| input.accessibility_label("Password"));

    on(cx, window, |window, cx| {
        state.update(cx, |state, cx| state.set_masked(true, window, cx));
        window.click(frame_id(&state), cx);
        window.input("hunter2", cx);
        assert_eq!(state.read(cx).value(), "hunter2");

        assert_eq!(field(window, Role::PasswordInput).value(), None);
        assert!(window.find_all_by_role(Role::TextInput).is_empty());

        // Nor when the field is disabled and drawn as dots.
        state.update(cx, |state, cx| state.set_disabled(true, cx));
        window.render_frame(cx);
        assert_eq!(field(window, Role::PasswordInput).value(), None);
    });
}

// A disabled field leaves the editor out of the tree, so the frame has to say
// everything the editor did.
#[gpui_kit::test]
fn disabled_input_keeps_its_role_name_and_value(cx: &mut TestAppContext) {
    let (window, state) = mount_input(cx, |input| input.accessibility_label("Name"));

    on(cx, window, |window, cx| {
        window.click(frame_id(&state), cx);
        window.input("Ada", cx);
        state.update(cx, |state, cx| {
            state.set_placeholder("Full name", window, cx);
            state.set_disabled(true, cx);
        });
        window.render_frame(cx);

        let disabled = field(window, Role::TextInput);
        assert_eq!(disabled.label(), Some("Name"));
        assert_eq!(disabled.placeholder(), Some("Full name"));
        assert_eq!(disabled.value(), Some("Ada"));
        assert_eq!(disabled.disabled(), Some(true));
        assert_eq!(disabled.bounds(), window.find(frame_id(&state)).bounds());

        state.update(cx, |state, cx| state.set_disabled(false, cx));
        window.render_frame(cx);
        let enabled = field(window, Role::TextInput);
        assert_eq!(enabled.value(), Some("Ada"));
        assert_ne!(enabled.disabled(), Some(true));
    });
}

// ---------------------------------------------------------------------------
// Layout contract, against `reference/manifest.json`.
// ---------------------------------------------------------------------------

#[gpui_kit::test]
fn input_height_matches_reference_in_every_appearance_and_size(cx: &mut TestAppContext) {
    for (appearance, appearance_name) in APPEARANCES {
        let states = States::default();
        let window = mount(cx, SMALL_WINDOW, {
            let states = states.clone();
            move |window, cx| {
                states
                    .retained(SIZES.len(), window, cx)
                    .iter()
                    .zip(SIZES)
                    .map(|(state, (size, _))| {
                        Input::new(state)
                            .with_appearance(appearance)
                            .with_size(size)
                            .w(px(240.))
                            .into_any_element()
                    })
                    .collect()
            }
        });

        on(cx, window, |window, _| {
            for (ix, (_, size_name)) in SIZES.iter().enumerate() {
                let expected =
                    reference().case(&format!("input/{appearance_name}/{size_name}/value/rest"));
                assert_eq!(
                    bounds_of(window, frame_id(&states.get(ix))).size.height,
                    expected.rendered().height,
                    "{appearance_name} {size_name} input height"
                );
            }
        });
    }
}

/// How far inside the frame's left edge the editable text starts, and how far
/// short of its right edge it ends.
fn text_insets(
    cx: &mut TestAppContext,
    appearance: InputAppearance,
) -> Vec<(gpui_kit::Pixels, gpui_kit::Pixels)> {
    let states = States::default();
    let window = mount(cx, SMALL_WINDOW, {
        let states = states.clone();
        move |window, cx| {
            states
                .retained(SIZES.len(), window, cx)
                .iter()
                .zip(SIZES)
                .map(|(state, (size, _))| {
                    Input::new(state)
                        .with_appearance(appearance)
                        .with_size(size)
                        .w(px(240.))
                        .into_any_element()
                })
                .collect()
        }
    });
    on(cx, window, |window, cx| {
        (0..SIZES.len())
            .map(|ix| {
                let state = states.get(ix);
                let frame = bounds_of(window, frame_id(&state));
                let text = state.read(cx).input_bounds();
                (text.left() - frame.left(), frame.right() - text.right())
            })
            .collect()
    })
}

/// The reference's distance from the root's edge to the text: the root's
/// border plus the field's own padding.
fn reference_text_insets(appearance: &str, size: &str) -> (gpui_kit::Pixels, gpui_kit::Pixels) {
    let root = reference().case(&format!("input/{appearance}/{size}/value/rest"));
    let field = root.part("inputField");
    (
        root.length("borderLeftWidth") + field.length("paddingLeft"),
        root.length("borderRightWidth") + field.length("paddingRight"),
    )
}

#[gpui_kit::test]
fn outline_input_text_inset_matches_reference(cx: &mut TestAppContext) {
    let measured = text_insets(cx, InputAppearance::Outline);
    for (ix, (_, size)) in SIZES.iter().enumerate() {
        assert_eq!(
            measured[ix],
            reference_text_insets("outline", size),
            "outline {size} input text inset (left, right)"
        );
    }
}

#[gpui_kit::test]
fn filled_input_text_inset_matches_reference(cx: &mut TestAppContext) {
    for (appearance, name) in [
        (InputAppearance::FilledDarker, "filled-darker"),
        (InputAppearance::FilledLighter, "filled-lighter"),
    ] {
        let measured = text_insets(cx, appearance);
        for (ix, (_, size)) in SIZES.iter().enumerate() {
            assert_eq!(
                measured[ix],
                reference_text_insets(name, size),
                "{name} {size} input text inset (left, right)"
            );
        }
    }
}

// An underline field has no side stroke, so its text sits 1px nearer the edge
// than the other appearances' (8/12/18 against 9/13/19).
#[gpui_kit::test]
fn underline_input_text_inset_matches_reference(cx: &mut TestAppContext) {
    let measured = text_insets(cx, InputAppearance::Underline);
    for (ix, (_, size)) in SIZES.iter().enumerate() {
        assert_eq!(
            measured[ix],
            reference_text_insets("underline", size),
            "underline {size} input text inset (left, right)"
        );
    }
}

/// Mounts one input of each size with no width of its own, in a parent that
/// does not stretch it.
fn mount_unsized_inputs(cx: &mut TestAppContext) -> (AnyWindowHandle, States) {
    let states = States::default();
    let window = mount(cx, SMALL_WINDOW, {
        let states = states.clone();
        move |window, cx| {
            states
                .retained(SIZES.len(), window, cx)
                .iter()
                .zip(SIZES)
                .map(|(state, (size, _))| Input::new(state).with_size(size).into_any_element())
                .collect()
        }
    });
    (window, states)
}

// An input nothing stretches must still have a text area to click into.
#[gpui_kit::test]
fn unsized_input_takes_focus_when_clicked(cx: &mut TestAppContext) {
    let (window, states) = mount_unsized_inputs(cx);
    let state = states.get(1);

    on(cx, window, |window, cx| {
        window.click(frame_id(&state), cx);
        assert!(is_focused(&state, window, cx));
        window.input("Ada", cx);
        assert_eq!(state.read(cx).value(), "Ada");
    });
}

// The reference's 210/244/286px is the browser's intrinsic width for a 20
// character `<input>` at each size's font, which the styled input adopts.
#[gpui_kit::test]
fn unsized_input_has_the_reference_width(cx: &mut TestAppContext) {
    let (window, states) = mount_unsized_inputs(cx);

    on(cx, window, |window, _| {
        for (ix, (_, size)) in SIZES.iter().enumerate() {
            let expected = reference().case(&format!("input/outline/{size}/value/rest"));
            assert_eq!(
                bounds_of(window, frame_id(&states.get(ix))).size.width,
                expected.rendered().width,
                "{size} input width"
            );
        }
    });
}

// `on_change` is told the whole new value on every edit.
#[gpui_kit::test]
fn on_change_is_told_each_new_value(cx: &mut TestAppContext) {
    let heard: Rc<RefCell<Vec<String>>> = Rc::default();
    let (window, state) = mount_input(cx, {
        let heard = heard.clone();
        move |input| {
            let heard = heard.clone();
            input.on_change(move |value, _, _| heard.borrow_mut().push(value.to_string()))
        }
    });

    // The state's events are delivered when the update that caused them
    // ends, so each step is an update of its own.
    on(cx, window, |window, cx| window.click(frame_id(&state), cx));
    assert!(heard.borrow().is_empty());
    on(cx, window, |window, cx| window.input("A", cx));
    on(cx, window, |window, cx| window.input("d", cx));
    assert_eq!(*heard.borrow(), ["A", "Ad"]);
    on(cx, window, |window, cx| window.press("backspace", cx));
    assert_eq!(*heard.borrow(), ["A", "Ad", "A"]);
    // The view renders many times; the input still listens once.
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
        window.input("!", cx);
    });
    assert_eq!(*heard.borrow(), ["A", "Ad", "A", "A!"]);
    // A value the application sets is not reported back to it: Base's
    // `set_value` emits no change.
    on(cx, window, |window, cx| {
        state.update(cx, |state, cx| state.set_value("Grace", window, cx));
    });
    assert_eq!(heard.borrow().len(), 4);
}

// The handler heard is the one of the latest render, so one that closes
// over a value of that render is never stale.
#[gpui_kit::test]
fn on_change_calls_the_handler_of_the_latest_render(cx: &mut TestAppContext) {
    let renders = Rc::new(Cell::new(0));
    let heard: Rc<RefCell<Vec<(usize, String)>>> = Rc::default();
    let (window, state) = mount_input(cx, {
        let (renders, heard) = (renders.clone(), heard.clone());
        move |input| {
            renders.set(renders.get() + 1);
            let (render, heard) = (renders.get(), heard.clone());
            input.on_change(move |value, _, _| heard.borrow_mut().push((render, value.to_string())))
        }
    });

    on(cx, window, |window, cx| {
        window.click(frame_id(&state), cx);
        window.render_frame(cx);
        window.input("A", cx);
    });
    let heard = heard.borrow();
    assert_eq!(heard.len(), 1, "{heard:?}");
    assert_eq!(heard[0].1, "A");
    assert!(heard[0].0 > 1, "the first render's handler was called");
}

// An input given an id is found by it; without one its frame is named after
// its state.
#[gpui_kit::test]
fn an_id_names_the_frame(cx: &mut TestAppContext) {
    let (window, state) = mount_input(cx, |input| input.id("project-name"));
    on(cx, window, |window, cx| {
        assert!(window.try_find(frame_id(&state)).is_none());
        window.click("project-name", cx);
        assert!(is_focused(&state, window, cx));
    });
}

// A role given to the input replaces the text field's.
#[gpui_kit::test]
fn a_given_role_replaces_the_text_field_role(cx: &mut TestAppContext) {
    let (window, _) = mount_input(cx, |input| {
        input
            .with_role(Role::SearchInput)
            .accessibility_label("Find")
    });
    on(cx, window, |window, _| {
        assert!(window.find_all_by_role(Role::TextInput).is_empty());
        assert_eq!(field(window, Role::SearchInput).label(), Some("Find"));
    });
}

// Fluent's root padding is smaller on a side that has a slot, and the text
// follows the slot after the root's gap and the field's own padding: 6, 10
// and 12px inside the stroke, then 4, 4 and 12px, by size.
#[gpui_kit::test]
fn content_before_and_after_sit_where_fluents_slots_do(cx: &mut TestAppContext) {
    use fluent_components::input::part;
    use gpui_kit::{ParentElement as _, div};

    for (size, slot_inset, gap) in [
        (FluentSize::Small, 7., 4.),
        (FluentSize::Medium, 11., 4.),
        (FluentSize::Large, 13., 12.),
    ] {
        let states = States::default();
        let window = mount(cx, SMALL_WINDOW, {
            let states = states.clone();
            move |window, cx| {
                let state = &states.retained(1, window, cx)[0];
                let unit = || div().w(px(20.)).h(px(20.)).child("");
                vec![
                    Input::new(state)
                        .with_size(size)
                        .before(unit())
                        .after(unit())
                        .into_any_element(),
                ]
            }
        });
        on(cx, window, |window, _| {
            let frame = bounds_of(window, frame_id(&states.get(0)));
            let before = bounds_of(window, part::CONTENT_BEFORE);
            let field = bounds_of(window, part::FIELD);
            let after = bounds_of(window, part::CONTENT_AFTER);
            assert_eq!(
                before.size.width,
                px(20.),
                "{size:?}: a slot is its content"
            );
            assert_eq!(before.left() - frame.left(), px(slot_inset), "{size:?}");
            assert_eq!(field.left() - before.right(), px(gap), "{size:?}");
            assert_eq!(after.left() - field.right(), px(gap), "{size:?}");
            assert_eq!(frame.right() - after.right(), px(slot_inset), "{size:?}");
        });
    }
}

// `on_enter` is told each Enter press, with the modifiers that tell a plain
// Enter from Shift+Enter and the platform's secondary Enter.
#[gpui_kit::test]
fn on_enter_is_told_each_press_and_its_modifiers(cx: &mut TestAppContext) {
    let heard: Rc<RefCell<Vec<(bool, bool)>>> = Rc::default();
    let (window, state) = mount_input(cx, {
        let heard = heard.clone();
        move |input| {
            let heard = heard.clone();
            input.on_enter(move |enter, _, _| {
                heard.borrow_mut().push((enter.secondary(), enter.shift()));
            })
        }
    });

    on(cx, window, |window, cx| {
        window.click(frame_id(&state), cx);
        let secondary = if cx.platform_info().is_mac() {
            "cmd-enter"
        } else {
            "ctrl-enter"
        };
        for key in ["enter", "shift-enter", secondary] {
            window.press(key, cx);
        }
    });
    assert_eq!(
        *heard.borrow(),
        [(false, false), (false, true), (true, false)]
    );
}

// In a dialog with a default action, `on_enter` and the default action each
// run on plain Enter unless the input opts out, and neither runs without a
// reason to.
fn enter_in_dialog(
    cx: &mut TestAppContext,
    with_on_enter: bool,
    allow_default: bool,
) -> (usize, usize) {
    let heard = Rc::new(Cell::new(0));
    let heard_in_handler = heard.clone();
    let (window, state, default_runs) = mount_input_in_dialog(cx, move |input| {
        let input = input.default_action_on_enter(allow_default);
        if with_on_enter {
            let heard = heard_in_handler.clone();
            input.on_enter(move |_, _, _| heard.set(heard.get() + 1))
        } else {
            input
        }
    });

    on(cx, window, |window, cx| {
        state.read(cx).focus_handle(cx).focus(window, cx);
        window.render_frame(cx);
        window.press("enter", cx);
    });
    (heard.get(), default_runs.get())
}

#[gpui_kit::test]
fn on_enter_and_the_dialog_default_action_both_run(cx: &mut TestAppContext) {
    assert_eq!(enter_in_dialog(cx, true, true), (1, 1));
}

#[gpui_kit::test]
fn on_enter_runs_alone_when_the_default_action_is_opted_out(cx: &mut TestAppContext) {
    assert_eq!(enter_in_dialog(cx, true, false), (1, 0));
}

#[gpui_kit::test]
fn the_dialog_default_action_runs_alone_without_on_enter(cx: &mut TestAppContext) {
    assert_eq!(enter_in_dialog(cx, false, true), (0, 1));
}

#[gpui_kit::test]
fn neither_runs_without_on_enter_or_the_default_action(cx: &mut TestAppContext) {
    assert_eq!(enter_in_dialog(cx, false, false), (0, 0));
}

// A disabled or read-only field registers no Enter action, so the state emits
// no press for `on_enter` to relay.
#[gpui_kit::test]
fn on_enter_is_not_called_when_the_field_is_disabled_or_read_only(cx: &mut TestAppContext) {
    let heard = Rc::new(Cell::new(0));
    let (window, state) = mount_input(cx, {
        let heard = heard.clone();
        move |input| {
            let heard = heard.clone();
            input.on_enter(move |_, _, _| heard.set(heard.get() + 1))
        }
    });

    on(cx, window, |window, cx| {
        window.click(frame_id(&state), cx);
        state.update(cx, |state, cx| state.set_disabled(true, cx));
        window.render_frame(cx);
        window.press("enter", cx);

        state.update(cx, |state, cx| {
            state.set_disabled(false, cx);
            state.set_readonly(true, cx);
        });
        window.render_frame(cx);
        state.read(cx).focus_handle(cx).focus(window, cx);
        window.press("enter", cx);
    });
    assert_eq!(heard.get(), 0);
}

// Enter during an input-method composition does not reach `on_enter`: the
// state itself emits `InputEvent::PressEnter`, and `relay_enter` drops it
// while `is_composing()` is true. Once the composition commits, Enter reaches
// `on_enter` again.
#[gpui_kit::test]
fn on_enter_is_not_called_while_composing(cx: &mut TestAppContext) {
    let raw_events = Rc::new(Cell::new(0));
    let heard = Rc::new(Cell::new(0));
    let (window, state) = mount_input(cx, {
        let heard = heard.clone();
        move |input| {
            let heard = heard.clone();
            input.on_enter(move |_, _, _| heard.set(heard.get() + 1))
        }
    });
    let _sub = cx.update(|cx| {
        let raw_events = raw_events.clone();
        cx.subscribe(&state, move |_, event: &InputEvent, _| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                raw_events.set(raw_events.get() + 1);
            }
        })
    });

    on(cx, window, |window, cx| {
        window.click(frame_id(&state), cx);
        let bounds = bounds_of(window, frame_id(&state));
        let mut ime = TestInput::new(ElementInputHandler::new(bounds, state.clone()), window);
        ime.compose_text(None, "にほん", None, cx);
        assert!(state.read(cx).is_composing());

        window.press("enter", cx);
    });
    // Checked outside `on(...)` so `App::flush_effects` has delivered the event.
    assert_eq!(raw_events.get(), 1);
    assert_eq!(heard.get(), 0);

    on(cx, window, |window, cx| {
        let bounds = bounds_of(window, frame_id(&state));
        let mut ime = TestInput::new(ElementInputHandler::new(bounds, state.clone()), window);
        ime.commit_text("日本", cx);
        assert!(!state.read(cx).is_composing());
        window.press("enter", cx);
    });
    assert_eq!(raw_events.get(), 2);
    assert_eq!(heard.get(), 1);
}

// `on_enter` follows a replaced `InputState` without still listening to the
// old one, and stops running when removed on a later render.
#[gpui_kit::test]
fn on_enter_follows_a_replaced_state_and_stops_when_removed(cx: &mut TestAppContext) {
    let heard = Rc::new(Cell::new(0));
    let attached = Rc::new(Cell::new(true));
    let active: Rc<RefCell<Option<Entity<InputState>>>> = Rc::default();
    let window = mount(cx, SMALL_WINDOW, {
        let heard = heard.clone();
        let attached = attached.clone();
        let active = active.clone();
        move |window, cx| {
            let state = active
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| InputState::new(window, cx)))
                .clone();
            let mut input = Input::new(&state).id("field").w(px(240.));
            if attached.get() {
                let heard = heard.clone();
                input = input.on_enter(move |_, _, _| heard.set(heard.get() + 1));
            }
            vec![input.into_any_element()]
        }
    });
    let first = active.borrow().clone().expect("the view has rendered");

    on(cx, window, |window, cx| {
        first.read(cx).focus_handle(cx).focus(window, cx);
        window.press("enter", cx);
    });
    assert_eq!(heard.get(), 1);

    // Replace the state entity: the old state no longer triggers `on_enter`,
    // and the new one triggers it once.
    let second = on(cx, window, |window, cx| {
        let next = cx.new(|cx| InputState::new(window, cx));
        *active.borrow_mut() = Some(next.clone());
        window.render_frame(cx);
        next
    });
    on(cx, window, |_, cx| {
        first.update(cx, |_, cx| {
            cx.emit(InputEvent::PressEnter {
                secondary: false,
                shift: false,
            });
        });
    });
    assert_eq!(heard.get(), 1);

    on(cx, window, |window, cx| {
        second.read(cx).focus_handle(cx).focus(window, cx);
        window.press("enter", cx);
    });
    assert_eq!(heard.get(), 2);

    // Removing `on_enter` on a subsequent render stops calls.
    attached.set(false);
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        window.press("enter", cx);
    });
    assert_eq!(heard.get(), 2);
}

/// Finding 6: Shift+Up / Shift+Down from a standalone single-line Input or
/// SearchBox outside any Fluent row must still reach an ancestor listening for
/// Base's SelectUp / SelectDown once (as on `main`), while inside a List or
/// Tree row they stay in the field.
#[gpui_kit::test]
fn shift_arrows_outside_row_propagate_select_actions_as_on_main(cx: &mut TestAppContext) {
    use fluent_components::{
        Combobox, ComboboxState, CommandPalette, CommandPaletteState, DatePicker, DatePickerState,
        FindBar, FindState, List, ListRow, ListSelectionMode, ListState, ListboxOption, SearchBox,
        Tree, TreeItem, TreeItemLayout, TreeState,
    };
    use gpui_kit::base::actions::{SelectDown, SelectUp};
    use gpui_kit::{
        AppContext as _, Entity, Focusable as _, InteractiveElement as _, ParentElement as _, div,
    };
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    // 1. Standalone Input and SearchBox outside any row: parent sees SelectUp / SelectDown once.
    for is_search in [false, true] {
        let label = if is_search { "searchbox" } else { "input" };
        let up_hits = Rc::new(Cell::new(0usize));
        let down_hits = Rc::new(Cell::new(0usize));
        let slot: Rc<RefCell<Option<Entity<InputState>>>> = Rc::default();
        let window = mount(cx, SMALL_WINDOW, {
            let (up_hits, down_hits, slot) = (up_hits.clone(), down_hits.clone(), slot.clone());
            move |window, cx| {
                let state = slot
                    .borrow_mut()
                    .get_or_insert_with(|| {
                        cx.new(|cx| InputState::new(window, cx).default_value("abcdef"))
                    })
                    .clone();
                let (u, d) = (up_hits.clone(), down_hits.clone());
                let field = if is_search {
                    SearchBox::new(&state).into_any_element()
                } else {
                    Input::new(&state).into_any_element()
                };
                vec![
                    div()
                        .on_action(move |_: &SelectUp, _, _| u.set(u.get() + 1))
                        .on_action(move |_: &SelectDown, _, _| d.set(d.get() + 1))
                        .child(field)
                        .into_any_element(),
                ]
            }
        });
        let state = slot.borrow().clone().unwrap();
        on(cx, window, |window, cx| {
            state.focus_handle(cx).focus(window, cx);
            window.render_frame(cx);
            for range in [0..0, 2..2, 2..4, 6..6] {
                up_hits.set(0);
                down_hits.set(0);
                state.update(cx, |s, cx| s.set_selected_range(range.clone(), cx));
                window.press("shift-up", cx);
                assert_eq!(
                    up_hits.get(),
                    1,
                    "{label} {range:?} shift-up outside row must reach parent SelectUp once"
                );
                assert_eq!(
                    state.read(cx).selected_range(),
                    range,
                    "{label} {range:?} shift-up leaves range unchanged"
                );
                window.press("shift-down", cx);
                assert_eq!(
                    down_hits.get(),
                    1,
                    "{label} {range:?} shift-down outside row must reach parent SelectDown once"
                );
                assert_eq!(
                    state.read(cx).selected_range(),
                    range,
                    "{label} {range:?} shift-down leaves range unchanged"
                );
            }
        });
    }

    // 2. Inside a List row and inside a Tree row: Shift+Up / Shift+Down stay in the field.
    {
        let list = cx.new(|cx| {
            ListState::new(cx)
                .with_selection_mode(ListSelectionMode::Extended)
                .with_rows([
                    ListRow::new("a", "A"),
                    ListRow::new("b", "B"),
                    ListRow::new("c", "C"),
                ])
        });
        let tree = cx.new(|cx| {
            TreeState::new(cx).with_items(
                [
                    TreeItem::new("a", "A"),
                    TreeItem::new("b", "B"),
                    TreeItem::new("c", "C"),
                ],
                cx,
            )
        });
        let list_input_slot: Rc<RefCell<Option<Entity<InputState>>>> = Rc::default();
        let tree_input_slot: Rc<RefCell<Option<Entity<InputState>>>> = Rc::default();
        let window = mount(cx, SMALL_WINDOW, {
            let (list, tree, list_input_slot, tree_input_slot) = (
                list.clone(),
                tree.clone(),
                list_input_slot.clone(),
                tree_input_slot.clone(),
            );
            move |window, cx| {
                let li = list_input_slot
                    .borrow_mut()
                    .get_or_insert_with(|| {
                        cx.new(|cx| InputState::new(window, cx).default_value("abc"))
                    })
                    .clone();
                let ti = tree_input_slot
                    .borrow_mut()
                    .get_or_insert_with(|| {
                        cx.new(|cx| InputState::new(window, cx).default_value("abc"))
                    })
                    .clone();
                vec![
                    List::new("l", &list)
                        .composite(true)
                        .content(move |ix, _, _, _| {
                            if ix == 1 {
                                Input::new(&li).into_any_element()
                            } else {
                                div().into_any_element()
                            }
                        })
                        .into_any_element(),
                    Tree::new("t", &tree)
                        .item(move |row, _, _| {
                            if row.value().as_ref() == "b" {
                                TreeItemLayout::new().aside(Input::new(&ti))
                            } else {
                                TreeItemLayout::new()
                            }
                        })
                        .into_any_element(),
                ]
            }
        });
        let li = list_input_slot.borrow().clone().unwrap();
        let ti = tree_input_slot.borrow().clone().unwrap();
        on(cx, window, |window, cx| {
            list.update(cx, |s, cx| s.set_cursor(1, cx));
            li.focus_handle(cx).focus(window, cx);
            window.render_frame(cx);
            window.press("shift-up", cx);
            window.press("shift-down", cx);
            assert!(li.focus_handle(cx).is_focused(window));
            assert_eq!(list.read(cx).cursor(), 1);

            tree.update(cx, |s, cx| s.set_cursor(1, cx));
            ti.focus_handle(cx).focus(window, cx);
            window.render_frame(cx);
            window.press("shift-up", cx);
            window.press("shift-down", cx);
            assert!(ti.focus_handle(cx).is_focused(window));
            assert_eq!(tree.read(cx).cursor(cx), 1);
        });
    }

    // 3. FindBar, CommandPalette, Combobox, DatePicker remain unchanged on Shift+Up / Shift+Down.
    {
        let fb_slot: Rc<RefCell<Option<Entity<FindState>>>> = Rc::default();
        let cp_slot: Rc<RefCell<Option<Entity<CommandPaletteState>>>> = Rc::default();
        let cb_slot: Rc<RefCell<Option<Entity<ComboboxState>>>> = Rc::default();
        let dp_slot: Rc<RefCell<Option<Entity<DatePickerState>>>> = Rc::default();
        let window = mount(cx, SMALL_WINDOW, {
            let (fb_slot, cp_slot, cb_slot, dp_slot) = (
                fb_slot.clone(),
                cp_slot.clone(),
                cb_slot.clone(),
                dp_slot.clone(),
            );
            move |window, cx| {
                let fb = fb_slot
                    .borrow_mut()
                    .get_or_insert_with(|| cx.new(|cx| FindState::new(window, cx)))
                    .clone();
                let cp = cp_slot
                    .borrow_mut()
                    .get_or_insert_with(|| cx.new(|cx| CommandPaletteState::new(window, cx)))
                    .clone();
                let cb = cb_slot
                    .borrow_mut()
                    .get_or_insert_with(|| cx.new(|cx| ComboboxState::new(window, cx)))
                    .clone();
                let dp = dp_slot
                    .borrow_mut()
                    .get_or_insert_with(|| cx.new(|cx| DatePickerState::new(window, cx)))
                    .clone();
                vec![
                    FindBar::new("fb", &fb).into_any_element(),
                    Combobox::new("cb", &cb)
                        .option(ListboxOption::new("a", "A"))
                        .into_any_element(),
                    DatePicker::new("dp", &dp).into_any_element(),
                    CommandPalette::new("cp", &cp).into_any_element(),
                ]
            }
        });
        let fb = fb_slot.borrow().clone().unwrap();
        let cb = cb_slot.borrow().clone().unwrap();
        let dp = dp_slot.borrow().clone().unwrap();
        let cp = cp_slot.borrow().clone().unwrap();
        on(cx, window, |window, cx| {
            // FindBar
            let fb_input = fb.read(cx).find_input().clone();
            fb_input.focus_handle(cx).focus(window, cx);
            window.render_frame(cx);
            window.press("shift-up", cx);
            window.press("shift-down", cx);
            assert!(fb_input.focus_handle(cx).is_focused(window));

            // Combobox (closed -> Shift+Down opens via Base SelectDown on main, or stays closed?
            // Check exact baseline: Combobox opens on SelectDown!)
            let cb_input = cb.read(cx).input().clone();
            cb_input.focus_handle(cx).focus(window, cx);
            window.render_frame(cx);
            window.press("shift-down", cx);
            assert!(cb_input.focus_handle(cx).is_focused(window));

            // DatePicker
            let dp_input = dp.read(cx).input().clone();
            dp_input.focus_handle(cx).focus(window, cx);
            window.render_frame(cx);
            window.press("shift-up", cx);
            window.press("shift-down", cx);
            assert!(dp_input.focus_handle(cx).is_focused(window));
            assert!(!dp.read(cx).is_open());

            // CommandPalette
            cp.update(cx, |p, cx| p.open(window, cx));
            window.render_frame(cx);
            window.press("shift-up", cx);
            window.press("shift-down", cx);
            assert!(cp.read(cx).is_open());
        });
    }
}

#[gpui_kit::test]
fn rtl_mirrors_input_slots_and_adornment_insets(cx: &mut TestAppContext) {
    use fluent_components::input::part;
    use gpui_kit::base::LayoutDirection;
    use gpui_kit::div;

    let measure = |cx: &mut TestAppContext, dir: LayoutDirection| {
        cx.update(|cx| dir.set_global(cx));
        let (win_both, _) = mount_input(cx, |input| {
            input
                .before(div().w(px(16.)).h(px(16.)))
                .after(div().w(px(16.)).h(px(16.)))
        });
        let (before_b, field_b, after_b) = on(cx, win_both, |window, cx| {
            window.render_frame(cx);
            (
                bounds_of(window, part::CONTENT_BEFORE),
                bounds_of(window, part::FIELD),
                bounds_of(window, part::CONTENT_AFTER),
            )
        });
        // Single leading slot only: tests asymmetric slot_inset vs text_inset.
        let (win_one, state_one) =
            mount_input(cx, |input| input.before(div().w(px(16.)).h(px(16.))));
        let (frame_o, before_o, field_o) = on(cx, win_one, |window, cx| {
            window.render_frame(cx);
            (
                bounds_of(window, frame_id(&state_one)),
                bounds_of(window, part::CONTENT_BEFORE),
                bounds_of(window, part::FIELD),
            )
        });
        (before_b, field_b, after_b, frame_o, before_o, field_o)
    };

    let (ltr_before, ltr_field, ltr_after, ltr_frame, ltr_before_o, ltr_field_o) =
        measure(cx, LayoutDirection::Ltr);
    let (rtl_before, rtl_field, rtl_after, rtl_frame, rtl_before_o, rtl_field_o) =
        measure(cx, LayoutDirection::Rtl);

    // Slot order flips: before moves to the right of field, after to the left.
    assert!(ltr_before.right() <= ltr_field.left());
    assert!(ltr_field.right() <= ltr_after.left());
    assert!(
        rtl_after.right() <= rtl_field.left(),
        "RTL: after slot ({rtl_after:?}) should sit left of field ({rtl_field:?})"
    );
    assert!(
        rtl_field.right() <= rtl_before.left(),
        "RTL: field ({rtl_field:?}) should sit left of before slot ({rtl_before:?})"
    );

    // Asymmetric start/end insets swap between LTR and RTL.
    let ltr_start_inset = ltr_before_o.left() - ltr_frame.left();
    let ltr_end_inset = ltr_frame.right() - ltr_field_o.right();
    assert!(
        ltr_start_inset < ltr_end_inset,
        "LTR: slot inset ({ltr_start_inset:?}) should be smaller than text inset ({ltr_end_inset:?})"
    );
    let rtl_start_inset = rtl_frame.right() - rtl_before_o.right();
    let rtl_end_inset = rtl_field_o.left() - rtl_frame.left();
    assert_eq!(
        rtl_start_inset, ltr_start_inset,
        "RTL: start slot inset on right edge should match LTR left slot inset"
    );
    assert_eq!(
        rtl_end_inset, ltr_end_inset,
        "RTL: end text inset on left edge should match LTR right text inset"
    );
}

/// Where the text of `state` starts and ends in its box, from the left, and
/// the width of the box, by the carets at the two ends of its value.
///
/// The stand-in for a font these tests are laid out with puts the letters of
/// a right-to-left word in the order they are typed in, while the caret
/// before such a letter is at its right and the one after it at its left. So
/// the two carets are a letter in from the ends of a word that a font would
/// have turned round, and the letter is added back here. With real fonts the
/// carets are at the ends: `apps/gallery/tests/caret.rs`.
fn text_extent(state: &InputState) -> (Pixels, Pixels, Pixels) {
    let area = state.text_bounds().expect("the text is laid out");
    let value = state.value();
    let x = |offset: usize| {
        let caret = state.range_to_bounds(&(offset..offset));
        caret.expect("the offset is laid out").left() - area.left()
    };
    let (start, end) = (x(0), x(value.len()));
    let turned = value
        .chars()
        .next()
        .is_some_and(|first| ('\u{590}'..='\u{8ff}').contains(&first));
    let letter = match value.char_indices().nth(1) {
        Some((second, _)) if turned => (x(second) - start).abs(),
        _ => px(0.),
    };
    (
        start.min(end) - letter,
        start.max(end) + letter,
        area.size.width,
    )
}

#[gpui_kit::test]
fn live_single_line_text_aligns_to_start_edge_and_respects_explicit_style(cx: &mut TestAppContext) {
    use gpui_kit::TextAlign;
    use gpui_kit::base::LayoutDirection;

    let cases = [
        ("Search", ""),
        ("بحث", ""),
        ("", "مرحبا"),
        ("", "אבגד"),
        ("", "Latin"),
        ("", "1234"),
    ];

    let measure = |cx: &mut TestAppContext,
                   dir: LayoutDirection,
                   hint: &'static str,
                   value: &'static str,
                   explicit: Option<TextAlign>| {
        cx.update(|cx| dir.set_global(cx));
        let (window, state) = mount_input(cx, move |input| match explicit {
            Some(TextAlign::Left) => input.text_left(),
            Some(TextAlign::Center) => input.text_center(),
            Some(TextAlign::Right) => input.text_right(),
            None => input,
        });
        on(cx, window, |window, cx| {
            state.update(cx, |state, cx| {
                state.set_placeholder(hint, window, cx);
                if !value.is_empty() {
                    state.set_value(value, window, cx);
                }
            });
            window.render_frame(cx);
            window.render_frame(cx);
            let i = state.read(cx);
            let (left, right, width) = text_extent(i);
            (i.presentation().text_align(), width, left, right)
        })
    };

    for (hint, value) in cases {
        // An empty field's text is its hint, whose edges the field does not
        // tell: only which edge it is aligned to is checked for one here.
        let (ltr_align, ltr_w, ltr_left, ltr_right) =
            measure(cx, LayoutDirection::Ltr, hint, value, None);
        let (rtl_align, rtl_w, rtl_left, rtl_right) =
            measure(cx, LayoutDirection::Rtl, hint, value, None);
        let (explicit_align, explicit_w, explicit_left, explicit_right) =
            measure(cx, LayoutDirection::Rtl, hint, value, Some(TextAlign::Left));

        assert_eq!(
            ltr_align,
            TextAlign::Left,
            "LTR default ({hint:?}/{value:?})"
        );
        assert_eq!(
            rtl_align,
            TextAlign::Right,
            "RTL default ({hint:?}/{value:?})"
        );
        assert_eq!(
            explicit_align,
            TextAlign::Left,
            "RTL explicit .text_left() ({hint:?}/{value:?})"
        );
        if value.is_empty() {
            assert!(
                ltr_left < ltr_w / 2. && rtl_left > rtl_w / 2. && explicit_left < explicit_w / 2.,
                "empty hint ({hint:?}): the caret is at {ltr_left:?} of {ltr_w:?} in LTR, \
                 {rtl_left:?} of {rtl_w:?} in RTL and {explicit_left:?} with .text_left()"
            );
            continue;
        }
        assert!(
            ltr_left.abs() < px(0.01),
            "LTR default ({value:?}) should start at the left edge: {ltr_left:?}..{ltr_right:?} of {ltr_w:?}"
        );
        assert!(
            rtl_left > rtl_w / 2. && (rtl_w - rtl_right).abs() <= px(1.),
            "RTL default ({value:?}) should sit on the right edge: {rtl_left:?}..{rtl_right:?} of {rtl_w:?}"
        );
        assert!(
            explicit_left.abs() < px(0.01),
            "RTL explicit .text_left() ({value:?}) should start at the left edge: {explicit_left:?}..{explicit_right:?} of {explicit_w:?}"
        );
    }

    // Explicit caller alignment also wins in LTR.
    let (ltr_right_align, ltr_right_w, ltr_right_x0, ltr_right_xe) = measure(
        cx,
        LayoutDirection::Ltr,
        "",
        "Latin",
        Some(TextAlign::Right),
    );
    assert_eq!(ltr_right_align, TextAlign::Right);
    assert!(
        (ltr_right_w - ltr_right_x0.max(ltr_right_xe)).abs() <= px(1.),
        "LTR explicit .text_right() should sit on right edge: width={ltr_right_w:?} x0={ltr_right_x0:?} xe={ltr_right_xe:?}"
    );
    let (ltr_center_align, ltr_center_w, ltr_center_x0, ltr_center_xe) = measure(
        cx,
        LayoutDirection::Ltr,
        "",
        "Latin",
        Some(TextAlign::Center),
    );
    assert_eq!(ltr_center_align, TextAlign::Center);
    let mid = (ltr_center_x0 + ltr_center_xe) / 2.;
    assert!(
        (mid - ltr_center_w / 2.).abs() <= px(2.),
        "LTR explicit .text_center() should center text: width={ltr_center_w:?} mid={mid:?}"
    );

    cx.update(|cx| LayoutDirection::Ltr.set_global(cx));
}

#[gpui_kit::test]
fn live_text_align_does_not_loop_renders_or_notifications(cx: &mut TestAppContext) {
    use gpui_kit::TextAlign;
    use gpui_kit::base::LayoutDirection;

    cx.update(|cx| LayoutDirection::Ltr.set_global(cx));
    let renders = Rc::new(Cell::new(0usize));
    let notifications = Rc::new(Cell::new(0usize));
    let states = States::default();
    let obs_slot: Rc<OnceCell<gpui_kit::Subscription>> = Rc::default();
    let window = mount(cx, SMALL_WINDOW, {
        let renders = renders.clone();
        let notifications = notifications.clone();
        let states = states.clone();
        let obs_slot = obs_slot.clone();
        move |window, cx| {
            renders.set(renders.get() + 1);
            let state = &states.retained(1, window, cx)[0];
            obs_slot.get_or_init(|| {
                let notifications = notifications.clone();
                cx.observe(state, move |_, _, _| {
                    notifications.set(notifications.get() + 1);
                })
            });
            vec![Input::new(state).w(px(240.)).into_any_element()]
        }
    });
    let state = states.get(0);

    cx.run_until_parked();
    notifications.set(0);
    // Direct confirmation that `set_text_align` short-circuits on unchanged
    // values and notifies when the value actually changes.
    cx.update(|cx| state.update(cx, |s, cx| s.set_text_align(TextAlign::Left, cx)));
    cx.run_until_parked();
    assert_eq!(
        notifications.get(),
        0,
        "unchanged set_text_align must not notify"
    );
    cx.update(|cx| state.update(cx, |s, cx| s.set_text_align(TextAlign::Right, cx)));
    cx.run_until_parked();
    assert_eq!(
        notifications.get(),
        1,
        "changing set_text_align outside draw notifies observer once"
    );

    // GPUI suppresses notification delivery to a window while it draws.
    // Have another window read the state without mounting a second editor,
    // so the observer can detect notifications during the first window's draw.
    let _reader = mount(cx, SMALL_WINDOW, {
        let state = state.clone();
        move |_, cx| {
            let _ = state.read(cx).presentation().text_align();
            Vec::new()
        }
    });

    // Unstyled LTR control leaves a caller's state alignment untouched (0 notifications).
    notifications.set(0);
    on(cx, window, |window, cx| window.render_frame(cx));
    cx.run_until_parked();
    assert_eq!(
        state.read_with(cx, |s, _| s.presentation().text_align()),
        TextAlign::Right,
        "unstyled LTR Input must leave caller's InputState alignment intact"
    );
    assert_eq!(
        notifications.get(),
        0,
        "unstyled LTR Input must not rewrite caller's InputState alignment"
    );

    // Restore Left on the state and verify steady-state LTR -> RTL -> LTR round-trip.
    cx.update(|cx| state.update(cx, |s, cx| s.set_text_align(TextAlign::Left, cx)));
    cx.run_until_parked();
    notifications.set(0);
    let renders_before = renders.get();
    for _ in 0..5 {
        on(cx, window, |window, cx| window.render_frame(cx));
        cx.run_until_parked();
    }
    assert_eq!(
        notifications.get(),
        0,
        "LTR repeated frames must not notify"
    );
    assert_eq!(
        renders.get() - renders_before,
        5,
        "LTR must render only once per frame with no feedback loop"
    );

    // Switch to RTL: alignment transitions to Right with one notification,
    // and subsequent frames produce zero notifications and no feedback re-renders.
    cx.update(|cx| LayoutDirection::Rtl.set_global(cx));
    on(cx, window, |window, cx| window.render_frame(cx));
    cx.run_until_parked();
    assert_eq!(
        state.read_with(cx, |s, _| s.presentation().text_align()),
        TextAlign::Right
    );
    assert_eq!(notifications.get(), 1, "switching to RTL notifies once");
    notifications.set(0);
    let rtl_renders_before = renders.get();
    for _ in 0..5 {
        on(cx, window, |window, cx| window.render_frame(cx));
        cx.run_until_parked();
    }
    assert_eq!(
        notifications.get(),
        0,
        "RTL steady-state frames must not notify"
    );
    assert_eq!(
        renders.get() - rtl_renders_before,
        5,
        "RTL steady-state must render only once per frame with no feedback loop"
    );

    // Switch back to LTR on the same mounted state: restores Left with one
    // notification, then produces zero notifications across subsequent frames.
    cx.update(|cx| LayoutDirection::Ltr.set_global(cx));
    on(cx, window, |window, cx| window.render_frame(cx));
    cx.run_until_parked();
    assert_eq!(
        state.read_with(cx, |s, _| s.presentation().text_align()),
        TextAlign::Left,
        "switching back to LTR restores Left once"
    );
    assert_eq!(
        notifications.get(),
        1,
        "switching back to LTR notifies once"
    );
    notifications.set(0);
    let ltr_again_before = renders.get();
    for _ in 0..5 {
        on(cx, window, |window, cx| window.render_frame(cx));
        cx.run_until_parked();
    }
    assert_eq!(
        notifications.get(),
        0,
        "LTR after RTL round-trip must not notify"
    );
    assert_eq!(
        renders.get() - ltr_again_before,
        5,
        "LTR after RTL round-trip must render only once per frame"
    );
}

#[gpui_kit::test]
fn unstyled_ltr_preserves_state_alignment_and_inherited_disabled_centering(
    cx: &mut TestAppContext,
) {
    use fluent_components::{
        Combobox, ComboboxState, DatePicker, DatePickerState, FontPicker, FontPickerState,
        SearchBox, SpinButton, TagPicker, TagPickerState,
    };
    use gpui_kit::base::LayoutDirection;
    use gpui_kit::{TextAlign, div};

    cx.update(|cx| LayoutDirection::Ltr.set_global(cx));

    // 1. Caller's own InputState::set_text_align works as on main in unstyled LTR.
    for (align, expected_min_x) in [(TextAlign::Center, px(100.)), (TextAlign::Right, px(200.))] {
        let states = States::default();
        let win = mount(cx, SMALL_WINDOW, {
            let states = states.clone();
            move |window, cx| {
                let state = &states.retained(1, window, cx)[0];
                vec![Input::new(state).w(px(240.)).into_any_element()]
            }
        });
        let state = states.get(0);
        on(cx, win, |window, cx| {
            state.update(cx, |s, cx| {
                s.set_value("ABC", window, cx);
                s.set_text_align(align, cx);
            });
            window.render_frame(cx);
            window.render_frame(cx);
            let i = state.read(cx);
            assert_eq!(i.presentation().text_align(), align);
            let bounds = i.range_to_bounds(&(0..3)).expect("text bounds");
            assert!(
                bounds.left() > expected_min_x,
                "unstyled LTR Input must preserve caller state {align:?}: bounds={bounds:?}"
            );
        });
    }

    // 2. Disabled unstyled LTR controls inside `div().text_center().underline()`
    // match main: Input (163), SearchBox (176), Combobox (152), DatePicker (152)
    // inherit centering; SpinButton (30), FontPicker (33), TagPicker (33) stay
    // at their intrinsic left edge.
    let measure_inherited = |cx: &mut TestAppContext, host: &'static str| {
        let win = mount(cx, SMALL_WINDOW, move |window, cx| {
            let s = cx.new(|cx| InputState::new(window, cx).placeholder("Test"));
            s.update(cx, |s, cx| s.set_disabled(true, cx));
            let el = match host {
                "input" => Input::new(&s).w(px(320.)).into_any_element(),
                "search" => SearchBox::new(&s).w(px(320.)).into_any_element(),
                "spin" => SpinButton::new(&s).w(px(320.)).into_any_element(),
                "combo" => Combobox::new("p", &cx.new(|cx| ComboboxState::new(window, cx)))
                    .w(px(320.))
                    .placeholder("Test")
                    .disabled(true)
                    .into_any_element(),
                "date" => DatePicker::new("p", &cx.new(|cx| DatePickerState::new(window, cx)))
                    .w(px(320.))
                    .placeholder("Test")
                    .disabled(true)
                    .into_any_element(),
                "font" => FontPicker::new("p", &cx.new(|cx| FontPickerState::new(window, cx)))
                    .w(px(320.))
                    .placeholder("Test")
                    .disabled(true)
                    .into_any_element(),
                _ => TagPicker::new("p", &cx.new(|cx| TagPickerState::new(window, cx)))
                    .w(px(320.))
                    .placeholder("Test")
                    .disabled(true)
                    .into_any_element(),
            };
            vec![div().text_center().underline().child(el).into_any_element()]
        });
        on(cx, win, |window, cx| {
            window.render_frame(cx);
            let scale = window.scale_factor();
            let u = window
                .painted_underlines()
                .into_iter()
                .next()
                .expect("disabled underline");
            px(u.bounds.origin.x.as_f32() / scale)
        })
    };

    for (host, expected_x) in [
        ("input", px(163.)),
        ("search", px(176.)),
        ("combo", px(152.)),
        ("date", px(152.)),
        ("spin", px(30.)),
        ("font", px(33.)),
        ("tag", px(33.)),
    ] {
        let x = measure_inherited(cx, host);
        assert!(
            (x - expected_x).abs() <= px(2.),
            "inherited centering for LTR disabled {host}: expected ~{expected_x:?}, got {x:?}"
        );
    }
}

#[gpui_kit::test]
fn shared_state_with_conflicting_alignments_does_not_renotify_and_last_change_wins(
    cx: &mut TestAppContext,
) {
    use gpui_kit::TextAlign;
    use gpui_kit::base::LayoutDirection;

    let run_case = |cx: &mut TestAppContext,
                    dir: LayoutDirection,
                    a: Option<TextAlign>,
                    b: Option<TextAlign>,
                    expected: TextAlign| {
        cx.update(|cx| dir.set_global(cx));
        let first_align = Rc::new(Cell::new(a));
        let second_align = Rc::new(Cell::new(b));
        let states = States::default();
        let win = mount(cx, SMALL_WINDOW, {
            let states = states.clone();
            let first_align = first_align.clone();
            let second_align = second_align.clone();
            move |window, cx| {
                let s = &states.retained(1, window, cx)[0];
                let apply = |input: Input, align: Option<TextAlign>| match align {
                    Some(TextAlign::Left) => input.text_left(),
                    Some(TextAlign::Center) => input.text_center(),
                    Some(TextAlign::Right) => input.text_right(),
                    None => input,
                };
                vec![
                    apply(Input::new(s).id("one").w(px(240.)), first_align.get())
                        .into_any_element(),
                    apply(Input::new(s).id("two").w(px(240.)), second_align.get())
                        .into_any_element(),
                ]
            }
        });
        let state = states.get(0);
        let notifications = Rc::new(Cell::new(0usize));
        let _reader = mount(cx, SMALL_WINDOW, {
            let state = state.clone();
            move |_, cx| {
                let _ = state.read(cx).value();
                Vec::new()
            }
        });
        let _sub = cx.update({
            let notifications = notifications.clone();
            let state = state.clone();
            move |cx| {
                cx.observe(&state, move |_, _| {
                    notifications.set(notifications.get() + 1);
                })
            }
        });

        // Settle the initial frame, then verify 5 forced frames emit 0 notifications.
        on(cx, win, |window, cx| window.render_frame(cx));
        cx.run_until_parked();
        assert_eq!(
            state.read_with(cx, |s, _| s.presentation().text_align()),
            expected,
            "dir={dir:?} a={a:?} b={b:?}: expected initial {expected:?}"
        );

        notifications.set(0);
        for _ in 0..5 {
            on(cx, win, |window, cx| window.render_frame(cx));
            cx.run_until_parked();
        }
        assert_eq!(
            notifications.get(),
            0,
            "dir={dir:?} a={a:?} b={b:?}: 5 steady frames must emit 0 notifications"
        );

        // Changing the first control's answer notifies once and wins over the unchanged second.
        first_align.set(Some(TextAlign::Center));
        on(cx, win, |window, cx| window.render_frame(cx));
        cx.run_until_parked();
        assert_eq!(
            state.read_with(cx, |s, _| s.presentation().text_align()),
            TextAlign::Center,
            "dir={dir:?} a={a:?} b={b:?}: last control whose answer changed must win"
        );
        let after_change = notifications.get();
        assert_eq!(
            after_change,
            usize::from(expected != TextAlign::Center),
            "changing first control's answer must notify once"
        );

        notifications.set(0);
        for _ in 0..5 {
            on(cx, win, |window, cx| window.render_frame(cx));
            cx.run_until_parked();
        }
        assert_eq!(
            notifications.get(),
            0,
            "5 steady frames after dynamic alignment change must emit 0 notifications"
        );
    };

    run_case(cx, LayoutDirection::Ltr, None, None, TextAlign::Left);
    run_case(
        cx,
        LayoutDirection::Ltr,
        None,
        Some(TextAlign::Right),
        TextAlign::Right,
    );
    run_case(
        cx,
        LayoutDirection::Ltr,
        Some(TextAlign::Left),
        Some(TextAlign::Right),
        TextAlign::Right,
    );
    run_case(cx, LayoutDirection::Rtl, None, None, TextAlign::Right);
    run_case(
        cx,
        LayoutDirection::Rtl,
        None,
        Some(TextAlign::Left),
        TextAlign::Left,
    );

    cx.update(|cx| LayoutDirection::Ltr.set_global(cx));
}

#[gpui_kit::test]
fn disabled_and_live_text_agree_on_edge_across_sizes_and_styles(cx: &mut TestAppContext) {
    use gpui_kit::TextAlign;
    use gpui_kit::base::LayoutDirection;

    for (size, size_label) in SIZES {
        for dir in [LayoutDirection::Ltr, LayoutDirection::Rtl] {
            for explicit in [
                None,
                Some(TextAlign::Left),
                Some(TextAlign::Center),
                Some(TextAlign::Right),
            ] {
                cx.update(|cx| dir.set_global(cx));
                let apply = move |input: Input| {
                    let input = input.with_size(size).w(px(240.));
                    match explicit {
                        Some(TextAlign::Left) => input.text_left(),
                        Some(TextAlign::Center) => input.text_center(),
                        Some(TextAlign::Right) => input.text_right(),
                        None => input,
                    }
                };

                let (live_win, live_state) = mount_input(cx, apply);
                let (live_left, live_right) = on(cx, live_win, |window, cx| {
                    live_state.update(cx, |s, cx| s.set_value("Hello", window, cx));
                    window.render_frame(cx);
                    window.render_frame(cx);
                    let i = live_state.read(cx);
                    let b = i.range_to_bounds(&(0.."Hello".len())).expect("live bounds");
                    (b.left(), b.right())
                });

                let (dis_win, dis_state) = mount_input(cx, move |input| apply(input).underline());
                let (dis_left, dis_right) = on(cx, dis_win, |window, cx| {
                    dis_state.update(cx, |s, cx| {
                        s.set_value("Hello", window, cx);
                        s.set_disabled(true, cx);
                    });
                    window.render_frame(cx);
                    window.render_frame(cx);
                    let scale = window.scale_factor();
                    let u = window
                        .painted_underlines()
                        .into_iter()
                        .next()
                        .expect("disabled underline");
                    (
                        px(u.bounds.origin.x.as_f32() / scale),
                        px((u.bounds.origin.x + u.bounds.size.width).as_f32() / scale),
                    )
                });

                assert!(
                    (live_left - dis_left).abs() <= px(1.5)
                        && (live_right - dis_right).abs() <= px(1.5),
                    "size={size_label} dir={dir:?} explicit={explicit:?}: live ({live_left:?}..{live_right:?}) and disabled ({dis_left:?}..{dis_right:?}) must agree"
                );
            }
        }
    }

    cx.update(|cx| LayoutDirection::Ltr.set_global(cx));
}

#[gpui_kit::test]
fn all_single_line_hosts_align_live_text_to_start_edge_in_rtl(cx: &mut TestAppContext) {
    use fluent_components::{
        Combobox, ComboboxState, CommandPalette, CommandPaletteState, DatePicker, DatePickerState,
        FindBar, FindState, FontPicker, FontPickerState, ListboxOption, SearchBox, SpinButton,
        TagPicker, TagPickerOption, TagPickerState,
    };
    use gpui_kit::TextAlign;
    use gpui_kit::base::LayoutDirection;

    let assert_right = |label: &str, state: &Entity<InputState>, cx: &App| {
        let i = state.read(cx);
        assert_eq!(
            i.presentation().text_align(),
            TextAlign::Right,
            "{label}: expected TextAlign::Right in RTL"
        );
        let (left, right, width) = text_extent(i);
        assert!(
            left > width / 2. && (width - right).abs() <= px(1.5),
            "{label}: expected right-aligned text in RTL: {left:?}..{right:?} of {width:?}"
        );
    };

    let assert_left = |label: &str, state: &Entity<InputState>, cx: &App| {
        let i = state.read(cx);
        assert_eq!(
            i.presentation().text_align(),
            TextAlign::Left,
            "{label}: expected TextAlign::Left with explicit .text_left()"
        );
        let (left, right, _) = text_extent(i);
        assert!(
            left.abs() < px(0.01),
            "{label}: expected left-aligned text with .text_left(): {left:?}..{right:?}"
        );
    };

    cx.update(|cx| LayoutDirection::Rtl.set_global(cx));

    // SearchBox: default RTL and explicit .text_left().
    for explicit_left in [false, true] {
        let states = States::default();
        let win = mount(cx, SMALL_WINDOW, {
            let states = states.clone();
            move |window, cx| {
                let s = &states.retained(1, window, cx)[0];
                let mut sb = SearchBox::new(s).w(px(240.));
                if explicit_left {
                    sb = sb.text_left();
                }
                vec![sb.into_any_element()]
            }
        });
        let s = states.get(0);
        on(cx, win, |window, cx| {
            s.update(cx, |s, cx| s.set_value("مرحبا", window, cx));
            window.render_frame(cx);
            window.render_frame(cx);
            if explicit_left {
                assert_left("SearchBox", &s, cx);
            } else {
                assert_right("SearchBox", &s, cx);
            }
        });
    }

    // SpinButton: default RTL (live + disabled agree) and explicit .text_left().
    for explicit_left in [false, true] {
        let states = States::default();
        let win = mount(cx, SMALL_WINDOW, {
            let states = states.clone();
            move |window, cx| {
                let s = &states.retained(1, window, cx)[0];
                let mut sb = SpinButton::new(s).w(px(240.));
                if explicit_left {
                    sb = sb.text_left();
                }
                vec![sb.into_any_element()]
            }
        });
        let s = states.get(0);
        on(cx, win, |window, cx| {
            s.update(cx, |s, cx| s.set_value("1234", window, cx));
            window.render_frame(cx);
            window.render_frame(cx);
            if explicit_left {
                assert_left("SpinButton", &s, cx);
            } else {
                assert_right("SpinButton", &s, cx);
            }
        });
    }
    // SpinButton disabled vs live agreement in RTL.
    let sb_live_states = States::default();
    let sb_live_win = mount(cx, SMALL_WINDOW, {
        let states = sb_live_states.clone();
        move |window, cx| {
            let s = &states.retained(1, window, cx)[0];
            vec![SpinButton::new(s).w(px(240.)).into_any_element()]
        }
    });
    let sb_live_s = sb_live_states.get(0);
    let sb_live_bounds = on(cx, sb_live_win, |window, cx| {
        sb_live_s.update(cx, |s, cx| s.set_value("1234", window, cx));
        window.render_frame(cx);
        window.render_frame(cx);
        sb_live_s
            .read(cx)
            .range_to_bounds(&(0..4))
            .expect("spinbutton live bounds")
    });
    let sb_dis_states = States::default();
    let sb_dis_win = mount(cx, SMALL_WINDOW, {
        let states = sb_dis_states.clone();
        move |window, cx| {
            let s = &states.retained(1, window, cx)[0];
            vec![
                SpinButton::new(s)
                    .w(px(240.))
                    .underline()
                    .into_any_element(),
            ]
        }
    });
    let sb_dis_s = sb_dis_states.get(0);
    let sb_dis_left = on(cx, sb_dis_win, |window, cx| {
        sb_dis_s.update(cx, |s, cx| {
            s.set_value("1234", window, cx);
            s.set_disabled(true, cx);
        });
        window.render_frame(cx);
        window.render_frame(cx);
        let scale = window.scale_factor();
        let u = window
            .painted_underlines()
            .into_iter()
            .next()
            .expect("spinbutton disabled underline");
        px(u.bounds.origin.x.as_f32() / scale)
    });
    assert!(
        (sb_live_bounds.left() - sb_dis_left).abs() <= px(1.5),
        "RTL SpinButton live ({sb_live_bounds:?}) and disabled ({sb_dis_left:?}) must agree"
    );

    // Combobox: default RTL and explicit .text_left().
    for explicit_left in [false, true] {
        let cb_slot: Rc<OnceCell<Entity<ComboboxState>>> = Rc::default();
        let win = mount(cx, SMALL_WINDOW, {
            let cb_slot = cb_slot.clone();
            move |window, cx| {
                let st = cb_slot
                    .get_or_init(|| cx.new(|cx| ComboboxState::new(window, cx)))
                    .clone();
                let mut cb = Combobox::new("cb", &st)
                    .option(ListboxOption::new("a", "Alpha"))
                    .w(px(240.));
                if explicit_left {
                    cb = cb.text_left();
                }
                vec![cb.into_any_element()]
            }
        });
        let s = cb_slot
            .get()
            .unwrap()
            .read_with(cx, |st, _| st.input().clone());
        on(cx, win, |window, cx| {
            s.update(cx, |s, cx| s.set_value("Alpha", window, cx));
            window.render_frame(cx);
            window.render_frame(cx);
            if explicit_left {
                assert_left("Combobox", &s, cx);
            } else {
                assert_right("Combobox", &s, cx);
            }
        });
    }

    // DatePicker: default RTL and explicit .text_left().
    for explicit_left in [false, true] {
        let dp_slot: Rc<OnceCell<Entity<DatePickerState>>> = Rc::default();
        let win = mount(cx, SMALL_WINDOW, {
            let dp_slot = dp_slot.clone();
            move |window, cx| {
                let st = dp_slot
                    .get_or_init(|| cx.new(|cx| DatePickerState::new(window, cx)))
                    .clone();
                let mut dp = DatePicker::new("dp", &st).w(px(240.));
                if explicit_left {
                    dp = dp.text_left();
                }
                vec![dp.into_any_element()]
            }
        });
        let s = dp_slot
            .get()
            .unwrap()
            .read_with(cx, |st, _| st.input().clone());
        on(cx, win, |window, cx| {
            s.update(cx, |s, cx| s.set_value("5/21/2025", window, cx));
            window.render_frame(cx);
            window.render_frame(cx);
            if explicit_left {
                assert_left("DatePicker", &s, cx);
            } else {
                assert_right("DatePicker", &s, cx);
            }
        });
    }

    // TagPicker: default RTL and explicit .text_left().
    for explicit_left in [false, true] {
        let tp_slot: Rc<OnceCell<Entity<TagPickerState>>> = Rc::default();
        let win = mount(cx, SMALL_WINDOW, {
            let tp_slot = tp_slot.clone();
            move |window, cx| {
                let st = tp_slot
                    .get_or_init(|| cx.new(|cx| TagPickerState::new(window, cx)))
                    .clone();
                let mut tp = TagPicker::new("tp", &st)
                    .option(TagPickerOption::new("a", "Alex"))
                    .w(px(240.));
                if explicit_left {
                    tp = tp.text_left();
                }
                vec![tp.into_any_element()]
            }
        });
        let s = tp_slot
            .get()
            .unwrap()
            .read_with(cx, |st, _| st.input().clone());
        on(cx, win, |window, cx| {
            s.update(cx, |s, cx| s.set_value("Alex", window, cx));
            window.render_frame(cx);
            window.render_frame(cx);
            if explicit_left {
                assert_left("TagPicker", &s, cx);
            } else {
                assert_right("TagPicker", &s, cx);
            }
        });
    }

    // FontPicker: default RTL and explicit .text_left().
    for explicit_left in [false, true] {
        let fp_slot: Rc<OnceCell<Entity<FontPickerState>>> = Rc::default();
        let win = mount(cx, SMALL_WINDOW, {
            let fp_slot = fp_slot.clone();
            move |window, cx| {
                let st = fp_slot
                    .get_or_init(|| cx.new(|cx| FontPickerState::new(window, cx)))
                    .clone();
                let mut fp = FontPicker::new("fp", &st).w(px(240.));
                if explicit_left {
                    fp = fp.text_left();
                }
                vec![fp.into_any_element()]
            }
        });
        let s = fp_slot
            .get()
            .unwrap()
            .read_with(cx, |st, _| st.input().clone());
        on(cx, win, |window, cx| {
            s.update(cx, |s, cx| s.set_value("Inter", window, cx));
            window.render_frame(cx);
            window.render_frame(cx);
            if explicit_left {
                assert_left("FontPicker", &s, cx);
            } else {
                assert_right("FontPicker", &s, cx);
            }
        });
    }

    // FindBar: both find and replace fields, default RTL and explicit .text_left().
    for explicit_left in [false, true] {
        let fb_slot: Rc<OnceCell<Entity<FindState>>> = Rc::default();
        let win = mount(cx, SMALL_WINDOW, {
            let fb_slot = fb_slot.clone();
            move |window, cx| {
                let st = fb_slot
                    .get_or_init(|| {
                        cx.new(|cx| {
                            let mut fb = FindState::new(window, cx);
                            fb.set_replace_open(true, cx);
                            fb
                        })
                    })
                    .clone();
                let mut fb = FindBar::new("fb", &st).replaceable(true);
                if explicit_left {
                    fb = fb.text_left();
                }
                vec![fb.into_any_element()]
            }
        });
        let (find_s, replace_s) = fb_slot.get().unwrap().read_with(cx, |st, _| {
            (st.find_input().clone(), st.replace_input().clone())
        });
        on(cx, win, |window, cx| {
            find_s.update(cx, |s, cx| s.set_value("بحث", window, cx));
            replace_s.update(cx, |s, cx| s.set_value("مرحبا", window, cx));
            window.render_frame(cx);
            window.render_frame(cx);
            if explicit_left {
                assert_left("FindBar::find", &find_s, cx);
                assert_left("FindBar::replace", &replace_s, cx);
            } else {
                assert_right("FindBar::find", &find_s, cx);
                assert_right("FindBar::replace", &replace_s, cx);
            }
        });
    }

    // CommandPalette: default RTL.
    let cp_input: Rc<RefCell<Option<Entity<InputState>>>> = Rc::default();
    let _obs = cx.update(|cx| {
        let cp_input = cp_input.clone();
        cx.observe_new::<InputState>(move |_, _, cx| {
            *cp_input.borrow_mut() = Some(cx.entity());
        })
    });
    let cp_slot: Rc<OnceCell<Entity<CommandPaletteState>>> = Rc::default();
    let cp_win = mount(cx, SMALL_WINDOW, {
        let cp_slot = cp_slot.clone();
        move |window, cx| {
            let st = cp_slot
                .get_or_init(|| {
                    cx.new(|cx| {
                        let mut cp = CommandPaletteState::new(window, cx);
                        cp.open(window, cx);
                        cp
                    })
                })
                .clone();
            vec![CommandPalette::new("cp", &st).into_any_element()]
        }
    });
    let cp_s = cp_input.borrow().clone().expect("palette input state");
    on(cx, cp_win, |window, cx| {
        cp_s.update(cx, |s, cx| s.set_value("Open", window, cx));
        window.render_frame(cx);
        window.render_frame(cx);
        assert_right("CommandPalette", &cp_s, cx);
    });

    cx.update(|cx| LayoutDirection::Ltr.set_global(cx));
}

#[gpui_kit::test]
fn hidden_and_remounted_input_resets_fluent_alignment_and_preserves_caller_writes(
    cx: &mut TestAppContext,
) {
    use gpui_kit::TextAlign;
    use gpui_kit::base::LayoutDirection;

    let observe_steady =
        |cx: &mut TestAppContext, win: AnyWindowHandle, state: &Entity<InputState>| -> usize {
            let count = Rc::new(Cell::new(0usize));
            let _reader = mount(cx, SMALL_WINDOW, {
                let state = state.clone();
                move |_, cx| {
                    let _ = state.read(cx).value();
                    Vec::new()
                }
            });
            let _sub = cx.update({
                let count = count.clone();
                let state = state.clone();
                move |cx| {
                    cx.observe(&state, move |_, _| {
                        count.set(count.get() + 1);
                    })
                }
            });
            count.set(0);
            for _ in 0..5 {
                on(cx, win, |w, cx| w.render_frame(cx));
                cx.run_until_parked();
            }
            count.get()
        };

    for case in [
        "gap",
        "id-change",
        "swap",
        "ltr-style-gap",
        "caller-between",
        "caller-only-ltr",
    ] {
        let start_dir = if matches!(case, "ltr-style-gap" | "caller-only-ltr") {
            LayoutDirection::Ltr
        } else {
            LayoutDirection::Rtl
        };
        cx.update(|cx| start_dir.set_global(cx));

        let pair: Rc<OnceCell<[Entity<InputState>; 2]>> = Rc::default();
        let initial_style = if case == "ltr-style-gap" {
            Some(TextAlign::Right)
        } else {
            None
        };
        let config = Rc::new(Cell::new((0usize, "one", initial_style)));
        let win = mount(cx, SMALL_WINDOW, {
            let pair = pair.clone();
            let config = config.clone();
            move |window, cx| {
                let p = pair.get_or_init(|| {
                    [0, 1].map(|_| {
                        cx.new(|cx| {
                            let mut s = InputState::new(window, cx).default_value("Test");
                            if case == "caller-only-ltr" {
                                s.set_text_align(TextAlign::Center, cx);
                            }
                            s
                        })
                    })
                });
                let (idx, id, align) = config.get();
                if idx > 1 {
                    return Vec::new();
                }
                let input = Input::new(&p[idx]).id(id).w(px(320.));
                let input = match align {
                    Some(TextAlign::Left) => input.text_left(),
                    Some(TextAlign::Center) => input.text_center(),
                    Some(TextAlign::Right) => input.text_right(),
                    None => input,
                };
                vec![input.into_any_element()]
            }
        });
        let [s, t] = pair.get().unwrap();

        let frame = |cx: &mut TestAppContext| on(cx, win, |w, cx| w.render_frame(cx));
        match case {
            "gap" => {
                config.set((2, "one", None));
                frame(cx);
                cx.update(|cx| LayoutDirection::Ltr.set_global(cx));
                config.set((0, "one", None));
            }
            "id-change" => {
                config.set((0, "two", None));
                cx.update(|cx| LayoutDirection::Ltr.set_global(cx));
            }
            "swap" => {
                config.set((1, "one", None));
                frame(cx);
                assert_eq!(
                    t.read_with(cx, |i, _| i.presentation().text_align()),
                    TextAlign::Right
                );
                cx.update(|cx| LayoutDirection::Ltr.set_global(cx));
                frame(cx);
                assert_eq!(
                    t.read_with(cx, |i, _| i.presentation().text_align()),
                    TextAlign::Left
                );
                config.set((0, "one", None));
            }
            "ltr-style-gap" => {
                assert_eq!(
                    s.read_with(cx, |i, _| i.presentation().text_align()),
                    TextAlign::Right
                );
                config.set((2, "one", None));
                frame(cx);
                config.set((0, "one", None));
            }
            "caller-between" => {
                assert_eq!(
                    s.read_with(cx, |i, _| i.presentation().text_align()),
                    TextAlign::Right
                );
                config.set((2, "one", None));
                frame(cx);
                cx.update(|cx| {
                    s.update(cx, |i, cx| i.set_text_align(TextAlign::Center, cx));
                    LayoutDirection::Ltr.set_global(cx);
                });
                config.set((0, "one", None));
            }
            "caller-only-ltr" => {
                assert_eq!(
                    s.read_with(cx, |i, _| i.presentation().text_align()),
                    TextAlign::Center
                );
                config.set((2, "one", None));
                frame(cx);
                config.set((0, "one", None));
            }
            _ => unreachable!(),
        }

        frame(cx);
        frame(cx);
        let expected = if matches!(case, "caller-between" | "caller-only-ltr") {
            TextAlign::Center
        } else {
            TextAlign::Left
        };
        let (align, start_x) = on(cx, win, |_, cx| {
            let i = s.read(cx);
            let b = i.input_bounds();
            let start = i.range_to_bounds(&(0..0)).unwrap().left() - b.left();
            (i.presentation().text_align(), start)
        });
        assert_eq!(
            align, expected,
            "{case}: expected alignment {expected:?}, got {align:?} (start={start_x:?})"
        );
        if expected == TextAlign::Left {
            assert_eq!(
                start_x,
                px(0.),
                "{case}: expected text at left edge 0px, got {start_x:?}"
            );
        } else {
            assert!(
                start_x > px(100.),
                "{case}: expected caller Center alignment preserved, got {start_x:?}"
            );
        }

        let steady = observe_steady(cx, win, s);
        assert_eq!(
            steady, 0,
            "{case}: steady-state frames must emit 0 notifications"
        );
    }

    cx.update(|cx| LayoutDirection::Ltr.set_global(cx));
}

#[gpui_kit::test]
fn command_palette_and_findbar_replace_reset_alignment_when_hidden_across_direction_change(
    cx: &mut TestAppContext,
) {
    use fluent_components::{CommandPalette, CommandPaletteState, FindBar, FindState};
    use gpui_kit::TextAlign;
    use gpui_kit::base::LayoutDirection;

    // 1. CommandPalette: open in RTL, type "Open", close, switch to LTR, reopen.
    cx.update(|cx| LayoutDirection::Rtl.set_global(cx));
    let cp_editor: Rc<RefCell<Option<Entity<InputState>>>> = Rc::default();
    let _new_sub = cx.update({
        let cp_editor = cp_editor.clone();
        move |cx| {
            cx.observe_new::<InputState>(move |_, _, cx| {
                *cp_editor.borrow_mut() = Some(cx.entity());
            })
        }
    });
    let cp_slot: Rc<OnceCell<Entity<CommandPaletteState>>> = Rc::default();
    let cp_win = mount(cx, SMALL_WINDOW, {
        let cp_slot = cp_slot.clone();
        move |window, cx| {
            let p = cp_slot.get_or_init(|| {
                cx.new(|cx| {
                    let mut p = CommandPaletteState::new(window, cx);
                    p.open(window, cx);
                    p
                })
            });
            vec![CommandPalette::new("palette", p).into_any_element()]
        }
    });
    let cp_input = cp_editor.borrow().clone().expect("palette input");
    let cp_state = cp_slot.get().unwrap().clone();
    on(cx, cp_win, |window, cx| {
        cp_input.update(cx, |i, cx| i.set_value("Open", window, cx));
        window.render_frame(cx);
        window.render_frame(cx);
        assert_eq!(
            cp_input.read(cx).presentation().text_align(),
            TextAlign::Right
        );
        cp_state.update(cx, |p, cx| p.close(window, cx));
        window.render_frame(cx);
        window.render_frame(cx);
    });
    cx.update(|cx| LayoutDirection::Ltr.set_global(cx));
    cx.run_until_parked();
    on(cx, cp_win, |window, cx| {
        window.render_frame(cx);
        cp_state.update(cx, |p, cx| p.open(window, cx));
        window.render_frame(cx);
        window.render_frame(cx);
        let i = cp_input.read(cx);
        let b = i.input_bounds();
        let start = i.range_to_bounds(&(0..0)).unwrap().left() - b.left();
        assert_eq!(
            i.presentation().text_align(),
            TextAlign::Left,
            "CommandPalette query must return to Left after reopen in LTR (start={start:?})"
        );
        assert_eq!(start, px(0.));
    });
    let cp_notifies = Rc::new(Cell::new(0usize));
    let _cp_reader = mount(cx, SMALL_WINDOW, {
        let s = cp_input.clone();
        move |_, cx| {
            let _ = s.read(cx).value();
            Vec::new()
        }
    });
    let _cp_sub = cx.update({
        let n = cp_notifies.clone();
        let s = cp_input.clone();
        move |cx| cx.observe(&s, move |_, _| n.set(n.get() + 1))
    });
    for _ in 0..5 {
        on(cx, cp_win, |w, cx| w.render_frame(cx));
        cx.run_until_parked();
    }
    assert_eq!(cp_notifies.get(), 0, "CommandPalette steady-state notifies");

    // 2. FindBar: expand Replace in RTL, collapse, switch to LTR, expand.
    cx.update(|cx| LayoutDirection::Rtl.set_global(cx));
    let fb_slot: Rc<OnceCell<Entity<FindState>>> = Rc::default();
    let fb_win = mount(cx, SMALL_WINDOW, {
        let fb_slot = fb_slot.clone();
        move |window, cx| {
            let fb = fb_slot.get_or_init(|| {
                cx.new(|cx| {
                    let mut fb = FindState::new(window, cx);
                    fb.set_replace_open(true, cx);
                    fb
                })
            });
            vec![FindBar::new("fb", fb).replaceable(true).into_any_element()]
        }
    });
    let fb_state = fb_slot.get().unwrap().clone();
    let (find_in, rep_in) = fb_state.read_with(cx, |s, _| {
        (s.find_input().clone(), s.replace_input().clone())
    });
    on(cx, fb_win, |window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
        assert_eq!(
            rep_in.read(cx).presentation().text_align(),
            TextAlign::Right
        );
        fb_state.update(cx, |s, cx| s.set_replace_open(false, cx));
        window.render_frame(cx);
        window.render_frame(cx);
    });
    cx.update(|cx| LayoutDirection::Ltr.set_global(cx));
    on(cx, fb_win, |window, cx| {
        window.render_frame(cx);
        fb_state.update(cx, |s, cx| s.set_replace_open(true, cx));
        window.render_frame(cx);
        window.render_frame(cx);
        for (name, st) in [("find", &find_in), ("replace", &rep_in)] {
            let i = st.read(cx);
            let b = i.input_bounds();
            let start = i.range_to_bounds(&(0..0)).unwrap().left() - b.left();
            assert_eq!(
                i.presentation().text_align(),
                TextAlign::Left,
                "FindBar {name} must return to Left after LTR expand (start={start:?})"
            );
            assert_eq!(start, px(0.));
        }
    });
    let rep_notifies = Rc::new(Cell::new(0usize));
    let _rep_reader = mount(cx, SMALL_WINDOW, {
        let s = rep_in.clone();
        move |_, cx| {
            let _ = s.read(cx).value();
            Vec::new()
        }
    });
    let _rep_sub = cx.update({
        let n = rep_notifies.clone();
        let s = rep_in.clone();
        move |cx| cx.observe(&s, move |_, _| n.set(n.get() + 1))
    });
    for _ in 0..5 {
        on(cx, fb_win, |w, cx| w.render_frame(cx));
        cx.run_until_parked();
    }
    assert_eq!(
        rep_notifies.get(),
        0,
        "FindBar Replace steady-state notifies"
    );

    cx.update(|cx| LayoutDirection::Ltr.set_global(cx));
}

#[gpui_kit::test]
fn disabled_text_follows_live_state_after_caller_write_under_explicit_style(
    cx: &mut TestAppContext,
) {
    use fluent_components::{FontPicker, FontPickerState, TagPicker, TagPickerState};
    use gpui_kit::TextAlign;
    use gpui_kit::base::LayoutDirection;

    cx.update(|cx| LayoutDirection::Ltr.set_global(cx));

    // Plain Input: .text_right() on control, then caller writes Left to state.
    let states = States::default();
    let win = mount(cx, SMALL_WINDOW, {
        let states = states.clone();
        move |window, cx| {
            let s = &states.retained(1, window, cx)[0];
            vec![
                Input::new(s)
                    .w(px(320.))
                    .text_right()
                    .underline()
                    .into_any_element(),
            ]
        }
    });
    let state = states.get(0);
    on(cx, win, |window, cx| {
        state.update(cx, |s, cx| {
            s.set_value("Test", window, cx);
        });
        window.render_frame(cx);
        assert_eq!(state.read(cx).presentation().text_align(), TextAlign::Right);
        state.update(cx, |s, cx| s.set_text_align(TextAlign::Left, cx));
        window.render_frame(cx);
        window.render_frame(cx);
        let live_x = state
            .read(cx)
            .range_to_bounds(&(0..4))
            .expect("live bounds")
            .left();
        state.update(cx, |s, cx| s.set_disabled(true, cx));
        window.render_frame(cx);
        window.render_frame(cx);
        let scale = window.scale_factor();
        let dis_x = px(window.painted_underlines()[0].bounds.origin.x.as_f32() / scale);
        assert!(
            (live_x - dis_x).abs() <= px(1.5),
            "Input: disabled ({dis_x:?}) must match caller-written live ({live_x:?})"
        );
    });

    // FontPicker and TagPicker: .text_right() on picker, then caller writes Left to state.
    for is_font in [true, false] {
        let disabled = Rc::new(Cell::new(false));
        let editor: Rc<OnceCell<Entity<InputState>>> = Rc::default();
        let fp_slot: Rc<OnceCell<Entity<FontPickerState>>> = Rc::default();
        let tp_slot: Rc<OnceCell<Entity<TagPickerState>>> = Rc::default();
        let win = mount(cx, SMALL_WINDOW, {
            let disabled = disabled.clone();
            let editor = editor.clone();
            let fp_slot = fp_slot.clone();
            let tp_slot = tp_slot.clone();
            move |window, cx| {
                let dis = disabled.get();
                if is_font {
                    let st = fp_slot.get_or_init(|| cx.new(|cx| FontPickerState::new(window, cx)));
                    editor.get_or_init(|| st.read(cx).input().clone());
                    vec![
                        FontPicker::new("fp", st)
                            .placeholder("Test")
                            .disabled(dis)
                            .w(px(320.))
                            .text_right()
                            .underline()
                            .into_any_element(),
                    ]
                } else {
                    let st = tp_slot.get_or_init(|| cx.new(|cx| TagPickerState::new(window, cx)));
                    editor.get_or_init(|| st.read(cx).input().clone());
                    vec![
                        TagPicker::new("tp", st)
                            .placeholder("Test")
                            .disabled(dis)
                            .w(px(320.))
                            .text_right()
                            .underline()
                            .into_any_element(),
                    ]
                }
            }
        });
        let s = editor.get().unwrap().clone();
        on(cx, win, |window, cx| {
            window.render_frame(cx);
            assert_eq!(s.read(cx).presentation().text_align(), TextAlign::Right);
            s.update(cx, |s, cx| s.set_text_align(TextAlign::Left, cx));
            window.render_frame(cx);
            window.render_frame(cx);
            let live_x = s
                .read(cx)
                .range_to_bounds(&(0..0))
                .expect("picker live bounds")
                .left();
            disabled.set(true);
            window.render_frame(cx);
            window.render_frame(cx);
            let scale = window.scale_factor();
            let dis_x = px(window.painted_underlines()[0].bounds.origin.x.as_f32() / scale);
            assert!(
                (live_x - dis_x).abs() <= px(1.5),
                "picker (is_font={is_font}): disabled ({dis_x:?}) must match caller-written live ({live_x:?})"
            );
        });
    }
}

#[gpui_kit::test]
fn rtl_arrows_move_logically_through_digits_and_latin_text(cx: &mut TestAppContext) {
    use gpui_kit::base::LayoutDirection;

    cx.update(|cx| LayoutDirection::Rtl.set_global(cx));

    for (label, text) in [("digits", "2026-12-14"), ("latin", "hello")] {
        let states = States::default();
        let window = mount(cx, SMALL_WINDOW, {
            let states = states.clone();
            move |window, cx| {
                let state = &states.retained(1, window, cx)[0];
                vec![Input::new(state).w(px(240.)).into_any_element()]
            }
        });
        let state = states.get(0);

        on(cx, window, |window, cx| {
            state.update(cx, |s, cx| {
                s.set_value(text, window, cx);
                s.focus(window, cx);
                s.set_selected_range(0..0, cx);
            });
            window.render_frame(cx);
            assert_eq!(state.read(cx).selected_range(), 0..0);

            window.press("right", cx);
            assert_eq!(
                state.read(cx).selected_range(),
                1..1,
                "RTL interface: Right must advance logically through {label}"
            );

            window.press("left", cx);
            assert_eq!(
                state.read(cx).selected_range(),
                0..0,
                "RTL interface: Left must move back logically through {label}"
            );
        });
    }

    // An Arabic line remains mirrored under RTL: Left advances into the text
    // and Right moves back toward the start.
    let arabic = "مرحبا";
    let first_char_len = arabic.chars().next().unwrap().len_utf8();
    let states = States::default();
    let window = mount(cx, SMALL_WINDOW, {
        let states = states.clone();
        move |window, cx| {
            let state = &states.retained(1, window, cx)[0];
            vec![Input::new(state).w(px(240.)).into_any_element()]
        }
    });
    let state = states.get(0);
    on(cx, window, |window, cx| {
        state.update(cx, |s, cx| {
            s.set_value(arabic, window, cx);
            s.focus(window, cx);
            s.set_selected_range(0..0, cx);
        });
        window.render_frame(cx);

        window.press("left", cx);
        assert_eq!(
            state.read(cx).selected_range(),
            first_char_len..first_char_len,
            "RTL interface: Left must advance in an Arabic line"
        );

        window.press("right", cx);
        assert_eq!(
            state.read(cx).selected_range(),
            0..0,
            "RTL interface: Right must move back in an Arabic line"
        );
    });

    cx.update(|cx| LayoutDirection::Ltr.set_global(cx));
}

// A disabled field is drawn as its text alone. A hint that does not fit ends
// in an ellipsis; a value is cut at the edge, as it is in an enabled field.
#[gpui_kit::test]
fn a_disabled_fields_long_hint_ends_in_an_ellipsis(cx: &mut TestAppContext) {
    use fluent_components::input::part;
    use gpui_kit::base::LayoutDirection;
    const LONG: &str =
        "Extensions of the files this language is used for, with spaces between them";
    // The line under the text is as wide as the text that is painted.
    let text_width = |window: &Window| {
        let lines = window.painted_underlines();
        assert_eq!(lines.len(), 1, "one line of text");
        px(lines[0].bounds.size.width.as_f32() / window.scale_factor())
    };
    let (window, state) = mount_input(cx, |input| input.underline());
    for direction in [LayoutDirection::Ltr, LayoutDirection::Rtl] {
        cx.update(|cx| direction.set_global(cx));
        on(cx, window, |window, cx| {
            state.update(cx, |state, cx| {
                state.set_value("", window, cx);
                state.set_placeholder(LONG, window, cx);
                state.set_disabled(true, cx);
            });
            window.render_frame(cx);
            let room = bounds_of(window, part::FIELD).size.width;
            let cut = text_width(window);
            assert!(cut <= room, "{direction:?}: {cut:?} of hint in {room:?}");
            assert!(
                cut > room / 2.,
                "{direction:?}: only {cut:?} of the hint is left"
            );
            assert_eq!(field(window, Role::TextInput).placeholder(), Some(LONG));

            state.update(cx, |state, cx| state.set_value(LONG, window, cx));
            window.render_frame(cx);
            assert!(text_width(window) > room, "{direction:?}: a value is whole");
        });
    }
    cx.update(|cx| LayoutDirection::Ltr.set_global(cx));
}
