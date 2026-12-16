//! TagPicker cases.
//!
//! A closed case is the control in the state its case names, checked whole:
//! its frame, its tags (with their avatars where they have them), its text
//! field or its button, the chevron, and the secondary action where there is
//! one. An open case is the list, opened on its own stage with the pointer
//! or the keyboard put on its third option, whose options lead with a glyph
//! or an avatar and may have a second line.

use std::rc::Rc;

use fluent_gallery::case::{Case, State};
use fluent_gallery::pages::Page;
use fluent_gallery::pages::dropdown::OPEN_VIEWPORT;
use fluent_gallery::pages::tagpicker::{CHOSEN, Kind, OPTIONS, Spec as Specimen, TARGET};
use fluent_snapshot::reference::{self, Reference};
use fluent_snapshot::{
    Capture, Corner, Interaction, PixelRect, Rect, Side, Spec, Target, View, edge_run, ink_peak,
};
use gpui_fluent_ui::component::tag::part as tag_part;
use gpui_fluent_ui::component::tagpicker::part;
use gpui_fluent_ui::theme::FluentAppearance;
use image::Rgba;

use crate::badge::check_glyph_color;
use crate::checks::{
    BoxModel, CaseResult, Expected, Fit, Recorder, Subject, TEXT_COLOR_TOLERANCE, check_fill,
    check_hairline_color, check_ink_box, check_ink_color, check_outside, check_part_box,
    check_part_paint, check_radii, check_radii_on, check_ring, check_strokes, check_strokes_at,
    check_strokes_on, css_color, distance, length, pixels, rgb,
};
use crate::dropdown::{frame_model, ground_row, text_color, text_region};
use crate::input::on_its_surface;
use crate::suite::{self, Worker};

/// The tags a specimen may have, by the manifest's name and the id the
/// picker observes each under: `part::tag` of each of [`OPTIONS`], of which a
/// specimen has chosen the first [`Specimen::chosen`].
const TAGS: [(&str, &str); 4] = [
    ("tag1", "tag-alex"),
    ("tag2", "tag-sam"),
    ("tag3", "tag-robin"),
    ("tag4", "tag-casey"),
];

/// The id the gallery gives the avatar of the option with this value.
fn avatar_id(value: &str) -> String {
    format!("{value}-avatar")
}

/// One tag picker case.
pub fn case(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
) -> CaseResult {
    let Some(specimen) = Specimen::of(case) else {
        return suite::not_captured(case.name().as_ref(), "not a case of the page".to_string());
    };
    if specimen.kind.is_open() {
        open_case(worker, page, case, theme, specimen.state)
    } else {
        closed_case(worker, page, case, theme, specimen)
    }
}

/// A length to the nearest tenth of a pixel. The manifest states one to a
/// hundredth, and a difference of several is not that exact.
fn tenth(length: f32) -> f32 {
    (length * 10.).round() / 10.
}

// -- The closed control --------------------------------------------------------

fn closed_case(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
    specimen: Specimen,
) -> CaseResult {
    let tags = specimen.chosen();
    let capture = if specimen.state == State::Focus && tags > 0 {
        // The reference focuses the text field. Each tag is a tab stop
        // before it, so Tab reaches it after them.
        let spec = suite::spec(theme, case).interaction(Interaction::Rest);
        worker.session(spec, page, case, |session| {
            for _ in 0..=tags {
                session.tab()?;
            }
            session.capture()
        })
    } else {
        worker.capture(suite::spec(theme, case), page, case)
    };
    let name = case.name().clone();
    // When on a surface, `capture.element_within` returns boxes relative to the
    // surface, whereas `on_its_surface` shifts `subject` to the field.
    let origin = if name.contains("/filled-lighter") {
        capture
            .as_ref()
            .ok()
            .and_then(|capture| capture.element(name.clone()))
            .map_or((0., 0.), |rect| (rect.x, rect.y))
    } else {
        (0., 0.)
    };
    // Every tag has a dismiss glyph, so the first tag's is found inside it.
    let within = |id: &str| {
        capture.as_ref().ok().and_then(|capture| {
            let rect = capture.element_within(TAGS[0].1, id.to_string())?;
            Some(Rect::new(
                rect.x - origin.0,
                rect.y - origin.1,
                rect.width,
                rect.height,
            ))
        })
    };
    let first = TagParts {
        dismiss: within(tag_part::DISMISS_ICON),
        media: within(tag_part::MEDIA),
        avatar: within(&avatar_id(OPTIONS[0].0)),
    };
    suite::checked(case, theme, capture, |rec, subject, expected, reference| {
        on_its_surface(rec, subject, &name, |rec, subject| {
            check_closed(rec, subject, expected, reference, specimen, &first)
        })
    })
}

