//! CompoundButton cases: a button with a glyph and two lines of text,
//! checked as a box and then part by part.

use fluent_gallery::case::Case;
use fluent_gallery::pages::Page;
use fluent_snapshot::PixelRect;
use fluent_snapshot::reference::Reference;
use gpui_fluent_ui::component::compoundbutton::part;
use gpui_fluent_ui::theme::FluentAppearance;

use crate::checks::{
    BoxModel, CaseResult, Expected, Fit, Placing, Recorder, Subject, TEXT_COLOR_TOLERANCE,
    check_fill, check_ink_box, check_ink_color, check_ink_weight, check_outside, check_part_box,
    check_radii, check_strokes, css_color, length, pixels,
};
use crate::suite::{self, Worker};

/// One compound button case: the specimen in the state its case names.
pub fn case(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
) -> CaseResult {
    suite::control(worker, page, case, theme, check)
}

/// Checks one compound button against the reference's record of it.
fn check(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
) {
    let style = &expected.style;
    let view = &subject.view;
    let name = expected.name();
    let icon_only = name.contains("/icon-only/");

    // A compound button is as wide as its text and padding, or its minimum;
    // an icon-only one is as wide as its fixed width. It is as tall as its
    // content and padding.
    let text_decides = !icon_only && expected.size.0 > length(style, "minWidth") + 0.5;
    if text_decides {
        rec.px_text("width", expected.size.0, subject.width);
    } else {
        rec.px("width", expected.size.0, subject.width);
    }
    rec.px("height", expected.size.1, subject.height);

    let model = BoxModel::from_style(style, subject.rect(), subject.ground);
    let fill = check_fill(rec, view, &model, "backgroundColor");
    check_strokes(rec, view, &model, fill, "");
    check_radii(rec, view, &model, "");
    check_outside(rec, view, &model, "");

    // Where the fill is certain in both renderers: under the top strokes and
    // focus rings, beside the content.
    let strokes_top: i64 = model.strokes[0].iter().map(|(width, _)| width).sum();
    let ground_at = (model.rect.width / 2, strokes_top + 2);

    // The glyph. After the text, its place is the text's width.
    let wanted = expected.part_record("icon").is_some();
    let found = subject.part(part::ICON).is_some();
    let present = |present: bool| if present { "present" } else { "absent" };
    if wanted != found {
        rec.text("icon", present(wanted), present(found));
    }
    if wanted {
        let fit = match name.contains("/icon-after/") {
            true => Fit::EXACT.x(Placing::ByText),
            false => Fit::EXACT,
        };
        if let Some((glyph, record)) =
            check_part_box(rec, subject, expected, "icon", part::ICON, fit)
        {
            // An icon-only button's glyph is wider than the box its padding
            // leaves, and overflows it; its ink is inside the box.
            let region = within(pixels(glyph), model.rect.inset(strokes_top));
            check_ink_color(
                rec,
                view,
                "icon.color",
                region,
                fill,
                css_color(&record.style, "color"),
                TEXT_COLOR_TOLERANCE,
            );
            check_ink_box(rec, view, reference, "icon.ink", region, ground_at);
            check_ink_weight(rec, view, reference, "icon.weight", region, ground_at);
        }
    }

    // The text: a column of the label and the secondary line under it.
    let wanted = expected.part_record("contentContainer").is_some();
    let found = subject.part(part::CONTENT).is_some();
    if wanted != found {
        rec.text("contentContainer", present(wanted), present(found));
    }
    if !wanted {
        return;
    }
    let Some((content, _)) = check_part_box(
        rec,
        subject,
        expected,
        "contentContainer",
        part::CONTENT,
        Fit::TEXT,
    ) else {
        return;
    };
    let Some((secondary, record)) = check_part_box(
        rec,
        subject,
        expected,
        "secondaryContent",
        part::SECONDARY_CONTENT,
        Fit::TEXT,
    ) else {
        return;
    };

    // The label is the column above the secondary line.
    let clear = 3;
    let left = (content.x.round() as i64 - clear).max(clear);
    let right = (content.right().round() as i64 + clear).min(model.rect.width - clear);
    let label = PixelRect::new(
        left,
        content.y.round() as i64,
        right - left,
        (secondary.y - content.y).round() as i64,
    );
    check_ink_color(
        rec,
        view,
        "color",
        label,
        fill,
        css_color(style, "color"),
        TEXT_COLOR_TOLERANCE,
    );
    check_ink_box(rec, view, reference, "label.ink", label, ground_at);

    // The secondary line, a line as tall as its font, whose ink reaches a
    // little past it.
    let line = PixelRect::new(
        left,
        secondary.y.round() as i64,
        right - left,
        (secondary.height.round() as i64 + 3).min(model.rect.height - clear - secondary.y as i64),
    );
    check_ink_color(
        rec,
        view,
        "secondaryContent.color",
        line,
        fill,
        css_color(&record.style, "color"),
        TEXT_COLOR_TOLERANCE,
    );
    check_ink_box(
        rec,
        view,
        reference,
        "secondaryContent.ink",
        line,
        ground_at,
    );
}

/// The part of `region` inside `bounds`.
fn within(region: PixelRect, bounds: PixelRect) -> PixelRect {
    let left = region.x.max(bounds.x);
    let top = region.y.max(bounds.y);
    let right = region.right().min(bounds.right());
    let bottom = region.bottom().min(bounds.bottom());
    PixelRect::new(left, top, (right - left).max(0), (bottom - top).max(0))
}
