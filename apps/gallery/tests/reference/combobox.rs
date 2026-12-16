//! Combobox cases.
//!
//! A closed case is the control in the state its case names, checked whole.
//! The open list is Dropdown's, and its cases are checked as Dropdown's are.

use fluent_gallery::case::Case;
use fluent_gallery::pages::Page;
use fluent_snapshot::reference::Reference;
use gpui_fluent_ui::component::combobox::part;
use gpui_fluent_ui::theme::FluentAppearance;

use crate::checks::{
    CaseResult, Expected, Fit, Placing, Recorder, Subject, check_fill, check_hairline_color,
    check_ink_box, check_outside, check_part_box, check_radii, check_strokes, css_color, pixels,
};
use crate::dropdown::{frame_model, ground_row, open_case, open_part, text_color, text_region};
use crate::input::on_its_surface;
use crate::suite::{self, Worker};

/// One combobox case.
pub fn case(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
) -> CaseResult {
    match open_part(page, case) {
        Some((mode, list_part)) => open_case(worker, page, case, theme, mode, list_part),
        None => {
            let name = case.name().clone();
            suite::control(
                worker,
                page,
                case,
                theme,
                |rec, subject, expected, reference| {
                    on_its_surface(rec, subject, &name, |rec, subject| {
                        check_closed(rec, subject, expected, reference, &name)
                    })
                },
            )
        }
    }
}

/// Checks a closed combobox against the reference's record of it.
///
/// The reference's widths are what a browser gives an unsized text field;
/// the gallery sets them, so the width checked here is the specimen's.
fn check_closed(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
    name: &str,
) {
    let style = &expected.style;
    let view = &subject.view;
    rec.px("width", expected.size.0, subject.width);
    rec.px("height", expected.size.1, subject.height);

    let model = frame_model(style, expected, subject);
    let fill = check_fill(rec, view, &model, "backgroundColor");
    check_strokes(rec, view, &model, fill, "");
    check_radii(rec, view, &model, "");
    check_outside(rec, view, &model, "");

    let Some((input, input_record)) =
        check_part_box(rec, subject, expected, "input", part::INPUT, Fit::EXACT)
    else {
        return;
    };
    let ground_at = (model.rect.width / 2, ground_row(&model));
    // The glyphs are centred in the frame, which a browser does to the half
    // pixel and GPUI to the whole one.
    let centred = Fit::EXACT.y(Placing::Centred);
    // The chevron, kept out of sight where there is a clear button.
    let chevron = check_part_box(
        rec,
        subject,
        expected,
        "expandIcon",
        part::EXPAND_ICON,
        centred,
    );
    let glyph = if expected.part_record("clearIcon").is_some() {
        check_part_box(
            rec,
            subject,
            expected,
            "clearIcon",
            part::CLEAR_ICON,
            centred,
        )
    } else {
        chevron
    };
    let Some((glyph, glyph_record)) = glyph else {
        return;
    };
    // The chevron and the dismiss cross are hairlines: see the Dropdown's.
    check_hairline_color(
        rec,
        view,
        reference,
        &format!("{}.color", glyph_record.name),
        pixels(glyph),
        ground_at,
        css_color(&glyph_record.style, "color"),
    );

    // The text: from the field's padding to its end.
    let text = text_region(&input, &input_record.style, input.right());
    text_color(
        rec,
        view,
        reference,
        "input.color",
        name.contains("/placeholder/"),
        text,
        fill,
        css_color(&input_record.style, "color"),
        ground_at,
    );
    check_ink_box(rec, view, reference, "text.ink", text, ground_at);
}
