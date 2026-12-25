//! Tooltip: a short line of text about a control, shown beside it while the
//! pointer rests on it or the keyboard focus is on it.
//!
//! Base owns the lifecycle. Its `TooltipOverlay` is the window's one tooltip:
//! it waits before showing, lingers for a grace period after the pointer
//! leaves, switches at once to the next trigger inside that period, and lays
//! the bubble out against the trigger, flipping to the other side where the
//! window has no room. Its `Tooltip` is the node with the tooltip role. What
//! is written here is the bubble Fluent draws (the arrow and the shadow are
//! [`popover`](crate::popover)'s), the keyboard side of showing and hiding,
//! and handing the text to the trigger as its name or its description.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::{Rc, Weak};
use std::time::Duration;

use fluent_theme::ActiveFluentTheme as _;
use gpui_kit::base::{
    Placement, Root, RootPlugin, TestSupportExt as _, Tooltip as BaseTooltip, TooltipOverlay,
    TooltipPositioner, TooltipRequest,
};
use gpui_kit::{
    AnyElement, AnyView, AnyWindowHandle, App, AppContext as _, Bounds, Context, Element,
    ElementId, Entity, EntityId, FocusHandle, Global, GlobalElementId, InspectorElementId,
    InteractiveElement as _, IntoElement, KeyBinding, LayoutId, MouseMoveEvent, ParentElement as _,
    Pixels, Render, RenderOnce, SharedString, StatefulInteractiveElement, Style, StyleRefinement,
    Styled as _, Subscription, WeakEntity, Window, WindowId, actions, canvas, deferred, div, px,
};

use crate::Button;
#[cfg(feature = "dialog")]
use crate::dialog::is_layer_blocked_by_modal;
use crate::paint::border_on;
use crate::popover::{
    ARROW_HEIGHT_SMALL, SurfacePlacement, SurfaceShape, TriggerLimits, elevated,
    known_trigger_limits, physical_placement,
};

#[cfg(not(feature = "dialog"))]
fn is_layer_blocked_by_modal(_: usize, _: &Window, _: &App) -> bool {
    false
}

/// The element ids of a tooltip's parts.
///
/// With `test-support` each part is observed under its id, so a UI test or
/// the screenshot harness can find the box the part was laid out at.
pub mod part {
    /// The bubble: the box that carries the fill, the stroke, the corner
    /// radius and the padding.
    pub const SURFACE: &str = "fluent-tooltip-surface";
    /// The box the arrow is laid out in: the bounds of the rotated square
    /// whose corner points at the trigger.
    pub const ARROW: &str = "fluent-tooltip-arrow";
}

/// The node inside the bubble that carries the tooltip role. It is Base's,
/// and its box is the bubble's.
const ROLE_NODE: &str = "fluent-tooltip";

/// How far a tooltip stands from its trigger. The reference measures 4px
/// without an arrow and 10px with one, which is this and the arrow's height;
/// Fluent UI React writes the number in its positioning options, not as a
/// token.
const TRIGGER_GAP: Pixels = px(4.);

/// The widest a tooltip gets before its text wraps. The reference measures
/// `max-width: 240px`; no token holds it.
const MAX_WIDTH: Pixels = px(240.);

const KEY_CONTEXT: &str = "FluentTooltip";

actions!(
    fluent_tooltip,
    [
        /// Escape: hides the tooltip while it is shown.
        Dismiss
    ]
);

/// Binds Escape and gives every window its tooltip layer.
pub(crate) fn init(cx: &mut App) {
    cx.bind_keys([KeyBinding::new("escape", Dismiss, Some(KEY_CONTEXT))]);
    Root::register_plugin::<TooltipLayer>(cx, TooltipLayer::new);
}

/// The two colourings Fluent gives a tooltip.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum TooltipAppearance {
    /// The page's own surface colour.
    #[default]
    Normal,
    /// The opposite of the page: dark on a light theme.
    Inverted,
}

/// What the tooltip's text is to its trigger.
///
/// The names are Fluent UI React's `relationship` values.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TooltipRelationship {
    /// More about a control that already has a name. Assistive technology
    /// reads it after the name.
    #[default]
    Description,
    /// The control's name, for one with no visible text: an icon-only button.
    Label,
    /// Neither: the text is for sighted pointer users only, and the caller
    /// says the same thing some other way.
    Inaccessible,
}

/// A control a tooltip can be about: one that can take the tooltip's text as
/// its accessible name or description.
///
/// It is implemented for every GPUI element that takes accessibility
/// attributes, and for [`Button`].
pub trait TooltipTarget: IntoElement {
    /// Names the control with the tooltip's text.
    fn named_by_tooltip(self, text: SharedString) -> Self;
    /// Describes the control with the tooltip's text.
    fn described_by_tooltip(self, text: SharedString) -> Self;
    /// The style the control was given, where the tooltip reads how far it
    /// may shrink.
    #[doc(hidden)]
    fn style_for_tooltip(&mut self) -> Option<&StyleRefinement> {
        None
    }
}

impl<E: StatefulInteractiveElement + IntoElement> TooltipTarget for E {
    fn named_by_tooltip(self, text: SharedString) -> Self {
        self.aria_label(text)
    }

    fn described_by_tooltip(self, text: SharedString) -> Self {
        self.aria_description(text)
    }

    fn style_for_tooltip(&mut self) -> Option<&StyleRefinement> {
        Some(&self.interactivity().base_style)
    }
}

impl TooltipTarget for Button {
    fn named_by_tooltip(self, text: SharedString) -> Self {
        self.accessibility_label(text)
    }

    fn described_by_tooltip(self, text: SharedString) -> Self {
        self.accessibility_description(text)
    }

    fn style_for_tooltip(&mut self) -> Option<&StyleRefinement> {
        Some(self.style())
    }
}

