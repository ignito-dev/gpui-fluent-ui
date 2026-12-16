//! Divider: a line between groups of content, with or without a label on it.
//!
//! The line is two elements, one either side of the label, as Fluent's is two
//! pseudo-elements: with no label they meet in the middle, and with one each
//! keeps a margin towards it. A divider is a decoration and is not in the
//! accessibility tree; a label on it is read as text.

use fluent_theme::{ActiveFluentTheme as _, FluentTheme};
use gpui_kit::base::{LogicalStyledExt as _, StyledExt as _, TestSupportExt as _};
use gpui_kit::{
    AnyElement, App, Axis, ElementId, Hsla, InteractiveElement as _, IntoElement, ParentElement,
    RenderOnce, StyleRefinement, Styled, Window, div, prelude::FluentBuilder as _, px,
};
use smallvec::SmallVec;

/// The element ids of a divider's parts, below the divider's own id.
///
/// With `test-support` each part is observed under its id, so a UI test or
/// the reference suite can find the box the part was laid out at. Named as
/// `reference/cases/divider.md` names them: the lines are the reference's
/// `::before` and `::after`.
pub mod part {
    /// The line before the label: left, or above.
    pub const BEFORE: &str = "before";
    /// The line after the label: right, or below.
    pub const AFTER: &str = "after";
    /// The box the label is in.
    pub const WRAPPER: &str = "wrapper";
}

/// The least a vertical divider is tall, plain. Fluent's own length, in no
/// token: the reference measures `min-height: 20px`.
const VERTICAL_MIN_HEIGHT: f32 = 20.;

/// The least a vertical divider with a label is tall. Fluent's own length,
/// in no token: the reference measures `min-height: 84px`.
const VERTICAL_LABELLED_MIN_HEIGHT: f32 = 84.;

/// A divider's colours.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum DividerAppearance {
    /// Fluent's default stroke.
    #[default]
    Default,
    /// Lighter than the default.
    Subtle,
    /// Brand-coloured.
    Brand,
    /// Darker than the default.
    Strong,
}

/// Where a divider's label sits along it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum DividerAlignment {
    /// Near the start, after a short stub of line.
    Start,
    /// In the middle.
    #[default]
    Center,
    /// Near the end, before a short stub of line.
    End,
}

/// A Fluent 2 divider.
///
/// Horizontal, it fills the width it is given; vertical, it is as tall as
/// it is let be, and never shorter than its minimum.
#[derive(IntoElement)]
#[must_use]
pub struct Divider {
    id: ElementId,
    axis: Axis,
    appearance: DividerAppearance,
    alignment: DividerAlignment,
    inset: bool,
    style: StyleRefinement,
    children: SmallVec<[AnyElement; 1]>,
}

impl Divider {
    /// A horizontal divider with no label.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            axis: Axis::Horizontal,
            appearance: DividerAppearance::default(),
            alignment: DividerAlignment::default(),
            inset: false,
            style: StyleRefinement::default(),
            children: SmallVec::new(),
        }
    }

    /// Sets which way the line runs: `Axis::Horizontal` (the default) across,
    /// between things stacked in a column, or `Axis::Vertical` top to bottom,
    /// between things laid out in a row.
    pub fn axis(mut self, axis: Axis) -> Self {
        self.axis = axis;
        self
    }

    /// Draws the line top to bottom: `axis(Axis::Vertical)`.
    pub fn vertical(self) -> Self {
        self.axis(Axis::Vertical)
    }

    /// Whether the line runs top to bottom.
    pub fn is_vertical(&self) -> bool {
        self.axis == Axis::Vertical
    }

    /// Sets the line's colours.
    pub fn with_appearance(mut self, appearance: DividerAppearance) -> Self {
        self.appearance = appearance;
        self
    }

    /// The line's colours.
    pub fn appearance(&self) -> DividerAppearance {
        self.appearance
    }

    /// Sets where the label sits. Without a label it changes nothing.
    pub fn with_alignment(mut self, alignment: DividerAlignment) -> Self {
        self.alignment = alignment;
        self
    }

    /// Where the label sits.
    pub fn alignment(&self) -> DividerAlignment {
        self.alignment
    }

    /// Keeps the line clear of the ends of its box: padding along a
    /// horizontal divider, margin along a vertical one.
    pub fn inset(mut self, inset: bool) -> Self {
        self.inset = inset;
        self
    }

    /// Whether the line keeps clear of the ends of its box.
    pub fn is_inset(&self) -> bool {
        self.inset
    }
}

