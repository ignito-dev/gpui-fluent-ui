//! MenuButton cases: a Button with its chevron, checked as a button and
//! then for the chevron.

use fluent_gallery::case::Case;
use fluent_gallery::pages::Page;
use fluent_snapshot::reference::Reference;
use gpui_fluent_ui::component::button::part;
use gpui_fluent_ui::theme::FluentAppearance;

use crate::button;
use crate::checks::{
    CaseResult, Expected, Fit, Placing, Recorder, Subject, check_hairline_color, check_ink_box,
    check_part_box, css_color, pixels,
};
use crate::suite::{self, Worker};

/// One menu button case: the specimen in the state its case names.
pub fn case(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
) -> CaseResult {
    let has_label = !case.name().starts_with("menubutton/icon-only/");
    suite::control(
        worker,
        page,
        case,
        theme,
        |rec, subject, expected, reference| check(rec, subject, expected, reference, has_label),
    )
}

/// Checks one menu button against the reference's record of it.
fn check(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
    has_label: bool,
) {
    // Everything a button is: the box, its paint, the glyph and the label,
    // with the padding measured to the chevron.
    button::check(rec, subject, expected, reference, has_label);

    // An icon-only menu button has no chevron, in Fluent and here.
    let wanted = expected.part_record("menuIcon").is_some();
    let found = subject.part(part::MENU_ICON).is_some();
    if wanted != found {
        let present = |present: bool| if present { "present" } else { "absent" };
        rec.text("menuIcon", present(wanted), present(found));
    }
    if !wanted {
        return;
    }

    // The slot and the drawing in it follow the label's text, so their
    // place along x carries the text's fraction.
    let fit = Fit::EXACT.x(Placing::ByText);
    check_part_box(rec, subject, expected, "menuIcon", part::MENU_ICON, fit);
    let Some((glyph, record)) = check_part_box(
        rec,
        subject,
        expected,
        "menuIconSvg",
        part::MENU_ICON_GLYPH,
        fit,
    ) else {
        return;
    };
    // Where the fill is certain in both renderers: just above the chevron,
    // clear of the label and of the strokes and focus rings at the edge.
    let ground_at = (
        (glyph.x + glyph.width / 2.).round() as i64,
        (glyph.y - 2.).round() as i64,
    );
    // A chevron is a one-pixel stroke, which no pixel of is covered whole:
    // its colour is the PNG's, read the same way in each image.
    check_hairline_color(
        rec,
        &subject.view,
        reference,
        "menuIconSvg.color",
        pixels(glyph),
        ground_at,
        css_color(&record.style, "color"),
    );
    check_ink_box(
        rec,
        &subject.view,
        reference,
        "menuIconSvg.ink",
        pixels(glyph),
        ground_at,
    );
}