type VisibleChangeHandler = Rc<dyn Fn(&bool, &mut Window, &mut App)>;
type TriggerBuilder = Box<dyn FnOnce(TooltipRelationship, SharedString) -> AnyElement>;

/// A tooltip and the control it is about.
///
/// ```ignore
/// Tooltip::new("save-tip", "Save the document")
///     .trigger(Button::new("save").label("Save"))
/// ```
///
/// It shows when the pointer rests on the trigger and at once when the
/// keyboard focus arrives on it; it hides when the pointer or the focus
/// leaves, and on Escape. [`visible`](Self::visible) takes that over.
#[derive(IntoElement)]
#[must_use]
pub struct Tooltip {
    id: ElementId,
    text: SharedString,
    trigger: Option<TriggerBuilder>,
    /// Width constraints copied from the trigger's own style.
    trigger_limits: TriggerLimits,
    appearance: TooltipAppearance,
    placement: SurfacePlacement,
    arrow: bool,
    relationship: TooltipRelationship,
    visible: Option<bool>,
    show_delay: Option<Duration>,
    on_visible_change: Option<VisibleChangeHandler>,
}

impl Tooltip {
    /// A tooltip saying `text`.
    pub fn new(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            text: text.into(),
            trigger: None,
            trigger_limits: TriggerLimits::default(),
            appearance: TooltipAppearance::default(),
            placement: SurfacePlacement::default(),
            arrow: false,
            relationship: TooltipRelationship::default(),
            visible: None,
            show_delay: None,
            on_visible_change: None,
        }
    }

    /// The control the tooltip is about. It is given the tooltip's text as
    /// its name or its description, whichever the
    /// [relationship](Self::with_relationship) is.
    ///
    /// In a row or column the trigger shrinks as it does without a tooltip: as
    /// far as its own pixel/rem `min_w` or `max_w`, `max_w_full()`, or hidden
    /// overflow lets it.
    pub fn trigger<T: TooltipTarget + 'static>(self, trigger: T) -> Self {
        self.trigger_with(trigger, IntoElement::into_any_element)
    }

    /// As [`trigger`](Self::trigger), for a control something else has yet
    /// to finish: `finish` is given the control once it has its name or its
    /// description, and returns what is drawn. A menu's trigger is one.
    pub(crate) fn trigger_with<T: TooltipTarget + 'static>(
        mut self,
        mut trigger: T,
        finish: impl FnOnce(T) -> AnyElement + 'static,
    ) -> Self {
        self.trigger_limits = known_trigger_limits(&mut trigger).unwrap_or_else(|| {
            trigger
                .style_for_tooltip()
                .map(TriggerLimits::from_style)
                .unwrap_or_default()
        });
        self.trigger = Some(Box::new(move |relationship, text| {
            finish(match relationship {
                TooltipRelationship::Description => trigger.described_by_tooltip(text),
                TooltipRelationship::Label => trigger.named_by_tooltip(text),
                TooltipRelationship::Inaccessible => trigger,
            })
        }));
        self
    }

    /// Sets the colouring.
    pub fn with_appearance(mut self, appearance: TooltipAppearance) -> Self {
        self.appearance = appearance;
        self
    }

    /// The opposite of the page's colours.
    pub fn inverted(self) -> Self {
        self.with_appearance(TooltipAppearance::Inverted)
    }

    /// The colouring.
    pub fn appearance(&self) -> TooltipAppearance {
        self.appearance
    }

    /// Sets the side of the trigger the tooltip shows on. Where the window
    /// has no room on that side it shows on the opposite one.
    pub fn with_placement(mut self, placement: SurfacePlacement) -> Self {
        self.placement = placement;
        self
    }

    /// The side of the trigger the tooltip shows on.
    pub fn placement(&self) -> SurfacePlacement {
        self.placement
    }

    /// Sets whether the tooltip has an arrow pointing at its trigger.
    pub fn with_arrow(mut self, arrow: bool) -> Self {
        self.arrow = arrow;
        self
    }

    /// Whether the tooltip has an arrow.
    pub fn has_arrow(&self) -> bool {
        self.arrow
    }

    /// Sets what the text is to the trigger. An icon-only button wants
    /// [`TooltipRelationship::Label`]: the text is then its name.
    pub fn with_relationship(mut self, relationship: TooltipRelationship) -> Self {
        self.relationship = relationship;
        self
    }

    /// What the text is to the trigger.
    pub fn relationship(&self) -> TooltipRelationship {
        self.relationship
    }

    /// Holds the tooltip shown or hidden, whatever the pointer and the focus
    /// do. Pair it with [`on_visible_change`](Self::on_visible_change), which
    /// keeps saying what they ask for.
    ///
    /// There is no `default_visible`: a tooltip left to itself starts
    /// hidden, and nothing else would be wanted of it.
    pub fn visible(mut self, visible: bool) -> Self {
        self.visible = Some(visible);
        self
    }

    /// Sets how long the pointer rests on the trigger before the tooltip
    /// shows. Without it the wait is Base's `TooltipDefaults`, which an
    /// application sets once for all its tooltips.
    pub fn show_delay(mut self, delay: Duration) -> Self {
        self.show_delay = Some(delay);
        self
    }

    /// Called with `true` when the pointer or the keyboard focus arrives on
    /// the trigger and `false` when it leaves or Escape is pressed: with what
    /// is being asked for, at once, before any delay.
    pub fn on_visible_change(
        mut self,
        handler: impl Fn(&bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_visible_change = Some(Rc::new(handler));
        self
    }

    /// The bounds, in window coordinates, of every tooltip currently shown in
    /// `window`, or an empty vector when none is shown.
    ///
    /// Includes tooltips brought up by the pointer or keyboard (including those
    /// built by the library's own controls) and controlled tooltips held open
    /// with [`visible(true)`](Self::visible). When a tooltip has an arrow, its
    /// bounds cover both the bubble and the arrow. When several tooltips are
    /// shown at once, each is reported separately so callers can test overlap
    /// against any region without a merged bounding box.
    ///
    /// Bounds are recorded as tooltips prepaint in each frame: in an input or
    /// click handler after a frame has drawn, this reflects the frame on
    /// screen; during `Render::render` of a frame in which a tooltip appears,
    /// moves, resizes or closes (before deferred overlays have laid out), it
    /// reflects the last completed frame. For a confirmation or other
    /// security-sensitive decision, gate acceptance in the click or action
    /// handler with `shown_bounds` and pair it with
    /// [`observe_shown`](Self::observe_shown) to refresh the view's visual
    /// state when coverage changes.
    ///
    /// Only tooltips rendered through [`Tooltip`] are tracked: GPUI's native
    /// `.tooltip(...)` (including `base::SelectableText` link tooltips),
    /// `Editor`'s hover diagnostic and LSP popovers, `base::HoverCard`, and
    /// upstream chart hover overlays are not. While an uncontrolled tooltip
    /// behind an open modal `Dialog` is dismissed and omitted, a controlled
    /// `visible(true)` tooltip remains painted beneath the modal scrim and
    /// remains in `shown_bounds`.
    pub fn shown_bounds(window: &Window, cx: &App) -> Vec<Bounds<Pixels>> {
        let window_id = window.window_handle().window_id();
        cx.try_global::<ShownTooltips>()
            .and_then(|global| global.windows.get(&window_id))
            .map(|state| state.borrow().snapshot())
            .unwrap_or_default()
    }

    /// Calls `handler` whenever the set or geometry of tooltips shown in
    /// `window` changes — when one appears, moves, resizes, closes or has its
    /// owner removed.
    ///
    /// `handler` runs right after the frame in which the change was drawn,
    /// receiving the same slice [`shown_bounds`](Self::shown_bounds) returns.
    /// Drop the returned [`Subscription`] to stop observing.
    pub fn observe_shown(
        handler: impl Fn(&[Bounds<Pixels>], &mut Window, &mut App) + 'static,
        window: &Window,
        cx: &mut App,
    ) -> Subscription {
        let window_id = window.window_handle().window_id();
        let state = window_tooltips(window_id, cx);
        let id = {
            let mut lock = state.borrow_mut();
            if lock.observers.is_empty() {
                lock.last_notified = lock.snapshot();
            }
            let id = lock.next_observer_id;
            lock.next_observer_id = id.wrapping_add(1);
            lock.observers.push((id, Rc::new(handler)));
            id
        };
        let weak = Rc::downgrade(&state);
        Subscription::new(move || {
            if let Some(state) = weak.upgrade() {
                state
                    .borrow_mut()
                    .observers
                    .retain(|(obs_id, _)| *obs_id != id);
            }
        })
    }
}

