//! Fluent 2's List: rows that can be moved through with the keyboard,
//! activated, and selected one at a time or several at once.
//!
//! Base has no list state to build on, so this module holds one:
//! [`ListState`], the flat sibling of Base's `TreeState`. It owns the rows,
//! the selection, and the row the keyboard is on. Focus stays on the list;
//! the row the keyboard is on is its active descendant, which is what lets a
//! list of thousands of rows lay out only the ones in view
//! ([`List::virtualized`], on Base's `VirtualList`).

use std::cell::RefCell;
use std::collections::hash_map::DefaultHasher;
use std::collections::{HashMap, HashSet};
use std::hash::{Hash as _, Hasher as _};
use std::rc::Rc;

use fluent_theme::{ActiveFluentTheme as _, FluentTheme};
use gpui_kit::base::actions::{
    Cancel, Confirm, SelectDown, SelectFirst, SelectLast, SelectLeft, SelectPageDown, SelectPageUp,
    SelectRight, SelectUp,
};
use gpui_kit::base::{
    LayoutDirection, LogicalStyledExt as _, Scrollbar, ScrollbarMode, ScrollbarPlacement,
    StyledExt as _, TestSupportExt as _, VirtualListScrollHandle, v_virtual_list,
};
use gpui_kit::{
    Action, AnyElement, App, Axis, Bounds, Context, Element, ElementId, Empty, Entity,
    EventEmitter, FocusHandle, Focusable, GlobalElementId, Hsla, InspectorElementId,
    InteractiveElement as _, IntoElement, KeyBinding, KeyContext, KeyDownEvent, LayoutId,
    Modifiers, MouseButton, ParentElement as _, Pixels, Point, Render, RenderOnce, Role,
    ScrollStrategy, SharedString, Size, StatefulInteractiveElement as _, StyleRefinement, Styled,
    Window, accesskit, actions, canvas, div, prelude::FluentBuilder as _, px, size,
};

use crate::focus::{is_focus_visible, outline};
use crate::pointer::{Hover, HoverStyle as _};
use crate::row::focus::{self, Collection, Entry, Key, Mounted, Next, Options, Previous, Scope};
use crate::row::selection::{RowInk, selection_box};
use crate::row::{
    ExtendedSelection, RowActivation, RowActivationSource, RowKey, RowPress, TypeAhead,
    can_leave_row_on_cancel, can_take_row_key, row_owner_context,
};
use crate::rowmenu::RowMenuState;
use crate::text::named_content;
use crate::virtual_list::scrollbar_styles;
use crate::{
    CheckboxState, ContextMenu, FluentSize, MenuList, ShowContextMenu, Sizable, Text, TextRole,
};

/// The element ids of a list's parts.
///
/// A row is observed under its own value. The ids here are the parts inside
/// one. With `test-support` each is observed under its id, so a UI test or
/// the reference suite can find the box it was laid out at.
pub mod part {
    /// The box at the start of a selectable row that holds its check box.
    pub const CHECKMARK: &str = "fluent-list-checkmark";
    /// The check box itself.
    pub const INDICATOR: &str = "fluent-list-indicator";
    /// The text of a row that draws its own label.
    pub const LABEL: &str = "fluent-list-label";
    /// The scrolling box of a virtualized list.
    pub const ROWS: &str = "fluent-list-rows";
}

/// The key context of a list.
const CONTEXT: &str = "FluentList";

actions!(
    fluent_list,
    [
        /// Space: changes the selection of the row the keyboard is on, or
        /// activates it in a list with no selection.
        ToggleSelection,
        /// Cmd+A on macOS, Ctrl+A elsewhere: selects every row of a list of
        /// several selections.
        SelectAll
    ]
);

/// Where a key that moves the keyboard goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Up,
    Down,
    First,
    Last,
    PageUp,
    PageDown,
}

impl Step {
    /// Where Up, Down, Home, End, Page Up and Page Down go, in that order.
    const ALL: [Step; 6] = [
        Step::Up,
        Step::Down,
        Step::First,
        Step::Last,
        Step::PageUp,
        Step::PageDown,
    ];
}

/// Each key of [`Step::ALL`], in the same order, with Shift, with the
/// secondary modifier (Cmd on macOS, Ctrl elsewhere), and with both.
#[cfg(target_os = "macos")]
const MODIFIED_KEYS: [[&str; 3]; 6] = [
    ["shift-up", "cmd-up", "cmd-shift-up"],
    ["shift-down", "cmd-down", "cmd-shift-down"],
    ["shift-home", "cmd-home", "cmd-shift-home"],
    ["shift-end", "cmd-end", "cmd-shift-end"],
    ["shift-pageup", "cmd-pageup", "cmd-shift-pageup"],
    ["shift-pagedown", "cmd-pagedown", "cmd-shift-pagedown"],
];
#[cfg(not(target_os = "macos"))]
const MODIFIED_KEYS: [[&str; 3]; 6] = [
    ["shift-up", "ctrl-up", "ctrl-shift-up"],
    ["shift-down", "ctrl-down", "ctrl-shift-down"],
    ["shift-home", "ctrl-home", "ctrl-shift-home"],
    ["shift-end", "ctrl-end", "ctrl-shift-end"],
    ["shift-pageup", "ctrl-pageup", "ctrl-shift-pageup"],
    ["shift-pagedown", "ctrl-pagedown", "ctrl-shift-pagedown"],
];

/// A key that moves the keyboard with Shift, the secondary modifier, or
/// both held. The application cannot bind it: what the keys do follows from
/// the mode, and from whether the list itself has focus. The keys alone are
/// Base's `SelectUp` and the rest.
#[derive(Clone, Debug, PartialEq, Eq, Action)]
#[action(namespace = fluent_list, no_json)]
pub(crate) struct ExtendedStep {
    step: Step,
    shift: bool,
    secondary: bool,
}

/// Shift+Space: extends an Extended selection to the keyboard's row.
#[derive(Clone, Debug, PartialEq, Eq, Action)]
#[action(namespace = fluent_list, no_json)]
pub(crate) struct ExtendedSpace {
    shift: bool,
}

// What Fluent writes as literals; no token holds them.

/// The margin `useListItemStyles` gives the check box of a row.
/// Measured: `parts.indicator.style.marginTop`.
const CHECKMARK_MARGIN: Pixels = px(4.);

/// Binds the list's keys.
pub(crate) fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("up", SelectUp, Some(CONTEXT)),
        KeyBinding::new("down", SelectDown, Some(CONTEXT)),
        KeyBinding::new("home", SelectFirst, Some(CONTEXT)),
        KeyBinding::new("end", SelectLast, Some(CONTEXT)),
        KeyBinding::new("pageup", SelectPageUp, Some(CONTEXT)),
        KeyBinding::new("pagedown", SelectPageDown, Some(CONTEXT)),
        KeyBinding::new("left", SelectLeft, Some(CONTEXT)),
        KeyBinding::new("right", SelectRight, Some(CONTEXT)),
        KeyBinding::new("escape", Cancel, Some(CONTEXT)),
        KeyBinding::new("space", ToggleSelection, Some(CONTEXT)),
        KeyBinding::new("shift-space", ExtendedSpace { shift: true }, Some(CONTEXT)),
        #[cfg(target_os = "macos")]
        KeyBinding::new("cmd-space", ToggleSelection, Some(CONTEXT)),
        #[cfg(not(target_os = "macos"))]
        KeyBinding::new("ctrl-space", ToggleSelection, Some(CONTEXT)),
        KeyBinding::new("enter", Confirm { secondary: false }, Some(CONTEXT)),
        #[cfg(target_os = "macos")]
        KeyBinding::new("cmd-a", SelectAll, Some(CONTEXT)),
        #[cfg(not(target_os = "macos"))]
        KeyBinding::new("ctrl-a", SelectAll, Some(CONTEXT)),
    ]);
    // Each key that moves, with Shift, with the secondary modifier, and with
    // both.
    let modifiers = [(true, false), (false, true), (true, true)];
    cx.bind_keys(Step::ALL.into_iter().zip(MODIFIED_KEYS).flat_map(
        |(step, [shift, secondary, both])| {
            [shift, secondary, both].into_iter().zip(modifiers).map(
                move |(keystroke, (shift, secondary))| {
                    let action = ExtendedStep {
                        step,
                        shift,
                        secondary,
                    };
                    KeyBinding::new(keystroke, action, Some(CONTEXT))
                },
            )
        },
    ));
}

/// Whether a list's rows can be selected, and how many at once.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ListSelectionMode {
    /// Rows are activated and never selected.
    #[default]
    None,
    /// One row is selected at a time. Selecting the selected row keeps it.
    Single,
    /// Any number of rows are selected; selecting a row again clears it.
    Multiselect,
    /// Any number of rows are selected as a desktop list selects them,
    /// WinUI's `ListViewSelectionMode.Extended`: a click or an arrow key
    /// selects that row alone; with the secondary modifier (Cmd on macOS,
    /// Ctrl elsewhere) a click adds the row or takes it away, and an arrow
    /// moves without selecting; with Shift a click or an arrow selects every
    /// row from the anchor, the row last clicked or toggled, to that row.
    /// Space with or without the secondary modifier toggles the current
    /// row. Shift+Space selects the range to it. Neither changes selection
    /// on a row whose selection is disabled. Rows draw no check box:
    /// the selection is shown by the fill.
    Extended,
}

