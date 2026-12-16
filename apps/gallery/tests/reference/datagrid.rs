//! The data grid's cases: each is the reference page's grid of three files,
//! with its Reports row under the pointer or its Reports cell under the
//! keyboard when the case says so.
//!
//! A grid's parts repeat: a row can have a selection cell, a File cell and an
//! Owner cell, and the header has the columns' cells too. Each is found by
//! the row it is in, so the boxes are gathered from the capture by their
//! manifest names before the checks run.

use std::collections::HashMap;

use fluent_gallery::case::{Case, State};
use fluent_gallery::pages::Page;
use fluent_gallery::pages::datagrid::{self, FILE, ITEMS, OWNER};
use fluent_snapshot::reference::{self, Reference};
use fluent_snapshot::{Capture, PixelRect, Rect, Side, Spec, Target, View};
use gpui_fluent_ui::component::DataGridSelectionMode;
use gpui_fluent_ui::component::datagrid::part;
use gpui_fluent_ui::theme::FluentAppearance;
use image::Rgba;

use crate::checks::{
    ARC_TOLERANCE, BoxModel, CaseResult, Expected, Fit, Placing, Recorder, Subject,
    check_hairline_color, check_ink_box, check_part_paint, check_part_text_color, check_strokes_on,
    css_color, length, over, pixels, rgb,
};
use crate::suite::{self, Worker};

/// The id a checkbox and a radio observe their indicator under.
const INDICATOR: &str = "indicator";

/// One data grid case.
pub fn case(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
) -> CaseResult {
    let Some(spec) = datagrid::find(case) else {
        return suite::not_captured(case.name(), "the case is none of the page's grids".into());
    };
    let capture = worker.session(
        Spec::new().theme(theme).padding(suite::PADDING),
        page,
        case,
        |session| {
            let reports = Target::element(ITEMS[0].row);
            match spec.state {
                State::Hover => session.hover(&reports)?,
                State::Pressed => session.press(&reports)?,
                State::Focus => {
                    // The keyboard only. Tab lands on the header's first
                    // cell; Down goes to the Reports row in the same column,
                    // and the File cell is the one after the selection cell.
                    session.tab()?;
                    for _ in 0..=spec.reports_row() {
                        session.key("down")?;
                    }
                    if spec.selection.0.mode() == DataGridSelectionMode::Multiselect {
                        session.key("right")?;
                    }
                }
                State::Rest | State::Disabled | State::Readonly => {}
            }
            session.capture()
        },
    );
    let found = capture.as_ref().map(Found::of).unwrap_or_default();
    suite::checked(case, theme, capture, |rec, subject, expected, reference| {
        check(rec, subject, expected, reference, spec, &found);
    })
}

/// The boxes of a capture's parts, by the manifest's names for them, and the
/// glyph of each row by `<row>.media`.
#[derive(Default)]
struct Found(HashMap<String, Rect>);

impl Found {
    fn of(capture: &Capture) -> Self {
        let mut found = HashMap::new();
        let mut put = |name: &str, rect: Option<Rect>| {
            if let Some(rect) = rect {
                found.insert(name.to_string(), rect);
            }
        };
        put("header", capture.element(part::HEADER));
        put("headerSelection", capture.element(part::HEADER_SELECTION));
        put(
            "headerCheckbox",
            capture.element_within(part::HEADER_SELECTION, INDICATOR),
        );
        put("fileHeader", capture.element_within(part::HEADER, FILE));
        put("ownerHeader", capture.element_within(part::HEADER, OWNER));
        // A sort button is in each header cell and in no row's.
        put(
            "sortButton",
            capture.element_within(FILE, part::SORT_BUTTON),
        );
        put("sortIcon", capture.element(part::SORT_ICON));
        put("resizeHandle", capture.element(part::RESIZE_HANDLE));
        put("ring", capture.element(part::FOCUS_RING));
        put("body", capture.element(part::BODY));
        for item in ITEMS {
            let name = item.file;
            put(&format!("{name}Row"), capture.element(item.row));
            put(
                &format!("{name}Selection"),
                capture.element_within(item.row, part::SELECTION),
            );
            put(
                &format!("{name}-file"),
                capture.element_within(item.row, FILE),
            );
            put(
                &format!("{name}-owner"),
                capture.element_within(item.row, OWNER),
            );
            put(
                &format!("{name}.media"),
                capture.element_within(item.row, part::MEDIA),
            );
        }
        put("media", capture.element_within(ITEMS[0].row, part::MEDIA));
        put(
            "rowCheckbox",
            capture.element_within(ITEMS[0].row, INDICATOR),
        );
        Self(found)
    }

