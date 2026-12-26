//! Events and navigation shared by controls whose items are rows.

use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use web_time::{Duration, Instant};

use gpui_kit::base::actions::{
    Cancel, Confirm, SelectDown, SelectFirst, SelectLast, SelectLeft, SelectPageDown, SelectPageUp,
    SelectRight, SelectUp,
};
use gpui_kit::base::active_focus_trap;
use gpui_kit::base::input::{
    EditorState, Escape as InputEscape, IndentInline, InputState, MoveDown, MoveEnd, MoveHome,
    MoveLeft, MovePageDown, MovePageUp, MoveRight, MoveToEnd, MoveToNextWord, MoveToPreviousWord,
    MoveToStart, MoveUp, OutdentInline, SelectToEnd, SelectToEndOfLine, SelectToNextWordEnd,
    SelectToPreviousWordStart, SelectToStart, SelectToStartOfLine, TextareaState,
};
use gpui_kit::{
    Action, App, ElementId, Entity, EntityId, EntityInputHandler, FocusHandle, Focusable, Global,
    InteractiveElement, KeyBinding, KeyContext, Keystroke, Modifiers, Pixels, Point, SharedString,
    Subscription, WeakFocusHandle, Window,
};

mod content;
#[cfg(any(feature = "list", feature = "datagrid", feature = "tree"))]
pub(crate) use content::RowFocus;
#[cfg(any(
    feature = "card",
    feature = "datagrid",
    feature = "list",
    feature = "nav",
    feature = "settingscard",
    feature = "table",
    feature = "tree"
))]
pub(crate) use content::content;
pub(crate) use content::{ink, with_ink};
pub(crate) mod selection;

pub(crate) mod focus;

/// How the user activated a row.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum RowActivationSource {
    /// A click on the row. GPUI also delivers an assistive technology
    /// click as a single left click (`click_count: 1`).
    Pointer {
        /// The number of consecutive clicks, starting at one.
        click_count: usize,
    },
    /// Enter on the keyboard's row.
    Enter,
    /// Space on the keyboard's row in a control where Space activates it.
    Space,
}

/// What activated a row and which modifier keys were held at the time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RowActivation {
    source: RowActivationSource,
    modifiers: Modifiers,
}

impl RowActivation {
    pub(crate) fn new(source: RowActivationSource, modifiers: Modifiers) -> Self {
        Self { source, modifiers }
    }

    /// How the row was activated, including the click count for a pointer.
    pub fn source(&self) -> RowActivationSource {
        self.source
    }

    /// The modifier keys held when the row was activated.
    pub fn modifiers(&self) -> Modifiers {
        self.modifiers
    }
}

/// A press of the secondary mouse button on a row identified by its value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RowPress {
    value: SharedString,
    position: Point<Pixels>,
    modifiers: Modifiers,
}

impl RowPress {
    pub(crate) fn new(value: SharedString, position: Point<Pixels>, modifiers: Modifiers) -> Self {
        Self {
            value,
            position,
            modifiers,
        }
    }

    /// The value of the pressed row.
    pub fn value(&self) -> &SharedString {
        &self.value
    }

    /// Where to open a context menu, in window coordinates.
    pub fn position(&self) -> Point<Pixels> {
        self.position
    }

    /// The modifier keys held when the button was pressed.
    pub fn modifiers(&self) -> Modifiers {
        self.modifiers
    }
}

/// As in Dropdown, Fluent's option collection starts a new search after 500 ms.
const TYPEAHEAD_RESET: Duration = Duration::from_millis(500);

/// The search kept by a list or tree between keystrokes.
#[derive(Default)]
pub(crate) struct TypeAhead {
    prefix: String,
    typed_at: Option<Instant>,
}

impl TypeAhead {
    /// Forgets the prefix and when it was typed: the next key starts a new
    /// search.
    pub(crate) fn clear(&mut self) {
        self.prefix.clear();
        self.typed_at = None;
    }

    /// Finds a label in visible row order. A single letter or digit searches
    /// past the cursor and wraps. Further letters refine the current match.
    /// Space belongs to the control's action and cannot be part of a prefix.
    pub(crate) fn find<T>(
        &mut self,
        key: &Keystroke,
        now: Instant,
        cursor: usize,
        rows: &[T],
        label: impl Fn(&T) -> &str,
    ) -> Option<usize> {
        let modifiers = key.modifiers;
        if rows.is_empty()
            || modifiers.control
            || modifiers.alt
            || modifiers.platform
            || modifiers.function
        {
            return None;
        }
        let mut chars = key.key_char.as_deref().unwrap_or(&key.key).chars();
        let typed = chars.next()?;
        if chars.next().is_some() || !typed.is_alphanumeric() {
            return None;
        }

        let fresh = self
            .typed_at
            .is_none_or(|at| now.saturating_duration_since(at) > TYPEAHEAD_RESET);
        self.typed_at = Some(now);

        // Repeating a single character cycles without lengthening the prefix.
        let cycle = fresh || self.prefix.chars().eq(typed.to_lowercase());
        if cycle {
            self.prefix.clear();
        }
        self.prefix.extend(typed.to_lowercase());

        let start = cursor.saturating_add(usize::from(cycle)).min(rows.len());
        (start..rows.len()).chain(0..start).find(|&ix| {
            let mut text = label(&rows[ix]).chars().flat_map(char::to_lowercase);
            self.prefix.chars().all(|ch| text.next() == Some(ch))
        })
    }
}

