# Calendar

A calendar is a month of days to choose a date from, a picker of months and
years, or both side by side. Use it where the calendar itself is the
control, on a page or in a panel. For a date in a form, where the calendar
opens from a field the user can also type in, use a `DatePicker`.

![A calendar with the day and month pickers side by side, and the days alone](images/calendar.png)

## Usage

The chosen date is the application's: the calendar shows `value` and calls
`on_select` with what the user chose, without applying it. The month shown
and which picker is open are kept by the calendar itself, under its id, and
follow the value when the application changes it. Dates are `jiff`'s civil
`Date`, re-exported as `Date` with `date(year, month, day)`.

```rust
use gpui_fluent_ui::{
    component::{Calendar, CalendarSelection, Date, Weekday},
    *,
};

struct Planner {
    due: Option<Date>,
}

impl Render for Planner {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Calendar::new("due")
            .accessibility_label("Due date")
            .value(self.due)
            .first_day_of_week(Weekday::Monday)
            .on_select(cx.listener(|this, chosen: &CalendarSelection, _, cx| {
                this.due = Some(chosen.date());
                cx.notify();
            }))
    }
}
```

`CalendarSelection` has `date()`, the day chosen, and `range()`, the dates
around it that the calendar's `DateRangeType` takes in and that can be
chosen: the day alone, or its week, work week or month. The calendar works
the range out from its first day of the week, its work week and the dates
it cannot choose, so the application does not repeat any of that.

## Variants

| What | Builder | Values |
| --- | --- | --- |
| Language | `text_overrides(TextOverrides)` | Replace the [application translations](../localization.md) for this calendar |
| Chosen date | `value(Option<Date>)` | |
| Select | `on_select(impl Fn(&CalendarSelection, &mut Window, &mut App) + 'static)` | The day the user chose, by a click, Enter or Space, and the range around it |
| Today | `today(Date)` | The day marked as today, which "Go to today" goes to. Unset, it is the date now in the system's time zone, read each frame; an application that must be reproducible sets it |
| Week start | `first_day_of_week(Weekday)` | Sunday unless set, as Fluent's is |
| Range | `date_range_type(DateRangeType)` | What a click chooses: `Day` (default), `Week`, `WorkWeek` or `Month` around the day |
| Work week | `work_week_days(impl IntoIterator<Item = Weekday>)` | Monday to Friday unless set |
| Bounds | `min_date(Option<Date>)`, `max_date(Option<Date>)`, `restricted_dates(impl IntoIterator<Item = Date>)` | Dates outside the bounds, and the restricted ones inside them, cannot be chosen; the keyboard steps over them |
| Week numbers | `show_week_numbers(bool)`, `first_week_of_year(FirstWeekOfYear)` | The number of each week before it. The first week is `FirstDay` (default), the week 1 January is in; `FirstFullWeek`; or `FirstFourDayWeek`, ISO 8601's with weeks starting on Monday |
| Six weeks | `show_six_weeks(bool)` | Always six rows, so the calendar is the same height every month |
| Pickers | `day_picker(bool)`, `month_picker(bool)` | Both shown by default. Without the days, the calendar picks a month |
| Overlay picker | `month_picker_overlay(bool)` | Opens the month picker over the days, from the month and year in their header, in place of beside them |
| Go to today | `show_go_to_today(bool)` | Shown by default |
| Close button | `show_close_button(bool)`, `on_dismiss(impl Fn(&(), &mut Window, &mut App) + 'static)` | A close button in the header. It and Escape call `on_dismiss` |
| Month highlights | `highlight_current_month(bool)`, `highlight_selected_month(bool)` | Mark today's month, or the shown month, in the month picker |
| Focus on open | `autofocus(bool)` | Puts focus on the chosen day, or today, the first time the calendar is drawn: for a calendar that opens in a popup |
| Name | `accessibility_label(impl Into<SharedString>)` | Read before the month shown, as the grid's name |

The month picker's header goes to a year view, which pages by twelve years.
`Calendar` is `Styled`. The `part` module names the parts' element ids,
`part::day_cell(date)` among them.

## Keyboard and accessibility

The days are a `Role::Grid` named by the `accessibility_label`, the month,
the chosen date and today's ("Due date, May 2025, Selected date 21 May
2025, Today's date 14 May 2025"). Its rows are `Role::Row`, the weekday
names `Role::ColumnHeader`s and the week numbers `Role::RowHeader`s ("Week
number 21"). A day is a `Role::GridCell` named by its date ("21, May,
2025"), saying whether it is chosen and, out of bounds, that it is
disabled. The month and year pickers are grids named "Months" and "Years".
The header's buttons are named for what they do, "Go to next month June"
and "Close" among them, and "Go to today" is named. A button the bounds
disable is not a tab stop.

| Key | Does |
| --- | --- |
| Left, Right | The day before or after; in a picker, the item before or after (follows visual direction under RTL: Left moves forward, Right moves back) |
| Up, Down | The week before or after; in a picker, the row above or below |
| Home, End | The first or last day of the week, or a picker's first or last item |
| Page Up, Page Down | The month before or after; in a picker, the year or years |
| Shift+Page Up, Shift+Page Down | The year before or after |
| Enter, Space | Choose the day or item the keyboard is on |
| Escape | Calls `on_dismiss` |

Under a right-to-left layout direction, the day and month pickers swap sides,
headers and navigation buttons mirror (keeping vertical up/down arrows),
week numbers move to the right edge with their border on the left, day and
month/year grid rows flow right-to-left without changing `first_day_of_week`,
range corner rounding and the keyboard focus outline mirror, "Go to today"
aligns to the left edge, and Left/Right keys follow the visual direction.

## Differences from Fluent UI React

Fluent's `selectedDate` and `onSelectDate` are `value` and `on_select`,
whose `CalendarSelection` carries the range Fluent passes as a second
argument. `isMonthPickerVisible` and `isDayPickerVisible` are
`month_picker` and `day_picker`, and `showMonthPickerAsOverlay` is
`month_picker_overlay`. Use [`TextOverrides`](../localization.md) for Fluent’s
`strings`. The chosen day's corners are drawn with a 3px radius
where the browser's is 4px, in the dark theme.