/// The parts of the first tag, which the picker observes inside each tag
/// under the same ids: where each was found in the capture.
struct TagParts {
    dismiss: Option<Rect>,
    media: Option<Rect>,
    avatar: Option<Rect>,
}

/// Checks a closed picker against the reference's record of it.
fn check_closed(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
    specimen: Specimen,
    first: &TagParts,
) {
    let style = &expected.style;
    let view = &subject.view;
    rec.px("width", expected.size.0, subject.width);
    rec.px("height", expected.size.1, subject.height);

    let model = frame_model(style, expected, subject);
    let fill = check_fill(rec, view, &model, "backgroundColor");
    check_strokes(rec, view, &model, fill, "");
    check_radii(rec, view, &model, "");
    check_outside(rec, view, &model, "");
    let ground_at = (model.rect.width / 2, ground_row(&model));

    check_chevron(rec, subject, expected, reference, ground_at);

    let group = specimen
        .has_tags()
        .then(|| {
            check_tags(
                rec,
                subject,
                expected,
                reference,
                fill,
                specimen.chosen(),
                first,
            )
        })
        .flatten();

    if let Kind::Action { .. } = specimen.kind {
        check_action(rec, subject, expected, reference, fill);
    }

    match specimen.kind {
        Kind::Button => {
            let Some((button, record)) =
                check_part_box(rec, subject, expected, "button", part::BUTTON, Fit::EXACT)
            else {
                return;
            };
            // The prompt is the button's own text, in the button's colour.
            let end = button.right() - length(&record.style, "paddingRight");
            let text = text_region(&button, &record.style, end);
            text_color(
                rec,
                view,
                reference,
                "button.color",
                false,
                text,
                fill,
                css_color(&record.style, "color"),
                ground_at,
            );
            check_ink_box(rec, view, reference, "text.ink", text, ground_at);
        }
        Kind::Editable { .. }
        | Kind::Listbox
        | Kind::Grouped
        | Kind::Action { .. }
        | Kind::OptionMedia { .. } => {
            let Some(record) = expected.part_record("input") else {
                rec.fail("input", "a part of the case", "not in the manifest");
                return;
            };
            let Some(input) = subject.part(part::INPUT) else {
                rec.fail("input", "the text field", "no one element observed");
                return;
            };
            let Some(theirs) = record.rect() else {
                return;
            };
            // The field takes what the tags leave of their line, so it
            // starts where the group here ends, as far past it as the
            // reference's does, and ends where the reference's ends.
            let start = match group {
                Some((ours, was)) if theirs.y < was.bottom() && theirs.x > was.x => {
                    ours.right() + tenth(theirs.x - was.right())
                }
                _ => theirs.x,
            };
            rec.px("input.x", start, input.x);
            rec.px("input.y", theirs.y, input.y);
            rec.px("input.width", theirs.right() - start, input.width);
            rec.px("input.height", theirs.height, input.height);

            let text = text_region(&input, &record.style, input.right());
            if specimen.has_tags() {
                // No prompt beside tags, and nothing typed.
                check_ink_box(rec, view, reference, "text.ink", text, ground_at);
            } else {
                text_color(
                    rec,
                    view,
                    reference,
                    "input.color",
                    true,
                    text,
                    fill,
                    css_color(&record.style, "color"),
                    ground_at,
                );
                check_ink_box(rec, view, reference, "text.ink", text, ground_at);
            }
        }
    }
}

