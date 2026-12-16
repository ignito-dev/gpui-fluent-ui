//! Toolbar cases.
//!
//! A case is the reference page's whole toolbar, with one of its buttons —
//! the case's target — in the case's appearance and state. The pointer and
//! the keyboard are put on the target, not on the toolbar's middle: it is
//! hovered or pressed where it is, and focused the way a user reaches it,
//! Tab into the toolbar and the arrow keys along it.

use fluent_gallery::case::{Case, State};
use fluent_gallery::pages::Page;
use fluent_gallery::pages::toolbar::{
    Story, Target as Control, find, find_story, part, story_part,
};
use fluent_snapshot::reference::Reference;
use fluent_snapshot::{Interaction, PixelRect, Rect, Side, Target, View, edge_run, ink_peak};
use gpui_fluent_ui::Axis;
use gpui_fluent_ui::component::toolbar::part as button_part;
use gpui_fluent_ui::theme::FluentAppearance;
use image::Rgba;

use crate::checks::{
    BoxModel, CaseResult, Expected, Fit, Placing, Recorder, Subject, TEXT_COLOR_TOLERANCE,
    check_fill, check_ink_box, check_ink_color, check_outside, check_part_box, check_radii,
    check_strokes_at, check_strokes_on, css_color, pixels, rgb, tolerance_for,
};
use crate::suite::{self, Worker};

/// The reference's parts, each with the element id the page gives it.
const PARTS: &[(&str, &str)] = &[
    ("group", part::GROUP),
    ("save", part::SAVE),
    ("bold", part::BOLD),
    ("divider", part::DIVIDER),
    ("radioGroup", part::RADIO_GROUP),
    ("left", part::LEFT),
    ("center", part::CENTER),
];

/// One toolbar case: the toolbar with its target in the state its case
/// names, checked whole.
pub fn case(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
) -> CaseResult {
    if let Some(story) = find_story(case) {
        return story_case(worker, page, case, theme, story);
    }
    let Some(spec) = find(case) else {
        let mut rec = crate::checks::Recorder::new(case.name());
        rec.fail("specimen", "a toolbar case", "not one of the page's");
        return rec.finish();
    };
    let target = spec.target.id();
    let capture = worker.session(
        suite::spec(theme, case).interaction(Interaction::Rest),
        page,
        case,
        |session| {
            match spec.state {
                State::Hover => session.hover(&Target::element(target))?,
                State::Pressed => session.press(&Target::element(target))?,
                State::Focus => {
                    // Tab enters the toolbar at its first item, Save; the
                    // arrow keys walk along it to the target.
                    session.tab()?;
                    let key = match spec.axis {
                        Axis::Horizontal => "right",
                        Axis::Vertical => "down",
                    };
                    let steps = match spec.target {
                        Control::Button => 0,
                        Control::Toggle { .. } => 1,
                        Control::Radio { .. } => 3,
                    };
                    for _ in 0..steps {
                        session.key(key)?;
                    }
                }
                State::Rest | State::Disabled | State::Readonly => {}
            }
            session.capture()
        },
    );
    // Every button has a glyph under the one id, so the target's is found
    // within the target.
    let glyphs: Vec<Option<Rect>> = PARTS
        .iter()
        .map(|(_, id)| {
            capture
                .as_ref()
                .ok()
                .and_then(|capture| capture.element_within(*id, button_part::ICON))
        })
        .collect();
    let axis = spec.axis;
    let target_control = spec.target;
    suite::checked(case, theme, capture, |rec, subject, expected, reference| {
        check(
            rec,
            subject,
            expected,
            reference,
            axis,
            target_control,
            &glyphs,
        )
    })
}

