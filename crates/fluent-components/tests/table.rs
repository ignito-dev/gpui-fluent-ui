//! UI integration tests for [`fluent_components::Table`].
//!
//! A table holds no state: the rows, their order, the sort and which rows
//! are selected are the caller's, and a press on a header, a row or a
//! selection control only reports what it asks for. The fixture here is such
//! a caller, which takes what the table asks for.

mod common;

use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use std::rc::Rc;

use common::{announced, mount, on, painted_boxes};
use fluent_components::table::part;
use fluent_components::{
    Button, FluentSize, IconName, Sizable as _, Table, TableCell, TableCellLayout, TableColumn,
    TableRow, TableRowAppearance, TableSelectionType, TableSize, TableSort, TableSortDirection,
    change_control_size,
};
use fluent_theme::ActiveFluentTheme as _;
use gpui_kit::test::{TestEventExt as _, TestQueryExt as _, TestWindowExt as _};
use gpui_kit::{
    AnyWindowHandle, App, Bounds, ElementId, Hsla, InteractiveElement as _, IntoElement as _,
    MouseButton, ParentElement as _, Pixels, Role, Size, StatefulInteractiveElement as _,
    Styled as _, TestAppContext, Window, div, px, size,
};

const VIEWPORT: Size<Pixels> = size(px(900.), px(800.));

/// The width of the box the fixture's table is in.
const WIDTH: Pixels = px(480.);

/// The ids of the fixture's two columns.
const FILE: &str = "file";
const AUTHOR: &str = "author";

/// The text of the cell that wraps in a fixture with a long text.
const LONG: &str = "A file whose name is long enough to wrap over several lines of its column";

/// What a test's table is.
#[derive(Clone, Copy)]
struct Config {
    rows: usize,
    size: TableSize,
    selection: Option<TableSelectionType>,
    subtle: bool,
    /// Edit and More actions in each row's File cell.
    actions: bool,
    actions_visible: bool,
    author_sortable: bool,
    file_width: Option<Pixels>,
    /// The second row's File text wraps.
    long: bool,
    /// The rows report a press.
    clickable: bool,
    /// The caller listens to the table.
    listens: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            rows: 3,
            size: TableSize::Medium,
            selection: None,
            subtle: false,
            actions: false,
            actions_visible: false,
            author_sortable: false,
            file_width: None,
            long: false,
            clickable: false,
            listens: true,
        }
    }
}

struct Mounted {
    window: AnyWindowHandle,
    sort: Rc<Cell<Option<TableSort>>>,
    selected: Rc<RefCell<BTreeSet<usize>>>,
    sorts: Rc<RefCell<Vec<TableSort>>>,
    /// Each row's report: its index and the selection it asked for.
    selections: Rc<RefCell<Vec<(usize, bool)>>>,
    select_all: Rc<RefCell<Vec<bool>>>,
    clicks: Rc<RefCell<Vec<usize>>>,
    presses: Rc<RefCell<Vec<ElementId>>>,
    outer_clicks: Rc<Cell<usize>>,
}

fn mount_table(cx: &mut TestAppContext, config: Config) -> Mounted {
    let sort = Rc::new(Cell::new(None));
    let selected = Rc::new(RefCell::new(BTreeSet::new()));
    let sorts = Rc::new(RefCell::new(Vec::new()));
    let selections = Rc::new(RefCell::new(Vec::new()));
    let select_all = Rc::new(RefCell::new(Vec::new()));
    let clicks = Rc::new(RefCell::new(Vec::new()));
    let presses = Rc::new(RefCell::new(Vec::new()));
    let outer_clicks = Rc::new(Cell::new(0));
    let window = mount(cx, VIEWPORT, {
        let (sort, selected, sorts) = (sort.clone(), selected.clone(), sorts.clone());
        let (selections, select_all) = (selections.clone(), select_all.clone());
        let (clicks, presses, outer_clicks) =
            (clicks.clone(), presses.clone(), outer_clicks.clone());
        move |_, _| {
            let file = TableColumn::new(FILE, "File").sortable(true);
            let rows = (0..config.rows).map(|index| {
                let text = if config.long && index == 1 {
                    LONG.to_string()
                } else {
                    format!("File {index}")
                };
                let mut file = TableCell::from(
                    TableCellLayout::new(text)
                        .icon(IconName::Document)
                        .description("Finance team"),
                );
                if config.actions {
                    let button = |id: ElementId, icon: IconName| {
                        let presses = presses.clone();
                        // A button with a fill of its own, so that one shown
                        // paints a box and one at no opacity paints none.
                        Button::new(id.clone())
                            .icon(icon)
                            .accessibility_label(id.to_string())
                            .on_click(move |_, _, _| presses.borrow_mut().push(id.clone()))
                    };
                    file = file
                        .actions([
                            button(edit(index), IconName::Edit),
                            button(more(index), IconName::MoreHorizontal),
                        ])
                        .actions_visible(config.actions_visible);
                }
                let is_selected = selected.borrow().contains(&index);
                let mut row = TableRow::new(row(index))
                    .cell(file)
                    .cell(format!("Author {index}"))
                    .selected(is_selected)
                    .with_appearance(if is_selected {
                        TableRowAppearance::Brand
                    } else {
                        TableRowAppearance::None
                    });
                if config.listens {
                    let (selections, selected) = (selections.clone(), selected.clone());
                    row = row.on_select_change(move |asked, window, _| {
                        selections.borrow_mut().push((index, *asked));
                        let mut kept = selected.borrow_mut();
                        if *asked {
                            if config.selection == Some(TableSelectionType::Radio) {
                                kept.clear();
                            }
                            kept.insert(index);
                        } else {
                            kept.remove(&index);
                        }
                        window.refresh();
                    });
                }
                if config.clickable {
                    let clicks = clicks.clone();
                    row = row.on_click(move |_, _, _| clicks.borrow_mut().push(index));
                }
                row
            });
            let mut table = Table::new("table")
                .accessibility_label("Files")
                .column(match config.file_width {
                    Some(width) => file.with_width(width),
                    None => file,
                })
                .column(TableColumn::new(AUTHOR, "Author").sortable(config.author_sortable))
                .rows(rows)
                .with_table_size(config.size)
                .sort(sort.get());
            if let Some(kind) = config.selection {
                table = table.selection_cell(kind).subtle_selection(config.subtle);
            }
            if config.listens {
                let (sorts, sort) = (sorts.clone(), sort.clone());
                let (select_all, selected) = (select_all.clone(), selected.clone());
                table = table
                    .on_sort_change(move |asked, window, _| {
                        sorts.borrow_mut().push(*asked);
                        sort.set(Some(*asked));
                        window.refresh();
                    })
                    .on_select_all_change(move |asked, window, _| {
                        select_all.borrow_mut().push(*asked);
                        *selected.borrow_mut() = if *asked {
                            (0..config.rows).collect()
                        } else {
                            BTreeSet::new()
                        };
                        window.refresh();
                    });
            }
            let outer_clicks = outer_clicks.clone();
            vec![
                Button::new("before").label("Before").into_any_element(),
                div()
                    .id("outer")
                    .w(WIDTH)
                    // A clickable box around the table, as a card the table
                    // is in would be.
                    .on_click(move |_, _, _| outer_clicks.set(outer_clicks.get() + 1))
                    .child(table)
                    .into_any_element(),
                Button::new("after").label("After").into_any_element(),
            ]
        }
    });
    Mounted {
        window,
        sort,
        selected,
        sorts,
        selections,
        select_all,
        clicks,
        presses,
        outer_clicks,
    }
}

