//! AvatarGroup cases.
//!
//! A closed group is checked as a row of avatars and a button: each avatar's
//! box, disc and initials as Avatar's cases are, the stack's rings, and the
//! overflow button's box, colours and count or glyph. The pie is checked by
//! its slices: each one's fill, its initials or glyph against the PNG, and
//! the dividers between them. The open popover and the tooltip are checked
//! as surfaces, with the button below them.

use std::rc::Rc;

use fluent_gallery::case::{Case, State};
use fluent_gallery::pages::Page;
use fluent_snapshot::reference::{self, Reference, Style};
use fluent_snapshot::{Capture, Interaction, PixelRect, Rect, Side, Target, View};
use gpui_fluent_ui::component::avatargroup::part;
use gpui_fluent_ui::component::{avatar, popover, tooltip};
use gpui_fluent_ui::theme::FluentAppearance;
use image::Rgba;

use crate::checks::{
    ARC_TOLERANCE, BLEND_TOLERANCE, BoxModel, CENTRING_TOLERANCE, CaseResult, Expected, Fit,
    Recorder, Subject, TEXT_COLOR_TOLERANCE, check_fill, check_hairline_color, check_ink_box,
    check_ink_color, check_part_box, check_radii, check_strokes_on, css_color, length, over,
    pixels,
};
use crate::popover::{SHADOW_TOLERANCE, check_shaded_trigger};
use crate::suite::{self, Worker};

/// The ids of the inline items the reference measures, `part::item(1)` on.
const ITEMS: [&str; 4] = ["item1", "item2", "item3", "item4"];

/// The window a case is captured in: wide enough for the widest group, the
/// spread of five 128px avatars and the button, and tall enough for the
/// scrolling list's stage with room round it.
const VIEWPORT: (f32, f32) = (800., 480.);

/// How far a pixel of the test picture may be from the reference's, in
/// levels per channel, where the picture is one colour all round it.
///
/// The picture is a 320 by 240 PNG drawn at 32 or 64 pixels: each renderer
/// filters it down its own way, which leaves a flat area's colour within a
/// level or two.
const PICTURE_TOLERANCE: u8 = 2;

/// Where in an avatar's box the test picture is read: its middle, which is
/// the sun, and three points of sky and ground clear of every edge, as
/// fractions of the box.
const PICTURE_POINTS: [(&str, f32, f32); 4] = [
    ("sun", 0.5, 0.5),
    ("sky", 0.5, 0.15),
    ("ground", 0.5, 0.88),
    ("skyRight", 0.85, 0.3),
];

/// One AvatarGroup case.
pub fn case(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
) -> CaseResult {
    let name = case.name().to_string();
    if name.starts_with("avatargroup/popover/") {
        surface_case(worker, page, case, theme)
    } else if name == "avatargroup/tooltip" {
        tooltip_case(worker, page, case, theme)
    } else {
        group_case(worker, page, case, theme)
    }
}

/// A group, with its overflow button in the case's state: the pointer on
/// the button, not on the group's middle, and the keyboard's focus on it by
/// Tab, as the button is the group's one tab stop.
fn group_case(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
) -> CaseResult {
    let spec = suite::spec(theme, case)
        .viewport(VIEWPORT.0, VIEWPORT.1)
        .interaction(Interaction::Rest);
    let state = case.state();
    let capture = worker.session(spec, page, case, |session| {
        let button = Target::element(part::OVERFLOW);
        match state {
            State::Hover => session.hover(&button)?,
            State::Pressed => session.press(&button)?,
            State::Focus => session.tab()?,
            _ => {}
        }
        session.capture()
    });
    // `Subject::element` takes the case's id as a `&'static str`, as a
    // component's part ids are. A case's name lives as long as the suite.
    let id: &'static str = Box::leak(case.name().to_string().into_boxed_str());
    suite::checked_in(
        case,
        theme,
        capture.map(Rc::new),
        |rec, capture, expected, reference| check_group(rec, capture, expected, reference, id),
    )
}

/// Checks one group; returns the case's box in the capture, for the image.
fn check_group(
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
            "the group",
            format!("no element observed as `{id}`"),
        );
        return None;
    };
    rec.px("width", expected.size.0, subject.width);
    rec.px("height", expected.size.1, subject.height);

    let group = capture.element(id)?;
    let parts = Parts {
        capture,
        group,
        subject: &subject,
        expected,
        reference,
    };
    if id.contains("/pie/") {
        parts.check_pie(rec);
    } else {
        parts.check_row(rec, id.contains("/stack/"), id.ends_with("/open"));
    }

    let scale = capture.scale;
    Some(PixelRect::new(
        ((capture.origin.0 + group.x) * scale).round() as i64,
        ((capture.origin.1 + group.y) * scale).round() as i64,
        (group.width * scale).round() as i64,
        (group.height * scale).round() as i64,
    ))
}

