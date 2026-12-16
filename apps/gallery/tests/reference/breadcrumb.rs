//! Breadcrumb cases.

use fluent_gallery::case::{Case, State};
use fluent_gallery::pages::Page;
use fluent_gallery::pages::breadcrumb::{LONG, LONG_CURRENT};
use fluent_snapshot::reference::{Reference, Style};
use fluent_snapshot::{
    Capture, Corner, CornerModel, Interaction, Layer, PixelRect, Rect, Side, Target, View,
    edge_run, fit_corner_radius,
};
use gpui_fluent_ui::component::breadcrumb::part;
use gpui_fluent_ui::component::button::part as button_part;
use gpui_fluent_ui::component::menu::part as menu_part;
use gpui_fluent_ui::component::tooltip::part as tooltip_part;
use gpui_fluent_ui::theme::FluentAppearance;
use image::Rgba;

use crate::checks::{
    ARC_TOLERANCE, BoxModel, CaseResult, Expected, Fit, Placing, Recorder, Subject,
    TEXT_COLOR_TOLERANCE, check_fill, check_hairline_color, check_ink_box, check_ink_color,
    check_ink_weight, check_part_box, check_radii, check_strokes, css_color, distance, ink_in,
    length, pixels, rgb,
};
use crate::popover::{Floating, check_floating};
use crate::suite::{self, Worker};

/// The element ids of the reference's two items: their values on the page.
const ANCESTOR: &str = "files";
const CURRENT: &str = "reports";

/// How far in from each side of a chevron's box its ink is read, in pixels:
/// clear of the ancestor's high-contrast focus outline, which reaches three
/// pixels past the ancestor, and of the current page's, two pixels before
/// it. Fluent's chevron is drawn from 7.5 to 14 of its 20px square, so at
/// 12px it is 4.5px in from either side.
const DIVIDER_CLEARANCE: i64 = 3;

/// One breadcrumb case: the whole breadcrumb, with the item its name gives
/// in its state. The pointer is put on that item, not on the breadcrumb's
/// middle, which is the chevron; the keyboard reaches it as a person would.
pub fn case(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
) -> CaseResult {
    let name = case.name().to_string();
    if name.contains("/truncated/") {
        return truncated_case(worker, page, case, theme);
    }
    if name.contains("/tooltip/") {
        return tooltip_case(worker, page, case, theme);
    }
    if name.contains("/overflow/") {
        return overflow_case(worker, page, case, theme);
    }
    let target = if name.contains("/current/") {
        CURRENT
    } else {
        ANCESTOR
    };
    let arrow = name.contains("/arrow/");
    let spec = suite::spec(theme, case).interaction(Interaction::Rest);
    let capture = worker.session(spec, page, case, |session| {
        let item = Target::element(target);
        match case.state() {
            State::Hover => session.hover(&item)?,
            State::Pressed => session.press(&item)?,
            State::Focus => {
                // Tab reaches the ancestor; the current page is the next tab
                // stop, or in arrow mode the next item to the right.
                session.tab()?;
                if target == CURRENT {
                    if arrow {
                        session.key("right")?;
                    } else {
                        session.tab()?;
                    }
                }
            }
            _ => {}
        }
        session.capture()
    });
    let kept = capture.as_ref().ok().cloned();
    suite::checked(case, theme, capture, |rec, subject, expected, reference| {
        if let Some(capture) = &kept {
            check(rec, subject, capture, expected, reference);
        }
    })
}

