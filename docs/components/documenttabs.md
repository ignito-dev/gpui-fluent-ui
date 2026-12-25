# DocumentTabs

Document tabs: a horizontal strip of open documents, each with a title, an
optional icon, a close button, an unsaved dot, a pinned state and a context
menu, with scrolling overflow, an all-tabs menu, a new-tab button and
drag-to-reorder within the strip.

Use `DocumentTabs` for a multi-document application window where the user
opens, switches, reorders and closes items, either in a tall
[TitleBar](title_bar.md) (`Connected` appearance, with `in_title_bar()`) or
above a pane (`Underline` appearance). For switching between fixed views of
one place, use [TabList](tablist.md) instead.

![Document tabs in the Connected and Underline appearances](images/documenttabs.png)

## Parts and tokens

Fluent UI React has no document tab strip. The `Connected` appearance follows
WinUI's `TabView` on Fluent 2 tokens; the `Underline` appearance matches
[TabList](tablist.md) horizontal subtle small. The scroll, new-tab and
all-tabs buttons are [Button](button.md) (`Subtle`), the all-tabs popup and
each tab's context menu are [Menu](menu.md) and [ContextMenu](contextmenu.md),
and the new-tab tooltip is [Tooltip](tooltip.md) with the shortcut from
[Keycap](keycap.md). Every number below is asserted by
`crates/fluent-components/tests/documenttabs.rs`.