/// What the checks of one group read.
struct Parts<'a> {
    capture: &'a Capture,
    /// The group's box in the capture.
    group: Rect,
    subject: &'a Subject<'a>,
    expected: &'a Expected,
    reference: Option<&'a Reference>,
}

impl Parts<'_> {
    /// The box of the part `id` inside the element `scope`, from the
    /// group's corner.
    fn within(&self, scope: &'static str, id: &'static str) -> Option<Rect> {
        let found = self.capture.element_within(scope, id)?;
        Some(Rect::new(
            found.x - self.group.x,
            found.y - self.group.y,
            found.width,
            found.height,
        ))
    }

    /// Checks a part that is inside an item against its record.
    fn check_nested(
        &self,
        rec: &mut Recorder,
        name: &str,
        scope: &'static str,
        id: &'static str,
    ) -> Option<(Rect, reference::Part)> {
        let record = self.expected.part_record(name)?;
        let Some(found) = self.within(scope, id) else {
            rec.fail(
                name,
                "a part of the item",
                format!("no `{id}` in `{scope}`"),
            );
            return None;
        };
        if let Some((x, y)) = record.position {
            rec.px(&format!("{name}.x"), x, found.x);
            rec.px(&format!("{name}.y"), y, found.y);
        }
        rec.px(&format!("{name}.width"), record.size.0, found.width);
        rec.px(&format!("{name}.height"), record.size.1, found.height);
        Some((found, record))
    }

    /// A row: each avatar, the stack's rings, and the overflow button.
    fn check_row(&self, rec: &mut Recorder, stacked: bool, open: bool) {
        let view = &self.subject.view;
        let ground = self.subject.ground;
        let mut items = Vec::new();
        for (index, item_id) in ITEMS.iter().enumerate() {
            let name = format!("item{}", index + 1);
            if self.expected.part_record(&name).is_none() {
                break;
            }
            if let Some((rect, record)) =
                check_part_box(rec, self.subject, self.expected, &name, item_id, Fit::EXACT)
            {
                items.push((index + 1, *item_id, rect, record));
            }
        }
        let overflow = self.expected.part_record("overflow").and_then(|_| {
            check_part_box(
                rec,
                self.subject,
                self.expected,
                "overflow",
                part::OVERFLOW,
                Fit::EXACT,
            )
        });

        for (position, (n, item_id, rect, record)) in items.iter().enumerate() {
            // What covers the item's right side: the next one's ring.
            let covered_from = items
                .get(position + 1)
                .map(|(_, _, next, record)| next.x - ring_width(&record.style))
                .or_else(|| {
                    overflow
                        .as_ref()
                        .filter(|_| stacked)
                        .map(|(button, record)| button.x - ring_width(&record.style))
                });
            self.check_avatar(rec, *n, item_id, covered_from, open);
            if stacked {
                check_ring(rec, view, &format!("item{n}"), *rect, &record.style);
            }
        }

        let Some((rect, record)) = overflow else {
            return;
        };
        if stacked {
            check_ring(rec, view, "overflow", rect, &record.style);
        }
        let pixel_rect = pixels(rect);
        if open {
            // Under the surface's shadow: its colours are read from the PNG.
            check_shaded_trigger(rec, view, self.reference, rect, Side::Bottom);
            return;
        }
        let model = BoxModel::from_style(&record.style, pixel_rect, ground);
        let fill = check_fill(rec, view, &model, "overflow.backgroundColor");
        // A count wider than the circle inside the border, as `+3` is at
        // 16px, runs over the left and right strokes, in Fluent too.
        let border = length(&record.style, "borderLeftWidth").round() as i64;
        let sides: &[Side] = if count_reaches_border(view, pixel_rect, border, fill) {
            &[Side::Top, Side::Bottom]
        } else {
            &Side::ALL
        };
        check_strokes_on(rec, view, &model, fill, "overflow.", sides);
        if !stacked {
            // A corner is fitted over a window past the box, which in a
            // stack is the ring and the avatar before it.
            check_radii(rec, view, &model, "overflow.");
        }
        let color = css_color(&record.style, "color");
        let border = length(&record.style, "borderTopWidth").round() as i64;
        let ground_at = (
            pixel_rect.x + pixel_rect.width / 2,
            pixel_rect.y + border + 1,
        );
        if self.expected.part_record("overflowIcon").is_some() {
            let Some((glyph, _)) = check_part_box(
                rec,
                self.subject,
                self.expected,
                "overflowIcon",
                part::OVERFLOW_ICON,
                Fit::EXACT,
            ) else {
                return;
            };
            // The dots, inside the border: at the smaller sizes the glyph's
            // box is wider than the circle inside the border.
            let glyph = pixels(glyph);
            let region = intersect(
                glyph,
                content_band(pixel_rect, glyph.height as f32 / 2., border + 1),
            );
            // The dots are a pixel or two across, in the reference too: no
            // pixel of them is wholly the text's colour.
            check_hairline_color(
                rec,
                view,
                self.reference,
                "overflow.color",
                region,
                ground_at,
                color,
            );
            check_ink_box(rec, view, self.reference, "overflow.ink", region, ground_at);
            return;
        }
        // The count's glyphs, in the band of its font size across the
        // middle, as an avatar's initials are read.
        let region = content_band(
            pixel_rect,
            length(&record.style, "fontSize") / 2. + 1.,
            border + 1,
        );
        check_ink_color(
            rec,
            view,
            "overflow.color",
            region,
            fill,
            color,
            TEXT_COLOR_TOLERANCE,
        );
        check_ink_box(rec, view, self.reference, "overflow.ink", region, ground_at);
    }

    /// One inline avatar: its disc, its fill and its initials or glyph, or
    /// its picture. `covered_from` is where the next item's ring starts, in
    /// a stack. With the popover `open`, its surface's shadow is over the
    /// row, and the colours are read against the PNG.
    fn check_avatar(
        &self,
        rec: &mut Recorder,
        n: usize,
        item_id: &'static str,
        covered_from: Option<f32>,
        open: bool,
    ) {
        let view = &self.subject.view;
        let ground = self.subject.ground;
        let icon = self.expected.part_record(&format!("icon{n}")).is_some();
        let (disc_name, disc_id) = if icon {
            (format!("icon{n}"), avatar::part::ICON)
        } else {
            (format!("initials{n}"), avatar::part::INITIALS)
        };
        let Some((disc, record)) = self.check_nested(rec, &disc_name, item_id, disc_id) else {
            return;
        };
        if self.expected.part_record(&format!("image{n}")).is_some() {
            if let Some((image, _)) =
                self.check_nested(rec, &format!("image{n}"), item_id, avatar::part::IMAGE)
            {
                check_picture(
                    rec,
                    view,
                    self.reference,
                    &format!("image{n}"),
                    pixels(image),
                    covered_from,
                );
            }
            return;
        }
        let disc_rect = pixels(disc);
        let model = BoxModel::from_style(&record.style, disc_rect, ground);
        let fill = if open {
            model.fill
        } else {
            check_fill(rec, view, &model, &format!("{disc_name}.backgroundColor"))
        };
        // The initials or the glyph, in the band across the disc's middle,
        // short of the next item's ring.
        let overhang = if icon { 0. } else { 1. };
        let mut region = content_band(
            disc_rect,
            length(&record.style, "fontSize") / 2. + overhang,
            1,
        );
        if let Some(from) = covered_from {
            let right = (from.floor() as i64 - 1).min(region.right());
            region = PixelRect::new(region.x, region.y, right - region.x, region.height);
        }
        let color = css_color(&record.style, "color");
        if open {
            check_shaded_disc(rec, view, self.reference, &disc_name, disc_rect, region);
            return;
        }
        if icon {
            let ground_at = (disc_rect.x + disc_rect.width / 2, disc_rect.y + 2);
            check_hairline_color(
                rec,
                view,
                self.reference,
                &format!("{disc_name}.color"),
                region,
                ground_at,
                color,
            );
            check_ink_box(
                rec,
                view,
                self.reference,
                &format!("{disc_name}.ink"),
                region,
                ground_at,
            );
        } else {
            check_ink_color(
                rec,
                view,
                &format!("{disc_name}.color"),
                region,
                fill,
                color,
                TEXT_COLOR_TOLERANCE,
            );
            let ground_at = (disc_rect.x + disc_rect.width / 2, disc_rect.y + 2);
            check_ink_box(
                rec,
                view,
                self.reference,
                &format!("{disc_name}.ink"),
                region,
                ground_at,
            );
        }
    }

    /// The pie: the slices' boxes, each one's fill and what is on it, the
    /// dividers, and the button over it all.
    fn check_pie(&self, rec: &mut Recorder) {
        let view = &self.subject.view;
        let ground = self.subject.ground;
        let edge = self.expected.size.0;
        let button = check_part_box(
            rec,
            self.subject,
            self.expected,
            "overflow",
            part::OVERFLOW,
            Fit::EXACT,
        );
        let people = (1..=3)
            .take_while(|n| self.expected.part_record(&format!("item{n}")).is_some())
            .count();
        // `usePieStyles`: the divider is the stack's ring's width.
        let divider = match edge {
            e if e < 56. => 2.,
            e if e < 72. => 3.,
            _ => 4.,
        };
        // The button's border is round the circle, over the slices: in high
        // contrast and with the keyboard's focus it shows, and nothing of a
        // slice is read under it.
        let border = button.as_ref().map_or(0., |(_, record)| {
            length(&record.style, "borderTopWidth").round()
        });
        let slices = pie_slices(people, edge, divider);
        for (index, (slice, scale)) in slices.iter().enumerate() {
            let n = index + 1;
            // The slice's own box is not checked: Fluent's is at a half pixel
            // where the divider is an odd width, which GPUI's layout puts on
            // a whole one. Where the circle is cut is checked by its pixels:
            // the fills, the dividers and what is on each slice.
            check_part_box(
                rec,
                self.subject,
                self.expected,
                &format!("item{n}"),
                ITEMS[index],
                Fit::EXACT,
            );
            let icon = self.expected.part_record(&format!("icon{n}")).is_some();
            let disc_name = if icon {
                format!("icon{n}")
            } else {
                format!("initials{n}")
            };
            let Some(record) = self.expected.part_record(&disc_name) else {
                rec.fail(&disc_name, "a part of the case", "not in the manifest");
                continue;
            };
            let Some(item) = self.expected.part_record(&format!("item{n}")) else {
                continue;
            };
            let (item_x, item_y) = item.position.unwrap_or_default();
            let item_box = Rect::new(item_x, item_y, item.size.0, item.size.1);
            // What is on the disc, as tall as the text or the glyph, scaled
            // with the avatar, centred in the avatar's box.
            let content_height = if icon {
                glyph_of(&record.style, item.size.0 / scale) * scale
            } else {
                length(&record.style, "fontSize") * scale + 2.
            };
            let content = Rect::new(
                item_box.x,
                item_box.y + (item_box.height - content_height) / 2.,
                item_box.width,
                content_height,
            );
            let image = self.expected.part_record(&format!("image{n}")).is_some();
            if image {
                let at = picture_point(*slice, content, edge, border);
                match self.reference {
                    Some(reference) => rec.png_color(
                        &format!("slice{n}.picture"),
                        reference.view().pixel(at.0, at.1),
                        view.pixel(at.0, at.1),
                        PICTURE_TOLERANCE,
                    ),
                    None => rec.png_skipped(&format!("slice{n}.picture")),
                }
                continue;
            }
            let fill = over(css_color(&record.style, "backgroundColor"), ground);
            let at = fill_point(view, self.reference, *slice, content, edge, border, fill);
            rec.color(
                &format!("slice{n}.backgroundColor"),
                fill,
                view.pixel(at.0, at.1),
                BLEND_TOLERANCE,
            );
            let region = inscribed(*slice, content, edge, border);
            if region.width <= 0 || region.height <= 0 {
                continue;
            }
            let color = css_color(&record.style, "color");
            let text = length(&record.style, "fontSize") * scale;
            if icon || text < 10. {
                // A glyph drawn this small has no whole pixel of its colour,
                // in the reference either: held to the PNG's coverage.
                check_hairline_color(
                    rec,
                    view,
                    self.reference,
                    &format!("slice{n}.color"),
                    region,
                    at,
                    color,
                );
            } else {
                check_ink_color(
                    rec,
                    view,
                    &format!("slice{n}.color"),
                    region,
                    fill,
                    color,
                    TEXT_COLOR_TOLERANCE,
                );
            }
            check_ink_box(
                rec,
                view,
                self.reference,
                &format!("slice{n}.ink"),
                region,
                at,
            );
        }

        // The dividers show what is under the pie: the page, or in high
        // contrast the pie's own background.
        let under = over(css_color(&self.expected.style, "backgroundColor"), ground);
        let half = (edge / 2.).floor() as i64;
        if people >= 2 {
            let y = if people == 2 { half } else { half / 2 };
            for x in [half - 1, half] {
                rec.color(
                    &format!("divider.vertical.{}", x - half + 1),
                    under,
                    view.pixel(x, y),
                    BLEND_TOLERANCE,
                );
            }
        }
        if people == 3 {
            let x = half + half / 2;
            for y in [half - 1, half] {
                rec.color(
                    &format!("divider.horizontal.{}", y - half + 1),
                    under,
                    view.pixel(x, y),
                    BLEND_TOLERANCE,
                );
            }
        }

        // Keyboard focus is a border in the focus colour round the circle,
        // over the slices; at rest the button paints nothing that is not
        // the page's.
        if let Some((_, record)) = button {
            let width = length(&record.style, "borderTopWidth").round() as i64;
            let border = css_color(&record.style, "borderTopColor");
            if self.expected.name().contains("/focus/") && border[3] == 255 {
                for depth in 0..width {
                    for (side, (x, y)) in [
                        ("Top", (half - 1, depth)),
                        ("Left", (depth, half - 1)),
                        ("Bottom", (half - 1, edge as i64 - 1 - depth)),
                        ("Right", (edge as i64 - 1 - depth, half - 1)),
                    ] {
                        rec.color(
                            &format!("overflow.border{side}.{depth}"),
                            border,
                            view.pixel(x, y),
                            ARC_TOLERANCE,
                        );
                    }
                }
            }
        }
    }
}

