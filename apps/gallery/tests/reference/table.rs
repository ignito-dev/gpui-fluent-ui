//! The table's cases: each is the reference page's table of three files,
//! with a row or the File header under the pointer, or the keyboard on the
//! first row's Edit button or the File header's button, when the case says
//! so.
//!
//! A table's parts repeat: every row has its four cells, and a cell layout
//! its media and text. Each is found by the path of ids it is under, so the
//! boxes are gathered from the capture by their manifest names before the
//! checks run.
//!
//! # Collapsed borders
//!
//! Fluent's table is a `<table>` with `border-collapse: collapse`. A line
//! under a row is then shared by the row and the one after it, and the
//! browser reports each box as reaching to the middle of the lines on its
//! edges (CSS 2.1, 17.6.2): with a 1px line the header is 32.5px tall and
//! the first row starts at 32.5. What is painted is on whole pixels: the
//! line under the header is the pixel row from 32 to 33, and the first row
//! fills 33 to 77 with its line from 77 to 78. That is the box model the
//! `noNativeElements` story reports, and the one this component lays out:
//! a row's line inside its own box, at its bottom, and its cells above the
//! line. [`painted`] turns a collapsed box into that one, exactly; nothing
//! is tolerated.

use fluent_gallery::case::{Case, State};
use fluent_gallery::pages::Page;
use fluent_gallery::pages::table::{
    self, AUTHOR, EDIT, FILE, ITEMS, MORE, Target as On, UPDATE, UPDATED,
};
use fluent_snapshot::reference::{self, Reference};
use fluent_snapshot::{Capture, Rect, Side, Spec, Target, View};
use gpui_fluent_ui::ElementId;
use gpui_fluent_ui::component::TableSize;
use gpui_fluent_ui::component::table::part;
use gpui_fluent_ui::theme::FluentAppearance;
use image::Rgba;
use std::collections::HashMap;

use crate::checks::{
    ARC_TOLERANCE, BoxModel, CaseResult, Expected, Fit, Placing, Recorder, Subject, check_fill,
    check_hairline_color, check_ink_box, check_ink_weight, check_part_paint, check_part_text_color,
    check_strokes_on, css_color, distance, length, over, pixels, rgb,
};
use crate::suite::{self, Worker};

/// The id a checkbox and a radio observe their indicator under.
const INDICATOR: &str = "indicator";
/// The id an avatar is given in the page's rows.
const AVATAR: &str = "avatar";

/// The columns: the manifest's name for each, and its element id.
const COLUMNS: [(&str, &str); 4] = [
    ("file", FILE),
    ("author", AUTHOR),
    ("updated", UPDATED),
    ("update", UPDATE),
];

/// One table case.
pub fn case(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
) -> CaseResult {
    let Some(spec) = table::find(case) else {
        return suite::not_captured(case.name(), "the case is none of the page's tables".into());
    };
    let capture = worker.session(
        // Room for the widest fixture, with its selection column.
        Spec::new()
            .theme(theme)
            .padding(suite::PADDING)
            .viewport(800., 480.),
        page,
        case,
        |session| {
            let target = match spec.target {
                On::Row(key) => {
                    let item = ITEMS.iter().find(|item| item.key == key).expect("an item");
                    Target::element(item.row)
                }
                On::Header => Target::within(part::HEADER, FILE),
                On::Action => Target::element(EDIT),
            };
            match spec.state {
                State::Hover => session.hover(&target)?,
                State::Pressed => session.press(&target)?,
                // The keyboard only: the first tab stop is the File header's
                // button in a sortable table, and otherwise the first row's
                // Edit button.
                State::Focus => session.tab()?,
                State::Rest | State::Disabled | State::Readonly => {}
            }
            session.capture()
        },
    );
    let found = capture.as_ref().map(Found::of).unwrap_or_default();
    suite::checked(case, theme, capture, |rec, subject, expected, reference| {
        check(rec, subject, expected, reference, &spec, &found, theme);
    })
}

