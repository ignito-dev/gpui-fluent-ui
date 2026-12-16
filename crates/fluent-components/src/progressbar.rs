//! ProgressBar: how far along a task is, or that one is under way.

use std::rc::{Rc, Weak};
use web_time::{Duration, Instant};

use fluent_theme::{ActiveFluentTheme as _, FluentTheme};
use gpui_kit::base::{
    Easing, LayoutDirection, LogicalStyledExt as _, ObservedElement, Progress, StyledExt as _,
    TestSupportExt as _, Transition, transition,
};
use gpui_kit::{
    AnyElement, App, Bounds, Div, Element, ElementId, GlobalElementId, Hsla, InspectorElementId,
    InteractiveElement as _, IntoElement, LayoutId, ParentElement as _, PathBuilder, Pixels,
    RenderOnce, SharedString, Stateful, StyleRefinement, Styled, Window, canvas, div,
    linear_color_stop, linear_gradient, point, prelude::FluentBuilder as _, px, relative,
};

use crate::paint::is_visible;
use crate::{FluentSize, Sizable};

/// The element ids of a progress bar's parts, below the bar's own id.
///
/// With `test-support` each part is observed under its id, so a UI test or
/// the reference suite can find the box the part was laid out at.
pub mod part {
    /// The filled part of the track. `reference/cases/progressbar.md`
    /// measures it as `bar`.
    pub const BAR: &str = "bar";
}

/// What a determinate bar's fill says about the work.
///
/// In the High Contrast appearance every variant draws in the system highlight
/// colour, so colour alone does not carry status there; pair the bar with text
/// or an icon when the state matters.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ProgressBarColor {
    /// The brand colour: work under way.
    #[default]
    Brand,
    /// Red: the work failed.
    Error,
    /// Orange: the work needs attention.
    Warning,
    /// Green: the work succeeded.
    Success,
}

/// A progress bar's corners.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ProgressBarShape {
    /// Rounded ends on the track and the bar.
    #[default]
    Rounded,
    /// Square ends.
    Square,
}

/// How much of the track an indeterminate bar covers: Fluent's
/// `max-width: 33%`, a literal in `useProgressBarStyles` that no token holds.
/// Measured: `parts.bar.style.maxWidth` of `progressbar/…/indeterminate`.
const INDETERMINATE_WIDTH: f32 = 0.33;

/// How long the indeterminate bar takes to cross the track once: 3000ms,
/// which no duration token holds. Measured: the Motion section of
/// `reference/measurements/progressbar.md`.
const INDETERMINATE_PERIOD: Duration = Duration::from_millis(3000);

/// Where the indeterminate bar starts and ends a crossing, in its own
/// widths from the track's start: Fluent's `translate: -100%` and `300%`.
/// Measured: the Web Animation in the same Motion section.
const INDETERMINATE_FROM: f32 = -1.;
const INDETERMINATE_TO: f32 = 3.;

/// A Fluent 2 progress bar: how far along a task is, or that one is under
/// way.
///
/// The role, the range and the value assistive technology reads belong to
/// [`gpui_kit::base::Progress`]; this type owns the track, the bar, its
/// colours and the indeterminate sweep.
///
/// A bar with a [`value`](Self::value) is determinate and fills that share
/// of [`max`](Self::max). A bar without one is indeterminate: a third of the
/// track that crosses it every three seconds. Under reduced motion the
/// indeterminate bar stands still in the middle of the track, with its faded
/// ends, where no determinate bar can be.
///
/// The linear bar fills its container width. Use [`ring`](Self::ring) for
/// determinate progress in a compact square.
///
/// ```ignore
/// ProgressBar::new("upload")
///     .value(self.uploaded as f32)
///     .max(self.total as f32)
///     .accessibility_label("Uploading")
/// ```
#[derive(IntoElement)]
#[must_use]
pub struct ProgressBar {
    id: ElementId,
    value: Option<f32>,
    max: f32,
    color: ProgressBarColor,
    shape: ProgressBarShape,
    circular: bool,
    size: FluentSize,
    accessibility_label: Option<SharedString>,
    style: StyleRefinement,
}

