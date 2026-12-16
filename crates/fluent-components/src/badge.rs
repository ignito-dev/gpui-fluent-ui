//! Badge: a small label on something else, such as a count, a status or a
//! category.

use fluent_theme::{ActiveFluentTheme as _, FluentTheme};
use gpui_kit::base::{LogicalStyledExt as _, StyledExt as _, TestSupportExt as _};
use gpui_kit::{
    App, ElementId, Hsla, InteractiveElement as _, IntoElement, ParentElement as _, Pixels,
    RenderOnce, Role, SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled,
    Window, div, prelude::FluentBuilder as _, px,
};

use crate::{FluentSize, Icon, IconPosition, Sizable, Text, TextRole, paint::border_on};

/// The element ids of a badge's parts, below the badge's own id.
///
/// With `test-support` each part is observed under its id, so a UI test or
/// the reference suite can find the box the part was laid out at.
pub mod part {
    /// The glyph. `reference/cases/badge.md` measures it as `icon`.
    pub const ICON: &str = "icon";
    /// The text's line box. The reference measures no such part: the text is
    /// the badge's own content there.
    pub const LABEL: &str = "label";
}

/// How much of a badge is painted.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum BadgeAppearance {
    /// A solid fill in the colour, with text that reads on it.
    #[default]
    Filled,
    /// Coloured text and nothing else.
    Ghost,
    /// Coloured text in a stroke of the same colour.
    Outline,
    /// A pale fill of the colour, with a stroke and text a step darker.
    Tint,
}

/// What a badge's colour says.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum BadgeColor {
    /// The brand colour: a count or a highlight with no status.
    #[default]
    Brand,
    /// Red: an error, or something that needs action now.
    Danger,
    /// The strongest neutral: dark on a light page, light on a dark one.
    Important,
    /// A light neutral: information that asks for nothing.
    Informative,
    /// Dark orange: more urgent than a warning, less than danger.
    Severe,
    /// The page's own light colour, for a badge on a coloured surface.
    Subtle,
    /// Green: something went well.
    Success,
    /// Yellow: something may need attention.
    Warning,
}

/// A badge's corners.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum BadgeShape {
    /// A pill, and a circle at the minimum width.
    #[default]
    Circular,
    /// The control corner: 2px up to `Small`, 4px from `Medium`.
    Rounded,
    /// No rounding.
    Square,
}

/// A badge's size. Fluent publishes six, so this is not [`crate::FluentSize`].
///
/// `Tiny` and `ExtraSmall` are dots: they have no padding and their type is
/// too small to read, so give them no text.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum BadgeSize {
    /// A 6px dot.
    Tiny,
    /// A 10px dot.
    ExtraSmall,
    /// 16px high.
    Small,
    /// 20px high.
    #[default]
    Medium,
    /// 24px high.
    Large,
    /// 32px high.
    ExtraLarge,
}

// A badge's height, which is also its least width, per size. Fluent writes
// these as literals in `useBadgeStyles`; no token holds them. Measured:
// `reference/measurements/badge.md`, note 2.
const EDGE_TINY: Pixels = px(6.);
const EDGE_EXTRA_SMALL: Pixels = px(10.);
const EDGE_SMALL: Pixels = px(16.);
const EDGE_MEDIUM: Pixels = px(20.);
const EDGE_LARGE: Pixels = px(24.);
const EDGE_EXTRA_LARGE: Pixels = px(32.);

// The icon's edge per size, which Fluent sets as the icon's font size and no
// token holds. Measured: `parts.icon.box` of `badge/content/icon-only/<size>/…`.
const ICON_TINY: Pixels = px(6.);
const ICON_EXTRA_SMALL: Pixels = px(10.);
const ICON_SMALL: Pixels = px(12.);
const ICON_MEDIUM: Pixels = px(12.);
const ICON_LARGE: Pixels = px(16.);
const ICON_EXTRA_LARGE: Pixels = px(20.);

// The type of the two dot sizes: 4px/4px and 6px/6px, which are on no ramp.
// Measured: `style.fontSize` and `style.lineHeight` of
// `badge/filled/brand/tiny/…` and `…/extra-small/…`.
const TEXT_TINY: Pixels = px(4.);
const TEXT_EXTRA_SMALL: Pixels = px(6.);