/// What a click or key does to an Extended selection. Space toggles,
/// except with Shift, which extends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ExtendedSelection {
    Select,
    Toggle,
    Extend,
    /// Adds the range from the anchor to the target and keeps the rest:
    /// Shift with the secondary modifier and a navigation key or a click.
    AddRange,
}

impl ExtendedSelection {
    /// The caller resolves the platform's secondary modifier. Shift alone
    /// extends; Shift with the secondary modifier adds the range, as Windows
    /// list views do.
    pub(crate) fn click(shift: bool, secondary: bool) -> Self {
        if shift && secondary {
            Self::AddRange
        } else if shift {
            Self::Extend
        } else if secondary {
            Self::Toggle
        } else {
            Self::Select
        }
    }

    /// Space: toggles, or with Shift extends the range to the keyboard's row.
    pub(crate) fn space(shift: bool) -> Self {
        if shift { Self::Extend } else { Self::Toggle }
    }

    /// With the secondary modifier alone, an arrow moves the cursor and
    /// leaves the selection and anchor in place.
    pub(crate) fn arrow(shift: bool, secondary: bool) -> Option<Self> {
        if shift {
            Some(Self::Extend)
        } else if secondary {
            None
        } else {
            Some(Self::Select)
        }
    }

    /// A navigation key (an arrow, Home, End or a page key): as
    /// [`arrow`](Self::arrow), except that Shift with the secondary modifier
    /// adds the range to the selection, as WinUI's `ListView` does.
    pub(crate) fn navigation(shift: bool, secondary: bool) -> Option<Self> {
        if shift && secondary {
            Some(Self::AddRange)
        } else {
            Self::arrow(shift, secondary)
        }
    }

    /// Whether rows the gesture does not reach keep their selection.
    pub(crate) fn keeps_the_rest(self) -> bool {
        matches!(self, Self::Toggle | Self::AddRange)
    }

    /// Whether the gesture needs the row it starts from: only a range does,
    /// when it has no anchor.
    pub(crate) fn needs_start(self) -> bool {
        matches!(self, Self::Extend | Self::AddRange)
    }

    /// The rows the gesture acts on: the target, or the range from the
    /// anchor (the cursor before the move, when there is none) to the
    /// target. Rows outside it keep their selection or lose it, as
    /// [`keeps_the_rest`](Self::keeps_the_rest) says, but are not what the
    /// gesture is about: one whose rows can none of them be selected is
    /// left undone by the caller.
    pub(crate) fn reach(
        self,
        anchor: Option<usize>,
        cursor: usize,
        target: usize,
    ) -> std::ops::RangeInclusive<usize> {
        match self {
            Self::Select | Self::Toggle => target..=target,
            Self::Extend | Self::AddRange => {
                let anchor = anchor.unwrap_or(cursor);
                anchor.min(target)..=anchor.max(target)
            }
        }
    }

    /// Returns the next anchor and selection in row order. Pass current row
    /// indices and the cursor before the move. When the anchor is gone, the
    /// first Shift gesture starts its range at that cursor.
    pub(crate) fn apply(
        self,
        selected: impl IntoIterator<Item = usize>,
        anchor: Option<usize>,
        cursor: usize,
        target: usize,
    ) -> (usize, BTreeSet<usize>) {
        match self {
            Self::Select => (target, BTreeSet::from([target])),
            Self::Toggle => {
                let mut next: BTreeSet<_> = selected.into_iter().collect();
                if !next.remove(&target) {
                    next.insert(target);
                }
                (target, next)
            }
            Self::Extend => {
                let anchor = anchor.unwrap_or(cursor);
                let range = anchor.min(target)..=anchor.max(target);
                (anchor, range.collect())
            }
            Self::AddRange => {
                let anchor = anchor.unwrap_or(cursor);
                let mut next: BTreeSet<_> = selected.into_iter().collect();
                next.extend(anchor.min(target)..=anchor.max(target));
                (anchor, next)
            }
        }
    }
}

/// Private key-context marker on every Fluent text host's frame, used to bind
/// `ComposingTab` on `"FluentTextHost > Input"`.
const TEXT_HOST_CONTEXT: &str = "FluentTextHost";

/// Private key-context marker on a single-line Fluent `Input` (including
/// `SearchBox`), used to keep Shift+Up / Shift+Down inside the field instead of
/// letting Base's `SelectUp` / `SelectDown` bubble out to a row collection.
pub(crate) const SINGLE_LINE_INPUT_CONTEXT: &str = "FluentSingleLineInput";

/// Private key-context attribute declaring which collection navigation keys a
/// focused Fluent control hands to an enclosing row collection.
const ROW_KEYS_ATTR: &str = "fluent_row_keys";
const ROW_KEYS_ALL: &str = "all";
const ROW_KEYS_UP_DOWN: &str = "up_down";
const ROW_KEYS_NONE: &str = "none";
const ROW_KEYS_POPUP: &str = "popup";

/// Private key-context attribute tying a row-key opt-in marker to the exact
/// `FocusHandle` of the control that set it so focusable children inside a
/// content slot never inherit the parent's opt-in.
const ROW_FOCUS_ATTR: &str = "fluent_row_focus";

/// Private key-context attribute placed on each row of a `List` or `Tree` to
/// verify that a focused descendant belongs to one of that collection's rows.
const ROW_OWNER_ATTR: &str = "fluent_row_owner";

