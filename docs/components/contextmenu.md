# ContextMenu

A context menu: the commands that apply to one element, opened from that
element. A right-click on it opens Fluent's [Menu](menu.md) at the pointer (on
macOS a Control+click arrives as a right-click); Shift+F10 or the Menu key
opens it under the element while focus is on it. Use it for the
commands of a file in a list, a tab, a selection, a row: things a user
reaches for with the pointer already there. Every command in a context
menu should also be reachable some other way (a menu bar, a toolbar, a
shortcut), since nothing on screen says the menu is there.

![A folder of files, each file with a context menu and the folder with one of its own](images/contextmenu.png)

The picture is the gallery's folder at rest: a right press on a file opens
the file's menu at the pointer, Shift+F10 on the focused file opens it under
the file, and a right press beside the files opens the folder's. The open
menus are in the approved pictures of the `contextmenu` cases.

## Parts and tokens

Fluent UI React has no context menu: a context menu there is its `Menu`
with `positioning={{ target }}` at the pointer. The surface, items,
dividers and keys here are this library's [Menu](menu.md), drawn by
`Menu::at`, unchanged, so they are checked against the Fluent reference by
Menu's own cases. What is new is where it opens, after WinUI's
`ContextFlyout`. Every number below is asserted by
`crates/fluent-components/tests/contextmenu.rs`.

| part | state | token | px |
| --- | --- | --- | --- |
| surface fill | | Menu's: `colorNeutralBackground1` | |
| surface stroke | | Menu's: `strokeWidthThin`, `colorTransparentStroke` (visible in high contrast) | 1 |
| surface corners | | Menu's: `borderRadiusMedium` | 4 |
| surface padding | | Menu's: `spacingHorizontalXS`, `spacingVerticalXS` | 4 |
| surface shadow | | Menu's: `shadow16` | |
| surface width | | Menu's (Fluent has no token) | 138 to 300, or up to the list's `with_max_width` (lowering the 138 minimum when smaller) |
| item height | | Menu's (Fluent has no token) | at least 32 |
| gap between items | | Menu's: `spacingHorizontalXXS`, or none in a small menu of a compact application | 2; 0 |
| item | rest, hover, pressed, focus, disabled | Menu's item | |
| surface corner, opened by the pointer | | the top-start corner is the press point, or the bottom-start one with no room below | 0 from the press |
| surface corner, opened by the keyboard | | the top-start corner is the target's bottom-start corner, or the bottom-start one with no room below | 0 from the corner |
| room kept from the window's edge | | Menu's (Fluent has no token; the value of `spacingHorizontalS`) | 8 |
| target | | drawn as given; the context menu adds no colour, size or spacing to it | 0 |

The context menu's box, which holds the target, is observed under the
context menu's own id; the menu's parts are `menu::part::SURFACE`,
`menu::part::LIST` and the rest of [Menu](menu.md)'s.

## Usage

```rust
use gpui_fluent_ui::{
    component::{Button, ContextMenu, MenuItem, MenuList},
    *,
};

struct Files;

impl Render for Files {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        ContextMenu::new("roadmap-menu")
            .target(Button::new("roadmap").label("Team roadmap.pdf"))
            .list(
                MenuList::new()
                    .entry(MenuItem::new("open", "Open"))
                    .entry(MenuItem::new("rename", "Rename").shortcut("F2"))
                    .divider()
                    .entry(MenuItem::new("delete", "Delete")),
            )
            .on_open_change(|open, _, _| println!("menu open: {open}"))
    }
}
```

`gpui_fluent_ui::init` binds the keys; nothing else is needed for Shift+F10
and the Menu key to reach the target.

## Variants

