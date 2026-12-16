//! List cases: three rows, the middle one in the case's state, with a check
//! box before each where the list has a selection and a button after the
//! middle one where the list is composite.

use fluent_gallery::case::{Case, State};
use fluent_gallery::pages::Page;
use fluent_snapshot::reference::{self, Reference};
use fluent_snapshot::{Capture, Interaction, Rect, Side, Target, ink_peak};
use gpui_fluent_ui::component::list::part;
use gpui_fluent_ui::theme::FluentAppearance;

use crate::checks::{
    BoxModel, CaseResult, Expected, Fit, Placing, Recorder, Subject, TEXT_COLOR_TOLERANCE,
    check_fill, check_ink_box, check_ink_color, check_outside, check_part_box, check_part_paint,
    check_radii, check_strokes, check_strokes_on, css_color, pixels,
};
use crate::suite::{self, Worker};

/// The values the gallery's page gives its rows, which are the ids the rows
/// are observed under, with the manifest's names for them.
const ROWS: [(&str, &str); 3] = [
    ("first", "notes"),
    ("target", "reports"),
    ("last", "archive"),
];
const TARGET: &str = "reports";
/// The id the page gives the button in a composite list's middle row.
const ACTION: &str = "action";

/// The boxes of the parts inside a row, which share their ids with the same
/// parts of the other rows and so are found row by row.
#[derive(Default)]
struct Inner {
    labels: [Option<Rect>; 3],
    checkmark: Option<Rect>,
    indicator: Option<Rect>,
}

impl Inner {
    fn of(capture: &Capture) -> Self {
        Self {
            labels: ROWS.map(|(_, id)| capture.element_within(id, part::LABEL)),
            checkmark: capture.element_within(TARGET, part::CHECKMARK),
            indicator: capture.element_within(TARGET, part::INDICATOR),
        }
    }
}

/// One list case: the specimen with the pointer or the keyboard on its
/// middle row, checked whole.
pub fn case(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
) -> CaseResult {
    let state = case.state();
    let captured = worker.session(
        suite::spec(theme, case).interaction(Interaction::Rest),
        page,
        case,
        |session| {
            match state {
                State::Hover => session.hover(&Target::element(TARGET))?,
                State::Pressed => session.press(&Target::element(TARGET))?,
                // The list is one tab stop, and the keyboard is on its
                // middle row.
                State::Focus => session.tab()?,
                State::Rest | State::Disabled | State::Readonly => {}
            }
            let capture = session.capture()?;
            let inner = Inner::of(&capture);
            Ok((capture, inner))
        },
    );
    let (capture, inner) = match captured {
        Ok((capture, inner)) => (Ok(capture), inner),
        Err(error) => (Err(error), Inner::default()),
    };
    let selected = case.name().contains("/selected/");
    let focused = state == State::Focus;
    suite::checked(case, theme, capture, |rec, subject, expected, reference| {
        check(rec, subject, expected, reference, &inner, selected, focused)
    })
}

/// Checks where a part found inside a row is and how large, as
/// [`check_part_box`] does for a part whose id is the only one of its name.
fn check_box(
    rec: &mut Recorder,
    name: &str,
    record: &reference::Part,
    found: Option<Rect>,
) -> Option<Rect> {
    let Some(found) = found else {
        rec.fail(name, "a part of the control", "no such element observed");
        return None;
    };
    if let Some((x, y)) = record.position {
        rec.px(&format!("{name}.x"), x, found.x);
        rec.px(&format!("{name}.y"), y, found.y);
    }
    rec.px(&format!("{name}.width"), record.size.0, found.width);
    rec.px(&format!("{name}.height"), record.size.1, found.height);
    Some(found)
}

