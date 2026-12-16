//! Select cases: the closed control, checked whole.
//!
//! The case element is Fluent's root, which paints nothing but the focus
//! underline; the frame is its `select` part, as wide and as tall, so the
//! frame's fill, strokes and corners are read from that part's style and the
//! underline from the root's `::after`.
//!
//! The library's frame is Base's `Select`, under the select's own id (the
//! case's name, as Fluent gives its `<select>` the component's `id`), laid
//! out to the box of the root around it, `part::ROOT`. The `select` part's
//! box is read from the root, which has a static id.

use fluent_gallery::case::Case;
use fluent_gallery::pages::Page;
use fluent_snapshot::reference::{Reference, Style};
use fluent_snapshot::{Corner, CornerModel, Layer, Side, View, fit_corner_radius};
use gpui_fluent_ui::component::select::part;
use gpui_fluent_ui::theme::FluentAppearance;

use crate::checks::{
    BoxModel, CaseResult, Expected, Fit, Recorder, Subject, TEXT_COLOR_TOLERANCE, check_fill,
    check_hairline_color, check_ink_box, check_ink_color, check_outside, check_part_box,
    check_radii, check_strokes, css_color, length, normalized, over, pixels,
};
use crate::dropdown::{ground_row, text_region};
use crate::input::on_its_surface;
use crate::suite::{self, Worker};

/// One select case.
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
            on_its_surface(rec, subject, &name, |rec, subject| {
                check(rec, subject, expected, reference)
            })
        },
    )
}

/// The `transform` of a focus underline that is showing. At rest Fluent
/// scales it to nothing.
const SHOWN: &str = "matrix(1, 0, 0, 1, 0, 0)";

/// The colour of the focus underline: the first stop of the `::after`'s
/// `linear-gradient(0deg, C 0%, C 50%, transparent 50%, …)`, as the browser
/// writes the computed value.
fn underline_color(after: &Style) -> Option<image::Rgba<u8>> {
    let image = after.get("backgroundImage")?;
    let inner = image.strip_prefix("linear-gradient(")?;
    let start = inner.find("rgb")?;
    let end = start + inner[start..].find(')')? + 1;
    let mut one = Style::new();
    one.insert("color".into(), inner[start..end].to_string());
    Some(css_color(&one, "color"))
}

/// The frame: the `select` part's box model, with the focus underline laid
/// over its bottom when the reference shows one. The underline is the lower
/// half of the root's `::after`, over the select's bottom stroke and the
/// padding above it.
fn frame_model(select: &Style, expected: &Expected, subject: &Subject<'_>) -> BoxModel {
    let mut model = BoxModel::from_style(select, subject.rect(), subject.ground);
    let underline = expected
        .after
        .as_ref()
        .filter(|after| after.get("transform").is_some_and(|value| value == SHOWN))
        .and_then(|after| Some((length(after, "height"), underline_color(after)?)));
    if let Some((height, color)) = underline {
        let stroke = ((height / 2.).round() as i64, over(color, model.fill));
        model.strokes[2] = normalized(vec![stroke], model.fill);
        model.band = Some(stroke);
    }
    model
}

/// Checks one select against the reference's record of it.
fn check(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
) {
    let view = &subject.view;
    // A box that shrinks to its widest option is as wide as that text.
    if expected.name().contains("/fit/") {
        rec.px_text("width", expected.size.0, subject.width);
    } else {
        rec.px("width", expected.size.0, subject.width);
    }
    rec.px("height", expected.size.1, subject.height);

    let fit = if expected.name().contains("/fit/") {
        Fit::TEXT
    } else {
        Fit::EXACT
    };
    let Some((select, select_record)) =
        check_part_box(rec, subject, expected, "select", part::ROOT, fit)
    else {
        return;
    };
    let style = &select_record.style;
    let model = frame_model(style, expected, subject);
    let fill = check_fill(rec, view, &model, "select.backgroundColor");
    check_strokes(rec, view, &model, fill, "select.");
    match model.band {
        // Under the focus underline the bottom corners are read against
        // the reference PNG: see `check_underlined_radii`.
        Some(_) => check_underlined_radii(rec, view, reference, &model),
        None => check_radii(rec, view, &model, "select."),
    }
    check_outside(rec, view, &model, "select.");

    // The chevron sits a fixed length in from the right, so where the box
    // is as wide as a text, so is the chevron's place.
    let icon_fit = if expected.name().contains("/fit/") {
        Fit::EXACT.x(crate::checks::Placing::ByText)
    } else {
        Fit::EXACT
    };
    let Some((icon, icon_record)) =
        check_part_box(rec, subject, expected, "icon", part::ICON, icon_fit)
    else {
        return;
    };
    let ground_at = (model.rect.width / 2, ground_row(&model));
    // The chevron is a one-pixel stroke, which no pixel of is covered
    // whole: its colour is the PNG's, read the same way in each image.
    check_hairline_color(
        rec,
        view,
        reference,
        "icon.color",
        pixels(icon),
        ground_at,
        css_color(&icon_record.style, "color"),
    );

    // The text: from the select's padding to the chevron.
    let text = text_region(&select, style, icon.x);
    check_ink_color(
        rec,
        view,
        "select.color",
        text,
        fill,
        css_color(style, "color"),
        TEXT_COLOR_TOLERANCE,
    );
    check_ink_box(rec, view, reference, "text.ink", text, ground_at);
}

