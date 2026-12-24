# Components restyled from upstream

Charts, the virtual list, the dock and the code editor are GPUI Kit's, not
rebuilt here: this project gives them Fluent's look from its own tokens and
leaves their behaviour where it was. Fluent UI React has none of the four, so
there is no reference case for any of them. What stands in for the reference
suite is one page each in the gallery (`apps/gallery/src/pages/upstream/`),
picture tests (`apps/gallery/tests/upstream_pictures.rs`) and the behaviour
tests in `crates/fluent-components/tests/`.

```sh
cargo test -p fluent-gallery --test upstream_pictures
UPSTREAM_PICTURES=target/upstream-pictures cargo test -p fluent-gallery --test upstream_pictures   # writes the pictures
```

## Virtual list

A list that builds only the items in view, however many it has, with the
Fluent scrollbar over it. The virtualization is `gpui_base::VirtualList`,
untouched; `VirtualList` here is that element and Base's `Scrollbar` drawn in
`colorScrollbarOverlay`, in one frame.

```rust
use std::rc::Rc;

use gpui_fluent_ui::component::virtual_list::{ScrollStrategy, ScrollbarMode};
use gpui_fluent_ui::component::{VirtualList, VirtualListScrollHandle};
use gpui_fluent_ui::{Context, IntoElement, Pixels, Render, Size, Window, div, px, size};

struct Inbox {
    /// The size of every row, known up front: the list never builds a row to
    /// measure it.
    sizes: Rc<Vec<Size<Pixels>>>,
    scroll: VirtualListScrollHandle,
}

impl Render for Inbox {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().h_96().child(
            VirtualList::vertical(
                "inbox",
                cx.entity(),
                self.sizes.clone(),
                &self.scroll,
                |_inbox, range, _window, _cx| {
                    range.map(|ix| div().h(px(36.)).child(format!("Row {ix}"))).collect()
                },
            )
            .scrollbar_mode(ScrollbarMode::Always)
            .accessibility_label("Inbox"),
        )
    }
}
```

- The view keeps two things: the sizes (`Rc<Vec<Size<Pixels>>>`, one entry
  per item; only the height counts in a vertical list, only the width in a
  horizontal one) and the `VirtualListScrollHandle`. Build the sizes once and
  replace the `Rc` when the items change, not on every frame.
- `VirtualList::horizontal` is the same list along the other axis.
- The list fills its parent: give the parent a height (a width, for a
  horizontal list).
- `scroll.scroll_to_item(ix, ScrollStrategy::Top | Center)` and
  `scroll.scroll_to_bottom()` scroll it; call `cx.notify()` after. The handle
  derefs to GPUI's `ScrollHandle`, so `offset()` and `set_offset()` are there
  too.
- `.gap(..)` and padding given to the list go around and between the items,
  inside the scrolled content. Everything else styles the frame.
- `scrollbar_mode` is Base's: `Scrolling` (the default: the thumb shows while
  the list scrolls and fades), `Hover`, `Always`.
- For a scrollbar somewhere else, or a list laid out by hand, upstream's own
  pieces are re-exported from the same module: `v_virtual_list`,
  `h_virtual_list`, and `virtual_list::scrollbar_styles(cx)` to give Base's
  `Scrollbar::styles` the Fluent thumb.

**Accessibility.** With `accessibility_label` the frame is a `List` with that
name; without one it is not in the tree. The rows are the caller's elements
and carry whatever role and name the caller gives them (`ListItem`, usually).
Only the rows in view exist, so only they are in the tree: the list does not
report how many items it has or where a row is among them. The scrollbar is
not in the tree and takes no keyboard focus; the list scrolls by wheel, by
dragging the thumb and through the handle, and has no keys of its own. Arrow
keys, Home, End and a selection are the caller's to add (as `tasks.rs` in the
Planner does for its own list).

