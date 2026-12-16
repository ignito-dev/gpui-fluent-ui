//! DatePicker cases: the closed field in each appearance, size, content,
//! validation and state, and the popup held open below its field.
//!
//! The field is checked as the input it is, with Fluent's input element as
//! the `input` part and the calendar glyph as `icon`. The popup is checked
//! as a surface, with its field above it as the `trigger` part, and the
//! calendar on it with the Calendar's own checks.

use std::rc::Rc;

use fluent_gallery::case::Case;
use fluent_gallery::pages::Page;
use fluent_gallery::pages::datepicker::{POPUP_VIEWPORT, Spec};
use fluent_snapshot::reference::{self, Reference};
use fluent_snapshot::{
    Capture, Interaction, PixelRect, Side, Spec as CaptureSpec, Target, edge_run, ink_peak,
};
use gpui_fluent_ui::component::datepicker::part;
use gpui_fluent_ui::component::input::part as input_part;
use gpui_fluent_ui::theme::FluentAppearance;

use crate::calendar::check_calendar;
use crate::checks::{
    BoxModel, CENTRING_TOLERANCE, CaseResult, Expected, Fit, Placing, Recorder, Subject,
    TEXT_COLOR_TOLERANCE, check_fill, check_hairline_color, check_ink_box, check_ink_color,
    check_outside, check_part_box, check_radii, check_strokes, css_color, length,
    overlay_underline, pixels,
};
use crate::suite::{self, Worker};

/// One DatePicker case.
pub fn case(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
) -> CaseResult {
    match Spec::of(case) {
        Some(Spec::Field { date, .. }) => suite::control(
            worker,
            page,
            case,
            theme,
            |rec, subject, expected, reference| {
                check_field(rec, subject, expected, reference, date)
            },
        ),
        Some(Spec::Popup { .. }) => popup_case(worker, page, case, theme),
        None => suite::not_captured(case.name(), "the gallery has no such case".into()),
    }
}

/// The `transform` of a focus underline that is showing. At rest Fluent
/// scales it to nothing.
const SHOWN: &str = "matrix(1, 0, 0, 1, 0, 0)";

/// Checks a closed field: its frame, where its text is laid out, the text
/// or the placeholder, and the glyph.
fn check_field(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
    has_date: bool,
) {
    let style = &expected.style;
    let view = &subject.view;
    rec.px("width", expected.size.0, subject.width);
    rec.px("height", expected.size.1, subject.height);

    let mut model = BoxModel::from_style(style, subject.rect(), subject.ground);
    // The focus underline is the root's `::after`, over the bottom stroke.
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

    // Fluent's `<input>` holds the text inside its own padding; the field
    // part here is the text's area, so its edges are the input's less that
    // padding, and it is one line high, centred in the input.
    let Some(input) = expected.part_record("input") else {
        rec.fail("input", "a record of the input", "none");
        return;
    };
    let Some(field) = subject.part(input_part::FIELD) else {
        rec.fail("input", "a part of the control", "no field observed");
        return;
    };
    let (x, y) = input.position.unwrap_or_default();
    let line_height = length(&input.style, "lineHeight");
    rec.px(
        "input.paddingLeft",
        x + length(&input.style, "paddingLeft"),
        field.x,
    );
    rec.px(
        "input.paddingRight",
        x + input.size.0 - length(&input.style, "paddingRight"),
        field.right(),
    );
    rec.px("input.lineHeight", line_height, field.height);
    rec.px_within(
        "input.top",
        y + (input.size.1 - line_height) / 2.,
        field.y,
        CENTRING_TOLERANCE,
    );

    let text = pixels(field);
    let strokes_top: i64 = model.strokes[0].iter().map(|(width, _)| width).sum();
    let ground_at = (text.x - 1, strokes_top + 2);
    if has_date {
        check_ink_color(
            rec,
            view,
            "input.color",
            text,
            fill,
            css_color(&input.style, "color"),
            TEXT_COLOR_TOLERANCE,
        );
    } else {
        // The manifest has no record of `::placeholder`, so its colour is
        // known only from the reference PNG.
        match reference {
            Some(reference) => {
                let read = |view: &fluent_snapshot::View<'_>| {
                    let ground = view.pixel(ground_at.0, ground_at.1)?;
                    ink_peak(view, text, ground)
                };
                rec.png_color(
                    "placeholder.color",
                    read(&reference.view()),
                    read(view),
                    TEXT_COLOR_TOLERANCE,
                );
            }
            None => rec.png_skipped("placeholder.color"),
        }
    }
    let region = PixelRect::new(text.x - 2, text.y, text.width + 4, text.height);
    check_ink_box(rec, view, reference, "text.ink", region, ground_at);

    // The glyph: its slot's box, and the glyph's strokes in it, which are
    // a pixel wide. The slot is centred in the frame, which an underline
    // field leaves an odd height inside its one stroke.
    if let Some((icon, record)) = check_part_box(
        rec,
        subject,
        expected,
        "icon",
        part::ICON,
        Fit::EXACT.y(Placing::Centred),
    ) {
        let region = pixels(icon);
        let corner = (region.x, region.y);
        check_hairline_color(
            rec,
            view,
            reference,
            "icon.color",
            region,
            corner,
            css_color(&record.style, "color"),
        );
        check_ink_box(rec, view, reference, "icon.ink", region, corner);
    }
}

