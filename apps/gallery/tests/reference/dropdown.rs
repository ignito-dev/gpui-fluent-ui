//! Dropdown cases, and the open list the Combobox's cases share.
//!
//! A closed case is the control in the state its case names, checked whole.
//! An open case is a part of a list opened on its own stage: the list, an
//! option the pointer or the keyboard is put on, the group or its label. The
//! parts are found by their element ids, so each is checked in the box the
//! frame laid it out in.

use std::rc::Rc;

use fluent_gallery::case::Case;
use fluent_gallery::pages::Page;
use fluent_gallery::pages::dropdown::{
    GROUP, GROUP_SECOND, GROUPED_FIRST, ListPart, Mode, OPEN_VIEWPORT, OPTION_AFTER, OptionState,
    compact_case, open_specs,
};
use fluent_snapshot::reference::{Reference, Style};
use fluent_snapshot::{
    Capture, Interaction, PixelRect, Rect, Session, Side, Spec, Target, edge_run, ink_peak,
};
use gpui_fluent_ui::component::dropdown::part;
use gpui_fluent_ui::component::{FluentSize, change_control_size};
use gpui_fluent_ui::theme::FluentAppearance;
use image::Rgba;

use crate::checks::{
    BoxModel, CaseResult, Expected, Fit, Recorder, Subject, TEXT_COLOR_TOLERANCE, check_fill,
    check_hairline_color, check_ink_box, check_ink_color, check_outside, check_part_box,
    check_part_paint, check_radii, check_ring, check_strokes, css_color, distance, ink_in, length,
    overlay_underline, pixels, pseudo_rect,
};
use crate::input::on_its_surface;
use crate::suite::{self, Worker};

/// One dropdown case.
pub fn case(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
) -> CaseResult {
    if *case == compact_case() {
        return compact(page, case, theme);
    }
    match open_part(page, case) {
        Some((mode, list_part)) => open_case(worker, page, case, theme, mode, list_part),
        None => {
            let name = case.name().clone();
            suite::control(
                worker,
                page,
                case,
                theme,
                |rec, subject, expected, reference| {
                    on_its_surface(rec, subject, &name, |rec, subject| {
                        check_closed(rec, subject, expected, reference, &name)
                    })
                },
            )
        }
    }
}

/// The `transform` of a focus underline that is showing. At rest Fluent
/// scales it to nothing.
const SHOWN: &str = "matrix(1, 0, 0, 1, 0, 0)";

/// Which list and which part of it an open case is.
pub fn open_part(page: &Page, case: &Case) -> Option<(Mode, ListPart)> {
    open_specs()
        .find(|spec| spec.case(page.slug) == *case)
        .map(|spec| (spec.mode, spec.part))
}

/// The element id a part of the open list is observed under.
fn part_id(list_part: ListPart) -> &'static str {
    use OptionState as S;
    match list_part {
        ListPart::Listbox => part::LISTBOX,
        ListPart::Option(S::Rest) => "plain-rest",
        ListPart::Option(S::Hover) => "plain-hover",
        ListPart::Option(S::Pressed) => "plain-pressed",
        ListPart::Option(S::Active) => "plain-active",
        ListPart::Option(S::Disabled) => "plain-disabled",
        ListPart::Selected(S::Rest) => "selected-rest",
        ListPart::Selected(S::Hover) => "selected-hover",
        ListPart::Selected(S::Pressed) => "selected-pressed",
        ListPart::Selected(S::Active) => "selected-active",
        ListPart::Selected(S::Disabled) => "selected-disabled",
        ListPart::Group => GROUP,
        ListPart::GroupLabel => part::GROUP_LABEL,
    }
}

/// The first option of every list, and the first of its group.
const FIRST_OPTION: &str = "plain-rest";
const FIRST_GROUPED: &str = "grouped-1";

/// The first two options of a list, which in the grouped list are its first
/// group's.
fn first_options(mode: Mode) -> (&'static str, &'static str) {
    match mode {
        Mode::Grouped => (GROUPED_FIRST, "first-2"),
        _ => (FIRST_OPTION, "plain-hover"),
    }
}

/// The first option of a list's first group, and the last.
fn group_options(mode: Mode) -> (&'static str, &'static str) {
    match mode {
        Mode::Grouped => (GROUPED_FIRST, "first-2"),
        _ => (FIRST_GROUPED, "grouped-2"),
    }
}

