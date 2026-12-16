//! Avatar cases.

use std::rc::Rc;

use fluent_gallery::case::Case;
use fluent_gallery::pages::Page;
use fluent_snapshot::reference::{Reference, Style};
use fluent_snapshot::{Capture, PixelRect, Side, View, ink_box, ink_peak};
use gpui_fluent_ui::component::avatar::part;
use gpui_fluent_ui::theme::FluentAppearance;
use image::Rgba;

use crate::badge::check_glyph_color;
use crate::checks::{
    BLEND_TOLERANCE, BoxModel, CaseResult, Expected, Fit, Recorder, Subject, TEXT_COLOR_TOLERANCE,
    check_fill, check_ink_box, check_ink_color, check_part_box, check_radii, check_strokes,
    check_strokes_on, css_color, distance, length, over, pixels,
};
use crate::suite::{self, Worker};

/// One avatar case: the avatar alone, at rest.
pub fn case(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
) -> CaseResult {
    // The largest ring is 8px out from the avatar, which is all the suite's
    // padding, and its shadow reaches further: the canvas is wider here.
    let spec = suite::spec(theme, case).padding(CANVAS);
    let capture = worker.capture(spec, page, case);
    // `Subject::element` takes the case's id as a `&'static str`, as a
    // component's part ids are. A case's name lives as long as the suite.
    let id: &'static str = Box::leak(case.name().to_string().into_boxed_str());
    suite::checked_in(
        case,
        theme,
        capture.map(Rc::new),
        |rec, capture, expected, reference| check(rec, capture, expected, reference, id),
    )
}

/// The canvas kept round an avatar in its capture: the reach of the widest
/// ring, 8px, and as much again for the shadow below it.
const CANVAS: f32 = 16.;

/// How far a length of an inactive avatar may be from the reference's, in
/// pixels at 1x.
///
/// An inactive avatar is drawn at seven eighths of its size, which is a
/// fraction of a pixel at most sizes: a 20px avatar is 17.5px. GPUI puts
/// every box's edges on whole pixels after layout (gpui-pre 0.3.16
/// `src/taffy.rs:665`, `layout_bounds`), which moves an edge by half a pixel
/// at most.
const SNAPPED: f32 = 0.5;

/// The reference's picture, `reference/src/sections/avatar.jsx`: a square
/// of this colour, with a figure in the other, centred on (64, 52) of its
/// 128 at a radius of 24 for the head.
const PICTURE_GROUND: Rgba<u8> = Rgba([0x2a, 0x6f, 0x97, 255]);
const PICTURE_FIGURE: Rgba<u8> = Rgba([0xf4, 0xd5, 0x8d, 255]);

/// How far a pixel of the picture may be from the colour it is drawn in, in
/// levels per channel, where the picture is one colour all round it.
///
/// The picture is an SVG, rasterized by resvg for GPUI and by Skia for
/// Chromium, at the avatar's size, and then resampled to it: neither leaves
/// a flat area's colour quite exact.
const PICTURE_TOLERANCE: u8 = 2;