/// Priority immediately after Base's `TooltipOverlay` (`TOP_PRIORITY + 1`) so
/// the end-of-frame commit runs in the same frame right after any overlay
/// tooltip has prepainted and recorded its bounds.
const TOOLTIP_COMMIT_PRIORITY: usize = gpui_kit::base::TOP_PRIORITY + 2;

type ShownObserver = Rc<dyn Fn(&[Bounds<Pixels>], &mut Window, &mut App)>;

#[derive(Clone, Copy)]
enum BubbleSlot {
    Overlay,
    Held(EntityId),
}

#[derive(Default)]
struct WindowTooltips {
    overlay: Option<Bounds<Pixels>>,
    overlay_seen_in_frame: bool,
    held: Vec<(EntityId, Bounds<Pixels>)>,
    last_notified: Vec<Bounds<Pixels>>,
    notify_scheduled: bool,
    next_observer_id: u64,
    observers: Vec<(u64, ShownObserver)>,
}

impl WindowTooltips {
    fn snapshot(&self) -> Vec<Bounds<Pixels>> {
        let mut out = Vec::with_capacity(self.held.len() + usize::from(self.overlay.is_some()));
        for (_, bounds) in &self.held {
            out.push(*bounds);
        }
        if let Some(bounds) = self.overlay {
            out.push(bounds);
        }
        out
    }
}

#[derive(Default)]
struct ShownTooltips {
    windows: HashMap<WindowId, Rc<RefCell<WindowTooltips>>>,
    cleanup_registered: bool,
}

impl Global for ShownTooltips {}

fn window_tooltips(window_id: WindowId, cx: &mut App) -> Rc<RefCell<WindowTooltips>> {
    let global = cx.default_global::<ShownTooltips>();
    let register_cleanup = !global.cleanup_registered;
    if register_cleanup {
        global.cleanup_registered = true;
    }
    let entry = global
        .windows
        .entry(window_id)
        .or_insert_with(|| Rc::new(RefCell::new(WindowTooltips::default())))
        .clone();
    if register_cleanup {
        cx.on_window_closed(|cx, closed_id| {
            if cx.has_global::<ShownTooltips>() {
                cx.global_mut::<ShownTooltips>().windows.remove(&closed_id);
            }
        })
        .detach();
    }
    entry
}

fn bubble_bounds_with_arrow(
    mut bounds: Bounds<Pixels>,
    arrow: bool,
    side: SurfacePlacement,
) -> Bounds<Pixels> {
    if arrow {
        match side {
            SurfacePlacement::Above => bounds.size.height += ARROW_HEIGHT_SMALL,
            SurfacePlacement::Below => {
                bounds.origin.y -= ARROW_HEIGHT_SMALL;
                bounds.size.height += ARROW_HEIGHT_SMALL;
            }
            SurfacePlacement::Before => bounds.size.width += ARROW_HEIGHT_SMALL,
            SurfacePlacement::After => {
                bounds.origin.x -= ARROW_HEIGHT_SMALL;
                bounds.size.width += ARROW_HEIGHT_SMALL;
            }
        }
    }
    bounds
}

