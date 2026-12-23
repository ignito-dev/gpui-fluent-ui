# List

A list is a column of rows the user moves through with the keyboard,
activates, and selects one at a time or several at once. Use it for a single
column of items: documents, people, tasks. When each item has several fields
to compare in columns, or the user sorts them, use a `DataGrid`; for items
inside one another, use a `Tree`.

![A list with the middle row selected, plain and with a control in each row](images/list.png)

The gallery’s **Subtle, single selection** section shows the row fills with
a check box and with a composite row. Leave the label colour unset in
custom content so it inherits the foreground for each fill.

## Usage

A list keeps its rows, its selection and the row the keyboard is on in a
`ListState` entity. Create it once, keep it in the view, and pass it to
`List::new` on every render. The state reports what the user does through
`ListEvent`s.

```rust
use gpui_fluent_ui::{
    component::{List, ListEvent, ListRow, ListSelectionMode, ListState},
    *,
};

struct Documents {
    list: Entity<ListState>,
    opened: Option<SharedString>,
}

impl Documents {
    fn new(cx: &mut Context<Self>) -> Self {
        let list = cx.new(|cx| {
            ListState::new(cx)
                .with_selection_mode(ListSelectionMode::Single)
                .with_rows([
                    ListRow::new("notes", "Notes"),
                    ListRow::new("reports", "Reports"),
                    ListRow::new("archive", "Archive"),
                ])
        });
        cx.subscribe(&list, |this, _, event: &ListEvent, cx| {
            if let ListEvent::Confirm { value, .. } = event {
                this.opened = Some(value.clone());
                cx.notify();
            }
        })
        .detach();
        Self { list, opened: None }
    }
}

impl Render for Documents {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        List::new("documents", &self.list).accessibility_label("Documents")
    }
}
```

`ListRow::new(value, label)` takes the value the row is selected and
reported by, which is also its element id, and its label, which is also its
accessible name. Row values must be unique. Where two rows share a value
anyway, the selection is still a set of values, so selecting the value
selects it for both; which row the keyboard and the ends of a range use
for it is not specified.

## Events

`ListState` emits `ListEvent`:

| Event | When |
| --- | --- |
| `ListEvent::Confirm { value, activation, .. }` | A row was activated: clicked, Enter pressed on it, or Space pressed in a list with no selection |
| `ListEvent::SelectionChange(Vec<SharedString>)` | The user changed the selection. Values follow selection order, except that Select All puts them in row order as described below |
| `ListEvent::SecondaryPress(RowPress)` | The secondary mouse button was pressed on a row: the row's value, where the pointer was in window coordinates, and the modifier keys held. If the cursor moved, `CursorChange` is emitted first |
| `ListEvent::CursorChange(SharedString)` | The user moved the keyboard to the row of this value, with a key or by pressing on a row |

A `Confirm`'s `activation` is a `RowActivation`: its `source()` says
whether a click (`RowActivationSource::Pointer { click_count }`, so a
double-click can be told from a single one), Enter or Space activated the
row, and `modifiers()` which modifier keys were held. Enter and Space are
bound without modifiers, so a key's activation has none. A double-click
reports one `Confirm` for each click, the second with a `click_count` of 2.

A secondary press fires on the button's press, as `DataGrid`'s does, and
opens nothing itself: it is where an application opens a `ContextMenu` for
the row. It moves the cursor without changing the selection or its anchor.
`List::on_row_secondary_click` runs with the cursor already on the row,
before an enclosing `ContextMenu` builds its rows. Subscribers receive events
after dispatch. A row with disabled selection still reports `SecondaryPress`,
but skips the callback and leaves the cursor in place.

The state owns the selection and changes it when the user does.
`set_selected` changes it from the application without an event.

### Row context menus

`List::context_menu` gives the list its own context menu: right-click,
Control+click on macOS, Shift+F10 or the Menu key. It builds the menu of the
row the input is about, and anchors a keyboard-opened menu to that row.

```rust
use gpui_fluent_ui::{
    component::{List, ListState, MenuItem, MenuList},
    *,
};

fn documents(state: &Entity<ListState>) -> impl IntoElement {
    List::new("documents", state).context_menu(|row, _, _| {
        MenuList::new()
            .entry(MenuItem::new("open", format!("Open {}", row.label())))
            .entry(MenuItem::new("copy", "Copy name"))
    })
}
```

