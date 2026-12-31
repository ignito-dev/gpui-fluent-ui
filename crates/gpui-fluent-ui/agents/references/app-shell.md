# The application window

`examples/app_shell.rs` in the `gpui-fluent-ui` package is a whole window, with
its pane and data in `examples/app_shell/`. It exists **from 0.3.6-alpha**: the
0.3.5-alpha package and tags don't have it. Read it in your package, or at the
tag:
<https://github.com/ignito-dev/gpui-fluent-ui/blob/v0.3.6-alpha/crates/gpui-fluent-ui/examples/app_shell.rs>.

## The parts

`AppFrame` holds the `title_bar`, `navigation` and `page`, with the toaster as
a child; `fold_navigation_below(SizeClass)` moves the navigation into a drawer
in a narrow window. `NavigationToggle` in the `TitleBar` opens it (with your own
button, read `is_navigation_shown` in the click handler). Close a folded drawer
after a choice. Open the window with `TitleBar::window_options()` and a size.
Which destination is shown and which categories are open are your state.

A page that is read or filled in is a `Page` of `Section`s, not a hand-padded
`div`. A `NavSubItem` shows no `.icon`. Footer rows and a selected sub-item do
not look quite like other rows: that is the library's drawing, so don't work
around it.

## A list with a detail pane

- Keep **one selected id** in the app; never reuse ids. After every change
  (filter, sort, delete, undo, import) make the selection, the visible rows and
  the cursor agree again. A command never acts on a row the filter hides.
- `ListState::set_rows` gives new rows; the keyboard stays on its row's value.
  A `ListRow`'s label is all a screen reader says for the row. When code opens a
  record, or refuses to, call `set_selected([value], cx)` **and**
  `set_cursor(index, cx)`. A `DataGrid`'s keyboard cell is a row number: move it
  after rows move.
- In a `Single` list open on `ListEvent::SelectionChange`, which Space, Enter
  and a click all report for a row not yet selected. `Confirm` alone misses Space. `CursorChange` alone
  must not open anything: a right-click moves the cursor too. In a grid, use
  the selection or row activation.
- A toast's Undo is `dismiss_text("Undo")` with `on_dismiss`, not a `link`,
  which can be pressed again. Take the saved record out of a `RefCell`, so it
  runs once, and don't overwrite a newer change with it.
- After deleting the last visible row, focus something that is still there,
  such as the search box.
- A long reading pane needs its own Tab stop (`Page::tab_stop`,
  `ScrollArea::tab_stop`).
- With `resizable_columns`, a grid's last column only gets what the others
  leave, whatever its width, and can vanish in a narrow pane.

## A grid beside its open record

A `DataGrid` marks nothing until told. Keep the open record's id and give the
whole chain:

```rust
use std::collections::BTreeSet;

use gpui_fluent_ui::component::{
    DataGrid, DataGridCell, DataGridColumn, DataGridSelectionMode, DataGridSort,
    DataGridSortDirection, DataGridState,
};
use gpui_fluent_ui::{Context, Entity, IntoElement, Render, SharedString, Window};

struct Mail {
    id: u64,
    subject: SharedString,
}

struct Inbox {
    grid: Entity<DataGridState>,
    mail: Vec<Mail>,
    sort: Option<DataGridSort>,
    open: Option<u64>,
}

impl Render for Inbox {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Found again in every frame, so sorting and filtering keep it.
        let open_index = self
            .open
            .and_then(|id| self.mail.iter().position(|mail| mail.id == id));
        DataGrid::new("mail", &self.grid)
            .accessibility_label("Mail")
            .columns([DataGridColumn::new("subject", "Subject").sortable(true)])
            .row_count(self.mail.len())
            // `layout` or `text` names the cell; a bare element does not.
            .cell(cx.processor(|this, cell: DataGridCell, _, _| {
                cell.layout(this.mail[cell.row()].subject.clone())
            }))
            .sort(self.sort)
            .on_sort_change(cx.listener(|this, sort: &DataGridSort, _, cx| {
                this.mail.sort_by(|a, b| a.subject.cmp(&b.subject));
                if sort.direction() == DataGridSortDirection::Descending {
                    this.mail.reverse();
                }
                this.sort = Some(*sort);
                cx.notify();
            }))
            .with_selection_mode(DataGridSelectionMode::Single)
            .selection_column(false)
            .selected_rows(open_index)
            .on_selection_change(cx.listener(|this, rows: &BTreeSet<usize>, _, cx| {
                if let Some(&index) = rows.first() {
                    this.open = Some(this.mail[index].id);
                    cx.notify();
                }
            }))
    }
}
```

