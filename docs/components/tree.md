# Tree

A tree shows items inside one another: folders and files, teams and people.
Branches open and close, and items can be checked one at a time or several at
once. Use it when the hierarchy matters to the user; for a flat column of
items, use a `List`, and for items with several fields in columns, a
`DataGrid`.

![A tree in single selection, with the selected item in a nested branch](images/tree.png)

## Usage

A tree keeps its items, which branches are open, which items are checked and
the row the keyboard is on in a `TreeState` entity. Create it once, keep it in
the view, and pass it to `Tree::new` on every render. The state reports what
the user does through `TreeEvent`s.

```rust
use gpui_fluent_ui::{
    component::{
        Text, TextRole, Tree, TreeEvent, TreeItem, TreeItemLayout, TreeSelectionMode, TreeState,
    },
    *,
};

struct Files {
    tree: Entity<TreeState>,
    opened: Option<SharedString>,
}

impl Files {
    fn new(cx: &mut Context<Self>) -> Self {
        let tree = cx.new(|cx| {
            TreeState::new(cx)
                .with_selection_mode(TreeSelectionMode::Single)
                .with_items(
                    [
                        TreeItem::new("documents", "Documents")
                            .expanded(true)
                            .child(TreeItem::new("notes", "Notes"))
                            .child(TreeItem::new("reports", "Reports")),
                        TreeItem::new("archive", "Archive"),
                    ],
                    cx,
                )
        });
        cx.subscribe(&tree, |this, _, event: &TreeEvent, cx| match event {
            TreeEvent::Confirm { value, .. } => {
                this.opened = Some(value.clone());
                cx.notify();
            }
            _ => {}
        })
        .detach();
        Self { tree, opened: None }
    }
}

impl Render for Files {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Tree::new("files", &self.tree)
            .accessibility_label("Files")
            .item(|row, _, _| {
                let layout = TreeItemLayout::new();
                if row.is_branch() {
                    layout.aside(Text::new("2").with_role(TextRole::Caption1))
                } else {
                    layout
                }
            })
    }
}
```

`TreeItem` is Base's item, re-exported. `TreeItem::new(id, label)` takes the
id the item is checked and reported by, which Fluent calls its `value`, and
the label, which is also the row's accessible name. `child` and `children`
add items under it, `folder(true)` marks an item as a branch even before it
has children (so an empty or lazily loaded folder renders its chevron and
emits `TreeEvent::OpenChange`), `expanded(true)` opens it, and `disabled(true)`
disables it.

`TreeEvent` is `non_exhaustive`: a `match` on it needs a wildcard arm.

## Events

`TreeState` emits `TreeEvent`:

| Event | When |
| --- | --- |
| `TreeEvent::Confirm { value, activation, .. }` | An item was activated: clicked, or Enter pressed on it. `activation` reports the source (pointer with consecutive click count, or Enter) and the modifier keys held |
| `TreeEvent::SecondaryPress(RowPress)` | The secondary mouse button was pressed on a row. Reports the row value, window coordinates and modifiers without checking it. If the cursor moved, `CursorChange` is emitted first. Disabled rows report nothing |
| `TreeEvent::CursorChange(SharedString)` | The user moved the keyboard row, by keys, by clicking another row, or by closing a branch holding it. Not emitted by `set_cursor`, `set_items`, `set_open` or `reveal` |
| `TreeEvent::OpenChange { value, open, .. }` | The user opened or closed a branch |
| `TreeEvent::CheckedChange { value, checked, .. }` | The user checked or unchecked an item. In a multiselect tree the items under it changed with it and the branches above it were worked out again; `TreeState::check` has the state of each |

The state owns what is open and what is checked and changes it when the user
does. These methods change it from the application without an event:

- `set_open(value, bool, cx)` opens or closes a branch. When the keyboard's
  row is inside a branch being closed, the keyboard goes to the branch.
- `reveal(value, cx)` opens every branch above an item and puts the keyboard
  on its row.
- `set_checked(impl IntoIterator<Item = (V, TreeCheck)>, cx)` replaces the
  checked items exactly as given; nothing is worked out from the items above
  or under them.
- `set_item_checked(value, bool, cx)` checks or unchecks an item as the user
  would: in a single selection it replaces the checked item, and in a
  multiselect tree the items under it and the branches above it follow.