/// A Fluent 2 badge: a small label on something else — a count, a status, a
/// category.
///
/// A badge is not interactive and has no behaviour, so nothing here comes
/// from `gpui_kit::base`, which has no badge.
///
/// It is a decoration unless it is told otherwise: a badge usually repeats
/// what the thing it sits on already says, so it is not announced. A badge
/// that carries something no other text does calls [`Badge::announce`] or
/// [`Badge::accessibility_label`], and is then a status named by its text.
///
/// ```ignore
/// Badge::new("unread").label("3").with_color(BadgeColor::Danger)
/// ```
#[derive(IntoElement)]
#[must_use]
pub struct Badge {
    id: ElementId,
    appearance: BadgeAppearance,
    color: BadgeColor,
    shape: BadgeShape,
    size: BadgeSize,
    label: Option<SharedString>,
    icon: Option<Icon>,
    icon_position: IconPosition,
    announce: bool,
    accessibility_label: Option<SharedString>,
    style: StyleRefinement,
}

impl Badge {
    /// A badge with no text and no icon: a dot, until given either.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            appearance: BadgeAppearance::default(),
            color: BadgeColor::default(),
            shape: BadgeShape::default(),
            size: BadgeSize::default(),
            label: None,
            icon: None,
            icon_position: IconPosition::default(),
            announce: false,
            accessibility_label: None,
            style: StyleRefinement::default(),
        }
    }

    /// Sets the text.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Sets the icon, drawn in the badge's text colour at the size's edge.
    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// Puts the icon before or after the text.
    pub fn with_icon_position(mut self, position: IconPosition) -> Self {
        self.icon_position = position;
        self
    }

    /// Sets how much of the badge is painted.
    pub fn with_appearance(mut self, appearance: BadgeAppearance) -> Self {
        self.appearance = appearance;
        self
    }

    /// Sets what the badge's colour says.
    pub fn with_color(mut self, color: BadgeColor) -> Self {
        self.color = color;
        self
    }

    /// Sets the badge's corners.
    pub fn with_shape(mut self, shape: BadgeShape) -> Self {
        self.shape = shape;
        self
    }

    /// Sets the size on Fluent's own six-step scale. [`Sizable`] sets it by
    /// the three common tiers instead.
    pub fn with_badge_size(mut self, size: BadgeSize) -> Self {
        self.size = size;
        self
    }

    /// Announces the badge to assistive technology as a status, named by its
    /// [`accessibility_label`](Self::accessibility_label) or else its text.
    ///
    /// Leave it off for a badge that repeats what is visible beside it.
    pub fn announce(mut self, announce: bool) -> Self {
        self.announce = announce;
        self
    }

    /// Whether the badge is announced.
    pub fn is_announced(&self) -> bool {
        self.announce || self.accessibility_label.is_some()
    }

    /// Names the badge for assistive technology and announces it: for a dot
    /// or an icon, which have no text, or for a count that needs its unit
    /// ("3 unread messages").
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }
}

/// `Small`, `Medium` and `Large` are the badge sizes of the same names.
impl Sizable for Badge {
    fn with_size(self, size: FluentSize) -> Self {
        self.with_badge_size(match size {
            FluentSize::Small => BadgeSize::Small,
            FluentSize::Large => BadgeSize::Large,
            _ => BadgeSize::Medium,
        })
    }
}

