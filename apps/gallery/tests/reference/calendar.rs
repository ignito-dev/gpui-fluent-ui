//! Calendar cases.
//!
//! Every case is the whole calendar. The views that open from a click open
//! the same way here: the month and year of an overlay, the year at the
//! head of the month picker. A day's hover and press are the pointer on its
//! cell, as the reference's are; focus comes from the keyboard, Tab to the
//! grid and the arrows to the day.
//!
//! Fluent's grid is a table whose columns are fractions of a pixel wide (a
//! 226px table of a 28px column and seven); GPUI lays every edge out on a
//! whole pixel. So a day's cell is checked by where its two edges are, each
//! to the centring tolerance, and not by a width no whole-pixel layout can
//! have.

use fluent_gallery::case::{Case, State};
use fluent_gallery::pages::Page;
use fluent_gallery::pages::calendar::{ORDINARY, Spec, TODAY, VALUE, View};
use fluent_snapshot::reference::{Part, Reference};
use fluent_snapshot::{Interaction, PixelRect, Rect, Side, Target};
use gpui_fluent_ui::component::DateRangeType;
use gpui_fluent_ui::component::calendar::{Date, date, part};
use gpui_fluent_ui::theme::FluentAppearance;

use crate::checks::{
    BoxModel, CaseResult, Expected, Fit, Placing, Recorder, Subject, TEXT_COLOR_TOLERANCE,
    check_fill, check_ink_box, check_ink_color, check_part_box, check_part_paint,
    check_part_text_color, check_radii, check_strokes, check_strokes_at, css_color, ink_in, over,
    pixels,
};
use crate::suite::{self, Worker};

/// One calendar case.
pub fn case(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
) -> CaseResult {
    let Some(spec) = Spec::of(case) else {
        return suite::not_captured(case.name(), "the gallery has no such case".into());
    };
    let input = suite::spec(theme, case).interaction(Interaction::Rest);
    let capture = worker.session(input, page, case, |session| {
        match spec {
            // The reference's pointer leaves the header once it has
            // clicked, so the view is captured at rest.
            Spec::View(View::OverlayOpen) => {
                session.click(&Target::element(part::MONTH_AND_YEAR))?;
                session.hover(&Target::point(-2., -2.))?;
            }
            Spec::View(View::Year) => {
                session.click(&Target::element(part::CURRENT_PICKER_BUTTON))?;
                session.hover(&Target::point(-2., -2.))?;
            }
            Spec::View(_) => {}
            Spec::Range { target, state, .. } => {
                let cell = Target::element(cell_id(target));
                match state {
                    State::Hover => session.hover(&cell)?,
                    State::Pressed => session.press(&cell)?,
                    State::Focus => {
                        // The close button, then the grid, on the chosen
                        // day; then the arrows to the day.
                        session.tab()?;
                        session.tab()?;
                        for key in keys_to(target) {
                            session.key(key)?;
                        }
                    }
                    _ => {}
                }
            }
        }
        session.capture()
    });
    suite::checked(case, theme, capture, |rec, subject, expected, reference| {
        check(rec, subject, expected, reference, spec)
    })
}

/// The arrows from the chosen day to `target`. The 17th cannot be chosen,
/// so Left from the 18th goes on to the 16th.
fn keys_to(target: Date) -> &'static [&'static str] {
    if target == TODAY {
        &["up"]
    } else if target == ORDINARY {
        &["left", "left", "left", "left"]
    } else {
        &[]
    }
}

/// The ids of the cells the checks read. A part id is a `'static` name, so
/// the dates the reference measures are spelled out.
fn cell_id(day: Date) -> &'static str {
    match (day.month(), day.day()) {
        (4, 28) => "day-2025-04-28",
        (5, 4) => "day-2025-05-04",
        (5, 14) => "day-2025-05-14",
        (5, 16) => "day-2025-05-16",
        (5, 17) => "day-2025-05-17",
        (5, 19) => "day-2025-05-19",
        (5, 21) => "day-2025-05-21",
        _ => unreachable!("no check reads the cell of {day}"),
    }
}

fn button_id(day: Date) -> &'static str {
    match (day.month(), day.day()) {
        (4, 28) => "day-2025-04-28-button",
        (5, 14) => "day-2025-05-14-button",
        (5, 16) => "day-2025-05-16-button",
        (5, 17) => "day-2025-05-17-button",
        (5, 21) => "day-2025-05-21-button",
        _ => unreachable!("no check reads the button of {day}"),
    }
}

