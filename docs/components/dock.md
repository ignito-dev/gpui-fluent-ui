# Dock

A dock area holds panel groups in splits and supports docks on the left,
right, and bottom. Use it for an adjustable workspace whose layout the
application can save between sessions.
For a fixed set of views switched by tabs, use `TabList`.

![A dock area with a side dock and a centre of tabs](images/dock.png)

## Appearance

Dock uses the [DocumentTabs Underline appearance](documenttabs.md#parts-and-tokens)
for its tab strip. The strip stays in the panel group.

| Dock part | Fluent token | Size |
| --- | --- | --- |
| Tab bar surface and divider | `colorNeutralBackground2`, `colorNeutralStroke2`, `strokeWidthThin` | 1px divider |
| Split divider and dock edge | `colorNeutralStroke2`; `colorNeutralStroke1Hover` under the pointer, `colorCompoundBrandStroke` while held | `strokeWidthThin` |
| Panel surface | `colorNeutralBackground1` | Fills the group |
| Maximize / Restore | Small subtle Button, small icon | 24px button, 16px icon |
| Drag preview | `colorNeutralBackground1`, `colorNeutralStroke1`, `borderRadiusMedium`, `shadow16`; Medium: `spacingHorizontalSNudge` gap, `body_1`; Small: `spacingHorizontalXS` gap, `caption_1` | 32px tall at Medium, 24px tall at Small, max 240px wide, 4px radius (follows the dock's [size tier](#tab-size) and the text scale with the tab strip) |

## Usage

A panel is a view that implements two traits: Base's `Panel`, which gives
the name a saved layout knows it by and what it allows, and this library's
`DockPanel`, which gives what its tab shows. Wrap each panel with
`dock::panel(entity)` before handing it to a layout.

```rust
use gpui_fluent_ui::{
    component::dock::{self, DockArea, DockLayout, DockPanel, DockPlacement, Panel, PanelEvent},
    *,
};

struct Library {
    focus: FocusHandle,
}

impl Panel for Library {
    fn panel_name(&self) -> &'static str {
        "library"
    }
}

impl DockPanel for Library {
    fn title(&self, _: &App) -> SharedString {
        "Library".into()
    }
}

impl EventEmitter<PanelEvent> for Library {}

impl Focusable for Library {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for Library {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().track_focus(&self.focus).size_full().child("Library")
    }
}

struct Workspace {
    area: Entity<DockArea>,
}

impl Workspace {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let library = cx.new(|cx| Library { focus: cx.focus_handle() });
        let side = cx.new(|cx| Library { focus: cx.focus_handle() });
        let area = cx.new(|cx| dock::dock_area("workspace", Some(1), window, cx));
        area.update(cx, |area, cx| {
            area.set_center(
                DockLayout::tabs().panel_view(dock::panel(library), cx),
                window,
                cx,
            );
            area.set_dock(
                DockPlacement::Left,
                DockLayout::tabs().panel_view(dock::panel(side), cx),
                window,
                cx,
            );
            area.set_dock_size(DockPlacement::Left, px(240.), window, cx);
        });
        Self { area }
    }
}

impl Render for Workspace {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        // The area fills its parent: the box sizes it.
        div().size_full().child(self.area.clone())
    }
}
```

`dock::dock_area(id, version, window, cx)` is Base's `DockArea::new` with
the Fluent skin installed. Everything else is upstream's `DockArea`:
`set_center`, `set_dock`, `add_panel_view`, `move_panel`, `select_panel`,
`toggle_dock`, `set_dock_size`, `center_min_size`, `set_center_min_size`,
`set_zoomed_in`, `set_locked`, `dump` and `load`. `DockLayout::h_split()`,
`v_split()` and `tabs()` describe a layout.

## Tab size

The tab strips follow the application's `control_size`. Give a dock its own
size tier to keep it at another density. `DockSkin` is `Sizable`, so build the
skin yourself in place of calling `dock::dock_area`:

```rust,ignore
let mut skin = None;
let area = cx.new(|cx| {
    let small = Rc::new(DockSkin::new(cx.weak_entity()).small());
    skin = Some(small.clone());
    DockArea::new("workspace", Some(1), window, cx).with_renderer(small)
});
```

Keep the `Rc<DockSkin>` if the size can change while the dock is open.
`DockSkin::set_size(Option<FluentSize>, cx)` changes it and redraws the dock,
and `DockSkin::size()` reads it. `None` follows `control_size`.

The size reaches every tab strip in the area and the drag preview. Tabs are
24px tall at Small and 32px at Medium and Large, and both grow with the text
scale. The Maximize button is always 24px. Panels keep their own sizes.

## Panels and layouts

- `DockPanel::title(&self, &App) -> SharedString` is the tab's label and the
  panel's accessible name. `DockPanel::icon(&self, &App) -> Option<Icon>`
  puts a glyph before it, and has no glyph by default.
- `dock::panel(entity)` returns the `Arc<dyn PanelView>` that
  `DockLayout::panel_view` and `DockArea::add_panel_view` take.
  `dock::panel_title(&panel, cx)` reads the title back. A panel given through
  `DockLayout::panel` or `DockArea::add_panel` without the wrapper still
  docks, drags and is saved, but its tab shows its `panel_name`.
- To restore a saved layout, register a builder for each panel name before
  `load`: `dock::register_panel(cx, "library", |_, _, cx| dock::panel(cx.new(..)))`.
- Subscribe to the area for `DockEvent::LayoutChanged` to save the layout. It
  fires on every edit and when a dock resize changes a dock's size or open state.
- Use `DockArea::center_min_size` / `set_center_min_size` to read or adjust the
  minimum space reserved for the center region during dock-edge drags (defaults
  to `PANEL_MIN_SIZE` on each axis; runtime-only and not persisted).
- A tab has a close button when Base says the panel may be closed
  (`Panel::closable`, and not the last group of a dock), and the group a
  maximize button when the shown panel is `Panel::zoomable`.
- A closed dock leaves nothing on screen. The application offers the way
  back with `DockArea::toggle_dock`.
- When tabs overflow, the strip shows scroll buttons. **All tabs** lists
  every visible tab in the group and scrolls the selected tab into view. A tab
  whose title starts past the edge of the strip has no close button until it is
  scrolled into view; see
  [tabs cut by the edge](documenttabs.md#behaviour).
- Implement `DockPanel::modified` to say that a panel has unsaved changes. Its
  tab is described as "Modified" to a screen reader and in the **All tabs** menu,
  but shows no dot, as no
  [Underline tab](documenttabs.md#unsaved-changes-on-underline-tabs) does. The
  usual close rules still apply.
- Implement `DockPanel::status_icon` to put a glyph after the title, for a state
  such as read-only or unsaved. See [Status icons](#status-icons).
- Implement `DockPanel::tab_context_menu` to supply a `MenuList` for that
  panel. The default list is empty.

### Status icons

`DockPanel::status_icon(&self, &App) -> Option<(Icon, SharedString)>` gives the
glyph and what it says in words, and gives none by default. The tab shows it as
[a document tab does](documenttabs.md#marking-tabs), and the words join the tab's
accessible description and its entry in the **All tabs** menu. The preview under
the pointer while a tab is dragged shows the title and `icon` only.

To show unsaved changes on the tab, return a dot in place of implementing
`modified`:

```rust,ignore
impl DockPanel for Budget {
    fn title(&self, _: &App) -> SharedString {
        "Q3 budget".into()
    }

    fn status_icon(&self, _: &App) -> Option<(Icon, SharedString)> {
        self.has_changes.then(|| {
            let dot = Icon::new(IconName::Circle12Filled).with_edge(px(8.));
            (dot, "Modified".into())
        })
    }
}
```

Call `cx.notify()` on the panel when the answer changes. If the dock is inside a
cached view, notify the `DockArea` as well: GPUI draws a cached view again only
for what is on screen in it, and a panel behind another tab is not.

## Keyboard and accessibility

A group's strip is `Role::TabList`. Each tab is `Role::Tab`, named by its
title, with whether it is selected and its position in the set. The region
under the strip is `Role::TabPanel`, named by the shown tab's title. A close
button is a `Role::Button` named "Close" and the title, and is not a tab
stop. The maximize button is a `Role::Button` named "Maximize" or "Restore".

| Key | Does |
| --- | --- |
| Tab | Enters the strip on its selected tab and leaves on the next press |
| Left, Right, Home, End | Move focus and select a tab |
| Enter, Space | Activate the focused tab |
| Delete | Close the focused tab if the panel may be closed |
| Ctrl+Shift+PageUp / PageDown | Move the focused tab within its unlocked group and scroll it into view in either layout direction |
| Shift+F10 / Menu | Open the focused tab's context menu, when supplied |

Clicking a tab moves focus into its panel. Middle-click closes a closable
tab. A supplied context menu also opens on right-click or Control+click on
macOS. The application can
bind additional shortcuts through `DockArea`.

Dividers and dock edges are resized with the pointer. The drop outline and
drag preview are visual only.

The dock normally caches panel views so GPUI can reuse an unchanged panel.
GPUI 0.3.0 leaves a reused view out of that frame's accessibility tree and
reports focus inside it as focus on the window. While
`Window::is_a11y_active()` is true, the dock draws each shown panel once
per frame. Caching resumes when the flag becomes false. On macOS and
Windows, GPUI 0.3.0 can keep the flag set for the rest of the window's
lifetime after assistive technology connects.

A panel that renders a `List`, a `Tree` or a `DataGrid` need not observe
its state. A `List` and a `Tree` tell the view that drew them when their
state changes, by a key, a press or a call from the application, and the
cached panel is drawn again; a `DataGrid` tells the view that drew it for
each key, press and column drag it takes. State of the application's own
that a panel draws is still the panel's to observe: call `cx.notify()` on
the panel when it changes, or the cached panel keeps showing the old value.

## Upstream and this library

The dock is GPUI Kit's `gpui_base::dock`, and none of it is rebuilt: the
layout tree, the tab groups, dragging a tab onto another group or an edge,
resizing splits and docks, zoom, and saving and loading a layout are
upstream's. Base paints none of it; it asks a renderer for each frame, tab
bar, divider and drop indicator. This library's `DockSkin` draws the workspace chrome from the Fluent
theme and delegates the tab strip to DocumentTabs. The 1px box of a divider, the 100px least size of a split's slot and the
drop outline's box are Base's.

Unlike upstream's skin, a closed bottom dock keeps no tab bar, the drop
outline does not spring from one target to the next, and a held divider
shows no pill: its line turns the brand colour. Fluent UI React has no dock,
so there is no reference to compare it with.
