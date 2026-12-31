# DataGrid

A data grid shows rows of the application's data under a row of column
headers, with sorting, row selection and keyboard movement over its cells.
Use it when each item has several fields the user compares down a column or
sorts by. For a single column of items use a `List`, and for items inside one
another a `Tree`.

![A data grid of files with a subtle selection column and resizable columns](images/datagrid.png)

## Usage

The grid owns none of the data. The application says how many rows there are
and renders a cell when the grid asks for one. The sort and the selection
come in through builders, and the grid reports the sort or selection it would
like next through callbacks; it never changes them itself. What outlives a
frame, the cell the keyboard is on, how far the body is scrolled and the
widths the user dragged the columns to, is in a `DataGridState` entity the
view keeps.

```rust
use std::collections::BTreeSet;

use gpui_fluent_ui::{
    component::{
        DataGrid, DataGridCell, DataGridColumn, DataGridRowActivation, DataGridSelectionMode, DataGridSort,
        DataGridSortDirection, DataGridState,
    },
    *,
};

struct Task {
    title: SharedString,
    owner: SharedString,
}

struct Tasks {
    grid: Entity<DataGridState>,
    tasks: Vec<Task>,
    sort: Option<DataGridSort>,
    selected: BTreeSet<usize>,
    opened: Option<usize>,
}

impl Tasks {
    fn new(cx: &mut Context<Self>) -> Self {
        let task = |title: &'static str, owner: &'static str| Task {
            title: title.into(),
            owner: owner.into(),
        };
        Self {
            grid: cx.new(DataGridState::new),
            tasks: vec![
                task("Write the report", "Ana"),
                task("Review the budget", "Kai"),
                task("Book the room", "Lee"),
            ],
            sort: None,
            selected: BTreeSet::new(),
            opened: None,
        }
    }

    fn sort_by(&mut self, sort: DataGridSort) {
        let key = |task: &Task| match sort.column() {
            0 => task.title.clone(),
            _ => task.owner.clone(),
        };
        self.tasks.sort_by_key(key);
        if sort.direction() == DataGridSortDirection::Descending {
            self.tasks.reverse();
        }
        self.sort = Some(sort);
        // The selection is by row index, and the rows have moved.
        self.selected.clear();
    }
}

impl Render for Tasks {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        DataGrid::new("tasks", &self.grid)
            .accessibility_label("Tasks")
            .columns([
                DataGridColumn::new("title", "Title").sortable(true),
                DataGridColumn::new("owner", "Owner").sortable(true),
            ])
            .row_count(self.tasks.len())
            .cell(cx.processor(|this, cell: DataGridCell, _, _| {
                let task = &this.tasks[cell.row()];
                match cell.column() {
                    0 => cell.layout(task.title.clone()),
                    _ => cell.layout(task.owner.clone()),
                }
            }))
            .sort(self.sort)
            .on_sort_change(cx.listener(|this, sort: &DataGridSort, _, cx| {
                this.sort_by(*sort);
                cx.notify();
            }))
            .with_selection_mode(DataGridSelectionMode::Multiselect)
            .selected_rows(self.selected.iter().copied())
            .on_selection_change(cx.listener(|this, rows: &BTreeSet<usize>, _, cx| {
                this.selected = rows.clone();
                cx.notify();
            }))
            .on_row_activate(cx.listener(|this, event: &DataGridRowActivation, _, cx| {
                this.opened = Some(event.row());
                cx.notify();
            }))
    }
}
```

The cell renderer is called for the cells of the rows in view, each frame.
The cell comes by value, which is the shape `cx.processor` makes, so a view
that keeps its rows renders a cell with
`.cell(cx.processor(|view, cell: DataGridCell, window, cx| ..))`.
`DataGridCell` tells the renderer `row()`, `column()`, `is_selected()` and
`grid_size()`.