/// What a list's rows are filled with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ListAppearance {
    /// No fill in any state, as Fluent's List, which leaves its rows
    /// unstyled. A selected row says so by its check box.
    #[default]
    Transparent,
    /// The subtle fills, as `TreeAppearance::Subtle`:
    /// a grey under the pointer, a darker one pressed, and the selected fill
    /// on a selected row whatever the pointer does, each with its own text
    /// colour.
    Subtle,
}

/// The colours of a row in one state.
#[derive(Clone, Copy)]
struct Tone {
    background: Hsla,
    foreground: Hsla,
}

/// A row with fills at rest, under the pointer and pressed. A selected row
/// keeps its fill under the pointer and pressed: with no check box, the
/// fill is all that says it is selected.
fn tones(selected: bool, theme: &FluentTheme) -> [Tone; 3] {
    let c = &theme.colors;
    if selected {
        return [Tone {
            background: c.subtle_background_selected,
            foreground: c.neutral_foreground_1_selected,
        }; 3];
    }
    [
        Tone {
            background: c.subtle_background,
            foreground: c.neutral_foreground_1,
        },
        Tone {
            background: c.subtle_background_hover,
            foreground: c.neutral_foreground_1_hover,
        },
        Tone {
            background: c.subtle_background_pressed,
            foreground: c.neutral_foreground_1_pressed,
        },
    ]
}

/// One row of a [`List`]: the value it is selected and reported by, and its
/// label.
#[derive(Clone, Debug, PartialEq, Eq)]
#[must_use]
pub struct ListRow {
    value: SharedString,
    label: SharedString,
    disabled_selection: bool,
}

impl ListRow {
    /// A row reported as `value` and labelled `label`. Row values must be
    /// unique in the list. The value also serves as its element id.
    ///
    /// Where two rows share a value anyway, the selection is still a set of
    /// values, so selecting the value selects it for both. Which of the two
    /// rows the keyboard and the ends of an Extended range use for it is not
    /// specified.
    pub fn new(value: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
            disabled_selection: false,
        }
    }

    /// Keeps the row's selection as it is: it can still be moved to and
    /// activated, and its check box is drawn disabled.
    pub fn disabled_selection(mut self, disabled: bool) -> Self {
        self.disabled_selection = disabled;
        self
    }

    /// The value the row is selected and reported by.
    pub fn value(&self) -> &SharedString {
        &self.value
    }

    /// The row's label, which is also its accessible name.
    pub fn label(&self) -> &SharedString {
        &self.label
    }

    /// Whether the row's selection cannot be changed.
    pub fn is_selection_disabled(&self) -> bool {
        self.disabled_selection
    }
}

/// How a virtualized list was laid out: the scale of the window, and each
/// row's height and how far the scrolling box reaches past the list on each
/// side, both snapped to its pixels.
struct Paging {
    scale: f32,
    pitch: Pixels,
    inset: Pixels,
}

/// What a [`ListState`] tells whoever subscribes to it.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ListEvent {
    /// A row was activated: clicked, or Enter was pressed on it, or Space in
    /// a list with no selection.
    #[non_exhaustive]
    Confirm {
        /// The value of the activated row.
        value: SharedString,
        /// What activated it, with a click's count, and the modifier keys
        /// held.
        activation: RowActivation,
    },
    /// The user changed the selection, which is now these values in the
    /// order they were selected.
    SelectionChange(Vec<SharedString>),
    /// The secondary mouse button was pressed on a row, without selecting it.
    /// If the cursor moved, [`CursorChange`](Self::CursorChange) is emitted
    /// first. A row whose selection is disabled still reports the press,
    /// but the cursor stays put and the row callback is skipped.
    SecondaryPress(RowPress),
    /// The user moved the keyboard to the row of this value, with a key or
    /// by pressing on the row. Moving it from the application
    /// ([`ListState::set_cursor`], [`ListState::set_rows`]) says nothing.
    CursorChange(SharedString),
}

/// What a list holds between frames: its rows, the selection, and the row
/// the keyboard is on.
///
/// The flat sibling of Base's `TreeState`. Create one with `cx.new`, keep the
/// entity, and pass it to [`List::new`]:
///
/// ```ignore
/// let state = cx.new(|cx| {
///     ListState::new(cx)
///         .with_selection_mode(ListSelectionMode::Multiselect)
///         .with_rows(tasks.iter().map(|task| ListRow::new(task.id.clone(), task.title.clone())))
/// });
/// cx.subscribe(&state, |this, _, event: &ListEvent, cx| match event {
///     ListEvent::Confirm { value, .. } => this.open(value, cx),
///     ListEvent::SelectionChange(values) => this.selected = values.clone(),
///     _ => {}
/// })
/// .detach();
/// ```
///
/// The state owns the selection. It changes when the user changes it and
/// then says so with [`ListEvent::SelectionChange`];
/// [`set_selected`](Self::set_selected) changes it without an event.
///
/// The library's rule for collections: a collection whose rows are retained
/// between frames keeps them, and the selection, in a state entity and
/// reports through events, as this one and `TreeState`
/// do; a collection whose rows belong to the caller's data and are drawn on
/// demand, as `DataGrid`'s are, takes them through
/// builders and reports through callbacks.
pub struct ListState {
    focus_handle: FocusHandle,
    rows: Vec<ListRow>,
    // Checkmark names outgrow SharedString's inline storage. Keep one
    // per visible slot, keyed by its current absolute row number.
    checkmark_groups: RefCell<crate::ids::KeptIds<usize, SharedString>>,
    mode: ListSelectionMode,
    /// The selected values, in the order they were selected.
    selected: Vec<SharedString>,
    selected_set: HashSet<SharedString>,
    cursor: usize,
    scroll_handle: VirtualListScrollHandle,
    /// The height every row of a virtualized list is declared at, and the
    /// sizes `VirtualList` is given for it: kept so that a frame hands over a
    /// reference count and not a new vector of every row.
    row_sizes: Option<(Pixels, Rc<Vec<Size<Pixels>>>)>,
    /// Whether focus was on a list whose rows hold no controls, or inside
    /// it, when it was last rendered. A composite list keeps this, with the
    /// rest of what Tab needs, where it is drawn (`row::focus`).
    focus_within: bool,
    /// The geometry a virtualized list was last laid out with, which the
    /// page keys move by.
    paging: Option<Paging>,
    /// What has been typed to find a row by its label.
    typeahead: TypeAhead,
    /// Whether a letter or digit finds a row by its label.
    type_ahead: bool,
    /// Where a Shift gesture of an Extended selection selects from: kept by
    /// value, so it follows its row when the rows are replaced.
    anchor: Option<SharedString>,
    /// Each row's number by its value, made when an Extended selection first
    /// needs it and again after the rows are replaced.
    row_index: Option<HashMap<SharedString, usize>>,
    #[cfg(test)]
    index_builds: usize,
    /// The value of the keyboard's row before the pointer last pressed on a
    /// row: where a Shift-click extends from. Kept by value, as the rows may
    /// be replaced before the button is released.
    pressed_from: Option<SharedString>,
}

