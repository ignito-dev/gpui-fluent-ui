//! Nav cases: one nav with a section header, an item, a divider and a
//! category holding two sub-items, with one of its rows in the case's state;
//! and the drawer's other parts, a header with the hamburger, an app item, a
//! footer and rows with buttons, with one of them in the case's state.

use fluent_gallery::case::{Case, State};
use fluent_gallery::pages::Page;
use fluent_snapshot::reference::{self, Reference, Style};
use fluent_snapshot::{Capture, Corner, Interaction, Rect, Side, Target, View};
use gpui_fluent_ui::component::button::part as button_part;
use gpui_fluent_ui::component::nav::part;
use gpui_fluent_ui::theme::FluentAppearance;
use image::Rgba;

use crate::checks::{
    BoxModel, CaseResult, Expected, Fit, Placing, Recorder, Subject, TEXT_COLOR_TOLERANCE,
    check_fill, check_hairline_color, check_ink_box, check_ink_color, check_ink_weight,
    check_outside, check_part_box, check_radii, check_radii_on, check_strokes, check_strokes_on,
    css_color, ink_in, length, pixels,
};
use crate::suite::{self, Worker};

/// The values the gallery's page gives the rows of its specimen, which are
/// the ids the rows are observed under.
const HOME: &str = "home";
const FILES: &str = "files";
const REPORTS: &str = "reports";

/// Which row of the specimen a case's state belongs to.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Row {
    Item,
    Category,
    Subitem,
}

impl Row {
    fn of(name: &str) -> Self {
        let scenario = name.split('/').nth(2).unwrap_or_default();
        if scenario.starts_with("category") {
            Self::Category
        } else if scenario.starts_with("subitem") {
            Self::Subitem
        } else {
            Self::Item
        }
    }

    /// The row, as something to aim the pointer at.
    fn target(self) -> Target {
        match self {
            Self::Item => Target::element(HOME),
            Self::Category => Target::element(part::CATEGORY_ITEM),
            Self::Subitem => Target::element(REPORTS),
        }
    }

    /// How many presses of Tab reach the row: the item is the nav's first
    /// tab stop, the category its second, and the first sub-item its third.
    fn tab_stops(self) -> usize {
        match self {
            Self::Item => 1,
            Self::Category => 2,
            Self::Subitem => 3,
        }
    }
}

/// The boxes of the parts that are inside a row, which share their ids with
/// the same parts of the other rows and so are found row by row.
#[derive(Default)]
struct Inner {
    item_icon: Option<Rect>,
    item_label: Option<Rect>,
    item_indicator: Option<Rect>,
    category: Option<Rect>,
    category_icon: Option<Rect>,
    category_label: Option<Rect>,
    category_indicator: Option<Rect>,
    expand_icon: Option<Rect>,
    subitem_label: Option<Rect>,
    subitem_indicator: Option<Rect>,
}

impl Inner {
    fn of(capture: &Capture) -> Self {
        let within = |scope: &'static str, id: &'static str| capture.element_within(scope, id);
        Self {
            item_icon: within(HOME, part::ICON),
            item_label: within(HOME, part::LABEL),
            item_indicator: within(HOME, part::INDICATOR),
            category: within(FILES, part::CATEGORY_ITEM),
            category_icon: within(part::CATEGORY_ITEM, part::ICON),
            category_label: within(part::CATEGORY_ITEM, part::LABEL),
            category_indicator: within(part::CATEGORY_ITEM, part::INDICATOR),
            expand_icon: within(part::CATEGORY_ITEM, part::EXPAND_ICON),
            subitem_label: within(REPORTS, part::LABEL),
            subitem_indicator: within(REPORTS, part::INDICATOR),
        }
    }
}

