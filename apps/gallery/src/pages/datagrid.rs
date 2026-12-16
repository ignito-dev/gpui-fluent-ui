//! The DataGrid page.
//!
//! The reference page's grid is three files and their owners in a box 480px
//! wide. Every case is that grid: at a size, with or without a selection
//! column, sorted by its File column or not, and with its
//! Reports row under the pointer or its Reports cell under the keyboard.

use std::collections::BTreeSet;

use gpui_fluent_ui::base::TestSupportExt as _;
use gpui_fluent_ui::component::layout::Space;
use gpui_fluent_ui::component::{
    DataGrid, DataGridColumn, DataGridFocusMode, DataGridSelectionAppearance,
    DataGridSelectionMode, DataGridSize, DataGridSort, DataGridSortDirection, DataGridState, Text,
    TextRole,
};
use gpui_fluent_ui::theme::ActiveFluentTheme as _;
use gpui_fluent_ui::{
    App, AppContext as _, Context, Entity, Focusable as _, InteractiveElement as _, IntoElement,
    ParentElement, Pixels, Render, ScrollHandle, Styled, Window, div, px, svg,
};

use super::{Frame, Group, Isolation, Page};
use crate::case::{Case, State, Support};
use crate::example;
use crate::layout;
use crate::specimen;

pub static PAGE: Page = Page {
    slug: "datagrid",
    label: "Data grid",
    group: Group::Content,
    cases,
    open: |_, cx| cx.new(DataGridPage::new).into(),
    specimen: |case, _, cx| {
        let spec = find(case)?;
        Some(cx.new(|cx| Specimen::new(spec, cx)).into())
    },
    isolate,
};

/// The width of the reference page's fixture.
pub const WIDTH: Pixels = px(480.);

/// The element id of a specimen's grid.
pub const GRID: &str = "datagrid/grid";
/// The element ids of the two columns: of their header cells, and of each
/// row's cell in them.
pub const FILE: &str = "datagrid/file";
pub const OWNER: &str = "datagrid/owner";

/// One row of the reference page's data.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Item {
    pub file: &'static str,
    pub owner: &'static str,
    /// The element id of the item's row, wherever the sort puts it.
    pub row: &'static str,
}

/// The reference page's items, in the order it lists them.
pub const ITEMS: [Item; 3] = [
    Item {
        file: "Reports",
        owner: "Alex Morgan",
        row: "datagrid/row/Reports",
    },
    Item {
        file: "Archive",
        owner: "Sam Patel",
        row: "datagrid/row/Archive",
    },
    Item {
        file: "Notes",
        owner: "Robin Green",
        row: "datagrid/row/Notes",
    },
];

/// `DocumentRegular` of `@fluentui/react-icons`, which the reference page
/// puts before a file's name and the bundled icon subset does not carry. It
/// is the fixture's glyph, not the grid's.
const DOCUMENT: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"20\" height=\"20\" \
     viewBox=\"0 0 20 20\"><path d=\"M6 2a2 2 0 0 0-2 2v12c0 1.1.9 2 2 2h8a2 2 0 0 0 \
     2-2V7.41c0-.4-.16-.78-.44-1.06l-3.91-3.91A1.5 1.5 0 0 0 10.59 2zM5 4a1 1 0 0 1 1-1h4v3.5c0 \
     .83.67 1.5 1.5 1.5H15v8a1 1 0 0 1-1 1H6a1 1 0 0 1-1-1zm9.8 3h-3.3a.5.5 0 0 \
     1-.5-.5V3.2z\"/></svg>";

const SIZES: [(&str, DataGridSize); 3] = [
    ("extra-small", DataGridSize::ExtraSmall),
    ("small", DataGridSize::Small),
    ("medium", DataGridSize::Medium),
];

/// What the reference page's `selectionMode` is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Selection {
    None,
    Single,
    Multiselect,
}

impl Selection {
    fn segment(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Single => "single",
            Self::Multiselect => "multiselect",
        }
    }

    pub fn mode(self) -> DataGridSelectionMode {
        match self {
            Self::Single => DataGridSelectionMode::Single,
            Self::None => DataGridSelectionMode::None,
            Self::Multiselect => DataGridSelectionMode::Multiselect,
        }
    }
}

/// The pairs of selection mode and appearance the reference page shows.
const SELECTIONS: [(Selection, &str, DataGridSelectionAppearance); 7] = [
    (Selection::None, "none", DataGridSelectionAppearance::None),
    (
        Selection::Single,
        "brand",
        DataGridSelectionAppearance::Brand,
    ),
    (
        Selection::Single,
        "neutral",
        DataGridSelectionAppearance::Neutral,
    ),
    (Selection::Single, "none", DataGridSelectionAppearance::None),
    (
        Selection::Multiselect,
        "brand",
        DataGridSelectionAppearance::Brand,
    ),
    (
        Selection::Multiselect,
        "neutral",
        DataGridSelectionAppearance::Neutral,
    ),
    (
        Selection::Multiselect,
        "none",
        DataGridSelectionAppearance::None,
    ),
];

