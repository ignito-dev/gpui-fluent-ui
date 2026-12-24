# MenuBar

The in-window menu bar of a desktop application: a row of menus (File,
Edit, View) along the top of the window, each opening a Fluent
[Menu](menu.md) under it. It works as Windows' menu bars do: Alt or F10 puts
the keyboard in the bar and underlines each menu's access key, Alt+letter
opens a menu from anywhere in the window, the arrow keys walk the bar and
cross from one open menu to the next, and Escape backs out one step at a
time. It is drawn the same on every platform; on macOS an application that
wants the system's menu bar fills it itself (see Design decisions).

![A menu bar with a disabled menu, the collapsed form, and a menu bar in a title bar](images/menubar.png)

## Parts and tokens

Fluent has no menu bar. The anatomy follows WinUI 3's `MenuBar` and Windows
desktop applications; the menus are Fluent's Menu unchanged, and a top-level
item is drawn with the subtle Button's colours, height, corners and focus
indicator (`button/subtle/medium/*`). Every number below is asserted by
`crates/fluent-components/tests/menubar.rs`, except the focus indicator's,
which is drawn as a shadow a UI test cannot read; the approved
`menubar/*/focus` pictures hold it, as Button's do.

| part | state | token | px |
| --- | --- | --- | --- |
| bar height | | item height + 2 × `spacingVerticalXS` | 32 + 2 × 4 = 40 |
| bar padding, start and end | | `spacingHorizontalS` | 8 |
| bar fill | | none: its parent's (`colorNeutralBackground1`, or the title bar's) | |
| gap between items | | none: items touch, as a Toolbar's do | 0 |
| item height | | Button medium height | 32 |
| item padding, either side | | `spacingHorizontalS`, inside a `strokeWidthThin` border left transparent, as Button's | 8 + 1 |
| item minimum width | | none (Button's 96 is for a command, not a menu name) | 0 |
| item corners | | `borderRadiusMedium` | 4 |
| item text | | body1 (14/20, regular) | |
| item fill and text | rest | `colorSubtleBackground`, `colorNeutralForeground2` | |
| item fill and text | hover | `colorSubtleBackgroundHover`, `colorNeutralForeground2Hover` | |
| item fill and text | pressed | `colorSubtleBackgroundPressed`, `colorNeutralForeground2Pressed` | |
| item fill and text | open (and open + hover) | `colorSubtleBackgroundSelected`, `colorNeutralForeground2Selected`, as an open MenuButton | |
| item fill and text | disabled | `colorTransparentBackground`, `colorNeutralForegroundDisabled` | |
| item focus indicator | keyboard focus | inset ring of `colorStrokeFocus2` over the border: `strokeWidthThin` + `strokeWidthThin`, as Button's | 2 |
| access key underline | key mode | `strokeWidthThin`, in the text's colour, under one character | 1 |
| menu | open | Menu, unchanged: opens under its item, leading edges in line, no gap | |
| collapsed form | rest, open | one subtle icon-only Button, medium, with the `navigation` glyph; takes `colorSubtleBackgroundSelected` while open | 32 × 32, glyph 20 |

The part ids are in `menubar::part`. A top-level item is observed under the
id its menu was given; `part::LABEL` is its text, and
`part::COLLAPSED` the collapsed form's button.

## Usage

```rust
use gpui_fluent_ui::{
    component::{MenuBar, MenuBarMenu, MenuItem, shortcut_label},
    *,
};

struct AppWindow {
    show_sidebar: bool,
}

impl Render for AppWindow {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let os = cx.platform_info().os;
        let ctrl = |key: &str| {
            let keystroke = Keystroke::parse_with_os(key, os).expect("a keystroke");
            shortcut_label(&keystroke, os)
        };
        MenuBar::new("menu-bar")
            .menu(
                MenuBarMenu::new("file", "File")
                    .access_key('f')
                    .item(MenuItem::new("file/new", "New").access_key('n').shortcut(ctrl("secondary-n")))
                    .item(MenuItem::new("file/open", "Open…").access_key('o').shortcut(ctrl("secondary-o")))
                    .item(MenuItem::new("file/share", "Share").access_key('h'))
                    .divider()
                    .item(MenuItem::new("file/exit", "Exit").access_key('x')),
            )
            .menu(
                MenuBarMenu::new("view", "View")
                    .access_key('v')
                    .item(
                        MenuItem::new("view/sidebar", "Show sidebar")
                            .access_key('s')
                            .checkbox(self.show_sidebar)
                            .on_change(cx.listener(|this, shown, _, cx| {
                                this.show_sidebar = *shown;
                                cx.notify();
                            })),
                    ),
            )
    }
}
```

An item's command is its `on_click` (or `on_change` for a checkable item).
Before it runs, the bar gives the keyboard focus back to whatever had it
before the bar took it, so a handler that dispatches an action with
`window.dispatch_action` reaches the document, not the menu.

## Variants

| What | Builder | Values |
| --- | --- | --- |
| A menu | `menu(MenuBarMenu)`, `menus(impl IntoIterator<Item = MenuBarMenu>)` | In order, start to end |
| Its name and id | `MenuBarMenu::new(id, label)` | The id must be the menu's own in the bar, and its items' ids unique across the whole bar |
| Its access key | `MenuBarMenu::access_key(impl Into<AccessKey>)` | One character of the name, unique in the bar: `f` for File |
| Its rows | `item(MenuItem)`, `entry(impl Into<MenuEntry>)`, `entries(…)`, `divider()`, `header(…)`, `list(MenuList)`, `has_icons(bool)`, `has_checkmarks(bool)` | As [Menu](menu.md)'s |
| A disabled menu | `MenuBarMenu::disabled(bool)` | Drawn disabled; it does not open and the keyboard passes over it |
| An item's access key | `MenuItem::access_key(impl Into<AccessKey>)` | Underlined while the menu was opened by the keyboard; pressing it activates the item |
| Collapsed | `collapsed(bool)` | One menu button holding every menu as a submenu, for a narrow window |
| The window's keys | `window_keys(bool)` | `true` by default: Alt, F10 and Alt+letter reach the bar from anywhere in its window. Give them to one bar a window |
| Size | `Sizable` (`small()`, `medium()`, `large()`, `with_size(FluentSize)`) | Unset by default (follows `control_size`); Small uses 24px items in a 32px bar and opens small menus; Large maps to Medium |
| Name | `accessibility_label(impl Into<SharedString>)` | What a screen reader calls the bar; "Menu bar" by default |

`MenuBar` is `Styled`: a Medium bar inside a 32px title bar can be given
`.py_0()` so its 32px items fill the bar's height, while a Small bar is 32px
tall and fits a standard `TitleBar::new()` as it is; inside a
`TitleBar::tall()` either fits as it is.
Readers: `is_collapsed()`, `has_window_keys()`, `size()`;
`MenuBarMenu::is_disabled()`.

## Sizes

`MenuBar` implements `Sizable` (`small()`, `medium()`, `large()`,
`with_size(FluentSize)`) and follows `control_size` when no size is set.
Explicit sizing wins, and `MenuBar::size(&bar)` returns `Option<FluentSize>`
(`None` when following `control_size`). Neither Fluent UI React v9 nor WinUI
defines a Large menu bar tier, so `FluentSize::Large` resolves to `Medium`.
The bar supplies the default size for its menus, including the collapsed menu.
An [explicitly sized list or submenu](menu.md#sizes) keeps its own size.

| part | Medium (default) | Small (`FluentSize::Small`) | Precedent |
| --- | --- | --- | --- |
| bar height | 40px (32 + 2 × `spacingVerticalXS`) | 32px (24 + 2 × `spacingVerticalXS`) | Medium matches WinUI 3 [`MenuBarHeight`](https://github.com/microsoft/microsoft-ui-xaml/blob/fb90d0f27af15b34baad229ce683f9209927afee/controls/dev/MenuBar/MenuBar_themeresources.xaml#L44). Small fits a standard 32px `TitleBar`. |
| bar padding, start and end | `spacingHorizontalS` (8px) | `spacingHorizontalXS` (4px) | Fluent `Toolbar::small()` outer padding |
| item height | 32px (`FluentSize::Medium.control_height()`) | 24px (`FluentSize::Small.control_height()`) | `Button::small()` / `FluentSize::Small` |
| item padding, either side | `spacingHorizontalS` (8px) + 1px border | `spacingHorizontalSNudge` (6px) + 1px border | One spacing step below the 8px inset of `Button::small()` |
| item text | `body_1` (14/20, regular) | `caption_1` (12/16, regular) | `Button::small()` type scale, regular weight matching Medium |
| item corners / focus radius | `borderRadiusMedium` (4px) / 4px | `borderRadiusMedium` (4px) / `borderRadiusSmall` (2px) | `Button::small()` focus radius |
| collapsed button | subtle `Button::medium()` (32 × 32, 20px glyph) | subtle `Button::small()` (24 × 24, 20px glyph) | `Button::small()` icon-only |
| opened menu | `Menu::medium()` (32px rows) | `Menu::small()` (24px rows) | Parent-to-child size propagation |

## Keyboard and accessibility

The bar is not a tab stop, as on Windows: the keyboard enters it with Alt or
F10. A modal dialog or drawer blocks the bar behind it. On macOS, F10 and
Option alone still enter the bar. A letter then opens its menu. Option
and a letter together are left to text input.

| Where | Key | Does |
| --- | --- | --- |
| anywhere in the window | Alt (pressed and released alone), F10 | Enters key mode: the first menu's name has focus, and every access key is underlined (ignored while a modal dialog or drawer blocks the bar) |
| anywhere in the window | Alt+letter | Outside macOS, opens the menu with that access key, its first item focused, unless the application binds the keystroke, an open dialog, drawer or popover or a control on the page has the same access key, or a modal dialog or drawer blocks the bar. Ctrl+Alt (AltGr) does not count, nor a keystroke a text field takes as a character |
| on a menu's name | Left, Right | The previous or next menu, round the ends, passing over a disabled one (follows visual direction under `LayoutDirection::Rtl`: Left moves to the next menu, Right to the previous) |
| on a menu's name | Home, End | The first or the last menu |
| on a menu's name | Down, Enter, Space | Opens that menu on its first item |
| on a menu's name | a letter | Opens the menu with that access key |
| on a menu's name | Escape, Alt, F10 | Leaves the bar; focus goes back to what had it before |
| in an open menu | Menu's keys | Up, Down, Home, End, typing, Right into a submenu, Left out of one (reversed under `LayoutDirection::Rtl`) |
| in an open menu | Right on an item with no submenu | Opens the next menu (Left under `LayoutDirection::Rtl`) |
| in an open menu | Left at the top level with no submenu open | Opens the previous menu (Right under `LayoutDirection::Rtl`) |
| in an open menu | a letter | Activates the item with that access key; where several share it, focus moves between them; with none, focus goes to the next item starting with it |
| with a submenu open, including by hover | Escape or Left (Right in RTL) | Closes the deepest submenu and focuses the item that opened it |
| in an open menu with no submenu open | Escape | Closes the menu and focuses its name in the bar |
| in an open menu | Alt, F10 | Closes the menu and leaves the bar |
| the pointer | a primary press on a menu's name | Opens or closes it: pressing the name of the open menu closes it (including when hover has just switched to it), while pressing another menu's name directly switches to that menu in the same press |
| the pointer | over another menu's name while one is open | Opens that one instead |
| the pointer | any non-primary press on a menu's name, or any press elsewhere in the bar | Closes the menu and leaves the bar without consuming the press |
| the pointer | a press outside the bar | Closes the menu and leaves the bar: a primary or middle press outside is consumed along with its paired release so nothing underneath receives the click, pressed state, release action or focus change, unless it lands inside another open menu or picker surface (running ahead of application and control capture handlers requires Fluent's window root) or, for a primary press, on window chrome, which takes the press as [Menu](menu.md#keyboard-and-accessibility) describes, while a right-click (on macOS a Control+click arrives as a right-click) or another button such as Back or Forward passes through |
| window | window deactivation or a modal dialog opening above its layer | Closes the open menu without consuming input in another window |

The bar is a menu bar to assistive technology, named by
`accessibility_label`. Each menu's name is a menu item, with whether its menu
is expanded. Outside macOS it also has `Alt+F` as its key shortcut in GPUI's
accessibility tree, but GPUI 0.3.0 does not pass key shortcuts on to the
system, so a screen reader does not say it. The open menu is announced as
[Menu](menu.md) announces it.

Collapsed, nothing is announced as a menu bar, since a menu bar holds menu
items: the one button is announced as a button with a menu, named by
`accessibility_label` ("Menu" by default), and its menu as Menu's.

Neither the names nor the collapsed button is a Tab stop, as in Windows'
menu bars: Alt and F10 reach them. The accessibility audit's
`keyboard.unreached` findings for them are excepted for that reason.

## Design decisions

- **Drawn on macOS too.** The scope of this release is the bar a window
  draws; filling macOS's system menu bar from the same description
  (GPUI's `cx.set_menus`) is the application's. On macOS, Option is a typing
  key, so Alt+letter is not taken there and `aria_keyshortcuts` is omitted;
  F10 and a lone Option press still enter the bar.
- **8px padding and no minimum width on a menu's name**, where a subtle
  medium Button has 12px and 96px: a row of short names padded to 96px
  each would not read as a menu bar. The colours, height, corners and focus
  indicator are the subtle Button's.
- **No gap between the names**, as a Toolbar's buttons and WinUI 3's
  `MenuBar` items have none.
- **Not a tab stop** (WinUI's `MenuBar` is not either). The accessibility
  audit records this as an exception.
- **A disabled menu is passed over by the keyboard**, as WinUI passes over a
  disabled `MenuBarItem`; a disabled item inside a menu keeps its place, as
  Fluent's Menu has it.
- **Escape closes one level at a time.** Closing the top level leaves the
  menu name focused with the underlines showing. Another Escape leaves the bar.
- **Left and Right follow visual order.** Left moves to the menu on the
  left and Right to the menu on the right, wrapping at either end.
- **The collapsed form** is a Menu whose items are the menus, each opening
  as a submenu: Fluent's Menu draws it as it is. Alt or F10 opens it;
  Alt+letter opens it with that menu's submenu open.

## High Contrast on rows

A menu name with keyboard focus uses a contrasting inset stroke while
highlighted.
