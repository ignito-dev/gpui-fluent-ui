//! Badge cases.

use fluent_gallery::case::Case;
use fluent_gallery::pages::Page;
use fluent_snapshot::reference::{Reference, Style};
use fluent_snapshot::{PixelRect, Side, View, edge_run, ink_peak};
use gpui_fluent_ui::component::badge::part;
use gpui_fluent_ui::theme::FluentAppearance;
use image::Rgba;

use crate::checks::{
    ARC_TOLERANCE, BoxModel, CaseResult, Expected, Fit, Placing, Recorder, Subject,
    TEXT_COLOR_TOLERANCE, check_fill, check_ink_box, check_ink_color, check_outside,
    check_part_box, check_radii, check_strokes_at, css_color, distance, length, over, pixels, rgb,
};
use crate::suite::{self, Worker};

/// One badge case: the specimen its case names, checked whole. A badge has no
/// states.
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
        |rec, subject, expected, reference| check(rec, subject, expected, reference, &name),
    )
}

/// What a case's badge holds, which its name says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Content {
    /// Nothing: a dot.
    Nothing,
    /// A text no wider than the badge's least width.
    Digit,
    /// A text wider than the least width.
    Text,
    IconOnly,
    IconBefore,
    IconAfter,
}

impl Content {
    fn of(name: &str) -> Self {
        let dot = name.contains("/tiny/") || name.contains("/extra-small/");
        if name.contains("/content/text/") {
            Content::Text
        } else if name.contains("/content/icon-only/") {
            Content::IconOnly
        } else if name.contains("/content/icon-before/") {
            Content::IconBefore
        } else if name.contains("/content/icon-after/") {
            Content::IconAfter
        } else if dot {
            Content::Nothing
        } else {
            Content::Digit
        }
    }

    fn has_text(self) -> bool {
        matches!(
            self,
            Content::Digit | Content::Text | Content::IconBefore | Content::IconAfter
        )
    }

    fn has_icon(self) -> bool {
        matches!(
            self,
            Content::IconOnly | Content::IconBefore | Content::IconAfter
        )
    }
}

/// The badge's box as it is painted: Fluent draws the badge's stroke as its
/// `::after`, a bordered box over the whole of it with the same corners, so
/// what shows is the root's fill inside the pseudo-element's border.
fn painted(expected: &Expected) -> Style {
    let mut style = expected.style.clone();
    let stroke = expected
        .after
        .as_ref()
        .filter(|after| after.get("display").is_none_or(|value| value != "none"));
    for side in Side::ALL {
        for property in ["Width", "Color"] {
            let key = format!("border{}{property}", side.css());
            // With no stroke the root's own border stands: none wide.
            if let Some(value) = stroke.and_then(|after| after.get(&key)) {
                style.insert(key, value.clone());
            }
        }
    }
    style
}

