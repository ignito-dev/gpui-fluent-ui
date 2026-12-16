//! Application translations for built-in component text.
//!
//! Supply complete messages, including any plural forms or inflection. Returning
//! `None` keeps the English default. Explicit component labels take precedence.
//!
//! ```
//! use fluent_components::{BuiltinText, TextOverrides};
//! use gpui_kit::App;
//!
//! fn install(cx: &mut App) {
//!     TextOverrides::new(|key| Some(match key {
//!         BuiltinText::Close => "Fermer".into(),
//!         BuiltinText::RemoveTag(name) => format!("Retirer {name}").into(),
//!         _ => return None,
//!     })).install(cx);
//! }
//! ```

use std::rc::Rc;

use gpui_kit::{App, Global, SharedString};

use jiff::civil::{Date, Weekday};

/// A complete message requested by a component. Positions are one-based.
/// Short names must fit the calendar's fixed cells. Names and titles are
/// application text and should be preserved when formatting messages.
#[derive(Clone, Copy, Debug)]
#[non_exhaustive]
pub enum BuiltinText<'a> {
    /// Close a dialog, calendar, drawer, find bar or teaching popover.
    Close,
    /// Dismiss a teaching popover, message bar or toast.
    Dismiss,
    /// Name the resize grip for a text field, using its label when supplied.
    ResizeTextarea(Option<&'a str>),
    /// Explain horizontal keyboard resizing.
    ResizeWidth,
    /// Explain vertical keyboard resizing.
    ResizeHeight,
    /// Explain two-axis keyboard resizing.
    ResizeBoth,
    /// Clear the current dropdown or combobox selection.
    ClearSelection,
    /// Return to the current date.
    GoToToday,
    /// Visible weekday abbreviation.
    ShortWeekday(Weekday),
    /// Full spoken weekday name.
    Weekday(Weekday),
    /// Visible day number in a calendar cell.
    DayNumber(Date),
    /// Visible week number at the start of a row.
    WeekNumberText(i64),
    /// Year picker cell and month picker title.
    Year(i16),
    /// Inclusive range of years in a picker heading.
    YearRange(i16, i16),
    /// Spoken name of a week row.
    WeekNumber(i64),
    /// Calendar month heading and spoken name of a month picker item.
    MonthYear(Date),
    /// Abbreviated month in the month picker.
    ShortMonth(Date),
    /// Spoken date of an individual day cell.
    Day(Date),
    /// Spoken summary of the day grid, including the optional caller label.
    CalendarGrid {
        /// Application name for this calendar, if provided.
        label: Option<&'a str>,
        /// A date in the displayed month.
        month: Date,
        /// The chosen date, if any.
        selected: Option<Date>,
        /// Today according to the calendar.
        today: Date,
    },
    /// Button for switching months, with its formatted title.
    ChangeMonth(&'a str),
    /// Button for switching years, with its formatted title.
    ChangeYear(&'a str),
    /// Navigate to the previous month, given the destination date.
    PreviousMonth(Date),
    /// Navigate to the next month, given the destination date.
    NextMonth(Date),
    /// Accessible name of the month grid.
    Months,
    /// Accessible name of the year grid.
    Years,
    /// Show the previous year of months.
    PreviousYear,
    /// Show the next year of months.
    NextYear,
    /// Show the previous page of years.
    PreviousYears,
    /// Show the next page of years.
    NextYears,
    /// Hint in an empty date field.
    DatePlaceholder,
    /// DatePicker field text. For editable fields supply a matching parser.
    DateValue(Date),
    /// Find field name and default search landmark.
    Find,
    /// Hint in the empty find field.
    FindPlaceholder,
    /// Accessible name of the replacement field.
    ReplaceField,
    /// Hint in the empty replacement field.
    ReplacePlaceholder,
    /// Disclosure for the replacement row.
    ToggleReplace,
    /// Group of search options.
    FindOptions,
    /// Case-sensitive search toggle.
    MatchCase,
    /// Whole-word search toggle.
    MatchWholeWord,
    /// Regular expression search toggle.
    UseRegex,
    /// Navigate to the preceding match.
    PreviousMatch,
    /// Navigate to the following match.
    NextMatch,
    /// Replace the selected match.
    Replace,
    /// Replace all matches.
    ReplaceAll,
    /// Visible and announced search result summary.
    FindCount {
        /// One-based current match, if selected.
        position: Option<usize>,
        /// Total matches, including zero.
        total: usize,
    },
    /// Accessible name of the command palette.
    CommandPalette,
    /// Hint in an empty query field.
    CommandPlaceholder,
    /// Accessible name of the query field.
    SearchCommands,
    /// Empty command list message.
    NoMatchingCommands,
    /// Accessible name of the command list.
    Results,
    /// Spoken command count when no item is active.
    ResultCount(usize),
    /// Polite announcement shared by editable lists and the command palette.
    OptionAnnouncement {
        /// Application-supplied name of the active option.
        name: &'a str,
        /// One-based index in the filtered list.
        position: usize,
        /// Number of options in the filtered list.
        count: usize,
        /// Whether the option is selected.
        selected: bool,
        /// Whether the option is disabled.
        disabled: bool,
    },
    /// Number of available suggestions, including zero.
    SuggestionCount(usize),
    /// Default name of an unlabelled time picker.
    Time,
    /// Spoken segment name with the time field's full label.
    TimeHour(&'a str),
    /// Spoken minute segment with the time field's full label.
    TimeMinute(&'a str),
    /// Spoken day period with the time field's full label.
    TimePeriod(&'a str),
    /// Unset time segment.
    EmptyTime,
    /// Short morning marker on a 12-hour clock.
    Am,
    /// Short afternoon marker on a 12-hour clock.
    Pm,
    /// Status while loading font families.
    LoadingFonts,
    /// Status when the font filter has no matches.
    NoMatchingFonts,
    /// Remove the named tag from the selection.
    RemoveTag(&'a str),
    /// Advance the teaching popover.
    Next,
    /// Go back a page in the teaching popover.
    Previous,
    /// Complete the teaching popover.
    Finish,
    /// Spoken name of a teaching popover page.
    Page(usize),
    /// Close the document with the supplied title.
    CloseTab(&'a str),
    /// Scroll the document strip left.
    ScrollTabsLeft,
    /// Scroll the document strip right.
    ScrollTabsRight,
    /// Open a document, with the shortcut if one is assigned.
    NewTab(Option<&'a str>),
    /// Open the menu of all documents.
    AllTabs,
    /// Accessible name of the document tab list.
    DocumentTabs,
    /// Tab state in the menu or in the accessible description.
    TabStatus {
        /// Whether this tab is pinned.
        pinned: bool,
        /// Whether the document has unsaved changes.
        modified: bool,
        /// True for visible menu text, false for the spoken description.
        menu: bool,
    },
}

type Translator = dyn Fn(BuiltinText<'_>) -> Option<SharedString>;

/// A shareable translation callback. The default keeps all English messages.
#[derive(Clone, Default)]
pub struct TextOverrides(Option<Rc<Translator>>);

impl Global for TextOverrides {}

impl TextOverrides {
    /// Resolve only the messages your application replaces.
    pub fn new(translate: impl Fn(BuiltinText<'_>) -> Option<SharedString> + 'static) -> Self {
        Self(Some(Rc::new(translate)))
    }

    /// Replace the application catalogue and refresh all windows. Install a
    /// new callback when the language changes, or the default to reset it.
    pub fn install(self, cx: &mut App) {
        cx.set_global(self);
        cx.refresh_windows();
    }

    pub(crate) fn current(cx: &App) -> Self {
        cx.try_global::<Self>().cloned().unwrap_or_default()
    }

    pub(crate) fn same_catalogue(&self, other: &Self) -> bool {
        match (&self.0, &other.0) {
            (Some(a), Some(b)) => Rc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        }
    }

    pub(crate) fn get(
        &self,
        key: BuiltinText<'_>,
        english: impl FnOnce() -> SharedString,
    ) -> SharedString {
        self.0
            .as_ref()
            .and_then(|translate| translate(key))
            .unwrap_or_else(english)
    }

    pub(crate) fn label(&self, key: BuiltinText<'_>, english: &'static str) -> SharedString {
        self.get(key, || english.into())
    }
}
