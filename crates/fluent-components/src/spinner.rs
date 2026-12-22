//! Spinner: that something is under way, with no measure of how far.
//!
//! Fluent draws the ring as a filled square cut to a ring by a radial mask,
//! and the arc as a child masked to all but its first 105° and filled by two
//! 135° wedges that turn at different rates. GPUI has no masks, so here the
//! ring and the arc are paths: an annulus, and the part of it the wedges and
//! the mask leave, an annular sector whose ends are the same radial cuts.

use std::time::Duration;

use fluent_theme::{ActiveFluentTheme as _, FluentTheme};
use gpui_kit::base::{
    Easing, Keyframe, Keyframes, LogicalStyledExt as _, StyledExt as _, TestSupportExt as _,
};
use gpui_kit::{
    App, Bounds, ElementId, Hsla, InteractiveElement as _, IntoElement, ParentElement as _,
    PathBuilder, Pixels, Point, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    StyleRefinement, Styled, Window, canvas, div, point, prelude::FluentBuilder as _, px,
};

use crate::paint::{ReducedMotionFrame, paint_loop_progress};
use crate::{FluentSize, Sizable, Text, TextRole};

/// The parts a spinner observes, for tests and the reference suite.
pub mod part {
    /// The ring and its arc. `reference/cases/spinner.md` measures it as
    /// `spinner`.
    pub const SPINNER: &str = "spinner";
    /// The label's line box, measured as `label`.
    pub const LABEL: &str = "label";
}

/// What a spinner is drawn on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum SpinnerAppearance {
    /// The brand colour on a neutral surface.
    #[default]
    Primary,
    /// White, for a brand-coloured surface.
    Inverted,
}

/// How large a spinner is: its edge, from 16px to 44px in steps of 4px.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum SpinnerSize {
    /// 16px.
    ExtraTiny,
    /// 20px.
    Tiny,
    /// 24px.
    ExtraSmall,
    /// 28px.
    Small,
    /// 32px.
    #[default]
    Medium,
    /// 36px.
    Large,
    /// 40px.
    ExtraLarge,
    /// 44px.
    Huge,
}

/// Where a spinner's label is, from the ring.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SpinnerLabelPosition {
    /// After the ring, on the same line.
    #[default]
    After,
    /// Before the ring, on the same line.
    Before,
    /// Over the ring, centred.
    Above,
    /// Under the ring, centred.
    Below,
}

/// A ring with an arc that turns, and an optional label.
///
/// It is a progress indicator with no value, named by its label or by
/// [`Spinner::accessibility_label`]. Under reduced motion it stands still:
/// the ring with its arc at the length and place Fluent's own animation
/// gives it a quarter of the way through its turn, which reads as a spinner
/// without moving.
#[derive(IntoElement)]
#[must_use]
pub struct Spinner {
    id: ElementId,
    label: Option<SharedString>,
    label_position: SpinnerLabelPosition,
    appearance: SpinnerAppearance,
    size: SpinnerSize,
    accessibility_label: Option<SharedString>,
    style: StyleRefinement,
}

impl Spinner {
    /// A medium spinner with no label.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            label: None,
            label_position: SpinnerLabelPosition::default(),
            appearance: SpinnerAppearance::default(),
            size: SpinnerSize::default(),
            accessibility_label: None,
            style: StyleRefinement::default(),
        }
    }

    /// Shows a label beside the ring, which also names it.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Puts the label after the ring (the default), before it, above or
    /// below it.
    pub fn with_label_position(mut self, position: SpinnerLabelPosition) -> Self {
        self.label_position = position;
        self
    }

    /// Sets what the spinner is drawn on.
    pub fn with_appearance(mut self, appearance: SpinnerAppearance) -> Self {
        self.appearance = appearance;
        self
    }

    /// Sets the size on Fluent's own eight-step scale. [`Sizable`] sets it by
    /// the three common tiers instead.
    pub fn with_spinner_size(mut self, size: SpinnerSize) -> Self {
        self.size = size;
        self
    }

    /// Names the spinner for assistive technology, over its label.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// The name assistive technology reads: the accessibility label, or else
    /// the visible label.
    pub fn accessible_name(&self) -> Option<&SharedString> {
        self.accessibility_label.as_ref().or(self.label.as_ref())
    }
}

