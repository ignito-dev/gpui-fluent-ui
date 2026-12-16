//! Text cases.
//!
//! # Inline boxes
//!
//! Most of these cases are `display: inline` in the reference. The box the
//! reference records for an inline element is not the line it is set on: it
//! is the font's own ascent and descent, each rounded to a whole pixel, which
//! for 14px Inter is 17px in a 20px line. Chromium centres that box in the
//! line and rounds its place down, so it starts `floor((20 - 17) / 2)` = 1px
//! below the line's top. The reference PNG of such a case is that 17px box
//! and nothing around it.
//!
//! GPUI has no inline boxes. A text element is as tall as its lines, which
//! is also what the reference's notes ask for: "Lay text out by line height,
//! not by glyph box." So an inline case is compared as the line it would be
//! set on:
//!
//! - the element's height is the recorded `lineHeight`, exactly;
//! - the recorded box is taken to sit [`lead`] below the element's top, and
//!   everything read from the PNG is read from there. The glyphs then have
//!   to be where the reference has them in the inline box, so the recorded
//!   17px is checked by where the ink is, not by the size of a box GPUI does
//!   not have.
//!
//! A `preset-block` case is the same text as a block, whose box is its line,
//! and is compared directly.

use fluent_gallery::case::Case;
use fluent_gallery::pages::Page;
use fluent_snapshot::reference::{Reference, Style};
use fluent_snapshot::{PixelRect, View, ink_peak};
use gpui_fluent_ui::theme::FluentAppearance;
use image::Rgba;

use crate::checks::{
    BoxModel, CaseResult, Expected, Recorder, Subject, TEXT_COLOR_TOLERANCE, check_fill,
    check_ink_color, check_outside, css_color, distance, ink_in, length, over,
};
use crate::suite::{self, Worker};

/// The width of the reference page's viewport. The widest case, the display
/// preset, is 1002px, which the suite's default window does not hold.
const VIEWPORT: (f32, f32) = (1200., 360.);

/// One text case: the specimen at rest, checked whole.
pub fn case(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
) -> CaseResult {
    let name = case.name().clone();
    let spec = suite::spec(theme, case).viewport(VIEWPORT.0, VIEWPORT.1);
    let capture = worker.capture(spec, page, case);
    suite::checked(case, theme, capture, |rec, subject, expected, reference| {
        check(rec, subject, expected, reference, &name)
    })
}

/// How far below the top of its line an inline box of `height` sits, in a
/// line of `line_height`: Chromium centres it and rounds down.
pub fn lead(line_height: f32, height: f32) -> i64 {
    ((line_height - height) / 2.).floor() as i64
}

/// Whether a style is an inline box's.
pub fn is_inline(style: &Style) -> bool {
    style.get("display").is_some_and(|value| value == "inline")
}

/// Checks one text against the reference's record of it.
fn check(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
    name: &str,
) {
    let style = &expected.style;
    let view = &subject.view;
    let line_height = length(style, "lineHeight");
    // The paragraph cases fill a 320px column; every other case is as wide
    // as its string.
    let in_column = name.starts_with("text/align/") || name.starts_with("text/wrap/");

    if in_column {
        rec.px("width", expected.size.0, subject.width);
    } else {
        rec.px_text("width", expected.size.0, subject.width);
    }
    // See the module's note on inline boxes.
    let lead = if is_inline(style) {
        rec.px("lineHeight", line_height, subject.height);
        lead(line_height, expected.size.1)
    } else {
        rec.px("height", expected.size.1, subject.height);
        0
    };

    // A text paints nothing but its glyphs: no fill, and nothing around it.
    let model = BoxModel::from_style(style, subject.rect(), subject.ground);
    check_fill(rec, view, &model, "backgroundColor");
    check_outside(rec, view, &model, "");
    if style
        .get("overflowX")
        .is_some_and(|value| value == "hidden")
    {
        // A line kept from wrapping is cut at the column's edge. The
        // reference PNG ends at that edge, so what is past it is read from
        // the capture alone.
        let past = PixelRect::new(model.rect.right(), 0, 8, model.rect.height);
        let found = ink_peak(view, past, subject.ground).is_some();
        rec.text(
            "overflowX",
            "hidden",
            if found { "visible" } else { "hidden" },
        );
    }

    // The rows the reference's box covers, in the capture.
    let rows = PixelRect::new(0, lead, model.rect.width, expected.size.1.round() as i64);
    check_ink_color(
        rec,
        view,
        "color",
        rows,
        subject.ground,
        css_color(style, "color"),
        TEXT_COLOR_TOLERANCE,
    );
    let line = PixelRect::new(0, 0, model.rect.width, model.rect.height);
    check_decorations(rec, view, reference, style, line, lead, subject.ground);
    check_ink(rec, view, reference, "text.ink", rows, lead);
}

