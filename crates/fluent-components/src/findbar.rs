//! FindBar: a find and replace bar for documents, messages and other content.
//!
//! The bar searches nothing. Its [`FindState`] keeps the two fields, the
//! toggles, the count the application last gave it and whether the replace
//! row is open; it emits a [`FindEvent`] for each thing the person does, and
//! the application runs the search and answers with
//! [`FindState::set_matches`].
//!
//! Every part is an existing Fluent part: the fields are medium [`Input`]s,
//! every button is a medium [`Button`] sharing the 32px control height, and
//! the floating surface uses Fluent's card elevation and concentric corners.
//! What this file adds is the aligned two-column layout, the in-field count
//! slot, the keys and the events. The numbers are the tokens table of
//! `docs/components/findbar.md`.

use std::cell::Cell;
use std::rc::Rc;

use fluent_assets::IconName;
use fluent_theme::ActiveFluentTheme as _;
use gpui_kit::base::input::{InputEditsEvent, InputEvent, InputState};
use gpui_kit::base::{
    ElementExt as _, LayoutDirection, LogicalStyledExt as _, StyledExt as _, TestSupportExt as _,
};
use gpui_kit::{
    A11ySubtreeBuilder, App, AppContext as _, Bounds, Context, Element, ElementId, Entity,
    EventEmitter, FocusHandle, FontFeatures, GlobalElementId, InspectorElementId,
    InteractiveElement, Interactivity, IntoElement, KeyBinding, LayoutId, ParentElement as _,
    Pixels, RenderOnce, Role, SharedString, StatefulInteractiveElement as _, StyleRefinement,
    Styled, Subscription, Window, accesskit, actions, div, prelude::FluentBuilder as _, px,
};

use crate::icon::{IconSlot, dismiss_icon};
use crate::localization::{BuiltinText as Msg, TextOverrides};
use crate::paint::border_on;
use crate::size::resolve_control_size;
use crate::{
    Button, FluentSize, Icon, Input, Sizable, Text, TextRole, Tooltip, TooltipRelationship,
};

/// The element ids of a find bar's parts, below the bar's own id.
///
/// With `test-support` each part is observed under its id, so a UI test can
/// find the box it was laid out at.
pub mod part {
    /// The first row: the leading slot, the find field (with its count), the
    /// option toggles and the navigation and close buttons.
    pub const FIND_ROW: &str = "find-row";
    /// The chevron that opens and closes the replace row.
    pub const EXPAND_TOGGLE: &str = "expand-toggle";
    /// The leading search icon shown in the chevron's column when replace is
    /// disabled, so the find field stays on the same alignment spine.
    pub const LEADING_ICON: &str = "leading-icon";
    /// The find field's frame.
    pub const FIND_FIELD: &str = "find-field";
    /// The grouped search-option toggles (`Match case`, `Whole word`, `Regex`).
    pub const OPTIONS: &str = "options";
    /// The match case toggle.
    pub const MATCH_CASE: &str = "match-case";
    /// The whole word toggle.
    pub const WHOLE_WORD: &str = "whole-word";
    /// The regular expression toggle.
    pub const REGEX: &str = "regex";
    /// The count, or the message of an invalid pattern, inside the find field:
    /// a polite live region.
    pub const COUNT: &str = "count";
    /// The previous match button.
    pub const PREVIOUS: &str = "previous";
    /// The next match button.
    pub const NEXT: &str = "next";
    /// The close button.
    pub const CLOSE: &str = "close";
    /// The second row, while it is open: the replace field and its buttons.
    pub const REPLACE_ROW: &str = "replace-row";
    /// The replace field's frame.
    pub const REPLACE_FIELD: &str = "replace-field";
    /// The Replace button.
    pub const REPLACE: &str = "replace";
    /// The Replace all button.
    pub const REPLACE_ALL: &str = "replace-all";
}

/// The key context of a find bar, in which its own keys are bound.
pub const CONTEXT: &str = "FluentFindBar";

actions!(
    fluent_find_bar,
    [
        /// Escape: closes the bar.
        CloseFind,
        /// F3 (⌘G on macOS): asks for the next match.
        FindNext,
        /// Shift+F3 (⇧⌘G): asks for the previous match.
        FindPrevious,
        /// Alt+C (⌥⌘C): turns match case on or off.
        ToggleMatchCase,
        /// Alt+W (⌥⌘W): turns whole word on or off.
        ToggleWholeWord,
        /// Alt+R (⌥⌘R): turns the regular expression on or off.
        ToggleRegex,
        /// Opens or closes the replace row, as the chevron does. Not bound:
        /// an application that wants a key for it binds one in [`CONTEXT`].
        ToggleReplace,
    ]
);

pub(crate) fn init(cx: &mut App) {
    let mac = cx.platform_info().is_mac();
    let (next, previous) = if mac {
        ("cmd-g", "cmd-shift-g")
    } else {
        ("f3", "shift-f3")
    };
    cx.bind_keys([
        KeyBinding::new("escape", CloseFind, Some(CONTEXT)),
        KeyBinding::new(next, FindNext, Some(CONTEXT)),
        KeyBinding::new(previous, FindPrevious, Some(CONTEXT)),
    ]);
    bind_toggles(CONTEXT, cx);
}

/// Binds the toggles' keys in `context`: the find bar's, and the find in
/// files panel's, which has the same toggles.
pub(crate) fn bind_toggles(context: &'static str, cx: &mut App) {
    let mac = cx.platform_info().is_mac();
    // Alt and a letter types a character on macOS, so the Mac takes
    // Option and Command together so macOS Option-letter input is not shadowed.
    let (case, word, regex) = if mac {
        ("alt-cmd-c", "alt-cmd-w", "alt-cmd-r")
    } else {
        ("alt-c", "alt-w", "alt-r")
    };
    cx.bind_keys([
        KeyBinding::new(case, ToggleMatchCase, Some(context)),
        KeyBinding::new(word, ToggleWholeWord, Some(context)),
        KeyBinding::new(regex, ToggleRegex, Some(context)),
    ]);
}

