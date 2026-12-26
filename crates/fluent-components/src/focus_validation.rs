//! One-shot post-frame focus validation for popups, dialogs and drawers.

use std::{
    cell::{Cell, RefCell},
    collections::{HashMap, HashSet},
    rc::{Rc, Weak},
};

use gpui_kit::{App, FocusHandle, Global, MouseUpEvent, WeakFocusHandle, Window, WindowId};

/// Unmount notification queued from an element's `Drop` (which has no
/// `&mut App`) when a painted surface unmounts during GPUI's
/// `rendered_frame` teardown.
struct UnmountFocusNotice {
    owns_focus: Option<bool>,
    popup_entry_id: Option<u64>,
    fallbacks: Vec<WeakFocusHandle>,
}

/// What is noted about the open windows where no `App` is at hand, as in an
/// element's `Drop`, or what lasts from one event to the next.
///
/// The application owns it, so it ends with the application. The ids of windows
/// are only an application's own: two on one thread, as two tests, have the same.
#[derive(Default)]
pub(crate) struct WindowNotes {
    /// Open windows that currently have an active root, popup, or dialog
    /// lifecycle. Removed in `on_window_closed` before GPUI drops the
    /// `Box<Window>` so element `Drop` guards running during window teardown
    /// never re-insert entries for an already-closed window.
    live: RefCell<HashSet<WindowId>>,
    unmounted: RefCell<HashMap<WindowId, Vec<UnmountFocusNotice>>>,
    /// Windows where a painted dialog dropped its frame token (stopped painting
    /// without closing, e.g. wrapped in `div().hidden()` or unmounted) and must
    /// reconcile modal blocking and cached lower views.
    pub(crate) modal_paint_changed: RefCell<HashSet<WindowId>>,
    /// Windows that already have a post-draw reconciliation of modal layers
    /// queued for the current frame, preventing duplicate deferred ones when
    /// multiple rootless elements paint in one frame.
    pub(crate) reconcile_scheduled: RefCell<HashSet<WindowId>>,
    /// Windows where an Enter key-down just ran a [`Dialog`](crate::Dialog)
    /// default action. Held Enter repeats (`is_held == true`) and the paired
    /// Enter key-up are swallowed at the window root until release so a restored
    /// opener button does not arm or fire from the same physical key press.
    /// Cleared on key-up, on a fresh non-held Enter press, on window
    /// deactivation, and on window close.
    pub(crate) swallowed_enter: RefCell<HashSet<WindowId>>,
}

#[derive(Default)]
struct Notes(Rc<WindowNotes>);
impl Global for Notes {}

impl WindowNotes {
    /// The application's, which are made here if they are not there yet.
    pub(crate) fn of(cx: &mut App) -> Rc<Self> {
        if !cx.has_global::<Notes>() {
            cx.set_global(Notes::default());
        }
        cx.global::<Notes>().0.clone()
    }

    /// The application's, if it has any. Read-only.
    pub(crate) fn get(cx: &App) -> Option<&Self> {
        cx.try_global::<Notes>().map(|notes| &*notes.0)
    }

    /// Notes that modal blocking has to be reconciled. Ignored if the window
    /// has already closed.
    pub(crate) fn note_modal_paint_changed(&self, window_id: WindowId) {
        if self.live.borrow().contains(&window_id) {
            self.modal_paint_changed.borrow_mut().insert(window_id);
        }
    }

    /// Queues a targetless unmount focus validation from an element's `Drop`
    /// (which has no `&mut App`). Merged and taken once after the draw finishes.
    /// Ignored if `window_id` has already closed.
    pub(crate) fn schedule_unmount_focus_validation(
        &self,
        window_id: WindowId,
        popup_entry_id: Option<u64>,
        owns_focus: Option<bool>,
        fallbacks: Vec<WeakFocusHandle>,
    ) {
        if !self.live.borrow().contains(&window_id) {
            return;
        }
        self.unmounted
            .borrow_mut()
            .entry(window_id)
            .or_default()
            .push(UnmountFocusNotice {
                owns_focus,
                popup_entry_id,
                fallbacks,
            });
    }

    fn remove_window(&self, window_id: WindowId) {
        self.live.borrow_mut().remove(&window_id);
        self.unmounted.borrow_mut().remove(&window_id);
        self.modal_paint_changed.borrow_mut().remove(&window_id);
        self.reconcile_scheduled.borrow_mut().remove(&window_id);
        self.swallowed_enter.borrow_mut().remove(&window_id);
    }
}

