//! TeachingPopover cases: each is one popover held open over its trigger,
//! with a state forced on one button inside it.
//!
//! The capture is the stage the popover and its trigger are laid out in, as
//! for a Popover. What is checked:
//!
//! - the surface: its box, fill, strokes, corners and drop shadow;
//! - the trigger, which the reference records outside the case: where it is
//!   from the surface's corner, its size, and what it paints under the
//!   surface's shadow, read from the PNG;
//! - the arrow: its box, and what it paints over the trigger, pixel for
//!   pixel against the PNG;
//! - every part the manifest records: its box, its colours, and the ink of
//!   its text or glyph; a focus ring where the case has one;
//! - the picture, in each pixel the PNG has in one colour with the eight
//!   round it, as `image.rs` compares a picture.
//!
//! # What is not where the reference has it to the pixel
//!
//! Two things are between pixels in the reference and on them here, each
//! allowed for where it is checked: the trigger, centred under a surface
//! whose width is even while its own is not, at 64.14px
//! ([`CENTRING_TOLERANCE`]); and a footer button as wide as its label, in a
//! row aligned to the end, whose start is that label's width from the end
//! ([`Placing::ByText`]).

use std::rc::Rc;

use fluent_gallery::case::{Case, State};
use fluent_gallery::pages::Page;
use fluent_gallery::pages::teachingpopover::{PICTURE_ID, TEXT, TRIGGER};
use fluent_snapshot::reference::{self, Part, Reference, Style};
use fluent_snapshot::{Capture, Interaction, PixelRect, Rect, Side, Target, View, ink_peak};
use gpui_fluent_ui::component::teachingpopover::part;
use gpui_fluent_ui::theme::FluentAppearance;
use image::Rgba;

use crate::checks::{
    BoxModel, CENTRING_TOLERANCE, CaseResult, Expected, Fit, Placing, Recorder, Subject,
    TEXT_COLOR_TOLERANCE, check_fill, check_hairline_color, check_ink_box, check_ink_color,
    check_outside, check_part_box, check_part_paint, check_radii, check_strokes_on, css_color,
    distance, length, over, pixels, rgb,
};
use crate::popover::SHADOW_TOLERANCE;
use crate::suite::{self, Worker};

/// Chromium lays lengths out in 64ths of a pixel, so the arrow's square of
/// `8px * 1.414` is 11.3125px wide and its rotated bounds are 15.98px, where
/// GPUI lays the same box out at the 16px that twice the arrow's height is.
/// `popover.rs` has the same allowance for the same box.
const LAYOUT_UNIT_SLACK: f32 = 0.03;

/// The least an arrow must stand out from what it lies on, in levels, for
/// its outline to be found as ink. `popover.rs` says why.
const CLEAR_ARROW: u8 = 24;

/// How far a pixel of the picture may be from the reference's where the
/// reference is one colour all round it: one level, which is rounding.
/// `image.rs` says why, and measured it.
const FLAT_TOLERANCE: u8 = 1;

/// The window the cases are drawn in: room for the tallest stage, the
/// reference's 560px for tall media, with the canvas kept round it.
const VIEWPORT: (f32, f32) = (640., 720.);

/// One teaching popover case.
pub fn case(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
) -> CaseResult {
    let capture = capture(worker, page, case, theme);
    suite::checked_in(case, theme, capture, check)
}