fn record_shown_bounds(slot: BubbleSlot, bounds: Bounds<Pixels>, window: &Window, cx: &mut App) {
    let state = window_tooltips(window.window_handle().window_id(), cx);
    {
        let mut lock = state.borrow_mut();
        match slot {
            BubbleSlot::Overlay => {
                lock.overlay = Some(bounds);
                lock.overlay_seen_in_frame = true;
            }
            BubbleSlot::Held(owner) => {
                if let Some((_, existing)) = lock.held.iter_mut().find(|(id, _)| *id == owner) {
                    *existing = bounds;
                } else {
                    lock.held.push((owner, bounds));
                }
            }
        }
    }
    schedule_notify_if_changed(&state, window, cx);
}

fn clear_held_bounds(owner: EntityId, window: &Window, cx: &mut App) {
    let window_id = window.window_handle().window_id();
    let Some(state) = cx
        .try_global::<ShownTooltips>()
        .and_then(|global| global.windows.get(&window_id))
        .cloned()
    else {
        return;
    };
    let removed = {
        let mut lock = state.borrow_mut();
        let before = lock.held.len();
        lock.held.retain(|(id, _)| *id != owner);
        lock.held.len() != before
    };
    if removed {
        schedule_notify_if_changed(&state, window, cx);
    }
}

fn schedule_notify_if_changed(state: &Rc<RefCell<WindowTooltips>>, window: &Window, cx: &mut App) {
    let should_schedule = {
        let mut lock = state.borrow_mut();
        if lock.notify_scheduled || lock.observers.is_empty() {
            false
        } else if lock.snapshot() != lock.last_notified {
            lock.notify_scheduled = true;
            true
        } else {
            false
        }
    };
    if should_schedule {
        let state = state.clone();
        window.defer(cx, move |window, cx| {
            flush_shown_notifications(&state, window, cx);
        });
    }
}

fn flush_shown_notifications(
    state: &Rc<RefCell<WindowTooltips>>,
    window: &mut Window,
    cx: &mut App,
) {
    let (bounds, observers) = {
        let mut lock = state.borrow_mut();
        lock.notify_scheduled = false;
        let bounds = lock.snapshot();
        if bounds == lock.last_notified {
            return;
        }
        lock.last_notified = bounds.clone();
        let observers = lock.observers.clone();
        (bounds, observers)
    };
    for (id, observer) in observers {
        let still_registered = state
            .borrow()
            .observers
            .iter()
            .any(|(obs_id, _)| *obs_id == id);
        if still_registered {
            observer(&bounds, window, cx);
        }
    }
}

/// Removes a controlled tooltip's entry synchronously when GPUI clears
/// unused element state at the end of a frame.
struct HeldBoundsGuard {
    owner: EntityId,
    window_tooltips: Weak<RefCell<WindowTooltips>>,
}

impl Drop for HeldBoundsGuard {
    fn drop(&mut self) {
        if let Some(state) = self.window_tooltips.upgrade() {
            state.borrow_mut().held.retain(|(id, _)| *id != self.owner);
        }
    }
}

/// Zero-size deferred sentinel prepainted right after `TooltipOverlay` to clear
/// the overlay's recorded bounds on any frame in which it did not paint a
/// bubble, and to flush observer notifications.
struct CommitOverlayFrame;

impl Element for CommitOverlayFrame {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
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
        (window.request_layout(Style::default(), [], cx), ())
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
        let state = window_tooltips(window.window_handle().window_id(), cx);
        {
            let mut lock = state.borrow_mut();
            if !lock.overlay_seen_in_frame {
                lock.overlay = None;
            }
            lock.overlay_seen_in_frame = false;
        }
        schedule_notify_if_changed(&state, window, cx);
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        _: &mut Window,
        _: &mut App,
    ) {
    }
}

/// What a bubble looks like.
#[derive(Clone, PartialEq)]
struct Bubble {
    text: SharedString,
    appearance: TooltipAppearance,
    arrow: bool,
}

impl Bubble {
    /// How far the bubble stands from its trigger.
    fn gap(&self) -> Pixels {
        if self.arrow {
            TRIGGER_GAP + ARROW_HEIGHT_SMALL
        } else {
            TRIGGER_GAP
        }
    }

