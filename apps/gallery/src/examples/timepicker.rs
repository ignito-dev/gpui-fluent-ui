//! Live TimePicker examples.
use gpui_fluent_ui::component::{
    Field, FieldValidationState, HourCycle, Time, TimePicker, TimePickerState,
};
use gpui_fluent_ui::{App, IntoElement, Styled as _, Window};

use crate::layout::FIELD_WIDTH;

pub const SOURCE: &str = include_str!("timepicker.rs");

/// Choose a reminder time in quarter-hour steps.
pub fn lead(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let time = window.use_keyed_state("reminder-time", cx, |window, cx| {
        TimePickerState::new(window, cx)
            .minute_increment(15)
            .with_value(Time::constant(14, 30, 0, 0))
    });
    Field::new("reminder-field", "Remind me at")
        .control(TimePicker::new("reminder", &time).hour_cycle(HourCycle::H12))
        .hint("Use ↑ and ↓ to step by 15 minutes. Press A or P for AM or PM.")
        .w(FIELD_WIDTH)
        .max_w_full()
}

/// Keep an empty time distinct from midnight.
pub fn required(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let time = window.use_keyed_state("departure-time", cx, TimePickerState::new);
    let field = Field::new("departure-field", "Departure")
        .required(true)
        .control(TimePicker::new("departure", &time))
        .w(FIELD_WIDTH)
        .max_w_full();
    if time.read(cx).value().is_none() {
        field.with_validation(FieldValidationState::Error, "Enter a departure time")
    } else {
        field.hint("Press Delete to clear the time")
    }
}