/// Checks one toolbar against the reference's record of it.
fn check(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
    axis: Axis,
    control: Control,
    glyphs: &[Option<Rect>],
) {
    let view = &subject.view;
    rec.px("width", expected.size.0, subject.width);
    rec.px("height", expected.size.1, subject.height);

    // Where every item is. The items are centred across the bar, and a
    // label centres Save's glyph along it.
    let mut boxes = Vec::new();
    for (name, id) in PARTS {
        let found = check_part_box(rec, subject, expected, name, id, Fit::EXACT);
        boxes.push((*name, found));
    }
    let save = boxes
        .iter()
        .find(|(name, _)| *name == "save")
        .and_then(|(_, found)| found.clone());
    let save_glyph = glyphs[1];
    if let Some(record) = expected.part_record("icon") {
        match (save_glyph, &save, record.position) {
            (Some(glyph), Some((save_box, _)), Some((x, y))) => {
                rec.px_placed("icon.x", x, glyph.x, Placing::ByText);
                rec.px("icon.y", y, glyph.y);
                rec.px("icon.width", record.size.0, glyph.width);
                rec.px("icon.height", record.size.1, glyph.height);
                let fill = view
                    .pixel(
                        (save_box.x + 3.).round() as i64,
                        (save_box.y + 3.).round() as i64,
                    )
                    .unwrap_or(subject.ground);
                check_ink_color(
                    rec,
                    view,
                    "icon.color",
                    pixels(glyph),
                    fill,
                    css_color(&record.style, "color"),
                    TEXT_COLOR_TOLERANCE,
                );
            }
            _ => rec.fail("icon", "Save's glyph", "not in the capture"),
        }
    }

    // The divider's line, across the bar at the middle of its box.
    if let (Some((_, Some((divider, _)))), Some(line)) = (
        boxes.iter().find(|(name, _)| *name == "divider"),
        expected.part("dividerLine"),
    ) {
        let (at, side) = match axis {
            Axis::Horizontal => (
                (
                    divider.x + divider.width / 2.,
                    divider.y + divider.height / 2.,
                ),
                "borderRightColor",
            ),
            Axis::Vertical => (
                (
                    divider.x + divider.width / 2.,
                    divider.y + divider.height / 2.,
                ),
                "borderTopColor",
            ),
        };
        let color = css_color(&line.1, side);
        rec.color(
            "dividerLine.color",
            color,
            view.pixel(at.0.floor() as i64, at.1.floor() as i64),
            tolerance_for(color),
        );
    }

    // The target: what it paints, its glyph, and Save's label.
    let (name, index) = match control {
        Control::Button => ("save", 1),
        Control::Toggle { .. } => ("bold", 2),
        Control::Radio { .. } => ("center", 6),
    };
    let Some((_, Some((rect, record)))) = boxes.iter().find(|(part, _)| *part == name) else {
        return;
    };
    let model = BoxModel::from_style(&record.style, pixels(*rect), subject.ground);
    let prefix = format!("{name}.");
    let fill = check_fill(rec, view, &model, &format!("{name}.backgroundColor"));
    // The left and right sides are read a third of the way down and not
    // through the middle. The stories' 24px drawings fill the 20px slot
    // further than the 20px ones did: the middle line of the centre-align
    // glyph, on a small button's middle row, starts 1.67px inside the slot,
    // which is a pixel from the focus ring, in Fluent's capture as in ours.
    // A third of the way down is on the straight run and between the
    // glyph's lines.
    check_strokes_on(rec, view, &model, fill, &prefix, &[Side::Top, Side::Bottom]);
    for side in [Side::Left, Side::Right] {
        check_strokes_at(
            rec,
            view,
            &model,
            fill,
            &prefix,
            side,
            model.rect.height / 3,
        );
    }
    check_radii(rec, view, &model, &prefix);
    // The items touch, so what is around a button is its neighbours. Only
    // what a button paints outside itself is checked there: the outline a
    // focused one has in high contrast, and the shadow of a focused primary.
    match model.outline {
        Some(outline) => check_outline(rec, view, &model, outline, &prefix),
        None if model.shadow => check_outside(rec, view, &model, &prefix),
        None => {}
    }

    // A point of the fill inside the focus rings, which reach 3px in, and
    // clear of the glyph, which starts further in.
    let ground_at = (rect.x.round() as i64 + 4, rect.y.round() as i64 + 4);
    if let Some(glyph) = glyphs[index] {
        // Inset clear of the focus rings, which reach into a small button's
        // glyph box; the glyphs' ink is further in.
        let region = pixels(glyph);
        let region = PixelRect::new(
            region.x + 2,
            region.y + 2,
            region.width - 4,
            region.height - 4,
        );
        glyph_color(rec, view, reference, name, region, ground_at);
    } else {
        rec.fail(&format!("{name}.glyph"), "a glyph", "not in the capture");
    }
    if control == Control::Button
        && let Some(glyph) = save_glyph
    {
        // The label runs from past the glyph to the padding.
        let left = glyph.right().round() as i64 + 2;
        let right = (rect.right().round() as i64) - 4;
        let region = PixelRect::new(
            left,
            rect.y.round() as i64 + 4,
            right - left,
            rect.height.round() as i64 - 8,
        );
        check_ink_color(
            rec,
            view,
            "save.color",
            region,
            fill,
            css_color(&record.style, "color"),
            TEXT_COLOR_TOLERANCE,
        );
        check_ink_box(rec, view, reference, "save.label.ink", region, ground_at);
    }
}

