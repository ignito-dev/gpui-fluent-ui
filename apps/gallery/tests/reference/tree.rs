//! Tree cases: the Files branch holding Reports and Archive, then Notes,
//! with the branch or its first item in the case's state.

use fluent_gallery::case::{Case, State};
use fluent_gallery::pages::Page;
use fluent_snapshot::reference::{self, Reference};
use fluent_snapshot::{Capture, Interaction, PixelRect, Rect, Side, Target, View, ink_peak};
use gpui_fluent_ui::component::tree::part;
use gpui_fluent_ui::theme::FluentAppearance;
use image::Rgba;

use crate::checks::{
    BoxModel, CaseResult, Expected, Fit, Placing, Recorder, Subject, TEXT_COLOR_TOLERANCE,
    check_fill, check_hairline_color, check_ink_box, check_ink_color, check_outside,
    check_part_box, check_part_paint, check_radii, check_strokes, css_color, pixels,
};
use crate::suite::{self, Worker};

/// The ids the gallery's page gives its items, which are the ids their rows
/// are observed under.
const FILES: &str = "files";
const REPORTS: &str = "reports";
const ARCHIVE: &str = "archive";
const NOTES: &str = "notes";
/// The boxes of the Files branch and of its items, in a tree that is not
/// virtualized: `part::item("files")` and `part::subtree("files")`.
const FILES_ITEM: &str = "files/item";
const FILES_SUBTREE: &str = "files/subtree";
/// The id the page gives the picture of its persona row.
const AVATAR: &str = "avatar";

/// The rows, with the manifest's name for each row's layout. The branch's
/// and its first item's are recorded apart from the items themselves; the
/// other two are recorded as items alone, which are the same boxes.
const ROWS: [(&str, &str); 4] = [
    ("branchLayout", FILES),
    ("leafLayout", REPORTS),
    ("archive", ARCHIVE),
    ("notes", NOTES),
];

/// The boxes of the parts inside a row, which share their ids with the same
/// parts of the other rows and so are found row by row.
#[derive(Default)]
struct Inner {
    labels: [Option<Rect>; 4],
    icons: [Option<Rect>; 4],
    expand_icon: Option<Rect>,
    selector: Option<Rect>,
    leaf_selector: Option<Rect>,
    branch_indicator: Option<Rect>,
    leaf_indicator: Option<Rect>,
    actions: Option<Rect>,
    description: Option<Rect>,
}

impl Inner {
    fn of(capture: &Capture) -> Self {
        Self {
            labels: ROWS.map(|(_, id)| capture.element_within(id, part::LABEL)),
            icons: ROWS.map(|(_, id)| capture.element_within(id, part::ICON)),
            expand_icon: capture.element_within(FILES, part::EXPAND_ICON),
            selector: capture.element_within(FILES, part::SELECTOR),
            leaf_selector: capture.element_within(REPORTS, part::SELECTOR),
            branch_indicator: capture.element_within(FILES, part::INDICATOR),
            leaf_indicator: capture.element_within(REPORTS, part::INDICATOR),
            actions: capture.element_within(REPORTS, part::ACTIONS),
            description: capture.element_within(REPORTS, part::DESCRIPTION),
        }
    }
}

/// What a case's name says about it.
#[derive(Clone, Copy)]
struct Named {
    /// Whether the tree is the nested form, whose branch has a box around
    /// its row and its items.
    nested: bool,
    /// The row the case's state belongs to.
    target: &'static str,
}

impl Named {
    fn of(name: &str) -> Self {
        let mut segments = name.split('/').skip(1);
        let nested = segments.next() == Some("nested");
        let target = match segments.nth(4) {
            Some("branch" | "mixed") => FILES,
            _ => REPORTS,
        };
        Self { nested, target }
    }
}

/// The ids the gallery's page gives the rows of a story's tree, in the order
/// they are drawn with every branch open. They are the manifest's names for
/// the rows' layouts too, and a slot of a row is that name and the slot's.
const STORY_ROWS: [&str; 9] = [
    "row1", "row2", "row3", "row4", "row5", "row6", "row7", "row8", "row9",
];
/// The row the pointer or the keyboard is on in a story's `hover` and
/// `focus` cases: a branch, item 1-1 of the Actions story.
const STORY_TARGET: &str = "row2";