    /// The bubble, drawn for the side of the trigger it was last laid out on.
    ///
    /// Base's positioner decides the side while it lays the bubble out, which
    /// is after this has been built, so the side is found from where the
    /// bubble landed: `side` holds it, and when it turns out to be another
    /// than the one drawn for, the next frame draws that one. Only the arrow
    /// depends on it.
    fn render(
        &self,
        trigger: Bounds<Pixels>,
        side: Rc<Cell<SurfacePlacement>>,
        slot: BubbleSlot,
        cx: &App,
    ) -> AnyElement {
        let theme = cx.fluent();
        let (fill, foreground) = match self.appearance {
            TooltipAppearance::Normal => (
                theme.colors.neutral_background_1,
                theme.colors.neutral_foreground_1,
            ),
            TooltipAppearance::Inverted => (
                theme.colors.neutral_background_static,
                theme.colors.neutral_foreground_static_inverted,
            ),
        };
        let stroke = theme.colors.transparent_stroke;
        let stroke_width = theme.stroke.thin;
        let text = theme.typography.caption_1;
        let shape = SurfaceShape {
            position: side.get(),
            arrow: self.arrow.then_some(ARROW_HEIGHT_SMALL),
            fill,
            stroke,
            stroke_width,
            radius: theme.radius.medium,
            tip_radius: theme.radius.small,
            shadow: theme.shadows.shadow_8.clone(),
        };
        // The text is 12px in from the sides, 5px from the top and 7px from
        // the bottom, the stroke included.
        let body = BaseTooltip::new(ROLE_NODE)
            .max_w(MAX_WIDTH)
            .pt(theme.spacing.vertical.xs)
            .pb(theme.spacing.vertical.s_nudge)
            .px(theme.spacing.horizontal.m - stroke_width)
            .rounded(shape.radius)
            .border(stroke_width)
            .border_color(border_on(fill, stroke))
            .bg(fill)
            .text_color(foreground)
            .text_size(text.size)
            .line_height(text.line_height)
            .font_weight(text.weight)
            .font_family(theme.font_family.clone())
            .font_features(theme.font_features.clone());
        let has_arrow = self.arrow;
        let found = canvas(
            move |bounds, window, cx| {
                let painted_side = side.get();
                let reported = bubble_bounds_with_arrow(bounds, has_arrow, painted_side);
                record_shown_bounds(slot, reported, window, cx);
                let landed = landed_on(bounds, trigger, painted_side);
                if landed != painted_side {
                    side.set(landed);
                    window.request_animation_frame();
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0();
        elevated(
            shape,
            part::ARROW,
            body,
            [self.text.clone().into_any_element()],
        )
        .child(found)
        .id(part::SURFACE)
        .test_support()
        .into_any_element()
    }
}

/// The side of `trigger` that `bubble` is on, or `asked` when it is on none,
/// which is what being squeezed over its trigger looks like.
fn landed_on(
    bubble: Bounds<Pixels>,
    trigger: Bounds<Pixels>,
    asked: SurfacePlacement,
) -> SurfacePlacement {
    // Half a pixel of slack: the bubble's place is rounded to whole pixels.
    let slack = px(0.5);
    let sides = [
        (
            SurfacePlacement::Above,
            bubble.bottom() <= trigger.top() + slack,
        ),
        (
            SurfacePlacement::Below,
            bubble.top() >= trigger.bottom() - slack,
        ),
        (
            SurfacePlacement::Before,
            bubble.right() <= trigger.left() + slack,
        ),
        (
            SurfacePlacement::After,
            bubble.left() >= trigger.right() - slack,
        ),
    ];
    if sides.contains(&(asked, true)) {
        return asked;
    }
    sides
        .into_iter()
        .find_map(|(side, on_it)| on_it.then_some(side))
        .unwrap_or(asked)
}

fn placement(position: SurfacePlacement) -> Placement {
    match position {
        SurfacePlacement::Above => Placement::Top,
        SurfacePlacement::Below => Placement::Bottom,
        SurfacePlacement::Before => Placement::Left,
        SurfacePlacement::After => Placement::Right,
    }
}

/// The bubble as Base's overlay shows it.
struct BubbleView {
    // The request can outlive a change to the label, even during the
    // initial delay. Do not keep a removed trigger alive through its view.
    state: WeakEntity<TooltipState>,
    trigger: Bounds<Pixels>,
    side: Rc<Cell<SurfacePlacement>>,
}

impl Render for BubbleView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(state) = self.state.upgrade() else {
            return gpui_kit::Empty.into_any_element();
        };
        state
            .read(cx)
            .bubble
            .render(self.trigger, self.side.clone(), BubbleSlot::Overlay, cx)
    }
}

/// Wraps Base's tooltip bubble inside its deferred layer so that a modal
/// dialog opening in the same frame (which becomes blocking during non-deferred
/// prepaint, before deferred overlays prepaint) suppresses both painting and
/// bounds reporting of a lower-layer tooltip on that very frame.
struct ModalGuardedBubble {
    child: AnyElement,
    owner: Rc<Cell<Option<EntityId>>>,
    owner_layer: Rc<Cell<usize>>,
    shown: Rc<Cell<bool>>,
    layer: WeakEntity<TooltipLayer>,
}

impl Element for ModalGuardedBubble {
    type RequestLayoutState = ();
    type PrepaintState = bool;

