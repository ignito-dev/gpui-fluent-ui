//! Checkbox cases.

use fluent_gallery::case::Case;
use fluent_gallery::pages::Page;
use fluent_snapshot::reference::Reference;
use fluent_snapshot::{PixelRect, ink_peak};
use gpui_fluent_ui::component::checkbox::part;
use gpui_fluent_ui::theme::FluentAppearance;

use crate::checks::{
    BoxModel, CaseResult, Expected, Recorder, Subject, TEXT_COLOR_TOLERANCE, check_fill,
    check_ink_box, check_ink_color, check_outside, check_radii, check_ring, check_strokes,
    css_color, has_border, length, pixels, pseudo_rect,
};
use crate::suite::{self, Worker};

/// One checkbox case: the specimen in the state its case names, checked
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
        |rec, subject, expected, reference| check(rec, subject, expected, reference, &name),
    )
}

/// Checks one checkbox against the reference's record of it.
pub fn check(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
    name: &str,
) {
    let view = &subject.view;
    let (width, height) = (subject.width, subject.height);
    let label_before = name.contains("/label-before/");
    // The LabelWrapping story's checkbox: its label is two lines, and the
    // box is as tall as the label, with the indicator at its top.
    let wrapping = name.contains("/label-wrapping/");
    // A required checkbox is published unchecked.
    let unchecked = name.starts_with("checkbox/unchecked/")
        || name.starts_with("checkbox/circular-unchecked/")
        || name.starts_with("checkbox/required/");
    let required = name.starts_with("checkbox/required/");

    // The label is part of the box, so its text decides the width.
    rec.px_text("width", expected.size.0, width);
    rec.px("height", expected.size.1, height);

    let (Some((indicator_size, indicator_style)), Some((_, label_style))) =
        (expected.part("indicator"), expected.part("label"))
    else {
        rec.fail("parts", "an indicator and a label", "not in the manifest");
        return;
    };
    let (Some(indicator), Some(label)) = (subject.part(part::INDICATOR), subject.part(part::LABEL))
    else {
        rec.fail("parts", "an indicator and a label", "not in the capture");
        return;
    };

    // The indicator's box and the space around it.
    let margin = |side: &str| length(&indicator_style, &format!("margin{side}"));
    let label_padding = |side: &str| length(&label_style, &format!("padding{side}"));
    rec.px("indicator.width", indicator_size.0, indicator.width);
    rec.px("indicator.height", indicator_size.1, indicator.height);
    rec.px("indicator.marginTop", margin("Top"), indicator.y);
    if !wrapping {
        rec.px(
            "indicator.marginBottom",
            margin("Bottom"),
            height - indicator.bottom(),
        );
    }
    if label_before {
        rec.px(
            "indicator.marginRight",
            margin("Right"),
            width - indicator.right(),
        );
        rec.px("label.paddingLeft", label_padding("Left"), label.x);
        rec.px(
            "label.paddingRight",
            label_padding("Right"),
            indicator.x - margin("Left") - label.right(),
        );
    } else {
        rec.px("indicator.marginLeft", margin("Left"), indicator.x);
        rec.px(
            "label.paddingLeft",
            label_padding("Left"),
            label.x - indicator.right() - margin("Right"),
        );
        rec.px(
            "label.paddingRight",
            label_padding("Right"),
            width - label.right(),
        );
    }

    // The label's line box: the manifest's label box less its padding.
    rec.px(
        "label.top",
        length(&label_style, "marginTop") + label_padding("Top"),
        label.y,
    );
    // One line, or as many as the reference's label wrapped to: its
    // content height.
    let text_height = if wrapping {
        length(&label_style, "height")
    } else {
        length(&label_style, "lineHeight")
    };
    rec.px("label.height", text_height, label.height);
    rec.px_text("label.width", length(&label_style, "width"), label.width);

    // What the indicator paints.
    let box_rect = pixels(indicator);
    let model = BoxModel::from_style(&indicator_style, box_rect, subject.ground);
    let fill = check_fill(rec, view, &model, "indicator.backgroundColor");
    check_strokes(rec, view, &model, fill, "indicator.");
    check_radii(rec, view, &model, "indicator.");

    // The glyph, inside the indicator's border and a pixel clear of it. A
    // circular indicator's edge curves into that square, so its glyph is
    // looked for in the square inside the circle's inner edge: 4px in at
    // both sizes (16px and 20px, a 1px border).
    let circular = name.starts_with("checkbox/circular-");
    let glyph = box_rect.inset(if circular { 4 } else { 2 });
    let ground_at = (box_rect.x + box_rect.width / 2, box_rect.y + 2);
    if unchecked {
        let found = ink_peak(view, glyph, fill).is_some();
        rec.text(
            "indicator.glyph",
            "none",
            if found { "ink" } else { "none" },
        );
    } else {
        check_ink_color(
            rec,
            view,
            "indicator.color",
            glyph,
            fill,
            css_color(&indicator_style, "color"),
            TEXT_COLOR_TOLERANCE,
        );
        check_ink_box(rec, view, reference, "indicator.ink", glyph, ground_at);
    }

    // The reference records the label's colour, not its required marker's:
    // the colour is checked left of the marker, and the marker is checked to
    // be there. Its ink is in the label's ink box below.
    let marker = subject.part(part::REQUIRED);
    rec.text(
        "required",
        if required { "marker" } else { "none" },
        if marker.is_some() { "marker" } else { "none" },
    );
    let mut text_rect = pixels(label);
    if let Some(marker) = marker {
        text_rect.width = (marker.x.round() as i64 - text_rect.x).max(0);
    }
    check_ink_color(
        rec,
        view,
        "label.color",
        text_rect,
        subject.ground,
        css_color(&label_style, "color"),
        TEXT_COLOR_TOLERANCE,
    );
    // Wide enough to hold the label wherever either renderer put it, and
    // clear of the indicator.
    let clear = 3;
    let (mut left, mut right) = (
        label.x.round() as i64 - clear,
        label.right().round() as i64 + clear,
    );
    if label_before {
        right = right.min(box_rect.x - 1);
    } else {
        left = left.max(box_rect.right() + 1);
    }
    let region = PixelRect::new(
        left,
        label.y.round() as i64,
        right - left,
        label.height.round() as i64,
    );
    let label_ground_at = (label.x.round() as i64 + label.width.round() as i64 / 2, 1);
    check_ink_box(rec, view, reference, "label.ink", region, label_ground_at);

    // Fluent draws the focus ring as the root's `::after`: a bordered box a
    // little outside the control.
    let ring = expected.after.as_ref().filter(|after| has_border(after));
    let root = subject.rect();
    match ring {
        Some(after) => check_ring(
            rec,
            view,
            after,
            pseudo_rect(after, root),
            subject.ground,
            "focusRing.",
        ),
        None => {
            let model = BoxModel::from_style(&expected.style, root, subject.ground);
            check_outside(rec, view, &model, "");
        }
    }
}
