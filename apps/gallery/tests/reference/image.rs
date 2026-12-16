//! Image cases.
//!
//! An image is a frame with a picture in it, and the two are compared in
//! different ways.
//!
//! **The frame** is compared as every other box is: its size, the colour
//! and width of its border, its corner radii and its shadow, against the
//! manifest.
//!
//! **The picture** is compared with the reference PNG, pixel for pixel, in
//! two parts that between them leave no pixel of the frame out:
//!
//! - Where the reference is one colour over a pixel and the eight round it,
//!   the capture must be that colour: [`check_flat`]. That is nine tenths of
//!   every case: the picture's fields, and what shows of the page around a
//!   picture that does not fill its frame.
//! - Everywhere else is an edge: of a shape in the picture, of the picture
//!   in its frame, of the frame's own curve. The browser and GPUI scale a
//!   picture with different filters, so the pixels of an edge are not the
//!   same blend in both and are not compared one by one. What is compared is
//!   where the edge is, to a fraction of a pixel: [`check_edges`]. The edges
//!   are measured along every row and every column, several hundred to a
//!   case and all over it, so a picture that is cropped, scaled or placed
//!   differently by half a pixel fails, as does a corner that is rounded
//!   where the reference's is square.
//!
//! Measured on Linux and on macOS, in the three themes: a picture drawn at
//! its own size is the reference's to the pixel, edges and all. Drawn at
//! another size, every flat pixel is the reference's to one level of
//! rounding; no edge inside the picture is more than 0.14px from the
//! reference's, and none on the curve of a circular frame more than 0.24px;
//! and the edges of a case are, on average, within 0.03px of the
//! reference's.
//!
//! What is not compared is what a browser draws in the frame of a picture
//! that fails to load, which is the browser's own and not Fluent's: there
//! the frame is compared and nothing in it.

use fluent_gallery::case::Case;
use fluent_gallery::pages::Page;
use fluent_snapshot::reference::Reference;
use fluent_snapshot::{Corner, CornerModel, Layer, PixelRect, Side, View, fit_corner_radius_over};
use gpui_fluent_ui::component::image::part;
use gpui_fluent_ui::theme::FluentAppearance;
use image::Rgba;

use crate::checks::{
    BoxModel, CaseResult, Expected, LENGTH_EPSILON, Recorder, Subject, check_outside,
    check_strokes_at, distance, length, rgb,
};
use crate::suite::{self, Worker};

/// One image case: the image alone, at rest.
pub fn case(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
) -> CaseResult {
    // The tallest case is 350px, and the suite's window 360px with a margin.
    let spec = suite::spec(theme, case).viewport(VIEWPORT.0, VIEWPORT.1);
    let capture = worker.capture(spec, page, case);
    suite::checked(case, theme, capture, check)
}

/// The window the cases are drawn in.
const VIEWPORT: (f32, f32) = (640., 480.);

/// How far a pixel of the picture may be from the reference's, in levels
/// per channel, where the reference is one colour all round it.
///
/// One level, which is rounding. Both renderers sample the same decoded
/// pixels, and where those are one colour any filter returns that colour.
/// But the picture's fields carry a level of ringing beside its edges, and
/// shrinking it a browser averages the pixels under each one it draws,
/// which rounds the ringing away, where GPUI takes the nearest two, which
/// keeps it. Measured: 32 pixels of 34473 in the images shrunk to 198px,
/// each one level out, and none in any other case.
const FLAT_TOLERANCE: u8 = 1;

/// How many pixels of one colour in a row make a field an edge can be
/// measured from.
const FIELD: usize = 4;

/// How many pixels of each field are measured with the edge between them: a
/// filter that spreads an edge wider than the reference's spreads it into
/// these.
const KEPT: usize = 2;

/// The longest run of pixels between two fields that is one edge. The
/// picture's own edges are soft over three pixels either side, and are
/// drawn at up to one and a quarter times their size. A longer run is a row
/// or a column that crosses an edge at a shallow angle, where a hair's
/// difference in the edge is pixels along the line; the lines the other way
/// cross it squarely and measure it.
const EDGE_REACH: usize = 8;

/// How far apart two fields must be in colour, in levels of their furthest
/// channel, for the place of the edge between them to be measurable.
const EDGE_CONTRAST: u8 = 24;

