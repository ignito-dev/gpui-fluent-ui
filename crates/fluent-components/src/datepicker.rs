//! A Fluent 2 date picker: a text field that opens a [`Calendar`] below it.
//!
//! The field is this crate's [`Input`], with the calendar glyph after the
//! text, so the frame, its strokes in every state, the focus underline and
//! the editor are the input's. The popup is a [`Calendar`] on a surface hung
//! from the field.
//!
//! Nothing here reads the machine's locale or time zone. The text is "21 May
//! 2025" unless the caller gives a format and a parse; today is the caller's
//! when it gives one, and otherwise the date in the system's time zone.
//!
//! Base has a date-picker root, which gives a combobox role, Enter and Escape.
//! It makes its own focus handle a tab stop, where the keyboard focus of a
//! date picker whose text can be typed belongs to the editor, so the field
//! carries the keys itself and Base's editor the role.
//!
//! # Typed text
//!
//! What is typed becomes the value when it is taken: on Enter, with the
//! calendar open or shut, and when focus leaves the field. That is Fluent UI
//! React's `DatePicker`, which validates its text on Enter and on blur, and
//! calls `onSelectDate` then. Typing closes an open calendar, as Fluent's
//! does, so the calendar is not over what is under the field while a date
//! is typed.
//!
//! GPUI tells a field its focus has gone after the next frame is drawn, not
//! as focus moves, so that is when a typed date is taken: a handler that
//! runs between the press that moved focus and that frame reads the value
//! from before. [`DatePicker::on_input`] hears the text as it is typed, read
//! as a date and checked, for a caller that wants the date sooner or wants
//! to say what is wrong with it while it is being typed; and
//! [`DatePickerState::commit`] takes the text now.

use std::rc::Rc;

use fluent_assets::IconName;
use fluent_theme::ActiveFluentTheme as _;
use gpui_kit::base::input::{InputEvent, InputState};
use gpui_kit::base::{
    Align, LogicalStyledExt as _, POPUP_PRIORITY, Placement, Positioner, StyledExt as _,
    TestSupportExt as _,
};
use gpui_kit::{
    App, AppContext as _, Bounds, Context, ElementId, Entity, FocusHandle, Focusable,
    HitboxBehavior, InteractiveElement as _, IntoElement, KeyBinding, MouseButton,
    ParentElement as _, Pixels, RenderOnce, SharedString, StyleRefinement, Styled, Subscription,
    Window, actions, canvas, div, prelude::FluentBuilder as _, px, svg,
};

use crate::menu::{HitboxSlot, PopupFocusStack};
use crate::{BuiltinText as Msg, TextOverrides};

use crate::calendar::{Calendar, CalendarSelection, Date, FirstWeekOfYear, Weekday};
use crate::input::{Input, InputAppearance};
use crate::{FluentSize, Sizable};

/// The element ids of a date picker's parts.
pub mod part {
    /// The field the popup hangs from: the input's frame.
    pub const TRIGGER: &str = "trigger";
    /// The calendar glyph after the text.
    pub const ICON: &str = "icon";
    /// The open popup's surface.
    pub const POPUP: &str = "popup";
    /// The calendar on the surface, under which its own parts are observed.
    pub const CALENDAR: &str = "calendar";
}

actions!(
    fluent_date_picker,
    [
        /// Alt+Down: opens the calendar.
        OpenCalendar,
        /// Escape: closes the calendar while it is open.
        CloseCalendar
    ]
);

const CONTEXT: &str = "FluentDatePicker";

pub(crate) fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("alt-down", OpenCalendar, Some(CONTEXT)),
        KeyBinding::new("escape", CloseCalendar, Some(CONTEXT)),
    ]);
}

/// How a date picker's field is drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum DatePickerAppearance {
    /// A stroke on all four sides. The default.
    #[default]
    Outline,
    /// Only the bottom stroke.
    Underline,
    /// No stroke but where Fluent draws one for invalid, disabled and high
    /// contrast; the field's fill stays.
    Borderless,
}

impl DatePickerAppearance {
    /// The input appearance that draws it. Fluent's borderless date picker
    /// is the outline field with transparent strokes on the first neutral
    /// background, which is the input's lighter filled field.
    fn input(self) -> InputAppearance {
        match self {
            Self::Outline => InputAppearance::Outline,
            Self::Underline => InputAppearance::Underline,
            Self::Borderless => InputAppearance::FilledLighter,
        }
    }
}

/// Why a typed date was not taken.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum DatePickerError {
    /// The text is not a date.
    InvalidInput,
    /// The text is a date the picker may not choose: before the minimum,
    /// after the maximum, or one of the restricted dates.
    OutOfBounds,
}

type Format = Rc<dyn Fn(Date) -> SharedString>;
type Parse = Rc<dyn Fn(&str, Date) -> Option<Date>>;
type OnChange = Rc<dyn Fn(&Option<Date>, &mut Window, &mut App)>;
type OnError = Rc<dyn Fn(&DatePickerError, &mut Window, &mut App)>;
type OnInput = Rc<dyn Fn(&DatePickerInput, &mut Window, &mut App)>;

