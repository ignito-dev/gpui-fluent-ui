//! PresenceBadge cases.
//!
//! A presence badge is a glyph on a disc in the page's colour, and the
//! reference page renders it on the page: its fill is the ground's colour in
//! every theme, and the glyph covers the edge of it. So what a picture of a
//! case holds is the glyph, and that is what is checked: its box, its
//! colour, where its ink is and where the hollow inside it is, which between
//! them tell the eight statuses' glyphs apart, and that nothing is painted
//! round it. The root's own radius and the clip of its fill show in no
//! pixel of the reference; `tests/presencebadge.rs` holds them.

use fluent_gallery::case::Case;
use fluent_gallery::pages::Page;
use fluent_snapshot::reference::Reference;
use fluent_snapshot::{PixelRect, View, ink_box, ink_peak};
use gpui_fluent_ui::component::presencebadge::part;
use gpui_fluent_ui::theme::FluentAppearance;
use image::Rgba;

use crate::badge::check_glyph_color;
use crate::checks::{
    BLEND_TOLERANCE, BoxModel, CaseResult, Expected, Fit, Recorder, Subject, TEXT_COLOR_TOLERANCE,
    check_outside, check_part_box, css_color, distance, over, tolerance_for,
};
use crate::suite::{self, Worker};

/// One presence badge case: the specimen its case names, checked whole. A
/// presence badge has no states.
pub fn case(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
) -> CaseResult {
    suite::control(worker, page, case, theme, check)
}

/// Checks one presence badge against the reference's record of it.
fn check(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
) {
    let view = &subject.view;
    let style = &expected.style;
    rec.px("width", expected.size.0, subject.width);
    rec.px("height", expected.size.1, subject.height);

    // The glyph's box is the badge's own: its margin takes back the padding
    // the fill is clipped by.
    check_part_box(rec, subject, expected, "icon", part::ICON, Fit::EXACT);

    let root = subject.rect();
    let fill_css = css_color(style, "backgroundColor");
    let fill = over(fill_css, subject.ground);
    let glyph = over(css_color(style, "color"), fill);

    // The glyph's colour: its most covered pixel. The 12px and smaller
    // hollow glyphs are strokes about a pixel wide and no pixel of them is
    // covered whole, in the reference PNG either; there the glyph is held to
    // the reference's most covered pixel, as a hairline is. Where the
    // reference shows a pixel of the glyph's colour, so must the capture.
    //
    // The tiny badge is the 10px drawing shown at 6px, and is read as
    // Badge's 6px glyph is, for the reason given there: GPUI rasterizes an
    // icon at twice its size and averages it, so the most covered pixel of
    // a drawing this small is not covered as Chromium's is. It is held to
    // the glyph's hue at half coverage or more.
    if expected.size.1 <= TINY_EDGE {
        check_glyph_color(rec, "color", view, root, fill, css_color(style, "color"));
    } else {
        let peak = ink_peak(view, root, fill);
        match reference {
            Some(reference) => match ink_peak(&reference.view(), root, fill) {
                Some(theirs) if distance(theirs, glyph) > BLEND_TOLERANCE => {
                    rec.png_hairline("color", glyph, fill, Some(theirs), peak);
                }
                _ => rec.color("color", glyph, peak, TEXT_COLOR_TOLERANCE),
            },
            // At 12px and smaller, hollow glyphs are sub-pixel hairlines that
            // never reach full coverage in either renderer and require the
            // reference PNG.
            None if expected.size.1 <= 12. => rec.png_skipped("color"),
            None => rec.color("color", glyph, peak, TEXT_COLOR_TOLERANCE),
        }
    }

    let Some(reference) = reference else {
        rec.png_skipped("icon.ink");
        rec.png_skipped("icon.hollow");
        rec.png_skipped("backgroundColor");
        check_nothing_outside(rec, view, expected, root, subject.ground);
        return;
    };
    let reference = reference.view();

    // Where the glyph's ink is: the whole box, for a glyph drawn at the
    // badge's size.
    rec.ink(
        "icon.ink",
        ink(&reference, root, fill),
        ink(view, root, fill),
    );
    // Where the glyph is hollow: the tick, the clock's hands, the bar, the
    // inside of a ring. Nothing, for the disc a busy person has.
    match Hollow::read(&reference, root, fill) {
        Hollow::Solid => rec.ink("icon.hollow", None, hollow(view, root, fill)),
        Hollow::Resolved => rec.ink(
            "icon.hollow",
            hollow(&reference, root, fill),
            hollow(view, root, fill),
        ),
        Hollow::Unresolved => {}
    }

    // The fill, where the reference shows it through the glyph: at the
    // pixel of the hollow deepest inside it and clear of the glyph, so that
    // neither renderer's anti-aliasing of the glyph's edge reaches it. A
    // glyph with no such pixel shows no fill to check.
    if let Some((x, y)) = deepest_fill(&reference, root, fill) {
        rec.color(
            "backgroundColor",
            fill,
            view.pixel(x, y),
            tolerance_for(fill_css),
        );
    }

    check_nothing_outside(rec, view, expected, root, subject.ground);
}

