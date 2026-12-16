//! The virtual list: many rows of which only the visible ones are built.
//!
//! Restyled from upstream, not rebuilt. The virtualization is
//! [`gpui_kit::base::VirtualList`]: the item layout, the visible range, the
//! scroll handle and `scroll_to_item`. A virtual list paints nothing of its
//! own, since its rows are the caller's, so what this module adds is the one
//! thing around it that is drawn: the scrollbar, in Fluent's
//! `colorScrollbarOverlay`.
//!
//! ```ignore
//! use std::rc::Rc;
//! use gpui_fluent_ui::component::{VirtualList, VirtualListScrollHandle};
//! use gpui_fluent_ui::{Pixels, Size, px, size};
//!
//! struct Rows {
//!     sizes: Rc<Vec<Size<Pixels>>>,
//!     scroll: VirtualListScrollHandle,
//! }
//!
//! // In `render`, with `cx: &mut Context<Rows>`:
//! VirtualList::vertical(
//!     "rows",
//!     cx.entity(),
//!     self.sizes.clone(),
//!     &self.scroll,
//!     |this, range, _, _| range.map(|ix| this.row(ix)).collect::<Vec<_>>(),
//! )
//! ```

use std::ops::Range;
use std::rc::Rc;

use fluent_theme::ActiveFluentTheme as _;
use gpui_kit::base::{
    LayoutDirection, Scrollbar, ScrollbarPlacement, ScrollbarStyles, StyledExt as _,
    TestSupportExt as _,
};
use gpui_kit::{
    App, Axis, Context, ElementId, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, Render, RenderOnce, Role, SharedString, Size,
    StatefulInteractiveElement as _, StyleRefinement, Styled, Window, div,
    prelude::FluentBuilder as _,
};

pub use gpui_kit::base::{ScrollbarMode, VirtualListScrollHandle, h_virtual_list, v_virtual_list};
pub use gpui_kit::{ListSizingBehavior, ScrollStrategy};

/// The element ids of a virtual list's parts, below the list's own id.
///
/// With `test-support` each part is observed under its id, so a UI test can
/// find the box the part was laid out at.
pub mod part {
    /// The scrolling region the rows are laid out in: upstream's element.
    pub const VIEWPORT: &str = "viewport";
}

/// A Fluent 2 virtual list: upstream's virtualization with the Fluent
/// scrollbar over it.
///
/// `item_sizes` holds the size of every item, and only the length along the
/// list's axis is read: a row's height, or a column's width. The closure is
/// handed the range of items in view and builds those and no others, so a
/// list of a hundred thousand rows costs what a screenful does.
///
/// The scroll handle is the caller's to keep: it is where the list is
/// scrolled to, and what [`VirtualListScrollHandle::scroll_to_item`] and
/// [`VirtualListScrollHandle::scroll_to_bottom`] are called on.
///
/// The list fills its parent. Sizes, margins and flex set through [`Styled`]
/// apply to the frame; the gap between items and the padding around them are
/// handed to upstream's element, which is what lays the items out by them.
///
/// The list takes no focus and binds no keys: which row is current, and what
/// the arrow keys do, belong to whatever is built from it.
#[derive(IntoElement)]
#[must_use]
pub struct VirtualList {
    id: ElementId,
    list: gpui_kit::base::VirtualList,
    scroll: VirtualListScrollHandle,
    axis: Axis,
    item_count: usize,
    scrollbar_mode: Option<ScrollbarMode>,
    label: Option<SharedString>,
    style: StyleRefinement,
}

impl VirtualList {
    /// A list of rows, top to bottom.
    pub fn vertical<R, V>(
        id: impl Into<ElementId>,
        view: Entity<V>,
        item_sizes: Rc<Vec<Size<Pixels>>>,
        scroll: &VirtualListScrollHandle,
        render_items: impl 'static + Fn(&mut V, Range<usize>, &mut Window, &mut Context<V>) -> Vec<R>,
    ) -> Self
    where
        R: IntoElement,
        V: Render,
    {
        Self::new(id, Axis::Vertical, view, item_sizes, scroll, render_items)
    }

    /// A list of columns, start to end.
    pub fn horizontal<R, V>(
        id: impl Into<ElementId>,
        view: Entity<V>,
        item_sizes: Rc<Vec<Size<Pixels>>>,
        scroll: &VirtualListScrollHandle,
        render_items: impl 'static + Fn(&mut V, Range<usize>, &mut Window, &mut Context<V>) -> Vec<R>,
    ) -> Self
    where
        R: IntoElement,
        V: Render,
    {
        Self::new(id, Axis::Horizontal, view, item_sizes, scroll, render_items)
    }