/// `Small` is the tiny spinner (20px), `Medium` the medium one (32px) and
/// `Large` the large one (36px).
impl Sizable for Spinner {
    fn with_size(self, size: FluentSize) -> Self {
        self.with_spinner_size(match size {
            FluentSize::Small => SpinnerSize::Tiny,
            FluentSize::Large => SpinnerSize::Large,
            _ => SpinnerSize::Medium,
        })
    }
}

impl Styled for Spinner {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// One turn of the ring, and of each of Fluent's keyframe sets.
const PERIOD: Duration = Duration::from_millis(1500);

/// The point of the turn the reference froze the animation at, a quarter,
/// and the frame a spinner shows under reduced motion.
const STILL_AT: f32 = 0.25;

/// The arc's tail is masked by `conic-gradient(transparent 105deg, white
/// 105deg)`: none of the first 105° of its turn shows.
const TAIL_HIDDEN: f32 = 105.;

/// Each of the tail's two wedges is `conic-gradient(color 135deg,
/// transparent 135deg)`.
const WEDGE: f32 = 135.;

/// The edges, from `useSpinnerStyles`: 4px apart.
const EDGES: [f32; 8] = [16., 20., 24., 28., 32., 36., 40., 44.];

/// How far in from the edge the ring's mask starts to show, at the sizes up
/// to `Small`, from `Medium` to `ExtraLarge`, and at `Huge`: the first stop
/// of `radial-gradient(closest-side, transparent calc(100% - Npx), white
/// calc(100% - (N-1)px), white calc(100% - 1px), transparent 100%)`.
const RING_FADE_STARTS: [f32; 3] = [3., 4., 5.];

/// The mask ramps from nothing to the ring's colour over a pixel at each
/// edge, so the ring's edges are where the ramps are half way: half a pixel
/// in from the outer edge, and half a pixel past where the inner ramp starts.
const RAMP_MIDDLE: f32 = 0.5;

impl SpinnerSize {
    fn index(self) -> usize {
        match self {
            Self::ExtraTiny => 0,
            Self::Tiny => 1,
            Self::ExtraSmall => 2,
            Self::Small => 3,
            Self::Medium => 4,
            Self::Large => 5,
            Self::ExtraLarge => 6,
            Self::Huge => 7,
        }
    }

    fn edge(self) -> Pixels {
        px(EDGES[self.index()])
    }

    /// The ring's inner and outer radii, from its centre.
    fn ring(self) -> (f32, f32) {
        let radius = EDGES[self.index()] / 2.;
        let fade = match self {
            Self::ExtraTiny | Self::Tiny | Self::ExtraSmall | Self::Small => RING_FADE_STARTS[0],
            Self::Medium | Self::Large | Self::ExtraLarge => RING_FADE_STARTS[1],
            Self::Huge => RING_FADE_STARTS[2],
        };
        (radius - fade + RAMP_MIDDLE, radius - RAMP_MIDDLE)
    }