impl ListState {
    /// An empty list with no selection, the keyboard on its first row.
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            focus_handle: cx.focus_handle().tab_stop(true),
            rows: Vec::new(),
            checkmark_groups: RefCell::default(),
            mode: ListSelectionMode::None,
            selected: Vec::new(),
            selected_set: HashSet::new(),
            cursor: 0,
            scroll_handle: VirtualListScrollHandle::new(),
            row_sizes: None,
            focus_within: false,
            paging: None,
            typeahead: TypeAhead::default(),
            type_ahead: true,
            anchor: None,
            row_index: None,
            #[cfg(test)]
            index_builds: 0,
            pressed_from: None,
        }
    }

    /// Sets the rows.
    pub fn with_rows(mut self, rows: impl IntoIterator<Item = ListRow>) -> Self {
        self.rows = rows.into_iter().collect();
        self.checkmark_groups.get_mut().truncate(0);
        self.row_index = None;
        self
    }

    /// Sets whether rows can be selected, and how many.
    pub fn with_selection_mode(mut self, mode: ListSelectionMode) -> Self {
        self.mode = mode;
        self
    }

    /// Sets whether a letter or digit moves the keyboard to a row whose label
    /// starts with what was typed. It does unless turned off; off, printable
    /// keys pass on untouched and any prefix being typed is forgotten.
    pub fn type_ahead(mut self, enabled: bool) -> Self {
        self.type_ahead = enabled;
        self
    }

    /// Whether typing finds a row by its label by default. An override on
    /// [`List`] leaves this setting unchanged.
    pub fn is_type_ahead(&self) -> bool {
        self.type_ahead
    }

    /// Sets the selected values.
    pub fn with_selected(
        mut self,
        values: impl IntoIterator<Item = impl Into<SharedString>>,
    ) -> Self {
        self.replace_selection(values.into_iter().map(Into::into).collect());
        self
    }

    /// The rows.
    pub fn rows(&self) -> &[ListRow] {
        &self.rows
    }

    /// Replaces the rows. The keyboard stays on the row of the same value
    /// if there still is one; if not, on the row of the same number, or on
    /// the last one if there are now fewer. Nothing is reported and nothing
    /// is scrolled. The selection is kept: it is values, and a value may be
    /// on its way back.
    pub fn set_rows(&mut self, rows: impl IntoIterator<Item = ListRow>, cx: &mut Context<Self>) {
        let current = self.rows.get(self.cursor).map(|row| row.value.clone());
        self.rows = rows.into_iter().collect();
        self.checkmark_groups.get_mut().truncate(0);
        self.row_index = None;
        self.cursor = current
            .and_then(|value| self.rows.iter().position(|row| row.value == value))
            .unwrap_or_else(|| self.cursor.min(self.rows.len().saturating_sub(1)));
        self.row_sizes = None;
        cx.notify();
    }

    /// Whether rows can be selected, and how many.
    pub fn selection_mode(&self) -> ListSelectionMode {
        self.mode
    }

    /// Sets whether rows can be selected, and how many.
    pub fn set_selection_mode(&mut self, mode: ListSelectionMode, cx: &mut Context<Self>) {
        self.mode = mode;
        cx.notify();
    }

    /// The selected values, in the order they were selected.
    pub fn selected(&self) -> &[SharedString] {
        &self.selected
    }

    /// Whether the row of `value` is selected.
    pub fn is_selected(&self, value: &str) -> bool {
        self.selected_set.contains(value)
    }

    /// Sets the selected values, without an event.
    pub fn set_selected(
        &mut self,
        values: impl IntoIterator<Item = impl Into<SharedString>>,
        cx: &mut Context<Self>,
    ) {
        self.replace_selection(values.into_iter().map(Into::into).collect());
        cx.notify();
    }

    /// The number of the row the keyboard is on.
    pub fn cursor(&self) -> usize {
        self.cursor
    }

    /// Moves the keyboard to row `index`, or to the last row if there is no
    /// such row, and scrolls a virtualized list to show it. Nothing is
    /// reported.
    pub fn set_cursor(&mut self, index: usize, cx: &mut Context<Self>) {
        self.cursor = index.min(self.rows.len().saturating_sub(1));
        self.scroll_handle
            .scroll_to_item(self.cursor, ScrollStrategy::Top);
        cx.notify();
    }

    /// Scrolls a virtualized list to show row `index`, leaving the keyboard
    /// where it is.
    pub fn scroll_to(&self, index: usize) {
        self.scroll_handle
            .scroll_to_item(index, ScrollStrategy::Top);
    }

    /// Focuses the list.
    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        self.focus_handle.focus(window, cx);
    }

    fn replace_selection(&mut self, values: Vec<SharedString>) {
        self.selected_set = values.iter().cloned().collect();
        self.selected = values;
    }

    /// Changes the selection of row `index` as a click or Space does, and
    /// reports it.
    fn toggle(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(row) = self.rows.get(index) else {
            return;
        };
        if row.disabled_selection {
            return;
        }
        let value = row.value.clone();
        match self.mode {
            ListSelectionMode::None => return,
            ListSelectionMode::Extended => {
                self.extend(ExtendedSelection::Toggle, index, index, cx);
                return;
            }
            // `useSingleSelection.toggleItem` selects the row whether or not
            // it already is: one row of a single selection cannot be cleared
            // by choosing it again.
            ListSelectionMode::Single => {
                if self.selected.len() == 1 && self.selected[0] == value {
                    return;
                }
                self.replace_selection(vec![value]);
            }
            ListSelectionMode::Multiselect => {
                if self.selected_set.remove(&value) {
                    self.selected.retain(|selected| *selected != value);
                } else {
                    self.selected_set.insert(value.clone());
                    self.selected.push(value);
                }
            }
        }
        cx.emit(ListEvent::SelectionChange(self.selected.clone()));
        cx.notify();
    }

    /// Activates row `index` as a click or Enter does: reports the action,
    /// then changes the row's selection. In an Extended list the selection
    /// already follows the keyboard, and Enter leaves it as it is.
    fn activate(&mut self, index: usize, activation: RowActivation, cx: &mut Context<Self>) {
        let Some(row) = self.rows.get(index) else {
            return;
        };
        cx.emit(ListEvent::Confirm {
            value: row.value.clone(),
            activation,
        });
        if self.mode != ListSelectionMode::Extended {
            self.toggle(index, cx);
        }
    }

    /// A click on row `index`: activates it, and in an Extended list
    /// selects as the modifier keys say.
    ///
    /// A Shift-click extends from the keyboard's row at the press, found
    /// again by its value in the rows as they are now: if it has gone since,
    /// the Shift-click changes no selection. A click without Shift needs no
    /// such row, and selects or toggles the row it was released on.
    fn click(
        &mut self,
        index: usize,
        activation: RowActivation,
        secondary: bool,
        cx: &mut Context<Self>,
    ) {
        let pressed_from = self.pressed_from.take();
        self.activate(index, activation, cx);
        if self.mode != ListSelectionMode::Extended {
            return;
        }
        let gesture = ExtendedSelection::click(activation.modifiers().shift, secondary);
        let from = if gesture.needs_start() {
            match pressed_from {
                Some(value) => self.position_of(&value),
                None => Some(self.cursor),
            }
        } else {
            Some(index)
        };
        if let Some(from) = from {
            self.extend(gesture, from, index, cx);
        }
    }

    /// The number of the first row of `value`.
    fn position_of(&self, value: &SharedString) -> Option<usize> {
        self.rows.iter().position(|row| &row.value == value)
    }

    /// The number, in the rows as they are now, of the row a frame drew as
    /// row `index` with `value`: the same number while the row is still
    /// there, or else the first row of the value. A pointer event goes to
    /// the frame last drawn, which the rows may have been replaced since.
    fn drawn_row(&self, index: usize, value: &SharedString) -> Option<usize> {
        match self.rows.get(index) {
            Some(row) if &row.value == value => Some(index),
            _ => self.position_of(value),
        }
    }

    /// Changes an Extended selection by `gesture` on row `target`, `from`
    /// being the keyboard's row before the gesture moved it, and reports
    /// it. Both are rows of the list as it is now. Rows whose selection is
    /// disabled keep theirs.
    ///
    /// A gesture that reaches no row whose selection can change, as a
    /// Shift-click from a row whose selection is disabled onto itself does,
    /// changes nothing, the anchor included: every gesture, from the pointer
    /// or the keyboard.
    ///
    /// The first gesture that needs the row index builds it. Later gestures
    /// visit the selection and the range they cover until the rows change.
    fn extend(
        &mut self,
        gesture: ExtendedSelection,
        from: usize,
        target: usize,
        cx: &mut Context<Self>,
    ) {
        if from >= self.rows.len() || target >= self.rows.len() {
            return;
        }
        let index_of = self.row_index.get_or_insert_with(|| {
            #[cfg(test)]
            {
                self.index_builds += 1;
            }
            // The first row of a value is the one it names, as for the
            // keyboard's row in `set_rows`.
            let mut index_of = HashMap::with_capacity(self.rows.len());
            for (index, row) in self.rows.iter().enumerate() {
                index_of.entry(row.value.clone()).or_insert(index);
            }
            index_of
        });
        let anchor = self
            .anchor
            .as_ref()
            .and_then(|value| index_of.get(value).copied());
        let mut reach = gesture.reach(anchor, from, target);
        if !reach.any(|index| !self.rows[index].disabled_selection) {
            return;
        }
        let selected_rows = self
            .selected
            .iter()
            .filter_map(|value| index_of.get(value).copied());
        let (anchor, next) = gesture.apply(selected_rows, anchor, from, target);

        // What stays keeps its order, and what is new follows in row order.
        // A row whose selection is disabled keeps it; a value with no row is
        // kept by a gesture that keeps the rest.
        let mut selected = Vec::with_capacity(next.len());
        let mut kept = HashSet::with_capacity(next.len());
        for value in &self.selected {
            let keep = match index_of.get(value) {
                Some(&index) => self.rows[index].disabled_selection || next.contains(&index),
                None => gesture.keeps_the_rest(),
            };
            if keep {
                kept.insert(value.clone());
                selected.push(value.clone());
            }
        }
        for &index in &next {
            let row = &self.rows[index];
            if !row.disabled_selection && kept.insert(row.value.clone()) {
                selected.push(row.value.clone());
            }
        }
        self.anchor = self.rows.get(anchor).map(|row| row.value.clone());
        if selected != self.selected {
            self.replace_selection(selected);
            cx.emit(ListEvent::SelectionChange(self.selected.clone()));
        }
        cx.notify();
    }

    /// Moves the keyboard to row `index` with a key that moves it. In an
    /// Extended list, the selection follows as `gesture` says.
    fn step(
        &mut self,
        index: usize,
        gesture: Option<ExtendedSelection>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let from = self.cursor;
        self.move_to(index, window, cx);
        if self.mode == ListSelectionMode::Extended
            && let Some(gesture) = gesture
        {
            self.extend(gesture, from, self.cursor, cx);
        }
    }

    /// The row `step` goes to from the keyboard's row. An arrow at the end
    /// of the list goes nowhere, and does nothing, as WinUI's `ListView`
    /// does: its panel finds no row in that direction.
    fn target(&self, step: Step) -> Option<usize> {
        let last = self.rows.len().checked_sub(1)?;
        let cursor = self.cursor.min(last);
        match step {
            Step::Up => cursor.checked_sub(1),
            Step::Down => (cursor < last).then_some(cursor + 1),
            Step::First => Some(0),
            Step::Last => Some(last),
            Step::PageUp => Some(cursor.saturating_sub(self.page())),
            Step::PageDown => Some(cursor.saturating_add(self.page()).min(last)),
        }
    }

    /// Whether focus is on a control inside a row and not on the list.
    fn focus_is_inside_a_row(&self, window: &Window, cx: &App) -> bool {
        !self.focus_handle.is_focused(window) && self.focus_handle.contains_focused(window, cx)
    }

    fn move_to(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        // From a control inside a row, an arrow first comes back out to the
        // list, as Fluent's does.
        if self.focus_is_inside_a_row(window, cx) {
            self.focus_handle.focus(window, cx);
        }
        let before = self.cursor;
        self.set_cursor(index, cx);
        if self.cursor != before {
            self.report_cursor(cx);
        }
    }

    /// Says that the user moved the keyboard to the row it is on.
    fn report_cursor(&self, cx: &mut Context<Self>) {
        if let Some(row) = self.rows.get(self.cursor) {
            cx.emit(ListEvent::CursorChange(row.value.clone()));
        }
    }

    /// A secondary press on row `index`: the keyboard moves to the row, and
    /// the press is reported. Returns the press for a row's own handler.
    fn secondary_press(
        &mut self,
        index: usize,
        position: Point<Pixels>,
        modifiers: Modifiers,
        cx: &mut Context<Self>,
    ) -> Option<RowPress> {
        let row = self.rows.get(index)?;
        let press = RowPress::new(row.value.clone(), position, modifiers);
        // A row whose selection is disabled is not moved to by a secondary
        // press, as a disabled row of a tree is not, and its handler is not
        // run. The press itself is still reported.
        if row.disabled_selection {
            cx.emit(ListEvent::SecondaryPress(press));
            return None;
        }
        if self.cursor != index {
            self.cursor = index;
            self.report_cursor(cx);
            cx.notify();
        }
        cx.emit(ListEvent::SecondaryPress(press.clone()));
        Some(press)
    }

    /// How many rows a Page Up or Page Down moves by: as many as a
    /// virtualized list shows whole, each as tall as `VirtualList` lays it
    /// out, snapped to the device's pixels, and the whole list where every
    /// row is laid out.
    fn page(&self) -> usize {
        let Some(paging) = &self.paging else {
            return self.rows.len();
        };
        // The scrolling box is larger than the list by its padding on each
        // side, which the rows never scroll into.
        let viewport = self.scroll_handle.base_handle().bounds().size.height - paging.inset * 2.;
        let device = |length: Pixels| (length.as_f32() * paging.scale).round();
        let pitch = device(paging.pitch);
        if pitch <= 0. {
            return self.rows.len();
        }
        ((device(viewport) / pitch).floor() as usize).max(1)
    }

    /// Base's `SelectUp` and the rest, which Up, Down, Home, End, Page Up
    /// and Page Down are bound to, however they reach the list.
    ///
    /// With the list itself focused, the keyboard moves, and in an Extended
    /// list the row it goes to is selected alone. With focus on a control in
    /// a row, the action comes back out to the list and moves, leaving the
    /// selection as it is in every mode: the key was pressed on the control,
    /// not on a row.
    fn go(&mut self, step: Step, window: &mut Window, cx: &mut Context<Self>) {
        let key = match step {
            Step::Up | Step::Down => RowKey::VerticalArrow,
            Step::First | Step::Last | Step::PageUp | Step::PageDown => RowKey::VerticalJump,
        };
        if !can_take_row_key(cx.entity_id(), &self.focus_handle, key, window, cx) {
            cx.propagate();
            return;
        }
        let on_the_list = self.focus_handle.is_focused(window);
        match self.target(step) {
            Some(index) if on_the_list => {
                self.step(index, Some(ExtendedSelection::Select), window, cx)
            }
            Some(index) => self.move_to(index, window, cx),
            // Where the key goes no further it still shows the keyboard's
            // row, scrolled out of view, and changes nothing else; from a
            // row it still comes out.
            None => {
                if self.focus_is_inside_a_row(window, cx) {
                    self.focus_handle.focus(window, cx);
                }
                self.show_cursor();
            }
        }
        cx.notify();
    }

    fn on_up(&mut self, _: &SelectUp, window: &mut Window, cx: &mut Context<Self>) {
        self.go(Step::Up, window, cx);
    }

    fn on_down(&mut self, _: &SelectDown, window: &mut Window, cx: &mut Context<Self>) {
        self.go(Step::Down, window, cx);
    }

    fn on_first(&mut self, _: &SelectFirst, window: &mut Window, cx: &mut Context<Self>) {
        self.go(Step::First, window, cx);
    }

    fn on_last(&mut self, _: &SelectLast, window: &mut Window, cx: &mut Context<Self>) {
        self.go(Step::Last, window, cx);
    }

    fn on_page_up(&mut self, _: &SelectPageUp, window: &mut Window, cx: &mut Context<Self>) {
        self.go(Step::PageUp, window, cx);
    }

    fn on_page_down(&mut self, _: &SelectPageDown, window: &mut Window, cx: &mut Context<Self>) {
        self.go(Step::PageDown, window, cx);
    }

    /// A key that moves with Shift, the secondary modifier, or both: only in
    /// an Extended list and only from the list itself; any other list, and a
    /// control in a row, have the keys for their own.
    fn on_extended_step(
        &mut self,
        key: &ExtendedStep,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.mode != ListSelectionMode::Extended || !self.focus_handle.is_focused(window) {
            cx.propagate();
            return;
        }
        match self.target(key.step) {
            Some(index) => {
                let gesture = ExtendedSelection::navigation(key.shift, key.secondary);
                self.step(index, gesture, window, cx);
            }
            None => self.show_cursor(),
        }
    }

    /// Space changes the selection of the row the keyboard is on, and in a
    /// list with no selection activates it.
    fn on_toggle(&mut self, _: &ToggleSelection, window: &mut Window, cx: &mut Context<Self>) {
        // A control inside a row has its own use for the key.
        if !self.focus_handle.is_focused(window) {
            cx.propagate();
            return;
        }
        match self.mode {
            ListSelectionMode::None => {
                let activation = RowActivation::new(RowActivationSource::Space, window.modifiers());
                self.activate(self.cursor, activation, cx)
            }
            ListSelectionMode::Single | ListSelectionMode::Multiselect => {
                self.toggle(self.cursor, cx)
            }
            ListSelectionMode::Extended => self.toggle(self.cursor, cx),
        }
    }

    /// Shift+Space: in an Extended list, the range from the anchor to the
    /// keyboard's row; anywhere else it is Space.
    fn on_extended_space(
        &mut self,
        key: &ExtendedSpace,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.focus_handle.is_focused(window) {
            cx.propagate();
            return;
        }
        // Outside an Extended list Shift+Space is Space.
        if self.mode != ListSelectionMode::Extended {
            self.on_toggle(&ToggleSelection, window, cx);
            return;
        }
        let cursor = self.cursor;
        // Space acts on the current row. Even with an earlier anchor, a
        // disabled row cannot start a selection change with Shift+Space.
        if self
            .rows
            .get(cursor)
            .is_some_and(ListRow::is_selection_disabled)
        {
            return;
        }
        self.extend(ExtendedSelection::space(key.shift), cursor, cursor, cx);
    }

    /// Selects every row whose selection is not disabled, in a list of
    /// several selections; elsewhere the key is the application's.
    fn on_select_all(&mut self, _: &SelectAll, window: &mut Window, cx: &mut Context<Self>) {
        let several = matches!(
            self.mode,
            ListSelectionMode::Multiselect | ListSelectionMode::Extended
        );
        if !self.focus_handle.is_focused(window) || !several {
            cx.propagate();
            return;
        }
        // Every row that can be selected, and every row whose selection is
        // disabled that already is, in row order; then each selected value
        // with no row, kept as the selection keeps values.
        let mut seen = HashSet::with_capacity(self.rows.len());
        let mut selected: Vec<SharedString> = self
            .rows
            .iter()
            .filter(|row| !row.disabled_selection || self.selected_set.contains(&row.value))
            .filter(|row| seen.insert(row.value.clone()))
            .map(|row| row.value.clone())
            .collect();
        selected.extend(
            self.selected
                .iter()
                .filter(|value| !seen.contains(*value))
                .cloned(),
        );
        if selected == self.selected {
            return;
        }
        self.replace_selection(selected);
        cx.emit(ListEvent::SelectionChange(self.selected.clone()));
        cx.notify();
    }

    /// A letter or a digit moves the keyboard to the next row whose label
    /// starts with what has been typed. Space is the list's own key and
    /// cannot be part of what is typed.
    fn on_key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if !self.focus_handle.is_focused(window) {
            return;
        }
        let found = self.typeahead.find(
            &event.keystroke,
            cx.background_executor().now(),
            self.cursor,
            &self.rows,
            |row| row.label.as_ref(),
        );
        if let Some(index) = found {
            cx.stop_propagation();
            self.step(index, Some(ExtendedSelection::Select), window, cx);
        }
    }

    /// What names the keyboard's row to `row::focus`.
    fn cursor_scope(&self) -> Option<u64> {
        self.rows.get(self.cursor).map(|row| scope_of(&row.value))
    }

    /// Focus came to a control in the row named `scope`, by a press, from
    /// the application or with a key: that row becomes the keyboard's, and
    /// the list says so. Nothing is selected, scrolled or focused.
    fn follow_focus(&mut self, scope: u64, cx: &mut Context<Self>) {
        if self.cursor_scope() == Some(scope) {
            return;
        }
        let row = self
            .rows
            .iter()
            .position(|row| scope_of(&row.value) == scope);
        if let Some(index) = row {
            self.cursor = index;
            self.report_cursor(cx);
        }
    }

    /// Scrolls a virtualized list to show the row the keyboard is on, if it
    /// does not already.
    fn show_cursor(&self) {
        self.scroll_handle
            .scroll_to_item(self.cursor, ScrollStrategy::Nearest);
    }

    fn on_confirm(&mut self, _: &Confirm, window: &mut Window, cx: &mut Context<Self>) {
        if !self.focus_handle.is_focused(window) {
            cx.propagate();
            return;
        }
        let activation = RowActivation::new(RowActivationSource::Enter, window.modifiers());
        self.activate(self.cursor, activation, cx);
    }

    /// Shows the keyboard's row and draws again: a key was to go into the
    /// row, which is not laid out.
    fn reveal(&mut self, cx: &mut Context<Self>) {
        self.show_cursor();
        cx.notify();
    }

    /// Leaves a control inside a row back to the list on a horizontal back
    /// arrow when the focused control declares that it does not use arrows.
    fn leave_row_horizontal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.focus_is_inside_a_row(window, cx)
            && can_take_row_key(
                cx.entity_id(),
                &self.focus_handle,
                RowKey::HorizontalArrow,
                window,
                cx,
            )
        {
            self.focus_handle.focus(window, cx);
            cx.notify();
        } else {
            cx.propagate();
        }
    }

    /// Leaves a control inside a row back to the list on unhandled Escape.
    fn leave_row_on_cancel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if can_leave_row_on_cancel(cx.entity_id(), &self.focus_handle, window, cx) {
            self.focus_handle.focus(window, cx);
            cx.notify();
        } else {
            cx.propagate();
        }
    }

    fn on_cancel(&mut self, _: &Cancel, window: &mut Window, cx: &mut Context<Self>) {
        self.leave_row_on_cancel(window, cx);
    }

    /// The sizes of a virtualized list's rows, each `height` tall.
    fn sizes(&mut self, height: Pixels) -> Rc<Vec<Size<Pixels>>> {
        match &self.row_sizes {
            Some((cached, sizes)) if *cached == height && sizes.len() == self.rows.len() => {
                sizes.clone()
            }
            _ => {
                let sizes = Rc::new(vec![size(px(0.), height); self.rows.len()]);
                self.row_sizes = Some((height, sizes.clone()));
                sizes
            }
        }
    }
}

