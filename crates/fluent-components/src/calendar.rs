//! Calendar: a month of days to pick a date, a week or a month from, with a
//! picker of months and years beside it or in its place.
//!
//! Base's [`Calendar`](gpui_kit::base::Calendar) cannot be dressed as
//! Fluent's: its header is fixed (previous, month, year, next), its grid
//! starts weeks on Sunday, it has no week numbers, no six-week grid, no
//! range of a week or a month, no "Go to today", and its keyboard and its
//! "today" (the system clock) are private. So the layout, the navigation and
//! the keyboard are written here, after Fluent UI React's
//! `react-calendar-compat`: the WAI-ARIA date grid (arrows by day and week,
//! Home and End to the week's ends, Page Up and Page Down by month, with
//! Shift by year, Enter or Space to choose, Escape to dismiss), restricted
//! days skipped as the keyboard moves, and a range of the chosen kind
//! reported with the day.
//!
//! What stays Base's is what Base has for it: [`Button`]
//! for every button in the header and the pickers (its role, focus, keyboard
//! activation and disabled semantics), and the disabled accessibility flag.
//!
//! Dates are [`jiff`]'s civil dates, re-exported here as [`Date`]: a day
//! with no time and no time zone. Nothing here reads the machine's locale or
//! time zone except the default of [`Calendar::today`], which an application
//! that needs to be reproducible sets. The names of months and days are
//! English unless replaced through [`TextOverrides`].
//!
//! # Layout
//!
//! Fluent's day grid is a table: 196px or 226px wide, seven columns or a
//! 28px column of week numbers and seven, so a day is 28 and two sevenths of
//! a pixel wide. GPUI lays every edge out on a whole pixel, so a day here is
//! 28 or 29 pixels wide where a browser's is fractional; the grid is the same
//! width, and every cell is within half a pixel of where Fluent puts it.

use std::rc::Rc;

use fluent_theme::{ActiveFluentTheme as _, FluentTheme};
use gpui_kit::HoverListenerMode;
use gpui_kit::base::{
    A11yDisabledExt as _, Button, LayoutDirection, LogicalStyledExt as _, StyledExt as _,
    TestSupportExt as _,
};
use gpui_kit::{
    AnyElement, App, ClickEvent, Context, ElementId, Entity, FocusHandle, Hsla,
    InteractiveElement as _, IntoElement, KeyBinding, MouseButton, ParentElement as _, Pixels,
    RenderOnce, Role, SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled,
    Window, actions, canvas, div, prelude::FluentBuilder as _, px,
};
use jiff::Span;
pub use jiff::civil::{Date, Weekday, date};

use crate::focus::{focus_outline, is_focus_visible};
use crate::pointer::{Hover, HoverStyle as _, PressStyle as _};
use crate::raster::{ColorKey, RasterKey, f32_bits, paint_svg_keyed, svg_fill};
use crate::{BuiltinText as Msg, TextOverrides};

/// The element ids of a calendar's parts. The names are the reference's
/// (`reference/cases/calendar.md`) where it has one.
///
/// A day's cell and its button are observed under ids made from the date:
/// see [`day_cell`] and [`day_button`].
pub mod part {
    use gpui_kit::SharedString;

    use super::Date;

    /// The id of the weekday name in column `index`, from 0.
    pub fn weekday_label(index: usize) -> SharedString {
        format!("weekday-{index}").into()
    }

    /// The id of the week number of row `index`, from 0.
    pub fn week_number(index: usize) -> SharedString {
        format!("weekNumber-{index}").into()
    }

    /// The id of a day's cell: `day-2025-05-21`.
    pub fn day_cell(day: Date) -> SharedString {
        format!("day-{day}").into()
    }

    /// The id of a day's button, inside its cell: `day-2025-05-21-button`.
    pub fn day_button(day: Date) -> SharedString {
        format!("day-{day}-button").into()
    }

    /// The id of the month or year picker's item `index`, from 0.
    pub fn picker_item(index: usize) -> SharedString {
        format!("pickerItem-{index}").into()
    }

    /// The day picker: its header and its grid, inside 12px of padding.
    pub const DAY_PICKER: &str = "dayPicker";
    /// The day picker's header: the month and year, and its buttons.
    pub const DAY_HEADER: &str = "dayHeader";
    /// The month and year in the day picker's header, a button where the
    /// month picker opens over the days.
    pub const MONTH_AND_YEAR: &str = "monthAndYear";
    /// The header's button to the previous month.
    pub const PREVIOUS_MONTH: &str = "previousMonth";
    /// The header's button to the next month.
    pub const NEXT_MONTH: &str = "nextMonth";
    /// The header's close button.
    pub const CLOSE: &str = "close";
    /// The grid of days, with its row of weekday names.
    pub const TABLE: &str = "table";
    /// The divider between the day picker and the month picker.
    pub const DIVIDER: &str = "divider";
    /// The month picker, with the "Go to today" button below it.
    pub const MONTH_PICKER: &str = "monthPicker";
    /// The "Go to today" button.
    pub const TODAY_LINK: &str = "todayLink";
    /// The month or year range at the head of the month or year picker.
    pub const CURRENT_PICKER_BUTTON: &str = "currentPickerButton";
    /// The picker's button to the previous year or range of years.
    pub const PICKER_PREVIOUS: &str = "pickerPrevious";
    /// The picker's button to the next year or range of years.
    pub const PICKER_NEXT: &str = "pickerNext";
    /// The circle behind today's number.
    pub const TODAY_MARKER: &str = "todayMarker";
    /// The focus ring of the day the keyboard is on.
    pub const DAY_FOCUS: &str = "dayFocus";
}

use part::{day_button, day_cell, picker_item, week_number, weekday_label};

actions!(
    fluent_calendar,
    [
        /// The day before, or the item before in a picker.
        PreviousDay,
        /// The day after, or the item after in a picker.
        NextDay,
        /// The week before, or the row above in a picker.
        PreviousWeek,
        /// The week after, or the row below in a picker.
        NextWeek,
        /// The first day of the week, or a picker's first item.
        WeekStart,
        /// The last day of the week, or a picker's last item.
        WeekEnd,
        /// The month before, or the year or years before in a picker.
        PreviousMonth,
        /// The month after, or the year or years after in a picker.
        NextMonth,
        /// The year before.
        PreviousYear,
        /// The year after.
        NextYear,
        /// Chooses the day or item the keyboard is on.
        Choose,
        /// Closes whatever the calendar is in.
        Dismiss,
    ]
);

const ROOT_CONTEXT: &str = "FluentCalendar";
const GRID_CONTEXT: &str = "FluentCalendarGrid";
const PICKER_CONTEXT: &str = "FluentCalendarPicker";

/// Binds the keys of the day grid and the pickers.
pub(crate) fn init(cx: &mut App) {
    let mut bindings = Vec::new();
    for context in [GRID_CONTEXT, PICKER_CONTEXT] {
        let context = Some(context);
        bindings.extend([
            KeyBinding::new("left", PreviousDay, context),
            KeyBinding::new("right", NextDay, context),
            KeyBinding::new("up", PreviousWeek, context),
            KeyBinding::new("down", NextWeek, context),
            KeyBinding::new("home", WeekStart, context),
            KeyBinding::new("end", WeekEnd, context),
            KeyBinding::new("pageup", PreviousMonth, context),
            KeyBinding::new("pagedown", NextMonth, context),
            KeyBinding::new("shift-pageup", PreviousYear, context),
            KeyBinding::new("shift-pagedown", NextYear, context),
            KeyBinding::new("enter", Choose, context),
            KeyBinding::new("space", Choose, context),
        ]);
    }
    bindings.push(KeyBinding::new("escape", Dismiss, Some(ROOT_CONTEXT)));
    cx.bind_keys(bindings);
}

/// What a click on a day chooses: the day alone, or the week, work week or
/// month around it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum DateRangeType {
    /// The day alone.
    #[default]
    Day,
    /// The week the day is in, from the calendar's first day of the week.
    Week,
    /// The days of the week that are work days: Monday to Friday unless
    /// [`Calendar::work_week_days`] says otherwise.
    WorkWeek,
    /// The month the day is in.
    Month,
}

/// Which week of a year is its first, for the week numbers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FirstWeekOfYear {
    /// The week 1 January is in.
    #[default]
    FirstDay,
    /// The first week whose every day is in the new year.
    FirstFullWeek,
    /// The first week with four or more days in the new year: with weeks
    /// starting on Monday, ISO 8601's week numbers.
    FirstFourDayWeek,
}

impl FirstWeekOfYear {
    fn days_needed(self) -> i64 {
        match self {
            Self::FirstDay => 1,
            Self::FirstFullWeek => 7,
            Self::FirstFourDayWeek => 4,
        }
    }
}

/// Fluent's English names, which the calendar shows and reads out.
const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
const SHORT_MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];
const DAYS: [&str; 7] = [
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
];
const SHORT_DAYS: [&str; 7] = ["S", "M", "T", "W", "T", "F", "S"];
const GO_TO_TODAY: &str = "Go to today";

/// How many years the year picker shows at once.
const YEARS_PER_PAGE: i16 = 12;
/// Items in a row of the month or year picker.
const ITEMS_PER_ROW: usize = 4;

/// The English name of a date's month: "May".
pub(crate) fn month_name(day: Date) -> &'static str {
    MONTHS[month_index(day)]
}

fn month_index(day: Date) -> usize {
    (day.month() - 1) as usize
}

// -- Date arithmetic ---------------------------------------------------------

fn add_days(day: Date, days: i64) -> Date {
    day.saturating_add(Span::new().days(days))
}