/// The text of a date picker's field as it stands while it is typed, and
/// what the picker would take it as. [`DatePicker::on_input`] is given one
/// for each change someone makes to the text.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct DatePickerInput {
    text: SharedString,
    date: Result<Option<Date>, DatePickerError>,
}

impl DatePickerInput {
    /// The field's text, without the space around it.
    pub fn text(&self) -> &SharedString {
        &self.text
    }

    /// What the text would be taken as: no date for no text, the date it
    /// reads as when that date may be chosen, and otherwise why it would
    /// not be taken.
    pub fn date(&self) -> Result<Option<Date>, DatePickerError> {
        self.date
    }
}

/// The months as en-GB's medium date style abbreviates them.
const SHORT_MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sept", "Oct", "Nov", "Dec",
];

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

/// How a date picker writes a date unless [`DatePicker::format_date`] says
/// otherwise: "21 May 2025", the day, the abbreviated month and the year, as
/// en-GB's medium date style writes them.
///
/// It is English only. An application in another language gives the picker
/// its own format and its own parser.
pub fn default_format_date(day: Date) -> SharedString {
    format!(
        "{} {} {}",
        day.day(),
        SHORT_MONTHS[day.month() as usize - 1],
        day.year()
    )
    .into()
}

/// The month a name or an abbreviation of at least three letters names,
/// in any case: "may", "Sept", "september".
fn month_from_name(name: &str) -> Option<i8> {
    let name = name.to_lowercase();
    if name.len() < 3 {
        return None;
    }
    MONTHS
        .iter()
        .position(|month| month.to_lowercase().starts_with(&name))
        .map(|index| index as i8 + 1)
}

/// How a date picker reads typed text unless [`DatePicker::parse_date`] says
/// otherwise: the way [`default_format_date`] writes a date, and the other
/// ways someone types one: "21 May 2025", "21 may", "May 21, 2025",
/// "21/5/2025" and "2025-05-21". Numbers alone are day, month and year,
/// unless the first has four digits. A missing year is `today`'s; a
/// two-digit one is in this century.
///
/// It reads English month names only, as its counterpart writes them.
pub fn default_parse_date(text: &str, today: Date) -> Option<Date> {
    let tokens: Vec<&str> = text
        .split(|c: char| c.is_whitespace() || matches!(c, '/' | '-' | '.' | ','))
        .filter(|token| !token.is_empty())
        .collect();
    let number = |token: &str| token.parse::<i32>().ok();
    let year = |token: &str| {
        let value = number(token)?;
        Some(if token.len() <= 2 {
            2000 + value
        } else {
            value
        })
    };
    let (year, month, day) = match tokens.as_slice() {
        [first, second, third] if first.len() == 4 => {
            (number(first)?, number(second)?, number(third)?)
        }
        [first, second, rest @ ..] if rest.len() <= 1 => {
            let year = match rest.first() {
                Some(token) => year(token)?,
                None => i32::from(today.year()),
            };
            match (number(first), number(second)) {
                (Some(day), Some(month)) => (year, month, day),
                (Some(day), None) => (year, i32::from(month_from_name(second)?), day),
                (None, Some(day)) => (year, i32::from(month_from_name(first)?), day),
                (None, None) => return None,
            }
        }
        _ => return None,
    };
    Date::new(
        i16::try_from(year).ok()?,
        i8::try_from(month).ok()?,
        i8::try_from(day).ok()?,
    )
    .ok()
}

/// What a date picker keeps between frames: the field's editor, whether the
/// popup is open, and the last value written into the field.
///
/// The state is retained by the caller, as an input's is, and owns the
/// field's focus (it is [`Focusable`]):
///
/// ```ignore
/// let due = cx.new(|cx| DatePickerState::new(window, cx));
/// DatePicker::new("due", &due).value(task.due).on_change(...)
/// ```
pub struct DatePickerState {
    input: Entity<InputState>,
    open: bool,
    opening: u64,
    was_open: bool,
    popup_scope: FocusHandle,
    focus_entry: Option<u64>,
    /// The value the field's text was last written from.
    shown: Option<(Option<Date>, SharedString)>,
    /// The trigger's bounds in the window, from the last frame.
    trigger: Option<Bounds<Pixels>>,
    /// Hitbox of the trigger written in the current frame's prepaint.
    trigger_hitbox: HitboxSlot,
    /// Whether someone has changed the field's text since it was last
    /// written or taken.
    dirty: bool,
    /// Text the focus has left, waiting to be taken once the frame that saw
    /// it leave is drawn, with what the picker was given while it was typed.
    left: Option<(Rc<Config>, SharedString)>,
    /// Whether the open calendar takes the keyboard: it was opened from
    /// the keyboard, not by a click that leaves the field to type in.
    focus_calendar: bool,
    /// What the last render was given, for the editor's events.
    config: Option<Rc<Config>>,
    /// Focus scope covering both the trigger and the calendar popup so focus
    /// leaving the picker (for example via Tab) closes the calendar.
    container_focus: FocusHandle,
    /// Whether focus was inside the picker while the calendar was open on the
    /// previous frame, so leaving focus closes the calendar even when the
    /// window is inactive and does not dispatch `FocusOutEvent`.
    had_focus_while_open: bool,
    _subscription: Subscription,
    _focus_out: Subscription,
}

