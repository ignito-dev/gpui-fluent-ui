//! Revealing the part of a scroll region that Tab or an access key moves focus
//! into.
//!
//! Remember where the key moved focus during dispatch. GPUI keeps the focused
//! element's bounds private, so if focus is still there on release, the
//! innermost marked part around the control records its bounds as the event
//! bubbles out. The nearest participating scroll region takes those bounds.

use std::cell::Cell;
use std::panic::Location;
use std::rc::Rc;

use gpui_kit::base::StyledExt as _;
use gpui_kit::{
    AnyElement, App, Bounds, DispatchPhase, Div, Element, ElementId, FocusHandle, Global,
    GlobalElementId, InspectorElementId, InteractiveElement, IntoElement, KeyUpEvent, LayoutId,
    Modifiers, ModifiersChangedEvent, MouseDownEvent, ParentElement as _, Pixels, RenderOnce,
    ScrollHandle, StyleRefinement, Styled, Subscription, WeakFocusHandle, Window, WindowId, div,
    point, px,
};

use crate::access_key::{AccessKeys, is_key, single_char};

/// The origin during dispatch and the destination while the key is held.
enum Traversal {
    Pressed {
        origin: Option<WeakFocusHandle>,
        already_moved: bool,
    },
    Moved {
        target: WeakFocusHandle,
        shifted: bool,
    },
    /// The access key `key` focused `target`, or a tab stop inside it.
    Reached { target: WeakFocusHandle, key: char },
}

/// Where the window's access keys say what they focused, for the release of
/// the key to reveal.
#[derive(Clone, Default)]
pub(crate) struct Reach(Rc<Cell<Option<Traversal>>>);

impl Reach {
    /// The access key `key` has focused `target`, or a tab stop inside it.
    pub(crate) fn reached(&self, target: &FocusHandle, key: char) {
        self.0.set(Some(Traversal::Reached {
            target: target.downgrade(),
            key,
        }));
    }
}

fn plain_tab_modifiers(modifiers: Modifiers) -> bool {
    !modifiers.modified() || modifiers == Modifiers::shift()
}

fn on_modifiers_changed(traversal: &Cell<Option<Traversal>>, modifiers: Modifiers) {
    let (target, shifted) = match traversal.take() {
        Some(Traversal::Moved { target, shifted }) => (target, shifted),
        // Alt is often released before the letter.
        reached @ Some(Traversal::Reached { .. }) => return traversal.set(reached),
        _ => return,
    };
    let keep = if !modifiers.modified() {
        Some(false)
    } else if shifted && modifiers == Modifiers::shift() {
        Some(true)
    } else {
        None
    };
    if let Some(shifted) = keep {
        traversal.set(Some(Traversal::Moved { target, shifted }));
    }
}

/// Kept by the window's Fluent surface, alongside its other key listeners.
pub(crate) struct TabFocus {
    traversal: Rc<Cell<Option<Traversal>>>,
    _before: Subscription,
    _after: Subscription,
}

impl TabFocus {
    /// A binding can consume Tab before a key-down listener runs. Observe both
    /// sides of dispatch, including Base Root's first Tab from an unfocused window.
    pub(crate) fn new(window: &Window, cx: &mut App) -> Self {
        let id = window.window_handle();
        let traversal = Rc::new(Cell::new(None));
        let pressed = traversal.clone();
        let resolved = traversal.clone();
        let before = cx.intercept_keystrokes(move |event, window, cx| {
            if window.window_handle() != id {
                return;
            }
            let key = &event.keystroke;
            let pending = pressed.take();
            // The letter of an access key repeats while it is held.
            if let Some(Traversal::Reached { key: held, .. }) = &pending
                && single_char(&key.key).is_some_and(|typed| is_key(*held, typed))
            {
                return pressed.set(pending);
            }
            let plain = key.key == "tab" && plain_tab_modifiers(key.modifiers);
            pressed.set(plain.then(|| {
                let origin = window.focused(cx).map(|h| h.downgrade());
                // A held Tab can repeat at the only stop. Keep the earlier
                // move only while the same destination still has focus.
                let already_moved = matches!(
                    pending,
                    Some(Traversal::Moved { target, .. }) if origin.as_ref() == Some(&target)
                );
                Traversal::Pressed {
                    origin,
                    already_moved,
                }
            }));
        });
        let after = cx.observe_keystrokes(move |event, window, cx| {
            if window.window_handle() == id
                && event.keystroke.key == "tab"
                && let Some(Traversal::Pressed {
                    origin,
                    already_moved,
                }) = resolved.take()
                && let Some(target) = window.focused(cx)
                && (already_moved || origin.is_none_or(|handle| handle != target))
            {
                resolved.set(Some(Traversal::Moved {
                    target: target.downgrade(),
                    shifted: event.keystroke.modifiers.shift,
                }));
            }
        });
        Self {
            traversal,
            _before: before,
            _after: after,
        }
    }