/// Marks `window_id` as open so unmount guards dropped while the window is
/// alive can queue focus validation or modal-paint notices.
pub(crate) fn mark_window_live(window_id: WindowId, cx: &mut App) {
    WindowNotes::of(cx).live.borrow_mut().insert(window_id);
}

fn has_unmount_notice(window_id: WindowId, cx: &App) -> bool {
    WindowNotes::get(cx).is_some_and(|notes| notes.unmounted.borrow().contains_key(&window_id))
}

/// What a pending dialog or drawer close needs once the frame after it has
/// drawn: the remaining-dialog and focus-trap fallbacks, and what an overlay
/// opened in the same update inherits.
pub(crate) struct CloseFocusPolicy {
    /// Captured before the old dispatch tree goes away, including focus
    /// moved by a dismissal handler. Never infer ownership after the draw.
    pub(crate) owns_focus: bool,
    /// An unowned close can leave focus on the button that opens a
    /// replacement. Only a later change is an explicit choice in that case.
    pub(crate) focused_at_close: Option<WeakFocusHandle>,
    /// The overlays closed in this update. Until the frame draws, a control
    /// of theirs can still hold focus, which is then the close's to give.
    pub(crate) closing: Vec<WeakFocusHandle>,
    /// What had focus when the overlay opened, with its trap. `None` when
    /// nothing had focus: only a remaining dialog then takes it.
    pub(crate) restore: Option<crate::dialog::SavedFocus>,
}

/// Only the rendered frame holds a strong reference, including when GPUI
/// reuses a cached view. Neither a retained state entity nor a hidden
/// element keeps a surface mounted.
pub(crate) struct SurfaceGuard {
    window_id: WindowId,
    notes: Rc<WindowNotes>,
    root: FocusHandle,
    kind: SurfaceKind,
    armed: Cell<bool>,
    owns_focus: Cell<bool>,
    pub(crate) dismissed_with_focus: Cell<bool>,
    opener: Cell<Option<WeakFocusHandle>>,
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum SurfaceKind {
    Dialog,
    ModalDrawer,
    #[cfg(feature = "drawer")]
    Drawer,
}

#[derive(Default)]
struct PaintedSurfaces(HashMap<WindowId, Vec<Weak<SurfaceGuard>>>);
impl Global for PaintedSurfaces {}

impl SurfaceGuard {
    // Keep these UI-thread-only tokens out of public DrawerState. A
    // retained state can outlive a window or be reused in another one.
    pub(crate) fn current(root: &FocusHandle, window: &Window, cx: &App) -> Option<Rc<Self>> {
        surfaces(window, cx).find(|guard| guard.root == *root)
    }

    pub(crate) fn paint(
        root: &FocusHandle,
        kind: SurfaceKind,
        opener: Option<WeakFocusHandle>,
        window: &mut Window,
        cx: &mut App,
    ) -> Weak<Self> {
        let window_id = window.window_handle().window_id();
        let previous = Self::current(root, window, cx);
        let guard = if let Some(guard) = previous.as_ref().filter(|g| g.kind == kind) {
            guard.dismissed_with_focus.set(false);
            guard.clone()
        } else {
            if let Some(guard) = previous {
                guard.disarm();
            }
            let guard = Rc::new(Self {
                window_id,
                notes: WindowNotes::of(cx),
                root: root.clone(),
                kind,
                armed: Cell::new(true),
                owns_focus: Cell::new(root.contains_focused(window, cx)),
                dismissed_with_focus: Cell::new(false),
                opener: Cell::new(opener),
            });
            let surfaces = cx
                .default_global::<PaintedSurfaces>()
                .0
                .entry(window_id)
                .or_default();
            surfaces.retain(|surface| surface.strong_count() > 0);
            surfaces.push(Rc::downgrade(&guard));
            guard
        };
        let token = Rc::downgrade(&guard);
        window.on_mouse_event(move |_: &MouseUpEvent, _, _, _| {
            let _keep = &guard;
        });
        token
    }

    pub(crate) fn set_opener(&self, restore: Option<&crate::dialog::SavedFocus>) {
        self.opener
            .set(restore.map(|saved| saved.opener.downgrade()));
    }

