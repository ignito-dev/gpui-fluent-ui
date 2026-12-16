//! The popover's cases: each is one popover held open beside its trigger.
//!
//! The capture is the stage the two are laid out in, so the trigger, which
//! the manifest records as a part outside the case's box, is in it. The
//! surface, the arrow and the trigger are checked here for Tooltip too, whose
//! cases are the same kind of thing.

use std::rc::Rc;

use fluent_gallery::case::Case;
use fluent_gallery::pages::Page;
use fluent_gallery::pages::popover::{CONTENT, TRIGGER};
use fluent_snapshot::reference::{self, Reference};
use fluent_snapshot::{Capture, PixelRect, Rect, Side, View};
use gpui_fluent_ui::component::popover::part;
use gpui_fluent_ui::theme::FluentAppearance;
use image::Rgba;

use crate::checks::{
    BoxModel, CENTRING_TOLERANCE, CaseResult, Expected, Fit, Recorder, Subject,
    TEXT_COLOR_TOLERANCE, check_fill, check_ink_box, check_part_box, check_part_paint,
    check_part_text_color, check_radii, check_strokes_on, css_color, distance, length, over,
    pixels,
};
use crate::suite::{self, Worker};

/// One popover case.
pub fn case(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
) -> CaseResult {
    let capture = capture(worker, page, case, theme);
    suite::checked_in(case, theme, capture, |rec, capture, expected, reference| {
        let floating = Floating {
            surface: part::SURFACE,
            arrow: part::ARROW,
            trigger: TRIGGER,
            text_sized: false,
        };
        let (subject, rect) = check_floating(rec, capture, expected, reference, &floating)?;
        let fill = over(
            css_color(&expected.style, "backgroundColor"),
            capture.canvas,
        );

        // The fixed content box, which the surface's padding is read from.
        if let Some((content, record)) =
            check_part_box(rec, &subject, expected, "content", CONTENT, Fit::EXACT)
        {
            check_part_text_color(rec, &subject, "content", &record.style, content, fill);
            // The text is one line at the top of the box; its far corner is
            // fill in both renderers.
            let region = pixels(content);
            check_ink_box(
                rec,
                &subject.view,
                reference,
                "content.ink",
                region,
                (region.right() - 1, region.bottom() - 1),
            );
        }
        Some(rect)
    })
}

/// The stage of one open surface, with the canvas the reference kept around
/// the case.
pub fn capture(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
) -> Result<Rc<Capture>, String> {
    let pad = reference::case_pad(theme, case.name()).max(suite::PADDING);
    worker
        .capture(suite::spec(theme, case).padding(pad), page, case)
        .map(Rc::new)
}

/// The element ids of a surface that floats beside its trigger.
pub struct Floating {
    pub surface: &'static str,
    pub arrow: &'static str,
    pub trigger: &'static str,
    /// Whether the surface is as wide as its text makes it, as a tooltip is,
    /// and not as wide as a box inside it.
    pub text_sized: bool,
}

/// Chromium lays lengths out in 64ths of a pixel, so the arrow's square of
/// `6px * 1.414` is 8.46875px wide and its rotated bounds are 11.98px, where
/// GPUI lays the same box out at the 12px that twice the arrow's height is.
/// The square is centred on the surface's edge either way; this is the
/// difference between the two boxes' sizes, and so between their corners.
const LAYOUT_UNIT_SLACK: f32 = 0.03;

/// How far a pixel of a drop shadow may be from the reference's.
///
/// The two shadows are the same Gaussians of the same outline, rasterised by
/// two libraries: Chromium's Skia and GPUI's resvg, which approximates a blur
/// wider than two pixels with three box blurs.
pub const SHADOW_TOLERANCE: u8 = 6;

/// The side of the surface its arrow is on, from the case's position: the
/// side facing the trigger.
fn trigger_side(name: &str) -> Option<Side> {
    match name.rsplit('/').next()? {
        "above" => Some(Side::Bottom),
        "below" => Some(Side::Top),
        "before" => Some(Side::Right),
        "after" => Some(Side::Left),
        _ => None,
    }
}