/// Checks one case; returns the case's box in the capture, for the image.
fn check(
    rec: &mut Recorder,
    capture: &Capture,
    expected: &Expected,
    reference: Option<&Reference>,
    id: &'static str,
) -> Option<PixelRect> {
    let ground = capture.canvas;
    let Some(subject) = Subject::element(capture, id, ground) else {
        rec.fail(
            "case",
            "the avatar",
            format!("no element observed as `{id}`"),
        );
        return None;
    };
    let view = &subject.view;
    let inactive = id.contains("/inactive/");
    let length_check = |rec: &mut Recorder, property: &str, expected: f32, actual: f32| {
        if inactive {
            rec.px_within(property, expected, actual, SNAPPED);
        } else {
            rec.px(property, expected, actual);
        }
    };
    length_check(rec, "width", expected.size.0, subject.width);
    length_check(rec, "height", expected.size.1, subject.height);

    let icon = expected.part_record("icon").is_some();
    let image = expected.part_record("image").is_some();
    let badge = expected.part_record("badge").is_some();
    let (disc_name, disc_id) = if icon {
        ("icon", part::ICON)
    } else {
        ("initials", part::INITIALS)
    };

    // The disc.
    let Some(record) = expected.part_record(disc_name) else {
        rec.fail(disc_name, "a part of the case", "not in the manifest");
        return None;
    };
    let Some(disc) = subject.part(disc_id) else {
        rec.fail(
            disc_name,
            "a part of the avatar",
            format!("no one element observed as `{disc_id}`"),
        );
        return None;
    };
    if inactive {
        if let Some((x, y)) = record.position {
            rec.px_within(&format!("{disc_name}.x"), x, disc.x, SNAPPED);
            rec.px_within(&format!("{disc_name}.y"), y, disc.y, SNAPPED);
        }
        rec.px_within(
            &format!("{disc_name}.width"),
            record.size.0,
            disc.width,
            SNAPPED,
        );
        rec.px_within(
            &format!("{disc_name}.height"),
            record.size.1,
            disc.height,
            SNAPPED,
        );
    } else {
        check_part_box(rec, &subject, expected, disc_name, disc_id, Fit::EXACT);
    }
    let disc_rect = pixels(disc);
    let opacity = expected
        .style
        .get("opacity")
        .and_then(|value| value.parse::<f32>().ok())
        .unwrap_or(1.);
    let disc_style = scaled(&record.style, if inactive { 0.875 } else { 1. }, opacity);
    let model = BoxModel::from_style(&disc_style, disc_rect, ground);

    // What the badge takes from the corner: the region the initials or the
    // glyph is read in stops short of it.
    let badge_record = expected.part_record("badge");
    let clear_of_badge = |rect: PixelRect| match &badge_record {
        Some(badge) => {
            // The whole height, short of the badge's left edge and the cut.
            let (x, _) = badge.position.unwrap_or_default();
            let right = (x.floor() as i64 - 2).max(rect.x + 1);
            PixelRect::new(rect.x, rect.y, right - rect.x, rect.height)
        }
        None => rect,
    };

    if image {
        check_picture(rec, &subject, expected, view, ground);
    } else {
        let fill = check_fill(rec, view, &model, &format!("{disc_name}.backgroundColor"));
        if badge {
            // The bottom and right sides run into the cut; the top and left
            // are whole.
            check_strokes_on(
                rec,
                view,
                &model,
                fill,
                &format!("{disc_name}."),
                &[Side::Top, Side::Left],
            );
        } else if inactive {
            // A border drawn at seven eighths of a pixel is no whole pixel
            // of anything: the stroke is not read. The fill and the radii
            // are.
            check_radii(rec, view, &model, &format!("{disc_name}."));
        } else {
            check_strokes(rec, view, &model, fill, &format!("{disc_name}."));
            // A corner is fitted over a window that reaches past the box, and
            // a ring two pixels out, or a shadow just under the edge, is in
            // it: with either, the disc's corners are the ones its cases
            // without them read, and the ring's own corners are read below.
            if !ringed(expected) && !shadowed(expected, disc_rect, ground) {
                check_radii(rec, view, &model, &format!("{disc_name}."));
            }
        }

        // The initials or the glyph: their colour, and where their ink is
        // against the PNG.
        // The initials' line box is the font size and a glyph may overhang
        // it by a pixel; the person glyph is drawn in a box its own size.
        // An inactive disc sits up to half a pixel from the reference's
        // (`SNAPPED`), and in high contrast its edge is a white border: the
        // region keeps a pixel further in from it.
        let overhang = if icon { 0. } else { 1. };
        let region = clear_of_badge(content_band(
            disc_rect,
            length(&record.style, "fontSize") / 2. + overhang,
            if inactive { 2 } else { 1 },
        ));
        let color = css_color(&disc_style, "color");
        if icon {
            // The person glyph's strokes are thinner than a pixel at the
            // smaller sizes, in the reference too.
            check_glyph_color(rec, "icon.color", view, region, fill, color);
        } else {
            check_ink_color(
                rec,
                view,
                "initials.color",
                region,
                fill,
                color,
                TEXT_COLOR_TOLERANCE,
            );
        }
        let ground_at = fill_point(view, reference, region, fill);
        check_ink_box(
            rec,
            view,
            reference,
            &format!("{disc_name}.ink"),
            region,
            ground_at,
        );
    }

    if badge {
        check_badge(rec, &subject, expected, reference, disc_rect, ground);
    }
    check_ring(rec, &subject, expected, ground);
    check_shadow(rec, &subject, expected, disc_rect, ground);

    let origin = capture.element(id)?;
    let scale = capture.scale;
    Some(PixelRect::new(
        ((capture.origin.0 + origin.x) * scale).round() as i64,
        ((capture.origin.1 + origin.y) * scale).round() as i64,
        (origin.width * scale).round() as i64,
        (origin.height * scale).round() as i64,
    ))
}