| What | Builder | Values |
| --- | --- | --- |
| The element it belongs to | `target(impl IntoElement)` | Drawn as given. Make it focusable, or put something focusable in it, for the keys to reach it |
| Rows | `list(MenuList)` | As `Menu::list` takes them: items, dividers, headers, groups, submenus, check marks |
| Rows built when wanted | `list_with(Fn(&mut Window, &mut App) -> MenuList)` | Built when a press or the key asks for the menu and on each frame it is open, not on every frame of a closed one: for a row of a long list |
| Turned off | `disabled(bool)` | Presses and keys pass on to whatever is around the target |
| Told when it opens and closes | `on_open_change(Fn(&bool, &mut Window, &mut App))` | `true` on opening, `false` on closing |
| Size | `small()`, `medium()`, `large()`, or `with_size(FluentSize)` (`Sizable`) | Passed to the `Menu` it opens; see [Sizes](#sizes) |
| Its box's style | `Styled` | The target is drawn in a flex row as large as the target; give it `flex_1`, `w_full` and so on where the target would grow |

Readers include `is_disabled()` and `ContextMenu::size(&menu) -> Option<FluentSize>`.
Use the qualified form when `Styled` is in scope.

## Sizes

`ContextMenu` implements `Sizable`. An explicitly sized [`MenuList`](menu.md#sizes)
keeps its size. Otherwise the menu uses the `ContextMenu` size, falling back
to the application-wide tier set with `change_control_size` (default `Medium`).
`Small` uses 24px items, `caption_1` labels and 16px icons. `Large` resolves
to `Medium`.

Free items:

| Item | What |
| --- | --- |
| `ShowContextMenu` | The action Shift+F10 and the Menu key are bound to, with no key context |
| `keyboard_position(Bounds<Pixels>) -> Point<Pixels>` | Returns the bottom-left corner in both directions. Use `bounds.bottom_right()` for RTL |

## Behaviour

**The pointer.** A right-click on the target opens the menu with its
top-leading corner at the press (top-left in LTR, top-right under
`LayoutDirection::Rtl` so the menu grows leftward), moved only as far as keeps
it 8px inside the window (on macOS a Control+click arrives as a right-click). The target takes
focus from the press first, if it is focusable, as Windows selects what is
right-clicked. A primary or middle press outside closes the menu and is
consumed along with its paired release so nothing underneath receives the
click, pressed state, release action or focus change, unless it lands inside
another open menu or picker surface (running ahead of application and control
capture handlers requires Fluent's window root) or, for a primary press, on
window chrome, which takes the press as
[Menu](menu.md#keyboard-and-accessibility) describes. A right-click (on macOS
a Control+click arrives as a right-click) or another button such as Back or
Forward closes it and passes through so it can reopen at the new point on the
same target, open another context menu or navigate in the same press.
Deactivating the window closes it without consuming input in another window,
and opening a modal dialog above its layer dismisses it.

**The keyboard.** While focus is on the target or anywhere inside it,
Shift+F10 or the Menu key opens the menu at the target's bottom-start corner
(`keyboard_position` in LTR; `bounds.bottom_right()` under
`LayoutDirection::Rtl`). Inside the open menu they do nothing. A menu opened
this way underlines its [access keys](README.md#access-keys), except on macOS.
Escape or Left (Right in RTL) closes the deepest open submenu and focuses
the item that opened it, even when the pointer opened it by hovering.
With no submenu open, Escape closes the context menu.

**Focus.** An opened menu focuses its first item, as Menu does. When it
closes (Escape, a press outside it, an item chosen, Tab) focus goes back to
what had it when the menu opened, at once: Tab then moves on from the
target, and a consumed primary or middle press outside does not move focus to
whatever lay under the pointer.

**Nesting.** The innermost context menu under the pointer, or around the
focus, answers; the press or the key goes no further. A context menu that
is disabled, or whose rows are empty, lets it pass to the one around it.
So a secondary press on a target in a title bar opens the target's menu,
and the title bar never shows the window's own menu.

**A component with rows of its own.** A tree, a grid or a strip of tabs
whose rows are drawn by the component either wraps each row in a
`ContextMenu`, or handles `ShowContextMenu` itself for its focused row and
opens that row's menu with `Menu::at`. Pass `keyboard_position(row_bounds)`
in LTR and `row_bounds.bottom_right()` in RTL.

## Accessibility

The target keeps its own role and name; the context menu adds no node of
its own. The open menu is a menu, and each item a menu item, checkbox menu
item or radio menu item, as [Menu](menu.md)'s are. GPUI has no way to say
an element has a context menu (`aria-haspopup` is for a button that opens
one), so a screen reader learns of it as users learn of any context menu:
Shift+F10 or the Menu key on the focused element.

## Design decisions

- **The menu is Menu's, unchanged.** Windows 11's own context menus have
  8px corners; Fluent's Menu has 4px (`borderRadiusMedium`), and a context
  menu here is Fluent's Menu.
- **A menu with no room below opens upwards.** Its bottom corner is then at
  the press point, as in Windows and macOS. Where there is no room above
  either, it takes the roomier side and is kept inside the window. Sideways it
  is pushed in, not turned: near the trailing edge it is moved only as far as
  keeps it inside the window.
- **With no room below, the keyboard's menu covers its target.** It opens
  upwards from the target's bottom-start corner, because `Menu::at` is given a
  place and not the target's bounds.
- **The keyboard opens it under the element, not at the caret.** WinUI
  opens a text box's context menu at the caret; this component does not
  know where a caret is. An editor that wants that handles
  `ShowContextMenu` itself and opens `Menu::at` there.
- **The keyboard's corner follows the layout direction.** `Menu::at` puts
  the surface's left corner at the point in LTR and its right corner under
  `LayoutDirection::Rtl`, so a context menu grows leftward from the pointer
  or from the target's bottom-right corner in RTL. Callers driving `Menu::at`
  directly from `ShowContextMenu` can pass `row_bounds.bottom_right()` when
  `LayoutDirection::global(cx).is_rtl()`.
- **Windows opens a context menu on the button's release; this opens on the
  press**, as GPUI Kit's context menu and macOS do. Either is accepted on
  Windows.

## High Contrast on rows

On a highlighted item, secondary text, shortcuts, split separators and
switch outlines use the same contrasting foreground as the label.
