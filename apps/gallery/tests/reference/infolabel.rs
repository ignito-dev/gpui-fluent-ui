//! InfoLabel cases.
//!
//! A case is one of four things (`pages::infolabel::Form`):
//!
//! - the label and its button, the button in a state. The pointer is aimed
//!   at the button, or Tab reaches it: the label has no states;
//! - the same with the surface open, captured in the box that leaves the
//!   surface room. The reference's crop holds the label alone, in the
//!   surface's shadow, so what the button paints there is compared with the
//!   PNG and not with the canvas;
//! - the open surface, with its arrow, and the button and the label outside
//!   it. The arrow is not at the middle of the surface's edge, as a
//!   Popover's is, so the checks `popover.rs` has for an arrow are written
//!   again here for one that is found by its own box;
//! - a field whose label has the button.
//!
//! The label and the required marker are inline boxes in the reference, and
//! are compared as the lines they are set on, as `label.rs` explains.
//!
//! # Where the surface starts
//!
//! The surface is put where its arrow is on the button's centre. The
//! arrow's centre is `1px + 8px + arrow * √2 / 2` from the surface's start,
//! 13.24px for the 6px arrow and 14.66px for the 8px one, and GPUI lays
//! boxes out on whole pixels: 13px and 15px ([`CENTRING_TOLERANCE`] covers
//! either, and `arrow.x` is checked with it). The browser then puts the
//! surface on a whole pixel of the page, while the button, which follows a
//! label 69.22px wide, is between two: half a pixel more, at most. So the
//! button is within [`START_TOLERANCE`] of where the reference has it under
//! the surface.

use fluent_gallery::case::{Case, State};
use fluent_gallery::pages::Page;
use fluent_gallery::pages::infolabel::{Form, ROOT};
use fluent_snapshot::reference::{Part, Reference, Style};
use fluent_snapshot::{Capture, Interaction, PixelRect, Rect, Side, Target, View, ink_peak};
use gpui_fluent_ui::component::field;
use gpui_fluent_ui::component::infolabel::part;
use gpui_fluent_ui::theme::FluentAppearance;
use image::Rgba;

use crate::checks::{
    BoxModel, CENTRING_TOLERANCE, CaseResult, Expected, Fit, LENGTH_EPSILON, Placing, Recorder,
    Subject, TEXT_COLOR_TOLERANCE, check_fill, check_hairline_color, check_ink_box,
    check_ink_color, check_part_box, check_part_paint, check_radii, check_strokes, css_color,
    distance, length, over, pixels,
};
use crate::suite::{self, Worker};
use crate::text::lead;

/// How far the button may be from where the reference has it under the
/// surface: see the module's note.
const START_TOLERANCE: f32 = CENTRING_TOLERANCE + 0.34;

/// How far an edge the reference has between two pixels may be from it: the
/// half pixel GPUI's snapping moves it by, at most. `field.rs` says where.
const SNAPPED: f32 = 0.5;

/// Chromium lays lengths out in 64ths of a pixel, so the arrow's square is
/// 8.46875px wide and its rotated bounds 11.98px, where GPUI lays the same
/// box out at 12px. `popover.rs` has the same allowance for the same box.
const LAYOUT_UNIT_SLACK: f32 = 0.03;

/// How far a pixel of a drop shadow may be from the reference's: the same
/// Gaussians rasterised by two libraries. `popover.rs` says which.
const SHADOW_TOLERANCE: u8 = 6;

/// The least an arrow must stand out from the shadow around it, in levels,
/// for its outline to be found as ink. `popover.rs` says why.
const CLEAR_ARROW: u8 = 24;

/// One info label case.
pub fn case(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
) -> CaseResult {
    match Form::of(case.name()) {
        Some(Form::Label) => label(worker, page, case, theme),
        Some(Form::Open) => open(worker, page, case, theme),
        Some(Form::Surface) => {
            let capture = crate::popover::capture(worker, page, case, theme);
            suite::checked_in(case, theme, capture, check_surface)
        }
        Some(Form::Field) | None => suite::control(worker, page, case, theme, check_field),
    }
}

/// What the label is drawn on, which is what its button's paint is read
/// against.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Ground {
    /// The canvas.
    Canvas,
    /// The canvas under the open surface's shadow, in the reference as
    /// here: the paint is compared with the PNG.
    Shaded,
}

/// The label and its button, the button in the state the case names.
fn label(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
) -> CaseResult {
    let state = case.state();
    let capture = if state.is_interaction() {
        let spec = suite::spec(theme, case).interaction(Interaction::Rest);
        worker.session(spec, page, case, |session| {
            let button = Target::element(part::INFO_BUTTON);
            match state {
                State::Hover => session.hover(&button)?,
                State::Pressed => session.press(&button)?,
                // The button is the specimen's one tab stop.
                _ => session.tab()?,
            }
            session.capture()
        })
    } else {
        worker.capture(suite::spec(theme, case), page, case)
    };
    suite::checked(case, theme, capture, |rec, subject, expected, reference| {
        check_root(rec, subject, expected);
        check_parts(rec, subject, expected, reference, Ground::Canvas);
    })
}

