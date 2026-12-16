//! Field cases.
//!
//! A field is a block, so its parts are compared where they are in its box:
//! the label, the required marker in it, the input, the box its text is laid
//! out in, the validation message and its icon, and the hint. Each part's
//! box, colours and ink are checked; the input's paint is checked as the
//! Input page checks it.
//!
//! A horizontal field's second column starts a third of the way across, at
//! 158.39px in the reference's 480px box. GPUI places the column there too,
//! then snaps its edge to the nearest whole pixel (gpui-pre 0.3.16
//! `src/taffy.rs:577`), so an edge the reference has between pixels is
//! compared within [`SNAPPED`].

use fluent_gallery::case::Case;
use fluent_gallery::pages::Page;
use fluent_gallery::pages::field::EXAMPLE_CONTROL;
use fluent_snapshot::reference::{Reference, Style};
use fluent_snapshot::{PixelRect, Rect, Side, ink_peak};
use gpui_fluent_ui::component::field::part;
use gpui_fluent_ui::theme::FluentAppearance;

use crate::checks::{
    BoxModel, CENTRING_TOLERANCE, CaseResult, Expected, LENGTH_EPSILON, Recorder, Subject,
    TEXT_COLOR_TOLERANCE, check_fill, check_ink_box, check_ink_color, check_outside,
    check_part_paint, css_color, has_border, length, over, pixels,
};
use crate::suite::{self, Worker};
use crate::text::lead;

/// How far an edge the reference has between two pixels may be from it: the
/// half pixel GPUI's snapping moves it by, at most.
const SNAPPED: f32 = 0.5;

/// One field case: the specimen at rest, checked whole.
pub fn case(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
) -> CaseResult {
    if case.name().contains("/component-examples/") {
        return suite::control(worker, page, case, theme, check_example);
    }
    suite::control(worker, page, case, theme, check)
}

/// Checks a field of Fluent's ComponentExamples story: a field around a
/// control that need not be an input. The field's own parts are checked as
/// any field's are; the control is checked for its box and for where its ink
/// is, since what each control paints is its own page's to compare.
fn check_example(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
) {
    let view = &subject.view;
    rec.px("width", expected.size.0, subject.width);
    rec.px("height", expected.size.1, subject.height);
    let model = BoxModel::from_style(&expected.style, subject.rect(), subject.ground);
    check_outside(rec, view, &model, "");

    // The field's own label. A checkbox and a radio have labels of their
    // own under the same id, inside the box the control is laid out in; the
    // checkbox's field has none of its own.
    let wrapper = subject.part(part::CONTROL);
    let own_labels: Vec<Rect> = subject
        .parts_named(part::LABEL)
        .into_iter()
        .filter(|label| wrapper.is_none_or(|wrapper| label.bottom() <= wrapper.y))
        .collect();
    match (expected.part_record("label"), own_labels.as_slice()) {
        (Some(record), [found]) => {
            check_label_at(rec, subject, expected, reference, *found, record)
        }
        (Some(_), _) => rec.fail(
            "label",
            "a part of the field",
            "not one label above the control",
        ),
        (None, []) => {}
        (None, _) => rec.fail("label", "no such part", "one"),
    }

    // The control. The reference's part is the control's own root, which a
    // field stretches to its width or, for a checkbox, leaves as wide as
    // its label. Ours is that element where the page could name it, and the
    // box the field lays its control out in otherwise.
    if let Some((wrapper, record)) = part_of(rec, subject, expected, "control", part::CONTROL) {
        let own = subject.part(EXAMPLE_CONTROL).unwrap_or(wrapper);
        // Narrower than the field, the control is as wide as its text.
        let by_text = record.size.0 < expected.size.0;
        check_box(rec, "control", &record, own, by_text);
        if has_border(&record.style) {
            check_part_paint(
                rec,
                subject,
                "control",
                &record.style,
                own,
                subject.ground,
                &Side::ALL,
            );
        }
        // The far end of the field's first row is empty in both images: a
        // label is as wide as its text, and so is a checkbox.
        let ground_at = (subject.rect().right() - 2, 2);
        check_ink_box(
            rec,
            view,
            reference,
            "control.ink",
            pixels(wrapper),
            ground_at,
        );
    }

    // The hint, which in the checkbox's field wraps to a second line.
    if let Some((found, record)) = part_of(rec, subject, expected, "hint", part::HINT) {
        check_box(rec, "hint", &record, found, false);
        let text = pixels(found);
        check_ink_color(
            rec,
            view,
            "hint.color",
            text,
            subject.ground,
            css_color(&record.style, "color"),
            TEXT_COLOR_TOLERANCE,
        );
        check_ink_box(
            rec,
            view,
            reference,
            "hint.ink",
            text,
            (text.right() - 1, text.y),
        );
    }
}