/// The date `months` months on, on the same day of the month or on the last
/// day of a shorter month.
fn add_months(day: Date, months: i64) -> Date {
    day.saturating_add(Span::new().months(months))
}

fn add_years(day: Date, years: i64) -> Date {
    day.saturating_add(Span::new().years(years))
}

/// Days from `from` to `to`.
fn days_between(from: Date, to: Date) -> i64 {
    from.until(to)
        .map(|span| span.get_days() as i64)
        .unwrap_or(0)
}

/// The first day of the week `day` is in.
fn week_start(day: Date, first_day_of_week: Weekday) -> Date {
    add_days(day, -(day.weekday().since(first_day_of_week) as i64))
}

/// The number of the week that `day` is the last day of, as Fluent numbers
/// a row: by the row's last day.
fn week_of_year(day: Date, first_day_of_week: Weekday, rule: FirstWeekOfYear) -> i64 {
    let first_week = |year: i16| {
        let new_year = date(year, 1, 1);
        let before = new_year.weekday().since(first_day_of_week) as i64;
        let start = add_days(new_year, -before);
        if 7 - before >= rule.days_needed() {
            start
        } else {
            add_days(start, 7)
        }
    };
    let year = day.year();
    let next = first_week(year.saturating_add(1));
    if day >= next {
        return 1;
    }
    let mut start = first_week(year);
    if day < start {
        start = first_week(year - 1);
    }
    days_between(start, day) / 7 + 1
}

/// The dates the range of kind `kind` around `day` covers.
fn range_around(day: Date, kind: DateRangeType, first: Weekday, work: &[Weekday]) -> Vec<Date> {
    match kind {
        DateRangeType::Day => vec![day],
        DateRangeType::Week => {
            let start = week_start(day, first);
            (0..7).map(|offset| add_days(start, offset)).collect()
        }
        DateRangeType::WorkWeek => {
            let start = week_start(day, first);
            (0..7)
                .map(|offset| add_days(start, offset))
                .filter(|day| work.contains(&day.weekday()))
                .collect()
        }
        DateRangeType::Month => {
            let start = day.first_of_month();
            (0..day.days_in_month() as i64)
                .map(|offset| add_days(start, offset))
                .collect()
        }
    }
}

/// Whether the work days are one run of days within a week that starts on
/// `first`: Fluent shows a work week that is not as a whole week.
fn is_contiguous(work: &[Weekday], first: Weekday) -> bool {
    if work.is_empty() {
        return false;
    }
    let mut offsets: Vec<i8> = work.iter().map(|day| day.since(first)).collect();
    offsets.sort_unstable();
    offsets.dedup();
    offsets.windows(2).all(|pair| pair[1] == pair[0] + 1)
}

// -- The calendar's state ----------------------------------------------------

/// What a calendar keeps between frames: the month it shows, which picker
/// is showing, the day under the pointer, and its focus handles. The chosen
/// date is not here: it is the caller's, given to [`Calendar`] each frame.
pub(crate) struct CalendarState {
    /// The day the day picker is on: its month is the month shown, and it is
    /// the day the keyboard is on.
    navigated_day: Date,
    /// The month picker's date: its year is the year shown.
    navigated_month: Date,
    /// The value of the last frame, to follow when the caller changes it.
    value: Option<Date>,
    /// Whether the month picker is open over the day picker.
    overlay_open: bool,
    /// Whether the month picker shows years.
    year_view: bool,
    /// The first year the year picker shows.
    first_year: i16,
    /// The item of the month or year picker the keyboard is on.
    picker_index: usize,
    hovered: Option<Date>,
    pressed: Option<Date>,
    grid_focus: FocusHandle,
    picker_focus: FocusHandle,
    buttons: [FocusHandle; 7],
    /// Whether focus has been put in the grid for [`Calendar::autofocus`].
    focused_once: bool,
}

/// The buttons whose focus the state keeps, by index into `buttons`.
#[derive(Clone, Copy)]
enum ButtonSlot {
    MonthAndYear,
    PreviousMonth,
    NextMonth,
    Close,
    PickerHeader,
    PickerPrevious,
    PickerNext,
}

impl CalendarState {
    fn new(start: Date, cx: &mut Context<Self>) -> Self {
        Self {
            navigated_day: start,
            navigated_month: start,
            value: None,
            overlay_open: false,
            year_view: false,
            first_year: start.year(),
            picker_index: month_index(start),
            hovered: None,
            pressed: None,
            grid_focus: cx.focus_handle(),
            picker_focus: cx.focus_handle(),
            buttons: std::array::from_fn(|_| cx.focus_handle()),
            focused_once: false,
        }
    }

    fn button(&self, slot: ButtonSlot) -> &FocusHandle {
        &self.buttons[slot as usize]
    }

    fn navigate_day(&mut self, day: Date) {
        self.navigated_day = day;
        self.navigated_month = day;
    }
}

type SelectHandler = Rc<dyn Fn(&CalendarSelection, &mut Window, &mut App)>;
type DismissHandler = Rc<dyn Fn(&(), &mut Window, &mut App)>;

/// What the user chose in a [`Calendar`]: the day, and the range around it.
///
/// [`Calendar::on_select`] reports one. The range is the calendar's to work
/// out, from its [`DateRangeType`], its first day of the week, its work week
/// and the dates that cannot be chosen, so a caller does not repeat any of
/// that.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct CalendarSelection {
    date: Date,
    range: Vec<Date>,
}

impl CalendarSelection {
    /// The day that was chosen.
    pub fn date(&self) -> Date {
        self.date
    }

    /// The dates of the range around the day that can be chosen, in order:
    /// the day alone for [`DateRangeType::Day`], its week, work week or
    /// month for the others.
    pub fn range(&self) -> &[Date] {
        &self.range
    }
}

/// The day kinds that decide how a day is drawn and whether it can be
/// chosen.
#[derive(Clone)]
struct Bounds {
    min: Option<Date>,
    max: Option<Date>,
    restricted: Rc<Vec<Date>>,
}

impl Bounds {
    /// Whether a day can be chosen: within the bounds and not restricted.
    fn allows(&self, day: Date) -> bool {
        self.within(day) && !self.restricted.contains(&day)
    }

    fn within(&self, day: Date) -> bool {
        self.min.is_none_or(|min| day >= min) && self.max.is_none_or(|max| day <= max)
    }

    /// The next day that can be chosen from `day`, stepping by `step`
    /// within the bounds.
    fn next_allowed(&self, day: Date, step: i64) -> Option<Date> {
        let mut next = add_days(day, step);
        for _ in 0..400 {
            if !self.within(next) {
                return None;
            }
            if self.allows(next) {
                return Some(next);
            }
            next = add_days(next, step);
        }
        None
    }
}

/// A Fluent 2 calendar: a month of days, a picker of months and years, or
/// both side by side.
///
/// The chosen date is controlled: give it with [`value`](Self::value) and
/// take the date the user chooses from [`on_select`](Self::on_select). The
/// month shown and which picker is open are kept by the calendar itself,
/// under its id, and follow the value when the caller changes it.
///
/// ```ignore
/// Calendar::new("due")
///     .value(self.due)
///     .today(self.today)
///     .first_day_of_week(Weekday::Monday)
///     .on_select(cx.listener(|this, chosen: &CalendarSelection, _, cx| {
///         this.due = Some(chosen.date());
///         cx.notify();
///     }))
/// ```
#[derive(IntoElement)]
#[must_use]
pub struct Calendar {
    text: Option<TextOverrides>,
    id: ElementId,
    value: Option<Date>,
    today: Option<Date>,
    first_day_of_week: Weekday,
    first_week_of_year: FirstWeekOfYear,
    range: DateRangeType,
    work_week_days: Vec<Weekday>,
    min: Option<Date>,
    max: Option<Date>,
    restricted: Vec<Date>,
    week_numbers: bool,
    six_weeks: bool,
    day_picker: bool,
    month_picker: bool,
    month_picker_overlay: bool,
    go_to_today: bool,
    close_button: bool,
    highlight_current_month: bool,
    highlight_selected_month: bool,
    autofocus: bool,
    accessibility_label: Option<SharedString>,
    on_select: Option<SelectHandler>,
    on_dismiss: Option<DismissHandler>,
    style: StyleRefinement,
}

