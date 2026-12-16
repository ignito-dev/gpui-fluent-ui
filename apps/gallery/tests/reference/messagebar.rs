//! MessageBar cases: a bar in every intent, shape and layout, with and
//! without actions, and its Review and dismiss buttons in every state.

use std::rc::Rc;

use fluent_gallery::case::{Case, State};
use fluent_gallery::pages::Page;
use fluent_gallery::pages::messagebar::{ACTION_ID, GROUP_BARS, Target as Holds, target_of};
use fluent_snapshot::reference::Reference;
use fluent_snapshot::{Capture, Interaction, PixelRect, Rect, Side, Target};
use gpui_fluent_ui::component::messagebar::part;
use gpui_fluent_ui::theme::FluentAppearance;
use image::Rgba;

use crate::checks::{
    BoxModel, CENTRING_TOLERANCE, CaseResult, Expected, Fit, Placing, Recorder, Subject,
    TEXT_COLOR_TOLERANCE, check_fill, check_ink_box, check_ink_color, check_outside,
    check_part_box, check_part_paint, check_radii, check_strokes, css_color, length, pixels,
};
use crate::suite::{self, Worker};

/// One message bar case.
///
/// A state is on a button, not on the bar: the pointer is aimed at the
/// button, or the keyboard tabs to it past the stops before it — the link,
/// then Review, then the dismiss button.
pub fn case(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
) -> CaseResult {
    let holds = target_of(case.name());
    let state = case.state();
    let spec = suite::spec(theme, case).viewport(VIEWPORT.0, VIEWPORT.1);
    if case.name().starts_with("messagebar/group/") {
        let capture = worker.capture(spec, page, case).map(Rc::new);
        return suite::checked_in(case, theme, capture, check_group);
    }
    if holds == Holds::None || !state.is_interaction() {
        let capture = worker.capture(spec, page, case);
        return suite::checked(case, theme, capture, check);
    }
    let id = match holds {
        Holds::Dismiss => part::DISMISS,
        _ => ACTION_ID,
    };
    let spec = spec.interaction(Interaction::Rest);
    let capture = worker.session(spec, page, case, |session| {
        match state {
            State::Hover => session.hover(&Target::element(id))?,
            State::Pressed => session.press(&Target::element(id))?,
            _ => {
                let stops = if holds == Holds::Dismiss { 3 } else { 2 };
                for _ in 0..stops {
                    session.tab()?;
                }
            }
        }
        session.capture()
    });
    suite::checked(case, theme, capture, check)
}

/// The window the bars are laid out in: wide enough for the widest, 620px,
/// with the stage around it.
const VIEWPORT: (f32, f32) = (800., 360.);

/// How far around a button its ink is read: its focus ring is drawn outside
/// it.
const RING_REACH: i64 = 3;

/// Checks one bar against the reference's record of it.
fn check(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
) {
    let view = &subject.view;
    rec.px("width", expected.size.0, subject.width);
    rec.px("height", expected.size.1, subject.height);

    let model = BoxModel::from_style(&expected.style, subject.rect(), subject.ground);
    let fill = check_fill(rec, view, &model, "backgroundColor");
    check_strokes(rec, view, &model, fill, "");
    check_radii(rec, view, &model, "");
    check_outside(rec, view, &model, "");

    // A point that is the bar's fill in both images: inside the top stroke,
    // above everything the bar holds.
    let ground_at = (subject.rect().width / 2, 2);

    for name in expected.case().part_names() {
        match name {
            "icon" => {
                let Some((rect, record)) =
                    check_part_box(rec, subject, expected, name, part::ICON, Fit::EXACT)
                else {
                    continue;
                };
                check_ink_color(
                    rec,
                    view,
                    "icon.color",
                    pixels(rect),
                    fill,
                    css_color(&record.style, "color"),
                    TEXT_COLOR_TOLERANCE,
                );
                check_ink_box(rec, view, reference, "icon.ink", pixels(rect), ground_at);
            }
            "body" => {
                let Some((rect, record)) =
                    check_part_box(rec, subject, expected, name, part::BODY, Fit::EXACT)
                else {
                    continue;
                };
                check_ink_color(
                    rec,
                    view,
                    "body.color",
                    pixels(rect),
                    fill,
                    css_color(&record.style, "color"),
                    TEXT_COLOR_TOLERANCE,
                );
                check_ink_box(rec, view, reference, "body.ink", pixels(rect), ground_at);
            }
            "title" => {
                check_inline(rec, subject, expected, name, part::TITLE, Placing::Exact);
            }
            "link" => {
                let Some((rect, color)) =
                    check_inline(rec, subject, expected, name, part::LINK, Placing::ByText)
                else {
                    continue;
                };
                check_ink_color(
                    rec,
                    view,
                    "link.color",
                    pixels(rect),
                    fill,
                    color,
                    TEXT_COLOR_TOLERANCE,
                );
            }
            "actions" => {
                check_part_box(rec, subject, expected, name, part::ACTIONS, Fit::EXACT);
            }
            "spacer" => {
                check_part_box(rec, subject, expected, name, part::SPACER, Fit::EXACT);
            }
            "action" | "dismiss" => {
                let id = if name == "action" {
                    ACTION_ID
                } else {
                    part::DISMISS
                };
                let Some((rect, record)) =
                    check_part_box(rec, subject, expected, name, id, Fit::EXACT)
                else {
                    continue;
                };
                // The button's own drawing is checked on its page; here its
                // fill, strokes and corners in this state, and its ink, ring
                // included, where the reference has them.
                check_part_paint(
                    rec,
                    subject,
                    name,
                    &record.style,
                    rect,
                    fill,
                    &fluent_snapshot::Side::ALL,
                );
                let around = pixels(rect);
                let region = PixelRect::new(
                    around.x - RING_REACH,
                    around.y - RING_REACH,
                    around.width + RING_REACH * 2,
                    around.height + RING_REACH * 2,
                );
                check_ink_box(
                    rec,
                    view,
                    reference,
                    &format!("{name}.ink"),
                    region,
                    ground_at,
                );
            }
            other => rec.fail(other, "a part the message bar checks", "unknown"),
        }
    }
}