/// Checks the chevron, which the manifest has no record of: its colour and
/// where its ink is, against the reference PNG.
fn check_chevron(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
    ground_at: (i64, i64),
) {
    let view = &subject.view;
    let Some(chevron) = subject.part(part::EXPAND_ICON) else {
        rec.fail("expandIcon", "the chevron", "no one element observed");
        return;
    };
    // Where a case records it (`chevron`, beside a secondary action): its
    // place along the frame and its width. Fluent's box is a strip as tall
    // as the frame's line, the glyph centred in it, so its height is not
    // the glyph's.
    if let Some(record) = expected.part_record("chevron")
        && let Some((x, _)) = record.position
    {
        rec.px("chevron.x", x, chevron.x);
        rec.px("chevron.width", record.size.0, chevron.width);
    }
    // Its box, and two pixels around it: the reference's ink is looked for
    // past the box too, and nothing else is painted there.
    let chevron = pixels(chevron);
    let region = PixelRect::new(
        chevron.x - 2,
        chevron.y - 2,
        chevron.width + 4,
        chevron.height + 4,
    );
    match reference {
        Some(reference) => {
            let read = |view: &View<'_>| {
                let ground = view.pixel(ground_at.0, ground_at.1)?;
                Some((ink_peak(view, region, ground)?, ground))
            };
            match read(&reference.view()) {
                // A chevron is a hairline, held to the reference's most
                // covered pixel as every hairline is. How far from it a
                // renderer may be is a share of the distance from the fill
                // to the chevron's colour, which is read from the 2x
                // capture: there the stroke is wide enough to cover a pixel
                // whole. Without that capture the 1x pixel stands for the
                // colour, which allows less.
                Some((theirs, ground)) => {
                    let ink = chevron_color(expected, rec.case(), region, ground_at);
                    rec.png_hairline(
                        "expandIcon.color",
                        ink.unwrap_or(theirs),
                        ground,
                        Some(theirs),
                        read(view).map(|(ours, _)| ours),
                    )
                }
                None => rec.fail("expandIcon.color", "a chevron in the PNG", "none"),
            }
        }
        None => rec.png_skipped("expandIcon.color"),
    }
    check_ink_box(rec, view, reference, "expandIcon.ink", region, ground_at);
}

/// The chevron's colour: the most covered pixel of `region` in the case's
/// 2x reference capture, where both are given in CSS pixels.
fn chevron_color(
    expected: &Expected,
    case: &str,
    region: PixelRect,
    ground_at: (i64, i64),
) -> Option<Rgba<u8>> {
    let twice = reference::load(expected.theme(), 2, case)?;
    let view = twice.view();
    let ground = view.pixel(ground_at.0 * 2, ground_at.1 * 2)?;
    let region = PixelRect::new(
        region.x * 2,
        region.y * 2,
        region.width * 2,
        region.height * 2,
    );
    ink_peak(&view, region, ground)
}

