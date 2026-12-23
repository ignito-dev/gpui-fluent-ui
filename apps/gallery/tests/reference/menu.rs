//! Menu cases: each is a part of one of four menus held open under a trigger,
//! or of a list drawn in place in the box Fluent's MenuList stories give it.
//!
//! A case at rest is found in one capture of its menu, which the cases of
//! that menu share; a hovered, pressed or focused item is captured with the
//! pointer or the keyboard put on it. The parts are found by their element
//! ids, so each is checked in the box the frame laid it out in.

use std::rc::Rc;

use fluent_gallery::case::Case;
use fluent_gallery::pages::Page;
use fluent_gallery::pages::menu::{
    LIST_PARENT_BOX, LIST_PARENT_ITEM, PARENT_ITEM, SPLIT_MAIN, SPLIT_TRIGGER, Scenario, TRIGGER,
};
use fluent_snapshot::reference::{self, Part, Reference};
use fluent_snapshot::{
    Capture, Corner, CornerModel, Interaction, Layer, PixelRect, Rect, Side, Spec, Target, View,
    fit_corner_radius,
};
use gpui_fluent_ui::ElementId;
use gpui_fluent_ui::component::menu::part;
use gpui_fluent_ui::component::{FluentSize, change_control_size};
use gpui_fluent_ui::theme::FluentAppearance;
use image::Rgba;

use crate::checks::{
    BoxModel, CaseResult, Expected, Placing, Recorder, Subject, TEXT_COLOR_TOLERANCE, check_fill,
    check_hairline_color, check_ink_box, check_ink_color, check_ink_weight, check_outside,
    check_radii, check_ring, check_strokes, check_strokes_on, css_color, distance, has_border,
    ink_in, length, over, pixels, pseudo_rect, rgb,
};
use crate::popover::check_shaded_trigger;
use crate::suite::{self, Worker};

/// How many times Down is pressed to put the keyboard on the item of a focus
/// case: it is the fourth item of its menu, and an open menu's focus starts
/// on the first, as does a list drawn in place that Tab has come to.
const FOCUS_STEPS: usize = 3;

/// How far a pixel under a surface's shadow may be from the reference's.
///
/// The two shadows are the same Gaussians of the same box, drawn two ways:
/// Chromium blurs the box's image, and GPUI evaluates a closed-form
/// approximation of a blurred rounded rectangle for each pixel
/// (`gpui-pre-wgpu-0.3.16/src/shaders.wgsl`, `blurred_rounded_rect`).
const SHADE_TOLERANCE: u8 = 6;

/// The window past a menu's stage on each axis: the harness's margin either
/// side, and a little more.
const WINDOW_ROOM: f32 = 80.;

/// One menu case.
pub fn case(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
) -> CaseResult {
    let name = case.name().to_string();
    let Some(scenario) = Scenario::of(case) else {
        return suite::not_captured(
            &name,
            "the case is a part of none of the page's menus".into(),
        );
    };
    let (width, height) = scenario.stage();
    let spec = Spec::new()
        .theme(theme)
        .padding(suite::PADDING)
        .viewport(width.as_f32() + WINDOW_ROOM, height.as_f32() + WINDOW_ROOM)
        .interaction(Interaction::Rest);
    if scenario == Scenario::Compact {
        // Density is the whole application's, and once set it can't be unset,
        // so this case has an application of its own.
        let capture = Worker::default().session(spec, page, case, |session| {
            session.drive(|_, cx, _| change_control_size(FluentSize::Small, cx))?;
            session.capture()
        });
        return suite::pictured(case, theme, capture);
    }
    let state = name.rsplit('/').next().unwrap_or_default();
    let capture = match state {
        "hover" | "pressed" | "focus" => worker
            .session(spec, page, case, |session| {
                let item = Target::element(case.name().clone());
                match state {
                    "hover" => session.hover(&item)?,
                    "pressed" => session.press(&item)?,
                    // The keyboard only: the ring is drawn for focus that
                    // came from a key.
                    _ => {
                        if scenario.in_place() {
                            session.tab()?;
                        }
                        for _ in 0..FOCUS_STEPS {
                            session.key("down")?;
                        }
                    }
                }
                session.capture()
            })
            .map(Rc::new),
        _ => worker.shared(theme, &format!("menu/{}", scenario.key()), |worker| {
            worker.capture(spec, page, case)
        }),
    };
    suite::checked_in(case, theme, capture, |rec, capture, expected, reference| {
        check(rec, capture, expected, reference, scenario)
    })
}