fn overflow_case(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
) -> CaseResult {
    let spec = suite::spec(theme, case).viewport(720., 240.);
    if case.name().ends_with("/below") {
        let capture = worker.session(spec.padding(36.), page, case, |session| {
            session.click(&Target::element(part::OVERFLOW))?;
            session.hover(&Target::element("item7"))?;
            session.capture_of(&Target::element(menu_part::SURFACE))
        });
        return suite::checked(case, theme, capture, |rec, subject, expected, reference| {
            rec.px("width", expected.size.0, subject.width);
            rec.px("height", expected.size.1, subject.height);
            let model = BoxModel::from_style(&expected.style, subject.rect(), subject.ground);
            let fill = check_fill(rec, &subject.view, &model, "backgroundColor");
            check_strokes(rec, &subject.view, &model, fill, "");
            check_radii(rec, &subject.view, &model, "");
            if let Some((trigger, record)) = check_part_box(
                rec,
                subject,
                expected,
                "trigger",
                part::OVERFLOW,
                // The trigger follows a text item. Chromium rounds the
                // floating surface's anchor but keeps the trigger fractional.
                Fit::EXACT.x(Placing::ByText),
            ) {
                let model = BoxModel::from_style(&record.style, pixels(trigger), subject.ground);
                check_fill(rec, &subject.view, &model, "trigger.backgroundColor");
            }
            for id in ["item1", "item2", "item3"] {
                if let Some((rect, _)) = check_part_box(rec, subject, expected, id, id, Fit::EXACT)
                {
                    let region = pixels(rect);
                    check_ink_box(
                        rec,
                        &subject.view,
                        reference,
                        &format!("{id}.ink"),
                        region,
                        (region.x, region.y),
                    );
                }
            }
        });
    }
    let capture = worker.capture(spec, page, case);
    suite::checked(case, theme, capture, |rec, subject, expected, reference| {
        rec.px("height", expected.size.1, subject.height);
        check_part_box(
            rec,
            subject,
            expected,
            "overflow",
            part::OVERFLOW,
            Fit::EXACT.x(Placing::ByText),
        );
        if let Some((rect, record)) = check_part_box(
            rec,
            subject,
            expected,
            "overflowIcon",
            button_part::ICON,
            Fit::EXACT.x(Placing::ByText),
        ) {
            let region = pixels(rect);
            let ground = (region.x, region.y);
            check_ink_box(
                rec,
                &subject.view,
                reference,
                "overflow.icon.ink",
                region,
                ground,
            );
            check_hairline_color(
                rec,
                &subject.view,
                reference,
                "overflow.icon.color",
                region,
                ground,
                css_color(&record.style, "color"),
            );
        }
    })
}

/// Checks one breadcrumb against the reference's record of it.
pub fn check(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    capture: &Capture,
    expected: &Expected,
    reference: Option<&Reference>,
) {
    // As wide as its two labels make it.
    rec.px_text("width", expected.size.0, subject.width);
    rec.px("height", expected.size.1, subject.height);

    check_part_box(rec, subject, expected, "list", part::LIST, Fit::TEXT);
    let ancestor = check_part_box(rec, subject, expected, "ancestor", ANCESTOR, Fit::TEXT);
    let icon = check_part_box(rec, subject, expected, "icon", part::ICON, Fit::EXACT);
    // After the ancestor's label, so placed by it.
    let divider = check_part_box(
        rec,
        subject,
        expected,
        "divider",
        part::DIVIDER,
        Fit::EXACT.x(Placing::ByText),
    );
    let current = check_part_box(
        rec,
        subject,
        expected,
        "current",
        CURRENT,
        Fit::TEXT.x(Placing::ByText),
    );

    let parts = Parts {
        subject,
        capture,
        reference,
    };
    if let Some((rect, record)) = ancestor {
        // The label starts past the glyph, which is placed exactly.
        let label_from = icon
            .as_ref()
            .map(|(icon, _)| (icon.right() - rect.x).round() as i64 + 1);
        let item = Item {
            name: "ancestor",
            id: ANCESTOR,
            rect,
            position: record.position,
            style: &record.style,
            label_from,
            // The chevron is past its right side.
            beside: Side::Right,
        };
        parts.check_item(rec, &item);
    }
    if let Some((rect, record)) = current {
        let item = Item {
            name: "current",
            id: CURRENT,
            rect,
            position: record.position,
            style: &record.style,
            label_from: None,
            beside: Side::Left,
        };
        parts.check_item(rec, &item);
    }

    // The glyphs' colour: their strokes are thinner than a pixel. The
    // corner of each one's square is clear of it in both images.
    if let Some((rect, record)) = &icon {
        let region = pixels(*rect);
        let ground_at = (region.x, region.bottom() - 1);
        check_ink_box(rec, &subject.view, reference, "icon.ink", region, ground_at);
        check_hairline_color(
            rec,
            &subject.view,
            reference,
            "icon.color",
            region,
            ground_at,
            css_color(&record.style, "color"),
        );
        // Which half of a bundled glyph shows: the filled one covers far
        // more of the same box than the regular one.
        check_ink_weight(
            rec,
            &subject.view,
            reference,
            "icon.weight",
            region,
            ground_at,
        );
    }
    if let Some((rect, record)) = &divider {
        let whole = pixels(*rect);
        let region = PixelRect::new(
            whole.x + DIVIDER_CLEARANCE,
            whole.y,
            whole.width - 2 * DIVIDER_CLEARANCE,
            whole.height,
        );
        let ground_at = (region.x, region.bottom() - 1);
        check_hairline_color(
            rec,
            &subject.view,
            reference,
            "divider.color",
            region,
            ground_at,
            css_color(&record.style, "color"),
        );
        // Where its ink is, from the chevron's own corner in each image:
        // the chevron follows the ancestor's label, which GPUI makes up to a
        // pixel wider.
        let local = PixelRect::new(DIVIDER_CLEARANCE, 0, region.width, region.height);
        parts.check_ink_in(
            rec,
            "divider.ink",
            part::DIVIDER,
            record.position,
            local,
            (local.x, local.bottom() - 1),
        );
    }
}

