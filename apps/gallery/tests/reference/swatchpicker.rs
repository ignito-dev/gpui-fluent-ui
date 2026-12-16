//! SwatchPicker cases.
//!
//! Most cases are one swatch alone on a picker, and the picker's box is the
//! swatch's. A swatch is a CSS box, and is checked as one: its size, its
//! fill, the border and the inset rings along each side, its corner radii,
//! and that nothing is painted outside it. What it shows over its colour is
//! checked against the reference PNG: where the disabled icon's and the
//! heart's ink is, how much of it there is, and its colour.
//!
//! What is not one colour is compared pixel by pixel with the reference
//! PNG: a gradient everywhere, to a level or two of rounding, and a picture
//! wherever the reference is flat, as the Image cases compare one.
//!
//! The Default, Size and Spacing cases are whole pickers: the box of every
//! swatch and every row, and what each swatch paints.

use fluent_gallery::case::Case;
use fluent_gallery::pages::Page;
use fluent_snapshot::reference::{Reference, Style};
use fluent_snapshot::{Capture, PixelRect, Rect, Side, View};
use gpui_fluent_ui::component::swatchpicker::part;
use gpui_fluent_ui::theme::FluentAppearance;
use image::Rgba;

use crate::checks::{
    BoxModel, CaseResult, Expected, Fit, Recorder, Subject, check_fill, check_ink_box,
    check_ink_weight, check_outside, check_part_box, check_radii, check_strokes, check_strokes_at,
    css_color, distance, length, over, pixels, rgb,
};
use crate::suite::{self, Worker};

/// The most swatches a picker of any case has: the Default story's eight,
/// and nine in a grid.
const MOST_SWATCHES: usize = 9;

/// How far from a corner a swatch with an icon is read, in pixels: past
/// its one-pixel border and clear of the icon and its shadow.
const CLEAR_OF_ICON: i64 = 2;

/// The case whose record gives the disabled icon's colour.
const DISABLED: &str = "swatchpicker/color/medium/disabled";

/// The most rows a grid has.
const MOST_ROWS: usize = 3;

/// How far a pixel of a gradient may be from the reference's, in levels per
/// channel. Both renderers interpolate the two stops in sRGB, each rounding
/// its own way.
const GRADIENT_TOLERANCE: u8 = 2;

/// How far a pixel of a picture may be from the reference's, in levels per
/// channel, where the reference is one colour all round it: rounding, as
/// for the Image cases.
const FLAT_TOLERANCE: u8 = 1;

/// How far the pixel of an icon nearest its colour may be from the
/// reference's nearest, in levels per channel. Where an icon's strokes are
/// a pixel wide or more, both renderers cover a pixel whole and reach the
/// colour; where they are thinner, the two antialias their own way.
const ICON_COLOR_TOLERANCE: u8 = 24;

/// One SwatchPicker case, in the state its name gives.
pub fn case(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
) -> CaseResult {
    let capture = worker.capture(suite::spec(theme, case), page, case);
    let kept = capture.as_ref().ok().cloned();
    let kind = case
        .name()
        .split('/')
        .nth(1)
        .unwrap_or_default()
        .to_string();
    suite::checked(case, theme, capture, |rec, subject, expected, reference| {
        rec.px("width", expected.size.0, subject.width);
        rec.px("height", expected.size.1, subject.height);
        match kind.as_str() {
            "default" | "row" | "grid" => {
                if let Some(capture) = &kept {
                    check_picker(rec, subject, capture, expected, reference);
                }
            }
            "image" => check_image(rec, subject, expected, reference),
            "empty" => check_empty(rec, subject, expected),
            _ => check_single(rec, subject, expected, reference),
        }
    })
}

/// Checks one swatch alone: its frame, and what it shows.
fn check_single(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
) {
    let rect = subject.rect();
    let style = &expected.style;
    if has_gradient(style) {
        check_gradient(rec, subject, rect, reference);
        return;
    }
    let icon = ["disabledIcon", "icon"]
        .iter()
        .any(|name| expected.part_record(name).is_some());
    let fill = check_swatch(rec, &subject.view, style, rect, subject.ground, "", icon);
    check_outside(
        rec,
        &subject.view,
        &BoxModel::from_style(style, rect, subject.ground),
        "",
    );
    for (name, id) in [("disabledIcon", part::DISABLED_ICON), ("icon", part::ICON)] {
        let wanted = expected.part_record(name);
        let found = subject.part(id);
        match (&wanted, found) {
            (Some(_), _) => {
                if let Some((found, record)) =
                    check_part_box(rec, subject, expected, name, id, Fit::EXACT)
                {
                    let color = if name == "icon" {
                        // The heart is given its colour by the story: red.
                        Rgba([255, 0, 0, 255])
                    } else {
                        css_color(&record.style, "color")
                    };
                    check_icon(rec, subject, reference, name, pixels(found), fill, color);
                }
            }
            (None, Some(found)) => rec.fail(
                name,
                "no such part",
                format!("one at {}, {}", found.x, found.y),
            ),
            (None, None) => {}
        }
    }
}