impl Calendar {
    /// A calendar with no date chosen, showing this month.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            text: None,
            value: None,
            today: None,
            first_day_of_week: Weekday::Sunday,
            first_week_of_year: FirstWeekOfYear::default(),
            range: DateRangeType::default(),
            work_week_days: vec![
                Weekday::Monday,
                Weekday::Tuesday,
                Weekday::Wednesday,
                Weekday::Thursday,
                Weekday::Friday,
            ],
            min: None,
            max: None,
            restricted: Vec::new(),
            week_numbers: false,
            six_weeks: false,
            day_picker: true,
            month_picker: true,
            month_picker_overlay: false,
            go_to_today: true,
            close_button: false,
            highlight_current_month: false,
            highlight_selected_month: false,
            autofocus: false,
            accessibility_label: None,
            on_select: None,
            on_dismiss: None,
            style: StyleRefinement::default(),
        }
    }

    /// The chosen date, or none.
    pub fn value(mut self, value: Option<Date>) -> Self {
        self.value = value;
        self
    }

    /// Use this catalogue for this calendar in place of the application catalogue.
    pub fn text_overrides(mut self, text: TextOverrides) -> Self {
        self.text = Some(text);
        self
    }

    /// The date that is today, which is marked and which "Go to today" goes
    /// to. Left unset it is the date now in the system's time zone, read each
    /// frame; an application that has to be reproducible sets it.
    pub fn today(mut self, today: Date) -> Self {
        self.today = Some(today);
        self
    }

    /// The day weeks start on. Fluent's default is Sunday.
    pub fn first_day_of_week(mut self, day: Weekday) -> Self {
        self.first_day_of_week = day;
        self
    }

    /// Which week of a year the week numbers count as its first.
    pub fn first_week_of_year(mut self, rule: FirstWeekOfYear) -> Self {
        self.first_week_of_year = rule;
        self
    }

    /// What a click on a day chooses: see [`DateRangeType`].
    pub fn date_range_type(mut self, range: DateRangeType) -> Self {
        self.range = range;
        self
    }

    /// The days of the week a work week is.
    pub fn work_week_days(mut self, days: impl IntoIterator<Item = Weekday>) -> Self {
        self.work_week_days = days.into_iter().collect();
        self
    }

    /// The earliest date that can be chosen.
    pub fn min_date(mut self, min: Option<Date>) -> Self {
        self.min = min;
        self
    }

    /// The latest date that can be chosen.
    pub fn max_date(mut self, max: Option<Date>) -> Self {
        self.max = max;
        self
    }

    /// Dates within the bounds that cannot be chosen.
    pub fn restricted_dates(mut self, dates: impl IntoIterator<Item = Date>) -> Self {
        self.restricted = dates.into_iter().collect();
        self
    }

    /// Shows the number of each week before it.
    pub fn show_week_numbers(mut self, show: bool) -> Self {
        self.week_numbers = show;
        self
    }

    /// Always shows six weeks, so the calendar is the same height every
    /// month.
    pub fn show_six_weeks(mut self, show: bool) -> Self {
        self.six_weeks = show;
        self
    }

    /// Whether the days are shown. Without them the calendar picks a month.
    pub fn day_picker(mut self, show: bool) -> Self {
        self.day_picker = show;
        self
    }

    /// Whether the month picker is shown beside the days.
    pub fn month_picker(mut self, show: bool) -> Self {
        self.month_picker = show;
        self
    }

    /// Opens the month picker over the days, from the month and year in
    /// their header, instead of showing it beside them.
    pub fn month_picker_overlay(mut self, overlay: bool) -> Self {
        self.month_picker_overlay = overlay;
        self
    }

    /// Whether the "Go to today" button is shown. It is by default.
    pub fn show_go_to_today(mut self, show: bool) -> Self {
        self.go_to_today = show;
        self
    }

    /// Puts a close button in the header, which calls
    /// [`on_dismiss`](Self::on_dismiss).
    pub fn show_close_button(mut self, show: bool) -> Self {
        self.close_button = show;
        self
    }

    /// Highlights today's month in the month picker.
    pub fn highlight_current_month(mut self, highlight: bool) -> Self {
        self.highlight_current_month = highlight;
        self
    }

    /// Highlights the shown month in the month picker.
    pub fn highlight_selected_month(mut self, highlight: bool) -> Self {
        self.highlight_selected_month = highlight;
        self
    }

    /// Puts focus in the grid, on the chosen day or today, the first time
    /// the calendar is drawn: for a calendar that opens in a popup.
    pub fn autofocus(mut self, autofocus: bool) -> Self {
        self.autofocus = autofocus;
        self
    }

    /// The name assistive technology reads for the grid of days, before
    /// the month shown.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// Reports the day the user chooses, and the dates of the range of the
    /// calendar's [`DateRangeType`] around it that can be chosen: see
    /// [`CalendarSelection`]. It does not apply it: give the day back
    /// through [`value`](Self::value).
    pub fn on_select(
        mut self,
        handler: impl Fn(&CalendarSelection, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }

    /// Called by the close button and by Escape. There is nothing to
    /// report, so the handler is given `&()`, which lets `cx.listener` make
    /// one.
    pub fn on_dismiss(mut self, handler: impl Fn(&(), &mut Window, &mut App) + 'static) -> Self {
        self.on_dismiss = Some(Rc::new(handler));
        self
    }
}

impl Styled for Calendar {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// One day of the grid as it is drawn.
struct DayInfo {
    day: Date,
    in_month: bool,
    in_bounds: bool,
    selected: bool,
}

/// What every part of a calendar's render reads.
struct Ctx {
    text: TextOverrides,
    state: Entity<CalendarState>,
    today: Date,
    bounds: Bounds,
    first: Weekday,
    range: DateRangeType,
    work: Rc<Vec<Weekday>>,
    on_select: Option<SelectHandler>,
    on_dismiss: Option<DismissHandler>,
}

impl Ctx {
    fn year(&self, year: i16) -> SharedString {
        self.text.get(Msg::Year(year), || year.to_string().into())
    }

    fn month_year(&self, day: Date) -> SharedString {
        self.text.get(Msg::MonthYear(day), || {
            format!("{} {}", month_name(day), day.year()).into()
        })
    }

    /// The kind of range the pointer highlights and a click chooses: a work
    /// week whose days are not one run is shown as a whole week.
    fn select_type(&self) -> DateRangeType {
        if self.range == DateRangeType::WorkWeek && !is_contiguous(&self.work, self.first) {
            DateRangeType::Week
        } else {
            self.range
        }
    }

    fn range_of(&self, day: Date, kind: DateRangeType) -> Vec<Date> {
        range_around(day, kind, self.first, &self.work)
    }

    /// Whether the pointer is on the calendar's button keyed `part`.
    fn hover_of(&self, part: impl Into<ElementId>, window: &mut Window) -> Hover {
        Hover::of_part(ElementId::View(self.state.entity_id()), part, window)
    }

    /// Chooses `day`: reports it with its range, and moves the grid to it.
    fn choose(&self, day: Date, window: &mut Window, cx: &mut App) {
        if !self.bounds.allows(day) {
            return;
        }
        let range: Vec<Date> = self
            .range_of(day, self.select_type())
            .into_iter()
            .filter(|day| self.bounds.allows(*day))
            .collect();
        self.state.update(cx, |state, cx| {
            state.navigate_day(day);
            cx.notify();
        });
        if let Some(on_select) = self.on_select.as_ref() {
            on_select(&CalendarSelection { date: day, range }, window, cx);
        }
    }
}

impl RenderOnce for Calendar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let today = self
            .today
            .unwrap_or_else(|| jiff::ZonedDateTime::now().date());
        let start = self.value.unwrap_or(today);
        let state =
            window.use_keyed_state(self.id.clone(), cx, |_, cx| CalendarState::new(start, cx));
        // Follow the value when the caller changes it, as Fluent does.
        let value = self.value;
        state.update(cx, |state, _| {
            if state.value != value {
                state.value = value;
                if let Some(value) = value {
                    state.navigate_day(value);
                }
            }
        });
        if self.autofocus && !state.read(cx).focused_once {
            let (grid, picker) = {
                let state = state.read(cx);
                (state.grid_focus.clone(), state.picker_focus.clone())
            };
            let handle = if self.day_picker { grid } else { picker };
            state.update(cx, |state, _| state.focused_once = true);
            window.defer(cx, move |window, cx| handle.focus(window, cx));
        }

        let ctx = Rc::new(Ctx {
            text: self
                .text
                .clone()
                .unwrap_or_else(|| TextOverrides::current(cx)),
            state: state.clone(),
            today,
            bounds: Bounds {
                min: self.min,
                max: self.max,
                restricted: Rc::new(self.restricted.clone()),
            },
            first: self.first_day_of_week,
            range: self.range,
            work: Rc::new(self.work_week_days.clone()),
            on_select: self.on_select.clone(),
            on_dismiss: self.on_dismiss.clone(),
        });

        // Which pickers show: Fluent's `useVisibilityState`.
        let overlay = self.month_picker_overlay && self.day_picker;
        let overlay_open = overlay && state.read(cx).overlay_open;
        let day_visible = self.day_picker && !overlay_open;
        let month_visible = if overlay {
            overlay_open
        } else {
            self.month_picker
        };
        // The overlay picker and the days take each other's place. When the
        // one that is leaving holds the focus (its button was activated from
        // the keyboard), the focus goes to the grid of the one that takes
        // its place, or it is left on a control that is no longer drawn and
        // Tab has nowhere to go from.
        if overlay {
            let state = state.read(cx);
            let days = [
                state.button(ButtonSlot::MonthAndYear),
                state.button(ButtonSlot::PreviousMonth),
                state.button(ButtonSlot::NextMonth),
                &state.grid_focus,
            ];
            let picker = [
                state.button(ButtonSlot::PickerHeader),
                state.button(ButtonSlot::PickerPrevious),
                state.button(ButtonSlot::PickerNext),
                &state.picker_focus,
            ];
            let (leaving, arriving) = if overlay_open {
                (days, state.picker_focus.clone())
            } else {
                (picker, state.grid_focus.clone())
            };
            if leaving.iter().any(|handle| handle.is_focused(window)) {
                arriving.focus(window, cx);
            }
        }
        let width = match (day_visible, month_visible, self.week_numbers) {
            (true, true, false) => px(440.),
            (true, false, true) => px(250.),
            (true, true, true) => px(470.),
            _ => px(220.),
        };

        let (navigated_day, navigated_month) = {
            let state = state.read(cx);
            (state.navigated_day, state.navigated_month)
        };
        let go_today_enabled = navigated_day.year() != today.year()
            || navigated_day.month() != today.month()
            || navigated_month.year() != today.year()
            || navigated_month.month() != today.month();
        let go_today = self
            .go_to_today
            .then(|| go_to_today(&ctx, go_today_enabled, overlay, window, cx));