    fn id(&self) -> Option<ElementId> {
        None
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
        (self.child.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> bool {
        if let Some(owner) = self.owner.get()
            && is_layer_blocked_by_modal(self.owner_layer.get(), window, cx)
        {
            self.shown.set(false);
            let layer = self.layer.clone();
            window.defer(cx, move |_, cx| {
                if let Some(layer) = layer.upgrade() {
                    layer.update(cx, |layer, cx| {
                        layer.dismiss(owner, cx);
                    });
                }
            });
            return false;
        }
        self.shown.set(true);
        self.child.prepaint(window, cx);
        true
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        should_paint: &mut bool,
        window: &mut Window,
        cx: &mut App,
    ) {
        if *should_paint {
            self.child.paint(window, cx);
        }
    }
}

/// The window's tooltip: Base's overlay, and which trigger it is showing for.
pub(crate) struct TooltipLayer {
    overlay: Entity<TooltipOverlay>,
    /// The state of the tooltip that last asked to be shown.
    owner: Rc<Cell<Option<EntityId>>>,
    /// Ambient deferred layer priority of `owner`, used to dismiss a tooltip
    /// whose owner falls behind an open modal dialog.
    owner_layer: Rc<Cell<usize>>,
    /// Whether the overlay drew a bubble in the last frame.
    shown: Rc<Cell<bool>>,
    _escape: Subscription,
}

impl TooltipLayer {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let shown = Rc::new(Cell::new(false));
        let owner = Rc::new(Cell::new(None));
        let owner_layer = Rc::new(Cell::new(0usize));
        let layer = cx.weak_entity();
        let overlay = cx.new(|_| {
            let shown = shown.clone();
            let owner = owner.clone();
            let owner_layer = owner_layer.clone();
            TooltipOverlay::new().render_with(move |bubble, _, _, _| {
                ModalGuardedBubble {
                    child: bubble.into_any_element(),
                    owner: owner.clone(),
                    owner_layer: owner_layer.clone(),
                    shown: shown.clone(),
                    layer: layer.clone(),
                }
                .into_any_element()
            })
        });
        // A tooltip the pointer brought up belongs to a trigger that may not
        // have the focus, so its Escape is no key event of the trigger's.
        let handle = window.window_handle();
        let escape = cx.observe_keystrokes(move |this, event, window, cx| {
            if window.window_handle() == handle
                && event.keystroke.key == "escape"
                && this.shown.get()
            {
                this.owner.set(None);
                this.overlay.update(cx, |overlay, cx| overlay.hide(cx));
            }
        });
        Self {
            overlay,
            owner,
            owner_layer,
            shown,
            _escape: escape,
        }
    }

    fn show(
        &mut self,
        owner: EntityId,
        owner_layer: usize,
        request: TooltipRequest,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.owner.set(Some(owner));
        self.owner_layer.set(owner_layer);
        self.overlay
            .update(cx, |overlay, cx| overlay.request_show(request, window, cx));
    }

    /// Lays `owner`'s tooltip out again by `request`, if it is the one
    /// shown: its trigger has moved since it was asked for.
    fn follow(
        &mut self,
        owner: EntityId,
        request: TooltipRequest,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.owner.get() == Some(owner) && self.shown.get() {
            self.overlay
                .update(cx, |overlay, cx| overlay.request_show(request, window, cx));
        }
    }

    /// Hides `owner`'s tooltip after Base's grace period.
    fn leave(&mut self, owner: EntityId, window: &mut Window, cx: &mut Context<Self>) {
        if self.owner.get() == Some(owner) {
            self.overlay
                .update(cx, |overlay, cx| overlay.request_hide(window, cx));
        }
    }

    /// Hides `owner`'s tooltip now. Says whether there was one to hide.
    fn dismiss(&mut self, owner: EntityId, cx: &mut Context<Self>) -> bool {
        if self.owner.get() != Some(owner) {
            return false;
        }
        self.owner.set(None);
        self.overlay.update(cx, |overlay, cx| overlay.hide(cx));
        self.shown.replace(false)
    }
}

impl Render for TooltipLayer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The overlay sets it again while it has a bubble to draw.
        self.shown.set(false);
        let has_recorded_overlay = cx
            .try_global::<ShownTooltips>()
            .and_then(|global| global.windows.get(&window.window_handle().window_id()))
            .is_some_and(|state| state.borrow().overlay.is_some());
        if self.owner.get().is_none() && !has_recorded_overlay {
            return self.overlay.clone().into_any_element();
        }
        let state = window_tooltips(window.window_handle().window_id(), cx);
        state.borrow_mut().overlay_seen_in_frame = false;
        let commit = deferred(CommitOverlayFrame).with_priority(TOOLTIP_COMMIT_PRIORITY);
        div()
            .child(self.overlay.clone())
            .child(commit)
            .into_any_element()
    }
}

impl RootPlugin for TooltipLayer {
    fn has_open_layers(&self, _: &App) -> bool {
        self.shown.get()
    }
}

fn layer(window: &Window, cx: &App) -> Option<Entity<TooltipLayer>> {
    window
        .root::<Root>()
        .flatten()?
        .read(cx)
        .plugin::<TooltipLayer>()
}

/// What one tooltip keeps between frames.
struct TooltipState {
    /// Tracked on the box around the trigger, so that focus arriving on the
    /// trigger inside it can be heard.
    focus: FocusHandle,
    /// Where the trigger was last laid out.
    trigger: Rc<Cell<Option<Bounds<Pixels>>>>,
    /// The side a tooltip held visible was last laid out on.
    side: Rc<Cell<SurfacePlacement>>,
    /// The side the bubble Base's overlay was last asked for was laid out
    /// on: kept when the bubble follows its trigger, so its arrow does not
    /// turn back for a frame.
    requested_side: Rc<Cell<SurfacePlacement>>,
    /// Whether the pointer is over the trigger.
    hovered: bool,
    /// Whether the keyboard focus arriving brought the tooltip up, and it
    /// has not been asked to go since.
    by_keyboard: bool,
    /// The tooltip as it was last built.
    bubble: Bubble,
    position: SurfacePlacement,
    show_delay: Option<Duration>,
    controlled: bool,
    held_visible: bool,
    owner_layer: usize,
    on_visible_change: Option<VisibleChangeHandler>,
    layer: Option<WeakEntity<TooltipLayer>>,
    _subscriptions: [Subscription; 3],
}

impl TooltipState {
    fn new(bubble: Bubble, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        let state = cx.weak_entity();
        let focus_in = window.on_focus_in(&focus, cx, {
            let state = state.clone();
            move |window, cx| {
                // Only the keyboard: a click focuses the trigger too, with
                // the pointer already on it.
                if let Some(state) = state.upgrade()
                    && window.last_input_was_keyboard()
                {
                    show(&state, Some(Duration::ZERO), window, cx);
                    state.update(cx, |state, _| state.by_keyboard = true);
                }
            }
        });
        let focus_out = window.on_focus_out(&focus, cx, move |_, window, cx| {
            if let Some(state) = state.upgrade() {
                let was_controlled_visible = {
                    let s = state.read(cx);
                    s.held_visible && s.on_visible_change.is_some()
                };
                if hide(&state, Hide::Now, window, cx) || was_controlled_visible {
                    // A focus-out delivered by the focus phase of a draw cannot
                    // schedule one; this refresh runs after that draw and paints
                    // the hidden bubble. It is one-shot.
                    window.defer(cx, |window, _| window.refresh());
                }
            }
        });
        // A trigger that goes away takes its tooltip with it.
        let owner = cx.entity_id();
        let window_handle: AnyWindowHandle = window.window_handle();
        let released = cx.on_release(move |this, cx| {
            if let Some(layer) = this.layer.as_ref().and_then(WeakEntity::upgrade) {
                layer.update(cx, |layer, cx| layer.dismiss(owner, cx));
            }
            let window_id = window_handle.window_id();
            if let Some(tracked) = cx
                .try_global::<ShownTooltips>()
                .and_then(|global| global.windows.get(&window_id))
                .cloned()
            {
                let needs_notify = {
                    let mut lock = tracked.borrow_mut();
                    lock.held.retain(|(id, _)| *id != owner);
                    !lock.observers.is_empty()
                        && !lock.notify_scheduled
                        && lock.snapshot() != lock.last_notified
                };
                if needs_notify {
                    tracked.borrow_mut().notify_scheduled = true;
                    cx.defer(move |cx| {
                        let _ = window_handle.update(cx, |_, window, cx| {
                            flush_shown_notifications(&tracked, window, cx);
                        });
                    });
                }
            }
        });
        Self {
            focus,
            trigger: Rc::default(),
            side: Rc::default(),
            requested_side: Rc::default(),
            hovered: false,
            by_keyboard: false,
            bubble,
            position: SurfacePlacement::default(),
            show_delay: None,
            controlled: false,
            held_visible: false,
            owner_layer: 0,
            on_visible_change: None,
            layer: None,
            _subscriptions: [focus_in, focus_out, released],
        }
    }
}

