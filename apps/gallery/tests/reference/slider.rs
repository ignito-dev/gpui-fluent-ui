//! Slider cases.

use fluent_gallery::case::Case;
use fluent_gallery::pages::Page;
use fluent_snapshot::reference::{Reference, Style, parse_box_shadows};
use fluent_snapshot::{Rect, Side, edge_run};
use gpui_fluent_ui::component::slider::part;
use gpui_fluent_ui::theme::FluentAppearance;
use image::Rgba;

use crate::checks::{
    ARC_TOLERANCE, BoxModel, CaseResult, Expected, Fit, Placing, Recorder, Subject, check_ink_box,
    check_outside, check_part_box, check_radii, check_ring, css_color, has_border, length,
    normalized, over, pixels, pseudo_rect, rgb, tolerance_for,
};
use crate::suite::{self, Worker};

/// Canvas kept round a specimen: a vertical slider's focus ring is 6px
/// outside it and 2px wide, and the pixels past the ring are read too.
const PADDING: f32 = 12.;

/// One slider case: the specimen in the state its case names, checked whole.
pub fn case(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
) -> CaseResult {
    let name = case.name().clone();
    let spec = suite::spec(theme, case).padding(PADDING);
    let capture = worker.capture(spec, page, case);
    suite::checked(case, theme, capture, |rec, subject, expected, reference| {
        check(rec, subject, expected, reference, &name)
    })
}

/// The rail's paint, read from its `linear-gradient`: the colour from the
/// minimum to the value, the colour after it, and where the value is, as a
/// fraction of the rail.
struct RailPaint {
    filled: Rgba<u8>,
    rest: Rgba<u8>,
    stop: f32,
}

impl RailPaint {
    /// `linear-gradient(90deg, A 0%, A 50%, B 50%)`, as the browser writes
    /// the computed value.
    fn parse(style: &Style) -> Option<Self> {
        let image = style.get("backgroundImage")?;
        let inner = image.strip_prefix("linear-gradient(")?.strip_suffix(')')?;
        // The colours are `rgb(…)`, whose commas are inside parentheses.
        let mut parts = Vec::new();
        let (mut depth, mut start) = (0, 0);
        for (index, character) in inner.char_indices() {
            match character {
                '(' => depth += 1,
                ')' => depth -= 1,
                ',' if depth == 0 => {
                    parts.push(inner[start..index].trim());
                    start = index + 1;
                }
                _ => {}
            }
        }
        parts.push(inner[start..].trim());
        let stop = |part: &str| -> Option<(Rgba<u8>, f32)> {
            let (color, percent) = part.rsplit_once(' ')?;
            let percent: f32 = percent.strip_suffix('%')?.parse().ok()?;
            let mut one = Style::new();
            one.insert("color".into(), color.to_string());
            Some((css_color(&one, "color"), percent / 100.))
        };
        // The direction first, then the three stops.
        let (filled, _) = stop(parts.get(1)?)?;
        let (_, value) = stop(parts.get(2)?)?;
        let (rest, _) = stop(parts.get(3)?)?;
        Some(Self {
            filled,
            rest,
            stop: value,
        })
    }
}

/// The step of the rail's marks, as a fraction of the marks' box: the `25%`
/// of `repeating-linear-gradient(90deg, … calc(25% - 1px), …)`. `None` for a
/// rail without marks.
fn mark_period(style: &Style) -> Option<f32> {
    let image = style.get("backgroundImage")?;
    let after = image
        .strip_prefix("repeating-linear-gradient(")?
        .split_once("calc(")?
        .1;
    let percent: f32 = after.split_once('%')?.0.trim().parse().ok()?;
    Some(percent / 100.)
}