A row whose selection is disabled (`!row.is_selection_disabled()` is the
check), blank space and the space between rows open no row menu. The press or
the key then goes on to an enclosing `ContextMenu`, which can hold commands
for the whole collection. From the keyboard, the menu belongs to the cursor
row; if that row is disabled or gone, there is no row menu. A row removed
while its menu is open closes it.

`on_row_secondary_click` still reports a secondary press on an enabled row for
applications that draw their own menu; for a menu, use `context_menu`.

## Variants

| What | Where | Values |
| --- | --- | --- |
| Size | `small()`, `medium()`, `large()` (`Sizable`) | Small uses a 12px label on a 16px line and a 20px check box slot. Medium (default) and large use a 14px label on a 20px line and a 24px slot |
| Selection | `ListState::with_selection_mode(ListSelectionMode)`, `set_selection_mode` | `None` (default): rows are activated and never selected. `Single`: one row at a time; choosing the selected row keeps it. `Multiselect`: any number; choosing a row again clears it. `Extended`: any number, chosen as on a desktop (below), with no check boxes |
| Rows | `ListState::with_rows(impl IntoIterator<Item = ListRow>)`, `set_rows` | `set_rows` keeps the keyboard on the row of the same value; if that value is gone, on the row of the same number (or the last). It keeps the selection, reports nothing and does not scroll |
| Selected rows | `ListState::with_selected(impl IntoIterator<Item = impl Into<SharedString>>)`, `set_selected` | |
| Row selection locked | `ListRow::disabled_selection(bool)` | The row can still be reached and activated; its check box is drawn disabled |
| Fills | `List::with_appearance(ListAppearance)` | `Transparent` (default): no fill in any state, as Fluent's List. `Subtle`: a grey under the pointer, a darker one pressed, and the selected fill on a selected row, which keeps it under the pointer and pressed; each with its own text colour, which the label and what `content` draws take. In High Contrast, where those fills are the highlight colour, an empty check box on a row under the pointer or pressed is outlined in the row's text colour, and a row whose selection is disabled is never filled |
| Type ahead | `ListState::type_ahead(bool)`, `List::type_ahead(bool)`, `ListState::is_type_ahead()` | On by default. The element overrides the state's setting for that render only. Turning it off clears the pending prefix and lets letters and digits pass through |
| Secondary-press handler | `List::on_row_secondary_click(impl Fn(&RowPress, &mut Window, &mut App) + 'static)` | Runs during a right press on an enabled row, after the keyboard moves there and before an enclosing `ContextMenu` builds its rows. Rows whose selection is disabled are skipped |
| Row context menu | `List::context_menu(impl Fn(&ListRow, &mut Window, &mut App) -> MenuList + 'static)` | Hosts one `ContextMenu` for the list: right-click, Control+click on macOS, Shift+F10 and the Menu key. A row with disabled selection, blank space and the gap open no row menu and let the input reach an outer `ContextMenu`. A keyboard menu is the cursor row's, anchored to it |
| Check boxes | `List::selection_indicator(bool)` (on by default) | Off: rows of a list with a selection draw no check box. They are selected as before and say so to assistive technology; on screen the fill says so, and the list takes `Subtle`'s fills whatever its appearance. In High Contrast, where the selected fill is the hover fill's colour, a selected row also has a line along its start edge, and every row's content starts after the line's width, so the line never covers it. There a row whose selection is disabled never takes a fill, which its disabled colour would vanish into: it keeps the ordinary background, under the pointer too, and when selected has the line in the disabled colour. An `Extended` list never draws check boxes |
| Row content | `List::content(impl Fn(usize, &ListRow, &mut Window, &mut App) -> E + 'static)` | Draws something in place of the label, given the row's number and the row. Called only for rows that are laid out |
| Controls in rows | `List::composite(bool)` | Rows hold controls of their own: see the keyboard below |
| Virtualized | `List::virtualized(Pixels)` | Lays out only the rows in view, each this tall. The list then needs a height of its own |
| Scrollbar | `List::scrollbar_mode(ScrollbarMode)` | When a virtualized list's Fluent scrollbar shows: while scrolling (the default), on hover, or always, as `VirtualList`'s |
| Name | `List::accessibility_label(impl Into<SharedString>)` | |
| Tab order | `List::tab_index(isize)` (0 by default), `List::tab_stop(bool)` (on by default) | Off: Tab passes the list. The controls in a composite list's rows are then ordinary stops of the window, and Tab goes through them one by one, also from a list or grid beside it or around it. A composite list with a tab index keeps the controls of its rows with it: see "Limits of the tab order" |