/// Whether a swatch's colour is a gradient, which CSS paints as an image.
fn has_gradient(style: &Style) -> bool {
    style
        .get("backgroundImage")
        .is_some_and(|value| value.starts_with("linear-gradient"))
}

/// Checks a swatch's frame at `rect`: its fill, the strokes along each
/// side, and its corner radii, reported under `prefix`. Returns the fill
/// found.
///
/// The fill and the strokes are read through the middle of each side, or,
/// on a swatch with an icon, two pixels from a corner. The icon is round,
/// and its shadow, a Gaussian of a pixel's deviation a pixel below it,
/// tints the swatch to within two pixels of the middle of each side at the
/// smallest size, in the reference as in the capture; the corners are clear
/// of it.
fn check_swatch(
    rec: &mut Recorder,
    view: &View<'_>,
    style: &Style,
    rect: PixelRect,
    ground: Rgba<u8>,
    prefix: &str,
    icon: bool,
) -> Rgba<u8> {
    let model = BoxModel::from_style(style, rect, ground);
    let fill = if icon {
        let depth = model.strokes[0].iter().map(|(width, _)| width).sum::<i64>() + 1;
        let found = view.pixel(rect.x + CLEAR_OF_ICON, rect.y + depth);
        rec.color(
            &format!("{prefix}backgroundColor"),
            model.fill,
            found,
            model.fill_tolerance,
        );
        found.unwrap_or(model.fill)
    } else {
        check_fill(rec, view, &model, &format!("{prefix}backgroundColor"))
    };
    if icon {
        for side in Side::ALL {
            check_strokes_at(rec, view, &model, fill, prefix, side, CLEAR_OF_ICON);
        }
    } else {
        check_strokes(rec, view, &model, fill, prefix);
    }
    check_radii(rec, view, &model, prefix);
    fill
}

/// Checks the icon a swatch shows at `region` on its colour `fill`: where
/// its ink is and how much of it, against the reference PNG, and its
/// colour, `color`.
///
/// Fluent's disabled icon has a black shadow, which on a light colour is
/// further from the colour than the icon is; so the icon's colour is read
/// as the pixel nearest it in each image, and the capture's must be as near
/// as the reference's.
fn check_icon(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    reference: Option<&Reference>,
    name: &str,
    region: PixelRect,
    fill: Rgba<u8>,
    color: Rgba<u8>,
) {
    // The icon's box takes in its shadow, a pixel below and as much again
    // of blur; the swatch's colour is read at its corner, past both.
    let whole = PixelRect::new(region.x, region.y, region.width, region.height + 2);
    check_ink_box(
        rec,
        &subject.view,
        reference,
        &format!("{name}.ink"),
        whole,
        (whole.x - 1, whole.y - 1),
    );
    check_ink_weight(
        rec,
        &subject.view,
        reference,
        &format!("{name}.inkWeight"),
        whole,
        (whole.x - 1, whole.y - 1),
    );
    let color = over(color, fill);
    let property = format!("{name}.color");
    let Some(reference) = reference else {
        rec.png_skipped(&property);
        return;
    };
    let theirs = nearest(&reference.view(), whole, color);
    let ours = nearest(&subject.view, whole, color);
    match theirs {
        Some(theirs) => rec.color(&property, theirs, ours, ICON_COLOR_TOLERANCE),
        None => rec.fail(&property, "an icon in the reference", "nothing"),
    }
}

/// The pixel of `region` nearest `color`.
fn nearest(view: &View<'_>, region: PixelRect, color: Rgba<u8>) -> Option<Rgba<u8>> {
    let mut best: Option<Rgba<u8>> = None;
    for y in region.y..region.bottom() {
        for x in region.x..region.right() {
            if let Some(pixel) = view.pixel(x, y)
                && best.is_none_or(|best| distance(pixel, color) < distance(best, color))
            {
                best = Some(pixel);
            }
        }
    }
    best
}

