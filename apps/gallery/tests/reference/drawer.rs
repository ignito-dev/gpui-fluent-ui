//! The drawer's cases: each is one drawer open in the page's application
//! region, or the button of a closed one.
//!
//! The specimen is the region with 20px of canvas around it, filling the
//! window, and the capture is cropped to the drawer's surface with that
//! canvas kept, which is what the reference's pictures are. An overlay
//! drawer's backdrop covers the region and is a part outside the case's box.

use fluent_gallery::case::{Case, State};
use fluent_gallery::pages::Page;
use fluent_gallery::pages::drawer::{
    self, BACK, BODY_TEXT, CANCEL, CLOSE, PAD, RELOAD, SAVE, SETTINGS, STAGE, TOOLBAR,
};
use fluent_snapshot::reference::Reference;
use fluent_snapshot::{Capture, PixelRect, Rect, Side, Spec, Target};
use gpui_fluent_ui::component::DrawerType;
use gpui_fluent_ui::component::drawer::part;
use gpui_fluent_ui::theme::FluentAppearance;
use image::Rgba;

use crate::button;
use crate::checks::{
    BoxModel, CaseResult, Expected, Fit, Recorder, Subject, check_fill, check_hairline_color,
    check_ink_box, check_outside, check_part_box, check_part_paint, check_part_text_color,
    check_radii, check_strokes, css_color, length, over, pixels, tolerance_for,
};
use crate::suite::{self, Worker};

/// One drawer case.
pub fn case(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
) -> CaseResult {
    let Some(spec) = drawer::find(case) else {
        return suite::not_captured(case.name(), "the case is none of the page's drawers".into());
    };
    if !spec.is_open() {
        // The application's button, with the drawer unmounted beside it.
        return suite::control(
            worker,
            page,
            case,
            theme,
            |rec, subject, expected, reference| {
                button::check(rec, subject, expected, reference, true);
            },
        );
    }

    let viewport = spec.viewport();
    let capture = worker.session(
        Spec::new()
            .theme(theme)
            .padding(PAD.as_f32())
            .viewport(viewport.width.as_f32(), viewport.height.as_f32())
            .fill_window(true),
        page,
        case,
        |session| {
            let close = Target::element(CLOSE);
            match spec.close_state() {
                Some(State::Hover) => session.hover(&close)?,
                Some(State::Pressed) => session.press(&close)?,
                Some(State::Focus) => {
                    // The keyboard only: the ring is drawn for focus that
                    // came from a key. An overlay drawer has already moved
                    // focus to its first control; an inline one is reached
                    // from the page.
                    let overlay = spec.form == DrawerType::Overlay;
                    if spec.has_navigation() {
                        // Back, then the toolbar, which Tab enters at its
                        // first button and the arrow keys walk along.
                        for _ in 0..if overlay { 1 } else { 2 } {
                            session.tab()?;
                        }
                        session.key("right")?;
                        session.key("right")?;
                    } else {
                        // Close is the first control. In an overlay drawer
                        // it has focus already, though not from a key: Tab
                        // goes round by Save and Cancel and back to it.
                        for _ in 0..if overlay { 3 } else { 1 } {
                            session.tab()?;
                        }
                    }
                }
                _ => {}
            }
            let surface = session.capture_of(&Target::element(part::SURFACE))?;
            // The backdrop is read in a picture of the whole region: the
            // surface's own keeps 20px around it, all under its shadow.
            let stage = session.capture_of(&Target::element(STAGE))?;
            Ok((surface, clear_backdrop(&stage)))
        },
    );
    let (capture, scrim) = match capture {
        Ok((capture, scrim)) => (Ok(capture), scrim),
        Err(error) => (Err(error), None),
    };
    suite::checked(case, theme, capture, |rec, subject, expected, reference| {
        check(rec, subject, expected, reference, spec);
        backdrop(rec, subject, expected, reference, scrim);
    })
}

/// How far from the surface the backdrop is read: past where the surface's
/// shadow, 64px of blur 32px down, shows on it.
const BACKDROP_CLEAR: f32 = 200.;

/// The colour of the backdrop where it is clear of the surface's shadow, in
/// a capture of the region; `None` when there is no backdrop, or the surface
/// leaves no such place.
fn clear_backdrop(stage: &Capture) -> Option<Rgba<u8>> {
    let surface = stage.element(part::SURFACE)?;
    let backdrop = stage.element(part::BACKDROP)?;
    let middle = surface.y + surface.height / 2.;
    let sides = [
        (surface.x - backdrop.x, backdrop.x + 1.),
        (backdrop.right() - surface.right(), backdrop.right() - 2.),
    ];
    let (clear, x) = sides.into_iter().max_by(|a, b| a.0.total_cmp(&b.0))?;
    (clear >= BACKDROP_CLEAR)
        .then(|| stage.pixel(x, middle))
        .flatten()
}