/// One nav case: the specimen with the pointer or the keyboard focus on the
/// row its name gives, checked whole.
pub fn case(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
) -> CaseResult {
    if let Some(scenario) = DrawerScenario::of(case.name()) {
        return drawer_case(worker, page, case, theme, scenario);
    }
    let row = Row::of(case.name());
    let state = case.state();
    let captured = worker.session(
        suite::spec(theme, case).interaction(Interaction::Rest),
        page,
        case,
        |session| {
            match state {
                State::Hover => session.hover(&row.target())?,
                State::Pressed => session.press(&row.target())?,
                State::Focus => {
                    session.tab()?;
                    for _ in 1..row.tab_stops() {
                        session.key("tab")?;
                    }
                }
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
        check(rec, subject, expected, reference, &inner)
    })
}

/// Checks one nav against the reference's record of it.
fn check(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
    inner: &Inner,
) {
    let view = &subject.view;
    let open = expected.part_record("subitems").is_some();
    rec.px("width", expected.size.0, subject.width);
    rec.px("height", expected.size.1, subject.height);

    // The nav is a panel: Fluent's `NavDrawer`, a surface with a stroke at
    // its end that only high contrast shows. Everything in it is on that
    // surface, which is therefore the ground its rows are read against; a
    // row at rest is the surface's own colour and shows no edge.
    let panel = BoxModel::from_style(&expected.style, subject.rect(), subject.ground);
    let ground = check_fill(rec, view, &panel, "backgroundColor");
    check_strokes(rec, view, &panel, ground, "");

    // The section header: a text on the nav's ground.
    if let Some((rect, record)) = check_part_box(
        rec,
        subject,
        expected,
        "section",
        part::SECTION_HEADER,
        Fit::EXACT,
    ) {
        let region = pixels(rect);
        check_ink_color(
            rec,
            view,
            "section.color",
            region,
            ground,
            css_color(&record.style, "color"),
            TEXT_COLOR_TOLERANCE,
        );
        check_ink_box(
            rec,
            view,
            reference,
            "section.ink",
            region,
            (region.right() - 2, region.y + 1),
        );
    }

    // The item, the category's row and the first sub-item: each a filled
    // box holding an icon, a label, and the selection bar when it is the
    // selected one.
    if let Some((rect, record)) = check_part_box(rec, subject, expected, "item", "home", Fit::EXACT)
    {
        check_row(
            rec,
            view,
            reference,
            ground,
            "item",
            rect,
            &record.style,
            inner.item_label,
            true,
        );
    }
    check_icon(rec, view, reference, expected, "itemIcon", inner.item_icon);
    check_indicator(
        rec,
        view,
        reference,
        expected,
        ground,
        "itemIndicator",
        inner.item_indicator,
        true,
    );

    if let Some(record) = expected.part_record("category")
        && let Some(rect) = check_box(rec, "category", &record, inner.category)
    {
        check_row(
            rec,
            view,
            reference,
            ground,
            "category",
            rect,
            &record.style,
            inner.category_label,
            !open,
        );
    }
    check_icon(
        rec,
        view,
        reference,
        expected,
        "categoryIcon",
        inner.category_icon,
    );
    check_icon(
        rec,
        view,
        reference,
        expected,
        "expandIcon",
        inner.expand_icon,
    );
    check_indicator(
        rec,
        view,
        reference,
        expected,
        ground,
        "categoryIndicator",
        inner.category_indicator,
        true,
    );

    // The divider: a hairline across the nav. The line is the divider's
    // pseudo-elements, which the manifest does not record for a part, so its
    // colour is the reference PNG's.
    if let Some((rect, _)) =
        check_part_box(rec, subject, expected, "divider", part::DIVIDER, Fit::EXACT)
    {
        let at = pixels(rect);
        let at = (at.x + at.width / 2, at.y);
        match reference {
            Some(reference) => rec.png_color(
                "divider.color",
                reference.view().pixel(at.0, at.1),
                view.pixel(at.0, at.1),
                0,
            ),
            None => rec.png_skipped("divider.color"),
        }
    }

    // The open category's sub-items.
    if expected.part_record("subitems").is_some() {
        check_part_box(
            rec,
            subject,
            expected,
            "subitems",
            part::SUB_ITEMS,
            Fit::EXACT,
        );
    }
    if expected.part_record("subitem").is_some()
        && let Some((rect, record)) =
            check_part_box(rec, subject, expected, "subitem", REPORTS, Fit::EXACT)
    {
        check_row(
            rec,
            view,
            reference,
            ground,
            "subitem",
            rect,
            &record.style,
            inner.subitem_label,
            false,
        );
    }
    // Fluent's group of sub-items hides what overflows it, the bar with it.
    // Ours does not, so the bar is checked against its own colour.
    check_indicator(
        rec,
        view,
        reference,
        expected,
        ground,
        "subitemIndicator",
        inner.subitem_indicator,
        true,
    );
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

/// A row's style with its focus outline, which Fluent draws inside the row's
/// box (`outline-offset` is the outline's width, negated), written as the
/// border it looks like. [`BoxModel`] reads an outline as outside the box.
fn with_inner_outline(style: &Style) -> Style {
    let mut style = style.clone();
    let drawn = style
        .get("outlineStyle")
        .is_some_and(|value| value != "none");
    let (width, offset) = (
        length(&style, "outlineWidth"),
        length(&style, "outlineOffset"),
    );
    if !drawn || width <= 0. || (offset + width).abs() > 0.01 {
        return style;
    }
    let color = style
        .get("outlineColor")
        .cloned()
        .unwrap_or_else(|| "rgba(0, 0, 0, 0)".to_string());
    for side in Side::ALL {
        let side = side.css();
        style.insert(format!("border{side}Width"), format!("{width}px"));
        style.insert(format!("border{side}Style"), "solid".to_string());
        style.insert(format!("border{side}Color"), color.clone());
    }
    style.insert("outlineStyle".to_string(), "none".to_string());
    style
}

/// Checks what a row paints: its fill, its focus outline, its corners, its
/// label, and, for a row that stands `alone`, that nothing is painted around
/// it. An open category's row and its sub-items touch, so what is past the
/// edge of one is the next.
#[expect(clippy::too_many_arguments)]
fn check_row(
    rec: &mut Recorder,
    view: &View<'_>,
    reference: Option<&Reference>,
    ground: Rgba<u8>,
    name: &str,
    rect: Rect,
    style: &Style,
    label: Option<Rect>,
    alone: bool,
) {
    check_row_on(
        rec,
        view,
        reference,
        ground,
        name,
        rect,
        style,
        label,
        alone,
        &Side::ALL,
    );
}

/// Checks a row as [`check_row`] does, reading the strokes of `sides` only:
/// for a row something else draws over the edge of.
#[expect(clippy::too_many_arguments)]
fn check_row_on(
    rec: &mut Recorder,
    view: &View<'_>,
    reference: Option<&Reference>,
    ground: Rgba<u8>,
    name: &str,
    rect: Rect,
    style: &Style,
    label: Option<Rect>,
    alone: bool,
    sides: &[Side],
) {
    let prefix = format!("{name}.");
    let model = BoxModel::from_style(&with_inner_outline(style), pixels(rect), ground);
    let fill = check_fill(rec, view, &model, &format!("{name}.backgroundColor"));
    check_strokes_on(rec, view, &model, fill, &prefix, sides);
    check_radii(rec, view, &model, &prefix);
    if alone {
        check_outside(rec, view, &model, &prefix);
    }

    let Some(label) = label else {
        rec.fail(
            &format!("{name}.label"),
            "a label in the row",
            "no such element observed",
        );
        return;
    };
    // The label's box runs to the end of the row's content; its ink is where
    // the text is. A point just inside the row's top edge, past any focus
    // outline, is the row's fill in both images.
    let region = pixels(label);
    let row = pixels(rect);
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
        (row.x + row.width / 2, row.y + 3),
    );
}

/// Checks a row's icon or chevron: its box, where its ink is, and the colour
/// of its strokes, which are thinner than a pixel.
fn check_icon(
    rec: &mut Recorder,
    view: &View<'_>,
    reference: Option<&Reference>,
    expected: &Expected,
    name: &str,
    found: Option<Rect>,
) {
    let Some(record) = expected.part_record(name) else {
        return;
    };
    let Some(rect) = check_box(rec, name, &record, found) else {
        return;
    };
    let region = pixels(rect);
    // The corner of the icon's box is the row's fill in both images: the
    // glyph does not reach it.
    let ground_at = (region.x, region.bottom() - 1);
    check_ink_box(
        rec,
        view,
        reference,
        &format!("{name}.ink"),
        region,
        ground_at,
    );
    check_hairline_color(
        rec,
        view,
        reference,
        &format!("{name}.color"),
        region,
        ground_at,
        css_color(&record.style, "color"),
    );
    // Which half of a bundled icon shows: a selected row's is the filled
    // one, in the same box as the regular one.
    check_ink_weight(
        rec,
        view,
        reference,
        &format!("{name}.weight"),
        region,
        ground_at,
    );
}

/// Checks a selection bar: its box, and its fill and corners where it is
/// `painted`. One that is hidden by what holds it must paint nothing, as in
/// the reference PNG.
#[expect(clippy::too_many_arguments)]
fn check_indicator(
    rec: &mut Recorder,
    view: &View<'_>,
    reference: Option<&Reference>,
    expected: &Expected,
    ground: Rgba<u8>,
    name: &str,
    found: Option<Rect>,
    painted: bool,
) {
    let Some(record) = expected.part_record(name) else {
        if found.is_some() {
            rec.fail(name, "no selection bar", "one is drawn");
        }
        return;
    };
    let Some(rect) = check_box(rec, name, &record, found) else {
        return;
    };
    let region = pixels(rect);
    if painted {
        let model = BoxModel::from_style(&record.style, region, ground);
        let fill = check_fill(rec, view, &model, &format!("{name}.backgroundColor"));
        // The bar's ends are arcs from side to side, with no straight run to
        // read a stroke along.
        check_strokes_on(
            rec,
            view,
            &model,
            fill,
            &format!("{name}."),
            &[Side::Left, Side::Right],
        );
        check_radii(rec, view, &model, &format!("{name}."));
        return;
    }
    let at = (region.x + region.width / 2, region.y + region.height / 2);
    let property = format!("{name}.backgroundColor");
    match reference {
        Some(reference) => rec.png_color(
            &property,
            reference.view().pixel(at.0, at.1),
            view.pixel(at.0, at.1),
            0,
        ),
        None => rec.png_skipped(&property),
    }
}

// ---------------------------------------------------------------------------
// The drawer's other parts.

/// The ids the gallery's drawer specimens give their app item, rows and
/// buttons.
const APP: &str = "app";
const SETTINGS: &str = "settings";
const ARCHIVE: &str = "archive";
const PIN_HOME: &str = "pin-home";
const PIN_REPORTS: &str = "pin-reports";
const PIN_ARCHIVE: &str = "pin-archive";
const MORE_REPORTS: &str = "more-reports";
const MORE_ARCHIVE: &str = "more-archive";
const OPEN_ARCHIVE: &str = "open-archive";

/// What a case of the drawer's other parts exercises.
#[derive(Clone, Copy, PartialEq, Eq)]
enum DrawerScenario {
    /// The drawer at rest, or with its hamburger, app item or footer item
    /// in the case's state: no split rows.
    Frame(FrameTarget),
    /// The drawer of split rows, with one part of them in the case's state.
    Split(SplitTarget),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum FrameTarget {
    None,
    Hamburger,
    AppItem,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SplitTarget {
    /// The Home row's item.
    Item,
    /// The Home row's toggle.
    Toggle,
    /// The Reports row's menu button.
    Menu,
    /// The Reports row's item.
    Subitem,
    /// The Archive row's item.
    SubitemActions,
}

impl DrawerScenario {
    fn of(name: &str) -> Option<Self> {
        let scenario = name.split('/').nth(2).unwrap_or_default();
        Some(match scenario {
            "drawer" | "footer-item-selected" | "app-item-no-icon" => {
                Self::Frame(FrameTarget::None)
            }
            "hamburger" => Self::Frame(FrameTarget::Hamburger),
            "app-item" | "app-item-static" => Self::Frame(FrameTarget::AppItem),
            "split-item" | "split-item-selected" | "split-item-pinned" => {
                Self::Split(SplitTarget::Item)
            }
            "split-toggle" => Self::Split(SplitTarget::Toggle),
            "split-menu" => Self::Split(SplitTarget::Menu),
            "split-subitem" => Self::Split(SplitTarget::Subitem),
            "split-subitem-actions" => Self::Split(SplitTarget::SubitemActions),
            _ => return None,
        })
    }

    /// The part in the case's state, as something to aim the pointer at.
    fn target(self) -> Target {
        match self {
            Self::Frame(FrameTarget::None | FrameTarget::Hamburger) => {
                Target::element(part::HAMBURGER)
            }
            Self::Frame(FrameTarget::AppItem) => Target::element(APP),
            Self::Split(SplitTarget::Item) => Target::within(HOME, part::ITEM),
            Self::Split(SplitTarget::Toggle) => Target::element(PIN_HOME),
            Self::Split(SplitTarget::Menu) => Target::element(MORE_REPORTS),
            Self::Split(SplitTarget::Subitem) => Target::within(REPORTS, part::ITEM),
            Self::Split(SplitTarget::SubitemActions) => Target::within(ARCHIVE, part::ITEM),
        }
    }

    /// How many presses of Tab reach the part: the hamburger is the first
    /// tab stop, then the app item or the Home row's item, then its toggle.
    fn tab_stops(self) -> usize {
        match self {
            Self::Frame(FrameTarget::None | FrameTarget::Hamburger) => 1,
            Self::Frame(FrameTarget::AppItem) | Self::Split(SplitTarget::Item) => 2,
            Self::Split(_) => 3,
        }
    }

    /// Where each part the manifest names is found: alone under its id, or
    /// under an id among the descendants of another.
    fn lookups(self) -> &'static [(&'static str, Lookup)] {
        use Lookup::{Alone, Within};
        match self {
            Self::Frame(_) => &[
                ("header", Alone(part::HEADER)),
                ("hamburger", Alone(part::HAMBURGER)),
                ("hamburgerIcon", Within(part::HAMBURGER, part::GLYPH)),
                ("body", Alone(part::BODY)),
                ("appItem", Alone(APP)),
                ("appItemIcon", Within(APP, part::GLYPH)),
                ("appItem.label", Within(APP, part::LABEL)),
                ("item", Alone(HOME)),
                ("itemIcon", Within(HOME, part::ICON)),
                ("item.label", Within(HOME, part::LABEL)),
                ("footer", Alone(part::FOOTER)),
                ("footerItem", Alone(SETTINGS)),
                ("footerItemIcon", Within(SETTINGS, part::ICON)),
                ("footerItem.label", Within(SETTINGS, part::LABEL)),
                ("footerIndicator", Within(SETTINGS, part::INDICATOR)),
            ],
            Self::Split(_) => &[
                ("header", Alone(part::HEADER)),
                ("hamburger", Alone(part::HAMBURGER)),
                ("hamburgerIcon", Within(part::HAMBURGER, part::GLYPH)),
                ("body", Alone(part::BODY)),
                ("split", Alone(HOME)),
                ("item", Within(HOME, part::ITEM)),
                ("itemIcon", Within(part::ITEM, part::ICON)),
                ("item.label", Within(HOME, part::LABEL)),
                ("itemIndicator", Within(HOME, part::INDICATOR)),
                ("toggle", Alone(PIN_HOME)),
                ("toggleIcon", Within(PIN_HOME, button_part::ICON)),
                ("category", Within(FILES, part::CATEGORY_ITEM)),
                ("categoryIcon", Within(part::CATEGORY_ITEM, part::ICON)),
                ("category.label", Within(part::CATEGORY_ITEM, part::LABEL)),
                ("expandIcon", Within(part::CATEGORY_ITEM, part::EXPAND_ICON)),
                ("subitems", Alone(part::SUB_ITEMS)),
                ("subSplit", Alone(REPORTS)),
                ("subitem", Within(REPORTS, part::ITEM)),
                ("subitem.label", Within(REPORTS, part::LABEL)),
                ("menu", Alone(MORE_REPORTS)),
                ("menuIcon", Within(MORE_REPORTS, button_part::ICON)),
                ("subToggle", Alone(PIN_REPORTS)),
                ("actionsSplit", Alone(ARCHIVE)),
                ("actionsSubitem", Within(ARCHIVE, part::ITEM)),
                ("actionsSubitem.label", Within(ARCHIVE, part::LABEL)),
                ("action", Alone(OPEN_ARCHIVE)),
                ("actionIcon", Within(OPEN_ARCHIVE, button_part::ICON)),
                ("actionsMenu", Alone(MORE_ARCHIVE)),
                ("actionsToggle", Alone(PIN_ARCHIVE)),
            ],
        }
    }
}

/// Where a part is found in a capture.
#[derive(Clone, Copy)]
enum Lookup {
    Alone(&'static str),
    Within(&'static str, &'static str),
}

/// The boxes of a drawer case's parts, by the manifest's name.
#[derive(Default)]
struct Found(Vec<(&'static str, Option<Rect>)>);

impl Found {
    fn of(capture: &Capture, scenario: DrawerScenario) -> Self {
        Self(
            scenario
                .lookups()
                .iter()
                .map(|(name, lookup)| {
                    let rect = match *lookup {
                        Lookup::Alone(id) => capture.element(id),
                        Lookup::Within(scope, id) => capture.element_within(scope, id),
                    };
                    (*name, rect)
                })
                .collect(),
        )
    }

    fn get(&self, name: &str) -> Option<Rect> {
        self.0
            .iter()
            .find(|(found, _)| *found == name)
            .and_then(|(_, rect)| *rect)
    }
}

/// One case of the drawer's other parts: the specimen with the pointer or
/// the keyboard focus on the part its name gives, checked whole.
fn drawer_case(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
    scenario: DrawerScenario,
) -> CaseResult {
    let state = case.state();
    let captured = worker.session(
        suite::spec(theme, case).interaction(Interaction::Rest),
        page,
        case,
        |session| {
            match state {
                State::Hover => session.hover(&scenario.target())?,
                State::Pressed => session.press(&scenario.target())?,
                State::Focus => {
                    session.tab()?;
                    for _ in 1..scenario.tab_stops() {
                        session.key("tab")?;
                    }
                }
                State::Rest | State::Disabled | State::Readonly => {}
            }
            let capture = session.capture()?;
            let found = Found::of(&capture, scenario);
            Ok((capture, found))
        },
    );
    let (capture, found) = match captured {
        Ok((capture, found)) => (Ok(capture), found),
        Err(error) => (Err(error), Found::default()),
    };
    suite::checked(case, theme, capture, |rec, subject, expected, reference| {
        check_drawer(rec, subject, expected, reference, &found)
    })
}

/// How far the footer's rows stand from the reference's. Fluent's footer has no
/// padding, by a mistake in its stylesheet; ours has the body's 10px and 4px at
/// the sides, and 2px above and 4px below, which makes the drawer taller.
const FOOTER_SHIFT: (f32, f32) = (10., 2.);
const FOOTER_NARROWER: f32 = 14.;
const FOOTER_TALLER: f32 = 6.;

/// Checks one drawer against the reference's record of it.
fn check_drawer(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    reference: Option<&Reference>,
    found: &Found,
) {
    let view = &subject.view;
    rec.px("width", expected.size.0, subject.width);
    let taller = expected.part_record("footer").map_or(0., |_| FOOTER_TALLER);
    rec.px("height", expected.size.1 + taller, subject.height);
    // The reference's picture moved as the footer's rows are, to read their
    // ink where it is in each.
    let moved = reference.map(|reference| Reference {
        image: reference.image.clone(),
        scale: reference.scale,
        origin: (
            reference.origin.0 - FOOTER_SHIFT.0,
            reference.origin.1 - FOOTER_SHIFT.1,
        ),
        size: reference.size,
    });
    let panel = BoxModel::from_style(&expected.style, subject.rect(), subject.ground);
    let ground = check_fill(rec, view, &panel, "backgroundColor");
    check_strokes(rec, view, &panel, ground, "");

    // Every part the manifest records is where it is and as large.
    let boxes: Vec<(String, Rect, reference::Part)> = expected
        .case()
        .part_names()
        .into_iter()
        .filter_map(|name| {
            let mut record = expected.part_record(name)?;
            if name == "footer" {
                record.size.1 += FOOTER_TALLER;
            } else if name.starts_with("footer") {
                if let Some((x, y)) = &mut record.position {
                    *x += FOOTER_SHIFT.0;
                    *y += FOOTER_SHIFT.1;
                }
                if name == "footerItem" {
                    record.size.0 -= FOOTER_NARROWER;
                }
            }
            let rect = match name {
                // A button's glyph is centred in the button's content box,
                // which is narrower than the glyph: CSS puts it half a pixel
                // in, and GPUI lays it out on a whole pixel.
                "toggleIcon" | "menuIcon" | "actionIcon" => {
                    check_centred_box(rec, name, &record, found.get(name))?
                }
                _ => check_box(rec, name, &record, found.get(name))?,
            };
            Some((name.to_string(), rect, record))
        })
        .collect();
    let part = |name: &str| {
        boxes
            .iter()
            .find(|(found, _, _)| found == name)
            .map(|(_, rect, record)| (*rect, record))
    };

    // The hamburger: a transparent button whose glyph follows the pointer,
    // with an inset ring for keyboard focus.
    if let Some((rect, record)) = part("hamburger") {
        let model = BoxModel::from_style(&with_inner_outline(&record.style), pixels(rect), ground);
        let fill = check_fill(rec, view, &model, "hamburger.backgroundColor");
        check_strokes(rec, view, &model, fill, "hamburger.");
        check_radii(rec, view, &model, "hamburger.");
    }
    check_glyph(
        rec,
        view,
        reference,
        expected,
        "hamburgerIcon",
        part("hamburgerIcon"),
    );

    // The app item: a row in the subtitle's type, which lights under the
    // pointer unless it is static.
    if let Some((rect, record)) = part("appItem") {
        check_row(
            rec,
            view,
            reference,
            ground,
            "appItem",
            rect,
            &record.style,
            found.get("appItem.label"),
            true,
        );
    }
    check_glyph(
        rec,
        view,
        reference,
        expected,
        "appItemIcon",
        part("appItemIcon"),
    );

    // The rows that are not split, and the footer's.
    for (name, row_ground) in [("item", ground), ("footerItem", ground)] {
        if found.get("split").is_some() && name == "item" {
            continue;
        }
        if let Some((rect, record)) = part(name) {
            let reference = if name == "footerItem" {
                moved.as_ref()
            } else {
                reference
            };
            check_row(
                rec,
                view,
                reference,
                row_ground,
                name,
                rect,
                &record.style,
                found.get(&format!("{name}.label")),
                false,
            );
        }
    }
    check_glyph(
        rec,
        view,
        moved.as_ref(),
        expected,
        "footerItemIcon",
        part("footerItemIcon"),
    );
    match part("footerIndicator") {
        // Fluent's is outside its drawer; ours is in view, in its colour.
        Some((rect, record)) => {
            let model = BoxModel::from_style(&record.style, pixels(rect), ground);
            check_fill(rec, view, &model, "footerIndicator.backgroundColor");
        }
        None if found.get("footerIndicator").is_some() => {
            rec.fail("footerIndicator", "no selection bar", "one is drawn");
        }
        None => {}
    }

    // A split row paints its own background, and its item and buttons are
    // drawn on it.
    for (row, item) in [
        ("split", "item"),
        ("subSplit", "subitem"),
        ("actionsSplit", "actionsSubitem"),
    ] {
        let Some((rect, record)) = part(row) else {
            continue;
        };
        // The fill is read below the top of the row, past the ring a
        // focused item draws just inside it.
        let model = BoxModel::from_style(&record.style, pixels(rect), ground);
        let mut inside = BoxModel::from_style(&record.style, pixels(rect), ground);
        inside.rect.y += 3;
        inside.rect.height -= 6;
        let fill = check_fill(rec, view, &inside, &format!("{row}.backgroundColor"));
        let buttons = match row {
            "split" => &["toggle"][..],
            "subSplit" => &["menu", "subToggle"][..],
            _ => &["action", "actionsMenu", "actionsToggle"][..],
        };
        let shown = |name: &str| {
            part(name)
                .filter(|(_, record)| record.style.get("opacity").map(String::as_str) != Some("0"))
        };
        // The last button fills the row's end in high contrast, under the
        // pointer and when selected, with the row's own colour and corners:
        // two corners antialiased over each other, in both renderers, which
        // a single box's corner does not describe.
        let end_filled = shown(buttons[buttons.len() - 1])
            .is_some_and(|(_, record)| css_color(&record.style, "backgroundColor")[3] > 0);
        if end_filled {
            check_radii_on(
                rec,
                view,
                &model,
                &format!("{row}."),
                &[Corner::TopLeft, Corner::BottomLeft],
            );
        } else {
            check_radii(rec, view, &model, &format!("{row}."));
        }
        // A focused button's high-contrast outline is drawn outside it, over
        // the end of the item before it, in both renderers.
        let outlined = shown(buttons[0]).is_some_and(|(_, record)| {
            record
                .style
                .get("outlineStyle")
                .is_some_and(|style| style != "none")
        });
        if let Some((rect, record)) = part(item) {
            check_row_on(
                rec,
                view,
                reference,
                fill,
                item,
                rect,
                &record.style,
                found.get(&format!("{item}.label")),
                false,
                if outlined {
                    &[Side::Top, Side::Bottom, Side::Left]
                } else {
                    &Side::ALL
                },
            );
        }
        for button in buttons {
            if let Some((rect, record)) = part(button) {
                check_row_button(rec, view, fill, button, rect, &record.style);
            }
        }
    }
    if found.get("split").is_some() {
        check_glyph(rec, view, reference, expected, "itemIcon", part("itemIcon"));
        check_indicator(
            rec,
            view,
            reference,
            expected,
            ground,
            "itemIndicator",
            found.get("itemIndicator"),
            true,
        );
    } else {
        check_glyph(rec, view, reference, expected, "itemIcon", part("itemIcon"));
    }
    for glyph in [
        "toggleIcon",
        "menuIcon",
        "actionIcon",
        "categoryIcon",
        "expandIcon",
    ] {
        check_glyph(rec, view, reference, expected, glyph, part(glyph));
    }
    if let Some((rect, record)) = part("category") {
        check_row(
            rec,
            view,
            reference,
            ground,
            "category",
            rect,
            &record.style,
            found.get("category.label"),
            false,
        );
    }
}

/// Checks a row's button: a transparent box, with a ring inside it while it
/// has keyboard focus. A hidden one paints nothing at all.
fn check_row_button(
    rec: &mut Recorder,
    view: &View<'_>,
    ground: Rgba<u8>,
    name: &str,
    rect: Rect,
    style: &Style,
) {
    let opacity = style
        .get("opacity")
        .and_then(|value| value.parse::<f32>().ok())
        .unwrap_or(1.);
    rec.text(
        &format!("{name}.opacity"),
        if opacity > 0. { "shown" } else { "hidden" },
        // What is painted where the glyph would be: nothing, for a hidden
        // button.
        if ink_in(view, pixels(rect), ground).is_some() {
            "shown"
        } else {
            "hidden"
        },
    );
    if opacity == 0. {
        return;
    }
    let model = BoxModel::from_style(style, pixels(rect), ground);
    let fill = check_fill(rec, view, &model, &format!("{name}.backgroundColor"));
    // The glyph overflows the button's content box and reaches within a
    // pixel of its start, in both images, so the start's strokes are not
    // read: a line across them crosses the glyph.
    check_strokes_on(
        rec,
        view,
        &model,
        fill,
        &format!("{name}."),
        &[Side::Top, Side::Right, Side::Bottom],
    );
    check_radii(rec, view, &model, &format!("{name}."));
}

/// Checks a glyph, as [`check_icon`] does, for a part already found: where
/// its ink is, the colour of its strokes, and which half of a bundled icon
/// shows. A glyph in a hidden button has no ink in either image.
fn check_glyph(
    rec: &mut Recorder,
    view: &View<'_>,
    reference: Option<&Reference>,
    expected: &Expected,
    name: &str,
    found: Option<(Rect, &reference::Part)>,
) {
    let Some((rect, record)) = found else {
        return;
    };
    let _ = expected;
    let region = pixels(rect);
    // The glyph's box's top left corner, which no glyph reaches: further
    // from the edge of a small row's button than the bottom one, which is
    // on the button's rounded corner.
    let ground_at = (region.x, region.y);
    check_ink_box(
        rec,
        view,
        reference,
        &format!("{name}.ink"),
        region,
        ground_at,
    );
    let shown = view
        .pixel(ground_at.0, ground_at.1)
        .is_some_and(|ground| ink_in(view, region, ground).is_some());
    if !shown {
        return;
    }
    check_hairline_color(
        rec,
        view,
        reference,
        &format!("{name}.color"),
        region,
        ground_at,
        css_color(&record.style, "color"),
    );
    check_ink_weight(
        rec,
        view,
        reference,
        &format!("{name}.weight"),
        region,
        ground_at,
    );
}

/// Checks a part found inside a row whose place along x is decided by
/// centring it in a box of a fixed size.
fn check_centred_box(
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
        rec.px_placed(&format!("{name}.x"), x, found.x, Placing::Centred);
        rec.px(&format!("{name}.y"), y, found.y);
    }
    rec.px(&format!("{name}.width"), record.size.0, found.width);
    rec.px(&format!("{name}.height"), record.size.1, found.height);
    Some(found)
}
