//! Skeleton and SkeletonItem: placeholders in the shape of content that is
//! still loading.

use std::time::Duration;

use fluent_theme::ActiveFluentTheme as _;
use gpui_kit::base::{
    Easing, Keyframe, Keyframes, LayoutDirection, StyledExt as _, TestSupportExt as _,
};
use gpui_kit::{
    AnyElement, App, Bounds, ContentMask, ElementId, Hsla, InteractiveElement as _, IntoElement,
    ParentElement, Pixels, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    StyleRefinement, Styled, Window, canvas, div, fill, linear_color_stop, linear_gradient, point,
    prelude::FluentBuilder as _, px,
};
use smallvec::SmallVec;

use crate::paint::{ReducedMotionFrame, paint_loop_progress};

/// The element ids of a skeleton item's parts, below the item's own id.
///
/// With `test-support` each part is observed under its id, so a UI test or
/// the reference suite can find the box the part was laid out at.
pub mod part {
    /// The layer the wave or the pulse is painted in, over the whole item.
    /// `reference/cases/skeleton.md` measures it as `overlay`, the item's
    /// `::after`.
    pub const OVERLAY: &str = "overlay";
}

/// The shape of a skeleton item.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum SkeletonShape {
    /// As wide as its container and [`size`](SkeletonItem::with_item_size) tall,
    /// with rounded corners: a line of text.
    #[default]
    Rectangle,
    /// A disc [`size`](SkeletonItem::with_item_size) across: an avatar.
    Circle,
    /// A square [`size`](SkeletonItem::with_item_size) across, with square
    /// corners: an image or an icon.
    Square,
}

/// What a skeleton item is painted on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum SkeletonAppearance {
    /// Opaque greys, for a skeleton on the page's own background.
    #[default]
    Opaque,
    /// See-through greys, for a skeleton on any other background.
    Translucent,
}

/// How a skeleton item says it is still loading.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum SkeletonAnimation {
    /// A lighter band that sweeps across the item.
    #[default]
    Wave,
    /// The item fades out a little and back.
    Pulse,
}

/// How long the wave takes to cross an item once: Fluent's 3s, which no
/// duration token holds. Measured: the Motion section of
/// `reference/measurements/skeleton.md`, and `frozen.animations[].durationMs`
/// of `reference/manifests/skeleton.json`.
const WAVE_PERIOD: Duration = Duration::from_millis(3000);

/// Where the wave starts and ends a crossing, in item widths from the item's
/// start: Fluent's `translate(-100%)` and `translate(100%)`.
const WAVE_FROM: f32 = -1.;
const WAVE_TO: f32 = 1.;

/// How long one pulse takes, out and back: Fluent's 1s, which no duration
/// token holds. Measured as the wave's period is.
const PULSE_PERIOD: Duration = Duration::from_millis(1000);

/// How far a pulse fades the item: to Fluent's `opacity: 0.4`, half way
/// through. Measured: `after.opacity` of every `skeleton/…/pulse/…` case,
/// which the reference froze at that moment.
const PULSE_LOW: f32 = 0.4;

/// A Fluent 2 skeleton: a placeholder for content that is still loading.
///
/// The skeleton is the container assistive technology reads: a progress
/// indicator, named with [`accessibility_label`](Self::accessibility_label).
/// Its children are [`SkeletonItem`]s, laid out as the content they stand in
/// for will be. It has no layout of its own, so it is styled like any box:
///
/// ```ignore
/// Skeleton::new("profile")
///     .accessibility_label("Loading profile")
///     .flex()
///     .gap_3()
///     .child(SkeletonItem::new("avatar").with_shape(SkeletonShape::Circle).with_item_size(px(48.)))
///     .child(SkeletonItem::new("name").with_item_size(px(16.)))
/// ```
#[derive(IntoElement)]
#[must_use]
pub struct Skeleton {
    id: ElementId,
    accessibility_label: Option<SharedString>,
    children: SmallVec<[AnyElement; 2]>,
    style: StyleRefinement,
}

impl Skeleton {
    /// An empty skeleton, until given items.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            accessibility_label: None,
            children: SmallVec::new(),
            style: StyleRefinement::default(),
        }
    }

    /// Names what is loading, for assistive technology. A skeleton has no
    /// text of its own, so every one needs this.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }
}