/// Checks a focused button's outline: its width of pixels just outside the
/// box, across the middle of each side, in its colour. What lies past it is
/// the neighbouring item, so unlike [`check_outside`] nothing is asked of
/// that.
pub fn check_outline(
    rec: &mut Recorder,
    view: &View<'_>,
    model: &BoxModel,
    (width, color): (i64, Rgba<u8>),
    prefix: &str,
) {
    let mut actual = format!("{width}px {}", rgb(color));
    for side in Side::ALL {
        let along = match side {
            Side::Top | Side::Bottom => model.rect.width / 2,
            Side::Left | Side::Right => model.rect.height / 2,
        };
        let pixels = edge_run(view, model.rect, side, along, -width, 0);
        if let Some(found) = pixels
            .iter()
            .find(|found| found.is_none_or(|found| found != color))
        {
            actual = format!(
                "{} on the {} side",
                found.map_or_else(|| "nothing".to_string(), rgb),
                side.css().to_lowercase()
            );
            break;
        }
    }
    rec.text(
        &format!("{prefix}outline"),
        format!("{width}px {}", rgb(color)),
        actual,
    );
}

/// A glyph's colour and ink, against the reference PNG's: the manifest does
/// not record the colour of a toolbar button's glyph, which is not its
/// label's.
fn glyph_color(
    rec: &mut Recorder,
    view: &View<'_>,
    reference: Option<&Reference>,
    name: &str,
    region: PixelRect,
    ground_at: (i64, i64),
) {
    let property = format!("{name}.glyph.color");
    let Some(reference) = reference else {
        rec.png_skipped(&property);
        return;
    };
    let read = |view: &View<'_>| {
        let ground = view.pixel(ground_at.0, ground_at.1)?;
        ink_peak(view, region, ground)
    };
    rec.png_color(
        &property,
        read(&reference.view()),
        read(view),
        TEXT_COLOR_TOLERANCE,
    );
    check_ink_box(
        rec,
        view,
        Some(reference),
        &format!("{name}.glyph.ink"),
        region,
        ground_at,
    );
}

/// One of the stories' toolbars: the vertical buttons with the state on
/// Decrease, or the far group at rest.
fn story_case(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
    story: Story,
) -> CaseResult {
    let capture = worker.session(
        suite::spec(theme, case).interaction(Interaction::Rest),
        page,
        case,
        |session| {
            let decrease = Target::element(story_part::DECREASE);
            match story.state() {
                State::Hover => session.hover(&decrease)?,
                State::Pressed => session.press(&decrease)?,
                State::Focus => {
                    // Tab enters at Increase; Right walks on to Decrease.
                    session.tab()?;
                    session.key("right")?;
                }
                State::Rest | State::Disabled | State::Readonly => {}
            }
            session.capture()
        },
    );
    let glyph = capture
        .as_ref()
        .ok()
        .and_then(|capture| capture.element_within(story_part::DECREASE, button_part::ICON));
    suite::checked(case, theme, capture, |rec, subject, expected, reference| {
        rec.px("width", expected.size.0, subject.width);
        rec.px("height", expected.size.1, subject.height);
        match story {
            Story::Vertical { .. } => check_vertical(rec, subject, expected, reference, glyph),
            Story::FarGroup { .. } => check_far_group(rec, subject, expected),
        }
    })
}