/// The stage, with the state the case names put on the button it names.
fn capture(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
) -> Result<Rc<Capture>, String> {
    let state = case.state();
    let pad = reference::case_pad(theme, case.name()).max(suite::PADDING);
    let spec = suite::spec(theme, case)
        .padding(pad)
        .viewport(VIEWPORT.0, VIEWPORT.1);
    if state == State::Rest {
        return worker.capture(spec, page, case).map(Rc::new);
    }
    let spec = spec.interaction(Interaction::Rest);
    let target = case
        .name()
        .rsplit('/')
        .next()
        .and_then(|state| state.split('-').next())
        .unwrap_or_default()
        .to_string();
    worker
        .session(spec, page, case, |session| {
            let button = |id: &'static str| Target::element(id);
            match (state, target.as_str()) {
                (State::Hover, "primary") => session.hover(&button(part::PRIMARY))?,
                (State::Pressed, "primary") => session.press(&button(part::PRIMARY))?,
                (State::Hover, "secondary") => session.hover(&button(part::SECONDARY))?,
                (State::Hover, "next") => session.hover(&button(part::NEXT))?,
                (State::Hover, "previous") => session.hover(&button(part::PREVIOUS))?,
                // The popover opens with the dismiss button focused, as
                // Fluent's trap focuses the first thing it holds. Tab and
                // back puts the window in keyboard modality there.
                (State::Focus, "dismiss") => {
                    session.tab()?;
                    session.key("shift-tab")?;
                }
                // The dots are one tab stop, after the back button, and Tab
                // reaches the selected dot.
                (State::Focus, "dot") => {
                    session.tab()?;
                    session.tab()?;
                }
                _ => anyhow::bail!("no input for the state of {}", target),
            }
            session.capture()
        })
        .map(Rc::new)
}

/// Checks one case. Returns what the reference's crop holds: the surface
/// and its trigger, with the canvas kept round them for the shadow.
fn check(
    rec: &mut Recorder,
    capture: &Capture,
    expected: &Expected,
    reference: Option<&Reference>,
) -> Option<PixelRect> {
    let style = &expected.style;
    let (Some(subject), Some(surface)) = (
        Subject::element(capture, part::SURFACE, capture.canvas),
        capture.element(part::SURFACE),
    ) else {
        rec.fail("part", "a surface", "not in the capture");
        return None;
    };
    let view = &subject.view;

    rec.px("width", expected.size.0, subject.width);
    rec.px("height", expected.size.1, subject.height);
    let model = BoxModel::from_style(style, subject.rect(), subject.ground);
    let fill = check_fill(rec, view, &model, "backgroundColor");
    // The arrow is over the middle of the bottom side, where its stroke
    // would be read.
    check_strokes_on(
        rec,
        view,
        &model,
        fill,
        "",
        &[Side::Top, Side::Right, Side::Left],
    );
    check_radii(rec, view, &model, "");
    check_drop_shadow(rec, view, style, reference, subject.rect(), subject.ground);

    // The trigger, which the record places from the surface's corner.
    let trigger = capture.element(TRIGGER).map(|trigger| {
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
                rec.px_within("trigger.x", x, trigger.x, CENTRING_TOLERANCE);
                rec.px("trigger.y", y, trigger.y);
            }
            rec.px_text("trigger.width", record.size.0, trigger.width);
            rec.px("trigger.height", record.size.1, trigger.height);
            // Under the surface's shadow along its whole width, and under
            // the arrow at the middle of its top: read from the PNG.
            let arrow_bottom = subject.part(part::ARROW).map(|arrow| arrow.bottom());
            check_trigger(rec, view, reference, trigger, arrow_bottom);
        }
        (Some(_), None) => rec.fail("trigger", "a trigger", "not in the capture"),
        (None, _) => rec.fail("trigger", "a part of the case", "not in the manifest"),
    }

    check_arrow(rec, &subject, expected, reference);
    check_header(rec, &subject, expected, reference, fill);
    check_body(rec, &subject, expected, reference, fill);
    check_footer(rec, &subject, expected, fill);
    check_carousel_footer(rec, &subject, expected, reference, fill);

    let held = trigger.into_iter().fold(
        Rect::new(0., 0., surface.width, surface.height),
        |held, rect| held.union(&rect),
    );
    let held = Rect::new(
        held.x + surface.x,
        held.y + surface.y,
        held.width,
        held.height,
    );
    Some(around(capture, held, expected.case().pad()))
}

/// `rect`, a box of the capture's specimen, with `pad` around it, in the
/// capture's image.
fn around(capture: &Capture, rect: Rect, pad: f32) -> PixelRect {
    let at = |value: f32| value.round() as i64;
    PixelRect::new(
        at(capture.origin.0 + rect.x - pad),
        at(capture.origin.1 + rect.y - pad),
        at(rect.width + pad * 2.),
        at(rect.height + pad * 2.),
    )
}

