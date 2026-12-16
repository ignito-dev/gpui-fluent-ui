//! Spinner cases.

use std::rc::Rc;

use fluent_gallery::case::Case;
use fluent_gallery::pages::Page;
use fluent_snapshot::reference::{self, Reference};
use fluent_snapshot::{Capture, PixelRect, View};
use gpui_fluent_ui::component::spinner::part;
use gpui_fluent_ui::theme::FluentAppearance;
use image::Rgba;

use crate::checks::{
    ARC_TOLERANCE, CaseResult, Expected, Fit, Placing, Recorder, Subject, check_ink_box,
    check_part_box, check_part_text_color, css_color, over, pixels,
};
use crate::suite::{self, Worker};

/// One spinner case, captured with motion on at the time the reference froze
/// its animation.
pub fn case(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
) -> CaseResult {
    let frozen_at = reference::component("spinner")
        .and_then(|component| component.manifest().frozen_at())
        .unwrap_or_default();
    // The clock is moved in the session: `Worker::capture` opens one through
    // `Harness::session`, which leaves `Spec::advance` to its caller.
    let spec = suite::spec(theme, case).reduce_motion(false);
    let capture = worker.session(spec, page, case, |session| {
        session.advance(frozen_at)?;
        session.capture()
    });
    // `Subject::element` takes the case's id as a `&'static str`, as a
    // component's part ids are. A case's name lives as long as the suite.
    let id: &'static str = Box::leak(case.name().to_string().into_boxed_str());
    let inverted = id.contains("/inverted/");
    suite::checked_in(
        case,
        theme,
        capture.map(Rc::new),
        |rec, capture, expected, reference| check(rec, capture, expected, reference, id, inverted),
    )
}

/// Checks one case; returns the case's box in the capture, for the image.
fn check(
    rec: &mut Recorder,
    capture: &Capture,
    expected: &Expected,
    reference: Option<&Reference>,
    id: &'static str,
    inverted: bool,
) -> Option<PixelRect> {
    // An inverted spinner sits on a brand-coloured surface that is not part
    // of the case: its ground is that surface, read at the corner of the
    // specimen, which is the surface's padding.
    let ground = if inverted {
        capture.view().pixel(1, 1).unwrap_or(capture.canvas)
    } else {
        capture.canvas
    };
    let Some(subject) = Subject::element(capture, id, ground) else {
        rec.fail(
            "case",
            "the spinner",
            format!("no element observed as `{id}`"),
        );
        return None;
    };
    let labelled = !id.ends_with("/no-label");
    let stacked = id.ends_with("/label-above") || id.ends_with("/label-below");

    // A label decides the width of a labelled spinner: beside the ring, its
    // own width and the gap; above or below it, its width alone.
    if labelled {
        rec.px_text("width", expected.size.0, subject.width);
    } else {
        rec.px("width", expected.size.0, subject.width);
    }
    rec.px("height", expected.size.1, subject.height);

    // The ring follows a label before it, and is centred under or over one
    // as wide as the box: either way where the text ends decides its place.
    let ring_x = if id.ends_with("/label-before") || stacked {
        Placing::ByText
    } else {
        Placing::Exact
    };
    if let Some((ring, record)) = check_part_box(
        rec,
        &subject,
        expected,
        "spinner",
        part::SPINNER,
        Fit::EXACT.x(ring_x),
    ) {
        let tail = expected.part_record("tail").map(|tail| tail.style);
        let arc = tail
            .as_ref()
            .map(|tail| css_color(tail, "color"))
            .unwrap_or(Rgba([0, 0, 0, 0]));
        let track = css_color(&record.style, "backgroundColor");
        let mask = record.style.get("maskImage").map(String::as_str);
        check_ring(
            rec,
            &subject.view,
            reference,
            pixels(ring),
            mask,
            ground,
            track,
            arc,
        );
    }

    if labelled
        && let Some((label, record)) =
            check_part_box(rec, &subject, expected, "label", part::LABEL, Fit::TEXT)
    {
        check_part_text_color(rec, &subject, "label", &record.style, label, ground);
        let region = pixels(label);
        check_ink_box(
            rec,
            &subject.view,
            reference,
            "label.ink",
            region,
            (region.x, region.y),
        );
    }

    let origin = capture.element(id)?;
    let scale = capture.scale;
    Some(PixelRect::new(
        ((capture.origin.0 + origin.x) * scale).round() as i64,
        ((capture.origin.1 + origin.y) * scale).round() as i64,
        (origin.width * scale).round() as i64,
        (origin.height * scale).round() as i64,
    ))
}