/// The label with its surface open above it.
fn open(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
) -> CaseResult {
    let capture = crate::popover::capture(worker, page, case, theme);
    suite::checked_in(case, theme, capture, |rec, capture, expected, reference| {
        let (Some(subject), Some(root)) = (
            Subject::element(capture, ROOT, capture.canvas),
            capture.element(ROOT),
        ) else {
            rec.fail("part", "an info label", "not in the capture");
            return None;
        };
        check_root(rec, &subject, expected);
        let button = check_parts(rec, &subject, expected, reference, Ground::Shaded);

        // The surface, which the reference places from the label's corner
        // and this places from the button: see the module's note.
        let surface = capture.element(part::SURFACE);
        let records = (
            expected.part_record("surface"),
            expected.part_record("infoButton"),
        );
        match (records, surface, button) {
            ((Some(record), Some(button_record)), Some(surface), Some(button)) => {
                if let (Some((x, y)), Some((button_x, button_y))) =
                    (record.position, button_record.position)
                {
                    rec.px_within(
                        "surface.x",
                        x - button_x,
                        surface.x - root.x - button.x,
                        START_TOLERANCE,
                    );
                    rec.px("surface.y", y - button_y, surface.y - root.y - button.y);
                }
                rec.px_text("surface.width", record.size.0, surface.width);
                rec.px("surface.height", record.size.1, surface.height);
            }
            ((None, _), ..) => rec.fail("surface", "a part of the case", "not in the manifest"),
            (_, None, _) => rec.fail("surface", "an open surface", "not in the capture"),
            _ => {}
        }
        Some(around(capture, root, expected.case().pad()))
    })
}

/// `rect`, a box of the capture's specimen, with `pad` around it, in the
/// capture's image.
fn around(capture: &Capture, rect: Rect, pad: f32) -> PixelRect {
    let at = |value: f32| value.round() as i64;
    PixelRect::new(
        at(capture.origin.0 + rect.x - pad),
        at(capture.origin.1 + rect.y - pad),
        at(rect.width + pad * 2.),
        at(rect.height + pad * 2.),
    )
}

/// The info label's own box: as wide as its text and its button, and a line
/// tall. It paints nothing.
fn check_root(rec: &mut Recorder, subject: &Subject<'_>, expected: &Expected) {
    rec.px_text("width", expected.size.0, subject.width);
    rec.px("height", expected.size.1, subject.height);
}

/// A part the manifest calls `name`, observed as `id`, or a mismatch saying
/// which is missing. A part the case does not have must not be there either.
fn part_of(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    name: &str,
    id: &'static str,
) -> Option<(Rect, Part)> {
    match (expected.part_record(name), subject.part(id)) {
        (Some(record), Some(found)) => Some((found, record)),
        (Some(_), None) => {
            rec.fail(
                name,
                "a part of the info label",
                format!("no one element observed as `{id}`"),
            );
            None
        }
        (None, Some(_)) => {
            rec.fail(name, "no such part", "one");
            None
        }
        (None, None) => None,
    }
}

/// The parts of an info label in `subject`, which is the info label itself
/// or the field it is the label of: the label's text, the required marker,
/// the button, its glyph, and the focus ring. Returns the button's box.
fn check_parts(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
    ground: Ground,
) -> Option<Rect> {
    check_text(rec, subject, expected, reference);

    let (button, record) = check_part_box(
        rec,
        subject,
        expected,
        "infoButton",
        part::INFO_BUTTON,
        // Straight after the label's text.
        Fit::EXACT.x(Placing::ByText),
    )?;
    let fill = match ground {
        Ground::Canvas => Some(check_part_paint(
            rec,
            subject,
            "infoButton",
            &record.style,
            button,
            subject.ground,
            &Side::ALL,
        )),
        Ground::Shaded => check_shaded_fill(rec, &subject.view, reference, "infoButton", button),
    };
    check_glyph(rec, subject, expected, reference, button, fill, ground);
    if ground == Ground::Canvas {
        check_focus_ring(rec, subject, expected, button, &record);
    }
    Some(button)
}

