//! Toast cases: a toast in every appearance, intent and content, with media
//! of its own, its dismiss link in every state, and a toaster holding two
//! toasts at each of its six positions.

use std::collections::HashMap;

use fluent_gallery::case::{Case, State};
use fluent_gallery::pages::Page;
use fluent_gallery::pages::toast::{FIRST, PROGRESS, SECOND};
use fluent_snapshot::reference::{Reference, Style};
use fluent_snapshot::{Capture, Interaction, PixelRect, Rect, Target, View};
use gpui_fluent_ui::component::toast::part;
use gpui_fluent_ui::theme::FluentAppearance;
use image::Rgba;

use crate::checks::{
    BoxModel, CaseResult, Expected, Placing, Recorder, Subject, TEXT_COLOR_TOLERANCE, check_fill,
    check_ink_box, check_ink_color, check_outside, check_radii, check_strokes, css_color, pixels,
};
use crate::suite::{self, Worker};

/// How far under the dismiss link its ink is read: the second line of its
/// focus underline is drawn under its box.
const UNDERLINE_REACH: i64 = 3;

/// The rows of the dismiss link, from its top, that hold its glyphs and none
/// of an underline, which keyboard focus draws in another colour.
const GLYPH_ROWS: i64 = 13;

/// The window a toaster case is laid out in: its 410×248 region and the
/// stage around it.
const TOASTER_VIEWPORT: (f32, f32) = (600., 400.);

/// One toast case.
///
/// The dismiss link's hover and press are the pointer on the link, not on
/// the toast's middle; its focus is the toast's first tab stop, which the
/// suite's keyboard focus reaches.
pub fn case(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
) -> CaseResult {
    let name = case.name().clone();
    if name.starts_with("toast/toaster/") {
        let spec = suite::spec(theme, case).viewport(TOASTER_VIEWPORT.0, TOASTER_VIEWPORT.1);
        let capture = worker.capture(spec, page, case);
        let parts = capture
            .as_ref()
            .ok()
            .map(|capture| toaster_parts(capture, name.contains("/top")))
            .unwrap_or_default();
        return suite::checked(case, theme, capture, |rec, subject, expected, reference| {
            check_toaster(rec, subject, expected, reference, &parts)
        });
    }
    let state = case.state();
    if !matches!(state, State::Hover | State::Pressed) {
        return suite::control(worker, page, case, theme, check);
    }
    let spec = suite::spec(theme, case).interaction(Interaction::Rest);
    let capture = worker.session(spec, page, case, |session| {
        let target = Target::element(part::DISMISS);
        if state == State::Pressed {
            session.press(&target)?;
        } else {
            session.hover(&target)?;
        }
        session.capture()
    });
    suite::checked(case, theme, capture, check)
}

/// The element id a toast observes the manifest's part `name` under.
fn part_id(name: &str) -> Option<&'static str> {
    Some(match name {
        "title" => part::TITLE,
        "icon" => part::ICON,
        "titleAction" => part::TITLE_ACTION,
        "dismiss" => part::DISMISS,
        "body" => part::BODY,
        "subtitle" => part::SUBTITLE,
        "footer" => part::FOOTER,
        "progress" => PROGRESS,
        _ => return None,
    })
}

/// Checks one toast on its own against the reference's record of it.
fn check(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
) {
    let view = &subject.view;
    rec.px("width", expected.size.0, subject.width);
    rec.px("height", expected.size.1, subject.height);
    let fill = check_surface(
        rec,
        view,
        &expected.style,
        subject.rect(),
        subject.ground,
        "",
    );
    // Inside the top stroke, above the title: the toast's fill in both.
    let ground_at = (subject.rect().width / 2, 2);
    // Media of the toast's own, which is not the intent's glyph: a spinner
    // or an avatar, each checked on its own page.
    let own_media = ["/spinner/", "/avatar/"]
        .iter()
        .any(|media| expected.name().contains(media));

    for name in expected.case().part_names() {
        let Some(record) = expected.part_record(name) else {
            continue;
        };
        // The case element is the toast itself.
        let found = if name == "toast" {
            Some(Rect::new(0., 0., subject.width, subject.height))
        } else {
            match part_id(name) {
                Some(id) => subject.part(id),
                None => {
                    rec.fail(name, "a part the toast checks", "unknown");
                    continue;
                }
            }
        };
        let Some(rect) = found else {
            rec.fail(name, "a part of the toast", "not observed");
            continue;
        };
        check_box(
            rec,
            name,
            record.position,
            record.size,
            rect,
            sized_by(name, expected),
        );
        if name == "icon" && own_media {
            check_ink_box(rec, view, reference, "icon.ink", pixels(rect), ground_at);
        } else if name != "toast" {
            check_part(
                rec,
                view,
                reference,
                name,
                rect,
                &record.style,
                fill,
                ground_at,
            );
        }
    }
}

