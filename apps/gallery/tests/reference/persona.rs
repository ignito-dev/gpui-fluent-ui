//! Persona cases.

use fluent_gallery::case::Case;
use fluent_gallery::pages::Page;
use fluent_snapshot::reference::Reference;
use fluent_snapshot::{PixelRect, View, ink_box, ink_peak};
use gpui_fluent_ui::component::avatar::part as avatar_part;
use gpui_fluent_ui::component::persona::part;
use gpui_fluent_ui::theme::FluentAppearance;
use image::Rgba;

use crate::checks::{
    BLEND_TOLERANCE, CaseResult, Expected, Fit, Placing, Recorder, Subject, TEXT_COLOR_TOLERANCE,
    check_ink_box, check_part_box, check_part_text_color, css_color, distance, length, over,
    pixels,
};
use crate::suite::{self, Worker};

/// One persona case: the persona alone, at rest.
pub fn case(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
) -> CaseResult {
    suite::control(worker, page, case, theme, check)
}

/// The lines, by the manifest's name and the component's id for each.
const LINES: [(&str, &str); 4] = [
    ("primary", part::PRIMARY),
    ("secondary", part::SECONDARY),
    ("tertiary", part::TERTIARY),
    ("quaternary", part::QUATERNARY),
];

/// Checks one persona against the reference's record of it.
fn check(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
) {
    let view = &subject.view;
    let ground = subject.ground;
    // Where the lines are is the name's third segment, or the fourth of a
    // wrapped persona's, whose second says so; the presence cases have their
    // lines after the media.
    let mut segments = expected.name().split('/').skip(1);
    let wrapped = segments.next() == Some("wrapped");
    let position = segments.nth(usize::from(wrapped)).unwrap_or_default();
    let (before, below) = (position == "before", position == "below");

    // The persona is as wide as its widest line and the media beside it,
    // or as wide as the box its lines wrap in.
    rec.px_text("width", expected.size.0, subject.width);
    rec.px("height", expected.size.1, subject.height);

    // What moves with a text's width: everything in a persona whose lines
    // are before the avatar, which is set against their end, or below it,
    // where each is centred on the widest.
    let by_text = if before || below {
        Placing::ByText
    } else {
        Placing::Exact
    };

    // The media: the avatar, with its badge where it has one, or the badge
    // alone.
    let mut media: Option<PixelRect> = None;
    if expected.part_record("avatar").is_some() {
        if let Some((rect, record)) = check_part_box(
            rec,
            subject,
            expected,
            "avatar",
            part::AVATAR,
            Fit::EXACT.x(by_text),
        ) {
            let rect = pixels(rect);
            media = Some(rect);
            // The space between the avatar and the lines, which is the
            // avatar's margin.
            if let Some(primary) = subject.part(part::PRIMARY) {
                let (property, wanted, found) = if below {
                    (
                        "avatar.marginBottom",
                        length(&record.style, "marginBottom"),
                        primary.y - rect.bottom() as f32,
                    )
                } else if before {
                    let lines_end = LINES
                        .iter()
                        .filter_map(|(_, id)| subject.part(id))
                        .map(|line| line.right())
                        .fold(0., f32::max);
                    (
                        "avatar.marginLeft",
                        length(&record.style, "marginLeft"),
                        rect.x as f32 - lines_end,
                    )
                } else {
                    (
                        "avatar.marginRight",
                        length(&record.style, "marginRight"),
                        primary.x - rect.right() as f32,
                    )
                };
                rec.px(property, wanted, found);
            }
            check_avatar(rec, view, reference, rect, expected);
        }
        if expected.part_record("presence").is_some() {
            check_badge(
                rec,
                subject,
                expected,
                reference,
                avatar_part::BADGE,
                avatar_part::BADGE_ICON,
            );
        }
    } else if expected.part_record("presence").is_some() {
        media = check_badge(
            rec,
            subject,
            expected,
            reference,
            part::PRESENCE,
            part::PRESENCE_ICON,
        );
        if let (Some(badge), Some(primary), Some(record)) = (
            media,
            subject.part(part::PRIMARY),
            expected.part_record("presence"),
        ) {
            rec.px(
                "presence.marginRight",
                length(&record.style, "marginRight"),
                primary.x - badge.right() as f32,
            );
        }
    }
    if media.is_none() {
        rec.fail("media", "an avatar or a presence badge", "neither");
    }

    // The lines: where each is, its colour, and its ink against the PNG.
    let mut previous_bottom = i64::MIN;
    for (name, id) in LINES {
        if expected.part_record(name).is_none() {
            // A line the case does not have must not be drawn.
            if subject.part(id).is_some() {
                rec.fail(name, "no such line", "a line");
            }
            continue;
        }
        let Some((rect, record)) =
            check_part_box(rec, subject, expected, name, id, Fit::TEXT.x(by_text))
        else {
            continue;
        };
        check_part_text_color(rec, subject, name, &record.style, rect, ground);
        // The second line is pulled up two pixels under the first, so its
        // box starts in the first's: its ink is read from where the first's
        // box ends. A text may sit a fraction of a pixel to either side of
        // the reference's, so the region is a little wider than the box,
        // and stops short of the media.
        let rect = pixels(rect);
        let top = rect.y.max(previous_bottom);
        let mut region = PixelRect::new(rect.x - 2, top, rect.width + 4, rect.bottom() - top);
        if let Some(media) = media
            && !below
        {
            if before {
                let right = region.right().min(media.x - 1);
                region.width = right - region.x;
            } else {
                let left = region.x.max(media.right() + 1);
                region.width -= left - region.x;
                region.x = left;
            }
        }
        check_ink_box(
            rec,
            view,
            reference,
            &format!("{name}.ink"),
            region,
            (-2, -2),
        );
        // Where a wrapped text breaks: the ink of each of its lines but the
        // first, whose top the line above may share, is where the
        // reference's is. A break at another word moves a line's end.
        let line_height = length(&record.style, "lineHeight").round() as i64;
        if wrapped && line_height > 0 {
            let lines = rect.height / line_height;
            rec.text(
                &format!("{name}.lines"),
                (record.size.1 / line_height as f32).round().to_string(),
                lines.to_string(),
            );
            for line in 1..lines {
                let row = PixelRect::new(
                    region.x,
                    rect.y + line * line_height,
                    region.width,
                    line_height,
                );
                check_ink_box(
                    rec,
                    view,
                    reference,
                    &format!("{name}.line{}.ink", line + 1),
                    row,
                    (-2, -2),
                );
            }
        }
        previous_bottom = rect.bottom();
    }
}

