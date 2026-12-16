//! Input cases.

use fluent_gallery::case::Case;
use fluent_gallery::pages::Page;
use fluent_snapshot::reference::Reference;
use fluent_snapshot::{PixelRect, Rect, ink_peak};
use gpui_fluent_ui::component::input::part;
use gpui_fluent_ui::theme::FluentAppearance;

use crate::badge::check_glyph_color;
use crate::checks::{
    BoxModel, CENTRING_TOLERANCE, CaseResult, Expected, Recorder, Subject, TEXT_COLOR_TOLERANCE,
    TEXT_WIDTH_CEILING, check_fill, check_ink_box, check_ink_color, check_outside, check_radii,
    check_strokes, css_color, length, overlay_underline, pixels,
};
use crate::suite::{self, Worker};

/// One input case: the specimen in the state its case names, checked whole.
///
/// A focused input needs nothing more than its focus. The reference page has
/// no caret, since it shows focus by forcing `:focus-within` on a field that
/// does not have it, and a capture has none either: Base paints the caret
/// only in the active window, which a headless one never is.
pub fn case(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
) -> CaseResult {
    let name = case.name().clone();
    suite::control(
        worker,
        page,
        case,
        theme,
        |rec, subject, expected, reference| {
            on_its_surface(rec, subject, &name, |rec, subject| {
                check(rec, subject, expected, reference, &name)
            })
        },
    )
}

/// Runs `check` on the field of a case: the specimen, or, for a
/// `filled-lighter` field, what is on the specimen's surface.
///
/// Fluent's Appearance stories show a filled-lighter field on Background 3,
/// and so do the reference page and the gallery: the specimen of such a case
/// is that surface, with the field observed inside it under the case's
/// name. The field's ground is the surface, read in the surface's padding at
/// the specimen's corner.
pub fn on_its_surface(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    name: &str,
    check: impl FnOnce(&mut Recorder, &Subject<'_>),
) {
    if !name.contains("/filled-lighter") {
        return check(rec, subject);
    }
    // `Subject::within` takes the id as a `&'static str`, as a component's
    // part ids are. A case's name lives as long as the suite.
    let id: &'static str = Box::leak(name.to_string().into_boxed_str());
    let ground = subject.view.pixel(1, 1).unwrap_or(subject.ground);
    match subject.within(id, ground) {
        Some(field) => check(rec, &field),
        None => rec.fail(
            "case",
            "the field on its surface",
            format!("no one element observed as `{id}`"),
        ),
    }
}

/// The `transform` of a focus underline that is showing. At rest Fluent
/// scales it to nothing.
const SHOWN: &str = "matrix(1, 0, 0, 1, 0, 0)";

/// Checks one input against the reference's record of it.
pub fn check(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
    name: &str,
) {
    let style = &expected.style;
    let view = &subject.view;
    let (width, height) = (subject.width, subject.height);

    // What is in the slots, checked first: a text in one is as wide as its
    // own text, which GPUI rounds up, and the frame is that much wider.
    let ground_at = (subject.rect().width / 2, 3);
    let before = check_slot(
        rec,
        subject,
        expected,
        reference,
        name,
        Slot::Before,
        ground_at,
    );
    let after = check_slot(
        rec,
        subject,
        expected,
        reference,
        name,
        Slot::After,
        ground_at,
    );
    let text_excess: f32 = [before, after]
        .iter()
        .flatten()
        .map(|slot| slot.text_excess)
        .sum();

    // Nothing sizes the specimen, so this is the input's own width.
    rec.px("width", expected.size.0 + text_excess, width);
    rec.px("height", expected.size.1, height);

    let mut model = BoxModel::from_style(style, subject.rect(), subject.ground);
    // The focus underline is the root's `::after`: a bottom border laid over
    // the bottom of the box, across its whole width, following its corners.
    let underline = expected
        .after
        .as_ref()
        .filter(|after| after.get("transform").is_some_and(|value| value == SHOWN));
    if let Some(after) = underline {
        overlay_underline(&mut model, after);
    }
    let fill = check_fill(rec, view, &model, "backgroundColor");
    check_strokes(rec, view, &model, fill, "");
    check_radii(rec, view, &model, "");
    check_outside(rec, view, &model, "");

    let Some((field_size, field_style)) = expected.part("inputField") else {
        rec.fail("inputField", "a field", "not in the manifest");
        return;
    };
    let Some(field) = subject.part(part::FIELD) else {
        rec.fail("inputField", "a field", "not in the capture");
        return;
    };

    // The observed field is the text's own area: the reference's `<input>`
    // less its padding, one line high and centred in it. The `<input>`
    // starts at the root's padding, or a gap after the slot before it.
    let border = |side: &str| length(style, &format!("border{side}Width"));
    let line_height = length(&field_style, "lineHeight");
    let gap = length(style, "columnGap");
    let starts = before.map_or(border("Left") + length(style, "paddingLeft"), |slot| {
        slot.rect.right() + gap
    });
    let ends = after.map_or(
        width - border("Right") - length(style, "paddingRight"),
        |slot| slot.rect.x - gap,
    );
    rec.px(
        "inputField.paddingLeft",
        length(&field_style, "paddingLeft"),
        field.x - starts,
    );
    rec.px(
        "inputField.paddingRight",
        length(&field_style, "paddingRight"),
        ends - field.right(),
    );
    rec.px("inputField.lineHeight", line_height, field.height);
    rec.px_within(
        "inputField.top",
        border("Top") + (field_size.1 - line_height) / 2.,
        field.y,
        CENTRING_TOLERANCE,
    );

    let text = pixels(field);
    if name.contains("/placeholder/") {
        // The manifest has no record of `::placeholder`, so its colour is
        // known only from the reference PNG.
        match reference {
            Some(reference) => {
                let reference_view = reference.view();
                let read = |view: &fluent_snapshot::View<'_>| {
                    let ground = view.pixel(ground_at.0, ground_at.1)?;
                    ink_peak(view, text, ground)
                };
                rec.png_color(
                    "placeholder.color",
                    read(&reference_view),
                    read(view),
                    TEXT_COLOR_TOLERANCE,
                );
            }
            None => rec.png_skipped("placeholder.color"),
        }
    } else {
        check_ink_color(
            rec,
            view,
            "inputField.color",
            text,
            fill,
            css_color(&field_style, "color"),
            TEXT_COLOR_TOLERANCE,
        );
    }
    let region = PixelRect::new(text.x - 2, text.y, text.width + 4, text.height);
    check_ink_box(rec, view, reference, "text.ink", region, ground_at);
}