        let day_picker = day_visible.then(|| {
            DayPicker {
                value: self.value,
                week_numbers: self.week_numbers,
                first_week_of_year: self.first_week_of_year,
                six_weeks: self.six_weeks,
                header_clickable: overlay,
                close_button: self.close_button,
                label: self.accessibility_label.clone(),
            }
            .render(&ctx, window, cx)
        });
        let month_picker = month_visible.then(|| {
            MonthPicker {
                header_toggles_days: overlay,
                month_only: !self.day_picker,
                highlight_current: self.highlight_current_month,
                highlight_selected: self.highlight_selected_month,
            }
            .render(&ctx, window, cx)
        });

        let rtl = LayoutDirection::global(cx).is_rtl();
        let theme = cx.fluent();
        let on_dismiss = self.on_dismiss.clone();
        let root = div()
            .id(self.id)
            .key_context(ROOT_CONTEXT)
            .flex()
            .when(month_visible, |root| root.flex_row_dir(cx))
            .when(!month_visible, |root| root.flex_col())
            .w(width)
            .font_family(theme.font_family.clone())
            .font_features(theme.font_features.clone())
            .text_size(theme.font_size.base_300)
            .line_height(theme.line_height.base_300)
            .text_color(theme.colors.neutral_foreground_1)
            .on_action(move |_: &Dismiss, window, cx| {
                if let Some(on_dismiss) = on_dismiss.as_ref() {
                    on_dismiss(&(), window, cx);
                }
            });
        let root = match (day_picker, month_picker) {
            (Some(days), Some(months)) => root
                .child(days)
                .child(
                    div()
                        .id(part::DIVIDER)
                        .test_support()
                        .flex_none()
                        .w(theme.stroke.thin)
                        .when(rtl, |d| d.border_l(theme.stroke.thin))
                        .when(!rtl, |d| d.border_r(theme.stroke.thin))
                        .border_color(theme.colors.neutral_stroke_2),
                )
                .child(month_wrapper(months, go_today)),
            (None, Some(months)) => root.child(month_wrapper(months, go_today)),
            (Some(days), None) => root.child(days).children(go_today),
            (None, None) => root.children(go_today),
        };
        root.refine_style(&self.style)
    }
}

/// The month picker in its wrapper, with "Go to today" below it.
fn month_wrapper(months: AnyElement, go_today: Option<AnyElement>) -> impl IntoElement {
    div()
        .id(part::MONTH_PICKER)
        .test_support()
        .flex()
        .flex_col()
        .flex_none()
        .child(months)
        .children(go_today)
}

/// "Go to today": a text button at the end of the calendar, disabled while
/// today's month is the one shown.
fn go_to_today(
    ctx: &Rc<Ctx>,
    enabled: bool,
    overlay: bool,
    window: &mut Window,
    cx: &App,
) -> AnyElement {
    let label = ctx.text.label(Msg::GoToToday, GO_TO_TODAY);
    let pointer = ctx.hover_of(part::TODAY_LINK, window);
    let hovered = enabled && pointer.is_on();
    let rtl = LayoutDirection::global(cx).is_rtl();
    let theme = cx.fluent();
    let c = &theme.colors;
    let go = {
        let ctx = ctx.clone();
        move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
            let today = ctx.today;
            ctx.state.update(cx, |state, cx| {
                state.navigate_day(today);
                state.year_view = false;
                if overlay {
                    state.overlay_open = false;
                }
                cx.notify();
            });
        }
    };
    let hover = c.brand_foreground_1;
    let pressed = c.brand_foreground_2;
    let button = Button::new(part::TODAY_LINK)
        .accessibility_label(label.clone())
        .disabled(!enabled)
        .flex_none()
        .when(rtl, |b| b.self_start())
        .when(!rtl, |b| b.self_end())
        // Fluent's lengths: a 30px line, 3px below what is above it, 16px
        // in from the end.
        .h(px(30.))
        .mt(px(3.))
        .me(theme.spacing.horizontal.l, cx)
        .px(theme.spacing.horizontal.xs)
        .text_size(theme.font_size.base_200)
        .line_height(px(30.))
        .whitespace_nowrap()
        .text_color(if enabled {
            c.neutral_foreground_1
        } else {
            c.neutral_foreground_disabled
        })
        .hover_on(hovered, |s| s.text_color(hover))
        .when(enabled, |button| {
            button.cursor_pointer().active(|s| s.text_color(pressed))
        })
        .on_click(go)
        .child(label);
    pointer.track(button).into_any_element()
}

// -- The header buttons ------------------------------------------------------

/// A glyph of the header: Fluent's 20px icons, drawn at the button's 12px
/// font size, as `1em`.
#[derive(Clone, Copy)]
enum Glyph {
    Up,
    Down,
    Dismiss,
}

impl Glyph {
    /// The glyph's path in its 20px box. Fluent System Icons' `ArrowUp`,
    /// `ArrowDown` and `Dismiss`, regular: the two arrows are not in the
    /// bundled subset.
    fn path(self) -> &'static str {
        match self {
            Self::Up => {
                "M3.13 9.16a.5.5 0 1 0 .74.68L9.5 3.67V17.5a.5.5 0 1 0 1 0V3.67l5.63 6.17a.5.5 0 0 0 \
                 .74-.68l-6.32-6.92a.75.75 0 0 0-1.1 0z"
            }
            Self::Down => {
                "M16.87 10.84a.5.5 0 1 0-.74-.68l-5.63 6.17V2.5a.5.5 0 0 0-1 0v13.83l-5.63-6.17a.5.5 \
                 0 0 0-.74.68l6.31 6.91a.75.75 0 0 0 1.11 0z"
            }
            Self::Dismiss => {
                "m4.09 4.22.06-.07a.5.5 0 0 1 .63-.06l.07.06L10 9.29l5.15-5.14a.5.5 0 0 1 .63-.06l.07\
                 .06c.18.17.2.44.06.63l-.06.07L10.71 10l5.14 5.15c.18.17.2.44.06.63l-.06.07a.5.5 0 0 \
                 1-.63.06l-.07-.06L10 10.71l-5.15 5.14a.5.5 0 0 1-.63.06l-.07-.06a.5.5 0 0 1-.06-.63l\
                 .06-.07L9.29 10 4.15 4.85a.5.5 0 0 1-.06-.63l.06-.07z"
            }
        }
    }
}

/// The glyph, `size` square, in the colour of the text around it: the
/// button's colour in each of its states.
///
/// It is painted from its path, rasterised at the window's scale, since the
/// arrows are not among the bundled icons; see `raster.rs`.
fn glyph(glyph: Glyph, size: Pixels) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, cx| {
            let color = window.text_style().color;
            let scale = window.scale_factor();
            let origin = window.pixel_snap_point(bounds.origin);
            let side = (f32::from(size) * scale).round();
            let path = glyph.path();
            let key = RasterKey::StaticPath {
                path,
                flip: false,
                view_box: f32_bits(20.),
                edge: f32_bits(side),
                color: ColorKey::from_hsla(color),
            };
            paint_svg_keyed(
                key,
                (f32::from(origin.x) * scale).round(),
                (f32::from(origin.y) * scale).round(),
                side,
                side,
                scale,
                |_| {
                    Some(format!(
                        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{side}\" height=\"{side}\" \
                         viewBox=\"0 0 20 20\"><path d=\"{path}\" {}/></svg>",
                        svg_fill(color)
                    ))
                },
                window,
                cx,
            );
        },
    )
    .flex_none()
    .size(size)
}

/// A 28px square icon button of a header.
#[allow(clippy::too_many_arguments)]
fn icon_button(
    pointer: Hover,
    theme: &FluentTheme,
    id: &'static str,
    focus: &FocusHandle,
    icon: Glyph,
    color: Hsla,
    enabled: bool,
    label: SharedString,
    window: &Window,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let c = &theme.colors;
    let hover_bg = c.brand_background_inverted_hover;
    let hover_fg = c.brand_foreground_on_light_hover;
    let pressed_bg = c.brand_background_inverted_pressed;
    let pressed_fg = c.brand_foreground_on_light_pressed;
    let ring = (enabled && is_focus_visible(focus, window)).then(|| focus_outline(theme, window));
    let hovered = enabled && pointer.is_on();
    let button = Button::new(id)
        .track_focus(focus)
        .disabled(!enabled)
        .accessibility_label(label)
        .relative()
        .flex_none()
        .size(px(28.))
        .rounded(theme.radius.medium)
        .text_size(theme.font_size.base_200)
        .text_color(if enabled {
            color
        } else {
            c.neutral_foreground_disabled
        })
        .hover_on(hovered, |s| s.bg(hover_bg).text_color(hover_fg))
        .when(enabled, |button| {
            button
                .cursor_pointer()
                .active(|s| s.bg(pressed_bg).text_color(pressed_fg))
        })
        .on_click(on_click)
        // Fluent's glyph is an inline `1em` icon on the button's 28px line,
        // which puts it on the baseline: 2px above the middle.
        .child(
            div()
                .relative()
                .top(px(-2.))
                .child(glyph(icon, theme.font_size.base_200)),
        )
        .children(ring);
    pointer.track(button).into_any_element()
}