/// Checks a floating surface, its arrow and its trigger against the case's
/// record. Returns the surface as a subject, for what is inside it, and its
/// box in the capture, for the image.
pub fn check_floating<'a>(
    rec: &mut Recorder,
    capture: &'a Capture,
    expected: &Expected,
    reference: Option<&Reference>,
    ids: &Floating,
) -> Option<(Subject<'a>, PixelRect)> {
    let style = &expected.style;
    let Some(subject) = Subject::element(capture, ids.surface, capture.canvas) else {
        rec.fail("part", "a surface", "not in the capture");
        return None;
    };
    let surface = capture.element(ids.surface)?;
    let Some(side) = trigger_side(expected.name()) else {
        rec.fail("case", "a position", expected.name());
        return None;
    };
    let view = &subject.view;
    let has_arrow = expected.part_record("arrow").is_some();

    if ids.text_sized {
        rec.px_text("width", expected.size.0, subject.width);
    } else {
        rec.px("width", expected.size.0, subject.width);
    }
    rec.px("height", expected.size.1, subject.height);

    // A surface as wide as its text is up to a pixel wider here than in the
    // reference, because GPUI lays a text out at its width rounded up. What
    // is beyond its right edge is that much further from its left corner,
    // which the record measures from; and in the reference's image it is
    // found from the reference's own right edge.
    let pushed = ids.text_sized && side == Side::Right;
    let excess = subject.width - expected.size.0;
    let wanted_rect = PixelRect::new(
        0,
        0,
        expected.size.0.round() as i64,
        expected.size.1.round() as i64,
    );

    let model = BoxModel::from_style(style, subject.rect(), subject.ground);
    let fill = check_fill(rec, view, &model, "backgroundColor");
    // A stroke is read through the middle of its side, and the arrow is drawn
    // over the middle of the side it is on, in the reference as here.
    let sides: Vec<Side> = Side::ALL
        .into_iter()
        .filter(|candidate| !(has_arrow && *candidate == side))
        .collect();
    check_strokes_on(rec, view, &model, fill, "", &sides);
    check_radii(rec, view, &model, "");
    check_drop_shadow(rec, view, style, reference, subject.rect(), subject.ground);

    // The trigger, which the record places from the surface's corner.
    let trigger = capture.element(ids.trigger).map(|trigger| {
        Rect::new(
            trigger.x - surface.x,
            trigger.y - surface.y,
            trigger.width,
            trigger.height,
        )
    });
    match (expected.part_record("trigger"), trigger) {
        (Some(record), Some(trigger)) => {
            if let Some((x, y)) = record.position {
                // The surface is centred on its trigger, on whole pixels in
                // GPUI and wherever the text's width puts it in the browser.
                let (along, across) = match side {
                    Side::Top | Side::Bottom => ("trigger.x", "trigger.y"),
                    Side::Left | Side::Right => ("trigger.y", "trigger.x"),
                };
                let (along_at, across_at) = match side {
                    Side::Top | Side::Bottom => ((x, trigger.x), (y, trigger.y)),
                    Side::Left | Side::Right => ((y, trigger.y), (x, trigger.x)),
                };
                rec.px_within(along, along_at.0, along_at.1, CENTRING_TOLERANCE);
                if pushed {
                    // The browser puts the surface's left edge on a whole
                    // pixel, so its right edge, and the gap from there to
                    // the trigger, carry the fraction of its width.
                    rec.px_within(
                        across,
                        across_at.0 + excess,
                        across_at.1,
                        CENTRING_TOLERANCE,
                    );
                } else {
                    rec.px(across, across_at.0, across_at.1);
                }
            }
            rec.px("trigger.width", record.size.0, trigger.width);
            rec.px("trigger.height", record.size.1, trigger.height);
            if matches!(side, Side::Bottom | Side::Top) {
                // A trigger under or over the surface is within reach of the
                // surface's shadow along its whole width, in the reference as
                // here, so its colours are not the ones its style records:
                // they are read from the PNG.
                check_shaded_trigger(rec, view, reference, trigger, side);
            } else {
                let trigger_fill = check_part_paint(
                    rec,
                    &subject,
                    "trigger",
                    &record.style,
                    trigger,
                    subject.ground,
                    // The side that faces the surface is under the edge of
                    // its shadow, or under the surface where the two touch.
                    &Side::ALL
                        .into_iter()
                        .filter(|candidate| *candidate != opposite(side))
                        .collect::<Vec<_>>(),
                );
                check_part_text_color(
                    rec,
                    &subject,
                    "trigger",
                    &record.style,
                    trigger,
                    trigger_fill,
                );
            }
        }
        (Some(_), None) => rec.fail("trigger", "a trigger", "not in the capture"),
        (None, _) => rec.fail("trigger", "a part of the case", "not in the manifest"),
    }

    // The arrow: the box of the rotated square, then what is painted.
    let arrow = subject.part(ids.arrow);
    match (expected.part_record("arrow"), arrow) {
        (Some(record), Some(arrow)) => {
            if let Some((x, y)) = record.position {
                let (along, across) = match side {
                    Side::Top | Side::Bottom => (("arrow.x", x, arrow.x), ("arrow.y", y, arrow.y)),
                    Side::Left | Side::Right => (("arrow.y", y, arrow.y), ("arrow.x", x, arrow.x)),
                };
                rec.px_within(along.0, along.1, along.2, CENTRING_TOLERANCE);
                let pushed_by = if pushed { excess } else { 0. };
                rec.px_within(across.0, across.1 + pushed_by, across.2, LAYOUT_UNIT_SLACK);
            }
            rec.px_within("arrow.width", record.size.0, arrow.width, LAYOUT_UNIT_SLACK);
            rec.px_within(
                "arrow.height",
                record.size.1,
                arrow.height,
                LAYOUT_UNIT_SLACK,
            );

            // How far the trigger is: the arrow is read up to it.
            let gap = trigger.map_or(arrow.height / 2., |trigger| match side {
                Side::Bottom => trigger.y - subject.height,
                Side::Top => -trigger.bottom(),
                Side::Right => trigger.x - subject.width,
                Side::Left => -trigger.right(),
            });
            let reach = (arrow.width / 2.).round() as i64;
            let shape = expected.part("arrowShape").map(|(_, style)| style);
            let shape_fill = shape.as_ref().map_or(fill, |shape| {
                over(css_color(shape, "backgroundColor"), fill)
            });
            // One pixel past the surface's edge, on the arrow's axis.
            rec.color(
                "arrowShape.backgroundColor",
                shape_fill,
                at(view, subject.rect(), side, 0, 1),
                0,
            );
            if let Some(shape) = &shape {
                let stroke = css_color(shape, "borderTopColor");
                if stroke[3] > 0 && over(stroke, shape_fill) != shape_fill {
                    check_outline_color(
                        rec,
                        view,
                        "arrowShape.borderTopColor",
                        beyond(subject.rect(), side, reach + 2, gap.round() as i64),
                        shape_fill,
                        over(stroke, shape_fill),
                    );
                }
            }
            match reference {
                Some(reference) => {
                    check_arrow_shape(
                        rec,
                        view,
                        &reference.view(),
                        subject.rect(),
                        wanted_rect,
                        side,
                        reach,
                        gap.round() as i64,
                    );
                    // Beside the arrow the shadow is the arrow's as much as
                    // the surface's: a shadow that did not follow the arrow
                    // would be lighter here.
                    let depth = reach / 2;
                    for (name, along) in [("before", -(reach + 3)), ("after", reach + 3)] {
                        rec.png_color(
                            &format!("filter.{name}-arrow"),
                            at(&reference.view(), wanted_rect, side, along, depth),
                            at(view, subject.rect(), side, along, depth),
                            SHADOW_TOLERANCE,
                        );
                    }
                }
                None => rec.png_skipped("arrow.ink"),
            }
        }
        (Some(_), None) => rec.fail("arrow", "an arrow", "not in the capture"),
        (None, Some(_)) => rec.fail("arrow", "no arrow", "one in the capture"),
        (None, None) => {}
    }

    // The surface's box in the capture's image, which has the canvas kept
    // around the stage before it.
    let device = |value: f32| (value * capture.scale).round() as i64;
    let rect = PixelRect::new(
        device(capture.origin.0 + surface.x),
        device(capture.origin.1 + surface.y),
        device(surface.width),
        device(surface.height),
    );
    Some((subject, rect))
}