/// Checks a closed dropdown against the reference's record of it.
fn check_closed(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
    name: &str,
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

    let Some((button, button_record)) =
        check_part_box(rec, subject, expected, "button", part::BUTTON, Fit::EXACT)
    else {
        return;
    };
    // The chevron, or the clear button in its place.
    let icon = if expected.part_record("clearButton").is_some() {
        check_part_box(
            rec,
            subject,
            expected,
            "clearButton",
            part::CLEAR_BUTTON,
            Fit::EXACT,
        )
    } else {
        check_part_box(
            rec,
            subject,
            expected,
            "expandIcon",
            part::EXPAND_ICON,
            Fit::EXACT,
        )
    };
    let Some((icon, icon_record)) = icon else {
        return;
    };
    let ground_at = (model.rect.width / 2, ground_row(&model));
    // A chevron and a dismiss cross are one-pixel strokes, which no pixel
    // of is covered whole: their colour is the PNG's, read the same way in
    // each image.
    check_hairline_color(
        rec,
        view,
        reference,
        &format!("{}.color", icon_record.name),
        pixels(icon),
        ground_at,
        css_color(&icon_record.style, "color"),
    );

    // The text: from the button's padding to the chevron.
    let text = text_region(&button, &button_record.style, icon.x);
    text_color(
        rec,
        view,
        reference,
        "button.color",
        name.contains("/placeholder/"),
        text,
        fill,
        css_color(&button_record.style, "color"),
        ground_at,
    );
    check_ink_box(rec, view, reference, "text.ink", text, ground_at);
}

/// The model of a field's frame: its own box, with the focus underline laid
/// over its bottom when the reference shows one.
pub fn frame_model(style: &Style, expected: &Expected, subject: &Subject<'_>) -> BoxModel {
    let mut model = BoxModel::from_style(style, subject.rect(), subject.ground);
    let underline = expected
        .after
        .as_ref()
        .filter(|after| after.get("transform").is_some_and(|value| value == SHOWN));
    if let Some(after) = underline {
        overlay_underline(&mut model, after);
    }
    model
}

/// A row of the frame that is its fill: just inside the top strokes.
pub fn ground_row(model: &BoxModel) -> i64 {
    let top: i64 = model.strokes[0].iter().map(|(width, _)| width).sum();
    top + 2
}

/// The text of a part laid out by its padding, up to `end`: a little wider
/// than the padding box, for the antialiasing of its first and last glyph.
pub fn text_region(part: &Rect, style: &Style, end: f32) -> PixelRect {
    let start = part.x + length(style, "paddingLeft");
    let rect = pixels(Rect::new(start, part.y, end - start, part.height));
    PixelRect::new(rect.x - 2, rect.y, rect.width + 2, rect.height)
}

/// Checks the colour of a text, or of a placeholder, which the manifest has
/// no record of: its colour is known only from the reference PNG.
#[allow(clippy::too_many_arguments)]
pub fn text_color(
    rec: &mut Recorder,
    view: &fluent_snapshot::View<'_>,
    reference: Option<&Reference>,
    property: &str,
    placeholder: bool,
    region: PixelRect,
    fill: Rgba<u8>,
    color: Rgba<u8>,
    ground_at: (i64, i64),
) {
    if !placeholder {
        check_ink_color(
            rec,
            view,
            property,
            region,
            fill,
            color,
            TEXT_COLOR_TOLERANCE,
        );
        return;
    }
    let property = property.replace(".color", ".placeholderColor");
    match reference {
        Some(reference) => {
            let read = |view: &fluent_snapshot::View<'_>| {
                let ground = view.pixel(ground_at.0, ground_at.1)?;
                ink_peak(view, region, ground)
            };
            rec.png_color(
                &property,
                read(&reference.view()),
                read(view),
                TEXT_COLOR_TOLERANCE,
            );
        }
        None => rec.png_skipped(&property),
    }
}

// -- The open list -------------------------------------------------------------

/// The padding the reference keeps around an open list, for its shadow.
const LIST_PADDING: f32 = 24.;

/// One case of an open list, of a Dropdown or a Combobox: the list opened on
/// its own stage, with the pointer or the keyboard put where the case says,
/// and the part captured.
pub fn open_case(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
    mode: Mode,
    list_part: ListPart,
) -> CaseResult {
    let id = part_id(list_part);
    let padding = match list_part {
        ListPart::Listbox => LIST_PADDING,
        _ => suite::PADDING,
    };
    let spec = Spec::new()
        .theme(theme)
        .padding(padding)
        .viewport(OPEN_VIEWPORT.width.as_f32(), OPEN_VIEWPORT.height.as_f32())
        .interaction(Interaction::Rest);
    let capture = worker.session(spec, page, case, |session| {
        put_input(session, list_part, id)?;
        session.capture_of(&Target::element(id))
    });
    let capture = capture.map(Rc::new);
    suite::checked_in(case, theme, capture, |rec, capture, expected, reference| {
        check_open(rec, capture, expected, reference, mode, list_part, id)
    })
}