    pub(crate) fn disarm(&self) {
        self.armed.set(false);
    }
}

impl Drop for SurfaceGuard {
    fn drop(&mut self) {
        if !self.armed.get() {
            return;
        }
        if self.kind == SurfaceKind::Dialog {
            self.notes.note_modal_paint_changed(self.window_id);
        }
        self.notes.schedule_unmount_focus_validation(
            self.window_id,
            None,
            Some(self.owns_focus.get() || self.dismissed_with_focus.get()),
            self.opener.take().into_iter().collect(),
        );
    }
}

fn surfaces<'a>(
    window: &Window,
    cx: &'a App,
) -> impl DoubleEndedIterator<Item = Rc<SurfaceGuard>> + 'a {
    cx.try_global::<PaintedSurfaces>()
        .and_then(|all| all.0.get(&window.window_handle().window_id()))
        .into_iter()
        .flatten()
        .filter_map(Weak::upgrade)
        .filter(|g| g.armed.get())
}

fn focus_modal_drawer(window: &mut Window, cx: &mut App) -> bool {
    #[cfg(not(feature = "drawer"))]
    let _ = (window, cx);
    #[cfg(feature = "drawer")]
    if let Some(drawer) = modal_drawer(window, cx) {
        crate::drawer::focus_first(&drawer.root, window, cx);
        return true;
    }
    false
}

fn modal_drawer(window: &Window, cx: &App) -> Option<Rc<SurfaceGuard>> {
    surfaces(window, cx).rev().find(|guard| {
        guard.kind == SurfaceKind::ModalDrawer
            && guard.root.is_rendered(window)
            && crate::dialog::is_focus_allowed_by_modal(&guard.root, window, cx)
    })
}

/// Whether an open modal drawer covers `handle`.
pub(crate) fn is_behind_modal_drawer(handle: &FocusHandle, window: &Window, cx: &App) -> bool {
    modal_drawer(window, cx)
        .is_some_and(|drawer| drawer.root != *handle && !drawer.root.contains(handle, window))
}

/// Observe only unhandled navigation in this window, after GPUI has
/// offered the event to the focused control and its ancestors.
pub(crate) fn observe_navigation(window: &Window, cx: &mut App) -> gpui_kit::Subscription {
    let id = window.window_handle();
    cx.observe_keystrokes(move |event, window, cx| {
        let key = &event.keystroke;
        if window.window_handle() == id
            && event.action.is_none()
            && ((!key.modifiers.modified() && matches!(key.key.as_str(), "escape" | "tab"))
                || (key.key == "tab" && key.modifiers == gpui_kit::Modifiers::shift()))
        {
            recover_orphaned_focus(window, cx);
        }
    })
}

/// Last resort for a retained handle whose control alone disappeared.
/// Local focus-lost listeners run first. No per-frame focus correction.
fn recover_orphaned_focus(window: &mut Window, cx: &mut App) {
    if !window.focused(cx).is_some_and(|h| !h.is_rendered(window)) {
        return;
    }
    if !focus_modal_drawer(window, cx)
        && !crate::dialog::focus_top_allowed_modal_if_needed(window, cx)
    {
        crate::dialog::focus_fallback_tab_stop(None, None, window, cx);
    }
}