An unsized list follows `change_control_size`. An explicit size also sets
the default for the row's context menu. Custom content keeps its own sizing,
and `virtualized(height)` always uses the supplied row height.

`size()`, `appearance()` and `has_selection_indicator()` return the settings passed
to the builders. An `Extended` list always uses subtle fills and omits
check boxes, even with the default settings.

The state also has `rows()`, `selection_mode()`, `selected()`,
`is_selected(&str)`, `is_type_ahead()`, `cursor()` (the row the keyboard is on), `set_cursor`
(moves the keyboard there and scrolls to it, without a `CursorChange`), `scroll_to(usize)` (scrolls a
virtualized list without moving the keyboard) and `focus(&mut Window, &mut
App)`. `ListState` is `Focusable`. `List` has the readers `is_composite()`,
`is_virtualized()` and `has_selection_indicator()`, and is `Styled`.

## Keyboard and accessibility

A list with no selection is `Role::List` of `Role::ListItem` rows, which say
nothing of selection. A list with a selection is `Role::ListBox` of
`Role::ListBoxOption` rows that say whether they are selected. A composite
list is `Role::Grid` of `Role::Row` rows, each holding a `Role::GridCell`.
The list is named by `accessibility_label`, and each row and cell by the
row's label.

While the list has focus, the row the keyboard is on is its active
descendant, drawn with a focus outline.

| Key | Does |
| --- | --- |
| Tab | Reaches the list on the row the keyboard was last on. The next Tab moves on to the next tab stop. In a composite list it first goes into the keyboard's row: to the row's first control, on along the controls of that row, and from the last of them to the first stop after the list. A row with no control is passed |
| Shift+Tab | From the list, moves back to the stop before it. From a control in a row of a composite list, goes back along the controls of that row, and from the first of them to the list. From what follows a composite list, lands on the list, on the keyboard's row, and never on a control in a row |
| Up, Down | Move between rows, stopping at the ends. They select nothing, except in an `Extended` list, where they select the row they go to, alone. At the end of the list they change nothing, there as everywhere, and scroll a virtualized list back to the row the keyboard is on if it is out of view |
| Home, End, Page Up, Page Down | Go to the first or last row; in a virtualized list the page keys move by as many rows as the list shows whole, as they are laid out on the device's pixels. In an `Extended` list they select the row they go to, alone |
| Shift with Up, Down, Home, End, Page Up or Page Down | In an `Extended` list, move and select every row from the anchor to the row they go to, and nothing else. In any other list the keys are the application's |
| Cmd on macOS, Ctrl elsewhere, with those keys | In an `Extended` list, move without changing the selection. In any other list the keys are the application's |
| Cmd+Shift on macOS, Ctrl+Shift elsewhere, with those keys | In an `Extended` list, move and add every row from the anchor to the row they go to, keeping what else is selected. In any other list the keys are the application's |
| A letter or a digit | Unless `type_ahead(false)`: goes to the next row whose label starts with it; typed within half a second of each other, letters go to the first row that starts with them all, and the same letter again goes on to the next row that starts with it. Space cannot be typed: it is the list's own key |
| Enter | Activates the row and, in a `Single` or `Multiselect` list, changes its selection. In an `Extended` list the selection is left as it is |
| Space, Cmd+Space on macOS or Ctrl+Space elsewhere | Select the current row in Single, toggle it in Multiselect or Extended, or activate it in a list with no selection |
| Shift+Space | In an `Extended` list, select the range from the anchor to the current row. In other modes, act like Space |
| Cmd+A on macOS, Ctrl+A elsewhere | In a `Multiselect` or `Extended` list, selects every row whose selection is enabled. The selection is then in row order, a row whose selection is disabled where it already was selected, followed by any selected value with no row. It emits one `SelectionChange` if the selection changes. In any other list the key is the application's |
| Right (Left in RTL) | In a composite list, moves into the row's first control. Stays on the list if the row has none |
| Left (Right in RTL), Escape | Return focus from a row control to the list under the conditions below. The cursor stays on the same row |