/// Checks the group of tags and the two tags in it; returns the group's box
/// here and in the reference.
///
/// A tag is as wide as its label, which may be a fraction of a pixel wider
/// than the reference's, so the second tag of a line is held to where the
/// first ends here plus the space the reference has between them, and the
/// group to where its last tag ends.
fn check_tags(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
    fill: Rgba<u8>,
    count: usize,
    parts: &TagParts,
) -> Option<(Rect, Rect)> {
    let view = &subject.view;
    // The tag before, here and in the reference.
    let mut before: Option<(Rect, Rect)> = None;
    let mut first: Option<(Rect, Rect)> = None;
    let mut one_line = true;
    for &(name, id) in &TAGS[..count] {
        let Some(record) = expected.part_record(name) else {
            rec.fail(name, "a part of the case", "not in the manifest");
            continue;
        };
        let Some(rect) = subject.part(id) else {
            rec.fail(name, "a tag of the picker", "no one element observed");
            continue;
        };
        if let Some(theirs) = record.rect() {
            let x = match before {
                Some((ours, was)) if was.y == theirs.y => {
                    ours.right() + tenth(theirs.x - was.right())
                }
                Some(_) => {
                    one_line = false;
                    theirs.x
                }
                None => theirs.x,
            };
            rec.px(&format!("{name}.x"), x, rect.x);
            rec.px(&format!("{name}.y"), theirs.y, rect.y);
            before = Some((rect, theirs));
            first.get_or_insert((rect, theirs));
        }
        rec.px_text(&format!("{name}.width"), record.size.0, rect.width);
        rec.px(&format!("{name}.height"), record.size.1, rect.height);

        let model = BoxModel::from_style(&record.style, pixels(rect), fill);
        let prefix = format!("{name}.");
        let tag_fill = check_fill(rec, view, &model, &format!("{name}.backgroundColor"));
        if expected.part_record("tagMedia").is_some() {
            // The avatar stands a pixel inside the start stroke, from one
            // corner's curve to the other's, so neither that stroke nor
            // those corners can be read past it: the other three sides and
            // the two end corners are.
            check_strokes_on(
                rec,
                view,
                &model,
                tag_fill,
                &prefix,
                &[Side::Top, Side::Right, Side::Bottom],
            );
            check_radii_on(
                rec,
                view,
                &model,
                &prefix,
                &[Corner::TopRight, Corner::BottomRight],
            );
        } else {
            check_strokes(rec, view, &model, tag_fill, &prefix);
            check_radii(rec, view, &model, &prefix);
        }
        // The label and the dismiss glyph, inside the strokes and past
        // the avatar where there is one.
        let media = expected
            .part_record("tagMedia")
            .map_or(0., |record| record.size.0 + 1.);
        let ink = pixels(Rect::new(
            rect.x + media,
            rect.y,
            rect.width - media,
            rect.height,
        ))
        .inset(2);
        check_ink_color(
            rec,
            view,
            &format!("{name}.color"),
            ink,
            tag_fill,
            css_color(&record.style, "color"),
            TEXT_COLOR_TOLERANCE,
        );
    }

    // The first tag's avatar and the slot it is in, held to the tag.
    if let Some((tag, tag_was)) = first {
        for (name, found) in [("tagMedia", parts.media), ("avatar", parts.avatar)] {
            let Some(record) = expected.part_record(name) else {
                if found.is_some() {
                    rec.fail(name, "no media in the tag", "media");
                }
                continue;
            };
            let Some(theirs) = record.rect() else {
                continue;
            };
            let Some(found) = found else {
                rec.fail(name, "the first tag's media", "not observed");
                continue;
            };
            rec.px(&format!("{name}.x"), theirs.x - tag_was.x, found.x - tag.x);
            rec.px(&format!("{name}.y"), theirs.y, found.y);
            rec.px(&format!("{name}.width"), record.size.0, found.width);
            rec.px(&format!("{name}.height"), record.size.1, found.height);
        }
        if let Some(avatar) = parts.avatar
            && expected.part_record("avatar").is_some()
        {
            check_avatar(rec, view, reference, "avatar", avatar);
        }
    }

    // The first tag's dismiss glyph: held to the tag's end, which its label
    // decides.
    if let Some(record) = expected.part_record("dismiss")
        && let Some(theirs) = record.rect()
    {
        match (parts.dismiss, first) {
            (Some(found), Some((tag, tag_was))) => {
                rec.px(
                    "dismiss.end",
                    tenth(tag_was.right() - theirs.right()),
                    tag.right() - found.right(),
                );
                rec.px("dismiss.y", theirs.y, found.y);
                rec.px("dismiss.width", theirs.width, found.width);
                rec.px("dismiss.height", theirs.height, found.height);
                // The glyph is two hairlines: its colour is the PNG's.
                let left = length(&record.style, "paddingLeft");
                let right = length(&record.style, "paddingRight");
                let glyph = pixels(Rect::new(
                    found.x + left - 1.,
                    found.y,
                    found.width - left - right + 2.,
                    found.height,
                ));
                let tag = pixels(tag);
                check_hairline_color(
                    rec,
                    view,
                    reference,
                    "dismiss.color",
                    glyph,
                    (tag.x + tag.width / 2, tag.y + 2),
                    css_color(&record.style, "color"),
                );
            }
            _ => rec.fail("dismiss", "the first tag's dismiss glyph", "not observed"),
        }
    }

    let record = expected.part_record("group")?;
    let theirs = record.rect()?;
    let Some(group) = subject.part(part::GROUP) else {
        rec.fail("group", "the group of tags", "no one element observed");
        return None;
    };
    rec.px("group.x", theirs.x, group.x);
    rec.px("group.y", theirs.y, group.y);
    rec.px("group.height", theirs.height, group.height);
    let width = match before {
        // On one line the group ends where its last tag does.
        Some((last, last_was)) if one_line => {
            last.right() - group.x + tenth(theirs.right() - last_was.right())
        }
        // On two it is as wide as the frame lets it be.
        _ => theirs.width,
    };
    rec.px("group.width", width, group.width);
    Some((group, theirs))
}