/// Checks the vertical buttons: where each is, Decrease's paint, its 24px
/// glyph on the 20px slot, and its label under the glyph.
fn check_vertical(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
    glyph: Option<Rect>,
) {
    let view = &subject.view;
    // The buttons are as wide as their 96px minimum, past their labels.
    check_part_box(
        rec,
        subject,
        expected,
        "increase",
        story_part::INCREASE,
        Fit::EXACT,
    );
    check_part_box(
        rec,
        subject,
        expected,
        "reset",
        story_part::RESET,
        Fit::EXACT,
    );
    let Some((rect, record)) = check_part_box(
        rec,
        subject,
        expected,
        "decrease",
        story_part::DECREASE,
        Fit::EXACT,
    ) else {
        return;
    };
    let Some(glyph) = glyph else {
        rec.fail("icon", "Decrease's glyph", "not in the capture");
        return;
    };
    if let Some(icon) = expected.part_record("icon") {
        if let Some((x, y)) = icon.position {
            rec.px("icon.x", x, glyph.x);
            rec.px("icon.y", y, glyph.y);
        }
        rec.px("icon.width", icon.size.0, glyph.width);
        rec.px("icon.height", icon.size.1, glyph.height);
    }

    let model = BoxModel::from_style(&record.style, pixels(rect), subject.ground);
    let fill = check_fill(rec, view, &model, "decrease.backgroundColor");
    // Read clear of the glyph, which is centred near the top, and the
    // label under it.
    check_strokes_on(
        rec,
        view,
        &model,
        fill,
        "decrease.",
        &[Side::Left, Side::Right],
    );
    for side in [Side::Top, Side::Bottom] {
        check_strokes_at(
            rec,
            view,
            &model,
            fill,
            "decrease.",
            side,
            model.rect.width / 6,
        );
    }
    check_radii(rec, view, &model, "decrease.");
    match model.outline {
        Some(outline) => check_outline(rec, view, &model, outline, "decrease."),
        None if model.shadow => check_outside(rec, view, &model, "decrease."),
        None => {}
    }

    // The glyph, in its 20px slot: the 24px the slot's font size makes a
    // 1em drawing is shrunk back to the slot's width in the browser.
    let ground_at = (rect.x.round() as i64 + 4, rect.y.round() as i64 + 4);
    let slot = pixels(glyph);
    glyph_color(rec, view, reference, "decrease", slot, ground_at);

    // The label, in the line under the glyph's slot and inside the
    // padding and the focus rings.
    let top = slot.bottom() + 2;
    let region = PixelRect::new(
        rect.x.round() as i64 + 4,
        top,
        rect.width.round() as i64 - 8,
        rect.bottom().round() as i64 - 4 - top,
    );
    check_ink_color(
        rec,
        view,
        "decrease.color",
        region,
        fill,
        css_color(&record.style, "color"),
        TEXT_COLOR_TOLERANCE,
    );
    check_ink_box(
        rec,
        view,
        reference,
        "decrease.label.ink",
        region,
        ground_at,
    );
}

/// Checks the far group: the two groups at the toolbar's two ends, the
/// divider in the first, and the far group's first and last buttons.
fn check_far_group(rec: &mut Recorder, subject: &Subject<'_>, expected: &Expected) {
    for (name, id) in [
        ("startGroup", story_part::START_GROUP),
        ("divider", part::DIVIDER),
        ("farGroup", story_part::FAR_GROUP),
        ("farFirst", story_part::FAR_FIRST),
        ("farLast", story_part::FAR_LAST),
    ] {
        check_part_box(rec, subject, expected, name, id, Fit::EXACT);
    }
    if let (Some(divider), Some(line)) = (subject.part(part::DIVIDER), expected.part("dividerLine"))
    {
        let color = css_color(&line.1, "borderRightColor");
        rec.color(
            "dividerLine.color",
            color,
            subject.view.pixel(
                (divider.x + divider.width / 2.).floor() as i64,
                (divider.y + divider.height / 2.).floor() as i64,
            ),
            tolerance_for(color),
        );
    }
}
