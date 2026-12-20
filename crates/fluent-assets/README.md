# fluent-assets

This crate embeds the fonts and icons used by the Fluent 2 components for
[GPUI](https://www.gpui.rs/). It includes Selawik as the fallback for the Segoe
families, Inter as an alternative, optional JetBrains Mono NL and a subset of
Fluent System Icons with a typed name for each.

It is one layer of [`gpui-fluent-ui`](https://github.com/ignito-dev/gpui-fluent-ui),
which re-exports it as `gpui_fluent_ui::assets`. Add `gpui-fluent-ui` to
your application to use this layer alongside the other Fluent controls.

The default-on `bundled-fonts` feature embeds the Inter and Selawik typefaces
and their SIL OFL 1.1 licence texts (about 1.1 MB compressed). Disable it with
`default-features = false` when an application prefers a smaller binary using
each platform's system UI font: no UI font or UI font-licence file is embedded,
and UI font loading becomes a no-op.

The opt-in `bundled-mono-font` feature (off by default; enable with
`features = ["bundled-mono-font"]`) embeds JetBrains Mono NL (Regular and Bold)
and its SIL OFL 1.1 licence text (about 203 KB compressed / ~410 KB raw) and
registers it alongside the UI fonts in `load_fonts` / `load_fonts_for` (or on
its own when `bundled-fonts` is disabled). JetBrains Mono NL omits the `GSUB`
ligature table so macOS CoreText avoids the `GSUB` shaping penalty seen on
ligatured code fonts (~6.1 ms with `calt` on and ~75% slower even with all
features off vs Menlo's ~0.58 ms per 54 × 1 KB lines on M4; Windows DirectWrite
is unaffected). For user-chosen or system monospace fonts,
`FluentTheme::mono_font_features` defaults to disabling `calt` and `liga` (or
use `FontFeatures::disable_ligatures()` on a text style).

The opt-in `all-icons` feature adds every other Fluent System Icon, from the
`fluent-icons` crate: 22,143 files
in every size and style, each a constant of `FluentIcon` that the `Icon`
element draws as it draws an `IconName`. It is off by default in both this
crate and `gpui-fluent-ui`. Enable it with `features = ["all-icons"]` on your
`gpui-fluent-ui` dependency. It adds about 3 MB to a binary.

## Licence

The code is Apache-2.0. The embedded files are third-party work under their
own licences, and an application built with this crate redistributes them:

- Inter, Selawik, and JetBrains Mono NL: SIL Open Font License 1.1. The licence
  texts are embedded beside the faces when their features are enabled.
- Fluent System Icons: MIT.

[`assets/LICENSES.md`](assets/LICENSES.md), which is in the package, lists
each file, where it came from, its version and its licence, with the icons'
copyright notice. The full set records its own in `fluent-icons`.