/// Checks the secondary action: the slot's box, exactly, since the button
/// in it is as wide as its least width, and its label's colour and ink,
/// which the manifest has no record of (the slot's colour is not the
/// button's): the PNG's.
fn check_action(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
    fill: Rgba<u8>,
) {
    let Some((slot, _)) = check_part_box(
        rec,
        subject,
        expected,
        "secondaryAction",
        part::SECONDARY_ACTION,
        Fit::EXACT,
    ) else {
        return;
    };
    let view = &subject.view;
    let region = pixels(slot);
    let ground_at = (region.x + 1, region.y + 1);
    match reference {
        Some(reference) => {
            let read = |view: &View<'_>| {
                let ground = view.pixel(ground_at.0, ground_at.1)?;
                ink_peak(view, region, ground)
            };
            rec.png_color(
                "secondaryAction.color",
                read(&reference.view()),
                read(view),
                TEXT_COLOR_TOLERANCE,
            );
        }
        None => rec.png_skipped("secondaryAction.color"),
    }
    let _ = fill;
    check_ink_box(
        rec,
        view,
        reference,
        "secondaryAction.ink",
        region,
        ground_at,
    );
}

/// Checks an avatar against the reference PNG: the colour of its disc,
/// read beside its initials, and where its ink is.
fn check_avatar(
    rec: &mut Recorder,
    view: &View<'_>,
    reference: Option<&Reference>,
    name: &str,
    avatar: Rect,
) {
    let region = pixels(avatar);
    // Halfway along its top row: the disc, above its initials and clear of
    // its corners' curves.
    let disc = (region.x + region.width / 2, region.y + 1);
    match reference {
        Some(reference) => rec.png_color(
            &format!("{name}.backgroundColor"),
            reference.view().pixel(disc.0, disc.1),
            view.pixel(disc.0, disc.1),
            0,
        ),
        None => rec.png_skipped(&format!("{name}.backgroundColor")),
    }
    let outside = PixelRect::new(
        region.x - 1,
        region.y - 1,
        region.width + 2,
        region.height + 2,
    );
    // The ground is the pixel after it, halfway down: the gap before
    // whatever follows it, in a tag and in an option.
    check_ink_box(
        rec,
        view,
        reference,
        &format!("{name}.ink"),
        outside,
        (region.x + region.width + 1, region.y + region.height / 2),
    );
}

// -- The open list -------------------------------------------------------------

/// The padding kept around an open list, for its shadow.
const LIST_PADDING: f32 = 24.;

/// One case of the open list: the list of a picker with two tags, opened on
/// its own stage, with the pointer or the keyboard put on its third option.
fn open_case(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
    state: State,
) -> CaseResult {
    let spec = Spec::new()
        .theme(theme)
        .padding(LIST_PADDING)
        .viewport(OPEN_VIEWPORT.width.as_f32(), OPEN_VIEWPORT.height.as_f32())
        .interaction(Interaction::Rest);
    let capture = worker.session(spec, page, case, |session| {
        let target = Target::element(TARGET);
        match state {
            State::Hover => session.hover(&target)?,
            State::Pressed => session.press(&target)?,
            State::Focus => {
                // Past the tags to the text field, as Tab goes, then down
                // the open list to the option: Down starts at the first.
                for _ in 0..=CHOSEN {
                    session.tab()?;
                }
                let index = OPTIONS
                    .iter()
                    .position(|(value, _)| *value == TARGET)
                    .unwrap_or(0);
                for _ in 0..=index {
                    session.key("down")?;
                }
            }
            _ => {}
        }
        session.capture_of(&Target::element(part::LISTBOX))
    });
    suite::checked_in(case, theme, capture.map(Rc::new), check_open)
}