/// A style as an inactive avatar draws it: the manifest records the style
/// before the transform scales it and before the avatar's opacity fades it.
fn scaled(style: &Style, scale: f32, opacity: f32) -> Style {
    let mut style = style.clone();
    if scale != 1. {
        for corner in ["TopLeft", "TopRight", "BottomRight", "BottomLeft"] {
            let key = format!("border{corner}Radius");
            let radius = length(&style, &key) * scale;
            style.insert(key, format!("{radius}px"));
        }
    }
    if opacity < 1. {
        for key in ["backgroundColor", "color"] {
            let Rgba([r, g, b, a]) = css_color(&style, key);
            let alpha = f32::from(a) / 255. * opacity;
            style.insert(key.to_string(), format!("rgba({r}, {g}, {b}, {alpha})"));
        }
    }
    style
}

/// Where a disc's initials or glyph are and none of its edge is: the band
/// `half` each way of the middle, and as wide as a round disc is over all
/// of that band, `margin` pixels in.
fn content_band(disc: PixelRect, half: f32, margin: i64) -> PixelRect {
    let radius = disc.width as f32 / 2.;
    let half = half.min(radius);
    let inset = (radius - (radius * radius - half * half).sqrt()).ceil() as i64 + margin;
    let top = disc.y + (radius - half).floor() as i64;
    let bottom = disc.y + (radius + half).ceil() as i64;
    PixelRect::new(disc.x + inset, top, disc.width - inset * 2, bottom - top)
}

/// A pixel of `region` that is the disc's fill in both images, to read each
/// image's ink against: of the pixels nearest the fill in the two together,
/// the first. The region's corner is not always one: at 16px the glyph's band
/// reaches the disc's edge, which in high contrast is a white border.
fn fill_point(
    view: &View<'_>,
    reference: Option<&Reference>,
    region: PixelRect,
    fill: Rgba<u8>,
) -> (i64, i64) {
    let corner = (region.x, region.y);
    let Some(reference) = reference else {
        return corner;
    };
    let theirs = reference.view();
    let off = |view: &View<'_>, x: i64, y: i64| {
        view.pixel(x, y)
            .map_or(u32::MAX / 2, |pixel| u32::from(distance(pixel, fill)))
    };
    (region.y..region.bottom())
        .flat_map(|y| (region.x..region.right()).map(move |x| (x, y)))
        .min_by_key(|&(x, y)| off(view, x, y) + off(&theirs, x, y))
        .unwrap_or(corner)
}

/// Whether the case has a ring that shows.
fn ringed(expected: &Expected) -> bool {
    expected.part_record("ring").is_some_and(|ring| {
        ring.style
            .get("opacity")
            .and_then(|value| value.parse::<f32>().ok())
            .unwrap_or(1.)
            > 0.
    })
}

/// Whether the case has a shadow that shows: one not in the page's colour.
fn shadowed(expected: &Expected, disc: PixelRect, ground: Rgba<u8>) -> bool {
    expected
        .part_record("shadow")
        .is_some_and(|record| BoxModel::from_style(&record.style, disc, ground).shadow)
}

/// The picture: its box, its two colours where each is flat, and its
/// corners, which are the avatar's shape.
fn check_picture(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    view: &View<'_>,
    ground: Rgba<u8>,
) {
    let Some((rect, record)) =
        check_part_box(rec, subject, expected, "image", part::IMAGE, Fit::EXACT)
    else {
        return;
    };
    let rect = pixels(rect);
    let at = |x: f32, y: f32| {
        view.pixel(
            rect.x + (rect.width as f32 * x) as i64,
            rect.y + (rect.height as f32 * y) as i64,
        )
    };
    // A fifth in from the top-left corner is the square's ground; the
    // middle of the head is the figure.
    rec.color(
        "image.ground",
        PICTURE_GROUND,
        at(0.2, 0.2),
        PICTURE_TOLERANCE,
    );
    rec.color(
        "image.figure",
        PICTURE_FIGURE,
        at(0.5, 52. / 128.),
        PICTURE_TOLERANCE,
    );
    let mut style = record.style.clone();
    style.insert("backgroundColor".into(), "rgb(42, 111, 151)".into());
    let model = BoxModel::from_style(&style, rect, ground);
    check_radii(rec, view, &model, "image.");
}