`cell.layout(text)` is Fluent's `TableCellLayout`: one line of text, which
ends with an ellipsis when it does not fit, after an optional `icon`,
`icon_element` or `media` (an avatar or a picture). Its text takes its colour
from the row. A plain string returned from the renderer does the same; a
`Text` paints its own colour. A bare `svg()` in `icon_element` takes the row's
colour, but any other element keeps its own, so your own SVG belongs in
[`icon`](icon.md#custom-svg-icons).

The grid names a cell from the words passed to `cell.layout` and `cell.text`.
It joins those names to name the row. For an icon or abbreviation, give
the cell an explicit name in its renderer, for example
`cell.accessibility_label("September").layout("Sep")`. This replaces all
the cell's words in both names, whether set before or after rendering its text.

## Callbacks

| Builder | Called with | When |
| --- | --- | --- |
| `on_sort_change` | `&DataGridSort, &mut Window, &mut App` | A sortable header was pressed, or Enter or Space pressed on it. It asks for that column ascending, or descending when it is the ascending one already |
| `on_selection_change` | `&BTreeSet<usize>, &mut Window, &mut App` | The user asked for a new selection: the indices of every row that would be selected |
| `on_active_change` | `&DataGridActive, &mut Window, &mut App` | The user moved the keyboard position to a different row or cell by key or pointer. The grid has already updated its state |
| `on_row_activate` | `&DataGridRowActivation, &mut Window, &mut App` | A body row was pressed, or Enter pressed with the keyboard on the row or one of its cells |
| `on_row_secondary_click` | `&DataGridRowPress, &mut Window, &mut App` | The secondary mouse button was pressed on a body row. `DataGridRowPress` has `row()`, `position()` in window coordinates, where a context menu opens, and `event()`. The press does not select the row |
| `context_menu` | `usize, &mut Window, &mut App` | Hosts one `ContextMenu` for the grid: right-click, Control+click on macOS, Shift+F10 and the Menu key. `row` is the display index. The header and blank space open no row menu. With `row_id`, a different row moving into the index closes an open menu |

The grid shows the sort and selection it is given, not the ones it asked
for. The order of the rows is the application's: `sort` only draws the
glyph beside the sorted column's title. A grid nobody listens to takes
presses and does nothing with them.

`DataGridActive::row()` is the body row index or `None` in the header.
`column()` is the data column index or `None` on a whole row or selection
cell. `is_header()` and `is_selection_cell()` identify those positions.

`DataGridRowActivation::row()` gives the row index. Its `activation()` gives
the `RowActivation`, with `modifiers()` and a `source()` of
`RowActivationSource::Pointer { click_count }` or `RowActivationSource::Enter`.
A double-click sends two activations, with counts one and two. Space only
selects a body row.

A row click sends any `on_selection_change` request before
`on_row_activate`. Clicking a selection control or a cell of a
`DataGridCellFocusMode::Group` column does not activate the row.

### Row context menus

`DataGrid::context_menu` gives the grid its own context menu: right-click,
Control+click on macOS, Shift+F10 or the Menu key. The builder gets the row's
index, and a keyboard-opened menu is anchored to the active row.

```rust
use gpui_fluent_ui::{
    component::{DataGrid, DataGridColumn, DataGridState, MenuItem, MenuList},
    *,
};

fn tasks(state: &Entity<DataGridState>) -> impl IntoElement {
    DataGrid::new("tasks", state)
        .column(DataGridColumn::new("title", "Title"))
        .row_count(3)
        .cell(|cell, _, _| cell.layout("Task").into_any_element())
        .context_menu(|row, _, _| {
            MenuList::new().entry(MenuItem::new("open", format!("Open row {row}")))
        })
}
```

The header and blank space open no row menu, and the press or the key goes on
to an enclosing `ContextMenu` for grid commands. A row that goes away while
its menu is open closes it. `on_row_secondary_click` still reports every
secondary press; for a menu, use `context_menu`.

## Columns

`DataGridColumn::new(id, title)` makes a column whose header reads `title`.
Its builders:

| Builder | Does |
| --- | --- |
| `sortable(bool)` | Pressing the header asks to sort by the column |
| `with_width(Pixels)` | Gives the column the width of its cells' content. Without one, the columns share the grid's width equally |
| `with_min_width(Pixels)` | The least width a user can drag the column to; 100px unless set |
| `with_focus_mode(DataGridCellFocusMode)` | `Cell` (default): the cell is one place the keyboard can be, and a press on it is a press on its row. `Group`: the cell holds controls, such as a check box or a button. A press in it is the control's alone |
| `accessibility_label(impl Into<SharedString>)` | Names the column apart from its title, for a header that reads nothing or less than the column is |

`DataGridSort::new(column, DataGridSortDirection)`, or
`DataGridSort::ascending(column)` and `descending(column)`, names a column by
its index in the column model. `column()` and `direction()` read it back,
and `DataGridSortDirection::reversed()` gives the other direction.

## Variants

| What | Where | Values |
| --- | --- | --- |
| Selection | `with_selection_mode(DataGridSelectionMode)` | `None` (default): no selection and no selection column. `Single`: a radio in each row. `Multiselect`: a check box in each row and one in the header that selects every row or none. `Extended`: multiple rows by click, Shift and keyboard, without a selection column |
| Selection column | `selection_column(bool)` | On by default in Single and Multiselect. Without the column, rows still show selection by their fill and announce it to assistive technology. None and Extended always omit the column |
| Selected row fill | `with_selection_appearance(DataGridSelectionAppearance)` | `Brand` (default): the brand's tint. `Neutral`: a neutral tint. `None`: the check box or radio alone says the row is selected. Without a selection column, `None` uses the neutral selected fill and foreground |
| Subtle selection | `subtle_selection(bool)` | A row's check box or radio shows only while the row is selected, under the pointer, or the one the keyboard is on |
| Row height | `with_grid_size(DataGridSize)`, `small()`, `medium()`, `xsmall()` | `Medium` (default): 44px cells. `Small`: 34px. `ExtraSmall`, reached only through `xsmall()` or `with_grid_size`: 24px rows in 12px text with no lines between rows. A visible selection column raises these rows to 32px. `large()` is medium. See [Compact applications](#compact-applications) for the header |
| Row height of your own | `with_row_height(Pixels)` | Each row's height, the line under it included, whatever the size. See [Row height](#row-height) |
| Keyboard movement | `with_focus_mode(DataGridFocusMode)` | `Cell` (default): the arrows move over cells. `Row`: over whole rows. `Composite`: over rows, and Right goes into the cells of the row. `None`: the grid is not a tab stop, and its selection controls and sortable headers are tab stops themselves |
| Resizable columns | `resizable_columns(bool)` | Each column but the last has a handle at its end edge, and the last takes what is left. Columns with no width of their own start at 150px |
| Row ids | `row_id(impl Fn(usize) -> ElementId + 'static)` | Names a row's element by its index. An id that follows the row's data keeps a row's pointer state with it when the rows are sorted. Without it a row is `(part::ROW, index)` |
| Names | `accessibility_label`, `select_all_label(impl Into<SharedString>)`, `select_row_label(impl Fn(usize) -> SharedString + 'static)` | The header's check box is "Select all rows" and each row's control "Select row" unless set |
| Tab order | `tab_index(isize)` (0 by default), `tab_stop(bool)` (on by default) | A grid in `DataGridFocusMode::None` is not a tab stop whatever these are. A grid with a tab index keeps the controls in its cells with it. Off: the grid takes no Tab, and every control its cells hold is a stop of the window: see "Limits of the tab order" |

`DataGrid` is `Styled`. A grid held to a height scrolls its rows under the
header and draws a scrollbar over their end edge while there are more rows
than fit. The body lays out only the rows in view, so a grid of a hundred
thousand rows costs what a grid of twenty does. Every row is the height its
size gives it, or the one set with `with_row_height`.

The readers `grid_size()`, `row_height()`, `selection_mode()`, `has_selection_column()`,
`selection_appearance()`, `has_subtle_selection()`, `selection()`,
`is_selected(usize)`, `current_sort()`, `focus_mode()` and
`has_resizable_columns()` give back what the builders set.

`DataGridState` is `Focusable`. Make one with `cx.new(DataGridState::new)`.
It has:

- `active_row()`, `active_column()` and `is_header_active()`: where the
  keyboard is;
- `set_active_row(row)` and `set_active_cell(row, column)`, which put the
  keyboard there and bring the row into view. In cell mode a whole row
  resolves to its first cell. Both setters take no context, send no
  notification and skip `on_active_change`. Call `cx.notify()` on the view
  to redraw. After `clear_active()` the next focus starts at the header again.
- `scroll_to_row(usize)` and `scroll_handle()`, the handle the body's rows
  scroll by;
- `column_width(usize)`, `set_column_width(usize, Pixels)`,
  `reset_column_widths()` and `is_resizing()`.

While focus stays on the grid, moving the active cell or revealing its
row redraws the view that contains the grid. Dragging a column handle
does the same. Other cached views can keep their contents.

## Row height

`with_row_height(px(32.))` makes every row 32px, the line under it included. The
size still sets the text, the glyphs and whether there is a line. The page keys,
the scrollbar and `scroll_to_row` go by the height you set.

- A row is at least 24px.
- With a visible selection column it is at least 32px, or 33px with the line,
  for the check box or radio.
- It always has room for one line of the grid's text and the line under it, at
  the theme's text scale. So does a row at a height its size gives it.
- The height is the same for every row, and taller content is drawn over the rows
  around it. For cells with two lines of text, set a height for them and multiply
  it by the text scale:

```rust
use gpui_fluent_ui::{
    component::{DataGrid, DataGridState},
    theme::ActiveFluentTheme as _,
    *,
};

fn two_line_grid(state: &Entity<DataGridState>, cx: &App) -> DataGrid {
    DataGrid::new("variables", state).with_row_height(px(44.) * cx.fluent().text_scale())
}
```

## Compact applications

In an application whose control size is `FluentSize::Small`, a grid with no size
of its own is `Small`: 34px cells under a 32px header. For the densest rows ask
for them with `xsmall()`; no control size reaches them. In a compact application
the header of an extra-small grid is as tall as its rows: 24px, or 32px with a
visible selection column. In any other application it keeps Fluent's 32px.

## Extended selection

Use `with_selection_mode(DataGridSelectionMode::Extended)` for selection
without checkboxes. A click or a move to another body row with Up, Down,
Page Up or Page Down selects that row alone and sets the anchor. Moving
to the header leaves the selection alone. Control-click (Command-click on
macOS) or Space toggles a row and makes it the anchor.

Shift-click or Shift with Up, Down, Home, End, Page Up or Page Down
replaces the selection with the range from the anchor through the target
row. Adding Control (Command on macOS) to these gestures keeps the rest
of the selection too. Both gestures keep the anchor. With no anchor the
range starts at the cursor before the move, or the first body row from the
header. Shift+Space selects the range through the current body row.

Shift+Home and Shift+End target the first and last body row. Shift with a
page key moves a viewport within the body. These keys keep the column
where possible and select the range even at an edge, such as Shift+End
on the last row. From the header Shift+Home goes to the first row and
Shift+Page Up does nothing. The header is never selected.

Supply the selection each frame through `selected_rows`. An Extended
grid asks for a selection only when it differs from the one supplied.

The anchor is a row index. Sorting or reordering rows invalidates it, even
with `row_id`. Reset it with `set_active_row`, `set_active_cell` or
`clear_active` when the order changes.

In High Contrast, selection marks and checkboxes or radios built in a cell
use the row’s foreground whenever the row is highlighted. This includes
hovering or pressing elsewhere on the row. A checked box keeps its filled
square and contrasting tick.

Whenever there is no selection column, a selected row keeps its fill and
foreground under the pointer and while pressed. In High Contrast it uses
the highlight and a contrasting stroke inside the start edge, on the right
in right-to-left layouts. The stroke distinguishes it from a hovered row.

## Keyboard and accessibility

The grid is `Role::Grid`, with its name and its row and column counts. The
header and the body are `Role::RowGroup`, a row is `Role::Row` with its
index, a header cell is `Role::ColumnHeader` and a cell is `Role::GridCell`
with its column index. A row says whether it is selected whenever rows can
be selected, with or without a selection column. A header cell is named by
its column's title, or by the column's `accessibility_label`. The header's
check box says whether no rows, some rows or every row is selected.

By default, the grid itself is one tab stop. While it has focus, the
current row, cell or header is its active descendant. Keyboard navigation
shows a focus indicator. A pointer press moves the keyboard to the cell
without drawing the indicator.

| Key | Does |
| --- | --- |
| Tab | Reaches the grid once, on the cell the keyboard was last on (the header's first cell to begin with). From the grid it goes to the first control an ordinary cell holds, from one of those to the next, and from the last to the first stop after the grid. It passes the grid's own check boxes and radios and the controls in `Group` cells |
| Shift+Tab | From the grid, moves back to the stop before it. From a control in an ordinary cell, goes back to the one before, and from the first of them to the grid. From what follows the grid, lands on the last control an ordinary cell holds, and on the grid when there is none |
| Arrows | Move over the header's cells and the rows' cells, or the rows in `Row` mode. Up stops at the header, Down at the last row; Left and Right follow the visual direction (in RTL, Left moves to the next column or enters a row's cells in `Composite` mode, and Right moves back) |
| Home, End | Go to the ends of a row. With Control (Command on macOS), go to the first and last cells of the grid |
| Page Up, Page Down | Move by the number of whole rows that fit under the header, including controls and dividers, at least one. In `Extended`, moving to a different body row with these keys or Up or Down selects it alone |
| Shift with Up, Down, Home, End, Page Up or Page Down | In `Extended`, select only the range from the anchor to the target body row. Home and End go to the first and last body row. The page keys stay in the body. Page Up from the header does nothing |
| Control+Shift (Command+Shift on macOS) with those keys | In `Extended`, move as with Shift and add the range, keeping the rest of the selection and the anchor |
| Control (Command on macOS) with Up, Down, Page Up or Page Down | In `Extended`, move without changing the selection. The page keys stay in the body. Page Up from the header does nothing |
| Control+A (Command+A on macOS) | Requests all rows in Multiselect and Extended, even without a selection column. Repeating the shortcut leaves every row selected |
| Space, Control+Space (Command+Space on macOS) | Select the current row in Single, toggle it in Multiselect and Extended. On a sortable header, sort by it. On the header checkbox, select or clear all rows |
| Shift+Space | On a body row in `Extended`, select the range from the anchor to that row. Otherwise, act like Space |
| Enter | On a sortable header, sorts by it. On a row or a cell of the body, activates the row. On a cell of a `Group` column, moves focus to its first control; on one that holds none, activates the row. On a row in `Composite` mode, moves into its cells as Right does |
| Escape | Goes back from a control in a `Group` cell to the cell, or in `Composite` mode from a cell to its row |

In Single mode, pressing Space on the selected row sends no new request.
The public `datagrid::Toggle` action still works when dispatched or bound
by the application. The grid's Space keys now use a separate action that
carries the Shift state.

Modified navigation keys marked `Extended` pass through to the application
in other modes. In an Extended grid, a window binding for Control+Page Up
or Control+Page Down (Command on macOS) will not switch tabs while
the grid has focus. To give tab switching priority,
bind those keys to the application's action in the `FluentDataGrid` key
context after initializing Fluent. Use `cmd-pageup` and `cmd-pagedown`
on macOS, `ctrl-pageup` and `ctrl-pagedown` elsewhere.

Inside a `Group` cell, Tab and Shift+Tab move among that cell's controls
and round, also when it holds one; the controls are not stops on the way
through the window. Each is its own node with its own role and name. A key
the grid has nothing to do with reaches the application's bindings. A press
on a row does not reach a clickable element the grid is inside.

The grid is one stop of the window, with the controls its ordinary cells
hold as stops inside it, in the order they are drawn. Nothing else in the
grid is a stop: Tab never rests on a selection control or, from outside
its cell, on a control in a `Group` cell. Focus that a key brings to the
grid finds the keyboard's row scrolled into view. Enter on a `Group` cell
that is scrolled out of view shows its row, and the next Enter goes in.

Focus that a press or the application puts on a control in a `Group` cell
stays there: the grid does not take it back. Tab then goes round that
cell, and Escape goes to the cell. When the control that has focus goes,
taken out of its cell or scrolled out of view with its row, focus goes to
the grid.

Tab from a control in a cell stays inside the focus trap the grid is in: a
modal `Dialog`, a `Drawer`, a `Popover` that traps focus, an application's
`focus_trap`. It goes to the next stop inside the trap, and stays on the
grid when the trap holds nothing else. A grid in a row of a composite
`List` is one control of that row: Tab comes to it as to a button, goes
through the controls its ordinary cells hold, and then on along the row.
The row, cell or header the keyboard is on is the grid's active descendant
only while the grid itself has focus.

In a cell, the stops in a `DatePicker` calendar or a non-trapping
`Popover` or `TeachingPopover` follow the control that opened it. Tab from
the last stop continues around a `Group` cell or moves to the grid's next
ordinary control. Shift+Tab from the first stop returns to the opener.
The calendar stays open on the date field and closes when focus leaves
the picker. Both kinds of popover stay open until dismissed.

### Limits of the tab order

With the grid at index 0, a cell control with a nonzero tab index
sits outside the grid's place in the window's tab order. A key coming
from outside can land on it directly. Enter on a `Group` cell can miss
such a control, even if it is the cell's only one. Once focus is in
the group, Tab still cycles there. Give the grid a nonzero
`DataGrid::tab_index` to keep its controls together in index order.
If an indexed grid is in a list row, give the list a nonzero index too.

In `DataGridFocusMode::Row`, the keyboard cannot move to an individual
cell. Use `Cell` or `Composite` mode if Enter needs to reach controls in
a `Group` column.

Lists and grids that share a tab index other than 0 are each one stop, in
the order they are drawn. A single stop of the application at that same
index comes before all of them wherever it is drawn: GPUI orders a stop
before a group of stops at its index.

A call to `Window::focus_next` or `Window::focus_prev` follows the
window's raw order. It can visit cell controls that Tab skips. On
reaching the grid's end stops, focus moves on past the grid going
forward. Going backward, focus moves to the last ordinary cell control,
or the grid itself if there is none. If code reaches an end stop during
a draw after the grid has been built, assistive technology can hear the
window for one frame before hearing the destination. In an inactive
window the handoff can wait until the next draw or activation.

A Tab binding without a key context takes precedence over the grid's
binding. If its handler calls `Window::focus_next`, it follows that raw
order. The grid's own binding takes precedence over bindings on an
ancestor while focus is inside the grid.

Applications can also dispatch `datagrid::MoveOn` and
`datagrid::MoveBack`, or bind them to a key in the `FluentDataGrid`
context. They move focus as Tab and Shift+Tab do in a grid that is a tab
stop, and they do so in a grid with `tab_stop(false)` too, which only
leaves Tab unbound: on through the controls the ordinary cells hold and
out to the next stop after the grid, back to the stop before it, and round
in a `Group` cell that has focus. From the first ordinary control
`MoveBack` goes to the grid when it is a tab stop, and to the stop before
the grid when it is none. Inside a focus trap they stay in it. In a row of
a composite `List` no key carries a command on to the list, so the command
finishes the move itself: from the grid's last control to the row's next
control, or out of the list when the row has none, and back from the grid
to the list.

Tab and Shift+Tab do not send these two actions. They are bound to
private actions shared with a composite `List`. An application that
handled `MoveOn` or `MoveBack` to hear of Tab, or to change what Tab does,
binds Tab in the `FluentDataGrid` context itself.

In a dock panel a key into or out of the grid is announced as it is
anywhere else, and stays announced: `Dock` does not cache a panel while
assistive technology is reading the window. A view the application caches
itself (`AnyView::cached`) is another matter. GPUI 0.3.0 leaves a cached
view out of the accessibility tree on every frame that replays it, the
grid in it included, so only the frame after a key names the cell. Check
`window.is_a11y_active()` as such a view is drawn, and draw it uncached
when it is true.

Tab can delay a focus announcement when all four conditions hold.

- Assistive technology is active.
- Focus is on a control in a cell.
- That control binds Tab itself and calls `Window::focus_next`.
- The application caches the view containing the grid and builds the
  destination before that view.

A screen reader may announce the window for one frame and the destination
on the next frame.

With `tab_stop(false)` the grid is no stop and takes no Tab: the controls
in its cells, those in `Group` cells too, are stops of the window, and Tab
goes through them one by one. That holds beside a composite `List` or
another grid, which leaves to the first of them going on and to the last
going back, and in a row of a composite `List`, where each is a control of
that row. Its selection controls are not stops; the
arrow keys and Space reach them, in a grid focused by a press or from
code. Enter still goes into a `Group` cell, and Escape back to the cell.
In `DataGridFocusMode::None` the grid has no keyboard position: its
selection controls, its sortable headers and the controls in its cells are
stops of the window.

A text field of the application's own in a cell, one that is not a Fluent
text host, is not asked whether it has marked (composing) text: GPUI gives
no way to ask. Tab moves focus out of it as out of any control. A Fluent
text host keeps the key itself while it has marked text.

Under a right-to-left layout direction, the selection column and data columns
flow right-to-left, sort glyphs move to the left of column titles,
`DataGridCellLayout` puts media on the right with right-aligned text, column
resize handles move to each column's trailing (left) edge where dragging left
widens the column, the vertical scrollbar moves to the left edge, and Left
and Right arrow keys follow the visual direction.

## High Contrast on rows

On a highlighted row, keyboard focus moves inside the row or cell and uses
the same foreground as the selection marks. Child controls and custom
content can use [the row's current foreground](../high-contrast-rows.md).

## Differences from Fluent UI React

- Enter on a row or a cell of the body activates the row through
  `on_row_activate`. Fluent UI React's grid does nothing with Enter there and
  leaves it to the row's `onKeyDown`.
- Every row is one height and a cell's text does not wrap: it stays on one
  line and ends with an ellipsis, where Fluent's row grows. `with_row_height`
  makes room for more.
- `DataGridCell`'s `focusMode` of `none` is not built.
- Fluent's `selectionCell={null}` is `selection_column(false)`.