impl Styled for Divider {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// The label: whatever the divider holds, set in the caption type.
impl ParentElement for Divider {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

/// A divider's line and label colours.
fn colors(appearance: DividerAppearance, theme: &FluentTheme) -> (Hsla, Hsla) {
    let c = &theme.colors;
    match appearance {
        DividerAppearance::Default => (c.neutral_stroke_2, c.neutral_foreground_2),
        DividerAppearance::Subtle => (c.neutral_stroke_3, c.neutral_foreground_3),
        DividerAppearance::Brand => (c.brand_stroke_1, c.brand_foreground_1),
        DividerAppearance::Strong => (c.neutral_stroke_1, c.neutral_foreground_1),
    }
}

impl RenderOnce for Divider {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.fluent();
        let (line_color, text_color) = colors(self.appearance, theme);
        let thickness = theme.stroke.thin;
        let labelled = !self.children.is_empty();
        let vertical = self.is_vertical();
        // Along the line: the shortest a line gets, and its gap to the label.
        let (stub, gap, inset) = match vertical {
            false => (
                theme.spacing.horizontal.s,
                theme.spacing.horizontal.m,
                theme.spacing.horizontal.m,
            ),
            true => (
                theme.spacing.vertical.s,
                theme.spacing.vertical.m,
                theme.spacing.vertical.m,
            ),
        };

        let caption = theme.typography.caption_1;
        // Beside a label, a horizontal line is centred on the label's line
        // box. When that leaves it on a device-pixel midpoint, GPUI snaps it
        // up the page (gpui taffy.rs:581 rounds midpoints toward zero) where
        // the browser snaps it down. A top margin of one device pixel moves
        // the line's margin box half a pixel down, onto the browser's pixel.
        let scale = window.scale_factor();
        let free = (f32::from(caption.line_height) - f32::from(thickness)) * scale;
        let nudge = (labelled && !vertical && free.round() as i64 % 2 == 1).then(|| px(1. / scale));
        // A line grows into the room it has, unless the label is aligned
        // towards it, when it keeps only its stub.
        let line = |id: &'static str, kept_short: bool| {
            div()
                .id(id)
                .test_support()
                .bg(line_color)
                .when_some(nudge, |this, nudge| this.mt(nudge))
                .flex_basis(px(0.))
                .map(|this| match kept_short {
                    true => this.flex_grow_0().flex_shrink_0(),
                    false => this.flex_grow(1.),
                })
                .map(|this| match vertical {
                    false => this.h(thickness).min_w(stub),
                    true => this.w(thickness).min_h(stub),
                })
        };
        let (before_short, after_short) = match (labelled, self.alignment) {
            (true, DividerAlignment::Start) => (true, false),
            (true, DividerAlignment::End) => (false, true),
            _ => (false, false),
        };
        // A centred label is placed by the two lines sharing the room left.
        // When the label's width, which GPUI rounds up, leaves each a
        // midpoint, GPUI snaps the label towards the start (taffy.rs:581)
        // and the browser towards the end. The line before starts a device
        // pixel longer, so the half pixel is its, whichever the label's width.
        let centred = labelled && self.alignment == DividerAlignment::Center;
        // Each line keeps its gap on the label's side.
        let before = line(part::BEFORE, before_short)
            .when(centred, |this| this.flex_basis(px(1. / scale)))
            .when(labelled, |this| match vertical {
                false => this.me(gap, cx),
                true => this.mb(gap),
            });
        let after = line(part::AFTER, after_short).when(labelled, |this| match vertical {
            false => this.ms(gap, cx),
            true => this.mt(gap),
        });
        let wrapper = labelled.then(|| {
            div()
                .id(part::WRAPPER)
                .test_support()
                .flex_none()
                .text_size(caption.size)
                .line_height(caption.line_height)
                .font_weight(caption.weight)
                .text_color(text_color)
                .whitespace_nowrap()
                .children(self.children)
        });

        div()
            .id(self.id)
            .test_support()
            .items_center()
            .map(|this| match vertical {
                false => this
                    .flex_row_dir(cx)
                    .when(self.inset, |this| this.px(inset)),
                true => this
                    .flex()
                    .flex_col()
                    .min_h(px(match labelled {
                        true => VERTICAL_LABELLED_MIN_HEIGHT,
                        false => VERTICAL_MIN_HEIGHT,
                    }))
                    .when(self.inset, |this| this.my(inset)),
            })
            .child(before)
            .when_some(wrapper, |this, wrapper| this.child(wrapper))
            .child(after)
            // Last, so the caller's styles win.
            .refine_style(&self.style)
    }
}
