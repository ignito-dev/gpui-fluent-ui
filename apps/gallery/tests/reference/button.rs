//! Button cases, and the two buttons of the dialog.

use fluent_gallery::case::Case;
use fluent_gallery::pages::Page;
use fluent_snapshot::reference::Reference;
use fluent_snapshot::{PixelRect, Rect};
use gpui_fluent_ui::component::button::part;
use gpui_fluent_ui::theme::FluentAppearance;

use crate::checks::{
    BoxModel, CENTRING_TOLERANCE, CaseResult, Expected, Recorder, Stroke, Subject,
    TEXT_COLOR_TOLERANCE, check_fill, check_ink_box, check_ink_color, check_ink_weight,
    check_outside, check_radii, check_strokes, css_color, length, pixels,
};
use crate::suite::{self, Worker};

/// One button case: the specimen in the state its case names, checked whole.
pub fn case(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
) -> CaseResult {
    let has_label = !case.name().starts_with("button/icon-only/");
    let inner_outline = inner_outline_offset(case.name());
    suite::control(
        worker,
        page,
        case,
        theme,
        |rec, subject, expected, reference| {
            check_inner(rec, subject, expected, reference, has_label, inner_outline)
        },
    )
}

/// How far inside the box a selected primary toggle in the accessible style
/// sets its outline, when the case is one: `outline-offset` is not among
/// the properties the Phase 0 manifest records, so it is Fluent's own
/// (`useToggleButtonStyles`: `strokeWidthThicker`, 3px, below the box's
/// edge, and `strokeWidthThickest`, 4px, while focused).
fn inner_outline_offset(name: &str) -> Option<i64> {
    let accessible_primary = name.contains("accessible-primary-checked/");
    match accessible_primary {
        true if name.ends_with("/focus") => Some(4),
        true => Some(3),
        false => None,
    }
}

/// `model` with an outline drawn `offset` pixels inside its box instead of
/// outside it: the outline leaves the outside, and joins the strokes along
/// each side as the band that ends `offset` pixels in.
fn with_inner_outline(mut model: BoxModel, offset: i64) -> BoxModel {
    let Some((width, color)) = model.outline.take() else {
        return model;
    };
    for strokes in &mut model.strokes {
        // One colour a pixel from the edge inward, the fill past the strokes.
        let mut pixels: Vec<_> = strokes
            .iter()
            .flat_map(|(width, color)| std::iter::repeat_n(*color, *width as usize))
            .collect();
        let end = offset.max(pixels.len() as i64) as usize;
        pixels.resize(end, model.fill);
        for pixel in &mut pixels[(offset - width) as usize..offset as usize] {
            *pixel = color;
        }
        let mut runs: Vec<Stroke> = Vec::new();
        for pixel in pixels {
            match runs.last_mut() {
                Some((width, color)) if *color == pixel => *width += 1,
                _ => runs.push((1, pixel)),
            }
        }
        // The fill past the band is not a stroke.
        while runs.last().is_some_and(|(_, color)| *color == model.fill) {
            runs.pop();
        }
        *strokes = runs;
    }
    model
}

/// Checks one button against the reference's record of it.
///
/// `has_label` is whether the case is a button with a label, which the
/// manifest does not record: it has a part only for the icon.
pub fn check(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
    has_label: bool,
) {
    check_inner(rec, subject, expected, reference, has_label, None);
}