// What no token holds.

/// The width of the floating bar at Medium: gives the find and replace fields ~242px
/// (matching an unsized medium Fluent `Input` at 244px) beside the 32px
/// grouped toggles and navigation controls, while fitting inside a 640px
/// minimum window.
const FLOATING_WIDTH: Pixels = px(520.);

/// The width of the floating bar at Small: gives the find and replace fields ~224px
/// beside the 24px grouped toggles and navigation controls (168px trailing column),
/// keeping proportional field width to the Medium floating bar.
const FLOATING_WIDTH_SMALL: Pixels = px(440.);

/// Minimum width reserved for the editable text area inside the find field
/// when a long match count or invalid-pattern message sits in the trailing
/// `after` slot. Leaves room to edit the query while letting the trailing
/// message truncate with an ellipsis inside the remaining field width at both
/// Medium and Small. The trailing column leaves both fields this much before
/// it widens for long Replace and Replace all captions.
const MIN_FIELD_EDITABLE_WIDTH: Pixels = px(72.);

/// Give spare room to the captions first, up to their measured widths,
/// while the fields keep room for editing and a short match count.
const TRAILING_GROW: f32 = 1000.;

/// A toggle of the find bar: how the application should read the text.
///
/// More toggles may be added in later releases, so a `match` on this outside
/// the library needs a wildcard arm.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum FindOption {
    /// Upper and lower case are different letters.
    MatchCase,
    /// A match is a whole word, not part of one.
    WholeWord,
    /// The text is a regular expression.
    Regex,
}

impl FindOption {
    /// Every toggle, in the bar's order.
    pub const ALL: &'static [FindOption] = &[Self::MatchCase, Self::WholeWord, Self::Regex];

    /// The toggle's name, which is its button's name.
    pub fn label(self) -> &'static str {
        match self {
            Self::MatchCase => "Match case",
            Self::WholeWord => "Match whole word",
            Self::Regex => "Use regular expression",
        }
    }

    fn icon(self, selected: bool) -> IconName {
        match (self, selected) {
            (Self::MatchCase, false) => IconName::TextCaseTitle,
            (Self::MatchCase, true) => IconName::TextCaseTitleFilled,
            (Self::WholeWord, false) => IconName::TextWholeWord,
            (Self::WholeWord, true) => IconName::TextWholeWordFilled,
            (Self::Regex, false) => IconName::TextPeriodAsterisk,
            (Self::Regex, true) => IconName::TextPeriodAsteriskFilled,
        }
    }

    fn part(self) -> &'static str {
        match self {
            Self::MatchCase => part::MATCH_CASE,
            Self::WholeWord => part::WHOLE_WORD,
            Self::Regex => part::REGEX,
        }
    }

    pub(crate) fn index(self) -> usize {
        match self {
            Self::MatchCase => 0,
            Self::WholeWord => 1,
            Self::Regex => 2,
        }
    }
}

/// Override individual messages for one bar. Unset fields follow the
/// application's [`TextOverrides`] catalogue, including language changes.
#[derive(Clone, Debug, Default)]
#[non_exhaustive]
pub struct FindBarLabels {
    /// Find field name and default search landmark name.
    pub find: Option<SharedString>,
    /// Hint in the empty find field.
    pub find_placeholder: Option<SharedString>,
    /// Replacement field name.
    pub replace_field: Option<SharedString>,
    /// Hint in the empty replacement field.
    pub replace_placeholder: Option<SharedString>,
    /// Name of the replace row disclosure.
    pub expand: Option<SharedString>,
    /// Name of the options group.
    pub options: Option<SharedString>,
    /// Case sensitivity toggle.
    pub match_case: Option<SharedString>,
    /// Whole word toggle.
    pub whole_word: Option<SharedString>,
    /// Regular expression toggle.
    pub regex: Option<SharedString>,
    /// Previous match button.
    pub previous: Option<SharedString>,
    /// Next match button.
    pub next: Option<SharedString>,
    /// Dismissal button.
    pub close: Option<SharedString>,
    /// Replace button text.
    pub replace: Option<SharedString>,
    /// Replace all button text.
    pub replace_all: Option<SharedString>,
}

/// What the person is looking for: the find field's text and the toggles.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct FindQuery {
    text: SharedString,
    options: [bool; 3],
}

impl FindQuery {
    /// A query for `text` with every toggle off.
    pub fn new(text: impl Into<SharedString>) -> Self {
        Self {
            text: text.into(),
            options: [false; 3],
        }
    }

    /// A query of `text` and the toggles as a state keeps them.
    pub(crate) fn from_parts(text: SharedString, options: [bool; 3]) -> Self {
        Self { text, options }
    }

    /// The same query with a toggle on or off.
    #[must_use]
    pub fn with_option(mut self, option: FindOption, on: bool) -> Self {
        self.options[option.index()] = on;
        self
    }

    /// The find field's text.
    pub fn text(&self) -> &SharedString {
        &self.text
    }

    /// Whether a toggle is on.
    pub fn option(&self, option: FindOption) -> bool {
        self.options[option.index()]
    }

    /// Whether upper and lower case are different letters.
    pub fn match_case(&self) -> bool {
        self.option(FindOption::MatchCase)
    }

    /// Whether a match is a whole word.
    pub fn whole_word(&self) -> bool {
        self.option(FindOption::WholeWord)
    }

    /// Whether the text is a regular expression.
    pub fn regex(&self) -> bool {
        self.option(FindOption::Regex)
    }
}

/// What the person asked to replace: the query, and the replace field's text.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct FindReplace {
    query: FindQuery,
    replacement: SharedString,
}

impl FindReplace {
    /// A replacement of what `query` finds by `replacement`.
    pub fn new(query: FindQuery, replacement: impl Into<SharedString>) -> Self {
        Self {
            query,
            replacement: replacement.into(),
        }
    }