/// Checks one field against the reference's record of it.
fn check(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
) {
    let style = &expected.style;
    let view = &subject.view;
    rec.px("width", expected.size.0, subject.width);
    rec.px("height", expected.size.1, subject.height);

    // The field paints nothing of its own. Its fill is read at the middle of
    // its top side, which on a horizontal field is the input's stroke.
    let model = BoxModel::from_style(style, subject.rect(), subject.ground);
    if !style
        .get("gridTemplateColumns")
        .is_some_and(|columns| columns.contains(' '))
    {
        check_fill(rec, view, &model, "backgroundColor");
    }
    check_outside(rec, view, &model, "");

    check_label(rec, subject, expected, reference);
    check_control(rec, subject, expected, reference);
    check_small_text(
        rec,
        subject,
        expected,
        reference,
        "validationMessage",
        part::VALIDATION_MESSAGE,
    );
    check_icon(rec, subject, expected, reference);
    check_small_text(rec, subject, expected, reference, "hint", part::HINT);
}

/// The part the manifest calls `name`, observed as `id`, or a mismatch saying
/// which is missing. A part the case does not have must not be there either.
fn part_of(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    name: &str,
    id: &'static str,
) -> Option<(Rect, fluent_snapshot::reference::Part)> {
    let found = subject.part(id);
    match (expected.part_record(name), found) {
        (Some(record), Some(found)) => Some((found, record)),
        (Some(_), None) => {
            rec.fail(
                name,
                "a part of the field",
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

/// An edge or a length: exact where the reference has it on a whole pixel,
/// within [`SNAPPED`] where it is between two.
fn px_snapped(rec: &mut Recorder, property: &str, expected: f32, actual: f32) {
    if (expected - expected.round()).abs() < LENGTH_EPSILON {
        rec.px(property, expected, actual);
    } else {
        rec.px_within(property, expected, actual, SNAPPED);
    }
}

/// Checks a part's place and size. `text` is whether its width is its text's,
/// which GPUI rounds up to a whole pixel.
fn check_box(
    rec: &mut Recorder,
    name: &str,
    record: &fluent_snapshot::reference::Part,
    found: Rect,
    text: bool,
) {
    if let Some((x, y)) = record.position {
        px_snapped(rec, &format!("{name}.x"), x, found.x);
        rec.px(&format!("{name}.y"), y, found.y);
    }
    match text {
        true => rec.px_text(&format!("{name}.width"), record.size.0, found.width),
        false => px_snapped(rec, &format!("{name}.width"), record.size.0, found.width),
    }
    rec.px(&format!("{name}.height"), record.size.1, found.height);
}

/// The rows of `rect` inside its vertical padding: where its line of text is.
fn content_rows(rect: PixelRect, style: &Style) -> PixelRect {
    let top = length(style, "paddingTop").round() as i64;
    let bottom = length(style, "paddingBottom").round() as i64;
    PixelRect::new(rect.x, rect.y + top, rect.width, rect.height - top - bottom)
}

/// The label: its box, its text's colour and ink, and the required marker.
fn check_label(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
) {
    let Some((found, record)) = part_of(rec, subject, expected, "label", part::LABEL) else {
        return;
    };
    check_label_at(rec, subject, expected, reference, found, record);
}

/// [`check_label`], for a label already found.
fn check_label_at(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
    found: Rect,
    record: fluent_snapshot::reference::Part,
) {
    let style = &record.style;
    check_box(rec, "label", &record, found, true);
    let rect = pixels(found);
    let line = content_rows(rect, style);
    rec.px(
        "label.lineHeight",
        length(style, "lineHeight"),
        line.height as f32,
    );

    let marker = check_required(rec, subject, expected, reference, line);
    let text = PixelRect::new(
        line.x,
        line.y,
        marker.map_or(line.width, |marker| marker.x - line.x),
        line.height,
    );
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
        (rect.x, rect.y),
    );
}

/// The required marker, where the case has one: an inline box on the label's
/// line, compared as the line it is set on, as `label.rs` does. Returns the
/// rows of the line it covers.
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
        rec.px_placed("required.x", x, found.x, crate::checks::Placing::ByText);
        rec.px("required.y", y, found.y + lead as f32);
    }
    rec.px_text("required.width", record.size.0, found.width);
    rec.px("required.lineHeight", line_height, found.height);
    let x = found.x.round() as i64;
    let marker = PixelRect::new(x, line.y, line.right() - x, line.height);

    // The glyph is one small `*` whose strokes are thinner than a pixel, so
    // it is held to the colour the reference painted it, read the same way
    // from the PNG; `label.rs` says why.
    match reference {
        Some(reference) => {
            let view = reference.view();
            match view.pixel(marker.x, marker.y) {
                Some(ground) => rec.png_hairline(
                    "required.color",
                    over(css_color(style, "color"), ground),
                    ground,
                    ink_peak(&view, marker, ground),
                    ink_peak(&subject.view, marker, subject.ground),
                ),
                None => rec.fail(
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
    Some(marker)
}

/// The input: its box and paint, the box its text is in, and its text.
fn check_control(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
) {
    let Some((control, record)) = part_of(rec, subject, expected, "control", part::CONTROL) else {
        return;
    };
    let style = &record.style;
    check_box(rec, "control", &record, control, false);
    let fill = check_part_paint(
        rec,
        subject,
        "control",
        style,
        control,
        subject.ground,
        &Side::ALL,
    );

    let Some((field, field_record)) =
        part_of(rec, subject, expected, "controlInput", part::CONTROL_INPUT)
    else {
        return;
    };
    // The observed field is the text's own area: the reference's `<input>`
    // less its padding, one line high and centred in it, as `input.rs`
    // compares it.
    let field_style = &field_record.style;
    let border = |side: &str| length(style, &format!("border{side}Width"));
    let line_height = length(field_style, "lineHeight");
    rec.px(
        "controlInput.paddingLeft",
        length(field_style, "paddingLeft"),
        field.x - control.x - border("Left"),
    );
    rec.px(
        "controlInput.paddingRight",
        length(field_style, "paddingRight"),
        control.right() - field.right() - border("Right"),
    );
    rec.px("controlInput.lineHeight", line_height, field.height);
    rec.px_within(
        "controlInput.top",
        control.y + border("Top") + (field_record.size.1 - line_height) / 2.,
        field.y,
        CENTRING_TOLERANCE,
    );

    let text = pixels(field);
    check_ink_color(
        rec,
        &subject.view,
        "controlInput.color",
        text,
        fill,
        css_color(field_style, "color"),
        TEXT_COLOR_TOLERANCE,
    );
    let rect = pixels(control);
    let ground_at = (rect.x + rect.width / 2, rect.y + 2);
    let region = PixelRect::new(text.x - 2, text.y, text.width + 4, text.height);
    check_ink_box(
        rec,
        &subject.view,
        reference,
        "controlInput.ink",
        region,
        ground_at,
    );
}

/// A validation message or a hint: its box, and its text's colour and ink.
/// The message's text starts after its padding, where its icon hangs.
fn check_small_text(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
    name: &str,
    id: &'static str,
) {
    let Some((found, record)) = part_of(rec, subject, expected, name, id) else {
        return;
    };
    let style = &record.style;
    check_box(rec, name, &record, found, false);
    rec.px(
        &format!("{name}.lineHeight"),
        length(style, "lineHeight"),
        found.height,
    );
    let rect = pixels(found);
    let inset = length(style, "paddingLeft").round() as i64;
    let text = PixelRect::new(rect.x + inset, rect.y, rect.width - inset, rect.height);
    check_ink_color(
        rec,
        &subject.view,
        &format!("{name}.color"),
        text,
        subject.ground,
        css_color(style, "color"),
        TEXT_COLOR_TOLERANCE,
    );
    check_ink_box(
        rec,
        &subject.view,
        reference,
        &format!("{name}.ink"),
        text,
        (text.right() - 1, text.y),
    );
}

/// The validation message's icon: its box, its glyph's colour and its ink.
fn check_icon(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
) {
    let Some((found, record)) = part_of(
        rec,
        subject,
        expected,
        "validationMessageIcon",
        part::VALIDATION_MESSAGE_ICON,
    ) else {
        return;
    };
    check_box(rec, "validationMessageIcon", &record, found, false);
    let rect = pixels(found);
    check_ink_color(
        rec,
        &subject.view,
        "validationMessageIcon.color",
        rect,
        subject.ground,
        css_color(&record.style, "color"),
        TEXT_COLOR_TOLERANCE,
    );
    // The glyph can reach its box's edges, so the ink is looked for a pixel
    // past them, except to the left: a vertical field's icon is at the
    // field's own left edge, where the reference PNG ends. The ground is read
    // on the row above the icon, the message's own.
    let region = PixelRect::new(rect.x, rect.y - 1, rect.width + 1, rect.height + 2);
    check_ink_box(
        rec,
        &subject.view,
        reference,
        "validationMessageIcon.ink",
        region,
        (rect.x + rect.width / 2, rect.y - 1),
    );
}
