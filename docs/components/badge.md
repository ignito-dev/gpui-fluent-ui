# Badge

A badge is a small, non-interactive label on something else: a count, a
status or a category. Use a badge to mark an item; use a `Tag` for a label
the user can select or dismiss. A badge takes no input and has no state.

![Badges in each appearance and colour](images/badge.png)

## Usage

```rust
use gpui_fluent_ui::{
    component::{Badge, BadgeColor},
    *,
};

struct Inbox {
    unread: usize,
}

impl Render for Inbox {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .gap_2()
            .child("Inbox")
            .child(
                Badge::new("unread")
                    .label(self.unread.to_string())
                    .with_color(BadgeColor::Danger)
                    .accessibility_label(format!("{} unread messages", self.unread)),
            )
    }
}
```

A badge with neither a label nor an icon is a dot.

## Variants

| What | Builder | Values |
| --- | --- | --- |
| Fill | `with_appearance(BadgeAppearance)` | `Filled` (default): solid fill. `Tint`: pale fill, stroke and text a step darker. `Outline`: coloured text in a stroke. `Ghost`: coloured text only |
| Colour | `with_color(BadgeColor)` | `Brand` (default), `Danger`, `Important`, `Informative`, `Severe`, `Subtle`, `Success`, `Warning` |
| Corners | `with_shape(BadgeShape)` | `Circular` (default): a pill, a circle at the least width. `Rounded`: 2px up to `Small`, 4px from `Medium`. `Square` |
| Size | `with_badge_size(BadgeSize)` | `Tiny` (6px dot), `ExtraSmall` (10px dot), `Small` (16px), `Medium` (20px, default), `Large` (24px), `ExtraLarge` (32px) |
| Size by tier | `small()`, `medium()`, `large()` (`Sizable`) | `BadgeSize::Small`, `Medium`, `Large` |
| Text | `label(impl Into<SharedString>)` | |
| Icon | `icon(impl Into<Icon>)`, `with_icon_position(IconPosition)` | An `IconName` or an `Icon`; `IconPosition::Before` (default) or `After` the text |

`Tiny` and `ExtraSmall` are dots: their type is too small to read, so give
them no text. What each colour means:

| Colour | Use it for |
| --- | --- |
| `Brand` | A count or a highlight with no status |
| `Danger` | An error, or something that needs action now |
| `Severe` | More urgent than a warning, less than danger |
| `Warning` | Something that may need attention |
| `Success` | Something that went well |
| `Important` | The strongest neutral: dark on a light page, light on a dark one |
| `Informative` | Information that asks for nothing |
| `Subtle` | A badge on a coloured surface |

`Badge` is `Styled`.

## Keyboard and accessibility

A badge is not a tab stop. By default it is a decoration and is not in the
accessibility tree, because a badge usually repeats what the thing it sits on
already says.

A badge that says something no other text does is announced:

- `announce(true)` makes it `Role::Status`, named by its text.
- `accessibility_label(impl Into<SharedString>)` names it and announces it.
  Use it for a dot or an icon, which have no text, and for a count that needs
  its unit ("3 unread messages"). The label wins over the visible text.

`is_announced()` reports whether either is set.

Under `LayoutDirection::Rtl`, `IconPosition::Before` places the icon to the
right of the label and `IconPosition::After` places it to the left, swapping
the icon's horizontal margins to match.

## High Contrast on rows

On a highlighted row, ghost and outline badges use the row foreground.
Filled and tinted badges keep their own colour pairs.

## Differences from Fluent UI React

Fluent's `CounterBadge` and `PresenceBadge` are components of their own:
[CounterBadge](counterbadge.md) for a count, and
[PresenceBadge](presencebadge.md) for a person's presence.
A small icon is drawn slightly heavier than in the browser, most visibly in a
`Tiny` badge with an icon.
