//! Divider cases.
//!
//! The reference's line is two pseudo-elements, `::before` and `::after`,
//! each a 1px border; the component's is two elements observed as
//! `divider::part::BEFORE` and `AFTER`. Each is checked for its length, its
//! thickness, where it is, and its colour, which is also read from the
//! reference PNG at the same pixel, so a line a row away from the
//! reference's is found.

use fluent_gallery::case::Case;
use fluent_gallery::pages::Page;
use fluent_snapshot::reference::{Reference, Style};
use fluent_snapshot::{PixelRect, Side, View};
use gpui_fluent_ui::component::divider::part;
use gpui_fluent_ui::theme::FluentAppearance;

use crate::checks::{
    BoxModel, CENTRING_TOLERANCE, CaseResult, Expected, Fit, Placing, Recorder, Subject,
    check_fill, check_ink_box, check_outside, check_part_box, check_part_paint,
    check_part_text_color, css_color, distance, length, over, pixels,
};
use crate::suite::{self, Worker};

/// One divider case: the specimen at rest, checked whole.
pub fn case(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
) -> CaseResult {
    suite::control(worker, page, case, theme, check)
}

/// Checks one divider against the reference's record of it.
fn check(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
) {
    let style = &expected.style;
    let vertical = style
        .get("flexDirection")
        .is_some_and(|value| value == "column");
    let labelled = expected.part_record("wrapper").is_some();

    // The box: a vertical divider with a label is as wide as the label.
    if vertical && labelled {
        rec.px_text("width", expected.size.0, subject.width);
    } else {
        rec.px("width", expected.size.0, subject.width);
    }
    rec.px("height", expected.size.1, subject.height);

    // The root paints nothing of its own: the lines and the label do. Its
    // fill is read at the middle of its top side, which on a vertical divider
    // is the line itself, checked below.
    let model = BoxModel::from_style(style, subject.rect(), subject.ground);
    if !vertical {
        check_fill(rec, &subject.view, &model, "backgroundColor");
    }
    check_outside(rec, &subject.view, &model, "");

    if labelled
        && let Some((rect, wrapper)) = check_part_box(
            rec,
            subject,
            expected,
            "wrapper",
            part::WRAPPER,
            // On a horizontal divider the label's place along the line
            // follows its width, which GPUI rounds up.
            match vertical {
                false => Fit::TEXT.x(Placing::ByText),
                true => Fit::TEXT,
            },
        )
    {
        check_part_paint(
            rec,
            subject,
            "wrapper",
            &wrapper.style,
            rect,
            subject.ground,
            &Side::ALL,
        );
        check_part_text_color(
            rec,
            subject,
            "wrapper",
            &wrapper.style,
            rect,
            subject.ground,
        );
        let rect = pixels(rect);
        check_ink_box(
            rec,
            &subject.view,
            reference,
            "wrapper.ink",
            rect,
            (rect.x, rect.y),
        );
    }

    for (name, id, pseudo) in [
        ("before", part::BEFORE, expected.before.as_ref()),
        ("after", part::AFTER, expected.after.as_ref()),
    ] {
        let Some(pseudo) = pseudo else {
            rec.fail(name, "a line in the manifest", "none recorded");
            continue;
        };
        check_line(
            rec, subject, reference, style, name, id, pseudo, vertical, labelled,
        );
    }
}

/// Checks one line: its length and thickness, where it is, and its colour.
#[allow(clippy::too_many_arguments)]
fn check_line(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    reference: Option<&Reference>,
    style: &Style,
    name: &str,
    id: &'static str,
    pseudo: &Style,
    vertical: bool,
    labelled: bool,
) {
    let Some(found) = subject.part(id) else {
        rec.fail(name, "a line", format!("no one element observed as `{id}`"));
        return;
    };
    // Along the line, its length is what the box leaves it; beside a label
    // on a horizontal divider, that follows the label's width, which GPUI
    // rounds up. A vertical divider's label is one line high, so its lines'
    // lengths are exact.
    let (length_property, border) = match vertical {
        false => ("width", "borderTopWidth"),
        true => ("height", "borderRightWidth"),
    };
    let (along, across) = match vertical {
        false => (found.width, found.height),
        true => (found.height, found.width),
    };
    let wanted = length(pseudo, length_property);
    let property = format!("{name}.{length_property}");
    match labelled && !vertical {
        true => rec.px_placed(&property, wanted, along, Placing::ByText),
        false => rec.px(&property, wanted, along),
    }
    let thickness = length(pseudo, border);
    rec.px(&format!("{name}.{border}"), thickness, across);

    // Where it starts along the box: at the padding, at the start of the
    // box, or wherever the label before it leaves it.
    let (start, box_across, found_start, found_across) = match vertical {
        false => (
            length(style, "paddingLeft"),
            subject.height,
            found.x,
            found.y,
        ),
        true => (0., subject.width, found.y, found.x),
    };
    if name == "before" {
        rec.px(&format!("{name}.start"), start, found_start);
    } else {
        // The line after ends where the box's padding does.
        let end = match vertical {
            false => subject.width - length(style, "paddingRight"),
            true => subject.height,
        };
        let found_end = found_start + along;
        rec.px(&format!("{name}.end"), end, found_end);
    }
    // Across the box, the root centres it.
    rec.px_within(
        &format!("{name}.centre"),
        (box_across - thickness) / 2.,
        found_across,
        CENTRING_TOLERANCE,
    );

    // Its colour, in the middle of it.
    let rect = pixels(found);
    let (along_middle, at) = match vertical {
        false => (rect.x + rect.width / 2, rect.y),
        true => (rect.y + rect.height / 2, rect.x),
    };
    let pixel = |view: &View<'_>, across: i64| match vertical {
        false => view.pixel(along_middle, across),
        true => view.pixel(across, along_middle),
    };
    let color_property = match vertical {
        false => "borderTopColor",
        true => "borderRightColor",
    };
    let color = over(css_color(pseudo, color_property), subject.ground);
    let ours = pixel(&subject.view, at);
    rec.color(&format!("{name}.{color_property}"), color, ours, 0);

    // The same line in the reference PNG.
    let Some(reference) = reference else {
        rec.png_skipped(&format!("{name}.painted"));
        return;
    };
    let view = reference.view();
    let origin = match vertical {
        false => reference.origin.1,
        true => reference.origin.0,
    };
    if origin.fract().abs() < 1e-3 {
        // The reference control sat on whole pixels across the line: the
        // line must be at the same pixel, in the same colour.
        rec.png_color(&format!("{name}.painted"), pixel(&view, at), ours, 0);
        return;
    }
    // The reference page's wrapping row put the control between two pixels
    // across the line, and the browser snapped the line to one of them: the
    // view, which counts from the control's corner rounded to a whole pixel,
    // has it a pixel either side of where the box alone puts it. So the line
    // is found, as the pixel across the box furthest from the ground, and
    // must be the same colour, within a pixel of ours.
    let span = box_across.round() as i64;
    let Some((index, painted)) = (0..span)
        .filter_map(|index| Some((index, pixel(&view, index)?)))
        .max_by_key(|(index, painted)| (distance(*painted, subject.ground), -index))
    else {
        rec.png_color(&format!("{name}.painted"), None, ours, 0);
        return;
    };
    rec.png_color(&format!("{name}.painted"), Some(painted), ours, 0);
    let line = |across: i64| match vertical {
        false => PixelRect::new(along_middle, across, 1, rect.height),
        true => PixelRect::new(across, along_middle, rect.width, 1),
    };
    rec.ink(
        &format!("{name}.painted.at"),
        Some(line(index)),
        Some(line(at)),
    );
}
