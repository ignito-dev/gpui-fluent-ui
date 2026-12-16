//! ColorPicker cases.
//!
//! A colour area, a colour slider and an alpha slider are gradients with a
//! thumb on them, and a whole picker is the three in a column. Each case is
//! checked for its box and its parts' boxes, then pixel by pixel against
//! the reference PNG:
//!
//! - every pixel away from a thumb and a rounded corner, to a level or two:
//!   the surfaces are rastered from SVG gradients, as the browser rasters
//!   CSS ones, each rounding its own way;
//! - a line through the middle of each thumb, across its border, ring and
//!   fill, to the same levels;
//! - the pixels a rounded corner or a thumb's edge only partly covers,
//!   which each renderer antialiases its own way, more loosely.
//!
//! A thumb's place along its rail is a fraction of the rail, often of a
//! pixel: Chromium paints it there, and GPUI on the nearest whole pixel,
//! where it snaps every quad's bounds. So a thumb is placed to within half a
//! pixel, and the line through it is drawn along the axis on which the
//! reference has it on a whole pixel.

use fluent_gallery::case::Case;
use fluent_gallery::pages::Page;
use fluent_snapshot::reference::Reference;
use fluent_snapshot::{PixelRect, Rect, View};
use gpui_fluent_ui::component::colorpicker::part;
use gpui_fluent_ui::theme::FluentAppearance;

use crate::checks::{
    CaseResult, Expected, Fit, Placing, Recorder, Subject, check_part_box, distance, rgb,
};
use crate::suite::{self, Worker};

/// Canvas kept round a specimen, as the reference crops it: a thumb at the
/// end of its rail reaches 11px past the box, and its shadow 6px further.
const PADDING: f32 = 16.;

/// How far a pixel of a surface or of a thumb may be from the reference's,
/// in levels per channel. Both renderers interpolate the stops in sRGB and
/// cover a whole pixel the same, each rounding its own way, and Chromium
/// dithers a gradient, which moves a pixel of it by a level more now and
/// then: 70 beside 73 and 71 along a run that changes by a level in ten.
const TOLERANCE: u8 = 3;

/// The window the specimens are captured in: a whole picker is 378px tall,
/// with the padding round it.
const VIEWPORT: (f32, f32) = (640., 480.);

/// How far a pixel only partly covered may be from the reference's: the
/// arc of a rounded corner, and round a thumb its shadow and the edge of
/// each ring.
///
/// Such a pixel is compared with the reference's and the eight round it,
/// and matches the nearest, to within a third of the step it is on (the
/// spread of the reference's nine) and never less than `EDGE_FLOOR`. A
/// thumb is at a fraction of a pixel in Chromium and at a whole pixel here,
/// so its antialiased edges fall up to half a pixel apart; and the one-pixel
/// borders GPUI draws itself (the area's frame, the alpha rail's) cover a
/// corner pixel by their distance from each edge where Skia takes the area
/// inside, up to a fifth of the step more. Where a white ring meets black in
/// high contrast the step is 255 levels, and where a grey border meets a
/// pink area 100. A ring or a corner of the wrong colour, width or place
/// differs from all nine by more, and a shadow, a soft step, is held to the
/// floor. (A quarter of the step fails by a few levels at the corners of
/// GPUI's one-pixel borders.)
const EDGE_SHARE: u8 = 3;

/// The least tolerance of a pixel only partly covered: for a shadow, whose
/// steps are a few levels, the rounding of two blurs.
const EDGE_FLOOR: u8 = 12;

/// How far round a thumb's box its shadow and its focus outline reach:
/// `shadow4` is blurred 4px and dropped 2px, and a focused slider thumb's
/// 2px outline is outside its 24px box.
const HALO: i64 = 7;

/// How far a thumb's place may be from the reference's: half a pixel, the
/// most a place rounded to a whole pixel is off.
const SNAP_TOLERANCE: f32 = 0.5;

/// The thickness of the area's and the alpha rail's border, and of a rail's
/// outline outside it.
const STROKE: f32 = 1.;