impl ProgressBar {
    /// An indeterminate bar, until given a [`value`](Self::value).
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            value: None,
            max: 1.,
            color: ProgressBarColor::default(),
            shape: ProgressBarShape::default(),
            circular: false,
            size: FluentSize::default(),
            accessibility_label: None,
            style: StyleRefinement::default(),
        }
    }

    /// A determinate ring, filling clockwise from the top. The value is out
    /// of [`max`](Self::max), just as for a linear bar. For activity with no
    /// known value use `Spinner`.
    pub fn ring(id: impl Into<ElementId>, value: f32) -> Self {
        Self {
            circular: true,
            ..Self::new(id).value(value)
        }
    }

    /// Sets how far along the task is, out of [`max`](Self::max), and makes
    /// the bar determinate.
    pub fn value(mut self, value: f32) -> Self {
        self.value = Some(value);
        self
    }

    /// Sets the value a finished task has. It is 1 unless set, so that a
    /// value is a fraction.
    pub fn max(mut self, max: f32) -> Self {
        self.max = max;
        self
    }

    /// Whether the bar has no value to show.
    pub fn is_indeterminate(&self) -> bool {
        self.value.is_none()
    }

    /// The share of the track a determinate bar fills, from 0 to 1.
    pub fn fraction(&self) -> Option<f32> {
        let value = self.value?;
        if self.max > 0. && value.is_finite() {
            Some((value / self.max).clamp(0., 1.))
        } else {
            Some(0.)
        }
    }

    /// Sets the fill of a determinate bar. An indeterminate bar is in the
    /// brand colour whatever this is, as Fluent's is, and in the High Contrast
    /// appearance every colour resolves to the highlight colour.
    pub fn with_color(mut self, color: ProgressBarColor) -> Self {
        self.color = color;
        self
    }

    /// Sets the ends of a linear bar and its track. Rings ignore this setting.
    pub fn with_shape(mut self, shape: ProgressBarShape) -> Self {
        self.shape = shape;
        self
    }

    /// Names the bar for assistive technology. A progress bar has no text of
    /// its own, so every one needs this.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }
}

/// The thickness: 2px at `Medium`, which `Small` shares because Fluent
/// publishes no thinner bar, and 4px at `Large`. The ring diameter matches
/// the control height at each size.
impl Sizable for ProgressBar {
    fn with_size(mut self, size: FluentSize) -> Self {
        self.size = size;
        self
    }
}

impl Styled for ProgressBar {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

fn thickness(size: FluentSize, theme: &FluentTheme) -> Pixels {
    match size {
        FluentSize::Small | FluentSize::Medium => theme.stroke.thick,
        FluentSize::Large => theme.stroke.thickest,
    }
}

fn fill(color: ProgressBarColor, theme: &FluentTheme) -> Hsla {
    let c = &theme.colors;
    // Forced colours collapse every fill to the system highlight, and the
    // status colours would otherwise be white on the white track.
    if theme.appearance.is_high_contrast() {
        return c.compound_brand_background;
    }
    match color {
        ProgressBarColor::Brand => c.compound_brand_background,
        ProgressBarColor::Error => c.palette_red_background_3,
        ProgressBarColor::Warning => c.palette_dark_orange_background_3,
        ProgressBarColor::Success => c.palette_green_background_3,
    }
}

impl RenderOnce for ProgressBar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let fraction = self.fraction();
        let theme = cx.fluent();
        let high_contrast = theme.appearance.is_high_contrast();
        // The forced-colours track is the page foreground, and the bar's
        // outline and fill edge are the page background.
        let track = if high_contrast {
            theme.colors.neutral_foreground_1
        } else {
            theme.colors.neutral_background_6
        };
        let edge = theme.colors.neutral_background_1;
        let thin = theme.stroke.thin;
        let rtl = LayoutDirection::global(cx).is_rtl();
        let radius = match self.shape {
            // 4px, which a 2px or 4px bar rounds down to half its height.
            ProgressBarShape::Rounded => theme.radius.medium,
            ProgressBarShape::Square => theme.radius.none,
        };
        let thickness = thickness(self.size, theme);
        let determinate_fill = fill(self.color, theme);
        let indeterminate_fill = fill(ProgressBarColor::Brand, theme);
        // Fluent's `transition: width 0.3s ease`. 300ms is `durationSlow`;
        // `ease` is the CSS keyword, which no curve token holds.
        let value_transition = Transition::new(theme.duration.slow).easing(Easing::Ease);
        let reduce_motion = cx.reduce_motion();

        // Base adopts the new value immediately under reduced motion.
        let shown = fraction.map(|value| {
            transition(
                (self.id.clone(), "value"),
                value,
                value_transition,
                window,
                cx,
            )
        });
        let progress = Progress::new(self.id)
            // Base reports a percentage of a fixed 0 to 100 range.
            .value(fraction.unwrap_or(0.) * 100.)
            .indeterminate(fraction.is_none())
            .when_some(self.accessibility_label, |this, label| {
                this.accessibility_label(label)
            })
            .relative();