const SORTS: [(&str, Option<DataGridSortDirection>); 3] = [
    ("none", None),
    ("ascending", Some(DataGridSortDirection::Ascending)),
    ("descending", Some(DataGridSortDirection::Descending)),
];

const STATES: [State; 4] = [State::Rest, State::Hover, State::Pressed, State::Focus];

const FOCUS_MODES: [(&str, DataGridFocusMode); 4] = [
    ("none", DataGridFocusMode::None),
    ("cell", DataGridFocusMode::Cell),
    ("row", DataGridFocusMode::Row),
    ("composite", DataGridFocusMode::Composite),
];

/// What a case shows beyond the matrix's values.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A cell of the matrix.
    Matrix,
    /// The medium grid with a way of moving the keyboard over it.
    Navigation(&'static str, DataGridFocusMode),
    /// The medium grid with selection controls that show when needed.
    SubtleSelection,
    /// The medium grid with columns a user can drag.
    Resizable,
}

/// One grid specimen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spec {
    pub kind: Kind,
    pub size: (&'static str, DataGridSize),
    pub selection: (Selection, &'static str, DataGridSelectionAppearance),
    pub sort: (&'static str, Option<DataGridSortDirection>),
    pub state: State,
}

impl Spec {
    /// The grid the cases outside the matrix vary: medium, with many
    /// selections on the brand's tint, sorted ascending.
    fn variant(kind: Kind) -> Self {
        Self {
            kind,
            size: SIZES[2],
            selection: SELECTIONS[4],
            sort: SORTS[1],
            state: State::Rest,
        }
    }

    fn case(self) -> Case {
        match self.kind {
            Kind::Matrix => Case::new(
                &[
                    PAGE.slug,
                    self.size.0,
                    self.selection.0.segment(),
                    self.selection.1,
                    self.sort.0,
                    self.state.segment(),
                ],
                self.state,
                self.state.support(),
            ),
            Kind::Navigation(mode, _) => Case::new(
                &[PAGE.slug, "navigation", mode, "rest"],
                State::Rest,
                Support::Supported,
            ),
            Kind::SubtleSelection => Case::new(
                &[PAGE.slug, "subtle-selection", "rest"],
                State::Rest,
                Support::Supported,
            ),
            Kind::Resizable => Case::new(
                &[PAGE.slug, "resizable", "rest"],
                State::Rest,
                Support::Supported,
            ),
        }
    }

    pub fn focus_mode(self) -> DataGridFocusMode {
        match self.kind {
            Kind::Navigation(_, mode) => mode,
            Kind::Matrix | Kind::SubtleSelection | Kind::Resizable => DataGridFocusMode::Cell,
        }
    }

    /// Whether the grid has a row selected to begin with: Reports, unless
    /// the case has no selection.
    pub fn has_selection(self) -> bool {
        self.selection.0 != Selection::None
    }

    /// The items in the order the case's sort puts their rows.
    pub fn items(self) -> [Item; 3] {
        sorted(self.sort.1)
    }

    /// Where the Reports row is among the grid's rows.
    pub fn reports_row(self) -> usize {
        self.items()
            .iter()
            .position(|item| item.file == ITEMS[0].file)
            .expect("Reports is one of the items")
    }
}

/// The items sorted by file name, or as the page lists them.
fn sorted(direction: Option<DataGridSortDirection>) -> [Item; 3] {
    let mut items = ITEMS;
    match direction {
        Some(DataGridSortDirection::Ascending) => items.sort_by_key(|item| item.file),
        Some(DataGridSortDirection::Descending) => {
            items.sort_by_key(|item| std::cmp::Reverse(item.file))
        }
        None => {}
    }
    items
}

/// The specimen a case names.
pub fn find(case: &Case) -> Option<Spec> {
    specs().find(|spec| spec.case() == *case)
}

/// Every specimen, in the order of `reference/cases/datagrid.md`.
fn specs() -> impl Iterator<Item = Spec> {
    let matrix = SIZES.into_iter().flat_map(|size| {
        SELECTIONS.into_iter().flat_map(move |selection| {
            SORTS.into_iter().flat_map(move |sort| {
                STATES.into_iter().map(move |state| Spec {
                    kind: Kind::Matrix,
                    size,
                    selection,
                    sort,
                    state,
                })
            })
        })
    });
    let variants = FOCUS_MODES
        .into_iter()
        .map(|(name, mode)| Kind::Navigation(name, mode))
        .chain([Kind::SubtleSelection, Kind::Resizable])
        .map(Spec::variant);
    matrix.chain(variants)
}

fn cases() -> Vec<Case> {
    specs().map(Spec::case).collect()
}

fn isolate(case: &Case, window: &mut Window, cx: &mut App) -> Option<Isolation> {
    let spec = find(case).filter(|_| case.is_supported())?;
    let keyboard_focus = spec.state == State::Focus;
    let view = cx.new(|cx| Specimen::new(spec, cx));
    if keyboard_focus {
        // The keyboard on the File cell of the Reports row.
        let grid = view.read(cx).grid.clone();
        grid.update(cx, |grid, _| grid.set_active_cell(spec.reports_row(), 0));
        let focus = grid.read(cx).focus_handle(cx);
        window.focus(&focus, cx);
    }
    Some(Isolation {
        view: view.into(),
        frame: Frame::Fit,
        keyboard_focus,
    })
}

/// The two columns of the reference page's grid, both sortable.
fn columns() -> [DataGridColumn; 2] {
    [
        DataGridColumn::new(FILE, "File").sortable(true),
        DataGridColumn::new(OWNER, "Owner").sortable(true),
    ]
}

/// One case's specimen: the grid, in a box as wide as the reference's. It
/// keeps the sort and the selection the grid asks for, as an application
/// would.
struct Specimen {
    spec: Spec,
    grid: Entity<DataGridState>,
    sort: Option<DataGridSort>,
    /// The files that are selected, by name: the rows move when the sort
    /// changes.
    selected: BTreeSet<&'static str>,
}

impl Specimen {
    fn new(spec: Spec, cx: &mut Context<Self>) -> Self {
        Self {
            spec,
            grid: cx.new(DataGridState::new),
            sort: spec.sort.1.map(|direction| DataGridSort::new(0, direction)),
            selected: spec
                .has_selection()
                .then_some(ITEMS[0].file)
                .into_iter()
                .collect(),
        }
    }

    /// The items in the order the sort the specimen keeps puts them.
    fn items(&self) -> [Item; 3] {
        let mut items = ITEMS;
        let Some(sort) = self.sort else {
            return items;
        };
        let key = |item: &Item| match sort.column() {
            0 => item.file,
            _ => item.owner,
        };
        match sort.direction() {
            DataGridSortDirection::Ascending => items.sort_by_key(key),
            DataGridSortDirection::Descending => {
                items.sort_by_key(|item| std::cmp::Reverse(key(item)))
            }
        }
        items
    }
}

impl Render for Specimen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let spec = self.spec;
        let items = self.items();
        let selected = items
            .iter()
            .enumerate()
            .filter(|(_, item)| self.selected.contains(item.file))
            .map(|(row, _)| row);
        div().w(WIDTH).child(
            DataGrid::new(GRID, &self.grid)
                .accessibility_label("Files")
                .columns(columns())
                .row_count(items.len())
                .row_id(move |row| items[row].row.into())
                .cell(move |cell, _, _| {
                    let item = items[cell.row()];
                    match cell.column() {
                        0 => cell
                            .layout(item.file)
                            .icon_element(svg().data(DOCUMENT.as_bytes()))
                            .into_any_element(),
                        // The reference page's Owner cell is its text alone.
                        _ => cell.text(item.owner).into_any_element(),
                    }
                })
                .select_row_label(move |row| format!("Select {}", items[row].file).into())
                .with_grid_size(spec.size.1)
                .with_selection_mode(spec.selection.0.mode())
                .with_selection_appearance(spec.selection.2)
                .subtle_selection(spec.kind == Kind::SubtleSelection)
                .resizable_columns(spec.kind == Kind::Resizable)
                .with_focus_mode(spec.focus_mode())
                .selected_rows(selected)
                .sort(self.sort)
                .on_sort_change(cx.listener(|this, sort: &DataGridSort, _, cx| {
                    this.sort = Some(*sort);
                    cx.notify();
                }))
                .on_selection_change(cx.listener(move |this, rows: &BTreeSet<usize>, _, cx| {
                    this.selected = rows.iter().map(|row| items[*row].file).collect();
                    cx.notify();
                })),
        )
    }
}

