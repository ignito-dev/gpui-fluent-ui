//! ProgressBar cases.

use fluent_gallery::case::Case;
use fluent_gallery::pages::Page;
use fluent_snapshot::reference::{self, Reference};
use fluent_snapshot::{Corner, CornerModel, Layer, PixelRect, View, fit_corner_radius};
use gpui_fluent_ui::component::progressbar::part;
use gpui_fluent_ui::theme::FluentAppearance;
use image::Rgba;

use crate::checks::{
    BLEND_TOLERANCE, BoxModel, CaseResult, Expected, Recorder, Subject, check_outside, css_color,
    distance, length, over, tolerance_for,
};
use crate::suite::{self, Worker};

/// One progress bar case. An indeterminate bar is captured at the time the
/// reference froze its animation, with motion on; a determinate one settled,
/// under reduced motion, as every other case is.
pub fn case(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
) -> CaseResult {
    let name = case.name().clone();
    let check =
        |rec: &mut Recorder,
         subject: &Subject<'_>,
         expected: &Expected,
         reference: Option<&Reference>| { check(rec, subject, expected, reference, &name) };
    if !name.ends_with("/indeterminate") {
        return suite::control(worker, page, case, theme, check);
    }
    let frozen_at = reference::component("progressbar")
        .and_then(|component| component.manifest().frozen_at())
        .unwrap_or_default();
    // The clock is moved in the session: `Worker::capture` opens one through
    // `Harness::session`, which leaves `Spec::advance` to its caller.
    let spec = suite::spec(theme, case).reduce_motion(false);
    let capture = worker.session(spec, page, case, |session| {
        session.advance(frozen_at)?;
        session.capture()
    });
    suite::checked(case, theme, capture, check)
}

/// How far a box whose width is a percentage may be from the reference's,
/// in pixels at 1x.
///
/// GPUI puts every box's outer edges on whole device pixels after layout
/// (gpui-pre 0.3.16 `src/taffy.rs:665`, `layout_bounds`). A length the
/// stylesheet gives in pixels is whole already; a percentage is not: the
/// indeterminate bar is 33% of 240px, 79.2px, which Chromium lays out as
/// 79.19px and GPUI as 79px. Rounding to the nearest pixel moves an edge by
/// half a pixel at most.
const SNAPPED_WIDTH: f32 = 0.5;

/// How far a pixel of a gradient may be from the colour the gradient's stops
/// give it there, in levels per channel.
///
/// GPUI's gradient shader dithers its output to hide banding, by up to a
/// level in each colour channel and a level and a half of alpha
/// (gpui-pre-wgpu 0.3.16 `src/shaders.wgsl:485`; the Metal renderer's is the
/// same, gpui-pre-apple 0.3.16 `src/shaders.metal:1307`), and the blend of
/// the dithered colour over the fill rounds once more: [`BLEND_TOLERANCE`]
/// beyond the dither. The two renderers compute the gradient alike: across
/// every pixel of every indeterminate case, Linux and macOS are at most a
/// level apart, and two only in an anti-aliased corner.
const GRADIENT_TOLERANCE: u8 = 2 + BLEND_TOLERANCE;

/// Checks one progress bar against the reference's record of it.
pub fn check(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    // Nothing here is read from the PNG: a bar has no text or glyph.
    _: Option<&Reference>,
    name: &str,
) {
    let view = &subject.view;
    let indeterminate = name.ends_with("/indeterminate");

    rec.px("width", expected.size.0, subject.width);
    rec.px("height", expected.size.1, subject.height);

    let Some(record) = expected.part_record("bar") else {
        rec.fail("bar", "a part of the case", "not in the manifest");
        return;
    };
    let Some(bar) = subject.part(part::BAR) else {
        rec.fail(
            "bar",
            "a part of the control",
            "no one element observed as `bar`",
        );
        return;
    };
    if let Some((x, y)) = record.position {
        rec.px("bar.x", x, bar.x);
        rec.px("bar.y", y, bar.y);
    }
    if indeterminate {
        rec.px_within("bar.width", record.size.0, bar.width, SNAPPED_WIDTH);
    } else {
        rec.px("bar.width", record.size.0, bar.width);
    }
    rec.px("bar.height", record.size.1, bar.height);

    let root = subject.rect();
    let ground = subject.ground;
    let model = BoxModel::from_style(&expected.style, root, ground);
    let track = model.fill;
    let bar_style = &record.style;
    let bar_fill = over(css_color(bar_style, "backgroundColor"), track);
    let middle = root.height / 2;
    let bar_right = bar.right().round() as i64;

    // The track, where the bar leaves it showing: half way along the rest.
    if bar_right < root.width - 2 {
        let x = (bar_right + root.width) / 2;
        rec.color(
            "backgroundColor",
            track,
            view.pixel(x, middle),
            model.fill_tolerance,
        );
    }

    // The bar: one fill, or the fill under a gradient from the track's
    // colour at each end to nothing in the middle.
    if indeterminate {
        let ends = radius_of(bar_style, root.height);
        check_gradient(rec, view, bar_style, track, bar, middle, ends);
    } else if bar_right > 2 {
        rec.color(
            "bar.backgroundColor",
            bar_fill,
            view.pixel(bar_right / 2, middle),
            tolerance_for(css_color(bar_style, "backgroundColor")),
        );
    }

    // The corners: the track's, in whatever colour is at each, and the
    // bar's own where it ends on the track.
    let radius = |style: &fluent_snapshot::reference::Style, rect: PixelRect| {
        let limit = (rect.width.min(rect.height) as f32 / 2.).floor();
        length(style, "borderTopLeftRadius").min(limit)
    };
    let track_radius = radius(&expected.style, root);
    let covers = |corner: Corner| match corner {
        Corner::TopLeft | Corner::BottomLeft => bar_right > 0 && !indeterminate,
        Corner::TopRight | Corner::BottomRight => bar_right >= root.width,
    };
    for corner in Corner::ALL {
        let color = if covers(corner) { bar_fill } else { track };
        check_corner(rec, view, root, corner, ground, color, track_radius, "");
    }
    let bar_rect = PixelRect::new(0, 0, bar_right, root.height);
    if !indeterminate && bar_right > 0 && bar_right < root.width {
        let bar_radius = radius(bar_style, bar_rect);
        for corner in [Corner::TopRight, Corner::BottomRight] {
            check_corner(
                rec, view, bar_rect, corner, track, bar_fill, bar_radius, "bar.",
            );
        }
    }

    check_outside(rec, view, &model, "");
}

