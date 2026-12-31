# Icon

An icon is a glyph drawn as a square in a colour of the theme. Use it for a
glyph on its own or beside text. A control that shows a glyph, such as a
`Button`, takes the icon itself and colours it with its own states. The glyphs
the components draw are bundled by default as `IconName`; every one of Fluent's
22,143 icon files is opt-in through the `all-icons` feature, and custom
application SVGs are drawn with `Icon::from_svg` or `Icon::from_path`.

![The gallery's icon browser: tabs for every icon and the bundled ones, a search by name, size and style filters, and the first 20px regular icons, each with its name](images/icon.png)

## Usage

The glyphs are in the `gpui_fluent_ui::assets::Assets` source, which the
application registers once with `with_assets` when it starts.

```rust
use gpui_fluent_ui::{
    assets::IconName,
    component::{Icon, Sizable},
    prelude::FluentBuilder as _,
    theme::ActiveFluentTheme,
    *,
};

struct Status {
    saved: bool,
}

impl Render for Status {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let green = cx.fluent().colors.palette_green_foreground_1;
        div()
            .flex()
            .items_center()
            .gap_2()
            .child(Icon::new(IconName::Folder).large())
            .child("Reports")
            .when(self.saved, |row| {
                row.child(Icon::new(IconName::CheckmarkCircleFilled).with_color(green))
            })
    }
}
```

`Sizable` is the trait with `small()`, `medium()` and `large()`.
`ActiveFluentTheme` is the one with `cx.fluent()`, the active theme, and
`FluentBuilder` GPUI's own trait with `when`; `use gpui_fluent_ui::*` brings in
none of the three.

## Variants

`Icon::new(IconName)` is a bundled glyph. `Icon::from_svg(bytes)` draws an SVG
of your own, and `Icon::from_path(path)` loads one served by your
application's `AssetSource` (see [Custom SVG icons](#custom-svg-icons)). `icon(name)` is the
same as `Icon::new(name)`, for composing inline, and an `IconName` converts
into an `Icon`, so a builder that takes `impl Into<Icon>` takes the name. A
`FluentIcon` (with the opt-in `all-icons` feature) does all the same (see
[Every icon](#every-icon)).

| What | Builder | Values |
| --- | --- | --- |
| Size | `small()`, `medium()`, `large()` (`Sizable`) | The edge of the square: 20px small and medium (default), 24px large, the sizes controls of those tiers draw their glyphs at |
| Exact size | `with_edge(Pixels)` | An edge length in place of the size tier's |
| Colour | `with_color(Hsla)` | In place of the theme's primary foreground |

### In a compact application

An application is compact once it has called
`change_control_size(FluentSize::Small, cx)`. In each of its small controls,
the library's own and any `Button` you give an icon:

- an icon is 16px in place of 20px;
- a drawing Fluent made for a smaller size keeps that size, centred in the
  same square. `IconName::Dismiss12` is a 12px cross, and `Checkmark12Filled` a
  12px check mark. A drawing made for a larger one, such as `Dismiss24`, is
  scaled down to the square;
- `with_edge` always wins. For icons in a `Table` or `DataGrid` cell, that is
  true only here: at any other density they take the size of the cell.

So a button that closes a row takes the cross that fits it, and stays 24px wide
and tall:

```rust
use gpui_fluent_ui::{component::{Button, IconName}, *};

fn close_button() -> impl IntoElement {
    Button::new("close")
        .subtle()
        .icon(IconName::Dismiss12)
        .accessibility_label("Close")
}
```

The size in a drawing's name is what counts, so an icon made with `from_svg`
or `from_path` always fills the square. Nothing changes in a control given `medium()` or
`large()`, or in a `small()` one where the application is not compact.

An `Icon` of your own that is not in a control stays 20px. Give it `small()` to
have it follow: it is 16px, or as large as its smaller drawing, in a compact
application, and 20px in any other.

`Icon` is `Styled`. `path()` is the asset path the icon loads, and is empty
for one made with `from_svg`.

A glyph is painted in the colour set on it, never one inherited from the
element around it. An icon inside something whose text colour changes, on
hover for instance, has to be given that colour too.

`IconName` is every bundled glyph by name: `IconName::Save`,
`IconName::ChevronDown`. `IconName::ALL` lists them and `path()` gives a
glyph's asset path. The glyphs are Fluent's 20px designs, or the size in the
variant's name where Fluent draws a control from a smaller one, such as
`ChevronDown16`, or where Fluent's examples pass a larger one for the slot
to scale down, such as `Dismiss24` in a Drawer and `TextBold24` in a
Toolbar. The enum is non-exhaustive: the subset grows as components
need glyphs. Any other Fluent glyph is a `FluentIcon`.

`IconPosition` says which side of a label a glyph is on, `Before` (default)
or `After`, for a control that has both, such as
`Button::with_icon_position`.

## Every icon

The opt-in `all-icons` feature adds the whole of Fluent System Icons: 22,143
files in every size (10 to 48), style (regular, filled, light, colour) and
language or direction variant, from the `fluent-icons` crate:

```toml
gpui-fluent-ui = { version = "=0.3.5-alpha", features = ["all-icons"] }
```

Each is a constant of `gpui_fluent_ui::assets::FluentIcon`, named after its
upstream file: `people_team_20_regular.svg` is
`FluentIcon::PEOPLE_TEAM_20_REGULAR`, so an icon that does not exist does not
compile. `Icon::new` and every builder that takes `impl Into<Icon>` take one
as they take an `IconName`; both are `IconAsset`s.

```rust
# #[cfg(feature = "all-icons")] {
use gpui_fluent_ui::{
    assets::{FluentIcon, IconAsset as _, IconSize, IconStyle},
    component::{Button, Icon},
    *,
};

fn team() -> Button {
    Button::new("team")
        .icon(FluentIcon::PEOPLE_TEAM_20_REGULAR)
        .label("Team")
}

fn rocket() -> Icon {
    Icon::new(FluentIcon::ROCKET_24_FILLED)
}

// A colour icon carries its own colours, which an `Icon` does not paint:
// draw it as an image.
fn alert() -> Img {
    img(FluentIcon::ALERT_24_COLOR.path())
}

// The same glyph at another size or style, where Fluent draws one, and a
// lookup by name for a name that comes from data.
assert_eq!(
    FluentIcon::PEOPLE_TEAM_20_REGULAR.with_style(IconStyle::Filled),
    Some(FluentIcon::PEOPLE_TEAM_20_FILLED)
);
assert_eq!(
    FluentIcon::find("people_team", IconSize::Size24, IconStyle::Regular),
    Some(FluentIcon::PEOPLE_TEAM_24_REGULAR)
);
# }
```

Enabling `all-icons` adds about 3 MB to a binary: the SVGs are packed,
compressed, and inflated a few at a time as they are drawn. It is off by
default so applications that need only `IconName` (or their own SVGs via
`Icon::from_svg` or `from_path`) neither download nor build `fluent-icons`.

The gallery's Iconography page searches the whole set and copies the code
for any icon.

## Custom SVG icons

An SVG of your own becomes an `Icon`, and any control that takes
`impl Into<Icon>`, such as `Button`, `MenuItem`, `StatusItem`, `DocumentTab`,
`PaletteItem` or `TagPickerOption`, accepts it. A control that shows
the icon sizes and colours it as it does its own glyphs.

Don't pass your SVG to `icon_element` as an `svg()` element. In most controls
it keeps the colour you gave it, also when the control is disabled.

A glyph is drawn in one colour, so the colours in the document are not used,
except in a `Breadcrumb` item, where a colour set on a shape shows (see
[SVG colours](breadcrumb.md#svg-colours)). Draw artwork in several colours
with `img`.

### From bytes

`Icon::from_svg` takes the document itself and needs no `AssetSource`:

```rust
use gpui_fluent_ui::component::{Button, Icon};

// In an application this is `include_bytes!("send.svg")`.
const SEND: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20">
<path d="M2 2l16 8-16 8 3-8z"/></svg>"#;

let button = Button::new("send")
    .icon(Icon::from_svg(SEND))
    .label("Send");
```

### From an asset path

Use `Icon::from_path(path)` where the application already has its SVGs in an
`AssetSource`. Serve that path from a composite source that delegates
everything else to `gpui_fluent_ui::assets::Assets`.

```rust
use std::borrow::Cow;

use gpui_fluent_ui::{
    AssetSource, Result, SharedString,
    assets::Assets,
    component::{Button, Icon},
};

struct AppAssets;

impl AssetSource for AppAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if path == "app-icons/custom.svg" {
            return Ok(Some(Cow::Borrowed(
                br#"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20"></svg>"#,
            )));
        }
        Assets.load(path)
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut entries = Assets.list(path)?;
        if "app-icons/custom.svg".starts_with(path) {
            entries.push("app-icons/custom.svg".into());
        }
        Ok(entries)
    }
}

let custom = Icon::from_path("app-icons/custom.svg");
assert_eq!(custom.path(), "app-icons/custom.svg");

let button = Button::new("custom")
    .icon(Icon::from_path("app-icons/custom.svg"))
    .label("Custom");
```

## Keyboard and accessibility

An icon has no role and no name, takes no focus and answers no key: it is
decoration. What it means has to be said in words. An icon beside a label
needs nothing more. A control that shows only a glyph needs an
`accessibility_label`, as an icon-only `Button` does.

## High Contrast on rows

A glyph without its own colour uses the foreground of a highlighted row. See
[drawing custom content](../high-contrast-rows.md) for nested SVGs.

## Differences from Fluent UI React

Fluent UI React takes its icons from `@fluentui/react-icons`, one component
for each glyph, size and style. Here the bundled subset is one enum,
`IconName`, the full set one constant a file on `FluentIcon`, and both are
drawn by one element, `Icon`.
