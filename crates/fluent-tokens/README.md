# fluent-tokens

The Fluent 2 design tokens as Rust values for [GPUI](https://www.gpui.rs/):
the colour roles of each appearance, the brand ramp, and the type, spacing,
radius, stroke, shadow and motion scales, generated from Fluent UI React v9's
own token packages.

It is one layer of [`gpui-fluent-ui`](https://github.com/ignito-dev/gpui-fluent-ui),
which re-exports it as `gpui_fluent_ui::tokens`. Add `gpui-fluent-ui` to
your application to use this layer alongside the other Fluent controls.

## Licence

Apache-2.0. The values are generated from Fluent UI React v9's token
packages, which Microsoft publishes under the MIT licence.