        let bar = match shown {
            Some(shown) => {
                if self.circular {
                    let diameter = self.size.control_height();
                    let outline = high_contrast.then_some((edge, thin));
                    return progress
                        .size(diameter)
                        .flex_none()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(ring(thickness, shown, track, determinate_fill, outline))
                        .refine_style(&self.style);
                }
                let partial = shown > 0. && shown < 1.;
                div()
                    .id(part::BAR)
                    .test_support()
                    .relative()
                    .h_full()
                    .w(relative(shown))
                    .rounded(radius)
                    .bg(determinate_fill)
                    // The white track against the cyan bar is 1.46:1: the
                    // moving edge needs its own line to be read.
                    .when(high_contrast && partial, |bar| {
                        let separator = div().absolute().top_0().bottom_0().w(thin).bg(edge);
                        bar.child(if rtl {
                            separator.left_0()
                        } else {
                            separator.right_0()
                        })
                    })
                    .into_any_element()
            }
            None => {
                let bar = indeterminate_bar(indeterminate_fill, radius);
                if reduce_motion {
                    // Still, and in the middle: a bar that starts at neither
                    // end and fades at both is not a value.
                    bar.left(relative((1. - INDETERMINATE_WIDTH) / 2.))
                        .into_any_element()
                } else {
                    // Fluent's Web Animation on `translate`, linear, forever.
                    // Schedule the next frame from paint, where the track's
                    // clip is known, so a hidden bar does not keep its view
                    // (and accessibility tree) redrawing.
                    IndeterminateSweep {
                        bar: Some(bar),
                        rtl,
                    }
                    .into_any_element()
                }
            }
        };

        // Base's `ProgressTrack` and `ProgressIndicator` are bare boxes with
        // no identity. In Fluent the root is the track's box, so Base's root
        // is styled as it, and the track and the bar are boxes of this
        // layer's: the bar is observed under `part::BAR`.
        let track_box = div()
            .absolute()
            .inset_0()
            .flex_row_dir(cx)
            .overflow_hidden()
            .rounded(radius)
            .bg(track)
            .child(bar);
        progress
            .w_full()
            .h(thickness)
            .flex_none()
            .child(track_box)
            // Outside the track, so the bar keeps its thickness.
            .when(high_contrast, |this| {
                let outline_radius = match self.shape {
                    ProgressBarShape::Rounded => radius + thin,
                    ProgressBarShape::Square => radius,
                };
                this.child(
                    div()
                        .absolute()
                        .inset(-thin)
                        .rounded(outline_radius)
                        .border(thin)
                        .border_color(edge),
                )
            })
            // Last, so the caller's styles win.
            .refine_style(&self.style)
    }
}

/// Use a continuous border for both endpoints. A path with coincident
/// endpoints cannot distinguish an empty arc from a complete turn.
fn ring(
    thickness: Pixels,
    shown: f32,
    track: Hsla,
    fill: Hsla,
    outline: Option<(Hsla, Pixels)>,
) -> impl IntoElement {
    let circle = |inset, width, color| {
        div()
            .absolute()
            .inset(inset)
            .rounded_full()
            .border(width)
            .border_color(color)
    };
    div()
        .id(part::BAR)
        .test_support()
        .relative()
        .size_full()
        .flex_none()
        .when_some(outline, |this, (edge, thin)| {
            this.child(circle(-thin, thickness + thin * 2., edge))
        })
        .when(shown == 0. || shown >= 1., |this| {
            this.child(circle(
                px(0.),
                thickness,
                if shown >= 1. { fill } else { track },
            ))
        })
        .when(shown > 0. && shown < 1., |this| {
            this.child(
                canvas(
                    |_, _, _| {},
                    move |bounds, (), window, _| {
                        use std::f32::consts::{PI, TAU};
                        let centre = bounds.center();
                        let radius = (bounds.size.width.min(bounds.size.height) - thickness) / 2.;
                        if radius <= px(0.) {
                            return;
                        }
                        let at = |angle: f32, r: Pixels| {
                            point(centre.x + r * angle.sin(), centre.y - r * angle.cos())
                        };
                        let end = shown * TAU;
                        // Split at half a turn so nearly complete arcs keep distinct
                        // endpoints even at large window coordinates.
                        for (start, stop, color) in [(0., end, fill), (end, TAU, track)] {
                            let mut arc = PathBuilder::stroke(thickness);
                            arc.move_to(at(start, radius));
                            if start < PI && stop > PI {
                                arc.arc_to(
                                    point(radius, radius),
                                    px(0.),
                                    false,
                                    true,
                                    at(PI, radius),
                                );
                            }
                            arc.arc_to(
                                point(radius, radius),
                                px(0.),
                                false,
                                true,
                                at(stop, radius),
                            );
                            if let Ok(path) = arc.build() {
                                window.paint_path(path, color);
                            }
                        }
                        // Separate the highlight from the foreground at both ends.
                        if let Some((edge, thin)) = outline {
                            let mut lines = PathBuilder::stroke(thin);
                            for angle in [0., end] {
                                lines.move_to(at(angle, radius - thickness / 2.));
                                lines.line_to(at(angle, radius + thickness / 2.));
                            }
                            if let Ok(path) = lines.build() {
                                window.paint_path(path, edge);
                            }
                        }
                    },
                )
                .size_full(),
            )
        })
}