/// Nothing is painted round the badge: no stroke, no ring, no shadow.
fn check_nothing_outside(
    rec: &mut Recorder,
    view: &View<'_>,
    expected: &Expected,
    root: PixelRect,
    ground: Rgba<u8>,
) {
    let model = BoxModel::from_style(&expected.style, root, ground);
    check_outside(rec, view, &model, "");
}

/// The edge of the tiny badge, the one size whose glyph is a drawing made
/// for another: Fluent's 10px glyph at 6px
/// (`reference/measurements/presencebadge.md`).
const TINY_EDGE: f32 = 6.;

/// What the reference's picture of a glyph says of its hollow.
enum Hollow {
    /// The glyph is a disc: every pixel inside it is the glyph's colour.
    Solid,
    /// The hollow is drawn: at least one pixel inside the glyph is the
    /// fill's colour and nothing else.
    Resolved,
    /// The hollow is narrower than a pixel: the tick of the 10px and 12px
    /// `available` glyphs, the bar of `do not disturb` at those sizes, and
    /// most glyphs at 6px. No pixel inside the glyph is the fill's colour
    /// in Chromium's picture, only pixels part glyph and part fill, and
    /// which side of the ink's line such a pixel falls is the renderer's
    /// rounding and not the component's drawing: GPUI rasterizes an icon at
    /// twice its size and averages it (gpui-pre 0.3.16 `src/window.rs:5797`)
    /// and Linux's renderer draws a partly covered pixel heavier
    /// (gpui-pre-wgpu 0.3.16 `src/shaders.wgsl:1402`). The same glyph is
    /// compared at every size where its hollow is drawn, and its ink's box
    /// and colour are compared at this size too.
    Unresolved,
}

impl Hollow {
    fn read(reference: &View<'_>, rect: PixelRect, fill: Rgba<u8>) -> Self {
        let Some(peak) = ink_peak(reference, rect, fill) else {
            return Self::Unresolved;
        };
        let pixels: Vec<Rgba<u8>> = inside_disc(rect)
            .filter_map(|(x, y)| reference.pixel(x, y))
            .collect();
        if pixels
            .iter()
            .all(|pixel| distance(*pixel, peak) <= BLEND_TOLERANCE)
        {
            Self::Solid
        } else if pixels.contains(&fill) {
            Self::Resolved
        } else {
            Self::Unresolved
        }
    }
}

/// How far a pixel must be from the fill to be the glyph's ink: a third of
/// the way to the glyph's most covered pixel, the line every ink box in the
/// suite is drawn at.
fn threshold(view: &View<'_>, rect: PixelRect, fill: Rgba<u8>) -> Option<u8> {
    let peak = ink_peak(view, rect, fill)?;
    Some((distance(peak, fill) / 3).max(4))
}