/// One-shot post-frame focus validator owned by the Fluent window root.
///
/// Per-window pending record (`PendingFocusValidation`):
/// - `generation: u64`: monotonic counter bumped whenever a request is armed,
///   so an older deferred callback can never consume or override a newer
///   restoration.
/// - `target: Option<WeakFocusHandle>`: weak handle of the focus target
///   restored on close, or `None` for a targetless close/unmount check.
/// - `fallbacks: Vec<WeakFocusHandle>`: ordered weak fallback handles tried
///   when the target is gone, unrendered, or outside the active modal scope.
/// - `drawn: bool`: `false` until the post-close frame finishes painting
///   (`on_focus_validation_paint`), or `true` immediately for an unmount
///   queued during `rendered_frame` teardown.
///
/// Where it is armed:
/// - [`schedule_focus_validation`]: called on popup focus restoration
///   (`PopupFocusStack::restore`).
/// - [`schedule_close_focus_validation`]: called on a dialog or drawer close
///   (`dialog::resolve_and_schedule_close_focus`), with a
///   [`CloseFocusPolicy`].
/// - [`WindowNotes::schedule_unmount_focus_validation`]: called from `Drop` of
///   an unmounted dialog or drawer (`SurfaceGuard::drop`) or an unmounted open
///   popup (`PopupUnmountGuard::drop`), queued until the draw ends (ignored once
///   the window has closed).
///
/// Where it is taken (exactly once after the next completed draw):
/// - [`on_focus_validation_paint`] (from `root_popup_guard` paint, or from the
///   popup/dialog rootless fallback when no Fluent root is mounted): marks a
///   pending record `drawn = true` and queues one `window.defer` callback
///   capturing `generation`.
/// - [`on_window_focus_lost`] (from `FluentSurface` and the rootless window
///   observer, at the end of `Window::draw` after `rendered_frame` swaps; GPUI
///   fires this only when the focus path empties or the window deactivates):
///   merges queued unmount notices for this window and takes any ready record.
/// - The deferred post-paint callback and [`on_focus_validation_prepare`]
///   (from `FluentSurface::prepare`): drain any unmount notices that did not
///   fire `on_focus_lost` and take any `drawn` record if not already taken.
/// - Removed unconditionally on `on_window_closed`.
///
/// An unowned close leaves recovery to the focused control unless a popup
/// has its own restore or unmount to validate. For those independent requests
/// only the popup's targets apply. For an owned close,
/// resolution proceeds in this order:
/// 1. If the window currently focuses a handle that is rendered and allowed by
///    the active modal dialog scope, leave focus alone.
/// 2. Otherwise, if `target` upgrades to a handle that is rendered and allowed
///    by the active modal dialog scope, focus it.
/// 3. Otherwise (when focus was owned/lost or a target was requested), try
///    each handle in `fallbacks` in order and focus the first that upgrades,
///    is rendered, and is allowed by the active modal dialog scope.
/// 4. Otherwise, if a dialog/drawer [`CloseFocusPolicy`] is attached, try the
///    top remaining active dialog and then, if something had focus when the
///    overlay opened, the opener's focus trap or first reachable window tab
///    stop.
/// 5. Try the remaining modal scope, including a painted modal drawer.
/// 6. Otherwise, if the window still holds an unrendered or disallowed focus
///    handle, blur the window.
struct PendingFocusValidation {
    generation: u64,
    target: Option<WeakFocusHandle>,
    fallbacks: Vec<WeakFocusHandle>,
    close_policy: Option<CloseFocusPolicy>,
    /// Popup restoration stays active even alongside an unowned close.
    validate_popup: bool,
    drawn: bool,
}

#[derive(Default)]
struct FocusValidator {
    next_generation: u64,
    windows: HashMap<WindowId, PendingFocusValidation>,
}

impl Global for FocusValidator {}

/// Arms a popup restore, preserving any pending overlay close.
pub(crate) fn schedule_focus_validation(
    window: &Window,
    target: Option<WeakFocusHandle>,
    fallbacks: Vec<WeakFocusHandle>,
    cx: &mut App,
) {
    schedule_close_focus_validation(window, target, fallbacks, None, cx);
}

/// Arms the one-shot post-frame focus validator for a dialog or drawer close,
/// carrying an optional [`CloseFocusPolicy`] for post-frame fallback if the
/// opener disappears or becomes disabled during the close frame.
///
/// A close still pending in the window is not lost: its target and fallbacks
/// follow the new request's as fallbacks, and its policy is kept. Two
/// overlays closed in one update, or a popup inside a closing dialog that
/// gives focus back to its trigger, still return focus to the first
/// overlay's opener when nothing newer can take it.
pub(crate) fn schedule_close_focus_validation(
    window: &Window,
    target: Option<WeakFocusHandle>,
    mut fallbacks: Vec<WeakFocusHandle>,
    mut close_policy: Option<CloseFocusPolicy>,
    cx: &mut App,
) {
    let window_id = window.window_handle().window_id();
    mark_window_live(window_id, cx);
    let mut validate_popup = close_policy.is_none();
    let validator = cx.default_global::<FocusValidator>();
    if let Some(older) = validator.windows.remove(&window_id)
        && (older.close_policy.is_some() || close_policy.is_some())
    {
        validate_popup |= older.validate_popup;
        fallbacks.extend(older.target);
        fallbacks.extend(older.fallbacks);
        if let Some(older_policy) = older.close_policy {
            if let Some(policy) = &mut close_policy {
                policy.owns_focus |= older_policy.owns_focus;
                // Keep a choice made between closes visible to non-modal entry.
                policy.focused_at_close = older_policy.focused_at_close;
                policy.closing.extend(older_policy.closing);
                if policy.restore.is_none() {
                    policy.restore = older_policy.restore;
                }
            } else {
                close_policy = Some(older_policy);
            }
        }
    }
    let has_close = close_policy.is_some();
    validator.next_generation = validator.next_generation.wrapping_add(1);
    let generation = validator.next_generation;
    validator.windows.insert(
        window_id,
        PendingFocusValidation {
            generation,
            target,
            fallbacks,
            close_policy,
            validate_popup,
            drawn: false,
        },
    );
    if has_close && !crate::menu::has_fluent_root(window, cx) {
        // The last overlay can be omitted entirely, leaving no paint hook.
        // Every close either requests a redraw (refresh or notify) or runs
        // during render, so a draw is already guaranteed by the close path.
        // GPUI runs frame callbacks before drawing. Wait across that draw,
        // and only finish this request if no newer one has superseded it.
        window.on_next_frame(move |window, _| {
            window.on_next_frame(move |window, cx| {
                if let Some(pending) = cx
                    .global_mut::<FocusValidator>()
                    .windows
                    .get_mut(&window_id)
                    && pending.generation == generation
                {
                    pending.drawn = true;
                    merge_unmount_notices(window, cx);
                    take_and_validate_focus(window, Some(generation), false, cx);
                }
            });
        });
    }
}