### Row context menus

`Tree::context_menu` gives the tree its own context menu: right-click,
Control+click on macOS, Shift+F10 or the Menu key. It builds the menu of the
row the input is about, and anchors a keyboard-opened menu to that row.

```rust
use gpui_fluent_ui::{
    component::{MenuItem, MenuList, Tree, TreeState},
    *,
};

fn files(state: &Entity<TreeState>) -> impl IntoElement {
    Tree::new("files", state).context_menu(|row, _, _| {
        MenuList::new()
            .entry(MenuItem::new("rename", format!("Rename {}", row.label())))
            .entry(MenuItem::new("delete", "Delete"))
    })
}
```

A disabled item, blank space and the 2px gap between rows open no row menu.
The press or the key then goes on to an enclosing `ContextMenu`, which can
hold commands for the whole tree. From the keyboard, the menu belongs to the
cursor row; if that row is disabled or gone, there is no row menu. A row
removed while its menu is open closes it.

`on_row_secondary_click` still reports a secondary press on an enabled row for
applications that draw their own menu; for a menu, use `context_menu`.

## Variants

| What | Where | Values |
| --- | --- | --- |
| Selection | `TreeState::with_selection_mode(TreeSelectionMode)`, `set_selection_mode` | `None` (default) activates items without checking them. `Single` checks one item at a time and shows radio buttons by default. Choosing the checked item again keeps it. `Multiselect` allows any number of checked items and shows check boxes |
| Type ahead | `TreeState::type_ahead(bool)`, `Tree::type_ahead(bool)`, `TreeState::is_type_ahead()` | On by default. The element overrides the state's setting for that render only. Turning it off clears the pending prefix and lets letters and digits pass through |
| Secondary-press handler | `Tree::on_row_secondary_click(impl Fn(&RowPress, &mut Window, &mut App) + 'static)` | Runs during a right press on an enabled row, after the keyboard moves there and before an enclosing `ContextMenu` builds its rows. Disabled rows are skipped |
| Row context menu | `Tree::context_menu(impl Fn(&TreeRow, &mut Window, &mut App) -> MenuList + 'static)` | Hosts one `ContextMenu` for the tree: right-click, Control+click on macOS, Shift+F10 and the Menu key. A disabled row, blank space and the 2px gap open no row menu and let the input reach an outer `ContextMenu`. A keyboard menu is the cursor row's, anchored to it |
| Selection indicator | `Tree::selection_indicator(bool)` | `true` by default. When `false` in `TreeSelectionMode::Single`, omits the radio button, selects on click and Enter as well as Space, keeps `aria_selected`, and fills the selected row (winning over hover and press; in High Contrast a contrasting leading stroke at the start edge also distinguishes it from a hovered row, mirrored in RTL, and a disabled selected row keeps the ordinary background with the disabled leading stroke). Has no effect in `Multiselect` (check boxes stay for mixed branch state) or `None` |
| Items | `TreeState::with_items(impl IntoIterator<Item = TreeItem>, cx)`, `set_items` | `set_items` keeps the keyboard on the same item when it is still visible, and otherwise keeps its clamped row index without emitting `CursorChange` or scrolling; checked items stay as they were |
| Checked items | `TreeState::with_checked(impl IntoIterator<Item = (V, TreeCheck)>)` | `TreeCheck::Unchecked`, `Checked`, or `Mixed` for a branch some of whose items are checked |
| Fill under the pointer | `Tree::with_appearance(TreeAppearance)` | `Subtle` (default) uses grey, `SubtleAlpha` uses translucent white and `Transparent` leaves the background clear. High Contrast highlights all three. The row’s foreground outlines check boxes and radio buttons on the highlight and colours the mixed square, radio dot and check mark. An enabled selected row keeps its fill in all three when radio buttons are hidden |
| Size | `small()`, `medium()` | Medium by default. `large()` is medium |
| Row content | `Tree::item(impl Fn(&TreeRow, &mut Window, &mut App) -> TreeItemLayout + 'static)` | Called only for the rows that are laid out |
| Virtualized | `Tree::virtualized(Pixels)`, `Tree::virtualized_by(impl Fn(&TreeRow) -> Pixels + 'static)`, `Tree::scrollbar_mode(ScrollbarMode)` | Lays out only the rows in view and draws the Fluent scrollbar with `VirtualList`'s visibility policy. The tree then needs a height of its own. Rows are 2px apart, and labels and persona descriptions stay on one line with an ellipsis (explicit line breaks are drawn as spaces while keeping the accessible name and highlight ranges intact); a row with a check box or radio button needs 32px |
| Name | `Tree::accessibility_label(impl Into<SharedString>)` | |
| Tab order | `Tree::tab_index(isize)`, `Tree::tab_stop(bool)` | `tab_stop(false)` makes Tab pass the tree |

