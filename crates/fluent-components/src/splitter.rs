//! Splitter: two panes side by side, or one above the other, with a line
//! between them that is dragged, or moved with the arrow keys, to share the
//! room differently.
//!
//! For two views of a document, or a list beside its detail, without a dock.
//! The panes, the drag and the sizes are Base's resizable panel group
//! ([`gpui_kit::base::ResizablePanelGroup`]): its band, 9px wide and centred
//! on the line, takes the pointer and gives the resize cursor. This file adds
//! Fluent's line, which is the Dock's divider (a stroke-2 hairline, darker
//! under the pointer and in the brand stroke while it is held), and the
//! keyboard: the line is a tab stop, a splitter to assistive technology, and
//! the arrow keys move it.
//!
//! The sizes are kept between frames under the splitter's id. The splitter
//! tells the application the start pane's size after each move, through
//! [`on_resize`](Splitter::on_resize), and its share of the splitter through
//! [`on_resize_fraction`](Splitter::on_resize_fraction); keeping either is the
//! application's.

use std::rc::Rc;

use fluent_theme::ActiveFluentTheme as _;
use gpui_kit::base::{
    LayoutDirection, ResizableState, ResizeHandleContext, ResizeHandleState, StyledExt as _,
    TestSupportExt as _, resizable_panel,
};
use gpui_kit::{
    AnyElement, App, Axis, ElementId, Entity, FocusHandle, InteractiveElement as _, IntoElement,
    KeyDownEvent, ParentElement as _, Pixels, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, StyleRefinement, Styled, Window, accesskit, div,
    prelude::FluentBuilder as _, px, relative,
};

use crate::focus::{is_focus_visible, outline};

/// The element ids of a splitter's parts, below the splitter's own id.
///
/// With `test-support` each part is observed under its id, so a UI test can
/// find the box the part was laid out at.
pub mod part {
    /// The start pane: the left one, or the top one of a vertical splitter.
    pub const START: &str = "start";
    /// The end pane: the right one, or the bottom one.
    pub const END: &str = "end";
    /// Base's band around the line, which takes the pointer. It is
    /// observed under this id below the start pane's `"resizable-panel"`
    /// siblings; find it with `find_all`.
    pub const BAND: (&str, usize) = ("resizable-handle", 0);
    /// The painted line, which is also the tab stop.
    pub const LINE: &str = "line";
    /// The keyboard focus ring around the line. Laid out only while it shows.
    pub const FOCUS_INDICATOR: &str = "focus-indicator";
}

/// What a screen reader calls a splitter that is given no name of its own.
const DEFAULT_LABEL: &str = "Resize";
/// Base's default minimum pane size, used when [`Splitter::min_size`] is unset.
const DEFAULT_MIN_SIZE: Pixels = px(100.);

type ResizeHandler = Rc<dyn Fn(&Pixels, &mut Window, &mut App)>;
type FractionHandler = Rc<dyn Fn(&f32, &mut Window, &mut App)>;

/// The start pane's size as the caller gave it.
#[derive(Clone, Copy, PartialEq)]
enum StartSize {
    Pixels(Pixels),
    Fraction(f32),
}

/// A Fluent splitter: a start and an end pane, and the line between them.
///
/// Panes sit side by side by default; [`vertical`](Self::vertical) puts the
/// start pane above the end one. Give the splitter the room it is to share:
/// it fills its parent.
///
/// ```ignore
/// Splitter::new("views")
///     .start(left_view)
///     .end(right_view)
///     .start_size(px(320.))
///     .accessibility_label("Resize the two views")
///     .on_resize(cx.listener(|this, width: &Pixels, _, cx| {
///         this.left_width = *width;
///         cx.notify();
///     }))
/// ```
#[derive(IntoElement)]
#[must_use]
pub struct Splitter {
    focus_handle: Option<FocusHandle>,
    id: ElementId,
    axis: Axis,
    start: Option<AnyElement>,
    end: Option<AnyElement>,
    start_size: Option<StartSize>,
    min_size: Option<Pixels>,
    accessibility_label: Option<SharedString>,
    on_resize: Option<ResizeHandler>,
    on_resize_fraction: Option<FractionHandler>,
    style: StyleRefinement,
}

