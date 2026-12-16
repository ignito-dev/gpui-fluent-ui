//! Textarea cases.

use fluent_gallery::case::Case;
use fluent_gallery::pages::Page;
use fluent_snapshot::reference::Reference;
use fluent_snapshot::{PixelRect, ink_peak};
use gpui_fluent_ui::component::textarea::part;
use gpui_fluent_ui::theme::FluentAppearance;

use crate::checks::{
    BoxModel, CaseResult, Expected, Fit, Recorder, Subject, TEXT_COLOR_TOLERANCE, check_fill,
    check_ink_box, check_ink_color, check_outside, check_part_box, check_radii, check_strokes,
    css_color, length, overlay_underline, pixels,
};
use crate::input::on_its_surface;
use crate::suite::{self, Worker};

/// One textarea case: the specimen in the state its case names, checked
/// whole.
///
/// A focused textarea needs nothing more than its focus. The reference page
/// has no caret, since it shows focus by forcing `:focus-within` on a field
/// that does not have it, and a capture has none either: Base paints the
/// caret only in the active window, which a headless one never is.
pub fn case(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
) -> CaseResult {
    let name = case.name().clone();
    suite::control(
        worker,
        page,
        case,
        theme,
        |rec, subject, expected, reference| {
            // A filled-lighter textarea is on a surface of its own.
            on_its_surface(rec, subject, &name, |rec, subject| {
                check(rec, subject, expected, reference, &name)
            })
        },
    )
}

/// The `transform` of a focus underline that is showing. At rest Fluent
/// scales it to nothing.
const SHOWN: &str = "matrix(1, 0, 0, 1, 0, 0)";

/// The corner of the textarea a browser draws its resize grip in, and a
/// pointer takes hold of: fifteen pixels square.
const GRIP_CORNER: i64 = 15;

/// Checks one textarea against the reference's record of it.
pub fn check(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
    name: &str,
) {
    let style = &expected.style;
    let view = &subject.view;

    // The page gives the specimen the reference's width, which is a
    // browser's and not Fluent's; the height is the textarea's own.
    rec.px("width", expected.size.0, subject.width);
    rec.px("height", expected.size.1, subject.height);

    let mut model = BoxModel::from_style(style, subject.rect(), subject.ground);
    // The focus underline is the root's `::after`: a bottom border laid over
    // the bottom of the box, across its whole width, following its corners.
    let underline = expected
        .after
        .as_ref()
        .filter(|after| after.get("transform").is_some_and(|value| value == SHOWN));
    if let Some(after) = underline {
        overlay_underline(&mut model, after);
    }
    let fill = check_fill(rec, view, &model, "backgroundColor");
    check_strokes(rec, view, &model, fill, "");
    check_radii(rec, view, &model, "");
    check_outside(rec, view, &model, "");

    // The `<textarea>` itself: the box inside the root's border, with the
    // text's padding inside it.
    let Some((area, record)) = check_part_box(
        rec,
        subject,
        expected,
        "textarea",
        part::TEXTAREA,
        Fit::EXACT,
    ) else {
        return;
    };
    let area_style = &record.style;
    let area = pixels(area);

    // The first line of the text, where the padding puts it. The padding is
    // the editor's, so it is checked by where the ink is, against the PNG.
    let line = PixelRect::new(
        area.x,
        area.y + length(area_style, "paddingTop").round() as i64,
        area.width,
        length(area_style, "lineHeight").round() as i64,
    );
    let strokes_top: i64 = model.strokes[0].iter().map(|(width, _)| width).sum();
    let ground_at = (model.rect.width / 2, strokes_top + 2);
    if name.contains("/placeholder/") {
        // The manifest has no record of `::placeholder`, so its colour is
        // known only from the reference PNG.
        match reference {
            Some(reference) => {
                let reference_view = reference.view();
                let read = |view: &fluent_snapshot::View<'_>| {
                    let ground = view.pixel(ground_at.0, ground_at.1)?;
                    ink_peak(view, line, ground)
                };
                rec.png_color(
                    "placeholder.color",
                    read(&reference_view),
                    read(view),
                    TEXT_COLOR_TOLERANCE,
                );
            }
            None => rec.png_skipped("placeholder.color"),
        }
    } else {
        check_ink_color(
            rec,
            view,
            "textarea.color",
            line,
            fill,
            css_color(area_style, "color"),
            TEXT_COLOR_TOLERANCE,
        );
    }
    check_ink_box(rec, view, reference, "text.ink", line, ground_at);

    // `resize` is a CSS property of the `<textarea>`, and what it shows is
    // the browser's grip in the corner. A capture cannot tell the three
    // directions apart, which is what the behaviour tests are for; it can
    // tell a textarea with a grip from one without, and where the grip is.
    let resizable = area_style
        .get("resize")
        .is_some_and(|resize| resize != "none");
    let describe = |grip: bool| if grip { "a grip" } else { "no grip" };
    let grip = subject.part(part::RESIZE_GRIP);
    rec.text(
        "textarea.resize",
        describe(resizable),
        describe(grip.is_some()),
    );
    // The last pixel each way is left out: there the corner of the root's
    // border curves into the textarea's box, which is the radius's to check.
    let corner = PixelRect::new(
        area.right() - GRIP_CORNER,
        area.bottom() - GRIP_CORNER,
        GRIP_CORNER - 1,
        GRIP_CORNER - 1,
    );
    if let Some(grip) = grip {
        let grip = pixels(grip);
        rec.px("resizeGrip.right", area.right() as f32, grip.right() as f32);
        rec.px(
            "resizeGrip.bottom",
            area.bottom() as f32,
            grip.bottom() as f32,
        );
    }
    // With a grip or without one, the corner holds what the PNG's does.
    check_ink_box(rec, view, reference, "resizeGrip.ink", corner, ground_at);
}