**What the theme cannot reach.** Nothing: the thumb's colour, width, inset
and radius are all per-instance styles on Base's `Scrollbar`. How long the
thumb stays after the last scroll (two seconds, `gpui-base/src/scrollbar.rs:37`)
and its fade are Base's defaults. Base's theme can carry a `ScrollbarMotion`
that changes them for every scrollbar in the application
(`gpui-base/src/theme.rs:81`); this project's theme projects none, so the
list's thumb moves as every other scrollbar in the application does.

## Charts

Bar, line, area, pie and donut charts, and upstream's candlestick, radar and
Sankey charts with them. The chart types are GPUI Kit's styled layer's
(`gpui_component::chart`), re-exported untouched: scales, shapes, axes, the
hover and its tooltip, the draw-in. They read every colour from the styled
layer's own theme, so this project keeps that theme a projection of the
Fluent one, and adds what upstream has no notion of: Fluent's series
colours, rise and fall colours and area fills, a legend, and three charts of
its own built on GPUI Kit's plotting shapes, `StackedBarChart`, `Sparkline`
and `GaugeChart`. `docs/components/chart.md` documents all of them.

Charts are the one thing here that compiles the styled layer, so they are
behind a feature:

```toml
gpui-fluent-ui = { version = "=0.3.2-alpha", features = ["charts"] }
```

```rust
use gpui_fluent_ui::component::chart::{BarChart, Legend, PieChart, series_color, series_fill};
use gpui_fluent_ui::{App, IntoElement, ParentElement, SharedString, Styled, div};

#[derive(Clone)]
struct Month {
    name: SharedString,
    done: f64,
}

fn completed(months: Vec<Month>, cx: &App) -> impl IntoElement {
    let fill = series_fill(0, cx);
    // A chart fills its parent: the box sizes it.
    div().w_96().h_56().child(
        BarChart::new(months)
            .id("completed")
            .name("Completed")
            .band(|month: &Month| month.name.clone())
            .value(|month: &Month| month.done)
            .fill(move |_, _, _, _| fill)
            .value_axis(true)
            .grid_dashed(false)
            .accessibility_label("Tasks completed by month"),
    )
}
```

- `fluent_components::init` (so `gpui_fluent_ui::init`) installs the projection
  and re-projects on every change of the Fluent theme, appearance or brand.
  Do not call `gpui_component::init`, `Theme::change` or `Theme::update`: they
  replace Base's theme with the styled layer's own and undo the Fluent
  projection of it.
- `series_color(index, cx)` is the colour of series `index`: the brand colour
  first, then seven hues of the shared palette (berry, teal, brass, purple,
  dark orange, green, cornflower), each with 3:1 contrast against the
  background in the light and dark themes. A chart given no colour draws in
  the first. `series_fill(index, cx)` is the same as a fill, for
  `BarChart::fill` and a legend's swatch; `area_fill(index, cx)` is the
  translucent fill under a curve, for `AreaChart::fill` and `RadarChart::fill`.
  `bullish_color(cx)` and `bearish_color(cx)` are a candlestick's rise and
  fall, for its legend.
- **High contrast has three inks**, not eight hues: every palette colour is
  the one highlight there. `series_color` gives the highlight, the text colour
  and the link colour and then repeats; `series_fill` hatches the second three
  so six fills differ, and `area_fill` is a hatch rather than a translucent
  ink. Name the series in a `Legend` and in the tooltip rather than leaving
  colour to tell them apart. A line and a pie slice take a plain colour and
  cannot be hatched.
- `Legend::new(id).item(LegendItem::new(name, fill))`, or
  `.items([LegendItem::new(name, fill).value("12")])`; `.vertical()` stacks
  it, and `LegendItem::shape(LegendShape::Line)` or `Circle` matches the
  swatch to a line or points. Upstream has no legend; this one is static.
- A donut is `PieChart::inner_radius_ratio(0.6)`.
- Upstream's grid is dashed unless told otherwise; Fluent's is solid, so pass
  `.grid_dashed(false)`.