/// The first day outside the month shown, and the first that cannot be
/// chosen: the 28th of April, at the grid's corner.
const OUTSIDE: Date = date(2025, 4, 28);

fn check(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
    spec: Spec,
) {
    rec.px("width", expected.size.0, subject.width);
    rec.px("height", expected.size.1, subject.height);
    let selection = match spec {
        Spec::View(View::Year) => "pickerItem-0",
        _ => "pickerItem-4",
    };
    check_calendar(rec, subject, expected, reference, selection);

    // -- The day the case is about --------------------------------------------
    if let Spec::Range {
        range,
        target,
        state,
    } = spec
    {
        check_target(rec, subject, expected, reference, range, target, state);
    }
}

/// Checks the parts of a calendar the case's record has, laid out in
/// `subject`: the days, the months and years, the divider and "Go to
/// today". `selection` is the id of the picker's chosen item. The
/// DatePicker's open popup is checked with this too.
pub(crate) fn check_calendar(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
    selection: &'static str,
) {
    let view = &subject.view;
    let ground = subject.ground;

    // -- The day picker -------------------------------------------------------
    if expected.part_record("dayPicker").is_some() {
        check_part_box(
            rec,
            subject,
            expected,
            "dayPicker",
            part::DAY_PICKER,
            Fit::EXACT,
        );
        if let Some((header, _)) = check_part_box(
            rec,
            subject,
            expected,
            "dayHeader",
            part::DAY_HEADER,
            Fit::EXACT,
        ) {
            check_header(rec, subject, reference, header);
        }
        if let Some((table, _)) =
            check_part_box(rec, subject, expected, "table", part::TABLE, Fit::EXACT)
        {
            check_ink_box(rec, view, reference, "table.ink", pixels(table), (1, 1));
        }
        if let Some((weekday, record)) = check_cell(rec, subject, expected, "weekday", "weekday-0")
        {
            check_part_text_color(rec, subject, "weekday", &record.style, weekday, ground);
        }
        if expected.part_record("weekNumber").is_some()
            && let Some((number, record)) = check_part_box(
                rec,
                subject,
                expected,
                "weekNumber",
                "weekNumber-0",
                Fit::EXACT,
            )
        {
            let model = BoxModel::from_style(&record.style, pixels(number), ground);
            check_strokes_at(
                rec,
                view,
                &model,
                ground,
                "weekNumber.",
                Side::Right,
                number.height as i64 / 2,
            );
            check_part_text_color(rec, subject, "weekNumber", &record.style, number, ground);
        }
        check_today(rec, subject, expected);
        check_cell(rec, subject, expected, "selectedDay", cell_id(VALUE));
        if let Some((outside, record)) =
            check_cell(rec, subject, expected, "outsideMonth", cell_id(OUTSIDE))
        {
            check_part_text_color(rec, subject, "outsideMonth", &record.style, outside, ground);
        }
        check_part_box(
            rec,
            subject,
            expected,
            "disabledDay",
            button_id(OUTSIDE),
            Fit::EXACT.x(Placing::Centred),
        );
    }

    // -- The month picker ---------------------------------------------------
    if expected.part_record("monthPicker").is_some() {
        check_part_box(
            rec,
            subject,
            expected,
            "monthPicker",
            part::MONTH_PICKER,
            Fit::EXACT,
        );
        if let Some((title, record)) = check_part_box_if(
            rec,
            subject,
            expected,
            "currentPickerButton",
            part::CURRENT_PICKER_BUTTON,
            Fit::EXACT,
        ) {
            check_part_text_color(
                rec,
                subject,
                "currentPickerButton",
                &record.style,
                title,
                ground,
            );
            check_ink_box(
                rec,
                view,
                reference,
                "currentPickerButton.ink",
                pixels(title),
                (title.x as i64 + 1, title.y as i64 + 1),
            );
        }
        if let Some((item, record)) = check_part_box_if(
            rec,
            subject,
            expected,
            "pickerItem",
            "pickerItem-0",
            Fit::EXACT,
        ) {
            let fill = check_part_paint(
                rec,
                subject,
                "pickerItem",
                &record.style,
                item,
                ground,
                &Side::ALL,
            );
            check_part_text_color(rec, subject, "pickerItem", &record.style, item, fill);
        }
        if let Some((item, record)) = check_part_box_if(
            rec,
            subject,
            expected,
            "pickerSelection",
            selection,
            Fit::EXACT,
        ) {
            let fill = check_part_paint(
                rec,
                subject,
                "pickerSelection",
                &record.style,
                item,
                ground,
                &Side::ALL,
            );
            check_part_text_color(rec, subject, "pickerSelection", &record.style, item, fill);
            check_ink_box(
                rec,
                view,
                reference,
                "pickerSelection.ink",
                pixels(item),
                (item.x as i64 + 3, item.y as i64 + 20),
            );
        }
    }
    if let Some((divider, record)) =
        check_part_box_if(rec, subject, expected, "divider", part::DIVIDER, Fit::EXACT)
    {
        let x = divider.x.round() as i64;
        rec.color(
            "divider.borderRightColor",
            over(css_color(&record.style, "borderRightColor"), ground),
            view.pixel(x, (divider.height / 2.) as i64),
            TEXT_COLOR_TOLERANCE,
        );
    }
    if let Some((link, record)) = check_part_box_if(
        rec,
        subject,
        expected,
        "todayLink",
        part::TODAY_LINK,
        Fit::TEXT.x(Placing::ByText),
    ) {
        check_part_text_color(rec, subject, "todayLink", &record.style, link, ground);
        check_ink_box(
            rec,
            view,
            reference,
            "todayLink.ink",
            pixels(link),
            (link.x as i64, link.y as i64 + 1),
        );
    }
}