To use Cmd+Page Up and Cmd+Page Down (Ctrl on other platforms) for
switching tabs while an Extended list has focus, bind them to the
application's action in the `FluentList` key context after initializing
Fluent. A binding on the window alone gives the list first use of them.

A composite list is one stop of the window, as WinUI's `ListView` is. Tab
does not go through every row. From the list it goes into the keyboard's
row only, along that row's controls in the order they are drawn, and then
leaves the list. Shift+Tab from what follows the list comes back to the
list itself, on the keyboard's row, which a virtualized list scrolls into
view. A disabled control is no stop, and a row whose controls are all
disabled is passed as a row with none.

When the keyboard's row is not laid out, in a virtualized list scrolled
away from it, Tab from the list shows the row and stays on the list; the
next Tab goes in. The arrow that goes into a row does the same.

Focus that a press or the application puts on a control in a row makes
that row the keyboard's. If the row changes, the list reports one
`CursorChange`. Selection, scrolling and focus stay as they are. Tab and
Shift+Tab go on from that control. `set_cursor` still moves the keyboard
elsewhere afterwards, and is kept while focus stays where it is.

Tab out of a row stays within a modal `Dialog`, a `Drawer`, a trapping
`Popover` or an application's `focus_trap`. It goes to the next stop
inside the trap, round to the first when the list is the last, and stays
on the list when the trap holds nothing else. GPUI can visit other stops
during the search, but only the final focus path is reported on the next
draw. A nested composite list or `DataGrid` is one control of the outer
row. Tab follows the inner control's own rules and then continues along
the outer row.

With focus on a control inside a row, the list acts on plain Up, Down,
Home, End, Page Up, Page Down and the back arrow (Left in LTR, Right in
RTL) only when the focused control itself is a Fluent control that does not
use them (`Button` and its kinds, `Checkbox`, `Switch`, `Link`) — a
focusable child inside one of its content slots does not inherit that
behaviour. From a single-line `Input` or `SearchBox` in a row, plain Up
and Down come out to the list from any caret position — this is our rule,
rather than Fluent's caret-edge rule — while Shift+Up, Shift+Down, Home,
End, Page Up, Page Down, Left and Right stay in the field. This includes
Left at the start of the text and Right at the end. Outside a row,
Shift+Up and Shift+Down keep Base's `SelectUp` / `SelectDown` propagation.
A vertical move from a control returns focus to the list without changing
its selection in any mode. At the first or last row, a key that would move
past the end still returns focus to the list.

Controls and groups that use arrows, Home/End or page keys — including
`Slider` (at any value, including its limits and in RTL), `Textarea`,
`Editor`, `SpinButton`, `Dropdown`, `Select`, `Combobox`, `FontPicker`,
`TagPicker` (including its `secondary_action`), `DatePicker`, `Calendar`,
`Toolbar`, arrow-mode `Breadcrumb` (including its overflow button),
`TagGroup`, `TabList`, `CarouselNav`, `RadioGroup`, `Rating`,
`SwatchPicker`, `ColorPicker` (and its area and sliders), `Splitter`
handles, `FindBar`, `DocumentTabs`, `DataGrid`, `MenuBar`, `MenuList`,
`Toaster`, and non-Fluent controls — keep their keys. Popup surfaces
opened from a row (`Popover`, `TeachingPopover`, `InfoLabel`, `Menu`,
`ContextMenu`, picker popups, `CommandPalette`, non-modal `Dialog`, and
inline or overlay `Drawer`) also isolate their content from row movement
and from leaving the row on Escape, while the trigger keeps its row
behaviour and Escape closes the popup once. A closed `Dropdown`, `Select`
or button-mode `TagPicker` in a row opens on Up or Down and consumes the
key so the list does not also move. While a Fluent text host has marked
(composing) text, no collection key acts: movement, Tab and Shift+Tab stay
in the host, Enter does not open, pick or validate a picker, and Escape
unmarks the text once and is consumed without opening a closed picker or
changing an open picker's active option. Unhandled Escape from a control
in a row returns focus to the list; for example, in a dialog or a drawer
the first Escape from a row button returns to the list, and the next asks
the dialog or drawer to close. The list's own bindings for modified
navigation and Select All apply only while the list itself has focus.