/// Ancestor contexts of composite pickers, arrow groups, or nested collections
/// (Fluent and verified GPUI Kit Base contexts) that own their own arrow keys
/// and must not let an internal button or input pass arrows out to an
/// enclosing row collection.
const ROW_KEY_BARRIERS: &[&str] = &[
    // Fluent arrow groups, pickers, and multi-line hosts with their own key context.
    "FluentDataGrid",
    "FluentCalendar",
    "FluentDatePicker",
    "FluentTimePicker",
    "FluentFindBar",
    "FluentDocumentTabs",
    "FluentSpinButton",
    "FluentListbox",
    "FluentFontPicker",
    "FluentMenuBar",
    "FluentMenuList",
    "FluentTextarea",
    "FluentEditor",
    // Verified GPUI Kit (Base) arrow/picker contexts.
    "GridLayout",
    "Tree",
    "Combobox",
    "Select",
    "NumberInput",
    "TimeField",
    "ColorPicker",
];

/// Ancestor contexts of popup / overlay surfaces (Fluent and verified GPUI Kit
/// Base contexts) that block both row movement keys and leaving the underlying
/// row on Escape.
const POPUP_SURFACE_BARRIERS: &[&str] = &[
    // Fluent popup / overlay surfaces.
    "FluentMenu",
    "FluentDrawer",
    "FluentToaster",
    // Verified GPUI Kit (Base) popup / overlay surfaces.
    "PopoverContent",
    "Dialog",
    "Sheet",
];

/// Tracks which `InputState` entity ids are currently unmarking via Escape
/// inside [`guard_composing`] so editable pickers ignore that Escape-induced
/// `InputEvent::Change` without suppressing the event for other subscribers.
#[derive(Default)]
struct EscapeUnmarking {
    counts: RefCell<HashMap<EntityId, usize>>,
}

impl Global for EscapeUnmarking {}

impl EscapeUnmarking {
    fn mark(&self, id: EntityId) {
        *self.counts.borrow_mut().entry(id).or_insert(0) += 1;
    }

    fn unmark(&self, id: EntityId) {
        let mut counts = self.counts.borrow_mut();
        if let Some(count) = counts.get_mut(&id) {
            *count = count.saturating_sub(1);
            if *count == 0 {
                counts.remove(&id);
            }
        }
    }

    fn contains(&self, id: EntityId) -> bool {
        self.counts.borrow().get(&id).copied().unwrap_or(0) > 0
    }
}

/// Whether `input_id` is currently delivering a `Change` caused by Escape
/// unmarking its composing text.
pub(crate) fn is_unmarking_on_escape(input_id: EntityId, cx: &App) -> bool {
    cx.try_global::<EscapeUnmarking>()
        .is_some_and(|state| state.contains(input_id))
}

/// Maps each flagged control's stable slot id to its exact `FocusHandle` so
/// `can_take_row_key` verifies exact focus at dispatch time even across cached
/// views and focus changes with no redraw.
struct RowKeyHandlesInner {
    entries: HashMap<u64, WeakFocusHandle>,
    next_prune: usize,
}

impl Default for RowKeyHandlesInner {
    fn default() -> Self {
        Self {
            entries: HashMap::new(),
            next_prune: 256,
        }
    }
}

#[derive(Default)]
struct RowKeyHandles {
    inner: RefCell<RowKeyHandlesInner>,
}

impl Global for RowKeyHandles {}

/// Keyed entity whose `EntityId` identifies one mounted flagged control across
/// frames without keeping its `FocusHandle` alive after unmount.
struct RowKeySlot;

fn register_row_key_focus_id(id: u64, focus_handle: &FocusHandle, cx: &mut App) {
    if !cx.has_global::<RowKeyHandles>() {
        cx.set_global(RowKeyHandles::default());
    }
    let mut handles = cx.global::<RowKeyHandles>().inner.borrow_mut();
    handles.entries.insert(id, focus_handle.downgrade());
    if handles.entries.len() >= handles.next_prune {
        handles.entries.retain(|_, weak| weak.upgrade().is_some());
        handles.next_prune = (handles.entries.len() * 2).max(256);
    }
}

fn is_exact_row_key_focus(ctx: &KeyContext, window: &Window, cx: &App) -> bool {
    let Some(id) = ctx
        .get(ROW_FOCUS_ATTR)
        .and_then(|value| value.as_ref().parse::<u64>().ok())
    else {
        return false;
    };
    cx.try_global::<RowKeyHandles>()
        .and_then(|handles| {
            handles
                .inner
                .borrow()
                .entries
                .get(&id)
                .and_then(WeakFocusHandle::upgrade)
        })
        .is_some_and(|handle| handle.is_focused(window))
}

fn is_popup_barrier(ctx: &KeyContext) -> bool {
    ctx.get(ROW_KEYS_ATTR).map(SharedString::as_ref) == Some(ROW_KEYS_POPUP)
        || POPUP_SURFACE_BARRIERS
            .iter()
            .any(|barrier| ctx.contains(barrier))
}

fn is_row_key_barrier(ctx: &KeyContext) -> bool {
    ctx.get(ROW_KEYS_ATTR).map(SharedString::as_ref) == Some(ROW_KEYS_NONE)
        || is_popup_barrier(ctx)
        || ROW_KEY_BARRIERS.iter().any(|barrier| ctx.contains(barrier))
}

fn is_in_active_row(window: &Window) -> bool {
    let stack = window.context_stack();
    let Some(row_ix) = stack
        .iter()
        .rposition(|ctx| ctx.get(ROW_OWNER_ATTR).is_some())
    else {
        return false;
    };
    !stack[row_ix + 1..].iter().any(is_row_key_barrier)
}

