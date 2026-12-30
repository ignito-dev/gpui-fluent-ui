# Menu

A menu is a list of commands on a surface that opens from a trigger, with
submenus opening from its items. Use it for the actions on a page or an item
that do not fit in a toolbar, and as a context menu at the pointer. The same
list can be drawn in place, with no trigger, inside a panel or a surface of
your own: see [Drawn in place](#drawn-in-place). For one value picked from a
list, a form field, use a `Dropdown`; for content other than commands, a
`Popover`.

![The menu page's triggers, for menus with shortcuts, icons, check marks and a submenu, and lists drawn in place](images/menu.png)

## Usage

The menu keeps whether it is open. The application keeps the values its
checkbox, radio and switch items show: an item reports the value it would
take and is given it back.

```rust
use gpui_fluent_ui::{
    component::{Button, Icon, IconName, Menu, MenuItem, MenuList},
    *,
};

struct Document {
    wrap: bool,
    copies: usize,
}

impl Render for Document {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Menu::new("document-menu")
            .trigger(Button::new("document-menu-button").label("Edit"))
            .has_icons(true)
            .item(
                MenuItem::new("copy", "Copy")
                    .icon(Icon::new(IconName::Copy))
                    .shortcut("Ctrl+C")
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.copies += 1;
                        cx.notify();
                    })),
            )
            .item(MenuItem::new("paste", "Paste").icon(Icon::new(IconName::ClipboardPaste)))
            .divider()
            .item(
                MenuItem::new("wrap", "Wrap lines")
                    .checkbox(self.wrap)
                    .on_change(cx.listener(|this, wrap: &bool, _, cx| {
                        this.wrap = *wrap;
                        cx.notify();
                    })),
            )
            .item(
                MenuItem::new("share", "Share").submenu(
                    MenuList::new()
                        .entry(MenuItem::new("share/mail", "Mail"))
                        .entry(MenuItem::new("share/link", "Copy link")),
                ),
            )
    }
}
```

An item's id is its own among every item of the menu, submenus included:
two submenus that each hold an "Open" item need two ids, such as
`"file/open"` and `"recent/open"`.

## Variants

On `Menu`:

| What | Builder | Values |
| --- | --- | --- |
| Trigger | `trigger(impl MenuTrigger)` | What the menu opens from: a `Button`, or any element that takes a click. The click that opens or closes the menu ends at the trigger. A trigger with a pixel/rem `min_w` or `max_w`, `max_w_full()`, or `overflow_hidden()` shrinks in a row or column as it does on its own, so a long button label ends in an ellipsis |
| Trigger with a tooltip | `trigger_with_tooltip(trigger, Tooltip)` | For an icon-only trigger: the tooltip names or describes it, and is not shown while the menu is open |
| Alignment | `with_align(MenuAlign)` | `Start` (default): the menu's leading edge is in line with its trigger's. `End`: the trailing edges are in line, for a trigger at the end of a field or a toolbar. The edges follow the layout direction |
| At a point | `at(Point<Pixels>)` | Opens the menu with its top leading corner at a place in the window: a context menu. With no room below, the menu opens upwards from that place. A menu with no trigger takes no room in the layout; one with a trigger keeps it. `with_align(MenuAlign::End)` puts the trailing corner there |
| Rows | `item(MenuItem)`, `entry(impl Into<MenuEntry>)`, `entries(..)`, `divider()`, `header(text)`, or `list(MenuList)` in place of them all | |
| Columns | `has_icons(bool)`, `has_checkmarks(bool)` | Keep the icon or check mark column for every item, so the text of each item lines up |
| Open, controlled | `open(bool)` | The application owns whether it is open |
| Open, uncontrolled | `default_open(bool)` | Whether the menu starts open, keeping its own state |
| Open change | `on_open_change(impl Fn(&bool, &mut Window, &mut App) + 'static)` | Called when the menu asks to open or to close |
| Size | `small()`, `medium()`, `large()`, or `with_size(FluentSize)` (`Sizable`) | `Small`: 24px items, `caption_1` (12/16) labels, 16px icons and chevrons, 32×16 switch track. `Medium` (default) and `Large`: 32px items, `body_1` (14/20) labels, 20px icons and chevrons. See [Sizes](#sizes) |

On `MenuItem::new(id, label)`:

| What | Builder | Values |
| --- | --- | --- |
| Icon | `icon(impl Into<Icon>)` | Before the text |
| Icon under the pointer | `hover_icon(impl Into<Icon>)` | Shown instead of the icon while the pointer is on the item or its submenu is open, in the brand colour: usually the filled variant (`IconName::CutFilled` for `IconName::Cut`). Fluent's own examples pass every item's icon as such a pair. A disabled item keeps its icon |
| Secondary text | `secondary_text(impl Into<SharedString>)` | Quiet text at the trailing edge, before any shortcut: a value, a size. See [Secondary text](#secondary-text) |
| Shortcut | `shortcut(impl Into<SharedString>)` | Shown at the trailing edge. It binds no key. GPUI 0.3.0 does not pass it to screen readers |
| Access key | `access_key(impl Into<AccessKey>)` | Pressing the key while the menu is open activates the item. It is underlined when the keyboard opened the menu, except on macOS. See [Access keys](README.md#access-keys) |
| Sub text | `sub_text(impl Into<SharedString>)` | A smaller line under the text. Assistive technology has it as the item's description |
| Name | `accessibility_label(impl Into<SharedString>)` | What assistive technology reads in place of the text and the secondary text |
| Disabled | `disabled(bool)` | Keeps its place in the keyboard order, is announced as disabled, and does nothing |
| Checkable | `checkbox(bool)`, `radio(bool)`, `switch(bool)` | A check mark, or a switch's track at the trailing edge, while checked |
| Link | `link(impl Into<SharedString>)` | Activating it opens the address |
| Submenu | `submenu(MenuList)`, `default_open(bool)` | A chevron, and a submenu that opens beside the item, or on its other side where there is no room |
| Activate | `on_click(impl Fn(&ClickEvent, &mut Window, &mut App) + 'static)` | A click, Enter or Space |
| Change | `on_change(impl Fn(&bool, &mut Window, &mut App) + 'static)` | For a checkable item: the value it would take, the opposite for a checkbox or switch and `true` for a radio |
| Stay open | `persist_on_click(bool)` | By default a checkable item keeps the menu open and any other closes it |

The other rows: `MenuSplitItem::new(id, main, trigger)`, an item in two
halves, a command and a narrow chevron that opens a submenu, named by the
trigger item's label; `MenuDivider::new()`; `MenuGroupHeader::new(text)`,
which the keyboard passes over; and `MenuGroup::new(id)` with `header` and
`entry`, rows that touch and are announced as a group named by the header.
`MenuList::new()` builds the rows of a submenu with the same builders as the
menu. The readers `is_disabled()`, `is_checked()` (`None` for an item that
is not checkable), `has_submenu()`, and `len()` and `is_empty()` on a list
or a group, give back what was built.

The split item reference follows Fluent's SplitMenuItem story, with the
submenu owning the split group and its popover.

The surface opens under its trigger with their leading edges in line, or
their trailing edges with `with_align(MenuAlign::End)`. Where there is no room
under the trigger and there is above it, the menu opens upwards. Where there is
room on neither side it takes the roomier one and is kept inside the window.
A menu that opens above its trigger, as a status bar's does, turns downwards in
the same way.

It fades and slides 10px into place, away from its trigger. Submenus slide away
from the opening item, including when a window edge forces them to open on the
opposite side.
If a controlled menu stays open behind a modal dialog, it and its open
submenus return in place when the dialog closes. Opening a new submenu or
reopening a closed one plays its usual animation. Under reduced motion,
menus and submenus appear in place.

Each popup, including each submenu, fits the available window height. A
popup that overflows reserves space at the trailing edge for the scrollbar
so it stays clear of shortcuts and submenu chevrons. By default the bar
appears while scrolling. Use the wheel, drag the thumb or navigate with
the keyboard to bring rows into view. Scrolling a parent menu closes its
submenu and cancels any pending hover delay. Moving rows under a stationary
pointer leaves focus where it was.

A long menu shows a down arrow at the start, both arrows in the middle
and an up arrow at the end. Rest the pointer on an arrow to scroll one
command at a time. Click or tap to move a page with one row of overlap.
In a very low window the arrows shrink or disappear to leave room for a
row. They take no focus and add no items to the menu.

## Secondary text

An item can show a value after its text, in the type and colour of a shortcut:

```rust
use gpui_fluent_ui::{
    component::{MenuItem, MenuList},
    *,
};

fn variables() -> MenuList {
    MenuList::new()
        .entry(MenuItem::new("name", "File name").secondary_text("notes.txt"))
        .entry(MenuItem::new("line", "Current line").secondary_text("12").shortcut("F2"))
}
```

It stays on one line. Where a row has no room for everything, the secondary
text ends in an ellipsis first. It keeps a third of the row inside its padding,
or all of itself if that is less; only then does the item's text wrap. A
shortcut is never cut.

A screen reader reads both, as "File name, notes.txt". Typing to reach an item
goes by the item's text alone.

## Sizes

`Menu` and `MenuList` implement `Sizable` with reader `size() -> Option<FluentSize>`.
With `Styled` in scope, use `MenuList::size(&list)` to read the tier because
`list.size(...)` sets the element dimensions. `Menu` has no `Styled` implementation.
Each menu surface resolves its size from its own explicit `MenuList` size first,
then its own `Menu` size or the size its desktop-chrome owner passes (`MenuBar`,
`ContextMenu`, `DocumentTabs`, `StatusBar`), and finally the application-wide tier
set with `change_control_size` (defaulting to `Medium` until set); an explicit size
propagates to unsized nested submenus while an explicitly sized child list or submenu
wins over its parent, and internally built overflow menus (`Breadcrumb`, `TabList`,
`TagGroup`, `Nav`) follow the application-wide tier rather than their owner's scale.
A supplied trigger stays independent of its `Menu`'s size.

- **`Medium`** (default): 32px minimum item and group-header height, `body_1`
  (14/20) text, `spacingHorizontalSNudge` (6px) vertical item padding, 20px icons
  and submenu chevrons, 16px check mark column with a 2px top offset
  (`spacingHorizontalXXS`), 40×20 switch track (18px thumb), 20px split separator,
  and `spacingHorizontalXS` (4px) above and below each divider
  (`reference/measurements/menu.md`).
- **`Small`**: 24px minimum item and group-header height (`FluentSize::Small.control_height()`,
  matching `Tree::small()` and the 24px tree rows in WinUI [`Compact.xaml`](https://github.com/microsoft/microsoft-ui-xaml/blob/fb90d0f27af15b34baad229ce683f9209927afee/controls/dev/dll/DensityStyles/Compact.xaml#L13)),
  `caption_1` (12/16) text, `spacingVerticalXS` (4px) vertical item padding
  (`4 + 16 + 4 = 24px`), 16px icons and submenu chevrons (matching `Tag::small()`),
  16px check mark column aligned flush (`0px` top offset), 32×16 switch track with
  14px thumb (matching `Switch::small()`), 16px split separator, and
  `spacingVerticalXXS` (2px) divider vertical margin. Surface padding stays
  `spacingHorizontalXS` (4px) on all sides so the `-2px` outer keyboard
  focus ring is never clipped.
- **`Large`**: resolves to `Medium` (neither Fluent UI React v9 nor WinUI defines
  a larger menu tier).

At both sizes, ungrouped rows are separated by Fluent's 2px gap (`spacingHorizontalXXS`),
which belongs to no row. The exception is a small menu in a compact application,
one that called `change_control_size(FluentSize::Small, cx)`: its rows touch.
That holds for every menu, whatever opens it, and for the menus the library
makes, such as the all-tabs menu of `DocumentTabs` and the overflow menu of
`TabList`. Open menus follow when the density changes.

`MenuList::with_row_gap(Pixels)` sets the gap in any application, and
`row_gap() -> Option<Pixels>` reads it back. With zero the rows touch, so a
small menu has a row every 24px and a medium one every 32px, and no strip
between two rows misses the pointer:

```rust
use gpui_fluent_ui::{
    component::{MenuItem, MenuList, Sizable as _},
    *,
};

fn dense_list() -> MenuList {
    MenuList::new()
        .small()
        .with_row_gap(px(0.))
        .entry(MenuItem::new("undo", "Undo"))
        .entry(MenuItem::new("redo", "Redo"))
}
```

- Submenus have the same gap unless they set their own. A negative gap counts as
  zero.
- Where no gap is set, each menu and submenu has the default of its own size. In
  a compact application a medium submenu of a small menu keeps the 2px.
- The gap is between the entries of a list. A divider keeps its own margin, so
  with no gap a small one has 2px above and below it instead of 4px. The rows of
  a `MenuGroup` touch at any gap.
- The focus ring is drawn over the rows it touches.
- The lists of `Dropdown`, `Combobox`, `Select`, `AutoSuggestBox`, `TagPicker`
  and `FontPicker` follow the same rule in a compact application (without a
  `with_row_gap` setter). `CommandPalette` has its own list with no gap between
  rows.

## Width

A surface is 138px to 300px wide, and text that needs more room wraps. Where
long commands should stay on one line, as they often need to in translation,
raise the maximum on the list:

```rust
use gpui_fluent_ui::{
    component::{Button, Menu, MenuItem, MenuList},
    *,
};

fn compare_menu() -> Menu {
    Menu::new("compare-menu")
        .trigger(Button::new("compare").label("Compare"))
        .list(
            MenuList::new()
                .with_max_width(px(480.))
                .entry(MenuItem::new(
                    "compare/saved",
                    "Compare the selection with the last saved version",
                ))
                .entry(MenuItem::new("compare/file", "Compare with a file")),
        )
}
```

`MenuList::with_max_width(Pixels)` works wherever a list is given: `Menu`,
`MenuBarMenu`, `ContextMenu`, and the menus of tabs, rows and dock panels.
`max_width() -> Option<Pixels>` reads it back.

- It is a maximum. A menu with short items stays narrow, and longer text wraps.
  A maximum below 138px, or a window narrower than that, also lowers Fluent's
  138px minimum.
- In a narrow window the menu narrows to stay 8px inside the edges.
- Submenus have the same maximum unless they set their own.
- On a list [drawn in place](#drawn-in-place) it is the maximum width of the
  rows, which is 290px by default.

`Menu::list` replaces the rows the menu had, so call it before `item` and
`entry`.

## Drawn in place

A `MenuList` is an element too, Fluent's `MenuList` used by itself: the rows
drawn where it is put, with no trigger and no surface. Give it an id, which
it keeps its focus and its open submenus under, and a name.

```rust
use gpui_fluent_ui::{
    component::{MenuItem, MenuList},
    *,
};

struct Canvas {
    arranged: usize,
}

impl Render for Canvas {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().child(
            MenuList::new()
                .with_id("arrange")
                .accessibility_label("Arrange")
                .entry(MenuItem::new("front", "Bring to front").on_click(cx.listener(
                    |this, _: &ClickEvent, _, cx| {
                        this.arranged += 1;
                        cx.notify();
                    },
                )))
                .entry(MenuItem::new("back", "Send to back"))
                .entry(
                    MenuItem::new("align", "Align").submenu(
                        MenuList::new()
                            .entry(MenuItem::new("align/left", "Left"))
                            .entry(MenuItem::new("align/right", "Right")),
                    ),
                ),
        )
    }
}
```

| What | Builder | Values |
| --- | --- | --- |
| Id | `with_id(impl Into<ElementId>)` | What the list keeps its state under. A list given to a menu needs none |
| Name | `accessibility_label(impl Into<SharedString>)` | What assistive technology reads for the list |
| Tab order | `tab_index(isize)`, `tab_stop(bool)` | Where the list comes in the tab order, and whether Tab stops at it (it does by default) |
| Style | `Styled` | A width, a margin: the list's own box |

The rows, the columns and the items are the menu's. The box Fluent's
stories put a list in (a background, a shadow, 4px above and below) is the
caller's, and so is any surface around it. The list is one tab stop, which
comes back to the item that last had focus; the arrows, Home, End, typing,
Right and Left work as they do in a menu. With no submenu open, the list
leaves Escape and Tab to its surroundings. Escape or Left (Right in RTL)
closes the deepest open submenu, even when the pointer opened it and focus
is still on its parent item. Tab or a press outside also closes a submenu.
The same outside-press rule applies as for a menu. Primary and middle
presses outside are consumed along with their paired release unless they
land inside another open menu or picker surface or, for a primary press,
on window chrome such as a `TitleBar` drag region, caption controls or window
resize edges. Right-clicks (including Control+click on macOS) and other
buttons such as Back or Forward pass through. Presses on the list itself
close the submenu without being consumed so another row can still be
activated. Deactivating the window or opening a modal dialog above its
layer closes the submenu. Activating an item closes any submenu and leaves
the list where it is.

## Keyboard and accessibility

When a menu with a trigger starts open (`default_open(true)` or controlled
`open(true)`), the previously focused control keeps focus while the trigger
is measured. The first item takes focus when the surface appears. Closing
the menu with Escape returns focus to the previous control if it is still
available.

The surface is `Role::Menu`, and so is a submenu's and a list drawn in
place, which is named by its `accessibility_label`. An item is
`Role::MenuItem`, a checkbox or switch item `Role::MenuItemCheckBox` and a
radio item `Role::MenuItemRadio`, named by its text and its secondary text, or
by its `accessibility_label`, and saying whether it is checked. Its sub text is
its description. An item with a submenu says whether it is expanded; a disabled one
says so. The trigger says whether the menu is open. A group is
`Role::Group`, named by its header.

| Key | Does |
| --- | --- |
| Enter, Space, Down | On the trigger, open the menu on its first item |
| Up, Down | Move between items, round the ends, passing over headers and dividers |
| Home, End | Go to the first and the last item |
| A character | Activates the item with that access key; where several share it, focus moves between them; with none, focus goes to the next item that starts with it |
| Right, Left | Open an item's submenu on its first item; close the deepest open submenu (reversed under `LayoutDirection::Rtl`: Left opens and Right closes) |
| Enter, Space | Activate the focused item; on an item with a submenu, open it |
| Escape | Closes the deepest open level (including a hover-opened submenu while focus stays on its parent item) and keeps focus on what opened it |
| Tab | Closes the menu and moves on from the trigger |

Under `LayoutDirection::Rtl`, menu rows, group headers, split items, and switch
indicators lay out right to left. Submenu chevrons point left. Submenus
prefer the left and can open on the right if space is tight. Left opens
a submenu and Right closes it. `Menu::at` puts the surface's right corner at
the point so it grows leftward. `MenuAlign::Start` is the right edge and
`MenuAlign::End` the left one.

Moving the pointer to an item gives it focus and opens its
submenu once it has rested there for the theme's gentle duration. A primary or
middle press outside closes the menu and is consumed along with its paired
release so nothing underneath receives the click, pressed state, release action
or focus change, unless it lands inside another open menu or picker surface
(running ahead of application and control capture handlers requires Fluent's
window root) or, for a primary press, on window chrome. A touch-and-hold
outside closes the menu and does not reach the
control underneath, while touch scrolling outside still scrolls without closing
it. Window chrome (a `TitleBar` drag region, caption controls and window resize
edges) is not app content: a primary press on it closes open popups and passes
through, while ordinary controls placed inside a title bar stay consumed. A
right-click (on macOS a Control+click arrives as a right-click) or another
button such as Back or Forward closes it and passes through so a context menu
or navigation can act in the same press. Deactivating the window closes it
without consuming input in another window, and opening a modal dialog above its
layer dismisses it (a controlled menu receives one close request). On the
menu's own trigger, a primary
press closes it once and leaves it closed, while any other button closes it and
passes through without being consumed. An inert trigger (`disabled`,
`disabled_focusable` or `loading`) is not exempt as a toggle: a press on it
closes the menu and passes through, and `Down` does not open it.

## High Contrast on rows

On a highlighted item, secondary text, shortcuts, split separators and
switch outlines use the same contrasting foreground as the label.

## Differences from Fluent UI React

Fluent's `MenuTrigger`, `MenuPopover` and `MenuList` are builders on one
`Menu`: `trigger`, and the rows given to the menu or a `MenuList`. A
submenu is a `MenuList` given to its item rather than a nested `Menu`.
`MenuItemCheckbox`, `MenuItemRadio`, `MenuItemSwitch` and `MenuItemLink` are
`MenuItem` with `checkbox`, `radio`, `switch` or `link`, and the checked
values are the application's: `checkedValues` and `onCheckedValueChange` are
each item's own value and `on_change`. Fluent's `openOnContext` is `at`. Of its
`positioning`, `below-start` is the default and `below-end` is
`with_align(MenuAlign::End)`.
A `MenuList` drawn by itself is Fluent's `MenuList` outside a `Menu`; its
`hasIcons` and `hasCheckmarks` are the same builders.