/// Checks the colour of the arrow's outline, a one-pixel line at 45 degrees.
///
/// Such a line covers at most nine tenths of any pixel it crosses, and less
/// when it does not run through the pixels' centres, so no pixel of it has
/// the stroke's full colour unless the tip happens to land on one. The most
/// covered pixel is checked to be the stroke's colour over the fill, at no
/// less than seven tenths.
fn check_outline_color(
    rec: &mut Recorder,
    view: &View<'_>,
    property: &str,
    region: PixelRect,
    fill: Rgba<u8>,
    stroke: Rgba<u8>,
) {
    let describe = |coverage: f32| {
        format!(
            "{} at {:.0}% or more",
            crate::checks::rgb(stroke),
            coverage * 100.
        )
    };
    const LEAST: f32 = 0.7;
    let Some(peak) = fluent_snapshot::ink_peak(view, region, fill) else {
        rec.text(property, describe(LEAST), "no outline");
        return;
    };
    // The coverage the strongest channel implies, and whether the others
    // agree with it.
    let channel = (0..3)
        .max_by_key(|channel| stroke[*channel].abs_diff(fill[*channel]))
        .unwrap_or(0);
    let span = stroke[channel] as f32 - fill[channel] as f32;
    let coverage = ((peak[channel] as f32 - fill[channel] as f32) / span).clamp(0., 1.);
    let mixed = Rgba([0, 1, 2, 3].map(|index| {
        if index == 3 {
            255
        } else {
            (fill[index] as f32 + (stroke[index] as f32 - fill[index] as f32) * coverage).round()
                as u8
        }
    }));
    let pass = coverage >= LEAST && distance(peak, mixed) <= TEXT_COLOR_TOLERANCE;
    rec.text(
        property,
        describe(LEAST),
        if pass {
            describe(LEAST)
        } else {
            format!("{} ({:.0}%)", crate::checks::rgb(peak), coverage * 100.)
        },
    );
}