/// Runs `act` in the window and draws what it left: once for the act, and
/// once more for whatever the act deferred.
fn act(cx: &mut TestAppContext, mounted: &Mounted, act: impl FnOnce(&mut Window, &mut App)) {
    on(cx, mounted.window, |window, cx| {
        act(window, cx);
        window.render_frame(cx);
    });
    on(cx, mounted.window, |window, cx| window.render_frame(cx));
}

/// Presses each of `keys` in turn, with a frame after each.
fn press(cx: &mut TestAppContext, mounted: &Mounted, keys: &[&str]) {
    for key in keys {
        act(cx, mounted, |window, cx| window.press(key, cx));
    }
}

/// Moves keyboard focus from the button before the table to what follows it.
fn tab_in(cx: &mut TestAppContext, mounted: &Mounted) {
    act(cx, mounted, |window, cx| window.click("before", cx));
    press(cx, mounted, &["tab"]);
}

fn row(index: usize) -> ElementId {
    ElementId::Name(format!("row-{index}").into())
}

fn edit(index: usize) -> ElementId {
    ElementId::Name(format!("edit-{index}").into())
}

fn more(index: usize) -> ElementId {
    ElementId::Name(format!("more-{index}").into())
}

fn cell(window: &mut Window, index: usize, column: &'static str) -> Bounds<Pixels> {
    window.within(row(index)).find(column).bounds()
}

fn header_cell(window: &mut Window, column: &'static str) -> Bounds<Pixels> {
    window.within(part::HEADER).find(column).bounds()
}

fn has_sort_icon(window: &mut Window, column: &'static str) -> bool {
    window
        .within(part::HEADER)
        .within(column)
        .try_find(part::SORT_ICON)
        .is_some()
}

fn is_filled(window: &Window, bounds: Bounds<Pixels>, color: Hsla) -> bool {
    painted_boxes(window)
        .iter()
        .any(|painted| painted.bounds == bounds && painted.has_background(color))
}

/// Whether the row at `index` draws its actions: GPUI paints nothing of an
/// element at no opacity, so a painted button is a shown one.
fn shows_actions(window: &mut Window, index: usize) -> bool {
    let button = window.find(edit(index)).bounds();
    painted_boxes(window)
        .iter()
        .any(|painted| painted.bounds == button)
}

/// Whether the row at `index` draws its selection control.
fn shows_selection(window: &mut Window, index: usize) -> bool {
    let control = window.within(row(index)).find(part::SELECT).bounds();
    painted_boxes(window)
        .iter()
        .any(|painted| control.contains(&painted.bounds.origin))
}

// ---------------------------------------------------------------------------
// Structure and what assistive technology is told.
// ---------------------------------------------------------------------------

#[gpui_kit::test]
fn a_table_is_a_header_and_a_row_for_each_of_the_callers_rows(cx: &mut TestAppContext) {
    let mounted = mount_table(cx, Config::default());
    on(cx, mounted.window, |window, _| {
        let table = window.find("table");
        assert_eq!(table.role(), Some(Role::Table));
        assert_eq!(table.label(), Some("Files"));
        assert_eq!(window.find(part::HEADER).role(), Some(Role::RowGroup));
        assert_eq!(window.find(part::BODY).role(), Some(Role::RowGroup));
        assert_eq!(window.find(part::HEADER_ROW).role(), Some(Role::Row));
        for index in 0..3 {
            assert_eq!(window.find(row(index)).role(), Some(Role::Row));
            for column in [FILE, AUTHOR] {
                let cell = window.within(row(index)).find(column);
                assert_eq!(cell.role(), Some(Role::Cell));
            }
        }
        assert!(window.try_find(row(3)).is_none());
        for column in [FILE, AUTHOR] {
            let header = window.within(part::HEADER).find(column);
            assert_eq!(header.role(), Some(Role::ColumnHeader));
        }
        // No selection column unless asked for.
        assert!(window.try_find(part::SELECTION).is_none());
        assert!(window.try_find(part::HEADER_SELECTION).is_none());
        assert_eq!(window.find_all_by_role(Role::Row).len(), 4);
    });
}