impl Splitter {
    /// A splitter with two empty panes side by side.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            focus_handle: None,
            id: id.into(),
            axis: Axis::Horizontal,
            start: None,
            end: None,
            start_size: None,
            min_size: None,
            accessibility_label: None,
            on_resize: None,
            on_resize_fraction: None,
            style: StyleRefinement::default(),
        }
    }

    /// Uses a caller-owned handle for the divider between the panes.
    pub fn track_focus(mut self, handle: &FocusHandle) -> Self {
        self.focus_handle = Some(handle.clone());
        self
    }

    /// What the start pane shows: the left one, or the top one.
    pub fn start(mut self, content: impl IntoElement) -> Self {
        self.start = Some(content.into_any_element());
        self
    }

    /// What the end pane shows: the right one, or the bottom one.
    pub fn end(mut self, content: impl IntoElement) -> Self {
        self.end = Some(content.into_any_element());
        self
    }

    /// Which way the panes are laid out: `Horizontal`, side by side with an
    /// upright line, or `Vertical`, one above the other with a level line.
    pub fn axis(mut self, axis: Axis) -> Self {
        self.axis = axis;
        self
    }

    /// Puts the start pane above the end one.
    pub fn vertical(self) -> Self {
        self.axis(Axis::Vertical)
    }

    /// Whether the start pane is above the end one.
    pub fn is_vertical(&self) -> bool {
        self.axis == Axis::Vertical
    }

    /// How wide (or tall) the start pane is. Without it the panes share the
    /// room equally; changing it on a later render resizes the start pane.
    ///
    /// When the splitter's room changes, both panes grow or shrink in
    /// proportion. Of this and [`start_fraction`](Self::start_fraction), the
    /// one called last counts.
    pub fn start_size(mut self, size: Pixels) -> Self {
        self.start_size = Some(StartSize::Pixels(size));
        self
    }

    /// The start pane's share of the splitter's width (or height), from 0 to
    /// 1; changing it on a later render resizes the start pane. One saved
    /// number then fits a window of any size.
    ///
    /// The splitter holds on to this share, or the one the user moved the line
    /// to since: a room too small for it gives each pane its
    /// [least size](Self::min_size), and a larger one brings the share back.
    /// A number below 0 counts as 0 and one above 1 as 1; NaN is ignored. Of
    /// this and [`start_size`](Self::start_size), the one called last counts.
    pub fn start_fraction(mut self, fraction: f32) -> Self {
        if !fraction.is_nan() {
            self.start_size = Some(StartSize::Fraction(fraction.clamp(0., 1.)));
        }
        self
    }

    /// The least either pane may be made: 100px unless set, clamped to at most
    /// half the splitter's size along its axis.
    pub fn min_size(mut self, size: Pixels) -> Self {
        self.min_size = Some(size);
        self
    }

    /// Names the line for assistive technology, in place of "Resize".
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// Called with the start pane's size after each change: at the end of a
    /// drag, at each arrow key, and when the splitter's container resizes.
    pub fn on_resize(mut self, handler: impl Fn(&Pixels, &mut Window, &mut App) + 'static) -> Self {
        self.on_resize = Some(Rc::new(handler));
        self
    }

    /// Called with the start pane's share of the splitter, from 0 to 1, when
    /// the user moves the line: at the end of a drag and at each key that
    /// moves it.
    ///
    /// A resized container does not call it, so a small window never replaces
    /// the share the user chose. Save this number and give it back to
    /// [`start_fraction`](Self::start_fraction).
    pub fn on_resize_fraction(
        mut self,
        handler: impl Fn(&f32, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_resize_fraction = Some(Rc::new(handler));
        self
    }
}

