//! Planner's layout, measured: every view at each window size, held to the
//! library's layout rule by its own check.
//!
//! The check is `gpui_fluent_ui::test::LayoutCheck`. Each view hands it the
//! bounds the last frame gave its parts, under the names a failure is
//! reported by. Nothing here asserts a number of Planner's own: the region
//! is the one the frame laid out, the navigation is measured, and the
//! margins, gutters and gaps are the rule's.
//!
//! Every block is held to the page's column lines, not only its margins
//! and gutters, and what is inside a block to the rows and to the keyline
//! the card's padding draws: a count's label and number, a project card's
//! header, progress and members, the workload's names, with the split
//! between the names and the chart on a column of the page. The window's
//! own bars are held to the rows: the title bar's controls, the
//! navigation's rows, the task panel's fields.
//!
//! As found, before Planner was laid out with the library's layout module,
//! this test failed in 261 places: 190 across the three window sizes and
//! 71 at the compact density. With the column lines, the keylines and the
//! inner rows added it failed again, in the places
//! `planner-on-the-grid` lists.

extern crate gpui_fluent_ui as gpui;

use std::path::Path;

use fluent_planner::app::{self, Planner};
use fluent_planner::metrics::{ActiveDensity, Space as Steps};
use fluent_planner::route::{Route, Scope};
use fluent_planner::settings::SettingsScreen;
use fluent_planner::store::Store;
use fluent_planner::{layout, overview, panel, projects, settings, shortcuts, surface, tasks};
use gpui_fluent_ui::base::{LayoutDirection, Root};
use gpui_fluent_ui::component::layout::{
    NAVIGATION_WIDTH, READING_WIDTH, SizeClass, Space, part, rhythm,
};
use gpui_fluent_ui::component::{link, settingscard};
use gpui_fluent_ui::test::{LayoutCheck, TestEventExt as _, TestQueryExt as _, TestWindowExt as _};
use gpui_fluent_ui::theme::{ActiveFluentTheme as _, FluentTheme};
use gpui_fluent_ui::{
    AnyWindowHandle, App, AppContext as _, Bounds, ElementId, Entity, Pixels, Size, TestAppContext,
    Window, point, px, size,
};
use planner_core::{Command, Date, Density, Storage, Workspace};

fn today() -> Date {
    Date::constant(2026, 5, 20)
}

