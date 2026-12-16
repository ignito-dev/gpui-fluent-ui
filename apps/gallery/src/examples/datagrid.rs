//! The DataGrid page's examples.

use std::collections::BTreeSet;

use gpui_fluent_ui::component::layout::{Space, stack};
use gpui_fluent_ui::component::{
    DataGrid, DataGridCell, DataGridColumn, DataGridSelectionMode, DataGridSort,
    DataGridSortDirection, DataGridState, Text,
};
use gpui_fluent_ui::{App, IntoElement, ParentElement, Styled, Window};

use crate::layout::GRID_WIDTH;

pub const SOURCE: &str = include_str!("datagrid.rs");

/// Each row stores the task, owner and due date in column order.
const TASKS: [[&str; 3]; 5] = [
    ["Write the report", "Ana Lopez", "12 Sep"],
    ["Review the budget", "Ben Okafor", "15 Sep"],
    ["Book the room", "Chen Wei", "18 Sep"],
    ["Send the invitations", "Dara Singh", "19 Sep"],
    ["Order lunch", "Eli Novak", "22 Sep"],
];

/// Sort the task or owner column as text and leave the date column unsortable.
fn sorted(sort: Option<DataGridSort>) -> Vec<[&'static str; 3]> {
    let mut tasks = TASKS.to_vec();
    if let Some(sort) = sort {
        tasks.sort_by_key(|task| task[sort.column()]);
        if sort.direction() == DataGridSortDirection::Descending {
            tasks.reverse();
        }
    }
    tasks
}

/// Sort tasks by column and track multiple selections by row index.
pub fn lead(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let grid = window.use_keyed_state("datagrid-example/grid", cx, |_, cx| DataGridState::new(cx));
    let sort = window.use_keyed_state("datagrid-example/sort", cx, |_, _| None::<DataGridSort>);
    let selected = window.use_keyed_state("datagrid-example/selected", cx, |_, _| {
        BTreeSet::<usize>::new()
    });
    let tasks = sorted(*sort.read(cx));
    let chosen = selected.read(cx).clone();
    let said = match chosen.len() {
        0 => "No task selected".to_string(),
        1 => "1 task selected".to_string(),
        count => format!("{count} tasks selected"),
    };
    let (sorting, selecting, clearing) = (sort.clone(), selected.clone(), selected.clone());
    stack(Space::S)
        .items_start()
        .w_full()
        .child(
            DataGrid::new("datagrid-example/tasks", &grid)
                .accessibility_label("Tasks")
                .columns([
                    DataGridColumn::new("task", "Task").sortable(true),
                    DataGridColumn::new("owner", "Owner").sortable(true),
                    DataGridColumn::new("due", "Due"),
                ])
                .row_count(tasks.len())
                .cell(move |cell: DataGridCell, _, _| cell.layout(tasks[cell.row()][cell.column()]))
                .sort(*sort.read(cx))
                .on_sort_change(move |sort: &DataGridSort, _, cx| {
                    let sort = *sort;
                    sorting.update(cx, |sorting, cx| {
                        *sorting = Some(sort);
                        cx.notify();
                    });
                    // Clear row indices before they can select different tasks.
                    clearing.update(cx, |selected, cx| {
                        selected.clear();
                        cx.notify();
                    });
                })
                .with_selection_mode(DataGridSelectionMode::Multiselect)
                .selected_rows(chosen)
                .on_selection_change(move |rows: &BTreeSet<usize>, _, cx| {
                    let rows = rows.clone();
                    selecting.update(cx, |selected, cx| {
                        *selected = rows;
                        cx.notify();
                    })
                })
                .w(GRID_WIDTH)
                .max_w_full(),
        )
        .child(Text::new(said).secondary())
}

/// Use single selection when only one task can be active.
pub fn single(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let grid = window.use_keyed_state("datagrid-example/single-grid", cx, |_, cx| {
        DataGridState::new(cx)
    });
    let selected = window.use_keyed_state("datagrid-example/single", cx, |_, _| {
        BTreeSet::<usize>::from([1])
    });
    let selecting = selected.clone();
    DataGrid::new("datagrid-example/single-tasks", &grid)
        .accessibility_label("Tasks")
        .columns([
            DataGridColumn::new("task", "Task"),
            DataGridColumn::new("owner", "Owner"),
        ])
        .row_count(TASKS.len())
        .cell(|cell: DataGridCell, _, _| cell.layout(TASKS[cell.row()][cell.column()]))
        .with_selection_mode(DataGridSelectionMode::Single)
        .selected_rows(selected.read(cx).clone())
        .on_selection_change(move |rows: &BTreeSet<usize>, _, cx| {
            let rows = rows.clone();
            selecting.update(cx, |selected, cx| {
                *selected = rows;
                cx.notify();
            })
        })
        .w(GRID_WIDTH)
        .max_w_full()
}

/// Hold Shift and click or press an arrow key to extend the selection in a
/// compact grid.
pub fn dense(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let grid = window.use_keyed_state("datagrid-example/dense-grid", cx, |_, cx| {
        DataGridState::new(cx)
    });
    let selected = window.use_keyed_state("datagrid-example/dense-selected", cx, |_, _| {
        BTreeSet::<usize>::new()
    });
    DataGrid::new("datagrid-example/dense-tasks", &grid)
        .accessibility_label("Tasks")
        .columns([
            DataGridColumn::new("task", "Task"),
            DataGridColumn::new("owner", "Owner"),
            DataGridColumn::new("due", "Due"),
        ])
        .row_count(TASKS.len())
        .cell(|cell: DataGridCell, _, _| cell.layout(TASKS[cell.row()][cell.column()]))
        .with_selection_mode(DataGridSelectionMode::Extended)
        .selected_rows(selected.read(cx).iter().copied())
        .on_selection_change(move |rows, _, cx| {
            selected.update(cx, |selected, cx| {
                selected.clone_from(rows);
                cx.notify();
            });
        })
        .xsmall()
        .w(GRID_WIDTH)
        .max_w_full()
}