impl Styled for Badge {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// A badge's fill, stroke and text colour.
#[derive(Clone, Copy)]
struct Paint {
    background: Hsla,
    /// `None` where Fluent draws no stroke element at all: `Ghost`.
    stroke: Option<Hsla>,
    foreground: Hsla,
}

impl Paint {
    /// The colours of `useBadgeStyles`, each identified by the one token that
    /// holds the measured value in all three themes.
    fn new(appearance: BadgeAppearance, color: BadgeColor, theme: &FluentTheme) -> Self {
        let c = &theme.colors;
        let paint = |background, stroke, foreground| Self {
            background,
            stroke: Some(stroke),
            foreground,
        };
        match appearance {
            // The stroke is there and transparent, so that it shows in high
            // contrast, where a transparent stroke is the foreground colour.
            BadgeAppearance::Filled => {
                let (background, foreground) = match color {
                    BadgeColor::Brand => (c.brand_background, c.neutral_foreground_on_brand),
                    BadgeColor::Danger => {
                        (c.palette_red_background_3, c.neutral_foreground_on_brand)
                    }
                    BadgeColor::Important => (c.neutral_foreground_1, c.neutral_background_1),
                    BadgeColor::Informative => (c.neutral_background_5, c.neutral_foreground_3),
                    BadgeColor::Severe => (
                        c.palette_dark_orange_background_3,
                        c.neutral_foreground_on_brand,
                    ),
                    BadgeColor::Subtle => (c.neutral_background_1, c.neutral_foreground_1),
                    BadgeColor::Success => {
                        (c.palette_green_background_3, c.neutral_foreground_on_brand)
                    }
                    // Yellow is light in every theme, so its text is the
                    // dark foreground that does not follow the theme.
                    BadgeColor::Warning => {
                        (c.palette_yellow_background_3, c.neutral_foreground_1_static)
                    }
                };
                paint(background, c.transparent_stroke, foreground)
            }
            BadgeAppearance::Ghost => Self {
                background: c.transparent_background,
                stroke: None,
                foreground: Self::text_on_canvas(color, theme),
            },
            // The stroke is `currentColor`, except where Fluent gives the
            // colour a quieter stroke than its text.
            BadgeAppearance::Outline => {
                let foreground = match color {
                    BadgeColor::Important => c.neutral_foreground_3,
                    _ => Self::text_on_canvas(color, theme),
                };
                let stroke = match color {
                    BadgeColor::Important => c.neutral_stroke_accessible,
                    BadgeColor::Informative => c.neutral_stroke_2,
                    _ => foreground,
                };
                paint(c.transparent_background, stroke, foreground)
            }
            BadgeAppearance::Tint => match color {
                BadgeColor::Brand => {
                    paint(c.brand_background_2, c.brand_stroke_2, c.brand_foreground_2)
                }
                BadgeColor::Danger => paint(
                    c.palette_red_background_1,
                    c.palette_red_border_1,
                    c.palette_red_foreground_1,
                ),
                BadgeColor::Important => paint(
                    c.neutral_foreground_3,
                    c.transparent_stroke,
                    c.neutral_background_1,
                ),
                BadgeColor::Informative => paint(
                    c.neutral_background_4,
                    c.neutral_stroke_2,
                    c.neutral_foreground_3,
                ),
                BadgeColor::Severe => paint(
                    c.palette_dark_orange_background_1,
                    c.palette_dark_orange_border_1,
                    c.palette_dark_orange_foreground_1,
                ),
                BadgeColor::Subtle => paint(
                    c.neutral_background_1,
                    c.neutral_stroke_2,
                    c.neutral_foreground_3,
                ),
                BadgeColor::Success => paint(
                    c.palette_green_background_1,
                    c.palette_green_border_1,
                    c.palette_green_foreground_1,
                ),
                BadgeColor::Warning => paint(
                    c.palette_yellow_background_1,
                    c.palette_yellow_border_1,
                    c.palette_yellow_foreground_1,
                ),
            },
        }
    }

    /// The text colour of a badge with no fill: `Ghost`, and `Outline` but
    /// for `Important`.
    fn text_on_canvas(color: BadgeColor, theme: &FluentTheme) -> Hsla {
        let c = &theme.colors;
        match color {
            BadgeColor::Brand => c.brand_foreground_1,
            BadgeColor::Danger => c.palette_red_foreground_3,
            BadgeColor::Important => c.neutral_foreground_1,
            BadgeColor::Informative => c.neutral_foreground_3,
            BadgeColor::Severe => c.palette_dark_orange_foreground_3,
            // White in every theme: a subtle badge is for a dark surface.
            BadgeColor::Subtle => c.neutral_foreground_static_inverted,
            BadgeColor::Success => c.palette_green_foreground_3,
            BadgeColor::Warning => c.palette_yellow_foreground_2,
        }
    }
}

/// A badge's lengths at one size.
struct Metrics {
    /// The height, and the least width.
    edge: Pixels,
    /// The space either side of the content.
    padding: Pixels,
    icon: Pixels,
    /// The space between the icon and the text.
    icon_gap: Pixels,
    /// The radius of [`BadgeShape::Rounded`].
    rounded: Pixels,
}

impl Metrics {
    fn new(size: BadgeSize, theme: &FluentTheme) -> Self {
        let space = &theme.spacing.horizontal;
        let (edge, padding, icon, icon_gap, rounded) = match size {
            BadgeSize::Tiny => (
                EDGE_TINY,
                space.none,
                ICON_TINY,
                space.xs,
                theme.radius.small,
            ),
            BadgeSize::ExtraSmall => (
                EDGE_EXTRA_SMALL,
                space.none,
                ICON_EXTRA_SMALL,
                space.xs,
                theme.radius.small,
            ),
            BadgeSize::Small => (
                EDGE_SMALL,
                space.xs,
                ICON_SMALL,
                space.xs,
                theme.radius.small,
            ),
            BadgeSize::Medium => (
                EDGE_MEDIUM,
                space.s_nudge,
                ICON_MEDIUM,
                space.xs,
                theme.radius.medium,
            ),
            BadgeSize::Large => (
                EDGE_LARGE,
                space.s_nudge,
                ICON_LARGE,
                space.xs,
                theme.radius.medium,
            ),
            BadgeSize::ExtraLarge => (
                EDGE_EXTRA_LARGE,
                space.s,
                ICON_EXTRA_LARGE,
                space.s_nudge,
                theme.radius.medium,
            ),
        };
        Self {
            edge,
            padding,
            icon,
            icon_gap,
            rounded,
        }
    }
}

impl RenderOnce for Badge {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.fluent();
        let mut paint = Paint::new(self.appearance, self.color, theme);
        if let Some(ink) = crate::row::ink().filter(|_| paint.background.a == 0.) {
            paint.foreground = ink;
            paint.stroke = paint.stroke.map(|_| ink);
        }
        let metrics = Metrics::new(self.size, theme);
        let radius = match self.shape {
            BadgeShape::Circular => theme.radius.circular,
            BadgeShape::Rounded => metrics.rounded,
            BadgeShape::Square => theme.radius.none,
        };

