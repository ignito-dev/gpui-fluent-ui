# TimePicker

Use a time picker for a local time of day. Pair it with a [DatePicker](datepicker.md)
when the day matters. The picker stores neither a date nor a time zone.

![A 12-hour time, a 24-hour time and empty, invalid and disabled pickers](images/timepicker.png)

## Usage

```rust
use gpui_fluent_ui::{App, Window};
use gpui_fluent_ui::component::{Field, HourCycle, Time, TimePicker, TimePickerState};

fn reminder(window: &mut Window, cx: &mut App) -> Field {
    let time = window.use_keyed_state("reminder-state", cx, |window, cx| {
        TimePickerState::new(window, cx)
            .minute_increment(15)
            .with_value(Time::constant(14, 30, 0, 0))
    });
    Field::new("reminder-field", "Remind me at")
        .control(TimePicker::new("reminder", &time).hour_cycle(HourCycle::H12))
}
```

Keep one state per picker. The default is empty and uses a 24-hour clock
(`HourCycle::H23`). Changing the clock only changes the presentation.
`state.read(cx).value()` returns an `Option<Time>` with midnight distinct from
`None`. Call `set_value` on the state to replace or clear the time silently.
`on_change` receives the new value by reference after each user edit that
changes it, including clearing.

## Variants

The minute increment accepts 1 through 59 and otherwise defaults to 1. Each
hour starts at minute zero. Typing or assigning a time drops seconds and
rounds minutes down to the nearest available step.

## Keyboard and accessibility

- Click a segment or move between segments with Left, Right, Tab or Shift+Tab.
  Tab leaves the last segment and Shift+Tab leaves the first.
- Type digits to replace a segment. A completed pair moves to the next
  segment. The first edit of an empty picker starts from midnight.
- Up and Down step the focused segment. Minutes wrap within the hour.
  Crossing 12 changes the half-day. A and P select AM and PM.
- Delete or Backspace clears the whole time.

Each segment is a spin button with its own name, range and step. A
[Field](field.md) supplies its label, validation and hint, and clicking the
label focuses the hour. Give a standalone picker an `accessibility_label`.
Disabled segments are skipped during keyboard navigation.

Use `TextOverrides` to translate the segment names, AM and PM labels and
the spoken empty value. Numeric entry uses the digits 0 through 9.
