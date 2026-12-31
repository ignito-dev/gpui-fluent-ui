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
bundled JetBrains Mono NL typeface (about 203 KB compressed / ~410 KB raw).
Without it, `mono_family` falls back per platform (`Menlo` on macOS, `Consolas`
on Windows, `DejaVu Sans Mono` on Linux). JetBrains Mono NL omits the `GSUB`
ligature table: on macOS CoreText, ligatured code fonts with large `GSUB`
tables (e.g. standard JetBrains Mono with 460 lookups, 154 in `calt`) cost
~6.1 ms per 54 × 1 KB lines vs ~0.58 ms for Menlo on Apple M4 with `calt` on,
and remain ~75% slower (~1.0 ms) even with all OpenType features disabled
because CoreText evaluates the `GSUB` table regardless of requested features
(Windows DirectWrite is unaffected). For user-chosen or system monospace fonts,
`FluentTheme::mono_font_features` defaults to `[("calt", 0), ("liga", 0)]`,
disabling coding ligatures (`!=`, `->`, `=>`) across shapers while keeping
`ccmp` and `locl` intact; opt in to ligatures via
`with_mono_font_features(FontFeatures::default())` or `[("calt", 1), ("liga", 1)]`,
or disable them on an individual text style with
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

## Following the system's light or dark setting

After initialisation, retain the subscription from
`FluentTheme::follow_system_appearance(cx)`. The theme then shows the system's
light or dark appearance and changes with it. The brand, fonts and other theme
changes stay.

It watches every window open at the call, every window opened later under
`Root`, and the browser's colour scheme. With no window open nothing reports a
change. On macOS, an appearance your application forces on itself hides the
system's.

For a "Light / Dark / System" setting, keep the subscription in the state that
holds the setting:

```rust
self.follow = match choice {
    Choice::Light => {
        FluentTheme::change(FluentAppearance::Light, cx);
        None
    }
    Choice::Dark => {
        FluentTheme::change(FluentAppearance::Dark, cx);
        None
    }
    Choice::System => Some(FluentTheme::follow_system_appearance(cx)),
};
```

A later `change`, `install`, whole new theme or other appearance written in
`update` ends following by itself. A copy of a theme does not follow. A
high-contrast theme is never replaced: call `change` for light or dark before
following if the user is leaving it. Colour roles written by hand belong to one
appearance and are replaced; other changes stay. Shadows equal to the current
appearance's defaults follow the system, also where you set them.

## Licence

Apache-2.0.