    /// Where the window's access keys leave what they focused.
    pub(crate) fn reach(&self) -> Reach {
        Reach(self.traversal.clone())
    }

    /// Drops any pending traversal and release scratch state for `window`.
    pub(crate) fn clear(&self, window: &Window, cx: &mut App) {
        self.traversal.set(None);
        clear_arrival(window, cx);
    }

    /// Wraps the window root so pointer presses, modifier changes, and key
    /// releases are observed in capture phase before any descendant can stop
    /// propagation or occlude hit testing.
    /// The window's access keys listen there too.
    pub(crate) fn wrap(&self, child: AnyElement, access_keys: Rc<AccessKeys>) -> AnyElement {
        TabFocusScope {
            traversal: self.traversal.clone(),
            access_keys,
            child,
        }
        .into_any_element()
    }
}

struct TabFocusScope {
    traversal: Rc<Cell<Option<Traversal>>>,
    access_keys: Rc<AccessKeys>,
    child: AnyElement,
}

impl Element for TabFocusScope {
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
        (self.child.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.child.prepaint(window, cx);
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
        self.access_keys.listen(window);
        let mouse_traversal = self.traversal.clone();
        window.on_mouse_event(move |_: &MouseDownEvent, phase, _, _| {
            if phase == DispatchPhase::Capture {
                mouse_traversal.set(None);
            }
        });
        let mod_traversal = self.traversal.clone();
        window.on_key_event(move |event: &ModifiersChangedEvent, phase, _, _| {
            if phase == DispatchPhase::Capture {
                on_modifiers_changed(&mod_traversal, event.modifiers);
            }
        });
        let key_traversal = self.traversal.clone();
        window.on_key_event(move |event: &KeyUpEvent, phase, window, cx| {
            match phase {
                DispatchPhase::Capture => {
                    let pending = key_traversal.take();
                    let modifiers = event.keystroke.modifiers;
                    let moved = match pending {
                        Some(Traversal::Reached { target, .. }) => target
                            .upgrade()
                            .is_some_and(|target| target.contains_focused(window, cx)),
                        Some(Traversal::Moved { target, shifted }) if is_tab(event) => {
                            (!modifiers.modified() || (shifted && modifiers == Modifiers::shift()))
                                && window.focused(cx).is_some_and(|h| h == target)
                        }
                        pending => {
                            // Another key's release leaves Tab held.
                            if !is_tab(event) {
                                key_traversal.set(pending);
                            }
                            false
                        }
                    };
                    if moved {
                        *cx.default_global::<Arrival>() = Arrival {
                            window: Some(window.window_handle().window_id()),
                            part: None,
                        };
                    } else {
                        clear_arrival(window, cx);
                    }
                }
                DispatchPhase::Bubble => {
                    clear_arrival(window, cx);
                }
            }
        });
        self.child.paint(window, cx);
    }
}

/// Scratch space for the release currently bubbling out of the focused control.
#[derive(Default)]
struct Arrival {
    window: Option<WindowId>,
    part: Option<Bounds<Pixels>>,
}

impl Global for Arrival {}

fn clear_arrival(window: &Window, cx: &mut App) {
    if let Some(arrival) = arrival(window, cx) {
        *arrival = Arrival::default();
    }
}

fn arrival<'a>(window: &Window, cx: &'a mut App) -> Option<&'a mut Arrival> {
    (cx.try_global::<Arrival>()?.window == Some(window.window_handle().window_id()))
        .then(|| cx.global_mut::<Arrival>())
}

fn is_tab(event: &KeyUpEvent) -> bool {
    event.keystroke.key == "tab"
}

/// The first part to hear the bubbling event is the innermost one.
fn arrive(bounds: Bounds<Pixels>, window: &Window, cx: &mut App) {
    if let Some(arrival) = arrival(window, cx) {
        arrival.part.get_or_insert(bounds);
    }
}

/// Marks a direct child of a dialog or drawer body. Reuse its layout so a
/// full-height child still sizes itself against the body.
pub(crate) struct TabFocusPart(pub(crate) AnyElement);