/// The label's text and the required marker: where the line is, its colour,
/// and where its ink is.
fn check_text(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
) {
    let Some((found, record)) = part_of(rec, subject, expected, "label", part::LABEL) else {
        return;
    };
    let style = &record.style;
    let line_height = length(style, "lineHeight");
    // The recorded box is the inline box, which starts this far down the
    // line the label is laid out as here.
    let lead = lead(line_height, record.size.1);
    if let Some((x, y)) = record.position {
        rec.px("label.x", x, found.x);
        rec.px("label.y", y, found.y + lead as f32);
    }
    rec.px_text("label.width", record.size.0, found.width);
    rec.px("label.lineHeight", line_height, found.height);

    // The line is read as far as the reference's label goes, in whole
    // pixels: the label here is up to a pixel wider, and in that pixel the
    // reference has the button, which is filled in high contrast. A focus
    // ring starts before the label ends, in the reference as here, and the
    // line is read up to it.
    let rect = pixels(found);
    let ends = [
        record.position.map(|(x, _)| x + record.size.0),
        expected
            .part_record("focusRing")
            .and_then(|ring| ring.position)
            .map(|(x, _)| x),
    ];
    let end = ends
        .into_iter()
        .flatten()
        .fold(found.right(), f32::min)
        .floor() as i64;
    let line = PixelRect::new(
        rect.x,
        rect.y + lead,
        end - rect.x,
        record.size.1.round() as i64,
    );
    let marker = check_required(rec, subject, expected, reference, line);
    let text = PixelRect::new(
        line.x,
        line.y,
        marker.map_or(line.width, |marker| marker.x - line.x),
        line.height,
    );
    // The most covered pixel of a word is the text's colour whatever is
    // behind it, so this reads the same under a shadow.
    check_ink_color(
        rec,
        &subject.view,
        "label.color",
        text,
        subject.ground,
        css_color(style, "color"),
        TEXT_COLOR_TOLERANCE,
    );
    check_ink_box(
        rec,
        &subject.view,
        reference,
        "label.ink",
        text,
        (line.x, line.y),
    );
}

/// The required marker, where the case has one: an inline box on the
/// label's line. Returns the rows of the line it covers.
fn check_required(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
    line: PixelRect,
) -> Option<PixelRect> {
    let (found, record) = part_of(rec, subject, expected, "required", part::REQUIRED)?;
    let style = &record.style;
    let line_height = length(style, "lineHeight");
    let lead = lead(line_height, record.size.1);
    if let Some((x, y)) = record.position {
        // Straight after the label's text: its place is the text's width.
        rec.px_placed("required.x", x, found.x, Placing::ByText);
        rec.px("required.y", y, found.y + lead as f32);
    }
    rec.px_text("required.width", record.size.0, found.width);
    rec.px("required.lineHeight", line_height, found.height);
    // From half way through the 4px of padding before the glyph: the last
    // letter of the text ends in the marker's first pixel.
    let x = found.x.round() as i64 + 2;
    let marker = PixelRect::new(x, line.y, line.right() - x, line.height);

    // The glyph is one small `*` whose strokes are thinner than a pixel, so
    // it is held to the colour the reference painted it, read the same way
    // from the PNG; `label.rs` says why. Each image is read against its own
    // ground, the first pixel of the marker's box, which is above the glyph
    // and before it.
    match reference {
        Some(reference) => {
            let wanted = reference.view();
            let read = |view: &View<'_>| {
                let ground = view.pixel(marker.x, marker.y)?;
                Some((ground, ink_peak(view, marker, ground)))
            };
            match (read(&wanted), read(&subject.view)) {
                (Some((ground, wanted)), Some((_, found))) => rec.png_hairline(
                    "required.color",
                    over(css_color(style, "color"), ground),
                    ground,
                    wanted,
                    found,
                ),
                _ => rec.fail(
                    "required.color",
                    "a fill to read the glyph against",
                    "nothing",
                ),
            }
        }
        None => rec.png_skipped("required.color"),
    }
    check_ink_box(
        rec,
        &subject.view,
        reference,
        "required.ink",
        marker,
        (marker.x, marker.y),
    );
    // The text's rows end where the marker's box starts.
    Some(PixelRect::new(
        x - 2,
        marker.y,
        marker.width + 2,
        marker.height,
    ))
}

/// A point that is the fill of the button in the reference and here: its
/// second column, half way down.
///
/// The button is less than a pixel from where the reference has it, so the
/// column is inside both; the glyph's ink starts four pixels in at the
/// nearest (the large button's 2px of padding, and the 2px the circle
/// stands in from its 20px box).
fn fill_at(button: PixelRect) -> (i64, i64) {
    (button.x + 1, button.y + button.height / 2)
}