    /// What is to be replaced.
    pub fn query(&self) -> &FindQuery {
        &self.query
    }

    /// The replace field's text.
    pub fn replacement(&self) -> &SharedString {
        &self.replacement
    }
}

/// What the person did in a find bar. The bar changes nothing else itself:
/// the application searches, and gives the bar the count.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum FindEvent {
    /// The find field's text changed, or a toggle was turned on or off.
    QueryChange(FindQuery),
    /// Enter in the find field, the next button, or F3 in the bar.
    Next(FindQuery),
    /// Shift+Enter in the find field, the previous button, or Shift+F3.
    Previous(FindQuery),
    /// A committed edit to the replacement draft, when enabled with
    /// [`FindState::set_replace_draft_events`]. No replacement was requested.
    ReplaceDraftChange(SharedString),
    /// Enter in the replace field, or the Replace button.
    Replace(FindReplace),
    /// The Replace all button.
    ReplaceAll(FindReplace),
    /// The chevron opened (`true`) or closed the replace row.
    ReplaceOpenChange(bool),
    /// Escape in the bar, or the close button.
    Close,
}

/// The count the application last gave the bar.
struct Matches {
    label: Option<SharedString>,
    current: Option<usize>,
    total: usize,
}

/// What a find bar shows and edits, kept by the view the bar is in.
///
/// ```ignore
/// let find = cx.new(|cx| FindState::new(window, cx));
/// cx.subscribe(&find, |this, find, event: &FindEvent, cx| { /* search */ });
/// find.update(cx, |find, cx| find.set_matches(Some(2), 17, cx));
/// ```
pub struct FindState {
    find: Entity<InputState>,
    replace: Entity<InputState>,
    options: [bool; 3],
    matches: Option<Matches>,
    invalid: Option<SharedString>,
    replace_open: bool,
    labels: FindBarLabels,
    catalogue: TextOverrides,
    draft_events: Option<Subscription>,
    _subscriptions: [Subscription; 2],
}

impl EventEmitter<FindEvent> for FindState {}