/// A part the manifest calls `name`, observed as `id`, or a mismatch saying
/// which is missing. A part the case does not have must not be there either.
fn part_of(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    name: &str,
    id: &'static str,
) -> Option<(Rect, Part)> {
    match (expected.part_record(name), subject.part(id)) {
        (Some(record), Some(found)) => Some((found, record)),
        (Some(_), None) => {
            rec.fail(
                name,
                "a part of the popover",
                format!("no one element observed as `{id}`"),
            );
            None
        }
        (None, Some(_)) => {
            rec.fail(name, "no such part", "one");
            None
        }
        (None, None) => None,
    }
}

/// A part's box, where the case has the part, and that it is not there
/// where the case has not.
fn check_box(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    name: &str,
    id: &'static str,
    fit: Fit,
) -> Option<(Rect, Part)> {
    part_of(rec, subject, expected, name, id)?;
    check_part_box(rec, subject, expected, name, id, fit)
}

/// The arrow: its box, and every pixel it paints over the trigger and the
/// canvas, against the PNG.
fn check_arrow(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
) {
    let Some((arrow, record)) = part_of(rec, subject, expected, "arrow", part::ARROW) else {
        return;
    };
    if let Some((x, y)) = record.position {
        rec.px_within("arrow.x", x, arrow.x, CENTRING_TOLERANCE);
        rec.px_within("arrow.y", y, arrow.y, LAYOUT_UNIT_SLACK);
    }
    rec.px_within("arrow.width", record.size.0, arrow.width, LAYOUT_UNIT_SLACK);
    rec.px_within(
        "arrow.height",
        record.size.1,
        arrow.height,
        LAYOUT_UNIT_SLACK,
    );

    // The half of the square past the surface's edge, and a pixel round it.
    let Some(reference) = reference else {
        rec.png_skipped("arrow.pixels");
        return;
    };
    let rect = subject.rect();
    let reach = (arrow.width / 2.).round() as i64 + 2;
    let depth = (arrow.bottom() - subject.height).round() as i64 + 1;
    let middle = rect.x + rect.width / 2;
    let strip = PixelRect::new(middle - reach, rect.bottom(), reach * 2, depth);
    // The trigger's top edge is the strip's first row, in both images:
    // `trigger.y` is exact. Under it the arrow lies on the trigger.
    let under = PixelRect::new(strip.x, strip.y + 1, strip.width, strip.height - 1);
    let wanted = reference.view();
    // A corner of `under` that the arrow, centred in it, does not reach.
    let ground_at = (under.x, under.bottom() - 1);
    let contrast = |view: &View<'_>| {
        let ground = view.pixel(ground_at.0, ground_at.1)?;
        (under.y..under.bottom())
            .flat_map(|y| (under.x..under.right()).map(move |x| (x, y)))
            .filter_map(|(x, y)| Some(distance(view.pixel(x, y)?, ground)))
            .max()
    };
    if contrast(&wanted).is_some_and(|contrast| contrast >= CLEAR_ARROW) {
        // An outline that stands out, as in high contrast: a line at 45
        // degrees that is not on the same fraction of a pixel in both, so
        // no pixel of it is the same. Where its ink is has to agree.
        check_ink_box(
            rec,
            &subject.view,
            Some(reference),
            "arrow.ink",
            under,
            ground_at,
        );
    } else {
        check_pixels(rec, &subject.view, &wanted, strip, "arrow.pixels");
    }
}