/// Checks a trigger that lies in the surface's shadow against the reference
/// PNG: its fill beside the label, its stroke on the three sides away from
/// the surface, and the label's colour. `side` is the side of the surface the
/// trigger is on.
pub fn check_shaded_trigger(
    rec: &mut Recorder,
    view: &View<'_>,
    reference: Option<&Reference>,
    trigger: Rect,
    side: Side,
) {
    let rect = pixels(trigger);
    let middle = (rect.x + rect.width / 2, rect.y + rect.height / 2);
    let far = if side == Side::Bottom {
        ("trigger.strokeBottom", (middle.0, rect.bottom() - 1))
    } else {
        ("trigger.strokeTop", (middle.0, rect.y))
    };
    let fill_at = (rect.x + 4, middle.1);
    let points = [
        ("trigger.backgroundColor", fill_at),
        ("trigger.strokeLeft", (rect.x, middle.1)),
        ("trigger.strokeRight", (rect.right() - 1, middle.1)),
        far,
    ];
    let Some(reference) = reference else {
        for (property, _) in points {
            rec.png_skipped(property);
        }
        rec.png_skipped("trigger.color");
        return;
    };
    let wanted = reference.view();
    for (property, (x, y)) in points {
        rec.png_color(
            property,
            wanted.pixel(x, y),
            view.pixel(x, y),
            SHADOW_TOLERANCE,
        );
    }
    // The label: its most covered pixel in each image, read against that
    // image's own fill.
    let label = |view: &View<'_>| {
        let ground = view.pixel(fill_at.0, fill_at.1)?;
        fluent_snapshot::ink_peak(view, rect.inset(2), ground)
    };
    rec.png_color(
        "trigger.color",
        label(&wanted),
        label(view),
        TEXT_COLOR_TOLERANCE,
    );
}

fn opposite(side: Side) -> Side {
    match side {
        Side::Top => Side::Bottom,
        Side::Bottom => Side::Top,
        Side::Left => Side::Right,
        Side::Right => Side::Left,
    }
}

/// The pixel `depth` pixels past `side` of `rect` (1 is the first outside)
/// and `along` pixels from the middle of that side.
fn point(rect: PixelRect, side: Side, along: i64, depth: i64) -> (i64, i64) {
    let middle_x = rect.x + rect.width / 2;
    let middle_y = rect.y + rect.height / 2;
    match side {
        Side::Bottom => (middle_x + along, rect.bottom() + depth - 1),
        Side::Top => (middle_x + along, rect.y - depth),
        Side::Right => (rect.right() + depth - 1, middle_y + along),
        Side::Left => (rect.x - depth, middle_y + along),
    }
}