/// How far an edge may be from where the reference has it, in pixels.
///
/// An edge's place is the sum, along a row or a column, of how far each
/// pixel between two fields is from the first field's colour toward the
/// second's. A filter spreads an edge over more pixels or fewer, but takes
/// little from that sum, so two renderers agree on it though they agree on
/// no pixel of the edge.
///
/// Measured: nothing where the picture is drawn at its own size; at most
/// 0.14px inside a picture drawn at another size; and 0.24px on the curve
/// of a circular frame, which each renderer antialiases its own way. A
/// third of a pixel is under anything a misplaced picture would show: GPUI
/// cuts a picture at whole pixels of the picture, and the smallest a case
/// draws one of those is half a pixel.
const EDGE_TOLERANCE: f32 = 0.3;

/// How far the edges of a case may be from the reference's on average, in
/// pixels, along the rows and along the columns. A picture out of place
/// moves every edge the same way, where a filter moves each its own.
/// Measured: at most 0.03px.
const SHIFT_TOLERANCE: f32 = 0.1;

/// Checks one image against the reference's record of it and its PNG.
fn check(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
) {
    rec.px("width", expected.size.0, subject.width);
    rec.px("height", expected.size.1, subject.height);

    let rect = subject.rect();
    let view = &subject.view;
    let model = BoxModel::from_style(&expected.style, rect, subject.ground);
    let border = length(&expected.style, "borderTopWidth");
    let broken = expected.name().starts_with("image/fallback/");

    // The box the picture is drawn in: the frame less its border.
    match (subject.part(part::PICTURE), broken) {
        (Some(picture), false) => {
            rec.px("picture.x", border, picture.x);
            rec.px("picture.y", border, picture.y);
            rec.px(
                "picture.width",
                expected.size.0 - 2. * border,
                picture.width,
            );
            rec.px(
                "picture.height",
                expected.size.1 - 2. * border,
                picture.height,
            );
        }
        (None, true) => {}
        (None, false) => rec.fail("picture", "a picture in the frame", "none"),
        (Some(_), true) => rec.fail("picture", "no picture: its source is broken", "a picture"),
    }

    // The border: its colour and width on each side, and what is just
    // inside it, which is the picture. The reference PNG says what that is.
    if border > 0. {
        let inside = |side: Side, view: &View<'_>| {
            let along = match side {
                Side::Top | Side::Bottom => rect.width / 2,
                Side::Left | Side::Right => rect.height / 2,
            };
            fluent_snapshot::edge_run(
                view,
                rect,
                side,
                along,
                border as i64 + 1,
                border as i64 + 2,
            )[0]
        };
        for side in Side::ALL {
            let along = match side {
                Side::Top | Side::Bottom => rect.width / 2,
                Side::Left | Side::Right => rect.height / 2,
            };
            let fill = reference
                .and_then(|reference| inside(side, &reference.view()))
                .or_else(|| inside(side, view))
                .unwrap_or(model.fill);
            check_strokes_at(rec, view, &model, fill, "", side, along);
        }
    }
    let theirs = reference.map(Reference::view);
    check_corners(rec, view, theirs.as_ref().unwrap_or(view), &model, border);
    check_outside(rec, view, &model, "");

    // The picture, and everything else inside the frame. What a browser
    // draws in a broken image is its own and is not Fluent's: an icon and
    // the alternative text. There the frame is all there is to compare.
    if broken {
        return;
    }
    let Some(reference) = reference else {
        rec.png_skipped("picture.flat");
        rec.png_skipped("picture.edgesAcross");
        rec.png_skipped("picture.edgesDown");
        return;
    };
    let reference = reference.view();
    check_flat(rec, view, &reference, rect);
    // The frame's own edge is measured with the picture's where it is the
    // picture's: the picture against the page. Across a border it is three
    // colours and not two, and under a shadow the page is no field; there
    // the frame is held by its strokes, radii and size above, and the edges
    // measured are the ones inside the border.
    let frame = if border > 0. || model.shadow {
        Frame::Inside(border.round() as i64 + 1)
    } else {
        Frame::Crossed(suite::PADDING as i64)
    };
    check_edges(rec, view, &reference, &model, frame, true);
    check_edges(rec, view, &reference, &model, frame, false);
}

