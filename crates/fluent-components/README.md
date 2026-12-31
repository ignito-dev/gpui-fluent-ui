# fluent-components

The Fluent 2 styled components for [GPUI](https://www.gpui.rs/): buttons,
fields, pickers, menus, dialogs, lists, grids and the rest. Behaviour (focus,
keyboard, editing, accessibility) comes from `gpui-base`; this crate draws
Fluent 2 over it, from the theme in `fluent-theme`.

It is one layer of [`gpui-fluent-ui`](https://github.com/ignito-dev/gpui-fluent-ui),
which re-exports it as `gpui_fluent_ui::component`. Add `gpui-fluent-ui` to
your application to use this layer alongside the other Fluent controls.

The default `all-components` feature includes every standard control.
With `default-features = false`, select individual modules such as `button`
and `input`, or enable `all-components` to keep the full set with system fonts.

The default-on `bundled-fonts` feature forwards bundled UI typefaces through
`fluent-assets` and `fluent-theme`; disable it with `default-features = false`
to use each platform's system UI font instead.

The opt-in `bundled-mono-font` feature (off by default) forwards JetBrains Mono NL
(Regular and Bold, about 203 KB compressed / ~410 KB raw) through `fluent-assets`
and `fluent-theme` so `FluentTheme::mono_family` defaults to `"JetBrains Mono NL"`,
omitting the `GSUB` ligature table to avoid macOS CoreText shaping overhead.
`FluentTheme::mono_font_features` defaults to `[("calt", 0), ("liga", 0)]` so
user-chosen or system monospace fonts also avoid coding ligatures and `calt` cost.

The `charts` feature adds `fluent_components::chart`: GPUI Kit's charts in
Fluent's colours. It is the one feature that compiles GPUI Kit's styled layer,
`gpui-component`, and it is off by default.

Building an application? Depend on `gpui-fluent-ui` and start with
`agents/SKILL.md` in that crate.

## Licence

Apache-2.0.