/// The presence badge: its box, its disc's colour, its glyph's colour and
/// ink against the PNG, and the cut that keeps the avatar off it.
fn check_badge(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
    disc: PixelRect,
    ground: Rgba<u8>,
) {
    let Some((rect, record)) =
        check_part_box(rec, subject, expected, "badge", part::BADGE, Fit::EXACT)
    else {
        return;
    };
    check_part_box(
        rec,
        subject,
        expected,
        "badgeIcon",
        part::BADGE_ICON,
        Fit::EXACT,
    );
    let view = &subject.view;
    let rect = pixels(rect);
    let disc_fill = over(css_color(&record.style, "backgroundColor"), ground);
    let glyph = over(css_color(&record.style, "color"), disc_fill);

    // The glyph: its most covered pixel, and where its ink is. Read against
    // the badge's disc, whose colour is the page's in every theme, so the
    // corners outside the disc are no ink either. The colour is read inside
    // the disc only: a ring round the avatar crosses the badge's box's
    // corners.
    //
    // At 32 the blocked, out-of-office, offline and unknown glyphs are
    // strokes about a pixel wide, round a circle or across it, and no pixel
    // of them is covered whole, in the reference PNG either: its most
    // covered pixel is 7 to 15 levels short of the glyph's colour. How nearly a renderer covers one is its own
    // (Metal peaks at 243 of 255 where the PNG has 240 and Linux 249), so
    // where the reference shows no pixel of the glyph's colour, the glyph is
    // held to the reference's peak as a hairline is (`HAIRLINE_COVERAGE`).
    // Where it shows one, as at every other size, the glyph is held to its
    // colour.
    let peak = peak_in_disc(view, rect, disc_fill);
    match reference {
        Some(reference) => match peak_in_disc(&reference.view(), rect, disc_fill) {
            Some(theirs) if distance(theirs, glyph) > BLEND_TOLERANCE => {
                rec.png_hairline("badge.color", glyph, disc_fill, Some(theirs), peak);
            }
            _ => rec.color("badge.color", glyph, peak, TEXT_COLOR_TOLERANCE),
        },
        // At 12px and smaller (avatar sizes 32 and below), hollow badge glyphs
        // are sub-pixel hairlines that never reach full coverage in either
        // renderer and require the reference PNG.
        None if rect.height <= 12 => rec.png_skipped("badge.color"),
        None => rec.color("badge.color", glyph, peak, TEXT_COLOR_TOLERANCE),
    }
    match reference {
        Some(reference) => {
            let read = |view: &View<'_>| {
                let peak = ink_peak(view, rect, disc_fill)?;
                let threshold = (distance(peak, disc_fill) / 3).max(4);
                ink_box(view, rect, disc_fill, threshold)
            };
            rec.ink("badge.ink", read(&reference.view()), read(view));
        }
        None => rec.png_skipped("badge.ink"),
    }

    // The cut: from the badge's centre toward the avatar's, how far the
    // ground shows before the disc does, against the PNG.
    let disc_style = expected
        .part_record(if expected.part_record("icon").is_some() {
            "icon"
        } else {
            "initials"
        })
        .map(|record| record.style);
    let fill = disc_style
        .as_ref()
        .map(|style| over(css_color(style, "backgroundColor"), ground))
        .unwrap_or(ground);
    if distance(fill, ground) < 16 {
        // A disc in the page's colour, as in high contrast: no cut to see.
        return;
    }
    let centre = (rect.x + rect.width / 2, rect.y + rect.height / 2);
    // From the badge's own edge on the diagonal, outward.
    let start = (rect.width as f32 / 2. / std::f32::consts::SQRT_2).ceil() as i64;
    let reach = |view: &View<'_>| {
        (start..disc.width).find(|step| {
            view.pixel(centre.0 - step, centre.1 - step)
                .is_some_and(|pixel| {
                    // Half way from the ground to the disc's fill, or nearer it.
                    let to_fill = u32::from(distance(pixel, fill));
                    let span = u32::from(distance(ground, fill));
                    to_fill * 2 <= span && distance(pixel, glyph) > distance(pixel, fill)
                })
        })
    };
    match reference {
        Some(reference) => {
            let wanted = reach(&reference.view());
            let found = reach(view);
            match (wanted, found) {
                (Some(wanted), Some(found)) => {
                    rec.px_within("initials.maskImage", wanted as f32, found as f32, 1.)
                }
                _ => rec.fail(
                    "initials.maskImage",
                    &format!("{wanted:?} steps to the disc"),
                    format!("{found:?}"),
                ),
            }
        }
        None => rec.png_skipped("initials.maskImage"),
    }
}