        // Fluent draws the stroke as an `::after` laid over the box, so the
        // box's own border is 0 and its padding starts at its edge. Here the
        // stroke is the box's border, which is one quad with the fill instead
        // of two with their edges anti-aliased apart; the padding gives up the
        // stroke's width, so the content starts where the reference has it.
        let stroke = theme.stroke.thin;
        let padding = (metrics.padding - stroke).max(px(0.));
        // Fluent pulls the icon out by 2px on both sides, into the padding,
        // and replaces that on the side facing the text with the gap.
        let icon_outdent = -theme.spacing.horizontal.xxs;

        let has_label = self.label.is_some();
        let icon_position = self.icon_position;
        let icon = self.icon.map(|icon| {
            let (left, right) = match (has_label, icon_position) {
                (false, _) => (icon_outdent, icon_outdent),
                (true, IconPosition::Before) => (icon_outdent, metrics.icon_gap),
                (true, IconPosition::After) => (metrics.icon_gap, icon_outdent),
            };
            div()
                .id(part::ICON)
                .test_support()
                .flex_none()
                .ms(left, cx)
                .me(right, cx)
                // The glyph is painted in its own colour, not an ancestor's.
                .child(icon.into_svg(metrics.icon, paint.foreground))
        });

        // Semibold in two sizes: 10px/14px at `Small`, 12px/16px above it.
        let accessibility_label = self.accessibility_label.or_else(|| {
            self.announce
                .then(|| self.label.clone())
                .flatten()
                .filter(|label| !label.is_empty())
        });
        // A text alone fills the badge between its paddings and is centred in
        // that as text, to the fraction of a pixel a browser centres it to. A
        // box as wide as the text, centred as a box, lands on a whole pixel,
        // and a single digit is narrow enough for that to show.
        let alone = icon.is_none();
        let least_width = (metrics.edge - metrics.padding * 2.).max(px(0.));
        let label = self.label.map(|label| {
            let text = Text::new(label)
                .presentational(true)
                .with_id(part::LABEL)
                .font_family(theme.font_family.clone())
                .font_features(theme.font_features.clone())
                .flex_none()
                .when(alone, |this| this.min_w(least_width).text_center());
            match self.size {
                BadgeSize::Tiny => text
                    .with_role(TextRole::Caption2Strong)
                    .text_size(TEXT_TINY)
                    .line_height(TEXT_TINY),
                BadgeSize::ExtraSmall => text
                    .with_role(TextRole::Caption2Strong)
                    .text_size(TEXT_EXTRA_SMALL)
                    .line_height(TEXT_EXTRA_SMALL),
                BadgeSize::Small => text.with_role(TextRole::Caption2Strong),
                BadgeSize::Medium | BadgeSize::Large | BadgeSize::ExtraLarge => {
                    text.with_role(TextRole::Caption1Strong)
                }
            }
        });

        let (before, after) = match icon_position {
            IconPosition::Before => (icon, None),
            IconPosition::After => (None, icon),
        };

        div()
            .id(self.id)
            .test_support()
            // A status is announced when its text changes, which is what a
            // count is for. A badge that is not announced has no role and is
            // not in the accessibility tree.
            .when_some(accessibility_label, |this, label| {
                this.role(Role::Status).aria_label(label)
            })
            .flex_row_dir(cx)
            .flex_none()
            .items_center()
            .justify_center()
            .h(metrics.edge)
            .min_w(metrics.edge)
            .px(padding)
            .rounded(radius)
            .border(stroke)
            .border_color(match paint.stroke {
                Some(stroke) => border_on(paint.background, stroke),
                None => gpui_kit::transparent_black(),
            })
            .bg(paint.background)
            .text_color(paint.foreground)
            .when_some(before, |this, icon| this.child(icon))
            .when_some(label, |this, label| this.child(label))
            .when_some(after, |this, icon| this.child(icon))
            // Last, so the caller's styles win.
            .refine_style(&self.style)
    }
}