// AccessKit counts rows and columns from 0, and the platforms add one.
#[gpui_kit::test]
fn a_screen_reader_hears_each_header_and_where_each_cell_is(cx: &mut TestAppContext) {
    for (selection, first) in [(Some(TableSelectionType::Checkbox), 1), (None, 0)] {
        let mounted = mount_table(
            cx,
            Config {
                selection,
                ..Config::default()
            },
        );
        let nodes = announced(cx, mounted.window);
        let with_role = |role: &str| -> Vec<&serde_json::Value> {
            nodes
                .iter()
                .map(|(_, aria)| aria)
                .filter(|aria| aria["role"] == role)
                .collect()
        };
        let mut headers: Vec<(Option<&str>, Option<u64>)> = with_role("ColumnHeader")
            .into_iter()
            .map(|aria| (aria["label"].as_str(), aria["column_index"].as_u64()))
            .collect();
        headers.sort_by_key(|(_, column)| *column);
        let mut expected = vec![
            (Some("File"), Some(first)),
            (Some("Author"), Some(first + 1)),
        ];
        if first == 1 {
            expected.insert(0, (None, Some(0)));
        }
        assert_eq!(headers, expected);

        let mut rows: Vec<Option<u64>> = with_role("Row")
            .into_iter()
            .map(|aria| aria["row_index"].as_u64())
            .collect();
        rows.sort();
        assert_eq!(rows, [Some(0), Some(1), Some(2), Some(3)]);

        let mut columns: Vec<Option<u64>> = with_role("Cell")
            .into_iter()
            .map(|aria| aria["column_index"].as_u64())
            .collect();
        columns.sort();
        columns.dedup();
        let expected: Vec<Option<u64>> = (0..first + 2).map(Some).collect();
        assert_eq!(columns, expected);
    }
}

// A cell is named by its layout's text and description, or by its text; a
// row by its cells' names.
#[gpui_kit::test]
fn a_cell_and_its_row_are_named_by_what_the_cells_hold(cx: &mut TestAppContext) {
    let mounted = mount_table(cx, Config::default());
    on(cx, mounted.window, |window, _| {
        let file = window.within(row(1)).find(FILE);
        assert_eq!(file.label(), Some("File 1, Finance team"));
        let author = window.within(row(1)).find(AUTHOR);
        assert_eq!(author.label(), Some("Author 1"));
        assert_eq!(
            window.find(row(1)).label(),
            Some("File 1, Finance team, Author 1")
        );
    });
}

#[gpui_kit::test]
fn a_cell_of_an_element_is_named_by_its_label(cx: &mut TestAppContext) {
    let window = mount(cx, VIEWPORT, |_, _| {
        vec![
            Table::new("table")
                .column(TableColumn::new(FILE, "File"))
                .column(TableColumn::new(AUTHOR, "Author"))
                .row(
                    TableRow::new("only")
                        .cell(TableCell::new(div().child("Unnamed")))
                        .cell(TableCell::new(div().child("Bar")).accessibility_label("A bar")),
                )
                .w(WIDTH)
                .into_any_element(),
        ]
    });
    on(cx, window, |window, _| {
        assert_eq!(window.within("only").find(FILE).label(), None);
        assert_eq!(window.within("only").find(AUTHOR).label(), Some("A bar"));
        assert_eq!(window.find("only").label(), Some("A bar"));
    });
}

#[gpui_kit::test]
fn a_header_is_named_by_its_label_where_its_title_is_not_enough(cx: &mut TestAppContext) {
    let window = mount(cx, VIEWPORT, |_, _| {
        vec![
            Table::new("table")
                .column(TableColumn::new(FILE, "").accessibility_label("Actions"))
                .w(WIDTH)
                .into_any_element(),
        ]
    });
    on(cx, window, |window, _| {
        let header = window.within(part::HEADER).find(FILE);
        assert_eq!(header.label(), Some("Actions"));
    });
}

#[gpui_kit::test]
fn a_row_of_a_table_with_a_selection_column_says_whether_it_is_selected(cx: &mut TestAppContext) {
    let mounted = mount_table(
        cx,
        Config {
            selection: Some(TableSelectionType::Checkbox),
            ..Config::default()
        },
    );
    mounted.selected.borrow_mut().insert(1);
    act(cx, &mounted, |window, _| window.refresh());
    on(cx, mounted.window, |window, _| {
        assert_eq!(window.find(row(1)).selected(), Some(true));
        assert_eq!(window.find(row(0)).selected(), Some(false));
        let select = window.within(row(1)).find(part::SELECT);
        assert_eq!(select.role(), Some(Role::CheckBox));
        assert_eq!(select.label(), Some("Select row"));
        assert_eq!(select.checked(), Some(true));
        assert_eq!(
            window.find(part::SELECT_ALL).label(),
            Some("Select all rows")
        );
    });
}

#[gpui_kit::test]
fn a_table_without_a_selection_column_says_nothing_of_selection(cx: &mut TestAppContext) {
    let mounted = mount_table(cx, Config::default());
    on(cx, mounted.window, |window, _| {
        assert_eq!(window.find(row(1)).selected(), None);
    });
}