/// One of a field's two slots.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Slot {
    Before,
    After,
}

/// A slot as it was found in the capture.
#[derive(Clone, Copy)]
struct FoundSlot {
    rect: Rect,
    /// How much wider than the reference's the slot is because GPUI rounds
    /// the width of the text in it up: nothing for a slot lengths size.
    text_excess: f32,
}

/// Checks one slot of a field against the reference's record of it: its
/// size, its place from the frame's edge, the colour of what it holds and
/// where that is drawn. `None` when the case has nothing in the slot.
///
/// Phase 0 records a part's size and not its place, so the place is the
/// root's own padding on the slot's side, and the centre of the frame.
fn check_slot(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
    name: &str,
    slot: Slot,
    ground_at: (i64, i64),
) -> Option<FoundSlot> {
    let (part, id, side) = match slot {
        Slot::Before => ("contentBefore", part::CONTENT_BEFORE, "Left"),
        Slot::After => ("contentAfter", part::CONTENT_AFTER, "Right"),
    };
    let (size, slot_style) = expected.part(part)?;
    let Some(found) = subject.part(id) else {
        rec.fail(part, "a slot", "not in the capture");
        return None;
    };
    let style = &expected.style;
    let view = &subject.view;

    // The story's texts are in the case that fills both slots; the icon and
    // the button are sized by lengths.
    let holds_text = name.contains("/content-before-after/");
    let text_excess = if holds_text {
        rec.px_text(&format!("{part}.width"), size.0, found.width);
        (found.width - size.0).clamp(0., TEXT_WIDTH_CEILING)
    } else {
        rec.px(&format!("{part}.width"), size.0, found.width);
        0.
    };
    rec.px(&format!("{part}.height"), size.1, found.height);

    let inset =
        length(style, &format!("border{side}Width")) + length(style, &format!("padding{side}"));
    let from_edge = match slot {
        Slot::Before => found.x,
        Slot::After => subject.width - found.right(),
    };
    rec.px(&format!("{part}.inset"), inset, from_edge);
    rec.px_within(
        &format!("{part}.top"),
        (expected.size.1 - size.1) / 2.,
        found.y,
        CENTRING_TOLERANCE,
    );

    // The slot's colour is what its icon and its text are drawn in. The
    // button after the text draws its glyph in its own.
    let color = match expected.part("icon") {
        Some((_, icon)) if slot == Slot::After => css_color(&icon, "color"),
        _ => css_color(&slot_style, "color"),
    };
    let region = pixels(found);
    let ground = view
        .pixel(ground_at.0, ground_at.1)
        .unwrap_or(subject.ground);
    if name.contains("/small/content-before/") {
        // The slot of a small field draws its glyph at 16px, from the 20px
        // drawing: strokes four fifths of a pixel wide, which cover no pixel
        // wholly, in the reference PNG either.
        check_glyph_color(rec, &format!("{part}.color"), view, region, ground, color);
    } else {
        check_ink_color(
            rec,
            view,
            &format!("{part}.color"),
            region,
            ground,
            color,
            TEXT_COLOR_TOLERANCE,
        );
    }
    check_ink_box(
        rec,
        view,
        reference,
        &format!("{part}.ink"),
        region,
        ground_at,
    );
    Some(FoundSlot {
        rect: found,
        text_excess,
    })
}
