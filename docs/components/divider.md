# Divider

A divider is a thin line between groups of content, with or without a label
on it. Use it to separate sections of a column or items in a row. It is a
decoration: it takes no input and is not announced. To separate items inside
a menu or a toolbar, use that component's own divider.

![Dividers in each appearance, plain and labelled](images/divider.png)

## Usage

```rust
use gpui_fluent_ui::{component::Divider, *};

struct Settings;

impl Render for Settings {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child("Account")
            .child(Divider::new("account-end"))
            .child("Notifications")
            .child(Divider::new("notifications-end").child("Advanced"))
    }
}
```

A horizontal divider fills the width it is given. Its label is whatever it
holds: `Divider` is a `ParentElement`, and the label is set in the caption
type.

## Variants

| What | Builder | Values |
| --- | --- | --- |
| Direction | `axis(Axis)`, or `vertical()` for `axis(Axis::Vertical)` | `Axis::Horizontal` (default), `Axis::Vertical` |
| Colour | `with_appearance(DividerAppearance)` | `Default`, `Subtle` (lighter), `Brand`, `Strong` (darker) |
| Label position | `with_alignment(DividerAlignment)` | `Start`, `Center` (default), `End` |
| Inset | `inset(bool)` | Keeps the line clear of the ends of its box: padding along a horizontal divider, margin along a vertical one |

`with_alignment` changes nothing on a divider with no label. A vertical
divider is as tall as its parent lets it be and never shorter than 20px, or
84px with a label. `Divider` is `Styled`, so a width, a height or a margin
can be set on it as on a `div`.

The readers `is_vertical()`, `appearance()`, `alignment()` and `is_inset()`
return what the builders set.

## Keyboard and accessibility

A divider has no role and is not a tab stop; its lines are not in the
accessibility tree. A label on it is read as text. It is not a splitter: it
resizes nothing. Under `LayoutDirection::Rtl`, a horizontal divider mirrors
`DividerAlignment::Start` to the right edge and `End` to the left edge.

## Differences from Fluent UI React

`alignContent` is `with_alignment`, and the `vertical` prop is `vertical()`
or `axis(Axis::Vertical)`.
