//! Dialog: a surface over the window that asks for a decision or holds a
//! short task, with the handle that opens and closes it.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::panic::Location;
use std::rc::{Rc, Weak};

use fluent_assets::IconName;
use fluent_theme::{ActiveFluentTheme as _, FluentTheme};
use gpui_kit::base::actions::Cancel;
use gpui_kit::base::input::Enter;
use gpui_kit::base::{
    DialogBackdrop, DialogClose, DialogDescription, DialogPopup, DialogTitle,
    FocusTrapElement as _, LayoutDirection, LogicalStyledExt as _, Scrollbar, ScrollbarMode,
    ScrollbarPlacement, StyledExt as _, TestSupportExt as _, v_flex,
};
use gpui_kit::{
    AnyElement, App, Bounds, ClickEvent, DispatchPhase, Element, ElementId, Empty, Entity,
    EntityId, FocusHandle, Focusable as _, FontFeatures, Global, GlobalElementId,
    InspectorElementId, InteractiveElement as _, IntoElement, KeyDownEvent, KeyUpEvent,
    KeyboardButton, KeyboardClickEvent, LayoutId, MouseButton, ParentElement as _, Pixels,
    RenderOnce, Role, ScrollHandle, SharedString, StatefulInteractiveElement as _, StyleRefinement,
    Styled, Subscription, WeakEntity, WeakFocusHandle, Window, WindowId, anchored, canvas,
    deferred, div, point, prelude::FluentBuilder as _, px,
};
use smallvec::SmallVec;

/// Whether a dialog is open, kept by the view that draws it: Base's handle,
/// exported here because [`Dialog::new`] takes one. `DialogHandle::new(false)`
/// is a closed dialog; `open` and `close` change it.
pub use gpui_kit::base::DialogHandle;

use crate::access_key::AccessKeyReach;
use crate::button::ClickHandler;
use crate::focus_validation::{SurfaceGuard, SurfaceKind, WindowNotes};
use crate::icon::dismiss_icon;
use crate::layer::{self, in_layer};
use crate::root::{window_content_insets, window_corner_radii};
use crate::size::is_compact;
use crate::{Button, ButtonAppearance, FluentSize, InputState, Sizable as _, Text, TextRole};

/// The key context Base binds Escape and Enter in.
const KEY_CONTEXT: &str = "Dialog";

/// The element ids of a dialog's parts.
///
/// With `test-support` each part is observed under its id, so a UI test or
/// the screenshot harness can find the box the part was laid out at. The names
/// follow Fluent UI React's: `DialogSurface`, `DialogBody`, `DialogTitle`,
/// `DialogContent` and `DialogActions`.
pub mod part {
    /// The scrim over the window.
    pub const BACKDROP: &str = "fluent-dialog-backdrop";
    /// The surface: the box that carries the fill, the stroke, the corner
    /// radius, the padding and the shadow.
    pub const SURFACE: &str = "fluent-dialog-surface";
    /// The surface's content: the title, the content and the actions.
    pub const BODY: &str = "fluent-dialog-body";
    /// The title's text box.
    pub const TITLE: &str = "fluent-dialog-title";
    /// The close button in the title row.
    pub const CLOSE: &str = "fluent-dialog-close";
    /// The description and the caller's content.
    pub const CONTENT: &str = "fluent-dialog-content";
    /// The description's text box: a label a screen reader reads.
    pub const DESCRIPTION: &str = "fluent-dialog-description";
    /// The group of action buttons at the end of the action row: Fluent's
    /// `DialogActions`, whose position is `end` by default.
    pub const ACTIONS: &str = "fluent-dialog-actions";
    /// The group of action buttons at the start of the action row, when the
    /// dialog has [`start_action`](super::Dialog::start_action)s: Fluent's
    /// `DialogActions position="start"`.
    pub const ACTIONS_START: &str = "fluent-dialog-actions-start";
}

/// How a [`Dialog`] treats the rest of the window while it is open.
///
/// Fluent may add other modal types (such as `alert`), so a `match` on this
/// outside the library needs a wildcard arm.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum DialogModalType {
    /// A backdrop covers the window, focus is trapped inside, and Escape or
    /// a press on the backdrop closes the dialog. The default.
    #[default]
    Modal,
    /// No backdrop. Tab can leave the dialog unless a modal is open below
    /// it. Escape closes the dialog while focus is inside it, and clicking
    /// outside leaves it open.
    NonModal,
}

/// A Fluent 2 dialog.
///
/// [`gpui_kit::base::Dialog`] supplies the modal focus trap, backdrop dismissal
/// and keyboard dispatch. The Fluent dialog moves and restores focus in both
/// modes and stacks open dialogs by open order regardless of render order. A
/// non-modal dialog handles Escape within its own focus scope.
///
/// The dialog is rendered by the view that owns it, open or not, and its open
/// state lives in a [`DialogHandle`] the view keeps:
///
/// ```ignore
/// struct Settings { dialog: DialogHandle }
///
/// Dialog::new("rename", &self.dialog)
///     .title("Rename project")
///     .child(Input::new(&self.name))
///     .action(Button::new("cancel").label("Cancel"))
///     .default_action(Button::new("save").primary().label("Save"))
/// ```
///
/// [`on_open_change`](Self::on_open_change) says when it opens and closes.
#[derive(IntoElement)]
#[must_use]
pub struct Dialog {
    id: ElementId,
    handle: DialogHandle,
    title: Option<SharedString>,
    accessibility_label: Option<SharedString>,
    description: Option<SharedString>,
    modal_type: DialogModalType,
    closable: Option<bool>,
    close_label: Option<SharedString>,
    max_width: Option<Pixels>,
    density: Option<FluentSize>,
    children: SmallVec<[AnyElement; 2]>,
    actions: SmallVec<[AnyElement; 2]>,
    start_actions: SmallVec<[AnyElement; 1]>,
    on_open_change: Option<OpenChangeHandler>,
    initial_focus: Option<FocusHandle>,
    default_action: Option<DefaultAction>,
    access_keys_without_alt: bool,
    style: StyleRefinement,
}

type OpenChangeHandler = Rc<dyn Fn(&bool, &mut Window, &mut App)>;

#[derive(Clone)]
struct DefaultAction {
    handler: Option<ClickHandler>,
    inert: bool,
    index: usize,
    bounds: Rc<Cell<Bounds<Pixels>>>,
}

impl Dialog {
    /// A dialog over the handle that says whether it is open.
    pub fn new(id: impl Into<ElementId>, handle: &DialogHandle) -> Self {
        Self {
            id: id.into(),
            handle: handle.clone(),
            title: None,
            accessibility_label: None,
            description: None,
            modal_type: DialogModalType::default(),
            closable: None,
            close_label: None,
            max_width: None,
            children: SmallVec::new(),
            density: None,
            actions: SmallVec::new(),
            start_actions: SmallVec::new(),
            on_open_change: None,
            initial_focus: None,
            default_action: None,
            access_keys_without_alt: false,
            style: StyleRefinement::default(),
        }
    }

    /// Sets the title, which is also the dialog's accessible name unless
    /// [`accessibility_label`](Self::accessibility_label) gives another.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Names the dialog for assistive technology, in place of its title.
    ///
    /// A dialog without a [`title`](Self::title) needs this so screen readers
    /// can announce it.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// Sets a single line of supporting text under the title.
    ///
    /// For anything longer, or for a form, add children instead.
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// How the dialog treats the rest of the window while it is open. The
    /// default is [`DialogModalType::Modal`].
    pub fn with_modal_type(mut self, modal_type: DialogModalType) -> Self {
        self.modal_type = modal_type;
        self
    }

    /// Makes the dialog non-modal. It has no backdrop and traps Tab only
    /// while a modal is open below it.
    pub fn non_modal(self) -> Self {
        self.with_modal_type(DialogModalType::NonModal)
    }

    /// How the dialog treats the rest of the window while it is open.
    pub fn modal_type(&self) -> DialogModalType {
        self.modal_type
    }

    /// Whether the dialog shows a close button.
    ///
    /// Defaults to `false` for a modal dialog and `true` for a non-modal one,
    /// matching Fluent UI React's `DialogTitle`: a modal is answered with its
    /// actions and dismissed by Escape or a press on the backdrop, while a
    /// non-modal dialog has no backdrop and relies on an explicit close
    /// action. A closable non-modal dialog always shows its close button, with
    /// or without a [`title`](Self::title). Passing `closable(true)` or
    /// `closable(false)` overrides the default for either kind.
    pub fn closable(mut self, closable: bool) -> Self {
        self.closable = Some(closable);
        self
    }

    /// Names the built-in dismissal button without changing its visibility.
    /// Overrides the application translation of "Close".
    pub fn close_label(mut self, label: impl Into<SharedString>) -> Self {
        self.close_label = Some(label.into());
        self
    }

    /// Whether the dialog shows a close button.
    pub fn is_closable(&self) -> bool {
        self.closable
            .unwrap_or(self.modal_type == DialogModalType::NonModal)
    }

    /// Overrides Fluent's 600px maximum surface width.
    pub fn with_max_width(mut self, width: Pixels) -> Self {
        self.max_width = Some(width);
        self
    }

    /// Sets how much room the dialog keeps around and between its parts. When
    /// unset, it follows the application-wide
    /// [`control_size`](crate::control_size) set with
    /// [`change_control_size`](crate::change_control_size).
    ///
    /// Medium, the default, is Fluent's: 24px around the content
    /// (`spacingVerticalXXL`) and 12px between the description and the
    /// children. Small keeps 16px (`spacingVerticalL`) and 8px. Fluent's
    /// dialog has one spacing, so large looks as medium does.
    ///
    /// In an application whose own size is small, a dialog at Small is a
    /// compact one: its title is `Subtitle2`, 16px on a line of 22px, and its
    /// close button 24px. Anywhere else they stay Fluent's `Subtitle1` and
    /// 32px, and so they do in a compact application for a dialog set to
    /// Medium. The controls and actions in the dialog have their own sizes.
    pub fn with_density(mut self, density: FluentSize) -> Self {
        self.density = Some(density);
        self
    }

    /// The density set on this dialog; `None` when it follows
    /// [`control_size`](crate::control_size).
    pub fn density(&self) -> Option<FluentSize> {
        self.density
    }

    /// Adds a button to the action row.
    ///
    /// The row is end-aligned and laid out in the order given. Fluent UI
    /// React's own dialogs put the secondary action first and the primary one
    /// last, at the trailing edge, so add them in that order.
    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.actions.push(action.into_any_element());
        self
    }

    /// Moves focus to the control tracking `handle` when the dialog opens.
    ///
    /// If that control is not rendered inside the dialog, focus goes to the
    /// first tab stop, or to the surface when there is none. For example, use
    /// a Cancel button's handle to focus it on a destructive confirmation.
    /// [`default_action`](Self::default_action) does not choose initial focus.
    pub fn initial_focus(mut self, handle: &FocusHandle) -> Self {
        self.initial_focus = Some(handle.clone());
        self
    }

    /// Adds `button` to the trailing action row — in the same position as
    /// [`action`](Self::action) — and makes it the dialog's opt-in default
    /// action. This does not choose initial focus. Use
    /// [`initial_focus`](Self::initial_focus) to choose which control gets it.
    ///
    /// Plain, unmodified Enter runs `button`'s own [`on_click`](Button::on_click)
    /// handler with a keyboard [`ClickEvent`] carrying `button`'s painted bounds
    /// in the bubble phase, unless the focused control uses Enter itself (or a
    /// nested overlay/collection boundary, live IME composition, a disabled or
    /// loading default button, or an application `on_key_down` wrapper calling
    /// `cx.stop_propagation()` prevents it).
    ///
    /// Enter yields to the default action when focus is on the dialog surface
    /// itself, in a single-line [`Input`](crate::Input) with
    /// [`default_action_on_enter(true)`](crate::Input::default_action_on_enter)
    /// (the default, where both `InputEvent::PressEnter` subscribers and the
    /// default action run; set `default_action_on_enter(false)` when the input's
    /// own Enter handling should win), or on an enabled library control whose
    /// current configuration does nothing on Enter (such as `Slider`,
    /// `ColorArea`, `ColorSlider`,
    /// `AlphaSlider`, `Splitter`, an
    /// already-checked `Radio` or `Rating`
    /// star, or a `Link`/dismissible [`Tag`](crate::Tag)/
    /// `Checkbox`/[`Switch`](crate::Switch)/`Tab`/
    /// `AccordionItem` without an activation handler, or
    /// a current `BreadcrumbItem`). Disabled and
    /// `disabled_focusable` controls never yield. For application-defined
    /// focusable elements, such as a focused `div`, handle Enter on that
    /// element and call the same handler as the default button.
    ///
    /// This does not change `button`'s appearance (the default action is
    /// normally styled `.primary()`) and leaves closing the dialog to the
    /// button's handler. Calling `default_action` more than once replaces the
    /// default with the latest button while keeping earlier buttons in the
    /// action row as plain actions.
    ///
    /// Mount a `Dialog` outside popup content and open it from the popup via
    /// its [`DialogHandle`]: a dialog mounted inside a `Popover`'s content
    /// cannot receive raw Enter because Base's `Popover` consumes `Confirm`
    /// before raw key dispatch.
    pub fn default_action(mut self, button: Button) -> Self {
        let index = self.actions.len();
        self.default_action = Some(DefaultAction {
            handler: button.click_handler(),
            inert: button.is_inert(),
            index,
            bounds: Rc::new(Cell::new(Bounds::default())),
        });
        self.actions.push(button.into_any_element());
        self
    }

    /// Whether the dialog has a default action set with
    /// [`default_action`](Self::default_action).
    pub fn has_default_action(&self) -> bool {
        self.default_action.is_some()
    }

    /// Adds a button to a second group of actions, at the start of the
    /// action row: Fluent's `DialogActions position="start"`.
    ///
    /// For an action that is not an answer to the dialog, such as "Learn
    /// more" or "Reset", kept apart from the answers at the row's end. The
    /// group is laid out in the order given, and comes first in the tab
    /// order, as it does on screen.
    ///
    /// The actions of both groups take the width they need, however many
    /// there are: what Fluent's `fluid` actions do. Fluent stacks the
    /// actions in a column in a window narrower than 480px; this dialog
    /// does not.
    pub fn start_action(mut self, action: impl IntoElement) -> Self {
        self.start_actions.push(action.into_any_element());
        self
    }

    /// Called when the dialog opens and when it closes, with whether it is
    /// now open, whatever the cause: the handle's `open` and `close`, the
    /// close button, Escape, or a press on the backdrop.
    ///
    /// The handle holds the state, so unlike a popover's this reports a
    /// change that has happened, not one being asked for. It is where a
    /// view clears a form when its dialog is dismissed. The listener lives
    /// only while the dialog is mounted: unmounting the dialog drops the
    /// callback and stops further handle changes from invoking it.
    pub fn on_open_change(
        mut self,
        handler: impl Fn(&bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_open_change = Some(Rc::new(handler));
        self
    }

    /// Lets a plain letter press the control in this dialog that carries that
    /// access key, without holding Alt, as in a Windows message box. Off by
    /// default.
    ///
    /// Intended for dialogs without a text field, such as a confirmation or
    /// save prompt. Counts only when the character typed is the letter itself
    /// (ignoring case), so Shift works and AltGr (`€` on E) does not. Only the
    /// topmost active surface answers: a surface over this dialog without the
    /// switch never lets plain letters through. Yields to Fluent text fields,
    /// editors, IME composition, held keys and focused lists, trees, pickers or
    /// menus with type-ahead (custom application `EntityInputHandler`s outside
    /// Fluent's fields need an `"Input"` key context or their own `on_key_down`
    /// handler). Underlines follow the usual rules (shown from the start when
    /// the keyboard opened the dialog, and otherwise once Alt is pressed). Does
    /// nothing on macOS, as for all access keys.
    pub fn access_keys_without_alt(mut self, enabled: bool) -> Self {
        self.access_keys_without_alt = enabled;
        self
    }
}

