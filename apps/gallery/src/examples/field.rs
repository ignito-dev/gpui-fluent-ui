//! The Field page's examples.

use gpui_fluent_ui::component::layout::{Space, row, stack};
use gpui_fluent_ui::component::{
    Checkbox, CheckboxState, Field, FieldValidationState, Input, InputState, Sizable as _,
};
use gpui_fluent_ui::{App, IntoElement, ParentElement, Styled as _, Window};

use crate::layout::FIELD_WIDTH;

pub const SOURCE: &str = include_str!("field.rs");

/// Replace the hint with a specific correction when the address lacks an @
/// sign.
pub fn lead(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let name = window.use_keyed_state("field-example/name", cx, |window, cx| {
        InputState::new(window, cx)
    });
    let email = window.use_keyed_state("field-example/email", cx, |window, cx| {
        InputState::new(window, cx).placeholder("name@example.com")
    });
    let address = email.read(cx).value();
    let email_field = Field::new("field-example/email-field", "Email")
        .access_key('e')
        .control(Input::new(&email))
        .required(true)
        .w(FIELD_WIDTH)
        .max_w_full();
    let email_field = if address.is_empty() {
        email_field.hint("Receipts are sent here.")
    } else if address.contains('@') {
        email_field.with_validation(FieldValidationState::Success, "Receipts are sent here.")
    } else {
        email_field.with_validation(
            FieldValidationState::Error,
            "Enter an email address like name@example.com.",
        )
    };
    stack(Space::M)
        .items_start()
        .w_full()
        .child(
            // Alt+N goes to this field and Alt+E to the next.
            Field::new("field-example/name-field", "Name on the card")
                .access_key('n')
                .control(Input::new(&name))
                .required(true)
                .w(FIELD_WIDTH)
                .max_w_full(),
        )
        .child(email_field)
}

/// Align short labels beside their controls in a compact settings list.
pub fn horizontal(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let server = window.use_keyed_state("field-example/server", cx, |window, cx| {
        InputState::new(window, cx).default_value("mail.example.com")
    });
    let port = window.use_keyed_state("field-example/port", cx, |window, cx| {
        InputState::new(window, cx).default_value("993")
    });
    stack(Space::S)
        .w_full()
        .child(
            Field::new("field-example/server-field", "Server")
                .horizontal()
                .control(Input::new(&server)),
        )
        .child(
            Field::new("field-example/port-field", "Port")
                .horizontal()
                .control(Input::new(&port))
                .info("993 for IMAP over TLS."),
        )
}

/// Size a field and its input together. A custom child such as a checkbox
/// takes its own size.
pub fn other_controls(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let agreed = window.use_keyed_state("field-example/agreed", cx, |_, _| false);
    let code = window.use_keyed_state("field-example/code", cx, |window, cx| {
        InputState::new(window, cx).placeholder("SPRING25")
    });
    let checked = *agreed.read(cx);
    stack(Space::M)
        .items_start()
        .w_full()
        .child(
            // Wrap the checkbox in a row to keep its hit area close to its label.
            Field::new("field-example/terms-field", "Terms")
                .small()
                .required(true)
                .child(
                    row(Space::None).child(
                        Checkbox::new("field-example/terms")
                            .small()
                            .label("I have read the terms of sale")
                            .checked(checked)
                            .on_change(move |state: &CheckboxState, _, cx| {
                                let checked = *state == CheckboxState::Checked;
                                agreed.update(cx, |agreed, cx| {
                                    *agreed = checked;
                                    cx.notify();
                                })
                            }),
                    ),
                ),
        )
        .child(
            Field::new("field-example/code-field", "Discount code")
                .small()
                .control(Input::new(&code))
                .w(FIELD_WIDTH)
                .max_w_full(),
        )
}
