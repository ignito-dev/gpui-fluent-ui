//! Overflow cases.
//!
//! A case is the reference page's bar at a length that fits every action or
//! only some, checked whole: which actions are shown and where, the divider,
//! and the overflow menu's button in the case's state. The pointer and the
//! keyboard are put on that button where it is. An open case is the menu
//! the button opens, checked as a surface with the button outside it.

use std::rc::Rc;

use fluent_gallery::case::{Case, State};
use fluent_gallery::pages::Page;
use fluent_gallery::pages::overflow::{ACTIONS, Mode, find, part};
use fluent_snapshot::reference::{self, Reference};
use fluent_snapshot::{Capture, Interaction, PixelRect, Rect, Target, View, ink_peak};
use gpui_fluent_ui::Axis;
use gpui_fluent_ui::component::menu::part as menu_part;
use gpui_fluent_ui::theme::FluentAppearance;

use crate::checks::{
    BoxModel, CaseResult, Expected, Fit, Recorder, Subject, TEXT_COLOR_TOLERANCE, check_fill,
    check_hairline_color, check_ink_box, check_ink_color, check_outside, check_part_box,
    check_radii, check_strokes, css_color, pixels,
};
use crate::suite::{self, Worker};
use crate::toolbar::check_outline;

/// The manifest's name for each action's part, in the page's order.
const PART_NAMES: [&str; 5] = ["new", "open", "save", "print", "share"];

/// The manifest's name for the menu item of each action.
const MENU_NAMES: [&str; 5] = ["menuNew", "menuOpen", "menuSave", "menuPrint", "menuShare"];

/// How far a pixel under the menu's shadow may be from the reference's: the
/// same Gaussians drawn two ways (see `menu.rs`).
const SHADE_TOLERANCE: u8 = 6;

/// How far the reference's menu may be from its button's edge. Floating UI
/// rounds the surface's transform to a whole device pixel, while the button
/// sits at whatever fraction of a pixel the page's layout gives it (0.06px
/// and 0.31px in the reference's vertical cases), so the two are up to half
/// a pixel apart; GPUI anchors the surface on the button's edge exactly.
const FLOATING_SLACK: f32 = 0.5;

/// The window past an open case's stage on each axis: the canvas kept
/// around the menu either side, and a little more.
const WINDOW_ROOM: f32 = 80.;

/// One overflow case.
pub fn case(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
) -> CaseResult {
    let Some(spec) = find(case) else {
        let mut rec = Recorder::new(case.name());
        rec.fail("specimen", "an overflow case", "not one of the page's");
        return rec.finish();
    };
    if spec.mode == Mode::Open {
        let pad = reference::case_pad(theme, case.name()).max(suite::PADDING);
        let (width, height) = spec.stage();
        let capture = worker
            .capture(
                suite::spec(theme, case)
                    .padding(pad)
                    .viewport(width.as_f32() + WINDOW_ROOM, height.as_f32() + WINDOW_ROOM),
                page,
                case,
            )
            .map(Rc::new);
        return suite::checked_in(case, theme, capture, check_open);
    }
    let capture = worker.session(
        suite::spec(theme, case).interaction(Interaction::Rest),
        page,
        case,
        |session| {
            let trigger = Target::element(part::TRIGGER);
            match spec.mode {
                Mode::State(State::Hover) => session.hover(&trigger)?,
                Mode::State(State::Pressed) => session.press(&trigger)?,
                Mode::State(State::Focus) => {
                    // Tab walks the shown actions to the button after them:
                    // three in a collapsed row, two in a collapsed column.
                    let stops = match spec.axis {
                        Axis::Horizontal => 4,
                        Axis::Vertical => 3,
                    };
                    for _ in 0..stops {
                        session.tab()?;
                    }
                }
                _ => {}
            }
            session.capture()
        },
    );
    suite::checked(case, theme, capture, |rec, subject, expected, reference| {
        check_bar(rec, subject, expected, reference)
    })
}