/// The parts of a date picker's builder its editor's events need.
struct Config {
    value: Option<Date>,
    today: Date,
    format: Format,
    parse: Parse,
    allows: Rc<dyn Fn(Date) -> bool>,
    on_change: Option<OnChange>,
    on_error: Option<OnError>,
    on_input: Option<OnInput>,
    text_input: bool,
}

impl Config {
    /// What `text` would be taken as.
    fn read(&self, text: &str) -> Result<Option<Date>, DatePickerError> {
        if text.is_empty() {
            return Ok(None);
        }
        match (self.parse)(text, self.today) {
            Some(day) if (self.allows)(day) => Ok(Some(day)),
            Some(_) => Err(DatePickerError::OutOfBounds),
            None => Err(DatePickerError::InvalidInput),
        }
    }
}

impl DatePickerState {
    /// The state of a picker with an empty field and its popup shut.
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| InputState::new(window, cx));
        let subscription =
            cx.subscribe_in(
                &input,
                window,
                |state, input, event, window, cx| match event {
                    // Enter takes what was typed. With the calendar shut it
                    // opens it on that date; with it open it closes it. Fluent's
                    // does the same: `validateTextInput` then the popup, or
                    // `dismissDatePickerPopup`, which validates too.
                    InputEvent::PressEnter { .. } => {
                        if input.read(cx).is_composing() {
                            return;
                        }
                        state.commit(window, cx);
                        if state.open {
                            state.set_open(false, cx);
                        } else {
                            state.open_calendar(window, cx);
                        }
                    }
                    InputEvent::Change => state.typed(window, cx),
                    // Focus left the field. A picker that was drawn since has
                    // taken the text already, in its render; this is for one
                    // that was not, whose view closed with focus in the field.
                    InputEvent::Blur if state.dirty => state.commit(window, cx),
                    _ => {}
                },
            );
        let container_focus = cx.focus_handle().tab_stop(false);
        let focus_out = cx.on_focus_out(&container_focus, window, |state, _, window, cx| {
            let in_child_popup = state
                .focus_entry
                .is_some_and(|id| PopupFocusStack::is_focus_in_child_popup(id, window, cx));
            if state.open && !in_child_popup {
                state.set_open(false, cx);
                if let Some(entry_id) = state.focus_entry.take() {
                    PopupFocusStack::mark_closed(window, entry_id, cx);
                }
            }
        });
        Self {
            input,
            open: false,
            opening: 0,
            was_open: false,
            popup_scope: cx.focus_handle(),
            focus_entry: None,
            shown: None,
            trigger: None,
            trigger_hitbox: Rc::default(),
            dirty: false,
            left: None,
            focus_calendar: false,
            config: None,
            container_focus,
            had_focus_while_open: false,
            _subscription: subscription,
            _focus_out: focus_out,
        }
    }

    /// Whether the popup is open.
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Opens or closes the popup. Opened this way, the keyboard stays in
    /// the field.
    pub fn set_open(&mut self, open: bool, cx: &mut Context<Self>) {
        if self.open != open {
            self.open = open;
            if open {
                self.opening = self.opening.wrapping_add(1);
            }
            self.focus_calendar = false;
            cx.notify();
        }
    }

    /// The field's editor.
    pub fn input(&self) -> &Entity<InputState> {
        &self.input
    }

    /// Opens the popup and gives the calendar the keyboard.
    fn open_calendar(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.set_open(true, cx);
        self.focus_calendar = true;
    }

    /// Someone changed the field's text: the calendar closes, as Fluent's
    /// does when its text changes, and the caller that listens is told what
    /// the text reads as.
    fn typed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.dirty = true;
        self.left = None;
        self.set_open(false, cx);
        let Some(config) = self.config.clone() else {
            return;
        };
        let Some(on_input) = &config.on_input else {
            return;
        };
        let text = self.input.read(cx).value();
        let text = text.trim();
        let input = DatePickerInput {
            text: SharedString::from(text.to_owned()),
            date: config.read(text),
        };
        on_input(&input, window, cx);
    }

    /// Takes the field's text as the value: nothing for no text, the date
    /// it reads as when that date may be chosen. Text that is not such a
    /// date is put back to the value's, and the caller told why.
    ///
    /// The picker does this itself on Enter and when the focus leaves the
    /// field. A caller does it when it is about to read the value while the
    /// focus is still in the field: a command run from the keyboard, or a
    /// press whose handler runs before the frame in which the picker hears
    /// the focus has left. What is taken is reported through `on_change`
    /// and `on_error` as it always is, so call this where the view those
    /// update is not being updated.
    pub fn commit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(config) = self.config.clone() else {
            return;
        };
        let text = self.input.read(cx).value();
        self.take(&text, &config, window, cx);
    }

    /// Takes `text` as the value, by what `config` says a date is and to
    /// the handlers it holds.
    fn take(&mut self, text: &str, config: &Config, window: &mut Window, cx: &mut Context<Self>) {
        self.dirty = false;
        self.left = None;
        if !config.text_input {
            return;
        }
        let text = text.trim();

        let shown = config.value.map(|value| (config.format)(value));
        if shown.as_deref() == Some(text) {
            return;
        }
        match config.read(text) {
            Ok(None) => {
                if config.value.is_some()
                    && let Some(on_change) = &config.on_change
                {
                    on_change(&None, window, cx);
                }
            }
            Ok(Some(day)) => {
                // Written back in the picker's own format.
                self.write(Some(day), &config.format, window, cx);
                if config.value != Some(day)
                    && let Some(on_change) = &config.on_change
                {
                    on_change(&Some(day), window, cx);
                }
            }
            Err(error) => {
                self.write(config.value, &config.format, window, cx);
                if let Some(on_error) = &config.on_error {
                    on_error(&error, window, cx);
                }
            }
        }
        cx.notify();
    }

    /// Writes `value` into the field.
    fn write(
        &mut self,
        value: Option<Date>,
        format: &Format,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let text = value.map(|value| format(value)).unwrap_or_default();
        self.input
            .update(cx, |input, cx| input.set_value(text.clone(), window, cx));
        self.shown = Some((value, text));
        self.dirty = false;
    }
}