/// One ColorPicker case.
pub fn case(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
) -> CaseResult {
    let spec = suite::spec(theme, case)
        .padding(PADDING)
        .viewport(VIEWPORT.0, VIEWPORT.1);
    let capture = worker.capture(spec, page, case);
    let name = case.name().to_string();
    suite::checked(case, theme, capture, |rec, subject, expected, reference| {
        rec.px("width", expected.size.0, subject.width);
        rec.px("height", expected.size.1, subject.height);
        let shape = Shape::of(&name, subject, expected);
        for (name, id) in [
            ("area", part::AREA),
            ("hue", part::HUE),
            ("alpha", part::ALPHA),
        ] {
            if expected.part_record(name).is_some() {
                check_part(rec, subject, expected, name, id, &shape);
            }
        }
        let thumbs = check_thumbs(rec, subject, expected, &shape);
        let Some(reference) = reference else {
            rec.png_skipped("pixels");
            return;
        };
        compare(rec, subject, reference, &shape, &thumbs);
    })
}

/// What a case is made of, where the checks need to know.
struct Shape {
    /// The rounded rectangles whose corners are antialiased: the area's
    /// frame, each rail (with its border or outline), a picker's preview.
    rounded: Vec<Rounded>,
    /// Whether the case is a picker whose parts the layout places at whole
    /// pixels where Chromium has fractions: ColorAndSwatchPicker's sliders
    /// are 80% of the row less what the preview takes.
    fractional: bool,
    /// The edges of a box Chromium places at a fraction of a pixel, whose
    /// pixels are compared as partly covered.
    soft_boxes: Vec<Rect>,
}

/// A rounded rectangle, its corners' radius, and how far its paint reaches
/// past and inside the arc.
struct Rounded {
    rect: Rect,
    radius: f32,
    /// How far inside the arc its paint changes: the border.
    inside: f32,
    /// How far outside the arc its paint reaches: the outline.
    outside: f32,
}

impl Shape {
    fn of(name: &str, subject: &Subject<'_>, expected: &Expected) -> Self {
        // `borderRadiusMedium` in every theme, or none for a square shape.
        let radius = if name.contains("/square") { 0. } else { 4. };
        let fractional = name.ends_with("/preview");
        let mut rounded = Vec::new();
        let mut soft_boxes = Vec::new();
        let whole = Rect::new(0., 0., subject.width, subject.height);
        let area = if name.contains("/area/") {
            Some(whole)
        } else {
            subject.part(part::AREA)
        };
        if let Some(area) = area {
            rounded.push(Rounded {
                rect: area,
                radius,
                inside: STROKE,
                outside: 0.,
            });
        }
        for rail in subject.parts_named(part::RAIL) {
            // The alpha rail's box is its border's: 22px across.
            let bordered = rail.width.min(rail.height) > 21.;
            rounded.push(Rounded {
                rect: rail,
                radius: if bordered { radius + STROKE } else { radius },
                inside: if bordered { STROKE } else { 0. },
                outside: STROKE,
            });
        }
        if fractional {
            for name in ["preview", "hue", "alpha"] {
                if let Some(record) = expected.part_record(name)
                    && let Some((x, y)) = record.position
                {
                    soft_boxes.push(Rect::new(x, y, record.size.0, record.size.1));
                }
            }
            if let Some(record) = expected.part_record("preview")
                && let Some((x, y)) = record.position
            {
                rounded.push(Rounded {
                    rect: Rect::new(x, y, record.size.0, record.size.1),
                    radius,
                    inside: STROKE,
                    outside: 0.,
                });
            }
        }
        Self {
            rounded,
            fractional,
            soft_boxes,
        }
    }