| part | appearance / state | token | px |
| --- | --- | --- | --- |
| strip fill | Connected, standalone | `colorNeutralBackground3` | |
| strip fill | Connected, `in_title_bar()` | transparent (inherits the `TitleBar` fill or translucent backdrop) | |
| strip fill | Underline | transparent | |
| strip top padding | Connected | `spacingVerticalS` (minimum; in a 48px `TitleBar::tall()` the tabs sit at the bottom, 16px below the top) | 8 |
| strip height | Connected, standalone | `spacingVerticalS` + tab height | 40 |
| strip height | Connected, `in_title_bar()` | fills `TitleBar::tall()` (`TITLE_BAR_TALL_HEIGHT`), which grows when the tabs do | 48 |
| strip height | Underline | tab height | 32 |
| strip horizontal padding | Connected, standalone | `spacingHorizontalXS` | 4 |
| strip drag area | `in_title_bar()` | `flex_1` trailing region that moves the window (`WindowControlArea::Drag` on Windows), and is window chrome under an open menu or modal dialog as the title bar's free space is | ≥ 40 wide |
| tab height | both | `spacingVerticalSNudge` + body1 line height + `spacingVerticalSNudge` (`TabList` small row); grows with the text scale | 32 |
| tab width | normal (multiple tabs) | WinUI `TabView` range (no Fluent token), limited to the room the strip has for its tabs; a lone tab shrinks below 100px with ellipsis rather than overflowing | 100 to 240 |
| tab width | compact pinned | square of the tab height | 32 |
| tab padding | Connected, normal | start `spacingHorizontalS`, end `spacingHorizontalXS` before the trailing square (`spacingHorizontalS` without one) | 8, 4 |
| tab padding | Underline, normal | start `spacingHorizontalSNudge` (plus `spacingHorizontalXXS` on the title), end `spacingHorizontalXS` before the trailing square | 6, 4 |
| tab internal gap | both | `spacingHorizontalSNudge` | 6 |
| tab corners | Connected | top `borderRadiusXLarge`, bottom `borderRadiusNone` | 8, 0 |
| tab corners | Underline | `borderRadiusMedium` | 4 |
| tab fill | Connected, unselected rest / hover / pressed | `colorSubtleBackground` / `colorNeutralBackground3Hover` / `colorNeutralBackground3Pressed` | |
| tab fill | Underline, unselected rest / hover / pressed | `colorSubtleBackground` / `colorSubtleBackgroundHover` / `colorSubtleBackgroundPressed` | |
| tab fill | Connected, selected | `colorNeutralBackground1` | |
| tab stroke | Connected, selected | top, left and right `strokeWidthThin`, `colorTransparentStroke` (visible in high contrast) | 1 |
| tab fill | Underline, selected | `colorSubtleBackground` / `colorSubtleBackgroundHover` / `colorSubtleBackgroundPressed` | |
| tab title | unselected, rest / hover / pressed | body1 (14/20, regular), `colorNeutralForeground2` / `colorNeutralForeground2Hover` / `colorNeutralForeground2Pressed`, ellipsis | 14 / 20 |
| tab title | Connected, selected | body1 (14/20, regular), `colorNeutralForeground1`, ellipsis | 14 / 20 |
| tab title | Underline, selected | body1 (14/20, semibold, width reserved), `colorNeutralForeground1` / `Hover` / `Pressed`, ellipsis | 14 / 20 |
| tab icon | both | 16×16; unselected in tab text colour; Connected selected in `colorNeutralForeground1`; Underline selected in `colorCompoundBrandForeground1` (falls back to tab foreground in high contrast hover/pressed) | 16 |
| selection indicator | Underline, selected | `strokeWidthThick`, `borderRadiusCircular`, inset `spacingHorizontalSNudge`, `colorCompoundBrandStroke` / `Hover` / `Pressed` | 2 tall, 6 inset |
| hover indicator | Underline, hover / pressed | `strokeWidthThick`, `borderRadiusCircular`, inset `spacingHorizontalSNudge`, `colorNeutralStroke1Hover` / `Pressed` | 2 tall, 6 inset |
| separator | Connected, between two unselected non-hovered tabs | `strokeWidthThin`, `colorNeutralStroke2` | 1 × 16 |
| close button | both | `FluentSize::Small.control_height()` square, `borderRadiusMedium`, `Dismiss16` at 16px in tab text colour (`colorNeutralForeground1Hover`/`Pressed` or `…2Hover`/`Pressed` when hovered/pressed); shown on selected, hovered or focused tabs by default (`OnPointerOver`), or on every closable tab under `Always`, except where a Connected tab has its unsaved dot; selected Connected hover `colorSubtleBackgroundHover`, pressed `colorSubtleBackgroundPressed`; hovered tab fill steps to `colorSubtleBackgroundPressed` / `colorNeutralBackground3Pressed` | 24 × 24; 4; 16 |
| unsaved dot | Connected, unpinned and modified, at rest (Underline tabs have none) | `Circle12Filled` at 8px in `colorCompoundBrandForeground1` / `Hover` / `Pressed`, on every tab (in high contrast the tab's text colour where the tab is filled with the highlight colour), centred in the 24×24 trailing square; becomes the close button on hover | 8 |
| unsaved dot | Connected, with `brand_unsaved_marks(false)` | the tab's text colour (`colorNeutralForeground1` selected, `colorNeutralForeground2` unselected) | 8 |
| status icon | with `status_icon`, not on a compact pinned tab | 16×16 in the tab icon's colour, after the title and before the trailing square, with the tab's internal gap on both sides | 16 |
| pin mark | pinned, normal | `Pin12` at 12px in tab text colour, centred in the 24×24 trailing square (takes precedence over the unsaved dot when a tab is both pinned and modified; modified status is still surfaced in the accessible description and All-tabs menu) | 12 |
| pin icon | pinned, compact with no icon | `Pin16` at 16px in the tab's icon colour | 16 |
| scroll buttons | overflowing (`> 1` tabs) | `Button::subtle().small()` (`ChevronLeft` / `ChevronRight` at 16px), `borderRadiusMedium`, `spacingHorizontalXS` gap from the tab viewport | 24 × 24; 16; 4 |
| new-tab button | when `on_new_tab` is set | `Button::subtle().medium()` (`Add` at 16px), `borderRadiusMedium`, `spacingHorizontalXS` right after the last tab | 32 × 32; 16; 4 |
| all-tabs button | when `all_tabs_menu(true)` | `Button::subtle().small()` (`ChevronDown12` at 12px), `borderRadiusMedium`, opening Fluent's `Menu` (at the trailing edge standalone; beside `+` before `DRAG_AREA` in a title bar) | 24 × 24; 12 |
| drag insertion line | dragging to reorder | `strokeWidthThick`, `colorCompoundBrandStroke`, full tab height | 2 × tab height |
| dragged tab preview | dragging | `colorNeutralBackground1`, `strokeWidthThin` `colorNeutralStroke1`, `borderRadiusMedium`, `shadow8` | tab height |
| focus indicator | keyboard focus on a tab | inset outer `strokeWidthThick` `colorStrokeFocus2` and inner `strokeWidthThin` `colorStrokeFocus1` | 2, 1 |

Part ids in `documenttabs::part`: `LIST`, `TAB`, `ICON`, `TITLE`,
`STATUS_ICON`, `CLOSE`, `UNSAVED`, `PIN`, `INDICATOR`, `HOVER_INDICATOR`, `SEPARATOR`,
`INSERTION`, `SCROLL_START`, `SCROLL_END`, `NEW_TAB`, `ALL_TABS`, `DRAG_AREA`,
plus `part::tab(id)` and `part::close(id)`.

## Usage

```rust
use gpui_fluent_ui::{
    assets::IconName,
    component::{
        DocumentTab, DocumentTabs, DocumentTabsAppearance, DocumentTabsState, MenuItem, MenuList,
        TabMove,
    },
    *,
};

struct WorkspaceChrome {
    tabs_state: Entity<DocumentTabsState>,
    docs: Vec<(SharedString, SharedString, IconName, bool, bool)>,
    active: SharedString,
}

impl WorkspaceChrome {
    fn new(cx: &mut Context<Self>) -> Self {
        Self {
            tabs_state: cx.new(DocumentTabsState::new),
            docs: vec![
                ("roadmap".into(), "Team roadmap".into(), IconName::Board, false, true),
                ("budget".into(), "Q3 budget".into(), IconName::DataBarVertical, true, false),
                ("invoice".into(), "Invoice 1042".into(), IconName::Document, false, false),
            ],
            active: "budget".into(),
        }
    }
}

impl Render for WorkspaceChrome {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        DocumentTabs::new("documents", &self.tabs_state)
            .with_appearance(DocumentTabsAppearance::Connected)
            .tabs(self.docs.iter().map(|(id, title, icon, dirty, pinned)| {
                DocumentTab::new(id.clone(), title.clone())
                    .icon(*icon)
                    .modified(*dirty)
                    .pinned(*pinned)
            }))
            .selected_value(self.active.clone())
            .on_select(cx.listener(|this, id: &SharedString, _, cx| {
                this.active = id.clone();
                cx.notify();
            }))
            .on_close(cx.listener(|this, id: &SharedString, _, cx| {
                this.docs.retain(|doc| doc.0 != *id);
                if this.active == *id {
                    this.active = this
                        .docs
                        .first()
                        .map(|doc| doc.0.clone())
                        .unwrap_or_default();
                }
                cx.notify();
            }))
            .on_reorder(cx.listener(|this, mv: &TabMove, _, cx| {
                let mut ordered: Vec<_> = this.docs.iter().filter(|d| d.4).cloned().collect();
                ordered.extend(this.docs.iter().filter(|d| !d.4).cloned());
                if mv.from() < ordered.len() && mv.to() < ordered.len() {
                    let doc = ordered.remove(mv.from());
                    ordered.insert(mv.to(), doc);
                    this.docs = ordered;
                    cx.notify();
                }
            }))
            .on_new_tab(cx.listener(|this, _: &(), _, cx| {
                let n = this.docs.len() + 1;
                let id: SharedString = format!("doc-{n}").into();
                this.docs.push((
                    id.clone(),
                    format!("Document {n}").into(),
                    IconName::Document,
                    false,
                    false,
                ));
                this.active = id;
                cx.notify();
            }))
            .context_menu(|tab, _, _| {
                MenuList::new()
                    .entry(MenuItem::new("close", "Close"))
                    .entry(MenuItem::new("pin", if tab.is_pinned() { "Unpin" } else { "Pin" }))
            })
            .all_tabs_menu(true)
    }
}
```

In a tall title bar (following WinUI `TabView` title-bar integration):

```rust
use gpui_fluent_ui::{
    assets::IconName,
    component::{DocumentTab, DocumentTabs, DocumentTabsState, TitleBar},
    theme::ActiveFluentTheme as _,
    *,
};

struct WindowBar {
    tabs_state: Entity<DocumentTabsState>,
}

impl Render for WindowBar {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let strip_bg = cx.fluent().colors.neutral_background_3;
        TitleBar::new().tall().bg(strip_bg).child(
            DocumentTabs::new("window-tabs", &self.tabs_state)
                .in_title_bar()
                .tab(DocumentTab::new("budget", "Q3 budget").icon(IconName::DataBarVertical))
                .tab(DocumentTab::new("photos", "Holiday photos").icon(IconName::Image))
                .selected_value("budget")
                .on_new_tab(|_, _, _| {}),
        )
    }
}
```

With a menu of the open tabs that the application draws itself, call
`DocumentTabsState::reveal` for the tab the user picks. A new selection is
scrolled to anyway, but the tab may be selected already and scrolled out of
view:

```rust
use gpui_fluent_ui::{
    component::{
        Button, DocumentTab, DocumentTabs, DocumentTabsState, Menu, MenuItem, MenuList,
    },
    *,
};

struct Documents {
    tabs_state: Entity<DocumentTabsState>,
    docs: Vec<(SharedString, SharedString)>,
    active: SharedString,
}

impl Documents {
    fn pick(&mut self, id: &SharedString, cx: &mut Context<Self>) {
        self.active = id.clone();
        self.tabs_state.update(cx, |tabs, cx| tabs.reveal(id, cx));
        cx.notify();
    }
}

impl Render for Documents {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut list = MenuList::new();
        for (id, title) in &self.docs {
            let picked = id.clone();
            list = list.entry(
                MenuItem::new(SharedString::from(format!("open-{id}")), title.clone())
                    .radio(*id == self.active)
                    .persist_on_click(false)
                    .on_click(cx.listener(move |this, _, _, cx| this.pick(&picked, cx))),
            );
        }
        div()
            .flex()
            .child(
                DocumentTabs::new("documents", &self.tabs_state)
                    .flex_1()
                    .tabs(
                        self.docs
                            .iter()
                            .map(|(id, title)| DocumentTab::new(id.clone(), title.clone())),
                    )
                    .selected_value(self.active.clone())
                    .on_select(cx.listener(|this, id: &SharedString, _, cx| {
                        this.active = id.clone();
                        cx.notify();
                    })),
            )
            .child(
                Menu::new("open-documents")
                    .trigger(Button::new("open-documents-button").label("Open documents"))
                    .list(list),
            )
    }
}
```

## Variants

### `DocumentTabs`

| What | Builder | Values |
| --- | --- | --- |
| Appearance | `with_appearance(DocumentTabsAppearance)` | `Connected` (default), `Underline` |
| Close-button visibility | `with_close_button_overlay_mode(DocumentTabsCloseButtonOverlayMode)` | `OnPointerOver` (default: selected, hovered or focused tab), `Always` (every closable tab, except where a Connected tab has its unsaved dot) |
| Tabs | `tab(DocumentTab)`, `tabs(impl IntoIterator<Item = DocumentTab>)` | Pinned tabs are always laid out first, before unpinned tabs |
| Selection | `selected_value(impl Into<SharedString>)` | Controlled; matches a tab's id |
| Size | `Sizable` (`small()`, `medium()`, `large()`, `with_size(FluentSize)`) | Unset by default (follows `control_size`); Small uses 24px tabs (28px standalone Connected / 24px Underline) and opens small menus; Large maps to Medium |
| Title-bar layout | `in_title_bar()` | Fills its parent `TitleBar` (`TitleBar::tall()` for Medium, or either `TitleBar::new()` 32px or `TitleBar::tall()` 48px for Small), aligns tabs to the bottom, leaves the strip background transparent so it inherits the bar's fill or translucent backdrop, occludes tabs and buttons from `WindowControlArea::Drag`, and leaves a trailing drag area |
| Compact pinned tabs | `compact_pinned(bool)` | Draws pinned tabs as icon-only squares matching the tab height |
| All-tabs menu | `all_tabs_menu(bool)` | Adds a 24×24 chevron-down button opening a `Menu` of every tab |
| Unsaved dots in the brand colour | `brand_unsaved_marks(bool)` | `true` by default. With `false` each dot has its tab's text colour. Underline tabs have no dot |
| New-tab button | `on_new_tab(Fn(&(), &mut Window, &mut App))` | Shows a subtle `+` button matching the tab height after the tabs; tooltip includes the shortcut bound to `NewTab` when one exists |
| New-tab tooltip | `new_tab_tooltip(impl Into<SharedString>)` | Overrides the default `"New tab"` (or `"New tab (<shortcut>)"`) |
| Tab context menu | `context_menu(Fn(&DocumentTab, &mut Window, &mut App) -> MenuList)` | Wraps each tab in `ContextMenu` (right-click, Control+click on macOS, Shift+F10, Menu key) |
| Events | `on_select(&SharedString)`, `on_double_click(&SharedString)`, `on_close(&SharedString)`, `on_reorder(&TabMove)` | Reordering by drag and keyboard is enabled when `on_reorder` is set |
| Accessible name | `accessibility_label(impl Into<SharedString>)` | Names the `TabList`; defaults to `"Document tabs"` |

Readers: `appearance()`, `close_button_overlay_mode()`, `selection()`,
`is_in_title_bar()`, `is_compact_pinned()`, `has_all_tabs_menu()`,
`has_brand_unsaved_marks()`, `size()`.
`DocumentTabs` is `Styled`.

## Sizes

`DocumentTabs` implements `Sizable` (`small()`, `medium()`, `large()`,
`with_size(FluentSize)`) and follows `control_size` when no size is set.
Explicit sizing wins, and `DocumentTabs::size(&tabs)` returns
`Option<FluentSize>` (`None` when following `control_size`). Neither WinUI
`TabView` nor Fluent UI React defines a Large document-tab tier, so
`FluentSize::Large` resolves to `Medium`. Both the all-tabs `Menu` and per-tab
`ContextMenu` inherit the strip's resolved size. A per-tab [`MenuList`](menu.md#sizes)
with an explicit size keeps that size.

| part | Medium (default) | Small (`FluentSize::Small`) | Precedent |
| --- | --- | --- | --- |
| tab height | 32px | 24px (`FluentSize::Small.control_height()`) | The Small control height. WinUI [`TabViewItemMinHeight`](https://github.com/microsoft/microsoft-ui-xaml/blob/fb90d0f27af15b34baad229ce683f9209927afee/controls/dev/TabView/TabView_themeresources.xaml#L242-L246) is 32px. |
| strip height (Connected, standalone) | 40px (32 + `spacingVerticalS` 8px) | 28px (24 + `spacingVerticalXS` 4px) | `spacingVerticalXS` top inset matching `MenuBar::small()` |
| strip height (Connected, `in_title_bar()`) | fills 48px `TitleBar::tall()` (16px above tabs) | fills 32px `TitleBar::new()` (8px above tabs) or 48px `TitleBar::tall()` (24px above tabs); `DRAG_AREA` starts below the 4px inset and is at least 40px wide | `docs/components/title_bar.md` window chrome rules |
| strip height (Underline) | 32px | 24px | Matches tab height |
| tab title | `body_1` (14/20; Underline selected semibold) | `caption_1` (12/16; Underline selected semibold, width reserved) | Small control typography and WinUI’s 12px `TabViewItemHeaderFontSize` |
| tab icon | 16 × 16 | 16 × 16 | `Tag::small` / `Menu::small` 16px glyph |
| status icon | 16 × 16 | 16 × 16 | As the tab icon |
| trailing square (close / unsaved / pin) | 24 × 24 (`Dismiss16` 16px, dot 8px, `Pin12` 12px) | 20 × 20 (`FluentSize::Small.icon_size()`, `Dismiss12` 12px, dot 8px, `Pin12` 12px) | A 20px square leaves 4px of the tab height for the surrounding chrome |
| compact pinned tab | 32 × 32 | 24 × 24 | Square of tab height |
| new-tab button (`+`) | `Button::subtle().medium()` (32 × 32, `Add` 16px) | `Button::subtle().small()` (24 × 24, `Add` 16px) | `Button::small()` icon-only |
| scroll & all-tabs buttons | `Button::subtle().small()` (24 × 24) | `Button::subtle().small()` (24 × 24) | Already on the 24px control tier |
| Connected separator | 1 × 16 (`spacingVerticalL`) | 1 × 12 (`spacingVerticalM`) | Half tab height, matching `StatusBar` separator |
| Connected top corners | `borderRadiusXLarge` (8px) | `borderRadiusLarge` (6px) | Scaled for 24px height; focus ring matches |
| tab padding & internal gap | Connected 8 / 4 (or 8); Underline 6 / 4 (or 6); gap 6; indicator inset 6 | Connected 6 (`s_nudge`) / 2 (`xxs`, or 6); Underline 4 (`xs`) / 2 (`xxs`, or 4); gap 4 (`xs`); indicator inset 4 (`xs`) | Fluent compact horizontal spacing ramp |
| all-tabs `Menu` & per-tab `ContextMenu` | `Menu::medium()` (32px rows) | `Menu::small()` (24px rows) | Parent-to-child size propagation |
| dragged tab preview | 32px tall, `body_1` | 24px tall, `caption_1` | Matches strip tier |

These are the heights at the ordinary text size. When text is scaled, a tab
is as tall as its title's line height plus the padding above and below it (6px
at Medium, 4px at Small), so the title never meets the selection indicator: at
200% that is 52px and 40px. The strip, compact pinned tabs, the dragged tab
preview and a [Dock](dock.md)'s tabs follow. Icons, close buttons, dots and
the strip's own buttons keep their size, centred. A `TitleBar` that holds the
strip grows with it.

### `DocumentTab`

| What | Builder | Values |
| --- | --- | --- |
| Identity and title | `DocumentTab::new(id, title)` | `id` is reported by events; `title` is shown and announced |
| Icon | `icon(impl Into<Icon>)`, `selected_icon(impl Into<Icon>)` | 16×16 leading glyph |
| Unsaved state | `modified(bool)` | Adds `"Modified"` to the accessible description and the all-tabs menu. A Connected tab shows an 8px filled circle at rest, which becomes the close button on hover; an Underline tab [shows nothing](#unsaved-changes-on-underline-tabs) |
| Pinned state | `pinned(bool)` | Sorted before unpinned tabs; shows the 12px pin glyph; cannot be closed until unpinned; adds `"Pinned"` to the accessible description |
| Compact pinned | `compact(bool)` | Draws this pinned tab as an icon-only square of the tab height |
| Closable | `closable(bool)` | `true` by default; `false` hides the close button and ignores middle-click and Delete |
| Status icon | `status_icon(impl Into<Icon>, impl Into<SharedString>)` | One 16×16 glyph after the title, for a state such as read-only. The label says what the glyph means; it joins the accessible description and the all-tabs menu |
| Tooltip | `tooltip(impl Into<SharedString>)` | Shown beside the tab on hover or keyboard focus (for example, a document summary or location) |
| Accessible name | `accessibility_label(impl Into<SharedString>)` | Overrides `title` as the screen reader name |

Readers: `id()`, `title()`, `is_modified()`, `is_pinned()`, `is_compact()`,
`is_closable()`, `tooltip_text()`, `status_icon_label()`.

### Marking tabs

A document can have a state that the title does not say:

```rust
use gpui_fluent_ui::{
    assets::IconName,
    component::{DocumentTab, DocumentTabs, DocumentTabsState},
    *,
};

fn marked_tabs(state: &Entity<DocumentTabsState>) -> DocumentTabs {
    DocumentTabs::new("documents", state)
        .tab(
            DocumentTab::new("budget", "Q3 budget")
                .modified(true)
                .status_icon(IconName::LockClosed, "Read-only"),
        )
        .selected_value("budget")
}
```

A screen reader describes that tab as "Modified. Read-only", and the all-tabs
menu lists it as "Modified · Read-only". A blank label is left out of both, and
then nothing but the glyph says what is meant.

- A status icon with a colour of its own (`Icon::with_color`) keeps it in every
  state. In high contrast it has the colour of the tab's icon instead.
- The square of a compact pinned tab has no room for the status icon, whose
  label is still announced and listed.
- The unsaved dot of a Connected tab has the brand colour.
  `DocumentTabs::brand_unsaved_marks(false)` gives it the text colour of its tab.

### Unsaved changes on Underline tabs

An Underline tab with unsaved changes looks like one without: it has no dot, and
its close button stays where it is. A screen reader still describes it as
"Modified", and so does the all-tabs menu. To show the changes on the tab, give
it a status icon in place of `modified`:

```rust
use gpui_fluent_ui::{
    assets::IconName,
    component::{DocumentTab, Icon},
    *,
};

fn budget_tab(has_changes: bool) -> DocumentTab {
    let tab = DocumentTab::new("budget", "Q3 budget");
    if has_changes {
        let dot = Icon::new(IconName::Circle12Filled).with_edge(px(8.));
        tab.status_icon(dot, "Modified")
    } else {
        tab
    }
}
```

The tabs of a [dock](dock.md#status-icons) are Underline tabs. There
`DockPanel::status_icon` gives a panel's tab its icon.

### Actions

The application binds these per platform (for example `ctrl-tab` / `ctrl-w` /
`ctrl-t` / `ctrl-1` on Windows and Linux; `cmd-shift-]` / `cmd-w` / `cmd-t` /
`cmd-1` on macOS). `gpui_fluent_ui::init` binds `ctrl-shift-pageup` and
`ctrl-shift-pagedown` inside the strip to `MoveTabLeft` and `MoveTabRight`.

| Action | Effect |
| --- | --- |
| `NextTab` | Selects the next tab (wrapping) |
| `PreviousTab` | Selects the previous tab (wrapping) |
| `CloseTab` | Closes the focused (or selected) tab if closable and not pinned |
| `MoveTabLeft` | Moves the focused (or selected) tab one slot toward the start within its pinned/unpinned group |
| `MoveTabRight` | Moves the focused (or selected) tab one slot toward the end within its pinned/unpinned group |
| `ActivateTab(usize)` | Selects the tab at that zero-based visual index if it exists |
| `NewTab` | Calls `on_new_tab`; its keybinding is also read for the new-tab button's tooltip |

## Behaviour

**Selection and pointer.** Clicking a tab selects it (`on_select`).
`on_select` is also called when the user chooses the selected tab again, by
any way there is to choose one.
Double-clicking the same tab fires `on_double_click` with its id, once for
every second click of a run of quick clicks. The first click of the pair
selects the tab; with `on_double_click` set, the second does not call
`on_select` again. Double-clicking the close
button or the empty strip does not fire it (in `in_title_bar()` mode,
double-clicking the trailing `DRAG_AREA` does what double-clicking the title
bar does on the platform: it maximises or restores the window on Windows and
Linux, and on macOS follows the user's title-bar setting). Clicking a tab's close button or
middle-clicking the tab closes it (`on_close`) if it is
closable and not pinned, unless the strip's edge cuts the start of its title
(see below). Clicking the close button stops the press so it
never selects the tab or starts a drag. By default
(`DocumentTabsCloseButtonOverlayMode::OnPointerOver`), the close button is
shown on the selected tab and revealed on hover, keyboard focus or press on
unselected tabs; `DocumentTabsCloseButtonOverlayMode::Always` keeps it visible
on every closable tab, apart from the cut tabs below, without changing tab
widths, truncation or overflow.
Modified Connected tabs always show the unsaved dot at rest and swap it for the
close button on hover.

**Tabs cut by the edge.** Scrolling can leave a tab with the start of its title
out of view, on the side the strip reads from. Its close button or pin is then
neither drawn nor under the pointer, and its room stays empty, so nothing moves:
a press cannot close a document whose name is out of view. A press there selects
the tab like a press anywhere else on it, which scrolls it into view.
Middle-clicking such a tab scrolls it into view instead of closing it. An
unsaved dot stays, also on hover. A tab cut at its other end, with the start of
its title in view, keeps its button. So does a tab in a strip too narrow to show
any of its title. The keyboard, `CloseTab` and a screen reader close a cut tab
as they close any other. The tab's context menu does not change either: what an
item in it does is up to the application.

**Pinned tabs.** Pinned tabs are always laid out before unpinned tabs while
keeping each group's relative order. Reordering keeps pinned tabs within the
pinned group and unpinned tabs within the unpinned group.

**Overflow.** When tabs exceed the strip's width, the list scrolls
horizontally by wheel (vertical wheel deltas scroll horizontally too) and
reveals 24×24 chevron buttons at the start and end. Selecting or focusing a
tab scrolls it into view. A visible selection stays in view when the strip
or its tabs change: when the overflow buttons appear, the strip resizes, the
text scale or the layout direction changes, tabs are reordered, or a title,
icon or close button comes, goes or grows. If you scrolled away from the
selection, by wheel, trackpad or scroll button, such a change leaves the
strip where you scrolled it, within the new scroll range. A new selection is
always scrolled to. So is a tab the user chooses by click, key, action or the
all-tabs menu, even if it is selected already or the application does not
select it. A tab that is all in view stays where it is.
`DocumentTabsState::reveal(id, cx)` scrolls to a tab in the same way for the
application. It does not select the tab, move focus or call `on_select`. The
strip scrolls when it is next drawn, so the tab may be one added in the same
update, or the strip may not have been drawn yet. An id that is not among the
tabs by then is forgotten. Under a right-to-left layout direction, the strip, tab internals
(icon, title, close/pin/unsaved slot), new-tab button and
all-tabs button mirror right-to-left, and an overflowing strip starts at the
right edge and scrolls leftward. Each scroll button announces the direction
its arrow points. In RTL the start button announces right and the end button
announces left.

In a narrow strip, tabs shrink to the space left beside the buttons and
the title bar’s drag area. The title shortens with an ellipsis. If even the
icon, close button and padding cannot fit, the tab keeps that minimum width
and the viewport clips it. The scroll buttons disappear once the tabs fit
without them.

Hovering a tab or scrolling the strip redraws the view that contains it.
Other cached views can keep their contents. GPUI still refreshes the
window for a button press or release and when focus moves.

**Reordering and external drops.** When `on_reorder` is set, dragging a tab
within its own strip shows a 2px brand insertion line at the target slot and
emits a `TabMove` (`id()`, `from()`, `to()`) on drop. Tabs only reorder within
their own strip, and a strip without `on_reorder` cannot be dragged.

While a tab is dragged, the drag carries a public `TabDrag` payload with
`strip_id()` and `tab_id()`. Any element outside the strip can accept drops
with `on_drop::<TabDrag>` (and highlight with `drag_over::<TabDrag>`) without
reordering the strip. If a tab closes while it is being dragged, the strip
ignores a drop back onto itself, and an external target should check that
`tab_id()` is still open:

```rust
use gpui_fluent_ui::{component::TabDrag, *};

fn drop_target(on_tab: impl Fn(&ElementId, &SharedString) + 'static) -> impl IntoElement {
    div()
        .id("drop-target")
        .on_drop(move |drag: &TabDrag, _, _| on_tab(drag.strip_id(), drag.tab_id()))
}
```

**Title bar.** With `in_title_bar()`, the strip leaves its background
transparent so it inherits the `TitleBar`'s fill or translucent backdrop, each
tab and button occludes the title bar's `WindowControlArea::Drag` region and
stops presses that would drag the window or open the system menu, while the
trailing `DRAG_AREA` stays draggable and double-clicks to maximise.

## Keyboard and accessibility

- `Role::TabList` on the scrollable tab row, horizontal orientation, with
  `aria_size_of_set` set to the number of tabs and one roving tab stop (the
  focused tab, else the selected tab, else the first tab).
- Each tab is `Role::Tab` with `aria_selected`, zero-based
  `aria_position_in_set`, its title as `aria_label`, and `"Modified"`,
  `"Pinned"`, or `"Pinned, Modified"` as `aria_description` when applicable.
  The label of its status icon follows, and then a tooltip that says more than
  the title.
- Each close button is `Role::Button` named `"Close <title>"` and is not a
  tab stop (keyboard users close the focused tab with `Delete`—or `Backspace`
  on macOS—or `CloseTab`). A screen reader finds it, and can press it, also
  where the strip's edge leaves it undrawn or the tab is scrolled out of view.
- **Keys while a tab is focused:**
  - `Left` / `Right` move focus and select (automatic activation, mirroring
    reading direction in RTL) and wrap at the ends;
  - `Home` / `End` jump to the first / last tab and select it;
  - `Enter` / `Space` choose the focused tab when the key is let go, as a click
    does: `on_select` is called once, however long the key is held;
  - `Delete` (or `Backspace` on macOS, matching the physical Delete key) closes
    the focused tab when closable and not pinned;
  - `Ctrl+Shift+PageUp` / `Ctrl+Shift+PageDown` move the focused tab within
    its group;
  - `Shift+F10` and the `Menu` key open the tab's context menu under the tab
    through [ContextMenu](contextmenu.md).
- The scroll buttons, new-tab button and all-tabs button are standard
  [Button](button.md) controls outside the `TabList`, each with an accessible
  name.

## Design decisions

- **Medium tabs are 32px tall in a 48px `TitleBar::tall()`.** WinUI `TabView` in a
  title bar leaves draggable space above the tabs, and `TitleBar::tall()` is
  48px (`TITLE_BAR_TALL_HEIGHT`) until scaled text needs more. A standalone `Connected` strip is
  40px tall (`spacingVerticalS` 8px + 32px tab), while `in_title_bar()` fills
  the bar's 48px height and aligns the tabs to the bottom, leaving 16px of
  draggable space above them (at least 8px in any shorter custom-height title
  bar).
- **Connected unselected hover uses `colorNeutralBackground3Hover`.** In the
  Light theme `colorSubtleBackgroundHover` and `colorNeutralBackground3` are
  both `#f5f5f5`, making a subtle hover invisible on the Connected strip;
  stepping to `colorNeutralBackground3Hover` / `Pressed` keeps hover and press
  distinct in all three themes.
- **Selected `Connected` tab carries `colorTransparentStroke`.** In Light and
  Dark themes `colorTransparentStroke` is transparent; in High Contrast both
  `colorNeutralBackground1` and `colorNeutralBackground3` are black, so the
  1px top, left and right stroke keeps the active tab distinct without
  changing Light or Dark.
- **Title-bar `all-tabs` sits on the tab band before `DRAG_AREA`.** Keeping
  `+` immediately after the last tab (WinUI `TabView` / Windows 11 Terminal
  convention) and placing `all-tabs` beside it before the trailing drag region
  aligns every strip control to the tab row and cleanly separates them
  from the 48px window caption buttons. In standalone strips (and in Dock) a
  flexible spacer anchors `all-tabs` at the far trailing edge while `+` still
  hugs the last tab.
- **A single tab shrinks rather than overflowing.** When a strip holds one tab
  in a narrow container (such as a split Dock pane at 640px), the tab drops its
  100px minimum and truncates with an ellipsis instead of spawning 48px of
  scroll buttons that would crush the label.
- **Roving tabindex is owned here, not by `gpui_kit::base::Tabs`.** Base's
  `Tabs` currently has two upstream accessibility issues recorded in
  `apps/gallery/tests/accessibility/exceptions.txt` (one-based
  `aria_position_in_set` and `aria_size_of_set` placed on each tab rather
  than on the container), and implements manual rather than automatic
  activation. Owning roving tabindex in `DocumentTabsState` (as `DockSkin`
  already does) gives exact zero-based AccessKit positions, container
  `aria_size_of_set`, automatic activation on arrows, `Delete` to close and
  `Ctrl+Shift+PageUp`/`PageDown` to reorder with zero accessibility
  exceptions.
- **All-tabs menu uses `MenuItem::sub_text` for modified and pinned state.**
  `MenuItem::shortcut` writes `aria_keyshortcuts`, which is for keyboard
  shortcuts; `"Modified"` and `"Pinned"` are shown as `sub_text` instead, and
  the active tab carries a radio check mark (`MenuItem::radio`).
- **`selected_value` and `selection()` follow the library's naming rule.**
  Every controlled selector in `gpui-fluent-ui` uses `selected_value` and
  `selection()`, reserving `selected(bool)` for `Selectable`.
- **Status icons are an option beyond WinUI's `TabView`.** The icon follows the
  title, so that titles stay in line.
- **Unsaved dots have the brand colour**, so that they stand out from the
  titles. `brand_unsaved_marks(false)` gives them the text colour. Underline
  tabs, which sit inside a pane, have none.
- **Reordering stays within one strip.** Per the desktop tier's scope, moving
  tabs between panes, docks or windows is left to the application and to the
  later Dock integration batch.

## High Contrast on rows

On highlighted tabs in the underline appearance, the hover and selection
bars take the tab foreground.