/// The trigger under the surface's shadow and the arrow, against the PNG,
/// as `popover.rs`'s `check_shaded_trigger` reads one: its fill beside the
/// label, its strokes on the sides away from the surface, and its label's
/// colour. The label is read below `arrow_bottom`, where the arrow, which
/// lies over the top of the trigger, is not.
fn check_trigger(
    rec: &mut Recorder,
    view: &View<'_>,
    reference: Option<&Reference>,
    trigger: Rect,
    arrow_bottom: Option<f32>,
) {
    let rect = pixels(trigger);
    let middle = (rect.x + rect.width / 2, rect.y + rect.height / 2);
    let fill_at = (rect.x + 4, middle.1);
    let points = [
        ("trigger.backgroundColor", fill_at),
        ("trigger.strokeLeft", (rect.x, middle.1)),
        ("trigger.strokeRight", (rect.right() - 1, middle.1)),
        ("trigger.strokeBottom", (middle.0, rect.bottom() - 1)),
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
    let label = rect.inset(2);
    let top = arrow_bottom.map_or(label.y, |bottom| (bottom.ceil() as i64).max(label.y));
    let label = PixelRect::new(label.x, top, label.width, label.bottom() - top);
    let peak = |view: &View<'_>| {
        let ground = view.pixel(fill_at.0, fill_at.1)?;
        ink_peak(view, label, ground)
    };
    rec.png_color(
        "trigger.color",
        peak(&wanted),
        peak(view),
        TEXT_COLOR_TOLERANCE,
    );
}

/// Compares every pixel of `strip` with the reference's, allowing an edge
/// that is not on the same fraction of a pixel in both: a pixel agrees when
/// it lies between the lightest and darkest of the other image's pixels
/// there and one pixel round, within [`SHADOW_TOLERANCE`]. `popover.rs`
/// compares an arrow it cannot find as ink the same way.
fn check_pixels(
    rec: &mut Recorder,
    view: &View<'_>,
    wanted: &View<'_>,
    strip: PixelRect,
    property: &str,
) {
    let within = |pixel: Rgba<u8>, other: &View<'_>, x: i64, y: i64| {
        let around: Vec<Rgba<u8>> = (-1..=1)
            .flat_map(|dy| (-1..=1).map(move |dx| (dx, dy)))
            .filter_map(|(dx, dy)| other.pixel(x + dx, y + dy))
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
    let worst = (strip.y..strip.bottom())
        .flat_map(|y| (strip.x..strip.right()).map(move |x| (x, y)))
        .flat_map(|(x, y)| {
            [
                wanted
                    .pixel(x, y)
                    .and_then(|pixel| Some((pixel, within(pixel, view, x, y)?))),
                view.pixel(x, y)
                    .and_then(|pixel| Some((within(pixel, wanted, x, y)?, pixel))),
            ]
        })
        .flatten()
        .max_by_key(|(wanted, found)| distance(*wanted, *found));
    match worst {
        Some((wanted, found)) => {
            rec.png_color(property, Some(wanted), Some(found), SHADOW_TOLERANCE)
        }
        None => rec.fail(property, "pixels to compare", "not in the capture"),
    }
}

/// The header: its box, the glyph, the caption's colour and ink, and the
/// dismiss button with its glyph and focus ring.
fn check_header(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
    fill: Rgba<u8>,
) {
    let view = &subject.view;
    let Some((header, record)) =
        check_box(rec, subject, expected, "header", part::HEADER, Fit::EXACT)
    else {
        return;
    };
    let icon = check_box(rec, subject, expected, "icon", part::ICON, Fit::EXACT);
    if let Some((icon, record)) = &icon {
        // The glyph is the 16px drawing at 12px, its strokes less than a
        // pixel: its colour is read as the PNG has it.
        check_glyph(rec, view, reference, "icon", pixels(*icon), &record.style);
    }
    let dismiss = check_box(rec, subject, expected, "dismiss", part::DISMISS, Fit::EXACT);

    // The caption, between the glyph and the dismiss button, clear of the
    // outline a focused dismiss button draws before its box.
    let start = icon
        .as_ref()
        .map_or(header.x, |(icon, _)| icon.right() + 1.);
    let end = dismiss
        .as_ref()
        .map_or(header.right(), |(dismiss, record)| {
            dismiss.x - length(&record.style, "outlineWidth") - 1.
        });
    let caption = PixelRect::new(
        start.round() as i64,
        header.y.round() as i64,
        (end - start).round() as i64,
        header.height.round() as i64,
    );
    check_ink_color(
        rec,
        view,
        "header.color",
        caption,
        fill,
        css_color(&record.style, "color"),
        TEXT_COLOR_TOLERANCE,
    );
    check_ink_box(
        rec,
        view,
        reference,
        "header.ink",
        caption,
        (caption.x, caption.y),
    );

    let Some((dismiss, record)) = dismiss else {
        return;
    };
    // Transparent, with a border on every side but the end, which the
    // model reads from the record. A focus outline is over the border.
    let sides = [Side::Top, Side::Bottom, Side::Left];
    if has_outline(&record.style) {
        check_outlined(
            rec,
            subject,
            "dismiss",
            &record.style,
            dismiss,
            fill,
            &sides,
        );
    } else {
        check_part_paint(
            rec,
            subject,
            "dismiss",
            &record.style,
            dismiss,
            fill,
            &sides,
        );
    }
    if let Some((glyph, _)) = check_box(
        rec,
        subject,
        expected,
        "dismissSvg",
        part::DISMISS_GLYPH,
        Fit::EXACT,
    ) {
        check_glyph(
            rec,
            view,
            reference,
            "dismissSvg",
            pixels(glyph),
            &record.style,
        );
    }
}