/// Asks for `state`'s tooltip: tells the caller, and unless the caller holds
/// the tooltip itself, asks Base's overlay to show it after `delay`, or after
/// the tooltip's own delay when there is none.
fn show(state: &Entity<TooltipState>, delay: Option<Duration>, window: &mut Window, cx: &mut App) {
    let (handler, controlled, owner_layer) = {
        let state = state.read(cx);
        (
            state.on_visible_change.clone(),
            state.controlled,
            state.owner_layer,
        )
    };
    if is_layer_blocked_by_modal(owner_layer, window, cx) {
        return;
    }
    if let Some(handler) = handler {
        handler(&true, window, cx);
    }
    if controlled {
        return;
    }
    let Some(layer) = layer(window, cx) else {
        return;
    };
    let side = Rc::new(Cell::new(state.read(cx).position));
    let Some(request) = request(state, delay, side.clone(), cx) else {
        return;
    };
    state.update(cx, |state, _| {
        state.requested_side = side;
        state.layer = Some(layer.downgrade());
    });
    let owner = state.entity_id();
    layer.update(cx, |layer, cx| {
        layer.show(owner, owner_layer, request, window, cx)
    });
}

/// What Base's overlay is asked to show for `state`: its bubble against
/// where its trigger was last laid out, drawn for `side`, after `delay` or
/// the tooltip's own delay. Nothing until the trigger has been laid out.
fn request(
    state: &Entity<TooltipState>,
    delay: Option<Duration>,
    side: Rc<Cell<SurfacePlacement>>,
    cx: &mut App,
) -> Option<TooltipRequest> {
    let this = state.read(cx);
    let trigger = this.trigger.get()?;
    let (position, gap) = (this.position, this.bubble.gap());
    let delay = delay.or(this.show_delay);
    // One view for as long as this request is shown: Base asks for it again
    // on every frame.
    let view: AnyView = cx
        .new(|_| BubbleView {
            state: state.downgrade(),
            trigger,
            side,
        })
        .into();
    let request = TooltipRequest::new(trigger, move |_, _| view.clone())
        .with_placement(placement(position))
        .with_offset(gap);
    Some(match delay {
        Some(delay) => request.with_show_delay(delay),
        None => request,
    })
}

/// Lays `state`'s tooltip out against where its trigger is now, if Base's
/// overlay is showing it: a window resized or a page scrolled under a
/// tooltip the keyboard brought up moves the trigger, and the bubble goes
/// with it.
fn follow(state: &Entity<TooltipState>, window: &mut Window, cx: &mut App) {
    let Some(layer) = state.read(cx).layer.as_ref().and_then(WeakEntity::upgrade) else {
        return;
    };
    let owner = state.entity_id();
    let owner_layer = state.read(cx).owner_layer;
    if is_layer_blocked_by_modal(owner_layer, window, cx) {
        layer.update(cx, |layer, cx| {
            layer.dismiss(owner, cx);
        });
        return;
    }
    let side = state.read(cx).requested_side.clone();
    let Some(request) = request(state, Some(Duration::ZERO), side, cx) else {
        return;
    };
    layer.update(cx, |layer, cx| layer.follow(owner, request, window, cx));
}

/// How a tooltip goes away.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Hide {
    /// After Base's grace period, in which another trigger can take over.
    Soon,
    /// At once.
    Now,
}

/// Asks for `state`'s tooltip to go. Says whether a tooltip that was showing
/// was hidden at once.
fn hide(state: &Entity<TooltipState>, how: Hide, window: &mut Window, cx: &mut App) -> bool {
    let (handler, controlled) = state.update(cx, |state, _| {
        state.by_keyboard = false;
        (state.on_visible_change.clone(), state.controlled)
    });
    if let Some(handler) = handler {
        handler(&false, window, cx);
    }
    if controlled {
        return false;
    }
    let Some(layer) = layer(window, cx) else {
        return false;
    };
    let owner = state.entity_id();
    layer.update(cx, |layer, cx| match how {
        Hide::Soon => {
            layer.leave(owner, window, cx);
            false
        }
        Hide::Now => layer.dismiss(owner, cx),
    })
}

impl RenderOnce for Tooltip {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let bubble = Bubble {
            text: self.text.clone(),
            appearance: self.appearance,
            arrow: self.arrow,
        };
        let state = window.use_keyed_state(self.id.clone(), cx, {
            let bubble = bubble.clone();
            |window, cx| TooltipState::new(bubble, window, cx)
        });
        let owner_layer = crate::layer::current();
        let physical = physical_placement(self.placement, cx);
        let (focus, trigger_bounds, side, taken_over) = state.update(cx, |state, _| {
            if state.position != physical {
                state.side.set(physical);
            }
            let taken_over = !state.controlled && self.visible.is_some();
            state.bubble = bubble.clone();
            state.position = physical;
            state.show_delay = self.show_delay;
            state.controlled = self.visible.is_some();
            state.held_visible = self.visible == Some(true);
            state.owner_layer = owner_layer;
            state.on_visible_change = self.on_visible_change.clone();
            (
                state.focus.clone(),
                state.trigger.clone(),
                state.side.clone(),
                taken_over,
            )
        });
        if taken_over {
            // The application has just taken the tooltip over: one the
            // pointer or the keyboard had brought up is no longer theirs to
            // keep up. A menu does this to its trigger's tooltip on opening.
            let owner = state.entity_id();
            window.defer(cx, move |window, cx| {
                if let Some(layer) = layer(window, cx) {
                    layer.update(cx, |layer, cx| {
                        layer.dismiss(owner, cx);
                    });
                }
            });
        }

