//! A scrolling region with Fluent's scrollbar.

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::base::{
    LayoutDirection, Scrollbar, ScrollbarAxis, ScrollbarMode, ScrollbarPlacement, StyledExt as _,
    TestSupportExt as _,
};
use gpui_kit::{
    AnyElement, App, Axis, DispatchPhase, ElementId, InteractiveElement as _, IntoElement,
    KeyDownEvent, ParentElement, Pixels, Point, RenderOnce, Role, ScrollEvent, ScrollHandle,
    SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled, Window, canvas, div,
    point, prelude::FluentBuilder as _, px,
};
use smallvec::SmallVec;

use super::page::{ScrollStep, focus_ring};
use super::{TabFocusPart, reveal_tab_focus};

/// The element ids of a scroll area's parts, below the area's own id.
pub mod part {
    /// The region that scrolls.
    pub const VIEWPORT: &str = "scroll-area-viewport";
}

/// A region of the application's own that scrolls, with the scrollbar
/// Fluent's lists have over its edge: shown while it scrolls, then hidden.
/// A horizontal area runs from left to right, also in a right-to-left layout.
///
/// It fills its parent, so give the parent, or the area, a height (or a
/// largest height). Its children stack from the top. A gap and padding apply
/// around the children; other styles apply to the area's frame. A control
/// that Tab or an access key focuses is scrolled into view, up and down.
/// Wrap an element of your own that takes focus deep in a tall child in
/// [`KeptInView`](super::KeptInView): of that one the area only knows the child.
///
/// ```
/// use fluent_components::layout::{ScrollArea, Space};
/// use fluent_components::Text;
/// use gpui_kit::*;
///
/// fn log(lines: &[SharedString]) -> impl IntoElement {
///     ScrollArea::new("log")
///         .p(Space::M)
///         .children(lines.iter().cloned().map(Text::new))
/// }
/// ```
///
/// It takes no focus itself. Where nothing in it takes focus, such as a log,
/// give it [`tab_stop`](Self::tab_stop), or a keyboard cannot read it. A
/// `List`, a `Tree`, a `DataGrid` and a `VirtualList` bring their own
/// scrollbar. For many rows use one of those.
///
/// The wheel scrolls the innermost area that can still move that way.
#[derive(IntoElement)]
#[must_use]
pub struct ScrollArea {
    id: ElementId,
    axis: ScrollbarAxis,
    scroll: Option<ScrollHandle>,
    mode: Option<ScrollbarMode>,
    tab_stop: Option<SharedString>,
    style: StyleRefinement,
    children: SmallVec<[AnyElement; 2]>,
}

impl ScrollArea {
    /// A region that scrolls up and down.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            axis: ScrollbarAxis::Vertical,
            scroll: None,
            mode: None,
            tab_stop: None,
            style: StyleRefinement::default(),
            children: SmallVec::new(),
        }
    }

    /// Scrolls sideways instead. The children run in a row.
    pub fn horizontal(mut self) -> Self {
        self.axis = ScrollbarAxis::Horizontal;
        self
    }

    /// Scrolls both ways, for content with a width of its own, such as a log
    /// with long lines. Text then does not wrap to the area's width.
    pub fn both(mut self) -> Self {
        self.axis = ScrollbarAxis::Both;
        self
    }

    /// Scrolls the area with the caller's handle, for an application that
    /// moves it itself. Without one the area keeps its own.
    pub fn track_scroll(mut self, handle: &ScrollHandle) -> Self {
        self.scroll = Some(handle.clone());
        self
    }

    /// Makes the area a Tab stop of its own, for one that holds nothing that
    /// takes focus. It is then a region a screen reader calls `name`.
    ///
    /// While the area itself has focus it scrolls with a
    /// [page's keys](super::Page::tab_stop): the arrow keys, Page Up, Page
    /// Down, Space, Home and End. They go up and down, or sideways in a
    /// horizontal area. Left and Right go sideways too. A ring inside the
    /// edge shows focus that arrived by keyboard.
    pub fn tab_stop(mut self, name: impl Into<SharedString>) -> Self {
        self.tab_stop = Some(name.into());
        self
    }

    /// When the scrollbar shows. Unset, it shows while the area scrolls, as
    /// a list's does.
    pub fn scrollbar_mode(mut self, mode: ScrollbarMode) -> Self {
        self.mode = Some(mode);
        self
    }
}

