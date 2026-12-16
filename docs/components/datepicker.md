# DatePicker

A date picker is a text field that opens a `Calendar` below it. The user
types a date or picks one. Use it for a date in a form. Where the calendar
is the control itself, on a page or in a panel, use a `Calendar`.

![Date pickers in each appearance and size](images/datepicker.png)

## Usage

The value is the application's: the picker shows `value` and reports a
choice through `on_change`, without keeping it. The field's editor, whether
the calendar is open and the last value written into the field are kept in
a `DatePickerState` the view keeps.

```rust
use gpui_fluent_ui::{
    component::{DatePicker, DatePickerState, Date},
    *,
};

struct Task {
    due_field: Entity<DatePickerState>,
    due: Option<Date>,
}

impl Task {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            due_field: cx.new(|cx| DatePickerState::new(window, cx)),
            due: None,
        }
    }
}

impl Render for Task {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        DatePicker::new("due", &self.due_field)
            .accessibility_label("Due date")
            .placeholder("Choose a date")
            .value(self.due)
            .on_change(cx.listener(|this, due: &Option<Date>, _, cx| {
                this.due = *due;
                cx.notify();
            }))
    }
}
```

A date chosen in the calendar is reported at once. A typed date is taken on
Enter, with the calendar open or shut, and when the focus leaves the field;
an emptied field reports `None`. Text that is not a date the picker may
choose is put back to the value's, and `on_error` is told why.

GPUI tells a field its focus has gone after the next frame is drawn, so a
handler that runs between the press that moved the focus and that frame
reads the value from before. A command run from the keyboard while the focus
is still in the field calls `DatePickerState::commit` first, which takes the
text now and reports it through `on_change` or `on_error` as usual.

## Variants

| What | Builder | Values |
| --- | --- | --- |
| Value | `value(Option<Date>)` | |
| Change | `on_change(impl Fn(&Option<Date>, &mut Window, &mut App) + 'static)` | A date chosen, typed and taken, or `None` for a field emptied |
| Error | `on_error(impl Fn(&DatePickerError, &mut Window, &mut App) + 'static)` | Typed text was not taken: `InvalidInput`, not a date, or `OutOfBounds`, a date it may not choose |
| Typing | `on_input(impl Fn(&DatePickerInput, &mut Window, &mut App) + 'static)` | Each change someone makes to the text: `text()`, and `date()`, what it would be taken as (`Ok(None)` for no text, `Ok(Some(date))`, or the error). Nothing is taken by it. Not called for text the picker writes |
| Size | `small()`, `medium()`, `large()` (`Sizable`) | The field's, as an `Input`'s |
| Appearance | `with_appearance(DatePickerAppearance)` | `Outline` (default): a stroke on all four sides. `Underline`: the bottom stroke only. `Borderless`: no stroke but where Fluent draws one for invalid, disabled and high contrast; the fill stays |
| Typing allowed | `allow_text_input(bool)` | On by default. Off, the field only opens the calendar, and the calendar takes the keyboard |
| Placeholder | `placeholder(impl Into<SharedString>)` | Overrides the application translation of "Select a date..." in the empty field |
| Name | `accessibility_label(impl Into<SharedString>)` | For a field without a visible label beside it |
| Invalid | `invalid(bool)` | The field's strokes show the value failing validation; the message belongs to the surrounding `Field` |
| Disabled | `disabled(bool)` | Shows the picker without letting a date be typed or chosen |
| Format | `format_date(impl Fn(Date) -> SharedString + 'static)`, `parse_date(impl Fn(&str, Date) -> Option<Date> + 'static)` | How a date is written into the field and how typed text is read, given today for what it leaves out. By default "21 May 2025", read back with the other ways a date is typed: "21 may", "May 21, 2025", "21/5/2025", "2025-05-21". The defaults use English. [Application translations](../localization.md) can set the displayed date and placeholder. Supply a matching parser for editable dates |
| Today | `today(Date)` | The day the calendar marks and opens on without a value. Unset, the date in the system's time zone |
| Bounds | `min_date(Option<Date>)`, `max_date(Option<Date>)`, `restricted_dates(impl IntoIterator<Item = Date>)` | Dates that may not be chosen in the calendar or typed |

The calendar takes the `Calendar`'s builders of the same names:
`first_day_of_week` (Sunday by default), `first_week_of_year`,
`show_week_numbers`, `month_picker` (on by default),
`month_picker_overlay`, `show_close_button`, `show_go_to_today` (on by
default), `highlight_current_month` and `highlight_selected_month`. The
default format and parse are `default_format_date` and
`default_parse_date`, exported from `gpui_fluent_ui::component` with the
picker's other names.

The readers `appearance()`, `is_disabled()` and `is_invalid()` give back
what the builders set, and `DatePicker` is `Styled`.
`DatePickerState::new(window, cx)` makes the state. It has `is_open()` and
`set_open(bool, cx)`, which opens the calendar with the keyboard left in
the field; `input()`, the field's editor; and `commit`. It is `Focusable`.

## Keyboard and accessibility

The field is the library's `Input`, a `Role::TextInput` named by
`accessibility_label` and with the placeholder; the calendar is the
`Calendar`, named by the same label. Nothing says the calendar is open.

While text is marked for composition, Alt+Down and Enter leave the
calendar closed without validating the text. Tab and Shift+Tab stay in
the field. Escape unmarks the text first.

| Key | Does |
| --- | --- |
| Alt+Down | Opens the calendar, which takes the keyboard |
| Escape | Closes the calendar and gives the keyboard back to the field |
| Enter | In the field, takes the typed date and closes an open calendar. In the calendar, chooses the day and gives the keyboard back to the field |

In a composite list row or a navigable grid cell, Shift+Tab from the
calendar's first stop returns to the field and keeps the calendar open.
Tab from its last stop continues to the next control after the field.

In the open calendar the keys are the `Calendar`'s. A primary click on the
field or the calendar glyph opens the calendar and the glyph closes it again
(including when `allow_text_input(false)` is set), while text editing and caret
movement stay inside the field; any other button on the field closes the
calendar and passes through without being consumed. Moving focus out of the
picker (such as with Tab) closes the calendar. A primary or middle press
outside closes the calendar and is consumed along with its paired release so
nothing underneath receives the click, pressed state, release action or focus
change, unless it lands inside another open menu or picker surface or, for a
primary press, on window chrome such as a `TitleBar` drag region, caption
controls or window resize edges (running ahead of application and control
capture handlers requires Fluent's window root). Ordinary controls placed
inside a title bar stay consumed. A right-click (on macOS a Control+click
arrives as a right-click) or another button such as Back or Forward closes it
and passes through so a context menu or navigation can act in the same press.
Deactivating the window closes it without consuming input in another window,
and opening a modal dialog above its layer dismisses it. Typing closes an open
calendar.

Under `LayoutDirection::Rtl`, the calendar glyph and trailing inset move to
the left edge of the field, the popup calendar aligns to the trigger's right
edge and mirrors its grid and Left/Right navigation as [Calendar](calendar.md)
describes. Typed dates align to the right by default and keep their digit
order left to right. Set the [text alignment](input.md#keyboard-and-accessibility)
on the picker to override the default.

## Differences from Fluent UI React

Fluent's `onSelectDate` is `on_change`, and `value` takes an
`Option<Date>`. `formatDate` and `parseDateFromString` are `format_date`
and `parse_date`, and `allowTextInput` is `allow_text_input`. A typed date
that is not taken is reported through `on_error`, and the message to show
is the surrounding `Field`'s.