/// The width of the ring a stacked item's `box-shadow` draws: its spread,
/// the last length of `0px 0px 0px 2px`.
fn ring_width(style: &Style) -> f32 {
    style
        .get("boxShadow")
        .and_then(|shadow| shadow.split_whitespace().last())
        .and_then(reference::parse_px)
        .unwrap_or(0.)
}

/// The ring's colour, the colour that starts its `box-shadow`.
fn ring_color(style: &Style) -> Option<Rgba<u8>> {
    let shadow = style.get("boxShadow")?;
    let end = shadow.find(')')? + 1;
    let mut colour = Style::new();
    colour.insert("color".into(), shadow[..end].to_string());
    Some(css_color(&colour, "color"))
}

/// Checks a stacked item's ring: the pixels just outside its box on the
/// left, at its middle, are the ring's colour all the way out to its width.
fn check_ring(rec: &mut Recorder, view: &View<'_>, name: &str, rect: Rect, style: &Style) {
    let Some(color) = ring_color(style) else {
        rec.fail(&format!("{name}.ring"), "a ring", "no box-shadow");
        return;
    };
    let width = ring_width(style).round() as i64;
    let rect = pixels(rect);
    let y = rect.y + rect.height / 2;
    for depth in 1..=width {
        // The outermost pixel is on the ring's arc, which no row runs along
        // straight.
        let tolerance = if depth == width {
            ARC_TOLERANCE
        } else {
            BLEND_TOLERANCE
        };
        rec.color(
            &format!("{name}.ring.{depth}"),
            color,
            view.pixel(rect.x - depth, y),
            tolerance,
        );
    }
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

/// Whether what is on the button comes within reach of the left or right
/// stroke's check: whether the two columns just inside either border, in the two rows across the middle
/// where the circle's edge is upright, is anything but the fill.
fn count_reaches_border(view: &View<'_>, rect: PixelRect, border: i64, fill: Rgba<u8>) -> bool {
    let middle = rect.y + rect.height / 2;
    let rows = middle - 1..middle + 1;
    // The stroke is read two pixels past the border: those columns.
    [
        rect.x + border,
        rect.x + border + 1,
        rect.right() - 1 - border,
        rect.right() - 2 - border,
    ]
    .into_iter()
    .any(|x| {
        rows.clone().any(|y| {
            view.pixel(x, y).is_some_and(|pixel| {
                (0..3).any(|channel| pixel[channel].abs_diff(fill[channel]) > TEXT_COLOR_TOLERANCE)
            })
        })
    })
}

/// The part of `a` that is also in `b`.
fn intersect(a: PixelRect, b: PixelRect) -> PixelRect {
    let (left, top) = (a.x.max(b.x), a.y.max(b.y));
    let (right, bottom) = (a.right().min(b.right()), a.bottom().min(b.bottom()));
    PixelRect::new(left, top, (right - left).max(0), (bottom - top).max(0))
}

/// An avatar under the open surface's shadow: its fill, above the initials
/// or the glyph in `region`, and the most covered pixel of those, each read
/// against the PNG, as the button's are under it.
fn check_shaded_disc(
    rec: &mut Recorder,
    view: &View<'_>,
    reference: Option<&Reference>,
    name: &str,
    disc: PixelRect,
    region: PixelRect,
) {
    // Halfway between the disc's top and the band the content is in.
    let fill_at = (disc.x + disc.width / 2, (disc.y + region.y) / 2);
    let Some(reference) = reference else {
        rec.png_skipped(&format!("{name}.backgroundColor"));
        rec.png_skipped(&format!("{name}.color"));
        return;
    };
    let wanted = reference.view();
    rec.png_color(
        &format!("{name}.backgroundColor"),
        wanted.pixel(fill_at.0, fill_at.1),
        view.pixel(fill_at.0, fill_at.1),
        SHADOW_TOLERANCE,
    );
    let peak = |view: &View<'_>| {
        let ground = view.pixel(fill_at.0, fill_at.1)?;
        fluent_snapshot::ink_peak(view, region, ground)
    };
    rec.png_color(
        &format!("{name}.color"),
        peak(&wanted),
        peak(view),
        TEXT_COLOR_TOLERANCE,
    );
}