/// A header's title as a button, for a header whose title opens something:
/// 14px semibold, 10px from its start.
#[allow(clippy::too_many_arguments)]
fn title_button(
    pointer: Hover,
    theme: &FluentTheme,
    id: &'static str,
    focus: &FocusHandle,
    text: impl IntoElement,
    label: SharedString,
    window: &Window,
    cx: &App,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let c = &theme.colors;
    let hover_bg = c.brand_background_inverted_hover;
    let hover_fg = c.brand_foreground_on_light_hover;
    let pressed_bg = c.brand_background_inverted_pressed;
    let pressed_fg = c.brand_foreground_on_light_pressed;
    let ring = is_focus_visible(focus, window).then(|| focus_outline(theme, window));
    let button = Button::new(id)
        .track_focus(focus)
        .accessibility_label(label)
        .relative()
        .flex_row_dir(cx)
        .flex_1()
        .min_w_0()
        .h(px(28.))
        .justify_start()
        .ps(theme.spacing.horizontal.m_nudge, cx)
        .pe(theme.spacing.horizontal.xs, cx)
        .rounded(theme.radius.medium)
        .text_size(theme.font_size.base_300)
        .font_weight(theme.font_weight.semibold)
        .line_height(px(28.))
        .whitespace_nowrap()
        .overflow_hidden()
        .text_color(c.neutral_foreground_1)
        .cursor_pointer()
        .hover_on(pointer.is_on(), |s| s.bg(hover_bg).text_color(hover_fg))
        .active(|s| s.bg(pressed_bg).text_color(pressed_fg))
        .on_click(on_click)
        .child(text)
        .children(ring);
    pointer.track(button).into_any_element()
}

// -- The day picker ----------------------------------------------------------

struct DayPicker {
    value: Option<Date>,
    week_numbers: bool,
    first_week_of_year: FirstWeekOfYear,
    six_weeks: bool,
    header_clickable: bool,
    close_button: bool,
    label: Option<SharedString>,
}

/// The height of a row of days, and the side of a week number.
const DAY_ROW: Pixels = px(28.);
/// The side of a day's button.
const DAY_BUTTON: Pixels = px(24.);
/// The side of the circle that marks today.
const TODAY_MARKER: Pixels = px(20.);
/// The height of the row of weekday names: a 20px line in 2px of padding.
const WEEKDAY_ROW: Pixels = px(24.);

impl DayPicker {
    fn render(self, ctx: &Rc<Ctx>, window: &mut Window, cx: &App) -> AnyElement {
        let theme = cx.fluent();
        let c = &theme.colors;
        let (navigated, hovered, pressed, grid_focus) = {
            let state = ctx.state.read(cx);
            (
                state.navigated_day,
                state.hovered,
                state.pressed,
                state.grid_focus.clone(),
            )
        };
        let month_start = navigated.first_of_month();
        let first_shown = week_start(month_start, ctx.first);
        let weeks = if self.six_weeks {
            6
        } else {
            let last = navigated.last_of_month();
            (days_between(first_shown, last) / 7 + 1) as usize
        };

        // What is chosen shows on the value, or on today without one, as
        // Fluent's grid does; bounded, but with restricted days in it.
        let selected_day = self.value.unwrap_or(ctx.today);
        let select_type = ctx.select_type();
        let selected: Vec<Date> = ctx
            .range_of(selected_day, select_type)
            .into_iter()
            .filter(|day| ctx.bounds.within(*day))
            .collect();
        let single = ctx.range == DateRangeType::Day && selected.len() == 1;

        let grid: Vec<Vec<DayInfo>> = (0..weeks)
            .map(|week| {
                (0..7)
                    .map(|offset| {
                        let day = add_days(first_shown, (week * 7 + offset) as i64);
                        DayInfo {
                            day,
                            in_month: day.month() == navigated.month(),
                            in_bounds: ctx.bounds.allows(day),
                            selected: selected.contains(&day),
                        }
                    })
                    .collect()
            })
            .collect();

        // Fluent's corner rounding: a corner is round unless the cell beside
        // it on either side is in the same range. A work week rounds as the
        // whole week.
        let corner_type = match ctx.range {
            DateRangeType::WorkWeek => DateRangeType::Week,
            kind => kind,
        };
        let same_range = |a: &DayInfo, b: &DayInfo| match (a.selected, b.selected) {
            (true, true) => true,
            (false, false) => ctx.range_of(a.day, corner_type).contains(&b.day),
            _ => false,
        };
        let hover_range = hovered
            .filter(|day| ctx.bounds.allows(*day))
            .map(|day| ctx.range_of(day, select_type))
            .unwrap_or_default();
        let pressed_range = pressed
            .filter(|day| ctx.bounds.allows(*day))
            .map(|day| ctx.range_of(day, select_type))
            .unwrap_or_default();

        let table_width = if self.week_numbers {
            px(226.)
        } else {
            px(196.)
        };
        let week_column = if self.week_numbers { DAY_ROW } else { px(0.) };
        let day_width = (table_width - week_column) / 7.;
        let focus_visible = is_focus_visible(&grid_focus, window);

        let weekdays = (0..7).map(|index| {
            let weekday = ctx.first.wrapping_add(index as i64);
            let sunday_index = weekday.to_sunday_zero_offset() as usize;
            div()
                .id(weekday_label(index))
                .test_support()
                .flex_1()
                .flex_basis(px(0.))
                .h(WEEKDAY_ROW)
                .flex()
                .items_center()
                .justify_center()
                .text_size(theme.font_size.base_200)
                .line_height(theme.line_height.base_300)
                .role(Role::ColumnHeader)
                .aria_label(ctx.text.label(Msg::Weekday(weekday), DAYS[sunday_index]))
                .child(
                    ctx.text
                        .label(Msg::ShortWeekday(weekday), SHORT_DAYS[sunday_index]),
                )
        });
        let rtl = LayoutDirection::global(cx).is_rtl();
        let header_row = div()
            .id("weekday-row")
            .role(Role::Row)
            .flex()
            .flex_row_dir(cx)
            .h(WEEKDAY_ROW)
            .when(self.week_numbers, |row| {
                row.child(div().flex_none().w(week_column))
            })
            .children(weekdays);

        let rows = grid.iter().enumerate().map(|(week, days)| {
            let number = self.week_numbers.then(|| {
                let last = days[6].day;
                let number = week_of_year(last, ctx.first, self.first_week_of_year);
                div()
                    .id(week_number(week))
                    .test_support()
                    .role(Role::RowHeader)
                    .aria_label(ctx.text.get(Msg::WeekNumber(number), || {
                        format!("Week number {number}").into()
                    }))
                    .flex_none()
                    .size(DAY_ROW)
                    .flex()
                    .items_center()
                    .justify_center()
                    .when(rtl, |d| d.border_l(theme.stroke.thin))
                    .when(!rtl, |d| d.border_r(theme.stroke.thin))
                    .border_color(c.neutral_stroke_2)
                    .text_size(theme.font_size.base_200)
                    .line_height(theme.line_height.base_300)
                    .text_color(c.neutral_foreground_4)
                    .child(
                        ctx.text
                            .get(Msg::WeekNumberText(number), || number.to_string().into()),
                    )
            });
            let cells = days.iter().enumerate().map(|(column, info)| {
                let neighbour = |dw: isize, dd: isize| {
                    let w = week as isize + dw;
                    let d = column as isize + dd;
                    (w >= 0 && d >= 0)
                        .then(|| grid.get(w as usize)?.get(d as usize))
                        .flatten()
                        .is_some_and(|other| same_range(other, info))
                };
                let corners = Corners {
                    above: neighbour(-1, 0),
                    below: neighbour(1, 0),
                    left: neighbour(0, if rtl { 1 } else { -1 }),
                    right: neighbour(0, if rtl { -1 } else { 1 }),
                };
                day_cell_element(
                    ctx,
                    theme,
                    info,
                    corners,
                    single && info.selected,
                    hover_range.contains(&info.day),
                    hovered == Some(info.day),
                    pressed_range.contains(&info.day),
                    info.day == navigated,
                )
            });
            div()
                .id(SharedString::from(format!("week-row-{week}")))
                .role(Role::Row)
                .flex()
                .flex_row_dir(cx)
                .h(DAY_ROW)
                .children(number)
                .children(cells)
        });

        // The ring of the day the keyboard is on, drawn over the whole grid
        // so that no cell painted after its own covers it.
        let ring = focus_visible
            .then(|| {
                let index = days_between(first_shown, navigated);
                (0..(weeks as i64 * 7)).contains(&index).then_some(index)
            })
            .flatten()
            .map(|index| {
                let (week, column) = (index / 7, index % 7);
                div()
                    .id(part::DAY_FOCUS)
                    .test_support()
                    .absolute()
                    .inset_s(week_column + day_width * column as f32, cx)
                    .top(WEEKDAY_ROW + DAY_ROW * week as f32)
                    .w(day_width)
                    .h(DAY_ROW)
                    .child(focus_outline(theme, window))
            });

        let month_and_year = ctx.month_year(navigated);
        let grid_label = ctx.text.get(
            Msg::CalendarGrid {
                label: self.label.as_deref(),
                month: navigated,
                selected: self.value,
                today: ctx.today,
            },
            || {
                let selected_label = self
                    .value
                    .map(|value| format!(", Selected date {}", long_date(value)))
                    .unwrap_or_default();
                format!(
                    "{}{month_and_year}{selected_label}, Today's date {}",
                    self.label
                        .as_ref()
                        .map(|label| format!("{label}, "))
                        .unwrap_or_default(),
                    long_date(ctx.today)
                )
                .into()
            },
        );

        let table = div()
            .id(part::TABLE)
            .test_support()
            .key_context(GRID_CONTEXT)
            .track_focus(&grid_focus.clone().tab_index(0).tab_stop(true))
            .role(Role::Grid)
            .aria_label(grid_label)
            .relative()
            .flex()
            .flex_col()
            .w(table_width)
            .mt(theme.spacing.vertical.xs)
            .child(header_row)
            .children(rows)
            .children(ring)
            .on_action(grid_key(ctx, move |day, _, _: &PreviousDay| {
                Step::Days(day, if rtl { 1 } else { -1 })
            }))
            .on_action(grid_key(ctx, move |day, _, _: &NextDay| {
                Step::Days(day, if rtl { -1 } else { 1 })
            }))
            .on_action(grid_key(ctx, |day, _, _: &PreviousWeek| {
                Step::Days(day, -7)
            }))
            .on_action(grid_key(ctx, |day, _, _: &NextWeek| Step::Days(day, 7)))
            .on_action(grid_key(ctx, |day, first, _: &WeekStart| {
                Step::To(week_start(day, first))
            }))
            .on_action(grid_key(ctx, |day, first, _: &WeekEnd| {
                Step::To(add_days(week_start(day, first), 6))
            }))
            .on_action(grid_key(ctx, |day, _, _: &PreviousMonth| {
                Step::To(add_months(day, -1))
            }))
            .on_action(grid_key(ctx, |day, _, _: &NextMonth| {
                Step::To(add_months(day, 1))
            }))
            .on_action(grid_key(ctx, |day, _, _: &PreviousYear| {
                Step::To(add_years(day, -1))
            }))
            .on_action(grid_key(ctx, |day, _, _: &NextYear| {
                Step::To(add_years(day, 1))
            }))
            .on_action({
                let ctx = ctx.clone();
                move |_: &Choose, window, cx| {
                    let day = ctx.state.read(cx).navigated_day;
                    ctx.choose(day, window, cx);
                }
            });

        div()
            .id(part::DAY_PICKER)
            .test_support()
            .flex_none()
            .flex()
            .flex_col()
            .p(theme.spacing.horizontal.m)
            .w(table_width + theme.spacing.horizontal.m * 2.)
            .child(self.header(ctx, navigated, month_and_year, window, cx))
            .child(table)
            .into_any_element()
    }