/// How far inside a button's box its glyph or label is certain to be clear
/// of the border and of a focus ring's inner stroke.
const BUTTON_CLEAR: i64 = 3;

fn check(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
    spec: drawer::Spec,
) {
    let style = &expected.style;
    let view = &subject.view;

    rec.px("width", expected.size.0, subject.width);
    rec.px("height", expected.size.1, subject.height);

    // The surface on the canvas. Beside a modal drawer is its backdrop, which
    // is checked as a part; what is read around the surface here is below
    // it, where the canvas is.
    let model = BoxModel::from_style(style, subject.rect(), subject.ground);
    let fill = check_fill(rec, view, &model, "backgroundColor");
    check_strokes(rec, view, &model, fill, "");
    if spec.form == DrawerType::Inline {
        // An overlay's corners have its backdrop on one side and the canvas
        // on the other, which no one ground describes; they are square, as
        // its strokes and its parts' boxes show.
        check_radii(rec, view, &model, "");
    }
    check_outside(rec, view, &model, "");

    // The rows.
    check_part_box(rec, subject, expected, "header", part::HEADER, Fit::EXACT);
    if spec.has_navigation() {
        check_part_box(
            rec,
            subject,
            expected,
            "navigation",
            part::NAVIGATION,
            Fit::EXACT,
        );
        check_part_box(rec, subject, expected, "toolbar", TOOLBAR, Fit::EXACT);
    } else if subject.part(part::NAVIGATION).is_some() {
        rec.fail(
            "navigation",
            "no navigation row",
            "a navigation row in the header",
        );
    }
    check_part_box(rec, subject, expected, "title", part::TITLE, Fit::EXACT);
    let body = check_part_box(rec, subject, expected, "body", part::BODY, Fit::EXACT);
    let footer = check_part_box(rec, subject, expected, "footer", part::FOOTER, Fit::EXACT);

    // The title's text.
    if let Some((rect, record)) =
        check_part_box(rec, subject, expected, "heading", part::HEADING, Fit::TEXT)
    {
        check_part_text_color(rec, subject, "heading", &record.style, rect, fill);
        // A little wider than the box, for a text a pixel wider in one
        // renderer; the box's first pixel is fill in both.
        let region = pixels(rect);
        let region = PixelRect::new(region.x, region.y, region.width + 2, region.height);
        check_ink_box(
            rec,
            view,
            reference,
            "heading.ink",
            region,
            (region.x, region.y),
        );
    }

    // The body's text, which starts at the body's padding and wraps in it.
    if let Some((rect, record)) = body {
        match subject.part(BODY_TEXT) {
            Some(text) => {
                rec.px(
                    "body.paddingLeft",
                    length(&record.style, "paddingLeft"),
                    text.x - rect.x,
                );
                rec.px("body.text.top", rect.y, text.y);
                check_part_text_color(rec, subject, "body", &record.style, text, fill);
            }
            None => rec.fail("body.text", "the body text", "not in the capture"),
        }
        let left = length(&record.style, "paddingLeft");
        let right = length(&record.style, "paddingRight");
        let content = pixels(Rect::new(
            rect.x + left,
            rect.y,
            rect.width - left - right,
            rect.height,
        ));
        check_ink_box(
            rec,
            view,
            reference,
            "body.ink",
            content,
            (content.right() - 1, content.bottom() - 1),
        );
    }

    // The glyph buttons of the header: Close beside the title, or Back and
    // the toolbar's three in the navigation row.
    let buttons: &[(&str, &'static str)] = if spec.has_navigation() {
        &[
            ("back", BACK),
            ("reload", RELOAD),
            ("settings", SETTINGS),
            ("close", CLOSE),
        ]
    } else {
        &[("close", CLOSE)]
    };
    for (name, id) in buttons.iter().copied() {
        let Some((rect, record)) = check_part_box(rec, subject, expected, name, id, Fit::EXACT)
        else {
            continue;
        };
        // The toolbar's buttons touch. A focused Close has an outline in
        // high contrast, which is painted over the two pixels of Settings
        // beside it, in Fluent's capture as here: that side of Settings is
        // Close's to paint.
        let beside_focus = name == "settings" && spec.close_state() == Some(State::Focus);
        let sides: &[Side] = if beside_focus {
            &[Side::Top, Side::Bottom, Side::Left]
        } else {
            &Side::ALL
        };
        let button_fill = check_part_paint(rec, subject, name, &record.style, rect, fill, sides);
        // check_part_box checks the button's absolute position. Compare the
        // glyph inside each button, so the high-contrast bottom drawer's 1px
        // top border doesn't add a second offset to a rasterized edge.
        let (x, y) = record.position.unwrap_or((rect.x, rect.y));
        let button = pixels(Rect { x, y, ..rect });
        let actual = pixels(rect);
        let aligned = view.shifted(actual.x - button.x, actual.y - button.y);
        let glyph = button.inset(BUTTON_CLEAR);
        // The glyphs are lines a pixel wide, which neither renderer covers a
        // pixel whole with.
        check_hairline_color(
            rec,
            &aligned,
            reference,
            &format!("{name}.color"),
            glyph,
            (glyph.x, glyph.y),
            over(css_color(&record.style, "color"), button_fill),
        );
        check_ink_box(
            rec,
            &aligned,
            reference,
            &format!("{name}.ink"),
            glyph,
            (glyph.x, glyph.y),
        );
    }

    // The footer's actions.
    let save = check_part_box(rec, subject, expected, "save", SAVE, Fit::EXACT);
    if let Some((rect, record)) = &save {
        let button_fill =
            check_part_paint(rec, subject, "save", &record.style, *rect, fill, &Side::ALL);
        let label = pixels(*rect).inset(BUTTON_CLEAR);
        check_part_text_color(
            rec,
            subject,
            "save",
            &record.style,
            Rect::new(
                label.x as f32,
                label.y as f32,
                label.width as f32,
                label.height as f32,
            ),
            button_fill,
        );
        check_ink_box(rec, view, reference, "save.ink", label, (label.x, label.y));
    }
    match (subject.part(CANCEL), &save, &footer) {
        (Some(cancel), Some((save, _)), Some((_, footer))) => {
            rec.px(
                "footer.columnGap",
                length(&footer.style, "columnGap"),
                cancel.x - save.right(),
            );
            rec.px("cancel.top", save.y, cancel.y);
            let label = pixels(cancel).inset(BUTTON_CLEAR);
            check_ink_box(
                rec,
                view,
                reference,
                "cancel.ink",
                label,
                (label.x, label.y),
            );
        }
        (None, _, _) => rec.fail("cancel", "the second action", "not in the capture"),
        _ => {}
    }
}

/// How far a pixel of the backdrop under the surface's shadow may be from
/// the reference's: the two shadows are the same Gaussians, rasterised by two
/// libraries.
const SHADOWED_TOLERANCE: u8 = 6;

/// The backdrop of a modal drawer: the region it covers, and its colour
/// over the canvas. A drawer that is not modal has none.
///
/// `clear` is the backdrop's colour away from the surface, where the region
/// has such a place. Where it has none — a bottom drawer leaves a strip
/// above it — the strip is under the surface's shadow, and its colour is the
/// reference picture's to say.
fn backdrop(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
    clear: Option<Rgba<u8>>,
) {
    let found = subject.part(part::BACKDROP);
    let Some(record) = expected.part_record("backdrop") else {
        if found.is_some() {
            rec.text("backdrop", "absent", "present");
        }
        return;
    };
    let Some((rect, _)) = check_part_box(
        rec,
        subject,
        expected,
        "backdrop",
        part::BACKDROP,
        Fit::EXACT,
    ) else {
        return;
    };
    let scrim = css_color(&record.style, "backgroundColor");
    if let Some(clear) = clear {
        rec.color(
            "backdrop.backgroundColor",
            over(scrim, subject.ground),
            Some(clear),
            tolerance_for(scrim),
        );
        return;
    }
    // What shows of the backdrop above the surface, inside the canvas the
    // capture keeps.
    let above = (-rect.y).min(PAD.as_f32());
    if above < 2. {
        // The drawer covers its backdrop: nothing of it shows.
        return;
    }
    let at = (
        (subject.width / 2.).round() as i64,
        -(above.round() as i64) + 1,
    );
    match reference {
        Some(reference) => rec.png_color(
            "backdrop.backgroundColor",
            reference.view().pixel(at.0, at.1),
            subject.view.pixel(at.0, at.1),
            SHADOWED_TOLERANCE,
        ),
        None => rec.png_skipped("backdrop.backgroundColor"),
    }
}