/// Checks one case; returns its box in the capture's image.
fn check(
    rec: &mut Recorder,
    capture: &Capture,
    expected: &Expected,
    reference: Option<&Reference>,
    scenario: Scenario,
) -> Option<PixelRect> {
    let name = expected.name();
    let element = name.split('/').nth(2).unwrap_or_default();
    // A row is observed under its case's name, and so is a list's box.
    let box_id = scenario.box_id();
    let id: &str = match (scenario, element) {
        (Scenario::Submenu | Scenario::InPlaceSubmenuOpen, "surface") => part::SUBMENU_SURFACE,
        (_, "surface") => part::SURFACE,
        _ => name,
    };
    let Some(rect) = capture.element(id) else {
        rec.fail("part", "the part in the open menu", "not in the capture");
        return None;
    };
    // A surface or a box is on the canvas, and everything else on the fill
    // of the surface or the box it is in.
    let ground = match element {
        "surface" | "box" => capture.canvas,
        _ if scenario.in_place() => box_fill(capture, &box_id),
        _ => surface_fill(capture),
    };
    let subject = Subject::element(capture, id, ground)?;
    // The checkmarks menu is as wide as its widest row's text makes it.
    if scenario == Scenario::Checkmarks {
        rec.px_text("width", expected.size.0, rect.width);
    } else {
        rec.px("width", expected.size.0, rect.width);
    }
    rec.px("height", expected.size.1, rect.height);

    let row = Row {
        scenario,
        element,
        fill: ground,
    };
    match element {
        "surface" | "box" => {
            check_surface(rec, capture, &subject, expected, reference, scenario, rect)
        }
        "divider" => check_divider(rec, capture, &subject, expected, reference, scenario, rect),
        "group-header" => check_header(rec, &subject, expected, reference),
        "split-group" => {
            check_parts(rec, &subject, expected, reference, row);
            check_separator(rec, &subject, reference);
        }
        _ => check_item(rec, &subject, expected, reference, row),
    }

    // The image: the part, with the canvas the reference kept around it.
    let pad = expected.case().pad();
    let device = |logical: f32| (logical * capture.scale).round() as i64;
    Some(PixelRect::new(
        device(capture.origin.0 + rect.x - pad),
        device(capture.origin.1 + rect.y - pad),
        device(rect.width + 2. * pad),
        device(rect.height + 2. * pad),
    ))
}

/// The fill of the menu's own surface, read inside its padding.
fn surface_fill(capture: &Capture) -> Rgba<u8> {
    capture
        .element(part::SURFACE)
        .and_then(|surface| capture.pixel(surface.x + 2.5, surface.y + 2.5))
        .unwrap_or(capture.canvas)
}

/// The fill of the box a list drawn in place is in, read in its padding
/// above the list.
fn box_fill(capture: &Capture, id: &gpui_fluent_ui::SharedString) -> Rgba<u8> {
    capture
        .element(id.clone())
        .and_then(|bounds| capture.pixel(bounds.x + 2.5, bounds.y + 1.5))
        .unwrap_or(capture.canvas)
}

/// The topmost element observed as `id` inside `scope`: the one the
/// reference's selector finds first.
fn first_within(capture: &Capture, scope: &str, id: &'static str) -> Option<Rect> {
    let (scope, id) = (
        ElementId::from(gpui_fluent_ui::SharedString::from(scope.to_string())),
        ElementId::from(id),
    );
    capture
        .elements
        .iter()
        .filter(|observed| {
            observed
                .path
                .split_last()
                .is_some_and(|(last, ancestors)| *last == id && ancestors.contains(&scope))
        })
        .map(|observed| observed.rect)
        .min_by(|a, b| a.y.total_cmp(&b.y))
}

/// What decides a part's width.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Width {
    /// Lengths alone.
    Exact,
    /// Its own text, or a box as wide as the menu's widest text makes it.
    Text,
    /// The text after it: the part takes the room that text leaves, so its
    /// end is where the text's box begins.
    UpToText,
}

/// Checks a part's box against its record: `found` is the box observed,
/// relative to the case's corner.
fn check_box(rec: &mut Recorder, name: &str, record: &Part, found: Rect, x: Placing, width: Width) {
    if let Some((left, top)) = record.position {
        rec.px_placed(&format!("{name}.x"), left, found.x, x);
        rec.px(&format!("{name}.y"), top, found.y);
        if width == Width::UpToText {
            rec.px_placed(
                &format!("{name}.right"),
                left + record.size.0,
                found.right(),
                Placing::ByText,
            );
        }
    }
    match width {
        Width::Exact => rec.px(&format!("{name}.width"), record.size.0, found.width),
        Width::Text => rec.px_text(&format!("{name}.width"), record.size.0, found.width),
        Width::UpToText => {}
    }
    rec.px(&format!("{name}.height"), record.size.1, found.height);
}