impl Styled for Dialog {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl gpui_kit::ParentElement for Dialog {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

// ---------------------------------------------------------------------------
// Per-press Enter yield/block flags for Dialog default actions.
// ---------------------------------------------------------------------------

#[inline]
fn is_plain_enter(event: &KeyDownEvent) -> bool {
    !event.is_held && event.keystroke.key == "enter" && !event.keystroke.modifiers.modified()
}

/// Per-dispatch state for one plain Enter press inside an open [`Dialog`].
///
/// Keyed by `WindowId` as a small stack so reentrant Enter dispatches across
/// windows (or nested within the same window) never leak or cancel each other's
/// `yielded` / `blocked` flags.
struct DialogEnterFrame {
    dialog_id: EntityId,
    focus_handle: FocusHandle,
    yielded: bool,
    blocked: bool,
    /// Whether the frame was pushed by the Enter action's capture phase, and
    /// the key-down capture of the same press has not taken it over yet.
    from_action: bool,
}

#[derive(Default)]
struct DialogEnterScopes {
    windows: HashMap<WindowId, SmallVec<[DialogEnterFrame; 2]>>,
}

impl Global for DialogEnterScopes {}

fn push_dialog_enter_scope(
    dialog_id: EntityId,
    focus_handle: &FocusHandle,
    from_action: bool,
    window: &mut Window,
    cx: &mut App,
) {
    let window_id = window.window_handle().window_id();
    let stack = cx
        .default_global::<DialogEnterScopes>()
        .windows
        .entry(window_id)
        .or_default();
    if !from_action
        && let Some(frame) = stack
            .iter_mut()
            .rev()
            .find(|frame| frame.dialog_id == dialog_id && frame.from_action)
    {
        // The action's capture phase already made this press's frame.
        frame.from_action = false;
        return;
    }
    stack.push(DialogEnterFrame {
        dialog_id,
        focus_handle: focus_handle.clone(),
        yielded: false,
        blocked: false,
        from_action,
    });
}

/// Marks the Enter press in progress as blocked for `dialog_id` when the
/// dialog closes. A dialog reopened later in the same press is still the one
/// the press closed, and runs no default action from it.
fn block_enter_for_closed_dialog(dialog_id: EntityId, window_id: WindowId, cx: &mut App) {
    if !cx.has_global::<DialogEnterScopes>() {
        return;
    }
    if let Some(frame) = cx
        .global_mut::<DialogEnterScopes>()
        .windows
        .get_mut(&window_id)
        .and_then(|stack| {
            stack
                .iter_mut()
                .rev()
                .find(|frame| frame.dialog_id == dialog_id)
        })
    {
        frame.blocked = true;
    }
}

fn mark_enter_yielded(window: &Window, cx: &mut App) {
    if !cx.has_global::<DialogEnterScopes>() {
        return;
    }
    let window_id = window.window_handle().window_id();
    if let Some(frame) = cx
        .global_mut::<DialogEnterScopes>()
        .windows
        .get_mut(&window_id)
        .and_then(|stack| stack.last_mut())
    {
        frame.yielded = true;
    }
}

/// Returns a bubble-phase `on_key_down` listener for a focusable control whose
/// current configuration does nothing on plain Enter.
///
/// When that control itself holds focus on a plain Enter press, it flags the
/// active dispatch for this window as yielding to an enclosing [`Dialog`]'s
/// default action without stopping event propagation.
pub(crate) fn yield_default_action_for(
    focus_handle: FocusHandle,
) -> impl Fn(&KeyDownEvent, &mut Window, &mut App) + 'static {
    move |event, window, cx| {
        if is_plain_enter(event)
            && cx.has_global::<DialogEnterScopes>()
            && focus_handle.is_focused(window)
        {
            mark_enter_yielded(window, cx);
        }
    }
}

/// Returns a bubble-phase `on_key_down` listener for a single-line
/// [`Input`](crate::Input) that yields plain Enter to an enclosing [`Dialog`]'s
/// default action. Checks active dialog dispatch first, then focus and IME
/// composition live at press time.
pub(crate) fn yield_default_action_for_input(
    state: WeakEntity<InputState>,
) -> impl Fn(&KeyDownEvent, &mut Window, &mut App) + 'static {
    move |event, window, cx| {
        if !is_plain_enter(event) || !cx.has_global::<DialogEnterScopes>() {
            return;
        }
        let window_id = window.window_handle().window_id();
        let has_active_dispatch = cx
            .global::<DialogEnterScopes>()
            .windows
            .get(&window_id)
            .is_some_and(|stack| !stack.is_empty());
        if !has_active_dispatch {
            return;
        }
        if let Some(state) = state.upgrade() {
            let input = state.read(cx);
            if input.focus_handle(cx).is_focused(window) && !input.is_composing() {
                mark_enter_yielded(window, cx);
            }
        }
    }
}

/// Zero-layout element wrapper that attaches a bubble-phase plain-Enter yield
/// listener during `paint` for controls whose Base element does not implement
/// `InteractiveElement` (such as `gpui_kit::base::Slider`).
pub(crate) fn yield_default_action_element(
    focus_handle: FocusHandle,
    enabled: bool,
    content: impl IntoElement,
) -> YieldDefaultActionElement {
    YieldDefaultActionElement {
        focus_handle,
        enabled,
        content: content.into_any_element(),
    }
}

pub(crate) struct YieldDefaultActionElement {
    focus_handle: FocusHandle,
    enabled: bool,
    content: AnyElement,
}

impl Element for YieldDefaultActionElement {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        (self.content.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        self.content.prepaint(window, cx);
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        _: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        if self.enabled {
            let focus_handle = self.focus_handle.clone();
            window.on_key_event(move |event: &KeyDownEvent, phase, window, cx| {
                if phase == DispatchPhase::Bubble
                    && is_plain_enter(event)
                    && cx.has_global::<DialogEnterScopes>()
                    && focus_handle.is_focused(window)
                {
                    mark_enter_yielded(window, cx);
                }
            });
        }
        self.content.paint(window, cx);
    }
}

/// Marks a nested overlay or collection surface (`Popover`, `TeachingPopover`,
/// `Drawer`, `DatePicker` popup, `Table`, `DataGrid`, `List`, `Tree`) as an
/// Enter boundary for any enclosing [`Dialog`]'s default action, without
/// stopping key-event propagation for application listeners.
pub(crate) fn block_default_action_bubble(event: &KeyDownEvent, window: &mut Window, cx: &mut App) {
    if is_plain_enter(event) && cx.has_global::<DialogEnterScopes>() {
        let window_id = window.window_handle().window_id();
        if let Some(frame) = cx
            .global_mut::<DialogEnterScopes>()
            .windows
            .get_mut(&window_id)
            .and_then(|stack| stack.last_mut())
        {
            frame.blocked = true;
        }
    }
}

/// Returns whether focus is currently inside a GPUI Kit `Popover`
/// (`PopoverContent` key context) nested inside the innermost `Dialog`
/// context. A `Dialog` opened from inside a `Popover` has its `"Dialog"`
/// context after `"PopoverContent"` and is not blocked.
fn inside_nested_base_popover(window: &Window) -> bool {
    let stack = window.context_stack();
    let Some(dialog_idx) = stack.iter().rposition(|ctx| ctx.contains("Dialog")) else {
        return false;
    };
    stack[dialog_idx + 1..]
        .iter()
        .any(|ctx| ctx.contains("PopoverContent"))
}

fn handle_dialog_enter(
    dialog_id: EntityId,
    event: &KeyDownEvent,
    dialog_focus: &FocusHandle,
    default_action: Option<&DefaultAction>,
    dialog_open: &DialogHandle,
    window: &mut Window,
    cx: &mut App,
) {
    if !is_plain_enter(event) {
        return;
    }
    let window_id = window.window_handle().window_id();
    let (yielded, blocked) = if cx.has_global::<DialogEnterScopes>() {
        let (result, outer_candidate) = {
            let scopes = cx.global_mut::<DialogEnterScopes>();
            let mut result = (false, false);
            let mut outer_candidate = None;
            let mut remove_window = false;
            if let Some(stack) = scopes.windows.get_mut(&window_id) {
                if let Some(pos) = stack.iter().rposition(|frame| frame.dialog_id == dialog_id) {
                    let frame = stack.remove(pos);
                    result = (frame.yielded, frame.blocked);
                }
                if let Some(outer) = stack.last()
                    && outer.dialog_id != dialog_id
                {
                    outer_candidate = Some((outer.dialog_id, outer.focus_handle.clone()));
                }
                remove_window = stack.is_empty();
            }
            if remove_window {
                scopes.windows.remove(&window_id);
            }
            (result, outer_candidate)
        };
        // Any nested dialog (with or without its own default action) stops
        // Enter from triggering an enclosing dialog in the same press.
        if let Some((outer_id, outer_focus)) = outer_candidate
            && outer_focus.contains_focused(window, cx)
            && let Some(outer) = cx
                .global_mut::<DialogEnterScopes>()
                .windows
                .get_mut(&window_id)
                .and_then(|stack| stack.last_mut())
            && outer.dialog_id == outer_id
        {
            outer.blocked = true;
        }
        result
    } else {
        (false, false)
    };

    if blocked || window.default_prevented() {
        return;
    }

    // `on_enter` runs before this and may have closed the dialog. Focus can
    // return to the same field as it closes, so the open state is the fact
    // that decides, not where focus is.
    if !dialog_open.is_open() {
        return;
    }

    let Some(default_action) = default_action else {
        return;
    };
    if inside_nested_base_popover(window) {
        return;
    }
    let eligible = dialog_focus.is_focused(window) || yielded;
    if !eligible {
        return;
    }

    cx.stop_propagation();
    if !default_action.inert
        && let Some(handler) = default_action.handler.as_ref()
    {
        arm_swallowed_enter(window_id, cx);
        let click = ClickEvent::Keyboard(KeyboardClickEvent {
            button: KeyboardButton::Enter,
            bounds: default_action.bounds.get(),
        });
        handler(&click, window, cx);
    }
}

// ---------------------------------------------------------------------------
// Per-window open-order stacking, unmount-safe callbacks, and focus order.
// ---------------------------------------------------------------------------
//
// Focus ownership and resolution order (one owner, one order):
//
// 1. Allowed set while a modal is open: `stack.open[topmost_modal_index..]`.
//    Keyboard focus may live only inside those dialogs (and their descendants,
//    such as an overlay Drawer opened from inside a modal).
// 2. Opening a dialog:
//    - If opened synchronously inside another dialog's `on_open_change(false)`
//      callback, it shares the saved return target through `sync_handoff`.
//      A control of an overlay closed earlier in the same update also
//      passes on that close's return target. Otherwise save current focus.
//    - The topmost dialog takes focus on its root during deferred prepaint
//      unless focus is already inside (focus left there by a close in the
//      same update does not count). After the draw it tries its preferred
//      control, then the first tab stop, falling back to the root.
// 3. On close, record whether focus was inside the closing overlays or
//    absent, and whether the handler moved it. Always schedule validation.
//    Opening a replacement shares the return target without consuming it.
//    Only a drawn, allowed focus choice wins. Otherwise an owned close
//    restores the opener or tries the fallbacks against the new tree.
//    An unrelated close leaves local recovery (such as a list) alone.
// 4. While close validation is pending, frame preparation and reconciliation
//    let the validator check the new tree against the remaining modal scope.
//    Frame preparation lets go of focus moved behind the remaining modal in
//    the meantime, so it never draws there. Key capture still enforces modal
//    containment before dispatch.

struct DialogWindowCleanup {
    _subscription: Subscription,
}

impl Global for DialogWindowCleanup {}

fn ensure_window_closed_observer(cx: &mut App) {
    if cx.has_global::<DialogWindowCleanup>() {
        return;
    }
    let subscription = cx.on_window_closed(|cx, window_id| {
        if cx.has_global::<OpenDialogStacks>() {
            cx.global_mut::<OpenDialogStacks>()
                .windows
                .remove(&window_id);
        }
        if cx.has_global::<DialogEnterScopes>() {
            cx.global_mut::<DialogEnterScopes>()
                .windows
                .remove(&window_id);
        }
        crate::focus_validation::remove_window_focus_validation(window_id, cx);
    });
    cx.set_global(DialogWindowCleanup {
        _subscription: subscription,
    });
}

