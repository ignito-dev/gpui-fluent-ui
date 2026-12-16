//! The DatePicker page's examples.

use gpui_fluent_ui::component::layout::{Space, stack};
use gpui_fluent_ui::component::{
    Date, DatePicker, DatePickerAppearance, DatePickerState, Field, FieldValidationState, Text,
};
use gpui_fluent_ui::{App, IntoElement, ParentElement, Styled as _, Window};

use crate::layout::FIELD_WIDTH;

pub const SOURCE: &str = include_str!("datepicker.rs");

/// Store the same date whether someone types it or picks it from the calendar.
pub fn lead(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let picker = window.use_keyed_state("datepicker-example/due", cx, DatePickerState::new);
    let due = window.use_keyed_state("datepicker-example/due-date", cx, |_, _| None::<Date>);
    let day = *due.read(cx);
    stack(Space::S)
        .items_start()
        .child(
            Field::new("datepicker-example/due-field", "Due date")
                .control(
                    DatePicker::new("datepicker-example/due-picker", &picker)
                        .value(day)
                        .allow_text_input(true)
                        .placeholder("Choose or type a date")
                        .on_change(move |day: &Option<Date>, _, cx| {
                            let day = *day;
                            due.update(cx, |due, cx| {
                                *due = day;
                                cx.notify();
                            })
                        }),
                )
                .hint("Type a date as 14/05/2025, or open the calendar.")
                .w(FIELD_WIDTH)
                .max_w_full(),
        )
        .child(
            Text::new(match day {
                Some(day) => format!("Due on {}", day.strftime("%A %-d %B")),
                None => "No due date".to_string(),
            })
            .secondary(),
        )
}

/// Give each picker its own state so changing one date leaves the others
/// intact.
pub fn appearances(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let picker = |key: &'static str,
                  date_key: &'static str,
                  appearance: DatePickerAppearance,
                  label: &'static str,
                  window: &mut Window,
                  cx: &mut App| {
        let state = window.use_keyed_state(key, cx, DatePickerState::new);
        let value = window.use_keyed_state(date_key, cx, |_, _| None::<Date>);
        DatePicker::new(key, &state)
            .with_appearance(appearance)
            .accessibility_label(label)
            .placeholder(label)
            .value(*value.read(cx))
            .on_change(move |day: &Option<Date>, _, cx| {
                let day = *day;
                value.update(cx, |value, cx| {
                    *value = day;
                    cx.notify();
                })
            })
            .w(FIELD_WIDTH)
            .max_w_full()
    };
    stack(Space::S)
        .items_start()
        .w_full()
        .child(picker(
            "datepicker-example/outline",
            "datepicker-example/outline-date",
            DatePickerAppearance::Outline,
            "Outline",
            window,
            cx,
        ))
        .child(picker(
            "datepicker-example/underline",
            "datepicker-example/underline-date",
            DatePickerAppearance::Underline,
            "Underline",
            window,
            cx,
        ))
        .child(picker(
            "datepicker-example/borderless",
            "datepicker-example/borderless-date",
            DatePickerAppearance::Borderless,
            "Borderless",
            window,
            cx,
        ))
}

/// Disable the return date and clear the start date error after selection.
pub fn disabled_and_invalid(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let off = window.use_keyed_state("datepicker-example/off", cx, DatePickerState::new);
    let wrong = window.use_keyed_state("datepicker-example/wrong", cx, DatePickerState::new);
    let start = window.use_keyed_state("datepicker-example/start-date", cx, |_, _| None::<Date>);
    let value = *start.read(cx);
    let field = Field::new("datepicker-example/wrong-field", "Start date")
        .required(true)
        .control(
            DatePicker::new("datepicker-example/wrong-picker", &wrong)
                .value(value)
                .invalid(value.is_none())
                .placeholder("Choose a start date")
                .on_change(move |day, _, cx| {
                    start.update(cx, |start, cx| {
                        *start = *day;
                        cx.notify();
                    });
                }),
        )
        .w(FIELD_WIDTH)
        .max_w_full();
    stack(Space::S)
        .items_start()
        .w_full()
        .child(
            Field::new("datepicker-example/off-field", "Return date")
                .disabled(true)
                .control(
                    DatePicker::new("datepicker-example/off-picker", &off)
                        .disabled(true)
                        .placeholder("Choose a round trip first"),
                )
                .w(FIELD_WIDTH)
                .max_w_full(),
        )
        .child(if value.is_none() {
            field.with_validation(
                FieldValidationState::Error,
                "Select a start date to continue.",
            )
        } else {
            field
        })
}