/// Preserve a handler's choice during automatic non-modal entry. A page
/// button that still holds focus after closing an unrelated overlay is
/// just the opener. The caller separately handles focus on the old surface.
pub(crate) fn preserve_close_choice(window: &Window, cx: &App) -> bool {
    cx.try_global::<FocusValidator>()
        .and_then(|validator| validator.windows.get(&window.window_handle().window_id()))
        .and_then(|pending| pending.close_policy.as_ref())
        .is_some_and(|policy| {
            window.focused(cx).is_some_and(|current| {
                policy.owns_focus || policy.focused_at_close.as_ref() != Some(&current.downgrade())
            })
        })
}

/// If a dialog or drawer closed in this update and one of its controls still
/// holds focus, returns what that close will give focus back to, without
/// taking it. An overlay opened in the same update inherits it as its own
/// return target instead of the closing control. The close stays pending
/// until a drawn frame confirms usable focus. A hidden or passive
/// replacement leaves the return to the validator.
pub(crate) fn pending_close_restore(
    window: &Window,
    cx: &App,
) -> Option<Option<crate::dialog::SavedFocus>> {
    let window_id = window.window_handle().window_id();
    let policy = cx
        .try_global::<FocusValidator>()?
        .windows
        .get(&window_id)?
        .close_policy
        .as_ref()?;
    policy
        .closing
        .iter()
        .filter_map(WeakFocusHandle::upgrade)
        .any(|closing| closing.contains_focused(window, cx))
        .then(|| policy.restore.clone())
}

/// Returns whether focus is still on a control of a dialog or drawer closed
/// in this update, before the frame that removes it has drawn.
pub(crate) fn pending_close_owns_focus(window: &Window, cx: &App) -> bool {
    pending_close_restore(window, cx).is_some()
}

/// Returns whether `window_id` has a pending dialog/drawer close validation
/// awaiting the post-close frame. Read-only.
pub(crate) fn has_pending_close_validation(window_id: WindowId, cx: &App) -> bool {
    cx.try_global::<FocusValidator>().is_some_and(|validator| {
        validator
            .windows
            .get(&window_id)
            .is_some_and(|pending| pending.close_policy.is_some())
    })
}

/// Drops all that is noted about a closed window and marks it
/// closed so subsequent element `Drop`s during `Window` teardown cannot
/// re-queue notices for it.
pub(crate) fn remove_window_focus_validation(window_id: WindowId, cx: &mut App) {
    if cx.has_global::<PaintedSurfaces>() {
        cx.global_mut::<PaintedSurfaces>().0.remove(&window_id);
    }
    if let Some(notes) = WindowNotes::get(cx) {
        notes.remove_window(window_id);
    }
    if cx
        .try_global::<FocusValidator>()
        .is_some_and(|validator| validator.windows.contains_key(&window_id))
    {
        cx.global_mut::<FocusValidator>().windows.remove(&window_id);
    }
}

/// Returns whether `window_id` has a pending focus validation record or queued
/// unmount notice. Read-only.
pub(crate) fn has_pending_validation(window_id: WindowId, cx: &App) -> bool {
    has_unmount_notice(window_id, cx)
        || cx
            .try_global::<FocusValidator>()
            .is_some_and(|validator| validator.windows.contains_key(&window_id))
}