/// [`check_part_box`] for a part only some cases have.
fn check_part_box_if(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    name: &str,
    id: &'static str,
    fit: Fit,
) -> Option<(Rect, Part)> {
    expected.part_record(name)?;
    check_part_box(rec, subject, expected, name, id, fit)
}

/// Checks a cell of the grid: its two edges to the centring tolerance (see
/// the module), its top and height exactly.
fn check_cell(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    name: &str,
    id: &'static str,
) -> Option<(Rect, Part)> {
    let record = expected.part_record(name)?;
    let Some(found) = subject.part(id) else {
        rec.fail(
            name,
            "a part of the control",
            format!("no one element observed as `{id}`"),
        );
        return None;
    };
    if let Some((x, y)) = record.position {
        rec.px_placed(&format!("{name}.x"), x, found.x, Placing::Centred);
        rec.px_placed(
            &format!("{name}.right"),
            x + record.size.0,
            found.x + found.width,
            Placing::Centred,
        );
        rec.px(&format!("{name}.y"), y, found.y);
    }
    rec.px(&format!("{name}.height"), record.size.1, found.height);
    Some((found, record))
}

/// Today's cell, its button and the circle that marks it.
fn check_today(rec: &mut Recorder, subject: &Subject<'_>, expected: &Expected) {
    check_cell(rec, subject, expected, "todayCell", cell_id(TODAY));
    check_part_box(
        rec,
        subject,
        expected,
        "todayButton",
        button_id(TODAY),
        Fit::EXACT.x(Placing::Centred),
    );
    if let Some((marker, record)) = check_part_box(
        rec,
        subject,
        expected,
        "todayMarker",
        part::TODAY_MARKER,
        Fit::EXACT.x(Placing::Centred),
    ) {
        // The circle's fill, read at its middle row beside the number.
        let fill = over(css_color(&record.style, "backgroundColor"), subject.ground);
        rec.color(
            "todayMarker.backgroundColor",
            fill,
            subject.view.pixel(
                marker.x.round() as i64 + 3,
                (marker.y + marker.height / 2.) as i64,
            ),
            TEXT_COLOR_TOLERANCE,
        );
        check_ink_color(
            &mut *rec,
            &subject.view,
            "todayMarker.color",
            pixels(marker),
            fill,
            css_color(&record.style, "color"),
            TEXT_COLOR_TOLERANCE,
        );
    }
}

/// The header: its title's ink, and the colour of each icon button's glyph.
fn check_header(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    reference: Option<&Reference>,
    header: Rect,
) {
    let view = &subject.view;
    if let Some(title) = subject.part(part::MONTH_AND_YEAR) {
        check_ink_box(
            rec,
            view,
            reference,
            "monthAndYear.ink",
            pixels(title),
            (header.x as i64 + 1, header.y as i64 + 1),
        );
    }
    for (name, id) in [
        ("previousMonth", part::PREVIOUS_MONTH),
        ("nextMonth", part::NEXT_MONTH),
        ("close", part::CLOSE),
    ] {
        let Some(button) = subject.part(id) else {
            continue;
        };
        let region = pixels(button);
        let corner = (region.x + 1, region.y + 1);
        // The glyph's colour is the reference PNG's: the manifest records
        // the buttons only as part of the header.
        if let Some(reference) = reference {
            let reference_view = reference.view();
            let read = |view: &fluent_snapshot::View<'_>| {
                let ground = view.pixel(corner.0, corner.1)?;
                ink_in(view, region, ground)
            };
            rec.ink(&format!("{name}.ink"), read(&reference_view), read(view));
        }
    }
}