/// The handle that focuses the field.
impl Focusable for DatePickerState {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.input.read(cx).focus_handle(cx)
    }
}

/// A Fluent 2 date picker.
///
/// The value is the caller's: the picker shows what it is given and reports
/// a choice through [`on_change`](Self::on_change), as a date chosen in the
/// calendar, a date typed and taken on Enter or on leaving the field, or
/// `None` for a field emptied.
///
/// A width or a maximum width set through [`Styled`] is the field's,
/// narrower or wider than its own (266px at medium), and the calendar opens
/// under the field's start whatever its width. Without one the field is
/// never narrower than its own width, and overflows a narrower parent as
/// Fluent's does.
#[derive(IntoElement)]
#[must_use]
pub struct DatePicker {
    id: ElementId,
    pub(crate) state: Entity<DatePickerState>,
    value: Option<Date>,
    today: Option<Date>,
    min: Option<Date>,
    max: Option<Date>,
    restricted: Vec<Date>,
    first_day_of_week: Weekday,
    first_week_of_year: FirstWeekOfYear,
    week_numbers: bool,
    month_picker: bool,
    month_picker_overlay: bool,
    close_button: bool,
    go_to_today: bool,
    highlight_current_month: bool,
    highlight_selected_month: bool,
    appearance: DatePickerAppearance,
    size: Option<FluentSize>,
    disabled: bool,
    invalid: bool,
    text_input: bool,
    placeholder: Option<SharedString>,
    accessibility_label: Option<SharedString>,
    format: Option<Format>,
    parse: Parse,
    on_change: Option<OnChange>,
    on_error: Option<OnError>,
    on_input: Option<OnInput>,
    style: StyleRefinement,
}