/// The window sizes every view is measured at: the smallest the window
/// goes (640px, where navigation folds and the task panel overlays), the
/// size it opens at, and one whose page is in the widest size class.
fn windows() -> [(&'static str, Size<Pixels>); 3] {
    let default = layout::window_default();
    [
        ("smallest", layout::window_minimum()),
        ("default", default),
        (
            "wide",
            size(
                NAVIGATION_WIDTH + SizeClass::XxxLarge.min_width(),
                default.height,
            ),
        ),
    ]
}

#[derive(Clone)]
struct Launched {
    window: AnyWindowHandle,
    planner: Entity<Planner>,
}

/// Opens Planner's window on the file at `path`, which it has yet to read.
fn launch(cx: &mut TestAppContext, path: &Path, viewport: Size<Pixels>) -> Launched {
    cx.update(|cx| gpui_fluent_ui::init(cx).expect("the library starts"));
    let path = path.to_owned();
    let planner: std::rc::Rc<std::cell::OnceCell<Entity<Planner>>> = Default::default();
    let window: AnyWindowHandle = cx
        .open_window(viewport, {
            let planner = planner.clone();
            move |window, cx| {
                let view = cx.new(|cx| Planner::new(Ok(Storage::at(path)), today(), window, cx));
                planner.set(view.clone()).ok();
                Root::new(view, window, cx)
            }
        })
        .into();
    Launched {
        window,
        planner: planner.get().expect("the window was built").clone(),
    }
}

fn settle(cx: &mut TestAppContext, launched: &Launched) {
    for _ in 0..3 {
        cx.run_until_parked();
        on(cx, launched, |window, cx| window.render_frame(cx));
    }
}

fn on<R>(
    cx: &mut TestAppContext,
    launched: &Launched,
    f: impl FnOnce(&mut Window, &mut App) -> R,
) -> R {
    cx.update_window(launched.window, |_, window, cx| f(window, cx))
        .expect("the window is open")
}

fn go(cx: &mut TestAppContext, launched: &Launched, route: Route) {
    let planner = launched.planner.clone();
    on(cx, launched, |window, cx| {
        planner.update(cx, |planner, cx| planner.navigate(route, window, cx));
    });
    settle(cx, launched);
}

fn bounds(window: &Window, id: impl Into<ElementId>) -> Bounds<Pixels> {
    window.find(id).bounds()
}

/// The bounds of `part`, found inside the element `scope`.
fn inside(
    window: &mut Window,
    scope: impl Into<ElementId>,
    part: impl Into<ElementId>,
) -> Bounds<Pixels> {
    window.within(scope).find(part).bounds()
}

/// The bounds of `part` inside `scope`, if it was drawn.
fn try_inside(
    window: &mut Window,
    scope: impl Into<ElementId>,
    part: impl Into<ElementId>,
) -> Option<Bounds<Pixels>> {
    window
        .within(scope)
        .try_find(part)
        .map(|found| found.bounds())
}

/// The parts of a Fluent `CardHeader`, by the names Fluent gives them.
mod header {
    pub const HEADER: &str = "header";
    pub const IMAGE: &str = "headerImage";
    pub const TEXT: &str = "headerText";
    pub const DESCRIPTION: &str = "headerDescription";
}

/// Why a column of Fluent's fields is off the rows: its own measure, which
/// the library matches to Fluent's and Planner does not restate.
const FIELD_WITHOUT_HINT: &str = "Fluent's Field puts two pixels between a label and its \
    control, so a field with no hint under it is 54 pixels tall, two off the four-pixel grid, \
    and every field after it is two pixels off until one with a hint brings the column back";

/// Every one of `parts` has its top and bottom on the four-pixel rows.
fn rows(check: &mut LayoutCheck, name: &str, parts: &[Bounds<Pixels>]) {
    for part in parts {
        check.rows_on_grid(name, *part);
    }
}

/// The region the page is laid out in: what the frame left it.
fn region(window: &Window) -> Bounds<Pixels> {
    bounds(window, part::CONTENT)
}

/// What every view has: the window's regions on the grid, the page's
/// heading inside its margins, and the title on the heading's first line;
/// the title bar's controls and the navigation's rows on the rows.
fn shell(check: &mut LayoutCheck, window: &mut Window, cx: &App, width: Width) {
    bars(check, window, cx);
    let region = region(window);
    let navigation = window
        .try_find(part::NAVIGATION)
        .map(|found| found.bounds());
    let header = bounds(window, part::PAGE_HEADER);
    let title = bounds(window, part::PAGE_TITLE);
    let bar_bottom = navigation.map_or(region.top(), |nav| nav.top());
    check
        // The bar is not an element a test finds; it is what is over the
        // navigation or page.
        .on_grid(
            "title bar",
            Bounds::from_corners(
                point(px(0.), px(0.)),
                point(window.viewport_size().width, bar_bottom),
            ),
        )
        .on_grid("page", region);
    if let Some(navigation) = navigation {
        // The navigation's width is the library's to say, and is read, not
        // asserted: only that it and the page beside it are on the grid.
        check
            .on_grid("navigation", navigation)
            .beside("page", navigation, region, Space::None);
    }
    check
        .top_margin("page heading", header)
        .rows_on_grid("page heading", header)
        .rows_on_grid("page title", title)
        .below(
            "page description",
            title,
            bounds(window, part::PAGE_DESCRIPTION),
            rhythm::TITLE,
        );
    match width {
        Width::Page => check.margins("page heading", header),
        Width::Reading => check.leading_margin("page heading", header),
    };
}

fn check_mode_clearance(window: &Window) {
    if let Some(search) = window.try_find(app::id::SEARCH) {
        let toggle = bounds(window, app::id::NAVIGATION_TOGGLE);
        let account = window
            .try_find(app::id::ACCOUNT)
            .or_else(|| window.try_find(app::id::ACCOUNT_SETTINGS))
            .expect("search and account are shown together")
            .bounds();
        assert!(
            toggle.right() <= search.bounds().left() && search.bounds().right() <= account.left(),
            "search overlaps navigation or account at {:?}",
            window.viewport_size()
        );
    }
    if let (Some(mode), Some(search)) = (
        window
            .try_find(app::id::MODE)
            .or_else(|| window.try_find(app::id::PROFILE_TITLE)),
        window.try_find(app::id::SEARCH),
    ) {
        assert!(
            mode.bounds().right() <= search.bounds().left(),
            "title or mode badge overlaps search"
        );
    }
}

/// The window's own bars: the title bar's controls and the navigation's
/// rows, each on the four-pixel rows, the rows one under another on one
/// keyline.
fn bars(check: &mut LayoutCheck, window: &mut Window, cx: &App) {
    let controls: Vec<_> = [
        app::id::NAVIGATION_TOGGLE,
        app::id::MODE,
        app::id::SEARCH,
        app::id::ACCOUNT,
    ]
    .into_iter()
    .filter_map(|id| window.try_find(id))
    .map(|found| found.bounds())
    .collect();
    rows(check, "title bar controls", &controls);
    check_mode_clearance(window);
    let destinations: Vec<_> = [
        Route::Tasks(Scope::Mine),
        Route::Tasks(Scope::All),
        Route::Tasks(Scope::Today),
        Route::Tasks(Scope::Overdue),
        Route::Tasks(Scope::Unassigned),
        Route::Overview,
        Route::Settings,
    ]
    .into_iter()
    .filter_map(|route| window.try_find(app::id::nav_row(route)))
    .chain(window.try_find(app::id::NEW_PROJECT))
    .map(|found| found.bounds())
    .collect();
    if destinations.is_empty() {
        return;
    }
    // The rows are Fluent's NavDrawer's, matched in the library's reference
    // cases: Planner puts the navigation on the rows and leaves its rows be.
    let row = match ActiveDensity::get(cx) {
        Density::Comfortable => "40 pixels tall and 2 apart: a step of 42",
        Density::Compact => "28 pixels tall and 2 apart, at the small size: a step of 30",
    };
    check.allow(
        "navigation rows",
        &format!(
            "Fluent's NavDrawer puts two pixels between its rows, which are {row}, so every \
             other row is a pixel above or below the four-pixel rows"
        ),
    );
    rows(check, "navigation rows", &destinations);
    check.same_left("navigation rows", &destinations);
}

/// How far a page's content spreads.
#[derive(Clone, Copy)]
enum Width {
    /// From margin to margin.
    Page,
    /// From the margin to the reading width, which the page's own test in
    /// the library holds it to.
    Reading,
}

fn check_overview(window: &mut Window, cx: &App, planner: &Entity<Planner>) -> LayoutCheck {
    let mut check = LayoutCheck::new(region(window));
    shell(&mut check, window, cx, Width::Page);
    let scopes = [Scope::All, Scope::Today, Scope::Overdue, Scope::Unassigned];
    let counts = scopes.map(|scope| bounds(window, overview::count_id(scope)));
    let store = planner.read(cx).store().expect("the workspace is open");
    let document = store.read(cx).document();
    let card_ids: Vec<_> = document
        .projects()
        .map(|project| ElementId::NamedInteger(overview::id::CARD.into(), project.id().get()))
        .collect();
    let people: Vec<_> = document
        .people()
        .map(|person| ElementId::NamedInteger(overview::id::PERSON.into(), person.id().get()))
        .collect();
    let cards: Vec<_> = card_ids
        .iter()
        .map(|id| bounds(window, id.clone()))
        .collect();
    let first_row: Vec<_> = cards
        .iter()
        .copied()
        .filter(|card| card.top() == cards[0].top())
        .collect();
    let workload = bounds(window, overview::id::WORKLOAD);
    let header = bounds(window, part::PAGE_HEADER);
    let summary = bounds(window, overview::id::SUMMARY);
    let sections = bounds(window, overview::id::SECTIONS);
    let headings: Vec<_> = window
        .find_all(part::SECTION_HEADING)
        .into_iter()
        .map(|heading| heading.bounds())
        .collect();
    let counts_row: Vec<_> = counts
        .iter()
        .copied()
        .filter(|count| count.top() == counts[0].top())
        .collect();
    check
        .row("counts", &counts_row)
        .same_height("counts", &counts)
        .margins("counts", summary)
        .margins("sections", sections)
        .stack("sections", &[header, summary, sections], rhythm::SECTION)
        .row("project cards", &first_row)
        .same_height("project cards", &cards)
        .leading_margin("project cards", cards[0])
        .below("project cards", headings[0], cards[0], rhythm::HEADING)
        .below("workload", headings[1], workload, rhythm::HEADING)
        .rows_on_grid("workload", workload);
    for heading in &headings {
        check.rows_on_grid("section heading", *heading);
    }
    // In a page wide enough for both, the workload is beside the projects,
    // one gutter from them, and starts on the line their cards start on.
    if workload.top() == cards[0].top() {
        let projects = bounds(window, overview::id::PROJECTS);
        let gutter = check.class().gutter();
        check
            .same_top("projects and workload", &[projects, workload])
            .beside("projects and workload", projects, workload, gutter)
            .margins("projects and workload", projects.union(&workload));
    } else {
        check.margins("workload", workload);
    }
    for (index, count) in counts.iter().enumerate() {
        check
            .rows_on_grid(&format!("count {index}"), *count)
            .columns(&format!("count {index}"), *count);
    }
    for (index, card) in cards.iter().enumerate() {
        check
            .rows_on_grid(&format!("project card {index}"), *card)
            .columns(&format!("project card {index}"), *card);
    }
    check.columns("workload", workload);

    // Inside the cards: everything on the rows, and on the keylines the
    // card's padding draws at its start and its end.
    let padding = surface::padding(cx);
    for (scope, count) in scopes.into_iter().zip(counts) {
        let id = overview::count_id(scope);
        let label = inside(window, id.clone(), overview::id::LABEL);
        let value = inside(window, id.clone(), "value");
        let glyph = inside(window, id, overview::id::ICON);
        check
            .padding("count label", count, label, padding)
            .keyline("count value", count, value, padding)
            .trailing_keyline("count glyph", count, glyph, padding);
        rows(&mut check, "count label", &[label]);
        rows(&mut check, "count value", &[value]);
        rows(&mut check, "count glyph", &[glyph]);
    }
    for (id, card) in card_ids.iter().zip(&cards) {
        let part = |window: &mut Window, part: &'static str| inside(window, id.clone(), part);
        let head = part(window, header::HEADER);
        let tile = part(window, header::IMAGE);
        let name = part(window, header::TEXT);
        let due = part(window, header::DESCRIPTION);
        let progress = part(window, overview::id::PROGRESS);
        let track = part(window, overview::id::TRACK);
        let members = part(window, overview::id::MEMBERS);
        check.padding("project card header", *card, head, padding);
        for (name, line) in [
            ("project card progress", progress),
            ("project card bar", track),
            ("project card members", members),
        ] {
            check
                .keyline(name, *card, line, padding)
                .trailing_keyline(name, *card, line, padding);
        }
        rows(&mut check, "project card header", &[head, tile, name, due]);
        rows(&mut check, "project card progress", &[progress]);
        rows(&mut check, "project card bar", &[track]);
        rows(&mut check, "project card members", &[members]);
    }
    let line = inside(window, overview::id::WORKLOAD, overview::id::WORKLOAD_LINE);
    let legend = inside(window, overview::id::WORKLOAD, overview::id::LEGEND);
    check
        .padding("workload line", workload, line, padding)
        .keyline("workload legend", workload, legend, padding);
    rows(&mut check, "workload line", &[line]);
    rows(&mut check, "workload legend", &[legend]);
    for person in &people {
        let row = bounds(window, person.clone());
        let name = inside(window, person.clone(), overview::id::NAME);
        check
            .keyline("workload rows", workload, row, padding)
            .keyline("workload names", workload, name, padding);
        rows(&mut check, "workload rows", &[row]);
        rows(&mut check, "workload names", &[name]);
    }
    // The chart starts on a column of the page, whatever the names left.
    if let Some(chart) = try_inside(window, overview::id::WORKLOAD, overview::id::CHART) {
        check
            .starts_on_column("workload chart", chart)
            .trailing_keyline("workload chart", workload, chart, padding);
        rows(&mut check, "workload chart", &[chart]);
    }
    check
}

/// The title bar's search, on the columns the page has with no task panel
/// open: what the frame leaves the page and the panel together. It does
/// not move when the panel opens.
fn check_title_bar(window: &Window) -> LayoutCheck {
    let content = bounds(window, part::CONTENT);
    let frame = Bounds::from_corners(
        content.origin,
        point(window.viewport_size().width, content.bottom()),
    );
    let mut check = LayoutCheck::new(frame);
    check.columns("title bar search", bounds(window, app::id::SEARCH));
    check
}

/// What a list holds.
#[derive(Clone, Copy, PartialEq)]
enum Rows {
    Some,
    /// No task matches: the grid is its header, and an empty state fills
    /// the card under it.
    None,
}

fn check_tasks(window: &mut Window, cx: &App, listed: Rows) -> LayoutCheck {
    let region = region(window);
    let mut check = LayoutCheck::new(region);
    shell(&mut check, window, cx, Width::Page);
    if listed == Rows::None {
        check.allow(
            "list rows",
            "a grid with no rows is as tall as its header, and a row of Fluent's DataGrid \
             is its cells and the one-pixel line under them: 45 pixels, or 35 at the \
             compact density",
        );
    }
    let list = bounds(window, tasks::id::LIST);
    let toolbar = bounds(window, tasks::id::TOOLBAR);
    let grid = bounds(window, tasks::id::GRID);
    check
        .margins("task list", list)
        .bottom_margin("task list", list)
        .rows_on_grid("task list", list)
        .below(
            "task list",
            bounds(window, part::PAGE_HEADER),
            list,
            rhythm::SECTION,
        )
        .same_left("filters and list", &[toolbar, grid])
        .rows_on_grid("filters", toolbar)
        .rows_on_grid("list rows", grid)
        .columns("task list", list);
    // The filters and the list start on the card's keyline and end on the
    // one at its end.
    let padding = surface::padding(cx);
    check
        .padding("filters", list, toolbar, padding)
        .trailing_keyline("filters", list, toolbar, padding)
        .keyline("list rows", list, grid, padding)
        .trailing_keyline("list rows", list, grid, padding);
    let filters: Vec<_> = [
        tasks::id::STATUS,
        tasks::id::PRIORITY,
        tasks::id::ASSIGNEE,
        tasks::id::TAG,
        tasks::id::DUE,
    ]
    .into_iter()
    .filter_map(|id| window.try_find(id))
    .map(|found| found.bounds())
    .collect();
    rows(&mut check, "filters", &filters);
    // Filters that take more than one line are laid on the page's columns:
    // each starts on the card's keyline or where a column starts, and ends
    // on the keyline at the card's end or where a column ends.
    let filters: Vec<_> = [tasks::id::TEXT_FILTER]
        .into_iter()
        .filter_map(|id| window.try_find(id))
        .map(|found| found.bounds())
        .chain(filters)
        .collect();
    if filters
        .iter()
        .any(|filter| filter.top() != filters[0].top())
    {
        for filter in &filters {
            if filter.left() != list.left() + padding.pixels() {
                check.starts_on_column("filters on columns", *filter);
            }
            if filter.right() != list.right() - padding.pixels() {
                check.ends_on_column("filters on columns", *filter);
            }
        }
    }
    // The page's own commands and, on a project's page, its tile.
    let commands: Vec<_> = [part::PAGE_ACTIONS, tasks::id::NEW_TASK]
        .into_iter()
        .filter_map(|id| window.try_find(id))
        .map(|found| found.bounds())
        .collect();
    rows(&mut check, "page commands", &commands);
    // The panel is drawn only while a task is open. On wide windows it sits
    // inline beside the region; on narrow windows it overlays the trailing
    // edge of the region so the list keeps its width.
    if let Some(panel) = window.try_find(panel::id::PANEL) {
        let panel = panel.bounds();
        check.on_grid("task panel", panel);
        if panel.left() == region.right() {
            check.beside("task panel", region, panel, Space::None);
        } else {
            assert_eq!(
                panel.right(),
                region.right(),
                "an overlaid task panel aligns to the page's trailing edge"
            );
            assert_eq!(panel.top(), region.top());
            assert_eq!(panel.bottom(), region.bottom());
        }
        let fields: Vec<_> = [
            panel::id::TITLE,
            "status-field",
            "priority-field",
            "due-field",
            "assignee-field",
            "project-field",
            "tags-field",
            "notes-field",
        ]
        .into_iter()
        .filter_map(|id| window.try_find(id))
        .map(|found| found.bounds())
        .collect();
        check.allow(
            "task panel fields",
            &format!(
                "{FIELD_WITHOUT_HINT}; the title, status, priority, project and tags have none"
            ),
        );
        rows(&mut check, "task panel fields", &fields);
        let commands: Vec<_> = [panel::id::COMPLETE, panel::id::DUPLICATE, panel::id::DELETE]
            .into_iter()
            .filter_map(|id| window.try_find(id))
            .map(|found| found.bounds())
            .collect();
        rows(&mut check, "task panel commands", &commands);
    }
    check
}

fn check_settings(window: &mut Window, cx: &App) -> LayoutCheck {
    let mut check = reading(window);
    shell(&mut check, window, cx, Width::Reading);
    let sections = [
        bounds(window, settings::id::MODE_CARD),
        bounds(window, settings::id::SECTION_APPEARANCE),
        bounds(window, settings::id::SECTION_SHORTCUTS),
        bounds(window, settings::id::SECTION_DATA),
    ];
    let fields: Vec<_> = ["theme-field", "brand-field", "density-field"]
        .into_iter()
        .filter_map(|id| window.try_find(id))
        .map(|found| found.bounds())
        .collect();
    check
        .leading_margin("settings", sections[0])
        .same_left("settings sections", &sections)
        .stack("settings sections", &sections, Steps::of(cx).group)
        .below(
            "settings",
            bounds(window, part::PAGE_HEADER),
            sections[0],
            rhythm::SECTION,
        )
        .same_left("settings fields", &fields);
    for section in &sections {
        check.columns("settings", *section);
    }
    check
}

/// A check of a page that is read: held to the columns of its reading
/// width.
fn reading(window: &Window) -> LayoutCheck {
    let region = region(window);
    let margin = SizeClass::of_width(region.size.width).margin().pixels();
    LayoutCheck::new(region).content_width(READING_WIDTH + margin * 2.)
}

fn check_search(window: &mut Window, cx: &App) -> LayoutCheck {
    let mut check = reading(window);
    shell(&mut check, window, cx, Width::Reading);
    // A search finds projects, tasks or both: whichever cards it drew.
    let cards: Vec<_> = [app::id::RESULT_PROJECTS, app::id::RESULT_TASKS]
        .into_iter()
        .filter_map(|id| window.try_find(id))
        .map(|card| card.bounds())
        .collect();
    assert!(!cards.is_empty(), "the search found something");
    let headings: Vec<_> = window
        .find_all(part::SECTION_HEADING)
        .into_iter()
        .map(|heading| heading.bounds())
        .collect();
    check
        .leading_margin("results", cards[0])
        .same_left("results", &cards)
        .below(
            "results",
            bounds(window, part::PAGE_HEADER),
            headings[0],
            rhythm::SECTION,
        );
    for (heading, card) in headings.iter().zip(&cards) {
        check
            .rows_on_grid("results", *card)
            .columns("results", *card)
            .below("results", *heading, *card, rhythm::HEADING);
    }
    // Each result a row on the rows, on the card's keyline.
    let padding = surface::padding(cx);
    for card_id in [app::id::RESULT_PROJECTS, app::id::RESULT_TASKS] {
        let Some(card) = window.try_find(card_id).map(|found| found.bounds()) else {
            continue;
        };
        let found: Vec<_> = window
            .within(card_id)
            .find_all(app::id::RESULT_ROW)
            .into_iter()
            .map(|found| found.bounds())
            .collect();
        for row in &found {
            check.keyline("result rows", card, *row, padding);
        }
        rows(&mut check, "result rows", &found);
        // What a result is in starts on a column of the page.
        let details: Vec<_> = window
            .within(card_id)
            .find_all(app::id::RESULT_DETAIL)
            .into_iter()
            .map(|found| found.bounds())
            .collect();
        for detail in &details {
            check
                .starts_on_column("result details", *detail)
                .trailing_keyline("result details", card, *detail, padding);
        }
    }
    check
}

/// The new project dialog. A dialog is placed and padded by its component,
/// so what is held to the rule is what Planner put in it: the fields of
/// the form, one under another.
fn check_new_project(window: &Window, cx: &App) -> LayoutCheck {
    let fields = [
        bounds(window, projects::id::NAME),
        bounds(window, "description-field"),
        bounds(window, "colour-field"),
    ];
    // The dialog is centred in the window by its component, so its rows
    // are counted from its own top: what is in it is on the four-pixel rows
    // of the dialog.
    let dialog = bounds(window, "fluent-dialog-surface");
    let mut check = LayoutCheck::new(fields[0].union(&fields[2])).grid_origin(dialog.origin);
    check
        // The step between two fields of a form is the density's.
        .stack("new project fields", &fields, Steps::of(cx).region)
        .same_left("new project fields", &fields);
    check.allow(
        "new project fields",
        "Fluent's Dialog sets its title and Planner's tabs over the first field at its own \
         measures, 125 pixels from its top, and the fields are Fluent's Field, Textarea and \
         RadioGroup at their own heights (76, 82 and 58 here): none is a whole number of base \
         units",
    );
    rows(&mut check, "new project fields", &fields);
    check
}

/// A window with no workspace in it, opening one or failing to: the page
/// is the whole window under the bar, and `id` is what it holds, inside its
/// margins.
fn check_state(window: &Window, id: &'static str) -> LayoutCheck {
    let region = region(window);
    let mut check = LayoutCheck::new(region);
    let state = bounds(window, id);
    check
        .on_grid("page", region)
        .margins(id, state)
        .top_margin(id, state)
        .bottom_margin(id, state);
    check
}

/// Every view of one window, each with its check.
fn views(
    cx: &mut TestAppContext,
    viewport: Size<Pixels>,
    density: Density,
) -> Vec<(&'static str, LayoutCheck)> {
    let home = tempfile::tempdir().expect("a temporary directory");
    let launched = launch(cx, &home.path().join("workspace.json"), viewport);
    let mut views = Vec::new();
    // Before the file is read the window says it is opening.
    on(cx, &launched, |window, cx| window.render_frame(cx));
    views.push((
        "loading",
        on(cx, &launched, |window, _| {
            check_state(window, app::id::LOADING)
        }),
    ));
    settle(cx, &launched);
    // The density is a setting, changed the way Settings changes it.
    let store = on(cx, &launched, |_, cx| {
        let planner = launched.planner.read(cx);
        planner.store().expect("the workspace is open").clone()
    });
    on(cx, &launched, |_, cx| {
        store.update(cx, |store, cx| {
            store.edit_settings(cx, |settings| settings.set_density(density));
        });
    });
    settle(cx, &launched);

    go(cx, &launched, Route::Overview);
    let planner = launched.planner.clone();
    views.push((
        "overview",
        on(cx, &launched, |window, cx| {
            check_overview(window, cx, &planner)
        }),
    ));
    views.push((
        "title bar",
        on(cx, &launched, |window, _| check_title_bar(window)),
    ));

    go(cx, &launched, Route::Tasks(Scope::All));
    views.push((
        "task list",
        on(cx, &launched, |window, cx| {
            check_tasks(window, cx, Rows::Some)
        }),
    ));

    let first = on(cx, &launched, |_, cx| {
        let tasks = planner.read(cx).tasks().expect("the workspace is open");
        tasks.read(cx).shown()[0]
    });
    on(cx, &launched, |window, cx| {
        window
            .within(tasks::row_part(tasks::id::ROW, first))
            .click(tasks::id::column::TITLE, cx);
    });
    settle(cx, &launched);
    views.push((
        "task detail",
        on(cx, &launched, |window, cx| {
            check_tasks(window, cx, Rows::Some)
        }),
    ));
    views.push((
        "title bar beside the task panel",
        on(cx, &launched, |window, _| check_title_bar(window)),
    ));
    on(cx, &launched, |window, cx| window.press("escape", cx));
    settle(cx, &launched);

    // A list no task is left in: the empty state takes the grid's place.
    let tasks = on(cx, &launched, |_, cx| {
        let tasks = planner.read(cx).tasks().expect("the workspace is open");
        tasks.clone()
    });
    on(cx, &launched, |window, cx| {
        tasks.update(cx, |tasks, cx| tasks.filter_by_text("zzzz", window, cx));
    });
    settle(cx, &launched);
    views.push((
        "empty list",
        on(cx, &launched, |window, cx| {
            check_tasks(window, cx, Rows::None)
        }),
    ));
    on(cx, &launched, |window, cx| {
        tasks.update(cx, |tasks, cx| tasks.clear_filters(window, cx));
    });

    // A project's page: a breadcrumb over the title, a tile beside it and
    // three commands.
    let project = on(cx, &launched, |_, cx| {
        let mut projects = store.read(cx).document().projects();
        projects.next().expect("the sample has projects").id()
    });
    go(cx, &launched, Route::Tasks(Scope::Project(project)));
    views.push((
        "project",
        on(cx, &launched, |window, cx| {
            check_tasks(window, cx, Rows::Some)
        }),
    ));

    // Put focus in the window before pressing a shortcut. When navigation is
    // docked, click a navigation row; when folded, click the page title.
    on(cx, &launched, |window, cx| {
        if window
            .try_find(app::id::nav_row(Route::Tasks(Scope::All)))
            .is_some()
        {
            window.click(app::id::nav_row(Route::Tasks(Scope::All)), cx);
        } else {
            window.click(part::PAGE_TITLE, cx);
        }
        window.pointer_move(point(px(0.), px(0.)), None, cx);
    });
    settle(cx, &launched);
    go(cx, &launched, Route::Tasks(Scope::Project(project)));
    let new_project = shortcuts::keystroke(Command::NewProject.default_chord());
    on(cx, &launched, |window, cx| window.press(&new_project, cx));
    settle(cx, &launched);
    views.push((
        "new project",
        on(cx, &launched, |window, cx| check_new_project(window, cx)),
    ));
    on(cx, &launched, |window, cx| window.press("escape", cx));
    settle(cx, &launched);

    go(cx, &launched, Route::Settings);
    views.push((
        "settings",
        on(cx, &launched, |window, cx| check_settings(window, cx)),
    ));

    // Put focus in the window: the search shortcut needs it there.
    on(cx, &launched, |window, cx| {
        if window
            .try_find(app::id::nav_row(Route::Tasks(Scope::All)))
            .is_some()
        {
            window.click(app::id::nav_row(Route::Tasks(Scope::All)), cx);
        } else {
            window.click(part::PAGE_TITLE, cx);
        }
        window.pointer_move(point(px(0.), px(0.)), None, cx);
    });
    settle(cx, &launched);
    let search = shortcuts::keystroke(Command::Search.default_chord());
    on(cx, &launched, |window, cx| window.press(&search, cx));
    settle(cx, &launched);
    on(cx, &launched, |window, cx| window.input("budget", cx));
    settle(cx, &launched);
    views.push((
        "search",
        on(cx, &launched, |window, cx| check_search(window, cx)),
    ));
    views
}

/// Fails with every place any view breaks the rule.
fn assert_views(size: &str, views: &[(&'static str, LayoutCheck)]) {
    assert_failures(failures(size, views));
}

/// What any of `views` breaks, each named by the window and the view.
fn failures(size: &str, views: &[(&'static str, LayoutCheck)]) -> Vec<String> {
    views
        .iter()
        .flat_map(|(view, check)| {
            check.failures().into_iter().map(move |failure| {
                format!("{size} window, {view} ({:?}): {failure}", check.class())
            })
        })
        .collect()
}

fn assert_failures(failures: Vec<String>) {
    assert!(
        failures.is_empty(),
        "Planner's layout breaks the rule in {} place(s):\n  {}",
        failures.len(),
        failures.join("\n  ")
    );
}

#[gpui::test]
fn every_view_is_on_the_rule_at_every_window_size(cx: &mut TestAppContext) {
    // Every window before failing, so that a failure lists all of them.
    let mut found = Vec::new();
    for (name, viewport) in windows() {
        let views = views(cx, viewport, Density::Comfortable);
        found.extend(failures(name, &views));
    }
    assert_failures(found);
}

#[gpui::test]
fn a_window_with_no_workspace_is_on_the_rule(cx: &mut TestAppContext) {
    for (name, viewport) in windows() {
        let home = tempfile::tempdir().expect("a temporary directory");
        let path = home.path().join("workspace.json");
        std::fs::write(&path, "{ \"this is\": not a workspace").expect("the file is written");
        let launched = launch(cx, &path, viewport);
        settle(cx, &launched);
        let check = on(cx, &launched, |window, _| {
            check_state(window, app::id::LOAD_FAILED)
        });
        assert_views(name, &[("load error", check)]);
    }
}

#[gpui::test]
fn every_view_is_on_the_rule_at_the_compact_density(cx: &mut TestAppContext) {
    let views = views(cx, layout::window_default(), Density::Compact);
    // The density is the app's, not the window's: put it back for the
    // tests that run after this one in the same process.
    cx.update(|cx| ActiveDensity::set(Density::Comfortable, cx));
    assert_views("compact", &views);
}

/// The observed element that reaches furthest outside its page or window.
/// A right-aligned overlay that is too wide spills past the left edge.
fn sideways_overflow(window: &Window) -> Option<(String, Pixels)> {
    let limit = window.viewport_size().width;
    let content_id = ElementId::from(part::CONTENT);
    let content_right = window
        .try_find(part::CONTENT)
        .map_or(limit, |found| found.bounds().right());
    window
        .elements()
        .iter()
        .filter_map(|observed| {
            let in_content = observed
                .path()
                .split_last()
                .is_some_and(|(_, ancestors)| ancestors.contains(&content_id));
            let edge = if in_content { content_right } else { limit };
            let by = (observed.bounds().right() - edge).max(-observed.bounds().left());
            (by > px(0.5)).then(|| (format!("{:?}", observed.path().last()), by))
        })
        .max_by(|a, b| f32::from(a.1).total_cmp(&f32::from(b.1)))
}

#[gpui::test]
fn no_view_scrolls_sideways_at_the_smallest_window(cx: &mut TestAppContext) {
    check_viewport(cx, layout::window_minimum());
}

#[gpui::test]
fn phone_views_fit_the_viewport(cx: &mut TestAppContext) {
    for (width, height) in [(320., 568.), (390., 844.), (480., 800.), (568., 320.)] {
        check_viewport(cx, size(px(width), px(height)));
    }
}

fn check_viewport(cx: &mut TestAppContext, viewport: Size<Pixels>) {
    // The app shows the path of its file, so a short temporary directory on
    // one machine must not hide what a long one breaks on another.
    let home = tempfile::tempdir().expect("a temporary directory");
    let folder = home.path().join("workspace-".repeat(10));
    std::fs::create_dir(&folder).expect("the folder is made");
    let launched = launch(cx, &folder.join("workspace.json"), viewport);
    let mut overflowing = Vec::new();
    let mut check = |name: &str, cx: &mut TestAppContext| {
        on(cx, &launched, |window, _| {
            check_mode_clearance(window);
            if let Some((id, by)) = sideways_overflow(window) {
                overflowing.push(format!(
                    "{name}: {id} extends {:?} outside the viewport",
                    by
                ));
            }
        });
    };

    // Loading state
    on(cx, &launched, |window, cx| window.render_frame(cx));
    check("loading", cx);
    settle(cx, &launched);

    // Overview
    go(cx, &launched, Route::Overview);
    check("overview", cx);

    // Task list & task detail panel
    go(cx, &launched, Route::Tasks(Scope::All));
    check("task list", cx);
    let planner = launched.planner.clone();
    let first = on(cx, &launched, |_, cx| {
        planner
            .read(cx)
            .tasks()
            .expect("the workspace is open")
            .read(cx)
            .shown()[0]
    });
    on(cx, &launched, |window, cx| {
        window
            .within(tasks::row_part(tasks::id::ROW, first))
            .click(tasks::id::column::TITLE, cx);
    });
    settle(cx, &launched);
    check("task detail", cx);
    on(cx, &launched, |window, cx| window.press("escape", cx));
    settle(cx, &launched);

    // Empty list
    let tasks = on(cx, &launched, |_, cx| {
        planner
            .read(cx)
            .tasks()
            .expect("the workspace is open")
            .clone()
    });
    on(cx, &launched, |window, cx| {
        tasks.update(cx, |tasks, cx| tasks.filter_by_text("zzzz", window, cx));
    });
    settle(cx, &launched);
    check("empty list", cx);
    on(cx, &launched, |window, cx| {
        tasks.update(cx, |tasks, cx| tasks.clear_filters(window, cx));
    });

    // Project view & new-project dialog
    let store = on(cx, &launched, |_, cx| {
        planner
            .read(cx)
            .store()
            .expect("the workspace is open")
            .clone()
    });
    let project = on(cx, &launched, |_, cx| {
        store
            .read(cx)
            .document()
            .projects()
            .next()
            .expect("the sample has projects")
            .id()
    });
    go(cx, &launched, Route::Tasks(Scope::Project(project)));
    check("project", cx);
    on(cx, &launched, |window, cx| {
        window.click(part::PAGE_TITLE, cx);
        window.pointer_move(point(px(0.), px(0.)), None, cx);
    });
    settle(cx, &launched);
    let new_project = shortcuts::keystroke(Command::NewProject.default_chord());
    on(cx, &launched, |window, cx| window.press(&new_project, cx));
    settle(cx, &launched);
    check("new project", cx);
    on(cx, &launched, |window, cx| window.press("escape", cx));
    settle(cx, &launched);

    // Settings
    go(cx, &launched, Route::Settings);
    check("settings", cx);

    // Search results
    on(cx, &launched, |window, cx| {
        window.click(part::PAGE_TITLE, cx);
        window.pointer_move(point(px(0.), px(0.)), None, cx);
    });
    settle(cx, &launched);
    let search = shortcuts::keystroke(Command::Search.default_chord());
    on(cx, &launched, |window, cx| window.press(&search, cx));
    settle(cx, &launched);
    on(cx, &launched, |window, cx| window.input("budget", cx));
    settle(cx, &launched);
    check("search", cx);

    go(cx, &launched, Route::Settings);
    on(cx, &launched, |window, cx| {
        window.click(settings::id::MODE, cx)
    });
    settle(cx, &launched);
    assert_eq!(
        on(cx, &launched, |_, cx| store.read(cx).mode()),
        planner_core::WorkspaceMode::Personal
    );
    on(cx, &launched, |_, cx| {
        store.update(cx, |store, cx| {
            store.edit_settings(cx, |settings| settings.set_profile_name(&"W".repeat(80)));
        });
    });
    settle(cx, &launched);
    check("personal inbox", cx);
    go(cx, &launched, Route::Overview);
    check("personal overview", cx);
    go(cx, &launched, Route::Settings);
    check("personal settings", cx);

    // Load error view
    let bad = tempfile::tempdir().expect("a temporary directory");
    let bad_folder = bad.path().join("workspace-".repeat(10));
    std::fs::create_dir(&bad_folder).expect("the folder is made");
    let bad_path = bad_folder.join("workspace.json");
    std::fs::write(&bad_path, "{ \"this is\": not a workspace").expect("the file is written");
    let failed = launch(cx, &bad_path, viewport);
    settle(cx, &failed);
    on(cx, &failed, |window, _| {
        if let Some((id, by)) = sideways_overflow(window) {
            overflowing.push(format!(
                "load error: {id} extends {:?} outside the viewport",
                by
            ));
        }
    });

    assert!(
        overflowing.is_empty(),
        "Planner view(s) overflow horizontally at {:?}:\n  {}",
        viewport,
        overflowing.join("\n  ")
    );
}

/// Where Settings drew the path of the workspace file.
struct DrawnPath {
    path: Bounds<Pixels>,
    /// The card's description, which the path is lined up with.
    description: Bounds<Pixels>,
    card: Bounds<Pixels>,
    line_height: Pixels,
    /// The lines of the link to the design system, by their underlines.
    link: Vec<Bounds<Pixels>>,
    overflow: Option<(String, Pixels)>,
}

/// Draws Settings alone over the workspace file `path`. The file is only
/// named, never read or written, so the path is the same on every machine.
fn draw_path(
    cx: &mut TestAppContext,
    path: &str,
    viewport: Size<Pixels>,
    text_scale: f32,
    direction: LayoutDirection,
) -> DrawnPath {
    cx.update(|cx| {
        direction.set_global(cx);
        FluentTheme::update(|theme| theme.set_text_scale(text_scale), cx);
    });
    let storage = Storage::at(path);
    let window: AnyWindowHandle = cx
        .open_window(viewport, |window, cx| {
            let store =
                cx.new(|cx| Store::new(Workspace::new(), Some(storage), today(), false, cx));
            let screen = cx.new(|cx| SettingsScreen::new(&store, window, cx));
            Root::new(screen, window, cx)
        })
        .into();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let drawn = window.find(settings::id::DATA_FILE);
        assert_eq!(drawn.value(), Some(path), "a screen reader gets it all");
        DrawnPath {
            path: drawn.bounds(),
            description: inside(
                window,
                "workspace-file-card",
                settingscard::part::DESCRIPTION,
            ),
            card: inside(window, "workspace-file-card", settingscard::part::ROW),
            line_height: cx.fluent().typography.caption_1.line_height,
            link: {
                let link = window.within("fluent-link");
                let first = link.find(link::part::UNDERLINE).bounds();
                let rest = (1..).map_while(|line: usize| {
                    link.try_find((link::part::UNDERLINE, line))
                        .map(|found| found.bounds())
                });
                std::iter::once(first).chain(rest).collect()
            },
            overflow: sideways_overflow(window),
        }
    })
    .expect("the window is open")
}

#[gpui::test]
fn a_long_data_file_path_wraps_inside_its_card(cx: &mut TestAppContext) {
    cx.update(|cx| gpui_fluent_ui::init(cx).expect("the library starts"));
    const SHORT: &str = "/p/workspace.json";
    let phone = size(px(320.), px(568.));
    // One path with nowhere to break but between its characters, and two
    // with the usual few places.
    let unbroken = format!("/{}/workspace.json", "w".repeat(300));
    let folders = format!("/home/{}workspace.json", "a-long-folder-name/".repeat(16));
    let windows = format!(
        r"C:\Users\{}workspace.json",
        r"A long folder name\".repeat(16)
    );

    // The path is in a monospaced face: one line of it measures all.
    let short = draw_path(cx, SHORT, phone, 1., LayoutDirection::Ltr);
    let character = short.path.size.width / SHORT.len() as f32;

    let mut cases = Vec::new();
    for viewport in [phone, layout::window_default()] {
        for direction in [LayoutDirection::Ltr, LayoutDirection::Rtl] {
            for scale in [1., 2.] {
                cases.push((viewport, direction, scale, unbroken.as_str()));
            }
        }
    }
    cases.push((phone, LayoutDirection::Ltr, 1., folders.as_str()));
    cases.push((phone, LayoutDirection::Ltr, 1., windows.as_str()));

    let mut found = Vec::new();
    for (viewport, direction, scale, path) in cases {
        let drawn = draw_path(cx, path, viewport, scale, direction);
        let at = format!(
            "{:?}, {direction:?}, {scale}x, {}",
            viewport.width,
            &path[..12]
        );
        let column = drawn.description;
        if drawn.path.left() < column.left() - px(0.5)
            || drawn.path.right() > column.right() + px(0.5)
        {
            found.push(format!("{at}: {:?} leaves {column:?}", drawn.path));
        }
        let lines = drawn.path.size.height / drawn.line_height;
        let room = drawn.path.size.width * lines;
        let needed = character * scale * path.len() as f32;
        if room < needed * 0.98 {
            found.push(format!("{at}: {lines} lines hold {room:?} of {needed:?}"));
        }
        if drawn.path.bottom() > drawn.card.bottom() {
            found.push(format!("{at}: the card cuts the last line"));
        }
        for line in &drawn.link {
            if line.left() < px(0.) || line.right() > viewport.width {
                found.push(format!("{at}: the link's {line:?} leaves the window"));
            }
        }
        // At twice the text size the theme's options are too wide for a phone,
        // whatever the path is.
        if (scale == 1. || viewport.width > phone.width)
            && let Some((id, by)) = drawn.overflow
        {
            found.push(format!("{at}: {id} is {by:?} outside the window"));
        }
    }
    assert!(found.is_empty(), "{}", found.join("\n"));
}

#[gpui::test]
fn a_short_data_file_path_is_one_line_at_the_reading_start(cx: &mut TestAppContext) {
    cx.update(|cx| gpui_fluent_ui::init(cx).expect("the library starts"));
    for direction in [LayoutDirection::Ltr, LayoutDirection::Rtl] {
        let drawn = draw_path(
            cx,
            "/p/workspace.json",
            size(px(320.), px(568.)),
            1.,
            direction,
        );
        assert_eq!(drawn.path.size.height, drawn.line_height);
        assert!(drawn.path.size.width < drawn.description.size.width);
        match direction {
            LayoutDirection::Ltr => {
                assert_eq!(drawn.path.left(), drawn.description.left());
            }
            LayoutDirection::Rtl => {
                assert_eq!(drawn.path.right(), drawn.description.right());
            }
        }
    }
}
