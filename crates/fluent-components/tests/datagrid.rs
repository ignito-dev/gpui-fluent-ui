//! UI integration tests for [`fluent_components::DataGrid`].
//!
//! A grid is controlled: the rows, their order and which of them are
//! selected are the caller's, and a press on a header or a row only reports
//! the sort or the selection the grid would like. The fixture here is such a
//! caller, which either takes what the grid asks for or ignores it.

mod common;

use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use std::rc::Rc;

use common::{PaintedBox, announced, bounds_of, mount, on, painted_boxes, said};
use fluent_components::datagrid::part;
use fluent_components::menu::part as menu_part;
use fluent_components::{
    Button, Checkbox, CheckboxState, ContextMenu, DataGrid, DataGridActive, DataGridCell,
    DataGridCellFocusMode, DataGridColumn, DataGridFocusMode, DataGridRowActivation,
    DataGridSelectionAppearance, DataGridSelectionMode, DataGridSize, DataGridSort,
    DataGridSortDirection, DataGridState, FluentSize, MenuItem, MenuList, RowActivationSource,
    Sizable as _, change_control_size,
};
use fluent_theme::{ActiveFluentTheme as _, FluentAppearance, FluentTheme};
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::test::{ClickOptions, TestEventExt as _, TestQueryExt as _, TestWindowExt as _};
use gpui_kit::{
    AnyElement, AnyWindowHandle, App, AppContext as _, Bounds, ElementId, Entity, Focusable as _,
    Hsla, InteractiveElement as _, IntoElement as _, KeyBinding, Modifiers, MouseButton,
    ParentElement as _, Pixels, Point, Role, Size, StatefulInteractiveElement as _, Styled as _,
    TestAppContext, Window, actions, canvas, div, point, px, size,
};

// What the fixture binds Enter and Escape to around the grid, as an
// application binds a key of its own: it hears the keys the grid lets through.
actions!(datagrid_test, [Outer]);

const OUTER: &str = "DataGridTestOuter";

const VIEWPORT: Size<Pixels> = size(px(900.), px(800.));

/// The width of the box the fixture's grid is in.
const WIDTH: Pixels = px(480.);

/// The ids of the fixture's two columns.
const FILE: &str = "file";
const OWNER: &str = "owner";

/// What a test's grid is.
#[derive(Clone)]
struct Config {
    rows: usize,
    mode: DataGridSelectionMode,
    appearance: DataGridSelectionAppearance,
    size: DataGridSize,
    /// The height the caller sets for each row.
    row_height: Option<Pixels>,
    focus_mode: DataGridFocusMode,
    resizable: bool,
    subtle: bool,
    /// The height the grid is held to, for a grid that scrolls.
    height: Option<Pixels>,
    /// A width of its own for the File column.
    file_width: Option<Pixels>,
    /// Whether the Owner column can be sorted by. The File column can.
    owner_sortable: bool,
    /// Whether the caller takes the sort and the selection the grid asks
    /// for, or leaves both as they are.
    obeys: bool,
    /// Whether the caller listens at all.
    listens: bool,
    /// Whether each Owner cell holds a button, `open-<row>`, and no text.
    cell_buttons: bool,
    /// Whether the Owner column's cells are cells of controls. Each then
    /// holds a second button, `more-<row>`, when it holds any.
    group: bool,
    /// Whether a grid whose rows can be selected has its selection column.
    selection_column: bool,
    /// Whether the caller listens for a row being activated.
    activates: bool,
    /// A name for the Owner column apart from its title.
    owner_label: Option<&'static str>,
    /// A checkbox in each Owner cell, in this state, and no text.
    cell_checkboxes: Option<CheckboxState>,
    /// Whether the grid has a context menu for its rows.
    context_menu: bool,
    /// Whether a ContextMenu around the grid holds collection commands.
    outer_menu: bool,
    /// The height the grid is held to as a growing child of a column, as an
    /// application pane holds it.
    contained: Option<Pixels>,
    /// The stable id of each display row, when the grid has a `row_id`.
    row_ids: Option<Rc<RefCell<Vec<usize>>>>,
    /// A row count that changes between frames.
    rows_cell: Option<Rc<Cell<usize>>>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            rows: 3,
            mode: DataGridSelectionMode::Multiselect,
            appearance: DataGridSelectionAppearance::Brand,
            size: DataGridSize::Medium,
            row_height: None,
            focus_mode: DataGridFocusMode::Cell,
            resizable: false,
            subtle: false,
            height: None,
            file_width: None,
            owner_sortable: false,
            obeys: true,
            listens: true,
            cell_buttons: false,
            group: false,
            selection_column: true,
            activates: false,
            owner_label: None,
            cell_checkboxes: None,
            context_menu: false,
            outer_menu: false,
            contained: None,
            row_ids: None,
            rows_cell: None,
        }
    }
}

/// A press of the secondary button on a row: the row, and where the pointer
/// was.
type SecondaryPress = (usize, Point<Pixels>);

struct Mounted {
    window: AnyWindowHandle,
    /// What the grid keeps between frames, once the first frame made it.
    grid: Rc<RefCell<Option<Entity<DataGridState>>>>,
    /// The sort and the selection the caller has.
    sort: Rc<Cell<Option<DataGridSort>>>,
    selected: Rc<RefCell<BTreeSet<usize>>>,
    /// Every sort and every selection the grid asked for.
    sorts: Rc<RefCell<Vec<DataGridSort>>>,
    selections: Rc<RefCell<Vec<BTreeSet<usize>>>>,
    /// Every press of the secondary button the grid told of.
    secondary: Rc<RefCell<Vec<SecondaryPress>>>,
    /// The rows whose cells the grid has asked the caller to render.
    built: Rc<RefCell<BTreeSet<usize>>>,
    /// Each change of keyboard position the grid reported.
    moves: Rc<RefCell<Vec<DataGridActive>>>,
    /// Every row the grid said was activated.
    activations: Rc<RefCell<Vec<DataGridRowActivation>>>,
    /// Every press of a button in a cell, by the button's id.
    presses: Rc<RefCell<Vec<ElementId>>>,
    /// How many times a bound key reached what is around the grid.
    outer: Rc<Cell<usize>>,
    /// How many clicks reached what is around the grid.
    outer_clicks: Rc<Cell<usize>>,
    /// Every row the grid's context menu was built for.
    menus: Rc<RefCell<Vec<usize>>>,
}

impl Mounted {
    fn activated_rows(&self) -> Vec<usize> {
        self.activations
            .borrow()
            .iter()
            .map(DataGridRowActivation::row)
            .collect()
    }

    fn state(&self) -> Entity<DataGridState> {
        self.grid.borrow().clone().expect("the first frame made it")
    }
}