/// Checks one list against the reference's record of it. `selected` is
/// whether the middle row is, and `focused` whether the keyboard is on it.
fn check(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
    inner: &Inner,
    selected: bool,
    focused: bool,
) {
    let view = &subject.view;
    let ground = subject.ground;
    rec.px("width", expected.size.0, subject.width);
    rec.px("height", expected.size.1, subject.height);

    // The rows: each a box with no fill, the focused one outlined, holding a
    // label in the row's colour.
    for ((name, id), label) in ROWS.into_iter().zip(inner.labels) {
        let Some((rect, record)) = check_part_box(rec, subject, expected, name, id, Fit::EXACT)
        else {
            continue;
        };
        let row = pixels(rect);
        let model = BoxModel::from_style(&record.style, row, ground);
        let prefix = format!("{name}.");
        // The focused row's outline is drawn over the edges of the rows
        // beside it, so what those rows paint there cannot be read.
        let outlined = id == TARGET;
        let fill = if outlined || !focused {
            let fill = check_fill(rec, view, &model, &format!("{name}.backgroundColor"));
            // A row's label, or its check box, starts at its left edge, and
            // the rows beside it are at its top and bottom: its right edge
            // is the one with nothing against it.
            check_strokes_on(rec, view, &model, fill, &prefix, &[Side::Right]);
            fill
        } else {
            ground
        };
        if outlined {
            check_radii(rec, view, &model, &prefix);
            // Rows touch, and none has a fill, so past the row's edge is its
            // neighbour's ground, or its own outline.
            check_outside(rec, view, &model, &prefix);
        }

        let Some(label) = label else {
            rec.fail(
                &format!("{name}.label"),
                "a label in the row",
                "no such element observed",
            );
            continue;
        };
        // A button after the label starts where the label's text ends, which
        // GPUI rounds up to a whole pixel: the reference's button is the
        // part of a pixel before it, in the last column of this label's box.
        let mut region = pixels(label);
        if outlined && expected.part_record("action").is_some() {
            region.width -= 1;
        }
        check_ink_color(
            rec,
            view,
            &format!("{name}.color"),
            // The focused row's outline is two pixels wide, over the edges
            // of the labels above and below it; a label's ink is further in.
            region.inset(2),
            fill,
            css_color(&record.style, "color"),
            TEXT_COLOR_TOLERANCE,
        );
        // The end of the row is empty in both images.
        check_ink_box(
            rec,
            view,
            reference,
            &format!("{name}.ink"),
            region,
            (row.right() - 3, row.y + row.height / 2),
        );
    }

    // The middle row's check box, where the list has a selection.
    match expected.part_record("checkmark") {
        Some(record) => {
            check_box(rec, "checkmark", &record, inner.checkmark);
        }
        None if inner.checkmark.is_some() => {
            rec.fail("checkmark", "no check box", "one is drawn");
        }
        None => {}
    }
    if let Some(record) = expected.part_record("indicator")
        && let Some(rect) = check_box(rec, "indicator", &record, inner.indicator)
    {
        let box_rect = pixels(rect);
        let model = BoxModel::from_style(&record.style, box_rect, ground);
        let fill = check_fill(rec, view, &model, "indicator.backgroundColor");
        check_strokes(rec, view, &model, fill, "indicator.");
        check_radii(rec, view, &model, "indicator.");

        // The glyph: a check mark in a selected row's box, and nothing in
        // any other.
        let glyph = box_rect.inset(2);
        if selected {
            check_ink_color(
                rec,
                view,
                "indicator.color",
                glyph,
                fill,
                css_color(&record.style, "color"),
                TEXT_COLOR_TOLERANCE,
            );
            check_ink_box(
                rec,
                view,
                reference,
                "indicator.ink",
                glyph,
                (box_rect.x + box_rect.width / 2, box_rect.y + 2),
            );
        } else {
            let found = ink_peak(view, glyph, fill).is_some();
            rec.text(
                "indicator.glyph",
                "none",
                if found { "ink" } else { "none" },
            );
        }
    }

    // A composite list's button: after the label, which decides where it
    // starts.
    if expected.part_record("action").is_some()
        && let Some((rect, record)) = check_part_box(
            rec,
            subject,
            expected,
            "action",
            ACTION,
            Fit::EXACT.x(Placing::ByText),
        )
    {
        let fill = check_part_paint(
            rec,
            subject,
            "action",
            &record.style,
            rect,
            ground,
            &Side::ALL,
        );
        // Inside the border, and a pixel more: the reference's button is the
        // part of a pixel to the left of this one, and its border with it.
        let region = pixels(rect).inset(3);
        check_ink_color(
            rec,
            view,
            "action.color",
            region,
            fill,
            css_color(&record.style, "color"),
            TEXT_COLOR_TOLERANCE,
        );
        check_ink_box(
            rec,
            view,
            reference,
            "action.ink",
            region,
            (region.x + 1, region.y + 1),
        );
    }
}