/// How each recorded part of a row is placed and sized: by lengths, or by a
/// text beside it.
fn fit(scenario: Scenario, name: &str, beside_text: bool) -> (Placing, Width) {
    match name {
        // At the row's end, as wide as its text.
        "secondaryContent" => (Placing::ByText, Width::Text),
        // At the end of a row that is as wide as the widest row's text.
        "switchIndicator" => (Placing::ByText, Width::Exact),
        "content" if beside_text => (Placing::Exact, Width::UpToText),
        "content" | "list" if scenario == Scenario::Checkmarks => (Placing::Exact, Width::Text),
        _ => (Placing::Exact, Width::Exact),
    }
}

// -- A surface -------------------------------------------------------------------

fn check_surface(
    rec: &mut Recorder,
    capture: &Capture,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
    scenario: Scenario,
    surface: Rect,
) {
    let style = &expected.style;
    let view = &subject.view;
    let model = BoxModel::from_style(style, subject.rect(), subject.ground);
    let fill = check_fill(rec, view, &model, "backgroundColor");
    check_strokes(rec, view, &model, fill, "");
    check_radii(rec, view, &model, "");
    // The sides nothing else is on: the trigger is above a menu, the parent
    // menu before a submenu, and nothing is next to a list's box.
    let in_box = scenario.in_place() && scenario != Scenario::InPlaceSubmenuOpen;
    let clear: &[Side] = match scenario {
        Scenario::Submenu | Scenario::InPlaceSubmenuOpen => &[Side::Right, Side::Bottom],
        _ if in_box => &Side::ALL,
        _ => &[Side::Left, Side::Right, Side::Bottom],
    };
    if model.shadow {
        check_outside(rec, view, &model, "");
        check_shadow(rec, view, reference, model.rect, clear);
    } else {
        // High contrast: the shadow is black on black, and the surface ends
        // at its stroke.
        check_ground_past(rec, view, &model, clear);
    }

    let box_id = scenario.box_id();
    let scope: &str = match scenario {
        Scenario::Submenu | Scenario::InPlaceSubmenuOpen => part::SUBMENU_SURFACE,
        _ if in_box => &box_id,
        _ => part::SURFACE,
    };
    for name in expected.case().part_names() {
        let Some(record) = expected.part_record(name) else {
            continue;
        };
        let relative = |found: Rect| {
            Rect::new(
                found.x - surface.x,
                found.y - surface.y,
                found.width,
                found.height,
            )
        };
        match name {
            "trigger" => {
                check_trigger(rec, capture, subject, reference, &record, surface, scenario)
            }
            "parentSurface" | "parentBox" => match capture.element(if name == "parentBox" {
                LIST_PARENT_BOX
            } else {
                part::SURFACE
            }) {
                Some(found) => {
                    let found = relative(found);
                    check_box(rec, name, &record, found, Placing::Exact, Width::Exact);
                    // Its fill, inside its padding and clear of the submenu.
                    let at = pixels(Rect::new(found.x + 2., found.y + 2., 1., 1.));
                    rec.color(
                        &format!("{name}.backgroundColor"),
                        over(css_color(&record.style, "backgroundColor"), subject.ground),
                        view.pixel(at.x, at.y),
                        0,
                    );
                }
                None => rec.fail(name, "the parent menu's surface", "not in the capture"),
            },
            _ => {
                let id = match name {
                    "list" => part::LIST,
                    "content" => part::CONTENT,
                    "icon" => part::ICON,
                    "checkmark" => part::CHECKMARK,
                    "subText" => part::SUB_TEXT,
                    "secondaryContent" => part::SECONDARY_CONTENT,
                    "submenuIndicator" => part::SUBMENU_INDICATOR,
                    "switchIndicator" => part::SWITCH_INDICATOR,
                    _ => {
                        rec.fail(name, "a check of every recorded part", "none written");
                        continue;
                    }
                };
                let Some(found) = first_within(capture, scope, id) else {
                    rec.fail(
                        name,
                        "a part of the menu",
                        format!("nothing observed as `{id}`"),
                    );
                    continue;
                };
                // The first of each part is in a row with nothing after it,
                // but for the shortcut and the switch, which end their rows.
                let (x, width) = fit(scenario, name, false);
                check_box(rec, name, &record, relative(found), x, width);
            }
        }
    }

    // The text of the first row, in the colour the surface's record gives
    // its content.
    if let (Some(record), Some(content)) = (
        expected.part_record("content"),
        first_within(capture, scope, part::CONTENT),
    ) {
        let region = pixels(Rect::new(
            content.x - surface.x,
            content.y - surface.y,
            content.width,
            length(&record.style, "lineHeight"),
        ));
        check_ink_color(
            rec,
            view,
            "content.color",
            region,
            fill,
            css_color(&record.style, "color"),
            TEXT_COLOR_TOLERANCE,
        );
        check_ink_box(
            rec,
            view,
            reference,
            "content.ink",
            region,
            (region.x, region.y - 3),
        );
    }
}

