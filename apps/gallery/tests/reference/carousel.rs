//! Carousel cases.
//!
//! A whole carousel is checked part by part: the box of the viewport, the
//! slider, the cards, the picture, the navigation and each of its controls,
//! each where the reference has it; and what it paints, against the
//! reference PNG wherever the reference is one colour round a pixel, so
//! that the pills, the dots, the buttons' glyphs and the flat parts of the
//! picture are compared and the edges each renderer antialiases its own way
//! are not.
//!
//! A control alone (a dot, an image dot, a button, the autoplay toggle) is
//! the case element inside a navigation or a small carousel of its own. The
//! pointer or the keyboard is put on it, it is captured alone, and checked
//! the same way: its box, its parts, and its pixels where the reference is
//! flat. A button is also checked as a CSS box: its fill, strokes and
//! corners.

use fluent_gallery::case::{Case, State};
use fluent_gallery::pages::Page;
use fluent_gallery::pages::carousel::{Control, control};
use fluent_snapshot::reference::Reference;
use fluent_snapshot::{Capture, Interaction, PixelRect, Rect, Target, View};
use gpui_fluent_ui::component::button::part as button_part;
use gpui_fluent_ui::component::carousel::part;
use gpui_fluent_ui::theme::FluentAppearance;

use crate::checks::{
    BoxModel, CaseResult, Expected, Placing, Recorder, Subject, check_fill, check_radii,
    check_strokes, distance, rgb,
};
use crate::suite::{self, Worker};

/// How far a pixel may be from the reference's, in levels per channel,
/// where the reference is one colour all round it: rounding, and a
/// translucent pill composed over the page in another order.
const FLAT_TOLERANCE: u8 = 2;

/// The most cards and dots a case has: the Default story's six.
const MOST: usize = 6;