/// How [`check_edges`] treats the frame's own edge.
#[derive(Clone, Copy)]
enum Frame {
    /// The lines reach this many pixels past the frame, so that its edge has
    /// the page as a field on the far side.
    Crossed(i64),
    /// Only edges this many pixels or more inside the frame's shape are
    /// measured.
    Inside(i64),
}

/// Whether the pixel at `(x, y)` is inside the box of `model` moved in by
/// `inset` on every side, with its corners' radii less by as much.
fn inside(model: &BoxModel, inset: i64, x: i64, y: i64) -> bool {
    let rect = model.rect.inset(inset);
    if x < rect.x || y < rect.y || x >= rect.right() || y >= rect.bottom() {
        return false;
    }
    // The pixel's centre, from each corner in turn.
    let (across, down) = ((x - rect.x) as f32 + 0.5, (y - rect.y) as f32 + 0.5);
    let (width, height) = (rect.width as f32, rect.height as f32);
    Corner::ALL.into_iter().enumerate().all(|(index, corner)| {
        let radius = (model.radii[index] - inset as f32).max(0.);
        let u = match corner {
            Corner::TopLeft | Corner::BottomLeft => across,
            Corner::TopRight | Corner::BottomRight => width - across,
        };
        let v = match corner {
            Corner::TopLeft | Corner::TopRight => down,
            Corner::BottomLeft | Corner::BottomRight => height - down,
        };
        let (du, dv) = (radius - u, radius - v);
        !(du > 0. && dv > 0. && du * du + dv * dv > radius * radius)
    })
}

/// Checks the four corner radii, each fitted from the corner's pixels as
/// [`crate::checks::check_radii`] fits them, with the picture's colour at
/// that corner as the box's fill: a picture is not one colour, but beside a
/// corner it is.
///
/// That colour is read from `picture`, which is the reference PNG where
/// there is one. A corner the picture does not reach has nothing to read and
/// is not checked here; [`check_edges`] holds the picture's own corner there.
fn check_corners(
    rec: &mut Recorder,
    view: &View<'_>,
    picture: &View<'_>,
    model: &BoxModel,
    border: f32,
) {
    let rect = model.rect;
    for (index, corner) in Corner::ALL.into_iter().enumerate() {
        let expected = model.radii[index];
        // The picture's colour just inside the corner's curve: on the
        // corner's diagonal, two pixels past where the curve crosses it.
        let diagonal =
            (expected * (1. - std::f32::consts::FRAC_1_SQRT_2) + border).ceil() as i64 + 2;
        let x = match corner {
            Corner::TopLeft | Corner::BottomLeft => rect.x + diagonal,
            Corner::TopRight | Corner::BottomRight => rect.right() - 1 - diagonal,
        };
        let y = match corner {
            Corner::TopLeft | Corner::TopRight => rect.y + diagonal,
            Corner::BottomLeft | Corner::BottomRight => rect.bottom() - 1 - diagonal,
        };
        let Some(fill) = picture.pixel(x, y) else {
            continue;
        };
        let side = match corner {
            Corner::TopLeft | Corner::BottomLeft => Side::Left,
            Corner::TopRight | Corner::BottomRight => Side::Right,
        };
        let mut layers = Vec::new();
        let mut inset = 0.;
        for (width, color) in strokes(model, side) {
            layers.push(Layer { inset, color });
            inset += width as f32;
        }
        layers.push(Layer { inset, color: fill });
        let corner_model = CornerModel {
            ground: model.ground,
            layers,
            horizontal_stroke: None,
            band: None,
        };
        let window = (expected.ceil() as i64 + if expected > 8. { 1 } else { 2 }).max(4);
        let Some(fit) =
            fit_corner_radius_over(view, rect, corner, &corner_model, &model.shadows, window)
        else {
            continue;
        };
        rec.px(
            &format!("border{}Radius", corner.css()),
            expected,
            fit.radius,
        );
    }
}

/// The strokes along one side of a box, from its edge inward.
fn strokes(model: &BoxModel, side: Side) -> Vec<(i64, Rgba<u8>)> {
    let index = Side::ALL
        .iter()
        .position(|candidate| *candidate == side)
        .unwrap_or(0);
    model.strokes[index].clone()
}