/// The avatar's disc and initials, which the manifest records nothing of
/// for a persona: read against the reference PNG. The disc's colour above
/// the initials, and the box of the initials' ink.
fn check_avatar(
    rec: &mut Recorder,
    view: &View<'_>,
    reference: Option<&Reference>,
    avatar: PixelRect,
    expected: &Expected,
) {
    let Some(reference) = reference else {
        rec.png_skipped("avatar.backgroundColor");
        rec.png_skipped("avatar.ink");
        return;
    };
    let theirs = reference.view();
    // The reference's avatar may sit a fraction of a pixel from ours, where
    // the lines before it or above it decide its place: it is read where the
    // manifest has it.
    let their_avatar = expected
        .part_record("avatar")
        .and_then(|record| record.rect())
        .map_or(avatar, pixels);
    // Two pixels down from the top of the middle column: the disc's fill,
    // clear of its border and above the initials.
    let fill_at = |rect: PixelRect| (rect.x + rect.width / 2, rect.y + 2);
    let (x, y) = fill_at(their_avatar);
    let wanted = theirs.pixel(x, y);
    let (x, y) = fill_at(avatar);
    let found = view.pixel(x, y);
    rec.png_color("avatar.backgroundColor", wanted, found, BLEND_TOLERANCE);

    // The initials' ink, in the band their line is in: as wide as a round
    // disc is over all of that band, two pixels in from its edge, which in
    // high contrast is a border, and short of a badge in the corner and the
    // cut round it. Each image is read from its own avatar's corner.
    let badge_left = expected
        .part_record("presence")
        .and_then(|badge| badge.position)
        .zip(
            expected
                .part_record("avatar")
                .and_then(|avatar| avatar.position),
        )
        .map(|((badge, _), (avatar, _))| (badge - avatar).floor() as i64 - 2);
    let font = length(
        &expected
            .part_record("avatar")
            .map(|record| record.style)
            .unwrap_or_default(),
        "fontSize",
    );
    let band = |rect: PixelRect| {
        let radius = rect.width as f32 / 2.;
        let half = (font / 2. + 1.).min(radius);
        let inset = (radius - (radius * radius - half * half).sqrt()).ceil() as i64 + 2;
        let top = rect.y + (radius - half).floor() as i64;
        let bottom = rect.y + (radius + half).ceil() as i64;
        let right = match badge_left {
            Some(left) => (rect.x + left).min(rect.right() - inset),
            None => rect.right() - inset,
        };
        PixelRect::new(rect.x + inset, top, right - rect.x - inset, bottom - top)
    };
    let read = |view: &View<'_>, rect: PixelRect| {
        let (x, y) = fill_at(rect);
        let fill = view.pixel(x, y)?;
        let region = band(rect);
        let peak = ink_peak(view, region, fill)?;
        let threshold = (distance(peak, fill) / 3).max(4);
        let ink = ink_box(view, region, fill, threshold)?;
        // From the avatar's corner, so the two are comparable.
        Some(PixelRect::new(
            ink.x - rect.x,
            ink.y - rect.y,
            ink.width,
            ink.height,
        ))
    };
    // An avatar after its lines or under them sits where their widths put
    // it, which in the reference is between two pixels: its initials are a
    // part of a pixel from ours along x, on top of what the two rasterizers
    // disagree by. Along x such an avatar's place is checked as its box is,
    // and its ink top to bottom, where both are on whole pixels.
    let aligned = expected
        .part_record("avatar")
        .and_then(|record| record.position)
        .is_none_or(|(x, _)| x.fract() == 0.);
    let rows = |ink: Option<PixelRect>| {
        ink.map(|ink| match aligned {
            true => ink,
            false => PixelRect::new(0, ink.y, 1, ink.height),
        })
    };
    rec.ink(
        "avatar.ink",
        rows(read(&theirs, their_avatar)),
        rows(read(view, avatar)),
    );
}