#[gpui_kit::test]
fn a_sortable_header_is_a_button_and_one_that_is_not_is_not(cx: &mut TestAppContext) {
    let mounted = mount_table(cx, Config::default());
    on(cx, mounted.window, |window, _| {
        let file = window
            .within(part::HEADER)
            .within(FILE)
            .find(part::SORT_BUTTON);
        assert_eq!(file.role(), Some(Role::Button));
        assert_eq!(file.label(), Some("File"));
        let author = window
            .within(part::HEADER)
            .within(AUTHOR)
            .find(part::SORT_BUTTON);
        assert_ne!(author.role(), Some(Role::Button));
    });
}

// ---------------------------------------------------------------------------
// Layout.
// ---------------------------------------------------------------------------

#[gpui_kit::test]
fn rows_are_at_least_as_tall_as_the_size_says(cx: &mut TestAppContext) {
    for (size, header, plain, described) in [
        (TableSize::Medium, px(33.), px(45.), px(45.)),
        // A text with a description under it is 36px, over the small and
        // extra-small tiers' cells: the row grows to it.
        (TableSize::Small, px(33.), px(35.), px(37.)),
        // No lines under the rows of the smallest tier.
        (TableSize::ExtraSmall, px(32.), px(24.), px(36.)),
    ] {
        let window = mount(cx, VIEWPORT, move |_, _| {
            vec![
                Table::new("table")
                    .column(TableColumn::new(FILE, "File"))
                    .row(TableRow::new("plain").cell("Plain"))
                    .row(
                        TableRow::new("described")
                            .cell(TableCellLayout::new("Described").description("Finance team")),
                    )
                    .with_table_size(size)
                    .w(WIDTH)
                    .into_any_element(),
            ]
        });
        on(cx, window, |window, _| {
            for (id, wanted) in [
                (part::HEADER_ROW, header),
                ("plain", plain),
                ("described", described),
            ] {
                assert_eq!(
                    window.find(id).bounds().size.height,
                    wanted,
                    "{size:?} {id}"
                );
            }
        });
    }
}

// Only an extra-small table of a compact application has a shorter header, and
// the checkbox that selects every row keeps it 32px.
#[gpui_kit::test]
fn a_compact_applications_extra_small_header_is_24px(cx: &mut TestAppContext) {
    for (tier, size, selection, header) in [
        (FluentSize::Small, TableSize::ExtraSmall, None, 24.),
        (
            FluentSize::Small,
            TableSize::ExtraSmall,
            Some(TableSelectionType::Radio),
            24.,
        ),
        (
            FluentSize::Small,
            TableSize::ExtraSmall,
            Some(TableSelectionType::Checkbox),
            32.,
        ),
        (FluentSize::Small, TableSize::Small, None, 33.),
        (FluentSize::Small, TableSize::Medium, None, 33.),
        (FluentSize::Medium, TableSize::ExtraSmall, None, 32.),
        (FluentSize::Large, TableSize::ExtraSmall, None, 32.),
    ] {
        cx.update(|cx| change_control_size(tier, cx));
        let window = mount(cx, VIEWPORT, move |_, _| {
            let table = Table::new("table")
                .column(TableColumn::new(FILE, "File").sortable(true))
                .row(TableRow::new("plain").cell("Plain"))
                .with_table_size(size)
                .w(WIDTH);
            vec![
                match selection {
                    Some(kind) => table.selection_cell(kind),
                    None => table,
                }
                .into_any_element(),
            ]
        });
        on(cx, window, |window, _| {
            let shown = window.find(part::HEADER_ROW).bounds();
            assert_eq!(
                shown.size.height,
                px(header),
                "{tier:?} {size:?} {selection:?}"
            );
            // The button that sorts is as tall as the header's row.
            let button = window.find(part::SORT_BUTTON).bounds();
            assert_eq!(button.top(), shown.top());
            assert!(button.bottom() >= shown.bottom() - px(1.));
        });
    }
}

#[gpui_kit::test]
fn a_row_grows_to_its_tallest_cell_when_text_wraps(cx: &mut TestAppContext) {
    let mounted = mount_table(
        cx,
        Config {
            long: true,
            ..Config::default()
        },
    );
    on(cx, mounted.window, |window, _| {
        let short = window.find(row(0)).bounds().size.height;
        let long = window.find(row(1)).bounds().size.height;
        assert_eq!(short, px(45.));
        assert!(long > short + px(20.), "{long:?}");
        // Every cell of the row is as tall as the row.
        assert_eq!(
            cell(window, 1, AUTHOR).size.height,
            cell(window, 1, FILE).size.height
        );
        // The text stays inside its column.
        let text = window.within(row(1)).within(FILE).find(part::MAIN).bounds();
        assert!(text.right() <= cell(window, 1, FILE).right());
    });
}

#[gpui_kit::test]
fn a_truncated_layout_keeps_to_one_line(cx: &mut TestAppContext) {
    let window = mount(cx, VIEWPORT, |_, _| {
        vec![
            Table::new("table")
                .column(TableColumn::new(FILE, "File"))
                .row(TableRow::new("only").cell(TableCellLayout::new(LONG).truncate(true)))
                .w(px(200.))
                .into_any_element(),
        ]
    });
    on(cx, window, |window, _| {
        assert_eq!(window.find("only").bounds().size.height, px(45.));
    });
}

