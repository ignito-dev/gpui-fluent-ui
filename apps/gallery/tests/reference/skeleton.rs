//! Skeleton cases.

use fluent_gallery::case::Case;
use fluent_gallery::pages::Page;
use fluent_snapshot::reference::{self, Reference, Style};
use fluent_snapshot::{Corner, CornerModel, Layer, PixelRect, View, fit_corner_radius};
use gpui_fluent_ui::component::skeleton::part;
use gpui_fluent_ui::theme::FluentAppearance;
use image::Rgba;

use crate::checks::{
    BLEND_TOLERANCE, BoxModel, CaseResult, Expected, Fit, Recorder, Subject, check_outside,
    check_part_box, css_color, distance, over, pixels,
};
use crate::suite::{self, Worker};

/// One skeleton case, captured with motion on at the time the reference froze
/// its wave and its pulse.
pub fn case(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
) -> CaseResult {
    let frozen_at = reference::component("skeleton")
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

/// How far a pixel of the wave or the pulse may be from the colour the
/// reference's styles give it there, in levels per channel.
///
/// GPUI's gradient shader dithers its output to hide banding, by up to a
/// level in each colour channel and a level and a half of alpha
/// (gpui-pre-wgpu 0.3.16 `src/shaders.wgsl:485`; the Metal renderer's is the
/// same, gpui-pre-apple 0.3.16 `src/shaders.metal:1307`), and the blend of
/// the dithered colour over the item rounds once more: [`BLEND_TOLERANCE`]
/// beyond the dither. The progress bar's indeterminate gradient is held to
/// the same.
const GRADIENT_TOLERANCE: u8 = 2 + BLEND_TOLERANCE;

/// The profile's items, by the names the reference measures them under,
/// which are the ids the gallery's profile gives them
/// (`apps/gallery/src/pages/skeleton.rs`).
const PROFILE_ITEMS: [&str; 3] = ["avatar", "title", "description"];

/// Checks one skeleton case against the reference's record of it.
pub fn check(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    // Every colour is computed from the manifest's styles: the wave is a
    // gradient the styles give exactly, at a time the manifest records.
    _: Option<&Reference>,
) {
    rec.px("width", expected.size.0, subject.width);
    rec.px("height", expected.size.1, subject.height);

    let Some(overlay) = expected.part_record("overlay") else {
        rec.fail("overlay", "a part of the case", "not in the manifest");
        return;
    };
    // The wave's shift, as a share of the item's width: the same in every
    // item of a case, which the reference froze at one moment.
    let shift = translation(&overlay.style) / overlay.size.0;

    if expected.part_record("avatar").is_some() {
        // The profile: three items, the first of which the overlay is the
        // `::after` of. Each item's overlay is observed under the same id,
        // so it is found inside the item.
        for name in PROFILE_ITEMS {
            let Some((rect, record)) =
                check_part_box(rec, subject, expected, name, name, Fit::EXACT)
            else {
                continue;
            };
            check_item(
                rec,
                &subject.view,
                pixels(rect),
                subject.ground,
                &record.style,
                &overlay.style,
                shift,
                &format!("{name}."),
            );
        }
        return;
    }

    check_part_box(rec, subject, expected, "overlay", part::OVERLAY, Fit::EXACT);
    check_item(
        rec,
        &subject.view,
        subject.rect(),
        subject.ground,
        &expected.style,
        &overlay.style,
        shift,
        "",
    );
}

/// Checks what one item paints at `rect`: its colour across its middle, its
/// corners and nothing around it, against the item's `style` and its
/// overlay's, `shift` of its width along.
#[allow(clippy::too_many_arguments)]
fn check_item(
    rec: &mut Recorder,
    view: &View<'_>,
    rect: PixelRect,
    ground: Rgba<u8>,
    style: &Style,
    overlay: &Style,
    shift: f32,
    prefix: &str,
) {
    let model = Model::new(style, overlay, shift, ground, rect.width as f32);
    let radius = radius(style, rect);

    // Across the middle row, clear of the anti-aliased first and last
    // columns: the start, where the reference froze the wave, a few points
    // through it, and the rest of the item.
    let middle = rect.y + rect.height / 2;
    let last = (rect.width - 2).max(1);
    let mut columns: Vec<i64> = [0., 0.03, 0.06, 0.1, 0.25, 0.5, 0.75, 1.]
        .iter()
        .map(|fraction| ((fraction * rect.width as f32 - 0.5).round() as i64).clamp(1, last))
        .collect();
    columns.dedup();
    for x in columns {
        rec.color(
            &format!("{prefix}background@{x}"),
            model.at(x as f32 + 0.5),
            view.pixel(rect.x + x, middle),
            GRADIENT_TOLERANCE,
        );
    }

    // Each corner, in the colour the item is beside it.
    let corner_window = (radius.ceil() as i64 + 2).max(4);
    for corner in Corner::ALL {
        let x = match corner {
            Corner::TopLeft | Corner::BottomLeft => radius / 2.,
            Corner::TopRight | Corner::BottomRight => rect.width as f32 - radius / 2.,
        };
        let color = model.at(x.max(0.5));
        let property = format!("{prefix}border{}Radius", corner.css());
        if distance(color, ground) <= FAINT {
            check_faint_corner(rec, view, rect, corner, ground, color, radius, &property);
            continue;
        }
        let corner_model = CornerModel {
            ground,
            layers: vec![Layer { inset: 0., color }],
            horizontal_stroke: None,
            band: None,
        };
        if let Some(fit) = fit_corner_radius(view, rect, corner, &corner_model, corner_window) {
            rec.px(&property, radius, fit.radius);
        }
    }

    let mut outside = BoxModel::from_style(style, rect, ground);
    outside.radii = [radius; 4];
    check_outside(rec, view, &outside, prefix);
}

/// The distance from the ground, in levels, at or under which an item is too
/// faint for its corners' radii to be fitted.
///
/// A fit reads each pixel's cover from how far it is from the ground towards
/// the item's colour. The translucent pulse is 10 levels from the ground at
/// the frozen moment (4% of the stencil's black or white), and the gradient
/// shader's dither moves a pixel by up to [`GRADIENT_TOLERANCE`]: a third of
/// that distance, which the fit reads as a pixel of radius.
const FAINT: u8 = 4 * GRADIENT_TOLERANCE;

/// Checks a faint corner by its corner pixel alone: the item's colour over
/// as much of the pixel as a corner of `radius` covers, which is all of it
/// for a square corner and a fifth of it for a 4px one.
#[allow(clippy::too_many_arguments)]
fn check_faint_corner(
    rec: &mut Recorder,
    view: &View<'_>,
    rect: PixelRect,
    corner: Corner,
    ground: Rgba<u8>,
    color: Rgba<u8>,
    radius: f32,
    property: &str,
) {
    let cover = corner_cover(radius);
    let mix = |channel: usize| {
        (f32::from(color[channel]) * cover + f32::from(ground[channel]) * (1. - cover)).round()
            as u8
    };
    let (x, y) = match corner {
        Corner::TopLeft => (rect.x, rect.y),
        Corner::TopRight => (rect.x + rect.width - 1, rect.y),
        Corner::BottomRight => (rect.x + rect.width - 1, rect.y + rect.height - 1),
        Corner::BottomLeft => (rect.x, rect.y + rect.height - 1),
    };
    rec.color(
        &format!("{property}@pixel"),
        Rgba([mix(0), mix(1), mix(2), 255]),
        view.pixel(x, y),
        GRADIENT_TOLERANCE,
    );
}

/// How much of the corner pixel of a box a rounded corner of `radius`
/// covers, by sampling the pixel on a 16 by 16 grid.
fn corner_cover(radius: f32) -> f32 {
    if radius <= 0. {
        return 1.;
    }
    const GRID: usize = 16;
    let inside = (0..GRID * GRID)
        .filter(|index| {
            let x = (index % GRID) as f32 / GRID as f32 + 0.5 / GRID as f32;
            let y = (index / GRID) as f32 / GRID as f32 + 0.5 / GRID as f32;
            // From the corner's centre, `radius` in from both edges.
            let (dx, dy) = ((radius - x).max(0.), (radius - y).max(0.));
            dx * dx + dy * dy <= radius * radius
        })
        .count();
    inside as f32 / (GRID * GRID) as f32
}

/// The radius the item's corners are painted with: a length, or a share of
/// its shorter side (a circle's `50%`), and no more than half that side.
fn radius(style: &Style, rect: PixelRect) -> f32 {
    let limit = (rect.width.min(rect.height) as f32 / 2.).floor();
    let value = style.get("borderTopLeftRadius").map(String::as_str);
    let radius = match value.and_then(|value| value.strip_suffix('%')) {
        Some(percent) => {
            percent.parse::<f32>().unwrap_or(0.) / 100. * rect.width.min(rect.height) as f32
        }
        None => value.and_then(reference::parse_px).unwrap_or(0.),
    };
    radius.min(limit)
}

/// The horizontal translation of a `transform: matrix(…)`, or none.
fn translation(style: &Style) -> f32 {
    style
        .get("transform")
        .and_then(|transform| transform.strip_prefix("matrix(")?.strip_suffix(')'))
        .and_then(|matrix| matrix.split(',').nth(4)?.trim().parse::<f32>().ok())
        .unwrap_or(0.)
}

/// A colour with premultiplied alpha, each channel from 0 to 1.
#[derive(Clone, Copy, Debug)]
struct Paint([f32; 4]);

impl Paint {
    const CLEAR: Paint = Paint([0.; 4]);

    fn of(color: Rgba<u8>) -> Self {
        let alpha = f32::from(color[3]) / 255.;
        let channel = |index: usize| f32::from(color[index]) / 255. * alpha;
        Paint([channel(0), channel(1), channel(2), alpha])
    }

    /// This over `under`.
    fn over(self, under: Paint) -> Paint {
        let cover = 1. - self.0[3];
        Paint(std::array::from_fn(|index| {
            self.0[index] + under.0[index] * cover
        }))
    }

    fn scaled(self, factor: f32) -> Paint {
        Paint(self.0.map(|channel| channel * factor))
    }

    fn mixed(self, other: Paint, amount: f32) -> Paint {
        Paint(std::array::from_fn(|index| {
            self.0[index] + (other.0[index] - self.0[index]) * amount
        }))
    }

    /// The colour, opaque: this over an opaque colour is opaque.
    fn opaque(self) -> Rgba<u8> {
        let byte = |channel: f32| (channel * 255.).round().clamp(0., 255.) as u8;
        Rgba([byte(self.0[0]), byte(self.0[1]), byte(self.0[2]), 255])
    }
}

/// What the reference paints across one item, from its styles: the item's
/// own background, and over it its `::after`: a background colour, under a
/// gradient shifted along the item, the two faded together by an opacity.
struct Model {
    /// The item's background, over the ground.
    under: Paint,
    /// The `::after`'s background colour.
    color: Paint,
    /// The gradient's stops: where each is, as a share of the width, and its
    /// colour. CSS interpolates a gradient with premultiplied alpha.
    stops: Vec<(f32, Paint)>,
    opacity: f32,
    shift: f32,
    width: f32,
}

impl Model {
    fn new(style: &Style, overlay: &Style, shift: f32, ground: Rgba<u8>, width: f32) -> Self {
        Self {
            under: Paint::of(over(css_color(style, "backgroundColor"), ground)),
            color: Paint::of(css_color(overlay, "backgroundColor")),
            stops: overlay
                .get("backgroundImage")
                .map(|image| gradient_stops(image))
                .unwrap_or_default(),
            opacity: overlay
                .get("opacity")
                .and_then(|opacity| opacity.parse().ok())
                .unwrap_or(1.),
            shift,
            width,
        }
    }

    /// The colour the reference paints at `x` along the item's middle.
    fn at(&self, x: f32) -> Rgba<u8> {
        let along = x / self.width - self.shift;
        let gradient = if (0. ..=1.).contains(&along) {
            self.gradient(along)
        } else {
            Paint::CLEAR
        };
        gradient
            .over(self.color)
            .scaled(self.opacity)
            .over(self.under)
            .opaque()
    }

    fn gradient(&self, along: f32) -> Paint {
        let Some(first) = self.stops.first() else {
            return Paint::CLEAR;
        };
        let mut found = first.1;
        for pair in self.stops.windows(2) {
            let ((from, a), (to, b)) = (pair[0], pair[1]);
            if along >= from && along <= to && to > from {
                found = a.mixed(b, (along - from) / (to - from));
            } else if along > to {
                found = b;
            }
        }
        found
    }
}

/// The stops of `linear-gradient(to right, <colour> <n>%, …)`.
fn gradient_stops(image: &str) -> Vec<(f32, Paint)> {
    let mut stops = Vec::new();
    let mut rest = image;
    while let Some(start) = rest.find("rgb") {
        let after = &rest[start..];
        let Some(end) = after.find(')') else { break };
        let color = reference::parse_color(&after[..=end]);
        let tail = &after[end + 1..];
        let position = tail
            .trim_start()
            .split([',', ')'])
            .next()
            .and_then(|position| position.trim().strip_suffix('%'))
            .and_then(|position| position.parse::<f32>().ok());
        if let (Some(color), Some(position)) = (color, position) {
            stops.push((position / 100., Paint::of(color)));
        }
        rest = tail;
    }
    stops
}