#[cfg(test)]
pub(crate) fn has_focus_validator_global(cx: &App) -> bool {
    cx.has_global::<FocusValidator>()
}

/// Merges any queued unmount notices for `window` into [`FocusValidator`].
/// Mutates the queue and touches `FocusValidator` only when an unmount notice
/// is present for `window`.
fn merge_unmount_notices(window: &Window, cx: &mut App) {
    let window_id = window.window_handle().window_id();
    let notices =
        WindowNotes::get(cx).and_then(|notes| notes.unmounted.borrow_mut().remove(&window_id));
    let Some(notices) = notices else {
        return;
    };

    let mut fallbacks = Vec::new();
    let mut ownership = None;
    let mut validate_popup = false;
    for notice in notices.into_iter().rev() {
        if let Some(owns) = notice.owns_focus {
            *ownership.get_or_insert(false) |= owns;
            if !owns {
                continue;
            }
        } else {
            validate_popup = true;
        }
        if let Some(entry_id) = notice.popup_entry_id {
            fallbacks.extend(crate::menu::collect_unmount_fallbacks(window, entry_id, cx));
        }
        fallbacks.extend(notice.fallbacks);
    }

    let unmounted = ownership.map(|owns_focus| CloseFocusPolicy {
        owns_focus,
        focused_at_close: window.focused(cx).map(|handle| handle.downgrade()),
        closing: Vec::new(),
        restore: None,
    });
    let validator = cx.default_global::<FocusValidator>();
    if let Some(existing) = validator.windows.get_mut(&window_id) {
        // Keep any newer restoration target ahead of unmount fallbacks; the
        // frame that triggered `Drop` has already swapped into `rendered_frame`.
        if let Some(policy) = unmounted {
            let owns_focus = policy.owns_focus;
            existing.close_policy.get_or_insert(policy).owns_focus |= owns_focus;
        }
        existing.validate_popup |= validate_popup;
        existing.fallbacks.extend(fallbacks);
        existing.drawn = true;
    } else {
        validator.next_generation = validator.next_generation.wrapping_add(1);
        let generation = validator.next_generation;
        validator.windows.insert(
            window_id,
            PendingFocusValidation {
                generation,
                target: None,
                fallbacks,
                close_policy: unmounted,
                validate_popup,
                drawn: true,
            },
        );
    }
}

/// Marks a pending validation record as painted during the root guard's paint
/// (or a rootless fallback paint) and queues one deferred post-draw check.
/// Read-only when idle.
pub(crate) fn on_focus_validation_paint(window: &mut Window, cx: &mut App) {
    crate::dialog::on_root_frame_paint(window, cx);
    let window_id = window.window_handle().window_id();
    let has_pending = cx
        .try_global::<FocusValidator>()
        .is_some_and(|validator| validator.windows.contains_key(&window_id));
    if has_pending {
        let generation = {
            let Some(pending) = cx
                .global_mut::<FocusValidator>()
                .windows
                .get_mut(&window_id)
            else {
                return;
            };
            if pending.drawn {
                return;
            }
            pending.drawn = true;
            pending.generation
        };
        window.defer(cx, move |window, cx| {
            merge_unmount_notices(window, cx);
            take_and_validate_focus(window, Some(generation), false, cx);
        });
        return;
    }
    let has_unmount = has_unmount_notice(window_id, cx);
    if has_unmount {
        window.defer(cx, move |window, cx| {
            merge_unmount_notices(window, cx);
            take_and_validate_focus(window, None, false, cx);
        });
    }
}

/// Runs any ready post-frame validation at the start of a frame if it was not
/// already taken by `on_window_focus_lost` or the deferred callback.
/// Read-only when idle.
pub(crate) fn on_focus_validation_prepare(window: &mut Window, cx: &mut App) {
    // At Drop the old tree has already gone. Snapshot ownership now for
    // any surface that might be omitted or hidden by this draw.
    {
        let mut painted = surfaces(window, cx).peekable();
        if painted.peek().is_some() {
            let owns_focus = window.focused(cx).is_none() || pending_close_owns_focus(window, cx);
            for guard in painted {
                guard
                    .owns_focus
                    .set(owns_focus || guard.root.contains_focused(window, cx));
            }
        }
    }
    let window_id = window.window_handle().window_id();
    let has_unmount = has_unmount_notice(window_id, cx);
    let has_drawn = cx.try_global::<FocusValidator>().is_some_and(|validator| {
        validator
            .windows
            .get(&window_id)
            .is_some_and(|pending| pending.drawn)
    });
    if !has_unmount && !has_drawn {
        return;
    }
    if has_unmount {
        merge_unmount_notices(window, cx);
    }
    take_and_validate_focus(window, None, false, cx);
}