/// Consumes Tab / Shift+Tab while a Fluent text host has marked text.
#[derive(Clone, Debug, PartialEq, Eq, Action)]
#[action(namespace = fluent_row_keys, no_json, no_register)]
struct ComposingTab;

/// Keeps Shift+Up / Shift+Down in a single-line field.
#[derive(Clone, Debug, PartialEq, Eq, Action)]
#[action(namespace = fluent_row_keys, no_json, no_register)]
struct SingleLineShiftArrow;

/// Binds the private text-host composition and single-line arrow guards.
///
/// Runs after `gpui_kit::base::init` and every component `init` so these
/// bindings rank ahead of Base's `"Input"` bindings (and `Textarea`/`Editor`'s
/// `Unbind`s) at the editor's own depth.
pub(crate) fn init(cx: &mut App) {
    if !cx.has_global::<RowKeyHandles>() {
        cx.set_global(RowKeyHandles::default());
    }
    if !cx.has_global::<EscapeUnmarking>() {
        cx.set_global(EscapeUnmarking::default());
    }
    let text_host = format!("{TEXT_HOST_CONTEXT} > Input");
    let single_line = format!("{SINGLE_LINE_INPUT_CONTEXT} > Input");
    cx.bind_keys([
        KeyBinding::new("tab", ComposingTab, Some(&text_host)),
        KeyBinding::new("shift-tab", ComposingTab, Some(&text_host)),
        KeyBinding::new("shift-up", SingleLineShiftArrow, Some(&single_line)),
        KeyBinding::new("shift-down", SingleLineShiftArrow, Some(&single_line)),
    ]);
}

/// Builds a [`KeyContext`] carrying `TEXT_HOST_CONTEXT` plus any additional
/// context names the host already uses on the same element.
fn text_host_context(extra_contexts: &[&str]) -> KeyContext {
    let mut ctx = KeyContext::default();
    for name in extra_contexts {
        ctx.add(*name);
    }
    ctx.add(TEXT_HOST_CONTEXT);
    ctx
}

/// A Base text-editor state that can report live IME composition and unmark
/// its preedit range.
pub(crate) trait ComposingHost: EntityInputHandler + Focusable + 'static {
    fn is_composing(&self) -> bool;
    /// Selects the whole text of a field of one line. A text of several lines
    /// keeps its caret.
    fn select_line(&mut self, _: &mut Window, _: &mut gpui_kit::Context<Self>) {}
}

impl ComposingHost for InputState {
    fn is_composing(&self) -> bool {
        InputState::is_composing(self)
    }

    fn select_line(&mut self, window: &mut Window, cx: &mut gpui_kit::Context<Self>) {
        if !self.is_multi_line() {
            self.select_all(window, cx);
        }
    }
}

impl ComposingHost for TextareaState {
    fn is_composing(&self) -> bool {
        TextareaState::is_composing(self)
    }
}

impl ComposingHost for EditorState {
    fn is_composing(&self) -> bool {
        EditorState::is_composing(self)
    }
}

/// Whether `state` currently owns focus in `window` and has marked (composing)
/// text. Read live at dispatch; nothing is stored between events.
fn is_active_composing<S: ComposingHost>(state: &Entity<S>, window: &Window, cx: &App) -> bool {
    let state = state.read(cx);
    state.focus_handle(cx).is_focused(window) && state.is_composing()
}

/// The editor of a text host, for the window's access keys.
struct HostEditor<S>(Entity<S>);

impl<S: ComposingHost> crate::access_key::Editor for HostEditor<S> {
    fn is_focused(&self, window: &Window, cx: &App) -> bool {
        self.0.read(cx).focus_handle(cx).is_focused(window)
    }

    fn is_composing(&self, window: &Window, cx: &App) -> bool {
        is_active_composing(&self.0, window, cx)
    }

    fn select_line(&self, window: &mut Window, cx: &mut App) {
        let state = self.0.read(cx);
        if state.focus_handle(cx).is_focused(window) && !state.is_composing() {
            self.0.update(cx, |state, cx| state.select_line(window, cx));
        }
    }
}

/// Captures an action while `state` is focused and composing, stopping
/// propagation so neither the host's popup/stepper nor any ancestor collection
/// acts on it.
fn capture_while_composing<E, S, A>(element: E, state: &Entity<S>) -> E
where
    E: InteractiveElement,
    S: ComposingHost,
    A: gpui_kit::Action,
{
    let state = state.clone();
    element.capture_action(move |_: &A, window, cx| {
        if is_active_composing(&state, window, cx) {
            cx.stop_propagation();
        }
    })
}

/// Unmarks `state` in response to Escape while marking the entity id in
/// [`EscapeUnmarking`] until GPUI finishes flushing the resulting
/// `InputEvent::Change` effect.
fn unmark_on_escape<S: ComposingHost>(state: &Entity<S>, window: &mut Window, cx: &mut App) {
    let id = state.entity_id();
    if !cx.has_global::<EscapeUnmarking>() {
        cx.set_global(EscapeUnmarking::default());
    }
    cx.global::<EscapeUnmarking>().mark(id);
    state.update(cx, |state, cx| state.unmark_text(window, cx));
    cx.defer(move |cx| {
        if let Some(unmarking) = cx.try_global::<EscapeUnmarking>() {
            unmarking.unmark(id);
        }
    });
}

/// Captures `Confirm` while `state` is focused and composing so an editable
/// picker does not open a closed popup or commit an active option on marked
/// Enter. Not attached to standalone `Input` so outside-dialog `Confirm`
/// propagation is preserved.
pub(crate) fn guard_composing_confirm<E: InteractiveElement, S: ComposingHost>(
    element: E,
    state: &Entity<S>,
) -> E {
    capture_while_composing::<_, _, Confirm>(element, state)
}