fn arm_swallowed_enter(window_id: WindowId, cx: &mut App) {
    WindowNotes::of(cx)
        .swallowed_enter
        .borrow_mut()
        .insert(window_id);
}

/// Clears any pending held-Enter swallow for `window_id` (called on window
/// deactivation so a missed key-up can never eat a later press). Returns
/// whether there was one.
pub(crate) fn clear_swallowed_enter(window_id: WindowId, cx: &App) -> bool {
    WindowNotes::get(cx).is_some_and(|notes| notes.swallowed_enter.borrow_mut().remove(&window_id))
}

fn has_modal_paint_changed(window_id: WindowId, cx: &App) -> bool {
    WindowNotes::get(cx)
        .is_some_and(|notes| notes.modal_paint_changed.borrow().contains(&window_id))
}

fn take_modal_paint_changed(window_id: WindowId, cx: &App) -> bool {
    WindowNotes::get(cx)
        .is_some_and(|notes| notes.modal_paint_changed.borrow_mut().remove(&window_id))
}

/// A cached scrim replays its hitbox without running prepaint. Remember
/// the round in which the chrome last found it.
#[derive(Default)]
struct Scrim {
    prepainted: bool,
    round: Option<usize>,
}

/// Only Fluent dialogs enter the focus and popup stack. A Base backdrop
/// contributes just its layer and scrim to the window's chrome.
struct AppBackdrop {
    id: GlobalElementId,
    guard: EntityId,
    priority: usize,
    scrim: Scrim,
}

struct OpenDialogEntry {
    id: EntityId,
    /// The mounted entity survives a close and reopen. A pending focus
    /// transfer belongs only to the opening that queued it.
    opening: Rc<()>,
    handle: DialogHandle,
    modal: bool,
    /// Assigned when opened and kept stable while open so closing a lower
    /// dialog never changes a surviving dialog's Base host or trap id.
    layer: usize,
    /// Deferred paint priority, over every open dialog under it: see
    /// [`crate::layer`].
    priority: usize,
    focus: DialogFocusTarget,
    restore: Option<SavedFocus>,
    rendered_open: bool,
    /// Weak token kept alive by this dialog's painted frame (including across
    /// `.cached(...)` reuse via `Window::reuse_paint`). Drops to 0 as soon as
    /// a frame finishes without painting this dialog (e.g. under `div().hidden()`
    /// or an unrendered view).
    paint_token: Weak<SurfaceGuard>,
    /// Set when the dialog first opens and consumed in [`dialog_paint_tracker`]
    /// so an unpainted dialog (such as one under `div().hidden()`) never blurs
    /// the page or closes a page picker before it actually renders.
    needs_initial_focus: bool,
    /// Set during the dialog wrapper's `prepaint` (which `div().hidden()`
    /// skips) so a visible or newly shown modal blocks lower deferred layers
    /// on the same frame before `paint` runs.
    prepainted_this_frame: bool,
    scrim: Scrim,
    /// Where the dialog is in the element tree, as of its last render: the
    /// ids of the elements it is inside, then its own. A popup surface that
    /// is among them hosts the dialog, and is not under it.
    path: Rc<[ElementId]>,
}

impl OpenDialogEntry {
    fn is_painted(&self) -> bool {
        self.paint_token.strong_count() > 0
    }

    fn is_active_dialog(&self) -> bool {
        self.handle.is_open() && (self.is_painted() || self.prepainted_this_frame)
    }

    fn is_blocking_modal(&self) -> bool {
        self.modal && self.is_active_dialog()
    }

    fn is_painted_modal(&self) -> bool {
        self.modal && self.handle.is_open() && self.is_painted()
    }

    fn disarm_paint_guard(&mut self) {
        if let Some(guard) = std::mem::take(&mut self.paint_token).upgrade() {
            guard.disarm();
        }
    }
}

#[derive(Default)]
struct WindowDialogStack {
    open: Vec<OpenDialogEntry>,
    backdrops: Vec<AppBackdrop>,
    /// Present ONLY for the synchronous duration of an `on_open_change(false)`
    /// callback so a dialog opened inside it can inherit the original return
    /// target. Cleared unconditionally when that callback returns.
    sync_handoff: Option<Option<SavedFocus>>,
    /// Topmost painted modal priority as of the last completed frame, used to
    /// detect modal-stack visibility changes that must call `window.refresh()`
    /// to invalidate `.cached(...)` lower views and dismiss lower popups.
    last_blocking_modal_priority: Option<usize>,
}

impl WindowDialogStack {
    fn reset_prepaint(&mut self) {
        for entry in &mut self.open {
            entry.prepainted_this_frame = false;
            entry.scrim.prepainted = false;
        }
        for entry in &mut self.backdrops {
            entry.scrim.prepainted = false;
        }
    }

    fn prune_closed(&mut self) {
        self.open.retain_mut(|entry| {
            let keep = entry.handle.is_open();
            if !keep {
                entry.disarm_paint_guard();
            }
            keep
        });
    }

    fn next_layer(&self) -> usize {
        self.open
            .iter()
            .map(|entry| entry.layer)
            .max()
            .map_or(0, |max| max + 1)
    }

    fn push_top(&mut self, mut entry: OpenDialogEntry) {
        self.open.retain_mut(|existing| {
            let keep = existing.id != entry.id;
            if !keep {
                existing.disarm_paint_guard();
            }
            keep
        });
        entry.layer = self.next_layer();
        self.open.push(entry);
        // Its first render says what it is drawn in.
        self.place(self.open.len() - 1, 0);
    }

    /// Finds the paint priority of the dialog at `pos`, which is drawn in
    /// the layer `around`, and returns it.
    fn place(&mut self, pos: usize, around: usize) -> usize {
        let below = self.open[..pos].iter().map(|entry| entry.priority).max();
        let entry = &mut self.open[pos];
        entry.priority = if entry.modal {
            layer::modal_dialog(entry.priority, around, below)
        } else {
            layer::non_modal_dialog(around, below)
        };
        entry.priority
    }

    fn remove(&mut self, id: EntityId) -> Option<OpenDialogEntry> {
        let pos = self.open.iter().position(|entry| entry.id == id)?;
        let mut removed = self.open.remove(pos);
        removed.disarm_paint_guard();
        Some(removed)
    }

    /// A dialog opened from a control of the closing one would give focus
    /// back to a control that is about to go: it gives it to what the
    /// closing dialog would have instead.
    fn hand_down_restore(
        &mut self,
        closing: &FocusHandle,
        restore: Option<&SavedFocus>,
        window: &Window,
    ) {
        let Some(restore) = restore else {
            return;
        };
        for entry in &mut self.open {
            if entry
                .restore
                .as_ref()
                .is_some_and(|saved| closing.contains(&saved.opener, window))
            {
                entry.restore = Some(restore.clone());
            }
        }
    }

    fn topmost_modal_index(&self) -> Option<usize> {
        self.open
            .iter()
            .rposition(|entry| entry.is_blocking_modal())
    }

    fn topmost_painted_modal_priority(&self) -> Option<usize> {
        self.open
            .iter()
            .rev()
            .find(|entry| entry.is_painted_modal())
            .map(|entry| entry.priority)
    }

    fn is_empty_and_idle(&self) -> bool {
        self.open.is_empty()
            && self.backdrops.is_empty()
            && self.sync_handoff.is_none()
            && self.last_blocking_modal_priority.is_none()
    }
}

#[derive(Default)]
struct OpenDialogStacks {
    windows: HashMap<WindowId, Rc<RefCell<WindowDialogStack>>>,
}

impl Global for OpenDialogStacks {}

/// Prunes closed entries from `stack` and removes `window_id` from
/// [`OpenDialogStacks`] when the window's dialog stack is completely idle.
/// Returns `true` if the window entry was removed.
fn prune_window_if_idle(
    stack: &Rc<RefCell<WindowDialogStack>>,
    window_id: WindowId,
    cx: &mut App,
) -> bool {
    let empty = {
        let mut stack_ref = stack.borrow_mut();
        stack_ref.prune_closed();
        stack_ref.is_empty_and_idle()
    };
    if empty && cx.has_global::<OpenDialogStacks>() {
        cx.global_mut::<OpenDialogStacks>()
            .windows
            .remove(&window_id);
    }
    empty
}

/// Returns whether the topmost open, painted (or opening) modal [`Dialog`] in
/// `window_id` sits at a higher deferred priority than `query_layer` and is
/// not one `hosted` excuses.
fn is_blocked_by_topmost_modal(
    query_layer: usize,
    window_id: WindowId,
    cx: &App,
    hosted: impl FnOnce(&[ElementId]) -> bool,
) -> bool {
    let Some(stack) = cx
        .try_global::<OpenDialogStacks>()
        .and_then(|stacks| stacks.windows.get(&window_id))
    else {
        return false;
    };
    let stack_ref = stack.borrow();
    stack_ref
        .open
        .iter()
        .rev()
        .find(|entry| entry.is_blocking_modal())
        .is_some_and(|modal| query_layer < modal.priority && !hosted(&modal.path))
}

/// Returns whether an open, painted (or opening) modal [`Dialog`] in
/// `window_id` sits at a higher deferred priority than `query_layer`.
pub(crate) fn is_layer_blocked_by_modal_in_window(
    query_layer: usize,
    window_id: WindowId,
    cx: &App,
) -> bool {
    is_blocked_by_topmost_modal(query_layer, window_id, cx, |_| false)
}

/// Returns whether an open modal [`Dialog`] in this window sits at a higher
/// deferred priority than `query_layer`.
///
/// Used by [`crate::layer::in_layer`] / [`crate::layer::defer_popup`] to block
/// pointer hitboxes on lower overlays and popups, and by `Drawer` to
/// avoid stealing focus when opened behind an open modal.
pub(crate) fn is_layer_blocked_by_modal(query_layer: usize, window: &Window, cx: &App) -> bool {
    is_layer_blocked_by_modal_in_window(query_layer, window.window_handle().window_id(), cx)
}

/// Returns whether the popup surface `id` drawn here is under the window's
/// topmost modal [`Dialog`], and so is to be closed while that dialog is open.
///
/// The surface is drawn inside an element whose id is `id`, a child of
/// where this is called. A dialog drawn in the surface's content has that
/// element at the start of its own place in the element tree, which GPUI
/// keeps through a cached view and a deferred draw alike: the surface hosts
/// that dialog and is left open.
///
/// Only the topmost modal is asked, so of two surfaces that each host a
/// modal, the one hosting the upper stays open and the other closes; it
/// cannot be the other way round on the next frame.
pub(crate) fn is_popup_blocked_by_modal(id: &ElementId, window: &mut Window, cx: &App) -> bool {
    let window_id = window.window_handle().window_id();
    window.with_global_id(id.clone(), |host, _| {
        is_blocked_by_topmost_modal(layer::current(), window_id, cx, |dialog| {
            dialog.starts_with(host)
        })
    })
}

/// Keeps Fluent window buttons, drag regions and resize edges above a
/// full-window modal backdrop supplied to `gpui_kit::base::Dialog`.
///
/// Use this only when the backdrop covers the title bar and blocks the
/// rest of the window. It does not trap focus, block popups, handle Escape
/// or change dismissal. Fluent's [`Dialog`] already lifts the chrome.
///
/// The first paint and the last one can each take a further frame to
/// update the bar, including a bar in a cached view.
///
/// ```
/// use fluent_components::modal_backdrop;
/// use gpui_kit::{App, InteractiveElement as _, Styled as _, base, div};
///
/// fn review(cx: &mut App, handle: &base::DialogHandle) -> base::Dialog {
///     base::Dialog::new(cx)
///         .handle(handle.clone())
///         .backdrop(modal_backdrop(div().size_full().occlude()))
/// }
/// ```
pub fn modal_backdrop<E: gpui_kit::ParentElement>(backdrop: E) -> E {
    backdrop.child(
        canvas(AppBackdrop::prepaint, AppBackdrop::paint)
            .absolute()
            .size_0(),
    )
}

impl AppBackdrop {
    fn prepaint(_: Bounds<Pixels>, window: &mut Window, cx: &mut App) -> (GlobalElementId, usize) {
        // Base exposes the dialog layer during prepaint but not paint.
        let priority = layer::current();
        let key = ("fluent-modal-backdrop", priority).into();
        window.with_global_id(key, |id, window| {
            let window_id = window.window_handle().window_id();
            if let Some(stack) = cx
                .try_global::<OpenDialogStacks>()
                .and_then(|stacks| stacks.windows.get(&window_id))
                && let Some(entry) = stack
                    .borrow_mut()
                    .backdrops
                    .iter_mut()
                    .find(|b| b.id == *id)
            {
                entry.scrim.prepainted = true;
                entry.scrim.round = None;
            }
            (id.clone(), priority)
        })
    }

    fn paint(
        _: Bounds<Pixels>,
        (id, priority): (GlobalElementId, usize),
        window: &mut Window,
        cx: &mut App,
    ) {
        use gpui_kit::AppContext as _;

        // Only paint owns the registration. GPUI reuses it on a cache hit
        // and releases it on the first frame without this backdrop.
        window.with_element_state(&id, |state: Option<Entity<()>>, window| {
            if let Some(state) = state {
                return ((), state);
            }
            ensure_window_closed_observer(cx);
            let window_id = window.window_handle().window_id();
            let stack = cx
                .default_global::<OpenDialogStacks>()
                .windows
                .entry(window_id)
                .or_default()
                .clone();
            let guard = cx.new(|_| ());
            let guard_id = guard.entity_id();
            stack.borrow_mut().backdrops.push(Self {
                id: id.clone(),
                guard: guard_id,
                priority,
                scrim: Scrim::default(),
            });
            // The bar may have been drawn first, or replayed from a cache.
            window.defer(cx, |window, _| window.refresh());
            window
                .observe_release(&guard, cx, move |_, window, cx| {
                    // The same element id may already have been painted again.
                    stack
                        .borrow_mut()
                        .backdrops
                        .retain(|entry| entry.guard != guard_id);
                    prune_window_if_idle(&stack, window_id, cx);
                    window.refresh();
                })
                .detach();
            ((), guard)
        });
        if !crate::menu::has_fluent_root(window, cx) {
            on_root_frame_paint(window, cx);
        }
    }
}