/// Checks the open list; returns its box in the image.
fn check_open(
    rec: &mut Recorder,
    capture: &Capture,
    expected: &Expected,
    reference: Option<&Reference>,
) -> Option<PixelRect> {
    let Some(rect) = capture.element(part::LISTBOX) else {
        rec.fail("part", "the open list", "not in the capture");
        return None;
    };
    rec.px("width", expected.size.0, rect.width);
    rec.px("height", expected.size.1, rect.height);
    // The capture's canvas is the theme's first neutral background, which is
    // the list's own fill.
    let ground = capture.canvas;
    let subject = Subject::element(capture, part::LISTBOX, ground)?;
    let style = &expected.style;
    let view = &subject.view;

    let model = BoxModel::from_style(style, subject.rect(), ground);
    let fill = check_fill(rec, view, &model, "backgroundColor");
    if expected.part_record("groupDivider").is_some() {
        // A group's line crosses the list from edge to edge, and in a list
        // of two groups of two it is the row through the middle of the left
        // and right sides. Those two are read a quarter of the way down,
        // beside an option, where nothing reaches the edge.
        check_strokes_on(rec, view, &model, fill, "", &[Side::Top, Side::Bottom]);
        for side in [Side::Left, Side::Right] {
            check_strokes_at(rec, view, &model, fill, "", side, model.rect.height / 4);
        }
    } else {
        check_strokes(rec, view, &model, fill, "");
    }
    check_radii(rec, view, &model, "");
    match model.outline {
        // The trigger is 2px above the list, so past an outline the top side
        // reads the trigger's stroke, in the reference as here: the outline
        // is read on the other three.
        Some(outline) => check_outline_below(rec, view, &model, outline),
        None => check_outside(rec, view, &model, ""),
    }

    // The trigger it hangs from, 2px above it and as wide.
    if let Some(record) = expected.part_record("trigger")
        && let Some((x, y)) = record.position
    {
        match capture.element(part::TRIGGER) {
            Some(trigger) => {
                rec.px("trigger.x", x, trigger.x - rect.x);
                rec.px("trigger.y", y, trigger.y - rect.y);
                rec.px("trigger.width", record.size.0, trigger.width);
                rec.px("trigger.height", record.size.1, trigger.height);
            }
            None => rec.fail("trigger", "the trigger", "not in the capture"),
        }
    }

    // A list with no group has no group's box and no label: its options
    // are the list's own entries.
    let grouped = expected.part_record("optionGroup").is_some();
    if grouped {
        check_part_box(
            rec,
            &subject,
            expected,
            "optionGroup",
            part::OPTION_GROUP,
            Fit::EXACT,
        );
    } else if subject.part(part::OPTION_GROUP).is_some() {
        rec.fail("optionGroup", "no group", "a group");
    }

    // With two groups, the first is not the list's last entry and ends in a
    // line: its `::after`, which has a size and margins but no recorded
    // place. The line reaches past the group by its side margins and keeps
    // its bottom margin inside the group, and the second group follows.
    let divider = subject.part(part::GROUP_DIVIDER);
    match (expected.part_record("groupDivider"), divider) {
        (None, None) => {}
        (None, Some(_)) => rec.fail("groupDivider", "no line after the last group", "a line"),
        (Some(_), None) => rec.fail(
            "groupDivider",
            "a line after the first group",
            "no one element observed as `groupDivider`",
        ),
        (Some(record), Some(line)) => {
            rec.px("groupDivider.width", record.size.0, line.width);
            rec.px("groupDivider.height", record.size.1, line.height);
            if let Some(group) = subject.part(part::OPTION_GROUP) {
                rec.px(
                    "groupDivider.marginLeft",
                    length(&record.style, "marginLeft"),
                    line.x - group.x,
                );
                rec.px(
                    "groupDivider.marginBottom",
                    length(&record.style, "marginBottom"),
                    group.bottom() - line.bottom(),
                );
            }
            check_part_paint(
                rec,
                &subject,
                "groupDivider",
                &record.style,
                line,
                fill,
                &Side::ALL,
            );
        }
    }
    if expected.part_record("optionGroupSecond").is_some() {
        check_part_box(
            rec,
            &subject,
            expected,
            "optionGroupSecond",
            "optionGroup-1",
            Fit::EXACT,
        );
    }

    if grouped {
        check_group_label(rec, &subject, expected, reference);
    }

    // The first option's media box: a glyph's, or an avatar's.
    if let Some(record) = expected.part_record("media")
        && let Some((x, y)) = record.position
    {
        match capture.element_within(OPTIONS[0].0, part::MEDIA) {
            Some(media) => {
                rec.px("media.x", x, media.x - rect.x);
                rec.px("media.y", y, media.y - rect.y);
                rec.px("media.width", record.size.0, media.width);
                rec.px("media.height", record.size.1, media.height);
            }
            None => rec.fail("media", "the first option's media", "not in the capture"),
        }
    }
    // Its avatar, where it has one: the box, the disc's colour and its ink.
    let avatars = expected.part_record("avatar").is_some();
    if let Some(record) = expected.part_record("avatar")
        && let Some((x, y)) = record.position
    {
        let id = avatar_id(OPTIONS[0].0);
        match capture.element_within(OPTIONS[0].0, id) {
            Some(avatar) => {
                rec.px("avatar.x", x, avatar.x - rect.x);
                rec.px("avatar.y", y, avatar.y - rect.y);
                rec.px("avatar.width", record.size.0, avatar.width);
                rec.px("avatar.height", record.size.1, avatar.height);
                let at = Rect::new(
                    avatar.x - rect.x,
                    avatar.y - rect.y,
                    avatar.width,
                    avatar.height,
                );
                check_avatar(rec, view, reference, "avatar", at);
            }
            None => rec.fail("avatar", "the first option's avatar", "not in the capture"),
        }
    }
    // The first option's second line: under its text, after the media.
    match (
        expected.part_record("secondaryContent"),
        capture.element_within(OPTIONS[0].0, part::SECONDARY_TEXT),
    ) {
        (None, None) => {}
        (None, Some(_)) => rec.fail("secondaryContent", "no second line", "a second line"),
        (Some(_), None) => rec.fail(
            "secondaryContent",
            "the first option's second line",
            "not in the capture",
        ),
        (Some(record), Some(line)) => {
            if let Some((x, y)) = record.position {
                rec.px("secondaryContent.x", x, line.x - rect.x);
                rec.px("secondaryContent.y", y, line.y - rect.y);
            }
            rec.px("secondaryContent.width", record.size.0, line.width);
            rec.px("secondaryContent.height", record.size.1, line.height);
        }
    }

    for (index, &(value, _)) in OPTIONS.iter().enumerate() {
        check_option(
            rec, &subject, expected, reference, fill, index, value, avatars,
        );
    }

    // The keyboard's ring, just outside the option it is on.
    if let Some(record) = expected.part_record("optionFocus")
        && let Some(ring) = record.rect()
    {
        check_ring(rec, view, &record.style, pixels(ring), fill, "optionFocus.");
    }

    // The image: the list, with the canvas the capture kept around it.
    let pad = expected.case().pad().min(capture.origin.0);
    let device = |logical: f32| (logical * capture.scale).round() as i64;
    Some(PixelRect::new(
        device(capture.origin.0 + rect.x - pad),
        device(capture.origin.1 + rect.y - pad),
        device(rect.width + 2. * pad),
        device(rect.height + 2. * pad),
    ))
}

