//! The Table page's examples.

use gpui_fluent_ui::assets::IconName;
use gpui_fluent_ui::component::{
    Table, TableCell, TableCellLayout, TableColumn, TableRow, TableSelectionType, TableSize,
    TableSort, TableSortDirection,
};
use gpui_fluent_ui::{App, IntoElement, Styled as _, Window};

pub const SOURCE: &str = include_str!("table.rs");

/// Store the age in days so the Changed column sorts numerically.
const FILES: [(&str, &str, u32); 4] = [
    ("Planting plan", "Nora Wrenwick", 2),
    ("Seed order", "Kit Ferncombe", 9),
    ("Rota for May", "Iona Mossvale", 1),
    ("Compost guide", "Tari Alderwick", 30),
];

/// Sort the rows by the requested column and direction before rendering the table.
pub fn lead(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let sort = window.use_keyed_state("table-example/sort", cx, |_, _| {
        TableSort::new(0, TableSortDirection::Ascending)
    });
    let current = *sort.read(cx);
    let mut files = FILES;
    match current.column() {
        1 => files.sort_by_key(|file| file.1),
        2 => files.sort_by_key(|file| file.2),
        _ => files.sort_by_key(|file| file.0),
    }
    if current.direction() == TableSortDirection::Descending {
        files.reverse();
    }
    Table::new("table-example/files")
        .accessibility_label("Documents")
        .columns([
            TableColumn::new("table-example/name", "Name").sortable(true),
            TableColumn::new("table-example/owner", "Owner").sortable(true),
            TableColumn::new("table-example/changed", "Changed").sortable(true),
        ])
        .rows(files.into_iter().map(|(name, owner, days)| {
            TableRow::new(name)
                .cell(TableCell::from(
                    TableCellLayout::new(name).icon(IconName::Document),
                ))
                .cell(owner)
                .cell(match days {
                    1 => "Yesterday".to_string(),
                    days => format!("{days} days ago"),
                })
        }))
        .sort(current)
        .on_sort_change(move |next, _, cx| {
            let next = *next;
            sort.update(cx, |sort, cx| {
                *sort = next;
                cx.notify();
            })
        })
        .w_full()
}

/// Update one row from its checkbox or all rows from the header checkbox.
pub fn selection(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let chosen = window.use_keyed_state("table-example/chosen", cx, |_, _| {
        [false, true, false, false]
    });
    let picked = *chosen.read(cx);
    let all = chosen.clone();
    Table::new("table-example/select")
        .accessibility_label("Documents to archive")
        .with_table_size(TableSize::Small)
        .selection_cell(TableSelectionType::Checkbox)
        .columns([
            TableColumn::new("table-example/select-name", "Name"),
            TableColumn::new("table-example/select-owner", "Owner"),
        ])
        .rows(FILES.iter().enumerate().map(|(index, (name, owner, _))| {
            let chosen = chosen.clone();
            TableRow::new(("table-example/select-row", index))
                .selected(picked[index])
                .select_label(format!("Choose {name}"))
                .cell(*name)
                .cell(*owner)
                .on_select_change(move |selected, _, cx| {
                    let selected = *selected;
                    chosen.update(cx, |chosen, cx| {
                        chosen[index] = selected;
                        cx.notify();
                    })
                })
        }))
        .on_select_all_change(move |selected, _, cx| {
            let selected = *selected;
            all.update(cx, |chosen, cx| {
                chosen.fill(selected);
                cx.notify();
            })
        })
        .w_full()
}
