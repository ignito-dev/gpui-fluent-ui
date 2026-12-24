# StatusBar

The strip along the bottom of a desktop application window showing workspace
state, selection counts, zoom, view controls, and buttons that change some of
them. A bar holds a group of items at its start and another at its end; an
item is text, a button, or a button that opens a menu above the bar.

![Status bars showing workspace counts, separators, text-only items, and icons](images/statusbar.png)

## Parts and tokens

WinUI has no status bar. The anatomy follows Win32's and WPF's status bars
and Windows 11 desktop applications such as File Explorer, in Fluent's tokens.
Every number below is asserted by `crates/fluent-components/tests/statusbar.rs`.

| part | state | token | px |
| --- | --- | --- | --- |
| bar height | | small control height + 2 × `spacingVerticalXS` | 24 + 2 × 4 = 32 |
| bar fill | | `colorNeutralBackground2` | |
| bar top edge | | `strokeWidthThin`, `colorNeutralStroke2` | 1 |
| bar padding | | `0 spacingHorizontalXS`, Toolbar small's | 0 4 |
| gap between items, and between the two groups | | `spacingHorizontalXS` | 4 |
| text item | | caption1 (12/16, regular), `colorNeutralForeground2` | |
| text item padding | | `0 spacingHorizontalS` | 0 8 |
| text item glyph | | caption1's size, `colorNeutralForeground2`, `spacingHorizontalXS` before the text | 12; 4 |
| pressable item | | Button, subtle, small, no minimum width: `button/subtle/small/*` | 24 tall |
| pressable item glyph | | small button's icon size (`FluentSize::Small.icon_size()`) | 20 |
| pressable item text inset | | `spacingHorizontalS` inside the button's `strokeWidthThin` border | 9 |
| pressable item corners | | `borderRadiusMedium` | 4 |
| pressable item text | rest | caption1, `colorNeutralForeground2` | |
| pressable item fill | hover | `colorSubtleBackgroundHover`, text `colorNeutralForeground2Hover` | |
| pressable item fill | pressed | `colorSubtleBackgroundPressed`, text `colorNeutralForeground2Pressed` | |
| pressable item | focus | Button's focus ring | |
| pressable item | disabled | Button's disabled subtle colours | |
| separator | | `strokeWidthThin` × `spacingVerticalM`, `colorNeutralStroke2` | 1 × 12 |
| menu | | Menu, opening above its item with `spacingVerticalXS` (4px) offset, kept inside the window | |

The part ids are `statusbar::part::START` and `END` (the groups),
`(part::SEPARATOR, n)` (the n-th line of a group, from 0) and, below a text
item's own id, `part::ICON` and `part::LABEL`. A pressable item is a
`Button` observed under the item's id.

## Usage

```rust
use gpui_fluent_ui::{
    component::{MenuItem, MenuList, StatusBar, StatusItem},
    *,
};

struct Workspace {
    item_count: usize,
    selected_count: usize,
}

impl Render for Workspace {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let zoom = MenuList::new()
            .entry(MenuItem::new("zoom-in", "Zoom in"))
            .entry(MenuItem::new("zoom-out", "Zoom out"))
            .entry(MenuItem::new("zoom-reset", "Reset zoom"));
        div().size_full().flex().flex_col().justify_end().child(
            StatusBar::new("status")
                .start(
                    StatusItem::new("items", format!("{} items", self.item_count))
                        .accessibility_label("Show item summary")
                        .on_click(cx.listener(|_, _: &ClickEvent, _, _| { /* show summary */ })),
                )
                .start(StatusItem::new(
                    "selection",
                    format!("{} selected", self.selected_count),
                ))
                .end(StatusItem::new("zoom", "100%").menu(zoom))
                .end(StatusItem::new("layout", "Grid view"))
                .end(StatusItem::new("sync", "Synced"))
                .separators(true),
        )
    }
}
```

## Variants