/// Where each part of a toaster case is in the capture, by the manifest's
/// name.
///
/// The manifest's `toast`, `title` and `icon` are the first toast in the
/// page's order, which is the title alone at the top, where the newest comes
/// first, and the full toast at the bottom; `stack` is the other toast's
/// container; the rest are the full toast's.
fn toaster_parts(capture: &Capture, top: bool) -> HashMap<&'static str, Rect> {
    let (first_in_order, other) = if top {
        (SECOND, FIRST)
    } else {
        (FIRST, SECOND)
    };
    let mut parts = HashMap::new();
    let mut put = |name: &'static str, rect: Option<Rect>| {
        if let Some(rect) = rect {
            parts.insert(name, rect);
        }
    };
    put("toast", capture.element(first_in_order));
    put("stack", capture.element(other));
    for name in ["title", "icon"] {
        let id = part_id(name).expect("a toast part");
        put(name, capture.element_within(first_in_order, id));
    }
    for name in ["titleAction", "dismiss", "body", "subtitle", "footer"] {
        let id = part_id(name).expect("a toast part");
        put(name, capture.element_within(FIRST, id));
    }
    parts
}

/// Checks a toaster case: where its two toasts are in the region, and each
/// part of them.
fn check_toaster(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
    parts: &HashMap<&'static str, Rect>,
) {
    let view = &subject.view;
    rec.px("width", expected.size.0, subject.width);
    rec.px("height", expected.size.1, subject.height);

    // The toasts' fill, read from the first toast, is the ground of their
    // parts; a point inside its top stroke is that fill in both images.
    let mut fill = subject.ground;
    let mut ground_at = (0, 0);
    if parts.get("toast").is_none() {
        rec.fail("toast", "a part of the toaster", "not observed");
    }
    if let (Some(rect), Some(record)) = (parts.get("toast"), expected.part_record("toast")) {
        check_box(
            rec,
            "toast",
            record.position,
            record.size,
            *rect,
            DecidedBy::Tokens,
        );
        fill = check_surface(
            rec,
            view,
            &record.style,
            pixels(*rect),
            subject.ground,
            "toast.",
        );
        let whole = pixels(*rect);
        ground_at = (whole.x + whole.width / 2, whole.y + 2);
    }

    for name in expected.case().part_names() {
        if name == "toast" {
            continue;
        }
        let Some(record) = expected.part_record(name) else {
            continue;
        };
        let Some(rect) = parts.get(name).copied() else {
            rec.fail(name, "a part of the toaster", "not observed");
            continue;
        };
        check_box(
            rec,
            name,
            record.position,
            record.size,
            rect,
            sized_by(name, expected),
        );
        if name == "stack" {
            // The other toast, drawn where the reference draws it.
            check_ink_box(rec, view, reference, "stack.ink", pixels(rect), ground_at);
        } else {
            check_part(
                rec,
                view,
                reference,
                name,
                rect,
                &record.style,
                fill,
                ground_at,
            );
        }
    }
}

/// What decides a part's width and where it starts.
#[derive(Clone, Copy, PartialEq, Eq)]
enum DecidedBy {
    /// Tokens alone: every length is the reference's exactly.
    Tokens,
    /// The dismiss link's text: the link, and the column that holds it at
    /// the toast's end, are as wide as the text and start where that leaves.
    ItsText,
    /// What the dismiss link's column leaves: the title's column, which
    /// starts at a token and ends where the link's begins.
    TheRest,
}

