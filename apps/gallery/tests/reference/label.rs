//! Label cases.
//!
//! A label is an inline box in the reference, so it is compared as the line
//! it is set on, as `text.rs` explains: its height is the recorded
//! `lineHeight`, and everything read from the PNG is read [`lead`] below the
//! line's top. The required marker is an inline box of the same line, and is
//! compared the same way.

use fluent_gallery::case::Case;
use fluent_gallery::pages::Page;
use fluent_snapshot::reference::Reference;
use fluent_snapshot::{PixelRect, ink_peak};
use gpui_fluent_ui::component::label::part;
use gpui_fluent_ui::theme::FluentAppearance;

use crate::checks::{
    BoxModel, CaseResult, Expected, Placing, Recorder, Subject, TEXT_COLOR_TOLERANCE, check_fill,
    check_ink_color, check_outside, css_color, length, over,
};
use crate::suite::{self, Worker};
use crate::text::{check_ink, lead};

/// One label case: the specimen at rest or disabled, checked whole.
pub fn case(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
) -> CaseResult {
    suite::control(worker, page, case, theme, check)
}

/// Checks one label against the reference's record of it.
fn check(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
) {
    let style = &expected.style;
    let view = &subject.view;
    let line_height = length(style, "lineHeight");
    rec.px_text("width", expected.size.0, subject.width);
    rec.px("lineHeight", line_height, subject.height);
    let lead = lead(line_height, expected.size.1);
    let rows = |x: i64, width: i64| PixelRect::new(x, lead, width, expected.size.1.round() as i64);

    // A label paints its glyphs and nothing else.
    let model = BoxModel::from_style(style, subject.rect(), subject.ground);
    check_fill(rec, view, &model, "backgroundColor");
    check_outside(rec, view, &model, "");

    // The text, up to the marker where there is one.
    let marker = check_marker(rec, subject, expected, lead);
    let text = rows(0, marker.map_or(model.rect.width, |marker| marker.x));
    check_ink_color(
        rec,
        view,
        "color",
        text,
        subject.ground,
        css_color(style, "color"),
        TEXT_COLOR_TOLERANCE,
    );
    check_ink(rec, view, reference, "text.ink", text, lead);

    if let Some(marker) = marker {
        check_marker_color(rec, subject, expected, reference, marker, lead);
        check_ink(rec, view, reference, "required.ink", marker, lead);
    }
}

/// Checks the colour of the required marker's glyph.
///
/// A text's colour is read from its most covered pixel, which for a word is
/// a pixel the glyphs cover entirely. The marker is one small `*` whose
/// strokes are thinner than a pixel, and neither renderer covers any pixel of
/// it entirely: at 12px the reference PNG's own most covered pixel is up to
/// 14 levels from the colour the manifest records (`rgb(59, 228, 59)` for
/// `rgb(63, 242, 63)` in high contrast). So the glyph is held to the colour
/// the reference painted it, read the same way from the PNG.
fn check_marker_color(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
    marker: PixelRect,
    lead: i64,
) {
    let Some((_, style)) = expected.part("required") else {
        return;
    };
    let Some(reference) = reference else {
        rec.png_skipped("required.color");
        return;
    };
    let view = reference.view();
    let region = PixelRect::new(marker.x, marker.y - lead, marker.width, marker.height);
    let Some(ground) = view.pixel(region.x, 0) else {
        rec.fail(
            "required.color",
            "a fill to read the glyph against",
            "nothing",
        );
        return;
    };
    // How much of its most covered pixel the glyph covers is the
    // rasterizer's: Core Text covers more of it than Chromium does (white on
    // black peaks at 255 where the PNG has 241), so it is checked as a
    // hairline is, by `HAIRLINE_COVERAGE`.
    rec.png_hairline(
        "required.color",
        over(css_color(&style, "color"), ground),
        ground,
        ink_peak(&view, region, ground),
        ink_peak(&subject.view, marker, subject.ground),
    );
}

/// Checks the required marker's box where the case has one, and returns the
/// rows of it the reference's inline box covers.
fn check_marker(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    lead: i64,
) -> Option<PixelRect> {
    let found = subject.part(part::REQUIRED);
    let Some(record) = expected.part_record("required") else {
        if found.is_some() {
            rec.fail("required", "no required marker", "one");
        }
        return None;
    };
    let Some(found) = found else {
        rec.fail(
            "required",
            "a part of the label",
            format!("no one element observed as `{}`", part::REQUIRED),
        );
        return None;
    };
    let (_, style) = expected.part("required")?;
    // Straight after the label's text: its place is the text's width.
    if let Some((x, y)) = record.position {
        rec.px_placed("required.x", x, found.x, Placing::ByText);
        rec.px("required.y", y, found.y);
    }
    // The 4px padding before the glyph is checked by where the glyph's ink
    // is, against the PNG.
    rec.px_text("required.width", record.size.0, found.width);
    rec.px(
        "required.lineHeight",
        length(&style, "lineHeight"),
        found.height,
    );
    let x = found.x.round() as i64;
    Some(PixelRect::new(
        x,
        lead,
        (found.x + found.width).round() as i64 - x,
        record.size.1.round() as i64,
    ))
}
