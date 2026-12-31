//! A scrolling region with Fluent's scrollbar.

use gpui_kit::base::{
    LayoutDirection, Scrollbar, ScrollbarAxis, ScrollbarMode, ScrollbarPlacement, StyledExt as _,
    TestSupportExt as _,
};
use gpui_kit::{
    AnyElement, App, ElementId, InteractiveElement as _, IntoElement, ParentElement, RenderOnce,
    ScrollHandle, StatefulInteractiveElement as _, StyleRefinement, Styled, Window, div,
    prelude::FluentBuilder as _,
};
use smallvec::SmallVec;

use super::reveal_tab_focus;

/// The element ids of a scroll area's parts, below the area's own id.
pub mod part {
    /// The region that scrolls.
    pub const VIEWPORT: &str = "scroll-area-viewport";
}

/// A region of the application's own that scrolls, with the scrollbar
/// Fluent's lists have over its edge: shown while it scrolls, then hidden.
///
/// It fills its parent, so give the parent, or the area, a height (or a
/// largest height). Its children stack from the top. A gap and padding apply
/// around the children; other styles apply to the area's frame. A control
/// that Tab or an access key focuses is scrolled into view, up and down.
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
/// It takes no focus itself: a region that holds nothing focusable cannot be
/// scrolled from the keyboard. A [`Page`](super::Page) scrolls already, and
/// [`Page::tab_stop`](super::Page::tab_stop) gives it the keys; a `List`, a
/// `Tree`, a `DataGrid` and a `VirtualList` bring their own scrollbar. For
/// many rows use one of those.
#[derive(IntoElement)]
#[must_use]
pub struct ScrollArea {
    id: ElementId,
    axis: ScrollbarAxis,
    scroll: Option<ScrollHandle>,
    mode: Option<ScrollbarMode>,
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
            .children(self.children);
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
            .child(content);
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
            .child(region)
            .child(scrollbar)
            // Last, so the caller's styles win.
            .refine_style(&self.style)
    }
}