- Upstream's bar, line, area and pie charts are one series each. Upstream has
  no stacked or grouped bar and no chart of several lines; `StackedBarChart`
  shows the parts of a whole.
- `chart::plot` is upstream's plotting module, for the types a builder takes
  (`plot::AxisLabelPlacement`, `plot::shape::BarAlignment`).

**Accessibility.** A chart with `accessibility_label` is one `Image` with
that name; without it the chart is not in the tree. Nothing inside it is: no
bar, point or slice has a node, a value or a place in a set, the tooltip is
not announced, and a chart takes no keyboard focus, so the hover and its
tooltip are pointer-only. Put the numbers a chart shows in text beside it, or
in a table, for anyone who cannot use the pointer. `Legend` is a `List` named
"Legend" (or `accessibility_label`) of `ListItem`s named by their series and
value, each with its position in the set.

**What the theme cannot reach.** In `gpui-component` 0.13.0:

| what | where | what is drawn |
| --- | --- | --- |
| the tooltip's shadow | `src/styled.rs:59-74`, used by `popover_style` at `src/styled.rs:192` | shadcn's two layers of black at 10%, and a 1px ring of the text colour, not `shadow8` and a transparent stroke |
| the tooltip's padding and minimum width | `src/plot/tooltip.rs:593`, `:591` | 8px all round and 150px, not Fluent's 4px 11px 6px |
| the tooltip's text size | `src/plot/tooltip.rs:563` | 12px, which is Caption 1's size; the line height is the window's |
| a tooltip row's swatch | `src/plot/tooltip.rs:538-540` | 8px square at half the tooltip's radius |
| the crosshair and the hover band | `src/plot/tooltip.rs:127-129` | the stroke mixed with the text colour, and the text colour at 8% |
| the hover's dimming | `src/chart/bar_chart.rs:26`, `src/chart/pie_chart.rs:30` | the bars and slices not hovered fade to 55% and 65%, which in high contrast makes colours that are not high-contrast inks |
| the tooltip's edge in high contrast | `src/styled.rs:28`, `:36-38` | the ring is the text colour at 10%, so a black tooltip on a black page has almost no edge where Fluent draws a full stroke |
| the grid's dashes | `src/chart/mod.rs:495` | 4px on, 2px off, unless `.grid_dashed(false)` |
| a candlestick chart's grid | `src/chart/candlestick_chart.rs:377-382` | always dashed, 4px on and 2px off, in the axis colour; there is no `grid_dashed`, only `grid(false)` |
| a Sankey chart's ribbons | `src/chart/sankey_chart.rs:29`, `:645-657` | a gradient between the nodes' colours at 30% (`link_opacity`), which in high contrast makes colours that are not high-contrast inks, and cannot be hatched |
| an axis label's size | `gpui-base` 0.13.0 `src/plot/label.rs:16` | 10px, which is Caption 2's size, in the regular weight where Fluent's charts use the semibold |

The colours in all of these are the theme's; only the lengths and the shadow
are not.

## Dock

Tab groups in splits, with a dock on the left, on the right and along the
bottom, that the user rearranges by dragging. The dock is GPUI Kit's unstyled
layer's (`gpui_base::dock`) and nothing of it is rebuilt: the layout tree, the
tab groups it is reconciled into, a tab dragged onto another group or over an
edge of a panel, the resize of a split and of a dock, zoom, and saving and
loading a layout. Base paints none of that. It asks a renderer for each frame,
tab bar, divider and drop indicator, and this project's `DockSkin` is that
renderer, reading the Fluent theme at every frame. No feature and no new
dependency: the dock compiles from what every application already has.

