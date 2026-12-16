//! SplitButton cases: two joined buttons, each checked as the reference
//! records it, and the line between them as the primary half's right border.

use fluent_gallery::case::Case;
use fluent_gallery::pages::Page;
use fluent_snapshot::reference::Reference;
use fluent_snapshot::reference::{Part, Style};
use fluent_snapshot::{Corner, Interaction, PixelRect, Rect, Side, Target};
use gpui_fluent_ui::component::button::part as button;
use gpui_fluent_ui::component::splitbutton::part;
use gpui_fluent_ui::theme::FluentAppearance;
use image::Rgba;

use crate::checks::{
    BoxModel, CaseResult, Expected, Fit, Placing, Recorder, Subject, TEXT_COLOR_TOLERANCE,
    check_fill, check_hairline_color, check_ink_box, check_ink_color, check_outside_at,
    check_part_box, check_radii_on, check_strokes_at, css_color, length, pixels,
};
use crate::suite::{self, Worker};

/// What a case does to the specimen before the capture: nothing, or the
/// pointer or the keyboard on one half.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Input {
    None,
    Hover(&'static str),
    Press(&'static str),
    /// Tab this many times: once to the primary half, twice to the menu half.
    Tab(usize),
}

impl Input {
    /// The input a case's last segment names.
    fn of(name: &str) -> Self {
        match name.rsplit('/').next() {
            Some("hover-primary") => Self::Hover(part::PRIMARY_ACTION),
            Some("pressed-primary") => Self::Press(part::PRIMARY_ACTION),
            Some("focus-primary") => Self::Tab(1),
            Some("hover-menu") => Self::Hover(part::MENU_BUTTON),
            Some("pressed-menu") => Self::Press(part::MENU_BUTTON),
            Some("focus-menu") => Self::Tab(2),
            _ => Self::None,
        }
    }
}

/// One split button case.
///
/// Fluent's states are a half's: the reference forces `:hover` or `:active`
/// on the control and on the half the case names, and focus on that half.
/// The case opens a session and does the same with the pointer or the
/// keyboard: the pointer on the half, held down for a press, or Tab until
/// the half has focus.
pub fn case(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
) -> CaseResult {
    let name = case.name().clone();
    let has_label = !name.starts_with("splitbutton/icon-only/");
    let input = Input::of(&name);
    let spec = suite::spec(theme, case).interaction(Interaction::Rest);
    let capture = worker.session(spec, page, case, |session| {
        match input {
            Input::None => {}
            Input::Hover(id) => session.hover(&Target::element(id))?,
            Input::Press(id) => session.press(&Target::element(id))?,
            Input::Tab(times) => {
                for _ in 0..times {
                    session.tab()?;
                }
            }
        }
        session.capture()
    });
    suite::checked(case, theme, capture, |rec, subject, expected, reference| {
        check(rec, subject, expected, reference, has_label)
    })
}

/// Checks one split button against the reference's record of it.
fn check(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
    has_label: bool,
) {
    // The control is as wide as its halves, and the primary half is as wide
    // as its label.
    let text_sized = has_label && !expected.name().contains("/long-text/");
    if text_sized {
        rec.px_text("width", expected.size.0, subject.width);
    } else {
        rec.px("width", expected.size.0, subject.width);
    }
    rec.px("height", expected.size.1, subject.height);

    let primary_fit = if text_sized { Fit::TEXT } else { Fit::EXACT };
    // The menu half follows the primary half, so its place carries the
    // label's fraction.
    let menu_fit = Fit::EXACT.x(if text_sized {
        Placing::ByText
    } else {
        Placing::Exact
    });
    let primary = check_part_box(
        rec,
        subject,
        expected,
        "primaryActionButton",
        part::PRIMARY_ACTION,
        primary_fit,
    );
    let menu = check_part_box(
        rec,
        subject,
        expected,
        "menuButton",
        part::MENU_BUTTON,
        menu_fit,
    );
    let model = |found: &Option<(Rect, Part)>| {
        found.as_ref().map(|(rect, record)| {
            BoxModel::from_style(&record.style, pixels(*rect), subject.ground)
        })
    };
    let (primary_model, menu_model) = (model(&primary), model(&menu));
    // Whether a half paints past its edge, over the other half: a focused
    // half's outline, in high contrast, and a focused primary half's
    // shadow. There the other half's side is the reference's blend of both,
    // which its own record does not describe.
    let paints_over = |model: &Option<BoxModel>| {
        model
            .as_ref()
            .is_some_and(|model| model.outline.is_some() || model.shadow)
    };

    if let (Some((rect, record)), Some(model)) = (&primary, &primary_model) {
        let mut sides = vec![Side::Top, Side::Bottom, Side::Left];
        if !paints_over(&menu_model) {
            sides.push(Side::Right);
        }
        let fill = half(
            rec,
            subject,
            "primaryActionButton",
            model,
            &sides,
            &[Side::Top, Side::Bottom, Side::Left],
            &[Corner::TopLeft, Corner::BottomLeft],
        );
        primary_content(
            rec,
            subject,
            expected,
            reference,
            *rect,
            fill,
            &record.style,
        );
    }
    if let (Some((rect, _)), Some(model)) = (&menu, &menu_model) {
        let mut sides = vec![Side::Top, Side::Right, Side::Bottom];
        if !paints_over(&primary_model) {
            sides.push(Side::Left);
        }
        half(
            rec,
            subject,
            "menuButton",
            model,
            &sides,
            &[Side::Top, Side::Right, Side::Bottom],
            &[Corner::TopRight, Corner::BottomRight],
        );
        menu_content(rec, subject, expected, reference, *rect, has_label);
    }
}

/// Checks one half's paint, its focus outline included, and returns the
/// fill found in it.
///
/// Where the halves meet, the pixels past the edge are the other half's: a
/// half's outline there and its corners on that side are not its own to
/// read, so only the `outer` sides and `corners` are checked for them, and
/// the strokes of the `sides` the other half paints nothing over.
fn half(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    name: &str,
    model: &BoxModel,
    sides: &[Side],
    outer: &[Side],
    corners: &[Corner],
) -> Rgba<u8> {
    let view = &subject.view;
    let prefix = format!("{name}.");
    let fill = check_fill(rec, view, model, &format!("{name}.backgroundColor"));
    for side in sides.iter().copied() {
        check_strokes_at(
            rec,
            view,
            model,
            fill,
            &prefix,
            side,
            straight_middle(model, side),
        );
    }
    check_radii_on(rec, view, model, &prefix, corners);
    let reads: Vec<(Side, i64)> = outer
        .iter()
        .map(|side| (*side, straight_middle(model, *side)))
        .collect();
    check_outside_at(rec, view, model, &prefix, &reads);
    fill
}

/// Where along `side` its strokes are read: the middle of its straight run.
///
/// A half is square on the side where it meets the other half and round on
/// the other, so a circular menu half, narrower than its height, is round
/// through the middle of its top and bottom: their straight run is only the
/// part before its right corners begin.
fn straight_middle(model: &BoxModel, side: Side) -> i64 {
    let [top_left, top_right, bottom_right, bottom_left] = model.radii;
    let (first, second, length) = match side {
        Side::Top => (top_left, top_right, model.rect.width),
        Side::Bottom => (bottom_left, bottom_right, model.rect.width),
        Side::Left => (top_left, bottom_left, model.rect.height),
        Side::Right => (top_right, bottom_right, model.rect.height),
    };
    let length = length as f32;
    if first + second >= length {
        return (length / 2.) as i64;
    }
    ((first + length - second) / 2.) as i64
}

/// The primary half's glyph and label, as a button's are checked.
fn primary_content(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
    rect: Rect,
    fill: Rgba<u8>,
    style: &Style,
) {
    let view = &subject.view;
    // Where the fill is certain in both renderers: under the top strokes,
    // in the middle of the half.
    let ground_at = ((rect.x + rect.width / 2.).round() as i64, 4);

    let icon = expected.part_record("icon");
    let found_icon = subject.part(button::ICON);
    if icon.is_some() != found_icon.is_some() {
        let present = |present: bool| if present { "present" } else { "absent" };
        rec.text(
            "icon",
            present(icon.is_some()),
            present(found_icon.is_some()),
        );
    }
    let glyph = icon.as_ref().and_then(|_| {
        // A glyph after the label is placed by the label's width.
        let fit = match expected.name().contains("/icon-after/") {
            true => Fit::EXACT.x(Placing::ByText),
            false => Fit::EXACT,
        };
        check_part_box(rec, subject, expected, "icon", button::ICON, fit)
    });
    if let Some((glyph, record)) = &glyph {
        check_ink_color(
            rec,
            view,
            "icon.color",
            pixels(*glyph),
            fill,
            css_color(&record.style, "color"),
            TEXT_COLOR_TOLERANCE,
        );
        check_ink_box(rec, view, reference, "icon.ink", pixels(*glyph), ground_at);
    }

    let Some(label) = subject.part(button::LABEL) else {
        if expected.name().contains("/long-text/") {
            rec.fail("label", "a wrapped label", "none");
        }
        return;
    };
    if expected.name().contains("/long-text/") {
        let top = length(style, "borderTopWidth") + length(style, "paddingTop");
        let bottom = length(style, "borderBottomWidth") + length(style, "paddingBottom");
        rec.px("label.height", rect.height - top - bottom, label.height);
    }
    check_ink_color(
        rec,
        view,
        "color",
        pixels(label),
        fill,
        css_color(style, "color"),
        TEXT_COLOR_TOLERANCE,
    );
    // Wide enough to hold the label wherever either renderer put it, and
    // clear of the strokes and the glyph.
    let clear = 3;
    let left = match &glyph {
        Some((glyph, _)) if glyph.x < label.x => glyph.right().round() as i64 + 1,
        _ => (label.x.round() as i64 - clear).max(clear),
    };
    let right = match &glyph {
        Some((glyph, _)) if glyph.x > label.x => glyph.x.round() as i64 - 1,
        _ => (label.right().round() as i64 + clear).min(rect.right().round() as i64 - clear),
    };
    let top = (label.y.round() as i64).max(clear);
    let bottom = (label.bottom().round() as i64).min(rect.bottom().round() as i64 - clear);
    let region = PixelRect::new(left, top, right - left, bottom - top);
    check_ink_box(rec, view, reference, "label.ink", region, ground_at);
}

/// The menu half's chevron, or its own glyph, as a menu button's is checked.
fn menu_content(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
    rect: Rect,
    has_label: bool,
) {
    let fit = Fit::EXACT.x(if has_label {
        Placing::ByText
    } else {
        Placing::Exact
    });
    check_part_box(rec, subject, expected, "menuIcon", button::MENU_ICON, fit);
    let Some((glyph, record)) = check_part_box(
        rec,
        subject,
        expected,
        "menuIconSvg",
        button::MENU_ICON_GLYPH,
        fit,
    ) else {
        return;
    };
    // Where the fill is certain in both renderers: just above the glyph, in
    // the middle of the half and clear of its strokes and focus rings.
    let ground_at = (
        (rect.x + rect.width / 2.).round() as i64,
        (glyph.y - 2.).round() as i64,
    );
    // A chevron is a one-pixel stroke, and the Icon story's filter glyph is
    // drawn in strokes as thin: no pixel of either is covered whole, so the
    // colour is the PNG's, read the same way in each image.
    check_hairline_color(
        rec,
        &subject.view,
        reference,
        "menuIconSvg.color",
        pixels(glyph),
        ground_at,
        css_color(&record.style, "color"),
    );
    check_ink_box(
        rec,
        &subject.view,
        reference,
        "menuIconSvg.ink",
        pixels(glyph),
        ground_at,
    );
}