    fn header(
        &self,
        ctx: &Rc<Ctx>,
        navigated: Date,
        month_and_year: SharedString,
        window: &mut Window,
        cx: &App,
    ) -> impl IntoElement + use<> {
        let rtl = LayoutDirection::global(cx).is_rtl();
        let theme = cx.fluent();
        let c = &theme.colors;
        let state = ctx.state.read(cx);
        let title = if self.header_clickable {
            let state = ctx.state.clone();
            title_button(
                ctx.hover_of(part::MONTH_AND_YEAR, window),
                theme,
                part::MONTH_AND_YEAR,
                ctx.state.read(cx).button(ButtonSlot::MonthAndYear),
                month_and_year.clone(),
                ctx.text.get(Msg::ChangeMonth(&month_and_year), || {
                    format!("{month_and_year}, change month").into()
                }),
                window,
                cx,
                move |_, _, cx| {
                    state.update(cx, |state, cx| {
                        state.overlay_open = true;
                        state.year_view = false;
                        cx.notify();
                    })
                },
            )
        } else {
            div()
                .id(part::MONTH_AND_YEAR)
                .test_support()
                .flex_1()
                .min_w_0()
                .h(px(28.))
                .ps(theme.spacing.horizontal.m_nudge, cx)
                .pe(theme.spacing.horizontal.xs, cx)
                .when(rtl, |d| d.text_right())
                .text_size(theme.font_size.base_300)
                .font_weight(theme.font_weight.semibold)
                .line_height(px(28.))
                .whitespace_nowrap()
                .overflow_hidden()
                .child(month_and_year)
                .into_any_element()
        };
        let previous_in_bounds = ctx
            .bounds
            .min
            .is_none_or(|min| min < navigated.first_of_month());
        let next_in_bounds = ctx
            .bounds
            .max
            .is_none_or(|max| navigated.last_of_month() < max);
        let navigate = |months: i64| {
            let state = ctx.state.clone();
            move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                state.update(cx, |state, cx| {
                    let day = add_months(state.navigated_day, months);
                    state.navigate_day(day);
                    cx.notify();
                })
            }
        };
        let previous = icon_button(
            ctx.hover_of(part::PREVIOUS_MONTH, window),
            theme,
            part::PREVIOUS_MONTH,
            state.button(ButtonSlot::PreviousMonth),
            Glyph::Up,
            c.neutral_foreground_3,
            previous_in_bounds,
            ctx.text
                .get(Msg::PreviousMonth(add_months(navigated, -1)), || {
                    format!(
                        "Go to previous month {}",
                        month_name(add_months(navigated, -1))
                    )
                    .into()
                }),
            window,
            navigate(-1),
        );
        let next = icon_button(
            ctx.hover_of(part::NEXT_MONTH, window),
            theme,
            part::NEXT_MONTH,
            state.button(ButtonSlot::NextMonth),
            Glyph::Down,
            c.neutral_foreground_3,
            next_in_bounds,
            ctx.text.get(Msg::NextMonth(add_months(navigated, 1)), || {
                format!("Go to next month {}", month_name(add_months(navigated, 1))).into()
            }),
            window,
            navigate(1),
        );
        let close = self.close_button.then(|| {
            let on_dismiss = ctx.on_dismiss.clone();
            icon_button(
                ctx.hover_of(part::CLOSE, window),
                theme,
                part::CLOSE,
                state.button(ButtonSlot::Close),
                Glyph::Dismiss,
                c.neutral_foreground_3,
                true,
                ctx.text.label(Msg::Close, "Close"),
                window,
                move |_, window, cx| {
                    if let Some(on_dismiss) = on_dismiss.as_ref() {
                        on_dismiss(&(), window, cx);
                    }
                },
            )
        });
        div()
            .id(part::DAY_HEADER)
            .test_support()
            .flex()
            .flex_row_dir(cx)
            .h(px(28.))
            .w_full()
            .child(title)
            .child(
                div()
                    .flex()
                    .flex_row_dir(cx)
                    .flex_none()
                    .self_end()
                    .child(previous)
                    .child(next)
                    .children(close),
            )
    }
}

/// Which corners of a day's cell are square because a neighbour on that
/// side is in the same range.
#[derive(Clone, Copy)]
struct Corners {
    above: bool,
    below: bool,
    left: bool,
    right: bool,
}

/// One day's cell: its range fill, and its button.
#[allow(clippy::too_many_arguments)]
fn day_cell_element(
    ctx: &Rc<Ctx>,
    theme: &FluentTheme,
    info: &DayInfo,
    corners: Corners,
    single_selected: bool,
    hovered: bool,
    pointer_here: bool,
    pressed: bool,
    navigated: bool,
) -> AnyElement {
    let c = &theme.colors;
    let day = info.day;
    let is_today = day == ctx.today;
    let in_bounds = info.in_bounds;
    // The range's fill: a chosen range keeps its own under the pointer.
    let fill = if !in_bounds {
        None
    } else if info.selected && !single_selected {
        Some(c.brand_background_inverted_selected)
    } else if pressed {
        Some(c.brand_background_inverted_pressed)
    } else if hovered {
        Some(c.brand_background_inverted_hover)
    } else {
        None
    };
    let foreground = if !in_bounds {
        c.neutral_foreground_disabled
    } else if info.selected || hovered || pressed {
        c.neutral_foreground_1_static
    } else if !info.in_month {
        c.neutral_foreground_4
    } else {
        c.neutral_foreground_1
    };
    let radius = theme.radius.medium;

    let number = ctx
        .text
        .get(Msg::DayNumber(day), || day.day().to_string().into());
    let content = if is_today {
        div()
            .id(part::TODAY_MARKER)
            .test_support()
            .size(TODAY_MARKER)
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .bg(c.brand_background)
            .line_height(TODAY_MARKER)
            .child(number)
            .into_any_element()
    } else {
        number.into_any_element()
    };
    let hover_bg = c.brand_background_inverted_hover;
    let pressed_bg = c.brand_background_inverted_pressed;
    let button = div()
        .id(day_button(day))
        .test_support()
        .flex_none()
        .size(DAY_BUTTON)
        .flex()
        .items_center()
        .justify_center()
        .line_height(DAY_BUTTON)
        .when(is_today, |button| {
            button
                .text_color(c.neutral_foreground_on_brand)
                .font_weight(theme.font_weight.semibold)
        })
        .when(single_selected, |button| {
            button
                .bg(c.brand_background_inverted_selected)
                .border(theme.stroke.thin)
                .border_color(c.brand_stroke_1)
                .rounded(radius)
        })
        .hover_on(in_bounds && pointer_here, |s| {
            s.bg(hover_bg).rounded(radius)
        })
        .when(in_bounds, |button| {
            button.pressed(move |s| s.bg(pressed_bg))
        })
        .child(content);

    let state = ctx.state.clone();
    let cell = div()
        .id(day_cell(day))
        .test_support()
        .role(Role::GridCell)
        .aria_label(ctx.text.get(Msg::Day(day), || {
            SharedString::from(format!(
                "{}, {}, {}",
                day.day(),
                month_name(day),
                day.year()
            ))
        }))
        // A day out of bounds cannot be chosen, and says it is not chosen.
        .aria_selected(in_bounds && info.selected)
        .when(navigated, |cell| cell.aria_active_descendant())
        .relative()
        .flex_1()
        .flex_basis(px(0.))
        .h(DAY_ROW)
        .flex()
        .items_center()
        .justify_center()
        .text_size(theme.font_size.base_200)
        .text_color(foreground)
        .when_some(fill, |cell, fill| cell.bg(fill))
        .when(!corners.above && !corners.left, |cell| {
            cell.rounded_tl(radius)
        })
        .when(!corners.above && !corners.right, |cell| {
            cell.rounded_tr(radius)
        })
        .when(!corners.below && !corners.left, |cell| {
            cell.rounded_bl(radius)
        })
        .when(!corners.below && !corners.right, |cell| {
            cell.rounded_br(radius)
        })
        .when(in_bounds, |cell| {
            let hover_state = state.clone();
            let down_state = state.clone();
            let up_state = state.clone();
            let out_state = state.clone();
            let ctx = ctx.clone();
            // The day the pointer is on is the one answer the cells' fills,
            // their text and the day's button are drawn from: kept while
            // the keyboard is used, as a control's hover look is.
            cell.cursor_pointer()
                .hover_listener_mode(HoverListenerMode::InputModalityIndependent)
                .on_hover(move |hovered: &bool, _, cx| {
                    hover_state.update(cx, |state, cx| {
                        if *hovered {
                            state.hovered = Some(day);
                        } else if state.hovered == Some(day) {
                            state.hovered = None;
                            state.pressed = None;
                        }
                        cx.notify();
                    })
                })
                .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                    down_state.update(cx, |state, cx| {
                        state.pressed = Some(day);
                        cx.notify();
                    })
                })
                .on_mouse_up(MouseButton::Left, move |_, _, cx| {
                    up_state.update(cx, |state, cx| {
                        state.pressed = None;
                        cx.notify();
                    })
                })
                .on_mouse_up_out(MouseButton::Left, move |_, _, cx| {
                    out_state.update(cx, |state, cx| {
                        if state.pressed.is_some() {
                            state.pressed = None;
                            cx.notify();
                        }
                    })
                })
                .on_click(move |_, window, cx| ctx.choose(day, window, cx))
        })
        .child(button);
    cell.a11y_disabled(!in_bounds).into_any_element()
}