/// [`check`], for a button whose outline, if it has one, is drawn
/// `inner_outline` pixels inside its box rather than around it.
fn check_inner(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
    has_label: bool,
    inner_outline: Option<i64>,
) {
    let style = &expected.style;
    let view = &subject.view;
    let (width, height) = (subject.width, subject.height);

    // A button is as wide as its content and padding, and no narrower than
    // its minimum. Only when the content is the wider does text decide it.
    let wrapped = expected.name().contains("long-text/");
    let text_decides = has_label && !wrapped && expected.size.0 > length(style, "minWidth") + 0.5;
    if text_decides {
        rec.px_text("width", expected.size.0, width);
    } else {
        rec.px("width", expected.size.0, width);
    }
    rec.px("height", expected.size.1, height);

    let mut model = BoxModel::from_style(style, subject.rect(), subject.ground);
    if let Some(offset) = inner_outline {
        model = with_inner_outline(model, offset);
    }
    let fill = check_fill(rec, view, &model, "backgroundColor");
    check_strokes(rec, view, &model, fill, "");
    check_radii(rec, view, &model, "");
    check_outside(rec, view, &model, "");

    let icon = subject.part(part::ICON);
    let label = subject.part(part::LABEL);
    // A menu button's chevron is content after the label, which the
    // padding is measured to. Its own checks are the MenuButton module's.
    let chevron = subject.part(part::MENU_ICON);
    // A loading button's spinner, in the glyph's place.
    let spinner = subject.part(part::SPINNER).is_some();
    let icon_expected = expected.part("icon");
    let present = |part: Option<Rect>| if part.is_some() { "present" } else { "absent" };
    if icon.is_some() != icon_expected.is_some() {
        rec.text(
            "icon",
            if icon_expected.is_some() {
                "present"
            } else {
                "absent"
            },
            present(icon),
        );
    }
    if label.is_some() != has_label {
        rec.text(
            "label",
            if has_label { "present" } else { "absent" },
            present(label),
        );
    }
    let content = match (icon, label) {
        (Some(icon), Some(label)) => icon.union(&label),
        (Some(part), None) | (None, Some(part)) => part,
        (None, None) => return,
    };
    let content = chevron.map_or(content, |chevron| content.union(&chevron));

    let border = |side: &str| length(style, &format!("border{side}Width"));
    let padding = |side: &str| length(style, &format!("padding{side}"));

    // Horizontally the content is centred in whatever the padding leaves.
    // When text decides the width that is nothing, and the padding itself
    // can be read; otherwise the centring is what there is to check.
    if text_decides || wrapped || !has_label {
        rec.px("paddingLeft", padding("Left"), content.x - border("Left"));
        rec.px(
            "paddingRight",
            padding("Right"),
            width - content.right() - border("Right"),
        );
    } else {
        let offset = (content.x + content.width / 2.) - width / 2.;
        rec.px_within("contentOffset", 0., offset, CENTRING_TOLERANCE);
    }

    // Vertically each part is centred in the content box the padding leaves,
    // which is where CSS puts it even when the part is the taller.
    let content_top = border("Top") + padding("Top");
    let content_height = height - content_top - border("Bottom") - padding("Bottom");
    let top_of = |part_height: f32| content_top + (content_height - part_height) / 2.;

    // Where the fill is certain in both renderers: under the top strokes.
    let strokes_top: i64 = model.strokes[0].iter().map(|(width, _)| width).sum();
    let ground_at = (model.rect.width / 2, strokes_top + 2);

    if let (Some(icon), Some((icon_size, icon_style))) = (icon, icon_expected.as_ref()) {
        rec.px("icon.width", icon_size.0, icon.width);
        rec.px("icon.height", icon_size.1, icon.height);
        rec.px_within("icon.top", top_of(icon_size.1), icon.y, CENTRING_TOLERANCE);
        // The space between glyph and label is a margin on the glyph, on the
        // side the label is: the right of a glyph before it, the left of one
        // after it.
        if let Some(label) = label {
            if icon.x < label.x {
                rec.px(
                    "icon.marginRight",
                    length(icon_style, "marginRight"),
                    label.x - icon.right(),
                );
            } else {
                rec.px(
                    "icon.marginLeft",
                    length(icon_style, "marginLeft"),
                    icon.x - label.right(),
                );
            }
        }
        // A spinner paints in its own colours, and the Phase 0 capture
        // cancels every running animation before it takes a picture
        // (`reference/capture.mjs`, `animations: 'disabled'`), so the crop
        // holds Fluent's spinner with no animation applied: a face Spinner
        // never shows. Its frames are the spinner section's to check; here
        // its box is.
        if !spinner {
            check_ink_color(
                rec,
                view,
                "icon.color",
                pixels(icon),
                fill,
                css_color(icon_style, "color"),
                TEXT_COLOR_TOLERANCE,
            );
            check_ink_box(rec, view, reference, "icon.ink", pixels(icon), ground_at);
            // Which half of a bundled glyph shows: the filled one covers far
            // more of the same box than the regular one does.
            check_ink_weight(rec, view, reference, "icon.weight", pixels(icon), ground_at);
        }
    }

    if let Some(label) = label {
        let label_height = if wrapped {
            expected.size.1 - padding("Top") - padding("Bottom") - border("Top") - border("Bottom")
        } else {
            length(style, "lineHeight")
        };
        rec.px("label.height", label_height, label.height);
        rec.px_within(
            "label.top",
            top_of(label_height),
            label.y,
            CENTRING_TOLERANCE,
        );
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
        // clear of the strokes and the icon.
        let clear = 3;
        let left = match icon {
            Some(icon) => icon.right().round() as i64 + 1,
            None => (label.x.round() as i64 - clear).max(clear),
        };
        let right = (label.right().round() as i64 + clear).min(model.rect.width - clear);
        let top = (label.y.round() as i64).max(clear);
        let bottom = (label.bottom().round() as i64).min(model.rect.height - clear);
        let region = PixelRect::new(left, top, right - left, bottom - top);
        check_ink_box(rec, view, reference, "label.ink", region, ground_at);
    }
}