#[gpui_kit::test]
fn the_columns_share_the_width_the_selection_column_leaves(cx: &mut TestAppContext) {
    for (selection, left) in [
        (None, WIDTH),
        (Some(TableSelectionType::Checkbox), WIDTH - px(44.)),
    ] {
        let mounted = mount_table(
            cx,
            Config {
                selection,
                ..Config::default()
            },
        );
        on(cx, mounted.window, |window, _| {
            assert_eq!(cell(window, 0, FILE).size.width, left / 2.);
            assert_eq!(cell(window, 0, AUTHOR).size.width, left / 2.);
            assert_eq!(header_cell(window, FILE).size.width, left / 2.);
            if selection.is_some() {
                let select = window.within(row(0)).find(part::SELECTION).bounds();
                assert_eq!(select.size.width, px(44.));
                assert_eq!(
                    window.find(part::HEADER_SELECTION).bounds().size.width,
                    px(44.)
                );
            }
        });
    }
}

#[gpui_kit::test]
fn a_column_with_a_width_of_its_own_keeps_it(cx: &mut TestAppContext) {
    let mounted = mount_table(
        cx,
        Config {
            file_width: Some(px(300.)),
            ..Config::default()
        },
    );
    on(cx, mounted.window, |window, _| {
        assert_eq!(cell(window, 0, FILE).size.width, px(300.));
        assert_eq!(header_cell(window, FILE).size.width, px(300.));
        assert_eq!(cell(window, 0, AUTHOR).size.width, WIDTH - px(300.));
    });
}

#[gpui_kit::test]
fn a_table_is_sizable(cx: &mut TestAppContext) {
    assert_eq!(Table::new("a").small().table_size(), Some(TableSize::Small));
    assert_eq!(
        Table::new("a").large().table_size(),
        Some(TableSize::Medium)
    );
    assert_eq!(
        Table::new("a").xsmall().table_size(),
        Some(TableSize::ExtraSmall)
    );
    assert_eq!(Table::new("a").table_size(), None);
    let _ = cx;
}

// ---------------------------------------------------------------------------
// Sorting.
// ---------------------------------------------------------------------------

#[gpui_kit::test]
fn pressing_a_sortable_header_asks_for_that_column_ascending_then_descending(
    cx: &mut TestAppContext,
) {
    let mounted = mount_table(cx, Config::default());
    on(cx, mounted.window, |window, _| {
        assert!(window.try_find(part::SORT_ICON).is_none());
    });
    for _ in 0..3 {
        act(cx, &mounted, |window, cx| {
            window.within(part::HEADER).click(FILE, cx)
        });
    }
    assert_eq!(
        *mounted.sorts.borrow(),
        [
            TableSort::ascending(0),
            TableSort::descending(0),
            TableSort::ascending(0),
        ]
    );
    on(cx, mounted.window, |window, _| {
        assert!(has_sort_icon(window, FILE));
        assert_eq!(window.find_all(part::SORT_ICON).len(), 1);
    });
    assert_eq!(
        mounted.sort.get().map(|sort| sort.direction()),
        Some(TableSortDirection::Ascending)
    );
}

#[gpui_kit::test]
fn pressing_another_sortable_header_asks_for_it_ascending(cx: &mut TestAppContext) {
    let mounted = mount_table(
        cx,
        Config {
            author_sortable: true,
            ..Config::default()
        },
    );
    mounted.sort.set(Some(TableSort::descending(0)));
    act(cx, &mounted, |window, _| window.refresh());
    act(cx, &mounted, |window, cx| {
        window.within(part::HEADER).click(AUTHOR, cx)
    });
    assert_eq!(*mounted.sorts.borrow(), [TableSort::ascending(1)]);
    on(cx, mounted.window, |window, _| {
        assert!(has_sort_icon(window, AUTHOR));
        assert!(!has_sort_icon(window, FILE));
    });
}

#[gpui_kit::test]
fn pressing_a_header_that_is_not_sortable_asks_for_nothing(cx: &mut TestAppContext) {
    let mounted = mount_table(cx, Config::default());
    act(cx, &mounted, |window, cx| {
        window.within(part::HEADER).click(AUTHOR, cx)
    });
    assert!(mounted.sorts.borrow().is_empty());
}

#[gpui_kit::test]
fn the_keyboard_sorts_from_a_focused_header(cx: &mut TestAppContext) {
    let mounted = mount_table(cx, Config::default());
    tab_in(cx, &mounted);
    on(cx, mounted.window, |window, _| {
        let button = window
            .within(part::HEADER)
            .within(FILE)
            .find(part::SORT_BUTTON);
        assert_eq!(button.focused(), Some(true));
        // Keyboard focus is drawn round the header cell.
        assert!(window.try_find(part::FOCUS_RING).is_some());
    });
    press(cx, &mounted, &["enter"]);
    press(cx, &mounted, &["space"]);
    assert_eq!(
        *mounted.sorts.borrow(),
        [TableSort::ascending(0), TableSort::descending(0)]
    );
    // A header that does not sort is not a tab stop: the next is after the
    // table.
    press(cx, &mounted, &["tab"]);
    on(cx, mounted.window, |window, _| {
        assert_eq!(window.find("after").focused(), Some(true));
    });
}

#[gpui_kit::test]
fn a_header_pressed_with_the_pointer_draws_no_focus_ring(cx: &mut TestAppContext) {
    let mounted = mount_table(cx, Config::default());
    act(cx, &mounted, |window, cx| {
        window.within(part::HEADER).click(FILE, cx)
    });
    on(cx, mounted.window, |window, _| {
        assert!(window.try_find(part::FOCUS_RING).is_none());
    });
}