/// Checks the trigger a surface hangs from: where it is, and that it is
/// drawn at rest. A menu's trigger is the button above it; a submenu's is
/// the item it opened from.
fn check_trigger(
    rec: &mut Recorder,
    capture: &Capture,
    subject: &Subject<'_>,
    reference: Option<&Reference>,
    record: &Part,
    surface: Rect,
    scenario: Scenario,
) {
    let view = &subject.view;
    let submenu = matches!(scenario, Scenario::Submenu | Scenario::InPlaceSubmenuOpen);
    let id = match scenario {
        Scenario::Submenu => PARENT_ITEM,
        Scenario::InPlaceSubmenuOpen => LIST_PARENT_ITEM,
        _ => TRIGGER,
    };
    let Some(found) = capture.element(id) else {
        rec.fail("trigger", "the trigger", "not in the capture");
        return;
    };
    let found = Rect::new(
        found.x - surface.x,
        found.y - surface.y,
        found.width,
        found.height,
    );
    check_box(rec, "trigger", record, found, Placing::Exact, Width::Exact);

    let rect = pixels(found);
    let model = BoxModel::from_style(&record.style, rect, subject.ground);
    let fill = check_fill(rec, view, &model, "trigger.backgroundColor");
    if submenu {
        // The sides away from the submenu, which lays its shadow over the
        // end it begins at.
        let away = [Side::Top, Side::Left, Side::Bottom];
        check_strokes_on(rec, view, &model, fill, "trigger.", &away);
    } else {
        // The button is under the surface's shadow, as it is in the
        // reference PNG, which takes the button in: its fill and its
        // strokes are that image's.
        check_shaded_trigger(rec, view, reference, found, Side::Top);
    }
    check_ink_color(
        rec,
        view,
        "trigger.color",
        rect.inset(3),
        fill,
        css_color(&record.style, "color"),
        TEXT_COLOR_TOLERANCE,
    );

    // The end of the item under the submenu's shadow, as the reference PNG
    // has it: above and below its chevron.
    if submenu {
        let Some(reference) = reference else {
            rec.png_skipped("trigger.shaded");
            return;
        };
        let wanted = reference.view();
        for (x, y) in [(-12, 2), (-3, 2), (-3, rect.height - 3)] {
            rec.png_color(
                &format!("trigger.shaded({x},{y})"),
                wanted.pixel(x, y),
                view.pixel(x, y),
                SHADE_TOLERANCE,
            );
        }
    }
}

/// How far out from a surface its shadow is compared with the reference's.
const SHADOW_DEPTHS: [i64; 8] = [1, 2, 4, 6, 9, 12, 16, 20];

/// Compares a surface's shadow with the reference PNG's, on the line out
/// from the middle of each of `sides`.
fn check_shadow(
    rec: &mut Recorder,
    view: &View<'_>,
    reference: Option<&Reference>,
    rect: PixelRect,
    sides: &[Side],
) {
    let Some(reference) = reference else {
        rec.png_skipped("boxShadow.pixels");
        return;
    };
    let wanted = reference.view();
    for side in sides.iter().copied() {
        for depth in SHADOW_DEPTHS {
            let (x, y) = match side {
                Side::Bottom => (rect.x + rect.width / 2, rect.bottom() + depth - 1),
                Side::Top => (rect.x + rect.width / 2, rect.y - depth),
                Side::Right => (rect.right() + depth - 1, rect.y + rect.height / 2),
                Side::Left => (rect.x - depth, rect.y + rect.height / 2),
            };
            rec.png_color(
                &format!("boxShadow.{}+{depth}", side.css().to_lowercase()),
                wanted.pixel(x, y),
                view.pixel(x, y),
                SHADE_TOLERANCE,
            );
        }
    }
}