/// Where the window's chrome is painted while a modal [`Dialog`]'s scrim is
/// in `window`'s frame: drawn in the last one or prepainted in this. A dialog
/// that is open but not drawn, under `div().hidden()` say, has none.
///
/// It is over the highest modal dialog that is open, and not only over those
/// that are drawn: one that opens over another is not drawn yet when the
/// title bar is, and the bar would be under its scrim for a frame.
pub(crate) fn chrome_priority(window: &Window, cx: &App) -> Option<usize> {
    let window_id = window.window_handle().window_id();
    let stack = cx
        .try_global::<OpenDialogStacks>()?
        .windows
        .get(&window_id)?
        .borrow();
    if stack.backdrops.is_empty() && !stack.open.iter().any(OpenDialogEntry::is_blocking_modal) {
        return None;
    }
    let highest = stack
        .open
        .iter()
        .filter(|entry| entry.modal && entry.handle.is_open())
        .map(|entry| entry.priority)
        .chain(stack.backdrops.iter().map(|entry| entry.priority))
        .max()?;
    Some(layer::chrome(highest))
}

/// Whether the scrim of a modal [`Dialog`] in `window`'s frame is prepainted
/// after what asks this in the `round`th round of deferred draws. A dialog
/// drawn from a cached view does not say so itself, and is where the chrome
/// found it when it was last drawn in full.
pub(crate) fn scrims_come_after(round: usize, window: &Window, cx: &App) -> bool {
    let Some(stack) = cx
        .try_global::<OpenDialogStacks>()
        .and_then(|stacks| stacks.windows.get(&window.window_handle().window_id()))
    else {
        return false;
    };
    let mut stack = stack.borrow_mut();
    let WindowDialogStack {
        open, backdrops, ..
    } = &mut *stack;
    let scrims = open
        .iter_mut()
        .filter(|entry| entry.is_blocking_modal())
        .map(|entry| &mut entry.scrim)
        .chain(backdrops.iter_mut().map(|entry| &mut entry.scrim));
    let mut later = false;
    for scrim in scrims {
        if scrim.prepainted {
            scrim.round.get_or_insert(round);
        } else {
            later |= scrim.round.is_none_or(|last| round < last);
        }
    }
    later
}

/// Returns whether `handle` is allowed to hold focus under the window's active
/// modal dialog stack (always `true` when no painted modal dialog is open;
/// otherwise `handle` must lie inside the topmost active modal or an active
/// dialog opened above it).
pub(crate) fn is_focus_allowed_by_modal(handle: &FocusHandle, window: &Window, cx: &App) -> bool {
    let window_id = window.window_handle().window_id();
    let Some(stack) = cx
        .try_global::<OpenDialogStacks>()
        .and_then(|stacks| stacks.windows.get(&window_id))
    else {
        return true;
    };
    let stack_ref = stack.borrow();
    let Some(modal_idx) = stack_ref.topmost_modal_index() else {
        return true;
    };
    stack_ref.open[modal_idx..]
        .iter()
        .filter(|entry| entry.is_active_dialog())
        .any(|entry| entry.focus.root == *handle || entry.focus.root.contains(handle, window))
}

/// If an open modal dialog is active in `window` and current focus is outside
/// its allowed scope, focuses the top allowed dialog as on opening and
/// returns `true`.
pub(crate) fn focus_top_allowed_modal_if_needed(window: &mut Window, cx: &mut App) -> bool {
    let window_id = window.window_handle().window_id();
    let Some(stack) = cx
        .try_global::<OpenDialogStacks>()
        .and_then(|stacks| stacks.windows.get(&window_id))
        .cloned()
    else {
        return false;
    };
    let moved = enforce_modal_focus_in_stack(&stack, window, cx, true);
    prune_window_if_idle(&stack, window_id, cx);
    moved
}

/// Held in GPUI's non-entity element state so dropping it on unmount
/// synchronously removes the dialog from the open stack and releases the
/// strong reference to [`OpenChangeSlot`], invalidating the `Weak` closure
/// left on `DialogHandle` and breaking any `Rc` cycle.
struct DialogMountState {
    id: EntityId,
    stack: Weak<RefCell<WindowDialogStack>>,
    open_change: Rc<OpenChangeSlot>,
}

impl Drop for DialogMountState {
    fn drop(&mut self) {
        if let Some(stack) = self.stack.upgrade() {
            // Leave the painted guard armed. It carries ownership from
            // the last frame even when the mount state goes away first.
            stack.borrow_mut().open.retain(|entry| entry.id != self.id);
        }
    }
}

struct OpenChangeSlot {
    handler: RefCell<Option<OpenChangeHandler>>,
    handle: RefCell<DialogHandle>,
    modal: Cell<bool>,
    focus_handle: FocusHandle,
    focus_state: Entity<DialogFocus>,
}

#[derive(Clone)]
struct DialogFocusTarget {
    root: FocusHandle,
    preferred: Option<FocusHandle>,
}

impl DialogFocusTarget {
    fn focus(self, opening: Rc<()>, immediate_tab_stop: bool, window: &mut Window, cx: &mut App) {
        self.root.focus(window, cx);
        if immediate_tab_stop {
            self.focus_control(window, cx);
        } else {
            // The opening frame has not yet registered its controls. This
            // one-shot callback never requeues, and leaves later focus alone.
            //
            // A focus-lost listener can move focus out of the dialog while
            // this transfer is still pending; the transfer then finishes
            // anyway as long as this dialog is still topmost and rendered.
            // A control inside the dialog that has taken focus from the root
            // is a later choice and wins instead.
            window.defer(cx, move |window, cx| {
                if !self.root.is_rendered(window)
                    || !is_currently_topmost(window, cx, |top| Rc::ptr_eq(&top.opening, &opening))
                {
                    return;
                }
                if self.root.contains_focused(window, cx) && !self.root.is_focused(window) {
                    return;
                }
                self.focus_control(window, cx);
            });
        }
    }

    fn focus_control(&self, window: &mut Window, cx: &mut App) {
        if let Some(handle) = &self.preferred
            && handle.is_rendered(window)
            && self.root.contains(handle, window)
        {
            handle.focus(window, cx);
            return;
        }
        // The root is not a tab stop. Ensure focus starts at the root (a
        // focus-lost listener may have moved it elsewhere) so `focus_next`
        // finds the dialog's first stop; if there is none inside, the search
        // wraps to the page behind and we put focus back.
        if !self.root.is_focused(window) {
            self.root.focus(window, cx);
        }
        window.focus_next(cx);
        if !self.root.contains_focused(window, cx) {
            self.root.focus(window, cx);
        }
    }
}

/// Capture the opener and its innermost trap together, before the dialog's
/// own trap takes focus. A chained dialog inherits both through sync_handoff.
#[derive(Clone)]
pub(crate) struct SavedFocus {
    pub(crate) opener: FocusHandle,
    pub(crate) trap: Option<WeakFocusHandle>,
}

impl SavedFocus {
    pub(crate) fn capture(window: &Window, cx: &App) -> Option<Self> {
        Some(Self {
            opener: window.focused(cx)?,
            trap: gpui_kit::base::active_focus_trap(window, cx).map(|trap| trap.downgrade()),
        })
    }
}

/// The topmost remaining active dialog (modal or non-modal) in `window`.
fn top_remaining_dialog(window: &Window, cx: &App) -> Option<(Rc<()>, DialogFocusTarget, bool)> {
    let window_id = window.window_handle().window_id();
    let stack = cx
        .try_global::<OpenDialogStacks>()?
        .windows
        .get(&window_id)?;
    let mut stack_ref = stack.borrow_mut();
    stack_ref.prune_closed();
    stack_ref
        .open
        .iter()
        .rev()
        .find(|entry| entry.is_active_dialog())
        .map(|e| (e.opening.clone(), e.focus.clone(), e.rendered_open))
}

/// Focuses the topmost remaining active dialog (modal or non-modal) in
/// `window`, if any. Returns `true` if a dialog was found and focused.
pub(crate) fn focus_top_remaining_dialog(window: &mut Window, cx: &mut App) -> bool {
    let Some((opening, target, rendered_open)) = top_remaining_dialog(window, cx) else {
        return false;
    };
    target.focus(opening, rendered_open, window, cx);
    true
}

/// Moves focus to the first reachable tab stop inside `trap` (or the window
/// when no surviving trap is active), skipping any handle inside `closing` and
/// anything blocked by an open modal dialog. Falls back to `trap`'s root if the
/// trap has no tab stops, or blurs the window if nothing reachable remains.
pub(crate) fn focus_fallback_tab_stop(
    trap: Option<WeakFocusHandle>,
    closing: Option<&FocusHandle>,
    window: &mut Window,
    cx: &mut App,
) -> Option<FocusHandle> {
    // The view can retain the handle after removing the panel. Check the
    // rendered tree too, and never fall back into a closing subtree.
    let trap = trap.and_then(|trap| trap.upgrade()).filter(|trap| {
        trap.is_rendered(window) && closing.is_none_or(|closing| !closing.contains(trap, window))
    });

    // GPUI has no window default at close time. From a blurred window
    // focus_next starts at the first tab stop. Like Base's Tab handler,
    // stop at any repeat, including a short cycle with no eligible stop.
    // This runs once per close, never during steady-state renders.
    window.blur(cx);
    let mut visited = HashSet::new();
    loop {
        window.focus_next(cx);
        let Some(stop) = window.focused(cx) else {
            break;
        };
        if closing.is_none_or(|closing| !closing.contains(&stop, window))
            && stop.is_rendered(window)
            && is_focus_allowed_by_modal(&stop, window, cx)
            && trap
                .as_ref()
                .is_none_or(|trap| trap.contains(&stop, window))
        {
            return Some(stop);
        }
        if !visited.insert(ElementId::from(&stop)) {
            break;
        }
    }
    if let Some(trap) = trap
        && is_focus_allowed_by_modal(&trap, window, cx)
    {
        trap.focus(window, cx);
        return Some(trap);
    }
    window.blur(cx);
    None
}

/// Capture the return target before the old dispatch tree goes away.
/// Keep the saved trap even if the opener is already gone. Recheck
/// every candidate against the frame that actually removes the overlay.
fn resolve_and_schedule_close_focus(
    restore: Option<SavedFocus>,
    closing: &FocusHandle,
    owns_focus: bool,
    stack: Option<&Rc<RefCell<WindowDialogStack>>>,
    window: &mut Window,
    cx: &mut App,
) {
    if let Some(stack) = stack {
        stack.borrow_mut().prune_closed();
    }
    let opener = restore
        .as_ref()
        .map(|saved| &saved.opener)
        .filter(|opener| {
            opener.is_rendered(window)
                && !closing.contains(opener, window)
                && is_focus_allowed_by_modal(opener, window, cx)
        })
        .map(FocusHandle::downgrade);
    let target = if !owns_focus || opener.is_some() {
        opener.filter(|_| owns_focus)
    } else if top_remaining_dialog(window, cx).is_some() {
        // The validator focuses it, and picks its control, after the frame.
        None
    } else if let Some(saved) = &restore {
        // The search moves focus; put it back until the frame has drawn.
        let focused = window.focused(cx);
        let fallback = focus_fallback_tab_stop(saved.trap.clone(), Some(closing), window, cx);
        match focused {
            Some(focused) => focused.focus(window, cx),
            None => window.blur(cx),
        }
        fallback.map(|fallback| fallback.downgrade())
    } else {
        None
    };
    crate::focus_validation::schedule_close_focus_validation(
        window,
        target,
        Vec::new(),
        Some(crate::focus_validation::CloseFocusPolicy {
            owns_focus,
            focused_at_close: window.focused(cx).map(|handle| handle.downgrade()),
            closing: vec![closing.downgrade()],
            restore: restore.filter(|_| owns_focus),
        }),
        cx,
    );
}

/// Shared close-focus resolution for sibling overlays (such as [`Drawer`]).
pub(crate) fn resolve_overlay_close_focus(
    restore: Option<SavedFocus>,
    closing: &FocusHandle,
    owns_focus: bool,
    window: &mut Window,
    cx: &mut App,
) {
    resolve_and_schedule_close_focus(restore, closing, owns_focus, None, window, cx);
}

/// Ensures keyboard focus is not behind an open modal dialog's scrim.
///
/// Only the topmost open modal and dialogs opened after it may hold focus.
/// Returns `true` if focus was behind the scrim and was pulled back into the
/// topmost open dialog.
fn enforce_modal_focus_in_stack(
    stack: &Rc<RefCell<WindowDialogStack>>,
    window: &mut Window,
    cx: &mut App,
    include_unrendered: bool,
) -> bool {
    // Before the current frame has painted (`!include_unrendered`), a focused
    // handle that is not yet in `rendered_frame.dispatch_tree` may belong to a
    // popup (such as CommandPalette, Popover, or TeachingPopover) that just
    // opened inside the modal and is about to paint on this frame. Let the
    // frame paint first; post-draw reconciliation checks with
    // `include_unrendered = true` once `rendered_frame` is up to date.
    if !include_unrendered
        && window
            .focused(cx)
            .is_some_and(|focused| !focused.is_rendered(window))
    {
        return false;
    }
    let redirect = {
        let mut stack_ref = stack.borrow_mut();
        stack_ref.prune_closed();
        let Some(modal_idx) = stack_ref.topmost_modal_index() else {
            return false;
        };
        let allowed = &stack_ref.open[modal_idx..];
        let Some(top) = allowed.iter().rev().find(|entry| entry.is_active_dialog()) else {
            return false;
        };
        if !include_unrendered && (!top.rendered_open || !top.is_painted()) {
            return false;
        }
        let focus_allowed = allowed
            .iter()
            .filter(|entry| entry.is_active_dialog())
            .any(|entry| entry.focus.root.contains_focused(window, cx));
        if focus_allowed {
            None
        } else {
            Some((top.opening.clone(), top.focus.clone(), top.rendered_open))
        }
    };
    if let Some((opening, target, rendered_open)) = redirect {
        target.focus(opening, rendered_open, window, cx);
        return true;
    }
    false
}