/// How many rows the page's large grid has.
const MANY: usize = 10_000;

/// The owners the large grid's rows go round.
const OWNERS: [&str; 5] = [
    "Alex Morgan",
    "Sam Patel",
    "Robin Green",
    "Jordan Lee",
    "Casey Diaz",
];

/// Every grid: one specimen per size and selection, the variants, and a grid
/// of ten thousand rows to scroll, sort and select in.
struct DataGridPage {
    specimens: Vec<(Spec, Entity<Specimen>)>,
    many: Entity<DataGridState>,
    many_sort: Option<DataGridSort>,
    /// The selected rows of the large grid, by the number in their name.
    many_selected: BTreeSet<usize>,
    scroll: ScrollHandle,
}

impl DataGridPage {
    fn new(cx: &mut Context<Self>) -> Self {
        // The page shows each grid once: at rest, sorted ascending.
        let shown = specs().filter(|spec| match spec.kind {
            Kind::Matrix => spec.state == State::Rest && spec.sort.1 == SORTS[1].1,
            Kind::Navigation(..) | Kind::SubtleSelection | Kind::Resizable => true,
        });
        Self {
            specimens: shown
                .map(|spec| (spec, cx.new(|cx| Specimen::new(spec, cx))))
                .collect(),
            many: cx.new(DataGridState::new),
            many_sort: Some(DataGridSort::ascending(0)),
            many_selected: BTreeSet::new(),
            scroll: ScrollHandle::new(),
        }
    }