/// A glyph of thin strokes: its colour, read as a hairline's is, as the
/// same blend of the record's colour over the fill in both images within
/// [`crate::checks::HAIRLINE_COVERAGE`] of coverage; and where its ink is.
/// `region` is the glyph's box; the pixel before its corner is fill.
fn check_glyph(
    rec: &mut Recorder,
    view: &View<'_>,
    reference: Option<&Reference>,
    name: &str,
    region: PixelRect,
    style: &Style,
) {
    let ground_at = (region.x - 1, region.y - 1);
    check_hairline_color(
        rec,
        view,
        reference,
        &format!("{name}.color"),
        region,
        ground_at,
        css_color(style, "color"),
    );
    check_ink_box(
        rec,
        view,
        reference,
        &format!("{name}.ink"),
        region.inset(-1),
        ground_at,
    );
}

/// A part with a CSS outline round it, as a focused part is: its fill, its
/// strokes on `sides`, its corners, and the outline outside its border box,
/// all as the record has them.
fn check_outlined(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    name: &str,
    style: &Style,
    rect: Rect,
    ground: Rgba<u8>,
    sides: &[Side],
) {
    let view = &subject.view;
    let model = BoxModel::from_style(style, pixels(rect), ground);
    let prefix = format!("{name}.");
    let fill = check_fill(rec, view, &model, &format!("{name}.backgroundColor"));
    check_strokes_on(rec, view, &model, fill, &prefix, sides);
    check_radii(rec, view, &model, &prefix);
    check_outside(rec, view, &model, &prefix);
}

/// The body: its box, the media and its picture, the title and the text.
fn check_body(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
    fill: Rgba<u8>,
) {
    let view = &subject.view;
    check_box(rec, subject, expected, "body", part::BODY, Fit::EXACT);
    check_box(rec, subject, expected, "media", part::MEDIA, Fit::EXACT);
    if let Some((picture, _)) = check_box(rec, subject, expected, "picture", PICTURE_ID, Fit::EXACT)
        && let Some(reference) = reference
    {
        check_flat(rec, view, &reference.view(), pixels(picture));
    }
    for (name, id) in [("title", part::TITLE), ("text", TEXT)] {
        let Some((rect, record)) = check_box(rec, subject, expected, name, id, Fit::EXACT) else {
            continue;
        };
        let region = pixels(rect);
        check_ink_color(
            rec,
            view,
            &format!("{name}.color"),
            region,
            fill,
            css_color(&record.style, "color"),
            TEXT_COLOR_TOLERANCE,
        );
        check_ink_box(
            rec,
            view,
            reference,
            &format!("{name}.ink"),
            region,
            (region.right() - 1, region.y),
        );
    }
}