/// What names a row to `row::focus`: a number made from its value, which is
/// the row's however the rows are replaced around it.
fn scope_of(value: &SharedString) -> u64 {
    let mut hasher = DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish()
}

/// Tab or Shift+Tab in a composite list that is one stop of the window:
/// from the list into the keyboard's row, along the controls of that row,
/// and out.
fn tab(
    state: &Entity<ListState>,
    collection: &Collection,
    forward: bool,
    window: &mut Window,
    cx: &mut App,
) {
    let into = state.read(cx).cursor_scope();
    match collection.tab(forward, into, window, cx) {
        Key::Handled => {}
        Key::Reveal => state.update(cx, |state, cx| state.reveal(cx)),
        Key::NotOurs => cx.propagate(),
    }
}

/// Right or Left in a composite list. The arrow that points the way the
/// text runs goes from the list into the keyboard's row, to its first
/// control; the other comes back out of a row.
fn arrow(
    state: &Entity<ListState>,
    collection: &Collection,
    right: bool,
    window: &mut Window,
    cx: &mut App,
) {
    if right == LayoutDirection::global(cx).is_rtl() {
        state.update(cx, |state, cx| state.leave_row_horizontal(window, cx));
        return;
    }
    let (on_the_list, into) = {
        let state = state.read(cx);
        (state.focus_handle.is_focused(window), state.cursor_scope())
    };
    if !on_the_list {
        cx.propagate();
        return;
    }
    let Some(into) = into else {
        return;
    };
    if collection.enter(into, window, cx) == Entry::Unrealized {
        state.update(cx, |state, cx| state.reveal(cx));
    }
}