impl DatePicker {
    /// A picker with no date, over the state the caller retains.
    pub fn new(id: impl Into<ElementId>, state: &Entity<DatePickerState>) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            value: None,
            today: None,
            min: None,
            max: None,
            restricted: Vec::new(),
            first_day_of_week: Weekday::Sunday,
            first_week_of_year: FirstWeekOfYear::FirstDay,
            week_numbers: false,
            month_picker: true,
            month_picker_overlay: false,
            close_button: false,
            go_to_today: true,
            highlight_current_month: false,
            highlight_selected_month: false,
            appearance: DatePickerAppearance::default(),
            size: None,
            disabled: false,
            invalid: false,
            text_input: true,
            placeholder: None,
            accessibility_label: None,
            format: None,
            parse: Rc::new(default_parse_date),
            on_change: None,
            on_error: None,
            on_input: None,
            style: StyleRefinement::default(),
        }
    }

    /// The chosen date, or none.
    pub fn value(mut self, value: Option<Date>) -> Self {
        self.value = value;
        self
    }

    /// The date the calendar marks as today and opens on without a value.
    /// Without one it is the date in the system's time zone.
    pub fn today(mut self, today: Date) -> Self {
        self.today = Some(today);
        self
    }

    /// The first date that may be chosen.
    pub fn min_date(mut self, min: Option<Date>) -> Self {
        self.min = min;
        self
    }

    /// The last date that may be chosen.
    pub fn max_date(mut self, max: Option<Date>) -> Self {
        self.max = max;
        self
    }

    /// Dates within the bounds that may not be chosen.
    pub fn restricted_dates(mut self, dates: impl IntoIterator<Item = Date>) -> Self {
        self.restricted = dates.into_iter().collect();
        self
    }

    /// The day the calendar's weeks start on. Sunday by default, as Fluent's.
    pub fn first_day_of_week(mut self, day: Weekday) -> Self {
        self.first_day_of_week = day;
        self
    }

    /// Which week is the year's first, for the week numbers.
    pub fn first_week_of_year(mut self, rule: FirstWeekOfYear) -> Self {
        self.first_week_of_year = rule;
        self
    }

    /// Shows the weeks' numbers in the calendar.
    pub fn show_week_numbers(mut self, show: bool) -> Self {
        self.week_numbers = show;
        self
    }

    /// Shows the month picker beside the days. On by default.
    pub fn month_picker(mut self, show: bool) -> Self {
        self.month_picker = show;
        self
    }

    /// Opens the month picker over the days, from the month and year.
    pub fn month_picker_overlay(mut self, overlay: bool) -> Self {
        self.month_picker_overlay = overlay;
        self
    }

    /// Shows a button that closes the calendar.
    pub fn show_close_button(mut self, show: bool) -> Self {
        self.close_button = show;
        self
    }

    /// Shows "Go to today". On by default.
    pub fn show_go_to_today(mut self, show: bool) -> Self {
        self.go_to_today = show;
        self
    }

    /// Marks today's month in the month picker.
    pub fn highlight_current_month(mut self, highlight: bool) -> Self {
        self.highlight_current_month = highlight;
        self
    }

    /// Marks the chosen month in the month picker.
    pub fn highlight_selected_month(mut self, highlight: bool) -> Self {
        self.highlight_selected_month = highlight;
        self
    }

    /// Sets how the field is drawn.
    pub fn with_appearance(mut self, appearance: DatePickerAppearance) -> Self {
        self.appearance = appearance;
        self
    }

    /// How the field is drawn.
    pub fn appearance(&self) -> DatePickerAppearance {
        self.appearance
    }

    /// Shows the picker without letting a date be typed or chosen.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Whether the picker is disabled.
    pub fn is_disabled(&self) -> bool {
        self.disabled
    }

    /// Marks the value as failing validation, which the field's strokes
    /// show; the message belongs to the surrounding field. See
    /// [`Input::invalid`](crate::Input::invalid).
    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }

    /// Whether the value is marked as failing validation.
    pub fn is_invalid(&self) -> bool {
        self.invalid
    }

    /// Whether a date can be typed. On by default; off, the field only opens
    /// the calendar, as Fluent's `allowTextInput={false}`.
    pub fn allow_text_input(mut self, allow: bool) -> Self {
        self.text_input = allow;
        self
    }

    /// What the field shows while it is empty.
    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = Some(placeholder.into());
        self
    }

    /// The name assistive technology is told, for a field without a visible
    /// label beside it.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// How a date is written into the field. [`default_format_date`] by
    /// default: "21 May 2025".
    pub fn format_date(mut self, format: impl Fn(Date) -> SharedString + 'static) -> Self {
        self.format = Some(Rc::new(format));
        self
    }

    /// How typed text is read as a date, given today for what the text
    /// leaves out. [`default_parse_date`] by default.
    pub fn parse_date(mut self, parse: impl Fn(&str, Date) -> Option<Date> + 'static) -> Self {
        self.parse = Rc::new(parse);
        self
    }

    /// Called with the new value when one is chosen, typed or cleared:
    /// `None` for a field emptied. The picker does not keep it: give it
    /// back through [`value`](Self::value).
    pub fn on_change(
        mut self,
        handler: impl Fn(&Option<Date>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    /// Called when typed text is not taken, after the field is put back to
    /// the value.
    pub fn on_error(
        mut self,
        handler: impl Fn(&DatePickerError, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_error = Some(Rc::new(handler));
        self
    }

    /// Called each time someone changes the field's text, with the text and
    /// what it would be taken as: a date, no date, or why not.
    ///
    /// Nothing is taken by it: the value changes through
    /// [`on_change`](Self::on_change), on Enter and when focus leaves the
    /// field, as before. This is for a caller that checks a date while it is
    /// typed, or that wants a date that reads as one at once and writes it
    /// to its own value here. It is not called for text the picker writes:
    /// a value from the caller, a day chosen in the calendar.
    pub fn on_input(
        mut self,
        handler: impl Fn(&DatePickerInput, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_input = Some(Rc::new(handler));
        self
    }
}

impl Sizable for DatePicker {
    fn with_size(mut self, size: FluentSize) -> Self {
        self.size = Some(size);
        self
    }
}

impl Styled for DatePicker {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for DatePicker {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let today = self
            .today
            .unwrap_or_else(|| jiff::ZonedDateTime::now().date());
        let state = self.state.clone();
        let input = state.read(cx).input.clone();
        let focus = input.read(cx).focus_handle(cx);

        // What may be chosen, the calendar's rule.
        let allows: Rc<dyn Fn(Date) -> bool> = {
            let (min, max, restricted) = (self.min, self.max, Rc::new(self.restricted.clone()));
            Rc::new(move |day| {
                min.is_none_or(|min| day >= min)
                    && max.is_none_or(|max| day <= max)
                    && !restricted.contains(&day)
            })
        };
        let disabled = self.disabled;
        let text_input = self.text_input;
        let container_focus = state.read(cx).container_focus.clone();
        let value = self.value;

        // Keep the editor in step: its text with the value, unless it is
        // being typed in, and its disabled and read-only flags.
        let text = TextOverrides::current(cx);
        let placeholder = self
            .placeholder
            .unwrap_or_else(|| text.label(Msg::DatePlaceholder, "Select a date..."));
        let format = self.format.unwrap_or_else(|| {
            Rc::new(move |day| text.get(Msg::DateValue(day), || default_format_date(day)))
        });
        let in_child_popup = state
            .read(cx)
            .focus_entry
            .is_some_and(|id| PopupFocusStack::is_focus_in_child_popup(id, window, cx));
        let (open, focus_calendar) = state.update(cx, |state, cx| {
            let focused = focus.is_focused(window);
            let inside = state.container_focus.contains_focused(window, cx) || in_child_popup;
            if state.open && state.had_focus_while_open && !inside {
                state.open = false;
                state.focus_calendar = false;
            }
            // Leaving the field takes what was typed in it. It is taken as
            // the picker stood while it was typed: by now the caller may be
            // showing another record's date in the same picker, with that
            // record's handlers. And it is taken after this frame, so the
            // caller hears of it outside its own render.
            if state.dirty && !focused {
                state.dirty = false;
                state.left = state
                    .config
                    .clone()
                    .map(|config| (config, state.input.read(cx).value()));
                let state = cx.entity();
                window.defer(cx, move |window, cx| {
                    state.update(cx, |state, cx| {
                        // Unless a day was chosen in the calendar since,
                        // which is newer than the text.
                        if let Some((config, text)) = state.left.take() {
                            state.take(&text, &config, window, cx);
                        }
                    });
                });
            }
            state.config = Some(Rc::new(Config {
                value,
                today,
                format: format.clone(),
                parse: self.parse.clone(),
                allows: allows.clone(),
                on_change: self.on_change.clone(),
                on_error: self.on_error.clone(),
                on_input: self.on_input.clone(),
                text_input,
            }));
            // Text someone is typing is left alone until it is taken.
            let typed = state
                .shown
                .as_ref()
                .is_some_and(|(_, written)| state.input.read(cx).value() != *written);
            let changed = state.shown.as_ref().is_none_or(|(shown, written)| {
                *shown != value || value.is_some_and(|day| format(day) != *written)
            });
            // IME reconversion can mark the existing value without changing it.
            if changed && !(focused && (typed || state.input.read(cx).is_composing())) {
                state.write(value, &format, window, cx);
            }
            if disabled && state.open {
                state.open = false;
                state.focus_calendar = false;
            }
            state.had_focus_while_open = state.open && !disabled && inside;
            (state.open && !disabled, state.focus_calendar || !text_input)
        });
        input.update(cx, |input, cx| {
            let presentation = input.presentation();
            if presentation.is_disabled() != disabled {
                input.set_disabled(disabled, cx);
            }
            if presentation.is_readonly() == text_input {
                input.set_readonly(!text_input, cx);
            }
            if *presentation.placeholder() != placeholder {
                input.set_placeholder(placeholder, window, cx);
            }
        });

        // Fluent's trailing slot: the glyph is the size's icon, its box as
        // big, and the field leaves the slot its own padding and gap.
        let size = crate::size::resolve_control_size(self.size, cx);
        let (side_stroke, icon_size, gap, padding_right, icon_color) = {
            let theme = cx.fluent();
            let spacing = &theme.spacing.horizontal;
            let side_stroke = match self.appearance {
                DatePickerAppearance::Underline => px(0.),
                _ => theme.stroke.thin,
            };
            let (icon_size, gap, padding_right) = match size {
                FluentSize::Small => (px(16.), spacing.xxs, spacing.s_nudge),
                FluentSize::Medium => (px(20.), spacing.xxs, spacing.m_nudge),
                FluentSize::Large => (px(24.), spacing.s_nudge, spacing.m),
            };
            let c = &theme.colors;
            let icon_color = if disabled {
                c.neutral_foreground_disabled
            } else {
                c.neutral_foreground_3
            };
            (side_stroke, icon_size, gap, padding_right, icon_color)
        };
        let weak_state = state.downgrade();
        let toggle = {
            let state = weak_state.clone();
            let focus = focus.clone();
            move |from_icon: bool, window: &mut Window, cx: &mut App| {
                if disabled {
                    return;
                }
                let Some(strong) = state.upgrade() else {
                    return;
                };
                let open = strong.read(cx).open;
                // With text input disabled, clicking the field only opens the
                // calendar; clicking the calendar glyph closes it again.
                if open && !text_input && !from_icon {
                    return;
                }
                let entry_id = strong.update(cx, |state, cx| {
                    state.set_open(!open, cx);
                    if open { state.focus_entry.take() } else { None }
                });
                if let Some(entry_id) = entry_id {
                    PopupFocusStack::mark_closed(window, entry_id, cx);
                }
                if !focus.is_focused(window) {
                    focus.focus(window, cx);
                }
            }
        };
        let icon = div()
            .id(part::ICON)
            .test_support()
            .flex_none()
            // The input's own padding after its text, which Fluent keeps.
            .ms(gap, cx)
            .size(icon_size)
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .on_mouse_down(MouseButton::Left, {
                let toggle = toggle.clone();
                move |_, window, cx| {
                    cx.stop_propagation();
                    toggle(true, window, cx);
                }
            })
            .child(
                svg()
                    .path(IconName::CalendarMonth.path())
                    .size(icon_size)
                    .text_color(icon_color),
            );

        // A width the caller gives the picker is the field's, narrower than
        // the field's own included: the text gives way, as in an Input given
        // a width. Without one the field is never narrower than its own
        // width, and overflows a narrower parent as Fluent's does: the
        // reference's popup cases hang from a 266px field in a 250px column.
        let sized = self.style.size.width.is_some() || self.style.max_size.width.is_some();
        let field = Input::new(&input)
            .default_action_on_enter(false)
            .vertical_arrow_passthrough(false)
            .with_appearance(self.appearance.input())
            .with_size(size)
            .invalid(self.invalid)
            .when_some(self.accessibility_label.clone(), |input, label| {
                input.accessibility_label(label)
            })
            .after(icon)
            .when_some(self.style.text.text_align, crate::input::apply_text_align)
            // As wide as the picker when the caller sizes it.
            .flex_grow(1.)
            .when(sized, |field| field.min_w_0())
            .gap(gap)
            .pe(side_stroke + padding_right, cx);

        let had_focus = window.focused(cx);
        let (opened, closed) = state.update(cx, |state, _| {
            let opened = open && !state.was_open;
            let closed = !open && state.was_open;
            state.was_open = open;
            (opened, closed)
        });
        if opened {
            let weak_scope = state.read(cx).popup_scope.downgrade();
            let weak_state = state.downgrade();
            let entry_id = PopupFocusStack::push(
                window,
                had_focus,
                move |handle, window, _| {
                    weak_scope
                        .upgrade()
                        .is_some_and(|scope| scope == *handle || scope.contains(handle, window))
                },
                {
                    let weak = weak_state.clone();
                    move |_| weak.upgrade().is_some()
                },
                move |cx| {
                    weak_state
                        .upgrade()
                        .is_some_and(|state| state.read(cx).open)
                },
                cx,
            );
            state.update(cx, |state, _| {
                state.focus_entry = Some(entry_id);
            });
        }
        if closed {
            let entry_id = state.update(cx, |state, _| state.focus_entry.take());
            if let Some(entry_id) = entry_id {
                PopupFocusStack::restore(window, entry_id, cx);
            }
        }

        let (trigger, trigger_hitbox, popup_scope, painted_opening) = {
            let state = state.read(cx);
            (
                state.trigger,
                state.trigger_hitbox.clone(),
                state.popup_scope.clone(),
                state.opening,
            )
        };
        *trigger_hitbox.borrow_mut() = None;
        let is_live = Rc::new({
            let weak = weak_state.clone();
            move |cx: &App| {
                weak.upgrade().is_some_and(|state| {
                    let state = state.read(cx);
                    state.open && state.opening == painted_opening
                })
            }
        });
        let popup = (open && trigger.is_some()).then(|| {
            let bounds = trigger.unwrap_or_default();
            let calendar = Calendar::new("datepicker-calendar")
                .value(value)
                .today(today)
                .first_day_of_week(self.first_day_of_week)
                .first_week_of_year(self.first_week_of_year)
                .min_date(self.min)
                .max_date(self.max)
                .restricted_dates(self.restricted.clone())
                .show_week_numbers(self.week_numbers)
                .month_picker(self.month_picker)
                .month_picker_overlay(self.month_picker_overlay)
                .show_close_button(self.close_button)
                .show_go_to_today(self.go_to_today)
                .highlight_current_month(self.highlight_current_month)
                .highlight_selected_month(self.highlight_selected_month)
                .autofocus(focus_calendar)
                .when_some(self.accessibility_label.clone(), |calendar, label| {
                    calendar.accessibility_label(label)
                })
                .on_select({
                    let state = weak_state.clone();
                    let is_live = is_live.clone();
                    let focus = focus.clone();
                    let on_change = self.on_change.clone();
                    let format = format.clone();
                    move |chosen: &CalendarSelection, window, cx| {
                        if !is_live(cx) {
                            return;
                        }
                        let day = chosen.date();
                        let Ok(entry_id) = state.update(cx, |state, cx| {
                            state.left = None;
                            state.write(Some(day), &format, window, cx);
                            state.set_open(false, cx);
                            state.focus_entry.take()
                        }) else {
                            return;
                        };
                        focus.focus(window, cx);
                        if let Some(entry_id) = entry_id {
                            PopupFocusStack::mark_closed(window, entry_id, cx);
                        }
                        if value != Some(day)
                            && let Some(on_change) = &on_change
                        {
                            on_change(&Some(day), window, cx);
                        }
                    }
                })
                .on_dismiss({
                    let state = weak_state.clone();
                    let is_live = is_live.clone();
                    let focus = focus.clone();
                    move |_: &(), window, cx| {
                        if !is_live(cx) {
                            return;
                        }
                        let Ok(entry_id) = state.update(cx, |state, cx| {
                            state.set_open(false, cx);
                            state.focus_entry.take()
                        }) else {
                            return;
                        };
                        if let Some(entry_id) = entry_id {
                            PopupFocusStack::restore(window, entry_id, cx);
                        } else {
                            focus.focus(window, cx);
                        }
                    }
                });
            let focus_guard = state.read(cx).focus_entry.map(PopupFocusStack::mount_guard);
            let theme = cx.fluent();
            let c = &theme.colors;
            let surface = div()
                .id(part::POPUP)
                .test_support()
                .relative()
                .occlude()
                .map(crate::row::block_popup_row_keys)
                // In a row of a list or a cell of a grid, Tab from the
                // calendar's last stop goes on from the field.
                .map(|surface| crate::row::focus::Opener::of(&focus).popup(surface, &popup_scope))
                .track_focus(&popup_scope)
                .on_key_down(crate::dialog::block_default_action_bubble)
                .bg(c.neutral_background_1)
                .border(theme.stroke.thin)
                .border_color(c.transparent_stroke)
                .rounded(theme.radius.medium)
                .shadow(theme.shadows.shadow_16.clone())
                .text_color(c.neutral_foreground_1)
                .font_family(theme.font_family.clone())
                .font_features(theme.font_features.clone())
                // A press anywhere outside the popup closes it (a primary press
                // on the field toggles or keeps it; a middle or secondary press
                // on the field closes it and passes through). Primary and
                // middle outside presses are consumed once unless they land in
                // another open popup; a secondary press always passes through
                // so a context menu can open in one press.
                .children(focus_guard)
                .child(crate::menu::light_dismiss_popup(
                    theme.stroke.thin,
                    trigger_hitbox,
                    {
                        let is_live = is_live.clone();
                        move |cx| is_live(cx)
                    },
                    {
                        let weak = weak_state.clone();
                        move |window, cx| {
                            let entry_id = weak
                                .update(cx, |state, cx| {
                                    state.set_open(false, cx);
                                    state.focus_entry.take()
                                })
                                .ok()
                                .flatten();
                            if let Some(entry_id) = entry_id {
                                PopupFocusStack::restore(window, entry_id, cx);
                            }
                        }
                    },
                ))
                .child(div().id(part::CALENDAR).test_support().child(calendar));
            crate::focus::defer_popup(
                POPUP_PRIORITY,
                Positioner::side(bounds)
                    .placement(Placement::Bottom)
                    .align(Align::Start)
                    .occlude()
                    .child(surface),
                window,
                cx,
            )
        });

        let measure = {
            let state = weak_state.clone();
            canvas(
                move |bounds, window, cx| {
                    let hitbox = window.insert_hitbox(bounds, HitboxBehavior::Normal);
                    let follow = state
                        .update(cx, |state, _| {
                            *state.trigger_hitbox.borrow_mut() = Some(hitbox);
                            let changed = state.trigger != Some(bounds);
                            state.trigger = Some(bounds);
                            changed && state.open
                        })
                        .unwrap_or(false);
                    if follow {
                        window.request_animation_frame();
                    }
                },
                |_, _, window, cx| {
                    crate::menu::install_fallback_release_listeners_if_needed(window, cx);
                },
            )
            .absolute()
            .top_0()
            .left_0()
            .size_full()
        };

        div()
            .id(self.id)
            .test_support()
            .track_focus(&container_focus)
            .key_context(CONTEXT)
            .relative()
            .flex_row_dir(cx)
            .on_action({
                let state = weak_state.clone();
                let input = input.clone();
                move |_: &OpenCalendar, window, cx| {
                    if !disabled && !input.read(cx).is_composing() {
                        let _ = state.update(cx, |state, cx| state.open_calendar(window, cx));
                    }
                }
            })
            .on_action({
                let state = weak_state;
                move |_: &CloseCalendar, window, cx| {
                    let Some(strong) = state.upgrade() else {
                        cx.propagate();
                        return;
                    };
                    if strong.read(cx).open {
                        let entry_id = strong.update(cx, |state, cx| {
                            state.set_open(false, cx);
                            state.focus_entry.take()
                        });
                        if let Some(entry_id) = entry_id {
                            PopupFocusStack::restore(window, entry_id, cx);
                        }
                    } else {
                        cx.propagate();
                    }
                }
            })
            .child(
                div()
                    .id(part::TRIGGER)
                    .test_support()
                    .relative()
                    .flex_row_dir(cx)
                    .flex_grow(1.)
                    .when(sized, |trigger| trigger.min_w_0())
                    .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                        toggle(false, window, cx)
                    })
                    .child(field)
                    .child(measure),
            )
            .children(popup)
            .refine_style(&self.style)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::date;

    const TODAY: Date = date(2025, 5, 14);

    #[test]
    fn formats_as_en_gb_medium() {
        assert_eq!(default_format_date(date(2025, 5, 21)), "21 May 2025");
        assert_eq!(default_format_date(date(2025, 9, 1)), "1 Sept 2025");
    }

    #[test]
    fn parses_what_it_formats_and_what_people_type() {
        let may_21 = Some(date(2025, 5, 21));
        for text in [
            "21 May 2025",
            "21 may",
            "May 21, 2025",
            "21/5/2025",
            "21.05.25",
            "2025-05-21",
        ] {
            assert_eq!(default_parse_date(text, TODAY), may_21, "{text}");
        }
        assert_eq!(
            default_parse_date("1 Sept 2025", TODAY),
            Some(date(2025, 9, 1))
        );
        assert_eq!(
            default_parse_date("1 Sep 2025", TODAY),
            Some(date(2025, 9, 1))
        );
        for text in ["", "tomorrow", "31 Feb 2025", "21", "1 2 3 4"] {
            assert_eq!(default_parse_date(text, TODAY), None, "{text}");
        }
    }
}