/// A presence badge, on the avatar or alone: its box and its glyph's, its
/// disc's colour, and its glyph's colour and ink against the PNG. Returns
/// the badge's box.
fn check_badge(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
    badge: &'static str,
    icon: &'static str,
) -> Option<PixelRect> {
    let (rect, record) = check_part_box(rec, subject, expected, "presence", badge, Fit::EXACT)?;
    check_part_box(rec, subject, expected, "presenceIcon", icon, Fit::EXACT);
    let view = &subject.view;
    let rect = pixels(rect);
    let disc = over(css_color(&record.style, "backgroundColor"), subject.ground);
    let glyph = over(css_color(&record.style, "color"), disc);

    // The glyph's colour, inside the disc. Where the reference shows no
    // pixel of it whole — the thin rings of the smallest badges — the glyph
    // is held to the reference's own most covered pixel, as a hairline is;
    // where it shows one, to the colour. `avatar.rs` reads its badge the
    // same way and says why.
    let peak = peak_in_disc(view, rect, disc);
    match reference {
        Some(reference) => match peak_in_disc(&reference.view(), rect, disc) {
            Some(theirs) if distance(theirs, glyph) > BLEND_TOLERANCE => {
                rec.png_hairline("presence.color", glyph, disc, Some(theirs), peak);
            }
            _ => rec.color("presence.color", glyph, peak, TEXT_COLOR_TOLERANCE),
        },
        // At 12px and smaller, hollow badge glyphs are sub-pixel hairlines
        // that never reach full coverage in either renderer and require the
        // reference PNG.
        None if rect.height <= 12 => rec.png_skipped("presence.color"),
        None => rec.color("presence.color", glyph, peak, TEXT_COLOR_TOLERANCE),
    }
    match reference {
        Some(reference) => {
            let read = |view: &View<'_>| {
                let peak = ink_peak(view, rect, disc)?;
                let threshold = (distance(peak, disc) / 3).max(4);
                ink_box(view, rect, disc, threshold)
            };
            rec.ink("presence.ink", read(&reference.view()), read(view));
        }
        None => rec.png_skipped("presence.ink"),
    }
    Some(rect)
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