/// The box of the one observed element under every id of `path`, in order.
fn under(capture: &Capture, path: &[ElementId]) -> Option<Rect> {
    let (id, scopes) = path.split_last()?;
    let mut found = capture.elements.iter().filter(|observed| {
        let Some((last, ancestors)) = observed.path.split_last() else {
            return false;
        };
        let mut rest = ancestors.iter();
        last == id
            && scopes
                .iter()
                .all(|scope| rest.any(|ancestor| ancestor == scope))
    });
    let first = found.next()?;
    found.next().is_none().then_some(first.rect)
}

fn id(id: &'static str) -> ElementId {
    ElementId::from(id)
}

/// The boxes of a capture's parts, by the manifest's names for them.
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
        let header = id(part::HEADER);
        put("header", capture.element(part::HEADER));
        put("headerRow", capture.element(part::HEADER_ROW));
        put("headerSelection", capture.element(part::HEADER_SELECTION));
        put(
            "headerCheckbox",
            capture.element_within(part::HEADER_SELECTION, INDICATOR),
        );
        for (name, column) in COLUMNS {
            put(
                &format!("{name}Header"),
                under(capture, &[header.clone(), id(column)]),
            );
        }
        put(
            "sortButton",
            under(capture, &[header.clone(), id(FILE), id(part::SORT_BUTTON)]),
        );
        put("sortIcon", capture.element(part::SORT_ICON));
        put("ring", capture.element(part::FOCUS_RING));
        put("body", capture.element(part::BODY));
        for item in ITEMS {
            let (key, row) = (item.key, id(item.row));
            put(&format!("{key}Row"), capture.element(item.row));
            put(
                &format!("{key}Selection"),
                under(capture, &[row.clone(), id(part::SELECTION)]),
            );
            for (name, column) in COLUMNS {
                put(
                    &format!("{key}-{name}"),
                    under(capture, &[row.clone(), id(column)]),
                );
                // What each cell's layout holds, by `<key>-<column>.<part>`.
                for (part_name, part_id) in [
                    ("layout", part::LAYOUT),
                    ("media", part::MEDIA),
                    ("content", part::CONTENT),
                    ("main", part::MAIN),
                    ("description", part::DESCRIPTION),
                    ("actions", part::ACTIONS),
                ] {
                    put(
                        &format!("{key}-{name}.{part_name}"),
                        under(capture, &[row.clone(), id(column), id(part_id)]),
                    );
                }
            }
            put(
                &format!("{key}.indicator"),
                under(capture, &[row.clone(), id(part::SELECTION), id(INDICATOR)]),
            );
            put(
                &format!("{key}.avatar"),
                under(capture, &[row.clone(), id(AUTHOR), id(AVATAR)]),
            );
        }
        // The manifest's names for the parts it measured in one row.
        put("edit", capture.element(EDIT));
        put("more", capture.element(MORE));
        let mut aliases: Vec<(String, String)> = [
            "layout",
            "media",
            "content",
            "main",
            "description",
            "actions",
        ]
        .into_iter()
        .map(|part_name| (part_name.to_string(), format!("budget-file.{part_name}")))
        .collect();
        for (manifest, from) in [
            ("avatar", "budget.avatar"),
            ("authorMain", "budget-author.main"),
            ("updateMedia", "survey-update.media"),
            ("updateMain", "survey-update.main"),
            ("rowCheckbox", "budget.indicator"),
            ("rowRadio", "budget.indicator"),
            ("otherCheckbox", "launch.indicator"),
            ("otherRadio", "launch.indicator"),
        ] {
            aliases.push((manifest.to_string(), from.to_string()));
        }
        for (manifest, from) in aliases {
            if let Some(rect) = found.get(&from).copied() {
                found.insert(manifest, rect);
            }
        }
        Self(found)
    }

    fn get(&self, name: &str) -> Option<Rect> {
        self.0.get(name).copied()
    }
}