    /// The label's type: Body 1 up to `Small`, Subtitle 2 to `ExtraLarge`,
    /// Subtitle 1 at `Huge`.
    fn text_role(self) -> TextRole {
        match self {
            Self::ExtraTiny | Self::Tiny | Self::ExtraSmall | Self::Small => TextRole::Body1,
            Self::Medium | Self::Large | Self::ExtraLarge => TextRole::Subtitle2,
            Self::Huge => TextRole::Subtitle1,
        }
    }
}

/// The ring's, the arc's and the label's colours.
#[derive(Clone, Copy)]
struct Paint {
    track: Hsla,
    arc: Hsla,
    label: Hsla,
}

impl Paint {
    /// The colours of `useSpinnerStyles`, each the one token that holds the
    /// measured value in all three themes.
    fn new(appearance: SpinnerAppearance, theme: &FluentTheme) -> Self {
        let c = &theme.colors;
        match appearance {
            SpinnerAppearance::Primary => Self {
                track: c.brand_stroke_2_contrast,
                arc: c.brand_stroke_1,
                label: c.neutral_foreground_1,
            },
            SpinnerAppearance::Inverted => Self {
                track: c.neutral_stroke_alpha_2,
                arc: c.neutral_foreground_static_inverted,
                label: c.neutral_foreground_static_inverted,
            },
        }
    }
}

/// `curveEasyEase`, the easing of each half of each of Fluent's turns.
fn easy_ease(theme: &FluentTheme) -> Easing {
    let curve = theme.curve.easy_ease;
    Easing::CubicBezier {
        x1: curve.x1,
        y1: curve.y1,
        x2: curve.x2,
        y2: curve.y2,
    }
}

/// Where the arc is at `progress` through a turn, as its start and end in
/// degrees clockwise from the top.
///
/// Fluent turns four things. The ring turns once, linearly. Its tail turns
/// from -135° through 0° to 225°, and the tail's two wedges from 0° out to
/// 105° and 225° and back, each half of the turn eased by
/// `cubic-bezier(0.33, 0, 0.67, 1)`, which is `curveEasyEase`. In the tail's
/// frame the wedges cover `[before, after + 135°]`, and the tail's mask hides
/// everything short of 105°.
fn arc_at(progress: f32, ease: &Easing) -> (f32, f32) {
    let turn = |from: f32, middle: f32, to: f32| {
        Keyframes::try_new([
            Keyframe::new(0., from).ease(ease.clone()),
            Keyframe::new(0.5, middle).ease(ease.clone()),
            Keyframe::new(1., to),
        ])
        .map(|frames| frames.sample(progress))
        .unwrap_or(from)
    };
    let ring = 360. * progress;
    let tail = turn(-135., 0., 225.);
    let before = turn(0., 105., 0.);
    let after = turn(0., 225., 0.);
    let start = before.max(TAIL_HIDDEN);
    let end = after.max(before) + WEDGE;
    (start + tail + ring, end + tail + ring)
}

/// The point at `radius` from `centre`, `degrees` clockwise from the top.
fn on_circle(centre: Point<Pixels>, radius: f32, degrees: f32) -> Point<Pixels> {
    let radians = degrees.to_radians();
    point(
        centre.x + px(radius * radians.sin()),
        centre.y - px(radius * radians.cos()),
    )
}

/// Paints the ring, and the arc over it from `start` to `end` degrees.
fn paint_ring(
    bounds: Bounds<Pixels>,
    (inner, outer): (f32, f32),
    (start, end): (f32, f32),
    paint: Paint,
    window: &mut Window,
) {
    let centre = bounds.center();

    // The ring: two circles, the space between them filled by the even-odd
    // rule.
    let mut ring = PathBuilder::fill();
    for radius in [outer, inner] {
        let radii = point(px(radius), px(radius));
        ring.move_to(on_circle(centre, radius, 0.));
        ring.arc_to(radii, px(0.), false, true, on_circle(centre, radius, 180.));
        ring.arc_to(radii, px(0.), false, true, on_circle(centre, radius, 360.));
        ring.close();
    }
    if let Ok(path) = ring.build() {
        window.paint_path(path, paint.track);
    }

    // The arc: along the outer circle, in along the end's radius, back along
    // the inner circle and out along the start's.
    let large = end - start > 180.;
    let mut arc = PathBuilder::fill();
    arc.move_to(on_circle(centre, outer, start));
    arc.arc_to(
        point(px(outer), px(outer)),
        px(0.),
        large,
        true,
        on_circle(centre, outer, end),
    );
    arc.line_to(on_circle(centre, inner, end));
    arc.arc_to(
        point(px(inner), px(inner)),
        px(0.),
        large,
        false,
        on_circle(centre, inner, start),
    );
    arc.close();
    if let Ok(path) = arc.build() {
        window.paint_path(path, paint.arc);
    }
}

impl RenderOnce for Spinner {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.fluent();
        let mut paint = Paint::new(self.appearance, theme);
        if let Some(ink) = crate::row::ink() {
            // Leave the rest of the circle clear so the arc remains visible.
            paint.track = theme.colors.transparent_background;
            paint.arc = ink;
            paint.label = ink;
        }
        let edge = self.size.edge();
        let ring = self.size.ring();