/// Whether the pixel at `(x, y)` and the eight round it are one colour.
fn is_flat(view: &View<'_>, x: i64, y: i64) -> Option<Rgba<u8>> {
    let centre = view.pixel(x, y)?;
    for dy in -1..=1 {
        for dx in -1..=1 {
            if view.pixel(x + dx, y + dy)? != centre {
                return None;
            }
        }
    }
    Some(centre)
}

/// Checks every pixel of the frame that the reference PNG has in one colour
/// with the eight round it: the capture has that colour there.
///
/// Reported as `picture.flat`, with how many pixels were compared and, of a
/// mismatch, the first pixel and how many there are.
fn check_flat(rec: &mut Recorder, view: &View<'_>, reference: &View<'_>, rect: PixelRect) {
    let mut compared = 0usize;
    let mut wrong = 0usize;
    let mut first = None;
    for y in rect.y..rect.bottom() {
        for x in rect.x..rect.right() {
            let Some(wanted) = is_flat(reference, x, y) else {
                continue;
            };
            compared += 1;
            let found = view.pixel(x, y);
            if !found.is_some_and(|found| distance(found, wanted) <= FLAT_TOLERANCE) {
                wrong += 1;
                first.get_or_insert((x, y, wanted, found));
            }
        }
    }
    let total = (rect.width * rect.height).max(1) as usize;
    let expected = format!(
        "{compared} flat pixels of {total} as the reference has them ({}%)",
        compared * 100 / total
    );
    let actual = match first {
        None => expected.clone(),
        Some((x, y, wanted, found)) => format!(
            "{wrong} differ, the first at ({x}, {y}): {} where the reference has {}",
            found.map_or_else(|| "nothing".to_string(), rgb),
            rgb(wanted)
        ),
    };
    rec.text("picture.flat", expected, actual);
}

/// One edge between two fields of a row or column of the reference.
struct Edge {
    /// The first pixel measured, which is [`KEPT`] pixels into the first
    /// field, and one past the last, [`KEPT`] pixels into the second.
    from: i64,
    to: i64,
    before: Rgba<u8>,
    after: Rgba<u8>,
}

/// The edges of one line of pixels: every place two fields of at least
/// [`FIELD`] pixels, different enough to tell apart, are no more than
/// [`EDGE_REACH`] pixels from each other.
///
/// `steady` says whether a pixel of the line is the colour of the pixels on
/// either side of the line. An edge is measured only where the [`KEPT`]
/// pixels of both fields are: a line that runs along another edge, or
/// through a corner, has fields that are themselves a blend, which each
/// filter makes its own.
fn edges(line: &[Option<Rgba<u8>>], steady: impl Fn(usize) -> bool, origin: i64) -> Vec<Edge> {
    // The fields: runs of one colour.
    let mut fields: Vec<(usize, usize, Rgba<u8>)> = Vec::new();
    let mut start = 0;
    while start < line.len() {
        let Some(colour) = line[start] else {
            start += 1;
            continue;
        };
        let mut end = start + 1;
        while end < line.len() && line[end] == Some(colour) {
            end += 1;
        }
        if end - start >= FIELD {
            fields.push((start, end, colour));
        }
        start = end;
    }
    fields
        .windows(2)
        .filter(|pair| {
            let ((_, end, before), (start, _, after)) = (pair[0], pair[1]);
            start - end <= EDGE_REACH
                && distance(before, after) >= EDGE_CONTRAST
                && (end - KEPT..end).chain(start..start + KEPT).all(&steady)
        })
        .map(|pair| Edge {
            from: origin + (pair[0].1 - KEPT) as i64,
            to: origin + (pair[1].0 + KEPT) as i64,
            before: pair[0].2,
            after: pair[1].2,
        })
        .collect()
}

/// Where an edge is in a line of pixels: how many of the pixels measured
/// are the first field's, counting a pixel between the two colours as the
/// part of one it is.
fn edge_place(edge: &Edge, pixel: impl Fn(i64) -> Option<Rgba<u8>>) -> Option<f32> {
    let span: [f32; 3] =
        std::array::from_fn(|channel| edge.after[channel] as f32 - edge.before[channel] as f32);
    let scale: f32 = span.iter().map(|channel| channel * channel).sum();
    let mut second = 0.;
    for at in edge.from..edge.to {
        let found = pixel(at)?;
        let toward: f32 = (0..3)
            .map(|channel| (found[channel] as f32 - edge.before[channel] as f32) * span[channel])
            .sum();
        second += toward / scale;
    }
    Some((edge.to - edge.from) as f32 - second)
}