    fn get(&self, name: &str) -> Option<Rect> {
        self.0.get(name).copied()
    }
}

/// [`check_part_box`](crate::checks::check_part_box) for a part found by
/// the row it is in: where it is and how large, against `parts.<name>.box`.
fn part_box(
    rec: &mut Recorder,
    expected: &Expected,
    found: &Found,
    name: &str,
    fit: Fit,
) -> Option<(Rect, reference::Part)> {
    let Some(record) = expected.part_record(name) else {
        rec.fail(name, "a part of the case", "not in the manifest");
        return None;
    };
    let Some(rect) = found.get(name) else {
        rec.fail(name, "a part of the grid", "not in the capture");
        return None;
    };
    if let Some((x, y)) = record.position {
        rec.px_placed(&format!("{name}.x"), x, rect.x, fit.x_placing());
        rec.px(&format!("{name}.y"), y, rect.y);
    }
    rec.px(&format!("{name}.width"), record.size.0, rect.width);
    rec.px(&format!("{name}.height"), record.size.1, rect.height);
    Some((rect, record))
}

/// What decides a part's place along x.
trait XPlacing {
    fn x_placing(self) -> Placing;
}

impl XPlacing for Fit {
    fn x_placing(self) -> Placing {
        if self == AFTER_TEXT {
            Placing::ByText
        } else {
            Placing::Exact
        }
    }
}

/// A part laid out by lengths, after a text.
const AFTER_TEXT: Fit = Fit::EXACT.x(Placing::ByText);

/// How far a cell's focus ring reaches past the cell: over the line under
/// its row and a pixel of the row after, and as far into the row before.
const RING_REACH: f32 = 2.;

/// A box without its first and last rows of pixels, where the focus ring of
/// a cell above or below it may be: the text in it is clear of both.
fn unringed(rect: Rect) -> Rect {
    Rect::new(
        rect.x,
        rect.y + RING_REACH,
        rect.width,
        rect.height - RING_REACH * 2.,
    )
}

/// The content box of a cell: its box inside its inline padding.
fn content(rect: Rect, style: &reference::Style) -> Rect {
    let left = length(style, "paddingLeft");
    let right = length(style, "paddingRight");
    Rect::new(
        rect.x + left,
        rect.y,
        rect.width - left - right,
        rect.height,
    )
}