/// Checks a group of two bars against the reference's record of it: the
/// group as tall as its bars, each bar under the one before it and painted
/// in its intent's colours, the first bar's parts, and each bar's dismiss
/// button. Returns the group's box in the capture's image.
fn check_group(
    rec: &mut Recorder,
    capture: &Capture,
    expected: &Expected,
    reference: Option<&Reference>,
) -> Option<PixelRect> {
    let subject = Subject::whole(capture);
    rec.px("width", expected.size.0, subject.width);
    rec.px("height", expected.size.1, subject.height);

    for (index, (name, _)) in GROUP_BARS.into_iter().enumerate() {
        let Some((rect, record)) = check_part_box(rec, &subject, expected, name, name, Fit::EXACT)
        else {
            continue;
        };
        let fill = check_part_paint(
            rec,
            &subject,
            name,
            &record.style,
            rect,
            subject.ground,
            &Side::ALL,
        );
        let Some(bar) = Subject::element(capture, name, fill) else {
            rec.fail(name, "an observed bar", "none");
            continue;
        };
        // A point that is the bar's fill in both images: inside its top
        // stroke, above everything it holds.
        let ground_at = (pixels(rect).x + pixels(rect).width / 2, pixels(rect).y + 2);

        // The manifest records the first bar's own parts, which are where
        // the group's corner is.
        if index == 0 {
            for part_name in ["icon", "body", "spacer"] {
                if expected.part_record(part_name).is_none() {
                    continue;
                }
                let id = match part_name {
                    "icon" => part::ICON,
                    "body" => part::BODY,
                    _ => part::SPACER,
                };
                check_part_box(rec, &bar, expected, part_name, id, Fit::EXACT);
            }
            check_inline(rec, &bar, expected, "title", part::TITLE, Placing::Exact);
        }

        // Its dismiss button, which the record places from the group's
        // corner.
        let dismiss_name = format!("{name}Dismiss");
        match (expected.part_record(&dismiss_name), bar.part(part::DISMISS)) {
            (Some(record), Some(found)) => {
                let found = Rect::new(
                    found.x + rect.x,
                    found.y + rect.y,
                    found.width,
                    found.height,
                );
                if let Some((x, y)) = record.position {
                    rec.px(&format!("{dismiss_name}.x"), x, found.x);
                    rec.px(&format!("{dismiss_name}.y"), y, found.y);
                }
                rec.px(&format!("{dismiss_name}.width"), record.size.0, found.width);
                rec.px(
                    &format!("{dismiss_name}.height"),
                    record.size.1,
                    found.height,
                );
                check_part_paint(
                    rec,
                    &subject,
                    &dismiss_name,
                    &record.style,
                    found,
                    fill,
                    &Side::ALL,
                );
                check_ink_box(
                    rec,
                    &subject.view,
                    reference,
                    &format!("{dismiss_name}.ink"),
                    pixels(found),
                    ground_at,
                );
            }
            (Some(_), None) => rec.fail(&dismiss_name, "a dismiss button", "none"),
            (None, _) => rec.fail(&dismiss_name, "a part of the case", "not in the manifest"),
        }

        // What the bar holds, against the reference PNG: its glyph and its
        // words, inside its strokes.
        check_ink_box(
            rec,
            &subject.view,
            reference,
            &format!("{name}.ink"),
            pixels(rect).inset(2),
            ground_at,
        );
    }

    let scale = capture.scale;
    Some(PixelRect::new(
        (capture.origin.0 * scale).round() as i64,
        (capture.origin.1 * scale).round() as i64,
        (capture.width * scale).round() as i64,
        (capture.height * scale).round() as i64,
    ))
}

/// Checks a part that is a run of the body's text, which CSS lays out as an
/// inline box: where it starts along the line, how wide it is, and that it
/// is on the line the reference sets it on.
///
/// GPUI has no inline box. The part is the run's place on its line, a line
/// high; the browser's inline box is the font's content area, centred on
/// the same line. So the two are compared by their middles, and the part's
/// height by the line height.
///
/// Returns the part's box and its text colour.
fn check_inline(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    name: &str,
    id: &'static str,
    placing: Placing,
) -> Option<(Rect, Rgba<u8>)> {
    let Some(record) = expected.part_record(name) else {
        rec.fail(name, "a part of the case", "not in the manifest");
        return None;
    };
    let Some(found) = subject.part(id) else {
        rec.fail(
            name,
            "a part of the bar",
            format!("no one element observed as `{id}`"),
        );
        return None;
    };
    if let Some((x, y)) = record.position {
        rec.px_placed(&format!("{name}.x"), x, found.x, placing);
        rec.px_within(
            &format!("{name}.middle"),
            y + record.size.1 / 2.,
            found.y + found.height / 2.,
            CENTRING_TOLERANCE,
        );
    }
    rec.px_text(&format!("{name}.width"), record.size.0, found.width);
    rec.px(
        &format!("{name}.lineHeight"),
        length(&record.style, "lineHeight"),
        found.height,
    );
    Some((found, css_color(&record.style, "color")))
}
