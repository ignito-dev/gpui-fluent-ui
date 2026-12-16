//! The Input page's examples.

use gpui_fluent_ui::assets::IconName;
use gpui_fluent_ui::component::layout::{Space, row, stack};
use gpui_fluent_ui::component::{
    Field, FieldValidationState, Icon, Input, InputAppearance, InputState, Sizable as _, Text,
};
use gpui_fluent_ui::{App, IntoElement, ParentElement, Styled, Window};

use crate::layout::FIELD_WIDTH;

pub const SOURCE: &str = include_str!("input.rs");

/// Retain the input state across renders and use a field for the label and
/// hint.
pub fn lead(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let name = window.use_keyed_state("input-example/name", cx, |window, cx| {
        InputState::new(window, cx).placeholder("Quarterly report")
    });
    Field::new("input-example/name-field", "Project name")
        .control(Input::new(&name))
        .hint("Shown to everyone on the project.")
        .w(FIELD_WIDTH)
        .max_w_full()
}

/// Give each appearance an accessible name that persists after typing.
pub fn appearances(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let field =
        |key: &'static str, appearance, label: &'static str, window: &mut Window, cx: &mut App| {
            let state = window.use_keyed_state(key, cx, move |window, cx| {
                InputState::new(window, cx).placeholder(label)
            });
            Input::new(&state)
                .with_appearance(appearance)
                .accessibility_label(label)
                .w(FIELD_WIDTH)
                .max_w_full()
        };
    stack(Space::S)
        .items_start()
        .w_full()
        .child(field(
            "input-example/outline",
            InputAppearance::Outline,
            "Outline",
            window,
            cx,
        ))
        .child(field(
            "input-example/underline",
            InputAppearance::Underline,
            "Underline",
            window,
            cx,
        ))
        .child(field(
            "input-example/filled-darker",
            InputAppearance::FilledDarker,
            "Filled darker",
            window,
            cx,
        ))
        .child(field(
            "input-example/filled-lighter",
            InputAppearance::FilledLighter,
            "Filled lighter",
            window,
            cx,
        ))
}

/// Compare input heights while keeping the field width constant.
pub fn sizes(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let small = window.use_keyed_state("input-example/small", cx, |window, cx| {
        InputState::new(window, cx).placeholder("Small")
    });
    let medium = window.use_keyed_state("input-example/medium", cx, |window, cx| {
        InputState::new(window, cx).placeholder("Medium")
    });
    let large = window.use_keyed_state("input-example/large", cx, |window, cx| {
        InputState::new(window, cx).placeholder("Large")
    });
    stack(Space::S)
        .items_start()
        .w_full()
        .child(
            Input::new(&small)
                .small()
                .accessibility_label("Small")
                .w(FIELD_WIDTH)
                .max_w_full(),
        )
        .child(
            Input::new(&medium)
                .accessibility_label("Medium")
                .w(FIELD_WIDTH)
                .max_w_full(),
        )
        .child(
            Input::new(&large)
                .large()
                .accessibility_label("Large")
                .w(FIELD_WIDTH)
                .max_w_full(),
        )
}

/// Place an icon before the text or a unit after it to clarify the expected
/// value.
pub fn content(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let person = window.use_keyed_state("input-example/person", cx, |window, cx| {
        InputState::new(window, cx).placeholder("Find a person")
    });
    let amount = window.use_keyed_state("input-example/amount", cx, |window, cx| {
        InputState::new(window, cx).default_value("120")
    });
    stack(Space::S)
        .items_start()
        .w_full()
        .child(
            Input::new(&person)
                .before(Icon::new(IconName::Person))
                .accessibility_label("Find a person")
                .w(FIELD_WIDTH)
                .max_w_full(),
        )
        .child(
            Input::new(&amount)
                .after(Text::new("minutes").secondary())
                .accessibility_label("Length in minutes")
                .w(FIELD_WIDTH)
                .max_w_full(),
        )
}

/// Type an @ sign to switch this sample from an error to a success message.
pub fn validation(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let email = window.use_keyed_state("input-example/email", cx, |window, cx| {
        InputState::new(window, cx).default_value("ana.lopez")
    });
    let valid = email.read(cx).value().contains('@');
    let field = Field::new("input-example/email-field", "Email")
        .control(Input::new(&email))
        .required(true)
        .w(FIELD_WIDTH)
        .max_w_full();
    if valid {
        field.with_validation(FieldValidationState::Success, "This address can be used.")
    } else {
        field.with_validation(
            FieldValidationState::Error,
            "Enter an address with an @, like ana@contoso.com.",
        )
    }
}

/// Use read-only mode when people still need to copy the value.
pub fn unavailable(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let readonly = window.use_keyed_state("input-example/readonly", cx, |window, cx| {
        let mut state = InputState::new(window, cx).default_value("INV-2041");
        state.set_readonly(true, cx);
        state
    });
    let disabled = window.use_keyed_state("input-example/disabled", cx, |window, cx| {
        let mut state = InputState::new(window, cx).default_value("Not available yet");
        state.set_disabled(true, cx);
        state
    });
    row(Space::S)
        .flex_wrap()
        .w_full()
        .child(
            Field::new("input-example/readonly-field", "Invoice")
                .control(Input::new(&readonly))
                .w(FIELD_WIDTH)
                .max_w_full(),
        )
        .child(
            Field::new("input-example/disabled-field", "Reference")
                .control(Input::new(&disabled))
                .disabled(true)
                .w(FIELD_WIDTH)
                .max_w_full(),
        )
}
