# Skeleton

A skeleton is a placeholder for content that is still loading: grey shapes
laid out as the content will be, with a wave or a pulse that says it is
coming. Use it where the layout of what is loading is known, so the page
does not jump when it arrives. Where it is not known, use a `Spinner`.

A skeleton is two types. `Skeleton` is the container: it has no layout of its
own and is styled like a `div`. `SkeletonItem` is one shape inside it.

![Skeleton items in each appearance and animation, and a profile](images/skeleton.png)

## Usage

```rust
use gpui_fluent_ui::{
    component::{Skeleton, SkeletonItem, SkeletonShape},
    *,
};

struct Profile {
    loaded: Option<SharedString>,
}

impl Render for Profile {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        match &self.loaded {
            Some(name) => div().child(name.clone()),
            None => div().child(
                Skeleton::new("profile")
                    .accessibility_label("Loading profile")
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(
                        SkeletonItem::new("avatar")
                            .with_shape(SkeletonShape::Circle)
                            .with_item_size(px(48.)),
                    )
                    .child(div().flex_1().child(SkeletonItem::new("name"))),
            ),
        }
    }
}
```

## Variants

Each item is told its own shape, appearance and animation; it does not take
them from the skeleton around it.

| What | Builder on `SkeletonItem` | Values |
| --- | --- | --- |
| Shape | `with_shape(SkeletonShape)` | `Rectangle` (default): as wide as its container, with rounded corners, for a line of text. `Circle`: a disc, for an avatar. `Square`: square corners, for an image or an icon |
| Size | `with_item_size(impl Into<Pixels>)` | A rectangle's height, or a circle's or square's edge. 16px by default |
| Background | `with_appearance(SkeletonAppearance)` | `Opaque` (default): for the page's own background. `Translucent`: for any other background |
| Animation | `with_animation(SkeletonAnimation)` | `Wave` (default): a lighter band sweeps across every 3 seconds. `Pulse`: the item fades a little and back every second |

When the app asks for reduced motion an item stands still: the wave is not
drawn, and a pulsing item is at its full colour.

The readers `shape()`, `item_size()`, `appearance()` and `animation()`
report what the builders set; `item_size()` is not named `size()` so that
`Styled::size` does not hide it. Both types are `Styled`.

## Keyboard and accessibility

The `Skeleton` is `Role::ProgressIndicator` and is not a tab stop. It has no
text, so name every one with
`accessibility_label(impl Into<SharedString>)`: what is loading. Its items
have no role. Under `LayoutDirection::Rtl`, a wave item sweeps from right to
left.

## Differences from Fluent UI React

Fluent's items take `appearance` and `animation` from the `Skeleton`; here
each `SkeletonItem` sets its own. Fluent's `aria-busy` is not set: GPUI's
accessibility API has no setter for it.