/// Reconciles painted modal state after a frame completes: calls
/// `window.refresh()` whenever the topmost painted modal priority changed so
/// `.cached(...)` lower views re-prepaint masked or unmasked, and verifies
/// modal focus containment once `rendered_frame` has swapped.
fn reconcile_modal_layers(window: &mut Window, in_draw: bool, cx: &mut App) {
    let window_id = window.window_handle().window_id();
    if let Some(notes) = WindowNotes::get(cx) {
        notes.reconcile_scheduled.borrow_mut().remove(&window_id);
        notes.modal_paint_changed.borrow_mut().remove(&window_id);
    }
    let Some(stack) = cx
        .try_global::<OpenDialogStacks>()
        .and_then(|stacks| stacks.windows.get(&window_id))
        .cloned()
    else {
        return;
    };

    let (priority_changed, current_priority) = {
        let mut stack_ref = stack.borrow_mut();
        stack_ref.prune_closed();
        let current = stack_ref.topmost_painted_modal_priority();
        stack_ref.reset_prepaint();
        let changed = current != stack_ref.last_blocking_modal_priority;
        stack_ref.last_blocking_modal_priority = current;
        (changed, current)
    };

    if priority_changed {
        if in_draw {
            window.defer(cx, |window, _| window.refresh());
        } else {
            window.refresh();
        }
    }

    if let Some(priority) = current_priority {
        crate::menu::dismiss_popups_below_modal(priority, window, cx);
        if !crate::focus_validation::has_pending_close_validation(window_id, cx) {
            let moved = enforce_modal_focus_in_stack(&stack, window, cx, true);
            // The focus-lost listener can move focus after the dialog was drawn.
            if moved && in_draw && !priority_changed {
                window.defer(cx, |window, _| window.refresh());
            }
        }
    }

    prune_window_if_idle(&stack, window_id, cx);
}

/// Returns whether `window_id` has an active dialog stack or a pending modal
/// paint change that needs post-frame reconciliation. Read-only.
pub(crate) fn has_active_modal_work(window_id: WindowId, cx: &App) -> bool {
    has_modal_paint_changed(window_id, cx)
        || cx
            .try_global::<OpenDialogStacks>()
            .is_some_and(|stacks| stacks.windows.contains_key(&window_id))
}

/// Called from `root_popup_guard` paint (or a rootless fallback paint).
/// Read-only and zero-work when no dialog stack exists for `window`; otherwise
/// schedules at most one post-draw reconciliation per frame so modal visibility
/// transitions (including `div().hidden()`, conditional mount/unmount, and
/// cached views) refresh `.cached(...)` subtrees once.
pub(crate) fn on_root_frame_paint(window: &mut Window, cx: &mut App) {
    let window_id = window.window_handle().window_id();
    if !has_active_modal_work(window_id, cx) {
        return;
    }
    let is_first = WindowNotes::of(cx)
        .reconcile_scheduled
        .borrow_mut()
        .insert(window_id);
    if !is_first {
        return;
    }
    window.defer(cx, |window, cx| {
        reconcile_modal_layers(window, false, cx);
    });
}

/// Called from [`crate::focus_validation::on_window_focus_lost`] before focus validation so
/// an unpainted (`div().hidden()`) modal is already inactive when focus
/// restoration runs.
pub(crate) fn on_focus_lost_reconcile(window: &mut Window, cx: &mut App) {
    let window_id = window.window_handle().window_id();
    let has_paint_change = has_modal_paint_changed(window_id, cx);
    let has_stack = cx
        .try_global::<OpenDialogStacks>()
        .is_some_and(|stacks| stacks.windows.contains_key(&window_id));
    if has_paint_change || has_stack {
        reconcile_modal_layers(window, true, cx);
    }
}

/// Called once per frame by [`FluentSurface::prepare`](crate::root::FluentSurface)
/// to clear stale Enter scopes, prune an empty dialog stack for this window,
/// and pull programmatic focus back in front of an open modal's scrim.
/// Returns after cheap read-only lookups when no dialog is open in this window.
pub(crate) fn prepare_window(window: &mut Window, cx: &mut App) {
    let window_id = window.window_handle().window_id();
    if cx
        .try_global::<DialogEnterScopes>()
        .is_some_and(|scopes| scopes.windows.contains_key(&window_id))
    {
        cx.global_mut::<DialogEnterScopes>()
            .windows
            .remove(&window_id);
    }
    if take_modal_paint_changed(window_id, cx) {
        reconcile_modal_layers(window, true, cx);
    }
    let Some(stack) = cx
        .try_global::<OpenDialogStacks>()
        .and_then(|stacks| stacks.windows.get(&window_id))
        .cloned()
    else {
        return;
    };
    stack.borrow_mut().reset_prepaint();
    if prune_window_if_idle(&stack, window_id, cx) {
        return;
    }
    if !crate::focus_validation::has_pending_close_validation(window_id, cx) {
        enforce_modal_focus_in_stack(&stack, window, cx, false);
        return;
    }
    // A close gives focus back after this frame. A control of the closed
    // overlay keeps it until then. Anything else focused behind the remaining
    // modal, by a handler in the same update, lets go of it now so it never
    // draws focused there; the close then gives focus back inside the modal.
    if let Some(focused) = window.focused(cx)
        && focused.is_rendered(window)
        && !is_focus_allowed_by_modal(&focused, window, cx)
        && !crate::focus_validation::pending_close_owns_focus(window, cx)
    {
        window.blur(cx);
    }
}

/// Continuous modal focus containment invoked from
/// [`crate::focus_validation::on_window_focus_lost`] when no pending focus validation took
/// over: pulls focus back into any remaining open modal and prunes empty stacks.
pub(crate) fn on_window_focus_lost_modal_check(window: &mut Window, cx: &mut App) {
    if focus_top_allowed_modal_if_needed(window, cx) {
        window.defer(cx, |window, _| window.refresh());
    }
}

/// Window-level capture key listener installed by [`FluentSurface`](crate::root::FluentSurface)
/// so a programmatic `focus()` behind an open modal's scrim cannot receive a
/// keystroke even before the next frame draws. Returns after one cheap lookup
/// when no dialog is open in this window.
pub(crate) fn capture_window_key_down(event: &KeyDownEvent, window: &mut Window, cx: &mut App) {
    let window_id = window.window_handle().window_id();
    if event.keystroke.key == "enter"
        && WindowNotes::get(cx)
            .is_some_and(|notes| notes.swallowed_enter.borrow().contains(&window_id))
    {
        if event.is_held {
            cx.stop_propagation();
            window.prevent_default();
            return;
        }
        clear_swallowed_enter(window_id, cx);
    }
    let Some(stack) = cx
        .try_global::<OpenDialogStacks>()
        .and_then(|stacks| stacks.windows.get(&window_id))
        .cloned()
    else {
        return;
    };
    if enforce_modal_focus_in_stack(&stack, window, cx, false) {
        cx.stop_propagation();
        window.prevent_default();
    }
}

/// Window-level capture key-up listener installed by
/// [`FluentSurface`](crate::root::FluentSurface) to swallow the release paired
/// with an Enter press that ran a [`Dialog`] default action.
pub(crate) fn capture_window_key_up(event: &KeyUpEvent, window: &mut Window, cx: &mut App) {
    if event.keystroke.key != "enter" {
        return;
    }
    let window_id = window.window_handle().window_id();
    if clear_swallowed_enter(window_id, cx) {
        cx.stop_propagation();
        window.prevent_default();
    }
}

fn is_currently_topmost(
    window: &Window,
    cx: &App,
    matches: impl FnOnce(&OpenDialogEntry) -> bool,
) -> bool {
    let window_id = window.window_handle().window_id();
    let Some(stack) = cx
        .try_global::<OpenDialogStacks>()
        .and_then(|stacks| stacks.windows.get(&window_id))
    else {
        return false;
    };
    let mut stack_ref = stack.borrow_mut();
    stack_ref.prune_closed();
    stack_ref
        .open
        .iter()
        .rev()
        .find(|entry| entry.is_active_dialog())
        .is_some_and(matches)
}

/// The non-deferred wrapper marks the dialog active before lower deferred
/// layers prepaint, so a new modal blocks them on this frame. An ancestor
/// with `div().hidden()` skips this step and the deferred host altogether.
fn dialog_prepaint_tracker(dialog_id: EntityId, window_id: WindowId) -> AnyElement {
    canvas(
        move |_, window, cx| {
            let dismiss_below_priority = cx
                .try_global::<OpenDialogStacks>()
                .and_then(|stacks| stacks.windows.get(&window_id))
                .and_then(|stack| {
                    let mut stack_ref = stack.borrow_mut();
                    let pos = stack_ref.open.iter().position(|e| e.id == dialog_id)?;
                    let entry = &mut stack_ref.open[pos];
                    entry.prepainted_this_frame = true;
                    entry.scrim = Scrim::default();
                    entry.modal.then_some(entry.priority)
                });
            if let Some(priority) = dismiss_below_priority {
                let to_dismiss = crate::menu::take_popups_below_modal(priority, window, cx);
                if !to_dismiss.is_empty() {
                    window.defer(cx, move |window, cx| {
                        for dismiss in to_dismiss {
                            dismiss(window, cx);
                        }
                    });
                }
            }
        },
        |_, _, _, _| {},
    )
    .absolute()
    .size_0()
    .into_any_element()
}

/// Zero-size element painted inside a dialog's deferred surface/backdrop that
/// keeps a paint guard alive across cached reuse.
///
/// The canvas takes focus in prepaint, after the deferred host has already
/// checked its focus handle. The opener may have claimed accessibility focus
/// this frame. Moving focus to the root here cannot add a second host claim,
/// and happens before paint registers input handlers. The preferred control
/// is chosen after the draw, once the dispatch tree includes the controls.
fn dialog_paint_tracker(dialog_id: EntityId, window_id: WindowId) -> AnyElement {
    canvas(
        move |_, window, cx| {
            let target = cx
                .try_global::<OpenDialogStacks>()
                .and_then(|stacks| stacks.windows.get(&window_id))
                .and_then(|stack| {
                    let mut stack = stack.borrow_mut();
                    let pos = stack.open.iter().position(|e| e.id == dialog_id)?;
                    let entry = &mut stack.open[pos];
                    entry.scrim.prepainted = true;
                    if !std::mem::take(&mut entry.needs_initial_focus) {
                        return None;
                    }
                    let entry = &stack.open[pos];
                    (stack.open.iter().rposition(|e| e.is_active_dialog()) == Some(pos))
                        .then(|| (entry.opening.clone(), entry.focus.clone(), entry.modal))
                });
            // A dialog closed and reopened in one update can still hold
            // focus on a control of the content it closed with: that focus
            // is the close's, not a choice made inside the new content.
            if let Some((opening, target, modal)) = target
                && (modal
                    || !crate::focus_validation::preserve_close_choice(window, cx)
                    || crate::focus_validation::pending_close_owns_focus(window, cx))
                && (!target.root.contains_focused(window, cx)
                    || target.root.is_focused(window)
                    || crate::focus_validation::pending_close_owns_focus(window, cx))
            {
                target.focus(opening, false, window, cx);
                // GPUI suppresses refresh while drawing; a dialog whose only
                // target is its root needs the next frame to settle.
                window.defer(cx, |window, _| window.refresh());
            }
        },
        move |_, _, window, cx| {
            if let Some(stack) = cx
                .try_global::<OpenDialogStacks>()
                .and_then(|stacks| stacks.windows.get(&window_id))
                .cloned()
                && let Some(entry) = stack
                    .borrow_mut()
                    .open
                    .iter_mut()
                    .find(|e| e.id == dialog_id)
            {
                entry.paint_token =
                    SurfaceGuard::paint(&entry.focus.root, SurfaceKind::Dialog, None, window, cx);
            }
            if !crate::menu::has_fluent_root(window, cx) {
                crate::focus_validation::on_focus_validation_paint(window, cx);
            }
        },
    )
    .absolute()
    .size_0()
    .into_any_element()
}

/// A dialog's resolved presentation.
struct Resolved {
    surface: gpui_kit::Hsla,
    border: gpui_kit::Hsla,
    overlay: gpui_kit::Hsla,
    foreground: gpui_kit::Hsla,
    radius: Pixels,
    stroke: Pixels,
    padding: Pixels,
    body_gap: Pixels,
    content_gap: Pixels,
    content_inset: Pixels,
    action_gap: Pixels,
    title_gap: Pixels,
    shadow: Vec<gpui_kit::BoxShadow>,
    font_family: SharedString,
    font_features: FontFeatures,
}

impl Resolved {
    fn new(theme: &FluentTheme, density: FluentSize) -> Self {
        let c = &theme.colors;
        let vertical = &theme.spacing.vertical;
        // Fluent's dialog has one spacing. A small one steps its padding down
        // as a small drawer does, and the gap in its content with it.
        let (padding, content_gap) = match density {
            FluentSize::Small => (vertical.l, vertical.s),
            FluentSize::Medium | FluentSize::Large => (vertical.xxl, vertical.m),
        };
        Self {
            surface: c.neutral_background_1,
            border: c.transparent_stroke,
            overlay: c.background_overlay,
            foreground: c.neutral_foreground_1,
            radius: theme.radius.xlarge,
            stroke: theme.stroke.thin,
            padding,
            // One gap separates title, content and actions.
            body_gap: theme.spacing.vertical.s,
            content_gap,
            // Fluent pads the content by the thick stroke and pulls it back
            // out by the same margin, so a focus ring on a control at the
            // content's edge has room inside the region.
            content_inset: theme.stroke.thick,
            action_gap: theme.spacing.horizontal.s,
            // The title and its close button are two columns of the body's
            // grid in Fluent, which has one gap for its rows and its columns.
            title_gap: theme.spacing.horizontal.s,
            // Fluent lifts a modal with its deepest elevation: the dialog is
            // the only thing on the screen that matters while it is open.
            shadow: theme.shadows.shadow_64.clone(),
            font_family: theme.font_family.clone(),
            font_features: theme.font_features.clone(),
        }
    }
}