/// What a box is in the table, which says how a collapsed border moves it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Level {
    /// The header, the body, a row: its line is inside it, at its bottom.
    Row,
    /// A cell: above its row's line.
    Cell,
    /// Anything inside a cell, which collapsing does not move.
    Inside,
}

/// A box as the manifest records it, turned into the box that is painted:
/// see the module's notes. `line` is the width of the line under each row
/// in a collapsed table, and zero in a table with no lines or one of plain
/// boxes.
fn painted(rect: Rect, level: Level, line: f32) -> Rect {
    if line == 0. || level == Level::Inside {
        return rect;
    }
    // A box at the table's top has no line above it to share.
    let shared_above = if rect.y == 0. { 0. } else { line / 2. };
    let below = line / 2.;
    match level {
        Level::Row => Rect::new(
            rect.x,
            rect.y + shared_above,
            rect.width,
            rect.height - shared_above + below,
        ),
        Level::Cell => Rect::new(
            rect.x,
            rect.y + shared_above,
            rect.width,
            rect.height - shared_above - below,
        ),
        Level::Inside => rect,
    }
}

/// The level of a part, by its manifest name.
fn level(name: &str) -> Level {
    if matches!(name, "header" | "headerRow" | "body") || name.ends_with("Row") {
        Level::Row
    } else if name.ends_with("Header")
        || name.ends_with("Selection")
        || COLUMNS
            .iter()
            .any(|(column, _)| name.ends_with(&format!("-{column}")))
    {
        Level::Cell
    } else {
        Level::Inside
    }
}

/// Where a part is and how large, against `parts.<name>.box` made painted.
fn part_box(
    rec: &mut Recorder,
    expected: &Expected,
    found: &Found,
    name: &str,
    fit: Fit,
    line: f32,
) -> Option<(Rect, reference::Part)> {
    let Some(record) = expected.part_record(name) else {
        rec.fail(name, "a part of the case", "not in the manifest");
        return None;
    };
    let Some(rect) = found.get(name) else {
        rec.fail(name, "a part of the table", "not in the capture");
        return None;
    };
    let (x, y) = record.position.unwrap_or((rect.x, rect.y));
    let wanted = painted(
        Rect::new(x, y, record.size.0, record.size.1),
        level(name),
        line,
    );
    if record.position.is_some() {
        rec.px_placed(&format!("{name}.x"), wanted.x, rect.x, fit.x_placing());
        rec.px(&format!("{name}.y"), wanted.y, rect.y);
    }
    if fit == Fit::TEXT || fit == AFTER_TEXT_SIZED {
        rec.px_text(&format!("{name}.width"), wanted.width, rect.width);
    } else {
        rec.px(&format!("{name}.width"), wanted.width, rect.width);
    }
    rec.px(&format!("{name}.height"), wanted.height, rect.height);
    Some((rect, record))
}

/// What decides a part's place along x.
trait XPlacing {
    fn x_placing(self) -> Placing;
}

impl XPlacing for Fit {
    fn x_placing(self) -> Placing {
        if self == AFTER_TEXT || self == AFTER_TEXT_SIZED {
            Placing::ByText
        } else {
            Placing::Exact
        }
    }
}

/// A part laid out by lengths, after a text: the sort glyph.
const AFTER_TEXT: Fit = Fit::EXACT.x(Placing::ByText);
/// A part as wide as its text, after a text.
const AFTER_TEXT_SIZED: Fit = Fit::TEXT.x(Placing::ByText);

/// How far the header's focus outline reaches into the row under it.
const RING_REACH: f32 = 2.;

/// A box without its first and last rows of pixels, where a focus outline
/// over its edge may be: the text in it is clear of both.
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

/// The part of a text's box left of a cell's actions, which are drawn over
/// the cell's end and over the text when it reaches there.
fn before_actions(text: Rect, actions: Option<Rect>) -> Rect {
    match actions {
        Some(actions) if actions.x < text.x + text.width => {
            Rect::new(text.x, text.y, (actions.x - text.x).max(0.), text.height)
        }
        _ => text,
    }
}