| What | Builder | Values |
| --- | --- | --- |
| An item at the start | `StatusBar::start(StatusItem)` | items run in the order added |
| An item at the end | `StatusBar::end(StatusItem)` | the same |
| Lines between items | `separators(bool)` | off by default; a line between each two items of a group |
| Size | `Sizable` (`small()`, `medium()`, `large()`, `with_size(FluentSize)`) | Unset by default (follows `control_size`); Small uses a 28px strip with tighter item padding/gaps and opens small menus; Large maps to Medium |
| The bar's name | `accessibility_label(impl Into<SharedString>)` | "Status bar" by default |
| Text | `StatusItem::new(id, text)` | caption1 in `colorNeutralForeground2` |
| A glyph | `StatusItem::icon(IconName)` | 12px on a text item, 20px on a pressable item (16px in a small bar of a [compact application](icon.md#in-a-compact-application)), before the text |
| A button | `StatusItem::on_click(Fn(&ClickEvent, &mut Window, &mut App))` | a subtle small button |
| A menu | `StatusItem::menu(MenuList)` | a subtle small button that opens the menu above the bar |
| Minimum width | `StatusItem::with_min_width(Pixels)` | holds a readout to at least that width so changing text length does not shift neighbours; text keeps its existing alignment and longer text still expands past the minimum. The item does not shrink below it, so keep minimums for the few readouts that need them |
| Disabled | `StatusItem::disabled(bool)` | a pressable item only |
| A spoken name | `StatusItem::accessibility_label(…)` | read in place of the text |

`StatusBar` is `Styled`. Its 32px default height (28px at Small) can be
overridden with `.h(...)`; pressable items are 24px tall and the bar clips
overflow, so keep the height at least 24px when the bar holds buttons or menus.
Readers: `has_separators()`, `has_pressable_items()`, `size()`; on an item
`text()`, `is_pressable()`, `has_menu()`, `is_disabled()`.

## Sizes

`StatusBar` implements `Sizable` (`small()`, `medium()`, `large()`,
`with_size(FluentSize)`) and follows `control_size` when no size is set.
Explicit sizing wins, and `StatusBar::size(&bar)` returns `Option<FluentSize>`
(`None` when following `control_size`). Neither Fluent UI React v9 nor WinUI
defines a Large status bar tier, so `FluentSize::Large` resolves to `Medium`.
Menus opened from `StatusItem::menu` inherit the bar's resolved size unless
the [`MenuList`](menu.md#sizes) has an explicit size.

| part | Medium (default) | Small (`FluentSize::Small`) | Precedent |
| --- | --- | --- | --- |
| bar height | 32px (`24 + 2 × spacingVerticalXS` 4px) | 28px (`24 + 2 × spacingVerticalXXS` 2px) | `FluentSize::Small.control_height()` with 2px whole-pixel clearance for top hairline and focus rings |
| bar end padding | `spacingHorizontalXS` (4px) | `spacingHorizontalXS` (4px) | `Toolbar::small()` outer end padding |
| gap between items and groups | `spacingHorizontalXS` (4px) | `spacingHorizontalXXS` (2px) | Compact spacing step |
| pressable item | `Button::subtle().small()` (24px tall, `caption_1`, 20px glyph, 8px + 1px = 9px inset) | `Button::subtle().small()` (24px tall, `caption_1`, 20px glyph, `spacingHorizontalSNudge` 6px + 1px = 7px inset) | `Button::small()` with compact horizontal inset matching `MenuBar::small()` |
| text item | `caption_1` (12/16), 12px glyph, `spacingHorizontalS` (8px) padding | `caption_1` (12/16), 12px glyph, `spacingHorizontalSNudge` (6px) padding | Matches pressable item horizontal inset |
| separator | `strokeWidthThin` × `spacingVerticalM` (1 × 12) | `strokeWidthThin` × `spacingVerticalM` (1 × 12) | Centred on whole pixels (`y = 8..20` in 28px bar) |
| menu (`StatusItem::menu`) | `Menu::medium()` (32px rows) | `Menu::small()` (24px rows) | Parent-to-child size propagation |
| `StatusItem::with_min_width` | respected as minimum width | respected as minimum width | Unchanged |

## Keyboard and accessibility

- A bar with a pressable item is a toolbar named "Status bar": one tab stop
  per pressable item, Left and Right moving visually left or right between
  them (wrapping, and mirroring under `LayoutDirection::Rtl`), Enter and
  Space to press. Down on a menu item opens its menu, as on any menu
  button.
- Under `LayoutDirection::Rtl`, the `start` group sits on the right, the `end`
  group sits on the left, items within each group run right to left, and item
  icons sit on the right of their text.
- A bar of text only is a group named "Status bar"; its items are text, not
  tab stops.
- Text items are read as their text, or as their `accessibility_label`.
- **Not a live region.** A status bar that announced every selection or
  progress change would interrupt the user. An application that wants a
  change announced announces it itself.

## Design decisions

- **32px bar height (`24 + 2 × spacingVerticalXS`).** Small buttons are 24px
  tall; adding 4px breathing room above and below matches `MenuBar`'s padding
  rule and Windows 11 desktop status bars, keeping hover fills and focus
  rings clear of the bar's 1px top stroke.
- **Pressable items are Fluent's subtle small Button** with its 64px minimum
  width taken off, so a short "Synced" or "100%" is as wide as its text unless
  `StatusItem::with_min_width` reserves room for a changing readout. A
  text item is padded `spacingHorizontalS`, the button's padding without the
  button's 1px transparent border, so a pressable item's text sits a pixel
  further in. Matching it would put the text item off the 4px grid.
- **Icon sizes follow Fluent 2 iconography.** Informational text items draw a
  12px glyph (`caption1` size); interactive buttons draw the small button's
  standard glyph: 20px, or 16px in a compact application.
- **The separator is drawn here, not with `Divider`.** A vertical Divider is
  at least 20px tall (two 8px stubs and its own minimum); a status bar's
  separator is 12px.
- **A menu opens above its item**, anchored to the trigger's top-start edge
  with a `spacingVerticalXS` (4px) offset so it clears the status bar's top
  stroke and never obscures the bar or its items. Where there is no room above
  the bar and there is below it, the menu opens downwards.
- **The bar keeps nothing.** Counts, zoom level, layout, and sync status are
  the application's, given as each item's text.