/// Checks where every edge of the frame's rows (`across`) or columns is,
/// against the reference PNG: see the module's account, [`edges`] and
/// [`EDGE_TOLERANCE`]. `frame` says whether the frame's own edge is one of
/// them.
///
/// Reported as `picture.edgesAcross` or `picture.edgesDown`: how far the
/// furthest edge is from the reference's. `.shift` is how far they are on
/// average, and `.count` how many were measured and, of a mismatch, where
/// the furthest is.
fn check_edges(
    rec: &mut Recorder,
    view: &View<'_>,
    reference: &View<'_>,
    model: &BoxModel,
    frame: Frame,
    across: bool,
) {
    let rect = model.rect;
    let reach = match frame {
        Frame::Crossed(reach) => reach,
        Frame::Inside(_) => 0,
    };
    let (lines, length, origin) = if across {
        (rect.y..rect.bottom(), rect.width, rect.x)
    } else {
        (rect.x..rect.right(), rect.height, rect.y)
    };
    let at = |line: i64, along: i64| if across { (along, line) } else { (line, along) };
    let first = origin - reach;
    let mut measured = 0usize;
    let mut sum = 0f32;
    let mut worst: Option<(f32, i64, i64)> = None;
    let mut missing = None;
    for line in lines {
        let pixels: Vec<Option<Rgba<u8>>> = (first..origin + length + reach)
            .map(|along| {
                let (x, y) = at(line, along);
                reference.pixel(x, y)
            })
            .collect();
        let steady = |index: usize| {
            let along = first + index as i64;
            let (before, after) = (at(line - 1, along), at(line + 1, along));
            let here = pixels[index];
            here.is_some()
                && reference.pixel(before.0, before.1) == here
                && reference.pixel(after.0, after.1) == here
        };
        for edge in edges(&pixels, steady, first) {
            if let Frame::Inside(inset) = frame {
                let (start, end) = (at(line, edge.from), at(line, edge.to - 1));
                if !inside(model, inset, start.0, start.1) || !inside(model, inset, end.0, end.1) {
                    continue;
                }
            }
            let read = |view: &View<'_>| {
                edge_place(&edge, |along| {
                    let (x, y) = at(line, along);
                    view.pixel(x, y)
                })
            };
            let (Some(wanted), Some(found)) = (read(reference), read(view)) else {
                missing.get_or_insert((line, edge.from));
                continue;
            };
            measured += 1;
            let off = found - wanted;
            sum += off;
            if worst.is_none_or(|(worst, _, _)| off.abs() > worst.abs()) {
                worst = Some((off, line, edge.from));
            }
        }
    }
    let property = if across {
        "picture.edgesAcross"
    } else {
        "picture.edgesDown"
    };
    let (line_name, along_name) = if across {
        ("row", "x")
    } else {
        ("column", "y")
    };
    if let Some((line, from)) = missing {
        rec.fail(
            property,
            "every edge of the reference inside the capture",
            format!("the edge of {line_name} {line} at {along_name} {from} is outside it"),
        );
        return;
    }
    let Some((off, line, from)) = worst else {
        rec.fail(property, "edges to measure", "none");
        return;
    };
    // In hundredths of a pixel, which is as fine as they are worth reading.
    let hundredths = |value: f32| (value * 100.).round() / 100.;
    rec.px_within(property, 0., hundredths(off), EDGE_TOLERANCE);
    rec.px_within(
        &format!("{property}.shift"),
        0.,
        hundredths(sum / measured as f32),
        SHIFT_TOLERANCE,
    );
    let counted = format!("{measured} edges, each where the reference has it");
    rec.text(
        &format!("{property}.count"),
        counted.clone(),
        if off.abs() <= EDGE_TOLERANCE + LENGTH_EPSILON {
            counted
        } else {
            format!(
                "the edge of {line_name} {line} at {along_name} {from} is {off:+.2}px from the \
                 reference's"
            )
        },
    );
}