impl ParentElement for Skeleton {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Styled for Skeleton {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Skeleton {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .id(self.id)
            .test_support()
            // Fluent's `role="progressbar"`. Its `aria-busy` has no setter in
            // GPUI's accessibility API.
            .role(Role::ProgressIndicator)
            .when_some(self.accessibility_label, |this, label| {
                this.aria_label(label)
            })
            .children(self.children)
            // Last, so the caller's styles win.
            .refine_style(&self.style)
    }
}

/// One placeholder shape of a [`Skeleton`].
///
/// Fluent's items take their appearance and animation from the skeleton
/// around them; GPUI has no context an element can read its ancestors' props
/// through, so each item is told its own.
///
/// The wave and the pulse follow the app's clock. Under reduced motion an
/// item stands still: the wave is not shown, and a pulsing item is at its
/// full colour, as Fluent's are once their one 0.01ms iteration has run.
#[derive(IntoElement)]
#[must_use]
pub struct SkeletonItem {
    id: ElementId,
    shape: SkeletonShape,
    size: Pixels,
    appearance: SkeletonAppearance,
    animation: SkeletonAnimation,
    style: StyleRefinement,
}

impl SkeletonItem {
    /// A 16px rectangle, waving, on opaque greys.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            shape: SkeletonShape::default(),
            // Fluent's default `size`.
            size: px(16.),
            appearance: SkeletonAppearance::default(),
            animation: SkeletonAnimation::default(),
            style: StyleRefinement::default(),
        }
    }

    /// Sets the item's shape.
    pub fn with_shape(mut self, shape: SkeletonShape) -> Self {
        self.shape = shape;
        self
    }

    /// Sets Fluent's `size`: a rectangle's height, or a circle's or a
    /// square's width and height. 16px unless set.
    pub fn with_item_size(mut self, size: impl Into<Pixels>) -> Self {
        self.size = size.into();
        self
    }

    /// Sets what the item is painted on.
    pub fn with_appearance(mut self, appearance: SkeletonAppearance) -> Self {
        self.appearance = appearance;
        self
    }

    /// Sets how the item says it is still loading.
    pub fn with_animation(mut self, animation: SkeletonAnimation) -> Self {
        self.animation = animation;
        self
    }

    /// The item's shape.
    pub fn shape(&self) -> SkeletonShape {
        self.shape
    }

    /// The size set with [`with_item_size`](Self::with_item_size). Named so
    /// as not to be hidden by [`Styled::size`], which a caller with `Styled`
    /// in scope would otherwise call.
    pub fn item_size(&self) -> Pixels {
        self.size
    }

    /// What the item is painted on.
    pub fn appearance(&self) -> SkeletonAppearance {
        self.appearance
    }

    /// How the item says it is still loading.
    pub fn animation(&self) -> SkeletonAnimation {
        self.animation
    }
}

impl Styled for SkeletonItem {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// What the overlay paints over the item, at one moment.
#[derive(Clone, Copy, Debug)]
enum Overlay {
    /// A band from `peak` at its middle to clear at both ends, one item wide,
    /// its start `offset` item widths from the item's start.
    Wave { offset: f32, peak: Hsla },
    /// One colour over the whole item, and over it a band like the wave's,
    /// still, across the whole item.
    Pulse { color: Hsla, band: Option<Hsla> },
}

/// Parameters for sampling a skeleton item's overlay animation during paint.
#[derive(Clone, Copy)]
enum OverlayMotion {
    Wave {
        rtl: bool,
        peak: Hsla,
    },
    Pulse {
        appearance: SkeletonAppearance,
        stencil: Hsla,
    },
}

impl RenderOnce for SkeletonItem {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.fluent();
        let colors = &theme.colors;
        let rectangle_radius = theme.radius.medium;
        let radius = match self.shape {
            SkeletonShape::Rectangle => theme.radius.medium,
            SkeletonShape::Circle => theme.radius.circular,
            SkeletonShape::Square => theme.radius.none,
        };
        // Fluent's stencils: the item's grey, and the wave's lighter one. A
        // translucent item is the see-through first stencil, and its wave
        // that stencil again over it.
        let (stencil, wave_peak) = match self.appearance {
            SkeletonAppearance::Opaque => (colors.neutral_stencil_1, colors.neutral_stencil_2),
            SkeletonAppearance::Translucent => (
                colors.neutral_stencil_1_alpha,
                colors.neutral_stencil_1_alpha,
            ),
        };