/// The test picture in an avatar's box, read at [`PICTURE_POINTS`] against
/// the PNG: those of them short of `covered_from`, where the next item of a
/// stack and its ring start.
fn check_picture(
    rec: &mut Recorder,
    view: &View<'_>,
    reference: Option<&Reference>,
    name: &str,
    rect: PixelRect,
    covered_from: Option<f32>,
) {
    for (point, x, y) in PICTURE_POINTS {
        let at = (
            rect.x + (rect.width as f32 * x) as i64,
            rect.y + (rect.height as f32 * y) as i64,
        );
        if covered_from.is_some_and(|from| at.0 as f32 + 1. > from) {
            continue;
        }
        let property = format!("{name}.{point}");
        match reference {
            Some(reference) => rec.png_color(
                &property,
                reference.view().pixel(at.0, at.1),
                view.pixel(at.0, at.1),
                PICTURE_TOLERANCE,
            ),
            None => rec.png_skipped(&property),
        }
    }
}

/// The person glyph's edge at an avatar's size, as the record of its disc
/// gives it (`fontSize` of the glyph's box), or Avatar's table.
fn glyph_of(style: &Style, edge: f32) -> f32 {
    let size = length(style, "fontSize");
    if size > 0. {
        return size;
    }
    match edge {
        e if e < 20. => 12.,
        e if e < 28. => 16.,
        e if e < 48. => 20.,
        e if e < 56. => 24.,
        e if e < 64. => 28.,
        e if e < 96. => 32.,
        _ => 48.,
    }
}

