//! CounterBadge cases.
//!
//! A counter badge is a Badge that writes its own text, in Fluent as much
//! as here, and the reference measures it as one: the same box, the same
//! `::after` for its stroke, the same type.
//!
//! A dot is a Badge with nothing in it and is checked by Badge's own check.
//! A count is checked here, as Badge checks a text, but for two things a
//! Badge case never has. A count of two or three characters in a circular
//! badge is a short pill, where the text's box and the slack round it reach
//! into the ends' arcs, so its ink is read inside the box the arcs leave
//! clear. And `tiny` and `extra-small` hold a digit in 4px and 6px type,
//! which takes the whole of a 6px or 10px box that its corners leave clear,
//! in the reference PNG too: there is no fill above the digit to read, and
//! no box of ink smaller than the region it is read in. There the fill is
//! read wherever the digit leaves it, and the digit is held by its layout
//! box and its colour; how each platform draws it is the approved
//! pictures'.

use fluent_gallery::case::Case;
use fluent_gallery::pages::Page;
use fluent_snapshot::reference::{Reference, Style};
use fluent_snapshot::{PixelRect, Side, View};
use gpui_fluent_ui::component::counterbadge::part;
use gpui_fluent_ui::theme::FluentAppearance;
use image::Rgba;

use crate::badge::check_glyph_color;
use crate::checks::{
    BoxModel, CaseResult, Expected, LENGTH_EPSILON, Recorder, Subject, TEXT_COLOR_TOLERANCE,
    check_fill, check_ink_box, check_ink_color, check_outside, check_radii, check_strokes_at,
    css_color, distance, length, pixels,
};
use crate::suite::{self, Worker};

/// One counter badge case: the specimen its case names, checked whole. A
/// counter badge has no states.
pub fn case(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
) -> CaseResult {
    let name = case.name().clone();
    suite::control(
        worker,
        page,
        case,
        theme,
        |rec, subject, expected, reference| {
            if name.contains("/dot/") || name.contains("/dot-size/") {
                crate::badge::check(rec, subject, expected, reference, A_DOT);
            } else {
                check_count(rec, subject, expected, reference);
            }
        },
    )
}

/// A Badge case that holds nothing, which is what Badge's check reads from
/// a name: a dot.
const A_DOT: &str = "badge/filled/brand/tiny/circular";

/// The height up to which a badge is a box of a fixed width whose digit
/// takes the whole of it: `tiny` is 6px and `extra-small` 10px
/// (`reference/measurements/counterbadge.md`, note 4).
const FIXED_BOX: f32 = 10.;

/// Checks one counter badge that holds a count against the reference's
/// record of it.
fn check_count(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
) {
    let view = &subject.view;
    let style = &expected.style;
    let boxed = expected.size.1 <= FIXED_BOX;

    // A count wider than the badge's least width, which is its height,
    // decides the badge's width; a narrower one leaves it at lengths.
    let wide = expected.size.0 > expected.size.1 + LENGTH_EPSILON;
    if wide {
        rec.px_text("width", expected.size.0, subject.width);
    } else {
        rec.px("width", expected.size.0, subject.width);
    }
    rec.px("height", expected.size.1, subject.height);

    let root = subject.rect();
    let model = BoxModel::from_style(&painted(expected), root, subject.ground);
    // Where ink can only be the count's: inside the stroke, clear of the
    // corners' arcs, in both images. A box whose width its text decides is
    // up to a pixel wider here than in the reference (`TEXT_WIDTH_CEILING`),
    // whose right end's arcs are therefore that much further in.
    let inner = inscribed(&model);
    let inner = if wide {
        let reference_box =
            PixelRect::new(root.x, root.y, expected.size.0.floor() as i64, root.height);
        let reference_model = BoxModel {
            rect: reference_box,
            ..model.clone()
        };
        clamped(inner, inscribed(&reference_model))
    } else {
        inner
    };
    let fill = if boxed {
        // The strokes of these two boxes are read in the dot cases, the
        // same boxes with nothing in them.
        check_fill_beside_digit(rec, view, &model)
    } else {
        let fill = check_fill(rec, view, &model, "backgroundColor");
        // Each side through its middle: a digit has no descender to reach
        // the bottom side's pixels.
        for side in Side::ALL {
            let along = match side {
                Side::Top | Side::Bottom => model.rect.width / 2,
                Side::Left | Side::Right => model.rect.height / 2,
            };
            check_strokes_at(rec, view, &model, fill, "", side, along);
        }
        fill
    };
    check_radii(rec, view, &model, "");
    check_outside(rec, view, &model, "");

    let Some(label) = subject.part(part::LABEL) else {
        rec.fail("label", "a text", "not in the capture");
        return;
    };
    // The text is one line of the badge's own type, in the middle of it.
    rec.px("label.height", length(style, "lineHeight"), label.height);
    rec.px(
        "label.y",
        (expected.size.1 - length(style, "lineHeight")) / 2.,
        label.y,
    );

    let text = pixels(label);
    let region = clamped(
        PixelRect::new(text.x - 3, text.y, text.width + 6, text.height),
        inner,
    );
    let color = css_color(style, "color");
    if boxed {
        // The text's box is centred on the badge's, wider than the room
        // inside it or not.
        rec.px("label.x", (subject.width - label.width) / 2., label.x);
        // No stem of 4px or 6px type covers a pixel whole, in the reference
        // PNG either: the digit is held to its hue at half coverage or
        // more, as a glyph this small is.
        check_glyph_color(rec, "color", view, region, fill, color);
    } else {
        check_ink_color(
            rec,
            view,
            "color",
            region,
            fill,
            color,
            TEXT_COLOR_TOLERANCE,
        );
        // Both images are read against the fill just inside the stroke at
        // the middle of the top, above the text.
        let ground_at = (root.width / 2, 2.min(root.height / 2));
        check_ink_box(rec, view, reference, "label.ink", region, ground_at);
    }
}