    /// Whether the pixel at `(x, y)` is one a rounded corner or a box placed
    /// at a fraction of a pixel only partly covers.
    fn is_edge(&self, x: i64, y: i64) -> bool {
        let (cx, cy) = (x as f32 + 0.5, y as f32 + 0.5);
        let on_corner = self.rounded.iter().any(|rounded| {
            let Rounded {
                rect,
                radius,
                inside,
                outside,
            } = rounded;
            if *radius <= 0. {
                return false;
            }
            let left = rect.x + radius;
            let right = rect.x + rect.width - radius;
            let top = rect.y + radius;
            let bottom = rect.y + rect.height - radius;
            let dx = if cx < left {
                left - cx
            } else if cx > right {
                cx - right
            } else {
                return false;
            };
            let dy = if cy < top {
                top - cy
            } else if cy > bottom {
                cy - bottom
            } else {
                return false;
            };
            let distance = (dx * dx + dy * dy).sqrt();
            distance > radius - inside - 1. && distance < radius + outside + 1.
        });
        let on_soft_box = self.soft_boxes.iter().any(|rect| {
            let near = |edge: f32, at: f32| (at - edge).abs() < 1.5;
            let within = |from: f32, to: f32, at: f32| at > from - 1.5 && at < to + 1.5;
            (within(rect.y, rect.y + rect.height, cy)
                && (near(rect.x, cx) || near(rect.x + rect.width, cx)))
                || (within(rect.x, rect.x + rect.width, cx)
                    && (near(rect.y, cy) || near(rect.y + rect.height, cy)))
        });
        on_corner || on_soft_box
    }
}

/// Checks a part of a picker: its box, which a picker's layout decides by
/// lengths, but a ColorAndSwatchPicker's by a fraction of its row.
fn check_part(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    name: &str,
    id: &'static str,
    shape: &Shape,
) {
    if !shape.fractional {
        check_part_box(rec, subject, expected, name, id, Fit::EXACT);
        return;
    }
    let (Some(record), Some(found)) = (expected.part_record(name), subject.part(id)) else {
        rec.fail(name, "a part of the picker", "none observed");
        return;
    };
    let (x, y) = record.position.unwrap_or_default();
    // GPUI lays the row out at whole pixels.
    for (property, wanted, actual) in [
        ("x", x, found.x),
        ("y", y, found.y),
        ("width", record.size.0, found.width),
        ("height", record.size.1, found.height),
    ] {
        rec.px_within(
            &format!("{name}.{property}"),
            wanted,
            actual,
            SNAP_TOLERANCE,
        );
    }
}

/// A thumb of the case: where it is, and where the reference has it.
struct Thumb {
    found: Rect,
    wanted: Rect,
}

/// Checks the place of each thumb the reference records, and returns every
/// thumb of the case with the reference's box for it: its own, where the
/// manifest records none (a picker's alpha thumb), which the pixels then
/// check.
fn check_thumbs(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    shape: &Shape,
) -> Vec<Thumb> {
    let mut thumbs = Vec::new();
    // A picker records its first slider's rail and thumb: the hue slider's.
    let first_slider = subject.part(part::HUE).or_else(|| {
        (subject.part(part::AREA).is_none()).then_some(Rect::new(
            0.,
            0.,
            subject.width,
            subject.height,
        ))
    });
    let in_first = |rect: &Rect| {
        first_slider.is_some_and(|slider| {
            rect.y + rect.height / 2. >= slider.y
                && rect.y + rect.height / 2. <= slider.y + slider.height
        })
    };
    if let Some(rail) = subject
        .parts_named(part::RAIL)
        .into_iter()
        .find(|rail| in_first(rail))
    {
        place(
            rec,
            expected,
            "rail",
            rail,
            if shape.fractional {
                Placing::Centred
            } else {
                Placing::Exact
            },
        );
    }
    for (name, id) in [("areaThumb", part::AREA_THUMB), ("thumb", part::THUMB)] {
        for found in subject.parts_named(id) {
            let recorded = id == part::AREA_THUMB || in_first(&found);
            let wanted = recorded
                .then(|| place(rec, expected, name, found, Placing::Centred))
                .flatten()
                .unwrap_or(found);
            thumbs.push(Thumb { found, wanted });
        }
    }
    thumbs
}

/// Checks a part's box against the manifest's, its place as `placing` says
/// and its size exactly, and returns the manifest's box.
fn place(
    rec: &mut Recorder,
    expected: &Expected,
    name: &str,
    found: Rect,
    placing: Placing,
) -> Option<Rect> {
    let Some(record) = expected.part_record(name) else {
        rec.fail(name, "a part of the case", "not in the manifest");
        return None;
    };
    let (x, y) = record.position.unwrap_or_default();
    let placed = |rec: &mut Recorder, property: &str, wanted: f32, actual: f32| match placing {
        Placing::Exact => rec.px(property, wanted, actual),
        _ => rec.px_within(property, wanted, actual, SNAP_TOLERANCE),
    };
    placed(rec, &format!("{name}.x"), x, found.x);
    placed(rec, &format!("{name}.y"), y, found.y);
    if placing == Placing::Exact {
        rec.px(&format!("{name}.width"), record.size.0, found.width);
    } else {
        rec.px_within(
            &format!("{name}.width"),
            record.size.0,
            found.width,
            SNAP_TOLERANCE,
        );
    }
    rec.px(&format!("{name}.height"), record.size.1, found.height);
    Some(Rect::new(x, y, record.size.0, record.size.1))
}

