//! Switch cases.

use fluent_gallery::case::Case;
use fluent_gallery::pages::Page;
use fluent_snapshot::reference::Reference;
use fluent_snapshot::{PixelRect, Rect, Side, ink_peak};
use gpui_fluent_ui::component::switch::part;
use gpui_fluent_ui::theme::FluentAppearance;

use crate::checks::{
    BoxModel, CaseResult, Expected, Fit, Placing, Recorder, Subject, TEXT_COLOR_TOLERANCE,
    check_fill, check_ink_box, check_ink_color, check_outside, check_part_box,
    check_part_text_color, check_radii, check_ring, check_strokes_on, css_color, has_border,
    length, over, pixels, pseudo_rect,
};
use crate::suite::{self, Worker};
use crate::text::lead;

/// One switch case: the specimen in the state its case names, checked whole.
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

/// Checks one switch against the reference's record of it.
fn check(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
    name: &str,
) {
    let view = &subject.view;
    let checked = name.starts_with("switch/checked/");
    let before = name.contains("/label-before/");
    let above = name.contains("/label-above/");
    let labelled = !name.contains("/no-label/");

    // With a label its text decides the width; the bare switch's is lengths.
    if labelled {
        rec.px_text("width", expected.size.0, subject.width);
    } else {
        rec.px("width", expected.size.0, subject.width);
    }
    rec.px("height", expected.size.1, subject.height);

    // After a label the track's place depends on the label's width.
    let fit = if before {
        Fit::EXACT.x(Placing::ByText)
    } else {
        Fit::EXACT
    };

    // The track.
    let Some((track, track_record)) =
        check_part_box(rec, subject, expected, "indicator", part::INDICATOR, fit)
    else {
        return;
    };
    let model = BoxModel::from_style(&track_record.style, pixels(track), subject.ground);
    let fill = check_fill(rec, view, &model, "indicator.backgroundColor");
    // The thumb sits a pixel inside the track's stroke at the end it is at,
    // and its circle comes within two pixels of it there, so that side's
    // stroke cannot be read. The thumb's circle stays clear of the middle of
    // the top and bottom sides.
    let thumb_side = if checked { Side::Right } else { Side::Left };
    let sides: Vec<Side> = Side::ALL
        .into_iter()
        .filter(|side| *side != thumb_side)
        .collect();
    check_strokes_on(rec, view, &model, fill, "indicator.", &sides);
    check_radii(rec, view, &model, "indicator.");

    // The thumb: the reference's box is the glyph's square, moved along the
    // track by its transform when the switch is on.
    if let Some((thumb, thumb_record)) =
        check_part_box(rec, subject, expected, "thumb", part::THUMB, fit)
    {
        let region = pixels(thumb);
        check_ink_color(
            rec,
            view,
            "thumb.fill",
            region,
            fill,
            css_color(&thumb_record.style, "fill"),
            TEXT_COLOR_TOLERANCE,
        );
        // Read against the track's fill, at the middle of the track's top
        // side just inside its stroke: clear of the thumb at either end.
        let track_px = pixels(track);
        let ground_at = (track_px.x + track_px.width / 2, track_px.y + 2);
        check_ink_box(rec, view, reference, "thumb.ink", region, ground_at);
    }

    // The label. The reference's label box includes its padding; the part
    // observed here is the text's own line box inside it.
    if labelled {
        let wrapping = name.contains("/label-wrapping/");
        check_label(rec, subject, expected, reference, track, above, wrapping);
    } else if subject.part(part::LABEL).is_some() {
        rec.fail("label", "no label", "a label");
    }

    check_input(rec, subject, expected, track, &track_record.style, above);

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

/// Checks the label's text box, its colour and where its ink is.
fn check_label(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
    track: Rect,
    above: bool,
    wrapping: bool,
) {
    let Some(record) = expected.part_record("label") else {
        rec.fail("label", "a part of the case", "not in the manifest");
        return;
    };
    let Some(label) = subject.part(part::LABEL) else {
        rec.fail("label", "a label", "not in the capture");
        return;
    };
    let Some((x, y)) = record.position else {
        rec.fail("label", "a place in the case", "none recorded");
        return;
    };
    let padding = |side: &str| length(&record.style, &format!("padding{side}"));
    rec.px("label.x", x + padding("Left"), label.x);
    rec.px("label.y", y + padding("Top"), label.y);
    // Above the track the reference stretches the label's box past the
    // switch, so the text's own width is the switch's less the padding.
    let text_width = if above {
        expected.size.0 - padding("Left") - padding("Right")
    } else {
        length(&record.style, "width")
    };
    rec.px_text("label.width", text_width, label.width);
    // One line, or in the LabelWrapping story's switch as many lines as the
    // reference's label wrapped to: its content height.
    let text_height = if wrapping {
        length(&record.style, "height")
    } else {
        length(&record.style, "lineHeight")
    };
    rec.px("label.height", text_height, label.height);
    check_part_text_color(rec, subject, "label", &record.style, label, subject.ground);

    // Wide enough to hold the label wherever either renderer put it, and
    // clear of the track beside it.
    let clear = 3;
    let (label_px, track_px) = (pixels(label), pixels(track));
    let (mut left, mut right) = (label_px.x - clear, label_px.right() + clear);
    if !above {
        if label_px.x < track_px.x {
            right = right.min(track_px.x - 1);
        } else {
            left = left.max(track_px.right() + 1);
        }
    }
    let region = PixelRect::new(left, label_px.y, right - left, label_px.height);
    check_ink_box(rec, &subject.view, reference, "label.ink", region, (1, 1));

    check_required(rec, subject, expected, reference, label_px);
}

/// The required marker, where the case has one: an inline box on the label's
/// line, compared as the line it is set on, as `label.rs` and `field.rs` do.
/// `line` is the label's text box.
fn check_required(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
    line: PixelRect,
) {
    let found = subject.part(part::REQUIRED);
    let Some(record) = expected.part_record("required") else {
        if found.is_some() {
            rec.fail("required", "no required marker", "one");
        }
        return;
    };
    let Some(found) = found else {
        rec.fail(
            "required",
            "a part of the label",
            format!("no one element observed as `{}`", part::REQUIRED),
        );
        return;
    };
    let style = &record.style;
    let line_height = length(style, "lineHeight");
    let lead = lead(line_height, record.size.1);
    if let Some((x, y)) = record.position {
        // Straight after the label's text: its place is the text's width.
        rec.px_placed("required.x", x, found.x, Placing::ByText);
        rec.px("required.y", y, found.y + lead as f32);
    }
    // The 4px of padding before the glyph is checked by where the glyph's
    // ink is, against the PNG.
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
}

/// Checks the hidden input's box, which is the reference's hit target.
///
/// Here the switch's root takes the pointer, label and all, so the input's
/// box is checked as the part of the root it names: the track and its
/// margins, across the root's height beside a label, and from the track's
/// top to the root's bottom below one.
fn check_input(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    track: Rect,
    track_style: &fluent_snapshot::reference::Style,
    above: bool,
) {
    let Some(input) = expected.part_record("input") else {
        rec.fail("input", "a part of the case", "not in the manifest");
        return;
    };
    let Some((x, y)) = input.position else {
        rec.fail("input", "a place in the case", "none recorded");
        return;
    };
    let margin = |side: &str| length(track_style, &format!("margin{side}"));
    let column = (
        track.x - margin("Left"),
        track.right() + margin("Right") - (track.x - margin("Left")),
    );
    if above {
        // Below a label the reference's input ends at the switch's bottom
        // and covers the track and its margins; how far up and across it
        // reaches past them differs between its two sizes.
        rec.px("input.bottom", y + input.size.1, subject.height);
        let covers = x <= column.0 + 0.01
            && x + input.size.0 >= column.0 + column.1 - 0.01
            && y <= track.y + 0.01;
        rec.text(
            "input.coversTrack",
            "the track and its margins",
            if covers {
                "the track and its margins"
            } else {
                "less"
            },
        );
        return;
    }
    // Before the track, the input follows the label's text.
    let placing = if x > 0. {
        Placing::ByText
    } else {
        Placing::Exact
    };
    rec.px_placed("input.x", x, column.0, placing);
    rec.px("input.y", y, 0.);
    rec.px("input.width", input.size.0, column.1);
    rec.px("input.height", input.size.1, subject.height);
}