        let rtl = LayoutDirection::global(cx).is_rtl();
        let motion = match self.animation {
            SkeletonAnimation::Wave => OverlayMotion::Wave {
                rtl,
                peak: wave_peak,
            },
            SkeletonAnimation::Pulse => OverlayMotion::Pulse {
                appearance: self.appearance,
                stencil,
            },
        };

        // Fluent paints the item's grey on the item itself only for the wave:
        // a pulsing item's grey is its `::after`, which the pulse fades.
        let base = match self.animation {
            SkeletonAnimation::Wave => Some(stencil),
            SkeletonAnimation::Pulse => None,
        };

        div()
            .id(self.id)
            .test_support()
            .relative()
            .flex_none()
            .map(|this| match self.shape {
                SkeletonShape::Rectangle => this.w_full().h(self.size),
                SkeletonShape::Circle | SkeletonShape::Square => this.size(self.size),
            })
            .rounded(radius)
            .when_some(base, |this, base| this.bg(base))
            .child(overlay_layer(motion, self.shape, rectangle_radius))
            // Last, so the caller's styles win.
            .refine_style(&self.style)
    }
}

/// The overlay of a pulsing item `opacity` of the way through its fade.
///
/// Fluent's `::after` is the stencil, and for a translucent item a band from
/// clear to the stencil and back over it, the two faded together to
/// `opacity`. GPUI fades an element's colours, not a group of them: so the
/// stencil is painted at `opacity` of its alpha, and the band at the alpha
/// that, over that, comes to what the faded pair is. The pair's alpha at a
/// point where the band's is `g` is `opacity * (a + g * (1 - a))`, for a
/// stencil of alpha `a`; over the faded stencil, `opacity * a`, a band of
/// alpha `k * g` comes to the same where `k = opacity * (1 - a) / (1 -
/// opacity * a)`. That is linear in `g`, so the band is a gradient too.
fn pulse(appearance: SkeletonAppearance, stencil: Hsla, opacity: f32) -> Overlay {
    let alpha = stencil.a;
    let color = Hsla {
        a: alpha * opacity,
        ..stencil
    };
    let band = match appearance {
        SkeletonAppearance::Opaque => None,
        SkeletonAppearance::Translucent => {
            let covered = alpha * opacity;
            let band = if covered < 1. {
                opacity * (1. - alpha) / (1. - covered) * alpha
            } else {
                0.
            };
            Some(Hsla { a: band, ..stencil })
        }
    };
    Overlay::Pulse { color, band }
}

/// The overlay, observed as [`part::OVERLAY`], over the whole item.
///
/// It is painted and not laid out: the band's halves are cut where they meet
/// with a content mask, and every quad is the item's own bounds, which are on
/// whole pixels. Boxes of a fraction of the item's width would each be moved
/// to whole pixels by layout (`gpui-pre` 0.3.16 `src/taffy.rs:665`), and the
/// gradient in each with them.
///
/// Sampling and scheduling happen here in paint so a clipped item does no
/// overlay work and stops requesting frames until it re-enters view.
fn overlay_layer(
    motion: OverlayMotion,
    shape: SkeletonShape,
    rectangle_radius: Pixels,
) -> impl IntoElement {
    div()
        .id(part::OVERLAY)
        .test_support()
        .absolute()
        .inset_0()
        .child(
            canvas(
                |_, _, _| {},
                move |bounds, _, window, cx| {
                    let overlay = match motion {
                        OverlayMotion::Wave { rtl, peak } => {
                            // Fluent's keyframes on `transform`, eased in and out, forever.
                            // Under reduced motion `progress == 1.0` lands on `to`, where
                            // the band sits past the item's end and nothing of it shows.
                            let Some(progress) = paint_loop_progress(
                                "wave",
                                bounds,
                                WAVE_PERIOD,
                                ReducedMotionFrame::LastKeyframe,
                                window,
                                cx,
                            ) else {
                                return;
                            };
                            let (from, to) = if rtl {
                                (WAVE_TO, WAVE_FROM)
                            } else {
                                (WAVE_FROM, WAVE_TO)
                            };
                            let offset = Keyframes::try_new([
                                Keyframe::new(0., from).ease(Easing::EaseInOut),
                                Keyframe::new(1., to),
                            ])
                            .expect("two frames at 0 and 1")
                            .sample(progress);
                            Overlay::Wave { offset, peak }
                        }
                        OverlayMotion::Pulse {
                            appearance,
                            stencil,
                        } => {
                            // Fluent's keyframes on `opacity`: 1, 0.4, 1, each half eased
                            // in and out, forever. Under reduced motion `progress == 1.0`
                            // lands on the last frame, 1.
                            let Some(progress) = paint_loop_progress(
                                "pulse",
                                bounds,
                                PULSE_PERIOD,
                                ReducedMotionFrame::LastKeyframe,
                                window,
                                cx,
                            ) else {
                                return;
                            };
                            let opacity = Keyframes::try_new([
                                Keyframe::new(0., 1.).ease(Easing::EaseInOut),
                                Keyframe::new(0.5, PULSE_LOW).ease(Easing::EaseInOut),
                                Keyframe::new(1., 1.),
                            ])
                            .expect("frames from 0 to 1")
                            .sample(progress);
                            pulse(appearance, stencil, opacity)
                        }
                    };
                    let radius = match shape {
                        SkeletonShape::Rectangle => rectangle_radius,
                        SkeletonShape::Circle => bounds.size.width.min(bounds.size.height) / 2.,
                        SkeletonShape::Square => px(0.),
                    };
                    paint_overlay(overlay, bounds, radius, window);
                },
            )
            .size_full(),
        )
}