/// Compares where the ink in `rows` of the capture is with where the
/// reference PNG has it `lead` pixels higher, which is where the PNG's own
/// box starts.
pub fn check_ink(
    rec: &mut Recorder,
    view: &View<'_>,
    reference: Option<&Reference>,
    property: &str,
    rows: PixelRect,
    lead: i64,
) {
    let Some(reference) = reference else {
        rec.png_skipped(property);
        return;
    };
    // A point that is ground in both: the box's first pixel is above every
    // glyph and left of none that starts on the box's edge.
    let read = |view: &View<'_>, region: PixelRect| {
        let ground = view.pixel(region.x + region.width / 2, region.y)?;
        ink_in(view, region, ground)
    };
    let wanted = read(
        &reference.view(),
        PixelRect::new(rows.x, rows.y - lead, rows.width, rows.height),
    )
    .map(|ink| PixelRect::new(ink.x, ink.y + lead, ink.width, ink.height));
    rec.ink(property, wanted, read(view, rows));
}

/// The lines a text decoration draws in `region`: the rows where nearly
/// every pixel is fully covered, as (first row, thickness).
///
/// A decoration is a solid rule, so only a pixel within a quarter of the most
/// covered one counts: the strokes of a bold face cover most of a row at a
/// third of that, and are not a line. Chromium leaves an underline out where
/// a descender crosses it, so a line is a row that is solid for three
/// quarters of its length.
pub fn decoration_lines(view: &View<'_>, region: PixelRect, ground: Rgba<u8>) -> Vec<(i64, i64)> {
    let Some(peak) = ink_peak(view, region, ground) else {
        return Vec::new();
    };
    let solid = u32::from(distance(peak, ground)) * 3;
    let mut lines: Vec<(i64, i64)> = Vec::new();
    for y in region.y..region.bottom() {
        let ink = (region.x..region.right())
            .filter(|x| {
                view.pixel(*x, y)
                    .is_some_and(|pixel| u32::from(distance(pixel, ground)) * 4 >= solid)
            })
            .count() as i64;
        if ink * 4 < region.width * 3 {
            continue;
        }
        match lines.last_mut() {
            Some((first, thickness)) if *first + *thickness == y => *thickness += 1,
            _ => lines.push((y, 1)),
        }
    }
    lines
}

/// Checks the lines `text-decoration-line` draws: how many there are, how
/// thick, in which colour, and where each is against the reference PNG.
///
/// `line` is the whole line the text is set on, in the capture: a decoration
/// may be drawn below the reference's inline box, as the second line of a
/// double underline is. The reference PNG is read over the same rows, `lead`
/// higher. Returns the lines found in the capture, as (first row, thickness).
pub fn check_decorations(
    rec: &mut Recorder,
    view: &View<'_>,
    reference: Option<&Reference>,
    style: &Style,
    line: PixelRect,
    lead: i64,
    ground: Rgba<u8>,
) -> Vec<(i64, i64)> {
    let declared = style
        .get("textDecorationLine")
        .map(String::as_str)
        .unwrap_or("none");
    let double = style
        .get("textDecorationStyle")
        .is_some_and(|value| value == "double");
    // From the top down: a line through the text is above one under it, and
    // a double line is two.
    let mut names: Vec<&str> = Vec::new();
    if declared.contains("line-through") {
        names.push("lineThrough");
    }
    if declared.contains("underline") {
        names.push("underline");
        if double {
            names.push("underline.second");
        }
    }

    let found = decoration_lines(view, line, ground);
    let describe = |count: usize| match count {
        0 => "none".to_string(),
        1 => "1 line".to_string(),
        count => format!("{count} lines"),
    };
    rec.text(
        "textDecorationLine",
        describe(names.len()),
        describe(found.len()),
    );
    if found.len() != names.len() || names.is_empty() {
        return found;
    }

    let wanted = reference.map(|reference| {
        let view = reference.view();
        let region = PixelRect::new(line.x, line.y - lead, line.width, line.height);
        // The box's first row is ground in every case.
        let ground = view.pixel(region.x + region.width / 2, 0).unwrap_or(ground);
        decoration_lines(&view, region, ground)
    });
    let color = over(css_color(style, "textDecorationColor"), ground);
    // `text-decoration-thickness: auto` is 1px at these sizes.
    let thickness_wanted = style
        .get("textDecorationThickness")
        .and_then(|value| value.strip_suffix("px"))
        .and_then(|value| value.parse::<f32>().ok())
        .unwrap_or(1.);
    for (index, (name, (y, thickness))) in names.iter().zip(&found).enumerate() {
        rec.px(
            &format!("{name}.thickness"),
            thickness_wanted,
            *thickness as f32,
        );
        rec.color(
            &format!("{name}.color"),
            color,
            view.pixel(line.x + line.width / 4, *y),
            0,
        );
        match wanted.as_ref().map(|lines| lines.get(index)) {
            // In the reference's own coordinates: from the top of its box.
            Some(Some((wanted_y, _))) => {
                rec.px(&format!("{name}.y"), *wanted_y as f32, (*y - lead) as f32)
            }
            Some(None) => rec.fail(
                &format!("{name}.y"),
                "a line in the reference PNG",
                "none found there",
            ),
            None => rec.png_skipped(&format!("{name}.y")),
        }
    }
    found
}