/// Whether a case is the tree of one of Fluent's stories, which fill the
/// slots of a row: `tree/nested/<story>/<state>`.
fn is_story(name: &str) -> bool {
    matches!(
        name.split('/').nth(2),
        Some("aside" | "icon-before-and-after" | "actions")
    )
}

/// The boxes of what one row of a story's tree holds.
#[derive(Clone, Copy, Default)]
struct StoryRow {
    label: Option<Rect>,
    icon: Option<Rect>,
    icon_after: Option<Rect>,
    aside: Option<Rect>,
    actions: Option<Rect>,
}

impl StoryRow {
    fn of(capture: &Capture, id: &'static str) -> Self {
        Self {
            label: capture.element_within(id, part::LABEL),
            icon: capture.element_within(id, part::ICON),
            icon_after: capture.element_within(id, part::ICON_AFTER),
            aside: capture.element_within(id, part::ASIDE),
            actions: capture.element_within(id, part::ACTIONS),
        }
    }
}

/// One case of a story's tree: the specimen with the pointer or the
/// keyboard on item 1-1, checked row by row.
fn story_case(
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
                State::Hover => session.hover(&Target::element(STORY_TARGET))?,
                // The tree is one tab stop, and the keyboard is on its
                // target row.
                State::Focus => session.tab()?,
                _ => {}
            }
            let capture = session.capture()?;
            let rows = STORY_ROWS.map(|id| StoryRow::of(&capture, id));
            Ok((capture, rows))
        },
    );
    let (capture, rows) = match captured {
        Ok((capture, rows)) => (Ok(capture), rows),
        Err(error) => (Err(error), [StoryRow::default(); 9]),
    };
    let target = (state != State::Rest).then_some(STORY_TARGET);
    suite::checked(case, theme, capture, |rec, subject, expected, reference| {
        check_story(rec, subject, expected, reference, &rows, target)
    })
}

/// Checks the tree of a story against the reference's record of it: every
/// row's box, fill and label, and each slot a row fills.
fn check_story(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
    rows: &[StoryRow; 9],
    target: Option<&str>,
) {
    let view = &subject.view;
    let ground = subject.ground;
    rec.px("width", expected.size.0, subject.width);
    rec.px("height", expected.size.1, subject.height);

    for (id, found) in STORY_ROWS.into_iter().zip(rows) {
        if expected.part_record(id).is_none() {
            // The items of a closed branch have no rows.
            if subject.part(id).is_some() {
                rec.fail(id, "no row", "one is laid out");
            }
            continue;
        }
        let Some((rect, record)) = check_part_box(rec, subject, expected, id, id, Fit::EXACT)
        else {
            continue;
        };
        let row = pixels(rect);
        let model = BoxModel::from_style(&record.style, row, ground);
        let prefix = format!("{id}.");
        let fill = check_fill(rec, view, &model, &format!("{id}.backgroundColor"));
        check_strokes(rec, view, &model, fill, &prefix);
        if target == Some(id) {
            check_radii(rec, view, &model, &prefix);
            check_outside(rec, view, &model, &prefix);
        }
        // The row's start is empty in both images: its indentation, or the
        // edge of the chevron's box.
        let row_fill_at = (row.x + 1, row.y + row.height / 2);

        match found.label {
            Some(label) => {
                let region = pixels(label);
                check_ink_color(
                    rec,
                    view,
                    &format!("{id}.color"),
                    region,
                    fill,
                    css_color(&record.style, "color"),
                    TEXT_COLOR_TOLERANCE,
                );
                check_ink_box(
                    rec,
                    view,
                    reference,
                    &format!("{id}.ink"),
                    region,
                    row_fill_at,
                );
            }
            None => rec.fail(
                &format!("{id}.label"),
                "a label in the row",
                "no such element observed",
            ),
        }

        // The glyphs before and after the label. The one after follows the
        // label, whose width GPUI rounds up.
        for (slot, found, placing) in [
            ("Icon", found.icon, Placing::Exact),
            ("IconAfter", found.icon_after, Placing::ByText),
        ] {
            let name = format!("{id}{slot}");
            if let Some((rect, record)) = check_box_placed(rec, expected, &name, found, placing) {
                check_glyph(
                    rec,
                    view,
                    reference,
                    &name,
                    pixels(rect),
                    corner(rect),
                    Some(css_color(&record.style, "color")),
                );
            }
        }

        // The aside: a 16px glyph, a 16px badge, or both 4px apart, inside
        // 12px of padding. The manifest has the slot and not what is in it,
        // so each is compared with the reference PNG: where its ink is, and
        // its strongest colour.
        let name = format!("{id}Aside");
        if let Some((rect, _)) = check_box(rec, expected, &name, found.aside) {
            let region = pixels(rect);
            if region.height > 0 {
                check_ink_box(
                    rec,
                    view,
                    reference,
                    &format!("{name}.ink"),
                    region,
                    row_fill_at,
                );
                let (padding, edge, gap) = (12, 16, 4);
                let held = (region.width - 2 * padding + gap) / (edge + gap);
                for index in 0..held {
                    let item = PixelRect::new(
                        region.x + padding + index * (edge + gap),
                        region.y,
                        edge,
                        region.height,
                    );
                    let property = format!("{name}.{index}.color");
                    match reference {
                        Some(reference) => {
                            let peak = |view: &View<'_>| {
                                let ground = view.pixel(row_fill_at.0, row_fill_at.1)?;
                                ink_peak(view, item, ground)
                            };
                            rec.png_color(
                                &property,
                                peak(&reference.view()),
                                peak(view),
                                TEXT_COLOR_TOLERANCE,
                            );
                        }
                        None => rec.png_skipped(&property),
                    }
                }
            }
        }

        // The actions, shown on the row the pointer or the keyboard is on
        // and on no other. What is drawn in them is compared with the
        // reference PNG.
        let name = format!("{id}Actions");
        if let Some((rect, _)) = check_box(rec, expected, &name, found.actions) {
            let region = pixels(rect);
            check_ink_box(
                rec,
                view,
                reference,
                &format!("{name}.ink"),
                region,
                (region.x + 1, region.y + 1),
            );
        }
    }
}