/// Checks one slider against the reference's record of it.
fn check(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
    name: &str,
) {
    let view = &subject.view;
    let vertical = name.contains("/vertical/");
    let ground = subject.ground;

    rec.px("width", expected.size.0, subject.width);
    rec.px("height", expected.size.1, subject.height);

    // The thumb's place along the rail is the value's, which falls on half a
    // pixel in the middle of the range.
    let thumb_fit = if vertical {
        Fit::EXACT.y(Placing::Centred)
    } else {
        Fit::EXACT.x(Placing::Centred)
    };
    let Some((rail, rail_record)) =
        check_part_box(rec, subject, expected, "rail", part::RAIL, Fit::EXACT)
    else {
        return;
    };
    let Some((thumb, thumb_record)) =
        check_part_box(rec, subject, expected, "thumb", part::THUMB, thumb_fit)
    else {
        return;
    };

    check_rail(
        rec,
        subject,
        expected,
        rail,
        &rail_record.style,
        thumb,
        vertical,
    );
    check_thumb(rec, subject, expected, thumb, &thumb_record.style);

    // The hidden input is the reference's hit target: the slider's length,
    // and the thumb's breadth across it. Here the whole slider takes the
    // pointer, so the input is checked as the band of it the thumb moves in.
    if let Some(input) = expected.part_record("input") {
        let (x, y) = input.position.unwrap_or_default();
        let band = if vertical {
            Rect::new(thumb.x, 0., thumb.width, subject.height)
        } else {
            Rect::new(0., thumb.y, subject.width, thumb.height)
        };
        rec.px("input.x", x, band.x);
        rec.px("input.y", y, band.y);
        rec.px("input.width", input.size.0, band.width);
        rec.px("input.height", input.size.1, band.height);
    }

    // Where everything the slider paints is, against the reference PNG: the
    // rail's rounded ends and the thumb at the value's place, to a pixel.
    check_ink_box(rec, view, reference, "ink", subject.rect(), (0, 0));

    // Fluent draws the focus ring as the root's `::after`: inside a
    // horizontal slider at its ends, outside a vertical one at its sides.
    let ring = expected.after.as_ref().filter(|after| has_border(after));
    let root = subject.rect();
    match ring {
        Some(after) => check_ring(
            rec,
            view,
            after,
            pseudo_rect(after, root),
            ground,
            "focusRing.",
        ),
        None => {
            let model = BoxModel::from_style(&expected.style, root, ground);
            check_outside(rec, view, &model, "");
        }
    }
}