impl Styled for Splitter {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// Everything the line's drawing needs, shared with Base's renderer seam.
struct Line {
    axis: Axis,
    state: Entity<ResizableState>,
    focus: FocusHandle,
    label: SharedString,
    on_resize: Option<ResizeHandler>,
    on_resize_fraction: Option<FractionHandler>,
    sync: Entity<SyncState>,
}

impl Line {
    /// Whether a horizontal splitter's start pane sits on the right edge.
    fn is_rtl(&self, cx: &App) -> bool {
        self.axis == Axis::Horizontal && LayoutDirection::global(cx).is_rtl()
    }

    /// The panel index that holds the start pane (`0` in LTR or vertical, `1`
    /// in horizontal RTL where the end pane sits on the left).
    fn start_index(rtl: bool) -> usize {
        usize::from(rtl)
    }

    /// The start pane's size, from the last frame.
    fn start_size(state: &Entity<ResizableState>, start_ix: usize, cx: &App) -> Pixels {
        state
            .read(cx)
            .sizes()
            .get(start_ix)
            .copied()
            .unwrap_or_default()
    }

    /// Moves the line for a key, if the key moves it: the arrows along the
    /// axis by spacingHorizontalL, Home and End as far as it goes.
    fn key_down(&self, event: &KeyDownEvent, window: &mut Window, cx: &mut App) {
        let step = cx.fluent().spacing.horizontal.l;
        let rtl = self.is_rtl(cx);
        let start_ix = Self::start_index(rtl);
        let current = Self::start_size(&self.state, start_ix, cx);
        let total = self.state.read(cx).container_size();
        let target = match (self.axis, event.keystroke.key.as_str()) {
            (Axis::Horizontal, "left") if rtl => current + step,
            (Axis::Horizontal, "right") if rtl => current - step,
            (Axis::Horizontal, "left") | (Axis::Vertical, "up") => current - step,
            (Axis::Horizontal, "right") | (Axis::Vertical, "down") => current + step,
            (_, "home") => px(0.),
            (_, "end") => total,
            _ => return,
        };
        cx.stop_propagation();
        self.state.update(cx, |state, cx| {
            state.resize_panel(start_ix, target, window, cx)
        });
        if let Some(handler) = &self.on_resize {
            let size = Self::start_size(&self.state, start_ix, cx);
            handler(&size, window, cx);
        }
        // A key that could not move the line leaves the share alone: in a
        // small window the line sits at a least size, not where it was asked.
        if Self::start_size(&self.state, start_ix, cx) != current {
            user_moved(
                &self.state,
                start_ix,
                current,
                &self.sync,
                self.on_resize_fraction.as_ref(),
                window,
                cx,
            );
        }
    }