impl ParentElement for ScrollArea {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Styled for ScrollArea {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for ScrollArea {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let scroll = self.scroll.unwrap_or_else(|| {
            window
                .use_keyed_state((self.id.clone(), "scroll"), cx, |_, _| ScrollHandle::new())
                .read(cx)
                .clone()
        });
        let layout = StyleRefinement {
            gap: std::mem::take(&mut self.style.gap),
            padding: std::mem::take(&mut self.style.padding),
            ..StyleRefinement::default()
        };
        // The children are laid out in a box of their own inside the region,
        // which keeps its natural size: in the region itself, a flex item
        // would be shrunk to fit instead of scrolled to.
        let content = div()
            .flex()
            .flex_none()
            .map(|content| match self.axis {
                ScrollbarAxis::Vertical => content.flex_col().w_full(),
                ScrollbarAxis::Horizontal => content,
                ScrollbarAxis::Both => content.flex_col(),
            })
            .refine_style(&layout)
            // Each child says where it is when Tab moves focus into it.
            .children(self.children.into_iter().map(TabFocusPart));
        let focus = self.tab_stop.as_ref().map(|_| {
            window
                .use_keyed_state((self.id.clone(), "focus"), cx, |_, cx| {
                    cx.focus_handle().tab_stop(true)
                })
                .read(cx)
                .clone()
        });
        let ring = focus
            .as_ref()
            .and_then(|focus| focus_ring(focus, window, cx));
        let axis = self.axis;
        let region = div()
            .id(part::VIEWPORT)
            .test_support()
            .flex()
            .flex_auto()
            .min_w_0()
            .min_h_0()
            .map(|region| match self.axis {
                ScrollbarAxis::Vertical => region.flex_col().overflow_y_scroll(),
                ScrollbarAxis::Horizontal => region.overflow_x_scroll(),
                ScrollbarAxis::Both => region.items_start().overflow_scroll(),
            })
            .track_scroll(&scroll)
            // It brings what has focus into view up and down only.
            .when(self.axis != ScrollbarAxis::Horizontal, |region| {
                reveal_tab_focus(region, &scroll)
            })
            .when_some(focus.zip(self.tab_stop), |region, (focus, name)| {
                keyboard(region, axis, &scroll, focus, name)
            })
            .child(content);
        // Where the area stands as a wheel event arrives, before any region
        // moves for it.
        let before = Rc::new(Cell::new(Point::<Pixels>::default()));
        let watch = canvas(|_, _, _| (), {
            let (scroll, before) = (scroll.clone(), before.clone());
            move |_, _, window, _| {
                window.on_mouse_event(move |_: &ScrollEvent, phase, _, _| {
                    if phase == DispatchPhase::Capture {
                        before.set(scroll.offset());
                    }
                });
            }
        })
        .absolute()
        .size_0();
        // An area that moved for the wheel keeps the event from the regions
        // around it; one at its end lets them have it.
        let region = region.on_scroll({
            let scroll = scroll.clone();
            move |_, _, cx| {
                let max = scroll.max_offset();
                let within = |at: Point<Pixels>| {
                    point(at.x.clamp(-max.x, px(0.)), at.y.clamp(-max.y, px(0.)))
                };
                let now = within(scroll.offset());
                scroll.set_offset(now);
                if now != within(before.get()) {
                    cx.stop_propagation();
                }
            }
        });
        let scrollbar = Scrollbar::new(&scroll)
            .axis(self.axis)
            .when(
                self.axis != ScrollbarAxis::Horizontal && LayoutDirection::global(cx).is_rtl(),
                |bar| bar.placement(ScrollbarPlacement::BottomLeft),
            )
            .styles(crate::paint::scrollbar_styles(cx))
            .when_some(self.mode, Scrollbar::mode);

        div()
            .id(self.id)
            .test_support()
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .min_w_0()
            .min_h_0()
            .child(watch)
            .child(region)
            .child(scrollbar)
            .children(ring)
            // Last, so the caller's styles win.
            .refine_style(&self.style)
    }
}

/// Gives a region that is a Tab stop its name and its keys.
fn keyboard<E: gpui_kit::StatefulInteractiveElement>(
    region: E,
    axis: ScrollbarAxis,
    scroll: &ScrollHandle,
    focus: gpui_kit::FocusHandle,
    name: SharedString,
) -> E {
    let (scroll, focused) = (scroll.clone(), focus.clone());
    region
        .role(Role::Region)
        .aria_label(name)
        .track_focus(&focus)
        .on_key_down(move |event: &KeyDownEvent, window, cx| {
            // The keys are the area's while the area itself has focus, not
            // while a control in it does.
            if !focused.is_focused(window) {
                return;
            }
            let sideways = match event.keystroke.key.as_str() {
                "left" if !event.keystroke.modifiers.modified() => Some(ScrollStep::LineUp),
                "right" if !event.keystroke.modifiers.modified() => Some(ScrollStep::LineDown),
                _ => None,
            };
            if let Some(step) = sideways.filter(|_| axis != ScrollbarAxis::Vertical) {
                step.scroll_along(Axis::Horizontal, &scroll, window);
                cx.stop_propagation();
            } else if let Some(step) = ScrollStep::for_key(event) {
                let along = match axis {
                    ScrollbarAxis::Horizontal => Axis::Horizontal,
                    _ => Axis::Vertical,
                };
                step.scroll_along(along, &scroll, window);
                cx.stop_propagation();
            }
        })
}
