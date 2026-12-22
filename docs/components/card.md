# Card

A card is a surface that groups content about one subject: a header, a
preview, body content and a footer, each optional. Use cards for items the
user scans and opens one at a time, such as files or reports. A card can be
static, clickable or selectable. For rows of items with the same fields, use
a `List` or a `DataGrid`.

![Filled, filled alternative and outline cards at each size, vertical and horizontal](images/card.png)

## Usage

A static card holds content and has no role of its own:

```rust
use gpui_fluent_ui::{
    component::{Button, Card, CardFooter, CardHeader},
    *,
};

struct Report;

impl Render for Report {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Card::new("report")
            .w_72()
            .header(
                CardHeader::new()
                    .header("Quarterly report")
                    .description("Updated today"),
            )
            .child("Revenue grew in every region.")
            .footer(CardFooter::new().child(Button::new("open").label("Open")))
    }
}
```

A selectable card shows the selection the application gives it and reports
the selection a click, Enter or Space asks for:

```rust
use gpui_fluent_ui::{
    component::{Card, CardHeader},
    *,
};

struct Choice {
    selected: bool,
}

impl Render for Choice {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Card::new("plan")
            .accessibility_label("Team plan")
            .selected(self.selected)
            .on_selection_change(cx.listener(|this, selected: &bool, _, cx| {
                this.selected = *selected;
                cx.notify();
            }))
            .header(CardHeader::new().header("Team plan"))
    }
}
```

## Variants

On `Card`:

| What | Builder | Values |
| --- | --- | --- |
| Surface | `with_appearance(CardAppearance)` | `Filled` (default): a raised surface. `FilledAlternative`: one step darker, for a card on a white surface. `Outline`: no surface, a stroke. `Subtle`: no surface and no stroke until hovered or selected |
| Direction | `axis(Axis)`, or `horizontal()` for `axis(Axis::Horizontal)` | `Axis::Vertical` (default): content in a column. `Axis::Horizontal`: in a row, centred across it |
| Size | `small()`, `medium()`, `large()` (`Sizable`) | The padding, the gap between items and the corner radius. Medium by default |
| Clickable | `on_click(impl Fn(&ClickEvent, &mut Window, &mut App) + 'static)` | Makes the card a button |
| Selectable | `selected(bool)` | Makes the card a toggle showing this selection |
| Selection change | `on_selection_change(impl Fn(&bool, &mut Window, &mut App) + 'static)` | Called with the opposite of the current selection |
| Disabled | `disabled(bool)` | Takes an interactive card out of pointer and keyboard use |
| Floating action | `floating_action(impl IntoElement)` | An element over the top-right corner, outside the flow: a selection checkbox or a menu button |
| Name | `accessibility_label(impl Into<SharedString>)` | The name of an interactive card |
| Focus | `track_focus(&FocusHandle)`, `tab_index(isize)` (0 by default), `tab_stop(bool)` (on by default) | For an interactive card |

The content runs in the order it is added: `header(CardHeader)`,
`preview(CardPreview)`, `footer(CardFooter)` and any child (`Card` is a
`ParentElement`). A preview at the start or end of the card runs out to the
card's edges. In a horizontal card the last item, when it is a header or a
footer, takes the room left in the row.

A header's image and action keep their size. The title and description wrap
in the space between them. Use `truncate()` on the text to keep a title on one line
and show an ellipsis where it is cut short.

The parts:

| Part | Builders |
| --- | --- |
| `CardHeader::new()` | `image(impl IntoElement)` before the text; `header(impl IntoElement)`, the title; `description(impl IntoElement)`, the line under it; `action(impl IntoElement)` at the end |
| `CardPreview::new()` | Its children are the media; `logo(impl IntoElement)` over the bottom-left corner |
| `CardFooter::new()` | Its children are a row of actions; `action(impl IntoElement)` at the far end |

The gallery follows Fluent's footer stories by placing 16px Reply and Share glyphs in medium buttons' 20px icon slots with `Button::icon_element`.

The readers `is_vertical()`, `is_disabled()` and `is_selected()` report what
the builders set. All four types are `Styled`.

## Keyboard and accessibility

A static card has no role and is not a tab stop. A card given `on_click` is
a Base `Button` at its root: `Role::Button`, named by `accessibility_label`.
A card given `selected` is a toggle button that says whether it is pressed.
A disabled card says so and ignores clicks and keys.

An interactive card is a tab stop unless `tab_stop(false)`. Enter and Space
activate it, or toggle a selectable one. Keyboard focus draws a ring inside
the card's edge; a click focuses it without the ring. A click on a card does
not reach a clickable element the card is inside.

Under `LayoutDirection::Rtl`, horizontal cards mirror their part order and
preview corners, `CardHeader` places the image on the right and action on the
left, `CardPreview::logo` anchors to the bottom-right, `CardFooter` mirrors its
actions with the trailing action on the left, and `floating_action` moves to
the top-left corner.

In High Contrast, a highlighted card uses the highlight foreground for
its text, exposed controls and inset keyboard focus stroke. A preview
keeps its own image surface.

## Differences from Fluent UI React

Fluent announces a selectable card through a hidden checkbox; here the card
itself is the toggle button. `onSelectionChange` is `on_selection_change`,
told the next selection, and Fluent's uncontrolled `defaultSelected` is not
built. `orientation` is `axis` or `horizontal()`. A selected card's bottom
corners are drawn with a 3px radius where the browser's is 4px, in the light
theme.