/// Guards a Fluent text host so that while its editor has marked (composing)
/// text, no collection or host navigation key acts: movement and Tab /
/// Shift+Tab are consumed, and Escape unmarks the text once and is consumed.
///
/// Must be attached before the host's own capture handlers so marked text wins.
/// Pass any context names the same element already needs in `extra_contexts`
/// because `InteractiveElement::key_context` replaces an element's context.
///
/// `Enter` / `Confirm` is deliberately not captured here: collection owners
/// already gate activation on exact owner focus, `Dialog` checks
/// `is_composing()` in its default-action handler, editable pickers add
/// [`guard_composing_confirm`], and an `Input` outside a `Dialog` is expected
/// to keep propagating `Confirm` to an ancestor.
pub(crate) fn guard_composing<E: InteractiveElement, S: ComposingHost>(
    element: E,
    state: &Entity<S>,
    extra_contexts: &[&str],
    window: &Window,
    cx: &App,
) -> E {
    let element = element.key_context(text_host_context(extra_contexts));
    let escape_state = state.clone();
    let cancel_state = state.clone();
    let tab_state = state.clone();
    let editor: std::rc::Rc<dyn crate::access_key::Editor> =
        std::rc::Rc::new(HostEditor(state.clone()));
    crate::access_key::add_editor(&editor, window, cx);
    let element = element
        // Asked for as long as the element is drawn.
        .capture_key_down(move |_, _, _| {
            let _held = &editor;
        })
        .capture_action(move |_: &InputEscape, window, cx| {
            if is_active_composing(&escape_state, window, cx) {
                unmark_on_escape(&escape_state, window, cx);
                cx.stop_propagation();
            }
        })
        .capture_action(move |_: &Cancel, window, cx| {
            if is_active_composing(&cancel_state, window, cx) {
                unmark_on_escape(&cancel_state, window, cx);
                cx.stop_propagation();
            }
        })
        .on_action(move |_: &ComposingTab, window, cx| {
            if !is_active_composing(&tab_state, window, cx) {
                cx.propagate();
            }
        });
    let element = capture_while_composing::<_, _, MoveUp>(element, state);
    let element = capture_while_composing::<_, _, MoveDown>(element, state);
    let element = capture_while_composing::<_, _, MoveLeft>(element, state);
    let element = capture_while_composing::<_, _, MoveRight>(element, state);
    let element = capture_while_composing::<_, _, MoveHome>(element, state);
    let element = capture_while_composing::<_, _, MoveEnd>(element, state);
    let element = capture_while_composing::<_, _, MovePageUp>(element, state);
    let element = capture_while_composing::<_, _, MovePageDown>(element, state);
    let element = capture_while_composing::<_, _, MoveToStart>(element, state);
    let element = capture_while_composing::<_, _, MoveToEnd>(element, state);
    let element = capture_while_composing::<_, _, MoveToPreviousWord>(element, state);
    let element = capture_while_composing::<_, _, MoveToNextWord>(element, state);
    let element = capture_while_composing::<_, _, SelectUp>(element, state);
    let element = capture_while_composing::<_, _, SelectDown>(element, state);
    let element = capture_while_composing::<_, _, SelectLeft>(element, state);
    let element = capture_while_composing::<_, _, SelectRight>(element, state);
    let element = capture_while_composing::<_, _, SelectFirst>(element, state);
    let element = capture_while_composing::<_, _, SelectLast>(element, state);
    let element = capture_while_composing::<_, _, SelectPageUp>(element, state);
    let element = capture_while_composing::<_, _, SelectPageDown>(element, state);
    let element = capture_while_composing::<_, _, SelectToStartOfLine>(element, state);
    let element = capture_while_composing::<_, _, SelectToEndOfLine>(element, state);
    let element = capture_while_composing::<_, _, SelectToStart>(element, state);
    let element = capture_while_composing::<_, _, SelectToEnd>(element, state);
    let element = capture_while_composing::<_, _, SelectToPreviousWordStart>(element, state);
    let element = capture_while_composing::<_, _, SelectToNextWordEnd>(element, state);
    let element = capture_while_composing::<_, _, IndentInline>(element, state);
    capture_while_composing::<_, _, OutdentInline>(element, state)
}

/// Keeps `Shift+Up` and `Shift+Down` inside a single-line `InputState`
/// when the field sits in an active `List` or `Tree` row. Outside any row (or
/// inside a barrier such as a picker or popup), the action propagates so Base's
/// `SelectUp` / `SelectDown` still reaches ancestors once as on `main`.
/// Never call this on multi-line hosts (`Textarea`, `Editor`, or multi-line
/// `InputState`). The caller includes [`SINGLE_LINE_INPUT_CONTEXT`] in the
/// element's key context.
pub(crate) fn handle_single_line_shift_arrows<E: InteractiveElement>(
    element: E,
    state: &Entity<InputState>,
) -> E {
    let state = state.clone();
    element.on_action(move |_: &SingleLineShiftArrow, window, cx| {
        let s = state.read(cx);
        if !(is_in_active_row(window)
            && s.focus_handle(cx).is_focused(window)
            && !s.is_multi_line())
        {
            cx.propagate();
        }
    })
}

/// Which category of row-collection navigation key is being checked against
/// the focused control inside a row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RowKey {
    /// Plain Up / Down.
    VerticalArrow,
    /// Home / End / Page Up / Page Down.
    VerticalJump,
    /// Left / Right.
    HorizontalArrow,
}