/// Whether the pixel at `(x, y)` and the eight round it are one colour.
fn is_flat(view: &View<'_>, x: i64, y: i64) -> Option<Rgba<u8>> {
    let centre = view.pixel(x, y)?;
    for dy in -1..=1 {
        for dx in -1..=1 {
            if view.pixel(x + dx, y + dy)? != centre {
                return None;
            }
        }
    }
    Some(centre)
}

/// Checks every pixel of the picture that the reference PNG has in one
/// colour with the eight round it, as `image.rs` does: the capture has that
/// colour there. Reported as `picture.flat`.
fn check_flat(rec: &mut Recorder, view: &View<'_>, reference: &View<'_>, rect: PixelRect) {
    let mut compared = 0usize;
    let mut wrong = 0usize;
    let mut first = None;
    for y in rect.y..rect.bottom() {
        for x in rect.x..rect.right() {
            let Some(wanted) = is_flat(reference, x, y) else {
                continue;
            };
            compared += 1;
            let found = view.pixel(x, y);
            if !found.is_some_and(|found| distance(found, wanted) <= FLAT_TOLERANCE) {
                wrong += 1;
                first.get_or_insert((x, y, wanted, found));
            }
        }
    }
    let total = (rect.width * rect.height).max(1) as usize;
    let expected = format!(
        "{compared} flat pixels of {total} as the reference has them ({}%)",
        compared * 100 / total
    );
    let actual = match first {
        None => expected.clone(),
        Some((x, y, wanted, found)) => format!(
            "{wrong} differ, the first at ({x}, {y}): {} where the reference has {}",
            found.map_or_else(|| "nothing".to_string(), rgb),
            rgb(wanted)
        ),
    };
    rec.text("picture.flat", expected, actual);
}

/// A button of a footer: its box, its paint, and its label's colour.
fn check_button(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    name: &str,
    id: &'static str,
    fit: Fit,
    fill: Rgba<u8>,
) {
    let Some((rect, record)) = check_box(rec, subject, expected, name, id, fit) else {
        return;
    };
    let button_fill = check_part_paint(rec, subject, name, &record.style, rect, fill, &Side::ALL);
    let label = pixels(rect).inset(2);
    check_ink_color(
        rec,
        &subject.view,
        &format!("{name}.color"),
        label,
        button_fill,
        css_color(&record.style, "color"),
        TEXT_COLOR_TOLERANCE,
    );
}

/// The footer of a popover without pages, and its buttons.
fn check_footer(rec: &mut Recorder, subject: &Subject<'_>, expected: &Expected, fill: Rgba<u8>) {
    if check_box(rec, subject, expected, "footer", part::FOOTER, Fit::EXACT).is_none() {
        return;
    }
    let vertical = expected.name().contains("/footer-vertical/");
    // In a row at the end, a button as wide as its label starts that width
    // from the end; stacked, each is as wide as the footer.
    let fit = if vertical {
        Fit::EXACT
    } else {
        Fit::TEXT.x(Placing::ByText)
    };
    check_button(rec, subject, expected, "primary", part::PRIMARY, fit, fill);
    check_button(
        rec,
        subject,
        expected,
        "secondary",
        part::SECONDARY,
        fit,
        fill,
    );
}

/// The footer of a tour: Back and Next, and the dots or the page count.
fn check_carousel_footer(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
    fill: Rgba<u8>,
) {
    if check_box(
        rec,
        subject,
        expected,
        "carouselFooter",
        part::CAROUSEL_FOOTER,
        Fit::EXACT,
    )
    .is_none()
    {
        return;
    }
    for (name, id) in [("previous", part::PREVIOUS), ("next", part::NEXT)] {
        check_button(rec, subject, expected, name, id, Fit::EXACT, fill);
    }
    if let Some((count, record)) = check_box(
        rec,
        subject,
        expected,
        "pageCount",
        part::PAGE_COUNT,
        Fit::TEXT.x(Placing::ByText),
    ) {
        let region = pixels(count);
        check_ink_color(
            rec,
            &subject.view,
            "pageCount.color",
            region,
            fill,
            css_color(&record.style, "color"),
            TEXT_COLOR_TOLERANCE,
        );
        check_ink_box(
            rec,
            &subject.view,
            reference,
            "pageCount.ink",
            region.inset(-2),
            (region.x - 2, region.y),
        );
    }
    check_box(rec, subject, expected, "nav", part::NAV, Fit::EXACT);
    check_dots(rec, subject, expected, fill);
}