/// The fill of a button under the surface's shadow, compared with the PNG.
/// Returns the colour found.
fn check_shaded_fill(
    rec: &mut Recorder,
    view: &View<'_>,
    reference: Option<&Reference>,
    name: &str,
    button: Rect,
) -> Option<Rgba<u8>> {
    let (x, y) = fill_at(pixels(button));
    let found = view.pixel(x, y);
    let property = format!("{name}.backgroundColor");
    match reference {
        Some(reference) => rec.png_color(
            &property,
            reference.view().pixel(x, y),
            found,
            SHADOW_TOLERANCE,
        ),
        None => rec.png_skipped(&property),
    }
    found
}

/// The colour of a glyph under the surface's shadow: its most covered pixel
/// in each image, read against that image's own fill at `ground_at`, as
/// `popover.rs` reads the label of a trigger in a shadow.
fn check_shaded_ink(
    rec: &mut Recorder,
    view: &View<'_>,
    reference: Option<&Reference>,
    property: &str,
    region: PixelRect,
    ground_at: (i64, i64),
) {
    let Some(reference) = reference else {
        rec.png_skipped(property);
        return;
    };
    let peak = |view: &View<'_>| {
        let ground = view.pixel(ground_at.0, ground_at.1)?;
        ink_peak(view, region, ground)
    };
    rec.png_color(
        property,
        peak(&reference.view()),
        peak(view),
        TEXT_COLOR_TOLERANCE,
    );
}

/// The button's glyph: which of the two it is, its box, its colour, and
/// where its ink is.
///
/// The manifest records the glyph that is shown, `iconRegular` or
/// `iconFilled`. Both are a circle of the same size, so that the right one
/// is drawn is read from inside the circle, beside the `i`: the glyph's
/// colour in the filled one, the fill in the regular one.
fn check_glyph(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
    button: Rect,
    fill: Option<Rgba<u8>>,
    ground: Ground,
) {
    let filled = expected.part_record("iconFilled").is_some();
    let name = if filled { "iconFilled" } else { "iconRegular" };
    let Some((rect, record)) = check_part_box(
        rec,
        subject,
        expected,
        name,
        part::ICON,
        Fit::EXACT.x(Placing::ByText),
    ) else {
        return;
    };
    let view = &subject.view;
    let color = css_color(&record.style, "color");
    let glyph = pixels(rect);
    let ground_at = fill_at(pixels(button));
    // One column more at the start, where the reference's glyph begins when
    // its label is narrower than a whole pixel.
    let region = PixelRect::new(glyph.x - 1, glyph.y, glyph.width + 1, glyph.height);

    if ground == Ground::Shaded {
        // The surface's shadow is cast over the button as over the canvas.
        check_shaded_ink(
            rec,
            view,
            reference,
            &format!("{name}.color"),
            region,
            ground_at,
        );
    } else if filled {
        // A disc covers whole pixels, so its colour is read as a text's is.
        if let Some(fill) = fill {
            check_ink_color(
                rec,
                view,
                &format!("{name}.color"),
                region,
                fill,
                color,
                TEXT_COLOR_TOLERANCE,
            );
        }
    } else {
        // A ring one pixel wide.
        check_hairline_color(
            rec,
            view,
            reference,
            &format!("{name}.color"),
            region,
            ground_at,
            color,
        );
    }
    check_ink_box(
        rec,
        view,
        reference,
        &format!("{name}.ink"),
        region,
        ground_at,
    );

    // Inside the circle, a quarter of the way across and half way down.
    let inside = (glyph.x + glyph.width / 4, glyph.y + glyph.height / 2);
    let property = format!("{name}.inside");
    match reference {
        Some(reference) => rec.png_color(
            &property,
            reference.view().pixel(inside.0, inside.1),
            view.pixel(inside.0, inside.1),
            if filled {
                TEXT_COLOR_TOLERANCE
            } else {
                SHADOW_TOLERANCE
            },
        ),
        None => rec.png_skipped(&property),
    }
}