fn check(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
    spec: datagrid::Spec,
    found: &Found,
) {
    let view = &subject.view;
    let canvas = subject.ground;
    let focused = spec.state == State::Focus;
    // An inset ring and the React outline occupy opposite sides of the
    // same boundary. Measure the text and glyphs clear of both, just as
    // for the text colour. The whole ring is checked separately below.
    let inset = found
        .get("ring")
        .zip(found.get(&format!("{}-file", ITEMS[0].file)))
        .is_some_and(|(ring, cell)| ring.width == cell.width);
    let file_ink = |inside| pixels(if inset { unringed(inside) } else { inside });

    rec.px("width", expected.size.0, subject.width);
    rec.px("height", expected.size.1, subject.height);

    // The header and its cells.
    let header = part_box(rec, expected, found, "header", Fit::EXACT);
    if spec.has_selection() {
        part_box(rec, expected, found, "headerSelection", Fit::EXACT);
    } else if found.get("headerSelection").is_some() {
        rec.fail("headerSelection", "no selection column", "present");
    }
    part_box(rec, expected, found, "body", Fit::EXACT);
    let file_header = part_box(rec, expected, found, "fileHeader", Fit::EXACT);
    let owner_header = part_box(rec, expected, found, "ownerHeader", Fit::EXACT);
    if let Some((rect, record)) = part_box(rec, expected, found, "sortButton", Fit::EXACT) {
        check_part_text_color(
            rec,
            subject,
            "sortButton",
            &record.style,
            unringed(rect),
            canvas,
        );
    }
    for (name, cell) in [("fileHeader", &file_header), ("ownerHeader", &owner_header)] {
        let Some((rect, record)) = cell else {
            continue;
        };
        // The title and, in a sorted column, the glyph after it.
        let inside = content(*rect, &record.style);
        check_part_text_color(rec, subject, name, &record.style, unringed(inside), canvas);
        let region = if name == "fileHeader" {
            file_ink(inside)
        } else {
            pixels(inside)
        };
        check_ink_box(
            rec,
            view,
            reference,
            &format!("{name}.ink"),
            region,
            (region.right() - 1, region.y),
        );
    }
    // Without a selection column the grid's middle is the File cell's
    // right edge. Its focus ring reaches into the header and neighbouring
    // rows, so read the header line and row fills midway across Owner.
    let owner_x = owner_header.as_ref().map(|(rect, _)| {
        let cell = pixels(*rect);
        cell.x + cell.width / 2
    });
    // The header's last row of pixels has no line in the smallest tier.
    if let (Some((rect, _)), Some(x)) = (&header, owner_x) {
        let at = (x, pixels(*rect).bottom() - 1);
        match reference {
            Some(reference) => rec.png_color(
                "header.line",
                reference.view().pixel(at.0, at.1),
                view.pixel(at.0, at.1),
                0,
            ),
            None => rec.png_skipped("header.line"),
        }
    }

    // The glyph of the column the rows are sorted by.
    match (expected.part_record("sortIcon"), found.get("sortIcon")) {
        (Some(record), Some(rect)) => {
            part_box(rec, expected, found, "sortIcon", AFTER_TEXT);
            let glyph = pixels(rect);
            check_hairline_color(
                rec,
                view,
                reference,
                "sortIcon.color",
                glyph,
                (glyph.x, glyph.y),
                over(css_color(&record.style, "color"), canvas),
            );
        }
        (None, None) => {}
        (wanted, _) => rec.text(
            "sortIcon",
            if wanted.is_some() {
                "present"
            } else {
                "absent"
            },
            if wanted.is_some() {
                "absent"
            } else {
                "present"
            },
        ),
    }

    // The header's checkbox, in a grid of many selections.
    match (
        expected.part_record("headerCheckbox"),
        found.get("headerCheckbox"),
    ) {
        (Some(record), Some(rect)) => {
            part_box(rec, expected, found, "headerCheckbox", Fit::EXACT);
            check_part_paint(
                rec,
                subject,
                "headerCheckbox",
                &record.style,
                rect,
                canvas,
                &Side::ALL,
            );
        }
        (None, None) => {}
        (wanted, _) => rec.text(
            "headerCheckbox",
            if wanted.is_some() {
                "present"
            } else {
                "absent"
            },
            if wanted.is_some() {
                "absent"
            } else {
                "present"
            },
        ),
    }

    // The rows.
    for item in ITEMS {
        let name = item.file;
        let row_name = format!("{name}Row");
        let Some((row, record)) = part_box(rec, expected, found, &row_name, Fit::EXACT) else {
            continue;
        };
        // The focus ring is around a cell, over the lines above and below
        // it, so with the keyboard in the grid a row's ends alone are read.
        let sides: &[Side] = if focused {
            &[Side::Left, Side::Right]
        } else {
            &Side::ALL
        };
        // A row's corners are not read: they are square, and the line under
        // a selected row can be the canvas's own colour, which a corner
        // reading takes for a rounded one.
        let model = BoxModel::from_style(&record.style, pixels(row), canvas);
        let sample = owner_x.and_then(|x| view.pixel(x, model.rect.y + 1));
        rec.color(
            &format!("{row_name}.backgroundColor"),
            model.fill,
            sample,
            model.fill_tolerance,
        );
        let fill = sample.unwrap_or(model.fill);
        check_strokes_on(rec, view, &model, fill, &format!("{row_name}."), sides);

        // The selection cell, and whatever shows in it: a checkbox, a radio,
        // or in a subtle grid nothing until the row is selected.
        let selection = format!("{name}Selection");
        if !spec.has_selection() {
            if found.get(&selection).is_some() {
                rec.fail(&selection, "no selection column", "present");
            }
        } else if let Some((rect, _)) = part_box(rec, expected, found, &selection, Fit::EXACT) {
            let region = pixels(rect);
            check_ink_box(
                rec,
                view,
                reference,
                &format!("{selection}.ink"),
                region,
                (region.x, region.y),
            );
        }

        // The File cell: a glyph, then the file's name.
        let file = format!("{name}-file");
        if let Some((rect, record)) = part_box(rec, expected, found, &file, Fit::EXACT) {
            let inside = content(rect, &record.style);
            match found.get(&format!("{name}.media")) {
                Some(media) => {
                    rec.px(&format!("{file}.media.x"), inside.x, media.x);
                    let text = Rect::new(
                        media.x + media.width,
                        inside.y,
                        inside.x + inside.width - media.x - media.width,
                        inside.height,
                    );
                    check_part_text_color(rec, subject, &file, &record.style, unringed(text), fill);
                }
                None => rec.fail(
                    &format!("{file}.media"),
                    "the file's glyph",
                    "not in the capture",
                ),
            }
            let region = file_ink(inside);
            check_ink_box(
                rec,
                view,
                reference,
                &format!("{file}.ink"),
                region,
                (region.right() - 1, region.y),
            );
        }

        // The Owner cell: text alone.
        let owner = format!("{name}-owner");
        if let Some((rect, record)) = part_box(rec, expected, found, &owner, Fit::EXACT) {
            let inside = content(rect, &record.style);
            check_part_text_color(rec, subject, &owner, &record.style, unringed(inside), fill);
            let region = pixels(inside);
            check_ink_box(
                rec,
                view,
                reference,
                &format!("{owner}.ink"),
                region,
                (region.right() - 1, region.y),
            );
        }

        if name != ITEMS[0].file {
            continue;
        }

        // The Reports row's parts: its glyph, its checkbox, its focus ring.
        if let Some((rect, record)) = part_box(rec, expected, found, "media", Fit::EXACT) {
            let glyph = pixels(rect);
            check_hairline_color(
                rec,
                view,
                reference,
                "media.color",
                glyph,
                (glyph.x, glyph.y),
                over(css_color(&record.style, "color"), fill),
            );
        }
        if let Some(record) = expected.part_record("rowCheckbox")
            && let Some((rect, _)) = part_box(rec, expected, found, "rowCheckbox", Fit::EXACT)
        {
            check_part_paint(
                rec,
                subject,
                "rowCheckbox",
                &record.style,
                rect,
                fill,
                &Side::ALL,
            );
        }
        if let Some(record) = expected.part_record(&file)
            && let Some(rect) = found.get(&file)
        {
            check_cell_ring(
                rec,
                view,
                reference,
                &file,
                &record.style,
                rect,
                found.get("ring"),
            );
        }
    }

    // The handle between two resizable columns, which shows under the
    // pointer alone.
    match (
        expected.part_record("resizeHandle"),
        found.get("resizeHandle"),
    ) {
        (Some(_), Some(rect)) => {
            part_box(rec, expected, found, "resizeHandle", Fit::EXACT);
            // Its line is down its middle; the columns' titles are either
            // side of it.
            let middle = pixels(rect);
            let line = PixelRect::new(middle.x + middle.width / 2 - 1, middle.y, 3, middle.height);
            check_ink_box(
                rec,
                view,
                reference,
                "resizeHandle.ink",
                line,
                (line.x, line.y),
            );
        }
        (None, None) => {}
        (wanted, _) => rec.text(
            "resizeHandle",
            if wanted.is_some() {
                "present"
            } else {
                "absent"
            },
            if wanted.is_some() {
                "absent"
            } else {
                "present"
            },
        ),
    }
}

