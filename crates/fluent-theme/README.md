# fluent-theme

The Fluent 2 theme for [GPUI](https://www.gpui.rs/): the light, dark and
high-contrast appearances, a brand ramp an application can swap, and the
colour, type, spacing, radius, stroke, shadow and motion roles the components
read.

It is one layer of [`gpui-fluent-ui`](https://github.com/ignito-dev/gpui-fluent-ui),
which re-exports it as `gpui_fluent_ui::theme`. Add `gpui-fluent-ui` to
your application to use this layer alongside the other Fluent controls.

With the default `bundled-fonts` feature, installing a theme selects the first
available family from Segoe UI Variable Text, Segoe UI and bundled Selawik.
Selawik uses Regular for Medium because it has no 500 face. Choose bundled
Inter with `.with_font_family("Inter")` to use all four published weights on
every platform. Disable the feature to use the platform's system UI font.

The opt-in `bundled-mono-font` feature (off by default; enable with
`features = ["bundled-mono-font"]`) sets `FluentTheme::mono_family` to the
bundled JetBrains Mono typeface (about 265 KB compressed). Without it, `mono_family` falls back
per platform (`Menlo` on macOS, `Consolas` on Windows, `DejaVu Sans Mono` on
Linux). GPUI draws JetBrains Mono's coding ligatures (`!=`, `->`, `=>`) by
default via OpenType `calt`; disable them on a text style with
`FontFeatures::disable_ligatures()` (or `("calt", 0)`).

## Accessibility preferences

`FluentTheme::high_contrast().with_contrast_palette(palette)` accepts a
`ContrastPalette` containing canvas, text, highlight, link and disabled colours.
The canvas also supplies ink on highlighted controls. Apps supply colours and
choose when to activate high contrast.

Use `with_text_scale(1.5)` for 150% text. To follow GPUI changes after
initialisation, retain the subscription from
`FluentTheme::follow_text_scale(1.0, cx)`. The argument sets an app minimum.
The supported range is 100–225%. Fluent spacing tokens and DPI stay fixed.
The window root ties `rem` to `font_size.base_400`, so rem-based gaps grow
with the text. Give larger text room to wrap and grow vertically.

## Licence

Apache-2.0.