/// One tree case: the specimen with the pointer or the keyboard on its
/// target row, checked whole.
pub fn case(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
) -> CaseResult {
    if is_story(case.name()) {
        return story_case(worker, page, case, theme);
    }
    let state = case.state();
    let named = Named::of(case.name());
    let captured = worker.session(
        suite::spec(theme, case).interaction(Interaction::Rest),
        page,
        case,
        |session| {
            match state {
                State::Hover => session.hover(&Target::element(named.target))?,
                State::Pressed => session.press(&Target::element(named.target))?,
                // The tree is one tab stop, and the keyboard is on its
                // target row.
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
    suite::checked(case, theme, capture, |rec, subject, expected, reference| {
        check(rec, subject, expected, reference, &inner, named)
    })
}

/// Checks where a part found inside a row is and how large, as
/// [`check_part_box`] does for a part whose id is the only one of its name.
/// A part the case does not record must not be there.
fn check_box(
    rec: &mut Recorder,
    expected: &Expected,
    name: &str,
    found: Option<Rect>,
) -> Option<(Rect, reference::Part)> {
    check_box_placed(rec, expected, name, found, Placing::Exact)
}

/// [`check_box`], for a part whose place along the row is decided as
/// `placing` says.
fn check_box_placed(
    rec: &mut Recorder,
    expected: &Expected,
    name: &str,
    found: Option<Rect>,
    placing: Placing,
) -> Option<(Rect, reference::Part)> {
    let Some(record) = expected.part_record(name) else {
        if found.is_some() {
            rec.fail(name, "no such part", "one is laid out");
        }
        return None;
    };
    let Some(found) = found else {
        rec.fail(name, "a part of the control", "no such element observed");
        return None;
    };
    if let Some((x, y)) = record.position {
        rec.px_placed(&format!("{name}.x"), x, found.x, placing);
        rec.px(&format!("{name}.y"), y, found.y);
    }
    rec.px(&format!("{name}.width"), record.size.0, found.width);
    rec.px(&format!("{name}.height"), record.size.1, found.height);
    Some((found, record))
}

/// Checks a glyph: where its ink is against the reference PNG, and its
/// colour, read as a hairline's is. `ground_at` is a point of its box that
/// is the row's fill in both images.
fn check_glyph(
    rec: &mut Recorder,
    view: &View<'_>,
    reference: Option<&Reference>,
    name: &str,
    region: PixelRect,
    ground_at: (i64, i64),
    color: Option<Rgba<u8>>,
) {
    check_ink_box(
        rec,
        view,
        reference,
        &format!("{name}.ink"),
        region,
        ground_at,
    );
    if let Some(color) = color {
        check_hairline_color(
            rec,
            view,
            reference,
            &format!("{name}.color"),
            region,
            ground_at,
            color,
        );
    }
}

/// A point of an icon's box that its glyph does not reach: the corner.
fn corner(rect: Rect) -> (i64, i64) {
    let region = pixels(rect);
    (region.x, region.bottom() - 1)
}

/// Checks a check box or a radio button: its box, what it paints, and the
/// mark inside it against the reference PNG.
fn check_indicator(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
    name: &str,
    found: Option<Rect>,
    ground: Rgba<u8>,
) {
    let circle = name == "leafRadio";
    let Some((rect, record)) = check_box(rec, expected, name, found) else {
        return;
    };
    let view = &subject.view;
    let fill = check_part_paint(rec, subject, name, &record.style, rect, ground, &Side::ALL);
    let whole = pixels(rect);
    // A point of the row beside the indicator, in the margin around it.
    let beside = (whole.x - 2, whole.y + whole.height / 2);
    // Where the mark is: a tick or a square inside a check box's stroke and
    // a pixel more, and a dot in the middle of a radio button, further in
    // than its stroke curves.
    let inside = whole.inset(if circle { 4 } else { 2 });
    // The reference has a mark where what is inside is not the row's fill:
    // a tick on a filled box, a square, or a dot.
    let reference_has_mark = reference.map(|reference| {
        let reference = reference.view();
        reference
            .pixel(beside.0, beside.1)
            .is_some_and(|ground| ink_peak(&reference, inside, ground).is_some())
    });
    let Some(marked) = reference_has_mark else {
        // Both checks below depend on the PNG identifying a mark.
        rec.png_skipped(&format!("{name}.color"));
        rec.png_skipped(&format!("{name}.mark"));
        return;
    };
    if !marked {
        let found = ink_peak(view, inside, ground).is_some();
        rec.text(
            &format!("{name}.mark"),
            "none",
            if found { "ink" } else { "none" },
        );
        return;
    }
    check_ink_color(
        rec,
        view,
        &format!("{name}.color"),
        inside,
        fill,
        css_color(&record.style, "color"),
        TEXT_COLOR_TOLERANCE,
    );
    if circle {
        // The dot and the circle around it, against the row.
        check_ink_box(rec, view, reference, &format!("{name}.mark"), whole, beside);
    } else {
        // The tick or the square, against the box's fill.
        check_ink_box(
            rec,
            view,
            reference,
            &format!("{name}.mark"),
            inside,
            (inside.x, inside.y),
        );
    }
}

/// Checks one tree against the reference's record of it.
fn check(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
    inner: &Inner,
    named: Named,
) {
    let view = &subject.view;
    let ground = subject.ground;
    rec.px("width", expected.size.0, subject.width);
    rec.px("height", expected.size.1, subject.height);

    // The items. A nested branch is a box around its row and its items, and
    // its items are in a box of their own; every other item is its row.
    let files = if named.nested { FILES_ITEM } else { FILES };
    check_part_box(rec, subject, expected, "files", files, Fit::EXACT);
    match expected.part_record("subtree") {
        Some(_) => {
            check_part_box(rec, subject, expected, "subtree", FILES_SUBTREE, Fit::EXACT);
        }
        None if subject.part(FILES_SUBTREE).is_some() => {
            rec.fail("subtree", "no box of items", "one is laid out");
        }
        None => {}
    }
    if expected.part_record("reports").is_some() {
        check_part_box(rec, subject, expected, "reports", REPORTS, Fit::EXACT);
    }

    // The rows: each a box in the row's fill, the focused one outlined,
    // holding a label in the row's colour.
    let mut fills = [ground; 4];
    for (index, (name, id)) in ROWS.into_iter().enumerate() {
        if expected.part_record(name).is_none() {
            // The items of a closed branch have no rows.
            if subject.part(id).is_some() {
                rec.fail(name, "no row", "one is laid out");
            }
            continue;
        }
        let Some((rect, record)) = check_part_box(rec, subject, expected, name, id, Fit::EXACT)
        else {
            continue;
        };
        let row = pixels(rect);
        let model = BoxModel::from_style(&record.style, row, ground);
        let prefix = format!("{name}.");
        let fill = check_fill(rec, view, &model, &format!("{name}.backgroundColor"));
        fills[index] = fill;
        check_strokes(rec, view, &model, fill, &prefix);
        if id == named.target {
            check_radii(rec, view, &model, &prefix);
            // Rows are apart, and past a row's edge is the ground, or the
            // row's own outline.
            check_outside(rec, view, &model, &prefix);
        }

        let Some(label) = inner.labels[index] else {
            rec.fail(
                &format!("{name}.label"),
                "a label in the row",
                "no such element observed",
            );
            continue;
        };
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
        // The row's start is empty in both images: it is the row's
        // indentation, or the edge of the chevron's box.
        check_ink_box(
            rec,
            view,
            reference,
            &format!("{name}.ink"),
            region,
            (row.x + 1, row.y + row.height / 2),
        );

        // The glyph before the label. The manifest records the first row's
        // alone; the others are compared with the reference PNG.
        match inner.icons[index] {
            Some(icon) if id != FILES => {
                check_glyph(
                    rec,
                    view,
                    reference,
                    &format!("{name}.icon"),
                    pixels(icon),
                    corner(icon),
                    None,
                );
            }
            _ => {}
        }
    }
    let [branch_fill, leaf_fill, ..] = fills;

    // The branch's chevron and the folder after it.
    if let Some((rect, record)) = check_box(rec, expected, "expandIcon", inner.expand_icon) {
        // The chevron is 12px in the middle of a box 24px wide and 20px
        // tall. The box starts at the row's edge, and in a 24px row reaches
        // the corners the focus outline rounds, so the chevron is read in
        // the box less 2px all round, against the fill beside it.
        let region = pixels(rect).inset(2);
        check_glyph(
            rec,
            view,
            reference,
            "expandIcon",
            region,
            (region.x, region.y + region.height / 2),
            Some(css_color(&record.style, "color")),
        );
    }
    if let Some((rect, record)) = check_box(rec, expected, "icon", inner.icons[0]) {
        check_glyph(
            rec,
            view,
            reference,
            "icon",
            pixels(rect),
            corner(rect),
            Some(css_color(&record.style, "color")),
        );
    }

    // The check boxes or radio buttons of the branch and of its first item.
    check_box(rec, expected, "selector", inner.selector);
    check_box(rec, expected, "leafSelector", inner.leaf_selector);
    let checkbox = expected.part_record("leafCheckbox").is_some();
    let radio = expected.part_record("leafRadio").is_some();
    if checkbox {
        check_indicator(
            rec,
            subject,
            expected,
            reference,
            "branchCheckbox",
            inner.branch_indicator,
            branch_fill,
        );
        check_indicator(
            rec,
            subject,
            expected,
            reference,
            "leafCheckbox",
            inner.leaf_indicator,
            leaf_fill,
        );
    } else if radio {
        check_indicator(
            rec,
            subject,
            expected,
            reference,
            "leafRadio",
            inner.leaf_indicator,
            leaf_fill,
        );
    } else if inner.leaf_indicator.is_some() || inner.branch_indicator.is_some() {
        rec.fail("selector", "no check box or radio button", "one is drawn");
    }

    // The first item's actions, shown while the pointer or the keyboard is
    // on its row. What is drawn in them is compared with the reference PNG.
    if let Some((rect, _)) = check_box(rec, expected, "actions", inner.actions) {
        let region = pixels(rect);
        check_ink_box(
            rec,
            view,
            reference,
            "actions.ink",
            region,
            (region.x + 1, region.y + 1),
        );
    }

    // A persona row: the picture, and the second line.
    if expected.part_record("avatar").is_some() {
        check_part_box(rec, subject, expected, "avatar", AVATAR, Fit::EXACT);
    }
    if let Some((rect, record)) = check_box(rec, expected, "description", inner.description) {
        let region = pixels(rect);
        check_ink_color(
            rec,
            view,
            "description.color",
            region,
            leaf_fill,
            css_color(&record.style, "color"),
            TEXT_COLOR_TOLERANCE,
        );
        check_ink_box(
            rec,
            view,
            reference,
            "description.ink",
            region,
            (region.right() - 2, region.bottom() - 2),
        );
    }
}