/// Registers a flagged control's exact `FocusHandle` under a stable keyed slot
/// id for [`allow_row_keys`]. Call before borrowing `cx.fluent()`.
pub(crate) fn register_row_key_focus(
    key: impl Into<ElementId>,
    focus_handle: &FocusHandle,
    window: &mut Window,
    cx: &mut App,
) -> u64 {
    let slot = window.use_keyed_state((key.into(), "fluent-row-keys"), cx, |_, _| RowKeySlot);
    let id = slot.entity_id().as_u64();
    register_row_key_focus_id(id, focus_handle, cx);
    id
}

/// Marks a focused interactive Fluent control that does not use arrow, Home,
/// End, or Page keys (`Button` and its kinds, `Checkbox`, `Switch`, `Link`),
/// tied to `focus_id` from [`register_row_key_focus`] so focusable children
/// inside content slots never inherit the flag.
pub(crate) fn allow_row_keys<E: InteractiveElement>(element: E, focus_id: u64) -> E {
    let mut ctx = KeyContext::default();
    ctx.set(ROW_KEYS_ATTR, ROW_KEYS_ALL);
    ctx.set(ROW_FOCUS_ATTR, focus_id.to_string());
    element.key_context(ctx)
}

/// Marks a standalone single-line text field (`Input`, `SearchBox`) as handing
/// plain `Up` / `Down` to an enclosing row collection while keeping Home, End,
/// Page Up/Down, and horizontal arrows, tied to `focus_handle` so focusable
/// children in slots never inherit it.
pub(crate) fn allow_row_vertical_arrows<E: InteractiveElement>(
    element: E,
    state_id: EntityId,
    focus_handle: &FocusHandle,
    cx: &mut App,
) -> E {
    let id = state_id.as_u64();
    register_row_key_focus_id(id, focus_handle, cx);
    let mut ctx = KeyContext::default();
    ctx.set(ROW_KEYS_ATTR, ROW_KEYS_UP_DOWN);
    ctx.set(ROW_FOCUS_ATTR, id.to_string());
    element.key_context(ctx)
}

/// Marks a container or arrow-using group so an internal button or input never
/// passes arrows, Home, End, or Page keys out past it to a row collection.
pub(crate) fn block_row_keys<E: InteractiveElement>(element: E) -> E {
    let mut ctx = KeyContext::default();
    ctx.set(ROW_KEYS_ATTR, ROW_KEYS_NONE);
    element.key_context(ctx)
}

/// Marks a popup or overlay surface whose content sits in a row's dispatch
/// path so neither row movement keys nor leaving the row on Escape can escape
/// out to the collection underneath.
pub(crate) fn block_popup_row_keys<E: InteractiveElement>(element: E) -> E {
    let mut ctx = KeyContext::default();
    ctx.set(ROW_KEYS_ATTR, ROW_KEYS_POPUP);
    element.key_context(ctx)
}

/// What [`redraw_with`] keeps for one place a collection is drawn in.
struct Redraw {
    state: EntityId,
    view: EntityId,
    _subscription: Option<Subscription>,
}

/// Has the view that is being drawn drawn again whenever `state` says it
/// changed, for as long as the collection is drawn here under `key`.
///
/// If the view has the state's id, GPUI already redraws it. Observing
/// the state would make the view notify itself forever.
///
/// For a view with a different id, GPUI draws a window again when the
/// state changes, since the window read it, but it builds again only the
/// views that changed themselves: one that is cached and merely holds the
/// collection is replayed, and shows the row the keyboard was on before
/// the key. An application would have to observe the state from that view
/// to see the key at all. This does it for the application, as GPUI does
/// for the state an element keeps (`Window::use_keyed_state`).
///
/// Each place the state is drawn keeps its own observation, of its own
/// view, so a state drawn twice, or in two windows, is drawn again in
/// each. The observation goes when the collection is no longer drawn
/// there, and it is made again when another state, or another view, is
/// drawn under the same key. Nothing runs until the state changes.
pub(crate) fn redraw_with<T: 'static>(
    key: impl Into<ElementId>,
    state: &Entity<T>,
    window: &mut Window,
    cx: &mut App,
) {
    let (state_id, view) = (state.entity_id(), window.current_view());
    let observe = |cx: &mut App| Redraw {
        state: state_id,
        view,
        _subscription: (state_id != view).then(|| cx.observe(state, move |_, cx| cx.notify(view))),
    };
    let kept = window.use_keyed_state(key, cx, |_, cx| observe(cx));
    let stale = {
        let kept = kept.read(cx);
        kept.state != state_id || kept.view != view
    };
    if stale {
        let redraw = observe(cx);
        kept.update(cx, |kept, _| *kept = redraw);
    }
}

/// Marks a `List` or `Tree` row with its owner's entity id so the collection
/// can verify that a focused descendant belongs to one of its own rows.
pub(crate) fn mark_row_owner<E: InteractiveElement>(element: E, owner: EntityId) -> E {
    element.key_context(row_owner_context(KeyContext::default(), owner))
}

/// The key context [`mark_row_owner`] sets, added to `ctx`: for a row that
/// has a key context of its own, as an element keeps only one.
pub(crate) fn row_owner_context(mut ctx: KeyContext, owner: EntityId) -> KeyContext {
    ctx.set(ROW_OWNER_ATTR, owner.as_u64().to_string());
    ctx
}