/// How far in from the ring's box the middle of its opaque band is.
///
/// The band is where the spinner's mask,
/// `radial-gradient(closest-side, transparent calc(100% - Npx), white
/// calc(100% - (N-1)px), white calc(100% - 1px), transparent 100%)`, is
/// opaque: from N-1 to 1 pixels in, so its middle is N/2 in. Read from the record's `maskImage`, so a mask not of
/// that form is reported rather than guessed at.
fn band_middle(mask: &str) -> Option<f32> {
    const FADE: &str = "calc(100% - ";
    let start = mask.find(FADE)? + FADE.len();
    let fade: f32 = mask[start..].split("px").next()?.trim().parse().ok()?;
    Some(fade / 2.)
}

/// Checks the ring: the track's and the arc's colours in the middle of the
/// band, where the reference's mask is opaque, where the ring's ink is, and
/// where the arc's is.
///
/// At the frozen time the arc runs clockwise from the lower right to the
/// left: the spinner has turned 90°, its tail -67.5°, and the tail's wedges
/// leave it showing from 105° to 247.5° of the tail's own turn (the
/// manifest's `transform`s). So the top of the ring is track and the bottom
/// is arc; the arc's ends decide the right and top edges of its ink.
#[allow(clippy::too_many_arguments)]
fn check_ring(
    rec: &mut Recorder,
    view: &View<'_>,
    reference: Option<&Reference>,
    ring: PixelRect,
    mask: Option<&str>,
    ground: Rgba<u8>,
    track: Rgba<u8>,
    arc: Rgba<u8>,
) {
    let Some(inset) = mask.and_then(band_middle) else {
        rec.fail(
            "spinner.maskImage",
            "a radial-gradient ring mask",
            mask.unwrap_or("none"),
        );
        return;
    };
    let centre = (
        ring.x as f32 + ring.width as f32 / 2.,
        ring.y as f32 + ring.height as f32 / 2.,
    );
    let radius = ring.width as f32 / 2. - inset;
    // The pixel the middle of the band passes through on the vertical axis,
    // above the centre or below it. The band is a whole pixel wide at least,
    // and on the axis it is a whole pixel's rows; the pixel's corners are a
    // little outside it, which is what `ARC_TOLERANCE` is for.
    let on_axis = |below: bool| {
        let y = if below {
            centre.1 + radius
        } else {
            centre.1 - radius
        };
        view.pixel(centre.0.floor() as i64, y.floor() as i64)
    };
    rec.color(
        "spinner.backgroundColor",
        over(track, ground),
        on_axis(false),
        ARC_TOLERANCE,
    );
    rec.color(
        "tail.color",
        over(arc, ground),
        on_axis(true),
        ARC_TOLERANCE,
    );

    // What the ring paints, and of that what is the arc, against the PNG.
    // The region takes in a pixel more each side, for a reference ring that
    // sat at a fraction of a pixel. Each image's ground is read at the ring
    // box's corner, which the ring's circle does not reach: the reference PNG
    // is cropped to the case, so a pixel outside the box may not be in it.
    let region = ring.inset(-1);
    let corner = (ring.x, ring.y);
    check_ink_box(rec, view, reference, "spinner.ink", region, corner);
    let Some(reference) = reference else {
        rec.png_skipped("tail.ink");
        return;
    };
    let read = |view: &View<'_>| {
        let ground = view.pixel(corner.0, corner.1)?;
        let band = Band { centre, radius };
        arc_ink(
            view,
            region,
            band,
            ground,
            over(track, ground),
            over(arc, ground),
        )
    };
    rec.ink("tail.ink", read(&reference.view()), read(view));
}

/// The middle of the ring's band: a circle about `centre` of `radius`.
#[derive(Clone, Copy)]
struct Band {
    centre: (f32, f32),
    radius: f32,
}

impl Band {
    /// The pixel at `distance` from the centre at `degrees` clockwise from
    /// the top.
    fn pixel_at(self, degrees: f32, distance: f32) -> (i64, i64) {
        let (sin, cos) = degrees.to_radians().sin_cos();
        (
            (self.centre.0 + distance * sin).floor() as i64,
            (self.centre.1 - distance * cos).floor() as i64,
        )
    }
}

