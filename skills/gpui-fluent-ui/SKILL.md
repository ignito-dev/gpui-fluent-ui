---
name: gpui-fluent-ui
description: 'Build, change or review a Fluent 2 interface written in Rust with gpui-fluent-ui or fluent-components: window and title bar, navigation, toolbar, list and details, tables, trees, tabs, forms and validation, dialogs, menus, toasts, empty states, icons, themes, colours and fonts, keyboard and screen reader support, UI tests. Use it for such work, or when someone wants a Fluent, Windows 11 or WinUI-like GPUI app; read it before writing a view or building something from div(). Not for other work in a project that only depends on these crates.'
---

# Fluent UI for GPUI

`gpui-fluent-ui` is Fluent 2 components on GPUI and GPUI Kit's unstyled
behaviour. An application depends on that one crate. `use gpui_fluent_ui::*`
is GPUI; `component`, `theme`, `tokens`, `assets` and `base` are under it.
This is written for 0.3.6-alpha; what 0.3.5-alpha lacks is marked "0.3.5".

GPUI Kit's `gpui-kit` skill covers GPUI itself. **Take from it:** state,
events, focus, async, layout, actions. **Keep from here:** the dependency, the
`gpui_fluent_ui` imports, `init`, `with_assets`, the theme, `test-support` and
`#[gpui_fluent_ui::test]`. Don't add `gpui-kit` or use its components or
`gpui_kit::init` because it says so.

## Use the version the project has

Names change between alphas, and a version number alone does not say which
source. Before writing code:

1. Run `cargo metadata --locked --format-version 1`. From your package follow
   `resolve` to `gpui-fluent-ui` **and** its `fluent-components` (or the latter
   alone, where the project uses it directly). The two can differ. Note each
   one's `source`, `manifest_path` and enabled features; a lockfile alone does
   not give the last two.
2. Read the source beside those `manifest_path`s.
3. Read the guides of the same source. A crates.io release: tag `v<version>`,
   `https://github.com/ignito-dev/gpui-fluent-ui/blob/v<version>/docs/components/<id>.md`.
   A Git dependency: the revision after `#` in `source`. A path dependency: its
   own `docs/`.

Keep the project's pin, and use the same one for tests. A project that uses
`fluent-components` directly imports from it; don't add the facade.

`<id>` is in the table below. It is usually the Cargo feature and the source
file too. The exceptions:

| `<id>` | Where it differs |
| --- | --- |
| layout | Guide `docs/layout.md`; module `component::layout`, source `layout/mod.rs`; no feature, but `AppFrame` needs `app_frame` |
| `text`, `icon` | No feature: always there |
| `chart` | Feature `charts` |
| `menubutton` | No file or feature of its own. `Button::menu_button` needs `button`; the `Menu` needs `menu` |
| `NavigationToggle` | In `component::layout`, needs `app_frame`, not `nav` |

For a builder you can't find, look in `registry.rs`, `lib.rs` and what they
re-export. Never invent one.

## Setup

```toml
# A new project. An existing one keeps its own pin.
[dependencies]
gpui-fluent-ui = "=0.3.6-alpha"
```

Rust 1.100 or newer. Keep the `=`. If crates.io doesn't have 0.3.6-alpha yet,
pin `=0.3.5-alpha` and follow the notes marked "0.3.5"; links to the
`v0.3.6-alpha` tag then work with `main` in its place.

```rust,no_run
use gpui_fluent_ui::component::{Button, TitleBar};
use gpui_fluent_ui::*;

struct Hello;

impl Render for Hello {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        gpui_fluent_ui::base::v_flex()
            .size_full()
            .child(TitleBar::new().title("Hello"))
            .child(Button::new("save").primary().label("Save"))
    }
}

fn main() {
    gpui_fluent_ui::application()
        // The bundled icons. `Icon::from_svg` needs no asset source.
        .with_assets(gpui_fluent_ui::assets::Assets)
        .run(|cx| {
            gpui_fluent_ui::init(cx).expect("the bundled font must load");
            // `open_window` puts the `Root` that overlays need around the view.
            gpui_fluent_ui::open_window(TitleBar::window_options(), cx, |_, cx| cx.new(|_| Hello))
                .detach();
        });
}
```