/// The day the case is about: its cell's range fill and corners, its
/// button's fill, stroke and corners, its number's colour, the first day of
/// the chosen range, and the focus ring.
#[allow(clippy::too_many_arguments)]
fn check_target(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
    range: DateRangeType,
    target: Date,
    state: State,
) {
    let ground = subject.ground;
    let view = &subject.view;
    let Some((cell, record)) = check_cell(rec, subject, expected, "targetDay", cell_id(target))
    else {
        return;
    };
    let model = BoxModel::from_style(&record.style, pixels(cell), ground);
    let cell_fill = check_fill(rec, view, &model, "targetDay.backgroundColor");
    check_radii(rec, view, &model, "targetDay.");

    if let Some((button, record)) = check_part_box(
        rec,
        subject,
        expected,
        "targetButton",
        button_id(target),
        Fit::EXACT.x(Placing::Centred),
    ) {
        let fill = check_part_paint(
            rec,
            subject,
            "targetButton",
            &record.style,
            button,
            cell_fill,
            &Side::ALL,
        );
        // Today's number is on its circle, checked with today's cell.
        if target != TODAY {
            check_part_text_color(rec, subject, "targetButton", &record.style, button, fill);
        }
        check_number_rows(
            rec,
            view,
            reference,
            "targetButton.ink",
            pixels(button),
            (button.x as i64 + 1, button.y as i64 + 12),
        );
    }

    if range != DateRangeType::Day {
        let first = match range {
            DateRangeType::Month => date(2025, 5, 4),
            _ => date(2025, 5, 19),
        };
        if let Some((first, record)) = check_cell(rec, subject, expected, "inRange", cell_id(first))
        {
            let model = BoxModel::from_style(&record.style, pixels(first), ground);
            check_fill(rec, view, &model, "inRange.backgroundColor");
            check_radii(rec, view, &model, "inRange.");
        }
    }

    if state == State::Focus {
        match (
            expected.part_record("targetFocus"),
            subject.part(part::DAY_FOCUS),
        ) {
            (Some(record), Some(found)) => {
                let host = pixels(found);
                // The ring's strokes on each side. Its corners and what is
                // past it are not read: the cells around it paint right up
                // to it, a range's fill and a chosen day's stroke, in the
                // reference as here.
                let ring = PixelRect::new(host.x - 2, host.y - 2, host.width + 4, host.height + 4);
                let model = BoxModel::from_style(&record.style, ring, cell_fill);
                check_strokes(rec, view, &model, cell_fill, "targetFocus.");
            }
            (Some(_), None) => rec.fail("targetFocus", "a focus ring", "none"),
            _ => {}
        }
    }
}

/// Checks the rows a day's number is drawn on against the reference PNG,
/// and not its columns.
///
/// Fluent's day button does not inherit the calendar's font: a `<button>`
/// that sets no `font-family` is drawn in the browser's own, and the
/// reference records `Arial` for it (`targetButton.fontFamily`). The numbers
/// here are in the theme's bundled family, whose glyphs are their own width
/// and shape, so where a number's ink starts and ends across is the font's
/// and not the layout's. Its rows are the layout's: the line and its place
/// in the button.
fn check_number_rows(
    rec: &mut Recorder,
    view: &fluent_snapshot::View<'_>,
    reference: Option<&Reference>,
    property: &str,
    region: PixelRect,
    ground_at: (i64, i64),
) {
    let Some(reference) = reference else {
        rec.png_skipped(property);
        return;
    };
    let read = |view: &fluent_snapshot::View<'_>| {
        let ground = view.pixel(ground_at.0, ground_at.1)?;
        ink_in(view, region, ground)
    };
    let rows = |ink: Option<PixelRect>| {
        ink.map(|ink| PixelRect::new(region.x, ink.y, region.width, ink.height))
    };
    rec.ink(property, rows(read(&reference.view())), rows(read(view)));
}