/// The corners of a select under its focus underline.
///
/// The top corners are the frame's, and are checked as `check_radii`
/// checks them. The bottom ones are not one shape: Fluent's underline is
/// the lower half of a box with the medium radius at its bottom corners,
/// laid over the frame's own corner (rounded, or square for `underline`,
/// whose stroke ends in a pixel at half strength where it meets the
/// transparent sides). No single radius in the manifest describes that, so
/// each is fitted in the reference PNG and in the capture alike, with the
/// same model, and the two must agree exactly. The SpinButton's step
/// buttons' corners are read the same way.
fn check_underlined_radii(
    rec: &mut Recorder,
    view: &View<'_>,
    reference: Option<&Reference>,
    model: &BoxModel,
) {
    for (index, corner) in Corner::ALL.into_iter().enumerate() {
        let property = format!("select.border{}Radius", corner.css());
        let Some(found) = fit_corner(view, model, index, corner) else {
            continue;
        };
        if !corner.is_bottom() {
            rec.px(&property, model.radii[index], found);
            continue;
        }
        let Some(reference) = reference else {
            rec.png_skipped(&property);
            continue;
        };
        match fit_corner(&reference.view(), model, index, corner) {
            Some(read) => rec.px(&property, read, found),
            None => rec.fail(&property, "a corner", "none in the reference PNG"),
        }
    }
}

/// The radius one corner of the frame fits best: `check_radii`'s fit, for
/// one corner, giving back the radius rather than recording it.
fn fit_corner(view: &View<'_>, model: &BoxModel, index: usize, corner: Corner) -> Option<f32> {
    let expected = model.radii[index];
    let side_index = |side: Side| {
        Side::ALL
            .iter()
            .position(|candidate| *candidate == side)
            .unwrap_or(0)
    };
    let vertical = match corner {
        Corner::TopLeft | Corner::BottomLeft => Side::Left,
        Corner::TopRight | Corner::BottomRight => Side::Right,
    };
    let horizontal = if corner.is_bottom() {
        Side::Bottom
    } else {
        Side::Top
    };
    let vertical_strokes = &model.strokes[side_index(vertical)];
    let horizontal_strokes = &model.strokes[side_index(horizontal)];
    let mut layers = Vec::new();
    let mut inset = 0.;
    for (width, color) in vertical_strokes {
        layers.push(Layer {
            inset,
            color: *color,
        });
        inset += *width as f32;
    }
    layers.push(Layer {
        inset,
        color: model.fill,
    });
    let side_color = vertical_strokes.first().map(|stroke| stroke.1);
    let horizontal_color = horizontal_strokes.first().map(|stroke| stroke.1);
    let horizontal_stroke = match (side_color, horizontal_color) {
        (Some(side), Some(horizontal)) if side != horizontal => Some(horizontal),
        _ => None,
    };
    let corner_model = CornerModel {
        ground: model.ground,
        layers,
        horizontal_stroke,
        band: model
            .band
            .filter(|_| corner.is_bottom())
            .map(|(width, color)| (width as f32, color)),
    };
    // The window `check_radii` gives a corner of this size.
    let window = (expected.ceil() as i64 + if expected > 8. { 1 } else { 2 }).max(4);
    fit_corner_radius(view, model.rect, corner, &corner_model, window).map(|fit| fit.radius)
}