/// The pie's slices, as Fluent clips its items, and the scale each item is
/// drawn at: where there are two or three people, `divider` apart.
fn pie_slices(people: usize, edge: f32, divider: f32) -> Vec<(Rect, f32)> {
    let half = edge / 2.;
    let gap = divider / 2.;
    match people {
        0 => Vec::new(),
        1 => vec![(Rect::new(0., 0., edge, edge), 1.)],
        2 => vec![
            (Rect::new(0., 0., half - gap, edge), 1.),
            (Rect::new(half + gap, 0., half - gap, edge), 1.),
        ],
        _ => vec![
            (Rect::new(0., 0., half - gap, edge), 1.),
            (Rect::new(half + gap, 0., half - gap, half - gap), 0.5),
            (
                Rect::new(half + gap, half + gap, half - gap, half - gap),
                0.5,
            ),
        ],
    }
}

/// Whether the pixel at `(x, y)` is wholly inside the circle `edge` across,
/// with `margin` pixels to spare.
fn in_circle(x: i64, y: i64, edge: f32, margin: f32) -> bool {
    let radius = edge / 2.;
    let (cx, cy) = (x as f32 + 0.5 - radius, y as f32 + 0.5 - radius);
    (cx * cx + cy * cy).sqrt() <= radius - margin
}