/// Checks that nothing is painted past `sides` of a box with no shadow.
fn check_ground_past(rec: &mut Recorder, view: &View<'_>, model: &BoxModel, sides: &[Side]) {
    let rect = model.rect;
    let mut actual = "none".to_string();
    'sides: for side in sides.iter().copied() {
        for depth in [1, 2] {
            let (x, y) = match side {
                Side::Bottom => (rect.x + rect.width / 2, rect.bottom() + depth - 1),
                Side::Top => (rect.x + rect.width / 2, rect.y - depth),
                Side::Right => (rect.right() + depth - 1, rect.y + rect.height / 2),
                Side::Left => (rect.x - depth, rect.y + rect.height / 2),
            };
            let found = view.pixel(x, y);
            if found.is_none_or(|found| distance(found, model.ground) > 0) {
                actual = format!(
                    "{} past the {} side",
                    found.map_or_else(|| "nothing".to_string(), rgb),
                    side.css().to_lowercase()
                );
                break 'sides;
            }
        }
    }
    rec.text("outline", "none", actual);
}

// -- A row -----------------------------------------------------------------------

/// What a row's checks need to know about it.
#[derive(Clone, Copy)]
struct Row {
    scenario: Scenario,
    /// The kind of row, from the case's name: `item-icon`, `switch-checked`.
    element: &'static str,
    /// The fill of the surface the row is on.
    fill: Rgba<u8>,
}

fn check_item(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
    row: Row,
) {
    let view = &subject.view;
    let model = BoxModel::from_style(&expected.style, subject.rect(), subject.ground);
    let fill = check_fill(rec, view, &model, "backgroundColor");
    // An item whose submenu is open ends under that submenu's shadow, and
    // the submenu begins where the item ends.
    let open = expected.name() == PARENT_ITEM;
    if open {
        check_strokes_on(
            rec,
            view,
            &model,
            fill,
            "",
            &[Side::Top, Side::Left, Side::Bottom],
        );
        // Its far corners are under the shadow, where a radius cannot be
        // read from the pixels: the near ones are, and the far end is
        // compared with the reference PNG.
        check_near_radii(rec, view, &model);
        check_shaded_end(rec, view, reference, model.rect);
    } else {
        check_strokes(rec, view, &model, fill, "");
        check_radii(rec, view, &model, "");
    }
    // The keyboard's ring is the item's `::after`, just outside it.
    let in_box = row.scenario.in_place();
    match expected.after.as_ref().filter(|after| has_border(after)) {
        Some(after) if in_box => {
            let ring = ring_model(after, pseudo_rect(after, subject.rect()), subject.ground);
            check_strokes(rec, view, &ring, subject.ground, "after.");
            check_radii(rec, view, &ring, "after.");
            check_outside_box(
                rec,
                view,
                Some(reference),
                ring.rect,
                subject.ground,
                "after.",
            );
        }
        Some(after) => check_ring(
            rec,
            view,
            after,
            pseudo_rect(after, subject.rect()),
            subject.ground,
            "after.",
        ),
        None if open => {}
        None if in_box => {
            check_outside_box(rec, view, None, model.rect, subject.ground, "");
        }
        None => check_outside(rec, view, &model, ""),
    }
    check_parts(rec, subject, expected, reference, Row { fill, ..row });
}

/// The model of a ring drawn by a pseudo-element, its corners mirrored where
/// the record gives only one side's, as `check_ring` builds it.
fn ring_model(pseudo: &reference::Style, rect: PixelRect, ground: Rgba<u8>) -> BoxModel {
    let mut style = pseudo.clone();
    for (recorded, mirrored) in [("TopLeft", "TopRight"), ("BottomLeft", "BottomRight")] {
        if !style.contains_key(&format!("border{mirrored}Radius"))
            && let Some(radius) = pseudo.get(&format!("border{recorded}Radius")).cloned()
        {
            style.insert(format!("border{mirrored}Radius"), radius);
        }
    }
    BoxModel::from_style(&style, rect, ground)
}