/// Whether `owner_id` may act on `key` arriving at `owner_focus`.
///
/// - Exact owner focus: always allowed.
/// - Focus outside `owner_focus` (explicit `dispatch_action` from code onto
///   the owner's handle): allowed.
/// - Focus on a descendant inside `owner_focus`: allowed only when no inner
///   focus trap isolates focus from `owner_focus`, the innermost marked row
///   belongs to `owner_id`, no barrier container or popup surface lies between
///   the row and the focused control, and the exact focused control itself
///   carries a matching `fluent_row_keys` marker.
pub(crate) fn can_take_row_key(
    owner_id: EntityId,
    owner_focus: &FocusHandle,
    key: RowKey,
    window: &Window,
    cx: &App,
) -> bool {
    if owner_focus.is_focused(window) || !owner_focus.contains_focused(window, cx) {
        return true;
    }
    if active_focus_trap(window, cx).is_some_and(|trap| !trap.contains(owner_focus, window)) {
        return false;
    }
    let stack = window.context_stack();
    let Some(row_ix) = stack
        .iter()
        .rposition(|ctx| ctx.get(ROW_OWNER_ATTR).is_some())
    else {
        return false;
    };
    let expected_owner = owner_id.as_u64().to_string();
    if stack[row_ix].get(ROW_OWNER_ATTR).map(SharedString::as_ref) != Some(expected_owner.as_str())
    {
        return false;
    }
    let tail = &stack[row_ix + 1..];
    if tail.iter().any(is_row_key_barrier) {
        return false;
    }
    if let Some(last) = tail.last()
        && last.get(ROW_KEYS_ATTR).map(SharedString::as_ref) == Some(ROW_KEYS_ALL)
    {
        return is_exact_row_key_focus(last, window, cx);
    }
    key == RowKey::VerticalArrow
        && tail.len() >= 2
        && tail.last().is_some_and(|ctx| ctx.contains("Input"))
        && tail[tail.len() - 2]
            .get(ROW_KEYS_ATTR)
            .map(SharedString::as_ref)
            == Some(ROW_KEYS_UP_DOWN)
        && is_exact_row_key_focus(&tail[tail.len() - 2], window, cx)
}