/// The pixels of `slice` well inside the circle, clear of the button's
/// `border` round it, and clear of the band `content` takes by a pixel.
fn slice_pixels(slice: Rect, content: Rect, edge: f32, border: f32) -> Vec<(i64, i64)> {
    let x0 = slice.x.ceil() as i64 + 1;
    let x1 = slice.right().floor() as i64 - 1;
    let y0 = slice.y.ceil() as i64 + 1;
    let y1 = slice.bottom().floor() as i64 - 1;
    let outside = |y: i64| {
        let middle = y as f32 + 0.5;
        middle < content.y - 1. || middle > content.bottom() + 1.
    };
    (y0..y1)
        .flat_map(|y| (x0..x1).map(move |x| (x, y)))
        .filter(|&(x, y)| in_circle(x, y, edge, border + 1.5) && outside(y))
        .collect()
}

/// A pixel of a picture's slice to read the picture at: nearest the middle
/// column of the avatar's box, and then nearest its middle.
fn picture_point(slice: Rect, content: Rect, edge: f32, border: f32) -> (i64, i64) {
    let centre = (
        content.x + content.width / 2.,
        content.y + content.height / 2.,
    );
    let middle = (
        ((slice.x + slice.right()) / 2.) as i64,
        ((slice.y + slice.bottom()) / 2.) as i64,
    );
    slice_pixels(slice, content, edge, border)
        .into_iter()
        .min_by(|a, b| {
            let distance = |(x, y): (i64, i64)| {
                (x as f32 + 0.5 - centre.0).abs() * 4. + (y as f32 + 0.5 - centre.1).abs()
            };
            distance(*a).total_cmp(&distance(*b))
        })
        .unwrap_or(middle)
}