/// Checks that nothing is painted just outside a row of a list drawn in
/// place. An item spans the box the list is in, so above and below it is
/// the box's fill, and either side of it the canvas under the box's shadow:
/// the box's own case checks those edges. Past a focus ring's sides, which
/// the reference keeps 2px of canvas beyond, the pixels are compared with
/// the reference PNG (`reference` is given only then).
fn check_outside_box(
    rec: &mut Recorder,
    view: &View<'_>,
    reference: Option<Option<&Reference>>,
    rect: PixelRect,
    fill: Rgba<u8>,
    prefix: &str,
) {
    let (middle_x, middle_y) = (rect.x + rect.width / 2, rect.y + rect.height / 2);
    let mut actual = "none".to_string();
    'sides: for (side, x, y) in [
        (Side::Top, middle_x, rect.y - 1),
        (Side::Top, middle_x, rect.y - 2),
        (Side::Bottom, middle_x, rect.bottom()),
        (Side::Bottom, middle_x, rect.bottom() + 1),
    ] {
        let found = view.pixel(x, y);
        if found.is_none_or(|found| distance(found, fill) > 0) {
            actual = format!(
                "{} past the {} side",
                found.map_or_else(|| "nothing".to_string(), rgb),
                side.css().to_lowercase()
            );
            break 'sides;
        }
    }
    rec.text(&format!("{prefix}outline"), "none", actual);
    let Some(reference) = reference else {
        return;
    };
    let Some(reference) = reference else {
        rec.png_skipped(&format!("{prefix}outside"));
        return;
    };
    let wanted = reference.view();
    for (side, x) in [
        ("left", rect.x - 1),
        ("left", rect.x - 2),
        ("right", rect.right()),
        ("right", rect.right() + 1),
    ] {
        rec.png_color(
            &format!("{prefix}outside.{side}({x},{middle_y})"),
            wanted.pixel(x, middle_y),
            view.pixel(x, middle_y),
            SHADE_TOLERANCE,
        );
    }
}

/// Checks the two corners at the start of a row, as `check_radii` does all
/// four: each fitted from the corner's pixels.
fn check_near_radii(rec: &mut Recorder, view: &View<'_>, model: &BoxModel) {
    let corner_model = CornerModel {
        ground: model.ground,
        layers: vec![Layer {
            inset: 0.,
            color: model.fill,
        }],
        horizontal_stroke: None,
        band: None,
    };
    for (corner, expected) in [
        (Corner::TopLeft, model.radii[0]),
        (Corner::BottomLeft, model.radii[3]),
    ] {
        let window = (expected.ceil() as i64 + 2).max(4);
        match fit_corner_radius(view, model.rect, corner, &corner_model, window) {
            Some(fit) => rec.px(
                &format!("border{}Radius", corner.css()),
                expected,
                fit.radius,
            ),
            None => rec.fail(
                &format!("border{}Radius", corner.css()),
                "a corner to read",
                "nothing",
            ),
        }
    }
}

/// Compares the end of an item that is under its open submenu's shadow with
/// the reference PNG: along the straight part of its end, and along its top
/// and bottom rows before its corners begin. The corners' own pixels are
/// antialiased arcs, which `check_radii` reads.
fn check_shaded_end(
    rec: &mut Recorder,
    view: &View<'_>,
    reference: Option<&Reference>,
    rect: PixelRect,
) {
    let Some(reference) = reference else {
        rec.png_skipped("shaded");
        return;
    };
    let wanted = reference.view();
    let (right, bottom) = (rect.right() - 1, rect.bottom() - 1);
    let end = [0, 1, 3, 6].map(|back| right - back);
    let before_corners = [6, 9].map(|back| right - back);
    let rows = [
        (0, &before_corners[..]),
        (5, &end[..]),
        (rect.height / 2, &end[..]),
        (bottom - 5, &end[..]),
        (bottom, &before_corners[..]),
    ];
    for (y, columns) in rows {
        for x in columns.iter().copied() {
            rec.png_color(
                &format!("shaded({x},{y})"),
                wanted.pixel(x, y),
                view.pixel(x, y),
                SHADE_TOLERANCE,
            );
        }
    }
}