/// The pixel of the disc inscribed in `rect` furthest from `ground`: of
/// the pixels whose centres are inside its circle.
fn peak_in_disc(view: &View<'_>, rect: PixelRect, ground: Rgba<u8>) -> Option<Rgba<u8>> {
    let radius = rect.width as f32 / 2.;
    let centre = (rect.x as f32 + radius, rect.y as f32 + radius);
    (rect.y..rect.bottom())
        .flat_map(|y| (rect.x..rect.right()).map(move |x| (x, y)))
        .filter(|&(x, y)| {
            let dx = x as f32 + 0.5 - centre.0;
            let dy = y as f32 + 0.5 - centre.1;
            (dx * dx + dy * dy).sqrt() <= radius
        })
        .filter_map(|(x, y)| view.pixel(x, y))
        .max_by_key(|&pixel| distance(pixel, ground))
}

/// The ring: where the manifest has one that shows, its box, colour, width
/// and corners; where it has one that does not, nothing round the avatar.
fn check_ring(rec: &mut Recorder, subject: &Subject<'_>, expected: &Expected, ground: Rgba<u8>) {
    let Some(record) = expected.part_record("ring") else {
        return;
    };
    let view = &subject.view;
    let shown = record
        .style
        .get("opacity")
        .and_then(|value| value.parse::<f32>().ok())
        .unwrap_or(1.)
        > 0.;
    if !shown {
        // An inactive avatar's ring is there and transparent: the pixel
        // just outside the avatar's top is the page.
        let top = view.pixel(subject.width as i64 / 2, -2);
        rec.color("ring.opacity", ground, top, 0);
        return;
    }
    let Some((rect, record)) =
        check_part_box(rec, subject, expected, "ring", part::RING, Fit::EXACT)
    else {
        return;
    };
    let rect = pixels(rect);
    let mut style = record.style.clone();
    style.insert("backgroundColor".into(), "rgba(0, 0, 0, 0)".into());
    let model = BoxModel::from_style(&style, rect, ground);
    // The ring is a border round nothing: inside it is the page, then the
    // avatar a ring's width in. The top and the left are clear of the badge.
    let sides: &[Side] = if expected.part_record("badge").is_some() {
        &[Side::Top, Side::Left]
    } else {
        &Side::ALL
    };
    // Between the ring and the avatar is the page, with no shadow in it: an
    // outer box shadow is painted outside its box. It is read in the middle
    // of that gap above the avatar, and each side's strokes are read up to
    // the page.
    let width = length(&record.style, "borderTopWidth").round() as i64;
    let middle = width + width / 2;
    rec.color(
        "ring.gap",
        ground,
        view.pixel(rect.x + rect.width / 2, rect.y + middle),
        0,
    );
    check_strokes_on(rec, view, &model, ground, "ring.", sides);
    check_radii(rec, view, &model, "ring.");
}

/// The shadow: where the manifest has one, that it shows below the avatar,
/// and where it has none, that nothing does.
fn check_shadow(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    disc: PixelRect,
    ground: Rgba<u8>,
) {
    let view = &subject.view;
    // A shadow in the page's own colour, as in high contrast, shows nowhere.
    let wanted = shadowed(expected, disc, ground);
    let ring = expected.part_record("ring").and_then(|ring| ring.position);
    // Below the ring when there is one, else below the avatar.
    let below = match ring {
        Some((_, y)) => disc.bottom() + (-y).round() as i64,
        None => disc.bottom(),
    };
    let pixel = view.pixel(disc.x + disc.width / 2, below);
    let describe = |present: bool| if present { "a shadow below" } else { "none" };
    if wanted {
        check_part_box(rec, subject, expected, "shadow", part::SHADOW, Fit::EXACT);
        rec.text(
            "shadow.boxShadow",
            describe(true),
            describe(pixel.is_some_and(|pixel| pixel != ground)),
        );
    } else if ring.is_none() {
        rec.text(
            "boxShadow",
            describe(false),
            describe(pixel.is_some_and(|pixel| pixel != ground)),
        );
    }
}