/// Checks the label of the list's first group, which the manifest has no
/// record of: the PNG's.
fn check_group_label(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
) {
    let style = &expected.style;
    let view = &subject.view;
    let first_option = expected
        .part_record("option1")
        .and_then(|record| record.position)
        .map_or(subject.height, |(_, y)| y);
    let label = pixels(Rect::new(
        length(style, "paddingLeft"),
        length(style, "paddingTop"),
        subject.width - length(style, "paddingLeft") - length(style, "paddingRight"),
        first_option - length(style, "paddingTop") - length(style, "rowGap"),
    ));
    let label_ground = (label.x + label.width - 2, label.y + 1);
    match reference {
        Some(reference) => {
            let read = |view: &View<'_>| {
                let ground = view.pixel(label_ground.0, label_ground.1)?;
                ink_peak(view, label, ground)
            };
            rec.png_color(
                "groupLabel.color",
                read(&reference.view()),
                read(view),
                TEXT_COLOR_TOLERANCE,
            );
        }
        None => rec.png_skipped("groupLabel.color"),
    }
    check_ink_box(rec, view, reference, "groupLabel.ink", label, label_ground);
}

/// Checks one option of the open list: its box, fill and corners, its media
/// (a glyph's colour, or an avatar, which is checked once, on the first
/// option), and its text's colour and ink, a second line with it.
#[allow(clippy::too_many_arguments)]
fn check_option(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
    fill: Rgba<u8>,
    index: usize,
    value: &'static str,
    avatars: bool,
) {
    let view = &subject.view;
    let name = format!("option{}", index + 1);
    let Some((option, record)) = check_part_box(rec, subject, expected, &name, value, Fit::EXACT)
    else {
        return;
    };
    let option_style = &record.style;
    let mut option_model = BoxModel::from_style(option_style, pixels(option), fill);
    // The reference puts the keyboard on an option by forcing
    // `:focus-visible` on it (`forceFor('self', …)` in
    // `reference/src/sections/tagpicker.jsx`), which also gives it the
    // browser's own `outline: auto 1px`. Focus is never on an option —
    // it stays in the text field — so Fluent never shows that outline,
    // and it is not looked for: the ring Fluent draws is `optionFocus`.
    option_model.outline = None;
    let option_fill = check_fill(rec, view, &option_model, &format!("{name}.backgroundColor"));
    check_radii(rec, view, &option_model, &format!("{name}."));

    // The glyph, then the text, in the option's content box.
    let start = option.x + length(option_style, "paddingLeft");
    let top = option.y + length(option_style, "paddingTop");
    let line =
        option.height - length(option_style, "paddingTop") - length(option_style, "paddingBottom");
    let media = expected
        .part_record("media")
        .map_or(0., |record| record.size.0);
    let glyph = pixels(Rect::new(start - 1., top, media + 2., line));
    let ground_at = (
        (option.right() - 3.).round() as i64,
        (option.y + option.height / 2.).round() as i64,
    );
    // The glyph's strokes are thinner than a pixel: see
    // `badge::check_glyph_color`. An avatar has its own colours, and
    // the first option's are checked with its box.
    if !avatars {
        check_glyph_color(
            rec,
            &format!("{name}.media.color"),
            view,
            glyph,
            option_fill,
            css_color(option_style, "color"),
        );
    }
    check_ink_box(
        rec,
        view,
        reference,
        &format!("{name}.media.ink"),
        glyph,
        ground_at,
    );
    let text_start = start + media + length(option_style, "columnGap");
    let text = pixels(Rect::new(
        text_start - 2.,
        top,
        option.right() - length(option_style, "paddingRight") - text_start + 2.,
        line,
    ));
    check_ink_color(
        rec,
        view,
        &format!("{name}.color"),
        text,
        option_fill,
        css_color(option_style, "color"),
        TEXT_COLOR_TOLERANCE,
    );
    check_ink_box(
        rec,
        view,
        reference,
        &format!("{name}.ink"),
        text,
        ground_at,
    );
}