/// One item's button, as the checks of what it paints need it.
struct Item<'a> {
    name: &'static str,
    id: &'static str,
    rect: Rect,
    position: Option<(f32, f32)>,
    style: &'a Style,
    /// Where its label's region starts, from the item's corner, for an item
    /// with a glyph.
    label_from: Option<i64>,
    /// The side the chevron is past, which has no clear ground beyond it.
    beside: Side,
}

/// What the checks of a part read: the case, the capture it is in, and the
/// reference PNG.
struct Parts<'a> {
    subject: &'a Subject<'a>,
    capture: &'a Capture,
    reference: Option<&'a Reference>,
}

impl Parts<'_> {
    /// Checks one item's button: its fill, its strokes and corners, which
    /// carry the focus indicator, what is around it, and its label's colour
    /// and ink.
    fn check_item(&self, rec: &mut Recorder, item: &Item<'_>) {
        let view = &self.subject.view;
        let name = item.name;
        let prefix = format!("{name}.");
        let model = BoxModel::from_style(item.style, pixels(item.rect), self.subject.ground);
        let fill = check_fill(rec, view, &model, &format!("{name}.backgroundColor"));
        check_strokes(rec, view, &model, fill, &prefix);

        // The outline that high contrast paints, a pixel off the box for
        // the ancestor's link, with the ground between the two.
        let offset = length(item.style, "outlineOffset").round() as i64;
        let outline = model.outline.filter(|_| offset > 0);
        match outline {
            Some(outline) => check_radii_inside(rec, view, &model, outline, offset, &prefix),
            None => check_radii(rec, view, &model, &prefix),
        }
        let mut outer = model.clone();
        if model.outline.is_some() && offset > 0 {
            outer.rect = PixelRect::new(
                model.rect.x - offset,
                model.rect.y - offset,
                model.rect.width + 2 * offset,
                model.rect.height + 2 * offset,
            );
            outer.radii = model.radii.map(|radius| radius + offset as f32);
        }
        let sides: Vec<Side> = Side::ALL
            .into_iter()
            .filter(|side| *side != item.beside)
            .collect();
        check_outside_on(rec, view, &outer, &prefix, &sides);

        // The label, inside the strokes and padding, after any glyph, read
        // from the item's own corner in each image: the current page follows
        // the ancestor's label and the chevron, and GPUI makes that label up
        // to a pixel wider. Four pixels in, the region is clear of a large
        // item's focus ring, whose 6px corners reach three pixels in along
        // the diagonal.
        let item_rect = pixels(item.rect);
        let clear = 4;
        let left = item.label_from.unwrap_or(clear);
        let region = PixelRect::new(
            left,
            clear,
            item_rect.width - clear - left,
            item_rect.height - 2 * clear,
        );
        if let Some(ours) = Subject::element(self.capture, item.id, self.subject.ground) {
            check_ink_color(
                rec,
                &ours.view,
                &format!("{name}.color"),
                region,
                fill,
                css_color(item.style, "color"),
                TEXT_COLOR_TOLERANCE,
            );
        }
        // The region's corner is the item's fill in both images.
        self.check_ink_in(
            rec,
            &format!("{name}.ink"),
            item.id,
            item.position,
            region,
            (region.x, region.y),
        );
    }

    /// Checks where the ink is in `region` of the part `id`, read from the
    /// part's own corner in each image: ours as it was laid out, the
    /// reference's at `position`, where the manifest has it.
    fn check_ink_in(
        &self,
        rec: &mut Recorder,
        property: &str,
        id: &'static str,
        position: Option<(f32, f32)>,
        region: PixelRect,
        ground_at: (i64, i64),
    ) {
        let (Some(reference), Some((x, y))) = (self.reference, position) else {
            rec.png_skipped(property);
            return;
        };
        let Some(ours) = Subject::element(self.capture, id, self.subject.ground) else {
            rec.fail(property, "an observed part", "none");
            return;
        };
        let device = |css: f32| (css * reference.scale).round() as i64;
        let theirs = View::new(
            &reference.image,
            device(reference.origin.0 + x),
            device(reference.origin.1 + y),
        );
        let read = |view: &View<'_>| {
            let ground = view.pixel(ground_at.0, ground_at.1)?;
            ink_in(view, region, ground)
        };
        rec.ink(property, read(&theirs), read(&ours.view));
    }
}