/// Checks the focus indicator of a cell: an outline outside its box, or
/// none at all. The indicator's own box is the cell's and the outline's
/// width around it; the outline is read outward through the middle of each
/// side, and what is just past it and its outermost corner pixel — which a
/// square corner fills and a round one leaves — are the reference picture's.
///
/// The shared `check_outside` reads an outline against one ground; a cell's
/// is over its own row at its ends and over its neighbours above and below,
/// and in the high-contrast theme a selected row is the outline's colour.
fn check_cell_ring(
    rec: &mut Recorder,
    view: &View<'_>,
    reference: Option<&Reference>,
    name: &str,
    style: &reference::Style,
    cell: Rect,
    ring: Option<Rect>,
) {
    let color = css_color(style, "outlineColor");
    let width = length(style, "outlineWidth");
    let drawn = style
        .get("outlineStyle")
        .is_some_and(|value| value != "none")
        && color[3] > 0
        && width > 0.;
    let color = Rgba([color[0], color[1], color[2], 255]);
    let property = format!("{name}.outline");
    let describe = |width: i64| {
        if width == 0 {
            "none".to_string()
        } else {
            format!("{width}px {}", rgb(color))
        }
    };
    let wanted = if drawn { width.round() as i64 } else { 0 };
    let Some(ring) = ring else {
        rec.text(&property, describe(wanted), "none");
        return;
    };
    if !drawn {
        rec.text(&property, "none", "a focus indicator");
        return;
    }
    rec.px(&format!("{property}.x"), cell.x - width, ring.x);
    rec.px(&format!("{property}.y"), cell.y - width, ring.y);
    rec.px(
        &format!("{property}.width"),
        cell.width + width * 2.,
        ring.width,
    );
    rec.px(
        &format!("{property}.height"),
        cell.height + width * 2.,
        ring.height,
    );

    let rect = pixels(cell);
    // The pixel `depth` pixels out from the middle of a side of the cell.
    let outside = |side: Side, depth: i64| match side {
        Side::Top => (rect.x + rect.width / 2, rect.y - depth),
        Side::Bottom => (rect.x + rect.width / 2, rect.bottom() - 1 + depth),
        Side::Left => (rect.x - depth, rect.y + rect.height / 2),
        Side::Right => (rect.right() - 1 + depth, rect.y + rect.height / 2),
    };
    // Sample the ring where it is painted, including its colour.
    // Otherwise a cyan neighbouring row can pass for a cyan outline.
    let inset = ring.width == cell.width;
    let sample = |side, depth| {
        let (x, y) = outside(side, if inset { 1 - depth } else { depth });
        view.pixel(x, y)
    };
    let actual_color = sample(Side::Top, 1).unwrap_or(color);
    let mut actual = format!("{wanted}px {}", rgb(actual_color));
    for side in Side::ALL {
        let reach = (1..=wanted)
            .take_while(|depth| sample(side, *depth) == Some(actual_color))
            .count() as i64;
        if reach != wanted {
            actual = format!(
                "{reach}px {} on the {} side",
                rgb(actual_color),
                side.css().to_lowercase()
            );
            break;
        }
    }
    rec.text(&property, describe(wanted), actual);

    let Some(reference) = reference else {
        rec.png_skipped(&format!("{property}.past"));
        rec.png_skipped(&format!("{property}.corner"));
        return;
    };
    let reference = reference.view();
    for side in Side::ALL {
        let (x, y) = outside(side, wanted + 1);
        rec.png_color(
            &format!("{property}.past{}", side.css()),
            reference.pixel(x, y),
            view.pixel(x, y),
            0,
        );
    }
    let corner = (rect.x - wanted, rect.y - wanted);
    rec.png_color(
        &format!("{property}.corner"),
        reference.pixel(corner.0, corner.1),
        view.pixel(corner.0, corner.1),
        ARC_TOLERANCE,
    );
}