/// Checks an outline on the sides of a box away from its trigger: its
/// width and colour, then the ground past it.
fn check_outline_below(
    rec: &mut Recorder,
    view: &View<'_>,
    model: &BoxModel,
    outline: (i64, Rgba<u8>),
) {
    let (width, color) = outline;
    let describe = |found: &[Option<Rgba<u8>>]| {
        found
            .iter()
            .map(|pixel| pixel.map_or("none".to_string(), rgb))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let wanted: Vec<Option<Rgba<u8>>> = std::iter::repeat_n(Some(color), width as usize)
        .chain(std::iter::repeat_n(Some(model.ground), 2))
        .collect();
    let mut actual = describe(&wanted);
    for side in [Side::Left, Side::Right, Side::Bottom] {
        let along = match side {
            Side::Left | Side::Right => model.rect.height / 2,
            Side::Top | Side::Bottom => model.rect.width / 2,
        };
        let mut found = edge_run(view, model.rect, side, along, -(width + 2), 0);
        found.reverse();
        let pass = found
            .iter()
            .zip(&wanted)
            .all(|(found, wanted)| found.zip(*wanted).is_some_and(|(a, b)| distance(a, b) == 0));
        if !pass {
            actual = format!(
                "{} on the {} side",
                describe(&found),
                side.css().to_lowercase()
            );
            break;
        }
    }
    rec.text("outline", describe(&wanted), actual);
}