An application that depends on `gpui-fluent-ui` alone needs
`extern crate gpui_fluent_ui as gpui;` in the crate root for
`#[derive(IntoElement)]` and `actions!`. **Import by name in submodules
that use those macros:** `use gpui_fluent_ui::*;` there fails with "`gpui` is ambiguous". One
that also lists `gpui-kit`: see the crate rustdoc.

For a whole application window, read
[references/app-shell.md](references/app-shell.md) first and start from the
example it names.

## Rules, most important first

1. **Places (mailboxes, folders, sections, settings pages) are a `Nav`**, with
   `count`, categories and icons. Hand-built rows have no keyboard or role.
2. **Look the need up in the table before building from `div`.** It is
   usually there, with focus, keys and High Contrast done.
3. **Records are a `DataGrid` (sortable columns, selectable rows) or a `List`,
   in narrow windows too.** Mark the open one: a grid does not by default, see
   [the recipe](references/app-shell.md#a-grid-beside-its-open-record).
4. **Nothing clickable is a `div().on_click`.** Use a `Button`, `Link`,
   `Card`, list row: they have hover, focus, a role and keys.
5. **Forms use `Field`** for label and message. A placeholder is not a label.
6. **Colours, type and fonts come from the theme:** `Text` with a `TextRole`,
   `cx.fluent().colors`, `cx.fluent().mono_family`. No hex colours, no font
   names.
7. **Own icons are `Icon::from_svg(bytes)` given to `.icon(..)`,** so they
   follow hover, disabled and theme. No fixed colour.
8. **`Badge` is status or a count; something removable is a `Tag`.**
9. **Every control has an accessible name.** Icon-only: a label tooltip or
   `accessibility_label`.
10. **A busy button is `loading(true)` with a label such as "Saving".**
11. **One `Toaster` per window, over the page.** Without a `Window`, dispatch on
    the `ToasterState` entity; don't queue flags for `render`.
12. **A scroll region of your own is a `layout::ScrollArea`,** with
    `tab_stop(name)` where nothing inside takes focus.
13. **Two resizable panes are a `Splitter`;** keep what it reports: the pixel
    size (`on_resize`), or the share of the space, one number that fits any
    window (`start_fraction`, `on_resize_fraction`; not in 0.3.5).
14. **Views of one thing are a `TabList`;** a number goes in `Tab::count`.
15. **Follow the system's light or dark mode** with
    `FluentTheme::follow_system_appearance` unless the user chose one.

## You need, use

`<id>` names the guide and usually the Cargo feature (exceptions above;
`docs/feature-matrix.md` has the rest). `default` has all but `charts`.

| You need | Use | Guide `<id>` |
| --- | --- | --- |
| Window frame, pages, grid, spacing, scrolling | `AppFrame`, `NavigationToggle`, `Page`, `Section`, `Grid`, `ScrollArea`, `Space` | layout (`docs/layout.md`) |
| The window's caption | `TitleBar` | `title_bar` |
| Side navigation | `Nav`, `Hamburger` | `nav` |
| A navigation entry that acts and isn't a place | `NavAction` | `nav` |
| Views of one place | `TabList` | `tablist` |
| Path up a hierarchy | `Breadcrumb` | `breadcrumb` |
| Open documents | `DocumentTabs` | `documenttabs` |
| Panes the user rearranges | `dock::dock_area`, `dock::panel`, `DockPanel` | `dock` |
| Two resizable panes | `Splitter` | `splitter` |
| Bottom status strip | `StatusBar` | `statusbar` |
| A button | `Button` | `button` |
| A button with a second line | `CompoundButton` | `compoundbutton` |
| An action plus related ones | `SplitButton` | `splitbutton` |
| A button that opens a menu | `Button::menu_button`, `Menu` | `menubutton` |
| Commands that fit | `Toolbar` | `toolbar` |
| Commands that may not fit | `Overflow` with `OverflowItem` and a More menu | `overflow` |
| Navigating or opening a URL | `Link` | `link` |
| Menu of commands | `Menu` | `menu` |
| Right-click menu | `ContextMenu` | `contextmenu` |
| In-window menu bar | `MenuBar` | `menubar` |
| Command or file palette | `CommandPalette` | `commandpalette` |
| Find and replace | `FindBar` | `findbar` |
| Label, message, hint on a control | `Field` | `field` |
| A label alone | `Label` | `label` |
| A label with an explanation | `InfoLabel` | `infolabel` |
| One line of text | `Input` | `input` |
| Several lines | `Textarea` | `textarea` |
| Code with line numbers | `Editor` | `editor` |
| A search query | `SearchBox` | `searchbox` |
| Free text with suggestions | `AutoSuggestBox` | `autosuggestbox` |
| On, off or mixed | `Checkbox` | `checkbox` |
| A setting that applies at once | `Switch` | `switch` |
| One of a few, all visible | `RadioGroup` | `radio` |
| One of a list | `Select`, `Dropdown` | `select`, `dropdown` |
| One of a long list, by typing | `Combobox` | `combobox` |
| Several of a list | `TagPicker` | `tagpicker` |
| A font family | `FontPicker` | `fontpicker` |
| A number | `SpinButton` | `spinbutton` |
| A value in a range | `Slider` | `slider` |
| A date | `DatePicker`, `Calendar` | `datepicker`, `calendar` |
| A time | `TimePicker` | `timepicker` |
| A colour | `ColorPicker`, `SwatchPicker` | `colorpicker`, `swatchpicker` |
| Stars | `Rating` | `rating` |
| A page of settings | `SettingsCard`, `SettingsExpander` | `settingscard` |
| Rows of items | `List` | `list` |
| Sortable columns, selectable rows | `DataGrid` | `datagrid` |
| A small static table | `Table` | `table` |
| Thousands of rows of your own | `VirtualList` | `virtual_list` |
| Nested items | `Tree` | `tree` |
| Sections that open | `Accordion` | `accordion` |
| A grouped or clickable block | `Card` | `card` |
| Pages of cards | `Carousel` | `carousel` |
| A line between groups | `Divider` | `divider` |
| Headings, body text, captions | `Text` | `text` |
| A glyph | `Icon` | `icon` |
| A picture | `Image` | `image` |
| A chart (`charts` feature) | `chart` module | `chart` |
| Status or category mark | `Badge` | `badge` |
| A count, "99+" or a dot | `CounterBadge` | `counterbadge` |
| A removable label | `Tag` with `on_dismiss`, `TagGroup` | `tag` |
| A label that does something when pressed | `InteractionTag` | `tag` |
| A person | `Avatar`, `Persona` | `avatar`, `persona` |
| Several people | `AvatarGroup` | `avatargroup` |
| Someone's availability | `PresenceBadge` | `presencebadge` |
| A key shortcut shown | `Keycap` | `keycap` |
| A decision or short task | `Dialog` | `dialog` |
| A side panel | `Drawer` | `drawer` |
| Content beside its trigger | `Popover` | `popover` |
| A short tip on a control | `Tooltip` | `tooltip` |
| Teaching something once | `TeachingPopover` | `teachingpopover` |
| Something happened | `Toaster`, `Toast` | `toast` |
| A lasting condition of a region | `MessageBar` | `messagebar` |
| Saying something to a screen reader | `PoliteStatus` | `politestatus` |
| Progress of known length | `ProgressBar` | `progressbar` |
| Something is under way | `Spinner` | `spinner` |
| Content still loading | `Skeleton` | `skeleton` |
| Nothing to show (0.3.5: [build it](references/app-shell.md#empty-state)) | `EmptyState` | `emptystate` |

## More

- [references/app-shell.md](references/app-shell.md): the window, navigation,
  list and details, toasts, scrolling, system theme.
- [references/icons.md](references/icons.md): bundled, all of Fluent's, your own.
- [references/colour-and-type.md](references/colour-and-type.md)
- [references/accessibility.md](references/accessibility.md): keyboard,
  names, what to check.
- [references/testing.md](references/testing.md): UI tests.
