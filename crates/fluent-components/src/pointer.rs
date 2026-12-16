//! Whether the pointer is on a control: one answer for everything it draws.
//!
//! GPUI answers that question twice for an element with a hover style. The
//! element's text is laid out with the answer it remembered from the
//! pointer's last movement, while its own box is painted with a hit test
//! taken during paint (`gpui` 0.3.0 `src/elements/div.rs:3582-3599`). The
//! paint-time test is false after any key press until the pointer moves
//! again (`src/window.rs:800-809`), and follows what is under the pointer
//! now, where the remembered answer follows what was under it when it last
//! moved. Whenever the two differ, a control's label takes one state's
//! colour over the other state's fill: in high contrast, black on black.
//!
//! [`Hover`] is the one answer a control draws its fill, border, text and
//! glyphs from, read when the control renders. It is whether the pointer is
//! on the control in the last frame drawn, hit-tested the way GPUI does, so
//! anything over the control with `occlude` hides the pointer from it. It
//! stays on while the user types with the pointer still, as a native control
//! and a browser keep their hover look. When what lies under a still pointer
//! changes (a dialog closing, an overlay arriving, content scrolling), the
//! frame that shows the change is drawn whole with the answer from before,
//! and the next frame with the new one.
//!
//! Pressed styles stay GPUI's: `active` and `group_active` read the same
//! remembered press at layout and at paint, so they cannot split.

use std::cell::Cell;
use std::panic::Location;
use std::rc::Rc;

use gpui_kit::{
    A11ySubtreeBuilder, App, Bounds, DispatchPhase, Element, ElementId, EntityId, GlobalElementId,
    HitboxBehavior, HitboxId, InspectorElementId, IntoElement, LayoutId, MouseExitEvent,
    MouseMoveEvent, Pixels, Refineable as _, Role, SharedString, StatefulInteractiveElement,
    StyleRefinement, Styled, Window, accesskit,
};

/// Whether the pointer is on one control, as the control renders.
///
/// Read it with [`Hover::of`] when rendering, style everything the pointer
/// changes from [`Hover::is_on`] (through [`HoverStyle::hover_on`] where a
/// GPUI `hover` or `group_hover` closure is at hand), and hand the
/// control's outermost element to [`Hover::track`], which keeps the answer.
#[derive(Clone)]
pub(crate) struct Hover {
    kept: Rc<Kept>,
    view: EntityId,
    shown: bool,
}

/// The answer kept between frames, as the element state of the key
/// [`Hover::of`] is given.
#[derive(Default)]
struct Kept {
    on: Cell<bool>,
    /// Whether the pointer has left the window since it last moved in it.
    /// GPUI keeps the pointer's last place in the window then, which a hit
    /// test still finds the control at.
    outside: Cell<bool>,
    /// Whether touch input has ended the hover look, until the pointer moves
    /// again. A key press does not bring it back: the keyboard hit test still
    /// finds the control where the touch left the pointer.
    touched: Cell<bool>,
    /// The tracked element that keeps the answer in the frame being drawn.
    ///
    /// Two elements given one key in one frame read one answer, and only
    /// the first of them to paint keeps it: two keeping it would each undo
    /// the other's, and draw a frame after every frame. [`Hover::of`] clears
    /// it before the frame's paints, and hitbox ids are unique for the life
    /// of the window, so an id from an earlier frame never matches.
    keeper: Cell<Option<HitboxId>>,
}

impl Hover {
    /// The answer for the control keyed `id` among its siblings.
    ///
    /// No pointer is on anything after touch input, as GPUI's hover styles
    /// have it.
    pub(crate) fn of(id: impl Into<ElementId>, window: &mut Window) -> Self {
        let kept = window.with_global_id(id.into(), |global_id, window| {
            window.with_element_state(global_id, |kept: Option<Rc<Kept>>, _| {
                let kept = kept.unwrap_or_default();
                (kept.clone(), kept)
            })
        });
        kept.keeper.set(None);
        if window.last_input_was_touch() {
            kept.touched.set(true);
        }
        Self {
            shown: kept.on.get() && !kept.touched.get() && !window.last_input_was_touch(),
            view: window.current_view(),
            kept,
        }
    }