/// One Carousel case.
pub fn case(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
) -> CaseResult {
    let name = case.name().to_string();
    let kind = name.split('/').nth(1).unwrap_or_default().to_string();
    let state = case.state();
    let selected = name.contains("/selected");
    let id = case.element_id();
    // What the input is put on and what is captured.
    let (target, keys): (Option<Target>, &[&'static str]) = match kind.as_str() {
        // The selected dot is the first, the unselected one the second.
        // The tablist's tab stop is the selected dot, and Right moves focus
        // to the other.
        "dot" | "image-dot" if selected => (Some(Target::within(id.clone(), part::dot(1))), &[]),
        "dot" | "image-dot" => (Some(Target::within(id.clone(), part::dot(2))), &["right"]),
        "button" | "autoplay" => match control(case) {
            // Prev is the first stop; next comes after it and the dots.
            Some(Control::Prev) => (Some(Target::within(id.clone(), part::PREV)), &[]),
            Some(Control::Next) => (
                Some(Target::within(id.clone(), part::NEXT)),
                &["tab", "tab"],
            ),
            Some(Control::Autoplay { .. }) => {
                (Some(Target::within(id.clone(), part::AUTOPLAY)), &[])
            }
            None => (None, &[]),
        },
        "nav" => (None, &[]),
        _ => (Some(Target::element(id.clone())), &[]),
    };
    let control_case = matches!(kind.as_str(), "dot" | "image-dot" | "button" | "autoplay");
    let captured = worker.session(
        // A whole carousel and its padding are taller than the default
        // window.
        suite::spec(theme, case)
            .interaction(Interaction::Rest)
            .viewport(720., 520.),
        page,
        case,
        |session| {
            if control_case && let Some(target) = &target {
                match state {
                    State::Hover => session.hover(target)?,
                    State::Pressed => session.press(target)?,
                    State::Focus => {
                        session.tab()?;
                        for key in keys {
                            session.key(key)?;
                        }
                    }
                    State::Rest | State::Disabled | State::Readonly => {}
                }
            }
            match &target {
                Some(target) => session.capture_of(target),
                None => session.capture(),
            }
        },
    );
    let kept = captured.as_ref().ok().cloned();
    suite::checked(
        case,
        theme,
        captured,
        |rec, subject, expected, reference| {
            rec.px("width", expected.size.0, subject.width);
            rec.px("height", expected.size.1, subject.height);
            let Some(capture) = &kept else {
                return;
            };
            match kind.as_str() {
                "dot" => {}
                "image-dot" => {
                    check_image_dot(rec, capture, expected, if selected { 1 } else { 2 })
                }
                "button" | "autoplay" => {
                    let button = match control(case) {
                        Some(Control::Prev) => part::PREV,
                        Some(Control::Next) => part::NEXT,
                        _ => part::AUTOPLAY,
                    };
                    check_button(rec, subject, capture, expected, &kind, button)
                }
                _ => check_parts(rec, capture, expected),
            }
            let rect = match kind.as_str() {
                // The browser's own button face shows through the image dot's
                // transparent border round the picture; it is Chromium's, not
                // Fluent's, and is not compared.
                "image-dot" => subject.rect().inset(2),
                _ => subject.rect(),
            };
            check_flat(rec, &subject.view, reference, rect);
        },
    )
}

/// The manifest's name for each part of a whole carousel, with the id it is
/// observed under and, for a button's glyph, the button it is inside.
fn parts() -> Vec<(String, Option<&'static str>, gpui_fluent_ui::ElementId)> {
    let mut all: Vec<(String, Option<&'static str>, gpui_fluent_ui::ElementId)> = vec![
        ("viewport".into(), None, part::VIEWPORT.into()),
        ("slider".into(), None, part::SLIDER.into()),
        ("navContainer".into(), None, part::NAV_CONTAINER.into()),
        ("nav".into(), None, part::NAV.into()),
        ("autoplay".into(), None, part::AUTOPLAY.into()),
        ("prev".into(), None, part::PREV.into()),
        ("next".into(), None, part::NEXT.into()),
        (
            "autoplayIcon".into(),
            Some(part::AUTOPLAY),
            button_part::ICON.into(),
        ),
        (
            "prevIcon".into(),
            Some(part::PREV),
            button_part::ICON.into(),
        ),
        (
            "nextIcon".into(),
            Some(part::NEXT),
            button_part::ICON.into(),
        ),
        ("picture1".into(), None, "picture1".into()),
    ];
    for index in 1..=MOST {
        all.push((format!("card{index}"), None, part::card(index)));
        all.push((format!("dot{index}"), None, part::dot(index)));
        all.push((format!("thumb{index}"), None, part::thumbnail(index)));
    }
    all
}

/// Checks the box of every part the reference records, and that there is no
/// part it does not.
fn check_parts(rec: &mut Recorder, capture: &Capture, expected: &Expected) {
    for (name, scope, id) in parts() {
        let found = match scope {
            Some(scope) => capture.element_within(scope, id),
            None => capture.element(id),
        };
        check_box(rec, expected, &name, found);
    }
}

/// Checks a part's box against `parts.<name>.box`; or that there is no such
/// part where the reference has none.
fn check_box(rec: &mut Recorder, expected: &Expected, name: &str, found: Option<Rect>) {
    match (expected.part_record(name), found) {
        (Some(record), Some(found)) => {
            if let Some((x, y)) = record.position {
                // The buttons, the toggle and their glyphs are centred down
                // the container, which the browser may put on half a pixel.
                let down = if ["prev", "next", "autoplay"]
                    .iter()
                    .any(|control| name.starts_with(control))
                {
                    Placing::Centred
                } else {
                    Placing::Exact
                };
                rec.px(&format!("{name}.x"), x, found.x);
                rec.px_placed(&format!("{name}.y"), y, found.y, down);
            }
            rec.px(&format!("{name}.width"), record.size.0, found.width);
            rec.px(&format!("{name}.height"), record.size.1, found.height);
        }
        (Some(_), None) => rec.fail(name, "a part of the carousel", "none"),
        // The reference marks the first card and its picture only, in most
        // cases: the others are there, unmeasured.
        (None, Some(_)) if name.starts_with("card") || name.starts_with("picture") => {}
        (None, Some(found)) => rec.fail(
            name,
            "no such part",
            format!("one at {}, {}", found.x, found.y),
        ),
        (None, None) => {}
    }
}

/// Checks an image dot's picture: where it is and how large.
fn check_image_dot(rec: &mut Recorder, capture: &Capture, expected: &Expected, dot: usize) {
    check_box(
        rec,
        expected,
        "image",
        capture.element(part::thumbnail(dot)),
    );
}

/// Checks a button or the autoplay toggle: its glyph's box, and its fill,
/// strokes and corners as a CSS box on the page.
fn check_button(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    capture: &Capture,
    expected: &Expected,
    kind: &str,
    button: &'static str,
) {
    let glyph = match kind {
        "autoplay" => "autoplayIcon",
        _ if expected.part_record("prevIcon").is_some() => "prevIcon",
        _ => "nextIcon",
    };
    check_box(
        rec,
        expected,
        glyph,
        capture.element_within(button, button_part::ICON),
    );
    let model = BoxModel::from_style(&expected.style, subject.rect(), subject.ground);
    let fill = check_fill(rec, &subject.view, &model, "backgroundColor");
    check_strokes(rec, &subject.view, &model, fill, "");
    check_radii(rec, &subject.view, &model, "");
}

/// Compares the pixels of `rect` with the reference PNG wherever the
/// reference is one colour all round a pixel, reported as `flat`.
fn check_flat(rec: &mut Recorder, view: &View<'_>, reference: Option<&Reference>, rect: PixelRect) {
    let Some(reference) = reference else {
        rec.png_skipped("flat");
        return;
    };
    let theirs = reference.view();
    let mut count = 0usize;
    let mut wrong = 0usize;
    let mut worst = 0u8;
    let mut first = None;
    for y in rect.y..rect.bottom() {
        for x in rect.x..rect.right() {
            let Some(wanted) = theirs.pixel(x, y) else {
                continue;
            };
            if !is_flat(&theirs, x, y) {
                continue;
            }
            count += 1;
            let found = view.pixel(x, y);
            let off = found.map_or(u8::MAX, |found| distance(found, wanted));
            worst = worst.max(off);
            if off > FLAT_TOLERANCE {
                wrong += 1;
                first.get_or_insert((x, y, wanted, found));
            }
        }
    }
    let expected = format!("{count} pixels as the reference has them, ±{FLAT_TOLERANCE}");
    let actual = match first {
        None if count == 0 => "no flat pixel in the reference".to_string(),
        None => expected.clone(),
        Some((x, y, wanted, found)) => format!(
            "{wrong} differ, at most by {worst}, the first at ({x}, {y}): {} where the reference has {}",
            found.map_or_else(|| "nothing".to_string(), rgb),
            rgb(wanted)
        ),
    };
    rec.text("flat", expected, actual);
}

/// Whether the pixel at `(x, y)` of `view` and the eight round it are one
/// colour.
fn is_flat(view: &View<'_>, x: i64, y: i64) -> bool {
    let Some(centre) = view.pixel(x, y) else {
        return false;
    };
    (-1..=1).all(|dy| (-1..=1).all(|dx| view.pixel(x + dx, y + dy) == Some(centre)))
}