    fn new<R, V>(
        id: impl Into<ElementId>,
        axis: Axis,
        view: Entity<V>,
        item_sizes: Rc<Vec<Size<Pixels>>>,
        scroll: &VirtualListScrollHandle,
        render_items: impl 'static + Fn(&mut V, Range<usize>, &mut Window, &mut Context<V>) -> Vec<R>,
    ) -> Self
    where
        R: IntoElement,
        V: Render,
    {
        let item_count = item_sizes.len();
        let list = match axis {
            Axis::Vertical => v_virtual_list(view, part::VIEWPORT, item_sizes, render_items),
            Axis::Horizontal => h_virtual_list(view, part::VIEWPORT, item_sizes, render_items),
        }
        .track_scroll(scroll);
        Self {
            id: id.into(),
            list,
            scroll: scroll.clone(),
            axis,
            item_count,
            scrollbar_mode: None,
            label: None,
            style: StyleRefinement::default(),
        }
    }

    /// When the scrollbar shows: while scrolling (the default, which is the
    /// theme's), on hover, or always.
    pub fn scrollbar_mode(mut self, mode: ScrollbarMode) -> Self {
        self.scrollbar_mode = Some(mode);
        self
    }

    /// Whether the list takes the size of its parent or of its items.
    pub fn with_sizing_behavior(mut self, behavior: ListSizingBehavior) -> Self {
        self.list = self.list.with_sizing_behavior(behavior);
        self
    }

    /// The item measured to find the list's size across its axis: the widest
    /// row of a vertical list. The first, unless this names another.
    pub fn with_item_to_measure_index(mut self, index: usize) -> Self {
        self.list = self.list.with_item_to_measure_index(index);
        self
    }

    /// Names the list for assistive technology, and makes it a list there
    /// that says how many items it holds, in view or not.
    ///
    /// The rows are the caller's, and a list is announced with its items:
    /// give each row `Role::ListItem`, a name, and its index as
    /// `aria_position_in_set`, which counts from 0. The rows out of view are
    /// not built, so the count a screen reader hears is the list's.
    ///
    /// Without a name the frame stays out of the accessibility tree and the
    /// rows are read where they are, which is right for a list that is a
    /// part of something with a role of its own, such as a grid.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// How many items the list holds, in view or not.
    pub fn item_count(&self) -> usize {
        self.item_count
    }

    /// Whether the rows run top to bottom.
    pub fn is_vertical(&self) -> bool {
        self.axis == Axis::Vertical
    }
}

impl Styled for VirtualList {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// The Fluent scrollbar: a round-ended thumb in `colorScrollbarOverlay` over
/// no track.
///
/// Fluent UI React leaves a scrollbar to the browser and names one colour for
/// it, `colorScrollbarOverlay`, which is the thumb's in every state. It names
/// no size, so the thumb takes the spacing ladder's 6px at rest and 8px under
/// the pointer, 4px from the edge: the sizes upstream draws its own at.
///
/// Pass it to [`Scrollbar::styles`] to draw any other scrollbar the same way:
///
/// ```ignore
/// Scrollbar::new(&self.scroll).styles(scrollbar_styles(cx))
/// ```
pub fn scrollbar_styles(cx: &App) -> impl FnOnce(ScrollbarStyles) -> ScrollbarStyles + use<> {
    let theme = cx.fluent();
    let color = theme.colors.scrollbar_overlay;
    let radius = theme.radius.circular;
    let spacing = theme.spacing.horizontal;
    let (rest, active, inset) = (spacing.s_nudge, spacing.s, spacing.xs);
    move |styles| {
        styles
            .thumb(|thumb| thumb.bg(color).width(rest).inset(inset).radius(radius))
            .thumb_hover(|thumb| thumb.bg(color).width(active).inset(inset).radius(radius))
            .thumb_active(|thumb| thumb.bg(color).width(active).inset(inset).radius(radius))
    }
}

impl RenderOnce for VirtualList {
    fn render(mut self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        // The gap between items and the padding around them are part of how
        // upstream lays the items out, so they go to its element; everything
        // else a caller set is about the frame.
        let layout = StyleRefinement {
            gap: std::mem::take(&mut self.style.gap),
            padding: std::mem::take(&mut self.style.padding),
            ..StyleRefinement::default()
        };

        let scrollbar = Scrollbar::new(&self.scroll)
            .axis(self.axis)
            .when(
                self.axis == Axis::Vertical && LayoutDirection::global(cx).is_rtl(),
                |bar| bar.placement(ScrollbarPlacement::BottomLeft),
            )
            .styles(scrollbar_styles(cx))
            .when_some(self.scrollbar_mode, Scrollbar::mode);

        div()
            .id(self.id)
            .test_support()
            .relative()
            .size_full()
            .when_some(self.label, |this, label| {
                // The platforms read the set's size from the list, never
                // from a row; and only the list knows the rows not built.
                this.role(Role::List)
                    .aria_label(label)
                    .aria_size_of_set(self.item_count)
            })
            .child(self.list.refine_style(&layout))
            .child(scrollbar)
            // Last, so the caller's styles win.
            .refine_style(&self.style)
    }
}