/// Paints `overlay` over `bounds`, with corners of `radius`.
fn paint_overlay(overlay: Overlay, bounds: Bounds<Pixels>, radius: Pixels, window: &mut Window) {
    match overlay {
        Overlay::Wave { offset, peak } => paint_band(bounds, radius, offset, peak, window),
        Overlay::Pulse { color, band } => {
            if color.a > 0. {
                window.paint_quad(fill(bounds, color).corner_radii(radius));
            }
            if let Some(band) = band.filter(|band| band.a > 0.) {
                paint_band(bounds, radius, 0., band, window);
            }
        }
    }
}

/// Paints a band one item wide, `offset` item widths from the item's start:
/// clear at both ends and `peak` in the middle, as Fluent's
/// `linear-gradient(to right, clear 0%, peak 50%, clear 100%)`.
///
/// GPUI's gradient has two stops (`gpui-pre` 0.3.16 `src/color.rs:865`), so
/// the band is two quads, each the whole item, cut where they meet: one from
/// clear to the peak, and past the peak at the peak, and one from the peak to
/// clear. A stop may be outside the quad, and the gradient is the colour of
/// the nearer stop beyond it, so each quad is clear where the band does not
/// reach. Each keeps one colour and changes only its alpha: between two
/// different colours GPUI's shader mixes in sRGB and then converts the
/// mixture as if it were linear (`gpui-pre-wgpu` 0.3.16 `src/shaders.wgsl:480`).
fn paint_band(
    bounds: Bounds<Pixels>,
    radius: Pixels,
    offset: f32,
    peak: Hsla,
    window: &mut Window,
) {
    // A band wholly off the item: where the wave starts and ends, and where
    // it rests under reduced motion.
    if offset >= 1. || offset <= -1. {
        return;
    }
    let clear = Hsla { a: 0., ..peak };
    let middle = offset + 0.5;
    let width = bounds.size.width;
    let split = bounds.left() + width * middle.clamp(0., 1.);
    let halves = [
        (bounds.left(), split, (clear, offset), (peak, middle)),
        (split, bounds.right(), (peak, middle), (clear, offset + 1.)),
    ];
    for (left, right, from, to) in halves {
        // A half with nothing of the item under it.
        if right <= left {
            continue;
        }
        let mask = ContentMask {
            bounds: Bounds::from_corners(point(left, bounds.top()), point(right, bounds.bottom())),
        };
        window.with_content_mask(Some(mask), |window| {
            window.paint_quad(
                fill(
                    bounds,
                    // 90 degrees is CSS's `to right`.
                    linear_gradient(
                        90.,
                        linear_color_stop(from.0, from.1),
                        linear_color_stop(to.0, to.1),
                    ),
                )
                .corner_radii(radius),
            );
        });
    }
}
