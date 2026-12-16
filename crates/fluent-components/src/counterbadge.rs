//! CounterBadge: a badge that holds a count.

use gpui_kit::base::StyledExt as _;
use gpui_kit::{
    App, ElementId, IntoElement, Pixels, RenderOnce, SharedString, StyleRefinement, Styled, Window,
    px,
};

use crate::{Badge, BadgeAppearance, BadgeColor, BadgeShape, BadgeSize, FluentSize, Sizable};

/// The element ids of a counter badge's parts, below the badge's own id.
///
/// With `test-support` each part is observed under its id, so a UI test or
/// the reference suite can find the box the part was laid out at.
pub mod part {
    /// The count's text. A dot and a hidden badge have none.
    pub const LABEL: &str = crate::badge::part::LABEL;
}

// The count past which a counter badge writes the overflow form, unless
// told otherwise: Fluent's default `overflowCount`
// (`@fluentui/react-badge` 9.75.3, `useCounterBadge.js`).
const OVERFLOW_COUNT: u32 = 99;

// A dot's edge at every size: Fluent's `dot` style writes it as a literal,
// and no token holds it. Measured: `box` of `counterbadge/dot-size/<size>`,
// `reference/measurements/counterbadge.md`, note 5.
const DOT_EDGE: Pixels = px(6.);

// The two sizes that are boxes of a fixed width and not of a least width,
// so a count does not widen them. They are Badge's edges at those sizes.
// Measured: `box` of `counterbadge/size/tiny/…` and `…/extra-small/…`,
// note 4.
const BOX_TINY: Pixels = px(6.);
const BOX_EXTRA_SMALL: Pixels = px(10.);

/// How much of a counter badge is painted.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CounterBadgeAppearance {
    /// A fill in the badge's colour under the count.
    #[default]
    Filled,
    /// No fill and no stroke: the count as coloured text.
    Ghost,
}

/// What a counter badge's colour says.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CounterBadgeColor {
    /// The brand colour.
    #[default]
    Brand,
    /// Something is wrong, or needs attention now.
    Danger,
    /// The strongest neutral: the foreground colour as the fill.
    Important,
    /// The quietest: a neutral fill under grey text.
    Informative,
}

/// A counter badge's corners.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CounterBadgeShape {
    /// Fully round ends.
    #[default]
    Circular,
    /// The size's small corner radius.
    Rounded,
}

/// A Fluent 2 counter badge: a count on something else, such as the unread
/// messages of a folder.
///
/// It is a [`Badge`] that writes its own text. A count past
/// [`overflow_count`](Self::overflow_count) is written as that count and a
/// plus sign, "99+"; a count of 0 shows nothing at all unless
/// [`show_zero`](Self::show_zero) is set; and [`dot`](Self::dot) shows a
/// small dot in place of any count.
///
/// Like a badge it is a decoration unless told otherwise: it is announced
/// to assistive technology only with [`announce`](Self::announce) or an
/// [`accessibility_label`](Self::accessibility_label), and is then a status
/// named by that label or else by its text.
///
/// ```ignore
/// CounterBadge::new("unread")
///     .count(unread)
///     .with_color(CounterBadgeColor::Danger)
///     .accessibility_label(format!("{unread} unread messages"))
/// ```
#[derive(IntoElement)]
#[must_use]
pub struct CounterBadge {
    id: ElementId,
    count: u32,
    overflow_count: u32,
    show_zero: bool,
    dot: bool,
    appearance: CounterBadgeAppearance,
    color: CounterBadgeColor,
    shape: CounterBadgeShape,
    size: BadgeSize,
    announce: bool,
    accessibility_label: Option<SharedString>,
    style: StyleRefinement,
}