/// Checks every part the manifest records for a row.
fn check_parts(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
    row: Row,
) {
    let view = &subject.view;
    let fill = row.fill;
    // A point of the row's fill in both images: above every text and glyph.
    let ground_at = (subject.rect().width / 2, 2);
    let names = expected.case().part_names();
    let beside_text = names.contains(&"secondaryContent");
    for name in names {
        let Some(record) = expected.part_record(name) else {
            continue;
        };
        let id = match name {
            "content" => part::CONTENT,
            "icon" => part::ICON,
            "checkmark" => part::CHECKMARK,
            "subText" => part::SUB_TEXT,
            "secondaryContent" => part::SECONDARY_CONTENT,
            "submenuIndicator" => part::SUBMENU_INDICATOR,
            "switchIndicator" => part::SWITCH_INDICATOR,
            "splitMain" => SPLIT_MAIN,
            "splitTrigger" => SPLIT_TRIGGER,
            _ => {
                rec.fail(name, "a check of every recorded part", "none written");
                continue;
            }
        };
        let Some(found) = subject.part(id) else {
            rec.fail(
                name,
                "a part of the row",
                format!("no one element observed as `{id}`"),
            );
            continue;
        };
        let (x, width) = fit(row.scenario, name, beside_text);
        check_box(rec, name, &record, found, x, width);
        let style = &record.style;
        let region = pixels(found);
        let color = css_color(style, "color");
        match name {
            "content" => {
                // The first line: a second line of text is a part of its own.
                let line = pixels(Rect::new(
                    found.x,
                    found.y,
                    found.width,
                    length(style, "lineHeight"),
                ));
                check_ink_color(
                    rec,
                    view,
                    "content.color",
                    line,
                    fill,
                    color,
                    TEXT_COLOR_TOLERANCE,
                );
                check_ink_box(rec, view, reference, "content.ink", line, ground_at);
            }
            "subText" | "secondaryContent" => {
                check_ink_color(
                    rec,
                    view,
                    &format!("{name}.color"),
                    region,
                    fill,
                    color,
                    TEXT_COLOR_TOLERANCE,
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
            // An icon's strokes and a chevron's are a pixel wide, which no
            // pixel of is covered whole: the colour is the PNG's, read the
            // same way in each image. A row without an icon keeps the
            // column and draws nothing in it.
            "icon" | "submenuIndicator" => {
                if row.element != "item-no-icon" {
                    check_hairline_color(
                        rec,
                        view,
                        reference,
                        &format!("{name}.color"),
                        region,
                        ground_at,
                        color,
                    );
                }
                // Which half of a bundled glyph shows: the filled one
                // covers far more of the same box than the regular one.
                if name == "icon" && row.element != "item-no-icon" {
                    check_ink_weight(
                        rec,
                        view,
                        reference,
                        &format!("{name}.weight"),
                        region,
                        ground_at,
                    );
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
            "checkmark" => {
                let hidden = style
                    .get("visibility")
                    .is_some_and(|visibility| visibility == "hidden");
                if hidden {
                    // An unchecked item keeps the mark's room and draws
                    // nothing.
                    rec.ink("checkmark.ink", None, ink_in(view, region, fill));
                } else {
                    check_ink_color(
                        rec,
                        view,
                        "checkmark.color",
                        region,
                        fill,
                        color,
                        TEXT_COLOR_TOLERANCE,
                    );
                    check_ink_box(rec, view, reference, "checkmark.ink", region, ground_at);
                }
            }
            "switchIndicator" => check_switch(rec, subject, reference, &record, found, fill),
            // The two halves of a split item. The second begins with the
            // line between them, which `check_separator` reads.
            "splitMain" | "splitTrigger" => {
                let model = BoxModel::from_style(style, region, subject.ground);
                let half = check_fill(rec, view, &model, &format!("{name}.backgroundColor"));
                let sides: &[Side] = if name == "splitMain" {
                    &Side::ALL
                } else {
                    &[Side::Top, Side::Right, Side::Bottom]
                };
                check_strokes_on(rec, view, &model, half, &format!("{name}."), sides);
                check_radii(rec, view, &model, &format!("{name}."));
            }
            _ => {}
        }
    }
}

/// Checks a switch item's track and the thumb in it.
fn check_switch(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    reference: Option<&Reference>,
    record: &Part,
    track: Rect,
    ground: Rgba<u8>,
) {
    let view = &subject.view;
    let style = &record.style;
    let rect = pixels(track);
    let model = BoxModel::from_style(style, rect, ground);
    // The thumb is a pixel inside the track's stroke at the end it is at,
    // so the fill is read in the middle of the track, which the thumb never
    // reaches, and that end's stroke is not read.
    let middle = (rect.x + rect.width / 2, rect.y + rect.height / 2);
    let fill = view.pixel(middle.0, middle.1);
    rec.color(
        "switchIndicator.backgroundColor",
        model.fill,
        fill,
        model.fill_tolerance,
    );
    let fill = fill.unwrap_or(model.fill);
    let on = css_color(style, "backgroundColor")[3] > 0;
    let thumb_side = if on { Side::Right } else { Side::Left };
    let sides: Vec<Side> = Side::ALL
        .into_iter()
        .filter(|side| *side != thumb_side)
        .collect();
    check_strokes_on(rec, view, &model, fill, "switchIndicator.", &sides);
    check_radii(rec, view, &model, "switchIndicator.");

    // The thumb: the rows through its middle, inside the track's stroke and
    // clear of the arcs of its ends.
    let band = PixelRect::new(rect.x + 2, rect.y + 6, rect.width - 4, rect.height - 12);
    check_ink_color(
        rec,
        view,
        "switchIndicator.color",
        band,
        fill,
        css_color(style, "color"),
        TEXT_COLOR_TOLERANCE,
    );
    check_ink_box(rec, view, reference, "switchIndicator.thumb", band, middle);
}

/// Compares the line between the two halves of a split item with the
/// reference PNG, which is the only record of it: down the column the
/// second half begins at.
fn check_separator(rec: &mut Recorder, subject: &Subject<'_>, reference: Option<&Reference>) {
    let Some(trigger) = subject.part(SPLIT_TRIGGER) else {
        return;
    };
    let Some(reference) = reference else {
        rec.png_skipped("separator");
        return;
    };
    let (view, wanted) = (&subject.view, reference.view());
    let x = pixels(trigger).x;
    let bottom = subject.rect().bottom() - 1;
    for y in [
        0,
        5,
        6,
        7,
        bottom / 2,
        bottom - 7,
        bottom - 6,
        bottom - 5,
        bottom,
    ] {
        rec.png_color(
            &format!("separator({x},{y})"),
            wanted.pixel(x, y),
            view.pixel(x, y),
            0,
        );
    }
}

// -- A divider and a group header ---------------------------------------------------

fn check_divider(
    rec: &mut Recorder,
    capture: &Capture,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
    scenario: Scenario,
    rect: Rect,
) {
    let style = &expected.style;
    let view = &subject.view;
    // The line is the divider's bottom border, and the divider is no taller.
    let color = over(css_color(style, "borderBottomColor"), subject.ground);
    let end = subject.rect().right() - 1;
    for (place, x) in [("start", 0), ("middle", end / 2), ("end", end)] {
        rec.color(
            &format!("borderBottomColor.{place}"),
            color,
            view.pixel(x, 0),
            0,
        );
    }
    match reference {
        Some(reference) => rec.png_color(
            "png.middle",
            reference.view().pixel(end / 2, 0),
            view.pixel(end / 2, 0),
            0,
        ),
        None => rec.png_skipped("png.middle"),
    }

    // Its margins: out to the surface's edges past the list's, and away from
    // the rows above and below by more than the list's own gap.
    let Some(list) = capture.element(part::LIST) else {
        rec.fail("margin", "the list the divider is in", "not in the capture");
        return;
    };
    rec.px("marginLeft", length(style, "marginLeft"), rect.x - list.x);
    rec.px(
        "marginRight",
        length(style, "marginRight"),
        list.right() - rect.right(),
    );
    let surface = format!("menu/{}/surface/open", scenario.segment());
    let gap = reference::part_style(expected.theme(), &surface, "list")
        .map_or(0., |list| length(&list, "rowGap"));
    let list_id = ElementId::from(part::LIST);
    let rows = || {
        capture.elements.iter().filter_map(|observed| {
            let (_, ancestors) = observed.path.split_last()?;
            (ancestors.last() == Some(&list_id)).then_some(observed.rect)
        })
    };
    let above = rows()
        .filter(|row| row.bottom() <= rect.y)
        .max_by(|a, b| a.bottom().total_cmp(&b.bottom()));
    let below = rows()
        .filter(|row| row.y >= rect.bottom())
        .min_by(|a, b| a.y.total_cmp(&b.y));
    match (above, below) {
        (Some(above), Some(below)) => {
            rec.px(
                "marginTop",
                length(style, "marginTop"),
                rect.y - above.bottom() - gap,
            );
            rec.px(
                "marginBottom",
                length(style, "marginBottom"),
                below.y - rect.bottom() - gap,
            );
        }
        _ => rec.fail(
            "margin",
            "a row above the divider and one below",
            "not in the capture",
        ),
    }
}

fn check_header(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
) {
    let style = &expected.style;
    let view = &subject.view;
    let model = BoxModel::from_style(style, subject.rect(), subject.ground);
    let fill = check_fill(rec, view, &model, "backgroundColor");
    check_strokes(rec, view, &model, fill, "");
    check_outside(rec, view, &model, "");
    // The text: from the header's padding, across its whole height, since
    // the header centres its one line.
    let start = length(style, "paddingLeft");
    let text = pixels(Rect::new(
        start - 2.,
        0.,
        subject.width - start - length(style, "paddingRight") + 2.,
        subject.height,
    ));
    check_ink_color(
        rec,
        view,
        "color",
        text,
        fill,
        css_color(style, "color"),
        TEXT_COLOR_TOLERANCE,
    );
    check_ink_box(
        rec,
        view,
        reference,
        "text.ink",
        text,
        (subject.rect().width - 2, 2),
    );
}