/// Where the glyph's ink is in `rect`, read against the fill.
fn ink(view: &View<'_>, rect: PixelRect, fill: Rgba<u8>) -> Option<PixelRect> {
    ink_box(view, rect, fill, threshold(view, rect, fill)?)
}

/// The pixels of the disc a pixel inside the badge's edge, where anything
/// that is not ink is the glyph's hollow and not the page round it: those
/// whose centres are inside its circle.
fn inside_disc(rect: PixelRect) -> impl Iterator<Item = (i64, i64)> {
    let radius = rect.width as f32 / 2.;
    let centre = (rect.x as f32 + radius, rect.y as f32 + radius);
    (rect.y..rect.bottom())
        .flat_map(move |y| (rect.x..rect.right()).map(move |x| (x, y)))
        .filter(move |&(x, y)| {
            let dx = x as f32 + 0.5 - centre.0;
            let dy = y as f32 + 0.5 - centre.1;
            (dx * dx + dy * dy).sqrt() <= radius - 1.
        })
}

/// The pixels of the glyph's hollow: inside the disc and not ink.
fn hollow_pixels(view: &View<'_>, rect: PixelRect, fill: Rgba<u8>) -> Vec<(i64, i64)> {
    let Some(threshold) = threshold(view, rect, fill) else {
        return Vec::new();
    };
    inside_disc(rect)
        .filter(|&(x, y)| {
            view.pixel(x, y)
                .is_some_and(|pixel| distance(pixel, fill) <= threshold)
        })
        .collect()
}

/// The box of the glyph's hollow, or `None` for a glyph with none.
fn hollow(view: &View<'_>, rect: PixelRect, fill: Rgba<u8>) -> Option<PixelRect> {
    let pixels = hollow_pixels(view, rect, fill);
    let left = pixels.iter().map(|(x, _)| *x).min()?;
    let right = pixels.iter().map(|(x, _)| *x).max()?;
    let top = pixels.iter().map(|(_, y)| *y).min()?;
    let bottom = pixels.iter().map(|(_, y)| *y).max()?;
    Some(PixelRect::new(
        left,
        top,
        right - left + 1,
        bottom - top + 1,
    ))
}

/// The pixel of the hollow that is the fill's colour exactly and furthest
/// from any pixel that is not, if the glyph shows one that is clear of it:
/// one whose neighbours are all the fill's colour too. A renderer's
/// anti-aliasing of the glyph's edge reaches a pixel past the edge and no
/// further, so a pixel beside the glyph is part glyph in one renderer and
/// not in the other, and says nothing of the fill.
fn deepest_fill(view: &View<'_>, rect: PixelRect, fill: Rgba<u8>) -> Option<(i64, i64)> {
    let is_fill = |x: i64, y: i64| view.pixel(x, y) == Some(fill);
    let other: Vec<(i64, i64)> = (rect.y..rect.bottom())
        .flat_map(|y| (rect.x..rect.right()).map(move |x| (x, y)))
        .filter(|&(x, y)| !is_fill(x, y))
        .collect();
    // The square of how far the nearest pixel that is not fill is.
    let clearance = |x: i64, y: i64| {
        other
            .iter()
            .map(|&(other_x, other_y)| (x - other_x).pow(2) + (y - other_y).pow(2))
            .min()
            .unwrap_or(i64::MAX)
    };
    hollow_pixels(view, rect, fill)
        .into_iter()
        .filter(|&(x, y)| is_fill(x, y))
        .map(|(x, y)| (clearance(x, y), x, y))
        // Two pixels away or more: every neighbour, the diagonal ones too.
        .filter(|(clearance, _, _)| *clearance >= 4)
        .max_by_key(|(clearance, _, _)| *clearance)
        .map(|(_, x, y)| (x, y))
}