/// Where a key moves the keyboard's day.
enum Step {
    /// By days, skipping days that cannot be chosen.
    Days(Date, i64),
    /// To a date, kept within the bounds.
    To(Date),
}

/// An action handler of the grid that moves the keyboard's day.
fn grid_key<A: gpui_kit::Action>(
    ctx: &Rc<Ctx>,
    step: impl Fn(Date, Weekday, &A) -> Step + 'static,
) -> impl Fn(&A, &mut Window, &mut App) + 'static {
    let ctx = ctx.clone();
    move |action, _, cx| {
        let day = ctx.state.read(cx).navigated_day;
        let target = match step(day, ctx.first, action) {
            Step::Days(from, by) => ctx.bounds.next_allowed(from, by),
            Step::To(to) => Some(clamp(to, &ctx.bounds)),
        };
        if let Some(target) = target {
            ctx.state.update(cx, |state, cx| {
                state.navigate_day(target);
                cx.notify();
            });
        }
        cx.stop_propagation();
    }
}

fn clamp(day: Date, bounds: &Bounds) -> Date {
    let day = bounds.min.map_or(day, |min| day.max(min));
    bounds.max.map_or(day, |max| day.min(max))
}

/// A date as assistive technology reads it: "21 May 2025".
fn long_date(day: Date) -> String {
    format!("{} {} {}", day.day(), month_name(day), day.year())
}

// -- The month and year picker -------------------------------------------------

struct MonthPicker {
    /// The header's title goes back to the days: the overlay.
    header_toggles_days: bool,
    /// There are no days: a month chosen here is the value.
    month_only: bool,
    highlight_current: bool,
    highlight_selected: bool,
}

/// The side of a month or year in the picker.
const PICKER_ITEM: Pixels = px(40.);

/// One item of the month or year picker.
struct PickerItem {
    text: SharedString,
    label: SharedString,
    enabled: bool,
    current: bool,
    selected: bool,
}

impl MonthPicker {
    fn render(self, ctx: &Rc<Ctx>, window: &mut Window, cx: &App) -> AnyElement {
        let theme = cx.fluent();
        let c = &theme.colors;
        let (year_view, navigated_day, navigated_month, first_year, picker_index, picker_focus) = {
            let state = ctx.state.read(cx);
            (
                state.year_view,
                state.navigated_day,
                state.navigated_month,
                state.first_year,
                state.picker_index,
                state.picker_focus.clone(),
            )
        };
        let year = navigated_month.year();
        let bounds = &ctx.bounds;
        let (title, items, previous_enabled, next_enabled) = if year_view {
            let items: Vec<PickerItem> = (0..YEARS_PER_PAGE)
                .map(|offset| {
                    let shown = first_year + offset;
                    let label = ctx.year(shown);
                    PickerItem {
                        text: label.clone(),
                        label,
                        enabled: bounds.min.is_none_or(|min| shown >= min.year())
                            && bounds.max.is_none_or(|max| shown <= max.year()),
                        current: false,
                        selected: shown == navigated_day.year(),
                    }
                })
                .collect();
            let last_year = first_year + YEARS_PER_PAGE - 1;
            (
                ctx.text.get(Msg::YearRange(first_year, last_year), || {
                    format!("{first_year} - {last_year}").into()
                }),
                items,
                bounds.min.is_none_or(|min| first_year >= min.year()),
                bounds
                    .max
                    .is_none_or(|max| first_year + YEARS_PER_PAGE <= max.year()),
            )
        } else {
            let items: Vec<PickerItem> = (0..12)
                .map(|index| {
                    let first = date(year, index as i8 + 1, 1);
                    let last = first.last_of_month();
                    PickerItem {
                        text: ctx.text.label(Msg::ShortMonth(first), SHORT_MONTHS[index]),
                        label: ctx.month_year(first),
                        enabled: bounds.min.is_none_or(|min| min <= last)
                            && bounds.max.is_none_or(|max| first <= max),
                        current: self.highlight_current
                            && ctx.today.year() == year
                            && month_index(ctx.today) == index,
                        selected: self.highlight_selected
                            && month_index(navigated_day) == index
                            && navigated_day.year() == year,
                    }
                })
                .collect();
            (
                ctx.year(year),
                items,
                bounds.min.is_none_or(|min| min < date(year, 1, 1)),
                bounds.max.is_none_or(|max| date(year, 12, 31) < max),
            )
        };

        let header = self.header(
            ctx,
            title,
            year_view,
            previous_enabled,
            next_enabled,
            window,
            cx,
        );

        let rtl = LayoutDirection::global(cx).is_rtl();
        let focus_visible = is_focus_visible(&picker_focus, window);
        let count = items.len();
        let rows = items
            .chunks(ITEMS_PER_ROW)
            .enumerate()
            .map(|(row, chunk)| {
                let last_row = row == count.div_ceil(ITEMS_PER_ROW) - 1;
                let cells = chunk.iter().enumerate().map(|(column, item)| {
                    let index = row * ITEMS_PER_ROW + column;
                    self.item(
                        ctx,
                        index,
                        item,
                        column == ITEMS_PER_ROW - 1,
                        focus_visible && index == picker_index,
                        year_view,
                        window,
                        cx,
                    )
                });
                div()
                    .id(SharedString::from(format!("picker-row-{row}")))
                    .role(Role::Row)
                    .flex()
                    .flex_row_dir(cx)
                    .when(!last_row, |row| row.mb(theme.spacing.vertical.l))
                    .children(cells)
            })
            .collect::<Vec<_>>();

        let choose_index = {
            let ctx = ctx.clone();
            let month_only = self.month_only;
            let toggles = self.header_toggles_days;
            move |index: usize, window: &mut Window, cx: &mut App| {
                pick(&ctx, index, year_view, month_only, toggles, window, cx)
            }
        };
        let step = |delta: isize| {
            let ctx = ctx.clone();
            move |cx: &mut App| {
                ctx.state.update(cx, |state, cx| {
                    let last = if state.year_view {
                        YEARS_PER_PAGE as isize - 1
                    } else {
                        11
                    };
                    state.picker_index =
                        (state.picker_index as isize + delta).clamp(0, last) as usize;
                    cx.notify();
                });
                cx.stop_propagation();
            }
        };
        let page = |delta: i64| {
            let ctx = ctx.clone();
            move |cx: &mut App| {
                ctx.state.update(cx, |state, cx| {
                    page_picker(state, delta);
                    cx.notify();
                });
                cx.stop_propagation();
            }
        };
        let left = step(if rtl { 1 } else { -1 });
        let right = step(if rtl { -1 } else { 1 });
        let up = step(-(ITEMS_PER_ROW as isize));
        let down = step(ITEMS_PER_ROW as isize);
        let home = step(-100);
        let end = step(100);
        let previous = page(-1);
        let next = page(1);
        let grid = div()
            .id("pickerGrid")
            .key_context(PICKER_CONTEXT)
            .track_focus(&picker_focus.tab_index(0).tab_stop(true))
            .role(Role::Grid)
            .aria_label(if year_view {
                ctx.text.label(Msg::Years, "Years")
            } else {
                ctx.text.label(Msg::Months, "Months")
            })
            .mt(theme.spacing.vertical.xs)
            .children(rows)
            .on_action(move |_: &PreviousDay, _, cx| left(cx))
            .on_action(move |_: &NextDay, _, cx| right(cx))
            .on_action(move |_: &PreviousWeek, _, cx| up(cx))
            .on_action(move |_: &NextWeek, _, cx| down(cx))
            .on_action(move |_: &WeekStart, _, cx| home(cx))
            .on_action(move |_: &WeekEnd, _, cx| end(cx))
            .on_action(move |_: &PreviousMonth, _, cx| previous(cx))
            .on_action(move |_: &NextMonth, _, cx| next(cx))
            .on_action({
                let ctx = ctx.clone();
                move |_: &Choose, window, cx| {
                    let index = ctx.state.read(cx).picker_index;
                    choose_index(index, window, cx);
                }
            });

        let _ = c;
        div()
            .flex_none()
            .w(px(196.) + theme.spacing.horizontal.m * 2.)
            .p(theme.spacing.horizontal.m)
            .overflow_hidden()
            .child(header)
            .child(grid)
            .into_any_element()
    }