impl FindState {
    /// Two empty fields, every toggle off, no count, and the replace row
    /// closed.
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let catalogue = TextOverrides::current(cx);
        let find = cx.new(|cx| {
            InputState::new(window, cx).placeholder(catalogue.label(Msg::FindPlaceholder, "Find"))
        });
        let replace = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(catalogue.label(Msg::ReplacePlaceholder, "Replace"))
        });
        let find_events =
            cx.subscribe(
                &find,
                |this: &mut Self, _, event: &InputEvent, cx| match event {
                    InputEvent::Change => {
                        let query = this.query(cx);
                        cx.emit(FindEvent::QueryChange(query));
                    }
                    InputEvent::PressEnter { shift, .. } if !this.find.read(cx).is_composing() => {
                        let query = this.query(cx);
                        cx.emit(if *shift {
                            FindEvent::Previous(query)
                        } else {
                            FindEvent::Next(query)
                        });
                    }
                    _ => {}
                },
            );
        let replace_events =
            cx.subscribe(&replace, |this: &mut Self, _, event: &InputEvent, cx| {
                if let InputEvent::PressEnter { shift: false, .. } = event
                    && !this.replace.read(cx).is_composing()
                {
                    let replace = this.replace_request(cx);
                    cx.emit(FindEvent::Replace(replace));
                }
            });
        Self {
            find,
            replace,
            options: [false; 3],
            matches: None,
            invalid: None,
            replace_open: false,
            labels: FindBarLabels::default(),
            catalogue,
            draft_events: None,
            _subscriptions: [find_events, replace_events],
        }
    }

    /// Updates this bar's labels and placeholders without editing either field.
    pub fn set_labels(
        &mut self,
        labels: FindBarLabels,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.labels = labels;
        self.refresh_labels(window, cx);
        cx.notify();
    }

    fn refresh_labels(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.catalogue = TextOverrides::current(cx);
        for (field, explicit, key, fallback) in [
            (
                &self.find,
                &self.labels.find_placeholder,
                Msg::FindPlaceholder,
                "Find",
            ),
            (
                &self.replace,
                &self.labels.replace_placeholder,
                Msg::ReplacePlaceholder,
                "Replace",
            ),
        ] {
            let hint = explicit
                .clone()
                .unwrap_or_else(|| self.catalogue.label(key, fallback));
            if *field.read(cx).presentation().placeholder() != hint {
                field.update(cx, |input, cx| input.set_placeholder(hint, window, cx));
            }
        }
    }

    /// Opts into [`FindEvent::ReplaceDraftChange`] for committed edits.
    /// IME preedit and restoring text with `InputState::set_value` stay silent.
    pub fn set_replace_draft_events(&mut self, enabled: bool, cx: &mut Context<Self>) {
        if enabled == self.draft_events.is_some() {
            return;
        }
        self.draft_events = enabled.then(|| {
            cx.subscribe(&self.replace, |_, _, event: &InputEditsEvent, cx| {
                // Several edits can already be queued when the subscriber runs.
                if let Some((_, text)) = event.edits().last() {
                    cx.emit(FindEvent::ReplaceDraftChange(text.to_string().into()));
                }
            })
        });
    }

    /// The find field's state, to put text in it: the selection, when the
    /// bar opens.
    pub fn find_input(&self) -> &Entity<InputState> {
        &self.find
    }

    /// The replace field's state.
    pub fn replace_input(&self) -> &Entity<InputState> {
        &self.replace
    }

    /// What the find field and the toggles say now.
    pub fn query(&self, cx: &App) -> FindQuery {
        FindQuery::from_parts(self.find.read(cx).value(), self.options)
    }

    /// The replace field's text.
    pub fn replacement(&self, cx: &App) -> SharedString {
        self.replace.read(cx).value()
    }

    fn replace_request(&self, cx: &App) -> FindReplace {
        FindReplace::new(self.query(cx), self.replacement(cx))
    }

    /// Whether a toggle is on.
    pub fn option(&self, option: FindOption) -> bool {
        self.options[option.index()]
    }

    /// Turns a toggle on or off, without an event: for an application that
    /// restores the toggles it had.
    pub fn set_option(&mut self, option: FindOption, on: bool, cx: &mut Context<Self>) {
        self.options[option.index()] = on;
        cx.notify();
    }

    /// What a press of a toggle does: turns it over and says so.
    fn toggle_option(&mut self, option: FindOption, cx: &mut Context<Self>) {
        self.options[option.index()] = !self.options[option.index()];
        cx.notify();
        let query = self.query(cx);
        cx.emit(FindEvent::QueryChange(query));
    }

    /// Whether the replace row is open.
    pub fn is_replace_open(&self) -> bool {
        self.replace_open
    }

    /// Opens or closes the replace row, without an event: Ctrl+H opens the
    /// bar with it open.
    pub fn set_replace_open(&mut self, open: bool, cx: &mut Context<Self>) {
        self.replace_open = open;
        cx.notify();
    }

    /// What the chevron does: opens or closes the replace row and says so.
    fn toggle_replace(&mut self, cx: &mut Context<Self>) {
        self.replace_open = !self.replace_open;
        cx.notify();
        cx.emit(FindEvent::ReplaceOpenChange(self.replace_open));
    }

    /// Sets the count: `current` is the match the application is on,
    /// counted from 0, and `total` how many there are. `Some(2), 17` shows
    /// "3 of 17"; `None, 17` shows "17 results"; a total of 0 "No results".
    pub fn set_matches(&mut self, current: Option<usize>, total: usize, cx: &mut Context<Self>) {
        self.matches = Some(Matches {
            current,
            total,
            label: None,
        });
        cx.notify();
    }

    /// Supplies the visible and announced count for this result. The numeric
    /// total still controls navigation. The next `set_matches` resets the text.
    pub fn set_matches_with_label(
        &mut self,
        current: Option<usize>,
        total: usize,
        label: impl Into<SharedString>,
        cx: &mut Context<Self>,
    ) {
        self.matches = Some(Matches {
            current,
            total,
            label: Some(label.into()),
        });
        cx.notify();
    }

    /// Shows no count, as before the first search.
    pub fn clear_matches(&mut self, cx: &mut Context<Self>) {
        self.matches = None;
        cx.notify();
    }

    /// The count as the bar shows it, if it shows one.
    pub fn count_label(&self) -> Option<SharedString> {
        let matches = self.matches.as_ref()?;
        if let Some(label) = &matches.label {
            return Some(label.clone());
        }
        let total = matches.total;
        let position = matches
            .current
            .filter(|_| total > 0)
            .map(|at| at.min(total - 1) + 1);
        Some(self.catalogue.get(Msg::FindCount { position, total }, || {
            match (position, total) {
                (_, 0) => "No results".into(),
                (Some(at), _) => format!("{at} of {total}").into(),
                (None, 1) => "1 result".into(),
                (None, _) => format!("{total} results").into(),
            }
        }))
    }

    /// Whether the application has said there is nothing to step through.
    fn has_no_matches(&self) -> bool {
        self.matches
            .as_ref()
            .is_some_and(|matches| matches.total == 0)
    }

    /// Marks the find field invalid and shows `message` in the count's
    /// place, or with `None` takes the mark away: a regular expression that
    /// does not parse.
    pub fn set_invalid(&mut self, message: Option<SharedString>, cx: &mut Context<Self>) {
        self.invalid = message;
        cx.notify();
    }

    /// The message of an invalid pattern, if the field is marked invalid.
    pub fn invalid(&self) -> Option<&SharedString> {
        self.invalid.as_ref()
    }

    /// Focuses the find field and selects its text: what opening the bar
    /// does.
    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        self.find.update(cx, |find, cx| {
            find.focus(window, cx);
            find.select_all(window, cx);
        });
    }

    /// What the person asked for, with the state as it is now.
    fn request(&mut self, request: Request, cx: &mut Context<Self>) {
        let event = match request {
            Request::Next => FindEvent::Next(self.query(cx)),
            Request::Previous => FindEvent::Previous(self.query(cx)),
            Request::Replace => FindEvent::Replace(self.replace_request(cx)),
            Request::ReplaceAll => FindEvent::ReplaceAll(self.replace_request(cx)),
            Request::Close => FindEvent::Close,
        };
        cx.emit(event);
    }
}

/// A button's or a key's request of the application.
#[derive(Clone, Copy)]
enum Request {
    Next,
    Previous,
    Replace,
    ReplaceAll,
    Close,
}

/// A Fluent find and replace bar over the caller's [`FindState`].
///
/// ```ignore
/// div()
///     .relative()
///     .child(editor)
///     .child(div().absolute().top_2().right_2().child(FindBar::new("find", &self.find)))
/// ```
///
/// It floats as a card by default; [`docked`](Self::docked) makes it a strip
/// above the text. The application places it: a floating bar at the top end
/// of the text, 8px in from its edges.
#[derive(IntoElement)]
#[must_use]
pub struct FindBar {
    id: ElementId,
    state: Entity<FindState>,
    docked: bool,
    replaceable: bool,
    options: [bool; 3],
    size: Option<FluentSize>,
    return_focus: Option<FocusHandle>,
    accessibility_label: Option<SharedString>,
    tooltips: bool,
    style: StyleRefinement,
}