/// A pixel of `slice` that is the disc's `fill`, in the capture and in the
/// reference PNG: of the slice's pixels wholly inside it and the circle, the
/// one nearest the fill in both, as Avatar's cases find theirs. A fill that
/// is wrong all over the slice is still wrong there.
fn fill_point(
    view: &View<'_>,
    reference: Option<&Reference>,
    slice: Rect,
    content: Rect,
    edge: f32,
    border: f32,
    fill: Rgba<u8>,
) -> (i64, i64) {
    // Every pixel wholly inside the slice and the circle, the initials'
    // band too: in a small slice the gaps between the glyphs are the only
    // fill there is.
    let candidates: Vec<(i64, i64)> = (slice.y.ceil() as i64..slice.bottom().floor() as i64)
        .flat_map(|y| (slice.x.ceil() as i64..slice.right().floor() as i64).map(move |x| (x, y)))
        .filter(|&(x, y)| in_circle(x, y, edge, border + 0.5))
        .collect();
    let fallback = picture_point(slice, content, edge, border);
    let off = |view: &View<'_>, (x, y): (i64, i64)| {
        view.pixel(x, y).map_or(u32::MAX / 4, |pixel| {
            (0..3)
                .map(|channel| u32::from(pixel[channel].abs_diff(fill[channel])))
                .max()
                .unwrap_or(0)
        })
    };
    let theirs = reference.map(Reference::view);
    candidates
        .into_iter()
        .min_by_key(|&at| off(view, at) + theirs.as_ref().map_or(0, |theirs| off(theirs, at)))
        .unwrap_or(fallback)
}

/// The rectangle of `slice` over the band of `content` that is wholly inside
/// the circle and a pixel clear of the button's `border` round it, a pixel
/// in from the slice's edges: where the initials or the glyph are read, with none of the
/// circle's edge or the dividers in it.
fn inscribed(slice: Rect, content: Rect, edge: f32, border: f32) -> PixelRect {
    let top = (slice.y.max(content.y)).floor() as i64;
    let bottom = (slice.bottom().min(content.bottom())).ceil() as i64;
    let mut left = slice.x.ceil() as i64 + 1;
    let mut right = slice.right().floor() as i64 - 1;
    // Narrow it until every row is inside the circle at both ends.
    while left < right && (top..bottom).any(|y| !in_circle(left, y, edge, border + 1.)) {
        left += 1;
    }
    while left < right && (top..bottom).any(|y| !in_circle(right - 1, y, edge, border + 1.)) {
        right -= 1;
    }
    PixelRect::new(left, top, right - left, bottom - top)
}

/// How far round its stage a surface case is captured. The stage is the
/// reference's, 380px wide with the group centred at its foot, and the
/// surface is centred on the button at the group's end: the scrolling list's
/// reaches 25px past the stage's right edge, in the reference too.
const SURFACE_PADDING: f32 = 48.;

/// A surface case's capture, with room round the stage for the surface.
fn surface_capture(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
) -> Result<Rc<Capture>, String> {
    let pad = reference::case_pad(theme, case.name()).max(SURFACE_PADDING);
    worker
        .capture(
            suite::spec(theme, case)
                .viewport(VIEWPORT.0, VIEWPORT.1)
                .padding(pad),
            page,
            case,
        )
        .map(Rc::new)
}

