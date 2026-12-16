//! Accordion cases.

use fluent_gallery::case::Case;
use fluent_gallery::pages::Page;
use fluent_snapshot::reference::Reference;
use fluent_snapshot::{PixelRect, View};
use gpui_fluent_ui::component::accordion::part;
use gpui_fluent_ui::theme::FluentAppearance;
use image::Rgba;

use crate::checks::{
    BoxModel, CaseResult, Expected, Fit, Placing, Recorder, Subject, TEXT_COLOR_TOLERANCE,
    check_hairline_color, check_ink_box, check_ink_color, check_outside, check_part_box,
    check_ring, css_color, length, pixels,
};
use crate::suite::{self, Worker};

/// One accordion case: the item in the state its name gives, which the suite
/// puts it in: the pointer over it, pressed on it, or the keyboard's focus on
/// its button.
pub fn case(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
) -> CaseResult {
    suite::control(worker, page, case, theme, check)
}

/// Checks one accordion item against the reference's record of it.
pub fn check(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
) {
    let view = &subject.view;
    let ground = subject.ground;
    let name = expected.name();
    let inline = name.contains("/inline/");
    let end = name.contains("/end/");

    rec.px("width", expected.size.0, subject.width);
    rec.px("height", expected.size.1, subject.height);

    // An inline header and its button are as wide as their content, and so
    // as their label. At the end the chevron's box runs from the label to the
    // button's end, so it starts where the label ends.
    let header_fit = if inline { Fit::TEXT } else { Fit::EXACT };
    check_part_box(rec, subject, expected, "header", part::HEADER, header_fit);
    let button = check_part_box(rec, subject, expected, "button", part::BUTTON, header_fit);
    let chevron = if end && !inline {
        check_end_chevron(rec, subject, expected)
    } else {
        let fit = if end {
            Fit::EXACT.x(Placing::ByText)
        } else {
            Fit::EXACT
        };
        check_part_box(rec, subject, expected, "expandIcon", part::EXPAND_ICON, fit)
    };
    // The icon before the label, where the case's header has one: a header
    // with a custom expand icon is composed without, as Fluent's story is.
    let icon = if expected.part_record("icon").is_some() {
        check_part_box(rec, subject, expected, "icon", part::ICON, Fit::EXACT)
    } else {
        if subject.part(part::ICON).is_some() {
            rec.fail("icon", "no icon before the label", "an icon");
        }
        None
    };
    if expected.part_record("panel").is_some() {
        if let Some((rect, record)) =
            check_part_box(rec, subject, expected, "panel", part::PANEL, Fit::EXACT)
        {
            // Below the top two pixels, which a focused button's ring covers.
            let region = pixels(rect);
            let region = PixelRect::new(region.x, region.y + 2, region.width, region.height - 2);
            check_text(rec, view, reference, "panel", region, ground, &record.style);
        }
    } else if subject.part(part::PANEL).is_some() {
        rec.fail("panel", "no panel: the item is closed", "a panel");
    }

    // The label, in the header's colour, between the icon and the chevron.
    let Some((button, button_record)) = button else {
        return;
    };
    match subject.part(part::LABEL) {
        Some(label) => check_text(
            rec,
            view,
            reference,
            "label",
            pixels(label),
            ground,
            &button_record.style,
        ),
        None => rec.fail("label", "a label in the button", "no such element observed"),
    }

    // The chevron and the icon: where their ink is, and the colour of their
    // strokes, which are thinner than a pixel.
    for (property, found) in [("expandIcon", chevron), ("icon", icon)] {
        let Some((rect, record)) = found else {
            continue;
        };
        let region = glyph_region(pixels(rect), end && property == "expandIcon");
        // The corner of the glyph's square is the ground in both images:
        // the glyph does not reach it.
        let ground_at = (region.x, region.bottom() - 1);
        check_ink_box(
            rec,
            view,
            reference,
            &format!("{property}.ink"),
            region,
            ground_at,
        );
        check_hairline_color(
            rec,
            view,
            reference,
            &format!("{property}.color"),
            region,
            ground_at,
            css_color(&record.style, "color"),
        );
    }

    // The focus ring, two pixels outside the button, or nothing around the
    // item at all.
    match expected.part_record("focusIndicator") {
        Some(ring) => {
            // Around the button as it is laid out: an inline button is as
            // wide as its label, a fraction of a pixel from the reference's.
            let button = pixels(button);
            let offset = |side: &str| -length(&ring.style, side).round() as i64;
            let rect = PixelRect::new(
                button.x - offset("left"),
                button.y - offset("top"),
                button.width + offset("left") + offset("right"),
                button.height + offset("top") + offset("bottom"),
            );
            check_ring(rec, view, &ring.style, rect, ground, "focusIndicator.");
        }
        None => {
            if subject.part(part::FOCUS_INDICATOR).is_some() {
                rec.fail("focusIndicator", "no focus ring", "a focus ring");
            }
            let model = BoxModel::from_style(&expected.style, subject.rect(), ground);
            check_outside(rec, view, &model, "");
        }
    }
}

/// Checks the box of a chevron at the end of a block header: it starts
/// after the label, and so is placed by it, and ends where the button's
/// padding starts, exactly. Its width is what is left between the two.
fn check_end_chevron(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
) -> Option<(fluent_snapshot::Rect, fluent_snapshot::reference::Part)> {
    let Some(record) = expected.part_record("expandIcon") else {
        rec.fail("expandIcon", "a part of the case", "not in the manifest");
        return None;
    };
    let Some(found) = subject.part(part::EXPAND_ICON) else {
        rec.fail(
            "expandIcon",
            "a part of the control",
            "no one element observed as the chevron's box",
        );
        return None;
    };
    let (x, y) = record.position?;
    rec.px_placed("expandIcon.x", x, found.x, Placing::ByText);
    rec.px("expandIcon.y", y, found.y);
    rec.px("expandIcon.right", x + record.size.0, found.x + found.width);
    rec.px("expandIcon.height", record.size.1, found.height);
    Some((found, record))
}

/// The square a glyph is drawn in, inside its slot: the slot is the glyph
/// and `spacingHorizontalS` after it, or, for a chevron at the end, before
/// it and running from the label.
fn glyph_region(slot: PixelRect, at_end: bool) -> PixelRect {
    let edge = slot.height;
    let x = if at_end {
        slot.x + slot.width - edge
    } else {
        slot.x
    };
    PixelRect::new(x, slot.y, edge, edge)
}

/// Checks a text: the colour of its ink and where the ink is.
fn check_text(
    rec: &mut Recorder,
    view: &View<'_>,
    reference: Option<&Reference>,
    property: &str,
    region: PixelRect,
    ground: Rgba<u8>,
    style: &fluent_snapshot::reference::Style,
) {
    check_ink_color(
        rec,
        view,
        &format!("{property}.color"),
        region,
        ground,
        css_color(style, "color"),
        TEXT_COLOR_TOLERANCE,
    );
    // Above the text, inside the box, is the ground in both images.
    check_ink_box(
        rec,
        view,
        reference,
        &format!("{property}.ink"),
        region,
        (region.x, region.y),
    );
}