#[gpui_kit::test]
fn a_header_press_does_not_reach_what_the_table_is_in(cx: &mut TestAppContext) {
    let mounted = mount_table(cx, Config::default());
    act(cx, &mounted, |window, cx| {
        window.within(part::HEADER).click(FILE, cx)
    });
    assert_eq!(mounted.outer_clicks.get(), 0);
}

#[gpui_kit::test]
fn a_table_nobody_listens_to_takes_presses_without_complaint(cx: &mut TestAppContext) {
    let mounted = mount_table(
        cx,
        Config {
            listens: false,
            selection: Some(TableSelectionType::Checkbox),
            ..Config::default()
        },
    );
    act(cx, &mounted, |window, cx| {
        window.within(part::HEADER).click(FILE, cx)
    });
    act(cx, &mounted, |window, cx| {
        window.click(part::SELECT_ALL, cx)
    });
    act(cx, &mounted, |window, cx| {
        window.within(row(0)).click(part::SELECT, cx)
    });
    on(cx, mounted.window, |window, _| {
        // Nothing changes: the table shows what the caller gave it.
        assert!(window.try_find(part::SORT_ICON).is_none());
        assert_eq!(
            window.within(row(0)).find(part::SELECT).checked(),
            Some(false)
        );
    });
}

// ---------------------------------------------------------------------------
// Selection.
// ---------------------------------------------------------------------------

#[gpui_kit::test]
fn pressing_a_rows_checkbox_asks_for_that_row_to_change(cx: &mut TestAppContext) {
    let mounted = mount_table(
        cx,
        Config {
            selection: Some(TableSelectionType::Checkbox),
            ..Config::default()
        },
    );
    act(cx, &mounted, |window, cx| {
        window.within(row(1)).click(part::SELECT, cx)
    });
    act(cx, &mounted, |window, cx| {
        window.within(row(2)).click(part::SELECT, cx)
    });
    act(cx, &mounted, |window, cx| {
        window.within(row(1)).click(part::SELECT, cx)
    });
    assert_eq!(
        *mounted.selections.borrow(),
        [(1, true), (2, true), (1, false)]
    );
    assert_eq!(*mounted.selected.borrow(), BTreeSet::from([2]));
    on(cx, mounted.window, |window, cx| {
        assert_eq!(
            window.within(row(2)).find(part::SELECT).checked(),
            Some(true)
        );
        let brand = cx.fluent().colors.brand_background_2;
        assert!(is_filled(window, window.find(row(2)).bounds(), brand));
        assert!(!is_filled(window, window.find(row(1)).bounds(), brand));
    });
}

#[gpui_kit::test]
fn the_headers_checkbox_says_how_many_rows_are_selected_and_asks_for_all_or_none(
    cx: &mut TestAppContext,
) {
    let mounted = mount_table(
        cx,
        Config {
            selection: Some(TableSelectionType::Checkbox),
            ..Config::default()
        },
    );
    let read = |cx: &mut TestAppContext| {
        on(cx, mounted.window, |window, _| {
            let all = window.find(part::SELECT_ALL);
            (all.checked(), all.indeterminate())
        })
    };
    assert_eq!(read(cx), (Some(false), Some(false)));
    act(cx, &mounted, |window, cx| {
        window.within(row(1)).click(part::SELECT, cx)
    });
    assert_eq!(read(cx).1, Some(true));
    // Some rows selected: a press asks for every row.
    act(cx, &mounted, |window, cx| {
        window.click(part::SELECT_ALL, cx)
    });
    assert_eq!(read(cx), (Some(true), Some(false)));
    // Every row selected: a press asks for none.
    act(cx, &mounted, |window, cx| {
        window.click(part::SELECT_ALL, cx)
    });
    assert_eq!(read(cx), (Some(false), Some(false)));
    assert_eq!(*mounted.select_all.borrow(), [true, false]);
}

#[gpui_kit::test]
fn a_table_of_radios_has_nothing_in_its_header(cx: &mut TestAppContext) {
    let mounted = mount_table(
        cx,
        Config {
            selection: Some(TableSelectionType::Radio),
            ..Config::default()
        },
    );
    on(cx, mounted.window, |window, _| {
        assert_eq!(
            window.find(part::HEADER_SELECTION).bounds().size.width,
            px(44.)
        );
        assert!(window.try_find(part::SELECT_ALL).is_none());
        let select = window.within(row(0)).find(part::SELECT);
        assert_eq!(select.role(), Some(Role::RadioButton));
    });
    act(cx, &mounted, |window, cx| {
        window.within(row(0)).click(part::SELECT, cx)
    });
    act(cx, &mounted, |window, cx| {
        window.within(row(2)).click(part::SELECT, cx)
    });
    assert_eq!(*mounted.selected.borrow(), BTreeSet::from([2]));
}

#[gpui_kit::test]
fn a_subtle_selection_control_shows_on_a_selected_or_hovered_row(cx: &mut TestAppContext) {
    let mounted = mount_table(
        cx,
        Config {
            selection: Some(TableSelectionType::Checkbox),
            subtle: true,
            ..Config::default()
        },
    );
    mounted.selected.borrow_mut().insert(0);
    act(cx, &mounted, |window, _| window.refresh());
    on(cx, mounted.window, |window, _| {
        assert!(shows_selection(window, 0));
        assert!(!shows_selection(window, 1));
        assert!(!shows_selection(window, 2));
    });
    act(cx, &mounted, |window, cx| window.hover(row(1), cx));
    on(cx, mounted.window, |window, _| {
        assert!(shows_selection(window, 1));
        assert!(!shows_selection(window, 2));
    });
}

