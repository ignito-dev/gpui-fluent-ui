# CounterBadge

A counter badge shows a count on something else: the unread messages of a
folder, the items in a basket. It writes the number itself, shortens a count
past a limit to "99+", shows nothing at all when there is nothing to count,
and can be a plain dot that says only that there is something. It takes no
input and has no state. For a label that is not a count, use
[Badge](badge.md).

![Counter badges in each appearance, colour and size, and with counts up to and past the overflow count](images/counterbadge.png)

## Usage

```rust
use gpui_fluent_ui::{
    component::{CounterBadge, CounterBadgeColor},
    *,
};

struct Folder {
    name: SharedString,
    unread: u32,
}

impl Render for Folder {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .gap_2()
            .child(self.name.clone())
            // Nothing is drawn, and no room is taken, while `unread` is 0.
            .child(
                CounterBadge::new("unread")
                    .count(self.unread)
                    .with_color(CounterBadgeColor::Danger)
                    .accessibility_label(format!("{} unread messages", self.unread)),
            )
    }
}
```

## Variants

| What | Builder | Values |
| --- | --- | --- |
| Count | `count(u32)` | What is counted; 0 until set |
| Overflow count | `overflow_count(u32)` | The largest count written in full, 99 by default. A greater count is written as this one and a plus sign: "99+" |
| Zero | `show_zero(bool)` | Writes a count of 0 as "0". Without it a badge with a count of 0 is not there: it paints nothing and takes no room |
| Dot | `dot(bool)` | A 6px dot in place of the count, whatever the count is |
| Appearance | `with_appearance(CounterBadgeAppearance)` | `Filled` (default), `Ghost` |
| Colour | `with_color(CounterBadgeColor)` | `Brand` (default), `Danger`, `Important`, `Informative` |
| Shape | `with_shape(CounterBadgeShape)` | `Circular` (default), `Rounded` |
| Size | `with_badge_size(BadgeSize)` | `Tiny`, `ExtraSmall`, `Small`, `Medium` (default), `Large`, `ExtraLarge` |
| Size by tier | `small()`, `medium()`, `large()` (`Sizable`) | `BadgeSize::Small`, `Medium`, `Large` |

The sizes are a `Badge`'s, 6, 10, 16, 20, 24 and 32px tall. From `Small` up
a badge is at least as wide as it is tall and grows with its count. `Tiny`
and `ExtraSmall` are boxes of a fixed width with 4px and 6px type: they hold
one digit, and are better used as a dot.

A dot is 6px at every size. `Ghost` is the count as coloured text with no
fill, so a `Ghost` dot paints nothing.

`text()` is what the badge writes (`None` for a dot and for a badge that is
not there), and `is_dot()`, `is_hidden()` and `is_announced()` report the
rest. `CounterBadge` is `Styled`: place it with `absolute()` and an inset to
pin it to the corner of something.

## Keyboard and accessibility

A counter badge is not a tab stop. By default it is a decoration and is not
in the accessibility tree, because a count usually sits beside a name that
says what is counted.

A badge that says something no other text does is announced:

- `announce(true)` makes it `Role::Status`, named by what it writes: "5",
  "99+".
- `accessibility_label(impl Into<SharedString>)` names it and announces it.
  Use it to give the count its unit ("5 unread messages"), and for a dot,
  which has no text: a dot is announced only when it has a label.

A badge that is not there is never announced.

## Differences from Fluent UI React

The count is a `u32`: Fluent's is a number, and a negative one is written as
it is. Fluent's `CounterBadge` also takes an `icon` and children, which
replace the count; use a [Badge](badge.md) for those.
