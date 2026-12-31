# Icons

Guide: `docs/components/icon.md` at your version's tag.

- **Bundled:** `assets::IconName` (also `component::IconName`) has the glyphs
  the components draw, such as `Add`, `Delete`, `Search`, `Settings`. The
  application must call `with_assets`. A name that is not there does not
  compile: check `IconName` in the `fluent-assets` source.
- **Every Fluent System Icon:** the `all-icons` feature adds
  `assets::FluentIcon`, such as `FluentIcon::PEOPLE_TEAM_20_REGULAR`. About
  3 MB.
- **Your own SVG:** `Icon::from_svg(bytes)`, such as with `include_bytes!`.
  (0.3.5: serve it from an `AssetSource` that hands every other path to
  `assets::Assets`, in `load` and in `list`, and use `Icon::from_path`.)

Give the icon to the control's `icon` builder, and the control colours it
with each of its states:

```rust
use gpui_fluent_ui::component::{Button, Icon};

const DOT: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20">
<circle cx="10" cy="10" r="6"/></svg>"#;

fn record() -> Button {
    Button::new("record")
        .icon(Icon::from_svg(DOT))
        .label("Record")
}
```

- Draw your SVG in one colour. Most controls tint its shape; a `Breadcrumb`
  keeps colours set on shapes.
- `icon_element` draws what you built as it is: it does not follow hover,
  pressed or disabled. Use it for a `Spinner` or an `Avatar`, not a glyph.
- `with_color` only for a glyph that stands alone, with a colour from the
  theme.
- An icon is decoration. An icon-only control needs `accessibility_label`.
- A rail or a small size is chosen by the control; don't size icons inside
  controls yourself.