impl Focusable for ListState {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl EventEmitter<ListEvent> for ListState {}

/// The view Base's `VirtualList` asks for to render rows through. A list's
/// rows are rendered by the list, so this holds nothing.
///
/// A virtualized tree renders its rows through one too.
pub(crate) struct RowHost;

impl Render for RowHost {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Empty
    }
}

type ContentRenderer = Rc<dyn Fn(usize, &ListRow, &mut Window, &mut App) -> AnyElement>;
type RowSecondaryClick = Rc<dyn Fn(&RowPress, &mut Window, &mut App)>;

/// A Fluent 2 list.
///
/// ```ignore
/// List::new("documents", &self.documents)
///     .accessibility_label("Documents")
/// ```
///
/// Tab reaches the list, on the row the keyboard was last on. Up, Down, Home,
/// End, Page Up and Page Down move between rows. Enter activates the row and
/// changes its selection in Single and Multiselect modes. Space changes the
/// selection alone, and activates the row of a list without one. A click
/// activates the row and selects according to the [mode](ListSelectionMode).
/// A click on the check box does what Space does.
///
/// A row shows its label. [`content`](Self::content) draws something else in
/// its place: a label with a button after it, a persona. A row that holds
/// controls belongs in a [`composite`](Self::composite) list, where Right
/// moves into the row.
///
/// Every row is laid out, and the list is as tall as its rows, unless it is
/// [`virtualized`](Self::virtualized).
#[derive(IntoElement)]
#[must_use]
pub struct List {
    id: ElementId,
    state: Entity<ListState>,
    size: Option<FluentSize>,
    composite: bool,
    content: Option<ContentRenderer>,
    row_height: Option<Pixels>,
    scrollbar_mode: Option<ScrollbarMode>,
    appearance: ListAppearance,
    selection_indicator: bool,
    accessibility_label: Option<SharedString>,
    on_row_secondary_click: Option<RowSecondaryClick>,
    context_menu: Option<ContextMenuBuilder>,
    type_ahead: Option<bool>,
    tab_index: isize,
    tab_stop: bool,
    style: StyleRefinement,
}