/// The focus ring round the button, or that there is none.
fn check_focus_ring(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    button: Rect,
    button_record: &Part,
) {
    let view = &subject.view;
    let button = pixels(button);
    let Some(ring) = expected.part_record("focusRing") else {
        // Nothing is painted round the button. Above, below and after it:
        // the label is before it.
        let middle = (button.x + button.width / 2, button.y + button.height / 2);
        let around = [
            (middle.0, button.y - 1),
            (middle.0, button.bottom()),
            (button.right(), middle.1),
        ];
        let clear = around
            .into_iter()
            .all(|(x, y)| view.pixel(x, y) == Some(subject.ground));
        rec.text(
            "focusRing",
            "none",
            if clear {
                "none"
            } else {
                "something round the button"
            },
        );
        return;
    };
    // The ring's box is recorded from the label's corner. Here it is the
    // same distance from the button, which is where the button is here.
    let (Some((x, y)), Some((button_x, button_y))) = (ring.position, button_record.position) else {
        rec.fail("focusRing", "a box round the button", "no recorded place");
        return;
    };
    let rect = PixelRect::new(
        button.x + (x - button_x).round() as i64,
        button.y + (y - button_y).round() as i64,
        ring.size.0.round() as i64,
        ring.size.1.round() as i64,
    );
    // As `checks::check_ring` reads a ring, but for what is past it: the
    // label is before it, and ends under its first two pixels.
    let mut style = ring.style.clone();
    for (recorded, mirrored) in [("TopLeft", "TopRight"), ("BottomLeft", "BottomRight")] {
        if !style.contains_key(&format!("border{mirrored}Radius"))
            && let Some(radius) = ring.style.get(&format!("border{recorded}Radius")).cloned()
        {
            style.insert(format!("border{mirrored}Radius"), radius);
        }
    }
    let model = BoxModel::from_style(&style, rect, subject.ground);
    check_strokes(rec, view, &model, subject.ground, "focusRing.");
    check_radii(rec, view, &model, "focusRing.");
    let middle = (rect.x + rect.width / 2, rect.y + rect.height / 2);
    let past = [
        (middle.0, rect.y - 1),
        (middle.0, rect.y - 2),
        (middle.0, rect.bottom()),
        (middle.0, rect.bottom() + 1),
        (rect.right(), middle.1),
        (rect.right() + 1, middle.1),
    ];
    let clear = past
        .into_iter()
        .all(|(x, y)| view.pixel(x, y) == Some(subject.ground));
    rec.text(
        "focusRing.outline",
        "none",
        if clear {
            "none"
        } else {
            "something past the ring"
        },
    );
}

/// A field whose label is an info label: the field's box, the label's box
/// with the field's padding, the label's parts, and where the control is.
fn check_field(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
) {
    rec.px("width", expected.size.0, subject.width);
    rec.px("height", expected.size.1, subject.height);

    // The info label's root carries the field label's padding in the
    // reference; here the field's label box does.
    check_part_box(
        rec,
        subject,
        expected,
        "infoLabel",
        field::part::LABEL,
        Fit::TEXT,
    );
    check_parts(rec, subject, expected, reference, Ground::Canvas);

    if let Some((found, record)) = part_of(rec, subject, expected, "control", field::part::CONTROL)
    {
        // A horizontal field's second column starts a third of the way
        // across, between two pixels: `field.rs` says how it is compared.
        if let Some((x, y)) = record.position {
            px_snapped(rec, "control.x", x, found.x);
            rec.px("control.y", y, found.y);
        }
        px_snapped(rec, "control.width", record.size.0, found.width);
        rec.px("control.height", record.size.1, found.height);
    }
}

/// An edge or a length: exact where the reference has it on a whole pixel,
/// within [`SNAPPED`] where it is between two.
fn px_snapped(rec: &mut Recorder, property: &str, expected: f32, actual: f32) {
    if (expected - expected.round()).abs() < LENGTH_EPSILON {
        rec.px(property, expected, actual);
    } else {
        rec.px_within(property, expected, actual, SNAPPED);
    }
}