/// The badge's box as it is painted: Fluent draws the badge's stroke as its
/// `::after`, a bordered box over the whole of it with the same corners, so
/// what shows is the root's fill inside the pseudo-element's border. `ghost`
/// has no `::after`, and the root's own border, none wide, stands.
fn painted(expected: &Expected) -> Style {
    let mut style = expected.style.clone();
    let stroke = expected
        .after
        .as_ref()
        .filter(|after| after.get("display").is_none_or(|value| value != "none"));
    for side in Side::ALL {
        for property in ["Width", "Color"] {
            let key = format!("border{}{property}", side.css());
            if let Some(value) = stroke.and_then(|after| after.get(&key)) {
                style.insert(key, value.clone());
            }
        }
    }
    style
}

/// The largest box inside the stroke's inner edge that no corner's arc
/// reaches into.
fn inscribed(model: &BoxModel) -> PixelRect {
    let stroke: i64 = model.strokes[0].iter().map(|(width, _)| width).sum();
    let edge = model.rect.width.min(model.rect.height) as f32;
    let radius = model
        .radii
        .iter()
        .copied()
        .fold(0., f32::max)
        .min(edge / 2.);
    let inner_radius = (radius - stroke as f32).max(0.);
    let inset = stroke + (inner_radius * (1. - std::f32::consts::FRAC_1_SQRT_2)).ceil() as i64;
    model.rect.inset(inset)
}

/// `region` kept inside `within`.
fn clamped(region: PixelRect, within: PixelRect) -> PixelRect {
    let left = region.x.max(within.x);
    let top = region.y.max(within.y);
    let right = region.right().min(within.right());
    let bottom = region.bottom().min(within.bottom());
    PixelRect::new(left, top, right - left, bottom - top)
}

/// The fill of a box its digit takes the middle of: read at the pixel
/// inside the box's edge pixels that is nearest the fill. The digit leaves
/// a few pixels of the fill clear and two rasterizers do not leave the same
/// ones, so the pixel is the capture's own. A box painted in another colour
/// has no pixel near the fill at all.
fn check_fill_beside_digit(rec: &mut Recorder, view: &View<'_>, model: &BoxModel) -> Rgba<u8> {
    let inside = model.rect.inset(1);
    let nearest = (inside.y..inside.bottom())
        .flat_map(|y| (inside.x..inside.right()).map(move |x| (x, y)))
        .filter_map(|(x, y)| view.pixel(x, y))
        .min_by_key(|pixel| distance(*pixel, model.fill));
    rec.color("backgroundColor", model.fill, nearest, model.fill_tolerance);
    model.fill
}
