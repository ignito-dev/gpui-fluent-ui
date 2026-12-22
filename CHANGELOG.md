# Changelog

## Unreleased

- `Dialog`, `Drawer`, `DataGrid` and `layout::Page` now apply the shared Fluent
  scrollbar styles so overflowing scrollbars draw a rounded `colorScrollbarOverlay`
  thumb across Light, Dark and High Contrast themes.
- `Keycap`, `shortcut_label`, `chord_label`, `action_shortcut` and `MenuBar`
  access-key announcements now keep keys as typed when uppercasing expands them
  to multiple characters (for example, `ß` stays `ß` instead of `SS`).
- Side `DockArea` resize handles now resolve their physical edge from the active
  layout direction so left and right dock handles sit on the inner seam in
  right-to-left layouts.

## 0.2.0-alpha (2026-12-20)

- Switched the opt-in `bundled-mono-font` typeface from JetBrains Mono to
  JetBrains Mono NL (`MonoFontFamily::JetBrainsMonoNl`, omitting the `GSUB`
  ligature table to avoid macOS CoreText shaping overhead).
- Added `FluentTheme::mono_font_features` (and `with_mono_font_features`),
  defaulting to `[("calt", 0), ("liga", 0)]` and applied by `Editor`,
  Markdown, and Planner.

## 0.1.1-alpha (2026-12-19)

- Compact sizing now reaches checkboxes, radio groups, tag and colour pickers, lists,
  settings rows and the command palette. Picker options and overflow menus
  follow the size of their controls. See [compact controls](docs/components/README.md#compact-controls).

- Planner fits phone viewports down to 320px wide. Task details stay on
  screen, search results stack, and filters and project actions collapse
  to leave room for tasks in portrait and landscape.

## 0.1.0-alpha.1 (2026-12-16)

The first release of Fluent UI for GPUI brings Fluent 2 controls to macOS,
Windows and Linux. Applications can use a single dependency, `gpui-fluent-ui`,
for GPUI, keyboard and focus handling, components, themes and assets.

- Browse the [component guides](docs/components/README.md) for examples of
  buttons, inputs, data grids, dialogs, navigation and desktop controls.
- Choose [individual controls](docs/feature-matrix.md) or use the default
  set with GPUI Kit 1.0.0.
- [Translate built-in labels](docs/localization.md), customise contrast
  colours and scale text. Keyboard users can resize text areas and inspect
  editor diagnostics.
- Switch between light, dark and high-contrast appearances, customise the
  brand palette and [adapt layouts](docs/layout.md) for right-to-left text.
- Use Segoe UI Variable Text or Segoe UI where available, with bundled
  Selawik as the fallback. Enable `bundled-mono-font` for JetBrains Mono,
  `all-icons` for the full Fluent System Icons collection and `charts`
  for themed charts.
- Build the [desktop demos](README.md#build-the-demo-apps) from source. Edit and preview files
  in [Markdown](apps/markdown/README.md) or switch between a sample team
  and a personal workspace in [Planner](docs/planner-design.md).

See the [getting started guide](README.md) for requirements and build commands.
