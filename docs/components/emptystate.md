# EmptyState

What a region says when it has nothing to show: an empty list, a search with
no results, a feature not yet set up. An icon, a title, a sentence or two and
the actions that lead on, centred in the space. For a lasting condition of a
region that still shows content, use [MessageBar](messagebar.md); for content
still loading, [Skeleton](skeleton.md) or [Spinner](spinner.md).

![An icon, a title, two lines of text and two buttons, centred, and the same in a narrow pane](images/emptystate.png)

## Parts and tokens

Fluent UI React has no empty state. Fluent 2's
[onboarding guidance](https://fluent2.microsoft.design/onboarding) asks for
one to be a short message with a way forward.

| part | token | px |
| --- | --- | --- |
| icon | twice `lineHeightBase500`, `colorNeutralForeground3` | 56 |
| title | `subtitle2`, `colorNeutralForeground1`, centred | |
| description | `body1`, `colorNeutralForeground2`, centred | |
| widest title and description | no token | 480 |
| between parts, between actions | `spacingVerticalS` | 8 |
| extra space above the actions | `spacingVerticalS` | 8 |
| padding above and below | `spacingVerticalXXXL`; `S` in a [small region](../layout.md) | 32, 8 |
| padding at each side | `spacingHorizontalS`, for a narrow pane in a large window | 8 |

The part ids are `emptystate::part::ICON`, `TITLE`, `DESCRIPTION` and `ACTIONS`.

## Usage

```rust
use gpui_fluent_ui::{
    assets::IconName,
    component::{Button, EmptyState},
    *,
};

struct Tasks;

impl Render for Tasks {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(
            EmptyState::new("no-tasks", "No tasks yet")
                .icon(IconName::TaskListLtr)
                .description("Tasks you add appear here.")
                .action(Button::new("new-task").primary().label("New task")),
        )
    }
}
```

## Variants

| What | Builder | Values |
| --- | --- | --- |
| The title | `new(id, title)` | wraps |
| Glyph | `icon(impl Into<Icon>)` | none by default; an `Icon` given `with_edge` keeps that size (`.small()` and the like do not count), and one given `with_color` that colour, so a failure can use `status_danger_foreground_1` |
| Description | `description(impl Into<SharedString>)` | none by default |
| Ways forward | `action(impl IntoElement)` | each call adds one; the row wraps |
| Heading level | `with_heading_level(usize)` | 2 by default, 1 to 6 |

`EmptyState` is `Styled`. It fills its parent's width and height. In a space
shorter than its parts it starts at the top and overflows at the bottom; put
it in a [`ScrollArea`](../layout.md#scrolling-regions) where that can happen.

A `ScrollArea` gives its content its natural height, so in one an empty
state sits at the top of a tall area and is not centred down it. Tab scrolls
to its actions. With no actions, name the area with
`ScrollArea::tab_stop(name)`, or a keyboard cannot scroll to the rest.

## Writing one

Always give a title: say what is missing, in sentence case and without a full
stop. A blank one leaves the state without a heading.
Use the description for why, or for what to do next. Give an action when there is
something the person can do here, and one primary button at most.

## Keyboard and accessibility

- The title is a heading of the level you choose. Pick the one that fits the
  page's outline.
- The icon is decoration, and is not announced.
- Actions are ordinary buttons and links, reached by Tab in the order given.
  Right to left, the first is on the right.
- It does not announce itself. When it appears because of what the user did,
  as search results do while typing, give the same words to a
  [`PoliteStatus`](politestatus.md) tied to the field. Keep that status
  mounted while the field is, and give it `None` when there are results.