/// Checks one badge against the reference's record of it.
pub fn check(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
    name: &str,
) {
    let view = &subject.view;
    let content = Content::of(name);
    let style = &expected.style;

    // A text wider than the least width decides the badge's width; anything
    // else leaves it at lengths.
    match content {
        Content::Text | Content::IconBefore | Content::IconAfter => {
            rec.px_text("width", expected.size.0, subject.width);
        }
        _ => rec.px("width", expected.size.0, subject.width),
    }
    rec.px("height", expected.size.1, subject.height);

    let root = subject.rect();
    let model = BoxModel::from_style(&painted(expected), root, subject.ground);
    let icon_fills = content == Content::IconOnly && expected.size.1 <= SMALL_CIRCLE;
    let fill = if icon_fills {
        check_fill_under_glyph(rec, view, reference, &model)
    } else {
        check_fill(rec, view, &model, "backgroundColor")
    };
    let circle = is_circle(&model);
    // The glyph's outline starts this far inside the icon's box, which is
    // the badge's own box when the icon fills it.
    let glyph_reaches_edge = icon_fills && expected.size.1 * SAVE_GLYPH_MARGIN < 1.;
    if glyph_reaches_edge {
        check_strokes_under_glyph(rec, view, reference, &model);
    } else if circle && expected.size.1 <= SMALL_CIRCLE {
        check_small_circle_strokes(rec, view, &model, icon_fills);
    } else {
        // Each side through its middle, except the bottom of a badge with a
        // text, which is read clear of it: see `bottom_clear_of_text`.
        let clear = bottom_clear_of_text(subject, content, &model);
        for side in Side::ALL {
            let along = match (side, clear) {
                (Side::Bottom, Some(column)) => column,
                (Side::Top | Side::Bottom, _) => model.rect.width / 2,
                (Side::Left | Side::Right, _) => model.rect.height / 2,
            };
            check_strokes_at(rec, view, &model, fill, "", side, along);
        }
    }
    check_radii(rec, view, &model, "");
    check_outside(rec, view, &model, "");

    // The point both images are read against: the fill, just inside the
    // stroke at the middle of the top.
    let ground_at = (root.width / 2, 2.min(root.height / 2));
    // Where ink can only be the content's: the largest box inside the
    // stroke's inner edge, clear of the corners' arcs and the stroke on them.
    let inner = inscribed(&model);

    let icon = if content.has_icon() {
        // Before the text the icon is placed by lengths; after it, by the
        // text's width.
        let fit = match content {
            Content::IconAfter => Fit::EXACT.x(Placing::ByText),
            _ => Fit::EXACT,
        };
        check_part_box(rec, subject, expected, "icon", part::ICON, fit)
    } else {
        None
    };
    if let Some((icon, _)) = icon {
        let glyph = pixels(icon);
        check_glyph_color(
            rec,
            "icon.color",
            view,
            glyph,
            fill,
            css_color(style, "color"),
        );
        // An icon after the text is wherever the text's width put it, in
        // either renderer, so the region is a little wider than its box.
        let slack = if content == Content::IconAfter { 2 } else { 0 };
        let region = PixelRect::new(
            glyph.x - slack,
            glyph.y,
            glyph.width + 2 * slack,
            glyph.height,
        )
        .clamped(inner);
        check_ink_box(rec, view, reference, "icon.ink", region, ground_at);
    }

    if !content.has_text() {
        return;
    }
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

    // The text's own pixels: the badge inside its stroke, clear of the icon.
    let text = pixels(label);
    let (mut left, mut right) = (1.max(text.x - 3), (root.width - 1).min(text.right() + 3));
    if let Some((icon, _)) = icon {
        let glyph = pixels(icon);
        match content {
            Content::IconAfter => right = right.min(glyph.x - 1),
            _ => left = left.max(glyph.right() + 1),
        }
    }
    let mut region = PixelRect::new(left, text.y, right - left, text.height);
    // A digit is laid out across the badge's least width, which reaches into
    // the corners of a circle; a longer text starts where the corners end.
    if content == Content::Digit {
        region = region.clamped(inner);
    }
    check_ink_color(
        rec,
        view,
        "color",
        region,
        fill,
        css_color(style, "color"),
        TEXT_COLOR_TOLERANCE,
    );
    check_ink_box(rec, view, reference, "label.ink", region, ground_at);
}

/// Where along its bottom side a badge with a text has its strokes read:
/// the column of the side's straight run nearest its middle that is clear
/// of the text's box by a pixel, if there is one.
///
/// The strokes are read to two pixels past their inner edge, and at `small`
/// the text's line box is the badge's whole height, so a descender's
/// anti-aliasing reaches those two pixels: with the icon after the text, the
/// middle of the badge is the `g` of "Badge", whose tail is 3 levels off the
/// fill two rows up from the bottom in the reference PNG and 2 under Core
/// Text (Linux's rasterizer stops a row short of it). A side is read where
/// nothing else is painted near it: beside the text, under the gap before
/// the icon or under the icon. A text that leaves none of the straight run,
/// as "Badge" alone does, is read through the middle, where its letter, the
/// `d`, has no descender.
fn bottom_clear_of_text(subject: &Subject<'_>, content: Content, model: &BoxModel) -> Option<i64> {
    if !content.has_text() {
        return None;
    }
    let label = pixels(subject.part(part::LABEL)?);
    let [_, _, bottom_right, bottom_left] = model.radii;
    let middle = model.rect.width / 2;
    (bottom_left.ceil() as i64..model.rect.width - bottom_right.ceil() as i64)
        .filter(|column| *column < label.x - 1 || *column > label.right())
        .min_by_key(|column| (column - middle).abs())
}

/// The edge, in pixels, up to which a circular badge is too small for its
/// edges to be read against the box model: the middle pixel of each side is
/// a few percent uncovered, in Chromium as much as here. On a 6px circle the
/// arc leaves 6% of that pixel out, which on a white ground is 14 levels; on
/// a 16px one it is 2%, inside [`ARC_TOLERANCE`].
const SMALL_CIRCLE: f32 = 10.;