/// Checks a bar against the reference's record of it.
fn check_bar(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
) {
    let view = &subject.view;
    rec.px("width", expected.size.0, subject.width);
    rec.px("height", expected.size.1, subject.height);

    // The actions the reference shows are where it shows them, at rest; the
    // others are hidden, and so drawn nowhere.
    for ((id, _, _), name) in ACTIONS.iter().zip(PART_NAMES) {
        if expected.part_record(name).is_none() {
            if subject.part(id).is_some() {
                rec.fail(name, "hidden", "drawn");
            }
            continue;
        }
        if let Some((rect, record)) = check_part_box(rec, subject, expected, name, id, Fit::EXACT) {
            let region = pixels(rect).inset(6);
            let ground = view
                .pixel(region.x - 2, region.y - 2)
                .unwrap_or(subject.ground);
            check_ink_color(
                rec,
                view,
                &format!("{name}.color"),
                region,
                ground,
                css_color(&record.style, "color"),
                TEXT_COLOR_TOLERANCE,
            );
        }
    }

    // The divider's line, which the manifest records no colour for, against
    // the reference PNG at the middle of its box.
    if let Some((divider, _)) =
        check_part_box(rec, subject, expected, "divider", part::DIVIDER, Fit::EXACT)
    {
        let at = (
            (divider.x + divider.width / 2.).floor() as i64,
            (divider.y + divider.height / 2.).floor() as i64,
        );
        match reference {
            Some(reference) => rec.png_color(
                "divider.color",
                reference.view().pixel(at.0, at.1),
                view.pixel(at.0, at.1),
                TEXT_COLOR_TOLERANCE,
            ),
            None => rec.png_skipped("divider.color"),
        }
    }

    // The menu's button, only while something is hidden.
    if expected.part_record("trigger").is_none() {
        if subject.part(part::TRIGGER).is_some() {
            rec.fail("trigger", "no menu button", "one drawn");
        }
        return;
    }
    let Some((rect, record)) =
        check_part_box(rec, subject, expected, "trigger", part::TRIGGER, Fit::EXACT)
    else {
        return;
    };
    let model = BoxModel::from_style(&record.style, pixels(rect), subject.ground);
    let fill = check_fill(rec, view, &model, "trigger.backgroundColor");
    check_strokes(rec, view, &model, fill, "trigger.");
    check_radii(rec, view, &model, "trigger.");
    // What is past the button is the bar's empty end, or in a row the gap
    // and Save; the outline a focused one has in high contrast is read just
    // outside it.
    match model.outline {
        Some(outline) => check_outline(rec, view, &model, outline, "trigger."),
        None if model.shadow => check_outside(rec, view, &model, "trigger."),
        None => {}
    }
    // The glyph, a hairline drawing in the label's colour, inside the focus
    // rings.
    let region = pixels(rect).inset(4);
    let ground_at = (region.x, region.y);
    check_hairline_color(
        rec,
        view,
        reference,
        "trigger.color",
        region,
        ground_at,
        css_color(&record.style, "color"),
    );
    check_ink_box(rec, view, reference, "trigger.glyph.ink", region, ground_at);
}