// ---------------------------------------------------------------------------
// Rows, and the actions in them.
// ---------------------------------------------------------------------------

#[gpui_kit::test]
fn a_row_under_the_pointer_is_filled(cx: &mut TestAppContext) {
    let mounted = mount_table(cx, Config::default());
    act(cx, &mounted, |window, cx| window.hover(row(1), cx));
    on(cx, mounted.window, |window, cx| {
        let hover = cx.fluent().colors.subtle_background_hover;
        assert!(is_filled(window, window.find(row(1)).bounds(), hover));
        assert!(!is_filled(window, window.find(row(0)).bounds(), hover));
    });
}

#[gpui_kit::test]
fn pressing_a_row_reports_it_and_goes_no_further(cx: &mut TestAppContext) {
    let mounted = mount_table(
        cx,
        Config {
            clickable: true,
            actions: true,
            selection: Some(TableSelectionType::Checkbox),
            ..Config::default()
        },
    );
    // On the Author cell: the File cell's end holds its actions, which the
    // pointer shows by coming over the row.
    act(cx, &mounted, |window, cx| {
        window.within(row(2)).click(AUTHOR, cx)
    });
    assert_eq!(*mounted.clicks.borrow(), [2]);
    assert_eq!(mounted.outer_clicks.get(), 0);
    // A press on a control in the row is the control's.
    act(cx, &mounted, |window, cx| window.click(edit(0), cx));
    act(cx, &mounted, |window, cx| {
        window.within(row(0)).click(part::SELECT, cx)
    });
    assert_eq!(*mounted.clicks.borrow(), [2]);
    assert_eq!(*mounted.presses.borrow(), [edit(0)]);
    assert_eq!(*mounted.selections.borrow(), [(0, true)]);
}

#[gpui_kit::test]
fn a_row_nobody_listens_to_lets_a_press_through(cx: &mut TestAppContext) {
    let mounted = mount_table(cx, Config::default());
    act(cx, &mounted, |window, cx| window.click(row(2), cx));
    assert_eq!(mounted.outer_clicks.get(), 1);
}

#[gpui_kit::test]
fn a_cells_actions_show_while_its_row_is_under_the_pointer(cx: &mut TestAppContext) {
    let mounted = mount_table(
        cx,
        Config {
            actions: true,
            ..Config::default()
        },
    );
    on(cx, mounted.window, |window, _| {
        for index in 0..3 {
            assert!(!shows_actions(window, index));
        }
    });
    act(cx, &mounted, |window, cx| window.hover(row(1), cx));
    on(cx, mounted.window, |window, _| {
        assert!(shows_actions(window, 1));
        assert!(!shows_actions(window, 0));
        // They sit over the cell's end.
        let cell = cell(window, 1, FILE);
        let more = window.find(more(1)).bounds();
        assert_eq!(more.right(), cell.right());
    });
}

#[gpui_kit::test]
fn a_cells_actions_show_while_keyboard_focus_is_in_its_row(cx: &mut TestAppContext) {
    let mounted = mount_table(
        cx,
        Config {
            actions: true,
            ..Config::default()
        },
    );
    // The File header sorts, so it is the first stop; the Edit button of
    // the first row is the next.
    tab_in(cx, &mounted);
    press(cx, &mounted, &["tab"]);
    on(cx, mounted.window, |window, _| {
        assert_eq!(window.find(edit(0)).focused(), Some(true));
        assert!(shows_actions(window, 0));
        assert!(!shows_actions(window, 1));
    });
    press(cx, &mounted, &["tab", "tab"]);
    on(cx, mounted.window, |window, _| {
        assert_eq!(window.find(edit(1)).focused(), Some(true));
        assert!(shows_actions(window, 1));
        assert!(!shows_actions(window, 0));
    });
    press(cx, &mounted, &["enter"]);
    assert_eq!(*mounted.presses.borrow(), [edit(1)]);
}

// Fluent shows them for keyboard focus alone: a press with the pointer
// leaves them to follow the pointer.
#[gpui_kit::test]
fn a_cells_actions_do_not_stay_for_a_pointer_press(cx: &mut TestAppContext) {
    let mounted = mount_table(
        cx,
        Config {
            actions: true,
            ..Config::default()
        },
    );
    act(cx, &mounted, |window, cx| window.click(edit(0), cx));
    act(cx, &mounted, |window, cx| window.hover("after", cx));
    on(cx, mounted.window, |window, _| {
        assert!(!shows_actions(window, 0));
    });
}

#[gpui_kit::test]
fn visible_actions_show_all_the_time(cx: &mut TestAppContext) {
    let mounted = mount_table(
        cx,
        Config {
            actions: true,
            actions_visible: true,
            ..Config::default()
        },
    );
    on(cx, mounted.window, |window, _| {
        for index in 0..3 {
            assert!(shows_actions(window, index));
        }
    });
}

// ---------------------------------------------------------------------------
// The builder.
// ---------------------------------------------------------------------------