```rust
use gpui_fluent_ui::component::dock::{
    self, DockArea, DockLayout, DockPanel, DockPlacement, Panel, PanelEvent,
};
use gpui_fluent_ui::{
    App, AppContext as _, Context, Entity, EventEmitter, FocusHandle, Focusable,
    InteractiveElement as _, IntoElement, ParentElement as _, Render, SharedString, Styled as _,
    Window, div, px,
};

struct Notes {
    focus: FocusHandle,
}

// Base's half: the name a saved layout knows the panel by, and what it allows.
impl Panel for Notes {
    fn panel_name(&self) -> &'static str {
        "notes"
    }
}

// This project's half: what the tab shows.
impl DockPanel for Notes {
    fn title(&self, _: &App) -> SharedString {
        "Notes".into()
    }
}

impl EventEmitter<PanelEvent> for Notes {}

impl Focusable for Notes {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for Notes {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().track_focus(&self.focus).size_full().child("…")
    }
}

struct Workspace {
    area: Entity<DockArea>,
}

impl Workspace {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let notes = cx.new(|cx| Notes { focus: cx.focus_handle() });
        let side = cx.new(|cx| Notes { focus: cx.focus_handle() });
        let area = cx.new(|cx| dock::dock_area("workspace", Some(1), window, cx));
        area.update(cx, |area, cx| {
            area.set_center(
                DockLayout::tabs().panel_view(dock::panel(notes), cx),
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

- `dock::dock_area(id, version, window, cx)` is Base's `DockArea::new` with
  the Fluent skin installed. Everything else is upstream's `DockArea`:
  `set_center`, `set_dock`, `add_panel_view`, `move_panel`, `select_panel`,
  `toggle_dock`, `set_dock_size`, `center_min_size`, `set_center_min_size`,
  `set_zoomed_in`, `set_locked`, `dump` and `load`. `DockLayout::h_split()`,
  `v_split()` and `tabs()` describe a layout.
- **Wrap each panel with `dock::panel(entity)`** and hand it over with
  `DockLayout::panel_view` or `DockArea::add_panel_view`. Base's `Panel` has
  no title; `DockPanel` adds `title` and an optional `icon`, and the wrapper
  is how the skin reaches them. A panel given through `DockLayout::panel` or
  `DockArea::add_panel` still docks, drags and persists, and its tab shows its
  `panel_name`. `dock::panel_title(&panel, cx)` reads the title back.
- To restore a saved layout, register a builder per panel name before
  `load`: `dock::register_panel(cx, "notes", |_, _, cx| dock::panel(cx.new(…)))`.
  Subscribe to `DockEvent::LayoutChanged` to save; it fires on every edit and
  when a dock resize changes a dock's size or open state.
- `DockArea::center_min_size` and `set_center_min_size` control the runtime
  minimum space reserved for the center region while dragging a dock edge
  (defaulting to `PANEL_MIN_SIZE` on each axis; not persisted).
- **A closed dock keeps no strip.** Upstream's skin leaves a closed bottom
  dock its tab bar to click; this one draws nothing for a closed dock, so the
  application offers the way back with `DockArea::toggle_dock`.
- A tab's close button is there when Base says the panel may be closed
  (`Panel::closable`, and not the last group of a dock); the maximize button
  when the shown panel is `Panel::zoomable`.
- Keyboard: every tab is a tab stop. Left, Right, Home and End move focus
  along the strip without choosing; Enter or Space chooses the focused tab,
  which moves focus into its panel, as upstream's `select_tab` does; Delete
  closes it if it may be closed. Base binds no keys for the dock and neither
  does this skin, so a shortcut that zooms or closes the focused panel is the
  application's to bind, to `DockArea::set_zoomed_in` and friends.
- Tabs that do not fit scroll; there is no overflow menu and no visible
  scrollbar on the strip. The shown tab is scrolled into view.

**Accessibility.** A group's strip is a `TabList`; each tab is a `Tab` named
by its title, with `selected` and its position in the set; the region under it
is a `TabPanel` named by the shown tab's title. A close button is a `Button`
named "Close <title>", and is not a tab stop: Delete on the tab is its
keyboard equivalent. The maximize button is a `Button` named "Maximize" or
"Restore". Not exposed: a divider and a dock's edge have no role or value and
are resized with the pointer only; a tab is rearranged with the pointer only
(an application can offer the move another way through
`DockArea::move_panel`); the drop outline and the drag preview are not
announced. A tab's `Tab` does not name the `TabPanel` it controls.

**What the theme cannot reach.** The skin draws every colour, stroke, radius,
shadow and font from the theme. What is left is geometry Base owns, in
`gpui-base` 0.13.0:

| what | where | what it is |
| --- | --- | --- |
| a divider's thickness and grab band | `src/resizable/resize_handle.rs:12-13` | a 1px line in a band padded by 4px, which equals `strokeWidthThin`; the skin colours the line |
| the least size of a split's slot | `src/resizable/mod.rs:14` | 100px |
| the drop outline's box | `src/dock/drag.rs:230-256` | the half of the panel the drop would take, or all of it; the skin draws the outline |

Differences from upstream's skin, by choice: the drop outline does not spring
from one target to the next, and a split's divider shows no pill while it is
held: its line turns the brand colour.

## Code editor

Source text with line numbers, a gutter, indent guides, the line the caret is
on, and diagnostics. The editor is GPUI Kit's unstyled layer's
(`gpui_base::input::Editor` over `EditorState`) and nothing of it is rebuilt:
the rope, the selections and multiple carets, undo, indentation, bracket
pairing, wrapping, scrolling, the line numbers, the squiggles and every key
binding. Base paints all of that from colours a styled layer hands it. This
project's `Editor` supplies the theme colours each frame, draws a frame
and Fluent scrollbar, and shows diagnostics on hover or with F8. The default
features include `editor`. Enable it explicitly in a subset build.

```rust
use gpui_fluent_ui::component::editor::{
    Diagnostic, DiagnosticSeverity, Editor, EditorState, Position,
};
use gpui_fluent_ui::{
    AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _,
    Window, div,
};