impl List {
    /// A list of `state`'s rows.
    pub fn new(id: impl Into<ElementId>, state: &Entity<ListState>) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            size: None,
            composite: false,
            content: None,
            row_height: None,
            scrollbar_mode: None,
            appearance: ListAppearance::default(),
            selection_indicator: true,
            accessibility_label: None,
            on_row_secondary_click: None,
            context_menu: None,
            type_ahead: None,
            tab_index: 0,
            tab_stop: true,
            style: StyleRefinement::default(),
        }
    }

    /// The explicit size, or `None` to follow the application density.
    pub fn size(&self) -> Option<FluentSize> {
        self.size
    }

    /// Says that rows hold controls of their own. Right moves from a row to
    /// the first control inside it; Left, Escape, Up and Down come back out.
    /// The list is exposed as a grid of rows.
    pub fn composite(mut self, composite: bool) -> Self {
        self.composite = composite;
        self
    }

    /// Whether rows hold controls of their own.
    pub fn is_composite(&self) -> bool {
        self.composite
    }

    /// Draws each row's content in place of its label. The function is given
    /// the row's number and the row, and is called only for the rows that
    /// are laid out.
    ///
    /// Under a right-to-left layout direction a row aligns its text to the
    /// right, so left-to-right text that is cut shows only its end. Give text
    /// that may not fit `truncate()`.
    pub fn content<E: IntoElement>(
        mut self,
        render: impl Fn(usize, &ListRow, &mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.content = Some(Rc::new(move |index, row, window, cx| {
            render(index, row, window, cx).into_any_element()
        }));
        self
    }

    /// Lays out only the rows in view, each `row_height` tall, and scrolls
    /// the rest. The list then needs a height of its own: it no longer has
    /// its rows' to take.
    pub fn virtualized(mut self, row_height: Pixels) -> Self {
        self.row_height = Some(row_height);
        self
    }

    /// Whether only the rows in view are laid out.
    pub fn is_virtualized(&self) -> bool {
        self.row_height.is_some()
    }

    /// Sets what rows are filled with. The default is
    /// [`ListAppearance::Transparent`].
    pub fn with_appearance(mut self, appearance: ListAppearance) -> Self {
        self.appearance = appearance;
        self
    }

    /// The configured appearance. Selectable rows without a check box
    /// always use the subtle fills.
    pub fn appearance(&self) -> ListAppearance {
        self.appearance
    }

    /// Sets whether a Single or Multiselect list draws check boxes.
    /// An Extended list always omits them. Hiding the boxes preserves the
    /// selection behaviour and the selected state that assistive technology
    /// reads. The list uses [`ListAppearance::Subtle`]'s fills to show
    /// selection on screen regardless of the configured appearance. In
    /// the High Contrast theme, where the selected fill is the hover fill's
    /// colour, a selected row also has a line along its start edge.
    ///
    /// It is `DataGrid::selection_column(false)` for a list: for a list whose
    /// selected row is the one shown beside it, where a box in every row
    /// says nothing more.
    pub fn selection_indicator(mut self, shown: bool) -> Self {
        self.selection_indicator = shown;
        self
    }

    /// Whether check boxes are enabled for Single and Multiselect lists.
    pub fn has_selection_indicator(&self) -> bool {
        self.selection_indicator
    }

    /// When a virtualized list's scrollbar shows: while scrolling (the
    /// default, which is the theme's), on hover, or always, as
    /// [`VirtualList::scrollbar_mode`](crate::VirtualList::scrollbar_mode).
    /// A list that lays out every row has no scrollbar of its own.
    pub fn scrollbar_mode(mut self, mode: ScrollbarMode) -> Self {
        self.scrollbar_mode = Some(mode);
        self
    }

    /// Sets whether a letter or digit moves the keyboard to a row whose label
    /// starts with what was typed, as [`ListState::type_ahead`] does. Left
    /// unset, the state's setting is used. This does not change that setting.
    pub fn type_ahead(mut self, enabled: bool) -> Self {
        self.type_ahead = Some(enabled);
        self
    }

    /// Sets the list's place in the window's tab order. The default is `0`.
    pub fn tab_index(mut self, tab_index: isize) -> Self {
        self.tab_index = tab_index;
        self
    }

    /// Sets whether Tab stops at the list. It does unless told not to; it
    /// can still be focused by a click or through its state.
    pub fn tab_stop(mut self, tab_stop: bool) -> Self {
        self.tab_stop = tab_stop;
        self
    }

    /// Sets the name exposed to accessibility clients.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// Sets the handler told of a press of the secondary mouse button on a
    /// row: the row's value, where the pointer was and the modifiers held,
    /// in a [`RowPress`]. It runs after the cursor moves and before an
    /// enclosing [`ContextMenu`] builds its rows. Subscribers
    /// receive events after dispatch. Rows with disabled selection are skipped.
    /// For a row menu, use [`context_menu`](Self::context_menu).
    pub fn on_row_secondary_click(
        mut self,
        handler: impl Fn(&RowPress, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_row_secondary_click = Some(Rc::new(handler));
        self
    }

    /// Builds a context menu for the row the user asks it of, opened on
    /// right-click, Control+click on macOS, Shift+F10 or the Menu key.
    ///
    /// A row whose selection is disabled, blank space, and the gap between
    /// rows open no row menu, and let the press or the key reach an enclosing
    /// [`ContextMenu`] for collection commands. From the
    /// keyboard, the menu is the one of the row the cursor is on, anchored to
    /// that row. A row removed while its menu is open closes it.
    pub fn context_menu(
        mut self,
        build: impl Fn(&ListRow, &mut Window, &mut App) -> MenuList + 'static,
    ) -> Self {
        self.context_menu = Some(Rc::new(build));
        self
    }
}

impl Sizable for List {
    /// Sizes the default label, selection slot and row menu. Virtualized
    /// rows retain the height set by the caller. Large draws as medium.
    fn with_size(mut self, size: FluentSize) -> Self {
        self.size = Some(size);
        self
    }
}

impl Styled for List {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

type ContextMenuBuilder = Rc<dyn Fn(&ListRow, &mut Window, &mut App) -> MenuList>;

/// What every row of one list is drawn with.
#[derive(Clone)]
struct RowContext {
    state: Entity<ListState>,
    small: bool,
    composite: bool,
    /// What Tab moves through, in a composite list.
    collection: Option<Collection>,
    /// Whether the list itself has focus, and nothing inside it.
    on_list: bool,
    content: Option<ContentRenderer>,
    row_height: Option<Pixels>,
    appearance: ListAppearance,
    selection_indicator: bool,
    focus_visible: bool,
    on_row_secondary_click: Option<RowSecondaryClick>,
    row_menu: Option<Entity<RowMenuState<SharedString>>>,
}

/// A composite row's one accessible cell. Reuse the content's layout so
/// percentages and absolute positions still resolve against the whole row,
/// even when a check box takes up part of it.
struct ListCell {
    label: SharedString,
    content: AnyElement,
}

impl Element for ListCell {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        Some("fluent-list-cell".into())
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.content.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.content.prepaint(window, cx);
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.content.paint(window, cx);
    }

    fn a11y_role(&self) -> Option<Role> {
        Some(Role::GridCell)
    }

    fn write_a11y_info(&self, node: &mut accesskit::Node) {
        node.set_label(self.label.to_string());
        node.set_column_index(0);
    }
}

/// One row.
fn row(
    slot: usize,
    index: usize,
    context: &RowContext,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let state = context.state.read(cx);
    let Some(row) = state.rows.get(index).cloned() else {
        return Empty.into_any_element();
    };
    let mode = state.mode;
    let selectable = mode != ListSelectionMode::None;
    let selected = selectable && state.is_selected(&row.value);
    // An Extended list draws no check box, as a desktop list does not.
    let indicator = context.selection_indicator
        && matches!(
            mode,
            ListSelectionMode::Single | ListSelectionMode::Multiselect
        );
    // A selection with no check box is shown by the fill alone.
    let filled = context.appearance == ListAppearance::Subtle || (selectable && !indicator);
    let is_cursor = state.cursor == index;
    let count = state.rows.len();
    // A composite list's row says which row it is to the stops inside it.
    let key_context = row_owner_context(
        match &context.collection {
            Some(_) => Collection::scope_context(scope_of(&row.value), Scope::Row),
            None => KeyContext::default(),
        },
        context.state.entity_id(),
    );
    // The keyboard's row holds the anchor: where Tab looks for the row's
    // first control from.
    let anchor = context
        .collection
        .as_ref()
        .filter(|_| is_cursor)
        .map(Collection::anchor);

    let theme = cx.fluent();
    let high_contrast = theme.appearance.is_high_contrast();
    // In High Contrast the fills under the pointer and the selected fill are
    // the highlight, which the disabled colour of a locked check box or line
    // vanishes into: a row whose selection is disabled keeps the ordinary
    // background in every state, and its line says that it is selected.
    let locked = high_contrast && row.disabled_selection;
    let [rest, hover, pressed] = if locked {
        [tones(false, theme)[0]; 3]
    } else {
        tones(selected, theme)
    };
    // There, too, an empty box's stroke under the pointer is the highlight's
    // colour: on a filled row it follows the row, in the row's text colour.
    let box_on_fill = if filled && !locked {
        RowInk::new(
            theme,
            [rest, hover, pressed].map(|tone| (tone.background, tone.foreground)),
        )
    } else {
        None
    };
    let row_group =
        box_on_fill.map(|_| crate::ids::id_text(format_args!("fluent-list-row-{index}")));
    // The row and its check box each have one answer to whether the pointer
    // is on them, kept under the list's state by the row's value.
    let owner = ElementId::View(context.state.entity_id());
    let row_id = ElementId::from(row.value.clone());
    let row_pointer = Hover::of_part(owner.clone(), row_id.clone(), window);
    let check_pointer = indicator.then(|| Hover::of_part(owner, (row_id, "checkmark"), window));

    // `useListItemStyles` centres the check box with a 4px margin. Compact
    // rows halve the margin while retaining the same 16px indicator.
    let checkmark = indicator.then(|| {
        let group = state
            .checkmark_groups
            .borrow_mut()
            .get(slot, index, || {
                crate::ids::id_text(format_args!("fluent-list-checkmark-{index}"))
            })
            .clone();
        let check_pointer = check_pointer.expect("a row with a check box has its answer");
        let checkmark = div()
            .id(part::CHECKMARK)
            .test_support()
            .group(group.clone())
            .flex_none()
            .self_center()
            .p(if context.small {
                theme.spacing.horizontal.xxs
            } else {
                CHECKMARK_MARGIN
            })
            .when(!row.disabled_selection, |this| this.cursor_pointer())
            .when(row.disabled_selection, |this| this.cursor_default())
            .child(selection_box(
                part::INDICATOR,
                if selected {
                    CheckboxState::Checked
                } else {
                    CheckboxState::Unchecked
                },
                row.disabled_selection,
                if box_on_fill.is_some() {
                    row_pointer.is_on()
                } else {
                    check_pointer.is_on()
                },
                row_group.clone().unwrap_or(group),
                box_on_fill,
                theme,
            ))
            .on_click({
                let state = context.state.clone();
                let value = row.value.clone();
                move |_, _, cx| {
                    // The box changes the selection and does not activate the
                    // row.
                    cx.stop_propagation();
                    state.update(cx, |state, cx| {
                        if let Some(index) = state.drawn_row(index, &value) {
                            state.toggle(index, cx);
                        }
                    });
                }
            });
        check_pointer.track(checkmark)
    });

    let content = match &context.content {
        // The row is named by its label, so what a caller draws in it is not
        // read again as text.
        Some(render) => named_content(crate::row::content(
            render(index, &row, window, cx),
            box_on_fill,
        ))
        .into_any_element(),
        None => {
            let label = Text::new(row.label.clone())
                .presentational(true)
                .with_id(part::LABEL)
                .when(context.small, |label| {
                    label.with_role(TextRole::Caption1).self_center()
                });
            // On a filled row the label takes the row's colour in each
            // state, as what a caller draws can.
            if filled {
                label.into_any_element()
            } else {
                label
                    .with_color(cx.fluent().colors.neutral_foreground_1)
                    .into_any_element()
            }
        }
    };

    let content = if context.composite {
        ListCell {
            label: row.label.clone(),
            content,
        }
        .into_any_element()
    } else {
        content
    };

    let theme = cx.fluent();
    // In High Contrast the selected fill is the hover fill's colour: a line
    // along the start edge, in the selected row's text colour, tells a
    // selected row from one under the pointer. On a row whose selection is
    // disabled it is in the disabled colour, on the ordinary background.
    let selected_line = (selected && !indicator && high_contrast).then(|| {
        let color = if locked {
            theme.colors.neutral_foreground_disabled
        } else {
            rest.foreground
        };
        div()
            .absolute()
            .top_0()
            .bottom_0()
            .inset_s(px(0.), cx)
            .w(theme.stroke.thicker)
            .bg(color)
    });

    // The outline moves inside the row only on High Contrast Highlight.
    let ring = (is_cursor && context.focus_visible).then(|| crate::row::RowFocus {
        row: box_on_fill,
        id: None,
        outline: outline(
            window,
            px(0.),
            theme.stroke.thick,
            theme.colors.stroke_focus_2,
            theme.radius.medium + theme.stroke.thick,
        ),
    });

    let rtl = LayoutDirection::global(cx).is_rtl();
    let element = div()
        .id(ElementId::from(row.value.clone()))
        .key_context(key_context)
        .test_support()
        .role(match (context.composite, selectable) {
            (true, _) => Role::Row,
            (false, true) => Role::ListBoxOption,
            (false, false) => Role::ListItem,
        })
        .aria_label(row.label.clone())
        .when(context.composite, |this| this.aria_row_index(index))
        // AccessKit counts places from 0, unlike ARIA, and the platforms add
        // one; they read the set's size from the list, which gives it too.
        .aria_position_in_set(index)
        .aria_size_of_set(count)
        .when(selectable, |this| this.aria_selected(selected))
        // Only for the list that has focus itself: a list in a row of a
        // focused one must not claim it too.
        .when(is_cursor && context.on_list, |this| {
            this.aria_active_descendant()
        })
        .relative()
        .flex()
        .flex_row_dir(cx)
        .when(rtl, |this| this.text_right())
        .w_full()
        .when_some(context.row_height, |this, height| this.h(height))
        .when_some(row_group, |this, group| this.group(group))
        // The line of a selected row is clear of what the row shows, which
        // starts at the same place in every row.
        .when(high_contrast && selectable && !indicator, |this| {
            this.ps(theme.stroke.thicker, cx)
        })
        .cursor_pointer()
        // Unfilled, a row leaves what it draws the colour it is given.
        .when(filled, |this| {
            this.bg(rest.background)
                .text_color(rest.foreground)
                .hover_on(row_pointer.is_on(), |hovered| {
                    hovered.bg(hover.background).text_color(hover.foreground)
                })
                .active(|active| active.bg(pressed.background).text_color(pressed.foreground))
        })
        .children(anchor)
        .children(selected_line)
        .children(checkmark)
        .child(content)
        .children(ring)
        .on_mouse_down(MouseButton::Left, {
            let state = context.state.clone();
            let value = row.value.clone();
            move |_, _, cx| {
                state.update(cx, |state, cx| {
                    let Some(index) = state.drawn_row(index, &value) else {
                        return;
                    };
                    state.pressed_from = state.rows.get(state.cursor).map(|row| row.value.clone());
                    if state.cursor != index {
                        state.cursor = index;
                        state.report_cursor(cx);
                        cx.notify();
                    }
                });
            }
        })
        .on_mouse_down(MouseButton::Right, {
            let state = context.state.clone();
            let value = row.value.clone();
            let handler = context.on_row_secondary_click.clone();
            let row_menu = context.row_menu.clone();
            move |event, window, cx| {
                let press = state.update(cx, |state, cx| {
                    let index = state.drawn_row(index, &value)?;
                    state.secondary_press(index, event.position, event.modifiers, cx)
                });
                if press.is_some()
                    && let Some(row_menu) = &row_menu
                {
                    let focus = state.read(cx).focus_handle.clone();
                    focus.focus(window, cx);
                    row_menu.update(cx, |menu, _| menu.target = Some(value.clone()));
                }
                if let (Some(press), Some(handler)) = (press, handler.as_ref()) {
                    handler(&press, window, cx);
                }
            }
        })
        .on_click({
            let state = context.state.clone();
            let value = row.value.clone();
            move |event, _, cx| {
                // The row handles the click: it does not also reach a
                // clickable element the list is in.
                cx.stop_propagation();
                let source = RowActivationSource::Pointer {
                    click_count: event.click_count(),
                };
                let modifiers = event.modifiers();
                let activation = RowActivation::new(source, modifiers);
                let secondary = modifiers.secondary(cx);
                state.update(cx, |state, cx| {
                    if let Some(index) = state.drawn_row(index, &value) {
                        state.click(index, activation, secondary, cx);
                    }
                })
            }
        });
    // The row's own box, for the keyboard's menu anchor. Measured by a
    // wrapper because an absolutely placed child of the flex row is laid
    // out against its content height, not the height the row's controls
    // give it.
    let element = match context.row_menu.clone() {
        // Only the keyboard's row needs measuring, and only it gets the
        // wrapper the canvas fills.
        Some(menu) if is_cursor => {
            let state = context.state.clone();
            div()
                .relative()
                .w_full()
                .child(element)
                .child(
                    canvas(
                        move |bounds, _, cx| {
                            if index == state.read(cx).cursor {
                                menu.read(cx).anchor.set(Some(bounds));
                            }
                        },
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .inset_0(),
                )
                .into_any_element()
        }
        _ => element.into_any_element(),
    };
    row_pointer.track(element).into_any_element()
}

impl RenderOnce for List {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let ring = cx.fluent().stroke.thick;
        let (focus_handle, mode, count) = {
            let state = self.state.read(cx);
            (state.focus_handle.clone(), state.mode, state.rows.len())
        };
        // A key changes the state, and the view that holds the list is to
        // show it: a cached one would otherwise be replayed as it was.
        crate::row::redraw_with(self.id.clone(), &self.state, window, cx);
        let type_ahead = self
            .type_ahead
            .unwrap_or_else(|| self.state.read(cx).is_type_ahead());
        if !type_ahead {
            self.state.update(cx, |state, _| state.typeahead.clear());
        }
        // A composite list is one stop of the window with the controls of
        // its rows inside it: `row::focus` keeps what that takes for as
        // long as the list is drawn here, hands on focus that a walk of the
        // tab order left on one of the list's end stops, and brings focus
        // back to the list when the control that had it goes with its row.
        // First, so that focus is where it will stay before a row is drawn.
        let mounted = self.composite.then(|| {
            let options = Options {
                tab_index: self.tab_index,
                open: false,
                stop: self.tab_stop,
            };
            focus::mount(self.id.clone(), &focus_handle, options, window, cx)
        });
        let on_list = focus_handle.is_focused(window);
        let row_menu = self.context_menu.clone();
        let row_menu_id = self.id.clone();
        let row_menu_state = row_menu.as_ref().map(|_| {
            let state = window.use_keyed_state((row_menu_id.clone(), "row-menu"), cx, |_, _| {
                RowMenuState::default()
            });
            // The keyboard's anchor is the row laid out this frame, if any.
            state.read(cx).anchor.set(None);
            state
        });
        let arrived = match &mounted {
            Some(Mounted {
                arrived,
                scope,
                moved,
                ..
            }) => {
                if let (true, Some(scope)) = (*moved, *scope) {
                    self.state
                        .update(cx, |state, cx| state.follow_focus(scope, cx));
                }
                *arrived
            }
            None => {
                let within = focus_handle.contains_focused(window, cx);
                let arrived = self.state.update(cx, |state, _| {
                    let arrived = within && !state.focus_within;
                    state.focus_within = within;
                    arrived
                });
                arrived && on_list
            }
        };
        // Focus that the keyboard brings to the list itself shows the row
        // the keyboard is on.
        if arrived && window.last_input_was_keyboard() {
            self.state.read(cx).show_cursor();
        }
        let collection = mounted.map(|mounted| mounted.collection);
        let tier = crate::size::resolve_control_size(self.size, cx);
        let context = RowContext {
            state: self.state.clone(),
            small: tier == FluentSize::Small,
            composite: self.composite,
            collection: collection.clone(),
            on_list,
            content: self.content,
            row_height: self.row_height,
            appearance: self.appearance,
            selection_indicator: self.selection_indicator,
            focus_visible: is_focus_visible(&focus_handle, window),
            on_row_secondary_click: self.on_row_secondary_click,
            row_menu: row_menu_state.clone(),
        };

        let rows = match self.row_height {
            Some(height) => {
                let paging = Paging {
                    scale: window.scale_factor(),
                    pitch: window.pixel_snap(height),
                    inset: window.pixel_snap(ring),
                };
                let (sizes, scroll_handle) = self.state.update(cx, |state, _| {
                    state.paging = Some(paging);
                    (state.sizes(height), state.scroll_handle.clone())
                });
                let host = window.use_keyed_state(self.id.clone(), cx, |_, _| RowHost);
                let rows = v_virtual_list(host, "rows", sizes, {
                    let context = context.clone();
                    move |_, range, window, cx| {
                        range
                            .enumerate()
                            .map(|(slot, index)| row(slot, index, &context, window, cx))
                            .collect::<Vec<_>>()
                    }
                })
                .track_scroll(&scroll_handle)
                .p(ring);
                // The scrolling box clips what it holds, and a row's focus
                // outline is outside the row. The box is therefore that much
                // larger than the list on every side, and padded by as much,
                // which leaves the rows where the list is.
                let rows = div()
                    .id(part::ROWS)
                    .test_support()
                    .absolute()
                    .top(-ring)
                    .right(-ring)
                    .bottom(-ring)
                    .left(-ring)
                    .child(rows);
                // On the list's own box, where `VirtualList` draws it, and
                // not the larger box the rows scroll in. That box's padding
                // is as much as it is larger, so the rows alone are what
                // scrolls past the list: each as tall as `VirtualList` lays
                // it out, snapped to the device's pixels.
                let rows_height = window.pixel_snap(height) * count as f32;
                let scrollbar = Scrollbar::new(&scroll_handle)
                    .axis(Axis::Vertical)
                    .placement(if LayoutDirection::global(cx).is_rtl() {
                        ScrollbarPlacement::BottomLeft
                    } else {
                        ScrollbarPlacement::BottomRight
                    })
                    .viewport_from_layout()
                    .scroll_size(size(px(0.), rows_height))
                    .styles(scrollbar_styles(cx))
                    .when_some(self.scrollbar_mode, Scrollbar::mode);
                vec![rows.into_any_element(), scrollbar.into_any_element()]
            }
            None => {
                self.state.update(cx, |state, _| state.paging = None);
                (0..count)
                    .map(|index| row(index, index, &context, window, cx))
                    .collect()
            }
        };

        let list = div()
            .id(self.id)
            .test_support()
            .on_key_down(crate::dialog::block_default_action_bubble)
            .role(match (self.composite, mode) {
                (true, _) => Role::Grid,
                (false, ListSelectionMode::None) => Role::List,
                (false, _) => Role::ListBox,
            })
            .when_some(self.accessibility_label, |this, label| {
                this.aria_label(label)
            })
            .when(self.composite, |this| {
                this.aria_row_count(count).aria_column_count(1)
            })
            .aria_size_of_set(count);
        let mut key_context = KeyContext::default();
        key_context.add(CONTEXT);
        let list = match &collection {
            // Its own stop, first of its place in the tab order, and what
            // binds Tab in a list that is a stop.
            Some(collection) => collection.own(list, key_context),
            None => list.key_context(key_context).track_focus(
                &focus_handle
                    .clone()
                    .tab_index(self.tab_index)
                    .tab_stop(self.tab_stop),
            ),
        };
        let list = list
            .on_action(window.listener_for(&self.state, ListState::on_up))
            .on_action(window.listener_for(&self.state, ListState::on_down))
            .on_action(window.listener_for(&self.state, ListState::on_first))
            .on_action(window.listener_for(&self.state, ListState::on_last))
            .on_action(window.listener_for(&self.state, ListState::on_page_up))
            .on_action(window.listener_for(&self.state, ListState::on_page_down))
            .on_action(window.listener_for(&self.state, ListState::on_toggle))
            .on_action(window.listener_for(&self.state, ListState::on_confirm))
            .on_action(window.listener_for(&self.state, ListState::on_cancel))
            .on_action(window.listener_for(&self.state, ListState::on_select_all))
            .on_action(window.listener_for(&self.state, ListState::on_extended_step))
            .on_action(window.listener_for(&self.state, ListState::on_extended_space))
            .when(type_ahead, |this| {
                this.on_key_down(window.listener_for(&self.state, ListState::on_key_down))
                    .child(crate::access_key::type_ahead_guard(&focus_handle))
            })
            .when_some(collection.clone(), |this, collection| {
                let on_tab = |forward: bool| {
                    let (state, collection) = (self.state.clone(), collection.clone());
                    move |window: &mut Window, cx: &mut App| {
                        tab(&state, &collection, forward, window, cx)
                    }
                };
                let on_arrow = |right: bool| {
                    let (state, collection) = (self.state.clone(), collection.clone());
                    move |window: &mut Window, cx: &mut App| {
                        arrow(&state, &collection, right, window, cx)
                    }
                };
                let (next, previous) = (on_tab(true), on_tab(false));
                let (left, right) = (on_arrow(false), on_arrow(true));
                this.on_action(move |_: &Next, window, cx| next(window, cx))
                    .on_action(move |_: &Previous, window, cx| previous(window, cx))
                    .on_action(move |_: &SelectLeft, window, cx| left(window, cx))
                    .on_action(move |_: &SelectRight, window, cx| right(window, cx))
            })
            .when(!self.composite, |this| {
                this.on_action(window.listener_for(
                    &self.state,
                    |state, _: &SelectLeft, window, cx| {
                        state.leave_row_horizontal(window, cx);
                    },
                ))
            })
            .relative()
            .flex()
            .flex_col()
            .children(rows)
            // The last of the list's place in the tab order, after every
            // control in a row.
            .children(collection.and_then(|collection| collection.end_stops()))
            .refine_style(&self.style);
        match (row_menu, row_menu_state) {
            (Some(build), Some(menu_state)) => {
                let list_state = self.state.clone();
                let clear = menu_state.clone();
                let keyboard = menu_state.clone();
                let keyboard_state = list_state.clone();
                let focus = focus_handle.clone();
                let list = list
                    .capture_any_mouse_down(move |event, _, cx| {
                        // A right press, including a Control+click on macOS
                        // that GPUI turns into one, clears the row the last
                        // press or key chose: only an enabled row sets it.
                        if event.button == MouseButton::Right {
                            clear.update(cx, |menu, _| menu.target = None);
                        }
                    })
                    .capture_action::<ShowContextMenu>(move |_, window, cx| {
                        // A menu that is open owns the key: it must not be
                        // retargeted by the row the cursor happens to be on.
                        if keyboard.read(cx).open {
                            return;
                        }
                        // A control inside a row has the key: the row menu is
                        // not the collection's while focus is not on it.
                        if !focus.is_focused(window) {
                            keyboard.update(cx, |menu, _| menu.target = None);
                            cx.propagate();
                            return;
                        }
                        let row = {
                            let state = keyboard_state.read(cx);
                            state.rows().get(state.cursor()).cloned()
                        };
                        keyboard.update(cx, |menu, _| {
                            menu.target = row
                                .filter(|row| !row.is_selection_disabled())
                                .map(|row| row.value().clone());
                        });
                    });
                let opens = menu_state.clone();
                let menu_state = menu_state.clone();
                let list_state = list_state;
                ContextMenu::new((row_menu_id, "row-menu"))
                    .with_size(tier)
                    .keyboard_bounds(menu_state.read(cx).anchor.clone())
                    .on_open_change(move |open, _, cx| {
                        opens.update(cx, |menu, _| menu.open = *open);
                    })
                    .list_with(move |window, cx| {
                        let target = {
                            let menu = menu_state.read(cx);
                            menu.target.clone()
                        };
                        let Some(target) = target else {
                            return MenuList::new();
                        };
                        let row = {
                            let list = list_state.read(cx);
                            list.rows()
                                .iter()
                                .find(|row| row.value() == &target)
                                .cloned()
                        };
                        let Some(row) = row.filter(|row| !row.is_selection_disabled()) else {
                            return MenuList::new();
                        };
                        build(&row, window, cx)
                    })
                    .host(list, window, cx)
                    .into_any_element()
            }
            _ => list.into_any_element(),
        }
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::base::Root;
    use gpui_kit::test::TestWindowExt as _;
    use gpui_kit::{AppContext as _, TestAppContext};

    use super::*;
    use crate::Button;

    #[gpui_kit::test]
    fn extended_selection_indexes_each_set_of_rows_once(cx: &mut TestAppContext) {
        let rows = || (0..50).map(|i| ListRow::new(i.to_string(), "Item"));
        let state = cx.new(|cx| {
            ListState::new(cx)
                .with_selection_mode(ListSelectionMode::Extended)
                .with_rows(rows())
        });
        state.update(cx, |state, cx| {
            for i in 1..40 {
                state.extend(ExtendedSelection::Select, i - 1, i, cx);
            }
            assert_eq!(state.index_builds, 1);
            state.set_rows(rows().rev(), cx);
            state.extend(ExtendedSelection::Extend, 10, 11, cx);
            assert_eq!(state.index_builds, 2);
            assert_eq!(state.selected(), &[SharedString::from("39"), "38".into()]);
        });
    }

    struct Fixture {
        state: Entity<ListState>,
    }

    impl Render for Fixture {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            List::new("documents", &self.state)
                .composite(true)
                .virtualized(px(24.))
                .w(px(290.))
                .h(px(120.))
                .content(|index, _, _, _| {
                    let id = SharedString::from(format!("details-{index}"));
                    Button::new(ElementId::from(id)).label("Details")
                })
        }
    }

    // `VirtualList` lays out its first row on its own to measure it, before
    // the rows in view: the keyboard's row in view is still the one that
    // holds the anchor Right and Tab go into it from, frame after frame.
    #[gpui_kit::test]
    fn the_keyboard_s_row_in_view_is_entered_from_frame_to_frame(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let state = cx.new(|cx| {
            ListState::new(cx).with_rows(
                (0..100).map(|index| ListRow::new(format!("row-{index}"), format!("Row {index}"))),
            )
        });
        let window = cx.open_window(size(px(640.), px(480.)), |window, cx| {
            let fixture = cx.new(|_| Fixture {
                state: state.clone(),
            });
            Root::new(fixture, window, cx)
        });
        state.update(cx, |state, cx| state.set_cursor(50, cx));
        let list = state.read_with(cx, |state, _| state.focus_handle.clone());
        for _ in 0..3 {
            cx.update_window(window.into(), |_, window, cx| {
                window.render_frame(cx);
                list.focus(window, cx);
                window.render_frame(cx);
                window.press("right", cx);
                window.render_frame(cx);
                assert!(!list.is_focused(window) && list.contains_focused(window, cx));
                assert_eq!(
                    window.find("details-50").focused(),
                    Some(true),
                    "Right goes into the keyboard's row"
                );
            })
            .expect("the test window is open");
        }
    }
}