`virtualized_by` caches row heights until the rows, window scale, snapped gap
or virtualization mode change. Replacing the function alone keeps the cached
heights.

`TreeItemLayout::new()` shows the item's label and nothing else. Its
builders:

| Builder | Shows |
| --- | --- |
| `label(impl Into<SharedString>)` | This text in place of the label. The row is still named by the item's label |
| `icon(impl Into<Icon>)`, `icon_element(impl IntoElement)` | An icon before the label |
| `icon_after(impl Into<Icon>)`, `icon_after_element(impl IntoElement)` | An icon after the label |
| `media(impl IntoElement)` | A picture before the label, usually an `Avatar`. The row becomes a persona row, which draws no icons |
| `description(impl Into<SharedString>)` | The second line of a persona row |
| `actions(impl IntoElement)` | Buttons at the end of the row, shown while the pointer is over it or the keyboard is on it, on a branch's row as on an item's. A primary press on a button moves the cursor to the row. The click acts on the button without activating the row. Give the buttons `FluentSize::Small`, and several as one row of them (`div().flex()`) |
| `aside(impl IntoElement)` | Something at the end of the row, such as a count. It gives way to the actions while they are shown. Several things are one row with 4px between them (`div().flex().items_center().gap(spacing.horizontal.xs)`) |

An `icon` keeps its size in every row. An `icon_element` wider than its row
shrinks to the row, as far as its own content can: give a text in it
`min_w_0()` and an ellipsis. It does not give way to a label. To draw a whole
row yourself, pass it with an empty `label`; it then also leaves room for the
actions and the aside.

The state also has `rows()`, which returns the visible rows as `TreeRow`s,
`index_of(&str)`, `selection_mode()`, `check(&str)`, `checked_values()`, `is_type_ahead()`,
`is_open(&str)`, `cursor(&App)` (the row the keyboard is on), `set_cursor`
(moves the keyboard there and scrolls to it), `scroll_to(usize)` (scrolls a
virtualized tree without moving the keyboard) and `focus(&mut Window, &mut
App)`. `TreeState` is `Focusable`. A `TreeRow` has `value`, `label`, `level`
(1 at the root), `position_in_set`, `set_len`, `parent`, `is_branch`,
`is_open` and `is_disabled`. `Tree` has the readers `appearance()`,
`is_virtualized()` and `has_selection_indicator()`, and is `Styled`.

## Keyboard and accessibility

The tree is `Role::Tree`, named by `accessibility_label`. Each row is
`Role::TreeItem`, named by its label. A branch says whether it is expanded;
an item with nothing under it does not. An open branch's children are a
`Role::Group`; a closed branch has no rows under it. In a single selection
the checked item is exposed as selected; in a multiselect tree items are
exposed as checked, and a mixed branch as indeterminate. With no selection
mode, rows say nothing of either. A disabled item says it is disabled.

Focus stays on the tree; the row the keyboard is on is its active
descendant, drawn with a focus outline. The tree names it only while the
tree itself has focus: a button in a row speaks for itself, and a tree in
a row of a composite `List` names nothing while the list has focus, so one
element speaks for the focus.

A view that GPUI may replay (`AnyView::cached`, a `Dock` panel) need not
observe the `TreeState` to show a key. The tree tells the view that drew
it whenever its state changes, by a key, a press or a call from the
application, and GPUI draws that view again.