/// Whether an unhandled `Cancel` (Escape) from a descendant inside `owner_focus`
/// may return focus to the owner.
pub(crate) fn can_leave_row_on_cancel(
    owner_id: EntityId,
    owner_focus: &FocusHandle,
    window: &Window,
    cx: &App,
) -> bool {
    if owner_focus.is_focused(window) || !owner_focus.contains_focused(window, cx) {
        return false;
    }
    if active_focus_trap(window, cx).is_some_and(|trap| !trap.contains(owner_focus, window)) {
        return false;
    }
    let stack = window.context_stack();
    let Some(row_ix) = stack
        .iter()
        .rposition(|ctx| ctx.get(ROW_OWNER_ATTR).is_some())
    else {
        return false;
    };
    let expected_owner = owner_id.as_u64().to_string();
    if stack[row_ix].get(ROW_OWNER_ATTR).map(SharedString::as_ref) != Some(expected_owner.as_str())
    {
        return false;
    }
    !stack[row_ix + 1..].iter().any(is_popup_barrier)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn activation_keeps_the_source_and_modifiers() {
        for source in [
            RowActivationSource::Pointer { click_count: 2 },
            RowActivationSource::Enter,
            RowActivationSource::Space,
        ] {
            let activation = RowActivation::new(source, Modifiers::shift());
            assert_eq!(activation.source(), source);
            assert_eq!(activation.modifiers(), Modifiers::shift());
        }
    }

    #[test]
    fn a_secondary_press_keeps_the_value_position_and_modifiers() {
        let position = Point::new(Pixels::ZERO, Pixels::MAX);
        let press = RowPress::new("files".into(), position, Modifiers::control());
        assert_eq!(press.value().as_str(), "files");
        assert_eq!(press.position(), position);
        assert_eq!(press.modifiers(), Modifiers::control());
    }

    fn key(text: &str) -> Keystroke {
        Keystroke {
            key: text.into(),
            ..Default::default()
        }
    }

    #[test]
    fn a_prefix_refines_the_current_match_until_the_last_key_times_out() {
        let mut search = TypeAhead::default();
        let rows = ["Box", "Bar", "Barn", "Yellow"];
        let start = Instant::now();
        let step = Duration::from_millis(400);
        let mut find = |text, cursor, at| search.find(&key(text), at, cursor, &rows, |s| s);
        assert_eq!(find("b", 3, start), Some(0));
        assert_eq!(find("A", 0, start + step), Some(1));
        assert_eq!(find("r", 1, start + step * 2), Some(1));
        assert_eq!(find("y", 1, start + step * 4), Some(3));
    }

    #[test]
    fn repeating_one_letter_cycles_and_wraps_before_refining() {
        let mut search = TypeAhead::default();
        let rows = ["Été", "Étude", "Écho"];
        let now = Instant::now();
        let mut find = |text, cursor| search.find(&key(text), now, cursor, &rows, |s| s);
        assert_eq!(find("é", 1), Some(2));
        assert_eq!(find("É", 2), Some(0));
        assert_eq!(find("é", 0), Some(1));
        assert_eq!(find("c", 1), Some(2));
    }

    #[test]
    fn shortcuts_space_and_named_keys_leave_the_prefix_alone() {
        let mut search = TypeAhead::default();
        let rows = ["A1", "A2"];
        let now = Instant::now();
        let mut find = |key| search.find(&key, now, 0, &rows, |s| s);
        assert_eq!(find(key("a")), Some(1));
        assert_eq!(find(key(" ")), None);
        assert_eq!(find(key("down")), None);
        assert_eq!(
            find(Keystroke {
                modifiers: Modifiers::control(),
                ..key("2")
            }),
            None
        );
        assert_eq!(
            find(Keystroke {
                key_char: Some("1".into()),
                ..key("2")
            }),
            Some(0)
        );
    }

    #[test]
    fn an_empty_list_or_a_missing_prefix_has_no_match() {
        let mut search = TypeAhead::default();
        let now = Instant::now();
        let rows: [&str; 0] = [];
        assert_eq!(search.find(&key("a"), now, 0, &rows, |s| s), None);
        assert_eq!(search.find(&key("x"), now, 0, &["Box"], |s| s), None);
    }

    #[test]
    fn a_plain_click_or_arrow_replaces_the_selection_and_anchor() {
        let click = ExtendedSelection::click(false, false);
        assert_eq!(ExtendedSelection::arrow(false, false), Some(click));
        assert_eq!(click.apply([0, 2], Some(2), 2, 1), (1, BTreeSet::from([1])));
    }

    #[test]
    fn a_secondary_shift_click_adds_a_range_and_keeps_the_anchor() {
        let add = ExtendedSelection::click(true, true);
        assert_eq!(add, ExtendedSelection::AddRange);
        assert_eq!(
            add.apply([0, 9], Some(4), 4, 6),
            (4, BTreeSet::from([0, 4, 5, 6, 9]))
        );
        // Shift alone still replaces.
        assert_eq!(
            ExtendedSelection::click(true, false),
            ExtendedSelection::Extend
        );
    }

    #[test]
    fn space_toggles_or_extends_with_shift() {
        assert_eq!(ExtendedSelection::space(false), ExtendedSelection::Toggle);
        assert_eq!(ExtendedSelection::space(true), ExtendedSelection::Extend);
    }

    #[test]
    fn secondary_click_and_space_toggle_one_row_and_secondary_arrow_only_moves() {
        let click = ExtendedSelection::click(false, true);
        assert_eq!(click, ExtendedSelection::Toggle);
        let (anchor, selected) = click.apply([2], Some(2), 2, 0);
        assert_eq!(anchor, 0);
        assert_eq!(selected, BTreeSet::from([0, 2]));
        assert_eq!(
            ExtendedSelection::Toggle.apply(selected, Some(anchor), 0, 2),
            (2, BTreeSet::from([0]))
        );
        assert_eq!(ExtendedSelection::arrow(false, true), None);
    }

    #[test]
    fn secondary_shift_adds_a_range_from_the_anchor_and_keeps_the_rest() {
        let add = ExtendedSelection::navigation(true, true);
        assert_eq!(add, Some(ExtendedSelection::AddRange));
        let add = add.unwrap();
        assert!(add.keeps_the_rest());
        // Rows 0 and 9 stay; 4 to 6 join, from the anchor at 4.
        assert_eq!(
            add.apply([0, 9], Some(4), 4, 6),
            (4, BTreeSet::from([0, 4, 5, 6, 9]))
        );
        // Backwards from the anchor, which stays.
        assert_eq!(
            add.apply([9], Some(4), 6, 2),
            (4, BTreeSet::from([2, 3, 4, 9]))
        );
        // With no anchor the range starts at the cursor before the move.
        assert_eq!(add.apply([], None, 1, 3), (1, BTreeSet::from([1, 2, 3])));
    }

    #[test]
    fn a_navigation_key_is_an_arrow_without_both_modifiers() {
        for (shift, secondary) in [(false, false), (true, false), (false, true)] {
            assert_eq!(
                ExtendedSelection::navigation(shift, secondary),
                ExtendedSelection::arrow(shift, secondary)
            );
        }
        assert!(!ExtendedSelection::Select.keeps_the_rest());
        assert!(!ExtendedSelection::Extend.keeps_the_rest());
        assert!(ExtendedSelection::Toggle.keeps_the_rest());
    }

    #[test]
    fn shift_click_and_arrows_shrink_and_reverse_a_range_from_the_same_anchor() {
        let extend = ExtendedSelection::click(true, false);
        assert_eq!(ExtendedSelection::arrow(true, false), Some(extend));
        let (anchor, selected) = extend.apply([4], None, 2, 0);
        assert_eq!(anchor, 2);
        assert_eq!(selected, BTreeSet::from([0, 1, 2]));
        let (anchor, selected) = extend.apply(selected, Some(anchor), 0, 1);
        assert_eq!(anchor, 2);
        assert_eq!(selected, BTreeSet::from([1, 2]));
        assert_eq!(
            extend.apply(selected, Some(anchor), 1, 3),
            (2, BTreeSet::from([2, 3]))
        );
    }

    #[test]
    fn a_gesture_reaches_its_target_or_the_range_from_its_anchor() {
        assert_eq!(ExtendedSelection::Select.reach(Some(0), 1, 3), 3..=3);
        assert_eq!(ExtendedSelection::Toggle.reach(Some(0), 1, 3), 3..=3);
        assert_eq!(ExtendedSelection::Extend.reach(Some(4), 1, 2), 2..=4);
        assert_eq!(ExtendedSelection::AddRange.reach(None, 1, 3), 1..=3);
        assert!(!ExtendedSelection::Select.needs_start());
        assert!(!ExtendedSelection::Toggle.needs_start());
        assert!(ExtendedSelection::Extend.needs_start());
        assert!(ExtendedSelection::AddRange.needs_start());
    }
}