/// The open surface: its box and paint, its text, its arrow, and the button
/// and the label under it. Returns what the reference's crop holds: the
/// three, and the canvas kept round them for the shadow.
fn check_surface(
    rec: &mut Recorder,
    capture: &Capture,
    expected: &Expected,
    reference: Option<&Reference>,
) -> Option<PixelRect> {
    let style = &expected.style;
    let (Some(subject), Some(surface)) = (
        Subject::element(capture, part::SURFACE, capture.canvas),
        capture.element(part::SURFACE),
    ) else {
        rec.fail("part", "a surface", "not in the capture");
        return None;
    };
    let view = &subject.view;

    // A surface whose text wraps is as wide as the maximum allows; one of a
    // single line is as wide as its text.
    if expected.name().ends_with("/long") {
        rec.px("width", expected.size.0, subject.width);
    } else {
        rec.px_text("width", expected.size.0, subject.width);
    }
    rec.px("height", expected.size.1, subject.height);

    let model = BoxModel::from_style(style, subject.rect(), subject.ground);
    let fill = check_fill(rec, view, &model, "backgroundColor");
    // The arrow is near the start of the bottom side, clear of its middle,
    // which is where a stroke is read.
    check_strokes(rec, view, &model, fill, "");
    check_radii(rec, view, &model, "");
    check_drop_shadow(rec, view, style, reference, subject.rect(), subject.ground);
    check_surface_text(rec, &subject, expected, reference, fill);

    // The button, which the record places from the surface's corner.
    let from_surface = |rect: Rect| {
        Rect::new(
            rect.x - surface.x,
            rect.y - surface.y,
            rect.width,
            rect.height,
        )
    };
    let trigger = capture.element(part::INFO_BUTTON).map(from_surface);
    let trigger_record = expected.part_record("trigger");
    match (&trigger_record, trigger) {
        (Some(record), Some(trigger)) => {
            if let Some((x, y)) = record.position {
                rec.px_within("trigger.x", x, trigger.x, START_TOLERANCE);
                rec.px("trigger.y", y, trigger.y);
            }
            rec.px("trigger.width", record.size.0, trigger.width);
            rec.px("trigger.height", record.size.1, trigger.height);
            // It is in the surface's shadow, in the reference as here.
            check_shaded_fill(rec, view, reference, "trigger", trigger);
            check_shaded_ink(
                rec,
                view,
                reference,
                "trigger.color",
                pixels(trigger).inset(2),
                fill_at(pixels(trigger)),
            );
        }
        (Some(_), None) => rec.fail("trigger", "a button", "not in the capture"),
        (None, _) => rec.fail("trigger", "a part of the case", "not in the manifest"),
    }

    // How far the button is: the arrow is read up to it.
    let gap = trigger.map(|trigger| (trigger.y - subject.height).round() as i64);
    check_arrow(rec, &subject, expected, reference, fill, gap);

    // The label, which ends where the button starts.
    let label = capture.element(part::LABEL).map(from_surface);
    match (expected.part_record("label"), label) {
        (Some(record), Some(label)) => {
            let line_height = length(&record.style, "lineHeight");
            let lead = lead(line_height, record.size.1) as f32;
            let places = (
                record.position,
                trigger_record.as_ref().and_then(|record| record.position),
                trigger,
            );
            if let (Some((x, y)), Some((trigger_x, trigger_y)), Some(trigger)) = places {
                // Three recorded lengths, each written to two places.
                rec.px_within(
                    "label.end",
                    x + record.size.0 - trigger_x,
                    label.right() - trigger.x,
                    LENGTH_EPSILON,
                );
                rec.px("label.y", y - trigger_y, label.y + lead - trigger.y);
            }
            rec.px_text("label.width", record.size.0, label.width);
            rec.px("label.lineHeight", line_height, label.height);
        }
        (Some(_), None) => rec.fail("label", "a label", "not in the capture"),
        (None, _) => rec.fail("label", "a part of the case", "not in the manifest"),
    }

    let held = [trigger, label].into_iter().flatten().fold(
        Rect::new(0., 0., surface.width, surface.height),
        |held, rect| held.union(&rect),
    );
    let held = Rect::new(
        held.x + surface.x,
        held.y + surface.y,
        held.width,
        held.height,
    );
    Some(around(capture, held, expected.case().pad()))
}

/// The surface's text: its colour, and where the ink of each line is, which
/// is where the text wraps.
fn check_surface_text(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
    fill: Rgba<u8>,
) {
    let style = &expected.style;
    let view = &subject.view;
    let rect = subject.rect();
    let inset = (length(style, "borderTopWidth") + length(style, "paddingTop")).round() as i64;
    let content = PixelRect::new(
        inset,
        inset,
        rect.width - inset * 2,
        rect.height - inset * 2,
    );
    check_ink_color(
        rec,
        view,
        "color",
        content,
        fill,
        css_color(style, "color"),
        TEXT_COLOR_TOLERANCE,
    );
    let line_height = length(style, "lineHeight").round() as i64;
    if line_height <= 0 {
        rec.fail("lineHeight", "a line height", "none");
        return;
    }
    let lines = content.height / line_height;
    for line in 0..lines {
        let rows = PixelRect::new(
            content.x,
            content.y + line * line_height,
            content.width,
            line_height,
        );
        // The last pixel of a line's first row is above every glyph.
        check_ink_box(
            rec,
            view,
            reference,
            &format!("text.line{}.ink", line + 1),
            rows,
            (rows.right() - 1, rows.y),
        );
    }
}

/// Checks the shadow a `filter: drop-shadow(...)` casts under the surface.
///
/// It is read just under the bottom edge near the end, which is clear of
/// the arrow and of the button: both are at the start.
fn check_drop_shadow(
    rec: &mut Recorder,
    view: &View<'_>,
    style: &Style,
    reference: Option<&Reference>,
    rect: PixelRect,
    ground: Rgba<u8>,
) {
    let Some(filter) = style
        .get("filter")
        .filter(|value| value.contains("drop-shadow"))
    else {
        return;
    };
    // A black shadow on a black canvas is there and cannot be seen.
    let visible = filter
        .split("drop-shadow(")
        .filter_map(|layer| {
            let end = layer.find(')')?;
            fluent_snapshot::reference::parse_color(&layer[..=end])
        })
        .any(|color| {
            color[3] > 0 && over(Rgba([color[0], color[1], color[2], 255]), ground) != ground
        });
    if !visible {
        return;
    }
    let inset = length(style, "borderBottomRightRadius").round() as i64 + 4;
    let below = (rect.right() - 1 - inset, rect.bottom());
    let describe = |present: bool| if present { "a shadow below" } else { "none" };
    rec.text(
        "filter",
        describe(true),
        describe(
            view.pixel(below.0, below.1)
                .is_some_and(|below| below != ground),
        ),
    );
    match reference {
        // The reference's surface is narrower by the part of a pixel its
        // text is, so its own end is that much nearer; the shadow is level
        // along the edge there.
        Some(reference) => rec.png_color(
            "filter.below",
            reference.view().pixel(below.0 - 1, below.1),
            view.pixel(below.0, below.1),
            SHADOW_TOLERANCE,
        ),
        None => rec.png_skipped("filter.below"),
    }
}