#[gpui_kit::test]
fn the_builder_reads_back_what_it_was_given(cx: &mut TestAppContext) {
    let column = TableColumn::new(FILE, "File")
        .sortable(true)
        .with_width(px(120.));
    assert_eq!(column.id(), &ElementId::from(FILE));
    assert_eq!(column.title().as_ref(), "File");
    assert!(column.is_sortable());
    assert_eq!(column.width(), Some(px(120.)));

    let layout = TableCellLayout::new("Budget").primary(true).truncate(true);
    assert_eq!(layout.text().as_ref(), "Budget");
    assert!(layout.is_primary());
    assert!(layout.is_truncated());

    assert!(!TableCell::from("Text").has_actions());
    assert!(
        TableCell::from("Text")
            .actions([Button::new("a").label("A")])
            .has_actions()
    );

    let row = TableRow::new("a")
        .selected(true)
        .with_appearance(TableRowAppearance::Neutral);
    assert_eq!(row.id(), &ElementId::from("a"));
    assert!(row.is_selected());
    assert_eq!(row.appearance(), TableRowAppearance::Neutral);

    let table = Table::new("t")
        .sort(TableSort::descending(1))
        .selection_cell(TableSelectionType::Radio)
        .subtle_selection(true);
    assert_eq!(table.current_sort(), Some(TableSort::descending(1)));
    assert_eq!(table.selection_type(), Some(TableSelectionType::Radio));
    assert!(table.has_subtle_selection());
    assert_eq!(
        TableSortDirection::Ascending.reversed(),
        TableSortDirection::Descending
    );
    let _ = cx;
}

// GPUI sets no pressed state on a cell whose button takes focus on the
// press, so the table keeps it: held down, a sortable header takes the
// pressed fill, and lets it go on release.
#[gpui_kit::test]
fn a_sortable_header_held_down_takes_the_pressed_fill(cx: &mut TestAppContext) {
    let mounted = mount_table(cx, Config::default());
    let header = on(cx, mounted.window, |window, _| header_cell(window, FILE));
    act(cx, &mounted, |window, cx| {
        window.pointer_move(header.center(), None, cx);
        window.pointer_down(header.center(), MouseButton::Left, cx)
    });
    on(cx, mounted.window, |window, cx| {
        let pressed = cx.fluent().colors.subtle_background_pressed;
        assert!(is_filled(window, header, pressed));
    });
    act(cx, &mounted, |window, cx| {
        window.pointer_up(header.center(), MouseButton::Left, cx)
    });
    on(cx, mounted.window, |window, cx| {
        let pressed = cx.fluent().colors.subtle_background_pressed;
        assert!(!is_filled(window, header, pressed));
    });
}

#[gpui_kit::test]
fn rtl_mirrors_table_columns_selection_cell_layout_sort_and_actions(cx: &mut TestAppContext) {
    let mounted = mount_table(
        cx,
        Config {
            selection: Some(TableSelectionType::Checkbox),
            actions: true,
            actions_visible: true,
            ..Config::default()
        },
    );
    mounted.sort.set(Some(TableSort::ascending(0)));
    cx.update(|cx| {
        gpui_kit::base::LayoutDirection::set_global(gpui_kit::base::LayoutDirection::Rtl, cx)
    });
    on(cx, mounted.window, |window, cx| window.render_frame(cx));

    on(cx, mounted.window, |window, _| {
        // Header row: selection column on the right, File right of Author.
        let header_sel = window.find(part::HEADER_SELECTION).bounds();
        let header_file = header_cell(window, FILE);
        let header_author = header_cell(window, AUTHOR);
        assert!(
            header_sel.left() >= header_file.right() && header_file.left() >= header_author.right(),
            "RTL header columns: sel={header_sel:?}, file={header_file:?}, author={header_author:?}"
        );

        // Sort icon moves with the right-aligned title, sitting immediately to its left.
        let sort_icon = window.within(part::HEADER).find(part::SORT_ICON).bounds();
        assert!(
            sort_icon.center().x > header_file.center().x
                && sort_icon.right() < header_file.right() - px(16.),
            "sort icon ({sort_icon:?}) should sit to the left of the right-aligned title in {header_file:?}"
        );

        // Body row: selection column on the right, File right of Author.
        let row_sel = window.within(row(0)).find(part::SELECTION).bounds();
        let row_file = cell(window, 0, FILE);
        let row_author = cell(window, 0, AUTHOR);
        assert!(
            row_sel.left() >= row_file.right() && row_file.left() >= row_author.right(),
            "RTL body columns: sel={row_sel:?}, file={row_file:?}, author={row_author:?}"
        );

        // TableCellLayout: media moves to the right of main text.
        let media = window
            .within(row(0))
            .within(FILE)
            .find(part::MEDIA)
            .bounds();
        let main = window.within(row(0)).within(FILE).find(part::MAIN).bounds();
        assert!(
            media.left() >= main.right(),
            "media ({media:?}) should be right of main ({main:?}) in RTL"
        );

        // Cell actions overlay sits at the trailing (left) edge of the cell.
        let actions = window
            .within(row(0))
            .within(FILE)
            .find(part::ACTIONS)
            .bounds();
        assert!(
            (actions.left() - row_file.left()).abs() < (row_file.right() - actions.right()).abs(),
            "actions ({actions:?}) should sit on the left edge of cell ({row_file:?}) in RTL"
        );
    });
}

#[gpui_kit::test]
fn highlighted_rows_pair_table_boxes_with_the_fill(cx: &mut TestAppContext) {
    cx.update(|cx| {
        fluent_theme::FluentTheme::change(fluent_theme::FluentAppearance::HighContrast, cx)
    });
    let mounted = mount_table(
        cx,
        Config {
            selection: Some(TableSelectionType::Checkbox),
            ..Config::default()
        },
    );
    act(cx, &mounted, |window, cx| window.hover(row(1), cx));
    on(cx, mounted.window, |window, cx| {
        let bounds = window.within(row(1)).find(part::SELECT).bounds();
        let ink = cx.fluent().colors.neutral_foreground_1_hover;
        assert!(
            painted_boxes(window)
                .iter()
                .any(|b| bounds.contains(&b.bounds.origin) && b.border_color == ink)
        );
    });
}