In a composite row, the stops in a `DatePicker` calendar or a non-trapping
`Popover` or `TeachingPopover` follow the control that opened it. Tab from
the last stop goes to the next control in the row, or leaves the list if
there is none. Shift+Tab from the first stop returns to the opener. The
calendar stays open on the date field and closes when focus leaves the
picker. Both kinds of popover stay open until dismissed.

A popup that traps focus keeps Tab. A `Dropdown`, `Select`, `Combobox`,
`TagPicker` or `Menu` has no Tab stops in its popup. Tab and Shift+Tab
close it and move one stop forward or back from its trigger, even from
a submenu.

If an application builds its own arrow-navigated group inside a row (or
uses a GPUI Kit group without a key context, such as `base::Toolbar`) and
puts Fluent buttons or links inside it, handle and stop Base's movement
actions (`SelectUp`, `SelectDown`, `SelectLeft`, `SelectRight`,
`SelectFirst`, `SelectLast`, `SelectPageUp`, `SelectPageDown`) on the
group's wrapper element so the list never receives them.

Plain Up, Down, Home, End, Page Up and Page Down are bound to Base's
`SelectUp`, `SelectDown`, `SelectFirst`, `SelectLast`, `SelectPageUp` and
`SelectPageDown`. The list handles those actions when the list itself has
focus or when the focused row control passes the key to the list. The
same rule applies to actions dispatched from code while focus is inside
the list. With focus outside the list, an application can still dispatch
an action to the list's focus handle. An element that handles the action
before the list, around it or in a row, still takes it first.

Under a right-to-left layout direction, rows flow right-to-left (placing the
selection check box at the right edge with right-aligned text), and Left and
Right swap roles when entering or leaving a composite row. A virtualized
list places its scrollbar on the left edge.

What `content` draws takes the right alignment over. Left-to-right text that
is cut there, such as a file name, then shows only its end. Give text that may
not fit `.truncate()`, which keeps its beginning and ends it with an ellipsis.

A letter finds a row by its label, also where `content` draws something
else in the row. When the keyboard moves focus from outside a virtualized
list directly to the list itself, it scrolls to show the cursor row.
Returning from a row control with Shift+Tab leaves the scroll position
unchanged.

A focus trap inside a row, such as a dialog or a popover that traps focus
drawn in a row's content, keeps Tab and Shift+Tab inside it.

When the control that has focus goes with its row, scrolled out of a
virtualized list or taken away with `set_rows`, focus goes to the list.

### Limits of the tab order

With the list at index 0, a row control with a nonzero tab index sits
outside the list's place in the window's tab order. Tab from the list
can miss it entirely, especially when the list is the only stop in a
trap. A key coming from outside can land on it directly. Give the list
a nonzero `List::tab_index` to keep the controls together. Tab then
visits the keyboard row's controls in index order. If an indexed list
is in a row of another list, give the outer list a nonzero index too.

Lists and grids that share a tab index other than 0 are each one stop, in
the order they are drawn. A single stop of the application at that same
index comes before all of them wherever it is drawn: GPUI orders a stop
before a group of stops at its index.

A call to `Window::focus_next` or `Window::focus_prev` follows the
window's raw order. It can visit row controls that Tab skips. On
reaching the list's end stops, focus moves on past the list going
forward. Going backward, focus returns to the list. If code reaches an
end stop during a draw after the list has been built, assistive
technology can hear the window for one frame before hearing the
destination. In an inactive window the handoff can wait until the next
draw or activation.

A Tab binding without a key context takes precedence over the list's
binding. If its handler calls `Window::focus_next`, it follows that raw
order. The list's own binding takes precedence over bindings on an
ancestor while focus is inside the list.

In a dock panel a key into or out of the list is announced as it is
anywhere else, and stays announced: `Dock` does not cache a panel while
assistive technology is reading the window. A view the application caches
itself (`AnyView::cached`) is another matter. GPUI 0.3.0 leaves a cached
view out of the accessibility tree on every frame that replays it, the
list in it included, so only the frame after a key names the row. Check
`window.is_a11y_active()` as such a view is drawn, and draw it uncached
when it is true.

Tab can delay a focus announcement when all four conditions hold.