/// Checks the colour of the arrow's outline, a one-pixel line at 45 degrees,
/// by the rule `popover.rs` has for it: such a line covers at most nine
/// tenths of any pixel it crosses, so its most covered pixel is checked to
/// be the stroke's colour over the fill, at no less than seven tenths. The
/// reference's own peak is anywhere from there to the whole colour, with
/// where the tip lands.
fn check_outline_color(
    rec: &mut Recorder,
    view: &View<'_>,
    property: &str,
    region: PixelRect,
    fill: Rgba<u8>,
    stroke: Rgba<u8>,
) {
    const LEAST: f32 = 0.7;
    let describe = |coverage: f32| {
        format!(
            "{} at {:.0}% or more",
            crate::checks::rgb(stroke),
            coverage * 100.
        )
    };
    let Some(peak) = ink_peak(view, region, fill) else {
        rec.text(property, describe(LEAST), "no outline");
        return;
    };
    // The coverage the strongest channel implies, and whether the others
    // agree with it.
    let channel = (0..3)
        .max_by_key(|channel| stroke[*channel].abs_diff(fill[*channel]))
        .unwrap_or(0);
    let span = stroke[channel] as f32 - fill[channel] as f32;
    let coverage = ((peak[channel] as f32 - fill[channel] as f32) / span).clamp(0., 1.);
    let mixed = Rgba([0, 1, 2, 3].map(|index| {
        if index == 3 {
            255
        } else {
            (fill[index] as f32 + (stroke[index] as f32 - fill[index] as f32) * coverage).round()
                as u8
        }
    }));
    let pass = coverage >= LEAST && distance(peak, mixed) <= TEXT_COLOR_TOLERANCE;
    rec.text(
        property,
        describe(LEAST),
        if pass {
            describe(LEAST)
        } else {
            format!("{} ({:.0}%)", crate::checks::rgb(peak), coverage * 100.)
        },
    );
}

/// The pixel `depth` rows under a surface whose bottom edge is `bottom` (1
/// is the first row outside it), in column `x`.
fn under(view: &View<'_>, bottom: i64, x: i64, depth: i64) -> Option<Rgba<u8>> {
    view.pixel(x, bottom + depth - 1)
}