/// Handles GPUI's end-of-frame `on_focus_lost` after `rendered_frame` swaps:
/// drains unmount notices, takes any pending focus validation once, and runs
/// Dialog's continuous modal focus containment if no validation took over.
pub(crate) fn on_window_focus_lost(window: &mut Window, cx: &mut App) {
    merge_unmount_notices(window, cx);
    crate::dialog::on_focus_lost_reconcile(window, cx);
    let handled = take_and_validate_focus(window, None, true, cx);
    if !handled {
        crate::dialog::on_window_focus_lost_modal_check(window, cx);
    }
}

/// Schedules a redraw after a post-frame focus update. Inside `on_focus_lost`
/// GPUI is still in its draw phase and suppresses direct `window.refresh()`, so
/// defer the refresh there.
fn request_refresh(window: &mut Window, from_focus_lost: bool, cx: &mut App) {
    if from_focus_lost {
        window.defer(cx, |window, _| window.refresh());
    } else {
        window.refresh();
    }
}

/// Takes and executes the pending focus validation record for `window` at most
/// once. Returns `true` if a record was taken and processed.
fn take_and_validate_focus(
    window: &mut Window,
    expected_generation: Option<u64>,
    from_focus_lost: bool,
    cx: &mut App,
) -> bool {
    let window_id = window.window_handle().window_id();
    let ready = cx.try_global::<FocusValidator>().is_some_and(|validator| {
        validator.windows.get(&window_id).is_some_and(|pending| {
            let gen_ok = expected_generation.is_none_or(|expected| pending.generation == expected);
            gen_ok && (from_focus_lost || pending.drawn)
        })
    });
    if !ready {
        return false;
    }
    let Some(pending) = cx.global_mut::<FocusValidator>().windows.remove(&window_id) else {
        return false;
    };

    let owned_close = pending
        .close_policy
        .as_ref()
        .filter(|policy| policy.owns_focus);
    if owned_close.is_none() && !pending.validate_popup {
        // A collection may still need its own focus-lost listener to
        // transfer a scrolled-out row control to its rendered owner.
        return true;
    }

    // 1. If focus moved to (or stayed on) a rendered handle allowed by the
    //    active modal scope, leave deliberate focus untouched.
    let drawer = modal_drawer(window, cx);
    let usable = |handle: &FocusHandle| {
        handle.is_rendered(window)
            && crate::dialog::is_focus_allowed_by_modal(handle, window, cx)
            && drawer
                .as_ref()
                .is_none_or(|sheet| sheet.root == *handle || sheet.root.contains(handle, window))
    };
    let current = window.focused(cx);
    if current.as_ref().is_some_and(&usable) {
        return true;
    }

    // 2. Try the restored target if it is rendered and allowed by the active
    //    modal scope.
    let had_target = pending.target.is_some();
    if let Some(target) = pending.target.and_then(|weak| weak.upgrade())
        && usable(&target)
    {
        target.focus(window, cx);
        request_refresh(window, from_focus_lost, cx);
        return true;
    }

    // 3. Try ordered weak fallbacks inside the active modal scope whenever
    //    focus was owned/lost or a restore target was requested.
    let needs_fallback =
        from_focus_lost || current.is_some() || had_target || owned_close.is_some();
    if needs_fallback {
        for fallback in pending.fallbacks {
            if let Some(handle) = fallback.upgrade()
                && usable(&handle)
            {
                handle.focus(window, cx);
                request_refresh(window, from_focus_lost, cx);
                return true;
            }
        }
    }

    // 4. For a dialog/drawer close whose opener disappeared or became disabled
    //    during the close frame, prefer a remaining open dialog and then the
    //    opener's focus trap or first reachable window tab stop. The frame has
    //    drawn, so a control disabled in the same update is out of the tab order.
    if let Some(policy) = owned_close {
        #[cfg(feature = "drawer")]
        if let Some(sheet) = drawer {
            // A dialog below the sheet cannot take this return, even
            // when the sheet was itself opened inside that dialog.
            crate::drawer::focus_first(&sheet.root, window, cx);
            request_refresh(window, from_focus_lost, cx);
            return true;
        }
        if crate::dialog::focus_top_remaining_dialog(window, cx) {
            request_refresh(window, from_focus_lost, cx);
            return true;
        }
        if let Some(saved) = &policy.restore {
            crate::dialog::focus_fallback_tab_stop(saved.trap.clone(), None, window, cx);
            request_refresh(window, from_focus_lost, cx);
            return true;
        }
    }

    // 5. A nested overlay can open before its parent sheet took focus.
    if focus_modal_drawer(window, cx)
        || crate::dialog::focus_top_allowed_modal_if_needed(window, cx)
    {
        request_refresh(window, from_focus_lost, cx);
        return true;
    }

    // 6. Otherwise, blur any remaining unrendered or disallowed focus handle.
    if current.is_some() {
        window.blur(cx);
        request_refresh(window, from_focus_lost, cx);
    }
    true
}