/// What a dialog keeps between renders to move focus in and back out.
struct DialogFocus {
    /// The root of the dialog's focus trap.
    handle: FocusHandle,
    /// Temporary focus trap handle held only while a non-modal dialog sits
    /// above an open modal; dropping it releases Base's `FocusTrapManager`.
    trap_handle: Option<FocusHandle>,
    /// Whether the dialog was open the last time it rendered.
    was_open: bool,
    /// What had focus when the dialog opened.
    restore: Option<SavedFocus>,
}

struct MountedDialog {
    focus_handle: FocusHandle,
    trap_handle: Option<FocusHandle>,
    priority: usize,
    base_id: usize,
    topmost: bool,
    topmost_modal: bool,
    open_change_slot: Weak<OpenChangeSlot>,
    dialog_id: EntityId,
    window_id: WindowId,
}

impl Dialog {
    /// Keeps focus, open-order stacking, and unmount-safe `on_open_change`
    /// storage in step with the dialog's mounted lifetime.
    ///
    /// Returns `None` when the dialog is closed: steady-state closed renders
    /// touch only keyed state and reuse their callback slot without creating
    /// or removing `OpenDialogStacks` entries.
    fn mount_state(&self, window: &mut Window, cx: &mut App) -> Option<MountedDialog> {
        // Base makes a new focus handle each time its dialog is constructed,
        // and this type is rebuilt every render, so the handle is kept here or
        // the trap would be re-rooted on every frame.
        let focus = window.use_keyed_state(self.id.clone(), cx, |_, cx| DialogFocus {
            handle: cx.focus_handle(),
            trap_handle: None,
            was_open: false,
            restore: None,
        });
        let dialog_id = focus.entity_id();
        let open = self.handle.is_open();
        let was_open = focus.read(cx).was_open;
        let modal = self.modal_type == DialogModalType::Modal;
        let window_id = window.window_handle().window_id();

        if !open && !was_open {
            // Fast path for a steady-state closed dialog: no stack lookup,
            // no map insert/remove, and reuse the existing `OpenChangeSlot`
            // in place so closed renders do not allocate per frame.
            let handle = focus.read(cx).handle.clone();
            let open_change_slot = window.with_global_id(
                (self.id.clone(), "fluent-dialog-mount").into(),
                |global_id, window| {
                    window.with_element_state(global_id, |state: Option<DialogMountState>, _| {
                        let state = match state {
                            Some(state) if state.id == dialog_id => {
                                *state.open_change.handler.borrow_mut() =
                                    self.on_open_change.clone();
                                *state.open_change.handle.borrow_mut() = self.handle.clone();
                                state.open_change.modal.set(modal);
                                state
                            }
                            _ => DialogMountState {
                                id: dialog_id,
                                stack: Weak::new(),
                                open_change: Rc::new(OpenChangeSlot {
                                    handler: RefCell::new(self.on_open_change.clone()),
                                    handle: RefCell::new(self.handle.clone()),
                                    modal: Cell::new(modal),
                                    focus_handle: handle.clone(),
                                    focus_state: focus.clone(),
                                }),
                            },
                        };
                        let weak = Rc::downgrade(&state.open_change);
                        (weak, state)
                    })
                },
            );
            let _ = gpui_kit::base::Dialog::new(cx)
                .handle(self.handle.clone())
                .on_open_change(make_base_open_change(
                    open_change_slot,
                    dialog_id,
                    window_id,
                ));
            return None;
        }

        ensure_window_closed_observer(cx);
        crate::focus_validation::mark_window_live(window_id, cx);
        crate::menu::ensure_rootless_observer(window, cx);
        let handle = focus.read(cx).handle.clone();
        let stack = cx
            .default_global::<OpenDialogStacks>()
            .windows
            .entry(window_id)
            .or_default()
            .clone();
        let weak_stack = Rc::downgrade(&stack);

        // Allocate a fresh `OpenChangeSlot` while open or closing so replacing
        // an active `DialogHandle` under the same element id immediately drops
        // the old slot and invalidates the old handle's `Weak` callback;
        // unmounting drops the element state and invalidates it the same way.
        let fresh_slot = Rc::new(OpenChangeSlot {
            handler: RefCell::new(self.on_open_change.clone()),
            handle: RefCell::new(self.handle.clone()),
            modal: Cell::new(modal),
            focus_handle: handle.clone(),
            focus_state: focus.clone(),
        });
        let open_change_slot = Rc::downgrade(&fresh_slot);
        window.with_global_id(
            (self.id.clone(), "fluent-dialog-mount").into(),
            |global_id, window| {
                window.with_element_state(global_id, |state: Option<DialogMountState>, _| {
                    let state = match state {
                        Some(mut state) if state.id == dialog_id => {
                            state.stack = weak_stack.clone();
                            state.open_change = fresh_slot;
                            state
                        }
                        _ => DialogMountState {
                            id: dialog_id,
                            stack: weak_stack.clone(),
                            open_change: fresh_slot,
                        },
                    };
                    ((), state)
                });
            },
        );

        let target = DialogFocusTarget {
            root: handle.clone(),
            preferred: self.initial_focus.clone(),
        };
        let path: Rc<[ElementId]> =
            window.with_global_id(self.id.clone(), |path, _| path.iter().cloned().collect());
        let (priority, base_id, topmost, topmost_modal, traps_focus, stack_restore) = {
            let mut stack_ref = stack.borrow_mut();
            if open {
                stack_ref.prune_closed();
                if let Some(entry) = stack_ref
                    .open
                    .iter_mut()
                    .find(|entry| entry.id == dialog_id)
                {
                    // Keep the mounted handle, modality and focus handle current
                    // if the handle or modality changed under the same id, while
                    // keeping `entry.layer` stable so closing a lower dialog
                    // does not reset this dialog's Base host or focus trap id.
                    entry.handle = self.handle.clone();
                    entry.modal = modal;
                    entry.focus = target;
                    entry.rendered_open = true;
                    entry.path = path;
                } else {
                    let handoff = stack_ref.sync_handoff.clone();
                    stack_ref.push_top(OpenDialogEntry {
                        id: dialog_id,
                        opening: Rc::new(()),
                        handle: self.handle.clone(),
                        modal,
                        layer: 0,
                        priority: 0,
                        focus: target,
                        restore: handoff.flatten(),
                        rendered_open: true,
                        paint_token: Weak::new(),
                        needs_initial_focus: false,
                        prepainted_this_frame: false,
                        scrim: Scrim::default(),
                        path,
                    });
                }
                let pos = stack_ref
                    .open
                    .iter()
                    .position(|entry| entry.id == dialog_id)
                    .unwrap_or(0);
                let priority = stack_ref.place(pos, layer::current());
                let base_id = stack_ref.open[pos].layer;
                let topmost = pos + 1 == stack_ref.open.len();
                let modal_idx = stack_ref.topmost_modal_index();
                let topmost_modal = modal && modal_idx == Some(pos);
                let traps_focus = !modal && modal_idx.is_some_and(|m| pos > m);
                let entry_restore = stack_ref.open[pos].restore.clone();
                (
                    priority,
                    base_id,
                    topmost,
                    topmost_modal,
                    traps_focus,
                    entry_restore,
                )
            } else {
                // Remove `dialog_id` BEFORE `prune_closed()` so its saved
                // `restore` target is not discarded while `handle.is_open()`
                // is already `false`.
                let removed = stack_ref.remove(dialog_id);
                stack_ref.prune_closed();
                if removed.as_ref().is_some_and(|e| e.modal) {
                    WindowNotes::of(cx).note_modal_paint_changed(window_id);
                }
                let restore = removed.and_then(|e| e.restore);
                stack_ref.hand_down_restore(&handle, restore.as_ref(), window);
                (0, 0, false, false, false, restore)
            }
        };

        let trap_handle = focus.update(cx, |focus, cx| {
            if open && traps_focus {
                Some(
                    focus
                        .trap_handle
                        .get_or_insert_with(|| cx.focus_handle())
                        .clone(),
                )
            } else {
                focus.trap_handle = None;
                None
            }
        });

        if was_open != open {
            let focused = window.focused(cx);
            let inside = handle.contains_focused(window, cx);
            // Focus goes back only if it is still the dialog's to give: a
            // handler that closed the dialog and then focused something else
            // meant it.
            let pending = crate::focus_validation::pending_close_restore(window, cx);
            let give_back = focused.is_none() || inside || pending.is_some();
            let restore = focus.update(cx, |focus, cx| {
                focus.was_open = open;
                if open {
                    let saved = stack_restore.or_else(|| match pending.clone() {
                        Some(pending) => pending,
                        None => SavedFocus::capture(window, cx),
                    });
                    focus.restore = saved.clone();
                    saved
                } else {
                    let saved = stack_restore.or_else(|| focus.restore.take());
                    focus.restore = None;
                    saved
                }
            });
            if open {
                // Keep the stack entry's restore target synchronized so a later
                // synchronous close callback can hand it off to a chained dialog,
                // and arm initial focus for `dialog_paint_tracker` so a
                // hidden dialog (`div().hidden()`) never blurs the page before
                // it actually paints.
                let mut stack_ref = stack.borrow_mut();
                if let Some(entry) = stack_ref.open.iter_mut().find(|e| e.id == dialog_id) {
                    if let Some(saved) = restore
                        && entry.restore.is_none()
                    {
                        entry.restore = Some(saved);
                    }
                    if topmost
                        && (!handle.contains_focused(window, cx)
                            || handle.is_focused(window)
                            || pending.is_some())
                    {
                        entry.needs_initial_focus = true;
                    }
                }
            } else {
                // Reached when the mounted `DialogHandle` was swapped for an
                // already-closed handle without `make_base_open_change(false)`
                // running; use the same close-focus order.
                resolve_and_schedule_close_focus(
                    restore,
                    &handle,
                    give_back,
                    Some(&stack),
                    window,
                    cx,
                );
            }
        }

        prune_window_if_idle(&stack, window_id, cx);

        if !open {
            let _ = gpui_kit::base::Dialog::new(cx)
                .handle(self.handle.clone())
                .on_open_change(make_base_open_change(
                    open_change_slot,
                    dialog_id,
                    window_id,
                ));
            return None;
        }

        Some(MountedDialog {
            focus_handle: handle,
            trap_handle,
            priority,
            base_id,
            topmost,
            topmost_modal,
            open_change_slot,
            dialog_id,
            window_id,
        })
    }
}

/// All dialogs opened synchronously by this callback can read the same
/// return target. Nested callbacks restore the enclosing handoff.
pub(crate) fn with_sync_handoff(
    handoff: Option<Option<SavedFocus>>,
    window: &mut Window,
    cx: &mut App,
    callback: impl FnOnce(&mut Window, &mut App),
) {
    let Some(restore) = handoff else {
        return callback(window, cx);
    };
    let id = window.window_handle().window_id();
    let stack = cx
        .default_global::<OpenDialogStacks>()
        .windows
        .entry(id)
        .or_default()
        .clone();
    let previous = stack.borrow_mut().sync_handoff.replace(restore);
    callback(window, cx);
    stack.borrow_mut().sync_handoff = previous;
    prune_window_if_idle(&stack, id, cx);
}

fn make_base_open_change(
    weak_slot: Weak<OpenChangeSlot>,
    dialog_id: EntityId,
    window_id: WindowId,
) -> impl Fn(bool, gpui_kit::base::DialogChangeReason, &mut Window, &mut App) + 'static {
    move |open, _, window, cx| {
        let Some(slot) = weak_slot.upgrade() else {
            return;
        };
        let current_handle = slot.handle.borrow().clone();
        // If this `DialogHandle` was replaced under the same element id while
        // reusing `OpenChangeSlot`, its state will not match the current handle.
        if current_handle.is_open() != open {
            return;
        }
        let modal = slot.modal.get();
        ensure_window_closed_observer(cx);
        crate::focus_validation::mark_window_live(window_id, cx);
        crate::menu::ensure_rootless_observer(window, cx);
        let stack = cx
            .default_global::<OpenDialogStacks>()
            .windows
            .entry(window_id)
            .or_default()
            .clone();
        let pending_restore = crate::focus_validation::pending_close_restore(window, cx);
        let close_context = {
            let mut stack_ref = stack.borrow_mut();
            if open {
                stack_ref.prune_closed();
                let restore = match stack_ref.sync_handoff.clone() {
                    Some(handoff) => handoff,
                    None => match pending_restore {
                        Some(pending) => pending,
                        None => SavedFocus::capture(window, cx),
                    },
                };
                stack_ref.push_top(OpenDialogEntry {
                    id: dialog_id,
                    opening: Rc::new(()),
                    handle: current_handle,
                    modal,
                    layer: 0,
                    priority: 0,
                    // The first render supplies the current initial focus.
                    focus: DialogFocusTarget {
                        root: slot.focus_handle.clone(),
                        preferred: None,
                    },
                    restore,
                    rendered_open: false,
                    paint_token: Weak::new(),
                    needs_initial_focus: false,
                    prepainted_this_frame: false,
                    scrim: Scrim::default(),
                    // Its next render says where it is, before it is painted.
                    path: Rc::from([]),
                });
                None
            } else {
                // Remove `dialog_id` BEFORE `prune_closed()` because Base's
                // `DialogHandle::set_open(false)` flips `open` to `false`
                // before invoking `on_open_change`.
                let removed = stack_ref.remove(dialog_id);
                stack_ref.prune_closed();
                // `DialogHandle::set_open(false)` immediately follows this
                // callback with `window.refresh()`, so cached lower views will
                // re-prepaint on the upcoming frame; synchronize the tracked
                // modal priority now so an empty stack can prune cleanly.
                stack_ref.last_blocking_modal_priority = stack_ref.topmost_painted_modal_priority();
                let saved_restore = removed
                    .and_then(|e| e.restore)
                    .or_else(|| slot.focus_state.read(cx).restore.clone());
                stack_ref.hand_down_restore(&slot.focus_handle, saved_restore.as_ref(), window);
                let focused_before = window.focused(cx);
                let inside_before = slot.focus_handle.contains_focused(window, cx);
                // A control of an overlay closed earlier in this update is
                // still focused: what this close gives back is wanted instead.
                let owned_focus =
                    focused_before.is_none() || inside_before || pending_restore.is_some();
                Some((owned_focus, focused_before, saved_restore))
            }
        };

        if !open {
            // A press that closed this dialog must not run its default action,
            // even if the dialog is reopened before the press is handled.
            block_enter_for_closed_dialog(dialog_id, window_id, cx);
            // Mark the dialog's focus state closed now so the next render does
            // not repeat close-focus handling.
            slot.focus_state.update(cx, |focus, _| {
                focus.was_open = false;
                focus.restore = None;
            });
        }

        let handler = slot.handler.borrow().clone();
        if let Some((owned_focus, before, restore)) = close_context {
            if let Some(handler) = handler {
                with_sync_handoff(
                    owned_focus.then(|| restore.clone()),
                    window,
                    cx,
                    |window, cx| {
                        handler(&false, window, cx);
                    },
                );
            }
            let owns_focus = owned_focus || window.focused(cx) != before;
            resolve_and_schedule_close_focus(
                restore,
                &slot.focus_handle,
                owns_focus,
                Some(&stack),
                window,
                cx,
            );
            prune_window_if_idle(&stack, window_id, cx);
        } else if let Some(handler) = handler {
            handler(&true, window, cx);
        }
    }
}

