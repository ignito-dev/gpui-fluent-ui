# Image

An image is a picture in a frame: at its own size or one it is given, fitted
to the frame in one of five ways, with square, rounded or circular corners
and an optional border and shadow. Use it for a picture that is content: a
photograph, an illustration, the preview of a card. For a person use an
`Avatar`, and for a glyph an `Icon`.

![Images in each shape: plain, bordered, with a shadow, and with both](images/image.png)

## Usage

```rust
use std::path::PathBuf;

use gpui_fluent_ui::{
    component::{Image, ImageFit, ImageShape},
    *,
};

struct Listing {
    photograph: PathBuf,
}

impl Render for Listing {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(px(320.))
            .h(px(180.))
            .child(
                Image::new("photograph", self.photograph.clone())
                    .with_fit(ImageFit::Cover)
                    .with_shape(ImageShape::Rounded)
                    .accessibility_label("The harbour at low tide"),
            )
    }
}
```

The second argument of `Image::new` is the picture, and is anything GPUI's
`img` takes (`ImageSource`, also exported as `component::ImageSource`): a
path, a URL, the name of an embedded asset, bytes as an `Arc<gpui::Image>`,
or a picture that is already decoded, an `Arc<RenderImage>`.

`component::Image` is not `gpui_fluent_ui::Image`, which is GPUI's type for a
picture's bytes. Name the component in the `use`, as above: a named import
wins over the one `*` brings in.

## Size

An image is `Styled`, and its size is set with the usual methods.

| Given | The image is |
| --- | --- |
| Nothing | The picture's own size |
| A width or a height | That, with the other from the picture's proportions |
| Both | That size, and the picture is fitted to it |
| A fit other than `Default`, and no size | As large as its parent |
| `block(true)` | As wide as its parent, with its height from the picture's proportions unless it has one |

A border is part of a size the image is given, and is added to a size that
comes from the picture: a bordered image of a 320 by 240 picture is 322 by
242.

A fit with no size is how a picture is made to fill a box, as in the example:
a card's preview, a carousel's card, a swatch. The parent then needs a size.
In a parent with a width and no height the image keeps the picture's
proportions.

## Variants

| What | Builder | Values |
| --- | --- | --- |
| Fit | `with_fit(ImageFit)` | `Default`: stretched to the frame. `None`: at its own size from the top-left corner. `Center`: at its own size, centred. `Contain`: scaled to fit whole, centred. `Cover`: scaled to cover the frame, centred |
| Shape | `with_shape(ImageShape)` | `Square` (default), `Rounded` (4px), `Circular` (a circle in a square frame, a pill otherwise) |
| Border | `bordered(bool)` | A 1px border in the neutral stroke colour; the picture is drawn inside it |
| Shadow | `shadow(bool)` | The lowest elevation, `shadow4` |
| Block | `block(bool)` | As wide as its parent |
| If the picture fails | `fallback(impl IntoElement)` | What is shown in the frame instead |

`None`, `Center` and `Cover` cut off what does not fit in the frame.
`Contain` leaves the frame empty beside the picture, and so does `None` or
`Center` with a picture smaller than the frame; what is behind the image
shows there. `Default` distorts a picture only when the image is given both
a width and a height.

`ImageFit::picture_bounds(frame, natural)` returns where a picture of the
size `natural` is drawn in `frame`. The readers `fit()`, `shape()`,
`is_bordered()`, `has_shadow()`, `is_block()` and `accessible_name()` return
what the builders set.

## Loading

A picture is decoded off the main thread the first time it is drawn, and
kept by GPUI's asset cache. Until then the frame is empty, and an image
whose size comes from the picture has none: give the image a size, or a fit
in a sized parent, where the layout must not move when the picture arrives.
A picture that is already decoded (an `Arc<RenderImage>`) is drawn in the
first frame.

A picture that cannot be loaded or decoded leaves the frame as it is, with
its border, its shadow and the size it was given. `fallback` puts something
in it:

```rust
use gpui_fluent_ui::{
    assets::IconName,
    component::{Icon, Image},
    *,
};

fn cover(url: SharedString) -> impl IntoElement {
    Image::new("cover", url)
        .w(px(96.))
        .h(px(96.))
        .bordered(true)
        .fallback(
            div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .child(Icon::new(IconName::Document)),
        )
}
```

An animated picture shows its first frame.

A picture drawn larger than it is has its outermost pixels whole at the
frame's edge, as in a browser. GPUI's own `img` lets them fade there, and so
does an image given a picture that is already decoded: enlarge those only
where a soft edge does not show.

## Keyboard and accessibility

An image takes no input and is not a tab stop. With an
`accessibility_label` it is `Role::Image` with that name; say what the
picture shows. Without one it has no node: a picture that only decorates is
not announced.

## Differences from Fluent UI React

- `alt` is `accessibility_label`, as on the library's other components. A
  browser draws the `alt` text in the frame of a picture that fails; this
  component draws nothing there unless it has a `fallback`.
- `src` is the second argument of `Image::new`; there is no `srcSet`.
- `fit="default"` is `ImageFit::Default`, and the other values keep their
  names.
- Where a picture does not cover a rounded or circular frame and one of its
  corners lies inside the frame's curve, the browser cuts that corner along
  the curve. GPUI clips to rectangles and rounds a picture's own corners, so
  here the corner is rounded by what is left of the radius. The picture
  stays inside the frame either way. A picture that covers the frame
  (`Default`, `Cover`, or one larger than the frame) is cut exactly.