- Assistive technology is active.
- Focus is on a control in a row.
- That control binds Tab itself and calls `Window::focus_next`.
- The application caches the view containing the list and builds the
  destination before that view.

A screen reader may announce the window for one frame and the destination
on the next frame.

A cached view need not observe the `ListState` to show a key. The list
tells the view that drew it whenever its state changes, by a key, a press
or a call from the application, and GPUI draws that view again; it does so
for each view and each window the state is drawn in. Nothing runs while
the state does not change. A view's own state is still the application's
to observe.

With `tab_stop(false)` the list is no stop and none of this applies: the
controls in its rows are stops of the window, and Tab goes through them one
by one. That holds beside and inside another list or grid. One before it
leaves to the first control in its rows, and Shift+Tab from that control
comes back; one after it leaves backwards to the last. In a row of a
composite list they are controls of that row, each one, in the order they
are drawn. The arrow that goes into a row, Escape and the back arrow still
work, and focus still comes back to the list when the control that had it
goes with its row.

A text field of the application's own in a row, one that is not a Fluent
text host, is not asked whether it has marked (composing) text: GPUI gives
no way to ask. Tab moves focus out of it as out of any control, and GPUI
does not end the composition for that. A Fluent text host keeps the key
itself while it has marked text.

### Limits

Rendering the same `ListState` twice in one window hands the focus mapping
to the second mount. A movement key that is already being dispatched when
an ancestor's capture handler moves focus away is not cancelled by that
focus change.

### Extended selection

`ListSelectionMode::Extended` selects as WinUI's `ListView` does in its
`Extended` mode. A click, an arrow key, Home, End, a page key or a typed
letter selects the row it goes to and nothing else. With the secondary
modifier (Cmd on macOS, Ctrl elsewhere), a click adds its row to the
selection or takes it away, and a key moves without selecting.
Space adds the keyboard's row or takes it away; with the secondary
modifier it does the same, and with Shift it selects the range from the
anchor to the keyboard's row. The row last clicked,
toggled or selected alone is the anchor: Shift with a click or with a key
that moves selects every row from the anchor to that row, and nothing
else, and keeps the anchor; Shift with the secondary modifier and a key
or click adds those rows and keeps the rest. The anchor is kept by value, so it
stays on its row when the rows are replaced. An arrow at the end of the
list does nothing, as WinUI's does, and leaves the selection as it is;
Home and End always select the row they go to.

When the cursor is on a row whose selection is disabled, Space, Shift+Space
and Cmd+Space (Ctrl+Space outside macOS) leave the selection and anchor
alone. A disabled row also keeps its selection when a range crosses it.
A click or a key whose rows (its row, or the range from the anchor
to it) hold no row whose selection is enabled moves the keyboard and leaves
the selection and the anchor as they are: a Shift-click on such a row
clears nothing. A click still activates its row, as in every list.

For a Shift-click, the list remembers the cursor row at the press by
value. If that row is gone at release, the click still activates its
target and leaves the selection unchanged. Otherwise the range starts
at the anchor, or at that remembered row if there is no anchor. A click
without Shift needs no starting row. It selects the target or, with the
secondary modifier, toggles it.

The first Extended selection that needs to look up row values indexes the
rows. Subsequent moves reuse that index until the rows change. The work
also depends on the size of the selection and the range being selected.

A click moves the keyboard to the row and activates it. Its `Confirm` event
comes before the `SelectionChange` it causes. Outside `Extended`
mode it has the same effect on selection as Enter. A click on the check
box does what Space does. Inside a composite row Enter and Space
are the control's. A click on a row does not reach a clickable element the
list is inside.

## High Contrast on rows

On a highlighted row, keyboard focus moves inside the row or cell and uses
the same foreground as the selection marks. Child controls and custom
content can use [the row's current foreground](../high-contrast-rows.md).

## Differences from Fluent UI React

Fluent's `selectedItems`, `defaultSelectedItems` and `onSelectionChange` are
the state's selection and `ListEvent::SelectionChange`; `onAction` is
`ListEvent::Confirm`. `navigationMode="composite"` is `composite(true)`.

In Fluent's composite list Tab from a list item leaves the list, and a
control in an item is reached with Right. Here Tab from the list also goes
into the keyboard's row and along its controls before it leaves, as
WinUI's `ListView` does, so that a control an editor's arrows cannot be
left from is still reached and left with Tab.