/// Whether every side of the box is arc: corners whose radii meet.
fn is_circle(model: &BoxModel) -> bool {
    let edge = model.rect.width.min(model.rect.height) as f32;
    model.radii.iter().all(|radius| *radius * 2. >= edge - 0.5)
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

/// The strokes of a circle too small for [`check_strokes`], read the same
/// way: each side's run through its middle, from the edge in to two pixels
/// past the stroke, or to the stroke's inner edge when `glyph_inside`. Each pixel is checked against what the circle covers of
/// it — the ground, each stroke and the fill in the share of the pixel that
/// each disc leaves to it — within [`ARC_TOLERANCE`]. The worst pixel of each
/// side is reported.
fn check_small_circle_strokes(
    rec: &mut Recorder,
    view: &View<'_>,
    model: &BoxModel,
    glyph_inside: bool,
) {
    let radius = model.rect.width.min(model.rect.height) as f32 / 2.;
    let centre = (
        model.rect.x as f32 + model.rect.width as f32 / 2.,
        model.rect.y as f32 + model.rect.height as f32 / 2.,
    );
    for (index, side) in Side::ALL.into_iter().enumerate() {
        // From the outside in: the ground, then each stroke, then the fill.
        let mut discs: Vec<(f32, Rgba<u8>)> = Vec::new();
        let mut reached = 0.;
        for (width, color) in &model.strokes[index] {
            discs.push((radius - reached, *color));
            reached += *width as f32;
        }
        discs.push((radius - reached, model.fill));
        // A glyph as large as the badge starts a pixel inside its edge, so
        // the run stops at the stroke's inner edge: the edge's own pixel at
        // the least.
        let depth = if glyph_inside {
            (reached as i64).max(1)
        } else {
            reached as i64 + 2
        };
        let along = match side {
            Side::Top | Side::Bottom => model.rect.width / 2,
            Side::Left | Side::Right => model.rect.height / 2,
        };
        let found = edge_run(view, model.rect, side, along, 0, depth);
        let mut worst: Option<(u8, Rgba<u8>, Option<Rgba<u8>>)> = None;
        for (step, found) in found.into_iter().enumerate() {
            let step = step as i64;
            let (x, y) = match side {
                Side::Top => (model.rect.x + along, model.rect.y + step),
                Side::Bottom => (model.rect.x + along, model.rect.bottom() - 1 - step),
                Side::Left => (model.rect.x + step, model.rect.y + along),
                Side::Right => (model.rect.right() - 1 - step, model.rect.y + along),
            };
            let wanted = covered(x, y, centre, &discs, model.ground);
            let off = found.map_or(u8::MAX, |found| distance(found, wanted));
            if worst.is_none_or(|(worst, _, _)| off > worst) {
                worst = Some((off, wanted, found));
            }
        }
        if let Some((_, wanted, found)) = worst {
            rec.color(
                &format!("stroke{}", side.css()),
                wanted,
                found,
                ARC_TOLERANCE,
            );
        }
    }
}

/// The colour of the pixel at `x`, `y` under nested discs about `centre`,
/// outermost first, each painting its colour inside its radius, on `ground`:
/// each colour weighted by the share of the pixel it covers, sampled on a
/// 16 by 16 grid, which is finer than a level of colour.
fn covered(
    x: i64,
    y: i64,
    centre: (f32, f32),
    discs: &[(f32, Rgba<u8>)],
    ground: Rgba<u8>,
) -> Rgba<u8> {
    const GRID: usize = 16;
    let mut sum = [0f32; 3];
    for row in 0..GRID {
        for column in 0..GRID {
            let sample_x = x as f32 + (column as f32 + 0.5) / GRID as f32 - centre.0;
            let sample_y = y as f32 + (row as f32 + 0.5) / GRID as f32 - centre.1;
            let reach = (sample_x * sample_x + sample_y * sample_y).sqrt();
            let color = discs
                .iter()
                .rev()
                .find(|(radius, _)| reach <= *radius)
                .map_or(ground, |(_, color)| *color);
            for (channel, total) in sum.iter_mut().enumerate() {
                *total += f32::from(color[channel]);
            }
        }
    }
    let samples = (GRID * GRID) as f32;
    Rgba([
        (sum[0] / samples).round() as u8,
        (sum[1] / samples).round() as u8,
        (sum[2] / samples).round() as u8,
        255,
    ])
}

/// Where the outline of `SaveRegular`, the reference's icon, starts inside
/// its box: 3 of the 20 units of its view box (`assets/icons/save.svg`, the
/// same glyph). At `tiny`, 6px, that is 0.9px, inside the badge's edge pixel.
const SAVE_GLYPH_MARGIN: f32 = 3. / 20.;

/// The strokes of a badge whose glyph reaches into its edge pixels: no pixel
/// on the line [`check_strokes`] reads is stroke alone, in the reference PNG
/// either. Each side's edge pixel is compared with the reference's, within
/// [`TEXT_COLOR_TOLERANCE`], since what it holds is part glyph.
fn check_strokes_under_glyph(
    rec: &mut Recorder,
    view: &View<'_>,
    reference: Option<&Reference>,
    model: &BoxModel,
) {
    for side in Side::ALL {
        let property = format!("stroke{}", side.css());
        let Some(reference) = reference else {
            rec.png_skipped(&property);
            continue;
        };
        let along = match side {
            Side::Top | Side::Bottom => model.rect.width / 2,
            Side::Left | Side::Right => model.rect.height / 2,
        };
        let ours = edge_run(view, model.rect, side, along, 0, 1)[0];
        let theirs = edge_run(&reference.view(), model.rect, side, along, 0, 1)[0];
        rec.png_color(&property, theirs, ours, TEXT_COLOR_TOLERANCE);
    }
}

/// The fill of a badge its icon covers: at `tiny` and `extra-small` the glyph
/// is as large as the badge, and the middle of the top, where
/// [`check_fill`] reads, is glyph in the reference PNG too.
///
/// The fill is read instead at the pixel of the box the reference has
/// closest to the manifest's fill. Where the reference shows the fill there,
/// it is checked against the manifest; where the glyph leaves no pixel of
/// fill showing, against the reference's own pixel.
fn check_fill_under_glyph(
    rec: &mut Recorder,
    view: &View<'_>,
    reference: Option<&Reference>,
    model: &BoxModel,
) -> Rgba<u8> {
    let property = "backgroundColor";
    let Some(reference) = reference else {
        rec.png_skipped(property);
        return model.fill;
    };
    let reference_view = reference.view();
    let inner = inscribed(model);
    let closest = (inner.y..inner.bottom())
        .flat_map(|y| (inner.x..inner.right()).map(move |x| (x, y)))
        .filter_map(|(x, y)| Some((x, y, reference_view.pixel(x, y)?)))
        .min_by_key(|(_, _, pixel)| distance(*pixel, model.fill));
    let Some((x, y, theirs)) = closest else {
        rec.fail(property, "a pixel of the fill", "none inside the stroke");
        return model.fill;
    };
    let ours = view.pixel(x, y);
    if distance(theirs, model.fill) <= model.fill_tolerance {
        rec.color(property, model.fill, ours, model.fill_tolerance);
    } else {
        rec.png_color(property, Some(theirs), ours, TEXT_COLOR_TOLERANCE);
    }
    model.fill
}

/// The colour of a glyph whose strokes are thinner than a pixel, as a badge's
/// icon is: no pixel of it is wholly covered, in the reference PNG either, so
/// its most covered pixel is the glyph's colour mixed with the fill.
///
/// That pixel must lie on the line from the fill to the manifest's colour,
/// within [`TEXT_COLOR_TOLERANCE`], and at least half way along it: the
/// glyph's colour at some coverage. How much it covers is the ink check's.
///
/// This is not `checks::check_hairline_color`, which holds the coverage of
/// the most covered pixel to the reference PNG's within
/// `HAIRLINE_COVERAGE`. A chevron is drawn by both renderers near enough for
/// that, and these glyphs are not: GPUI rasterizes an icon at twice its size
/// and averages it (see `known-differences/badge.txt`), and the most covered
/// pixel of the 6px save glyph is 0.78 covered on Linux and 0.61 on macOS
/// where the reference has 0.63, and of Avatar's 20px person glyph 0.84 on
/// macOS where the reference has 0.97. Held to the hue and to half
/// coverage, the glyph is still checked for its colour on every platform.
pub(crate) fn check_glyph_color(
    rec: &mut Recorder,
    property: &str,
    view: &View<'_>,
    region: PixelRect,
    fill: Rgba<u8>,
    color: Rgba<u8>,
) {
    let expected = over(color, fill);
    if expected == fill {
        return;
    }
    let Some(peak) = ink_peak(view, region, fill) else {
        rec.color(property, expected, None, TEXT_COLOR_TOLERANCE);
        return;
    };
    let channel = |pixel: Rgba<u8>, index: usize| f32::from(pixel[index]) - f32::from(fill[index]);
    let along: f32 = (0..3)
        .map(|index| channel(peak, index) * channel(expected, index))
        .sum();
    let reach: f32 = (0..3).map(|index| channel(expected, index).powi(2)).sum();
    let coverage = (along / reach).clamp(0., 1.);
    let mix =
        |index: usize| (f32::from(fill[index]) + coverage * channel(expected, index)).round() as u8;
    let on_line = Rgba([mix(0), mix(1), mix(2), 255]);
    let pass = coverage >= 0.5 && distance(peak, on_line) <= TEXT_COLOR_TOLERANCE;
    rec.text(
        property,
        format!("{} at half coverage or more", rgb(expected)),
        if pass {
            format!("{} at half coverage or more", rgb(expected))
        } else {
            format!("{} ({:.0}% of the way to it)", rgb(peak), coverage * 100.)
        },
    );
}

/// A region kept inside another.
trait Clamped {
    fn clamped(self, within: PixelRect) -> Self;
}

impl Clamped for PixelRect {
    fn clamped(self, within: PixelRect) -> Self {
        let left = self.x.max(within.x);
        let top = self.y.max(within.y);
        let right = self.right().min(within.right());
        let bottom = self.bottom().min(within.bottom());
        PixelRect::new(left, top, right - left, bottom - top)
    }
}