impl Element for TabFocusPart {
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
        (self.0.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.0.prepaint(window, cx);
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        _: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        window.on_key_event(move |_: &KeyUpEvent, phase, window, cx| {
            if phase == DispatchPhase::Bubble {
                arrive(bounds, window, cx);
            }
        });
        self.0.paint(window, cx);
    }
}

/// Makes `div` a part that says where it is when a key moves focus into it:
/// its first child's bounds, which is the part itself.
pub(crate) fn track(div: Div) -> Div {
    let place = Rc::new(Cell::new(None::<Bounds<Pixels>>));
    let seen = place.clone();
    div.on_children_prepainted(move |children, _, _| seen.set(children.first().copied()))
        .on_key_up(move |_, window, cx| {
            if let Some(bounds) = place.get() {
                arrive(bounds, window, cx);
            }
        })
}

/// Scrolls `region` vertically on release of Tab, Shift+Tab or a control's
/// access key to show the innermost marked part that contains focus. A part
/// already in view stays put. A part taller than the viewport scrolls to its
/// top.
///
/// Give the region a bounded height and pass the same retained [`ScrollHandle`]
/// to `track_scroll` and this function. Mark each row with [`KeptInView`].
/// A scrolling [`Page`](super::Page) and the bodies of `Dialog`
/// and `Drawer` already do this for their direct children.
/// A nested scroll region needs its own handle and call to this function.
///
/// Pointer and programmatic focus alone do not scroll. To reveal a direct
/// child from code, use [`ScrollHandle::scroll_to_item`] and refresh the window.
///
/// ```
/// # #[cfg(feature = "checkbox")]
/// # mod example {
/// use fluent_components::layout::{KeptInView, reveal_tab_focus};
/// use fluent_components::Checkbox;
/// use gpui_kit::*;
///
/// fn options(scroll: &ScrollHandle) -> impl IntoElement {
///     let region = div()
///         .id("options")
///         .h(px(160.))
///         .overflow_y_scroll()
///         .track_scroll(scroll)
///         .children((0..40usize).map(|i| {
///             KeptInView::new(Checkbox::new(("option", i)).label(format!("Option {i}")))
///         }));
///     reveal_tab_focus(region, scroll)
/// }
/// # }
/// ```
pub fn reveal_tab_focus<E: InteractiveElement>(region: E, scroll: &ScrollHandle) -> E {
    let scroll = scroll.clone();
    region.on_key_up(move |_, window, cx| {
        if let Some(part) = arrival(window, cx).and_then(|arrival| arrival.part.take()) {
            reveal(&scroll, part, window);
        }
    })
}

/// Scrolls `scroll` so that `part` is in view: all of it, or its top where
/// it is taller than the region. A part in view already moves nothing.
fn reveal(scroll: &ScrollHandle, part: Bounds<Pixels>, window: &mut Window) {
    let region = scroll.bounds();
    let below = part.bottom() - region.bottom();
    let above = region.top() - part.top();
    let shift = if above > px(0.) || part.size.height > region.size.height {
        above
    } else if below > px(0.) {
        -below
    } else {
        return;
    };
    let offset = scroll.offset();
    let end = -scroll.max_offset().y;
    scroll.set_offset(point(offset.x, (offset.y + shift).clamp(end, px(0.))));
    window.refresh();
}

/// Marks a part of a scroll region for [`reveal_tab_focus`].
///
/// When a group is taller than the viewport, mark each row so the region
/// can show the row containing focus. Each [`Grid`](super::Grid) cell is
/// already marked.
///
/// ```
/// # #[cfg(feature = "checkbox")]
/// # mod example {
/// use fluent_components::layout::{KeptInView, Page, Section, Space, stack};
/// use fluent_components::Checkbox;
/// use gpui_kit::*;
///
/// fn settings() -> impl IntoElement {
///     Page::new("settings").title("Notifications").child(
///         Section::new("Projects").child(stack(Space::S).children((0..40usize).map(|index| {
///             KeptInView::new(
///                 Checkbox::new(("project", index)).label(format!("Project {index}")),
///             )
///         }))),
///     )
/// }
/// # }
/// ```
#[derive(IntoElement)]
#[must_use]
pub struct KeptInView {
    child: AnyElement,
    style: StyleRefinement,
}

impl KeptInView {
    /// Makes `child` a part the scroll region brings into view.
    pub fn new(child: impl IntoElement) -> Self {
        Self {
            child: child.into_any_element(),
            style: StyleRefinement::default(),
        }
    }
}

impl Styled for KeptInView {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for KeptInView {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        // A column, so the child is as wide as the part is.
        track(div().flex().flex_col().min_w_0())
            .child(self.child)
            .refine_style(&self.style)
    }
}