    /// The painted line, filling the one-pixel box Base gives it: the Dock's
    /// divider, and the splitter's tab stop.
    fn render(
        self: &Rc<Self>,
        handle: &ResizeHandleContext,
        window: &Window,
        cx: &App,
    ) -> AnyElement {
        let theme = cx.fluent();
        let colors = &theme.colors;
        let handle_state = handle.state();
        let color = match handle_state {
            ResizeHandleState::Idle => colors.neutral_stroke_2,
            ResizeHandleState::Hovered => colors.neutral_stroke_1_hover,
            ResizeHandleState::Pressed | ResizeHandleState::Dragging => {
                colors.compound_brand_stroke
            }
        };
        let show_grip = !matches!(handle_state, ResizeHandleState::Idle);
        let state = self.state.read(cx);
        let total = state.container_size();
        let start = Self::start_size(&self.state, Self::start_index(self.is_rtl(cx)), cx);
        // A splitter's value is where the line is, in percent of the room.
        let percent = if total > px(0.) {
            (f64::from(start / total) * 100.).round()
        } else {
            0.
        };
        let focus_visible = is_focus_visible(&self.focus, window);
        let axis = self.axis;
        let grip = show_grip.then(|| {
            let (width, height) = match axis {
                Axis::Horizontal => (theme.stroke.thicker, theme.spacing.vertical.xxl),
                Axis::Vertical => (theme.spacing.horizontal.xxl, theme.stroke.thicker),
            };
            div()
                .flex_none()
                .w(width)
                .h(height)
                .rounded(theme.radius.circular)
                .bg(color)
        });
        let focus_ring = focus_visible.then(|| {
            let ring = outline(
                window,
                px(0.),
                theme.stroke.thick,
                colors.stroke_focus_2,
                theme.radius.small,
            )
            .id(part::FOCUS_INDICATOR)
            .test_support();
            // Keep the focus ring flush with the splitter's ends so it never
            // protrudes into adjacent toolbars or gets clipped by a parent.
            match axis {
                Axis::Horizontal => ring.top_0().bottom_0(),
                Axis::Vertical => ring.left_0().right_0(),
            }
        });
        let line = self.clone();
        let line_element = div()
            .id(part::LINE)
            .test_support()
            .map(crate::row::block_row_keys)
            .track_focus(&self.focus)
            .role(Role::Splitter)
            .aria_label(self.label.clone())
            // The line runs across the axis the panes are laid out along.
            .aria_orientation(match axis {
                Axis::Horizontal => accesskit::Orientation::Vertical,
                Axis::Vertical => accesskit::Orientation::Horizontal,
            })
            .aria_numeric_value(percent)
            .aria_min_numeric_value(0.)
            .aria_max_numeric_value(100.)
            .on_key_down(move |event, window, cx| line.key_down(event, window, cx));
        #[cfg(feature = "dialog")]
        let line_element =
            line_element.on_key_down(crate::dialog::yield_default_action_for(self.focus.clone()));
        line_element
            .relative()
            .flex()
            .items_center()
            .justify_center()
            .flex_none()
            .size_full()
            .bg(color)
            .children(grip)
            .children(focus_ring)
            .into_any_element()
    }
}

/// Where the line goes for a share of `total`, with both panes at least `min`.
fn share_of(share: f32, total: Pixels, min: Pixels) -> Pixels {
    let min = min.min(total / 2.);
    (total * share).max(min).min(total - min)
}

/// The least size of a pane in a splitter of `total`: what was asked for, and
/// at most half, once there is a length to halve.
fn least(asked: Pixels, total: Pixels) -> Pixels {
    if total > px(0.) {
        asked.min(total / 2.)
    } else {
        asked
    }
}

/// Records where the user left the line, and reports it as a share. `from` is
/// where it was before: a move that did not move it reports nothing.
fn user_moved(
    state: &Entity<ResizableState>,
    start_ix: usize,
    from: Pixels,
    sync: &Entity<SyncState>,
    handler: Option<&FractionHandler>,
    window: &mut Window,
    cx: &mut App,
) {
    let total = state.read(cx).container_size();
    let size = Line::start_size(state, start_ix, cx);
    if total <= px(0.) || (size - from).abs() <= px(0.5) {
        return;
    }
    let share = (size / total).clamp(0., 1.);
    sync.update(cx, |sync, _| {
        sync.rest = size;
        sync.pending = None;
        if sync.share.is_some() {
            sync.share = Some(share);
        }
    });
    if let Some(handler) = handler {
        handler(&share, window, cx);
    }
}

/// Puts the line where it is wanted, once the frame has been laid out and the
/// panes' sizes and limits are current. Moving it during render would work
/// from the frame before, under the old limits, length and axis.
///
/// `limit` is the least pane size the frame was laid out with, `asked` the one
/// the caller asked for.
fn reconcile(
    state: &Entity<ResizableState>,
    start_ix: usize,
    (asked, limit): (Pixels, Pixels),
    sync: &Entity<SyncState>,
    on_resize: Option<&ResizeHandler>,
    window: &mut Window,
    cx: &mut App,
) {
    let total = state.read(cx).container_size();
    // With no room there is nothing to measure against: what is wanted waits.
    if total <= px(0.) || state.read(cx).is_resizing() {
        return;
    }
    // The length changed while the frame was laid out, and the panes' limit
    // with it. One more frame lays them out with the right one.
    if least(asked, total) != limit {
        state.update(cx, |_, cx| cx.notify());
        return;
    }
    let (share, pending) = sync.update(cx, |sync, _| (sync.share, sync.pending.take()));
    let target = share.map(|share| share_of(share, total, asked)).or(pending);
    if let Some(target) = target
        && (Line::start_size(state, start_ix, cx) - target).abs() > px(0.5)
    {
        state.update(cx, |state, cx| {
            state.resize_panel(start_ix, target, window, cx)
        });
    }
    let size = Line::start_size(state, start_ix, cx);
    // A splitter sized by share reports a resized container from here, so
    // that the size it reports is the one on screen.
    let resized = sync.update(cx, |sync, _| {
        sync.rest = size;
        if share.is_none() || sync.last_container_size == total {
            return false;
        }
        std::mem::replace(&mut sync.last_container_size, total) > px(0.)
    });
    if resized && let Some(handler) = on_resize {
        handler(&size, window, cx);
    }
}

/// Tracks the caller's start size, container size, and layout direction across frames.
struct SyncState {
    last_start_size: Option<StartSize>,
    /// The share to hold the start pane at, when the caller sizes by share.
    share: Option<f32>,
    /// A new pixel size from the caller, until it has been applied to a
    /// splitter with room.
    pending: Option<Pixels>,
    /// The start pane's size at rest, which a drag is measured from.
    rest: Pixels,
    last_container_size: Pixels,
    last_rtl: bool,
}

impl RenderOnce for Splitter {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let rtl = self.axis == Axis::Horizontal && LayoutDirection::global(cx).is_rtl();
        let start_ix = Line::start_index(rtl);
        let state = window
            .use_keyed_state((self.id.clone(), "sizes"), cx, |_, _| {
                ResizableState::default()
            })
            .clone();
        let initial_start = self.start_size;
        let asked_min = self.min_size.unwrap_or(DEFAULT_MIN_SIZE).max(px(0.));
        let share_of_start = |start: Option<StartSize>| match start {
            Some(StartSize::Fraction(share)) => Some(share),
            _ => None,
        };
        let sync = window.use_keyed_state((self.id.clone(), "sync"), cx, |_, _| SyncState {
            last_start_size: initial_start,
            share: share_of_start(initial_start),
            pending: None,
            rest: px(0.),
            last_container_size: px(0.),
            last_rtl: rtl,
        });
        let container = state.read(cx).container_size();
        // When direction switches at runtime, the physical child order flips
        // (`[start, end]` <-> `[end, start]`), so move the logical start pane's
        // current size to its new physical index instead of resetting sizes.
        let prev_rtl = sync.update(cx, |sync, _| {
            let prev = sync.last_rtl;
            sync.last_rtl = rtl;
            prev
        });
        if prev_rtl != rtl && container > px(0.) {
            let old_start_ix = Line::start_index(prev_rtl);
            let preserved = Line::start_size(&state, old_start_ix, cx);
            if preserved > px(0.) {
                state.update(cx, |state, cx| {
                    state.resize_panel(start_ix, preserved, window, cx)
                });
            }
        }
        // When the start size changes on a later rebuild, move the start pane
        // to match so `on_resize` -> store -> `start_size` and programmatic
        // updates round-trip cleanly.
        let (changed_start, share) = sync.update(cx, |sync, _| {
            let changed = if sync.last_start_size != self.start_size {
                sync.last_start_size = self.start_size;
                sync.share = share_of_start(self.start_size);
                sync.pending = match self.start_size {
                    Some(StartSize::Pixels(size)) => Some(size),
                    _ => None,
                };
                sync.pending
            } else {
                None
            };
            (changed, sync.share)
        });
        if let Some(target) = changed_start
            && container > px(0.)
        {
            let current = Line::start_size(&state, start_ix, cx);
            if (current - target).abs() > px(0.5) {
                state.update(cx, |state, cx| {
                    state.resize_panel(start_ix, target, window, cx)
                });
            }
        }
        // A share is held by moving the line whenever the pane is elsewhere:
        // after a new share from the caller, and after a resize, where Base
        // keeps the proportion of panes that a least size had clamped.
        if let Some(share) = share
            && container > px(0.)
            && !state.read(cx).is_resizing()
        {
            let target = share_of(share, container, asked_min);
            let current = Line::start_size(&state, start_ix, cx);
            if (current - target).abs() > px(0.5) {
                state.update(cx, |state, cx| {
                    state.resize_panel(start_ix, target, window, cx)
                });
            }
        }
        // When the container resizes after initial layout, Base rescales the
        // panes proportionally and schedules a settling frame. Report the
        // updated start size to `on_resize`, deferred past render.
        // A splitter sized by share reports it from `reconcile` instead.
        let container_resized = sync.update(cx, |sync, _| {
            let prev = sync.last_container_size;
            if share.is_none() && container > px(0.) && container != prev {
                sync.last_container_size = container;
                prev > px(0.)
            } else {
                false
            }
        });
        if container_resized && let Some(handler) = self.on_resize.clone() {
            let size = Line::start_size(&state, start_ix, cx);
            window.defer(cx, move |window, cx| handler(&size, window, cx));
        }