/// Checks the text and glyph ink of a region against the reference's.
fn ink(rec: &mut Recorder, view: &View<'_>, reference: Option<&Reference>, name: &str, rect: Rect) {
    let region = pixels(unringed(rect));
    check_ink_box(
        rec,
        view,
        reference,
        &format!("{name}.ink"),
        region,
        (region.right() - 1, region.y),
    );
}

fn check(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
    spec: &table::Spec,
    found: &Found,
    theme: FluentAppearance,
) {
    let view = &subject.view;
    let canvas = subject.ground;
    // A `<table>` of rows with lines collapses them; the plain boxes of
    // `noNativeElements` do not.
    let native = !expected.name().ends_with("/non-native/rest");
    let line = if native && spec.size != TableSize::ExtraSmall {
        1.
    } else {
        0.
    };

    rec.px("width", expected.size.0, subject.width);
    rec.px("height", expected.size.1, subject.height);

    // The header and its cells.
    for name in ["header", "headerRow", "body"] {
        part_box(rec, expected, found, name, Fit::EXACT, line);
    }
    if let Some(rect) = found.get("headerRow") {
        // The line under the header, or in the smallest tier its absence:
        // the header's last row of pixels, where no cell paints.
        let at = (rect.width as i64 * 3 / 4, (rect.y + rect.height) as i64 - 1);
        match reference {
            Some(reference) => rec.png_color(
                "headerRow.line",
                reference.view().pixel(at.0, at.1),
                view.pixel(at.0, at.1),
                0,
            ),
            None => rec.png_skipped("headerRow.line"),
        }
    }
    for (column, _) in COLUMNS {
        let name = format!("{column}Header");
        let Some((rect, record)) = part_box(rec, expected, found, &name, Fit::EXACT, line) else {
            continue;
        };
        // Its fill: the pointer's tint on a sortable header.
        let model = BoxModel::from_style(&record.style, pixels(unringed(rect)), canvas);
        let fill = check_fill(rec, view, &model, &format!("{name}.backgroundColor"));
        // The title and, in a sorted column, the glyph after it.
        let inside = content(rect, &record.style);
        check_part_text_color(rec, subject, &name, &record.style, unringed(inside), fill);
        ink(rec, view, reference, &name, inside);
        if column == "file" {
            check_header_ring(
                rec,
                view,
                reference,
                &record.style,
                // Fluent outlines the cell's box, which the collapsed line
                // under it is half in: it paints round the line's pixel row.
                painted_as(expected, &name, Level::Row, line),
                found.get("ring"),
            );
        }
    }
    part_box(rec, expected, found, "sortButton", Fit::EXACT, line);
    match (expected.part_record("sortIcon"), found.get("sortIcon")) {
        (Some(record), Some(rect)) => {
            part_box(rec, expected, found, "sortIcon", AFTER_TEXT, line);
            let header_fill = found
                .get("fileHeader")
                .and_then(|header| view.pixel(header.x as i64 + 4, header.y as i64 + 4))
                .unwrap_or(canvas);
            let glyph = pixels(rect);
            check_hairline_color(
                rec,
                view,
                reference,
                "sortIcon.color",
                glyph,
                (glyph.x, glyph.y),
                over(css_color(&record.style, "color"), header_fill),
            );
        }
        (None, None) => {}
        (wanted, _) => presence(rec, "sortIcon", wanted.is_some()),
    }

    // The header's selection cell, and its checkbox.
    if expected.part_record("headerSelection").is_some() {
        part_box(rec, expected, found, "headerSelection", Fit::EXACT, line);
    }
    match (
        expected.part_record("headerCheckbox"),
        found.get("headerCheckbox"),
    ) {
        (Some(record), Some(rect)) => {
            part_box(rec, expected, found, "headerCheckbox", Fit::EXACT, line);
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
        (wanted, _) => presence(rec, "headerCheckbox", wanted.is_some()),
    }

    // The rows.
    for item in ITEMS {
        let key = item.key;
        let row_name = format!("{key}Row");
        let Some((row, record)) = part_box(rec, expected, found, &row_name, Fit::EXACT, line)
        else {
            continue;
        };
        // A row's corners are not read: they are square, and the line under
        // a selected row can be the canvas's own colour, which a corner
        // reading takes for a rounded one.
        let model = BoxModel::from_style(&record.style, pixels(row), canvas);
        let fill = check_fill(rec, view, &model, &format!("{row_name}.backgroundColor"));
        check_strokes_on(rec, view, &model, fill, &format!("{row_name}."), &Side::ALL);

        // The selection cell, and whatever shows in it.
        let selection = format!("{key}Selection");
        if expected.part_record(&selection).is_some()
            && let Some((rect, _)) = part_box(rec, expected, found, &selection, Fit::EXACT, line)
        {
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

        for (column, _) in COLUMNS {
            let cell = format!("{key}-{column}");
            let Some((rect, record)) = part_box(rec, expected, found, &cell, Fit::EXACT, line)
            else {
                continue;
            };
            let inside = content(rect, &record.style);
            // The text, after a glyph or an avatar when there is one.
            let text = match found.get(&format!("{cell}.content")) {
                Some(text) => text,
                None => inside,
            };
            let text = before_actions(text, found.get(&format!("{cell}.actions")));
            check_part_text_color(rec, subject, &cell, &record.style, unringed(text), fill);
            ink(rec, view, reference, &cell, inside);
        }
    }

    // The parts of the first row's File cell, which the manifest measured.
    let fill = found
        .get("budgetRow")
        .and_then(|row| view.pixel(row.x as i64 + row.width as i64 - 2, row.y as i64 + 3))
        .unwrap_or(canvas);
    part_box(rec, expected, found, "layout", Fit::EXACT, line);
    if let Some((rect, record)) = part_box(rec, expected, found, "media", Fit::EXACT, line) {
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
    part_box(rec, expected, found, "content", AFTER_TEXT_SIZED, line);
    part_box(rec, expected, found, "main", AFTER_TEXT_SIZED, line);
    match (
        expected.part_record("description"),
        found.get("description"),
    ) {
        (Some(_), Some(_)) => {
            if let Some((rect, record)) =
                part_box(rec, expected, found, "description", AFTER_TEXT_SIZED, line)
            {
                let rect = before_actions(rect, found.get("actions"));
                check_part_text_color(rec, subject, "description", &record.style, rect, fill);
            }
        }
        (None, None) => {}
        (wanted, _) => presence(rec, "description", wanted.is_some()),
    }
    match (expected.part_record("actions"), found.get("actions")) {
        (Some(_), Some(rect)) => {
            part_box(rec, expected, found, "actions", Fit::EXACT, line);
            if let Some((edit, _)) = part_box(rec, expected, found, "edit", Fit::EXACT, line)
                && spec.target == On::Action
                && spec.state == State::Hover
            {
                let glyph = pixels(Rect::new(edit.x + 6., edit.y + 6., 20., 20.));
                check_ink_weight(
                    rec,
                    view,
                    reference,
                    "edit.icon.weight",
                    glyph,
                    (glyph.x, glyph.y),
                );
            }
            part_box(rec, expected, found, "more", Fit::EXACT, line);
            // Shown or not: the glyphs' ink over the text under them.
            let region = pixels(rect);
            check_ink_box(
                rec,
                view,
                reference,
                "actions.ink",
                region,
                (region.right() - 1, region.y),
            );
        }
        (None, None) => {}
        (wanted, _) => presence(rec, "actions", wanted.is_some()),
    }

    // The second column's avatar, and the wrapped text of the last row.
    part_box(rec, expected, found, "avatar", Fit::EXACT, line);
    part_box(rec, expected, found, "authorMain", AFTER_TEXT_SIZED, line);
    part_box(rec, expected, found, "updateMedia", Fit::EXACT, line);
    part_box(rec, expected, found, "updateMain", AFTER_TEXT_SIZED, line);

    // The selection controls of the first two rows.
    for name in ["rowCheckbox", "rowRadio", "otherCheckbox", "otherRadio"] {
        let Some(record) = expected.part_record(name) else {
            continue;
        };
        let Some((rect, _)) = part_box(rec, expected, found, name, Fit::EXACT, line) else {
            continue;
        };
        let key = if name.starts_with("row") {
            "budget"
        } else {
            "launch"
        };
        let row = format!("{key}Row");
        let ground = found
            .get(&row)
            .and_then(|row| view.pixel(row.x as i64 + row.width as i64 - 2, row.y as i64 + 3))
            .unwrap_or(canvas);
        // A subtle control that is not shown paints nothing to read. Fluent
        // hides the selection cell, not the control in it.
        let hidden = |record: Option<reference::Part>| {
            record.is_some_and(|record| record.style.get("opacity").is_some_and(|o| o == "0"))
        };
        let shown = !hidden(Some(record.clone()))
            && !hidden(expected.part_record(&format!("{key}Selection")));
        if shown {
            let model = BoxModel::from_style(&record.style, pixels(rect), ground);
            let prefix = format!("{name}.");
            // Compare the strokes with React, but measure fill and
            // curvature against the actual edge. A dark edge on Highlight
            // fitted as white reads as a rounded-away corner, and sampling
            // through an invisible React edge reads the stroke as fill.
            let mut painted = model.clone();
            if theme.is_high_contrast()
                && let Some(edge) = view.pixel(model.rect.x + model.rect.width / 2, model.rect.y)
                && edge != model.fill
            {
                for side in &mut painted.strokes {
                    *side = vec![(length(&record.style, "borderTopWidth").round() as i64, edge)];
                }
            }
            let fill = check_fill(rec, view, &painted, &format!("{name}.backgroundColor"));
            check_strokes_on(rec, view, &model, fill, &prefix, &Side::ALL);
            crate::checks::check_radii(rec, view, &painted, &prefix);
        }
    }
}

/// The painted box of a part the manifest has, as a box of `level`, or a
/// zero box.
fn painted_as(expected: &Expected, name: &str, level: Level, line: f32) -> Rect {
    expected
        .part_record(name)
        .and_then(|record| {
            let (x, y) = record.position?;
            Some(painted(
                Rect::new(x, y, record.size.0, record.size.1),
                level,
                line,
            ))
        })
        .unwrap_or(Rect::new(0., 0., 0., 0.))
}

fn presence(rec: &mut Recorder, name: &str, wanted: bool) {
    let say = |present: bool| if present { "present" } else { "absent" };
    rec.text(name, say(wanted), say(!wanted));
}

/// Checks the focus outline of the File header: an outline outside its box,
/// or none at all. The outline's own box is the cell's and the outline's
/// width around it; it is read outward through the middle of each side, and
/// what is just past it and its outermost corner pixel, which a square
/// corner fills and a round one leaves, are the reference picture's.
fn check_header_ring(
    rec: &mut Recorder,
    view: &View<'_>,
    reference: Option<&Reference>,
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
    let property = "fileHeader.outline";
    let describe = |width: i64| {
        if width == 0 {
            "none".to_string()
        } else {
            format!("{width}px {}", rgb(color))
        }
    };
    let wanted = if drawn { width.round() as i64 } else { 0 };
    let Some(ring) = ring else {
        rec.text(property, describe(wanted), "none");
        return;
    };
    if !drawn {
        rec.text(property, "none", "a focus outline");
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
    let mut actual = describe(wanted);
    for side in Side::ALL {
        let reach = (1..=wanted)
            .take_while(|depth| {
                let (x, y) = outside(side, *depth);
                view.pixel(x, y)
                    .is_some_and(|found| distance(found, color) == 0)
            })
            .count() as i64;
        if reach != wanted {
            actual = format!(
                "{} on the {} side",
                describe(reach),
                side.css().to_lowercase()
            );
            break;
        }
    }
    rec.text(property, describe(wanted), actual);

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