impl FindBar {
    /// A floating bar with every toggle and a replace row.
    pub fn new(id: impl Into<ElementId>, state: &Entity<FindState>) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            docked: false,
            replaceable: true,
            options: [true; 3],
            size: None,
            return_focus: None,
            accessibility_label: None,
            tooltips: false,
            style: StyleRefinement::default(),
        }
    }

    /// Makes the bar a strip the width of the editor, above it, in place of
    /// the floating card.
    pub fn docked(mut self, docked: bool) -> Self {
        self.docked = docked;
        self
    }

    /// Whether the bar is a strip above the editor.
    pub fn is_docked(&self) -> bool {
        self.docked
    }

    /// Whether the bar has the chevron and the replace row. It does unless
    /// set to `false`, for text that cannot be changed.
    pub fn replaceable(mut self, replaceable: bool) -> Self {
        self.replaceable = replaceable;
        self
    }

    /// Whether the bar can replace.
    pub fn is_replaceable(&self) -> bool {
        self.replaceable
    }

    /// Shows only these toggles, in the bar's order. All three are shown
    /// unless set: leave out what the application's search cannot do.
    pub fn options(mut self, options: impl IntoIterator<Item = FindOption>) -> Self {
        self.options = [false; 3];
        for option in options {
            self.options[option.index()] = true;
        }
        self
    }

    /// Whether a toggle is shown.
    pub fn has_option(&self, option: FindOption) -> bool {
        self.options[option.index()]
    }

    /// Where focus goes when the bar closes: the editor's handle. Without
    /// one the application moves it on [`FindEvent::Close`].
    pub fn return_focus(mut self, handle: &FocusHandle) -> Self {
        self.return_focus = Some(handle.clone());
        self
    }

    /// Shows each button’s full name on hover or focus. Off by default.
    pub fn tooltips(mut self, enabled: bool) -> Self {
        self.tooltips = enabled;
        self
    }

    /// Overrides the search landmark name, which defaults to the find field name.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// Explicit size tier set via [`Sizable`], or `None` when the bar follows
    /// [`control_size`](crate::control_size).
    pub fn size(&self) -> Option<FluentSize> {
        self.size
    }
}

impl Sizable for FindBar {
    fn with_size(mut self, size: FluentSize) -> Self {
        self.size = Some(size);
        self
    }
}