/// The dots: each one's box and colour, in page order, and the focus ring
/// round the one that has it.
fn check_dots(rec: &mut Recorder, subject: &Subject<'_>, expected: &Expected, fill: Rgba<u8>) {
    let found = subject.parts_named(part::DOT);
    let records: Vec<(String, Part)> = (1..)
        .map(|index| format!("dot{index}"))
        .map_while(|name| Some((name.clone(), expected.part_record(&name)?)))
        .collect();
    if found.len() != records.len() {
        rec.fail(
            "dots",
            &format!("{} dots", records.len()),
            format!("{} observed as `{}`", found.len(), part::DOT),
        );
        return;
    }
    for ((name, record), dot) in records.iter().zip(found) {
        if let Some((x, y)) = record.position {
            rec.px(&format!("{name}.x"), x, dot.x);
            rec.px(&format!("{name}.y"), y, dot.y);
        }
        rec.px(&format!("{name}.width"), record.size.0, dot.width);
        rec.px(&format!("{name}.height"), record.size.1, dot.height);
        let middle = pixels(dot);
        let middle = (middle.x + middle.width / 2, middle.y + middle.height / 2);
        match record
            .style
            .get("backgroundColor")
            .and_then(|css| colour(css))
        {
            Some(colour) => rec.color(
                &format!("{name}.backgroundColor"),
                over(colour, fill),
                subject.view.pixel(middle.0, middle.1),
                1,
            ),
            None => rec.fail(
                &format!("{name}.backgroundColor"),
                "a colour",
                "none recorded",
            ),
        }
        if has_outline(&record.style) {
            // A dot's ends are half circles: they have no straight side for
            // a stroke to be read through, and their curve is the corners'.
            let sides = [Side::Top, Side::Bottom];
            check_outlined(rec, subject, name, &record.style, dot, fill, &sides);
        }
    }
}

/// Whether a style draws an outline that shows: Fluent leaves a
/// transparent one on a control that is not focused.
fn has_outline(style: &Style) -> bool {
    style
        .get("outlineStyle")
        .is_some_and(|style| style != "none")
        && length(style, "outlineWidth") > 0.
        && style
            .get("outlineColor")
            .and_then(|css| colour(css))
            .is_some_and(|colour| colour[3] > 0)
}

/// A CSS colour as the manifest records it: `rgb()`, `rgba()`, or the
/// `color(srgb r g b / a)` Chromium writes for a colour mixed with
/// transparency.
fn colour(css: &str) -> Option<Rgba<u8>> {
    if let Some(parsed) = reference::parse_color(css) {
        return Some(parsed);
    }
    let inner = css.trim().strip_prefix("color(srgb ")?.strip_suffix(')')?;
    let (channels, alpha) = match inner.split_once('/') {
        Some((channels, alpha)) => (channels, alpha.trim().parse::<f32>().ok()?),
        None => (inner, 1.),
    };
    let mut values = channels
        .split_whitespace()
        .map(|value| value.parse::<f32>().ok());
    let mut channel = || Some((values.next()?? * 255.).round().clamp(0., 255.) as u8);
    let (r, g, b) = (channel()?, channel()?, channel()?);
    Some(Rgba([
        r,
        g,
        b,
        (alpha * 255.).round().clamp(0., 255.) as u8,
    ]))
}

/// Checks the shadow a `filter: drop-shadow(...)` casts under the surface,
/// as `popover.rs` does: just under the bottom edge near the start, which
/// is clear of the arrow and of the trigger, both at the middle.
fn check_drop_shadow(
    rec: &mut Recorder,
    view: &View<'_>,
    style: &Style,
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
            let end = layer.find(')')?;
            reference::parse_color(&layer[..=end])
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