/// The pixels a rect covers, grown by `by` on every side.
fn covered(rect: Rect, by: i64) -> PixelRect {
    let left = rect.x.floor() as i64 - by;
    let top = rect.y.floor() as i64 - by;
    let right = (rect.x + rect.width).ceil() as i64 + by;
    let bottom = (rect.y + rect.height).ceil() as i64 + by;
    PixelRect::new(left, top, right - left, bottom - top)
}

fn contains(rect: PixelRect, x: i64, y: i64) -> bool {
    x >= rect.x && x < rect.right() && y >= rect.y && y < rect.bottom()
}

/// The first pixel a tally found wrong: where it is, the reference's colour,
/// and the capture's, which a pixel off the capture has none of.
type Miss = (i64, i64, image::Rgba<u8>, Option<image::Rgba<u8>>);

/// A tally of the pixels compared under one property.
#[derive(Default)]
struct Tally {
    count: usize,
    wrong: usize,
    worst: u8,
    first: Option<Miss>,
}

impl Tally {
    fn add(&mut self, view: &View<'_>, reference: &View<'_>, at: (i64, i64), tolerance: u8) {
        let Some(wanted) = reference.pixel(at.0, at.1) else {
            return;
        };
        self.count += 1;
        let found = view.pixel(at.0, at.1);
        let off = found.map_or(u8::MAX, |found| distance(found, wanted));
        self.worst = self.worst.max(off);
        if off > tolerance {
            self.wrong += 1;
            self.first.get_or_insert((at.0, at.1, wanted, found));
        }
    }

    /// Adds the pixel at `at`, matched with the nearest of the reference's
    /// pixel there and the eight round it, to within a share of their
    /// spread: see [`EDGE_SHARE`].
    fn add_near(&mut self, view: &View<'_>, reference: &View<'_>, at: (i64, i64)) {
        let Some(wanted) = reference.pixel(at.0, at.1) else {
            return;
        };
        self.count += 1;
        let nine: Vec<image::Rgba<u8>> = (-1..=1)
            .flat_map(|dy| (-1..=1).map(move |dx| (at.0 + dx, at.1 + dy)))
            .filter_map(|(x, y)| reference.pixel(x, y))
            .collect();
        let spread = nine
            .iter()
            .flat_map(|a| nine.iter().map(move |b| distance(*a, *b)))
            .max()
            .unwrap_or(0);
        let tolerance = (spread / EDGE_SHARE).max(EDGE_FLOOR);
        let found = view.pixel(at.0, at.1);
        let off = found.map_or(u8::MAX, |found| {
            nine.iter()
                .map(|near| distance(found, *near))
                .min()
                .unwrap_or(u8::MAX)
        });
        self.worst = self.worst.max(off);
        if off > tolerance {
            self.wrong += 1;
            self.first.get_or_insert((at.0, at.1, wanted, found));
        }
    }

    fn record(self, rec: &mut Recorder, property: &str, tolerance: u8) {
        let how = format!("as the reference has them, ±{tolerance}");
        self.record_as(rec, property, &how);
    }

    fn record_near(self, rec: &mut Recorder, property: &str) {
        let how = format!(
            "as the reference has one of the nine round them, ±a third of their spread \
             or {EDGE_FLOOR}"
        );
        self.record_as(rec, property, &how);
    }

    fn record_as(self, rec: &mut Recorder, property: &str, how: &str) {
        let expected = format!("{} pixels {how}", self.count);
        let actual = match self.first {
            None => expected.clone(),
            Some((x, y, wanted, found)) => format!(
                "{} differ, at most by {}, the first at ({x}, {y}): {} where the reference has {}",
                self.wrong,
                self.worst,
                found.map_or_else(|| "nothing".to_string(), rgb),
                rgb(wanted)
            ),
        };
        rec.text(property, expected, actual);
    }
}