struct Source {
    text: Entity<EditorState>,
}

impl Source {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let text = cx.new(|cx| {
            let mut state = EditorState::new(window, cx).default_value("fn main() {}\n");
            // Zero-based line and column. `default_value` clears diagnostics,
            // so they go on after the text.
            if let Some(diagnostics) = state.diagnostics_mut() {
                diagnostics.push(
                    Diagnostic::new(
                        Position::new(0, 3)..Position::new(0, 7),
                        "`main` is never called",
                    )
                    .with_severity(DiagnosticSeverity::Warning),
                );
            }
            state
        });
        Self { text }
    }
}

impl Render for Source {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        // The editor fills its parent: the box sizes it.
        div()
            .w_full()
            .h_96()
            .child(Editor::new(&self.text).accessibility_label("Source of main.rs"))
    }
}
```

- The state is upstream's `EditorState`, re-exported, and everything about the
  text goes through it: `default_value`, `value`, `set_value`,
  `selected_range`, `set_selected_range`, `cursor_position`, `focus`,
  `line_number(false)`, `soft_wrap`, `folding(false)`, `diagnostics_mut`.
  Subscribe to the state for `editor::InputEvent` (`Change`, `Focus`, `Blur`,
  `PressEnter`) to hear of edits.
- After changing diagnostics on a live state, call `cx.notify()` on it.
- The text uses the theme's monospace family (`theme.mono_family`) and
  monospace OpenType features (`theme.mono_font_features`, defaulting to
  `[("calt", 0), ("liga", 0)]`) at Body 1's size. The line height follows
  `theme.editor_line_height`, shared with `Textarea`. By default, 14 px text
  has 16 px rows. Use `features = ["bundled-mono-font"]` to replace the
  platform monospace family with JetBrains Mono NL Regular and Bold (about
  203 KB compressed, the no-ligature build without a `GSUB` table that avoids
  macOS CoreText `GSUB` shaping overhead). `theme.mono_font_features` disables
  coding ligatures (`calt`, `liga`) on user-chosen or system monospace fonts
  while keeping `ccmp`, `locl`, and `rlig` intact.
- A diagnostic is underlined in its severity's colour
  (`colorStatusDangerForeground1`, `colorStatusWarningForeground1`,
  `colorCompoundBrandForeground1` for information, `colorNeutralForeground3`
  for a hint). Hover over the underline or place the caret on it and press
  F8 to inspect the diagnostic. Escape dismisses the message.

**No syntax highlighting.** Base's editor takes a highlighter through a seam
(`InputHighlighter`) and imports no parser. Upstream's tree-sitter highlighter
is in the styled layer, `gpui-component` 0.13.0, where the adapter's factory
is private to the crate (`src/highlighter/mod.rs:14`) and is installed only by
the styled input's own render (`src/input/input.rs:704`); the adapter itself
(`src/highlighter/input_adapter.rs`) is built on that crate's internals. It
cannot be put on Base's editor from outside, and writing another is rebuilding
a highlighter, so the text is in one colour. The seam is passed through: an
application with a highlighter installs it with
`EditorState::set_highlighter_factory` (the trait and what it speaks in are
re-exported: `editor::{InputHighlighter, InputEdit, Rope, FoldRange,
HighlightStyleResolver}`), and the names its grammar uses are
coloured by `SyntaxColors`, which this editor gives Base as the resolver:
`comment`, `keyword`, `string`, `number`, `function`, `type`, `attribute` and
`punctuation` (and their aliases, by a dotted name's first segment) from the
Fluent palette. In high contrast those palette colours are all the text
colour. Folding comes from the same seam, so without a highlighter nothing
folds.

Base draws a squiggle by composing it into the highlighter's styles and draws
none when there is no highlighter (`gpui-base` 0.13.0
`src/input/base/element.rs:3507-3517`). So that diagnostics show, this editor
installs a highlighter that styles nothing and folds nothing
(`ensure_highlighter_factory`), which an application's own replaces.

**Accessibility.** The focused `MultilineTextInput` takes its name from
`accessibility_label`. Base supplies its text value when assistive technology
is connected. F8 announces the diagnostic at the caret through a polite
status region. For a keyboard-accessible overview, [list the diagnostics
separately](components/editor.md#keyboard-and-accessibility). Line numbers,
indent guides and the active line highlight are visual aids.

**What the theme cannot reach.** Every colour, the frame's stroke and radius,
the paddings, the font and the scrollbar come from the theme. What is left is
Base's, in `gpui-base` 0.13.0 `src/input/base/`:

| what | where | what it is |
| --- | --- | --- |
| the squiggle's thickness | `element.rs:62` | 1px, which equals `strokeWidthThin` |
| the caret's width | `blink_cursor.rs:8` | 1px |
| the gutter's gaps | `element.rs:106-109` | 10px right of the text, 6px right of the numbers, 14px for a fold chevron |
| the indent guides | `element.rs:4809` | the colour it is given (`colorNeutralStroke2`) at 85% |
| a search match that is not the current one | `element.rs:4822-4825` | the selection colour at a saturation of 0.1 |
| a disabled editor | `element.rs:4695-4710` | its colours at 50%, not Fluent's disabled tokens |
| the selection and the caret in a window that is not active | `element.rs:4821`, `state.rs:4409-4414` | not painted |

Choices here rather than limits: the selection is `colorBrandBackground` at
40%, as the text area's is, because the theme has no translucent selection
colour; the active line is `colorNeutralBackground3` and not a hover
background, because in high contrast a hover background is the highlight
colour and Base paints a line's text in one colour, so **in high contrast the
active line is not marked**.

**Not here.** The styled layer draws more around its editor than Base does,
and none of it is brought over: the search panel (`gpui-component`
`src/input/search.rs`), the completion and code-action menus and the hover
popover (`src/input/popovers/`), and the right-click menu
(`src/input/editor.rs:121`). Base keeps the state for each; drawing them
through `gpui-component` would bring its `Theme` and its own menus and
inputs.