impl CounterBadge {
    /// A counter badge with a count of 0, which shows nothing until it is
    /// given a count.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            count: 0,
            overflow_count: OVERFLOW_COUNT,
            show_zero: false,
            dot: false,
            appearance: CounterBadgeAppearance::default(),
            color: CounterBadgeColor::default(),
            shape: CounterBadgeShape::default(),
            size: BadgeSize::default(),
            announce: false,
            accessibility_label: None,
            style: StyleRefinement::default(),
        }
    }

    /// Sets what is counted.
    pub fn count(mut self, count: u32) -> Self {
        self.count = count;
        self
    }

    /// Sets the largest count written in full, 99 unless set. A greater
    /// count is written as this one and a plus sign.
    pub fn overflow_count(mut self, overflow_count: u32) -> Self {
        self.overflow_count = overflow_count;
        self
    }

    /// Shows a count of 0 as "0". Without it a badge with nothing to count
    /// is not there: it paints nothing and takes no room.
    pub fn show_zero(mut self, show_zero: bool) -> Self {
        self.show_zero = show_zero;
        self
    }

    /// Shows a small dot in place of the count, whatever the count is: that
    /// there is something, and not how much.
    pub fn dot(mut self, dot: bool) -> Self {
        self.dot = dot;
        self
    }

    /// Sets how much of the badge is painted.
    pub fn with_appearance(mut self, appearance: CounterBadgeAppearance) -> Self {
        self.appearance = appearance;
        self
    }

    /// Sets what the badge's colour says.
    pub fn with_color(mut self, color: CounterBadgeColor) -> Self {
        self.color = color;
        self
    }

    /// Sets the badge's corners.
    pub fn with_shape(mut self, shape: CounterBadgeShape) -> Self {
        self.shape = shape;
        self
    }

    /// Sets the size on Fluent's own six-step scale, which is
    /// [`Badge`]'s. [`Sizable`] sets it by the three common tiers instead.
    pub fn with_badge_size(mut self, size: BadgeSize) -> Self {
        self.size = size;
        self
    }

    /// Announces the badge to assistive technology as a status, named by its
    /// [`accessibility_label`](Self::accessibility_label) or else its text.
    ///
    /// Leave it off for a badge that repeats what is visible beside it. A
    /// dot has no text, so it is announced only when it is given a label.
    pub fn announce(mut self, announce: bool) -> Self {
        self.announce = announce;
        self
    }

    /// Names the badge for assistive technology and announces it: for a
    /// dot, which has no text, or for a count that needs its unit ("5 unread
    /// messages").
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// What the badge writes: the count, or the overflow count and a plus
    /// sign for a count past it. `None` for a dot and for a hidden badge,
    /// which write nothing.
    pub fn text(&self) -> Option<SharedString> {
        match self.content() {
            Content::Count(text) => Some(text),
            Content::Dot | Content::Nothing => None,
        }
    }

    /// Whether the badge is a dot.
    pub fn is_dot(&self) -> bool {
        self.dot
    }

    /// Whether the badge shows nothing and takes no room: a count of 0
    /// without [`show_zero`](Self::show_zero), and no dot.
    pub fn is_hidden(&self) -> bool {
        matches!(self.content(), Content::Nothing)
    }

    /// Whether the badge is announced. A hidden badge never is, and a dot,
    /// which has no text to be named by, only when it is given a label.
    pub fn is_announced(&self) -> bool {
        match self.content() {
            Content::Count(_) => self.announce || self.accessibility_label.is_some(),
            Content::Dot => self.accessibility_label.is_some(),
            Content::Nothing => false,
        }
    }

    /// What the badge holds. A dot comes first: Fluent's `dot` writes no
    /// count whatever the count is.
    fn content(&self) -> Content {
        if self.dot {
            Content::Dot
        } else if self.count == 0 && !self.show_zero {
            Content::Nothing
        } else if self.count > self.overflow_count {
            Content::Count(format!("{}+", self.overflow_count).into())
        } else {
            Content::Count(self.count.to_string().into())
        }
    }
}

/// What a counter badge holds.
enum Content {
    /// The count as it is written.
    Count(SharedString),
    /// A dot and no count.
    Dot,
    /// Nothing: the badge is not there.
    Nothing,
}

/// `Small`, `Medium` and `Large` are the badge sizes of the same names.
impl Sizable for CounterBadge {
    fn with_size(self, size: FluentSize) -> Self {
        self.with_badge_size(match size {
            FluentSize::Small => BadgeSize::Small,
            FluentSize::Large => BadgeSize::Large,
            _ => BadgeSize::Medium,
        })
    }
}

impl Styled for CounterBadge {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for CounterBadge {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let content = self.content();
        let badge = Badge::new(self.id)
            .with_appearance(match self.appearance {
                CounterBadgeAppearance::Filled => BadgeAppearance::Filled,
                CounterBadgeAppearance::Ghost => BadgeAppearance::Ghost,
            })
            .with_color(match self.color {
                CounterBadgeColor::Brand => BadgeColor::Brand,
                CounterBadgeColor::Danger => BadgeColor::Danger,
                CounterBadgeColor::Important => BadgeColor::Important,
                CounterBadgeColor::Informative => BadgeColor::Informative,
            })
            .with_shape(match self.shape {
                CounterBadgeShape::Circular => BadgeShape::Circular,
                CounterBadgeShape::Rounded => BadgeShape::Rounded,
            })
            .with_badge_size(self.size);

        match content {
            Content::Count(text) => {
                let badge = badge.label(text).announce(self.announce);
                let badge = match self.accessibility_label {
                    Some(label) => badge.accessibility_label(label),
                    None => badge,
                };
                // The two smallest sizes are as wide as they are tall and
                // no wider, whatever they hold.
                let badge = match self.size {
                    BadgeSize::Tiny => badge.w(BOX_TINY),
                    BadgeSize::ExtraSmall => badge.w(BOX_EXTRA_SMALL),
                    _ => badge,
                };
                // Last, so the caller's styles win.
                badge.refine_style(&self.style)
            }
            Content::Dot => {
                let badge = match self.accessibility_label {
                    Some(label) => badge.accessibility_label(label),
                    None => badge,
                };
                // The size's box gives way to the dot's, and keeps its
                // corners: a `Rounded` dot has the size's radius, which on
                // a box this small is a circle from `Medium` up.
                badge
                    .size(DOT_EDGE)
                    .min_w(px(0.))
                    .px(px(0.))
                    .refine_style(&self.style)
            }
            // `display: none`, as Fluent's: after the caller's styles, so
            // that nothing a caller sets shows a badge with nothing to
            // show. It is not announced either.
            Content::Nothing => badge.refine_style(&self.style).hidden(),
        }
    }
}
