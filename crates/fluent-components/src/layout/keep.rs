//! Revealing the part of a scroll region that Tab or an access key moves focus
//! into.
//!
//! Remember where the key moved focus during dispatch. GPUI keeps the focused
//! element's bounds private, so if focus is still there on release, the
//! innermost marked part around the control records its bounds as the event
//! bubbles out. The nearest participating scroll region takes those bounds.
//!
//! Before an access key focuses a control that is out of view, [`Locate`] goes
//! the same way from the control, and the regions say how far they have to
//! scroll for it. The access keys do the scrolling: see `access_key.rs`.
//!
//! A part taller than its region does not say where the control in it is. The
//! window's access keys know that of the controls they focus. For Tab, Base's
//! controls tell the regions around them as the key goes down.

use std::any::TypeId;
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::panic::Location;
use std::rc::Rc;

use fluent_theme::ActiveFluentTheme as _;
use gpui_kit::base::{Scrollbar, ScrollbarAxis, ScrollbarHandle, StyledExt as _};
use gpui_kit::{
    Action, AnyElement, App, Bounds, DispatchPhase, Div, Element, ElementId, FocusHandle, Global,
    GlobalElementId, InspectorElementId, InteractiveElement, IntoElement, KeyUpEvent, LayoutId,
    Modifiers, ModifiersChangedEvent, MouseDownEvent, ParentElement as _, Pixels, Point,
    RenderOnce, ScrollHandle, Size, StyleRefinement, Styled, Subscription, WeakFocusHandle, Window,
    WindowId, div, point, px,
};

use crate::access_key::AccessKeys;
use crate::focus::snapped_stroke;

/// The origin during dispatch and the destination while the key is held.
enum Traversal {
    Pressed {
        origin: Option<WeakFocusHandle>,
        already_moved: bool,
        sightings: VecDeque<Sighting>,
    },
    Moved {
        target: WeakFocusHandle,
        shifted: bool,
        sightings: VecDeque<Sighting>,
    },
    /// An access key, which the platform names `key`, focused `target`, or a
    /// tab stop inside it.
    Reached {
        target: WeakFocusHandle,
        key: String,
    },
}

/// Where the window's access keys say what they focused, for the release of
/// the key to reveal.
#[derive(Clone, Default)]
pub(crate) struct Reach(Rc<Cell<Option<Traversal>>>);

impl Reach {
    /// An access key, which the platform names `key`, has focused `target`, or
    /// a tab stop inside it.
    pub(crate) fn reached(&self, target: &FocusHandle, key: &str) {
        self.0.set(Some(Traversal::Reached {
            target: target.downgrade(),
            key: key.to_owned(),
        }));
    }

    /// Nothing is to be revealed on release: the scrolling is done already.
    pub(crate) fn forget(&self) {
        self.0.set(None);
    }
}

fn plain_tab_modifiers(modifiers: Modifiers) -> bool {
    !modifiers.modified() || modifiers == Modifiers::shift()
}

