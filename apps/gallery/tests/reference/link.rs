//! Link cases.
//!
//! An anchor is an inline box in the reference and is compared as the line
//! it is set on, as `text.rs` explains. The `button` kind is a `<button>`
//! reset to look like an anchor: an inline-block whose `line-height` is the
//! UA stylesheet's `normal`, so its box is its glyph box and records no line.
//! It sits on the same line as the anchors beside it, so it is compared as
//! that line: the line height recorded for the anchor of the same appearance
//! and state, which is the reference page's body line.

use fluent_gallery::case::Case;
use fluent_gallery::pages::Page;
use fluent_snapshot::PixelRect;
use fluent_snapshot::reference::Reference;
use gpui_fluent_ui::theme::FluentAppearance;

use crate::checks::{
    BoxModel, CaseResult, Expected, Recorder, Subject, TEXT_COLOR_TOLERANCE, check_fill,
    check_ink_color, check_outside, css_color, length,
};
use crate::suite::{self, Worker};
use crate::text::{check_decorations, check_ink, lead};

/// One link case: the specimen in its state, checked whole.
pub fn case(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
) -> CaseResult {
    // The line the case is set on, read before the capture takes the case.
    let line_height = line_height(case.name(), theme);
    suite::control(
        worker,
        page,
        case,
        theme,
        move |rec, subject, expected, reference| {
            check(rec, subject, expected, reference, line_height)
        },
    )
}

/// The line height a case is set on: its own, or, for the `button` kind,
/// the anchor's beside it.
fn line_height(name: &str, theme: FluentAppearance) -> Option<f32> {
    let anchor = name.replacen("/button/", "/standalone/", 1);
    let expected = Expected::load(theme, &anchor)?;
    expected
        .style
        .get("lineHeight")
        .filter(|value| value.ends_with("px"))
        .map(|_| length(&expected.style, "lineHeight"))
}

/// Checks one link against the reference's record of it.
fn check(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
    line_height: Option<f32>,
) {
    let style = &expected.style;
    let view = &subject.view;
    rec.px_text("width", expected.size.0, subject.width);
    let Some(line_height) = line_height else {
        rec.fail("lineHeight", "a line in the manifest", "none recorded");
        return;
    };
    rec.px("lineHeight", line_height, subject.height);
    let lead = lead(line_height, expected.size.1);

    // A link paints its glyphs and its underline, and nothing around them.
    let model = BoxModel::from_style(style, subject.rect(), subject.ground);
    check_fill(rec, view, &model, "backgroundColor");
    check_outside(rec, view, &model, "");

    let line = PixelRect::new(0, 0, model.rect.width, model.rect.height);
    let lines = check_decorations(rec, view, reference, style, line, lead, subject.ground);

    // The glyphs' colour, read above the underline: the focus underline is
    // in another colour.
    let rows = PixelRect::new(0, lead, model.rect.width, expected.size.1.round() as i64);
    let glyphs_end = lines
        .first()
        .map_or(rows.bottom(), |(y, _)| (*y).min(rows.bottom()));
    check_ink_color(
        rec,
        view,
        "color",
        PixelRect::new(rows.x, rows.y, rows.width, glyphs_end - rows.y),
        subject.ground,
        css_color(style, "color"),
        TEXT_COLOR_TOLERANCE,
    );
    check_ink(rec, view, reference, "text.ink", rows, lead);
}