/// Where an arc in the ground's own colour is: where the band shows no
/// track. Round the band, a degree at a time, the track's most covered
/// pixel across the band's width at that angle says how much of the track
/// is there; where that is less than two thirds, the arc is, and the box is
/// of the band's middle pixels at those angles. Reading across the width
/// rather than on the middle alone holds for a ring at a fraction of a
/// pixel, as the reference's is beside a label.
fn absent_track(
    view: &View<'_>,
    band: Band,
    track_share: impl Fn(Rgba<u8>) -> f32,
) -> Option<PixelRect> {
    let mut bounds: Option<(i64, i64, i64, i64)> = None;
    for step in 0..720 {
        let degrees = step as f32 / 2.;
        let present = [-1., -0.5, 0., 0.5, 1.]
            .into_iter()
            .filter_map(|offset| {
                let (x, y) = band.pixel_at(degrees, band.radius + offset);
                view.pixel(x, y).map(&track_share)
            })
            .fold(0., f32::max);
        if present >= 2. / 3. {
            continue;
        }
        let (x, y) = band.pixel_at(degrees, band.radius);
        bounds = Some(match bounds {
            None => (x, y, x + 1, y + 1),
            Some((l, t, r, b)) => (l.min(x), t.min(y), r.max(x + 1), b.max(y + 1)),
        });
    }
    bounds.map(|(l, t, r, b)| PixelRect::new(l, t, r - l, b - t))
}

/// How nearly in line the ground, the track and the arc may be before a
/// pixel is read as one share along that line rather than two: the square of
/// the sine of the angle between the two steps, a little under 6°.
const COLLINEAR: f32 = 0.01;

/// Where the arc's colour is in `region`: the box of every pixel more than a
/// third of the way to the arc from what is under it, at the most covered.
///
/// A pixel of the ring is the ground with some of the track and some of the
/// arc over it. Taking the track's share and the arc's share as the two
/// unknowns, the arc's is what is left of the pixel's colour once the track
/// explains all it can, so a pixel the ring only partly covers is not taken
/// for arc. Where the track is the ground's own colour, as in high contrast,
/// the arc's share is all there is to read. Where the arc is the ground's
/// own colour, as the inverted spinner's white arc on high contrast's white
/// surface is, the arc is where the band shows no track ([`absent_track`]).
fn arc_ink(
    view: &View<'_>,
    region: PixelRect,
    band: Band,
    ground: Rgba<u8>,
    track: Rgba<u8>,
    arc: Rgba<u8>,
) -> Option<PixelRect> {
    let vector = |to: Rgba<u8>, from: Rgba<u8>| {
        [0, 1, 2].map(|channel| to[channel] as f32 - from[channel] as f32)
    };
    let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let to_track = vector(track, ground);
    let track_to_arc = vector(arc, track);
    let (tt, aa, ta) = (
        dot(to_track, to_track),
        dot(track_to_arc, track_to_arc),
        dot(to_track, track_to_arc),
    );
    let determinant = tt * aa - ta * ta;
    if aa < 1. {
        return None;
    }
    let to_arc = vector(arc, ground);
    let reach = dot(to_arc, to_arc);
    if reach < 1. {
        return absent_track(view, band, |pixel| {
            dot(vector(pixel, ground), to_track) / tt
        });
    }
    let share = |pixel: Rgba<u8>| {
        let d = vector(pixel, ground);
        if tt < 1. {
            // No track to see: all the colour there is is the arc's.
            dot(d, to_arc) / reach
        } else if determinant < COLLINEAR * tt * aa {
            // The track is part of the way from the ground to the arc, as a
            // translucent white track and a white arc are on a brand
            // surface: a pixel's colour cannot say how much of it is each.
            // What it can say is how far past the track it reaches.
            let track_reach = dot(to_track, to_arc) / reach;
            (dot(d, to_arc) / reach - track_reach) / (1. - track_reach)
        } else {
            (tt * dot(d, track_to_arc) - ta * dot(d, to_track)) / determinant
        }
    };
    let mut shares = Vec::new();
    for y in region.y..region.bottom() {
        for x in region.x..region.right() {
            if let Some(pixel) = view.pixel(x, y) {
                shares.push((x, y, share(pixel)));
            }
        }
    }
    let peak = shares.iter().map(|(_, _, share)| *share).fold(0., f32::max);
    let threshold = (peak / 3.).max(0.1);
    let mut bounds: Option<(i64, i64, i64, i64)> = None;
    for (x, y, share) in shares {
        if share <= threshold {
            continue;
        }
        bounds = Some(match bounds {
            None => (x, y, x + 1, y + 1),
            Some((l, t, r, b)) => (l.min(x), t.min(y), r.max(x + 1), b.max(y + 1)),
        });
    }
    bounds.map(|(l, t, r, b)| PixelRect::new(l, t, r - l, b - t))
}