/// How the part `name` of a case is sized: by tokens, unless the toast has a
/// dismiss link, whose text is as wide as its font makes it.
fn sized_by(name: &str, expected: &Expected) -> DecidedBy {
    if expected.part_record("dismiss").is_none() {
        return DecidedBy::Tokens;
    }
    match name {
        "dismiss" | "titleAction" => DecidedBy::ItsText,
        "title" | "body" | "subtitle" | "footer" | "progress" => DecidedBy::TheRest,
        _ => DecidedBy::Tokens,
    }
}

/// Checks a part's box against the manifest's: exactly where tokens set its
/// lengths, and as nearly as a text's width allows where the dismiss link's
/// text does.
fn check_box(
    rec: &mut Recorder,
    name: &str,
    position: Option<(f32, f32)>,
    size: (f32, f32),
    found: Rect,
    sized: DecidedBy,
) {
    if let Some((x, y)) = position {
        match sized {
            DecidedBy::ItsText => rec.px_placed(&format!("{name}.x"), x, found.x, Placing::ByText),
            DecidedBy::Tokens | DecidedBy::TheRest => rec.px(&format!("{name}.x"), x, found.x),
        }
        rec.px(&format!("{name}.y"), y, found.y);
    }
    let width = format!("{name}.width");
    match sized {
        DecidedBy::Tokens => rec.px(&width, size.0, found.width),
        DecidedBy::ItsText => rec.px_text(&width, size.0, found.width),
        DecidedBy::TheRest => rec.px_placed(&width, size.0, found.width, Placing::ByText),
    }
    rec.px(&format!("{name}.height"), size.1, found.height);
}

/// Checks a toast's surface, `rect` in the view: its fill, its stroke, its
/// corners and its shadow. Returns the fill found.
fn check_surface(
    rec: &mut Recorder,
    view: &View<'_>,
    style: &Style,
    rect: PixelRect,
    ground: Rgba<u8>,
    prefix: &str,
) -> Rgba<u8> {
    let model = BoxModel::from_style(style, rect, ground);
    let fill = check_fill(rec, view, &model, &format!("{prefix}backgroundColor"));
    check_strokes(rec, view, &model, fill, prefix);
    check_radii(rec, view, &model, prefix);
    check_outside(rec, view, &model, prefix);
    fill
}

/// Checks what a part of a toast paints: a text's colour and where its ink
/// is, the glyph's, the dismiss link's text and underline in its state, the
/// footer's links.
#[allow(clippy::too_many_arguments)]
fn check_part(
    rec: &mut Recorder,
    view: &View<'_>,
    reference: Option<&Reference>,
    name: &str,
    rect: Rect,
    style: &Style,
    fill: Rgba<u8>,
    ground_at: (i64, i64),
) {
    let region = pixels(rect);
    match name {
        "title" | "body" | "subtitle" | "icon" => {
            check_ink_color(
                rec,
                view,
                &format!("{name}.color"),
                region,
                fill,
                css_color(style, "color"),
                TEXT_COLOR_TOLERANCE,
            );
            check_ink_box(
                rec,
                view,
                reference,
                &format!("{name}.ink"),
                region,
                ground_at,
            );
        }
        "dismiss" => {
            // The link's own page checks a link. Here it is the text's
            // colour in its state, and where its ink is: its glyphs, and the
            // underline the pointer or the keyboard focus draws.
            let glyphs = PixelRect::new(region.x, region.y, region.width, GLYPH_ROWS);
            check_ink_color(
                rec,
                view,
                "dismiss.color",
                glyphs,
                fill,
                css_color(style, "color"),
                TEXT_COLOR_TOLERANCE,
            );
            let with_underline = PixelRect::new(
                region.x,
                region.y,
                region.width,
                region.height + UNDERLINE_REACH,
            );
            check_ink_box(
                rec,
                view,
                reference,
                "dismiss.ink",
                with_underline,
                ground_at,
            );
        }
        // The links: each is checked on its own page; here they must be
        // drawn where the reference draws them, in a colour that shows
        // where the reference's does.
        "footer" => check_ink_box(rec, view, reference, "footer.ink", region, ground_at),
        // The progress bar is checked on its own page; here it must be drawn
        // where the reference draws it.
        "progress" => check_ink_box(rec, view, reference, "progress.ink", region, ground_at),
        // The column that holds the dismiss link paints nothing of its own.
        "titleAction" => {}
        other => rec.fail(other, "a part the toast checks", "unknown"),
    }
}