/// Checks the rail: its two colours either side of the value, its outline,
/// and its step marks or their absence. Each is read where the thumb is not.
fn check_rail(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    rail: Rect,
    style: &Style,
    thumb: Rect,
    vertical: bool,
) {
    let view = &subject.view;
    let ground = subject.ground;
    let Some(paint) = RailPaint::parse(style) else {
        rec.fail("rail.backgroundImage", "a two-colour gradient", "none read");
        return;
    };
    let rail_px = pixels(rail);
    let length = if vertical {
        rail_px.height
    } else {
        rail_px.width
    };
    // Positions along the rail are counted from the minimum's end, which is
    // the bottom of a vertical rail. The thumb covers these, with a pixel to
    // spare at each end.
    let (thumb_start, thumb_end) = if vertical {
        let top = thumb.y.floor() as i64 - rail_px.y - 1;
        let bottom = thumb.bottom().ceil() as i64 - rail_px.y + 1;
        (length - bottom, length - top)
    } else {
        (
            thumb.x.floor() as i64 - rail_px.x - 1,
            thumb.right().ceil() as i64 - rail_px.x + 1,
        )
    };
    let clear = |at: i64| at < thumb_start || at >= thumb_end;
    // The pixel `at` along the rail, on its middle line.
    let pixel_at = |at: i64| {
        let (side, along) = if vertical {
            (Side::Bottom, rail_px.width / 2)
        } else {
            (Side::Left, rail_px.height / 2)
        };
        edge_run(view, rail_px, side, along, at, at + 1)[0]
    };

    // The two colours: a few pixels in from each end, and either side of the
    // thumb, wherever the thumb leaves the rail showing. The ends themselves
    // are rounded, so the samples keep the radius clear.
    let radius = length.min(rail_px.width.min(rail_px.height)) / 2 + 1;
    let samples = [
        radius,
        length / 4,
        thumb_start - 2,
        thumb_end + 1,
        length * 3 / 4,
        length - 1 - radius,
    ];
    let marks = expected
        .part_record("railMarks")
        .and_then(|marks| mark_period(&marks.style));
    let mark_pixels: Vec<i64> = marks
        .map(|period| mark_positions(period, length))
        .unwrap_or_default();
    for at in samples {
        if at < radius || at > length - 1 - radius || !clear(at) || mark_pixels.contains(&at) {
            continue;
        }
        let centre = (at as f32 + 0.5) / length as f32;
        let (property, wanted) = if centre < paint.stop {
            ("rail.filled", paint.filled)
        } else {
            ("rail.rest", paint.rest)
        };
        rec.color(
            &format!("{property}@{at}"),
            over(wanted, ground),
            pixel_at(at),
            tolerance_for(wanted),
        );
    }

    // The outline: a pixel round the rail, transparent except in high
    // contrast. It is read on the rail's two long sides, at a sample clear of
    // the thumb.
    let outline_color = css_color(style, "outlineColor");
    let outline_width = length_of(style, "outlineWidth");
    let outline = (style
        .get("outlineStyle")
        .is_some_and(|value| value != "none")
        && outline_color[3] > 0)
        .then(|| (outline_width, over(outline_color, ground)));
    let at = if clear(radius + 1) {
        radius + 1
    } else {
        length - 2 - radius
    };
    let wanted: Vec<(i64, Rgba<u8>)> = normalized(outline.into_iter().collect(), ground);
    let describe = |strokes: &[(i64, Rgba<u8>)]| match strokes {
        [] => "none".to_string(),
        strokes => strokes
            .iter()
            .map(|(width, color)| format!("{width}px {}", rgb(*color)))
            .collect::<Vec<_>>()
            .join(", "),
    };
    let across_sides = if vertical {
        [Side::Left, Side::Right]
    } else {
        [Side::Top, Side::Bottom]
    };
    // `edge_run` counts along a long side from its top or its left.
    let along = if vertical { length - 1 - at } else { at };
    let mut found = describe(&wanted);
    for side in across_sides {
        let mut run = edge_run(view, rail_px, side, along, -3, 0);
        run.reverse();
        let expected_run = wanted
            .iter()
            .flat_map(|(width, color)| std::iter::repeat_n(*color, *width as usize))
            .chain(std::iter::repeat(ground))
            .take(run.len());
        let pass = run
            .iter()
            .zip(expected_run)
            .all(|(found, wanted)| *found == Some(wanted));
        if !pass {
            found = format!(
                "{} on the {} side",
                run.iter()
                    .map(|pixel| pixel.map_or("none".to_string(), rgb))
                    .collect::<Vec<_>>()
                    .join(", "),
                side.css().to_lowercase()
            );
            break;
        }
    }
    rec.text("rail.outline", describe(&wanted), found);

    // The step marks: a pixel of the page's colour at each step, and none on
    // a rail without them.
    match marks {
        Some(_) => {
            for (index, at) in mark_pixels.iter().copied().enumerate() {
                if !clear(at) || !clear(at - 1) || !clear(at + 1) {
                    continue;
                }
                rec.color(&format!("railMarks.{}", index + 1), ground, pixel_at(at), 0);
                // One pixel wide: the rail's colour either side of it.
                for neighbour in [at - 1, at + 1] {
                    let paint_at = (neighbour as f32 + 0.5) / length as f32;
                    let wanted = if paint_at < paint.stop {
                        paint.filled
                    } else {
                        paint.rest
                    };
                    rec.color(
                        &format!("railMarks.{}@{neighbour}", index + 1),
                        over(wanted, ground),
                        pixel_at(neighbour),
                        tolerance_for(wanted),
                    );
                }
            }
        }
        None => {
            // Only where the rail's own colour is not the page's: a
            // disabled rail in high contrast is the page's black.
            let rail_at = |at: i64| {
                let paint_at = (at as f32 + 0.5) / length as f32;
                over(
                    if paint_at < paint.stop {
                        paint.filled
                    } else {
                        paint.rest
                    },
                    ground,
                )
            };
            let gaps = (radius..length - radius)
                .filter(|at| clear(*at))
                .filter(|at| rail_at(*at) != ground)
                .filter(|at| pixel_at(*at) == Some(ground))
                .count();
            rec.text(
                "railMarks",
                "none",
                if gaps == 0 {
                    "none".to_string()
                } else {
                    format!("{gaps} pixels of the page's colour")
                },
            );
        }
    }
}

/// The pixels along a rail of `length` pixels, counted from its minimum's
/// end, that a mark of `period` covers: the marks' box reaches a pixel past
/// either end of the rail, every period of it ends with a pixel of the page's
/// colour, and a browser fills a gradient's pixel by the colour at its
/// centre.
fn mark_positions(period: f32, length: i64) -> Vec<i64> {
    let span = (length + 2) as f32;
    let steps = (1. / period).round() as i64;
    (1..=steps)
        .filter_map(|step| {
            // The mark is `[reach - 1, reach)` from the marks' start, a pixel
            // before the rail's.
            let reach = span * period * step as f32 - 1.;
            let pixel = (reach - 1. - 0.5).ceil() as i64;
            (0..length).contains(&pixel).then_some(pixel)
        })
        .collect()
}

fn length_of(style: &Style, property: &str) -> i64 {
    length(style, property).round() as i64
}