/// An open popover: its surface, the button under it, and the list.
fn surface_case(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
) -> CaseResult {
    let capture = surface_capture(worker, page, case, theme);
    suite::checked_in(case, theme, capture, |rec, capture, expected, reference| {
        let (subject, rect) =
            check_surface(rec, capture, expected, reference, popover::part::SURFACE)?;
        let view = &subject.view;
        let fill = over(
            css_color(&expected.style, "backgroundColor"),
            capture.canvas,
        );
        check_part_box(
            rec,
            &subject,
            expected,
            "content",
            part::CONTENT,
            Fit::EXACT,
        );
        for (name, id) in [("row1", "row1"), ("row2", "row2"), ("row7", "row7")] {
            if expected.part_record(name).is_some() {
                check_part_box(rec, &subject, expected, name, id, Fit::EXACT);
            }
        }
        let surface = capture.element(popover::part::SURFACE)?;
        let within = |scope: &'static str, id: &'static str| {
            capture.element_within(scope, id).map(|found| {
                Rect::new(
                    found.x - surface.x,
                    found.y - surface.y,
                    found.width,
                    found.height,
                )
            })
        };
        let exact = |rec: &mut Recorder, name: &str, found: Option<Rect>, text: bool| {
            let Some(record) = expected.part_record(name) else {
                rec.fail(name, "a part of the case", "not in the manifest");
                return None;
            };
            let Some(found) = found else {
                rec.fail(name, "a part of the surface", "not in the capture");
                return None;
            };
            if let Some((x, y)) = record.position {
                rec.px(&format!("{name}.x"), x, found.x);
                rec.px(&format!("{name}.y"), y, found.y);
            }
            if text {
                rec.px_text(&format!("{name}.width"), record.size.0, found.width);
            } else {
                rec.px(&format!("{name}.width"), record.size.0, found.width);
            }
            rec.px(&format!("{name}.height"), record.size.1, found.height);
            Some((found, record))
        };
        exact(rec, "rowAvatar1", within("row1", part::AVATAR), false);
        if let Some((disc, record)) = exact(
            rec,
            "rowInitials1",
            within("row1", avatar::part::INITIALS),
            false,
        ) {
            let model = BoxModel::from_style(&record.style, pixels(disc), fill);
            check_fill(rec, view, &model, "rowInitials1.backgroundColor");
        }
        for (name, row) in [("rowLabel1", "row1"), ("rowLabel2", "row2")] {
            if let Some((label, record)) = exact(rec, name, within(row, part::LABEL), true) {
                let region = pixels(label);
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
                    PixelRect::new(region.x, region.y, region.width + 2, region.height),
                    (region.right() + 1, region.bottom() - 1),
                );
            }
        }
        Some(rect)
    })
}

/// The overflow button's tooltip, held visible above it.
fn tooltip_case(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
) -> CaseResult {
    let capture = surface_capture(worker, page, case, theme);
    suite::checked_in(case, theme, capture, |rec, capture, expected, reference| {
        let (subject, rect) =
            check_surface(rec, capture, expected, reference, tooltip::part::SURFACE)?;
        let style = &expected.style;
        let fill = over(css_color(style, "backgroundColor"), capture.canvas);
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

/// A surface above the overflow button: its box, fill, strokes and corners,
/// and where the button is under it, whose colours are read from the PNG as
/// the surface's shadow is over it. Returns the surface as a subject and its
/// box in the capture.
fn check_surface<'a>(
    rec: &mut Recorder,
    capture: &'a Capture,
    expected: &Expected,
    reference: Option<&Reference>,
    surface_id: &'static str,
) -> Option<(Subject<'a>, PixelRect)> {
    let Some(subject) = Subject::element(capture, surface_id, capture.canvas) else {
        rec.fail("case", "a surface", "not in the capture");
        return None;
    };
    let surface = capture.element(surface_id)?;
    let text_sized = surface_id == tooltip::part::SURFACE;
    if text_sized {
        rec.px_text("width", expected.size.0, subject.width);
    } else {
        rec.px("width", expected.size.0, subject.width);
    }
    rec.px("height", expected.size.1, subject.height);
    let view = &subject.view;
    let model = BoxModel::from_style(&expected.style, subject.rect(), subject.ground);
    let fill = check_fill(rec, view, &model, "backgroundColor");
    check_strokes_on(rec, view, &model, fill, "", &Side::ALL);
    check_radii(rec, view, &model, "");

    let trigger = capture.element(part::OVERFLOW).map(|trigger| {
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
                // Centred on the button, on whole pixels in GPUI and
                // wherever a text's width puts it in the browser.
                rec.px_within("trigger.x", x, trigger.x, CENTRING_TOLERANCE);
                rec.px("trigger.y", y, trigger.y);
            }
            rec.px("trigger.width", record.size.0, trigger.width);
            rec.px("trigger.height", record.size.1, trigger.height);
            // Where the button is in the surface's crop: each is on the
            // device pixels its own position rounds to, and a tooltip as
            // wide as its text is at a fraction of one.
            let device = |value: f32| (value * capture.scale).round();
            let in_crop = |origin: f32, at: f32, from: f32| {
                (device(origin + at) - device(origin + from)) / capture.scale
            };
            let placed = Rect::new(
                in_crop(capture.origin.0, trigger.x + surface.x, surface.x),
                in_crop(capture.origin.1, trigger.y + surface.y, surface.y),
                trigger.width,
                trigger.height,
            );
            check_shaded_trigger(rec, view, reference, placed, Side::Bottom);
        }
        (Some(_), None) => rec.fail("trigger", "the overflow button", "not in the capture"),
        (None, _) => rec.fail("trigger", "a part of the case", "not in the manifest"),
    }

    let device = |value: f32| (value * capture.scale).round() as i64;
    let rect = PixelRect::new(
        device(capture.origin.0 + surface.x),
        device(capture.origin.1 + surface.y),
        device(surface.width),
        device(surface.height),
    );
    Some((subject, rect))
}