| Key | Does |
| --- | --- |
| Tab | Reaches the tree once, on its first row or the row the keyboard was last on |
| Up, Down, Home, End | Move over the visible rows |
| PageUp, PageDown | Move by one viewport of row heights and gaps in a virtualized tree, or to the first / last row when every row is laid out |
| Right | In LTR, opens a closed branch or goes to an open branch's first item; in RTL, closes an open branch or goes to the parent branch |
| Left | In LTR, closes an open branch or goes to the parent branch; in RTL, opens a closed branch or goes to an open branch's first item |
| Letters and digits | Unless `type_ahead(false)`, type-ahead search over visible labels within a 500 ms timeout: further characters refine the prefix, and repeating a single character cycles through matching rows. Space is bound to selection and cannot be part of a prefix |
| Enter | Activates the row, and opens or closes a branch. With `selection_indicator(false)` in single selection, also selects the row |
| Space | Checks or unchecks the row; does nothing in a tree with no selection. On a branch in a multiselect tree it checks or unchecks everything under it, and does not open or close it |

Under `LayoutDirection::Rtl`, tree rows mirror from the right edge: level
indentation runs from the right, closed branch chevrons point left,
expand/collapse arrows reverse to match, icons and persona media swap sides,
the High Contrast selection stroke sits on the right, and the virtualized
scrollbar, actions and asides sit on the left.

The keyboard and a primary press can move the cursor to a disabled item.
Enter, Space and clicks on that item leave its checked and open states
alone. It reports no activation or secondary press.
On an enabled row a click activates the row and moves the keyboard to it.
On a branch, a consecutive double-click toggles the branch
once (skipping the even click) while still reporting `Confirm` with
`click_count: 2`. A third consecutive click toggles again, as Windows pairs
double-clicks. A press on a check box or radio button also moves the
cursor, and the click checks the item without activating it. A click on a
row does not reach a clickable element the tree is inside.

By default, `icon` and `icon_after` use `neutral_foreground_2` in every
pointer state in Light and Dark, matching Fluent's `TreeItemLayout`.
In High Contrast they follow the row's foreground. Disabled rows use
`neutral_foreground_disabled`. A bare SVG passed to `icon_element` or
`icon_after_element` follows the row in High Contrast unless it sets a colour.
An element otherwise keeps its own colours, also in a disabled row, so your own
SVG belongs in [`icon`](icon.md#custom-svg-icons). Unchecked check boxes and
unselected radio buttons also follow the row's pointer-state foreground in
High Contrast so their borders stay visible against the hovered and pressed
row fill.

Actions shown by `TreeItemLayout::actions` are reached with Tab from the
row. Enter there is the button's. The tree handles navigation from
buttons, checkboxes, switches and links that pass the key on when that
control itself has exact focus. A single-line `Input` or `SearchBox`
passes only plain Up and Down, at any caret position. While text is
marked, those keys stay in the field too. A slider, a picker, an
arrow-navigated Fluent group, a popup surface opened from a row, or a
custom control keeps its navigation keys.

If an application builds its own arrow-navigated group inside a row (or
uses a GPUI Kit group without a key context, such as `base::Toolbar`) and
puts Fluent buttons or links inside it, handle and stop Base's movement
actions (`SelectUp`, `SelectDown`, `SelectLeft`, `SelectRight`,
`SelectFirst`, `SelectLast`, `SelectPageUp`, `SelectPageDown`) on the
group's wrapper element so the tree never receives them.

## High Contrast on rows

On a highlighted row, keyboard focus moves inside the row or cell and uses
the same foreground as the selection marks. Child controls and custom
content can use [the row's current foreground](../high-contrast-rows.md).

## Differences from Fluent UI React

Fluent's `openItems`, `onOpenChange`, `checkedItems` and `onCheckedChange`
are the state's open branches and checked items, with
`TreeEvent::OpenChange` and `TreeEvent::CheckedChange`. For navigation,
`TreeEvent::CursorChange` reports the new row value when the user moves
the cursor. Fluent's `TreeItemPersonaLayout` is `TreeItemLayout` with `media`.

Fluent's `TreeItemLayout` makes the buttons in its `actions` small whatever
size they were given, and lays out the children of `actions` and of `aside`
itself, the aside's 4px apart. Ours takes one element for each: the buttons
are given `FluentSize::Small`, and several buttons or a glyph beside a badge
are given as a row. Fluent's `CounterBadge` in an aside is a `Badge` holding
the count.

A consecutive double-click on the same branch toggles it once (skipping the
toggle on even click counts while still emitting `TreeEvent::Confirm` with the
click count), following WinUI's `TreeView`, whereas Fluent UI React toggles on
every click. The third consecutive click toggles it again: Windows pairs each
double-click, so odd clicks toggle.