    /// The answer for the part keyed `part` of the control keyed `owner`.
    ///
    /// A component that draws parts of its own while it renders is not yet
    /// in its own element's scope, so its parts' keys would be among the
    /// component's siblings: two components with parts of one key would
    /// share an answer.
    pub(crate) fn of_part(
        owner: impl Into<ElementId>,
        part: impl Into<ElementId>,
        window: &mut Window,
    ) -> Self {
        window.with_id(owner, |window| Self::of(part, window))
    }

    /// Whether the pointer is on the control.
    pub(crate) fn is_on(&self) -> bool {
        self.shown
    }

    /// `element`, with the pointer's place on it kept for the next frame.
    ///
    /// Give it the control's whole box: the pointer is on the control
    /// wherever it is on this element's bounds and nothing that occludes is
    /// over it. The element keeps its id and what it tells assistive
    /// technology: the wrapper adds a hit box and nothing else.
    pub(crate) fn track<E: IntoElement>(&self, element: E) -> Tracked<E::Element> {
        Tracked {
            inner: element.into_element(),
            kept: self.kept.clone(),
            view: self.view,
        }
    }
}

/// Whether the pointer is on `hitbox`, whatever the last input was.
///
/// `Hitbox::is_hovered` is the hit test GPUI's hover styles paint with, and
/// it says no after a key press. With the keyboard last, the same hit test
/// is `should_handle_scroll`, which differs only under a hitbox that blocks
/// the pointer except for scrolling, and nothing here draws one.
fn under_pointer(hitbox: HitboxId, window: &Window, cx: &App, touched: bool) -> bool {
    // After touch input there is no hovering pointer until the pointer moves
    // again, as GPUI's own hover styles have it.
    !touched
        && !window.last_input_was_touch()
        && !cx.has_active_drag()
        && (hitbox.is_hovered(window)
            || (window.last_input_was_keyboard() && hitbox.should_handle_scroll(window)))
}

/// A control's element, followed by where the pointer is on it. See
/// [`Hover::track`].
pub(crate) struct Tracked<E> {
    inner: E,
    kept: Rc<Kept>,
    view: EntityId,
}

// The element is its inner element, phase for phase, under the inner
// element's own id. Its hit box goes in after everything the inner element
// put in, so only what is drawn over the control, and occludes, hides the
// pointer from it.
impl<E: Element> Element for Tracked<E> {
    type RequestLayoutState = E::RequestLayoutState;
    type PrepaintState = (E::PrepaintState, HitboxId);

    fn id(&self) -> Option<ElementId> {
        self.inner.id()
    }

    fn source_location(&self) -> Option<&'static Location<'static>> {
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
        let inner = self
            .inner
            .prepaint(id, inspector, bounds, layout, window, cx);
        (
            inner,
            window.insert_hitbox(bounds, HitboxBehavior::Normal).id,
        )
    }

    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        layout: &mut Self::RequestLayoutState,
        (inner, hitbox): &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.inner
            .paint(id, inspector, bounds, layout, inner, window, cx);
        paint_tracked(&self.kept, self.view, *hitbox, window, cx);
    }

    fn a11y_role(&self) -> Option<Role> {
        self.inner.a11y_role()
    }

    fn write_a11y_info(&self, node: &mut accesskit::Node) {
        self.inner.write_a11y_info(node);
    }

    fn a11y_synthetic_children(
        &mut self,
        (inner, _): &mut Self::PrepaintState,
        builder: &mut A11ySubtreeBuilder,
    ) {
        self.inner.a11y_synthetic_children(inner, builder);
    }
}