/// [`check_radii`] for a box whose outline stands `offset` pixels off it,
/// with the ground between the two: each corner is fitted with the outline,
/// the gap and then the box's own strokes and fill, as CSS draws them.
fn check_radii_inside(
    rec: &mut Recorder,
    view: &View<'_>,
    model: &BoxModel,
    (width, color): (i64, Rgba<u8>),
    offset: i64,
    prefix: &str,
) {
    for (index, corner) in Corner::ALL.into_iter().enumerate() {
        let expected = model.radii[index];
        let vertical = match corner {
            Corner::TopLeft | Corner::BottomLeft => 3,
            Corner::TopRight | Corner::BottomRight => 1,
        };
        let mut layers = vec![
            Layer {
                inset: -((offset + width) as f32),
                color,
            },
            Layer {
                inset: -(offset as f32),
                color: model.ground,
            },
        ];
        let mut inset = 0.;
        for (stroke, color) in &model.strokes[vertical] {
            layers.push(Layer {
                inset,
                color: *color,
            });
            inset += *stroke as f32;
        }
        layers.push(Layer {
            inset,
            color: model.fill,
        });
        let corner_model = CornerModel {
            ground: model.ground,
            layers,
            horizontal_stroke: None,
            band: None,
        };
        // The window `check_radii` reads a corner in.
        let window = (expected.ceil() as i64 + if expected > 8. { 1 } else { 2 }).max(4);
        let Some(fit) = fit_corner_radius(view, model.rect, corner, &corner_model, window) else {
            continue;
        };
        rec.px(
            &format!("{prefix}border{}Radius", corner.css()),
            expected,
            fit.radius,
        );
    }
}

