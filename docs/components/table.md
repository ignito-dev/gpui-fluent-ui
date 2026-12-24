# Table

A table shows a few dozen rows of the application's data under a row of
column headers. A row is as tall as what is in it: text wraps inside its
column, and a cell can hold a glyph or an avatar, a description and actions.
Use a `DataGrid` instead for many rows, for a selection the grid keeps track
of with the keyboard, or for columns the user can resize.

![Two tables of files with their authors' avatars and presence: one with primary cells and descriptions, one with cells that carry actions](images/table.png)

## Usage

The table holds no state and draws every row each frame. The rows, their
order, the sort and which rows are selected are the application's; a press
on a sortable header or a selection control reports what it asks for, and
the table draws what it is given.

```rust
use gpui_fluent_ui::{
    component::{
        Button, IconName, Table, TableCell, TableCellLayout, TableColumn, TableRow, TableSort,
        TableSortDirection,
    },
    *,
};

struct File {
    name: SharedString,
    owner: SharedString,
}

struct Files {
    files: Vec<File>,
    sort: Option<TableSort>,
}

impl Files {
    fn sort_by(&mut self, sort: TableSort) {
        self.files.sort_by_key(|file| match sort.column() {
            0 => file.name.clone(),
            _ => file.owner.clone(),
        });
        if sort.direction() == TableSortDirection::Descending {
            self.files.reverse();
        }
        self.sort = Some(sort);
    }
}

impl Render for Files {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Table::new("files")
            .accessibility_label("Files")
            .columns([
                TableColumn::new("name", "Name").sortable(true),
                TableColumn::new("owner", "Owner").sortable(true),
            ])
            .rows(self.files.iter().map(|file| {
                TableRow::new(SharedString::from(format!("file-{}", file.name)))
                    .cell(
                        TableCell::from(
                            TableCellLayout::new(file.name.clone())
                                .icon(IconName::Document)
                                .description("Shared"),
                        )
                        .actions([Button::new("edit")
                            .subtle()
                            .icon(IconName::Edit)
                            .accessibility_label("Edit")]),
                    )
                    .cell(file.owner.clone())
            }))
            .sort(self.sort)
            .on_sort_change(cx.listener(|this, sort: &TableSort, _, cx| {
                this.sort_by(*sort);
                cx.notify();
            }))
    }
}
```

## Table or DataGrid

| Reach for | When |
| --- | --- |
| `Table` | Up to a few dozen rows a page shows whole. Text that wraps, rows that grow with it, descriptions under a cell's text, actions over a cell. Selection, if any, kept by the application row by row |
| `DataGrid` | Many rows, of which it lays out only those in view. A selection it reports as a whole set, a press on a row that selects it, the arrow keys over the cells, columns the user drags wider. Every row one height and every cell one line |

Both draw the same Fluent rows, headers, selection cells and sort glyphs, so
a page can move from one to the other without looking different.

## Cells

`TableRow::new(id)` makes a row, and `cell` or `cells` add its cells in the
columns' order. A cell is any of:

- a `TableCellLayout`, Fluent's layout of a cell: `icon(impl Into<Icon>)`, a
  bundled glyph sized and coloured with the row; `avatar(Avatar)`, sized to
  32px, 24px or 20px with the table; or `media(impl IntoElement)`, anything
  else; then its text, which wraps; then `description(text)` in a smaller,
  quieter line under it. `primary(true)` sets the text in semibold and the
  glyph at 24px, for the column that names the row; `truncate(true)` keeps
  the text and description to one line each, ended with an ellipsis.
- a string (`&'static str`, `String` or `SharedString`), which wraps.
- `TableCell::new(impl IntoElement)`, any element, laid out as given.

`TableCell::actions(impl IntoIterator<Item = impl IntoElement>)` puts
controls over the end of a cell, shown while its row is under the pointer or
holds keyboard focus. `actions_visible(true)` shows them all the time.
Fluent's stories put subtle, icon-only buttons there. Supply the regular glyph
with `Button::icon` and its filled counterpart with `Button::selected_icon`
to match the stories' Edit and More buttons under the pointer.

## Variants

| What | Where | Values |
| --- | --- | --- |
| Row height | `with_table_size(TableSize)`, `small()`, `medium()`, `xsmall()` | `Medium` (default): 44px cells. `Small`: 34px. `ExtraSmall`, reached only through `xsmall()` or `with_table_size`: 24px cells in 12px text with no lines between rows. `large()` is medium. Rows grow past these with what is in them. The header is 32px, or 24px in an extra-small table of a [compact application](#compact-applications) |
| Column width | `TableColumn::with_width(Pixels)` | The column's width, padding included. Columns without one share what is left equally |
| Sortable header | `TableColumn::sortable(bool)` | The header is a button that asks for a sort by its column |
| Sort shown | `sort(impl Into<Option<TableSort>>)` | The sorted column's header draws an arrow and tells a screen reader which way. The rows are drawn in the order given |
| Selection column | `selection_cell(TableSelectionType)` | `Checkbox`: a checkbox in each row and one in the header that asks for every row or none. `Radio`: a radio in each row and nothing in the header |
| Subtle selection | `subtle_selection(bool)` | A row's checkbox or radio shows only while the row is selected, under the pointer or holding keyboard focus |
| Selected row | `TableRow::selected(bool)` | Checks the row's control and tells a screen reader |
| Row fill | `TableRow::with_appearance(TableRowAppearance)` | `None` (default), `Brand`, the brand's tint, or `Neutral`, a grey. Fluent's stories give selected rows `Brand` |
| Names | `accessibility_label`, `select_all_label`, `TableRow::select_label`, `TableColumn::accessibility_label`, `TableCell::accessibility_label` | The header's checkbox is "Select all rows" and a row's control "Select row" unless set |

`TableSort::new(column, TableSortDirection)`, or `TableSort::ascending(column)`
and `descending(column)`, names a column by its index among the columns,
not counting the selection column. `column()` and `direction()` read it
back, and `TableSortDirection::reversed()` gives the other direction.

`Table` is `Styled` and `Sizable`. The readers `table_size()`,
`current_sort()`, `selection_type()` and `has_subtle_selection()` give back
what the builders set.

## Compact applications

In an application whose control size is `FluentSize::Small`, a table with no size
of its own is `Small`: 34px cells under a 32px header. For the densest rows ask
for them with `xsmall()`; no control size reaches them. In a compact application
the header of an extra-small table is 24px, or 32px with the checkbox that
selects every row. In any other application it keeps Fluent's 32px.

## Callbacks

| Builder | Called with | When |
| --- | --- | --- |
| `Table::on_sort_change` | `&TableSort, &mut Window, &mut App` | A sortable header was pressed, or Enter or Space pressed on it. It asks for the column the other way when it is the one sorted by, and ascending otherwise |
| `Table::on_select_all_change` | `&bool, &mut Window, &mut App` | The header's checkbox was pressed: `true` for every row, `false` for none. It asks for none when every row is selected |
| `TableRow::on_select_change` | `&bool, &mut Window, &mut App` | The row's checkbox or radio was pressed: the selection it asks for |
| `TableRow::on_click` | `&ClickEvent, &mut Window, &mut App` | The row was pressed. A press on a control in the row is the control's |

A table nobody listens to takes presses and changes nothing. A press the
table hears does not reach a clickable element the table is inside; a press
on a row with no `on_click` does.

## Keyboard and accessibility

The table is `Role::Table`, with its name and its row and column counts.
The header and the body are `Role::RowGroup`, a row is `Role::Row` with its
index (the header's row is 0), a header cell is `Role::ColumnHeader` and a
cell is `Role::Cell` with its column index; the selection column is column
0. A cell is named by its layout's text and description, or its text, and a
row by its cells' names. A sorted header tells which way. Where rows can be
selected, a row says whether it is.

A sortable header is a button and a tab stop; Enter and Space on it sort.
Tab then goes through what the rows hold: their selection controls and their
cells' actions, which show while keyboard focus is in their row. The focus
outline is drawn round a sortable header for the keyboard and not for the
pointer. There is no movement over the cells with the arrow keys: that is
the `DataGrid`'s.

Under a right-to-left layout direction, the selection column and data columns
flow right-to-left, sort glyphs move to the left of column titles,
`TableCellLayout` puts media on the right with right-aligned text, and
`TableCell::actions` anchor to the trailing (left) edge of the cell.

## High Contrast on rows

A highlighted body row gives its foreground to selection marks,
descriptions, cell content and actions.

## Differences from Fluent UI React

- The table is static. Fluent's `useTableFeatures` hooks, which keep a sort
  and a selection, are the application's state here, as in `DataGrid`.
- Fluent's `TableHeaderCell` is `TableColumn`, `TableSelectionCell` is
  `selection_cell`, and `TableCellActions` is `TableCell::actions`.
- Column resizing, keyboard navigation over the cells and a virtualised body
  are not built here: use a `DataGrid`.