/// Checks a gradient swatch pixel for pixel against the reference PNG.
fn check_gradient(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    rect: PixelRect,
    reference: Option<&Reference>,
) {
    let Some(reference) = reference else {
        rec.png_skipped("gradient");
        return;
    };
    compare_pixels(
        rec,
        "gradient",
        &subject.view,
        &reference.view(),
        rect,
        GRADIENT_TOLERANCE,
        |_, _| true,
    );
}

/// Compares the pixels of `rect` that `compared` picks with the reference's,
/// each to within `tolerance`, reported as `property` with how many were
/// compared and, of a mismatch, the first pixel and how many there are.
fn compare_pixels(
    rec: &mut Recorder,
    property: &str,
    view: &View<'_>,
    reference: &View<'_>,
    rect: PixelRect,
    tolerance: u8,
    compared: impl Fn(i64, i64) -> bool,
) {
    let mut count = 0usize;
    let mut wrong = 0usize;
    let mut worst = 0u8;
    let mut first = None;
    for y in rect.y..rect.bottom() {
        for x in rect.x..rect.right() {
            let Some(wanted) = reference.pixel(x, y) else {
                continue;
            };
            if !compared(x, y) {
                continue;
            }
            count += 1;
            let found = view.pixel(x, y);
            let off = found.map_or(u8::MAX, |found| distance(found, wanted));
            worst = worst.max(off);
            if off > tolerance {
                wrong += 1;
                first.get_or_insert((x, y, wanted, found));
            }
        }
    }
    let expected = format!("{count} pixels as the reference has them, ±{tolerance}");
    let actual = match first {
        None => expected.clone(),
        Some((x, y, wanted, found)) => format!(
            "{wrong} differ, at most by {worst}, the first at ({x}, {y}): {} where the reference has {}",
            found.map_or_else(|| "nothing".to_string(), rgb),
            rgb(wanted)
        ),
    };
    rec.text(property, expected, actual);
}

/// Whether the pixel at `(x, y)` of `view` and the eight round it are one
/// colour.
fn is_flat(view: &View<'_>, x: i64, y: i64) -> bool {
    let Some(centre) = view.pixel(x, y) else {
        return false;
    };
    (-1..=1).all(|dy| (-1..=1).all(|dx| view.pixel(x + dx, y + dy) == Some(centre)))
}

/// Checks an image swatch: its rings, and its picture wherever the
/// reference PNG is flat.
///
/// At rest the browser paints its own button face under the picture, and
/// it shows through Fluent's transparent border, a pixel round the
/// picture. It is Chromium's, not Fluent's, and the swatch paints the page
/// there; that pixel is not compared.
fn check_image(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
) {
    let rect = subject.rect();
    let style = &expected.style;
    let border = length(style, "borderTopWidth").round() as i64;
    let model = BoxModel::from_style(style, rect, subject.ground);
    check_outside(rec, &subject.view, &model, "");
    // The box the picture covers: the swatch less its border.
    match subject.part(part::PICTURE) {
        Some(picture) => {
            let inset = border as f32;
            rec.px("picture.x", inset, picture.x);
            rec.px("picture.y", inset, picture.y);
            rec.px("picture.width", expected.size.0 - 2. * inset, picture.width);
            rec.px(
                "picture.height",
                expected.size.1 - 2. * inset,
                picture.height,
            );
        }
        None => rec.fail("picture", "a picture in the swatch", "none"),
    }
    let Some(reference) = reference else {
        rec.png_skipped("picture.flat");
        return;
    };
    let theirs = reference.view();
    // The rings, against the picture just inside them, which is read from
    // the reference.
    if border == 0 {
        let depth = model.strokes[0].iter().map(|(width, _)| width).sum::<i64>();
        for side in Side::ALL {
            let along = match side {
                Side::Top | Side::Bottom => rect.width / 2,
                Side::Left | Side::Right => rect.height / 2,
            };
            let fill = fluent_snapshot::edge_run(&theirs, rect, side, along, depth, depth + 1)[0]
                .unwrap_or(model.fill);
            check_strokes_at(rec, &subject.view, &model, fill, "", side, along);
        }
    }
    let inner = rect.inset(border);
    compare_pixels(
        rec,
        "picture.flat",
        &subject.view,
        &theirs,
        inner,
        FLAT_TOLERANCE,
        |x, y| is_flat(&theirs, x, y),
    );
}