/// The list of a compact application, with the keyboard on its third option,
/// between two it touches.
///
/// Density is the whole application's, and once set it can't be unset, so this
/// case has an application of its own.
fn compact(page: &'static Page, case: &Case, theme: FluentAppearance) -> CaseResult {
    let spec = Spec::new()
        .theme(theme)
        .padding(LIST_PADDING)
        .viewport(OPEN_VIEWPORT.width.as_f32(), OPEN_VIEWPORT.height.as_f32())
        .interaction(Interaction::Rest);
    let capture = Worker::default().session(spec, page, case, |session| {
        session.drive(|_, cx, _| change_control_size(FluentSize::Small, cx))?;
        session.tab()?;
        for _ in 0..3 {
            session.key("down")?;
        }
        session.capture_of(&Target::element(part::LISTBOX))
    });
    suite::pictured(case, theme, capture)
}

/// Puts the pointer or the keyboard where a part's state says.
fn put_input(
    session: &mut Session<'_>,
    list_part: ListPart,
    id: &'static str,
) -> anyhow::Result<()> {
    let state = match list_part {
        ListPart::Option(state) | ListPart::Selected(state) => state,
        _ => return Ok(()),
    };
    match state {
        OptionState::Hover => session.hover(&Target::element(id)),
        OptionState::Pressed => session.press(&Target::element(id)),
        OptionState::Active => {
            // Focus the trigger, as Tab does, and walk down the list to the
            // option: the list is open, so Down moves the active option,
            // starting at the first.
            session.tab()?;
            let index = list_part.option_index().unwrap_or(0);
            for _ in 0..=index {
                session.key("down")?;
            }
            Ok(())
        }
        OptionState::Rest | OptionState::Disabled => Ok(()),
    }
}

/// Checks one part of an open list; returns its box in the image.
fn check_open(
    rec: &mut Recorder,
    capture: &Capture,
    expected: &Expected,
    reference: Option<&Reference>,
    mode: Mode,
    list_part: ListPart,
    id: &'static str,
) -> Option<PixelRect> {
    let Some(rect) = capture.element(id) else {
        rec.fail("part", "the part in the open list", "not in the capture");
        return None;
    };
    rec.px("width", expected.size.0, rect.width);
    rec.px("height", expected.size.1, rect.height);
    // The list's fill, which every part of it is painted on. The capture's
    // canvas is the theme's first neutral background, the list's own fill.
    let ground = capture.canvas;
    let subject = Subject::element(capture, id, ground)?;
    match list_part {
        ListPart::Listbox => check_listbox(rec, capture, &subject, expected, reference, mode),
        ListPart::Option(state) => {
            check_option(rec, &subject, expected, reference, mode, state, false)
        }
        ListPart::Selected(state) => {
            check_option(rec, &subject, expected, reference, mode, state, true)
        }
        ListPart::Group => check_group(rec, capture, &subject, expected, mode),
        ListPart::GroupLabel => check_group_label(rec, &subject, expected, reference),
    }
    // The image: the part, with the canvas the capture kept around it.
    let pad = expected.case().pad().min(capture.origin.0);
    let device = |logical: f32| (logical * capture.scale).round() as i64;
    Some(PixelRect::new(
        device(capture.origin.0 + rect.x - pad),
        device(capture.origin.1 + rect.y - pad),
        device(rect.width + 2. * pad),
        device(rect.height + 2. * pad),
    ))
}