/// The indeterminate bar at the track's start: a third of the track in the
/// fill, fading to the track's colour at both ends.
///
/// Fluent paints one gradient over the fill: the track's colour at 0%, clear
/// at 50%, the track's colour at 100%. The bar is always on the track, so the
/// same colours are the fill fading in from nothing and out again, over the
/// track: the track's colour covering a share of the fill is the fill
/// covering the rest of the track. That is one layer, where an overlay over
/// a fill is two, each anti-aliased at the rounded ends on its own, with the
/// fill showing through their edge pixels.
///
/// GPUI's gradient has two stops (`gpui-pre` 0.3.16 `src/color.rs:865`), so
/// the bar is two halves. Each keeps one colour and changes only its alpha:
/// between two different colours GPUI's shader mixes in sRGB and then
/// converts the mixture as if it were linear (`gpui-pre-wgpu` 0.3.16
/// `src/shaders.wgsl:480`), which darkens the middle of the ramp.
fn indeterminate_bar(fill: Hsla, radius: Pixels) -> ObservedElement<Stateful<Div>> {
    let clear = Hsla { a: 0., ..fill };
    let half = |from: Hsla, to: Hsla| {
        div()
            .flex_1()
            .h_full()
            // 90 degrees is CSS's `to right`.
            .bg(linear_gradient(
                90.,
                linear_color_stop(from, 0.),
                linear_color_stop(to, 1.),
            ))
    };
    div()
        .id(part::BAR)
        .test_support()
        .absolute()
        .top_0()
        .h_full()
        .w(relative(INDETERMINATE_WIDTH))
        .flex()
        .child(half(clear, fill).rounded_l(radius))
        .child(half(fill, clear).rounded_r(radius))
}

/// Positions an indeterminate bar across its track and schedules the next
/// animation frame from paint only while the track intersects the active clip.
///
/// The wrapper fills the track (`size_full`) so its paint bounds are the
/// track's own box rather than the bar's (at `progress == 0` the bar sits
/// one width before the track's start, outside the track's `overflow_hidden`).
struct IndeterminateSweep {
    bar: Option<ObservedElement<Stateful<Div>>>,
    rtl: bool,
}

impl Element for IndeterminateSweep {
    type RequestLayoutState = (AnyElement, Rc<Instant>);
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        Some("sweep".into())
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        global_id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let global_id = global_id.expect("IndeterminateSweep has an element id");
        let now = cx.background_executor().now();
        // A uniform list lays out its measurement row even when it never
        // paints that row. Only a visible paint may keep the clock alive
        // across frames. Layout keeps a weak reference under the same id.
        let start = window.with_element_state::<Weak<Instant>, _>(global_id, |previous, _| {
            let start = previous
                .and_then(|clock| clock.upgrade())
                .unwrap_or_else(|| Rc::new(now));
            let clock = Rc::downgrade(&start);
            (start, clock)
        });
        // Match Animation::repeat(), including its first endpoint at 3s.
        let mut progress = (now - *start).as_secs_f32() / INDETERMINATE_PERIOD.as_secs_f32();
        if progress > 1. {
            progress %= 1.;
        }
        let offset = INDETERMINATE_FROM + (INDETERMINATE_TO - INDETERMINATE_FROM) * progress;
        let shift = relative(INDETERMINATE_WIDTH * offset);
        let bar = self.bar.take().expect("request_layout runs once");
        let bar = if self.rtl {
            bar.right(shift)
        } else {
            bar.left(shift)
        };
        let mut container = div().relative().size_full().child(bar).into_any_element();
        let layout_id = container.request_layout(window, cx);
        (layout_id, (container, start))
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        (container, _): &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) {
        container.prepaint(window, cx);
    }

    fn paint(
        &mut self,
        global_id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        (container, start): &mut Self::RequestLayoutState,
        _prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let global_id = global_id.expect("IndeterminateSweep has an element id");
        if !is_visible(bounds, window) {
            return;
        }
        window.with_element_state::<Rc<Instant>, _>(global_id, |_, _| ((), Rc::clone(start)));
        window.request_animation_frame();
        container.paint(window, cx);
    }
}