/// Mounts a button (`"before"`), a grid (`"grid"`) of `config.rows` rows in
/// a box 480px wide with a File and an Owner column, and a button after it
/// (`"after"`).
fn mount_grid(cx: &mut TestAppContext, config: Config) -> Mounted {
    let grid = Rc::new(RefCell::new(None));
    let sort = Rc::new(Cell::new(None));
    let selected = Rc::new(RefCell::new(BTreeSet::new()));
    let sorts = Rc::new(RefCell::new(Vec::new()));
    let selections = Rc::new(RefCell::new(Vec::new()));
    let secondary = Rc::new(RefCell::new(Vec::new()));
    let built = Rc::new(RefCell::new(BTreeSet::new()));
    let moves = Rc::new(RefCell::new(Vec::new()));
    let activations = Rc::new(RefCell::new(Vec::new()));
    let presses = Rc::new(RefCell::new(Vec::new()));
    let outer = Rc::new(Cell::new(0));
    let outer_clicks = Rc::new(Cell::new(0));
    let menus = Rc::new(RefCell::new(Vec::new()));
    cx.update(|cx| {
        cx.bind_keys([
            KeyBinding::new("enter", Outer, Some(OUTER)),
            KeyBinding::new("escape", Outer, Some(OUTER)),
        ]);
    });
    let window = mount(cx, VIEWPORT, {
        let (grid, sort, selected) = (grid.clone(), sort.clone(), selected.clone());
        let (sorts, selections, built) = (sorts.clone(), selections.clone(), built.clone());
        let secondary = secondary.clone();
        let moves = moves.clone();
        let (activations, presses, outer) = (activations.clone(), presses.clone(), outer.clone());
        let outer_clicks = outer_clicks.clone();
        let menus_in_grid = menus.clone();
        move |window, cx| {
            let state = window.use_keyed_state("grid-state", cx, |_, cx| DataGridState::new(cx));
            *grid.borrow_mut() = Some(state.clone());
            let (sorts, sort_kept) = (sorts.clone(), sort.clone());
            let (selections, selected_kept) = (selections.clone(), selected.clone());
            let secondary = secondary.clone();
            let moves = moves.clone();
            let built = built.clone();
            let (activations, presses, outer) =
                (activations.clone(), presses.clone(), outer.clone());
            let outer_clicks = outer_clicks.clone();
            let file = DataGridColumn::new(FILE, "File").sortable(true);
            let mut owner = DataGridColumn::new(OWNER, "Owner").sortable(config.owner_sortable);
            if config.group {
                owner = owner.with_focus_mode(DataGridCellFocusMode::Group);
            }
            if let Some(label) = config.owner_label {
                owner = owner.accessibility_label(label);
            }
            let mut data_grid = DataGrid::new("grid", &state)
                .accessibility_label("Files")
                .column(match config.file_width {
                    Some(width) => file.with_width(width),
                    None => file,
                })
                .column(owner)
                .row_count(
                    config
                        .rows_cell
                        .as_ref()
                        .map_or(config.rows, |rows| rows.get()),
                )
                // The cell comes by value, as `cx.processor` hands it on.
                .cell(move |cell: DataGridCell, _, _| {
                    built.borrow_mut().insert(cell.row());
                    if config.cell_buttons && cell.column() == 1 {
                        let button = |id: ElementId, label: &'static str| {
                            let presses = presses.clone();
                            Button::new(id.clone())
                                .label(label)
                                .on_click(move |_, _, _| presses.borrow_mut().push(id.clone()))
                        };
                        let open = button(cell_button(cell.row()), "Open");
                        if config.group {
                            div()
                                .flex()
                                .child(open)
                                .child(button(more_button(cell.row()), "More"))
                                .into_any_element()
                        } else {
                            open.into_any_element()
                        }
                    } else if let Some(state) =
                        config.cell_checkboxes.filter(|_| cell.column() == 1)
                    {
                        Checkbox::new(ElementId::Name(format!("check-{}", cell.row()).into()))
                            .state(state)
                            .accessibility_label("Done")
                            .into_any_element()
                    } else {
                        cell.layout(format!("{} {}", cell.column(), cell.row()))
                            .into_any_element()
                    }
                })
                .with_grid_size(config.size)
                .selection_column(config.selection_column)
                .with_selection_mode(config.mode)
                .with_selection_appearance(config.appearance)
                .with_focus_mode(config.focus_mode)
                .subtle_selection(config.subtle)
                .resizable_columns(config.resizable)
                .selected_rows(selected.borrow().iter().copied())
                .sort(sort.get());
            if let Some(ids) = config.row_ids.clone() {
                data_grid = data_grid.row_id(move |row| {
                    ElementId::Name(format!("stable-{}", ids.borrow()[row]).into())
                });
            }
            if config.contained.is_some() {
                data_grid = data_grid.flex_1().min_h_0();
            }
            if config.context_menu {
                let menus = menus_in_grid.clone();
                data_grid = data_grid.context_menu(move |row, _, _| {
                    menus.borrow_mut().push(row);
                    MenuList::new().entry(
                        MenuItem::new(
                            ElementId::Name(format!("context-{row}").into()),
                            format!("Row {row}"),
                        )
                        .access_key('r'),
                    )
                });
            }
            if config.listens {
                data_grid = data_grid
                    .on_active_change(move |active, _, _| moves.borrow_mut().push(*active))
                    .on_sort_change(move |asked, window, _| {
                        sorts.borrow_mut().push(*asked);
                        if config.obeys {
                            sort_kept.set(Some(*asked));
                        }
                        window.refresh();
                    })
                    .on_selection_change(move |asked, window, _| {
                        selections.borrow_mut().push(asked.clone());
                        if config.obeys {
                            *selected_kept.borrow_mut() = asked.clone();
                        }
                        window.refresh();
                    })
                    .on_row_secondary_click(move |press, _, _| {
                        secondary.borrow_mut().push((press.row(), press.position()));
                    });
            }
            if config.activates {
                data_grid = data_grid.on_row_activate(move |row, window, _| {
                    activations.borrow_mut().push(*row);
                    window.refresh();
                });
            }
            if let Some(height) = config.height {
                data_grid = data_grid.h(height);
            }
            if let Some(height) = config.row_height {
                data_grid = data_grid.with_row_height(height);
            }
            let data_grid: AnyElement = if config.outer_menu {
                ContextMenu::new("outer-menu")
                    .target(
                        div()
                            .child(data_grid)
                            .child(div().id("grid-blank").test_support().h(px(20.)).w_full()),
                    )
                    .list(MenuList::new().entry(MenuItem::new("outer-command", "Collection")))
                    .into_any_element()
            } else {
                data_grid.into_any_element()
            };
            let outer_box = div()
                .id("outer")
                .w(WIDTH)
                .key_context(OUTER)
                // A clickable box around the grid, as a card or a row
                // the grid is in would be.
                .on_click(move |_, _, _| outer_clicks.set(outer_clicks.get() + 1))
                // It hears the key and takes nothing from it: an
                // action nobody stops goes on to whatever is focused.
                .on_action(move |_: &Outer, _, cx| {
                    outer.set(outer.get() + 1);
                    cx.propagate();
                })
                .child(data_grid);
            let outer_box = match config.contained {
                Some(height) => outer_box.h(height).flex().flex_col(),
                None => outer_box,
            };
            vec![
                Button::new("before").label("Before").into_any_element(),
                outer_box.into_any_element(),
                Button::new("after").label("After").into_any_element(),
            ]
        }
    });
    Mounted {
        window,
        grid,
        sort,
        selected,
        sorts,
        selections,
        secondary,
        built,
        moves,
        activations,
        presses,
        outer,
        outer_clicks,
        menus,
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

/// Moves keyboard focus from the button before the grid into the grid.
fn tab_in(cx: &mut TestAppContext, mounted: &Mounted) {
    act(cx, mounted, |window, cx| window.click("before", cx));
    press(cx, mounted, &["tab"]);
}

/// The element id of the button the Owner cell of the row at `index` holds.
fn cell_button(index: usize) -> ElementId {
    ElementId::Name(format!("open-{index}").into())
}

/// The element id of the second button the Owner cell of the row at `index`
/// holds, in a grid whose Owner cells are cells of controls.
fn more_button(index: usize) -> ElementId {
    ElementId::Name(format!("more-{index}").into())
}

/// The element id of the row at `index`.
fn row(index: usize) -> ElementId {
    ElementId::from((part::ROW, index))
}

/// The element id of a row with a stable id, in a grid with `row_id`.
fn stable_row(id: usize) -> ElementId {
    ElementId::Name(format!("stable-{id}").into())
}

/// The bounds of the cell of the row at `index` in a column, or of its
/// selection cell.
fn cell(window: &mut Window, index: usize, column: &'static str) -> Bounds<Pixels> {
    window.within(row(index)).find(column).bounds()
}

/// The bounds of the header's cell for a column.
fn header_cell(window: &mut Window, column: &'static str) -> Bounds<Pixels> {
    window.within(part::HEADER).find(column).bounds()
}

/// Whether the header's cell for a column has the sort glyph.
fn has_sort_icon(window: &mut Window, column: &'static str) -> bool {
    window
        .within(part::HEADER)
        .within(column)
        .try_find(part::SORT_ICON)
        .is_some()
}

/// The focus indicator's bounds, when the last frame drew one.
fn ring(window: &Window) -> Option<Bounds<Pixels>> {
    window.try_find(part::FOCUS_RING).map(|ring| ring.bounds())
}

/// `bounds` grown by the 2px a focus indicator is drawn outside its cell.
fn ringed(bounds: Bounds<Pixels>) -> Bounds<Pixels> {
    Bounds::new(
        point(bounds.origin.x - px(2.), bounds.origin.y - px(2.)),
        size(bounds.size.width + px(4.), bounds.size.height + px(4.)),
    )
}

/// Whether the last frame painted a box at `bounds` filled with `color`.
fn is_filled(window: &Window, bounds: Bounds<Pixels>, color: Hsla) -> bool {
    painted_boxes(window)
        .iter()
        .any(|painted| painted.bounds == bounds && painted.has_background(color))
}

fn is_grid_focused(cx: &mut TestAppContext, mounted: &Mounted) -> bool {
    let state = mounted.state();
    on(cx, mounted.window, |window, cx| {
        state.read(cx).focus_handle(cx).is_focused(window)
    })
}

fn is_focused(cx: &mut TestAppContext, mounted: &Mounted, id: &'static str) -> bool {
    on(cx, mounted.window, |window, _| {
        window.find(id).focused() == Some(true)
    })
}

fn rows(set: &[usize]) -> BTreeSet<usize> {
    set.iter().copied().collect()
}

// ---------------------------------------------------------------------------
// Structure and what assistive technology is told.
// ---------------------------------------------------------------------------

#[gpui_kit::test]
fn a_grid_is_a_header_and_a_row_for_each_of_the_callers_rows(cx: &mut TestAppContext) {
    let mounted = mount_grid(cx, Config::default());
    on(cx, mounted.window, |window, _| {
        let grid = window.find("grid");
        assert_eq!(grid.role(), Some(Role::Grid));
        assert_eq!(grid.label(), Some("Files"));
        assert_eq!(window.find(part::HEADER).role(), Some(Role::RowGroup));
        assert_eq!(window.find(part::BODY).role(), Some(Role::RowGroup));
        assert_eq!(window.find(part::HEADER_ROW).role(), Some(Role::Row));
        for index in 0..3 {
            assert_eq!(window.find(row(index)).role(), Some(Role::Row));
            for column in [FILE, OWNER] {
                let cell = window.within(row(index)).find(column);
                assert_eq!(cell.role(), Some(Role::GridCell));
            }
            let selection = window.within(row(index)).find(part::SELECTION);
            assert_eq!(selection.role(), Some(Role::GridCell));
        }
        assert!(window.try_find(row(3)).is_none());
        for column in [FILE, OWNER] {
            let header = window.within(part::HEADER).find(column);
            assert_eq!(header.role(), Some(Role::ColumnHeader));
        }
        // The header's row, and the three of the body.
        assert_eq!(window.find_all_by_role(Role::Row).len(), 4);
    });
}

// AccessKit counts rows and columns from 0, unlike ARIA, and the platforms
// add one. A column header is named by its title.
#[gpui_kit::test]
fn a_screen_reader_hears_each_header_and_where_each_cell_is(cx: &mut TestAppContext) {
    for (mode, first) in [
        (DataGridSelectionMode::Multiselect, 1),
        (DataGridSelectionMode::Extended, 0),
        (DataGridSelectionMode::None, 0),
    ] {
        let mounted = mount_grid(
            cx,
            Config {
                mode,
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
        // The selection column's header is named by its select-all
        // checkbox, which it holds.
        let mut expected = vec![
            (Some("File"), Some(first)),
            (Some("Owner"), Some(first + 1)),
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

        // Each body row's cells, the selection cell first when there is one.
        let mut columns: Vec<Option<u64>> = with_role("GridCell")
            .into_iter()
            .map(|aria| aria["column_index"].as_u64())
            .collect();
        columns.sort();
        columns.dedup();
        let expected: Vec<Option<u64>> = (0..first + 2).map(Some).collect();
        assert_eq!(columns, expected);
    }
}

// A cell is named by the text its renderer gave `DataGridCell::layout` (or
// `DataGridCell::text`), and a row by its cells' names: what a screen reader
// reads on a cell and on a row. A cell that holds controls is named by
// nothing; its controls are.
#[gpui_kit::test]
fn a_cell_and_its_row_are_named_by_the_cell_s_text(cx: &mut TestAppContext) {
    let mounted = mount_grid(cx, Config::default());
    let nodes = announced(cx, mounted.window);
    let names = |role: &str| -> Vec<Option<&str>> {
        let mut names: Vec<Option<&str>> = nodes
            .iter()
            .map(|(_, aria)| aria)
            .filter(|aria| aria["role"] == role)
            .map(|aria| aria["label"].as_str())
            .collect();
        names.sort();
        names
    };
    // The selection cell of each row is named by nothing: its check box is.
    assert_eq!(
        names("GridCell"),
        [
            None,
            None,
            None,
            Some("0 0"),
            Some("0 1"),
            Some("0 2"),
            Some("1 0"),
            Some("1 1"),
            Some("1 2"),
        ]
    );
    // The header row has no name: its headers have their own.
    assert_eq!(
        names("Row"),
        [None, Some("0 0, 1 0"), Some("0 1, 1 1"), Some("0 2, 1 2")]
    );
    // The words are in the names and nowhere else: no label repeats them.
    assert!(nodes.iter().all(|(_, aria)| aria["role"] != "Label"));

    let mounted = mount_grid(
        cx,
        Config {
            cell_buttons: true,
            ..Config::default()
        },
    );
    let nodes = announced(cx, mounted.window);
    let rows: Vec<Option<&str>> = {
        let mut rows: Vec<Option<&str>> = nodes
            .iter()
            .map(|(_, aria)| aria)
            .filter(|aria| aria["role"] == "Row")
            .map(|aria| aria["label"].as_str())
            .collect();
        rows.sort();
        rows
    };
    assert_eq!(rows, [None, Some("0 0"), Some("0 1"), Some("0 2")]);
}

#[gpui_kit::test]
fn an_explicit_cell_name_replaces_the_rendered_words_in_the_cell_and_row(cx: &mut TestAppContext) {
    let handle = mount(cx, VIEWPORT, |window, cx| {
        let state = window.use_keyed_state("grid-state", cx, |_, cx| DataGridState::new(cx));
        vec![
            DataGrid::new("grid", &state)
                .columns([
                    DataGridColumn::new(FILE, "File"),
                    DataGridColumn::new(OWNER, "Owner"),
                ])
                .row_count(2)
                .cell(|cell, _, _| match (cell.row(), cell.column()) {
                    (0, 0) => cell
                        .accessibility_label("Budget report")
                        .layout("Rpt")
                        .into_any_element(),
                    (0, _) => {
                        let initials = cell.text("AL");
                        cell.accessibility_label("Ana Lopez");
                        initials.into_any_element()
                    }
                    (1, 0) => {
                        cell.accessibility_label("Folder");
                        div().into_any_element()
                    }
                    _ => cell.text("Kai").into_any_element(),
                })
                .w(WIDTH)
                .into_any_element(),
        ]
    });
    on(cx, handle, |window, _| {
        assert_eq!(
            window.within(row(0)).find(FILE).label(),
            Some("Budget report")
        );
        assert_eq!(window.within(row(0)).find(OWNER).label(), Some("Ana Lopez"));
        assert_eq!(
            window.find(row(0)).label(),
            Some("Budget report, Ana Lopez")
        );
        assert_eq!(window.find(row(1)).label(), Some("Folder, Kai"));
    });
}

#[gpui_kit::test]
fn the_caller_is_asked_for_the_cells_of_each_row(cx: &mut TestAppContext) {
    let mounted = mount_grid(cx, Config::default());
    assert_eq!(*mounted.built.borrow(), rows(&[0, 1, 2]));
    on(cx, mounted.window, |window, _| {
        // What the caller returned is in the cell, inside its padding.
        for column in [FILE, OWNER] {
            let cell = cell(window, 1, column);
            let text = window
                .within(row(1))
                .within(column)
                .find(part::MAIN)
                .bounds();
            assert_eq!(text.origin.x, cell.origin.x + px(8.));
            assert!(text.right() <= cell.right() - px(8.));
            assert!(text.origin.y > cell.origin.y && text.bottom() < cell.bottom());
        }
    });
}

#[gpui_kit::test]
fn a_row_says_whether_it_is_selected(cx: &mut TestAppContext) {
    let mounted = mount_grid(cx, Config::default());
    *mounted.selected.borrow_mut() = rows(&[1]);
    act(cx, &mounted, |window, _| window.refresh());
    on(cx, mounted.window, |window, _| {
        assert_eq!(window.find(row(0)).selected(), Some(false));
        assert_eq!(window.find(row(1)).selected(), Some(true));
        let checkbox =
            |window: &mut Window, index| window.within(row(index)).find(part::SELECT).checked();
        assert_eq!(checkbox(window, 0), Some(false));
        assert_eq!(checkbox(window, 1), Some(true));
    });
}

#[gpui_kit::test]
fn a_grid_with_no_selection_has_no_selection_column(cx: &mut TestAppContext) {
    let mounted = mount_grid(
        cx,
        Config {
            mode: DataGridSelectionMode::None,
            ..Config::default()
        },
    );
    on(cx, mounted.window, |window, _| {
        assert!(window.try_find(part::HEADER_SELECTION).is_none());
        assert!(window.try_find(part::SELECT_ALL).is_none());
        assert!(window.within(row(0)).try_find(part::SELECTION).is_none());
        assert_eq!(window.find(row(0)).selected(), None);
        // The two columns share the whole width.
        assert_eq!(cell(window, 0, FILE).size.width, WIDTH / 2.);
        assert_eq!(cell(window, 0, OWNER).size.width, WIDTH / 2.);
    });
    act(cx, &mounted, |window, cx| window.click(row(1), cx));
    assert!(mounted.selections.borrow().is_empty());
}

#[gpui_kit::test]
fn the_headers_checkbox_says_how_many_rows_are_selected(cx: &mut TestAppContext) {
    let mounted = mount_grid(cx, Config::default());
    let read = |cx: &mut TestAppContext| {
        on(cx, mounted.window, |window, _| {
            let all = window.find(part::SELECT_ALL);
            (all.checked(), all.indeterminate())
        })
    };
    assert_eq!(read(cx), (Some(false), Some(false)));
    *mounted.selected.borrow_mut() = rows(&[1]);
    act(cx, &mounted, |window, _| window.refresh());
    assert_eq!(read(cx).1, Some(true));
    *mounted.selected.borrow_mut() = rows(&[0, 1, 2]);
    act(cx, &mounted, |window, _| window.refresh());
    assert_eq!(read(cx), (Some(true), Some(false)));
}

#[gpui_kit::test]
fn the_selection_controls_are_named(cx: &mut TestAppContext) {
    let mounted = mount_grid(cx, Config::default());
    on(cx, mounted.window, |window, _| {
        assert_eq!(
            window.find(part::SELECT_ALL).label(),
            Some("Select all rows")
        );
        let select = window.within(row(1)).find(part::SELECT);
        assert_eq!(select.label(), Some("Select row"));
        assert_eq!(select.role(), Some(Role::CheckBox));
    });
}

#[gpui_kit::test]
fn a_grid_of_one_selection_has_a_radio_in_each_row_and_nothing_in_its_header(
    cx: &mut TestAppContext,
) {
    let mounted = mount_grid(
        cx,
        Config {
            mode: DataGridSelectionMode::Single,
            ..Config::default()
        },
    );
    on(cx, mounted.window, |window, _| {
        // The header keeps the column's width, and puts nothing in it.
        let spacer = window.find(part::HEADER_SELECTION).bounds();
        assert_eq!(spacer.size.width, px(44.));
        assert!(window.try_find(part::SELECT_ALL).is_none());
        let select = window.within(row(0)).find(part::SELECT);
        assert_eq!(select.role(), Some(Role::RadioButton));
    });
}

// ---------------------------------------------------------------------------
// Layout.
// ---------------------------------------------------------------------------

#[gpui_kit::test]
fn rows_are_as_tall_as_the_size_says(cx: &mut TestAppContext) {
    for (size, header, body_row) in [
        (DataGridSize::Medium, px(33.), px(45.)),
        (DataGridSize::Small, px(33.), px(35.)),
        // No lines between the rows of the smallest tier.
        (DataGridSize::ExtraSmall, px(32.), px(32.)),
    ] {
        let mounted = mount_grid(
            cx,
            Config {
                size,
                ..Config::default()
            },
        );
        on(cx, mounted.window, |window, _| {
            let grid = window.find("grid").bounds();
            assert_eq!(grid.size.width, WIDTH, "{size:?}");
            assert_eq!(window.find(part::HEADER).bounds().size.height, header);
            for index in 0..3 {
                let bounds = window.find(row(index)).bounds();
                assert_eq!(bounds.size.height, body_row, "{size:?}");
                assert_eq!(bounds.size.width, WIDTH, "{size:?}");
                assert_eq!(
                    bounds.origin.y,
                    grid.origin.y + header + body_row * index as f32
                );
            }
            // A grid nothing holds to a height is as tall as its rows.
            assert_eq!(grid.size.height, header + body_row * 3.);
        });
    }
}

#[gpui_kit::test]
fn extra_small_rows_without_selection_controls_are_24px(cx: &mut TestAppContext) {
    for (mode, selection_column) in [
        (DataGridSelectionMode::None, true),
        (DataGridSelectionMode::Single, false),
        (DataGridSelectionMode::Multiselect, false),
    ] {
        let mounted = mount_grid(
            cx,
            Config {
                size: DataGridSize::ExtraSmall,
                mode,
                selection_column,
                ..Config::default()
            },
        );
        on(cx, mounted.window, |window, _| {
            assert_eq!(window.find(row(0)).bounds().size.height, px(24.));
            assert_eq!(window.find(part::HEADER).bounds().size.height, px(32.));
            assert_eq!(window.find("grid").bounds().size.height, px(104.));
        });
    }
}

// Only an extra-small grid of a compact application has a shorter header, and
// a selection column's controls keep it as tall as the rows.
#[gpui_kit::test]
fn a_compact_applications_extra_small_header_is_as_tall_as_its_rows(cx: &mut TestAppContext) {
    for (tier, size, mode, header, body_row) in [
        (
            FluentSize::Small,
            DataGridSize::ExtraSmall,
            "none",
            24.,
            24.,
        ),
        (
            FluentSize::Small,
            DataGridSize::ExtraSmall,
            "extended",
            24.,
            24.,
        ),
        (
            FluentSize::Small,
            DataGridSize::ExtraSmall,
            "single",
            32.,
            32.,
        ),
        (
            FluentSize::Small,
            DataGridSize::ExtraSmall,
            "many",
            32.,
            32.,
        ),
        (FluentSize::Small, DataGridSize::Small, "none", 33., 35.),
        (FluentSize::Small, DataGridSize::Medium, "none", 33., 45.),
        (
            FluentSize::Medium,
            DataGridSize::ExtraSmall,
            "none",
            32.,
            24.,
        ),
        (
            FluentSize::Large,
            DataGridSize::ExtraSmall,
            "none",
            32.,
            24.,
        ),
    ] {
        cx.update(|cx| change_control_size(tier, cx));
        let mounted = mount_grid(
            cx,
            Config {
                size,
                mode: match mode {
                    "none" => DataGridSelectionMode::None,
                    "extended" => DataGridSelectionMode::Extended,
                    "single" => DataGridSelectionMode::Single,
                    _ => DataGridSelectionMode::Multiselect,
                },
                ..Config::default()
            },
        );
        on(cx, mounted.window, |window, _| {
            let shown = window.find(part::HEADER).bounds();
            assert_eq!(shown.size.height, px(header), "{tier:?} {size:?} {mode}");
            let first = window.find(row(0)).bounds();
            assert_eq!(first.size.height, px(body_row), "{tier:?} {size:?} {mode}");
            assert_eq!(first.top(), shown.bottom());
        });
    }
}

// A height the caller sets is the whole row's, its line included, whatever
// the size, and never too little for the row's text and controls.
#[gpui_kit::test]
fn the_caller_can_set_how_tall_the_rows_are(cx: &mut TestAppContext) {
    use DataGridSelectionMode::{Multiselect, None};
    for (size, mode, asked, drawn, header) in [
        (DataGridSize::Medium, None, 24., 24., 33.),
        (DataGridSize::Medium, None, 32., 32., 33.),
        (DataGridSize::Medium, None, 56., 56., 33.),
        (DataGridSize::Small, None, 32., 32., 33.),
        (DataGridSize::ExtraSmall, None, 32., 32., 32.),
        (DataGridSize::ExtraSmall, None, 56., 56., 32.),
        // Less than any row can be.
        (DataGridSize::Medium, None, 0., 24., 33.),
        (DataGridSize::ExtraSmall, None, -8., 24., 32.),
        // The 32px control, and the line under it where there is one.
        (DataGridSize::Medium, Multiselect, 24., 33., 33.),
        (DataGridSize::Medium, Multiselect, 32., 33., 33.),
        (DataGridSize::Medium, Multiselect, 56., 56., 33.),
        (DataGridSize::ExtraSmall, Multiselect, 24., 32., 32.),
    ] {
        let mounted = mount_grid(
            cx,
            Config {
                size,
                mode,
                row_height: Some(px(asked)),
                ..Config::default()
            },
        );
        on(cx, mounted.window, |window, _| {
            let at = format!("{size:?} {mode:?} {asked}");
            let grid = window.find("grid").bounds();
            let shown = window.find(part::HEADER).bounds();
            assert_eq!(shown.size.height, px(header), "{at}");
            for index in 0..3 {
                let bounds = window.find(row(index)).bounds();
                assert_eq!(bounds.size.height, px(drawn), "{at}");
                assert_eq!(bounds.top(), shown.bottom() + px(drawn) * index as f32);
                // The cell, and a row's control, stay inside the row.
                let cell = cell(window, index, FILE);
                assert!(cell.top() >= bounds.top() && cell.bottom() <= bounds.bottom());
                if mode == Multiselect {
                    let control = window.within(row(index)).find(part::SELECT).bounds();
                    assert!(control.top() >= bounds.top(), "{at}");
                    assert!(control.bottom() <= bounds.bottom(), "{at}");
                }
            }
            assert_eq!(grid.size.height, px(header) + px(drawn) * 3.);
        });
    }
}

// In a compact application an extra-small grid's header follows the height the
// caller sets, from 24px to Fluent's 32px.
#[gpui_kit::test]
fn a_compact_extra_small_header_follows_the_callers_row_height(cx: &mut TestAppContext) {
    cx.update(|cx| change_control_size(FluentSize::Small, cx));
    for (size, asked, header) in [
        (DataGridSize::ExtraSmall, 24., 24.),
        (DataGridSize::ExtraSmall, 28., 28.),
        (DataGridSize::ExtraSmall, 32., 32.),
        (DataGridSize::ExtraSmall, 56., 32.),
        (DataGridSize::Small, 24., 33.),
    ] {
        let mounted = mount_grid(
            cx,
            Config {
                size,
                mode: DataGridSelectionMode::None,
                row_height: Some(px(asked)),
                ..Config::default()
            },
        );
        on(cx, mounted.window, |window, _| {
            let shown = window.find(part::HEADER).bounds().size.height;
            assert_eq!(shown, px(header), "{size:?} {asked}");
            assert_eq!(window.find(row(0)).bounds().size.height, px(asked));
        });
    }
}

// Text set larger is not cut off: a row holds one line of it, at the height
// its size gives it and at one the caller sets.
#[gpui_kit::test]
fn a_row_has_room_for_a_line_of_large_text(cx: &mut TestAppContext) {
    cx.update(|cx| FluentTheme::update(|theme| theme.set_text_scale(2.), cx));
    for (size, asked, drawn) in [
        (DataGridSize::ExtraSmall, None, 40.),
        (DataGridSize::Small, None, 41.),
        (DataGridSize::Medium, None, 45.),
        (DataGridSize::ExtraSmall, Some(24.), 40.),
        (DataGridSize::Medium, Some(32.), 41.),
        (DataGridSize::Medium, Some(56.), 56.),
    ] {
        let mounted = mount_grid(
            cx,
            Config {
                size,
                mode: DataGridSelectionMode::None,
                row_height: asked.map(px),
                ..Config::default()
            },
        );
        on(cx, mounted.window, |window, _| {
            let bounds = window.find(row(0)).bounds();
            assert_eq!(bounds.size.height, px(drawn), "{size:?} {asked:?}");
            let text = window.within(row(0)).within(FILE).find(part::MAIN).bounds();
            assert_eq!(text.size.height, px(40.));
            assert!(text.top() >= bounds.top() && text.bottom() <= bounds.bottom());
        });
    }
}

#[gpui_kit::test]
fn the_columns_share_the_width_the_selection_column_leaves(cx: &mut TestAppContext) {
    let mounted = mount_grid(cx, Config::default());
    on(cx, mounted.window, |window, _| {
        let grid = window.find("grid").bounds();
        let selection = window.within(row(0)).find(part::SELECTION).bounds();
        assert_eq!(selection.origin.x, grid.origin.x);
        assert_eq!(selection.size.width, px(44.));
        let each = (WIDTH - px(44.)) / 2.;
        for index in 0..3 {
            let (file, owner) = (cell(window, index, FILE), cell(window, index, OWNER));
            assert_eq!(file.origin.x, grid.origin.x + px(44.));
            assert_eq!(file.size.width, each);
            assert_eq!(owner.origin.x, file.origin.x + each);
            assert_eq!(owner.size.width, each);
        }
        // A header cell is over its column.
        for column in [FILE, OWNER] {
            let (header, body) = (header_cell(window, column), cell(window, 0, column));
            assert_eq!(header.origin.x, body.origin.x);
            assert_eq!(header.size.width, body.size.width);
        }
    });
}

#[gpui_kit::test]
fn a_column_with_a_width_of_its_own_keeps_it(cx: &mut TestAppContext) {
    let mounted = mount_grid(
        cx,
        Config {
            file_width: Some(px(120.)),
            ..Config::default()
        },
    );
    on(cx, mounted.window, |window, _| {
        // The width is the content's: the cell has 8px of padding each side.
        assert_eq!(cell(window, 0, FILE).size.width, px(136.));
        assert_eq!(header_cell(window, FILE).size.width, px(136.));
        assert_eq!(
            cell(window, 0, OWNER).size.width,
            WIDTH - px(44.) - px(136.)
        );
    });
}

// ---------------------------------------------------------------------------
// Sorting.
// ---------------------------------------------------------------------------

#[gpui_kit::test]
fn pressing_a_sortable_header_asks_for_that_column_ascending_then_descending(
    cx: &mut TestAppContext,
) {
    let mounted = mount_grid(cx, Config::default());
    on(cx, mounted.window, |window, _| {
        assert!(window.try_find(part::SORT_ICON).is_none());
    });
    act(cx, &mounted, |window, cx| {
        window.within(part::HEADER).click(FILE, cx)
    });
    assert_eq!(*mounted.sorts.borrow(), [DataGridSort::ascending(0)]);
    on(cx, mounted.window, |window, _| {
        // The glyph is in the sorted column's header.
        assert!(has_sort_icon(window, FILE));
        assert_eq!(window.find_all(part::SORT_ICON).len(), 1);
    });
    act(cx, &mounted, |window, cx| {
        window.within(part::HEADER).click(FILE, cx)
    });
    act(cx, &mounted, |window, cx| {
        window.within(part::HEADER).click(FILE, cx)
    });
    assert_eq!(
        *mounted.sorts.borrow(),
        [
            DataGridSort::ascending(0),
            DataGridSort::descending(0),
            DataGridSort::ascending(0),
        ]
    );
    assert_eq!(
        mounted.sort.get().map(|sort| sort.direction()),
        Some(DataGridSortDirection::Ascending)
    );
}

#[gpui_kit::test]
fn pressing_another_sortable_header_asks_for_it_ascending(cx: &mut TestAppContext) {
    let mounted = mount_grid(
        cx,
        Config {
            owner_sortable: true,
            ..Config::default()
        },
    );
    mounted.sort.set(Some(DataGridSort::descending(0)));
    act(cx, &mounted, |window, _| window.refresh());
    act(cx, &mounted, |window, cx| {
        window.within(part::HEADER).click(OWNER, cx)
    });
    assert_eq!(*mounted.sorts.borrow(), [DataGridSort::ascending(1)]);
    on(cx, mounted.window, |window, _| {
        assert!(has_sort_icon(window, OWNER));
        assert!(!has_sort_icon(window, FILE));
    });
}

#[gpui_kit::test]
fn pressing_a_header_that_is_not_sortable_asks_for_nothing(cx: &mut TestAppContext) {
    let mounted = mount_grid(cx, Config::default());
    act(cx, &mounted, |window, cx| {
        window.within(part::HEADER).click(OWNER, cx)
    });
    assert!(mounted.sorts.borrow().is_empty());
}

#[gpui_kit::test]
fn the_grid_shows_the_callers_sort_and_not_the_one_it_asked_for(cx: &mut TestAppContext) {
    let mounted = mount_grid(
        cx,
        Config {
            obeys: false,
            ..Config::default()
        },
    );
    for _ in 0..2 {
        act(cx, &mounted, |window, cx| {
            window.within(part::HEADER).click(FILE, cx)
        });
    }
    // Asked twice for the same thing, since nothing changed.
    assert_eq!(
        *mounted.sorts.borrow(),
        [DataGridSort::ascending(0), DataGridSort::ascending(0)]
    );
    on(cx, mounted.window, |window, _| {
        assert!(window.try_find(part::SORT_ICON).is_none());
    });
}

#[gpui_kit::test]
fn a_grid_nobody_listens_to_takes_presses_without_complaint(cx: &mut TestAppContext) {
    let mounted = mount_grid(
        cx,
        Config {
            listens: false,
            ..Config::default()
        },
    );
    act(cx, &mounted, |window, cx| {
        window.within(part::HEADER).click(FILE, cx)
    });
    act(cx, &mounted, |window, cx| window.click(row(1), cx));
    act(cx, &mounted, |window, cx| {
        window.click(part::SELECT_ALL, cx)
    });
    tab_in(cx, &mounted);
    press(cx, &mounted, &["down", "space", "up", "enter"]);
    on(cx, mounted.window, |window, _| {
        assert_eq!(window.find(row(1)).selected(), Some(false));
    });
}

// ---------------------------------------------------------------------------
// Selection.
// ---------------------------------------------------------------------------

#[gpui_kit::test]
fn pressing_a_row_of_a_grid_of_many_selections_changes_that_row_alone(cx: &mut TestAppContext) {
    let mounted = mount_grid(cx, Config::default());
    for index in [0, 2, 0] {
        act(cx, &mounted, |window, cx| window.click(row(index), cx));
    }
    assert_eq!(
        *mounted.selections.borrow(),
        [rows(&[0]), rows(&[0, 2]), rows(&[2])]
    );
    on(cx, mounted.window, |window, _| {
        assert_eq!(window.find(row(0)).selected(), Some(false));
        assert_eq!(window.find(row(2)).selected(), Some(true));
    });
}

#[gpui_kit::test]
fn pressing_a_rows_checkbox_changes_the_row_once(cx: &mut TestAppContext) {
    let mounted = mount_grid(cx, Config::default());
    act(cx, &mounted, |window, cx| {
        window.within(row(1)).click(part::SELECT, cx)
    });
    // Once: the press is the checkbox's, and not the row's as well.
    assert_eq!(*mounted.selections.borrow(), [rows(&[1])]);
    act(cx, &mounted, |window, cx| {
        window.within(row(1)).click(part::SELECT, cx)
    });
    assert_eq!(*mounted.selections.borrow(), [rows(&[1]), rows(&[])]);
}

#[gpui_kit::test]
fn pressing_a_row_of_a_grid_of_one_selection_selects_it_instead(cx: &mut TestAppContext) {
    let mounted = mount_grid(
        cx,
        Config {
            mode: DataGridSelectionMode::Single,
            ..Config::default()
        },
    );
    for index in [1, 2, 2] {
        act(cx, &mounted, |window, cx| window.click(row(index), cx));
    }
    // A press on the selected row keeps it selected.
    assert_eq!(
        *mounted.selections.borrow(),
        [rows(&[1]), rows(&[2]), rows(&[2])]
    );
    act(cx, &mounted, |window, cx| {
        window.within(row(0)).click(part::SELECT, cx)
    });
    assert_eq!(mounted.selections.borrow().last(), Some(&rows(&[0])));
    on(cx, mounted.window, |window, _| {
        let radio =
            |window: &mut Window, index| window.within(row(index)).find(part::SELECT).checked();
        assert_eq!(radio(window, 0), Some(true));
        assert_eq!(radio(window, 2), Some(false));
    });
}

#[gpui_kit::test]
fn a_secondary_press_on_a_row_tells_the_caller_the_row_and_where(cx: &mut TestAppContext) {
    let mounted = mount_grid(cx, Config::default());
    let at = on(cx, mounted.window, |window, _| {
        window.find(row(1)).bounds().center()
    });
    act(cx, &mounted, |window, cx| window.right_click(row(1), cx));
    assert_eq!(*mounted.secondary.borrow(), [(1, at)]);
    // It is the caller's to act on: the row is not selected by it.
    assert!(mounted.selections.borrow().is_empty());

    // The primary button is not that press, and the header is not a row.
    act(cx, &mounted, |window, cx| window.click(row(2), cx));
    act(cx, &mounted, |window, cx| {
        window.within(part::HEADER).right_click(FILE, cx)
    });
    assert_eq!(mounted.secondary.borrow().len(), 1);
}

#[gpui_kit::test]
fn a_grid_row_menu_opens_for_the_pressed_row_and_the_active_row_from_the_keyboard(
    cx: &mut TestAppContext,
) {
    let mounted = mount_grid(
        cx,
        Config {
            context_menu: true,
            ..Config::default()
        },
    );
    act(cx, &mounted, |window, cx| window.right_click(row(1), cx));
    on(cx, mounted.window, |window, _| {
        window.find("context-1");
        assert!(window.try_find("context-0").is_none());
        assert!(window.painted_underlines().is_empty());
    });
    act(cx, &mounted, |window, cx| window.press("escape", cx));
    act(cx, &mounted, |window, cx| window.click(row(2), cx));
    act(cx, &mounted, |window, cx| window.press("shift-f10", cx));
    on(cx, mounted.window, |window, cx| {
        window.find("context-2");
        // Opened by the keyboard, it underlines its access key, but for macOS.
        let shown = usize::from(!cx.platform_info().is_mac());
        assert_eq!(window.painted_underlines().len(), shown);
    });
    let menus = mounted.menus.borrow();
    assert!(menus.contains(&1), "{menus:?}");
    assert!(menus.contains(&2), "{menus:?}");
    assert!(!menus.contains(&0), "{menus:?}");
}

// Hosting the row menu adds no box between the grid and its parent: a grid
// that grows in a column still fits the column.
#[gpui_kit::test]
fn a_row_menu_keeps_the_grids_layout_styles(cx: &mut TestAppContext) {
    for context_menu in [false, true] {
        let mounted = mount_grid(
            cx,
            Config {
                rows: 50,
                contained: Some(px(120.)),
                context_menu,
                ..Config::default()
            },
        );
        on(cx, mounted.window, |window, _| {
            assert_eq!(
                bounds_of(window, "grid").size.height,
                px(120.),
                "context menu {context_menu}"
            );
        });
    }
}

// The header is not a row: a press there or on blank space reaches an outer
// menu for the grid's commands.
#[gpui_kit::test]
fn a_grid_row_menu_leaves_header_and_blank_presses_to_an_outer_menu(cx: &mut TestAppContext) {
    let mounted = mount_grid(
        cx,
        Config {
            context_menu: true,
            outer_menu: true,
            ..Config::default()
        },
    );
    for target in [FILE, "grid-blank"] {
        act(cx, &mounted, |window, cx| {
            if target == FILE {
                window.within(part::HEADER).right_click(FILE, cx)
            } else {
                window.right_click(target, cx)
            }
        });
        on(cx, mounted.window, |window, _| {
            window.find("outer-command");
            assert!(window.try_find("context-0").is_none());
        });
        act(cx, &mounted, |window, cx| window.press("escape", cx));
    }
}

#[gpui_kit::test]
fn a_grid_row_menu_anchors_to_the_active_row_and_clamps_it(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_reduce_motion(true));
    let mounted = mount_grid(
        cx,
        Config {
            context_menu: true,
            ..Config::default()
        },
    );
    act(cx, &mounted, |window, cx| window.click(row(2), cx));
    act(cx, &mounted, |window, cx| window.press("shift-f10", cx));
    on(cx, mounted.window, |window, _| {
        window.find("context-2");
        let surface = window.find(menu_part::SURFACE).bounds();
        let row = window.find(row(2)).bounds();
        assert_eq!(surface.origin.x, row.origin.x);
        // At the row's lower edge, not the grid's.
        assert!(surface.origin.y >= row.origin.y);
        assert!(surface.origin.y <= row.bottom());
    });
    act(cx, &mounted, |window, cx| window.press("escape", cx));

    // With the keyboard nowhere, a header press leaves the active place in the
    // header. Shift+F10 must not fall back to row 1, and the outer menu gets it.
    let mounted = mount_grid(
        cx,
        Config {
            context_menu: true,
            outer_menu: true,
            focus_mode: DataGridFocusMode::None,
            ..Config::default()
        },
    );
    act(cx, &mounted, |window, cx| {
        window.within(part::HEADER).click(FILE, cx)
    });
    act(cx, &mounted, |window, cx| window.press("shift-f10", cx));
    on(cx, mounted.window, |window, _| {
        window.find("outer-command");
        assert!(window.try_find("context-1").is_none());
    });

    // The keyboard was on row 2 and the grid shrank to one row: the key acts
    // on the row the grid now has, not the index the state still holds.
    let rows = Rc::new(Cell::new(3));
    let mounted = mount_grid(
        cx,
        Config {
            rows: 3,
            rows_cell: Some(rows.clone()),
            context_menu: true,
            ..Config::default()
        },
    );
    act(cx, &mounted, |window, cx| window.click(row(2), cx));
    rows.set(1);
    on(cx, mounted.window, |window, cx| {
        window.refresh();
        window.render_frame(cx);
    });
    act(cx, &mounted, |window, cx| window.press("shift-f10", cx));
    on(cx, mounted.window, |window, _| window.find("context-0"));
}

// A control in a cell has the key: the row menu is not the grid's while focus
// is not on it.
#[gpui_kit::test]
fn a_grid_cell_control_takes_shift_f10_from_the_row_menu(cx: &mut TestAppContext) {
    let mounted = mount_grid(
        cx,
        Config {
            context_menu: true,
            cell_buttons: true,
            group: true,
            ..Config::default()
        },
    );
    act(cx, &mounted, |window, cx| window.click(cell_button(0), cx));
    act(cx, &mounted, |window, cx| window.press("shift-f10", cx));
    on(cx, mounted.window, |window, _| {
        assert!(window.try_find(menu_part::SURFACE).is_none());
        assert!(window.try_find("context-0").is_none());
    });
}

// A row menu belongs to the row at its index when it opened: another row
// moving there, or the row going, closes it.
#[gpui_kit::test]
fn closing_a_grid_row_menu_returns_focus_to_the_grid(cx: &mut TestAppContext) {
    let mounted = mount_grid(
        cx,
        Config {
            context_menu: true,
            ..Config::default()
        },
    );
    act(cx, &mounted, |window, cx| window.right_click(row(1), cx));
    on(cx, mounted.window, |window, _| window.find("context-1"));
    act(cx, &mounted, |window, cx| window.press("escape", cx));
    announced(cx, mounted.window);
    on(cx, mounted.window, |window, _| {
        assert!(said(window).0, "{:?}", said(window));
    });
}

// A non-navigable grid has no focus handle of its own: a secondary press must
// not move focus onto an unmounted handle and lose the control that had it.
#[gpui_kit::test]
fn a_non_navigable_grids_row_menu_returns_focus_to_the_previous_control(cx: &mut TestAppContext) {
    let mounted = mount_grid(
        cx,
        Config {
            focus_mode: DataGridFocusMode::None,
            context_menu: true,
            ..Config::default()
        },
    );
    act(cx, &mounted, |window, cx| window.click("before", cx));
    assert!(is_focused(cx, &mounted, "before"));
    act(cx, &mounted, |window, cx| window.right_click(row(1), cx));
    on(cx, mounted.window, |window, _| window.find("context-1"));
    act(cx, &mounted, |window, cx| window.press("escape", cx));
    assert!(is_focused(cx, &mounted, "before"));
}

// A small or extra-small grid passes its compact size tier to its hosted row
// menu, matching Tree and DocumentTabs.
#[gpui_kit::test]
fn a_small_grids_row_menu_uses_small_menu_items(cx: &mut TestAppContext) {
    let small = mount_grid(
        cx,
        Config {
            size: DataGridSize::Small,
            context_menu: true,
            ..Config::default()
        },
    );
    act(cx, &small, |window, cx| window.right_click(row(0), cx));
    let small_height = on(cx, small.window, |window, _| {
        bounds_of(window, "context-0").size.height
    });

    let medium = mount_grid(
        cx,
        Config {
            size: DataGridSize::Medium,
            context_menu: true,
            ..Config::default()
        },
    );
    act(cx, &medium, |window, cx| window.right_click(row(0), cx));
    let medium_height = on(cx, medium.window, |window, _| {
        bounds_of(window, "context-0").size.height
    });

    assert_eq!(small_height, px(24.));
    assert_eq!(medium_height, px(32.));
}

#[gpui_kit::test]
fn a_grid_row_menu_closes_when_its_row_is_resorted_or_removed(cx: &mut TestAppContext) {
    let ids = Rc::new(RefCell::new(vec![10, 11, 12]));
    let rows = Rc::new(Cell::new(3));
    let mounted = mount_grid(
        cx,
        Config {
            rows: 3,
            row_ids: Some(ids.clone()),
            rows_cell: Some(rows.clone()),
            context_menu: true,
            ..Config::default()
        },
    );
    act(cx, &mounted, |window, cx| {
        window.right_click(stable_row(11), cx)
    });
    on(cx, mounted.window, |window, _| window.find("context-1"));

    // The caller re-sorts: display row 1 is now the row with stable id 10.
    ids.borrow_mut().swap(0, 1);
    on(cx, mounted.window, |window, cx| {
        window.refresh();
        window.render_frame(cx);
    });
    on(cx, mounted.window, |window, _| {
        assert!(window.try_find(menu_part::SURFACE).is_none());
    });

    act(cx, &mounted, |window, cx| {
        window.right_click(stable_row(10), cx)
    });
    on(cx, mounted.window, |window, _| window.find("context-1"));
    rows.set(1);
    on(cx, mounted.window, |window, cx| {
        window.refresh();
        window.render_frame(cx);
    });
    on(cx, mounted.window, |window, _| {
        assert!(window.try_find(menu_part::SURFACE).is_none());
    });
}

#[gpui_kit::test]
fn a_secondary_press_nobody_listens_to_does_nothing(cx: &mut TestAppContext) {
    let mounted = mount_grid(
        cx,
        Config {
            listens: false,
            ..Config::default()
        },
    );
    act(cx, &mounted, |window, cx| window.right_click(row(1), cx));
    assert!(mounted.secondary.borrow().is_empty());
}

#[gpui_kit::test]
fn extended_clicks_replace_toggle_and_extend_from_the_pre_press_cursor(cx: &mut TestAppContext) {
    let mounted = mount_grid(
        cx,
        Config {
            mode: DataGridSelectionMode::Extended,
            rows: 5,
            ..activating()
        },
    );
    let state = mounted.state();
    cx.update(|cx| {
        assert!(
            !DataGrid::new("other", &state)
                .with_selection_mode(DataGridSelectionMode::Extended)
                .has_selection_column()
        );
        state.update(cx, |state, _| state.set_active_cell(1, 0));
    });
    tab_in(cx, &mounted);
    let secondary = cx.update(|cx| Modifiers::secondary_key(cx));
    let click = |cx: &mut TestAppContext, ix, modifiers| {
        act(cx, &mounted, |window, cx| {
            assert!(window.try_find(part::HEADER_SELECTION).is_none());
            assert!(window.within(row(ix)).try_find(part::SELECTION).is_none());
            window
                .within(row(ix))
                .click_with_modifiers(FILE, modifiers, cx);
        });
    };
    click(cx, 3, Modifiers::shift());
    click(cx, 4, Modifiers::default());
    click(cx, 2, secondary);
    click(
        cx,
        0,
        Modifiers {
            shift: true,
            ..secondary
        },
    );
    click(cx, 3, Modifiers::shift());
    click(cx, 3, secondary);
    assert_eq!(
        *mounted.selections.borrow(),
        [
            rows(&[1, 2, 3]),
            rows(&[4]),
            rows(&[2, 4]),
            rows(&[0, 1, 2, 4]),
            rows(&[2, 3]),
            rows(&[2])
        ]
    );
    assert_eq!(mounted.activated_rows(), [3, 4, 2, 0, 3, 3]);
    on(cx, mounted.window, |window, cx| {
        assert_eq!(window.find(row(2)).selected(), Some(true));
        assert!(is_filled(
            window,
            window.find(row(2)).bounds(),
            cx.fluent().colors.brand_background_2
        ));
    });
}

#[gpui_kit::test]
fn extended_arrows_move_extend_and_reverse_and_space_toggles(cx: &mut TestAppContext) {
    let mounted = mount_grid(
        cx,
        Config {
            mode: DataGridSelectionMode::Extended,
            rows: 5,
            ..activating()
        },
    );
    tab_in(cx, &mounted);
    press(
        cx,
        &mounted,
        &[
            "down",
            "down",
            "secondary-down",
            "shift-down",
            "shift-up",
            "secondary-shift-up",
            "shift-up",
        ],
    );
    assert_eq!(
        *mounted.selections.borrow(),
        [
            rows(&[0]),
            rows(&[1]),
            rows(&[1, 2, 3]),
            rows(&[1, 2]),
            rows(&[0, 1])
        ]
    );
    press(
        cx,
        &mounted,
        &[
            "right",
            "secondary-down",
            "space",
            "secondary-up",
            "shift-down",
        ],
    );
    assert_eq!(mounted.selections.borrow()[5..], [rows(&[0]), rows(&[1])]);
    press(cx, &mounted, &["secondary-a", "secondary-a"]);
    assert_eq!(mounted.selections.borrow().len(), 8);
    assert_eq!(*mounted.selected.borrow(), rows(&[0, 1, 2, 3, 4]));
    assert!(mounted.activations.borrow().is_empty());
}

#[gpui_kit::test]
fn extended_selection_uses_the_callers_set_and_a_reset_anchor(cx: &mut TestAppContext) {
    let mounted = mount_grid(
        cx,
        Config {
            mode: DataGridSelectionMode::Extended,
            obeys: false,
            ..Config::default()
        },
    );
    tab_in(cx, &mounted);
    press(cx, &mounted, &["down", "secondary-down", "space"]);
    assert_eq!(*mounted.selections.borrow(), [rows(&[0]), rows(&[1])]);
    assert!(mounted.selected.borrow().is_empty());
    cx.update(|cx| {
        mounted
            .state()
            .update(cx, |state, _| state.set_active_cell(2, 1))
    });
    press(cx, &mounted, &["shift-up"]);
    assert_eq!(mounted.selections.borrow().last(), Some(&rows(&[1, 2])));
}

#[gpui_kit::test]
fn grid_extended_navigation_matrix(cx: &mut TestAppContext) {
    let mounted = mount_grid(
        cx,
        Config {
            mode: DataGridSelectionMode::Extended,
            rows: 20,
            height: Some(px(160.)),
            ..Config::default()
        },
    );
    tab_in(cx, &mounted);
    let state = mounted.state();
    let range = |from: usize, to: usize| (from..=to).collect::<BTreeSet<_>>();
    let active = |cx: &mut TestAppContext| {
        cx.update(|cx| {
            let state = state.read(cx);
            (
                state.active_row(),
                state.active_column(),
                state.is_header_active(),
            )
        })
    };
    let set = |cx: &mut TestAppContext, row, column| {
        cx.update(|cx| state.update(cx, |state, _| state.set_active_cell(row, column)));
    };

    // Shift+Home and Shift+End go to the first and last body row, keep the
    // column, and replace the range from the anchor.
    set(cx, 10, 1);
    press(cx, &mounted, &["shift-home"]);
    assert_eq!(mounted.selections.borrow().last(), Some(&range(0, 10)));
    assert_eq!(active(cx), (Some(0), Some(1), false));
    press(cx, &mounted, &["shift-end"]);
    assert_eq!(mounted.selections.borrow().last(), Some(&range(10, 19)));
    assert_eq!(active(cx), (Some(19), Some(1), false));

    // The secondary modifier with Shift adds the range and keeps the
    // anchor: the next Shift+End still extends from row 10.
    press(cx, &mounted, &["secondary-shift-home"]);
    assert_eq!(mounted.selections.borrow().last(), Some(&range(0, 19)));
    press(cx, &mounted, &["shift-end"]);
    assert_eq!(mounted.selections.borrow().last(), Some(&range(10, 19)));

    // Page Up and Page Down move a viewport of body rows. Plain paging is a
    // move like Up and Down: it selects the row it lands on, alone.
    set(cx, 5, 1);
    let before = mounted.selections.borrow().len();
    press(cx, &mounted, &["pagedown"]);
    let page_target = active(cx).0.expect("Page Down stayed in the body");
    assert!(page_target > 5);
    assert_eq!(mounted.selections.borrow().len(), before + 1);
    assert_eq!(
        mounted.selections.borrow().last(),
        Some(&range(page_target, page_target))
    );
    set(cx, 5, 1);
    press(cx, &mounted, &["shift-pagedown"]);
    assert_eq!(active(cx), (Some(page_target), Some(1), false));
    assert_eq!(
        mounted.selections.borrow().last(),
        Some(&range(5, page_target))
    );
    // Clamped to the body, not the header, from near its start.
    set(cx, 1, 1);
    press(cx, &mounted, &["shift-pageup"]);
    assert_eq!(active(cx), (Some(0), Some(1), false));
    assert_eq!(mounted.selections.borrow().last(), Some(&range(0, 1)));

    // From the header the range starts at row zero and never selects the
    // header.
    cx.update(|cx| state.update(cx, |state, _| state.clear_active()));
    press(cx, &mounted, &["shift-end"]);
    assert_eq!(active(cx), (Some(19), Some(0), false));
    assert_eq!(mounted.selections.borrow().last(), Some(&range(0, 19)));
}

#[gpui_kit::test]
fn extended_secondary_shift_arrows_add_a_range_and_keep_the_rest(cx: &mut TestAppContext) {
    let mounted = mount_grid(
        cx,
        Config {
            mode: DataGridSelectionMode::Extended,
            rows: 6,
            ..Config::default()
        },
    );
    tab_in(cx, &mounted);
    // Row 0, then row 2 toggled in, which makes it the anchor.
    press(
        cx,
        &mounted,
        &["down", "secondary-down", "secondary-down", "space"],
    );
    assert_eq!(mounted.selections.borrow().last(), Some(&rows(&[0, 2])));
    // As in a list, row 0 stays and the range from the anchor is added.
    press(
        cx,
        &mounted,
        &["secondary-shift-down", "secondary-shift-down"],
    );
    assert_eq!(
        mounted.selections.borrow()[2..],
        [rows(&[0, 2, 3]), rows(&[0, 2, 3, 4])]
    );
    // Shift alone then replaces it with the range from the same anchor.
    press(cx, &mounted, &["shift-up"]);
    assert_eq!(mounted.selections.borrow().last(), Some(&rows(&[2, 3])));
}

#[gpui_kit::test]
fn extended_shift_end_on_the_last_row_selects_from_the_anchor(cx: &mut TestAppContext) {
    let mounted = mount_grid(
        cx,
        Config {
            mode: DataGridSelectionMode::Extended,
            rows: 5,
            ..Config::default()
        },
    );
    tab_in(cx, &mounted);
    // Row 1 selected and the anchor; the keyboard alone to the last row.
    press(
        cx,
        &mounted,
        &[
            "down",
            "down",
            "secondary-down",
            "secondary-down",
            "secondary-down",
        ],
    );
    assert_eq!(*mounted.selections.borrow(), [rows(&[0]), rows(&[1])]);
    // The keyboard does not move, and the range is still asked for, once.
    press(cx, &mounted, &["shift-end", "shift-end"]);
    assert_eq!(
        *mounted.selections.borrow(),
        [rows(&[0]), rows(&[1]), rows(&[1, 2, 3, 4])]
    );
    // Likewise from the first row with Shift+Home.
    press(
        cx,
        &mounted,
        &[
            "secondary-up",
            "secondary-up",
            "secondary-up",
            "secondary-up",
        ],
    );
    press(cx, &mounted, &["shift-home"]);
    assert_eq!(mounted.selections.borrow().last(), Some(&rows(&[0, 1])));
}

#[gpui_kit::test]
fn grid_extended_navigation_leaves_an_empty_body_alone(cx: &mut TestAppContext) {
    let mounted = mount_grid(
        cx,
        Config {
            mode: DataGridSelectionMode::Extended,
            rows: 0,
            ..Config::default()
        },
    );
    tab_in(cx, &mounted);
    press(
        cx,
        &mounted,
        &["shift-home", "shift-end", "shift-pageup", "shift-pagedown"],
    );
    assert!(mounted.selections.borrow().is_empty());
    on(cx, mounted.window, |_, cx| {
        let state = mounted.state();
        assert_eq!(state.read(cx).active_row(), None);
    });
}

#[gpui_kit::test]
fn extended_plain_page_keys_select_the_row_they_land_on(cx: &mut TestAppContext) {
    let mounted = mount_grid(
        cx,
        Config {
            mode: DataGridSelectionMode::Extended,
            rows: 20,
            height: Some(px(160.)),
            ..Config::default()
        },
    );
    tab_in(cx, &mounted);
    press(cx, &mounted, &["down"]);
    assert_eq!(mounted.selections.borrow().last(), Some(&rows(&[0])));
    press(cx, &mounted, &["pagedown"]);
    let landed = on(cx, mounted.window, |_, cx| {
        mounted.state().read(cx).active_row().expect("a body row")
    });
    assert!(landed > 0);
    // Plain paging is a move like Up and Down: the row it lands on is
    // selected alone.
    assert_eq!(mounted.selections.borrow().last(), Some(&rows(&[landed])));
    // Page Up from the first row lands on the header without selecting it.
    let state = mounted.state();
    cx.update(|cx| state.update(cx, |state, _| state.set_active_cell(0, 0)));
    let count = mounted.selections.borrow().len();
    press(cx, &mounted, &["pageup"]);
    on(cx, mounted.window, |_, cx| {
        assert!(mounted.state().read(cx).is_header_active());
    });
    assert_eq!(mounted.selections.borrow().len(), count);
}

#[gpui_kit::test]
fn extended_modified_page_up_from_the_header_does_nothing(cx: &mut TestAppContext) {
    let mounted = mount_grid(
        cx,
        Config {
            mode: DataGridSelectionMode::Extended,
            rows: 20,
            height: Some(px(160.)),
            ..Config::default()
        },
    );
    tab_in(cx, &mounted);
    press(
        cx,
        &mounted,
        &["shift-pageup", "secondary-shift-pageup", "secondary-pageup"],
    );
    assert!(mounted.moves.borrow().is_empty());
    on(cx, mounted.window, |_, cx| {
        // Still on the header (which the state leaves implicit until a key
        // moves it): no body row and no selection.
        assert_eq!(mounted.state().read(cx).active_row(), None);
    });
    assert!(mounted.selections.borrow().is_empty());
}

#[gpui_kit::test]
fn extended_secondary_page_keys_move_the_active_cell_only(cx: &mut TestAppContext) {
    let mounted = mount_grid(
        cx,
        Config {
            mode: DataGridSelectionMode::Extended,
            rows: 20,
            height: Some(px(160.)),
            ..Config::default()
        },
    );
    tab_in(cx, &mounted);
    press(cx, &mounted, &["down"]);
    let before = on(cx, mounted.window, |_, cx| {
        mounted.state().read(cx).active_row().unwrap()
    });
    let count = mounted.selections.borrow().len();
    press(cx, &mounted, &["secondary-pagedown"]);
    let after = on(cx, mounted.window, |_, cx| {
        mounted.state().read(cx).active_row().unwrap()
    });
    assert!(after > before);
    assert_eq!(mounted.selections.borrow().len(), count);
    press(cx, &mounted, &["secondary-pageup"]);
    let back = on(cx, mounted.window, |_, cx| {
        mounted.state().read(cx).active_row().unwrap()
    });
    assert!(back < after);
    assert_eq!(mounted.selections.borrow().len(), count);
}

#[gpui_kit::test]
fn extended_secondary_space_toggles_and_shift_space_extends(cx: &mut TestAppContext) {
    let mounted = mount_grid(
        cx,
        Config {
            mode: DataGridSelectionMode::Extended,
            rows: 6,
            ..Config::default()
        },
    );
    tab_in(cx, &mounted);
    press(cx, &mounted, &["down", "secondary-down"]);
    // The secondary modifier means what Space means: toggle, and anchor.
    press(cx, &mounted, &["secondary-space"]);
    assert_eq!(mounted.selections.borrow().last(), Some(&rows(&[0, 1])));
    press(cx, &mounted, &["secondary-down"]);
    // Shift extends from the anchor to the keyboard's row.
    press(cx, &mounted, &["shift-space"]);
    assert_eq!(mounted.selections.borrow().last(), Some(&rows(&[1, 2])));
}

#[gpui_kit::test]
fn select_all_requests_every_row_once_with_or_without_a_column(cx: &mut TestAppContext) {
    cx.update(|cx| {
        cx.bind_keys([
            KeyBinding::new(
                if cx.platform_info().is_mac() {
                    "cmd-a"
                } else {
                    "ctrl-a"
                },
                Outer,
                Some(OUTER),
            ),
            KeyBinding::new("shift-down", Outer, Some(OUTER)),
        ]);
    });
    for selection_column in [true, false] {
        let mounted = mount_grid(
            cx,
            Config {
                selection_column,
                ..Config::default()
            },
        );
        tab_in(cx, &mounted);
        press(cx, &mounted, &["secondary-a", "secondary-a"]);
        assert_eq!(*mounted.selections.borrow(), [rows(&[0, 1, 2])]);
        assert_eq!(mounted.outer.get(), 0);
    }
    for mode in [DataGridSelectionMode::None, DataGridSelectionMode::Single] {
        let mounted = mount_grid(
            cx,
            Config {
                mode,
                ..Config::default()
            },
        );
        tab_in(cx, &mounted);
        press(cx, &mounted, &["secondary-a", "shift-down"]);
        assert!(mounted.selections.borrow().is_empty());
        assert_eq!(mounted.outer.get(), 2);
    }
}

#[gpui_kit::test]
fn the_headers_checkbox_selects_every_row_or_none(cx: &mut TestAppContext) {
    let mounted = mount_grid(cx, Config::default());
    act(cx, &mounted, |window, cx| {
        window.click(part::SELECT_ALL, cx)
    });
    assert_eq!(*mounted.selections.borrow(), [rows(&[0, 1, 2])]);
    act(cx, &mounted, |window, cx| {
        window.click(part::SELECT_ALL, cx)
    });
    assert_eq!(mounted.selections.borrow().last(), Some(&rows(&[])));
    // From some rows, it is every row.
    act(cx, &mounted, |window, cx| window.click(row(1), cx));
    act(cx, &mounted, |window, cx| {
        window.click(part::SELECT_ALL, cx)
    });
    assert_eq!(mounted.selections.borrow().last(), Some(&rows(&[0, 1, 2])));
}

#[gpui_kit::test]
fn the_grid_shows_the_callers_selection_and_not_the_one_it_asked_for(cx: &mut TestAppContext) {
    let mounted = mount_grid(
        cx,
        Config {
            obeys: false,
            ..Config::default()
        },
    );
    act(cx, &mounted, |window, cx| window.click(row(1), cx));
    act(cx, &mounted, |window, cx| {
        window.within(row(1)).click(part::SELECT, cx)
    });
    assert_eq!(*mounted.selections.borrow(), [rows(&[1]), rows(&[1])]);
    on(cx, mounted.window, |window, _| {
        assert_eq!(window.find(row(1)).selected(), Some(false));
        let select = window.within(row(1)).find(part::SELECT);
        assert_eq!(select.checked(), Some(false));
    });
}

#[gpui_kit::test]
fn without_a_selection_column_hover_and_press_keep_the_selected_fill(cx: &mut TestAppContext) {
    for theme in [FluentAppearance::Light, FluentAppearance::Dark] {
        for appearance in [
            DataGridSelectionAppearance::None,
            DataGridSelectionAppearance::Neutral,
            DataGridSelectionAppearance::Brand,
        ] {
            let mounted = mount_grid(
                cx,
                Config {
                    appearance,
                    selection_column: false,
                    ..Config::default()
                },
            );
            *mounted.selected.borrow_mut() = rows(&[1]);
            cx.update(|cx| FluentTheme::change(theme, cx));
            act(cx, &mounted, |window, cx| {
                window.render_frame(cx);
                let colors = cx.fluent().colors;
                let fill = if appearance == DataGridSelectionAppearance::Brand {
                    colors.brand_background_2
                } else {
                    colors.subtle_background_selected
                };
                let bounds = window.find(row(1)).bounds();
                assert!(is_filled(window, bounds, fill));
                window.hover(row(1), cx);
                assert!(is_filled(window, bounds, fill));
                window.pointer_down(bounds.center(), MouseButton::Left, cx);
                assert!(is_filled(window, bounds, fill));
                window.pointer_up(bounds.center(), MouseButton::Left, cx);
            });
        }
    }
}

#[gpui_kit::test]
fn high_contrast_selection_has_matching_ink_and_a_leading_stroke_in_both_directions(
    cx: &mut TestAppContext,
) {
    use gpui_kit::base::LayoutDirection;
    for direction in [LayoutDirection::Ltr, LayoutDirection::Rtl] {
        let ink = Rc::new(Cell::new(None));
        let handle = mount(cx, VIEWPORT, {
            let ink = ink.clone();
            move |window, cx| {
                let state =
                    window.use_keyed_state("grid-state", cx, |_, cx| DataGridState::new(cx));
                let ink = ink.clone();
                vec![
                    DataGrid::new("grid", &state)
                        .column(DataGridColumn::new(FILE, "File"))
                        .row_count(2)
                        .with_selection_mode(DataGridSelectionMode::Single)
                        .selection_column(false)
                        .with_selection_appearance(DataGridSelectionAppearance::None)
                        .selected_rows([0])
                        .cell(move |cell, _, _| {
                            let ink = ink.clone();
                            canvas(
                                |_, _, _| (),
                                move |_, _, window, _| {
                                    if cell.row() == 0 {
                                        ink.set(Some(window.text_style().color));
                                    }
                                },
                            )
                            .size_full()
                        })
                        .w(WIDTH)
                        .into_any_element(),
                ]
            }
        });
        cx.update(|cx| {
            FluentTheme::change(FluentAppearance::HighContrast, cx);
            direction.set_global(cx);
        });
        on(cx, handle, |window, cx| {
            window.hover(row(1), cx);
            let theme = cx.fluent().clone();
            let colors = theme.colors;
            let width = theme.stroke.thick;
            let check = |window: &Window| {
                let bounds = window.find(row(0)).bounds();
                assert!(is_filled(window, bounds, colors.subtle_background_selected));
                assert_eq!(ink.get(), Some(colors.neutral_foreground_1_selected));
                for (ix, selected) in [(0, true), (1, false)] {
                    let bounds = window.find(row(ix)).bounds();
                    let x = if direction.is_rtl() {
                        bounds.right() - width
                    } else {
                        bounds.left()
                    };
                    assert_eq!(
                        painted_boxes(window)
                            .iter()
                            .any(|painted| painted.bounds.left() == x
                                && painted.bounds.top() == bounds.top()
                                && painted.bounds.size.width == width
                                && painted.bounds.bottom() == bounds.bottom() - theme.stroke.thin
                                && painted.has_background(colors.neutral_foreground_1_selected)),
                        selected
                    );
                }
            };
            check(window);
            let at = window.find(row(0)).bounds().center();
            window.pointer_move(at, None, cx);
            check(window);
            window.pointer_down(at, MouseButton::Left, cx);
            check(window);
            window.pointer_up(at, MouseButton::Left, cx);
        });
    }
}

#[gpui_kit::test]
fn a_selected_row_is_filled_as_its_appearance_says(cx: &mut TestAppContext) {
    for appearance in [
        DataGridSelectionAppearance::Brand,
        DataGridSelectionAppearance::Neutral,
        DataGridSelectionAppearance::None,
    ] {
        let mounted = mount_grid(
            cx,
            Config {
                appearance,
                ..Config::default()
            },
        );
        *mounted.selected.borrow_mut() = rows(&[1]);
        act(cx, &mounted, |window, _| window.refresh());
        on(cx, mounted.window, |window, cx| {
            let colors = &cx.fluent().colors;
            let bounds = window.find(row(1)).bounds();
            let (brand, neutral) = (
                is_filled(window, bounds, colors.brand_background_2),
                is_filled(window, bounds, colors.subtle_background_selected),
            );
            assert_eq!(
                (brand, neutral),
                match appearance {
                    DataGridSelectionAppearance::Brand => (true, false),
                    DataGridSelectionAppearance::Neutral => (false, true),
                    DataGridSelectionAppearance::None => (false, false),
                    _ => unreachable!("the test covers the three appearances"),
                },
                "{appearance:?}"
            );
            // A row that is not selected has neither.
            let other = window.find(row(0)).bounds();
            assert!(!is_filled(window, other, colors.brand_background_2));
            assert!(!is_filled(window, other, colors.subtle_background_selected));
        });
    }
}

/// The box the checkbox in a cell of the row at `index` painted: in its
/// Owner cell, or in its selection cell.
fn checkbox_box(window: &mut Window, index: usize, column: &'static str) -> PaintedBox {
    let bounds = window
        .within(row(index))
        .within(column)
        .find(fluent_components::checkbox::part::INDICATOR)
        .bounds();
    painted_boxes(window)
        .into_iter()
        .find(|painted| painted.bounds == bounds)
        .expect("the checkbox painted its indicator")
}

// High contrast fills a neutral selected row with the highlight, and an
// unchecked checkbox's own white stroke, or a mixed one's highlight,
// vanishes into it: one in the row is drawn in the row's text colour
// instead. A checked one keeps the
// reference's highlight box, whose tick is in that text colour already.
// Rows that are not selected, Light, Dark, and the brand-selected row,
// which is the page's black there, keep the checkbox's own colours.
#[gpui_kit::test]
fn a_checkbox_on_a_highlighted_selected_row_takes_the_row_colours(cx: &mut TestAppContext) {
    for ((appearance, selection, takes_row), state) in [
        (
            FluentAppearance::HighContrast,
            DataGridSelectionAppearance::Neutral,
            true,
        ),
        (
            FluentAppearance::HighContrast,
            DataGridSelectionAppearance::Brand,
            false,
        ),
        (
            FluentAppearance::Light,
            DataGridSelectionAppearance::Neutral,
            false,
        ),
        (
            FluentAppearance::Dark,
            DataGridSelectionAppearance::Neutral,
            false,
        ),
    ]
    .into_iter()
    .flat_map(|case| {
        [CheckboxState::Unchecked, CheckboxState::Indeterminate].map(|state| (case, state))
    }) {
        let mounted = mount_grid(
            cx,
            Config {
                appearance: selection,
                cell_checkboxes: Some(state),
                ..Config::default()
            },
        );
        cx.update(|cx| FluentTheme::change(appearance, cx));
        *mounted.selected.borrow_mut() = rows(&[1]);
        act(cx, &mounted, |window, _| window.refresh());
        on(cx, mounted.window, |window, cx| {
            let colors = cx.fluent().colors;
            let context = format!("{appearance:?} {selection:?} {state:?}");
            let ink = colors.neutral_foreground_1_hover;
            let (in_cell, checked) = (
                checkbox_box(window, 1, OWNER),
                checkbox_box(window, 1, part::SELECTION),
            );
            // The checkbox's own stroke in its state.
            let own = match state {
                CheckboxState::Indeterminate => colors.compound_brand_stroke,
                _ => colors.neutral_stroke_accessible,
            };
            let stroke = if takes_row { ink } else { own };
            assert_eq!(in_cell.border_color, stroke, "{context}: cell stroke");
            assert!(
                checked.has_background(colors.compound_brand_background),
                "{context}: checked fill"
            );
            // A row that is not selected keeps the checkbox's own colours.
            let other = checkbox_box(window, 0, OWNER);
            assert_eq!(other.border_color, own, "{context}: unselected row");
        });
        cx.update(|cx| FluentTheme::change(FluentAppearance::Light, cx));
    }
}

#[gpui_kit::test]
fn a_row_under_the_pointer_is_filled(cx: &mut TestAppContext) {
    let mounted = mount_grid(cx, Config::default());
    act(cx, &mounted, |window, cx| window.hover(row(1), cx));
    on(cx, mounted.window, |window, cx| {
        let hover = cx.fluent().colors.subtle_background_hover;
        assert!(is_filled(window, window.find(row(1)).bounds(), hover));
        assert!(!is_filled(window, window.find(row(0)).bounds(), hover));
    });
}

// ---------------------------------------------------------------------------
// The keyboard.
// ---------------------------------------------------------------------------

#[gpui_kit::test]
fn the_grid_is_one_tab_stop(cx: &mut TestAppContext) {
    let mounted = mount_grid(cx, Config::default());
    tab_in(cx, &mounted);
    assert!(is_grid_focused(cx, &mounted));
    on(cx, mounted.window, |window, _| {
        assert_eq!(window.find("grid").focused(), Some(true));
    });
    // On, past the grid's own checkboxes.
    press(cx, &mounted, &["tab"]);
    assert!(is_focused(cx, &mounted, "after"));
    // And back into the grid, not into its last checkbox.
    press(cx, &mounted, &["shift-tab"]);
    assert!(is_grid_focused(cx, &mounted));
    press(cx, &mounted, &["shift-tab"]);
    assert!(is_focused(cx, &mounted, "before"));
}

#[gpui_kit::test]
fn tab_passes_through_what_the_cells_hold_and_out_of_the_grid(cx: &mut TestAppContext) {
    let mounted = mount_grid(
        cx,
        Config {
            cell_buttons: true,
            ..Config::default()
        },
    );
    // Which of the grid, the buttons in its cells and the button after it
    // has focus.
    let stops: Vec<ElementId> = ["grid".into()]
        .into_iter()
        .chain((0..3).map(cell_button))
        .chain(["after".into()])
        .collect();
    let focused = |cx: &mut TestAppContext| {
        on(cx, mounted.window, |window, _| {
            stops
                .iter()
                .rev()
                .find(|id| window.find((*id).clone()).focused() == Some(true))
                .cloned()
        })
    };
    let walk = |cx: &mut TestAppContext, key: &str, steps: usize| {
        (0..steps)
            .map(|_| {
                press(cx, &mounted, &[key]);
                focused(cx)
            })
            .collect::<Vec<_>>()
    };

    tab_in(cx, &mounted);
    assert_eq!(focused(cx), Some("grid".into()));
    // Between one row's button and the next is the next row's checkbox,
    // which is the grid's own and gives focus back to the grid: Tab passes
    // it, so the walk ends after the grid and not in its first row again.
    assert_eq!(
        walk(cx, "tab", 4),
        [
            Some(cell_button(0)),
            Some(cell_button(1)),
            Some(cell_button(2)),
            Some("after".into())
        ]
    );
    // And back the way it came, to the grid.
    assert_eq!(
        walk(cx, "shift-tab", 4),
        [
            Some(cell_button(2)),
            Some(cell_button(1)),
            Some(cell_button(0)),
            Some("grid".into())
        ]
    );
}

#[gpui_kit::test]
fn the_keyboard_starts_on_the_headers_first_cell_and_the_arrows_move_it(cx: &mut TestAppContext) {
    let mounted = mount_grid(cx, Config::default());
    on(cx, mounted.window, |window, _| {
        assert_eq!(ring(window), None)
    });
    tab_in(cx, &mounted);
    let at = |cx: &mut TestAppContext| on(cx, mounted.window, |window, _| ring(window));
    let expect = |cx: &mut TestAppContext, bounds: fn(&mut Window) -> Bounds<Pixels>| {
        let wanted = on(cx, mounted.window, |window, _| ringed(bounds(window)));
        assert_eq!(at(cx), Some(wanted));
    };
    expect(cx, |window| window.find(part::HEADER_SELECTION).bounds());
    press(cx, &mounted, &["right"]);
    expect(cx, |window| header_cell(window, FILE));
    press(cx, &mounted, &["down"]);
    expect(cx, |window| cell(window, 0, FILE));
    press(cx, &mounted, &["down", "right"]);
    expect(cx, |window| cell(window, 1, OWNER));
    // The last column is as far as Right goes.
    press(cx, &mounted, &["right"]);
    expect(cx, |window| cell(window, 1, OWNER));
    press(cx, &mounted, &["left", "left"]);
    expect(cx, |window| {
        window.within(row(1)).find(part::SELECTION).bounds()
    });
    press(cx, &mounted, &["left"]);
    expect(cx, |window| {
        window.within(row(1)).find(part::SELECTION).bounds()
    });
    press(cx, &mounted, &["up", "up"]);
    expect(cx, |window| window.find(part::HEADER_SELECTION).bounds());
    // The header is as far as Up goes, and the last row as far as Down.
    press(cx, &mounted, &["up"]);
    expect(cx, |window| window.find(part::HEADER_SELECTION).bounds());
    press(cx, &mounted, &["down", "down", "down", "down", "down"]);
    expect(cx, |window| {
        window.within(row(2)).find(part::SELECTION).bounds()
    });
    let state = mounted.state();
    cx.update(|cx| {
        assert_eq!(state.read(cx).active_row(), Some(2));
        assert_eq!(state.read(cx).active_column(), None);
        assert!(!state.read(cx).is_header_active());
    });
}

#[gpui_kit::test]
fn home_and_end_go_to_the_ends_of_a_row_and_with_control_of_the_grid(cx: &mut TestAppContext) {
    let mounted = mount_grid(cx, Config::default());
    tab_in(cx, &mounted);
    let state = mounted.state();
    let at = |cx: &mut TestAppContext| {
        cx.update(|cx| {
            let state = state.read(cx);
            (
                state.is_header_active(),
                state.active_row(),
                state.active_column(),
            )
        })
    };
    press(cx, &mounted, &["down", "end"]);
    assert_eq!(at(cx), (false, Some(0), Some(1)));
    press(cx, &mounted, &["home"]);
    assert_eq!(at(cx), (false, Some(0), None));
    press(cx, &mounted, &["secondary-end"]);
    assert_eq!(at(cx), (false, Some(2), Some(1)));
    #[cfg(target_os = "macos")]
    {
        // The secondary modifier is Command on macOS, as it is in List;
        // Ctrl+Home is not bound there.
        press(cx, &mounted, &["ctrl-home"]);
        assert_eq!(at(cx), (false, Some(2), Some(1)));
    }
    press(cx, &mounted, &["secondary-home"]);
    assert_eq!(at(cx), (true, None, None));
}

#[gpui_kit::test]
fn space_on_the_selected_row_in_single_mode_asks_only_once(cx: &mut TestAppContext) {
    let mounted = mount_grid(
        cx,
        Config {
            mode: DataGridSelectionMode::Single,
            ..Config::default()
        },
    );
    tab_in(cx, &mounted);
    press(
        cx,
        &mounted,
        &["down", "space", "shift-space", "secondary-space", "space"],
    );
    assert_eq!(*mounted.selections.borrow(), [rows(&[0])]);
}

#[gpui_kit::test]
fn space_selects_the_row_the_keyboard_is_on(cx: &mut TestAppContext) {
    let mounted = mount_grid(cx, Config::default());
    tab_in(cx, &mounted);
    press(cx, &mounted, &["down", "down", "right", "space"]);
    assert_eq!(*mounted.selections.borrow(), [rows(&[1])]);
    press(cx, &mounted, &["space"]);
    assert_eq!(mounted.selections.borrow().last(), Some(&rows(&[])));
    // On the header's selection cell it is every row.
    press(cx, &mounted, &["secondary-home", "space"]);
    assert_eq!(mounted.selections.borrow().last(), Some(&rows(&[0, 1, 2])));
    assert!(is_grid_focused(cx, &mounted));
}

#[gpui_kit::test]
fn enter_and_space_on_a_sortable_header_sort_by_it(cx: &mut TestAppContext) {
    let mounted = mount_grid(cx, Config::default());
    tab_in(cx, &mounted);
    press(cx, &mounted, &["right", "enter"]);
    assert_eq!(*mounted.sorts.borrow(), [DataGridSort::ascending(0)]);
    press(cx, &mounted, &["space"]);
    assert_eq!(
        mounted.sorts.borrow().last(),
        Some(&DataGridSort::descending(0))
    );
    // The Owner column is not sortable, and Enter on a row is nothing in a
    // grid nobody listens to for it.
    press(cx, &mounted, &["right", "enter", "space", "down", "enter"]);
    assert_eq!(mounted.sorts.borrow().len(), 2);
    assert!(mounted.selections.borrow().is_empty());
}

// ---------------------------------------------------------------------------
// Activating a row.
// ---------------------------------------------------------------------------

fn activating() -> Config {
    Config {
        activates: true,
        ..Config::default()
    }
}

#[gpui_kit::test]
fn row_activation_reports_each_click_and_enter_with_their_modifiers(cx: &mut TestAppContext) {
    let mounted = mount_grid(cx, activating());
    act(cx, &mounted, |window, cx| {
        window.within(row(1)).click_with_options(
            FILE,
            ClickOptions::new()
                .with_count(2)
                .with_modifiers(Modifiers::shift()),
            cx,
        );
    });
    press(cx, &mounted, &["space", "enter"]);
    let events = mounted.activations.borrow();
    assert_eq!(events.len(), 3);
    for (ix, event) in events[..2].iter().enumerate() {
        assert_eq!(event.row(), 1);
        assert_eq!(
            event.activation().source(),
            RowActivationSource::Pointer {
                click_count: ix + 1
            }
        );
        assert_eq!(event.activation().modifiers(), Modifiers::shift());
    }
    assert_eq!(events[2].row(), 1);
    assert_eq!(events[2].activation().source(), RowActivationSource::Enter);
    assert_eq!(events[2].activation().modifiers(), Modifiers::default());
}

#[gpui_kit::test]
fn a_press_on_a_row_activates_it_with_or_without_a_selection_column(cx: &mut TestAppContext) {
    // Rows that cannot be selected.
    let mounted = mount_grid(
        cx,
        Config {
            mode: DataGridSelectionMode::None,
            ..activating()
        },
    );
    act(cx, &mounted, |window, cx| {
        let at = cell(window, 1, OWNER).center();
        window.pointer_down(at, MouseButton::Left, cx);
        window.pointer_up(at, MouseButton::Left, cx);
    });
    assert_eq!(mounted.activated_rows(), [1]);
    assert!(mounted.selections.borrow().is_empty());

    // Rows that can: the press asks for the selection and activates the row.
    let mounted = mount_grid(cx, activating());
    act(cx, &mounted, |window, cx| {
        let at = cell(window, 2, FILE).center();
        window.pointer_down(at, MouseButton::Left, cx);
        window.pointer_up(at, MouseButton::Left, cx);
    });
    assert_eq!(*mounted.selections.borrow(), [rows(&[2])]);
    assert_eq!(mounted.activated_rows(), [2]);
    // A press on the row's checkbox selects and activates nothing.
    act(cx, &mounted, |window, cx| {
        let at = window.within(row(0)).find(part::SELECT).bounds().center();
        window.pointer_down(at, MouseButton::Left, cx);
        window.pointer_up(at, MouseButton::Left, cx);
    });
    assert_eq!(mounted.selections.borrow().len(), 2);
    assert_eq!(mounted.activated_rows(), [2]);
    // Nor does a press on a header.
    act(cx, &mounted, |window, cx| {
        let at = header_cell(window, FILE).center();
        window.pointer_down(at, MouseButton::Left, cx);
        window.pointer_up(at, MouseButton::Left, cx);
    });
    assert_eq!(mounted.activated_rows(), [2]);
}

#[gpui_kit::test]
fn enter_on_a_cell_of_the_body_activates_its_row(cx: &mut TestAppContext) {
    let mounted = mount_grid(cx, activating());
    tab_in(cx, &mounted);
    // On the header Enter is the header's: it sorts, or it is nothing.
    press(cx, &mounted, &["enter", "right", "enter"]);
    assert!(mounted.activations.borrow().is_empty());
    assert_eq!(*mounted.sorts.borrow(), [DataGridSort::ascending(0)]);
    // On a row's cell in the selection column, and on its cells after it.
    press(cx, &mounted, &["down", "left", "enter"]);
    assert_eq!(mounted.activated_rows(), [0]);
    press(cx, &mounted, &["down", "right", "enter", "right", "enter"]);
    assert_eq!(mounted.activated_rows(), [0, 1, 1]);
    // Enter selects nothing: Space does.
    assert!(mounted.selections.borrow().is_empty());
    // Of all those, only Enter on the header's first cell, which holds the
    // checkbox that selects every row, went past the grid.
    assert_eq!(mounted.outer.get(), 1);
}

#[gpui_kit::test]
fn enter_on_a_row_activates_it_in_a_grid_of_rows(cx: &mut TestAppContext) {
    let mounted = mount_grid(
        cx,
        Config {
            focus_mode: DataGridFocusMode::Row,
            ..activating()
        },
    );
    tab_in(cx, &mounted);
    press(cx, &mounted, &["down", "down", "down", "enter"]);
    assert_eq!(mounted.activated_rows(), [2]);
}

#[gpui_kit::test]
fn keys_the_grid_has_nothing_to_do_with_reach_the_application(cx: &mut TestAppContext) {
    // Nobody listens for a row being activated: Enter on one is not the
    // grid's, and neither is Escape.
    let mounted = mount_grid(cx, Config::default());
    tab_in(cx, &mounted);
    press(cx, &mounted, &["down", "enter"]);
    assert_eq!(mounted.outer.get(), 1);
    press(cx, &mounted, &["escape"]);
    assert_eq!(mounted.outer.get(), 2);
    // On a header that sorts, Enter is the grid's.
    press(cx, &mounted, &["up", "right", "enter"]);
    assert_eq!(mounted.outer.get(), 2);
    assert_eq!(mounted.sorts.borrow().len(), 1);
    // On one that does not, it is not.
    press(cx, &mounted, &["right", "enter"]);
    assert_eq!(mounted.outer.get(), 3);

    // Somebody listens: Enter on a row is the grid's.
    let mounted = mount_grid(cx, activating());
    tab_in(cx, &mounted);
    press(cx, &mounted, &["down", "enter"]);
    assert_eq!(mounted.outer.get(), 0);
    assert_eq!(mounted.activated_rows(), [0]);
}

#[gpui_kit::test]
fn in_composite_mode_enter_goes_from_a_row_into_its_cells_and_escape_back(cx: &mut TestAppContext) {
    let mounted = mount_grid(
        cx,
        Config {
            focus_mode: DataGridFocusMode::Composite,
            ..activating()
        },
    );
    tab_in(cx, &mounted);
    press(cx, &mounted, &["down", "enter"]);
    on(cx, mounted.window, |window, _| {
        let selection = window.within(row(0)).find(part::SELECTION).bounds();
        assert_eq!(ring(window), Some(ringed(selection)));
    });
    assert!(mounted.activations.borrow().is_empty());
    // On a cell Enter is the row's action.
    press(cx, &mounted, &["right", "enter"]);
    assert_eq!(mounted.activated_rows(), [0]);
    // Escape goes back to the row, and from the row is not the grid's.
    press(cx, &mounted, &["escape"]);
    on(cx, mounted.window, |window, _| {
        let bounds = window.find(row(0)).bounds();
        assert_eq!(ring(window), Some(ringed(bounds)));
    });
    assert_eq!(mounted.outer.get(), 0);
    press(cx, &mounted, &["escape"]);
    assert_eq!(mounted.outer.get(), 1);
}

// ---------------------------------------------------------------------------
// A grid whose rows can be selected, without its selection column.
// ---------------------------------------------------------------------------

#[gpui_kit::test]
fn a_grid_can_select_its_rows_without_a_selection_column(cx: &mut TestAppContext) {
    let config = Config {
        mode: DataGridSelectionMode::Single,
        selection_column: false,
        ..Config::default()
    };
    let mounted = mount_grid(cx, config.clone());
    on(cx, mounted.window, |window, _| {
        assert!(window.try_find(part::SELECTION).is_none());
        assert!(window.try_find(part::SELECT).is_none());
        assert!(window.try_find(part::HEADER_SELECTION).is_none());
        // The columns have the whole width.
        let grid = window.find("grid").bounds();
        assert_eq!(cell(window, 0, FILE).origin.x, grid.origin.x);
        assert_eq!(cell(window, 0, FILE).size.width, WIDTH / 2.);
        // A row still says whether it is selected.
        assert_eq!(window.find(row(1)).selected(), Some(false));
    });

    // A press on a row selects it, and the row is filled as a selected row.
    act(cx, &mounted, |window, cx| {
        let at = cell(window, 1, FILE).center();
        window.pointer_down(at, MouseButton::Left, cx);
        window.pointer_up(at, MouseButton::Left, cx);
    });
    assert_eq!(*mounted.selections.borrow(), [rows(&[1])]);
    on(cx, mounted.window, |window, cx| {
        assert_eq!(window.find(row(1)).selected(), Some(true));
        // Away from the row, which the pointer is still over.
        window.pointer_move(point(px(880.), px(780.)), None, cx);
    });
    act(cx, &mounted, |window, _| window.refresh());
    on(cx, mounted.window, |window, cx| {
        let fill = cx.fluent().colors.brand_background_2;
        assert!(is_filled(window, window.find(row(1)).bounds(), fill));
    });

    // Space selects the row the keyboard is on: the press left it on the
    // row's first cell, and there is no cell before that one.
    tab_in(cx, &mounted);
    on(cx, mounted.window, |window, _| {
        assert_eq!(ring(window), Some(ringed(cell(window, 1, FILE))));
    });
    press(cx, &mounted, &["left", "up", "space"]);
    on(cx, mounted.window, |window, _| {
        assert_eq!(ring(window), Some(ringed(cell(window, 0, FILE))));
    });
    assert_eq!(mounted.selections.borrow().last(), Some(&rows(&[0])));

    // A grid of many selections has no checkbox that selects them all.
    let mounted = mount_grid(
        cx,
        Config {
            mode: DataGridSelectionMode::Multiselect,
            ..config
        },
    );
    on(cx, mounted.window, |window, _| {
        assert!(window.try_find(part::SELECT_ALL).is_none());
    });
}

// ---------------------------------------------------------------------------
// A column whose cells hold controls.
// ---------------------------------------------------------------------------

fn controls() -> Config {
    Config {
        cell_buttons: true,
        group: true,
        activates: true,
        ..Config::default()
    }
}

#[gpui_kit::test]
fn a_press_in_a_cell_of_controls_is_not_a_press_on_the_row(cx: &mut TestAppContext) {
    let mounted = mount_grid(cx, controls());
    act(cx, &mounted, |window, cx| window.click(more_button(1), cx));
    assert_eq!(*mounted.presses.borrow(), [more_button(1)]);
    assert!(mounted.selections.borrow().is_empty());
    assert!(mounted.activations.borrow().is_empty());
    // The grid did not take the focus the button took.
    assert!(!is_grid_focused(cx, &mounted));
    on(cx, mounted.window, |window, _| {
        assert_eq!(window.find(more_button(1)).focused(), Some(true));
    });

    // Nor is a press beside the buttons, in the cell's own padding.
    act(cx, &mounted, |window, cx| {
        let at = cell(window, 2, OWNER).origin + point(px(2.), px(2.));
        window.pointer_down(at, MouseButton::Left, cx);
        window.pointer_up(at, MouseButton::Left, cx);
    });
    assert!(mounted.selections.borrow().is_empty());
    assert!(mounted.activations.borrow().is_empty());

    // The cells of the other column are the row's as before.
    act(cx, &mounted, |window, cx| {
        let at = cell(window, 2, FILE).center();
        window.pointer_down(at, MouseButton::Left, cx);
        window.pointer_up(at, MouseButton::Left, cx);
    });
    assert_eq!(*mounted.selections.borrow(), [rows(&[2])]);
    assert_eq!(mounted.activated_rows(), [2]);
    // None of the three presses reached what is around the grid: the button
    // and the cell keep theirs, and the row keeps the one it handled.
    assert_eq!(mounted.outer_clicks.get(), 0);
}

#[gpui_kit::test]
fn a_press_on_a_row_does_not_reach_what_the_grid_is_in(cx: &mut TestAppContext) {
    let mounted = mount_grid(
        cx,
        Config {
            activates: true,
            ..Config::default()
        },
    );
    act(cx, &mounted, |window, cx| {
        let at = cell(window, 1, FILE).center();
        window.pointer_down(at, MouseButton::Left, cx);
        window.pointer_up(at, MouseButton::Left, cx);
    });
    assert_eq!(mounted.activated_rows(), [1]);
    assert_eq!(mounted.outer_clicks.get(), 0);
}

#[gpui_kit::test]
fn tab_passes_a_grid_with_cells_of_controls_as_one_stop(cx: &mut TestAppContext) {
    let mounted = mount_grid(cx, controls());
    tab_in(cx, &mounted);
    assert!(is_grid_focused(cx, &mounted));
    press(cx, &mounted, &["tab"]);
    assert!(is_focused(cx, &mounted, "after"));
    // Back into the grid, and not onto the last button in it.
    press(cx, &mounted, &["shift-tab"]);
    assert!(is_grid_focused(cx, &mounted));
    press(cx, &mounted, &["shift-tab"]);
    assert!(is_focused(cx, &mounted, "before"));
}

#[gpui_kit::test]
fn enter_moves_into_a_cell_of_controls_and_escape_back_to_the_cell(cx: &mut TestAppContext) {
    let mounted = mount_grid(cx, controls());
    let focused = |cx: &mut TestAppContext, id: ElementId| {
        on(cx, mounted.window, |window, _| {
            window.find(id).focused() == Some(true)
        })
    };
    tab_in(cx, &mounted);
    // Down to the first row, and along it to the Owner cell.
    press(cx, &mounted, &["down", "right", "right", "enter"]);
    assert!(focused(cx, cell_button(0)));
    assert!(mounted.activations.borrow().is_empty());
    // Tab moves among the cell's controls and round, both ways.
    press(cx, &mounted, &["tab"]);
    assert!(focused(cx, more_button(0)));
    press(cx, &mounted, &["tab"]);
    assert!(focused(cx, cell_button(0)));
    press(cx, &mounted, &["shift-tab"]);
    assert!(focused(cx, more_button(0)));
    // Enter there is the button's.
    press(cx, &mounted, &["enter"]);
    assert_eq!(*mounted.presses.borrow(), [more_button(0)]);
    assert!(mounted.activations.borrow().is_empty());
    // The arrow keys are not the grid's while focus is in the cell.
    press(cx, &mounted, &["down"]);
    assert!(focused(cx, more_button(0)));

    // Escape is the grid's: back to the cell, with the indicator on it.
    let heard = mounted.outer.get();
    press(cx, &mounted, &["escape"]);
    assert!(is_grid_focused(cx, &mounted));
    assert_eq!(mounted.outer.get(), heard);
    let state = mounted.state();
    on(cx, mounted.window, |window, cx| {
        assert_eq!(state.read(cx).active_row(), Some(0));
        assert_eq!(state.read(cx).active_column(), Some(1));
        assert_eq!(ring(window), Some(ringed(cell(window, 0, OWNER))));
    });
    // From the grid Tab leaves it, as from any cell.
    press(cx, &mounted, &["tab"]);
    assert!(is_focused(cx, &mounted, "after"));
}

#[gpui_kit::test]
fn enter_on_a_cell_of_controls_that_holds_none_activates_the_row(cx: &mut TestAppContext) {
    let mounted = mount_grid(
        cx,
        Config {
            cell_buttons: false,
            ..controls()
        },
    );
    tab_in(cx, &mounted);
    press(cx, &mounted, &["down", "right", "right", "enter"]);
    assert_eq!(mounted.activated_rows(), [0]);
    assert!(is_grid_focused(cx, &mounted));
}

#[gpui_kit::test]
fn a_column_can_be_named_apart_from_its_title(cx: &mut TestAppContext) {
    let mounted = mount_grid(
        cx,
        Config {
            owner_label: Some("Who owns the file"),
            ..Config::default()
        },
    );
    on(cx, mounted.window, |window, _| {
        let header = window.within(part::HEADER).find(OWNER);
        assert_eq!(header.role(), Some(Role::ColumnHeader));
        assert_eq!(header.label(), Some("Who owns the file"));
        // A column that was given no name is named by its title.
        assert_eq!(window.within(part::HEADER).find(FILE).label(), Some("File"));
    });
}

#[gpui_kit::test]
fn the_focus_indicator_shows_for_the_keyboard_and_not_for_the_pointer(cx: &mut TestAppContext) {
    let mounted = mount_grid(cx, Config::default());
    act(cx, &mounted, |window, cx| {
        window.within(row(1)).click(OWNER, cx)
    });
    // The press moved focus to the grid, and the keyboard to the cell.
    assert!(is_grid_focused(cx, &mounted));
    on(cx, mounted.window, |window, _| {
        assert_eq!(ring(window), None)
    });
    let state = mounted.state();
    cx.update(|cx| {
        assert_eq!(state.read(cx).active_row(), Some(1));
        assert_eq!(state.read(cx).active_column(), Some(1));
    });
    // A key shows the indicator, a cell on from where the press was.
    press(cx, &mounted, &["down"]);
    on(cx, mounted.window, |window, _| {
        assert_eq!(ring(window), Some(ringed(cell(window, 2, OWNER))));
    });
}

#[gpui_kit::test]
fn in_row_mode_the_keyboard_is_on_whole_rows(cx: &mut TestAppContext) {
    let mounted = mount_grid(
        cx,
        Config {
            focus_mode: DataGridFocusMode::Row,
            ..Config::default()
        },
    );
    tab_in(cx, &mounted);
    on(cx, mounted.window, |window, _| {
        let header = window.find(part::HEADER_ROW).bounds();
        assert_eq!(ring(window), Some(ringed(header)));
    });
    press(cx, &mounted, &["down", "down", "right", "left"]);
    on(cx, mounted.window, |window, _| {
        let bounds = window.find(row(1)).bounds();
        assert_eq!(ring(window), Some(ringed(bounds)));
    });
    press(cx, &mounted, &["space"]);
    assert_eq!(*mounted.selections.borrow(), [rows(&[1])]);
}

#[gpui_kit::test]
fn in_composite_mode_right_goes_from_a_row_into_its_cells(cx: &mut TestAppContext) {
    let mounted = mount_grid(
        cx,
        Config {
            focus_mode: DataGridFocusMode::Composite,
            ..Config::default()
        },
    );
    tab_in(cx, &mounted);
    press(cx, &mounted, &["down"]);
    on(cx, mounted.window, |window, _| {
        let bounds = window.find(row(0)).bounds();
        assert_eq!(ring(window), Some(ringed(bounds)));
    });
    press(cx, &mounted, &["right", "right"]);
    on(cx, mounted.window, |window, _| {
        assert_eq!(ring(window), Some(ringed(cell(window, 0, FILE))));
    });
    // Down keeps the column; Left from the first cell is the row again.
    press(cx, &mounted, &["down", "left", "left"]);
    on(cx, mounted.window, |window, _| {
        let bounds = window.find(row(1)).bounds();
        assert_eq!(ring(window), Some(ringed(bounds)));
    });
}

#[gpui_kit::test]
fn with_no_focus_mode_the_grids_controls_are_tab_stops_themselves(cx: &mut TestAppContext) {
    let mounted = mount_grid(
        cx,
        Config {
            focus_mode: DataGridFocusMode::None,
            ..Config::default()
        },
    );
    tab_in(cx, &mounted);
    assert!(!is_grid_focused(cx, &mounted));
    assert!(is_focused(cx, &mounted, part::SELECT_ALL));
    on(cx, mounted.window, |window, _| {
        assert_eq!(ring(window), None)
    });
    // The arrows move nothing.
    press(cx, &mounted, &["down", "right"]);
    assert!(is_focused(cx, &mounted, part::SELECT_ALL));
    // The sortable header is next, and Enter on it sorts.
    press(cx, &mounted, &["tab"]);
    on(cx, mounted.window, |window, _| {
        let header = window.within(part::HEADER).find(FILE);
        assert_eq!(header.focused(), Some(true));
        assert_eq!(ring(window), Some(ringed(header.bounds())));
    });
    press(cx, &mounted, &["enter"]);
    assert_eq!(*mounted.sorts.borrow(), [DataGridSort::ascending(0)]);
    press(cx, &mounted, &["space"]);
    assert_eq!(
        mounted.sorts.borrow().last(),
        Some(&DataGridSort::descending(0))
    );
    assert_eq!(mounted.sorts.borrow().len(), 2);
    // Then the first row's checkbox.
    press(cx, &mounted, &["tab"]);
    on(cx, mounted.window, |window, _| {
        let select = window.within(row(0)).find(part::SELECT);
        assert_eq!(select.focused(), Some(true));
    });
}

#[gpui_kit::test]
fn tab_and_enter_reveal_the_active_group_cell_after_scrolling_away(cx: &mut TestAppContext) {
    let mounted = mount_grid(
        cx,
        Config {
            cell_buttons: true,
            group: true,
            ..many()
        },
    );
    let state = mounted.state();
    act(cx, &mounted, |_, cx| {
        state.update(cx, |state, _| state.set_active_cell(500, 1));
    });
    let scroll_away = |cx: &mut TestAppContext| {
        act(cx, &mounted, |_, cx| state.read(cx).scroll_to_row(0));
        on(cx, mounted.window, |window, _| {
            assert!(window.try_find(row(500)).is_none());
        });
    };
    scroll_away(cx);
    tab_in(cx, &mounted);
    on(cx, mounted.window, |window, _| {
        assert!(window.try_find(row(500)).is_some());
    });
    scroll_away(cx);
    press(cx, &mounted, &["enter"]);
    assert!(is_grid_focused(cx, &mounted));
    on(cx, mounted.window, |window, _| {
        assert!(window.try_find(row(500)).is_some());
    });
    press(cx, &mounted, &["enter"]);
    on(cx, mounted.window, |window, _| {
        assert_eq!(window.find(cell_button(500)).focused(), Some(true));
    });
}

#[gpui_kit::test]
fn setting_the_active_row_reveals_it_without_reporting_a_move(cx: &mut TestAppContext) {
    let mounted = mount_grid(
        cx,
        Config {
            focus_mode: DataGridFocusMode::Composite,
            ..many()
        },
    );
    let state = mounted.state();
    act(cx, &mounted, |window, cx| {
        state.update(cx, |state, _| state.set_active_row(500));
        window.refresh();
    });
    tab_in(cx, &mounted);
    on(cx, mounted.window, |window, cx| {
        assert_eq!(state.read(cx).active_row(), Some(500));
        assert_eq!(state.read(cx).active_column(), None);
        assert_eq!(ring(window), Some(ringed(window.find(row(500)).bounds())));
    });
    cx.update(|cx| state.update(cx, |state, _| state.set_active_cell(500, 1)));
    assert!(mounted.moves.borrow().is_empty());
}

#[gpui_kit::test]
fn active_changes_report_only_new_places_including_a_control_cell(cx: &mut TestAppContext) {
    let mounted = mount_grid(cx, controls());
    tab_in(cx, &mounted);
    press(cx, &mounted, &["up", "right", "down", "left", "left"]);
    for _ in 0..2 {
        act(cx, &mounted, |window, cx| {
            window.within(row(1)).click(FILE, cx)
        });
        act(cx, &mounted, |window, cx| window.click(more_button(1), cx));
        act(cx, &mounted, |window, cx| window.click(cell_button(1), cx));
    }
    let moves = mounted.moves.borrow();
    let places = moves
        .iter()
        .map(|at| (at.row(), at.column()))
        .collect::<Vec<_>>();
    assert_eq!(
        places,
        [
            (None, Some(0)),
            (Some(0), Some(0)),
            (Some(0), None),
            (Some(1), Some(0)),
            (Some(1), Some(1)),
            (Some(1), Some(0)),
            (Some(1), Some(1)),
        ]
    );
    assert!(moves[0].is_header());
    assert!(moves[2].is_selection_cell());
    assert!(!moves[3].is_header());
    assert!(!moves[3].is_selection_cell());
}

#[gpui_kit::test]
fn the_caller_can_put_the_keyboard_on_a_cell(cx: &mut TestAppContext) {
    let mounted = mount_grid(cx, Config::default());
    let state = mounted.state();
    cx.update(|cx| state.update(cx, |state, _| state.set_active_cell(2, 1)));
    tab_in(cx, &mounted);
    on(cx, mounted.window, |window, _| {
        assert_eq!(ring(window), Some(ringed(cell(window, 2, OWNER))));
    });
    cx.update(|cx| state.update(cx, |state, _| state.clear_active()));
    act(cx, &mounted, |window, _| window.refresh());
    on(cx, mounted.window, |window, _| {
        let first = window.find(part::HEADER_SELECTION).bounds();
        assert_eq!(ring(window), Some(ringed(first)));
    });
}

// ---------------------------------------------------------------------------
// Large data.
// ---------------------------------------------------------------------------

/// A grid of ten thousand rows, held to 303px: a header and six rows.
fn many() -> Config {
    Config {
        rows: 10_000,
        height: Some(px(303.)),
        ..Config::default()
    }
}

#[gpui_kit::test]
fn a_grid_of_thousands_of_rows_builds_the_rows_in_view(cx: &mut TestAppContext) {
    let mounted = mount_grid(cx, many());
    on(cx, mounted.window, |window, _| {
        let grid = window.find("grid").bounds();
        assert_eq!(grid.size.height, px(303.));
        let body = window.find(part::BODY).bounds();
        assert_eq!(body.size.height, px(270.));
        // The rows that are in the frame are the first screenful.
        assert!(window.try_find(row(0)).is_some());
        assert!(window.try_find(row(5)).is_some());
        assert!(window.try_find(row(50)).is_none());
        assert!(window.try_find(row(9_999)).is_none());
    });
    // The caller was asked for a screenful of cells, not ten thousand rows'.
    let built = mounted.built.borrow();
    assert!(built.len() <= 12, "{} rows were built", built.len());
    assert!(built.iter().all(|row| *row < 12));
}

#[gpui_kit::test]
fn the_keyboard_reaches_the_last_of_thousands_of_rows_and_brings_it_into_view(
    cx: &mut TestAppContext,
) {
    let mounted = mount_grid(cx, many());
    tab_in(cx, &mounted);
    mounted.built.borrow_mut().clear();
    press(cx, &mounted, &["secondary-end"]);
    let state = mounted.state();
    cx.update(|cx| assert_eq!(state.read(cx).active_row(), Some(9_999)));
    on(cx, mounted.window, |window, _| {
        let body = window.find(part::BODY).bounds();
        let last = window.find(row(9_999)).bounds();
        assert!(last.origin.y >= body.origin.y);
        assert_eq!(last.bottom(), body.bottom());
        assert!(window.try_find(row(0)).is_none());
        assert_eq!(ring(window), Some(ringed(cell(window, 9_999, OWNER))));
    });
    // Still a screenful: the rows between were never built.
    let built = mounted.built.borrow();
    assert!(built.len() <= 24, "{} rows were built", built.len());
    assert!(built.iter().all(|row| *row < 12 || *row > 9_980));
}

#[gpui_kit::test]
fn paging_counts_whole_rows_including_the_control_and_divider(cx: &mut TestAppContext) {
    for (size, selection_column, height, count) in [
        // 96px of body, with or without 32px selection controls.
        (DataGridSize::ExtraSmall, true, px(128.), 3),
        (DataGridSize::ExtraSmall, false, px(128.), 4),
        // 132px fits only two rows of 44px plus a 1px divider each.
        (DataGridSize::Medium, true, px(165.), 2),
    ] {
        let mounted = mount_grid(
            cx,
            Config {
                size,
                selection_column,
                height: Some(height),
                ..many()
            },
        );
        tab_in(cx, &mounted);
        press(cx, &mounted, &["down", "pagedown"]);
        let state = mounted.state();
        cx.update(|cx| assert_eq!(state.read(cx).active_row(), Some(count)));
        press(cx, &mounted, &["pageup"]);
        cx.update(|cx| assert_eq!(state.read(cx).active_row(), Some(0)));
    }
}

// The page keys and `scroll_to_row` go by the height the caller set, to the
// last of ten thousand rows.
#[gpui_kit::test]
fn paging_and_scrolling_go_by_the_callers_row_height(cx: &mut TestAppContext) {
    // 240px of body under a header of 33px, or of 32px with no line.
    for (size, mode, asked, height, page) in [
        (DataGridSize::Medium, "none", 24., 273., 10),
        (DataGridSize::Medium, "none", 32., 273., 7),
        (DataGridSize::Medium, "none", 56., 273., 4),
        (DataGridSize::ExtraSmall, "none", 32., 272., 7),
        // 33px, for the selection control.
        (DataGridSize::Medium, "many", 24., 273., 7),
    ] {
        let mounted = mount_grid(
            cx,
            Config {
                size,
                mode: if mode == "many" {
                    DataGridSelectionMode::Multiselect
                } else {
                    DataGridSelectionMode::None
                },
                row_height: Some(px(asked)),
                height: Some(px(height)),
                ..many()
            },
        );
        let state = mounted.state();
        let active = |cx: &mut TestAppContext| cx.update(|cx| state.read(cx).active_row());
        tab_in(cx, &mounted);
        press(cx, &mounted, &["down", "pagedown"]);
        assert_eq!(active(cx), Some(page), "{size:?} {mode} {asked}");
        press(cx, &mounted, &["pagedown"]);
        assert_eq!(active(cx), Some(page * 2));
        press(cx, &mounted, &["pageup"]);
        assert_eq!(active(cx), Some(page));
        for wanted in [5_000, 9_999, 0] {
            cx.update(|cx| state.read(cx).scroll_to_row(wanted));
            act(cx, &mounted, |window, _| window.refresh());
            on(cx, mounted.window, |window, _| {
                let body = window.find(part::BODY).bounds();
                let bounds = window.find(row(wanted)).bounds();
                assert!(
                    bounds.top() >= body.top() && bounds.bottom() <= body.bottom(),
                    "{size:?} {mode} {asked}: {wanted}"
                );
            });
        }
    }
}

// At fractional display scales a row height snaps to device pixels, and paging
// and virtual scrolling go by the snapped row height. Non-finite heights fall
// back to the grid's size.
#[gpui_kit::test]
fn paging_and_scrolling_match_snapped_row_heights_at_fractional_scales(cx: &mut TestAppContext) {
    for scale in [1.25, 1.5, 1.75] {
        for (size, asked) in [
            (DataGridSize::Medium, 27.),
            (DataGridSize::ExtraSmall, 27.),
            (DataGridSize::Medium, 33.3),
        ] {
            let mounted = mount_grid(
                cx,
                Config {
                    size,
                    mode: DataGridSelectionMode::None,
                    row_height: Some(px(asked)),
                    height: Some(px(303.)),
                    ..many()
                },
            );
            act(cx, &mounted, |window, _| {
                window.set_scale_factor(scale);
                window.refresh();
            });
            let (body, actual_page) = on(cx, mounted.window, |window, _| {
                let body = window.find(part::BODY).bounds();
                let first = window.find(row(0)).bounds();
                let page = ((body.size.height.to_f64() / first.size.height.to_f64() + 1e-5).floor()
                    as usize)
                    .max(1);
                (body, page)
            });
            let state = mounted.state();
            let active = |cx: &mut TestAppContext| cx.update(|cx| state.read(cx).active_row());
            tab_in(cx, &mounted);
            press(cx, &mounted, &["down", "pagedown"]);
            assert_eq!(
                active(cx),
                Some(actual_page),
                "scale={scale} {size:?} {asked}"
            );
            for wanted in [5_000, 9_999, 0] {
                cx.update(|cx| state.read(cx).scroll_to_row(wanted));
                act(cx, &mounted, |window, _| window.refresh());
                on(cx, mounted.window, |window, _| {
                    let bounds = window.find(row(wanted)).bounds();
                    let eps = px(1. / scale + 0.05);
                    assert!(
                        bounds.top() >= body.top() - eps && bounds.bottom() <= body.bottom() + eps,
                        "scale={scale} {size:?} {asked} row={wanted}: {bounds:?} in {body:?}"
                    );
                });
            }
        }
    }

    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let mounted = mount_grid(
            cx,
            Config {
                size: DataGridSize::Medium,
                mode: DataGridSelectionMode::None,
                row_height: Some(px(bad)),
                ..Config::default()
            },
        );
        on(cx, mounted.window, |window, _| {
            assert_eq!(window.find(row(0)).bounds().size.height, px(45.));
        });
    }
}

#[gpui_kit::test]
fn page_down_and_page_up_move_by_the_rows_in_view(cx: &mut TestAppContext) {
    let mounted = mount_grid(cx, many());
    tab_in(cx, &mounted);
    let state = mounted.state();
    let active = |cx: &mut TestAppContext| cx.update(|cx| state.read(cx).active_row());
    press(cx, &mounted, &["down"]);
    assert_eq!(active(cx), Some(0));
    // Six rows of 45px fit in the body's 270px.
    press(cx, &mounted, &["pagedown"]);
    assert_eq!(active(cx), Some(6));
    press(cx, &mounted, &["pagedown", "pagedown"]);
    assert_eq!(active(cx), Some(18));
    on(cx, mounted.window, |window, _| {
        let body = window.find(part::BODY).bounds();
        let bounds = window.find(row(18)).bounds();
        assert!(bounds.origin.y >= body.origin.y && bounds.bottom() <= body.bottom());
    });
    press(cx, &mounted, &["pageup"]);
    assert_eq!(active(cx), Some(12));
}

#[gpui_kit::test]
fn the_caller_can_scroll_a_row_into_view(cx: &mut TestAppContext) {
    let mounted = mount_grid(cx, many());
    let state = mounted.state();
    cx.update(|cx| state.read(cx).scroll_to_row(5_000));
    act(cx, &mounted, |window, _| window.refresh());
    on(cx, mounted.window, |window, _| {
        let body = window.find(part::BODY).bounds();
        let bounds = window.find(row(5_000)).bounds();
        assert!(bounds.origin.y >= body.origin.y && bounds.bottom() <= body.bottom());
        // The header stays where it was.
        let header = window.find(part::HEADER).bounds();
        assert_eq!(header.bottom(), body.origin.y);
    });
}

#[gpui_kit::test]
fn the_rows_move_by_the_grids_scroll_handle(cx: &mut TestAppContext) {
    let mounted = mount_grid(cx, many());
    let state = mounted.state();
    let handle = cx.update(|cx| state.read(cx).scroll_handle());
    let offset =
        |handle: &gpui_kit::UniformListScrollHandle| handle.0.borrow().base_handle.offset();
    assert_eq!(offset(&handle).y, px(0.));
    // From one row's top to the next one's: a row and its line.
    let pitch = on(cx, mounted.window, |window, _| {
        window.find(row(1)).bounds().origin.y - window.find(row(0)).bounds().origin.y
    });

    // What the grid scrolls, the handle says.
    cx.update(|cx| state.read(cx).scroll_to_row(5_000));
    act(cx, &mounted, |window, _| window.refresh());
    assert!(offset(&handle).y < px(0.));

    // What the handle is moved to, as a scrollbar's thumb moves it, the
    // grid shows: a hundred rows down, row 100 is the first.
    handle
        .0
        .borrow()
        .base_handle
        .set_offset(point(px(0.), -pitch * 100.));
    act(cx, &mounted, |window, _| window.refresh());
    on(cx, mounted.window, |window, _| {
        let body = window.find(part::BODY).bounds();
        assert_eq!(window.find(row(100)).bounds().origin.y, body.origin.y);
    });
}

#[gpui_kit::test]
fn a_grid_whose_rows_scroll_draws_a_scrollbar_that_moves_them(cx: &mut TestAppContext) {
    let mounted = mount_grid(cx, many());
    let state = mounted.state();
    let offset = |cx: &mut TestAppContext| {
        cx.update(|cx| {
            let handle = state.read(cx).scroll_handle();
            let offset = handle.0.borrow().base_handle.offset();
            offset.y
        })
    };
    assert_eq!(offset(cx), px(0.));
    cx.update(|cx| FluentTheme::change(FluentAppearance::HighContrast, cx));
    act(cx, &mounted, |_, _| {});
    on(cx, mounted.window, |window, cx| {
        let body = window.find(part::BODY).bounds();
        assert!(common::scrollbar_thumb(window, body, cx).is_some());
    });
    // The thumb is at the top of the rows' end edge: a drag down it moves
    // the rows up.
    let start = on(cx, mounted.window, |window, _| {
        let body = window.find(part::BODY).bounds();
        point(body.right() - px(8.), body.top() + px(6.))
    });
    let end = point(start.x, start.y + px(120.));
    act(cx, &mounted, |window, cx| {
        window.pointer_move(start, None, cx);
        window.pointer_down(start, MouseButton::Left, cx);
    });
    act(cx, &mounted, |window, cx| {
        window.pointer_move(end, Some(MouseButton::Left), cx)
    });
    act(cx, &mounted, |window, cx| {
        window.pointer_up(end, MouseButton::Left, cx)
    });
    assert!(offset(cx) < px(0.), "the rows did not move");
    on(cx, mounted.window, |window, _| {
        assert!(window.try_find(row(0)).is_none());
    });
}

// ---------------------------------------------------------------------------
// Resizable columns.
// ---------------------------------------------------------------------------

fn resizable() -> Config {
    Config {
        resizable: true,
        ..Config::default()
    }
}

/// Drags the grid's one resize handle by `by`, with a frame after each
/// step, as a real pointer's are.
fn drag_handle(cx: &mut TestAppContext, mounted: &Mounted, by: Pixels) {
    let start = on(cx, mounted.window, |window, _| {
        window.find(part::RESIZE_HANDLE).bounds().center()
    });
    let end = point(start.x + by, start.y);
    act(cx, mounted, |window, cx| {
        window.pointer_move(start, None, cx);
        window.pointer_down(start, MouseButton::Left, cx);
    });
    act(cx, mounted, |window, cx| window.pointer_move(end, None, cx));
    act(cx, mounted, |window, cx| {
        window.pointer_up(end, MouseButton::Left, cx)
    });
}

#[gpui_kit::test]
fn resizable_columns_start_at_150px_and_the_last_takes_the_rest(cx: &mut TestAppContext) {
    let mounted = mount_grid(cx, resizable());
    on(cx, mounted.window, |window, _| {
        // 150px of content and 8px of padding each side.
        assert_eq!(cell(window, 0, FILE).size.width, px(166.));
        assert_eq!(header_cell(window, FILE).size.width, px(166.));
        assert_eq!(
            cell(window, 0, OWNER).size.width,
            WIDTH - px(44.) - px(166.)
        );
        // One handle, centred on the first column's end edge.
        let handles = window.find_all(part::RESIZE_HANDLE);
        assert_eq!(handles.len(), 1);
        let (handle, header) = (handles[0].bounds(), header_cell(window, FILE));
        assert_eq!(handle.size.width, px(16.));
        assert_eq!(handle.center().x, header.right());
        assert_eq!(handle.size.height, header.size.height);
    });
}

#[gpui_kit::test]
fn dragging_a_columns_handle_changes_its_width(cx: &mut TestAppContext) {
    let mounted = mount_grid(cx, resizable());
    let state = mounted.state();
    drag_handle(cx, &mounted, px(40.));
    cx.update(|cx| {
        assert_eq!(state.read(cx).column_width(0), Some(px(190.)));
        assert!(!state.read(cx).is_resizing());
    });
    on(cx, mounted.window, |window, _| {
        assert_eq!(cell(window, 1, FILE).size.width, px(206.));
        assert_eq!(header_cell(window, FILE).size.width, px(206.));
        assert_eq!(
            cell(window, 1, OWNER).size.width,
            WIDTH - px(44.) - px(206.)
        );
    });
    // No narrower than 100px of content.
    drag_handle(cx, &mounted, px(-300.));
    cx.update(|cx| assert_eq!(state.read(cx).column_width(0), Some(px(100.))));
    on(cx, mounted.window, |window, _| {
        assert_eq!(cell(window, 1, FILE).size.width, px(116.));
    });
    // A drag is not a press on either header.
    assert!(mounted.sorts.borrow().is_empty());
    // And the caller can set a width, or forget them all.
    cx.update(|cx| state.update(cx, |state, _| state.set_column_width(0, px(200.))));
    act(cx, &mounted, |window, _| window.refresh());
    on(cx, mounted.window, |window, _| {
        assert_eq!(cell(window, 0, FILE).size.width, px(216.));
    });
    cx.update(|cx| state.update(cx, |state, _| state.reset_column_widths()));
    act(cx, &mounted, |window, _| window.refresh());
    on(cx, mounted.window, |window, _| {
        assert_eq!(cell(window, 0, FILE).size.width, px(166.));
    });
}

// ---------------------------------------------------------------------------
// The builders.
// ---------------------------------------------------------------------------

#[gpui_kit::test]
fn the_builders_read_back(cx: &mut TestAppContext) {
    let state = cx.update(|cx| cx.new(DataGridState::new));
    let grid = DataGrid::new("grid", &state);
    assert_eq!(grid.grid_size(), None);
    assert_eq!(grid.selection_mode(), DataGridSelectionMode::None);
    assert_eq!(
        grid.selection_appearance(),
        DataGridSelectionAppearance::Brand
    );
    assert_eq!(grid.row_height(), None);
    assert_eq!(grid.focus_mode(), DataGridFocusMode::Cell);
    assert_eq!(grid.current_sort(), None);
    assert!(!grid.has_subtle_selection());
    assert!(!grid.has_resizable_columns());
    assert!(!grid.is_selected(0));
    // A selection column is a grid's whose rows can be selected.
    assert!(!grid.has_selection_column());

    let grid = grid
        .xsmall()
        .with_row_height(px(30.))
        .with_selection_mode(DataGridSelectionMode::Single)
        .with_selection_appearance(DataGridSelectionAppearance::Neutral)
        .with_focus_mode(DataGridFocusMode::Composite)
        .subtle_selection(true)
        .resizable_columns(true)
        .selected_rows([4, 2])
        .sort(DataGridSort::descending(1));
    assert_eq!(grid.grid_size(), Some(DataGridSize::ExtraSmall));
    assert_eq!(grid.row_height(), Some(px(30.)));
    assert_eq!(grid.selection_mode(), DataGridSelectionMode::Single);
    assert_eq!(
        grid.selection_appearance(),
        DataGridSelectionAppearance::Neutral
    );
    assert_eq!(grid.focus_mode(), DataGridFocusMode::Composite);
    assert!(grid.has_subtle_selection());
    assert!(grid.has_resizable_columns());
    assert!(grid.has_selection_column());
    assert!(grid.is_selected(2) && grid.is_selected(4) && !grid.is_selected(3));
    assert_eq!(grid.selection().iter().copied().collect::<Vec<_>>(), [2, 4]);
    let sort = grid.current_sort().expect("a sort was set");
    assert_eq!(sort.column(), 1);
    assert_eq!(sort.direction(), DataGridSortDirection::Descending);
    assert_eq!(
        sort.direction().reversed(),
        DataGridSortDirection::Ascending
    );
    let grid = grid.small().selection_column(false);
    assert_eq!(grid.grid_size(), Some(DataGridSize::Small));
    assert!(!grid.has_selection_column());
    // `Sizable`: Fluent's grid has no row taller than medium.
    assert_eq!(grid.large().grid_size(), Some(DataGridSize::Medium));
    let grid = DataGrid::new("grid", &state).medium();
    assert_eq!(grid.grid_size(), Some(DataGridSize::Medium));

    let column = DataGridColumn::new("file", "File").sortable(true);
    assert_eq!(column.id(), &ElementId::from("file"));
    assert_eq!(column.title().as_ref(), "File");
    assert!(column.is_sortable());
    assert_eq!(column.focus_mode(), DataGridCellFocusMode::Cell);
    let column = column.with_focus_mode(DataGridCellFocusMode::Group);
    assert_eq!(column.focus_mode(), DataGridCellFocusMode::Group);
    assert!(!DataGridColumn::new("owner", "Owner").is_sortable());
}

#[gpui_kit::test]
fn rtl_mirrors_datagrid_columns_resize_handle_drag_and_arrow_keys(cx: &mut TestAppContext) {
    let mounted = mount_grid(
        cx,
        Config {
            resizable: true,
            ..Config::default()
        },
    );
    mounted.sort.set(Some(DataGridSort::ascending(0)));
    cx.update(|cx| {
        gpui_kit::base::LayoutDirection::set_global(gpui_kit::base::LayoutDirection::Rtl, cx)
    });
    on(cx, mounted.window, |window, cx| window.render_frame(cx));

    on(cx, mounted.window, |window, _| {
        // Header & body rows: selection column on the right, File right of Owner.
        let header_sel = window.find(part::HEADER_SELECTION).bounds();
        let header_file = window.within(part::HEADER).find(FILE).bounds();
        let header_owner = window.within(part::HEADER).find(OWNER).bounds();
        assert!(
            header_sel.left() >= header_file.right() && header_file.left() >= header_owner.right(),
            "RTL header columns: sel={header_sel:?}, file={header_file:?}, owner={header_owner:?}"
        );

        let row_sel = window.within(row(0)).find(part::SELECTION).bounds();
        let row_file = window.within(row(0)).find(FILE).bounds();
        let row_owner = window.within(row(0)).find(OWNER).bounds();
        assert!(row_sel.left() >= row_file.right() && row_file.left() >= row_owner.right());

        // Sort icon moves with the right-aligned title, sitting immediately to its left.
        let sort_icon = window.within(part::HEADER).find(part::SORT_ICON).bounds();
        assert!(
            sort_icon.center().x > header_file.center().x
                && sort_icon.right() < header_file.right() - px(16.),
            "sort icon ({sort_icon:?}) should sit to the left of the right-aligned title in {header_file:?}"
        );

        // Resize handle sits on the trailing (left) edge of the column.
        let handle = window
            .within(part::HEADER)
            .within(FILE)
            .find(part::RESIZE_HANDLE)
            .bounds();
        assert!(
            (handle.center().x - header_file.left()).abs() <= px(1.),
            "resize handle ({handle:?}) should sit on left edge of column ({header_file:?}) in RTL"
        );
    });

    // Dragging the left-edge resize handle leftward (-40px) widens the File column by 40px.
    let (handle_center, width_before) = on(cx, mounted.window, |window, _| {
        let header_file = window.within(part::HEADER).find(FILE).bounds();
        let handle = window
            .within(part::HEADER)
            .within(FILE)
            .find(part::RESIZE_HANDLE)
            .bounds();
        (handle.center(), header_file.size.width)
    });
    act(cx, &mounted, |window, cx| {
        window.drag(
            handle_center,
            point(handle_center.x - px(40.), handle_center.y),
            cx,
        );
    });
    on(cx, mounted.window, |window, _| {
        let width_after = window.within(part::HEADER).find(FILE).bounds().size.width;
        assert!(
            (width_after - (width_before + px(40.))).abs() <= px(1.),
            "dragging left in RTL should widen column from {width_before:?} to ~{:?}, got {width_after:?}",
            width_before + px(40.)
        );
    });

    // Left/Right arrow keys follow visual direction: Left moves from Selection -> col 0 -> col 1,
    // Right moves back col 1 -> col 0.
    tab_in(cx, &mounted);
    press(cx, &mounted, &["left"]);
    assert_eq!(
        mounted.state().read_with(cx, |s, _| s.active_column()),
        Some(0)
    );
    press(cx, &mounted, &["left"]);
    assert_eq!(
        mounted.state().read_with(cx, |s, _| s.active_column()),
        Some(1)
    );
    press(cx, &mounted, &["right"]);
    assert_eq!(
        mounted.state().read_with(cx, |s, _| s.active_column()),
        Some(0)
    );
}

#[gpui_kit::test]
fn highlighted_rows_pair_grid_indicators_and_cell_boxes_with_the_fill(cx: &mut TestAppContext) {
    cx.update(|cx| FluentTheme::change(FluentAppearance::HighContrast, cx));
    for mode in [
        DataGridSelectionMode::Single,
        DataGridSelectionMode::Multiselect,
    ] {
        for appearance in [
            DataGridSelectionAppearance::Neutral,
            DataGridSelectionAppearance::Brand,
            DataGridSelectionAppearance::None,
        ] {
            let mounted = mount_grid(
                cx,
                Config {
                    mode,
                    appearance,
                    cell_checkboxes: Some(CheckboxState::Unchecked),
                    ..Config::default()
                },
            );
            *mounted.selected.borrow_mut() = rows(&[1]);
            act(cx, &mounted, |window, _| window.refresh());
            on(cx, mounted.window, |window, cx| {
                let colors = cx.fluent().colors;
                let ink = colors.neutral_foreground_1_hover;
                if appearance == DataGridSelectionAppearance::Neutral {
                    assert_eq!(checkbox_box(window, 1, OWNER).border_color, ink);
                    if mode == DataGridSelectionMode::Single {
                        assert_eq!(checkbox_box(window, 1, part::SELECTION).border_color, ink);
                    }
                }
                for index in [1, 0] {
                    let position = window.within(row(index)).find(FILE).bounds().center();
                    window.pointer_move(position, None, cx);
                    window.render_frame(cx);
                    assert_eq!(checkbox_box(window, index, OWNER).border_color, ink);
                    if index == 0 || mode == DataGridSelectionMode::Single {
                        assert_eq!(
                            checkbox_box(window, index, part::SELECTION).border_color,
                            ink
                        );
                    }
                    window.pointer_down(position, MouseButton::Left, cx);
                    window.render_frame(cx);
                    let pressed = if index == 1 && appearance == DataGridSelectionAppearance::Brand
                    {
                        colors.neutral_stroke_accessible
                    } else {
                        colors.neutral_foreground_1_pressed
                    };
                    assert_eq!(checkbox_box(window, index, OWNER).border_color, pressed);
                    if index == 0 || mode == DataGridSelectionMode::Single {
                        let stroke =
                            if index == 1 && appearance == DataGridSelectionAppearance::Brand {
                                colors.compound_brand_stroke
                            } else {
                                colors.neutral_foreground_1_pressed
                            };
                        assert_eq!(
                            checkbox_box(window, index, part::SELECTION).border_color,
                            stroke
                        );
                    }
                    window.pointer_up(point(px(1.), px(1.)), MouseButton::Left, cx);
                }
            });
        }
    }
}

#[gpui_kit::test]
fn highlighted_rows_inset_row_and_cell_focus_rings(cx: &mut TestAppContext) {
    for appearance in [
        FluentAppearance::Light,
        FluentAppearance::Dark,
        FluentAppearance::HighContrast,
    ] {
        cx.update(|cx| FluentTheme::change(appearance, cx));
        for focus_mode in [DataGridFocusMode::Row, DataGridFocusMode::Cell] {
            let mounted = mount_grid(
                cx,
                Config {
                    focus_mode,
                    appearance: DataGridSelectionAppearance::Neutral,
                    selection_column: false,
                    ..Config::default()
                },
            );
            *mounted.selected.borrow_mut() = rows(&[0]);
            tab_in(cx, &mounted);
            press(cx, &mounted, &["down"]);
            on(cx, mounted.window, |window, cx| {
                let target = if focus_mode == DataGridFocusMode::Row {
                    window.find(row(0)).bounds()
                } else {
                    cell(window, 0, FILE)
                };
                if appearance.is_high_contrast() {
                    let theme = cx.fluent();
                    assert!(is_filled(
                        window,
                        window.find(row(0)).bounds(),
                        theme.colors.subtle_background_selected
                    ));
                    assert!(
                        painted_boxes(window).iter().any(|b| b.bounds == target
                            && b.has_uniform_border(theme.stroke.thick)
                            && b.border_color == theme.colors.neutral_foreground_1_selected),
                        "missing HighlightText focus ring on {focus_mode:?}"
                    );
                } else {
                    assert_eq!(ring(window), Some(ringed(target)));
                }
            });
        }
    }
}

// ---------------------------------------------------------------------------
// Tab through a grid, the controls in its cells and what is around it.
// ---------------------------------------------------------------------------

mod tab_order {
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    use super::common::{bounds_of, mount, on};
    use super::{FILE, OWNER, VIEWPORT};
    use fluent_components::datagrid::{MoveBack, MoveOn};
    use fluent_components::{
        Button, DataGrid, DataGridCell, DataGridCellFocusMode, DataGridColumn,
        DataGridSelectionMode, DataGridState, Dialog, Drawer, DrawerPlacement, Dropdown,
        DropdownState, Input, InputState, List, ListRow, ListState, ListboxOption, Popover,
    };
    use gpui_kit::base::{DialogHandle, TestSupportExt as _};
    use gpui_kit::test::{TestInput, TestWindowExt as _};
    use gpui_kit::{
        Action, AnyElement, AnyWindowHandle, AppContext as _, ElementId, ElementInputHandler,
        Entity, FocusHandle, Focusable as _, InteractiveElement as _, IntoElement as _, KeyBinding,
        ParentElement as _, Styled as _, TestAppContext, div, prelude::FluentBuilder as _, px,
    };

    /// The id of the control `name` in the row at `row`.
    fn named(name: &str, row: usize) -> ElementId {
        ElementId::Name(format!("{name}-{row}").into())
    }

    /// What a test's grid holds beside its three rows of a File cell, an
    /// Owner cell with a button (`open-<row>`) and a Tools cell, a cell of
    /// controls, with two (`edit-<row>` and `more-<row>`).
    #[derive(Clone, Default)]
    struct Holds {
        /// The handles of the More buttons, for a test that focuses one.
        more: Vec<FocusHandle>,
        /// Whether the Tools cells have lost their More button.
        fewer: Rc<Cell<bool>>,
        /// What the Tools cell of the row at 1 holds before its buttons.
        first: Option<Rc<dyn Fn() -> AnyElement>>,
    }

    /// The grid, 480px wide, with its selection column.
    fn grid(state: &Entity<DataGridState>, holds: &Holds) -> DataGrid {
        let holds = holds.clone();
        DataGrid::new("grid", state)
            .accessibility_label("Files")
            .column(DataGridColumn::new(FILE, "File"))
            .column(DataGridColumn::new(OWNER, "Owner"))
            .column(
                DataGridColumn::new("tools", "Tools").with_focus_mode(DataGridCellFocusMode::Group),
            )
            .row_count(3)
            .with_selection_mode(DataGridSelectionMode::Multiselect)
            .cell(move |cell: DataGridCell, _, _| {
                let row = cell.row();
                match cell.column() {
                    1 => Button::new(named("open", row))
                        .label("Open")
                        .into_any_element(),
                    2 => div()
                        .id(named("tools", row))
                        .test_support()
                        .flex()
                        .children(
                            holds
                                .first
                                .as_ref()
                                .filter(|_| row == 1)
                                .map(|first| first()),
                        )
                        .child(Button::new(named("edit", row)).label("Edit"))
                        .when(!holds.fewer.get(), |this| {
                            let more = Button::new(named("more", row)).label("More");
                            this.child(match holds.more.get(row) {
                                Some(handle) => more.track_focus(handle),
                                None => more,
                            })
                        })
                        .into_any_element(),
                    _ => cell.layout(format!("File {row}")).into_any_element(),
                }
            })
            .w(px(480.))
    }

    /// A Before button, the grid and an After button.
    fn between(
        cx: &mut TestAppContext,
        holds: &Holds,
        shape: impl Fn(DataGrid) -> DataGrid + 'static,
    ) -> (AnyWindowHandle, Entity<DataGridState>) {
        let state = cx.new(DataGridState::new);
        let window = mount(cx, VIEWPORT, {
            let (state, holds) = (state.clone(), holds.clone());
            move |_, _| {
                vec![
                    Button::new("before").label("Before").into_any_element(),
                    shape(grid(&state, &holds)).into_any_element(),
                    Button::new("after").label("After").into_any_element(),
                ]
            }
        });
        (window, state)
    }

    fn press(cx: &mut TestAppContext, window: AnyWindowHandle, key: &str) {
        on(cx, window, |window, cx| window.press(key, cx));
        cx.run_until_parked();
        on(cx, window, |window, cx| window.render_frame(cx));
        cx.run_until_parked();
    }

    /// Where focus is: on the grid, on the list, on one of `stops`, or on
    /// which of the fixtures' buttons.
    fn place(
        cx: &mut TestAppContext,
        window: AnyWindowHandle,
        grid: &Entity<DataGridState>,
        list: Option<&Entity<ListState>>,
        stops: &[(&'static str, &FocusHandle)],
    ) -> String {
        on(cx, window, |window, cx| {
            if grid.read(cx).focus_handle(cx).is_focused(window) {
                return "grid".to_owned();
            }
            if list.is_some_and(|list| list.focus_handle(cx).is_focused(window)) {
                return "list".to_owned();
            }
            if let Some((name, _)) = stops.iter().find(|(_, stop)| stop.is_focused(window)) {
                return (*name).to_owned();
            }
            let single = ["before", "after", "keep", "behind", "last"].map(str::to_owned);
            let by_row = ["open", "edit", "more", "details"]
                .iter()
                .flat_map(|name| (0..3).map(move |row| format!("{name}-{row}")));
            single
                .into_iter()
                .chain(by_row)
                .find(|name| {
                    window
                        .try_find(ElementId::Name(name.clone().into()))
                        .is_some_and(|found| found.focused() == Some(true))
                })
                .unwrap_or_else(|| "elsewhere".to_owned())
        })
    }

    /// Presses each key and checks where it left focus.
    fn walk(
        cx: &mut TestAppContext,
        window: AnyWindowHandle,
        grid: &Entity<DataGridState>,
        list: Option<&Entity<ListState>>,
        keys: &[(&str, &str)],
    ) {
        for (step, (key, expected)) in keys.iter().enumerate() {
            press(cx, window, key);
            assert_eq!(
                place(cx, window, grid, list, &[]),
                *expected,
                "step {step}: {key}"
            );
        }
    }

    #[gpui_kit::test]
    fn the_first_group_cell_does_not_include_the_ordinary_cell_beside_it(cx: &mut TestAppContext) {
        for empty in [false, true] {
            let state = cx.new(DataGridState::new);
            state.update(cx, |state, _| state.set_active_cell(0, 0));
            let window = mount(cx, VIEWPORT, {
                let state = state.clone();
                move |_, _| {
                    vec![
                        DataGrid::new("grid", &state)
                            .column(
                                DataGridColumn::new("tools", "Tools")
                                    .with_focus_mode(DataGridCellFocusMode::Group),
                            )
                            .column(DataGridColumn::new(FILE, "File"))
                            .row_count(1)
                            .cell(move |cell, _, _| match cell.column() {
                                0 if empty => div().into_any_element(),
                                0 => Button::new("edit-0").label("Edit").into_any_element(),
                                _ => Button::new("open-0").label("Open").into_any_element(),
                            })
                            .w(super::WIDTH)
                            .into_any_element(),
                    ]
                }
            });
            on(cx, window, |window, cx| {
                state.focus_handle(cx).focus(window, cx)
            });
            if empty {
                walk(
                    cx,
                    window,
                    &state,
                    None,
                    &[("enter", "grid"), ("tab", "open-0")],
                );
            } else {
                walk(
                    cx,
                    window,
                    &state,
                    None,
                    &[
                        ("enter", "edit-0"),
                        ("tab", "edit-0"),
                        ("shift-tab", "edit-0"),
                    ],
                );
            }
        }
    }

    // From outside the grid is one stop. From it Tab goes through the
    // controls its ordinary cells hold, which are stops of the window, and
    // on out; it passes the grid's own checkboxes and the controls in its
    // cells of controls. Shift+Tab from after the grid comes back to the
    // last control an ordinary cell holds, and from the first to the grid.
    #[gpui_kit::test]
    fn tab_goes_through_ordinary_cells_and_passes_cells_of_controls(cx: &mut TestAppContext) {
        let (window, state) = between(cx, &Holds::default(), |grid| grid);
        on(cx, window, |window, cx| window.click("before", cx));
        walk(
            cx,
            window,
            &state,
            None,
            &[
                ("tab", "grid"),
                ("tab", "open-0"),
                ("tab", "open-1"),
                ("tab", "open-2"),
                ("tab", "after"),
                ("shift-tab", "open-2"),
                ("shift-tab", "open-1"),
                ("shift-tab", "open-0"),
                ("shift-tab", "grid"),
                ("shift-tab", "before"),
            ],
        );
    }

    // Where the traversal meets a surface that keeps focus. Tab from a
    // control in a cell never leaves the modal dialog, the drawer or the
    // popover the grid is in: after the last it goes to the next stop the
    // surface holds, and to the grid when the grid is all it holds. A cell
    // of controls keeps Tab to itself there as anywhere.
    #[gpui_kit::test]
    fn tab_from_a_control_in_a_cell_stays_inside_a_dialog_a_drawer_and_a_popover(
        cx: &mut TestAppContext,
    ) {
        cx.update(|cx| cx.set_reduce_motion(true));
        for (surface, alone) in [
            ("dialog", false),
            ("dialog", true),
            ("drawer", false),
            ("popover", false),
        ] {
            let state = cx.new(DataGridState::new);
            let dialog = DialogHandle::new(true);
            let window = mount(cx, VIEWPORT, {
                let state = state.clone();
                move |_, _| {
                    let grid = grid(&state, &Holds::default());
                    let keep = Button::new("keep").label("Keep");
                    let surface = match surface {
                        "dialog" => {
                            let dialog = Dialog::new("dialog", &dialog)
                                .title("Files")
                                .closable(false)
                                .child(grid);
                            if alone {
                                dialog.into_any_element()
                            } else {
                                dialog.action(keep).into_any_element()
                            }
                        }
                        "drawer" => Drawer::new("drawer")
                            .with_placement(DrawerPlacement::End)
                            .open(true)
                            .title("Files")
                            .closable(false)
                            .child(grid)
                            .action(keep)
                            .into_any_element(),
                        _ => Popover::new("popover")
                            .trigger(Button::new("trigger").label("More"))
                            .open(true)
                            .trap_focus(true)
                            .child(div().flex().flex_col().child(grid).child(keep))
                            .into_any_element(),
                    };
                    vec![
                        Button::new("behind").label("Behind").into_any_element(),
                        surface,
                    ]
                }
            });
            on(cx, window, |window, cx| window.render_frame(cx));
            cx.run_until_parked();
            on(cx, window, |window, cx| {
                state.read(cx).focus_handle(cx).focus(window, cx);
                window.render_frame(cx);
            });
            let round: &[(&str, &str)] = if alone {
                &[
                    ("tab", "open-0"),
                    ("tab", "open-1"),
                    ("tab", "open-2"),
                    ("tab", "grid"),
                    ("shift-tab", "grid"),
                ]
            } else {
                &[
                    ("tab", "open-0"),
                    ("tab", "open-1"),
                    ("tab", "open-2"),
                    ("tab", "keep"),
                    ("tab", "grid"),
                    ("shift-tab", "keep"),
                    ("shift-tab", "open-2"),
                    ("shift-tab", "open-1"),
                    ("shift-tab", "open-0"),
                    ("shift-tab", "grid"),
                ]
            };
            walk(cx, window, &state, None, round);
            // Into the Tools cell of the second row, and round in it.
            state.update(cx, |state, _| state.set_active_cell(1, 2));
            on(cx, window, |window, cx| {
                window.refresh();
                window.render_frame(cx);
            });
            walk(
                cx,
                window,
                &state,
                None,
                &[
                    ("enter", "edit-1"),
                    ("tab", "more-1"),
                    ("tab", "edit-1"),
                    ("shift-tab", "more-1"),
                    ("escape", "grid"),
                ],
            );
        }
    }

    // Focus that the application puts on a control in a cell of controls
    // stays there, after a key as after a press: the grid does not take it
    // back. Tab is then the cell's, and Escape goes to the cell.
    #[gpui_kit::test]
    fn focus_put_on_a_control_in_a_cell_of_controls_stays_there(cx: &mut TestAppContext) {
        let more: Vec<FocusHandle> = (0..3).map(|_| cx.update(|cx| cx.focus_handle())).collect();
        let holds = Holds {
            more: more.clone(),
            ..Holds::default()
        };
        let (window, state) = between(cx, &holds, |grid| grid);
        // The keyboard was used last, and focus is outside the grid.
        on(cx, window, |window, cx| window.click("before", cx));
        walk(
            cx,
            window,
            &state,
            None,
            &[("tab", "grid"), ("shift-tab", "before")],
        );
        on(cx, window, |window, cx| {
            more[1].focus(window, cx);
            window.render_frame(cx);
        });
        cx.run_until_parked();
        on(cx, window, |window, cx| window.render_frame(cx));
        assert_eq!(place(cx, window, &state, None, &[]), "more-1");
        walk(
            cx,
            window,
            &state,
            None,
            &[
                ("tab", "edit-1"),
                ("tab", "more-1"),
                ("shift-tab", "edit-1"),
                ("escape", "grid"),
            ],
        );
        state.read_with(cx, |state, _| {
            assert_eq!(state.active_row(), Some(1));
            assert_eq!(state.active_column(), Some(2));
        });
    }

    // A composite list and a grid side by side are a stop each, in either
    // order and going either way: neither is entered by a stop in its rows.
    #[gpui_kit::test]
    fn a_list_and_a_grid_side_by_side_are_a_stop_each(cx: &mut TestAppContext) {
        for grid_first in [false, true] {
            let state = cx.new(DataGridState::new);
            let list = cx.new(|cx| {
                ListState::new(cx).with_rows(
                    (0..2).map(|row| ListRow::new(format!("row-{row}"), format!("Row {row}"))),
                )
            });
            let window = mount(cx, VIEWPORT, {
                let (state, list) = (state.clone(), list.clone());
                move |_, _| {
                    let list = List::new("documents", &list)
                        .composite(true)
                        .w(px(240.))
                        .content(|row, _, _, _| Button::new(named("details", row)).label("Details"))
                        .into_any_element();
                    let grid = grid(&state, &Holds::default()).into_any_element();
                    let (first, second) = if grid_first {
                        (grid, list)
                    } else {
                        (list, grid)
                    };
                    vec![
                        Button::new("before").label("Before").into_any_element(),
                        first,
                        second,
                        Button::new("after").label("After").into_any_element(),
                    ]
                }
            });
            on(cx, window, |window, cx| window.click("before", cx));
            let keys: &[(&str, &str)] = if grid_first {
                &[
                    ("tab", "grid"),
                    ("tab", "open-0"),
                    ("tab", "open-1"),
                    ("tab", "open-2"),
                    ("tab", "list"),
                    ("tab", "details-0"),
                    ("tab", "after"),
                    ("shift-tab", "list"),
                    ("shift-tab", "open-2"),
                    ("shift-tab", "open-1"),
                    ("shift-tab", "open-0"),
                    ("shift-tab", "grid"),
                    ("shift-tab", "before"),
                ]
            } else {
                &[
                    ("tab", "list"),
                    ("tab", "details-0"),
                    ("tab", "grid"),
                    ("tab", "open-0"),
                    ("tab", "open-1"),
                    ("tab", "open-2"),
                    ("tab", "after"),
                    ("shift-tab", "open-2"),
                    ("shift-tab", "open-1"),
                    ("shift-tab", "open-0"),
                    ("shift-tab", "grid"),
                    ("shift-tab", "list"),
                    ("shift-tab", "before"),
                ]
            };
            walk(cx, window, &state, Some(&list), keys);
        }
    }

    // A control that had focus goes while its cell of controls stays: focus
    // goes to the grid, and not to the cell, which no key is bound on.
    #[gpui_kit::test]
    fn a_control_that_goes_from_a_cell_of_controls_leaves_focus_on_the_grid(
        cx: &mut TestAppContext,
    ) {
        let holds = Holds::default();
        let (window, state) = between(cx, &holds, |grid| grid);
        cx.update(|cx| cx.set_reduce_motion(true));
        super::common::enable_a11y(cx, window);
        super::common::activate(cx, window);
        state.update(cx, |state, _| state.set_active_cell(1, 2));
        on(cx, window, |window, cx| {
            state.read(cx).focus_handle(cx).focus(window, cx);
            window.refresh();
            window.render_frame(cx);
        });
        walk(
            cx,
            window,
            &state,
            None,
            &[("enter", "edit-1"), ("tab", "more-1")],
        );
        holds.fewer.set(true);
        on(cx, window, |window, _| window.refresh());
        super::common::settle_frames(cx, window);
        assert_eq!(place(cx, window, &state, None, &[]), "grid");
        on(cx, window, |window, _| {
            assert!(super::said(window).0, "{:?}", super::said(window));
            assert_eq!(
                super::ring(window),
                Some(super::ringed(super::cell(window, 1, "tools")))
            );
        });
        // The keyboard is where it was, and goes on from there.
        walk(cx, window, &state, None, &[("enter", "edit-1")]);
    }

    // A grid in a row of a composite list is one control of that row. Tab
    // from the last control its cells hold goes on along the row, and
    // Shift+Tab from the grid goes back to the list. With assistive
    // technology reading the window, the list's row and the grid's cell
    // never both speak for the focused element.
    #[gpui_kit::test]
    fn a_grid_in_a_row_of_a_list_is_one_control_of_that_row(cx: &mut TestAppContext) {
        let state = cx.new(DataGridState::new);
        let list = cx.new(|cx| {
            ListState::new(cx).with_rows(
                (0..2).map(|row| ListRow::new(format!("row-{row}"), format!("Row {row}"))),
            )
        });
        let window = mount(cx, VIEWPORT, {
            let (state, list) = (state.clone(), list.clone());
            move |_, _| {
                let state = state.clone();
                vec![
                    Button::new("before").label("Before").into_any_element(),
                    List::new("documents", &list)
                        .composite(true)
                        .w(px(640.))
                        .content(move |row, _, _, _| {
                            if row != 0 {
                                return Button::new(named("details", row))
                                    .label("Details")
                                    .into_any_element();
                            }
                            div()
                                .flex()
                                .child(grid(&state, &Holds::default()))
                                .child(Button::new("last").label("Last"))
                                .into_any_element()
                        })
                        .into_any_element(),
                    Button::new("after").label("After").into_any_element(),
                ]
            }
        });
        gpui_kit::VisualTestContext::from_window(window, cx).simulate_accessibility_activation();
        on(cx, window, |window, cx| window.click("before", cx));
        walk(
            cx,
            window,
            &state,
            Some(&list),
            &[
                ("tab", "list"),
                ("tab", "grid"),
                ("tab", "open-0"),
                ("tab", "open-1"),
                ("tab", "open-2"),
                ("tab", "last"),
                ("tab", "after"),
                ("shift-tab", "list"),
                ("tab", "grid"),
                ("down", "grid"),
                ("shift-tab", "list"),
                ("shift-tab", "before"),
            ],
        );
    }

    // A grid that is no tab stop binds no Tab: every control its cells
    // hold is a stop of the window, the ones in a cell of controls too.
    // Enter still goes into a cell of controls and Escape back to the cell.
    #[gpui_kit::test]
    fn a_grid_that_is_no_tab_stop_leaves_tab_to_the_window(cx: &mut TestAppContext) {
        let (window, state) = between(cx, &Holds::default(), |grid| grid.tab_stop(false));
        on(cx, window, |window, cx| window.click("before", cx));
        walk(
            cx,
            window,
            &state,
            None,
            &[
                ("tab", "open-0"),
                ("tab", "edit-0"),
                ("tab", "more-0"),
                ("tab", "open-1"),
                ("shift-tab", "more-0"),
                ("escape", "grid"),
                ("enter", "edit-0"),
                ("tab", "more-0"),
                ("tab", "open-1"),
            ],
        );
    }

    /// A list of two rows with a button (`details-<row>`) in each.
    fn documents(cx: &mut TestAppContext) -> Entity<ListState> {
        cx.new(|cx| {
            ListState::new(cx).with_rows(
                (0..2).map(|row| ListRow::new(format!("row-{row}"), format!("Row {row}"))),
            )
        })
    }

    // Beside a composite list, a grid that is no tab stop is no stop of
    // the list's either: the list leaves to the first control the grid's
    // cells hold going on, and to the last going back, the ones in a cell
    // of controls too, as it would to any other stop of the window.
    #[gpui_kit::test]
    fn a_list_leaves_to_the_controls_of_a_grid_beside_it_that_is_no_tab_stop(
        cx: &mut TestAppContext,
    ) {
        for grid_first in [false, true] {
            let state = cx.new(DataGridState::new);
            let list = documents(cx);
            let window = mount(cx, VIEWPORT, {
                let (state, list) = (state.clone(), list.clone());
                move |_, _| {
                    let list = List::new("documents", &list)
                        .composite(true)
                        .w(px(240.))
                        .content(|row, _, _, _| Button::new(named("details", row)).label("Details"))
                        .into_any_element();
                    let grid = grid(&state, &Holds::default())
                        .tab_stop(false)
                        .into_any_element();
                    let (first, second) = if grid_first {
                        (grid, list)
                    } else {
                        (list, grid)
                    };
                    vec![
                        Button::new("before").label("Before").into_any_element(),
                        first,
                        second,
                        Button::new("after").label("After").into_any_element(),
                    ]
                }
            });
            gpui_kit::VisualTestContext::from_window(window, cx)
                .simulate_accessibility_activation();
            let keys: &[(&str, &str)] = if grid_first {
                on(cx, window, |window, cx| window.click("after", cx));
                &[
                    ("shift-tab", "list"),
                    ("shift-tab", "more-2"),
                    ("shift-tab", "edit-2"),
                    ("shift-tab", "open-2"),
                    ("tab", "edit-2"),
                    ("tab", "more-2"),
                    ("tab", "list"),
                    ("tab", "details-0"),
                    ("tab", "after"),
                ]
            } else {
                on(cx, window, |window, cx| window.click("before", cx));
                &[
                    ("tab", "list"),
                    ("tab", "details-0"),
                    ("tab", "open-0"),
                    ("tab", "edit-0"),
                    ("shift-tab", "open-0"),
                    ("shift-tab", "list"),
                    ("shift-tab", "before"),
                ]
            };
            walk(cx, window, &state, Some(&list), keys);
        }
    }

    /// A list whose first row holds the grid, shaped by `shape`, and then
    /// a Last button when `last`; between a Before and an After button.
    fn in_a_row(
        cx: &mut TestAppContext,
        last: bool,
        shape: impl Fn(DataGrid) -> DataGrid + 'static,
    ) -> (AnyWindowHandle, Entity<DataGridState>, Entity<ListState>) {
        let state = cx.new(DataGridState::new);
        let list = documents(cx);
        let shape = Rc::new(shape);
        let window = mount(cx, VIEWPORT, {
            let (state, list) = (state.clone(), list.clone());
            move |_, _| {
                let (state, shape) = (state.clone(), shape.clone());
                vec![
                    Button::new("before").label("Before").into_any_element(),
                    List::new("documents", &list)
                        .composite(true)
                        .w(px(640.))
                        .content(move |row, _, _, _| {
                            if row != 0 {
                                return Button::new(named("details", row))
                                    .label("Details")
                                    .into_any_element();
                            }
                            div()
                                .flex()
                                .child(shape(grid(&state, &Holds::default())))
                                .when(last, |this| this.child(Button::new("last").label("Last")))
                                .into_any_element()
                        })
                        .into_any_element(),
                    Button::new("after").label("After").into_any_element(),
                ]
            }
        });
        gpui_kit::VisualTestContext::from_window(window, cx).simulate_accessibility_activation();
        (window, state, list)
    }

    // In a row of a composite list, a grid that is no tab stop is no
    // control of that row: every control its cells hold is, in the order
    // they are drawn and with the row's other controls.
    #[gpui_kit::test]
    fn the_controls_of_a_grid_that_is_no_tab_stop_are_controls_of_the_list_row_it_is_in(
        cx: &mut TestAppContext,
    ) {
        let (window, state, list) = in_a_row(cx, true, |grid| grid.tab_stop(false));
        on(cx, window, |window, cx| window.click("before", cx));
        walk(
            cx,
            window,
            &state,
            Some(&list),
            &[
                ("tab", "list"),
                ("tab", "open-0"),
                ("tab", "edit-0"),
                ("tab", "more-0"),
                ("tab", "open-1"),
                ("shift-tab", "more-0"),
                ("shift-tab", "edit-0"),
                ("shift-tab", "open-0"),
                ("shift-tab", "list"),
                ("tab", "open-0"),
                ("tab", "edit-0"),
                ("tab", "more-0"),
                ("tab", "open-1"),
                ("tab", "edit-1"),
                ("tab", "more-1"),
                ("tab", "open-2"),
                ("tab", "edit-2"),
                ("tab", "more-2"),
                ("tab", "last"),
                ("tab", "after"),
                ("shift-tab", "list"),
                ("shift-tab", "before"),
            ],
        );
    }

    fn send(cx: &mut TestAppContext, window: AnyWindowHandle, action: impl Action) {
        on(cx, window, |window, cx| {
            window.dispatch_action(Box::new(action), cx)
        });
        cx.run_until_parked();
        on(cx, window, |window, cx| window.render_frame(cx));
        cx.run_until_parked();
    }

    fn focus_grid(cx: &mut TestAppContext, window: AnyWindowHandle, state: &Entity<DataGridState>) {
        on(cx, window, |window, cx| {
            state.read(cx).focus_handle(cx).focus(window, cx);
            window.refresh();
            window.render_frame(cx);
        });
    }

    /// Dispatches `MoveOn` (`"on"`) or `MoveBack` (`"back"`) and checks
    /// where each left focus.
    fn sent(
        cx: &mut TestAppContext,
        window: AnyWindowHandle,
        grid: &Entity<DataGridState>,
        list: Option<&Entity<ListState>>,
        moves: &[(&str, &str)],
    ) {
        for (step, (action, expected)) in moves.iter().enumerate() {
            if *action == "on" {
                send(cx, window, MoveOn);
            } else {
                send(cx, window, MoveBack);
            }
            assert_eq!(
                place(cx, window, grid, list, &[]),
                *expected,
                "step {step}: {action}"
            );
        }
    }

    // `MoveOn` and `MoveBack` are what an application dispatches, or binds
    // to a key of its own, to move as Tab does. They do so whether or not
    // the grid is a tab stop, which only says whether Tab is bound: through
    // the controls its ordinary cells hold and out, past its cells of
    // controls, and round in a cell of controls that has focus.
    #[gpui_kit::test]
    fn move_on_and_move_back_move_focus_in_a_grid_that_is_no_tab_stop(cx: &mut TestAppContext) {
        let (window, state) = between(cx, &Holds::default(), |grid| grid.tab_stop(false));
        cx.update(|cx| {
            cx.bind_keys([
                KeyBinding::new("f6", MoveOn, Some("FluentDataGrid")),
                KeyBinding::new("f7", MoveBack, Some("FluentDataGrid")),
            ])
        });
        focus_grid(cx, window, &state);
        sent(
            cx,
            window,
            &state,
            None,
            &[
                ("on", "open-0"),
                ("on", "open-1"),
                ("back", "open-0"),
                ("on", "open-1"),
                ("on", "open-2"),
                ("on", "after"),
            ],
        );
        focus_grid(cx, window, &state);
        sent(cx, window, &state, None, &[("back", "before")]);
        focus_grid(cx, window, &state);
        sent(
            cx,
            window,
            &state,
            None,
            &[("on", "open-0"), ("back", "before")],
        );
        // The same from a key the application binds in the grid.
        focus_grid(cx, window, &state);
        walk(
            cx,
            window,
            &state,
            None,
            &[
                ("f6", "open-0"),
                ("f6", "open-1"),
                ("f7", "open-0"),
                ("f6", "open-1"),
                ("f6", "open-2"),
                ("f6", "after"),
            ],
        );
        focus_grid(cx, window, &state);
        walk(cx, window, &state, None, &[("f7", "before")]);
        // And round in a cell of controls.
        state.update(cx, |state, _| state.set_active_cell(1, 2));
        focus_grid(cx, window, &state);
        walk(
            cx,
            window,
            &state,
            None,
            &[
                ("enter", "edit-1"),
                ("f6", "more-1"),
                ("f6", "edit-1"),
                ("f7", "more-1"),
            ],
        );
        sent(
            cx,
            window,
            &state,
            None,
            &[("on", "edit-1"), ("back", "more-1")],
        );
    }

    // In a row of a composite list no key takes a command on from the grid
    // to the list, so the command finishes the move: on from the grid's
    // last control to the next control of the row, or out of the list when
    // the row has none, and back from the grid to the list.
    #[gpui_kit::test]
    fn move_on_and_move_back_from_a_grid_in_a_row_of_a_list_go_where_tab_would(
        cx: &mut TestAppContext,
    ) {
        for (stop, last) in [(true, true), (true, false), (false, true), (false, false)] {
            let (window, state, list) = in_a_row(cx, last, move |grid| grid.tab_stop(stop));
            focus_grid(cx, window, &state);
            let end = if last { "last" } else { "after" };
            sent(
                cx,
                window,
                &state,
                Some(&list),
                &[
                    ("on", "open-0"),
                    ("on", "open-1"),
                    ("on", "open-2"),
                    ("on", end),
                ],
            );
            focus_grid(cx, window, &state);
            sent(cx, window, &state, Some(&list), &[("back", "list")]);
            focus_grid(cx, window, &state);
            // Back from the grid's first control: to the grid when it is a
            // stop, and to what is before it when it is none.
            let first = if stop { "grid" } else { "list" };
            sent(
                cx,
                window,
                &state,
                Some(&list),
                &[("on", "open-0"), ("back", first)],
            );
        }
    }

    // And inside a modal dialog the commands stay in it, as Tab does.
    #[gpui_kit::test]
    fn move_on_and_move_back_stay_inside_a_dialog(cx: &mut TestAppContext) {
        cx.update(|cx| cx.set_reduce_motion(true));
        for stop in [true, false] {
            let state = cx.new(DataGridState::new);
            let dialog = DialogHandle::new(true);
            let window = mount(cx, VIEWPORT, {
                let state = state.clone();
                move |_, _| {
                    vec![
                        Button::new("behind").label("Behind").into_any_element(),
                        Dialog::new("dialog", &dialog)
                            .title("Files")
                            .closable(false)
                            .child(grid(&state, &Holds::default()).tab_stop(stop))
                            .action(Button::new("keep").label("Keep"))
                            .into_any_element(),
                    ]
                }
            });
            on(cx, window, |window, cx| window.render_frame(cx));
            cx.run_until_parked();
            focus_grid(cx, window, &state);
            sent(
                cx,
                window,
                &state,
                None,
                &[
                    ("on", "open-0"),
                    ("on", "open-1"),
                    ("on", "open-2"),
                    ("on", "keep"),
                ],
            );
            focus_grid(cx, window, &state);
            sent(cx, window, &state, None, &[("back", "keep")]);
        }
    }

    // A grid with a tab index keeps the controls in its cells with it, at
    // its place in the window's order.
    #[gpui_kit::test]
    fn a_grid_with_a_tab_index_keeps_the_controls_in_its_cells(cx: &mut TestAppContext) {
        let (window, state) = between(cx, &Holds::default(), |grid| grid.tab_index(1));
        on(cx, window, |window, cx| window.click("before", cx));
        walk(
            cx,
            window,
            &state,
            None,
            &[
                ("tab", "after"),
                ("tab", "grid"),
                ("tab", "open-0"),
                ("tab", "open-1"),
                ("tab", "open-2"),
                ("tab", "before"),
                ("shift-tab", "open-2"),
                ("shift-tab", "open-1"),
                ("shift-tab", "open-0"),
                ("shift-tab", "grid"),
                ("shift-tab", "after"),
            ],
        );
    }

    // Where the traversal meets a text field in a cell of controls. Tab
    // goes round the cell through the field. While the field has marked
    // text the key is the field's: focus and the marked text stay.
    #[gpui_kit::test]
    fn tab_goes_round_a_cell_through_a_text_field_and_marked_text_keeps_the_key(
        cx: &mut TestAppContext,
    ) {
        let slot: Rc<RefCell<Option<Entity<InputState>>>> = Rc::default();
        let state = cx.new(DataGridState::new);
        // The field is made by the first frame, which has the window.
        let window = mount(cx, VIEWPORT, {
            let (state, field_slot) = (state.clone(), slot.clone());
            move |window, cx| {
                let field = field_slot
                    .borrow_mut()
                    .get_or_insert_with(|| cx.new(|cx| InputState::new(window, cx)))
                    .clone();
                let holds = Holds {
                    first: Some(Rc::new(move || {
                        Input::new(&field).w(px(100.)).into_any_element()
                    })),
                    ..Holds::default()
                };
                vec![
                    Button::new("before").label("Before").into_any_element(),
                    grid(&state, &holds).into_any_element(),
                    Button::new("after").label("After").into_any_element(),
                ]
            }
        });
        let field = slot.borrow().clone().expect("the first frame made it");
        let field_focus = cx.update(|cx| field.focus_handle(cx));
        let stops = [("field", &field_focus)];
        state.update(cx, |state, _| state.set_active_cell(1, 2));
        on(cx, window, |window, cx| {
            state.read(cx).focus_handle(cx).focus(window, cx);
            window.refresh();
            window.render_frame(cx);
        });
        for (key, expected) in [
            ("enter", "field"),
            ("tab", "edit-1"),
            ("tab", "more-1"),
            ("tab", "field"),
            ("shift-tab", "more-1"),
            ("tab", "field"),
        ] {
            press(cx, window, key);
            assert_eq!(place(cx, window, &state, None, &stops), expected, "{key}");
        }
        on(cx, window, |window, cx| {
            let bounds = bounds_of(window, named("tools", 1));
            TestInput::new(ElementInputHandler::new(bounds, field.clone()), window)
                .compose_text(None, "に", None, cx);
            assert!(field.read(cx).is_composing());
        });
        for key in ["tab", "shift-tab"] {
            press(cx, window, key);
            assert_eq!(place(cx, window, &state, None, &stops), "field", "{key}");
            assert!(
                field.read_with(cx, |field, _| field.is_composing()),
                "{key} keeps the marked text"
            );
        }
        press(cx, window, "escape");
        assert_eq!(place(cx, window, &state, None, &stops), "field");
        assert!(!field.read_with(cx, |field, _| field.is_composing()));
        for (key, expected) in [("tab", "edit-1"), ("escape", "grid")] {
            press(cx, window, key);
            assert_eq!(place(cx, window, &state, None, &stops), expected, "{key}");
        }
    }

    // Where the traversal meets a control with a popup in a cell of
    // controls. Closed, Tab goes on round the cell. Open, Down and Up are
    // the popup's, and Tab closes it as focus goes on to the cell's next
    // control.
    #[gpui_kit::test]
    fn tab_from_a_popup_control_in_a_cell_goes_on_round_the_cell(cx: &mut TestAppContext) {
        let slot: Rc<RefCell<Option<Entity<DropdownState>>>> = Rc::default();
        let state = cx.new(DataGridState::new);
        let window = mount(cx, VIEWPORT, {
            let (state, slot) = (state.clone(), slot.clone());
            move |window, cx| {
                let dropdown = slot
                    .borrow_mut()
                    .get_or_insert_with(|| cx.new(|cx| DropdownState::new(window, cx)))
                    .clone();
                let holds = Holds {
                    first: Some(Rc::new(move || {
                        Dropdown::new("dd", &dropdown)
                            .options([
                                ListboxOption::new("a", "Alpha"),
                                ListboxOption::new("b", "Beta"),
                            ])
                            .into_any_element()
                    })),
                    ..Holds::default()
                };
                vec![
                    Button::new("before").label("Before").into_any_element(),
                    grid(&state, &holds).w(px(640.)).into_any_element(),
                    Button::new("after").label("After").into_any_element(),
                ]
            }
        });
        let dropdown = slot.borrow().clone().expect("the first frame made it");
        let control = cx.update(|cx| dropdown.focus_handle(cx));
        let stops = [("control", &control)];
        on(cx, window, |window, _| window.activate_window());
        cx.run_until_parked();
        state.update(cx, |state, _| state.set_active_cell(1, 2));
        on(cx, window, |window, cx| {
            state.read(cx).focus_handle(cx).focus(window, cx);
            window.refresh();
            window.render_frame(cx);
        });
        for (key, expected) in [
            ("enter", "control"),
            ("tab", "edit-1"),
            ("shift-tab", "control"),
        ] {
            press(cx, window, key);
            assert_eq!(place(cx, window, &state, None, &stops), expected, "{key}");
        }
        press(cx, window, "down");
        assert!(dropdown.read_with(cx, |dropdown, _| dropdown.is_open()));
        assert_eq!(place(cx, window, &state, None, &stops), "control");
        press(cx, window, "tab");
        on(cx, window, |window, cx| window.render_frame(cx));
        cx.run_until_parked();
        assert!(!dropdown.read_with(cx, |dropdown, _| dropdown.is_open()));
        assert_eq!(place(cx, window, &state, None, &stops), "edit-1");
        state.read_with(cx, |state, _| {
            assert_eq!(state.active_row(), Some(1));
            assert_eq!(state.active_column(), Some(2));
        });
    }

    /// Stop at the first known destination so a later wrap cannot mask a skip.
    fn out_of_a_popup(
        cx: &mut TestAppContext,
        window: AnyWindowHandle,
        state: &Entity<DataGridState>,
        stops: &[(&'static str, &FocusHandle)],
        key: &str,
    ) -> String {
        for _ in 0..20 {
            press(cx, window, key);
            let at = place(cx, window, state, None, stops);
            if at != "elsewhere" {
                return at;
            }
        }
        panic!("{key} did not leave the popup");
    }

    // The days and years views both follow the date field in the tab order.
    // The first exit backwards stays in the picker. The next press leaves it.
    #[gpui_kit::test]
    fn tab_out_of_a_calendar_opened_in_a_cell_goes_on_round_the_cell_and_back_to_the_field(
        cx: &mut TestAppContext,
    ) {
        use fluent_components::{DatePicker, DatePickerState, calendar::part as calendar_part};

        cx.update(|cx| cx.set_reduce_motion(true));
        for (years, forward) in [(false, true), (false, false), (true, true), (true, false)] {
            let slot: Rc<RefCell<Option<Entity<DatePickerState>>>> = Rc::default();
            let state = cx.new(DataGridState::new);
            let window = mount(cx, VIEWPORT, {
                let (state, slot) = (state.clone(), slot.clone());
                move |window, cx| {
                    let picker = slot
                        .borrow_mut()
                        .get_or_insert_with(|| cx.new(|cx| DatePickerState::new(window, cx)))
                        .clone();
                    let holds = Holds {
                        first: Some(Rc::new(move || {
                            DatePicker::new("due", &picker)
                                .allow_text_input(true)
                                .accessibility_label("Due date")
                                .into_any_element()
                        })),
                        ..Holds::default()
                    };
                    vec![
                        Button::new("before").label("Before").into_any_element(),
                        grid(&state, &holds).w(px(800.)).into_any_element(),
                        Button::new("after").label("After").into_any_element(),
                    ]
                }
            });
            let picker = slot.borrow().clone().expect("the first frame made it");
            let field = cx.update(|cx| picker.focus_handle(cx));
            let stops = [("field", &field)];
            on(cx, window, |window, _| window.activate_window());
            cx.run_until_parked();
            state.update(cx, |state, _| state.set_active_cell(1, 2));
            focus_grid(cx, window, &state);
            press(cx, window, "enter");
            assert_eq!(place(cx, window, &state, None, &stops), "field");
            press(cx, window, "alt-down");
            on(cx, window, |window, cx| {
                window.render_frame(cx);
                assert!(picker.read(cx).is_open());
                assert_eq!(
                    window.find(calendar_part::TABLE).focused(),
                    Some(true),
                    "the calendar has focus"
                );
                if years {
                    window.click(calendar_part::CURRENT_PICKER_BUTTON, cx);
                    window.render_frame(cx);
                    assert!(
                        window
                            .find(calendar_part::picker_item(0))
                            .label()
                            .is_some_and(|label| label.parse::<i16>().is_ok()),
                        "the picker shows years"
                    );
                }
            });
            cx.run_until_parked();
            assert_eq!(place(cx, window, &state, None, &stops), "elsewhere");
            let key = if forward { "tab" } else { "shift-tab" };
            let left = out_of_a_popup(cx, window, &state, &stops, key);
            assert_eq!(left, if forward { "edit-1" } else { "field" }, "{key}");
            on(cx, window, |window, cx| window.render_frame(cx));
            cx.run_until_parked();
            assert_eq!(
                picker.read_with(cx, |picker, _| picker.is_open()),
                !forward,
                "{key}: open while focus is on the field or in the calendar"
            );
            // And on round the cell from there.
            press(cx, window, key);
            assert_eq!(
                place(cx, window, &state, None, &stops),
                "more-1",
                "{key} again"
            );
            on(cx, window, |window, cx| window.render_frame(cx));
            cx.run_until_parked();
            assert!(!picker.read_with(cx, |picker, _| picker.is_open()), "{key}");
            state.read_with(cx, |state, _| {
                assert_eq!(state.active_row(), Some(1));
                assert_eq!(state.active_column(), Some(2));
            });
        }
    }

    // A popover without a trap stays open in both directions.
    #[gpui_kit::test]
    fn tab_out_of_a_popover_opened_in_a_cell_goes_on_round_the_cell_and_back_to_its_trigger(
        cx: &mut TestAppContext,
    ) {
        use fluent_components::TeachingPopover;

        cx.update(|cx| cx.set_reduce_motion(true));
        for (kind, forward) in [
            ("popover", true),
            ("popover", false),
            ("teaching", true),
            ("teaching", false),
        ] {
            let state = cx.new(DataGridState::new);
            let trigger = cx.update(|cx| cx.focus_handle().tab_stop(true));
            let window = mount(cx, VIEWPORT, {
                let (state, trigger) = (state.clone(), trigger.clone());
                move |_, _| {
                    let trigger = trigger.clone();
                    let holds = Holds {
                        first: Some(Rc::new(move || {
                            let trigger =
                                Button::new("trigger").label("Notes").track_focus(&trigger);
                            match kind {
                                "popover" => Popover::new("notes")
                                    .trigger(trigger)
                                    .child(
                                        div()
                                            .flex()
                                            .child(Button::new("inside-a").label("A"))
                                            .child(Button::new("inside-b").label("B")),
                                    )
                                    .into_any_element(),
                                _ => TeachingPopover::new("notes")
                                    .trigger(trigger)
                                    .trap_focus(false)
                                    .header("Tips")
                                    .title("Move tasks")
                                    .child("Drag a task to another day.")
                                    .primary_action("Learn more", |_, _, _| {})
                                    .secondary_action("Got it", |_, _, _| {})
                                    .into_any_element(),
                            }
                        })),
                        ..Holds::default()
                    };
                    vec![
                        Button::new("before").label("Before").into_any_element(),
                        div()
                            .pt(px(280.))
                            .child(grid(&state, &holds).w(px(800.)))
                            .into_any_element(),
                        Button::new("after").label("After").into_any_element(),
                    ]
                }
            });
            let stops = [("trigger", &trigger)];
            let case = format!("{kind}, forward: {forward}");
            on(cx, window, |window, _| window.activate_window());
            cx.run_until_parked();
            state.update(cx, |state, _| state.set_active_cell(1, 2));
            focus_grid(cx, window, &state);
            press(cx, window, "enter");
            assert_eq!(place(cx, window, &state, None, &stops), "trigger", "{case}");
            on(cx, window, |window, cx| window.click("trigger", cx));
            cx.run_until_parked();
            on(cx, window, |window, cx| {
                window.render_frame(cx);
                window.render_frame(cx);
            });
            let surface = match kind {
                "popover" => fluent_components::popover::part::SURFACE,
                _ => fluent_components::teachingpopover::part::SURFACE,
            };
            let is_open = |cx: &mut TestAppContext| {
                on(cx, window, |window, cx| {
                    window.render_frame(cx);
                    window.try_find(surface).is_some()
                })
            };
            assert!(is_open(cx), "{case}: the press opens the surface");
            assert_eq!(
                place(cx, window, &state, None, &stops),
                "elsewhere",
                "{case}: the surface has focus"
            );
            // Onto the surface's first stop, which Shift+Tab leaves from.
            press(cx, window, "tab");
            assert_eq!(
                place(cx, window, &state, None, &stops),
                "elsewhere",
                "{case}: Tab stays in the surface"
            );
            let key = if forward { "tab" } else { "shift-tab" };
            let left = out_of_a_popup(cx, window, &state, &stops, key);
            assert_eq!(left, if forward { "edit-1" } else { "trigger" }, "{case}");
            assert!(is_open(cx), "{case}: the key does not close the surface");
            // And on round the cell from there.
            press(cx, window, key);
            assert_eq!(
                place(cx, window, &state, None, &stops),
                "more-1",
                "{case}: {key} again"
            );
            state.read_with(cx, |state, _| {
                assert_eq!(state.active_row(), Some(1), "{case}");
                assert_eq!(state.active_column(), Some(2), "{case}");
            });
        }
    }
}