fn check_listbox(
    rec: &mut Recorder,
    capture: &Capture,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
    mode: Mode,
) {
    let style = &expected.style;
    let view = &subject.view;
    let model = BoxModel::from_style(style, subject.rect(), subject.ground);
    let fill = check_fill(rec, view, &model, "backgroundColor");
    check_strokes(rec, view, &model, fill, "");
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
                rec.px("trigger.x", x, trigger.x);
                rec.px("trigger.y", y, trigger.y);
                rec.px("trigger.width", record.size.0, trigger.width);
                rec.px("trigger.height", record.size.1, trigger.height);
            }
            None => rec.fail("trigger", "the trigger", "not in the capture"),
        }
    }

    // The padding and the gap, from the first two options: the list's first
    // entries, or in the grouped list its first group's, under their label.
    let (first_id, second_id) = first_options(mode);
    let first = capture.element_within(part::LISTBOX, first_id);
    let second = capture.element_within(part::LISTBOX, second_id);
    if let (Some(first), Some(second)) = (first, second) {
        rec.px("paddingLeft", length(style, "paddingLeft"), first.x);
        let top = match mode {
            Mode::Grouped => capture.element(GROUP).map_or(first.y, |group| group.y),
            _ => first.y,
        };
        rec.px("paddingTop", length(style, "paddingTop"), top);
        rec.px("rowGap", length(style, "rowGap"), second.y - first.bottom());
        let text = PixelRect::new(
            first.x as i64 + 24,
            first.y as i64,
            first.width as i64 - 24,
            first.height as i64,
        );
        check_ink_color(
            rec,
            view,
            "color",
            text,
            fill,
            css_color(style, "color"),
            TEXT_COLOR_TOLERANCE,
        );
        check_ink_box(
            rec,
            view,
            reference,
            "text.ink",
            text,
            (model.rect.width / 2, first.y as i64 - 2),
        );
    } else {
        rec.fail("options", "the first two options", "not in the capture");
    }
    // The first check mark, and the group's label, where the list puts them;
    // and in the grouped list the line that ends its first group, the group
    // after it and the option after that.
    for (name, found) in [
        (
            "checkIcon",
            capture.element_within(first_id, part::CHECK_ICON),
        ),
        (
            "groupLabel",
            capture.element_within(GROUP, part::GROUP_LABEL),
        ),
        (
            "groupDivider",
            capture.element_within(GROUP, part::GROUP_DIVIDER),
        ),
        ("groupSecond", capture.element(GROUP_SECOND)),
        ("optionAfter", capture.element(OPTION_AFTER)),
    ] {
        let Some(record) = expected.part_record(name) else {
            continue;
        };
        let Some(found) = found else {
            rec.fail(name, "a part of the list", "not in the capture");
            continue;
        };
        if let Some((x, y)) = record.position {
            rec.px(&format!("{name}.x"), x, found.x);
            rec.px(&format!("{name}.y"), y, found.y);
        }
        rec.px(&format!("{name}.width"), record.size.0, found.width);
        rec.px(&format!("{name}.height"), record.size.1, found.height);
    }
}