fn on_modifiers_changed(traversal: &Cell<Option<Traversal>>, modifiers: Modifiers) {
    let (target, shifted, sightings) = match traversal.take() {
        Some(Traversal::Moved {
            target,
            shifted,
            sightings,
        }) => (target, shifted, sightings),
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
        traversal.set(Some(Traversal::Moved {
            target,
            shifted,
            sightings,
        }));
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
                && *held == key.key
            {
                return pressed.set(pending);
            }
            let plain = key.key == "tab" && plain_tab_modifiers(key.modifiers);
            pressed.set(plain.then(|| {
                let origin = window.focused(cx).map(|h| h.downgrade());
                // A held Tab can repeat at the only stop. Keep the earlier
                // move only while the same destination still has focus.
                let (already_moved, sightings) = match pending {
                    Some(Traversal::Moved {
                        target, sightings, ..
                    }) if origin.as_ref() == Some(&target) => (true, sightings),
                    _ => (false, VecDeque::new()),
                };
                Traversal::Pressed {
                    origin,
                    already_moved,
                    sightings,
                }
            }));
        });
        let after = cx.observe_keystrokes(move |event, window, cx| {
            if window.window_handle() == id
                && event.keystroke.key == "tab"
                && let Some(Traversal::Pressed {
                    origin,
                    already_moved,
                    sightings,
                }) = resolved.take()
                && let Some(target) = window.focused(cx)
                && let has_moved = origin.is_none_or(|handle| handle != target)
                && (already_moved || has_moved)
            {
                let dest = target.downgrade();
                let sightings = if has_moved {
                    // Base tells where the new control is in a deferred callback
                    // queued during interceptors; this one runs right after it
                    // and moves what Lookout heard onto this window's traversal.
                    SIGHTINGS.take();
                    let collect = CollectSightings::begin();
                    let saved = resolved.clone();
                    let expected = dest.clone();
                    cx.defer(move |_| {
                        let heard = SIGHTINGS.take();
                        drop(collect);
                        if let Some(mut traversal) = saved.take() {
                            if let Traversal::Moved {
                                target, sightings, ..
                            } = &mut traversal
                                && *target == expected
                            {
                                *sightings = heard;
                            }
                            saved.set(Some(traversal));
                        }
                    });
                    VecDeque::new()
                } else {
                    sightings
                };
                resolved.set(Some(Traversal::Moved {
                    target: dest,
                    shifted: event.keystroke.modifiers.shift,
                    sightings,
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
        let access_keys = self.access_keys.clone();
        window.on_key_event(move |event: &KeyUpEvent, phase, window, cx| {
            match phase {
                DispatchPhase::Capture => {
                    let pending = key_traversal.take();
                    let modifiers = event.keystroke.modifiers;
                    let mut place = None;
                    let mut sightings = VecDeque::new();
                    let moved = match pending {
                        Some(Traversal::Reached { target, .. }) => {
                            target.upgrade().is_some_and(|target| {
                                place = access_keys.place_of(&target);
                                target.contains_focused(window, cx)
                            })
                        }
                        Some(Traversal::Moved {
                            target,
                            shifted,
                            sightings: saved,
                        }) if is_tab(event) => {
                            let ok = (!modifiers.modified()
                                || (shifted && modifiers == Modifiers::shift()))
                                && window.focused(cx).is_some_and(|h| h == target);
                            if ok {
                                sightings = saved;
                            }
                            ok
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
                            control: place.map(|(bounds, _)| bounds),
                            clip: place.map(|(_, clip)| clip),
                            sightings,
                            ..Arrival::default()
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

/// Scratch space for the release, or the [`Locate`], currently bubbling out of
/// a control.
#[derive(Default)]
struct Arrival {
    window: Option<WindowId>,
    part: Option<Bounds<Pixels>>,
    /// The control that got focus, where an access key focused it.
    control: Option<Bounds<Pixels>>,
    /// Where it is for the regions around it, where Tab did.
    sightings: VecDeque<Sighting>,
    /// What cuts the control off.
    clip: Option<Bounds<Pixels>>,
    /// Whether `control` is to be shown itself, whatever part focus is in: it
    /// is a label, and focus is in what it names.
    alone: bool,
    /// The regions that have to scroll for it, and where to.
    way: Way,
}

/// Scroll regions and the offsets that bring a control into view.
pub(crate) type Way = Vec<(ScrollHandle, Point<Pixels>)>;

impl Global for Arrival {}

impl Arrival {
    /// The offset at which `scroll` shows the innermost part heard so far, or
    /// the control itself where that part is taller than the region or there
    /// is none. Leaves room for a focus ring of width `ring` around it.
    fn offset_in(&mut self, scroll: &ScrollHandle, ring: Pixels) -> Option<Point<Pixels>> {
        let sighting = self.sightings.pop_front();
        let part = self.part.take().filter(|_| !self.alone);
        let (region, from) = (scroll.bounds(), scroll.offset());
        if self.is_over(region) || matches!(sighting, Some(Sighting::Elsewhere)) {
            return Some(from);
        }
        let fits = part.is_some_and(|part| part.size.height <= region.size.height);
        let to = if let Some(part) = part.filter(|_| fits) {
            offset_to(scroll, part, ring)
        } else if let Some(control) = self.control {
            offset_to(scroll, control, ring)
        } else {
            let part = part?;
            match sighting {
                None => offset_to(scroll, part, ring),
                // Base puts the control flush with the edge it comes from.
                Some(Sighting::At(offset)) => {
                    let ring = if offset.y > from.y { ring } else { -ring };
                    point(from.x, clamped(scroll, offset.y + ring))
                }
                Some(Sighting::InView | Sighting::Elsewhere) => from,
            }
        };
        if let Some(control) = &mut self.control {
            // What a region around this one can see of it.
            control.origin += to - from;
            *control = control.intersect(&region);
        }
        Some(to)
    }

    /// Whether the control is in a popup over `region`. It keeps the regions
    /// around its trigger, and they do not cut it off.
    fn is_over(&self, region: Bounds<Pixels>) -> bool {
        self.clip
            .is_some_and(|clip| !clip.is_empty() && clip.intersect(&region) != clip)
    }
}

/// Asks the marked parts and the scroll regions around a control how to bring
/// it into view. Private to the dispatch tree: nothing binds it, and every
/// listener passes it on.
#[derive(Clone, Debug, PartialEq, Eq, Action)]
#[action(namespace = fluent_layout, no_json, no_register)]
struct Locate;

/// The way to the control at `bounds` that has `focus` and is cut off by
/// `clip`: none where no scroll region around it would move, as for a control
/// that something else hides. `alone` is for the label of the control that
/// has `focus`, at `bounds`. Nothing is scrolled.
pub(crate) fn way_to(
    focus: &FocusHandle,
    bounds: Bounds<Pixels>,
    clip: Bounds<Pixels>,
    alone: bool,
    window: &mut Window,
    cx: &mut App,
) -> Way {
    // The regions scroll up and down only.
    if bounds.left() >= clip.right() || bounds.right() <= clip.left() {
        return Way::new();
    }
    *cx.default_global::<Arrival>() = Arrival {
        window: Some(window.window_handle().window_id()),
        control: Some(bounds),
        clip: Some(clip),
        alone,
        ..Arrival::default()
    };
    focus.dispatch_action(&Locate, window, cx);
    std::mem::take(cx.global_mut::<Arrival>()).way
}

/// Notes how far `scroll` has to go for the control being located.
fn locate(scroll: &ScrollHandle, window: &Window, cx: &mut App) {
    let ring = ring_width(window, cx);
    let Some(arrival) = arrival(window, cx) else {
        return;
    };
    if arrival.is_over(scroll.bounds()) {
        return;
    }
    let from = scroll.offset();
    if let Some(to) = arrival.offset_in(scroll, ring)
        && to != from
    {
        arrival.way.push((scroll.clone(), to));
    }
}

/// Where a scroll region has the control that Tab focused.
#[derive(Clone, Copy)]
enum Sighting {
    /// Not in the region: in a popup over it.
    Elsewhere,
    InView,
    /// In view once the region is scrolled to this offset.
    At(Point<Pixels>),
}

thread_local! {
    /// What the regions around the control that Tab focused are being told
    /// right now, the innermost first. Base tells them through [`Lookout`],
    /// which has no `App` at hand; a deferred callback queued right after
    /// Base's moves them onto the window's [`Traversal`] immediately, so
    /// nothing stays here across events, windows or applications.
    static SIGHTINGS: RefCell<VecDeque<Sighting>> = const { RefCell::new(VecDeque::new()) };
    /// How many deferred Tab focus reveals are currently collecting into
    /// [`SIGHTINGS`]. Other navigation keys do not grow it.
    static COLLECTING: Cell<usize> = const { Cell::new(0) };
}

/// Keeps [`COLLECTING`] balanced even if the application drops before the
/// deferred callback runs.
struct CollectSightings;

impl CollectSightings {
    fn begin() -> Self {
        COLLECTING.set(COLLECTING.get() + 1);
        Self
    }
}

impl Drop for CollectSightings {
    fn drop(&mut self) {
        let left = COLLECTING.get().saturating_sub(1);
        COLLECTING.set(left);
        if left == 0 {
            SIGHTINGS.take();
        }
    }
}

/// Stands in for a region's [`ScrollHandle`] when Base has it show the control
/// that Tab focused. It only notes the offset: the region scrolls on release,
/// and to the whole part where that fits.
struct Lookout(ScrollHandle);

impl Lookout {
    fn note(&self, sighting: Sighting) {
        if COLLECTING.get() == 0 {
            return;
        }
        SIGHTINGS.with_borrow_mut(|sightings| {
            if let Some(last) = sightings.back_mut() {
                *last = sighting;
            }
        });
    }
}

impl ScrollbarHandle for Lookout {
    // Base asks for this first, and goes on only if the control is in it.
    fn viewport_bounds(&self) -> Bounds<Pixels> {
        if COLLECTING.get() > 0 {
            SIGHTINGS.with_borrow_mut(|sightings| sightings.push_back(Sighting::Elsewhere));
        }
        self.0.viewport_bounds()
    }

    fn offset(&self) -> Point<Pixels> {
        self.note(Sighting::InView);
        self.0.offset()
    }

    fn set_offset(&self, offset: Point<Pixels>) {
        self.note(Sighting::At(offset));
    }

    fn content_size(&self) -> Size<Pixels> {
        self.0.content_size()
    }
}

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

/// Marks a direct child of a dialog or drawer body, or of a scroll area. Reuse its layout so a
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
        window.on_action(TypeId::of::<Locate>(), move |_, phase, window, cx| {
            if phase == DispatchPhase::Bubble {
                cx.propagate();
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
    let (seen, located) = (place.clone(), place.clone());
    div.on_children_prepainted(move |children, _, _| seen.set(children.first().copied()))
        .on_action(move |_: &Locate, window, cx| {
            cx.propagate();
            if let Some(bounds) = located.get() {
                arrive(bounds, window, cx);
            }
        })
        .on_key_up(move |_, window, cx| {
            if let Some(bounds) = place.get() {
                arrive(bounds, window, cx);
            }
        })
}

/// Scrolls `region` vertically on release of Tab, Shift+Tab or a control's
/// access key to show the innermost marked part that contains focus, and the
/// focus ring around it where the region has room. A part already in view with
/// its ring stays put. In a part taller than the viewport, the control
/// itself comes into view, or the part's top where Tab focuses an element that
/// is not one of Base's controls. One that is in view there already stays put,
/// also where the edge cuts its ring off. An access key scrolls to a control
/// that is out of view altogether as it goes down, before it does anything.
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
    let lookout = Rc::new(Lookout(scroll.clone()));
    let (scroll, located) = (scroll.clone(), scroll.clone());
    Scrollbar::bind_scroll_parent(region, lookout, ScrollbarAxis::Vertical)
        .on_action(move |_: &Locate, window, cx| {
            cx.propagate();
            locate(&located, window, cx);
        })
        .on_key_up(move |_, window, cx| {
            let ring = ring_width(window, cx);
            if let Some(to) =
                arrival(window, cx).and_then(|arrival| arrival.offset_in(&scroll, ring))
                && to != scroll.offset()
            {
                scroll.set_offset(to);
                window.refresh();
            }
        })
}

/// How far a control's focus ring reaches past its box.
fn ring_width(window: &Window, cx: &App) -> Pixels {
    snapped_stroke(window, cx.fluent().stroke.thick)
}

/// The offset at which `scroll` shows all of `part` and a `ring` around it, or
/// the part's top where it is taller than the region. The present offset if
/// both are in view already. A region too low for the whole ring shows as much
/// of it above the part as below.
fn offset_to(scroll: &ScrollHandle, part: Bounds<Pixels>, ring: Pixels) -> Point<Pixels> {
    let (region, offset) = (scroll.bounds(), scroll.offset());
    let spare = region.size.height - part.size.height;
    let ring = ring.min(spare / 2.).max(px(0.));
    let below = part.bottom() + ring - region.bottom();
    let above = region.top() - (part.top() - ring);
    let shift = if above > px(0.) || spare < px(0.) {
        above
    } else if below > px(0.) {
        -below
    } else {
        return offset;
    };
    point(offset.x, clamped(scroll, offset.y + shift))
}

/// The vertical offset nearest to `y` that `scroll` can have.
fn clamped(scroll: &ScrollHandle, y: Pixels) -> Pixels {
    y.clamp(-scroll.max_offset().y, px(0.))
}

/// Marks a part of a scroll region for [`reveal_tab_focus`].
///
/// When a group is taller than the viewport, mark each row so the region
/// can show the whole row containing focus. Each [`Grid`](super::Grid) cell is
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