/// Checks an open case: the menu's surface, its items, and the button above
/// it. Returns the surface's box in the capture's image, with the canvas the
/// reference kept around it.
fn check_open(
    rec: &mut Recorder,
    capture: &Capture,
    expected: &Expected,
    reference: Option<&Reference>,
) -> Option<PixelRect> {
    let Some(subject) = Subject::element(capture, menu_part::SURFACE, capture.canvas) else {
        rec.fail("surface", "an open menu", "not in the capture");
        return None;
    };
    let surface = capture.element(menu_part::SURFACE)?;
    let view = &subject.view;
    rec.px("width", expected.size.0, subject.width);
    rec.px("height", expected.size.1, subject.height);

    let model = BoxModel::from_style(&expected.style, subject.rect(), subject.ground);
    let fill = check_fill(rec, view, &model, "backgroundColor");
    check_strokes(rec, view, &model, fill, "");
    check_radii(rec, view, &model, "");
    check_shade(rec, view, reference, subject.rect());

    // The list, and an item for each hidden action and no other.
    check_part_box(rec, &subject, expected, "menu", menu_part::LIST, Fit::EXACT);
    for ((_, _, id), name) in ACTIONS.iter().zip(MENU_NAMES) {
        if expected.part_record(name).is_none() {
            if subject.part(id).is_some() {
                rec.fail(name, "no item", "one in the menu");
            }
            continue;
        }
        let Some((item, _)) = check_part_box(rec, &subject, expected, name, id, Fit::EXACT) else {
            continue;
        };
        let region = pixels(item).inset(4);
        let ground_at = (region.x, region.y);
        match reference {
            Some(reference) => {
                let peak = |view: &View<'_>| {
                    let ground = view.pixel(ground_at.0, ground_at.1)?;
                    ink_peak(view, region, ground)
                };
                rec.png_color(
                    &format!("{name}.color"),
                    peak(&reference.view()),
                    peak(view),
                    TEXT_COLOR_TOLERANCE,
                );
            }
            None => rec.png_skipped(&format!("{name}.color")),
        }
        check_ink_box(
            rec,
            view,
            reference,
            &format!("{name}.ink"),
            region,
            ground_at,
        );
    }

    // The button, which the record places from the surface's corner. It is
    // in reach of the surface's shadow, so its colours are read from the PNG.
    match (
        expected.part_record("trigger"),
        capture.element(part::TRIGGER),
    ) {
        (Some(record), Some(trigger)) => {
            let trigger = Rect::new(
                trigger.x - surface.x,
                trigger.y - surface.y,
                trigger.width,
                trigger.height,
            );
            if let Some((x, y)) = record.position {
                rec.px_within("trigger.x", x, trigger.x, FLOATING_SLACK);
                rec.px("trigger.y", y, trigger.y);
            }
            rec.px("trigger.width", record.size.0, trigger.width);
            rec.px("trigger.height", record.size.1, trigger.height);
            check_shaded_button(rec, view, reference, trigger, &record.style);
        }
        (Some(_), None) => rec.fail("trigger", "a menu button", "not in the capture"),
        (None, _) => rec.fail("trigger", "a part of the case", "not in the manifest"),
    }

    let pad = expected.case().pad();
    let device = |logical: f32| (logical * capture.scale).round() as i64;
    Some(PixelRect::new(
        device(capture.origin.0 + surface.x - pad),
        device(capture.origin.1 + surface.y - pad),
        device(surface.width + 2. * pad),
        device(surface.height + 2. * pad),
    ))
}

/// Checks the menu's button, which lies in the surface's shadow, against the
/// reference PNG: its fill beside the glyph and its strokes on the three
/// sides away from the surface, as `popover::check_shaded_trigger` reads a
/// trigger above its surface, then its glyph, a hairline drawing that no
/// pixel of is covered whole.
fn check_shaded_button(
    rec: &mut Recorder,
    view: &View<'_>,
    reference: Option<&Reference>,
    trigger: Rect,
    style: &reference::Style,
) {
    let rect = pixels(trigger);
    let middle = (rect.x + rect.width / 2, rect.y + rect.height / 2);
    let fill_at = (rect.x + 4, rect.y + 4);
    let points = [
        ("trigger.backgroundColor", fill_at),
        ("trigger.strokeLeft", (rect.x, middle.1)),
        ("trigger.strokeRight", (rect.right() - 1, middle.1)),
        ("trigger.strokeTop", (middle.0, rect.y)),
    ];
    match reference {
        Some(reference) => {
            let wanted = reference.view();
            for (property, (x, y)) in points {
                rec.png_color(
                    property,
                    wanted.pixel(x, y),
                    view.pixel(x, y),
                    SHADE_TOLERANCE,
                );
            }
        }
        None => {
            for (property, _) in points {
                rec.png_skipped(property);
            }
        }
    }
    check_hairline_color(
        rec,
        view,
        reference,
        "trigger.color",
        rect.inset(4),
        fill_at,
        css_color(style, "color"),
    );
}

/// The surface's shadow, against the reference PNG: below its bottom edge,
/// where the deeper of its two shadows falls, and beside its sides.
fn check_shade(
    rec: &mut Recorder,
    view: &View<'_>,
    reference: Option<&Reference>,
    rect: PixelRect,
) {
    let middle = (rect.x + rect.width / 2, rect.y + rect.height / 2);
    let points = [
        ("boxShadow.below", (middle.0, rect.bottom() + 4)),
        ("boxShadow.below-far", (middle.0, rect.bottom() + 12)),
        ("boxShadow.left", (rect.x - 2, middle.1)),
        ("boxShadow.right", (rect.right() + 1, middle.1)),
    ];
    let Some(reference) = reference else {
        for (property, _) in points {
            rec.png_skipped(property);
        }
        return;
    };
    let wanted = reference.view();
    for (property, (x, y)) in points {
        rec.png_color(
            property,
            wanted.pixel(x, y),
            view.pixel(x, y),
            SHADE_TOLERANCE,
        );
    }
}