In a narrow window show the same ids and open record as a `List`, with sorting
in a `Menu` or `Dropdown`.

## Toasts

Keep `cx.new(ToasterState::new)` in the root view and render
`Toaster::new(&state)` once, last. With a window, `dispatch_toast` works once
the toaster has been rendered. Without one, as after a background task, update
the entity: `toasts.update(cx, |toasts, cx| toasts.dispatch(toast, cx))`.

## Following the system theme

Keep the `Subscription` of `FluentTheme::follow_system_appearance(cx)` in a
field of the root view. One covers every window, also later ones; a second call replaces
the first, so don't make one per window. Dropping it stops following,
and `FluentTheme::change` ends it, as for a theme the user chose. High Contrast
is never replaced. (0.3.5: `observe_window_appearance` and `change`.)

## A scroll region of your own

`Page`, `Dialog`, `Drawer`, a virtualized `List`, `DataGrid` and `VirtualList`
scroll by themselves. Elsewhere use `layout::ScrollArea` in a parent with a
height. Tab brings a focused control into view; give the rows of a form as
direct children. **Where nothing inside takes focus** (details, a log, a
preview) add `tab_stop(name)`, or a keyboard cannot scroll it.

```rust
use gpui_fluent_ui::component::Text;
use gpui_fluent_ui::component::layout::ScrollArea;
use gpui_fluent_ui::{IntoElement, ParentElement as _, SharedString};

fn log(lines: &[SharedString]) -> impl IntoElement {
    ScrollArea::new("log")
        .tab_stop("Build log")
        .children(lines.iter().cloned().map(|line| Text::new(line).wrap(true)))
}
```

(0.3.5: a `Page` with `tab_stop` and `accessibility_label`, or your own
`div` with `reveal_tab_focus` and `KeptInView`.) When code moves focus, call
`scroll_to_item` on your `ScrollHandle` and `window.refresh()`. A long `Nav`:
"Scrolling a long nav" in its guide.

## Empty state

There is no component.

```rust
use gpui_fluent_ui::assets::IconName;
use gpui_fluent_ui::base::v_flex;
use gpui_fluent_ui::component::layout::Space;
use gpui_fluent_ui::component::{Button, Icon, Text, TextRole};
use gpui_fluent_ui::{Div, ParentElement as _, Styled as _, px};

fn no_messages(refresh: Button) -> Div {
    v_flex()
        .size_full()
        .items_center()
        .justify_center()
        .gap(Space::S)
        .child(Icon::new(IconName::Document).with_edge(px(40.)))
        .child(Text::new("No messages").with_role(TextRole::Subtitle2))
        .child(Text::new("New mail shows up here.").secondary())
        .child(refresh)
}
```

## Settings

A `SettingsCard` per setting; `SettingsExpander::item` groups cards.
`SettingsCard::field_control` names the control with the message, and marks it
invalid for an `Error`:

```rust
use gpui_fluent_ui::base::input::InputState;
use gpui_fluent_ui::component::{FieldValidationState, Input, SettingsCard};
use gpui_fluent_ui::{Entity, IntoElement};

fn server(host: &Entity<InputState>) -> impl IntoElement {
    SettingsCard::new("server")
        .title("Server")
        .with_validation(FieldValidationState::Error, "Enter a host")
        .field_control(Input::new(host))
}
```

A control given with `SettingsCard::control` you set up yourself, from the
card's `accessible_name()` and `accessible_description()`. `Input` has no
description, so append it to the `accessibility_label`, and call `invalid(true)`
for an `Error`. (0.3.5: no message on the card; put a `MessageBar` above it.)

## Modals and the title bar

`Dialog` keeps the window buttons usable. A backdrop of your own on
`base::Dialog` that blocks the whole window and covers the title bar goes in
`modal_backdrop` (not in 0.3.5).