/// Keeps the pointer's answer for one tracked element, and registers the
/// listeners that follow it.
///
/// [`Tracked<E>`] is instantiated once per inner element type, but this body
/// needs nothing from `E`. Kept as a free function, it is compiled once
/// instead of once per instantiation.
#[inline(never)]
fn paint_tracked(
    kept: &Rc<Kept>,
    view: EntityId,
    hitbox: HitboxId,
    window: &mut Window,
    cx: &mut App,
) {
    match kept.keeper.get() {
        Some(keeper) if keeper != hitbox => return,
        _ => kept.keeper.set(Some(hitbox)),
    }

    // Something moved under a still pointer, or the control did: this
    // frame was drawn whole with the old answer, and the next one has the
    // new.
    let now = !kept.outside.get() && under_pointer(hitbox, window, cx, kept.touched.get());
    if kept.on.replace(now) != now {
        window.defer(cx, move |_, cx| cx.notify(view));
    }

    // Capture, like GPUI's own hover state: a handler that stops a move
    // from bubbling must not leave the control thinking it is still
    // under the pointer.
    let (moved, moved_view) = (kept.clone(), view);
    window.on_mouse_event(move |_: &MouseMoveEvent, phase, window, cx| {
        if phase == DispatchPhase::Capture {
            moved.outside.set(false);
            moved.touched.set(false);
            let now = under_pointer(hitbox, window, cx, false);
            if moved.on.replace(now) != now {
                cx.notify(moved_view);
            }
        }
    });
    // The pointer can leave the window without a final move inside it, and
    // GPUI keeps its last place in the window then: a hit test still finds
    // the control there. Every tracked element watches for the exit, so one
    // that is not hovered now still knows the pointer is gone when content
    // moves under it later.
    let (exited, exited_view) = (kept.clone(), view);
    window.on_mouse_event(move |_: &MouseExitEvent, phase, _, cx| {
        if phase == DispatchPhase::Capture {
            exited.outside.set(true);
            if exited.on.replace(false) {
                cx.notify(exited_view);
            }
        }
    });
}

/// GPUI's `hover` and `group_hover` closures, applied when the control
/// renders from one [`Hover`] answer.
pub(crate) trait HoverStyle: Styled + Sized {
    /// Refines this element's style with `style` while `on`.
    ///
    /// Unlike GPUI's `hover`, the refinement is part of the element's own
    /// style: a style set after it in the builder wins over it, and so do
    /// focus styles.
    fn hover_on(
        mut self,
        on: bool,
        style: impl FnOnce(StyleRefinement) -> StyleRefinement,
    ) -> Self {
        if on {
            let refinement = style(StyleRefinement::default());
            self.style().refine(&refinement);
        }
        self
    }
}

impl<E: Styled> HoverStyle for E {}

/// GPUI's `group_active`, for an element that follows its control's press.
pub(crate) trait GroupPressStyle: StatefulInteractiveElement {
    /// Restyles this element by `style` while the element of `group` is
    /// pressed.
    ///
    /// GPUI gives an element a hitbox for a group hover style and not for a
    /// group active one, and without a hitbox it never learns of the press
    /// (`gpui` 0.3.0 `src/elements/div.rs:2512-2537`), so the element also
    /// has a group hover style, which changes nothing: the control's
    /// [`Hover`] draws the pointer's place.
    ///
    /// That no-op hover is what gives the element its hitbox, so it must stay
    /// unless the element already has another hitbox cause (a listener, a
    /// cursor, a group, a tooltip).
    fn group_pressed(
        self,
        group: impl Into<SharedString>,
        style: impl FnOnce(StyleRefinement) -> StyleRefinement,
    ) -> Self {
        let group = group.into();
        self.group_hover(group.clone(), |unchanged| unchanged)
            .group_active(group, style)
    }
}

impl<E: StatefulInteractiveElement> GroupPressStyle for E {}

/// GPUI's `active`, for an element that has no other reason for a hitbox.
pub(crate) trait PressStyle: StatefulInteractiveElement {
    /// Restyles this element by `style` while it is pressed.
    ///
    /// GPUI records a press only on an element with a hitbox, and gives one
    /// for a hover style and not for an active one (`gpui` 0.3.0
    /// `src/elements/div.rs:2512-2537`, `:3374-3391`). An element whose
    /// pointer look comes from [`HoverStyle::hover_on`], with no listener or
    /// cursor of its own, would never look pressed; it also has a hover
    /// style, which changes nothing.
    fn pressed(self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.hover(|unchanged| unchanged).active(style)
    }
}

impl<E: StatefulInteractiveElement> PressStyle for E {}