/// The arrow: the box of the turned square, then what is painted under the
/// surface's edge, as far as the button.
fn check_arrow(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
    fill: Rgba<u8>,
    gap: Option<i64>,
) {
    let view = &subject.view;
    let Some((arrow, record)) = part_of(rec, subject, expected, "arrow", part::ARROW) else {
        return;
    };
    if let Some((x, y)) = record.position {
        rec.px_within("arrow.x", x, arrow.x, CENTRING_TOLERANCE);
        rec.px_within("arrow.y", y, arrow.y, LAYOUT_UNIT_SLACK);
    }
    rec.px_within("arrow.width", record.size.0, arrow.width, LAYOUT_UNIT_SLACK);
    rec.px_within(
        "arrow.height",
        record.size.1,
        arrow.height,
        LAYOUT_UNIT_SLACK,
    );

    let bottom = subject.rect().bottom();
    let wanted_bottom = expected.size.1.round() as i64;
    let centre = (arrow.x + arrow.width / 2.).round() as i64;
    let reach = (arrow.width / 2.).round() as i64;
    let gap = gap.unwrap_or(reach).max(1);
    let shape = expected.part("arrowShape").map(|(_, style)| style);
    let shape_fill = shape.as_ref().map_or(fill, |shape| {
        over(css_color(shape, "backgroundColor"), fill)
    });
    // One pixel past the surface's edge, on the arrow's axis.
    rec.color(
        "arrowShape.backgroundColor",
        shape_fill,
        under(view, bottom, centre, 1),
        0,
    );
    // The strip the arrow can be in.
    let strip = |bottom: i64| PixelRect::new(centre - reach - 2, bottom, reach * 2 + 5, gap);

    let Some(reference) = reference else {
        rec.png_skipped("arrow.ink");
        return;
    };
    let wanted = reference.view();

    // The outline, where the arrow has one that shows.
    if let Some(shape) = &shape {
        let stroke = css_color(shape, "borderTopColor");
        if stroke[3] > 0 && over(stroke, shape_fill) != shape_fill {
            check_outline_color(
                rec,
                view,
                "arrowShape.borderTopColor",
                strip(bottom),
                shape_fill,
                over(stroke, shape_fill),
            );
        }
    }

    // Each row out from the edge is read against the canvas in that same
    // row, beside anything the arrow could cover: the shadow fades with the
    // distance from the surface.
    let beside = centre + reach + 6;
    let differences = |view: &View<'_>, bottom: i64| -> Vec<(i64, i64, u8)> {
        (1..=gap)
            .flat_map(|depth| {
                let ground = under(view, bottom, beside, depth);
                (centre - reach - 2..=centre + reach + 2).filter_map(move |x| {
                    Some((x, depth, distance(under(view, bottom, x, depth)?, ground?)))
                })
            })
            .collect()
    };
    let contrast = differences(&wanted, wanted_bottom)
        .iter()
        .map(|(_, _, difference)| *difference)
        .max()
        .unwrap_or(0);
    if contrast >= CLEAR_ARROW {
        // Where the arrow stands out, where its ink is has to agree.
        let ink = |view: &View<'_>, bottom: i64| {
            let differences = differences(view, bottom);
            let peak = differences
                .iter()
                .map(|(_, _, difference)| *difference)
                .max()?;
            let threshold = (peak / 3).max(4);
            let inked: Vec<(i64, i64)> = differences
                .iter()
                .filter(|(_, _, difference)| *difference > threshold)
                .map(|(x, depth, _)| (*x, *depth))
                .collect();
            let left = inked.iter().map(|(x, _)| *x).min()?;
            let right = inked.iter().map(|(x, _)| *x).max()?;
            let top = inked.iter().map(|(_, depth)| *depth).min()?;
            let last = inked.iter().map(|(_, depth)| *depth).max()?;
            // Rows are said from the surface's edge in both images.
            Some(PixelRect::new(left, top, right - left + 1, last - top + 1))
        };
        rec.ink("arrow.ink", ink(&wanted, wanted_bottom), ink(view, bottom));
    } else {
        // Where it does not, every pixel of the strip has to lie between
        // the lightest and the darkest of the other image's pixels there
        // and one pixel around, within the shadow's tolerance: an edge of
        // the arrow is not on the same fraction of a pixel in both.
        let within = |pixel: Rgba<u8>, other: &View<'_>, other_bottom: i64, x: i64, depth: i64| {
            let around: Vec<Rgba<u8>> = (-1..=1)
                .flat_map(|across| (-1..=1).map(move |out| (across, out)))
                .filter_map(|(across, out)| under(other, other_bottom, x + across, depth + out))
                .collect();
            if around.is_empty() {
                return None;
            }
            let mut nearest = pixel;
            for channel in 0..3 {
                let low = around.iter().map(|other| other[channel]).min()?;
                let high = around.iter().map(|other| other[channel]).max()?;
                nearest[channel] = pixel[channel].clamp(low, high);
            }
            Some(nearest)
        };
        let worst = (1..=gap)
            .flat_map(|depth| (centre - reach - 2..=centre + reach + 2).map(move |x| (x, depth)))
            .flat_map(|(x, depth)| {
                let wanted_here = under(&wanted, wanted_bottom, x, depth);
                let found_here = under(view, bottom, x, depth);
                [
                    wanted_here
                        .and_then(|pixel| Some((pixel, within(pixel, view, bottom, x, depth)?))),
                    found_here.and_then(|pixel| {
                        Some((within(pixel, &wanted, wanted_bottom, x, depth)?, pixel))
                    }),
                ]
            })
            .flatten()
            .max_by_key(|(wanted, found)| distance(*wanted, *found));
        match worst {
            Some((wanted, found)) => {
                rec.png_color("arrow.pixels", Some(wanted), Some(found), SHADOW_TOLERANCE)
            }
            None => rec.fail(
                "arrow.pixels",
                "the strip under the surface",
                "not in the capture",
            ),
        }
    }

    // Beside the arrow the shadow is the arrow's as much as the surface's:
    // a shadow that did not follow the arrow would be lighter here.
    let depth = (reach / 2).max(1);
    for (name, x) in [
        ("before", centre - reach - 3),
        ("after", centre + reach + 3),
    ] {
        rec.png_color(
            &format!("filter.{name}-arrow"),
            under(&wanted, wanted_bottom, x, depth),
            under(view, bottom, x, depth),
            SHADOW_TOLERANCE,
        );
    }
}