        // A tooltip held visible is laid out here, against where the trigger
        // was in the frame before; until the trigger has been laid out once
        // there is no place to put it.
        let owner = state.entity_id();
        let held = (self.visible == Some(true))
            .then(|| trigger_bounds.get())
            .flatten()
            .map(|trigger| {
                crate::layer::defer_popup(
                    crate::layer::tooltip(),
                    TooltipPositioner::new(trigger)
                        .placement(placement(physical))
                        .offset(bubble.gap())
                        .child(bubble.render(trigger, side, BubbleSlot::Held(owner), cx)),
                    window,
                    cx,
                )
            });
        if held.is_some() {
            let tracked = window_tooltips(window.window_handle().window_id(), cx);
            window.with_global_id(
                (self.id.clone(), "fluent-tooltip-held").into(),
                |global_id, window| {
                    window.with_element_state(global_id, |existing: Option<HeldBoundsGuard>, _| {
                        let guard = match existing {
                            Some(guard) if guard.owner == owner => guard,
                            _ => HeldBoundsGuard {
                                owner,
                                window_tooltips: Rc::downgrade(&tracked),
                            },
                        };
                        ((), guard)
                    });
                },
            );
        } else {
            clear_held_bounds(owner, window, cx);
        }

        let trigger = self
            .trigger
            .map(|trigger| trigger(self.relationship, self.text));

        let trigger_bounds_for_press = trigger_bounds.clone();
        // The box is around the trigger, but it is its parent's to size and
        // may be wider than the trigger in it, so the pointer is over the
        // trigger where it is inside the trigger's own bounds.
        let over = {
            let (state, bounds) = (state.clone(), trigger_bounds.clone());
            move |inside: bool, window: &mut Window, cx: &mut App| {
                let inside = inside
                    && bounds
                        .get()
                        .is_some_and(|bounds| bounds.contains(&window.mouse_position()));
                let was = state.read(cx).hovered;
                if inside == was {
                    return;
                }
                state.update(cx, |state, _| state.hovered = inside);
                if inside {
                    show(&state, None, window, cx);
                } else {
                    hide(&state, Hide::Soon, window, cx);
                }
            }
        };

        self.trigger_limits
            .apply(
                div()
                    .on_children_prepainted({
                        let state = state.clone();
                        move |children, window, cx| {
                            // The trigger is the first child; a tooltip held visible
                            // is the second.
                            let bounds = children.first().copied();
                            let before = trigger_bounds.replace(bounds);
                            if before != bounds {
                                // What is laid out against the trigger follows it:
                                // a tooltip held visible on the next frame, and one
                                // Base's overlay shows once it is asked again,
                                // which is not for the middle of a frame.
                                if state.read(cx).controlled {
                                    window.request_animation_frame();
                                } else if before.is_some() {
                                    let state = state.clone();
                                    window.defer(cx, move |window, cx| follow(&state, window, cx));
                                }
                            }
                        }
                    })
                    .id(self.id)
                    .test_support()
                    // A row that does not stretch what is in it: the trigger keeps
                    // the size it has without a tooltip, while still letting a trigger
                    // with `min_w`, `max_w` or hidden overflow shrink as on its own.
                    .flex()
                    .items_start(),
                window,
                cx,
            )
            .key_context(KEY_CONTEXT)
            .track_focus(&focus)
            .on_action({
                let state = state.clone();
                move |_: &Dismiss, window, cx| {
                    // Escape is the tooltip's only while there is one to
                    // hide; otherwise it is whatever is around the trigger's.
                    if !hide(&state, Hide::Now, window, cx) {
                        cx.propagate();
                    }
                }
            })
            .on_hover({
                let over = over.clone();
                move |hovered, window, cx| over(*hovered, window, cx)
            })
            .on_mouse_move(move |_: &MouseMoveEvent, window, cx| over(true, window, cx))
            .on_mouse_down_out({
                let (state, bounds) = (state.clone(), trigger_bounds_for_press);
                move |_, window, cx| {
                    // A press that takes no focus leaves it on the trigger
                    // but takes its ring away: the tooltip the focus brought
                    // up would be about a control nothing shows is focused.
                    let on_trigger = bounds
                        .get()
                        .is_some_and(|bounds| bounds.contains(&window.mouse_position()));
                    if !on_trigger && state.read(cx).by_keyboard {
                        hide(&state, Hide::Now, window, cx);
                    }
                }
            })
            .children(trigger)
            .children(held)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::{TestAppContext, size, test::TestWindowExt as _};

    struct PlainView;

    impl Render for PlainView {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().size_full().child("plain")
        }
    }

    #[gpui_kit::test]
    fn window_without_tooltips_allocates_no_tracking_state(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let window = cx.open_window(size(px(320.), px(200.)), |window, cx| {
            let view = cx.new(|_| PlainView);
            Root::new(view, window, cx)
        });
        cx.update_window(window.into(), |_, window, cx| {
            window.render_frame(cx);
            window.render_frame(cx);
            assert!(Tooltip::shown_bounds(window, cx).is_empty());
            assert!(
                !cx.has_global::<ShownTooltips>(),
                "a window with no tooltips or observers must not allocate ShownTooltips state"
            );
        })
        .unwrap();
    }
}