/// Compares the case with the reference PNG, pixel by pixel.
fn compare(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    reference: &Reference,
    shape: &Shape,
    thumbs: &[Thumb],
) {
    let view = &subject.view;
    let wanted = reference.view();
    let pad = PADDING as i64;
    let all = PixelRect::new(
        -pad,
        -pad,
        subject.width.round() as i64 + 2 * pad,
        subject.height.round() as i64 + 2 * pad,
    );
    // Each thumb with the pixels round it its shadow and rings reach, at
    // its own place and at the reference's.
    let halos: Vec<(PixelRect, PixelRect)> = thumbs
        .iter()
        .map(|thumb| (covered(thumb.found, HALO), covered(thumb.wanted, HALO)))
        .collect();

    let mut surface = Tally::default();
    let mut edges = Tally::default();
    let mut rims = Tally::default();
    for y in all.y..all.bottom() {
        for x in all.x..all.right() {
            let near_thumb = halos
                .iter()
                .any(|(found, wanted)| contains(*found, x, y) || contains(*wanted, x, y));
            if near_thumb {
                rims.add_near(view, &wanted, (x, y));
            } else if shape.is_edge(x, y) {
                edges.add_near(view, &wanted, (x, y));
            } else {
                surface.add(view, &wanted, (x, y), TOLERANCE);
            }
        }
    }
    surface.record(rec, "pixels", TOLERANCE);
    edges.record_near(rec, "edge pixels");
    rims.record_near(rec, "pixels round the thumbs");

    let mut lines = Tally::default();
    for thumb in thumbs {
        thumb_line(view, &wanted, thumb, &mut lines);
    }
    lines.record(rec, "thumb pixels", TOLERANCE);
}

/// Compares a line of pixels through the middle of a thumb, across its
/// border, ring and fill, with the reference's line through its own.
///
/// The line runs along the axis on which the reference has the thumb at a
/// whole pixel, so that the rings cross it at whole pixels in both. Only the
/// pixels whose neighbours along the line are theirs too in the reference
/// are compared here: the fill, and the middle of each ring. Chromium
/// softens the edge of each ring a little into the pixels either side even
/// where it falls on a pixel boundary, and GPUI covers those pixels whole;
/// they are compared with the thumb's other partly covered pixels, under
/// "edge pixels".
fn thumb_line(view: &View<'_>, reference: &View<'_>, thumb: &Thumb, tally: &mut Tally) {
    let Thumb { found, wanted } = thumb;
    let whole = |at: f32| (at - at.round()).abs() < 0.01;
    let side = found.width.round() as i64;
    let half = side / 2 - 1;
    let (fx, fy) = (found.x.round() as i64, found.y.round() as i64);
    let (wx, wy) = (wanted.x.round() as i64, wanted.y.round() as i64);
    let vertical_line = whole(wanted.y) || !whole(wanted.x);
    for step in 0..side {
        let (ours, theirs, before, after) = if vertical_line {
            (
                (fx + half, fy + step),
                (wx + half, wy + step),
                (wx + half, wy + step - 1),
                (wx + half, wy + step + 1),
            )
        } else {
            (
                (fx + step, fy + half),
                (wx + step, wy + half),
                (wx + step - 1, wy + half),
                (wx + step + 1, wy + half),
            )
        };
        let Some(wanted_pixel) = reference.pixel(theirs.0, theirs.1) else {
            continue;
        };
        let flat = [before, after].iter().all(|at| {
            reference
                .pixel(at.0, at.1)
                .is_some_and(|pixel| distance(pixel, wanted_pixel) <= TOLERANCE)
        });
        if !flat {
            continue;
        }
        tally.count += 1;
        let found_pixel = view.pixel(ours.0, ours.1);
        let off = found_pixel.map_or(u8::MAX, |pixel| distance(pixel, wanted_pixel));
        tally.worst = tally.worst.max(off);
        if off > TOLERANCE {
            tally.wrong += 1;
            tally
                .first
                .get_or_insert((ours.0, ours.1, wanted_pixel, found_pixel));
        }
    }
}