impl RenderOnce for Dialog {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Some(mounted) = self.mount_state(window, cx) else {
            return crate::menu::fallback_release_guard(window, cx)
                .unwrap_or_else(|| Empty.into_any_element());
        };
        let focus_handle = mounted.focus_handle;
        let density = crate::size::resolve_control_size(self.density, cx);
        let style = Resolved::new(cx.fluent(), density);
        let max_width = self.max_width.unwrap_or(px(600.));
        let title = self.title.clone();
        let closable = self.is_closable();
        let accessible_name = self.accessibility_label.or_else(|| title.clone());
        let has_actions = !self.actions.is_empty() || !self.start_actions.is_empty();
        let has_content = self.description.is_some() || !self.children.is_empty();
        // Base lays the dialog over the whole viewport, and paints it deferred,
        // outside the window frame's clip. On a client-decorated window the
        // viewport includes the shadow margin, so the dialog is placed over the
        // surface instead and its backdrop takes the frame's corners: the
        // scrim then dims the window, not the desktop around it.
        let insets = window_content_insets(window);
        let radii = window_corner_radii(window);
        let viewport = window.viewport_size();
        let max_height = viewport.height - insets.top - insets.bottom;
        let body_height = (max_height
            - (style.padding + crate::focus::snapped_stroke(window, style.stroke)) * 2.)
            .max(Pixels::ZERO);
        let min_content_height = cx.fluent().spacing.vertical.xxxl;
        let rtl = LayoutDirection::global(cx).is_rtl();
        let scroll = has_content.then(|| {
            window
                .use_keyed_state((self.id.clone(), "fluent-dialog-scroll"), cx, |_, _| {
                    ScrollHandle::new()
                })
                .read(cx)
                .clone()
        });

        let (open_change_slot, open_change_id, window_id) = (
            mounted.open_change_slot,
            mounted.dialog_id,
            mounted.window_id,
        );
        let enter_focus = focus_handle.clone();
        let capture_focus = focus_handle.clone();
        let default_bounds = self
            .default_action
            .as_ref()
            .map(|action| (action.index, action.bounds.clone()));
        let default_action = self.default_action;
        let modal = self.modal_type == DialogModalType::Modal;

        if !modal {
            // Keep the handle's `on_open_change` listener current using Base's
            // public builder.
            let _ = gpui_kit::base::Dialog::new(cx)
                .handle(self.handle.clone())
                .on_open_change(make_base_open_change(
                    open_change_slot.clone(),
                    open_change_id,
                    window_id,
                ));
        }

        // The title and its close button step down together, and only for a
        // small dialog in a compact application.
        let (title_role, close_size) = if is_compact(density, cx) {
            (TextRole::Subtitle2, FluentSize::Small)
        } else {
            (TextRole::Subtitle1, FluentSize::Medium)
        };
        let close_icon = dismiss_icon(IconName::Dismiss24, close_size, cx);
        // A small button is centred on the title's first line: the shorter of
        // the two starts half the difference lower, which is the button only
        // where the text is enlarged. A medium button is taller than the line
        // and both start where the row does, as in Fluent.
        let title_line = title_role.token(cx.fluent()).line_height;
        let close_drop = if closable && close_size == FluentSize::Small {
            (title_line - close_size.control_height()) / 2.
        } else {
            px(0.)
        };
        let title_drop = (-close_drop).max(px(0.));
        let close_button = {
            let text = crate::TextOverrides::current(cx);
            let handle = self.handle.clone();
            move || {
                DialogClose::new().child(
                    // Base's wrapper closes on a pointer click only. The button
                    // closes on every activation, and keeps the click from
                    // reaching the wrapper and closing twice.
                    Button::new(part::CLOSE)
                        .with_size(close_size)
                        .with_appearance(ButtonAppearance::Subtle)
                        // The glyph of Fluent's "Title custom action" story:
                        // the 24px drawing, at the 20px of a button's glyph.
                        .icon(close_icon)
                        .accessibility_label(
                            self.close_label
                                .clone()
                                .unwrap_or_else(|| text.label(crate::BuiltinText::Close, "Close")),
                        )
                        .on_click({
                            let handle = handle.clone();
                            move |_, window, cx| {
                                cx.stop_propagation();
                                handle.close(window, cx);
                            }
                        }),
                )
            }
        };

        let priority = mounted.priority;

        // Base's part sizes the popup and keeps a press on it from reaching
        // what is behind it; the surface inside it is Fluent's. Wrap the
        // surface in `in_layer(priority, ..)` so an overlay Drawer or other
        // deferred control opened from inside this dialog paints above it.
        let surface = in_layer(
            priority,
            div()
                .id(part::SURFACE)
                .test_support()
                .max_h(max_height)
                .p(style.padding)
                .rounded(style.radius)
                .border(style.stroke)
                .border_color(style.border)
                .bg(style.surface)
                .text_color(style.foreground)
                .font_family(style.font_family.clone())
                .font_features(style.font_features.clone())
                .shadow(style.shadow.clone())
                .child(
                    v_flex()
                        .id(part::BODY)
                        .test_support()
                        .max_h(body_height)
                        .gap(style.body_gap)
                        .map(|this| match title.clone() {
                            Some(title) => this.child(
                                div()
                                    .flex_row_dir(cx)
                                    .flex_none()
                                    // The title's box is the row's height,
                                    // which a close button makes taller than a
                                    // line of it.
                                    .items_stretch()
                                    .justify_between()
                                    .gap(style.title_gap)
                                    .child(
                                        // The title takes the row's width,
                                        // less a close button.
                                        DialogTitle::new()
                                            .flex()
                                            .flex_col()
                                            .flex_1()
                                            .min_w_0()
                                            .child(
                                                Text::new(title)
                                                    .presentational(true)
                                                    .with_id(part::TITLE)
                                                    .with_role(title_role)
                                                    .pt(title_drop)
                                                    .flex_grow_1(),
                                            ),
                                    )
                                    .when(closable, |this| {
                                        if close_drop > px(0.) {
                                            this.child(
                                                div()
                                                    .flex_none()
                                                    .mt(close_drop)
                                                    .child(close_button()),
                                            )
                                        } else {
                                            this.child(close_button())
                                        }
                                    }),
                            ),
                            // A closable non-modal dialog always shows its
                            // close button even without a title so it stays
                            // dismissible after focus leaves it.
                            None if !modal && closable => this.child(
                                div()
                                    .flex_row_dir(cx)
                                    .items_center()
                                    .flex_none()
                                    .justify_flex_end()
                                    .child(close_button()),
                            ),
                            None => this,
                        })
                        // The description and the caller's content are
                        // one region in Fluent's dialog, so they share
                        // one slot in the body and are spaced within it.
                        .when_some(scroll, |this, scroll| {
                            // Keep the children at their natural heights so flex
                            // cannot shrink the rows instead of scrolling them.
                            let contents = v_flex()
                                .flex_none()
                                .gap(style.content_gap)
                                .when_some(self.description, |this, description| {
                                    this.child(
                                        DialogDescription::new().child(
                                            Text::new(description)
                                                .with_id(part::DESCRIPTION)
                                                .with_role(TextRole::Body1),
                                        ),
                                    )
                                })
                                .children(
                                    self.children.into_iter().map(crate::layout::TabFocusPart),
                                );
                            let viewport = v_flex()
                                .id(part::CONTENT)
                                .test_support()
                                .p(style.content_inset)
                                .overflow_y_scroll()
                                .track_scroll(&scroll)
                                .map(|region| crate::layout::reveal_tab_focus(region, &scroll))
                                .child(contents);
                            // Fluent's 32px minimum applies when shrinking. In
                            // this auto-height column a percentage basis sizes
                            // to content, while the specified height caps the
                            // wrapper's automatic minimum. A shorter line thus
                            // keeps its original height and spacing.
                            this.child(
                                v_flex()
                                    .h(min_content_height)
                                    .flex_basis(gpui_kit::relative(1.))
                                    .m(-style.content_inset)
                                    .child(viewport),
                            )
                            .child(
                                Scrollbar::vertical(&scroll)
                                    .mode(ScrollbarMode::Always)
                                    .placement(if rtl {
                                        ScrollbarPlacement::BottomLeft
                                    } else {
                                        ScrollbarPlacement::BottomRight
                                    })
                                    .styles(crate::paint::scrollbar_styles(cx)),
                            )
                        })
                        .when(has_actions, |this| {
                            // Each group keeps the order its actions
                            // were given in; see `action`. A group is
                            // as wide as its buttons.
                            let end = (!self.actions.is_empty()).then(|| {
                                div()
                                    .flex_row_dir(cx)
                                    .items_center()
                                    .when_some(default_bounds, |this, (index, slot)| {
                                        this.on_children_prepainted(move |bounds, _, _| {
                                            if let Some(&button_bounds) = bounds.get(index) {
                                                slot.set(button_bounds);
                                            }
                                        })
                                    })
                                    .id(part::ACTIONS)
                                    .test_support()
                                    .flex_none()
                                    .gap(style.action_gap)
                                    .children(self.actions)
                            });
                            let start = (!self.start_actions.is_empty()).then(|| {
                                div()
                                    .flex_row_dir(cx)
                                    .items_center()
                                    .id(part::ACTIONS_START)
                                    .test_support()
                                    .flex_none()
                                    .gap(style.action_gap)
                                    .children(self.start_actions)
                            });
                            match (start, end) {
                                // At the body's trailing edge.
                                (None, Some(end)) => this.child(if rtl {
                                    end.self_start()
                                } else {
                                    end.self_end()
                                }),
                                // One group at each end of the row,
                                // which Fluent's grid spaces by its
                                // one gap where they would meet.
                                (start, end) => this.child(
                                    div()
                                        .flex_row_dir(cx)
                                        .items_center()
                                        .flex_none()
                                        .w_full()
                                        .justify_between()
                                        .gap(style.title_gap)
                                        .children(start)
                                        .children(end),
                                ),
                            }
                        }),
                ),
        );
        let reach = if modal {
            AccessKeyReach::Modal
        } else {
            AccessKeyReach::WhileFocused
        };
        let surface =
            surface.with_access_keys_options(&focus_handle, reach, self.access_keys_without_alt);
        let popup = DialogPopup::new()
            .w_full()
            .max_w(max_width)
            .child(div().id(self.id.clone()).test_support().child(surface));

        if modal {
            let backdrop_handle = self.handle.clone();
            let base_dialog = gpui_kit::base::Dialog::new(cx)
                .focus_handle(focus_handle)
                // Keep the assistive-technology modal flag on the topmost
                // modal even when a non-modal tool floats above it, while
                // allowing backdrop press dismissal only when truly topmost.
                .stacked_layer(
                    mounted.base_id,
                    layer::base_dialog_layer(priority),
                    mounted.topmost_modal,
                )
                .close_on_backdrop_press(mounted.topmost)
                // The scrim below takes every press on it: Base's own handler
                // leaves those over a title bar alone.
                .dismiss_below_y(viewport.height + px(1.))
                .handle(self.handle.clone())
                .on_open_change(make_base_open_change(
                    open_change_slot,
                    open_change_id,
                    window_id,
                ))
                .when_some(accessible_name, |this, name| this.accessibility_label(name))
                // Base binds Enter to "confirm and close" anywhere in a dialog.
                // Fluent declines Base's action so Enter reaches the focused
                // control and any application wrappers first; an opt-in
                // default action runs in the bubble phase below.
                //
                // Base also takes an Enter that nothing in the dialog acted
                // on, and stops it (`gpui-base-1.1.0/src/dialog.rs:100`). It
                // does so only where it binds the keys itself, so its key
                // context is off and the element around it has it instead:
                // Escape still closes the dialog through Base's `Cancel`.
                .close_on_escape(false)
                .on_ok(|_, _, cx| {
                    cx.propagate();
                    false
                })
                .top(insets.top)
                .left(insets.left)
                .w(viewport.width - insets.left - insets.right)
                .h(max_height)
                .backdrop(
                    // Base's part is the slot; the scrim is its child so that it
                    // can be identified, which a Base part cannot be. It covers
                    // the whole window and blocks all of it: what of the window
                    // stays in reach under a modal dialog is its chrome, which
                    // is drawn over the scrim by the elements that own it.
                    DialogBackdrop::new().absolute().inset_0().child(
                        div()
                            .id(part::BACKDROP)
                            .test_support()
                            .size_full()
                            .rounded_tl(radii.top_left)
                            .rounded_tr(radii.top_right)
                            .rounded_bl(radii.bottom_left)
                            .rounded_br(radii.bottom_right)
                            .bg(style.overlay)
                            .occlude()
                            .child(dialog_paint_tracker(open_change_id, window_id))
                            // The scrim is painted after everything of a lower
                            // priority, so it hears a press or a turn of the
                            // wheel first and stops it, even where GPUI has put
                            // a lower element's hitbox over the scrim's.
                            .on_scroll(|_, _, cx| cx.stop_propagation())
                            .on_any_mouse_down(move |event, window, cx| {
                                cx.stop_propagation();
                                if event.button == MouseButton::Left
                                    && is_currently_topmost(window, cx, |top| {
                                        top.id == open_change_id
                                    })
                                {
                                    backdrop_handle.close(window, cx);
                                }
                            }),
                    ),
                )
                .popup(popup)
                .refine_style(&self.style);
            let capture_focus_key = capture_focus.clone();
            return div()
                .absolute()
                .size_0()
                .key_context(KEY_CONTEXT)
                .capture_action(move |action: &Enter, window, cx| {
                    if !action.secondary && !action.shift {
                        push_dialog_enter_scope(open_change_id, &capture_focus, true, window, cx);
                    }
                })
                .capture_key_down(move |event, window, cx| {
                    if is_plain_enter(event) {
                        push_dialog_enter_scope(
                            open_change_id,
                            &capture_focus_key,
                            false,
                            window,
                            cx,
                        );
                    }
                })
                .on_key_down({
                    let dialog_open = self.handle.clone();
                    move |event, window, cx| {
                        handle_dialog_enter(
                            open_change_id,
                            event,
                            &enter_focus,
                            default_action.as_ref(),
                            &dialog_open,
                            window,
                            cx,
                        );
                    }
                })
                .child(dialog_prepaint_tracker(open_change_id, window_id))
                .child(base_dialog)
                .into_any_element();
        }