/// Checks an empty swatch: a dashed frame on nothing.
///
/// Its fill is the page, and each side's dashes are the border's colour:
/// the darkest pixel along the middle of the side's line. Where the dashes
/// fall is the renderer's and is not compared.
fn check_empty(rec: &mut Recorder, subject: &Subject<'_>, expected: &Expected) {
    let rect = subject.rect();
    let style = &expected.style;
    let model = BoxModel::from_style(style, rect, subject.ground);
    check_fill(rec, &subject.view, &model, "backgroundColor");
    check_outside(rec, &subject.view, &model, "");
    for side in Side::ALL {
        let color = over(
            css_color(style, &format!("border{}Color", side.css())),
            subject.ground,
        );
        let radius = length(style, "borderTopLeftRadius")
            .min(rect.width.min(rect.height) as f32 / 2.)
            .ceil() as i64;
        let line = match side {
            Side::Top => PixelRect::new(rect.x + radius, rect.y, rect.width - 2 * radius, 1),
            Side::Bottom => PixelRect::new(
                rect.x + radius,
                rect.bottom() - 1,
                rect.width - 2 * radius,
                1,
            ),
            Side::Left => PixelRect::new(rect.x, rect.y + radius, 1, rect.height - 2 * radius),
            Side::Right => PixelRect::new(
                rect.right() - 1,
                rect.y + radius,
                1,
                rect.height - 2 * radius,
            ),
        };
        let property = format!("border{}Color", side.css());
        if line.width <= 0 || line.height <= 0 {
            // A circle has no straight run to read.
            continue;
        }
        rec.color(
            &property,
            color,
            nearest(&subject.view, line, color),
            crate::checks::BLEND_TOLERANCE,
        );
    }
}

/// Checks a whole picker: the box of every swatch and every row, and what
/// each swatch paints.
fn check_picker(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    capture: &Capture,
    expected: &Expected,
    reference: Option<&Reference>,
) {
    for index in 1..=MOST_ROWS {
        let name = format!("row{index}");
        check_box(rec, expected, &name, capture.element(part::row(index)));
    }
    for index in 1..=MOST_SWATCHES {
        let name = format!("swatch{index}");
        let Some(found) = check_box(rec, expected, &name, capture.element(part::swatch(index)))
        else {
            continue;
        };
        let Some(record) = expected.part_record(&name) else {
            continue;
        };
        let rect = pixels(found);
        let prefix = format!("{name}.");
        let icon = capture.element_within(part::swatch(index), part::DISABLED_ICON);
        let fill = check_swatch(
            rec,
            &subject.view,
            &record.style,
            rect,
            subject.ground,
            &prefix,
            icon.is_some(),
        );
        if let Some(icon) = icon {
            // The reference records no picker's disabled icon; its colour is
            // the one a disabled swatch alone records.
            let Some(color) = Expected::load(expected.theme(), DISABLED)
                .and_then(|disabled| disabled.part("disabledIcon"))
                .map(|(_, style)| css_color(&style, "color"))
            else {
                rec.fail("disabledIcon", "a record of the disabled icon", "none");
                continue;
            };
            check_icon(
                rec,
                subject,
                reference,
                &format!("{name}.disabledIcon"),
                pixels(icon),
                fill,
                color,
            );
        }
    }
}

/// Checks a part's box against `parts.<name>.box`, placed by lengths; or
/// that there is no such part where the reference has none.
fn check_box(
    rec: &mut Recorder,
    expected: &Expected,
    name: &str,
    found: Option<Rect>,
) -> Option<Rect> {
    match (expected.part_record(name), found) {
        (Some(record), Some(found)) => {
            if let Some((x, y)) = record.position {
                rec.px(&format!("{name}.x"), x, found.x);
                rec.px(&format!("{name}.y"), y, found.y);
            }
            rec.px(&format!("{name}.width"), record.size.0, found.width);
            rec.px(&format!("{name}.height"), record.size.1, found.height);
            Some(found)
        }
        (Some(_), None) => {
            rec.fail(name, "a part of the picker", "none");
            None
        }
        (None, Some(found)) => {
            rec.fail(
                name,
                "no such part",
                format!("one at {}, {}", found.x, found.y),
            );
            None
        }
        (None, None) => None,
    }
}