/// Checks the thumb: its stroke, the ring of the page's colour inside it,
/// and its middle in the thumb's colour.
///
/// The reference's thumb is a disc in the thumb's colour with an inset
/// `box-shadow` ring in the page's colour, under its `::before`'s 1px
/// stroke: from the edge in, the stroke, the rest of the ring, then the
/// middle. The small thumb's ring is 3.2px, so the pixel after its three
/// whole ones is the ring's edge, a blend of the ring and the middle, in the
/// reference as here; the middle is read from the pixel after that.
fn check_thumb(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    thumb: Rect,
    style: &Style,
) {
    let view = &subject.view;
    let ground = subject.ground;
    let Some(inner) = expected.part_record("thumbInner") else {
        rec.fail("thumbInner", "a part of the case", "not in the manifest");
        return;
    };
    let model = BoxModel::from_style(style, pixels(thumb), ground);
    let Some(shadow) = style
        .get("boxShadow")
        .and_then(|value| parse_box_shadows(value))
        .and_then(|shadows| shadows.into_iter().find(|shadow| shadow.inset))
    else {
        rec.fail("thumb.boxShadow", "an inset ring", "none read");
        return;
    };
    let ring_color = over(shadow.color, model.fill);
    let whole = shadow.spread.floor() as i64;
    let edge = shadow.spread - whole as f32 > 0.01;
    let border = length_of(&inner.style, "borderTopWidth");
    let border_color = over(css_color(&inner.style, "borderTopColor"), ring_color);
    let strokes = normalized(
        vec![(border, border_color), (whole - border, ring_color)],
        model.fill,
    );
    // The middle is read at the thumb's centre too.
    let centre = (
        (thumb.x + thumb.width / 2.).floor() as i64,
        (thumb.y + thumb.height / 2.).floor() as i64,
    );
    rec.color(
        "thumb.backgroundColor",
        model.fill,
        view.pixel(centre.0, centre.1),
        model.fill_tolerance,
    );
    let rect = pixels(thumb);
    for side in Side::ALL {
        let along = match side {
            Side::Top | Side::Bottom => rect.width / 2,
            Side::Left | Side::Right => rect.height / 2,
        };
        let total: i64 = strokes.iter().map(|(width, _)| width).sum();
        let read = edge_run(view, rect, side, along, 0, whole + i64::from(edge) + 2);
        let mut found = read.iter();
        // Every side of a disc is an arc.
        let near = |found: Option<&Option<Rgba<u8>>>, wanted: Rgba<u8>| {
            found
                .copied()
                .flatten()
                .is_some_and(|found| distance(found, wanted) <= ARC_TOLERANCE)
        };
        let mut pass = strokes
            .iter()
            .flat_map(|(width, color)| std::iter::repeat_n(*color, *width as usize))
            .chain(std::iter::repeat_n(model.fill, (whole - total) as usize))
            .all(|wanted| near(found.next(), wanted));
        if edge {
            pass &= found
                .next()
                .copied()
                .flatten()
                .is_some_and(|found| between(found, ring_color, model.fill));
        }
        pass &= (0..2).all(|_| near(found.next(), model.fill));
        let mut wanted = describe(&strokes);
        if edge {
            wanted.push_str(&format!(
                ", then a pixel between {} and {}",
                rgb(ring_color),
                rgb(model.fill)
            ));
        }
        let actual = if pass {
            wanted.clone()
        } else {
            read.iter()
                .map(|pixel| pixel.map_or("none".to_string(), rgb))
                .collect::<Vec<_>>()
                .join(", ")
        };
        rec.text(&format!("thumb.stroke{}", side.css()), wanted, actual);
    }
    check_radii(rec, view, &model, "thumb.");
}

fn describe(strokes: &[(i64, Rgba<u8>)]) -> String {
    strokes
        .iter()
        .map(|(width, color)| format!("{width}px {}", rgb(*color)))
        .collect::<Vec<_>>()
        .join(", then ")
}

/// The largest difference in any channel.
fn distance(a: Rgba<u8>, b: Rgba<u8>) -> u8 {
    (0..3).map(|i| a[i].abs_diff(b[i])).max().unwrap_or(0)
}

/// Whether `found` lies between `a` and `b` in every channel, give or take
/// the arc's tolerance: a pixel the edge between them crosses.
fn between(found: Rgba<u8>, a: Rgba<u8>, b: Rgba<u8>) -> bool {
    (0..3).all(|i| {
        let (low, high) = (a[i].min(b[i]), a[i].max(b[i]));
        found[i] >= low.saturating_sub(ARC_TOLERANCE)
            && found[i] <= high.saturating_add(ARC_TOLERANCE)
    })
}