        let ease = easy_ease(theme);
        // GPUI's repeating animation requests frames during layout, before
        // the scroll clip is known. Schedule from paint instead, so a hidden
        // ring can't keep its whole view (and accessibility tree) redrawing.
        let face = canvas(
            |_, _, _| {},
            move |bounds, (), window, cx| {
                let Some(progress) = paint_loop_progress(
                    "turn",
                    bounds,
                    PERIOD,
                    ReducedMotionFrame::Still(STILL_AT),
                    window,
                    cx,
                ) else {
                    return;
                };
                paint_ring(bounds, ring, arc_at(progress, &ease), paint, window);
            },
        )
        .size_full();
        let spinner = div()
            .id(part::SPINNER)
            .test_support()
            .flex_none()
            .size(edge)
            .child(face);

        let label = self.label.clone().map(|label| {
            Text::new(label)
                .presentational(true)
                .with_id(part::LABEL)
                .with_role(self.size.text_role())
                .with_color(paint.label)
                .font_family(theme.font_family.clone())
                .font_features(theme.font_features.clone())
                // Beside the ring it wraps in the room the ring leaves.
                .min_w_0()
        });
        let name = self.accessible_name().cloned();
        let position = self.label_position;
        let label_first = matches!(
            position,
            SpinnerLabelPosition::Before | SpinnerLabelPosition::Above
        );

        let vertical = matches!(
            position,
            SpinnerLabelPosition::Above | SpinnerLabelPosition::Below
        );

        div()
            .id(self.id)
            .test_support()
            .role(Role::ProgressIndicator)
            .when_some(name, |this, name| this.aria_label(name))
            // A label can give way to a neighbour in a row. The ring cannot.
            .map(|this| match label {
                Some(_) => this.min_w(edge).max_w_full(),
                None => this.flex_none(),
            })
            .when(vertical, |this| this.flex().flex_col())
            .when(!vertical, |this| this.flex_row_dir(cx))
            .items_center()
            .justify_center()
            // Fluent's `gap: 8px`, `spacingHorizontalS`, in either direction.
            .gap(theme.spacing.horizontal.s)
            .map(|this| match label {
                Some(label) if label_first => this.child(label).child(spinner),
                Some(label) => this.child(spinner).child(label),
                None => this.child(spinner),
            })
            // Last, so the caller's styles win.
            .refine_style(&self.style)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: (f32, f32), b: (f32, f32)) -> bool {
        (a.0 - b.0).abs() < 0.01 && (a.1 - b.1).abs() < 0.01
    }

    /// At the reference's frozen time, a quarter of the way through the
    /// turn, the spinner has turned 90°, its tail -67.5° and the tail's
    /// wedges 52.5° and 112.5° (`reference/measurements/spinner.md`): the
    /// arc shows from 105° to 247.5° of the tail's turn, which is 127.5° to
    /// 270° on the screen. That is also the frame reduced motion shows.
    #[test]
    fn a_quarter_of_the_way_round_is_the_references_frame() {
        let ease = easy_ease(&FluentTheme::light());
        assert!(close(arc_at(STILL_AT, &ease), (127.5, 270.)));
    }

    /// The turn starts with the arc at its shortest, 30° up to the top, and
    /// ends where it started: the ring has turned once and the tail once
    /// more, two whole turns on.
    #[test]
    fn a_turn_ends_where_it_began() {
        let ease = easy_ease(&FluentTheme::light());
        let start = arc_at(0., &ease);
        assert!(close(start, (-30., 0.)));
        let end = arc_at(1., &ease);
        assert!(close((end.0 - 720., end.1 - 720.), start), "{end:?}");
    }

    /// Half way through, the arc is at its longest: the wedges are 120° apart
    /// and the mask hides the first 105°, leaving 255°.
    #[test]
    fn the_arc_is_longest_half_way_round() {
        let ease = easy_ease(&FluentTheme::light());
        let (start, end) = arc_at(0.5, &ease);
        assert!((end - start - 255.).abs() < 0.01, "{start} {end}");
    }
}