impl Styled for FindBar {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// A subtle, icon-only button at `size`: every glyph button of the bar.
fn glyph_button(id: &'static str, icon: IconName, size: FluentSize) -> Button {
    Button::new(id).subtle().with_size(size).icon(icon)
}

/// A toggle's button, on or off: Fluent's subtle icon-only toggle button with
/// the accessible brand-fill selected treatment and the regular/filled Fluent
/// System Icon pair.
fn toggle_button(option: FindOption, on: bool, size: FluentSize) -> Button {
    glyph_button(option.part(), option.icon(on), size)
        .selected(on)
        .selected_accessible(true)
}

/// The chevron that opens and closes a replace row.
fn expand_button(open: bool, rtl: bool, size: FluentSize) -> Button {
    glyph_button(
        part::EXPAND_TOGGLE,
        if open {
            IconName::ChevronDown
        } else if rtl {
            IconName::ChevronLeft
        } else {
            IconName::ChevronRight
        },
        size,
    )
    .expanded(open)
}

/// The leading non-interactive search glyph shown in the chevron's slot when
/// replace is disabled, keeping the find field on the same alignment spine.
pub(crate) fn leading_search_icon(
    slot_edge: Pixels,
    icon: IconSlot,
    color: gpui_kit::Hsla,
) -> impl IntoElement {
    div()
        .id(part::LEADING_ICON)
        .test_support()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(slot_edge)
        .child(Icon::new(IconName::Search).into_svg(icon, color))
}

impl RenderOnce for FindBar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        if !self
            .state
            .read(cx)
            .catalogue
            .same_catalogue(&TextOverrides::current(cx))
        {
            self.state
                .update(cx, |state, cx| state.refresh_labels(window, cx));
        }
        // Which of Replace and Replace all were cut short in the last frame.
        let replace_open = self.replaceable && self.state.read(cx).replace_open;
        let cut = replace_open.then(|| {
            window
                .use_keyed_state((self.id.clone(), "cut-captions"), cx, |_, _| {
                    Rc::new(Cell::new([false; 2]))
                })
                .read(cx)
                .clone()
        });
        let state = self.state.read(cx);
        let labels = &state.labels;
        let label = |explicit: &Option<SharedString>, key, english| {
            explicit
                .clone()
                .unwrap_or_else(|| state.catalogue.label(key, english))
        };
        let find_name = label(&labels.find, Msg::Find, "Find");
        let control = |id: &'static str, text: &SharedString, button: Button| {
            if self.tooltips {
                Tooltip::new((self.id.clone(), id), text.clone())
                    .with_relationship(TooltipRelationship::Label)
                    .trigger(button)
                    .into_any_element()
            } else {
                button.accessibility_label(text.clone()).into_any_element()
            }
        };
        let find_input = state.find.clone();
        let replace_input = state.replace.clone();
        let query_on = state.options;
        let invalid = state.invalid.clone();
        let count = state.count_label();
        let no_matches = state.has_no_matches();

        let theme = cx.fluent();
        let c = &theme.colors;
        // FindBar has Medium (32px controls) and Small (24px controls); Large
        // resolves to Medium as neither Fluent nor WinUI defines a larger tier.
        let effective_size = match resolve_control_size(self.size, cx) {
            FluentSize::Small => FluentSize::Small,
            FluentSize::Medium | FluentSize::Large => FluentSize::Medium,
        };
        let is_small = effective_size == FluentSize::Small;
        let gap_tight = theme.spacing.horizontal.xxs;
        let gap_xs = theme.spacing.horizontal.xs;
        let gap_before_trailing = if is_small {
            theme.spacing.horizontal.s_nudge
        } else {
            theme.spacing.horizontal.s
        };
        let gap_replace_actions = if is_small {
            theme.spacing.horizontal.xs
        } else {
            theme.spacing.horizontal.s
        };
        let gap_row = if is_small {
            theme.spacing.vertical.s_nudge
        } else {
            theme.spacing.vertical.s
        };
        let pad_x = if is_small {
            theme.spacing.horizontal.s_nudge
        } else {
            theme.spacing.horizontal.s
        };
        let pad_y = if is_small {
            theme.spacing.vertical.s_nudge
        } else {
            theme.spacing.vertical.s
        };
        let floating_width = if is_small {
            FLOATING_WIDTH_SMALL
        } else {
            FLOATING_WIDTH
        };
        let floating_radius = if is_small {
            theme.radius.large
        } else {
            theme.radius.xlarge
        };
        let row_height = effective_size.control_height();
        let button_edge = effective_size.control_height();
        let separator_height = if is_small {
            theme.spacing.vertical.l
        } else {
            FluentSize::Medium.icon_size()
        };
        let separator_width = gap_xs * 2. + theme.stroke.thin;

        // What a button asks of the application, and focus back to the
        // target after a close.
        let ask = |request: Request| {
            let state = self.state.clone();
            let return_focus = self.return_focus.clone();
            move |window: &mut Window, cx: &mut App| {
                state.update(cx, |state, cx| state.request(request, cx));
                if let (Request::Close, Some(handle)) = (request, &return_focus) {
                    window.focus(handle, cx);
                }
            }
        };
        let on_press = |request: Request| {
            let ask = ask(request);
            move |_: &gpui_kit::ClickEvent, window: &mut Window, cx: &mut App| ask(window, cx)
        };
        let toggle = |option: FindOption| {
            let state = self.state.clone();
            move |_: &mut Window, cx: &mut App| {
                state.update(cx, |state, cx| state.toggle_option(option, cx));
            }
        };

        let rtl = LayoutDirection::global(cx).is_rtl();
        let leading = if self.replaceable {
            let state = self.state.clone();
            control(
                part::EXPAND_TOGGLE,
                &label(&labels.expand, Msg::ToggleReplace, "Replace"),
                expand_button(replace_open, rtl, effective_size).on_click(move |_, _, cx| {
                    state.update(cx, |state, cx| state.toggle_replace(cx))
                }),
            )
        } else {
            leading_search_icon(
                button_edge,
                // The find bar's own glyph is 20px at every size.
                IconSlot::at(FluentSize::Medium.icon_size(), effective_size, cx),
                c.neutral_foreground_3,
            )
            .into_any_element()
        };

        let enabled_options: Vec<FindOption> = FindOption::ALL
            .iter()
            .copied()
            .filter(|option| self.options[option.index()])
            .collect();
        let option_count = enabled_options.len();

        let options_group = (!enabled_options.is_empty()).then(|| {
            let buttons = enabled_options.into_iter().map(|option| {
                let on_toggle = toggle(option);
                let (explicit, key) = match option {
                    FindOption::MatchCase => (&labels.match_case, Msg::MatchCase),
                    FindOption::WholeWord => (&labels.whole_word, Msg::MatchWholeWord),
                    FindOption::Regex => (&labels.regex, Msg::UseRegex),
                };
                control(
                    option.part(),
                    &label(explicit, key, option.label()),
                    toggle_button(option, query_on[option.index()], effective_size)
                        .on_click(move |_, window, cx| on_toggle(window, cx)),
                )
            });
            div()
                .id(part::OPTIONS)
                .test_support()
                .role(Role::Group)
                .aria_label(label(&labels.options, Msg::FindOptions, "Search options"))
                .flex_row_dir(cx)
                .flex_none()
                .items_center()
                .gap(gap_tight)
                .children(buttons)
        });

        let separator = || {
            div().flex_none().px(gap_xs).flex().items_center().child(
                div()
                    .w(theme.stroke.thin)
                    .h(separator_height)
                    .bg(c.neutral_stroke_2),
            )
        };

        // Tabular figures keep the match count's digits steady as the user
        // steps through matches.
        let mut figures = theme.font_features.0.as_ref().clone();
        figures.push(("tnum".into(), 1));
        let figures = FontFeatures(figures.into());

        // The count, or what is wrong with the pattern, inside the find
        // field's trailing slot as one polite live region: the field's outer
        // width stays fixed so neighbours never shift from row to row, and a
        // long message truncates visibly with an ellipsis while `PoliteStatus`
        // keeps the full text for assistive technology.
        let status = invalid.clone().or(count.clone()).map(|said| {
            let text = Text::new(said.clone())
                .presentational(true)
                .with_role(TextRole::Caption1)
                .wrap(false)
                .truncate()
                .min_w_0()
                .flex_shrink(1.)
                .font_features(figures)
                .map(|text| {
                    if invalid.is_some() {
                        text.danger()
                    } else {
                        text.with_color(c.neutral_foreground_3)
                    }
                });
            PoliteStatus::new(
                div()
                    .id(part::COUNT)
                    .flex()
                    .flex_initial()
                    .min_w_0()
                    .overflow_hidden()
                    .child(text),
                said,
            )
            .test_support()
        });

        // Width of the trailing command column on Row 1, derived strictly from
        // the medium button height, tight group gaps and separators. When
        // replace is open, Row 2 uses the same trailing width so the find and
        // replace fields align at both start and end.
        let options_width = if option_count > 0 {
            button_edge * option_count as f32
                + gap_tight * (option_count - 1) as f32
                + separator_width
        } else {
            px(0.)
        };
        let nav_and_close_width = button_edge * 2. + gap_tight + separator_width + button_edge;
        let full_row1_trailing =
            button_edge * 3. + gap_tight * 2. + separator_width + nav_and_close_width;
        let row1_natural = options_width + nav_and_close_width;
        let trailing_width = if replace_open {
            row1_natural.max(full_row1_trailing)
        } else {
            row1_natural
        };

        // Replace and Replace all share the column equally while both captions
        // fit in half of it. Otherwise each starts from the width its own
        // caption needs, and the column widens on both rows if they need more
        // than it has.
        let caption_padding = if is_small {
            theme.spacing.horizontal.s_nudge
        } else {
            theme.spacing.horizontal.m
        };
        let actions = cut.map(|cut| {
            let captions = [
                label(&labels.replace, Msg::Replace, "Replace"),
                label(&labels.replace_all, Msg::ReplaceAll, "Replace all"),
            ]
            .map(|text| {
                // These buttons always draw a single line.
                if text.contains(['\r', '\n']) {
                    text.replace("\r\n", " ").replace(['\r', '\n'], " ").into()
                } else {
                    text
                }
            });
            let widths = captions.each_ref().map(|caption| {
                crate::button::fitted_width(caption, effective_size, caption_padding, window, cx)
            });
            (captions, widths, cut)
        });
        let widest_trailing = actions.as_ref().map_or(trailing_width, |(_, widths, _)| {
            trailing_width.max(widths[0] + window.pixel_snap(gap_replace_actions) + widths[1])
        });
        // Both rows lay out their field and their column with these, so the
        // fields' edges line up at every width of the bar.
        // Leave five em for a short count such as "3 of 12". Budget it
        // before a search too, so the controls stay put as matches arrive.
        let count_width = theme.typography.caption_1.size * 5.;
        let field_width =
            Input::frame_width_for(MIN_FIELD_EDITABLE_WIDTH, effective_size, theme) + count_width;
        let trailing_column = || {
            div()
                .flex_basis(trailing_width)
                .flex_grow(TRAILING_GROW)
                .flex_shrink(0.)
                .min_w_0()
                .max_w(widest_trailing)
                .ms(gap_before_trailing, cx)
        };

        let find_field = Input::new(&find_input)
            .default_action_on_enter(false)
            .vertical_arrow_passthrough(false)
            .id(part::FIND_FIELD)
            .with_size(effective_size)
            .invalid(invalid.is_some())
            .accessibility_label(find_name.clone())
            .field_min_width(MIN_FIELD_EDITABLE_WIDTH)
            .after_shrink(true)
            .when_some(status, |input, status| input.after(status))
            .when_some(self.style.text.text_align, crate::input::apply_text_align)
            .flex_grow_1()
            .flex_shrink_1()
            .flex_basis(field_width)
            .min_w_0();

        let nav_group = div()
            .flex_row_dir(cx)
            .flex_none()
            .items_center()
            .gap(gap_tight)
            .child(control(
                part::PREVIOUS,
                &label(&labels.previous, Msg::PreviousMatch, "Previous match"),
                glyph_button(part::PREVIOUS, IconName::ArrowUp, effective_size)
                    .disabled_focusable(no_matches)
                    .on_click(on_press(Request::Previous)),
            ))
            .child(control(
                part::NEXT,
                &label(&labels.next, Msg::NextMatch, "Next match"),
                glyph_button(part::NEXT, IconName::ArrowDown, effective_size)
                    .disabled_focusable(no_matches)
                    .on_click(on_press(Request::Next)),
            ));

        let trailing_controls = div()
            .flex_row_dir(cx)
            .items_center()
            .justify_flex_end()
            .w_full()
            .when_some(options_group, |row, group| {
                row.child(group).child(separator())
            })
            .child(nav_group)
            .child(separator())
            .child(control(
                part::CLOSE,
                &label(&labels.close, Msg::Close, "Close"),
                glyph_button(
                    part::CLOSE,
                    dismiss_icon(IconName::Dismiss, effective_size, cx),
                    effective_size,
                )
                .on_click(on_press(Request::Close)),
            ));

        let find_row = div()
            .id(part::FIND_ROW)
            .test_support()
            .flex_row_dir(cx)
            .items_center()
            .h(row_height)
            .child(div().flex_none().me(gap_xs, cx).child(leading))
            .child(find_field)
            .child(trailing_column().child(trailing_controls));

        let replace_row = actions.map(|(captions, caption_widths, cut)| {
            let half = (trailing_width - gap_replace_actions) / 2.;
            let action_widths = if caption_widths.iter().all(|width| *width <= half) {
                [half; 2]
            } else {
                caption_widths
            };
            let [replace, replace_all] = captions;
            let actions = [
                (part::REPLACE, replace, Request::Replace),
                (part::REPLACE_ALL, replace_all, Request::ReplaceAll),
            ];
            let buttons = actions
                .into_iter()
                .enumerate()
                .map(|(index, (id, text, request))| {
                    let button = Button::new(id)
                        .with_size(effective_size)
                        .with_min_width(px(0.))
                        .px(caption_padding)
                        .label(text.clone())
                        .disabled_focusable(no_matches)
                        .flex_1()
                        .on_click(on_press(request));
                    // A caption that had to be cut short is shown whole in a
                    // tooltip. The tooltip is there, held hidden, for one
                    // that was not, so the button keeps its focus as the bar
                    // is resized.
                    let tooltip = Tooltip::new((self.id.clone(), id), text)
                        .with_relationship(TooltipRelationship::Label)
                        .when(!self.tooltips && !cut.get()[index], |tooltip| {
                            tooltip.visible(false)
                        })
                        .trigger(button);
                    let cut = cut.clone();
                    let needed = caption_widths[index];
                    div()
                        .relative()
                        .flex_basis(action_widths[index])
                        .flex_grow_1()
                        .flex_shrink_1()
                        .min_w_0()
                        .on_prepaint(move |bounds, window, _| {
                            let is_cut =
                                window.pixel_snap(bounds.size.width) < window.pixel_snap(needed);
                            let mut now = cut.get();
                            if std::mem::replace(&mut now[index], is_cut) != is_cut {
                                cut.set(now);
                                window.request_animation_frame();
                            }
                        })
                        .child(tooltip)
                });
            let replace_actions = div()
                .flex_row_dir(cx)
                .items_center()
                .gap(gap_replace_actions)
                .w_full()
                .children(buttons);
            div()
                .id(part::REPLACE_ROW)
                .test_support()
                .flex_row_dir(cx)
                .items_center()
                .h(row_height)
                // Under the chevron.
                .child(div().flex_none().w(button_edge).me(gap_xs, cx))
                .child(
                    Input::new(&replace_input)
                        .default_action_on_enter(false)
                        .vertical_arrow_passthrough(false)
                        .id(part::REPLACE_FIELD)
                        .with_size(effective_size)
                        .accessibility_label(label(
                            &labels.replace_field,
                            Msg::ReplaceField,
                            "Replace",
                        ))
                        .when_some(self.style.text.text_align, crate::input::apply_text_align)
                        .flex_grow_1()
                        .flex_shrink_1()
                        .flex_basis(field_width)
                        .min_w_0(),
                )
                .child(trailing_column().child(replace_actions))
        });

        let fill = c.neutral_background_1;
        let close = ask(Request::Close);
        let next = ask(Request::Next);
        let previous = ask(Request::Previous);
        let toggle_replace = {
            let state = self.state.clone();
            let replaceable = self.replaceable;
            move |_: &ToggleReplace, _: &mut Window, cx: &mut App| {
                if replaceable {
                    state.update(cx, |state, cx| state.toggle_replace(cx));
                }
            }
        };
        let option_action = |option: FindOption, shown: bool| {
            let on_toggle = toggle(option);
            move |window: &mut Window, cx: &mut App| {
                if shown {
                    on_toggle(window, cx);
                }
            }
        };
        let match_case = option_action(FindOption::MatchCase, self.options[0]);
        let whole_word = option_action(FindOption::WholeWord, self.options[1]);
        let regex = option_action(FindOption::Regex, self.options[2]);

        div()
            .id(self.id)
            .test_support()
            .key_context(CONTEXT)
            .role(Role::Search)
            .aria_label(self.accessibility_label.unwrap_or(find_name))
            .on_action(move |_: &CloseFind, window, cx| close(window, cx))
            .on_action(move |_: &FindNext, window, cx| next(window, cx))
            .on_action(move |_: &FindPrevious, window, cx| previous(window, cx))
            .on_action(move |_: &ToggleMatchCase, window, cx| match_case(window, cx))
            .on_action(move |_: &ToggleWholeWord, window, cx| whole_word(window, cx))
            .on_action(move |_: &ToggleRegex, window, cx| regex(window, cx))
            .on_action(toggle_replace)
            .flex()
            .flex_col()
            .gap(gap_row)
            .px(pad_x)
            .py(pad_y)
            .bg(fill)
            .text_color(c.neutral_foreground_1)
            .map(|bar| {
                if self.docked {
                    // A strip above the content: full width, and a divider
                    // between it and the content.
                    bar.w_full()
                        .border_b(theme.stroke.thin)
                        .border_color(c.neutral_stroke_2)
                } else {
                    // Floating Fluent card: concentric corners over 4px inner
                    // controls, a 1px neutralStroke2 outline (visible in light,
                    // dark and high contrast), and shadow16 elevation.
                    bar.w(floating_width)
                        .max_w_full()
                        .rounded(floating_radius)
                        .border(theme.stroke.thin)
                        .border_color(border_on(fill, c.neutral_stroke_2))
                        .shadow(theme.shadows.shadow_16.clone())
                }
            })
            .child(find_row)
            .children(replace_row)
            .refine_style(&self.style)
    }
}