fn at(view: &View<'_>, rect: PixelRect, side: Side, along: i64, depth: i64) -> Option<Rgba<u8>> {
    let (x, y) = point(rect, side, along, depth);
    view.pixel(x, y)
}

/// The strip past `side` of `rect` that an arrow can be in: `half` pixels
/// either way from the middle of the side, `depth` pixels out.
fn beyond(rect: PixelRect, side: Side, half: i64, depth: i64) -> PixelRect {
    let first = point(rect, side, -half, 1);
    let last = point(rect, side, half, depth.max(1));
    PixelRect::new(
        first.0.min(last.0),
        first.1.min(last.1),
        (first.0 - last.0).abs() + 1,
        (first.1 - last.1).abs() + 1,
    )
}

/// The least an arrow must stand out from the shadow around it, in levels of
/// its strongest channel, for its outline to be found as ink.
///
/// An arrow in the canvas's own colour, on the side of the surface the
/// shadow barely reaches, differs from what is around it by a handful of
/// levels, and where its ink would be said to end turns on one of them.
const CLEAR_ARROW: u8 = 24;

/// Compares the arrow past `side` of the surface with the reference's.
///
/// Where the arrow stands out, where its ink is has to agree to a pixel.
/// Where it does not, every pixel of the strip it is in has to be within the
/// shadow's tolerance of what the reference has there or beside it: the same
/// test, without first deciding which pixels are the arrow.
#[allow(clippy::too_many_arguments)]
fn check_arrow_shape(
    rec: &mut Recorder,
    view: &View<'_>,
    wanted: &View<'_>,
    rect: PixelRect,
    wanted_rect: PixelRect,
    side: Side,
    reach: i64,
    gap: i64,
) {
    let contrast = |view: &View<'_>, rect: PixelRect| {
        (1..=gap.max(1))
            .flat_map(|depth| {
                let ground = at(view, rect, side, -(reach + 6), depth);
                (-(reach + 2)..=reach + 2).filter_map(move |along| {
                    Some(distance(at(view, rect, side, along, depth)?, ground?))
                })
            })
            .max()
            .unwrap_or(0)
    };
    if contrast(wanted, wanted_rect) >= CLEAR_ARROW {
        // Each image's ink is found from its own surface's edge, and said
        // where it is from this one's.
        let moved = (
            rect.right() - wanted_rect.right(),
            rect.bottom() - wanted_rect.bottom(),
        );
        let moved = match side {
            Side::Right => (moved.0, 0),
            Side::Bottom => (0, moved.1),
            Side::Left | Side::Top => (0, 0),
        };
        let found = arrow_ink(view, rect, side, reach, gap);
        let wanted = arrow_ink(wanted, wanted_rect, side, reach, gap)
            .map(|ink| PixelRect::new(ink.x + moved.0, ink.y + moved.1, ink.width, ink.height));
        rec.ink("arrow.ink", wanted, found);
        return;
    }
    // An edge of the arrow is not on the same fraction of a pixel in both
    // images, so a pixel on it is the arrow's colour in one, the shadow's in
    // the other, or a mix of the two in either. A pixel agrees when it lies
    // between the lightest and the darkest of the other image's pixels there
    // and one pixel around: `within` is the nearest colour to it that does.
    let within = |pixel: Rgba<u8>, other: &View<'_>, rect: PixelRect, along: i64, depth: i64| {
        let around: Vec<Rgba<u8>> = (-1..=1)
            .flat_map(|across| (-1..=1).map(move |out| (across, out)))
            .filter_map(|(across, out)| at(other, rect, side, along + across, depth + out))
            .collect();
        if around.is_empty() {
            return None;
        }
        let mut nearest = pixel;
        for channel in 0..3 {
            let low = around.iter().map(|other| other[channel]).min()?;
            let high = around.iter().map(|other| other[channel]).max()?;
            nearest[channel] = pixel[channel].clamp(low, high);
        }
        Some(nearest)
    };
    let worst = (1..=gap.max(1))
        .flat_map(|depth| (-(reach + 2)..=reach + 2).map(move |along| (along, depth)))
        .flat_map(|(along, depth)| {
            let wanted_here = at(wanted, wanted_rect, side, along, depth);
            let found_here = at(view, rect, side, along, depth);
            [
                wanted_here
                    .and_then(|pixel| Some((pixel, within(pixel, view, rect, along, depth)?))),
                found_here.and_then(|pixel| {
                    Some((within(pixel, wanted, wanted_rect, along, depth)?, pixel))
                }),
            ]
        })
        .flatten()
        .max_by_key(|(wanted, found)| distance(*wanted, *found));
    match worst {
        Some((wanted, found)) => {
            rec.png_color("arrow.pixels", Some(wanted), Some(found), SHADOW_TOLERANCE)
        }
        None => rec.fail(
            "arrow.pixels",
            "the strip past the surface",
            "not in the capture",
        ),
    }
}