/// One open popup: the field opened on its own stage, and the surface
/// captured.
fn popup_case(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
) -> CaseResult {
    let pad = reference::case_pad(theme, case.name()).max(suite::PADDING);
    let spec = CaptureSpec::new()
        .theme(theme)
        .padding(pad)
        .viewport(
            POPUP_VIEWPORT.width.as_f32(),
            POPUP_VIEWPORT.height.as_f32(),
        )
        .interaction(Interaction::Rest);
    let capture = worker
        .session(spec, page, case, |session| {
            session.capture_of(&Target::element(part::POPUP))
        })
        .map(Rc::new);
    suite::checked_in(case, theme, capture, |rec, capture, expected, reference| {
        check_popup(rec, capture, expected, reference)
    })
}

/// Checks the popup's surface, where its field is, and the calendar on it;
/// returns the surface's box in the image.
fn check_popup(
    rec: &mut Recorder,
    capture: &Capture,
    expected: &Expected,
    reference: Option<&Reference>,
) -> Option<PixelRect> {
    let Some(rect) = capture.element(part::POPUP) else {
        rec.fail("part", "the open popup", "not in the capture");
        return None;
    };
    rec.px("width", expected.size.0, rect.width);
    rec.px("height", expected.size.1, rect.height);
    let mut subject = Subject::element(capture, part::POPUP, capture.canvas)?;
    let model = BoxModel::from_style(&expected.style, subject.rect(), subject.ground);
    let fill = check_fill(rec, &subject.view, &model, "backgroundColor");
    check_strokes(rec, &subject.view, &model, fill, "");
    check_radii(rec, &subject.view, &model, "");
    if model.shadow {
        check_outside(rec, &subject.view, &model, "");
    } else {
        check_clear_of_field(rec, &subject.view, &model);
    }

    // The field it hangs from, which the record places from its corner.
    if let Some(record) = expected.part_record("trigger")
        && let Some((x, y)) = record.position
    {
        match capture.element(part::TRIGGER) {
            Some(trigger) => {
                rec.px("trigger.x", x, trigger.x - rect.x);
                rec.px("trigger.y", y, trigger.y - rect.y);
                rec.px("trigger.width", record.size.0, trigger.width);
                rec.px("trigger.height", record.size.1, trigger.height);
            }
            None => rec.fail("trigger", "the field", "not in the capture"),
        }
    }

    // The calendar on it, inside its stroke, on its fill.
    subject.ground = fill;
    let on_fill = subject;
    check_part_box(
        rec,
        &on_fill,
        expected,
        "calendar",
        part::CALENDAR,
        Fit::EXACT,
    );
    check_calendar(rec, &on_fill, expected, reference, "pickerItem-4");

    // The image: the surface, with the canvas the capture kept around it.
    let pad = expected.case().pad().min(capture.origin.0);
    let device = |logical: f32| (logical * capture.scale).round() as i64;
    Some(PixelRect::new(
        device(capture.origin.0 + rect.x - pad),
        device(capture.origin.1 + rect.y - pad),
        device(rect.width + 2. * pad),
        device(rect.height + 2. * pad),
    ))
}

/// Checks that nothing is painted round the popup but above it, for a popup
/// whose shadow cannot be seen: high contrast's black shadow on its black
/// canvas. The popup hangs right below its field, whose bottom stroke is the
/// row above it, in the reference as here, so the top is not read.
fn check_clear_of_field(rec: &mut Recorder, view: &fluent_snapshot::View<'_>, model: &BoxModel) {
    let mut actual = "none".to_string();
    for side in [Side::Left, Side::Right, Side::Bottom] {
        let along = match side {
            Side::Left | Side::Right => model.rect.height / 2,
            Side::Top | Side::Bottom => model.rect.width / 2,
        };
        let found = edge_run(view, model.rect, side, along, -2, 0);
        if !found.iter().all(|pixel| *pixel == Some(model.ground)) {
            actual = format!("paint on the {} side", side.css().to_lowercase());
            break;
        }
    }
    rec.text("outline", "none", actual);
}