/// Wraps an element as a polite status live region (`Role::Status` with
/// `accesskit::Live::Polite`), keeping its exact layout box and test-support
/// observation while setting both `label` and `value` so every platform's
/// screen reader announces updates.
pub(crate) struct PoliteStatus<E> {
    inner: E,
    text: SharedString,
}

impl<E> PoliteStatus<E> {
    pub(crate) fn new(inner: E, text: impl Into<SharedString>) -> Self {
        Self {
            inner,
            text: text.into(),
        }
    }
}

impl<E: InteractiveElement> InteractiveElement for PoliteStatus<E> {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.inner.interactivity()
    }
}

impl<E: Styled> Styled for PoliteStatus<E> {
    fn style(&mut self) -> &mut StyleRefinement {
        self.inner.style()
    }
}

impl<E: Element> Element for PoliteStatus<E> {
    type RequestLayoutState = E::RequestLayoutState;
    type PrepaintState = E::PrepaintState;

    fn id(&self) -> Option<ElementId> {
        self.inner.id()
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        self.inner.source_location()
    }

    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        self.inner.request_layout(id, inspector, window, cx)
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        self.inner
            .prepaint(id, inspector, bounds, layout, window, cx)
    }

    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        layout: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.inner
            .paint(id, inspector, bounds, layout, prepaint, window, cx)
    }

    fn a11y_role(&self) -> Option<Role> {
        Some(Role::Status)
    }

    fn write_a11y_info(&self, node: &mut accesskit::Node) {
        self.inner.write_a11y_info(node);
        node.set_live(accesskit::Live::Polite);
        if !self.text.is_empty() {
            node.set_label(self.text.to_string());
            node.set_value(self.text.to_string());
        }
    }

    fn a11y_synthetic_children(
        &mut self,
        prepaint: &mut Self::PrepaintState,
        builder: &mut A11ySubtreeBuilder,
    ) {
        self.inner.a11y_synthetic_children(prepaint, builder);
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::{Element, InteractiveElement as _, Role, accesskit, div};

    use super::PoliteStatus;

    #[test]
    fn polite_status_sets_role_live_label_and_value() {
        let status = PoliteStatus::new(div().id("status"), "3 of 17");
        assert_eq!(Element::a11y_role(&status), Some(Role::Status));
        let mut node = accesskit::Node::new(Role::Status);
        Element::write_a11y_info(&status, &mut node);
        assert_eq!(node.live(), Some(accesskit::Live::Polite));
        assert_eq!(node.label(), Some("3 of 17"));
        assert_eq!(node.value(), Some("3 of 17"));
    }
}
