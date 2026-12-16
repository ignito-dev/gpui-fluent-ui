//! The SpinButton page's examples.

use gpui_fluent_ui::component::layout::{Space, stack};
use gpui_fluent_ui::component::{
    Field, FieldValidationState, InputState, SpinButton, SpinButtonAppearance, Text,
};
use gpui_fluent_ui::{App, IntoElement, ParentElement, Styled as _, Window};

use crate::layout::FIELD_LEAST_WIDTH;

pub const SOURCE: &str = include_str!("spinbutton.rs");

/// Ticket price in pounds.
const PRICE: u32 = 12;

/// Validate typed counts before calculating the total. The bounds apply to steps.
pub fn lead(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let tickets = window.use_keyed_state("spinbutton-example/tickets", cx, |window, cx| {
        InputState::new(window, cx).default_value("2")
    });
    let count = tickets.read(cx).value().parse::<u32>().ok();
    stack(Space::S)
        .items_start()
        .child(
            Field::new("spinbutton-example/tickets-field", "Tickets")
                .control(SpinButton::new(&tickets).min(1.).max(10.))
                .hint(format!("£{PRICE} each, up to 10."))
                .w(FIELD_LEAST_WIDTH),
        )
        .child(
            Text::new(match count {
                Some(count @ 1..=10) => format!("Total £{}", count * PRICE),
                _ => "Enter 1 to 10 tickets".to_string(),
            })
            .secondary(),
        )
}

/// Use quarter-hour steps for arrows and whole hours for Page Up and Page Down.
pub fn steps(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let hours = window.use_keyed_state("spinbutton-example/hours", cx, |window, cx| {
        InputState::new(window, cx).default_value("1.5")
    });
    Field::new("spinbutton-example/hours-field", "Hours worked")
        .control(
            SpinButton::new(&hours)
                .min(0.)
                .max(24.)
                .step(0.25)
                .page_step(1.),
        )
        .w(FIELD_LEAST_WIDTH)
}

/// Validate a decimal comma on Enter or blur, leaving invalid text editable.
pub fn decimal_comma(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let weight = window.use_keyed_state("spinbutton-example/weight", cx, |window, cx| {
        InputState::new(window, cx).default_value("1,5")
    });
    let result = window.use_keyed_state("spinbutton-example/commit", cx, |_, _| None);
    let committed = *result.read(cx);
    let spin = SpinButton::new(&weight)
        .min(0.)
        .max(20.)
        .step(0.25)
        .number_format(
            |text| {
                // Reject grouping and decimal points instead of guessing the locale.
                if !text.chars().all(|c| c.is_ascii_digit() || c == ',') {
                    return None;
                }
                text.replace(',', ".").parse().ok()
            },
            |n| n.to_string().replace('.', ",").into(),
        )
        .on_commit(move |value, _, cx| {
            result.update(cx, |last, cx| {
                *last = Some(*value);
                cx.notify();
            })
        });
    let field = Field::new("spinbutton-example/weight-field", "Weight (kg)")
        .control(spin)
        .w(FIELD_LEAST_WIDTH)
        .max_w_full();
    match committed {
        None => field.hint("Enter a weight from 0 to 20, such as 1,5."),
        Some(Ok(n)) => field.hint(format!("Saved {} kg", n.to_string().replace('.', ","))),
        Some(Err(_)) => field.with_validation(
            FieldValidationState::Error,
            "Use 0 to 20 with a decimal comma.",
        ),
    }
}

/// Compare outline, underline and filled spin buttons with the same starting value.
pub fn appearances(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let spin = |key: &'static str,
                appearance: SpinButtonAppearance,
                label: &'static str,
                window: &mut Window,
                cx: &mut App| {
        let state = window.use_keyed_state(key, cx, |window, cx| {
            InputState::new(window, cx).default_value("4")
        });
        SpinButton::new(&state)
            .with_appearance(appearance)
            .accessibility_label(label)
            .w(FIELD_LEAST_WIDTH)
    };
    stack(Space::S)
        .child(spin(
            "spinbutton-example/outline",
            SpinButtonAppearance::Outline,
            "Outline",
            window,
            cx,
        ))
        .child(spin(
            "spinbutton-example/underline",
            SpinButtonAppearance::Underline,
            "Underline",
            window,
            cx,
        ))
        .child(spin(
            "spinbutton-example/filled-darker",
            SpinButtonAppearance::FilledDarker,
            "Filled darker",
            window,
            cx,
        ))
}