/// The radius a box of `height` paints for the style's corners.
fn radius_of(style: &fluent_snapshot::reference::Style, height: i64) -> f32 {
    length(style, "borderTopLeftRadius").min((height as f32 / 2.).floor())
}

/// Checks the indeterminate bar's gradient at its ends, its middle and a
/// quarter of the way from each end, as `bar.background@<where>`.
///
/// The manifest's `backgroundImage` runs from the track's colour at 0% to
/// transparent at 50% and back at 100%, over the bar's fill: so at a
/// fraction `t` along the bar the track's colour covers `|1 - 2t|` of it.
///
/// The component draws the bar as two halves, each a gradient from the
/// track's colour at its outer end to none where they meet
/// (`indeterminate_bar` in the component), so the middle stop is the edge
/// between two boxes, which GPUI puts on a whole pixel: up to
/// [`SNAPPED_WIDTH`] from the middle of the bar. Half of a 79px bar is
/// 39.5px, so the halves meet half a pixel to one side of the pixel whose
/// centre is the bar's middle, and that pixel is 1/80 the track's colour,
/// where CSS's middle stop is a tenth of a pixel from it. That is 3 levels
/// in high contrast, where the track is black and the fill bright. Each pixel is
/// therefore compared with the colour the gradient gives it with the middle
/// stop where it is nearest, within [`SNAPPED_WIDTH`] of the middle; the
/// outer stops are the bar's own ends, which are measured. A stop half a
/// pixel out moves a pixel's cover by at most 1/80 at the middle and 1/160
/// at a quarter, far less than the distance between any two of the bar's
/// colours.
fn check_gradient(
    rec: &mut Recorder,
    view: &View<'_>,
    style: &fluent_snapshot::reference::Style,
    track: Rgba<u8>,
    bar: fluent_snapshot::Rect,
    middle: i64,
    ends: f32,
) {
    let fill = css_color(style, "backgroundColor");
    let image = style.get("backgroundImage").map(String::as_str);
    if !image.is_some_and(|image| image.starts_with("linear-gradient(to right")) {
        rec.fail(
            "bar.backgroundImage",
            "a gradient to the right",
            image.unwrap_or("none"),
        );
        return;
    }
    for (label, fraction) in [
        ("start", 0.),
        ("quarter", 0.25),
        ("middle", 0.5),
        ("three-quarters", 0.75),
        ("end", 1.),
    ] {
        // The pixel whose centre is nearest that point, inside the bar and
        // clear of the arcs of its rounded ends.
        let x = (bar.x + fraction * bar.width - 0.5)
            .round()
            .clamp(bar.x + ends, bar.right() - 1. - ends);
        let centre = x + 0.5;
        let found = view.pixel(x as i64, middle);
        // The track's colour covers the bar in proportion to the distance
        // from the middle stop, over the half the pixel is in.
        let wanted_with = |stop: f32| {
            let cover = if centre < stop {
                (stop - centre) / (stop - bar.x)
            } else {
                (centre - stop) / (bar.right() - stop)
            }
            .clamp(0., 1.);
            let mix = |channel: usize| {
                (f32::from(track[channel]) * cover + f32::from(fill[channel]) * (1. - cover))
                    .round() as u8
            };
            Rgba([mix(0), mix(1), mix(2), 255])
        };
        const STEPS: i32 = 20;
        let wanted = (-STEPS..=STEPS)
            .map(|step| {
                let shift = SNAPPED_WIDTH * step as f32 / STEPS as f32;
                wanted_with(bar.x + bar.width / 2. + shift)
            })
            .min_by_key(|wanted| found.map_or(0, |found| distance(*wanted, found)))
            .unwrap_or_else(|| wanted_with(bar.x + bar.width / 2.));
        rec.color(
            &format!("bar.background@{label}"),
            wanted,
            found,
            GRADIENT_TOLERANCE,
        );
    }
}

/// Checks the radius of one corner of `rect`: `color` on `ground`, fitted
/// from the corner's pixels as `checks::check_radii` fits a box's.
#[allow(clippy::too_many_arguments)]
fn check_corner(
    rec: &mut Recorder,
    view: &View<'_>,
    rect: PixelRect,
    corner: Corner,
    ground: Rgba<u8>,
    color: Rgba<u8>,
    expected: f32,
    prefix: &str,
) {
    let model = CornerModel {
        ground,
        layers: vec![Layer { inset: 0., color }],
        horizontal_stroke: None,
        band: None,
    };
    // As wide as the corner and a little of the edges either side: the
    // same window `check_radii` reads.
    let window = (expected.ceil() as i64 + 2).max(4);
    let Some(fit) = fit_corner_radius(view, rect, corner, &model, window) else {
        // A corner in the colour around it says nothing.
        return;
    };
    rec.px(
        &format!("{prefix}border{}Radius", corner.css()),
        expected,
        fit.radius,
    );
}