/// Where the arrow shows past `side` of the surface.
///
/// The arrow lies on the surface's drop shadow, which fades with the distance
/// from the surface, so each row out from the edge is read against the canvas
/// in that same row, to the side of anything the arrow could cover. In high
/// contrast the arrow's fill is the canvas's colour and its outline is what
/// is found.
fn arrow_ink(
    view: &View<'_>,
    rect: PixelRect,
    side: Side,
    reach: i64,
    gap: i64,
) -> Option<PixelRect> {
    let beside = reach + 6;
    let differences: Vec<(i64, i64, u8)> = (1..=gap.max(1))
        .flat_map(|depth| {
            let ground = at(view, rect, side, -beside, depth);
            (-(reach + 2)..=reach + 2).filter_map(move |along| {
                let pixel = at(view, rect, side, along, depth)?;
                Some((along, depth, distance(pixel, ground?)))
            })
        })
        .collect();
    let peak = differences
        .iter()
        .map(|(_, _, difference)| *difference)
        .max()?;
    let threshold = (peak / 3).max(4);
    let ink: Vec<(i64, i64)> = differences
        .iter()
        .filter(|(_, _, difference)| *difference > threshold)
        .map(|(along, depth, _)| point(rect, side, *along, *depth))
        .collect();
    let left = ink.iter().map(|(x, _)| *x).min()?;
    let top = ink.iter().map(|(_, y)| *y).min()?;
    let right = ink.iter().map(|(x, _)| *x).max()?;
    let bottom = ink.iter().map(|(_, y)| *y).max()?;
    Some(PixelRect::new(
        left,
        top,
        right - left + 1,
        bottom - top + 1,
    ))
}

/// Checks the shadow a `filter: drop-shadow(...)` casts under the surface.
///
/// It is read just under the bottom edge near the left corner, which is
/// clear of an arrow and of a trigger below: the trigger is the narrower, or
/// stands off from the surface. Where the reference's PNG is at hand the
/// shadow's tint there is compared with it.
fn check_drop_shadow(
    rec: &mut Recorder,
    view: &View<'_>,
    style: &reference::Style,
    reference: Option<&Reference>,
    rect: PixelRect,
    ground: Rgba<u8>,
) {
    let Some(filter) = style
        .get("filter")
        .filter(|value| value.contains("drop-shadow"))
    else {
        return;
    };
    // A black shadow on a black canvas is there and cannot be seen.
    let visible = filter
        .split("drop-shadow(")
        .filter_map(|layer| {
            reference::parse_color(layer.split(") ").next()?.trim()).or_else(|| {
                let end = layer.find(')')?;
                reference::parse_color(&layer[..=end])
            })
        })
        .any(|color| {
            color[3] > 0 && over(Rgba([color[0], color[1], color[2], 255]), ground) != ground
        });
    if !visible {
        return;
    }
    let inset = length(style, "borderBottomLeftRadius").round() as i64 + 4;
    let below = (rect.x + inset, rect.bottom());
    let describe = |present: bool| if present { "a shadow below" } else { "none" };
    rec.text(
        "filter",
        describe(true),
        describe(
            view.pixel(below.0, below.1)
                .is_some_and(|below| below != ground),
        ),
    );
    match reference {
        Some(reference) => rec.png_color(
            "filter.below",
            reference.view().pixel(below.0, below.1),
            view.pixel(below.0, below.1),
            SHADOW_TOLERANCE,
        ),
        None => rec.png_skipped("filter.below"),
    }
}