/// [`crate::checks::check_outside`] on some of the box's sides: its outline,
/// or nothing, and then two pixels of ground. A side that the chevron is
/// past is left out: in both renderers its ink is within two pixels of a
/// focused item's outline.
pub(crate) fn check_outside_on(
    rec: &mut Recorder,
    view: &View<'_>,
    model: &BoxModel,
    prefix: &str,
    sides: &[Side],
) {
    let expected: Vec<(i64, Rgba<u8>)> = model.outline.into_iter().collect();
    let total: i64 = expected.iter().map(|(width, _)| width).sum();
    let describe = |strokes: &[(i64, Rgba<u8>)]| {
        if strokes.is_empty() {
            return "none".to_string();
        }
        strokes
            .iter()
            .map(|(width, color)| format!("{width}px {}", rgb(*color)))
            .collect::<Vec<_>>()
            .join(", then ")
    };
    let mut actual = describe(&expected);
    for side in sides.iter().copied() {
        let length = match side {
            Side::Top | Side::Bottom => model.rect.width,
            Side::Left | Side::Right => model.rect.height,
        };
        let mut found = edge_run(view, model.rect, side, length / 2, -(total + 2), 0);
        found.reverse();
        let [top_left, top_right, bottom_right, bottom_left] = model.radii;
        let (first, second) = match side {
            Side::Top => (top_left, top_right),
            Side::Right => (top_right, bottom_right),
            Side::Bottom => (bottom_left, bottom_right),
            Side::Left => (top_left, bottom_left),
        };
        let arc = first + second >= length as f32 - 0.5;
        let tolerance = if arc { ARC_TOLERANCE } else { 0 };
        let wanted = expected
            .iter()
            .flat_map(|(width, color)| std::iter::repeat_n(*color, *width as usize))
            .chain(std::iter::repeat_n(model.ground, 2));
        let pass = found
            .iter()
            .zip(wanted)
            .all(|(found, wanted)| found.is_some_and(|found| distance(found, wanted) <= tolerance));
        if !pass {
            let mut runs: Vec<(i64, Rgba<u8>)> = Vec::new();
            for pixel in found.iter().flatten() {
                match runs.last_mut() {
                    Some((width, color)) if color == pixel => *width += 1,
                    _ => runs.push((1, *pixel)),
                }
            }
            actual = format!(
                "{} on the {} side",
                describe(&runs),
                side.css().to_lowercase()
            );
            break;
        }
    }
    rec.text(&format!("{prefix}outline"), describe(&expected), actual);
}

/// A long path at rest: Files, then two names cut to 30 characters and
/// "...", each item where the cut labels before it put it.
fn truncated_case(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
) -> CaseResult {
    // The large path is 614px wide, past the default viewport.
    let capture = worker.capture(suite::spec(theme, case).viewport(800., 360.), page, case);
    let kept = capture.as_ref().ok().cloned();
    suite::checked(case, theme, capture, |rec, subject, expected, reference| {
        let Some(capture) = &kept else {
            return;
        };
        rec.px_text("width", expected.size.0, subject.width);
        rec.px("height", expected.size.1, subject.height);
        check_part_box(rec, subject, expected, "list", part::LIST, Fit::TEXT);
        let parts = Parts {
            subject,
            capture,
            reference,
        };
        let items = [
            ("first", ANCESTOR, Fit::TEXT, Side::Right),
            ("long", LONG, Fit::TEXT.x(Placing::ByText), Side::Right),
            (
                "current",
                LONG_CURRENT,
                Fit::TEXT.x(Placing::ByText),
                Side::Left,
            ),
        ];
        for (name, id, fit, beside) in items {
            if let Some((rect, record)) = check_part_box(rec, subject, expected, name, id, fit) {
                let item = Item {
                    name,
                    id,
                    rect,
                    position: record.position,
                    style: &record.style,
                    label_from: None,
                    beside,
                };
                parts.check_item(rec, &item);
            }
        }
    })
}

/// The cut ancestor's tooltip, shown above it: checked as the Tooltip
/// section's are, the ancestor as its trigger.
fn tooltip_case(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
) -> CaseResult {
    let capture = crate::popover::capture(worker, page, case, theme);
    suite::checked_in(case, theme, capture, |rec, capture, expected, reference| {
        let floating = Floating {
            surface: tooltip_part::SURFACE,
            arrow: tooltip_part::ARROW,
            trigger: LONG,
            text_sized: true,
        };
        let (subject, rect) = check_floating(rec, capture, expected, reference, &floating)?;
        let style = &expected.style;
        let fill = crate::checks::over(css_color(style, "backgroundColor"), capture.canvas);
        // The whole name, inside the padding and the stroke.
        let inset = |side: &str| {
            (length(style, &format!("padding{side}"))
                + length(style, &format!("border{side}Width")))
            .round() as i64
        };
        let region = PixelRect::new(
            inset("Left"),
            inset("Top"),
            subject.rect().width - inset("Left") - inset("Right"),
            subject.rect().height - inset("Top") - inset("Bottom"),
        );
        check_ink_color(
            rec,
            &subject.view,
            "color",
            region,
            fill,
            css_color(style, "color"),
            TEXT_COLOR_TOLERANCE,
        );
        check_ink_box(
            rec,
            &subject.view,
            reference,
            "ink",
            region,
            (region.right() - 1, region.bottom() - 1),
        );
        Some(rect)
    })
}
