//! SearchBox cases.

use fluent_gallery::case::Case;
use fluent_gallery::pages::Page;
use fluent_snapshot::reference::Reference;
use fluent_snapshot::{PixelRect, View, ink_peak};
use gpui_fluent_ui::component::searchbox::part;
use gpui_fluent_ui::theme::FluentAppearance;
use image::Rgba;

use crate::checks::{
    BoxModel, CENTRING_TOLERANCE, CaseResult, Expected, Fit, Placing, Recorder, Subject,
    TEXT_COLOR_TOLERANCE, check_fill, check_hairline_color, check_ink_box, check_ink_color,
    check_outside, check_part_box, check_radii, check_strokes, css_color, length,
    overlay_underline, pixels,
};
use crate::input::on_its_surface;
use crate::suite::{self, Worker};

/// One search box case: the specimen in the state its case names, checked
/// whole.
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
            on_its_surface(rec, subject, &name, |rec, subject| {
                check(rec, subject, expected, reference, &name)
            })
        },
    )
}

/// The `transform` of a focus underline that is showing. At rest Fluent
/// scales it to nothing.
const SHOWN: &str = "matrix(1, 0, 0, 1, 0, 0)";

/// How the glyphs and the trailing slot are placed: across the box by
/// lengths, and down it centred in the box, which in the underline field is
/// a half pixel the browser keeps and GPUI rounds.
const CENTRED: Fit = Fit::EXACT.y(Placing::Centred);

/// The room between the search glyph and the text: the `<input>`'s left
/// padding, which the manifest does not record (`spacingHorizontalSNudge`).
const TEXT_BEFORE: f32 = 6.;

/// Checks one search box against the reference's record of it.
fn check(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
    name: &str,
) {
    let style = &expected.style;
    let view = &subject.view;
    let (width, height) = (subject.width, subject.height);

    rec.px("width", expected.size.0, width);
    rec.px("height", expected.size.1, height);

    let mut model = BoxModel::from_style(style, subject.rect(), subject.ground);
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

    let strokes_top: i64 = model.strokes[0].iter().map(|(width, _)| width).sum();
    let ground_at = (8, strokes_top + 2);
    let png = Png {
        reference,
        ground_at,
    };

    // The search glyph: where it is, and its colour and ink, which are read
    // from the PNG. Its strokes are hairlines.
    if let Some((icon, record)) = check_part_box(
        rec,
        subject,
        expected,
        "searchIcon",
        part::SEARCH_ICON,
        CENTRED,
    ) {
        png.glyph(
            rec,
            view,
            "searchIcon",
            pixels(icon),
            css_color(&record.style, "color"),
        );
    }

    // The `<input>` is the text's own area with its padding around it, one
    // line high and centred in the box.
    let Some((input_size, input_style)) = expected.part("input") else {
        rec.fail("input", "a field", "not in the manifest");
        return;
    };
    let Some(input_record) = expected.part_record("input") else {
        rec.fail("input", "a field", "not in the manifest");
        return;
    };
    let Some(field) = subject.part(part::FIELD) else {
        rec.fail("input", "a field", "not in the capture");
        return;
    };
    if let Some((x, _)) = input_record.position {
        rec.px("input.x", x + TEXT_BEFORE, field.x);
        rec.px(
            "input.right",
            x + input_size.0 - length(&input_style, "paddingRight"),
            field.right(),
        );
    }
    let line_height = length(&input_style, "lineHeight");
    rec.px("input.lineHeight", line_height, field.height);
    let border_top = length(style, "borderTopWidth");
    rec.px_within(
        "input.top",
        border_top + (input_size.1 - line_height) / 2.,
        field.y,
        CENTRING_TOLERANCE,
    );

    let text = pixels(field);
    if name.contains("/empty/") {
        // The manifest has no record of `::placeholder`, so its colour is
        // known only from the reference PNG.
        png.text(rec, view, "placeholder", text, true);
    } else {
        check_ink_color(
            rec,
            view,
            "input.color",
            text,
            fill,
            css_color(&input_style, "color"),
            TEXT_COLOR_TOLERANCE,
        );
        png.text(rec, view, "text", text, false);
    }

    // The slot after the text, and the clear button in it while the box has
    // focus. At rest both are empty, and only the slot is observed.
    let focused = expected
        .part_record("clearButton")
        .is_some_and(|record| record.size.1 > 0.);
    if focused {
        check_part_box(rec, subject, expected, "trailing", part::TRAILING, CENTRED);
        if let Some((button, record)) = check_part_box(
            rec,
            subject,
            expected,
            "clearButton",
            part::CLEAR_BUTTON,
            CENTRED,
        ) {
            png.glyph(
                rec,
                view,
                "clearButton",
                pixels(button),
                css_color(&record.style, "color"),
            );
        }
    } else if let Some(trailing) = subject.part(part::TRAILING) {
        rec.px("trailing.width", 0., trailing.width);
        rec.px("trailing.height", 0., trailing.height);
    }
}

/// The reference PNG, which shows the whole of its case and nothing of
/// another: the page gives each case room for its widest box.
struct Png<'a> {
    reference: Option<&'a Reference>,
    /// A point that is the field's fill in both images.
    ground_at: (i64, i64),
}

impl Png<'_> {
    /// Checks a glyph's colour, as a hairline's against `ink`, and where its
    /// ink is, against the reference PNG's.
    fn glyph(
        &self,
        rec: &mut Recorder,
        view: &View<'_>,
        name: &str,
        region: PixelRect,
        ink: Rgba<u8>,
    ) {
        check_hairline_color(
            rec,
            view,
            self.reference,
            &format!("{name}.color"),
            region,
            self.ground_at,
            ink,
        );
        check_ink_box(
            rec,
            view,
            self.reference,
            &format!("{name}.ink"),
            region,
            self.ground_at,
        );
    }

    /// Checks where a text's ink is against the reference PNG, and with
    /// `color` its colour too.
    fn text(&self, rec: &mut Recorder, view: &View<'_>, name: &str, field: PixelRect, color: bool) {
        let region = PixelRect::new(field.x - 2, field.y, field.width + 4, field.height);
        if color {
            let property = format!("{name}.color");
            let Some(reference) = self.reference else {
                rec.png_skipped(&property);
                return;
            };
            let read = |view: &View<'_>| {
                let ground = view.pixel(self.ground_at.0, self.ground_at.1)?;
                ink_peak(view, region, ground)
            };
            rec.png_color(
                &property,
                read(&reference.view()),
                read(view),
                TEXT_COLOR_TOLERANCE,
            );
        }
        check_ink_box(
            rec,
            view,
            self.reference,
            &format!("{name}.ink"),
            region,
            self.ground_at,
        );
    }
}