        let focus = self
            .focus_handle
            .unwrap_or_else(|| {
                window
                    .use_keyed_state((self.id.clone(), "line"), cx, |_, cx| cx.focus_handle())
                    .read(cx)
                    .clone()
            })
            .tab_stop(true);
        let line = Rc::new(Line {
            axis: self.axis,
            state: state.clone(),
            focus,
            label: self
                .accessibility_label
                .unwrap_or_else(|| DEFAULT_LABEL.into()),
            on_resize: self.on_resize.clone(),
            on_resize_fraction: self.on_resize_fraction.clone(),
            sync: sync.clone(),
        });

        let min = least(asked_min, container);
        window.defer(cx, {
            let (state, sync) = (state.clone(), sync.clone());
            let on_resize = self.on_resize.clone();
            move |window, cx| {
                reconcile(
                    &state,
                    start_ix,
                    (asked_min, min),
                    &sync,
                    on_resize.as_ref(),
                    window,
                    cx,
                );
            }
        });
        let range = |panel: gpui_kit::base::ResizablePanel| panel.size_range(min..Pixels::MAX);
        let pane = |id: &'static str, content: Option<AnyElement>| {
            div()
                .id(id)
                .test_support()
                .size_full()
                .overflow_hidden()
                .children(content)
        };
        // Before the first layout there is no width to take a share of, so
        // flex divides the room: the first frame already has the right panes.
        let unmeasured = share.filter(|_| container <= px(0.));
        let grow = |panel: gpui_kit::base::ResizablePanel, grow: Option<f32>| {
            panel.when_some(grow, |panel, grow| {
                panel.flex_basis(relative(0.)).flex_grow(grow)
            })
        };
        let start = grow(range(resizable_panel()), unmeasured)
            .when_some(self.start_size, |panel, size| match size {
                StartSize::Pixels(size) => panel.size(size),
                StartSize::Fraction(_) => panel,
            })
            .child(pane(part::START, self.start));
        let end = grow(range(resizable_panel()), unmeasured.map(|share| 1. - share))
            .child(pane(part::END, self.end));

        let on_resize = self.on_resize;
        let on_resize_fraction = self.on_resize_fraction;
        div()
            .id(self.id.clone())
            .test_support()
            .size_full()
            .child(
                gpui_kit::base::ResizablePanelGroup::new((self.id, "group"))
                    .axis(self.axis)
                    .with_state(&state)
                    .with_handle_appearance(Rc::new(move |handle, window, cx| {
                        Some(line.render(handle, window, cx))
                    }))
                    .on_resize(move |state, window, cx| {
                        if let Some(handler) = &on_resize {
                            let size = Line::start_size(state, start_ix, cx);
                            handler(&size, window, cx);
                        }
                        let from = sync.read(cx).rest;
                        user_moved(
                            state,
                            start_ix,
                            from,
                            &sync,
                            on_resize_fraction.as_ref(),
                            window,
                            cx,
                        );
                    })
                    .map(|group| {
                        if rtl {
                            group.child(end).child(start)
                        } else {
                            group.child(start).child(end)
                        }
                    }),
            )
            .refine_style(&self.style)
    }
}