/// Checks an outline on the sides of a box away from its trigger: its
/// width and colour, then the ground past it.
fn check_outline_below(
    rec: &mut Recorder,
    view: &fluent_snapshot::View<'_>,
    model: &BoxModel,
    outline: (i64, Rgba<u8>),
) {
    let (width, color) = outline;
    let describe = |found: &[Option<Rgba<u8>>]| {
        found
            .iter()
            .map(|pixel| pixel.map_or("none".to_string(), crate::checks::rgb))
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

fn check_option(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
    mode: Mode,
    state: OptionState,
    selected: bool,
) {
    let style = &expected.style;
    let view = &subject.view;
    let model = BoxModel::from_style(style, subject.rect(), subject.ground);
    let fill = check_fill(rec, view, &model, "backgroundColor");
    check_strokes(rec, view, &model, fill, "");
    check_radii(rec, view, &model, "");
    match expected
        .after
        .as_ref()
        .filter(|_| state == OptionState::Active)
    {
        // The keyboard's ring, just outside the option.
        Some(after) => {
            let ring = pseudo_rect(after, subject.rect());
            check_ring(rec, view, after, ring, subject.ground, "after.");
        }
        None => check_outside(rec, view, &model, ""),
    }

    let Some((check, record)) = check_part_box(
        rec,
        subject,
        expected,
        "checkIcon",
        part::CHECK_ICON,
        Fit::EXACT,
    ) else {
        return;
    };
    let check_style = &record.style;
    if mode.multiselect() {
        // A checkbox, with a mark when it is checked. The manifest records
        // a colour for the mark either way.
        let box_fill = check_part_paint(
            rec,
            subject,
            "checkIcon",
            check_style,
            check,
            fill,
            &Side::ALL,
        );
        let mark = pixels(check);
        let inner = PixelRect::new(mark.x + 2, mark.y + 2, mark.width - 4, mark.height - 4);
        if selected {
            check_ink_color(
                rec,
                view,
                "checkIcon.color",
                inner,
                box_fill,
                css_color(check_style, "color"),
                TEXT_COLOR_TOLERANCE,
            );
        } else {
            rec.ink("checkIcon.ink", None, ink_in(view, inner, box_fill));
        }
    } else if check_style
        .get("visibility")
        .is_none_or(|visibility| visibility != "hidden")
    {
        check_ink_color(
            rec,
            view,
            "checkIcon.color",
            pixels(check),
            fill,
            css_color(check_style, "color"),
            TEXT_COLOR_TOLERANCE,
        );
    } else {
        // An unselected option keeps the mark's room and draws nothing.
        rec.ink("checkIcon.ink", None, ink_in(view, pixels(check), fill));
    }

    let gap = length(style, "columnGap");
    let start = check.right() + check_style_margin(check_style) + gap;
    let text = pixels(Rect::new(
        start - 2.,
        0.,
        subject.width - length(style, "paddingRight") - start + 2.,
        subject.height,
    ));
    check_ink_color(
        rec,
        view,
        "color",
        text,
        fill,
        css_color(style, "color"),
        TEXT_COLOR_TOLERANCE,
    );
    check_ink_box(
        rec,
        view,
        reference,
        "text.ink",
        text,
        (model.rect.width - 4, model.rect.height / 2),
    );
}

/// The margin after an option's check mark.
fn check_style_margin(style: &Style) -> f32 {
    length(style, "marginRight")
}

fn check_group(
    rec: &mut Recorder,
    capture: &Capture,
    subject: &Subject<'_>,
    expected: &Expected,
    mode: Mode,
) {
    let style = &expected.style;
    let Some(group) = capture.element(GROUP) else {
        return;
    };
    let (first_id, last_id) = group_options(mode);
    let label = check_part_box(
        rec,
        subject,
        expected,
        "groupLabel",
        part::GROUP_LABEL,
        Fit::EXACT,
    );
    // The first option's check mark, below the label.
    if let Some(record) = expected.part_record("checkIcon") {
        match capture.element_within(first_id, part::CHECK_ICON) {
            Some(found) => {
                if let Some((x, y)) = record.position {
                    rec.px("checkIcon.x", x, found.x - group.x);
                    rec.px("checkIcon.y", y, found.y - group.y);
                }
                rec.px("checkIcon.width", record.size.0, found.width);
                rec.px("checkIcon.height", record.size.1, found.height);
            }
            None => rec.fail("checkIcon", "a check mark", "not in the capture"),
        }
    }
    if let (Some((label, _)), Some(first)) = (label, capture.element(first_id)) {
        rec.px(
            "rowGap",
            length(style, "rowGap"),
            first.y - group.y - label.bottom(),
        );
    }

    // The line that ends a group which is not the list's last entry: the
    // group's `::after`, so it has a size and margins but no recorded place.
    // It comes a row gap after the last option, reaches past the group by
    // its side margins, and keeps its bottom margin inside the group.
    let recorded = expected.part_record("groupDivider");
    let found = subject.part(part::GROUP_DIVIDER);
    match (recorded, found) {
        (None, None) => {}
        (None, Some(_)) => rec.fail("groupDivider", "no line after the last group", "a line"),
        (Some(_), None) => rec.fail(
            "groupDivider",
            "a line after the group",
            "no one element observed as `groupDivider`",
        ),
        (Some(record), Some(line)) => {
            let line_style = &record.style;
            rec.px("groupDivider.width", record.size.0, line.width);
            rec.px("groupDivider.height", record.size.1, line.height);
            rec.px(
                "groupDivider.marginLeft",
                length(line_style, "marginLeft"),
                line.x,
            );
            rec.px(
                "groupDivider.marginBottom",
                length(line_style, "marginBottom"),
                subject.height - line.bottom(),
            );
            if let Some(last) = capture.element(last_id) {
                rec.px(
                    "groupDivider.rowGap",
                    length(style, "rowGap"),
                    line.y - (last.bottom() - group.y),
                );
            }
            check_part_paint(
                rec,
                subject,
                "groupDivider",
                line_style,
                line,
                subject.ground,
                &Side::ALL,
            );
        }
    }
}

fn check_group_label(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
) {
    let style = &expected.style;
    let view = &subject.view;
    let start = length(style, "paddingLeft");
    let text = pixels(Rect::new(
        start - 2.,
        length(style, "paddingTop"),
        subject.width - start - length(style, "paddingRight") + 2.,
        length(style, "lineHeight"),
    ));
    check_ink_color(
        rec,
        view,
        "color",
        text,
        subject.ground,
        css_color(style, "color"),
        TEXT_COLOR_TOLERANCE,
    );
    check_ink_box(
        rec,
        view,
        reference,
        "text.ink",
        PixelRect::new(text.x, 0, text.width, subject.height.round() as i64),
        (subject.width.round() as i64 - 2, 2),
    );
}