#[cfg(test)]
mod tests {
    use gpui_kit::base::Root;
    use gpui_kit::test::TestWindowExt as _;
    use gpui_kit::{
        AppContext as _, Context, IntoElement, ParentElement as _, Render, Styled as _,
        TestAppContext, Window, div, point, px, size,
    };

    use crate::{Button, Dialog, DialogHandle, Menu, MenuItem};

    use super::*;

    struct OpenOverlaysView {
        dialog: DialogHandle,
    }

    impl Render for OpenOverlaysView {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().size_full().child(
                Dialog::new("closing-dialog", &self.dialog)
                    .title("Closing")
                    .child(Button::new("closing-ok").label("OK"))
                    .child(
                        Menu::new("closing-menu")
                            .at(point(px(200.), px(160.)))
                            .default_open(true)
                            .item(MenuItem::new("closing-item", "Item")),
                    ),
            )
        }
    }

    #[gpui_kit::test]
    fn closing_window_with_open_popup_and_dialog_leaves_unmount_queues_empty(
        cx: &mut TestAppContext,
    ) {
        cx.update(crate::init);
        let dialog = DialogHandle::new(true);
        let handle = cx.open_window(size(px(800.), px(600.)), {
            let dialog = dialog.clone();
            move |window, cx| {
                let view = cx.new(|_| OpenOverlaysView { dialog });
                Root::new(view, window, cx)
            }
        });
        let window_id = handle.window_id();
        cx.update_window(handle.into(), |_, window, cx| {
            window.activate_window();
            window.render_frame(cx);
            window.render_frame(cx);
            window.remove_window();
        })
        .unwrap();
        cx.run_until_parked();

        assert!(
            !cx.read(|cx| has_unmount_notice(window_id, cx)),
            "closing a window with an open popup and dialog must not leave an unmount notice"
        );
        assert!(
            !cx.read(|cx| crate::dialog::has_active_modal_work(window_id, cx)),
            "closing a window with an open dialog must not leave a modal paint change"
        );
    }
    #[gpui_kit::test]
    fn rootless_omitted_dialog_consumes_an_unowned_close(cx: &mut TestAppContext) {
        struct Rootless {
            dialog: DialogHandle,
            page: FocusHandle,
        }
        impl Render for Rootless {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                let mut view = div()
                    .size_full()
                    .child(Button::new("page").label("Page").track_focus(&self.page));
                if self.dialog.is_open() {
                    view = view.child(
                        Dialog::new("other", &self.dialog)
                            .non_modal()
                            .title("Other"),
                    );
                }
                view
            }
        }
        cx.update(crate::init);
        let dialog = DialogHandle::new(true);
        let page = cx.update(|cx| cx.focus_handle());
        let win = cx.open_window(size(px(800.), px(600.)), {
            let (dialog, page) = (dialog.clone(), page.clone());
            move |_, _| Rootless { dialog, page }
        });
        cx.update_window(win.into(), |_, w, cx| {
            w.activate_window();
            w.render_frame(cx);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(win.into(), |_, w, cx| {
            page.focus(w, cx);
            w.render_frame(cx);
            dialog.close(w, cx);
            assert!(has_pending_close_validation(win.window_id(), cx));
            // GPUI runs frame callbacks before drawing the new tree.
            w.simulate_next_frame(cx);
            assert!(has_pending_close_validation(win.window_id(), cx));
            w.render_frame(cx);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(win.into(), |_, w, cx| {
            w.simulate_next_frame(cx);
            assert!(page.is_focused(w));
            assert!(!has_pending_validation(win.window_id(), cx));
        })
        .unwrap();
    }
}