        // Non-modal: no backdrop, no focus trap unless an open modal sits
        // underneath it, and no `set_modal()` flag. The positioning wrapper
        // takes no input so controls outside the dialog stay interactive;
        // `DialogPopup` occludes presses on the surface itself.
        let escape_handle = self.handle.clone();
        let capture_focus_key = capture_focus.clone();
        let host = div()
            .id((self.id.clone(), "fluent-dialog-non-modal"))
            .test_support()
            .w_full()
            .max_w(max_width)
            .role(Role::Dialog)
            .when_some(accessible_name, |this, name| this.aria_label(name))
            .track_focus(&focus_handle)
            .key_context(KEY_CONTEXT)
            .on_action(move |_: &Cancel, window, cx| {
                escape_handle.close(window, cx);
            })
            .capture_action(move |action: &Enter, window, cx| {
                if !action.secondary && !action.shift {
                    push_dialog_enter_scope(open_change_id, &capture_focus, true, window, cx);
                }
            })
            .capture_key_down(move |event, window, cx| {
                if is_plain_enter(event) {
                    push_dialog_enter_scope(open_change_id, &capture_focus_key, false, window, cx);
                }
            })
            .on_key_down({
                let dialog_open = self.handle.clone();
                move |event, window, cx| {
                    handle_dialog_enter(
                        open_change_id,
                        event,
                        &enter_focus,
                        default_action.as_ref(),
                        &dialog_open,
                        window,
                        cx,
                    );
                }
            })
            .child(dialog_paint_tracker(open_change_id, window_id))
            .child(popup);
        // Always keep the same outer wrapper id `(self.id, "fluent-dialog-trap")`
        // so toggling the temporary focus trap or changing stack layers never
        // alters the `GlobalElementId` path of controls inside the dialog.
        let trap_id: ElementId = (self.id, "fluent-dialog-trap").into();
        let host = match mounted.trap_handle {
            Some(trap) => div()
                .w_full()
                .max_w(max_width)
                .focus_trap(trap_id, &trap)
                .child(host)
                .into_any_element(),
            None => div()
                .id(trap_id)
                .w_full()
                .max_w(max_width)
                .child(host)
                .into_any_element(),
        };

        div()
            .absolute()
            .size_0()
            .child(dialog_prepaint_tracker(open_change_id, window_id))
            .child(
                deferred(
                    anchored().position(point(px(0.), px(0.))).child(
                        div()
                            .absolute()
                            .top(insets.top)
                            .left(insets.left)
                            .w(viewport.width - insets.left - insets.right)
                            .h(max_height)
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(host)
                            .refine_style(&self.style),
                    ),
                )
                .with_priority(priority),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Input, InputState};
    use gpui_kit::base::Root;
    use gpui_kit::test::TestWindowExt as _;
    use gpui_kit::{AppContext as _, Context, Entity, Render, TestAppContext, size};

    #[gpui_kit::test]
    fn only_painted_backdrops_lift_chrome(cx: &mut TestAppContext) {
        struct Backdrops {
            hidden: bool,
            upper: DialogHandle,
            fluent: DialogHandle,
            draws: usize,
        }
        impl Render for Backdrops {
            fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                self.draws += 1;
                div()
                    .child(Dialog::new("fluent", &self.fluent).title("Review"))
                    .child(
                        gpui_kit::base::Dialog::new(cx)
                            .open(true)
                            .layer(1, !self.upper.is_open())
                            .backdrop(modal_backdrop(
                                div().size_full().when(self.hidden, |el| el.hidden()),
                            )),
                    )
                    .child(
                        gpui_kit::base::Dialog::new(cx)
                            .handle(self.upper.clone())
                            .layer(2, true)
                            .backdrop(modal_backdrop(div().size_full())),
                    )
            }
        }
        struct Page(Option<Entity<Backdrops>>);
        impl Render for Page {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                div().size_full().children(
                    self.0
                        .clone()
                        .map(|view| view.cached(StyleRefinement::default().size_full())),
                )
            }
        }

        cx.update(crate::init);
        cx.update(|cx| cx.set_reduce_motion(true));
        let upper = DialogHandle::new(true);
        let fluent = DialogHandle::new(false);
        let backdrops = cx.new(|_| Backdrops {
            hidden: false,
            upper: upper.clone(),
            fluent: fluent.clone(),
            draws: 0,
        });
        let page = cx.new(|_| Page(Some(backdrops.clone())));
        let win: gpui_kit::AnyWindowHandle = cx
            .open_window(size(px(640.), px(480.)), |window, cx| {
                Root::new(page.clone(), window, cx)
            })
            .into();
        let check = |cx: &mut TestAppContext, highest: Option<usize>| {
            for _ in 0..3 {
                cx.update_window(win, |_, w, c| w.draw(c).clear(c)).unwrap();
                cx.run_until_parked();
            }
            cx.update_window(win, |_, w, c| {
                assert_eq!(chrome_priority(w, c), highest.map(layer::chrome));
                assert_eq!(is_layer_blocked_by_modal(0, w, c), fluent.is_open());
                if highest.is_none() {
                    assert!(!has_active_modal_work(win.window_id(), c));
                }
            })
            .unwrap();
        };
        check(cx, Some(3010));
        let draws = cx.read(|c| backdrops.read(c).draws);
        check(cx, Some(3010));
        assert_eq!(draws, cx.read(|c| backdrops.read(c).draws));

        cx.update_window(win, |_, w, c| {
            upper.close(w, c);
            w.draw(c).clear(c);
            upper.open(w, c);
            w.draw(c).clear(c);
        })
        .unwrap();
        check(cx, Some(3010));
        cx.update_window(win, |_, w, c| upper.close(w, c)).unwrap();
        check(cx, Some(2010));
        cx.update_window(win, |_, w, c| fluent.open(w, c)).unwrap();
        check(cx, Some(2010));
        backdrops.update(cx, |view, cx| {
            view.hidden = true;
            cx.notify();
        });
        check(cx, Some(1010));
        cx.update_window(win, |_, w, c| fluent.close(w, c)).unwrap();
        check(cx, None);
        cx.update_window(win, |_, w, c| upper.open(w, c)).unwrap();
        check(cx, Some(3010));
        page.update(cx, |page, cx| {
            page.0 = None;
            cx.notify();
        });
        check(cx, None);
        page.update(cx, |page, cx| {
            page.0 = Some(backdrops);
            cx.notify();
        });
        check(cx, Some(3010));
        cx.update_window(win, |_, w, _| w.remove_window()).unwrap();
        cx.read(|c| assert!(!has_active_modal_work(win.window_id(), c)));
    }

    struct RegistryHarness {
        dialog: DialogHandle,
        input: Entity<InputState>,
        mount_controls: bool,
    }

    impl Render for RegistryHarness {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            if !self.mount_controls {
                return div().into_any_element();
            }
            div()
                .child(
                    Dialog::new("dlg", &self.dialog)
                        .title("Registry test")
                        .child(Input::new(&self.input).id("field")),
                )
                .into_any_element()
        }
    }

    #[gpui_kit::test]
    fn window_registries_remove_empty_and_closed_window_entries(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let dialog = DialogHandle::new(true);
        let view_slot: Rc<RefCell<Option<Entity<RegistryHarness>>>> = Rc::default();
        let win1: gpui_kit::AnyWindowHandle = cx
            .open_window(size(px(640.), px(480.)), {
                let dialog = dialog.clone();
                let view_slot = view_slot.clone();
                move |window, cx| {
                    let input = cx.new(|cx| InputState::new(window, cx));
                    let view = cx.new(|_| RegistryHarness {
                        dialog,
                        input,
                        mount_controls: true,
                    });
                    *view_slot.borrow_mut() = Some(view.clone());
                    Root::new(view, window, cx)
                }
            })
            .into();
        let win1_id = win1.window_id();

        cx.update_window(win1, |_, window, cx| window.render_frame(cx))
            .unwrap();
        cx.read(|cx| {
            assert!(
                cx.try_global::<OpenDialogStacks>()
                    .is_some_and(|s| s.windows.contains_key(&win1_id))
            );
        });

        // Close dialog and unmount controls while window stays open -> empty window entry removed.
        let view = view_slot.borrow().clone().unwrap();
        cx.update_window(win1, |_, window, cx| {
            dialog.close(window, cx);
            view.update(cx, |this, cx| {
                this.mount_controls = false;
                cx.notify();
            });
            window.render_frame(cx);
            window.render_frame(cx);
        })
        .unwrap();
        cx.read(|cx| {
            assert!(
                !cx.try_global::<OpenDialogStacks>()
                    .is_some_and(|s| s.windows.contains_key(&win1_id)),
                "empty OpenDialogStacks entry should be removed when no dialogs remain"
            );
        });

        // Re-mount open dialog + input, then close the window directly -> entry removed on window close.
        cx.update_window(win1, |_, window, cx| {
            dialog.open(window, cx);
            view.update(cx, |this, cx| {
                this.mount_controls = true;
                cx.notify();
            });
            window.render_frame(cx);
        })
        .unwrap();
        cx.update_window(win1, |_, window, _| {
            window.remove_window();
        })
        .unwrap();
        cx.read(|cx| {
            assert!(
                !cx.try_global::<OpenDialogStacks>()
                    .is_some_and(|s| s.windows.contains_key(&win1_id)),
                "closed window entry should be removed from OpenDialogStacks"
            );
        });
    }

    #[gpui_kit::test]
    fn closed_mounted_dialog_does_not_create_stack_entry(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let dialog = DialogHandle::new(false);
        let win: gpui_kit::AnyWindowHandle = cx
            .open_window(size(px(640.), px(480.)), {
                let dialog = dialog.clone();
                move |window, cx| {
                    let input = cx.new(|cx| InputState::new(window, cx));
                    let view = cx.new(|_| RegistryHarness {
                        dialog,
                        input,
                        mount_controls: true,
                    });
                    Root::new(view, window, cx)
                }
            })
            .into();
        cx.update_window(win, |_, window, cx| {
            window.render_frame(cx);
            window.render_frame(cx);
        })
        .unwrap();
        cx.read(|cx| {
            assert!(
                cx.try_global::<OpenDialogStacks>().is_none(),
                "steady-state closed dialog must not allocate OpenDialogStacks"
            );
        });
    }

    #[gpui_kit::test]
    fn unmounted_hidden_and_visible_open_dialogs_leave_no_stack_entries(cx: &mut TestAppContext) {
        struct Routes {
            pos: Rc<Cell<usize>>,
            hidden: bool,
        }
        impl Render for Routes {
            fn render(&mut self, w: &mut Window, c: &mut Context<Self>) -> impl IntoElement {
                let i = self.pos.get();
                let mut el = div().size_full();
                if i < 20 {
                    let h = w.use_keyed_state(("handle", i), c, |_, _| DialogHandle::new(true));
                    el = el.child(
                        div()
                            .when(self.hidden, |this| this.hidden())
                            .child(Dialog::new(("confirm", i), h.read(c)).title("Open")),
                    );
                }
                el
            }
        }

        for hidden in [true, false] {
            let cx = &mut cx.new_app();
            cx.update(crate::init);
            cx.update(|c| c.set_reduce_motion(true));
            let pos = Rc::new(Cell::new(0));
            let win: gpui_kit::AnyWindowHandle = cx
                .open_window(size(px(960.), px(620.)), {
                    let pos = pos.clone();
                    move |w, c| {
                        let v = c.new(|_| Routes { pos, hidden });
                        Root::new(v, w, c)
                    }
                })
                .into();
            for i in 0..=20 {
                pos.set(i);
                cx.update_window(win, |_, w, c| {
                    w.activate_window();
                    w.render_frame(c);
                })
                .unwrap();
                cx.run_until_parked();
            }
            for _ in 0..24 {
                cx.update_window(win, |_, w, c| w.draw(c).clear(c)).unwrap();
                cx.run_until_parked();
            }
            cx.update_window(win, |_, _, c| {
                let state = c
                    .try_global::<OpenDialogStacks>()
                    .and_then(|s| s.windows.get(&win.window_id()));
                assert!(
                    state.is_none(),
                    "unmounted open dialogs must leave no OpenDialogStacks entry (hidden={hidden})"
                );
            })
            .unwrap();
        }
    }
}