    /// The number in the name of the large grid's row at `row`, under a
    /// sort.
    fn many_item(sort: Option<DataGridSort>, row: usize) -> usize {
        match sort.map(|sort| sort.direction()) {
            Some(DataGridSortDirection::Descending) => MANY - 1 - row,
            Some(DataGridSortDirection::Ascending) | None => row,
        }
    }

    fn labelled(spec: Spec, view: &Entity<Specimen>) -> impl IntoElement + use<> {
        div()
            .flex()
            .flex_col()
            .gap(Space::S)
            .child(
                Text::new(spec.case().name().clone())
                    .with_role(TextRole::Caption1)
                    .tertiary(),
            )
            .child(view.clone())
    }
}

impl Render for DataGridPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let group_of =
            |title: &'static str, kinds: fn(&Spec) -> bool| {
                // Two grids to a line where the page has room for two, and one
                // where it does not.
                let shown = self
                    .specimens
                    .iter()
                    .filter(|(spec, _)| kinds(spec))
                    .collect::<Vec<_>>();
                specimen::figure(
                    title,
                    div()
                        .flex()
                        .flex_col()
                        .gap(Space::Xxl)
                        .children(shown.chunks(2).map(|line| {
                            div().flex().flex_wrap().gap(Space::Xxl).children(
                                line.iter().map(|(spec, view)| Self::labelled(*spec, view)),
                            )
                        })),
                )
            };
        let matrix = group_of("Sizes and selection", |spec| spec.kind == Kind::Matrix);
        let variants = group_of(
            "Navigation, subtle selection and resizable columns",
            |spec| spec.kind != Kind::Matrix,
        );

        let sort = self.many_sort;
        let selected = (0..MANY)
            .filter(|row| self.many_selected.contains(&Self::many_item(sort, *row)))
            .collect::<Vec<_>>();
        let border = cx.fluent().colors.neutral_stroke_2;
        let stroke = cx.fluent().stroke.thin;
        let many = specimen::figure(
            "Ten thousand rows",
            div()
                .id("datagrid/many/frame")
                .test_support()
                .w(layout::DATAGRID_MANY_WIDTH)
                .max_w_full()
                .border(stroke)
                .border_color(border)
                .child(
                    DataGrid::new("datagrid/many", &self.many)
                        .accessibility_label("Ten thousand files")
                        .h(layout::TALL_STAGE_HEIGHT)
                        .columns([
                            DataGridColumn::new("datagrid/many/file", "File").sortable(true),
                            DataGridColumn::new("datagrid/many/owner", "Owner"),
                        ])
                        .row_count(MANY)
                        .cell(move |cell, _, _| {
                            let item = Self::many_item(sort, cell.row());
                            match cell.column() {
                                0 => cell
                                    .layout(format!("File {:05}", item + 1))
                                    .icon_element(svg().data(DOCUMENT.as_bytes())),
                                _ => cell.layout(OWNERS[item % OWNERS.len()]),
                            }
                        })
                        .with_selection_mode(DataGridSelectionMode::Multiselect)
                        .selected_rows(selected)
                        .sort(sort)
                        .on_sort_change(cx.listener(|this, sort: &DataGridSort, _, cx| {
                            this.many_sort = Some(*sort);
                            cx.notify();
                        }))
                        .on_selection_change(cx.listener(
                            move |this, rows: &BTreeSet<usize>, _, cx| {
                                this.many_selected =
                                    rows.iter().map(|row| Self::many_item(sort, *row)).collect();
                                cx.notify();
                            },
                        )),
                ),
        );

        let groups = [matrix, variants, many];

        let header = specimen::page_header(
            PAGE.label,
            "Use a data grid when people need to sort columns, select rows or navigate between \
             cells.",
        )
        .examples([
            example!(lead, datagrid::lead(window, cx)),
            example!("Single selection", datagrid::single(window, cx)),
            example!(
                "Extra small with extended selection",
                datagrid::dense(window, cx)
            ),
        ]);
        specimen::component_page(&self.scroll, header, groups).into_any_element()
    }
}