    #[allow(clippy::too_many_arguments)]
    fn header(
        &self,
        ctx: &Rc<Ctx>,
        title: SharedString,
        year_view: bool,
        previous_enabled: bool,
        next_enabled: bool,
        window: &mut Window,
        cx: &App,
    ) -> impl IntoElement + use<> {
        let theme = cx.fluent();
        let c = &theme.colors;
        let state = ctx.state.read(cx);
        // The title opens the year picker from the months, and goes back to
        // the months from the years.
        let label: SharedString = if year_view {
            ctx.text.get(Msg::ChangeMonth(&title), || {
                format!("{title}, change month").into()
            })
        } else {
            ctx.text.get(Msg::ChangeYear(&title), || {
                format!("{title}, change year").into()
            })
        };
        let header_state = ctx.state.clone();
        let title = title_button(
            ctx.hover_of(part::CURRENT_PICKER_BUTTON, window),
            theme,
            part::CURRENT_PICKER_BUTTON,
            state.button(ButtonSlot::PickerHeader),
            // Fluent gives the day header's title a 28px line, and the
            // picker's none: its `normal` line is centred in the button and
            // sits a pixel lower.
            div().relative().top(px(1.)).child(title),
            label,
            window,
            cx,
            move |_, _, cx| {
                header_state.update(cx, |state, cx| {
                    if state.year_view {
                        state.year_view = false;
                        state.picker_index = month_index(state.navigated_month);
                    } else {
                        state.year_view = true;
                        state.first_year = state.navigated_day.year();
                        state.picker_index = 0;
                    }
                    cx.notify();
                })
            },
        );
        let page = |delta: i64| {
            let state = ctx.state.clone();
            move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                state.update(cx, |state, cx| {
                    page_picker(state, delta);
                    cx.notify();
                })
            }
        };
        let (previous_label, next_label) = if year_view {
            (
                ctx.text.label(Msg::PreviousYears, "Go to previous years"),
                ctx.text.label(Msg::NextYears, "Go to next years"),
            )
        } else {
            (
                ctx.text.label(Msg::PreviousYear, "Go to previous year"),
                ctx.text.label(Msg::NextYear, "Go to next year"),
            )
        };
        let previous = icon_button(
            ctx.hover_of(part::PICKER_PREVIOUS, window),
            theme,
            part::PICKER_PREVIOUS,
            state.button(ButtonSlot::PickerPrevious),
            Glyph::Up,
            c.neutral_foreground_1,
            previous_enabled,
            previous_label,
            window,
            page(-1),
        );
        let next = icon_button(
            ctx.hover_of(part::PICKER_NEXT, window),
            theme,
            part::PICKER_NEXT,
            state.button(ButtonSlot::PickerNext),
            Glyph::Down,
            c.neutral_foreground_1,
            next_enabled,
            next_label,
            window,
            page(1),
        );
        let _ = self;
        div().flex().flex_row_dir(cx).h(px(28.)).child(title).child(
            div()
                .flex()
                .flex_row_dir(cx)
                .flex_none()
                .items_center()
                .child(previous)
                .child(next),
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn item(
        &self,
        ctx: &Rc<Ctx>,
        index: usize,
        item: &PickerItem,
        last_in_row: bool,
        keyboard: bool,
        year_view: bool,
        window: &mut Window,
        cx: &App,
    ) -> AnyElement {
        let pointer = ctx.hover_of(picker_item(index), window);
        let theme = cx.fluent();
        let c = &theme.colors;
        // Selected over current, as Fluent's later class wins.
        let (background, foreground, strong) = if item.selected {
            (
                Some(c.brand_background_inverted_selected),
                c.neutral_foreground_1_static,
                true,
            )
        } else if item.current {
            (
                Some(c.brand_background),
                c.neutral_foreground_on_brand,
                true,
            )
        } else if item.enabled {
            (None, c.neutral_foreground_3, false)
        } else {
            (None, c.neutral_foreground_disabled, false)
        };
        let hover = (!item.selected && !item.current).then_some((
            c.brand_background_inverted_hover,
            c.neutral_foreground_1_static,
        ));
        let pressed = (!item.current).then_some(c.brand_background_inverted_pressed);
        let ring = keyboard.then(|| focus_outline(theme, window));
        let choose = {
            let ctx = ctx.clone();
            let month_only = self.month_only;
            let toggles = self.header_toggles_days;
            move |_: &ClickEvent, window: &mut Window, cx: &mut App| {
                pick(&ctx, index, year_view, month_only, toggles, window, cx)
            }
        };
        let hover = hover.filter(|_| item.enabled && pointer.is_on());
        let button = Button::new(picker_item(index))
            .focusable(false)
            .disabled(!item.enabled)
            .role(Role::GridCell)
            .accessibility_label(item.label.clone())
            .selected(item.selected)
            .relative()
            .flex_none()
            .size(PICKER_ITEM)
            .when(!last_in_row, |item| item.me(theme.spacing.horizontal.m, cx))
            .rounded(theme.radius.medium)
            .text_size(theme.font_size.base_200)
            .line_height(PICKER_ITEM)
            .text_color(foreground)
            .when(strong, |item| item.font_weight(theme.font_weight.semibold))
            .when_some(background, |item, background| item.bg(background))
            .when_some(hover, |button, (bg, fg)| {
                button.hover_on(true, |s| s.bg(bg).text_color(fg))
            })
            .when(item.enabled, |button| {
                button
                    .cursor_pointer()
                    .when_some(pressed, |button, pressed| button.active(|s| s.bg(pressed)))
            })
            .on_click(choose)
            .child(item.text.clone())
            .children(ring);
        pointer.track(button).into_any_element()
    }
}

/// Moves the month picker a year, or the year picker a page, by `delta`.
fn page_picker(state: &mut CalendarState, delta: i64) {
    if state.year_view {
        state.first_year = state
            .first_year
            .saturating_add(delta as i16 * YEARS_PER_PAGE);
    } else {
        state.navigated_month = add_years(state.navigated_month, delta);
    }
}

/// Chooses the picker's item `index`: a year opens its months, and a month
/// shows its days, or is the value of a calendar without days.
fn pick(
    ctx: &Rc<Ctx>,
    index: usize,
    year_view: bool,
    month_only: bool,
    toggles_days: bool,
    window: &mut Window,
    cx: &mut App,
) {
    if year_view {
        let bounds = ctx.bounds.clone();
        ctx.state.update(cx, |state, cx| {
            let year = state.first_year + index as i16;
            if bounds.min.is_some_and(|min| year < min.year())
                || bounds.max.is_some_and(|max| year > max.year())
            {
                return;
            }
            let month = state.navigated_month;
            let moved = date(year, month.month(), 1);
            let day = month.day().min(moved.days_in_month());
            state.navigated_month = clamp(date(year, month.month(), day), &bounds);
            state.year_view = false;
            state.picker_index = month_index(state.navigated_month);
            cx.notify();
        });
        return;
    }
    let (navigated_day, navigated_month) = {
        let state = ctx.state.read(cx);
        (state.navigated_day, state.navigated_month)
    };
    let year = navigated_month.year();
    let first = date(year, index as i8 + 1, 1);
    if ctx
        .bounds
        .min
        .is_some_and(|min| first.last_of_month() < min)
        || ctx.bounds.max.is_some_and(|max| first > max)
    {
        return;
    }
    let day = navigated_day.day().min(first.days_in_month());
    let target = date(year, index as i8 + 1, day);
    ctx.state.update(cx, |state, cx| {
        state.navigate_day(target);
        state.picker_index = index;
        if toggles_days {
            state.overlay_open = false;
        }
        cx.notify();
    });
    if month_only {
        ctx.choose(clamp(target, &ctx.bounds), window, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn iso_week_numbers_from_the_four_day_rule() {
        let rule = FirstWeekOfYear::FirstFourDayWeek;
        assert_eq!(week_of_year(date(2025, 5, 4), Weekday::Monday, rule), 18);
        assert_eq!(week_of_year(date(2025, 6, 8), Weekday::Monday, rule), 23);
        // 2020 has an ISO week 53, and 2021 starts in it.
        assert_eq!(week_of_year(date(2021, 1, 3), Weekday::Monday, rule), 53);
        assert_eq!(week_of_year(date(2024, 12, 31), Weekday::Monday, rule), 1);
    }

    #[test]
    fn a_work_week_is_its_work_days() {
        let work = [
            Weekday::Monday,
            Weekday::Tuesday,
            Weekday::Wednesday,
            Weekday::Thursday,
            Weekday::Friday,
        ];
        let range = range_around(
            date(2025, 5, 24),
            DateRangeType::WorkWeek,
            Weekday::Monday,
            &work,
        );
        assert_eq!(range.first(), Some(&date(2025, 5, 19)));
        assert_eq!(range.last(), Some(&date(2025, 5, 23)));
        assert!(is_contiguous(&work, Weekday::Monday));
        assert!(!is_contiguous(&work, Weekday::Wednesday));
    }
}
