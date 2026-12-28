# Accordion

An accordion is a column of headers, each of which opens and closes the
content below it. Use it to let the user show one section of a long page at
a time, such as groups of settings. To switch between views that replace one
another, use a `TabList`; to show a hierarchy of items, use a `Tree`.

![Medium accordions with the chevron at the start, in block and inline layouts](images/accordion.png)

## Usage

Which items are open is the application's. The accordion shows the items
named by `open_items` and reports, through `on_open_items_change`, the open
items a header asks for; it does not change them itself.

```rust
use gpui_fluent_ui::{
    component::{Accordion, AccordionItem},
    *,
};

struct Settings {
    open: Vec<SharedString>,
}

impl Render for Settings {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Accordion::new("settings")
            .item(AccordionItem::new("general", "General").child("Language and region"))
            .item(AccordionItem::new("privacy", "Privacy").child("Who can see your profile"))
            .open_items(self.open.clone())
            .collapsible(true)
            .on_open_items_change(cx.listener(|this, open: &[SharedString], _, cx| {
                this.open = open.to_vec();
                cx.notify();
            }))
    }
}
```

`AccordionItem::new(value, label)` takes the item's value, which is the
accordion's name for it and the item's element id, and the header's label.
The item's children are its content; a closed item's content is not built.

To draw something else where the chevron is, give the accordion a glyph for
a closed item and one for an open item:

```rust
use gpui_fluent_ui::{
    assets::IconName,
    component::{Accordion, AccordionItem},
    *,
};

fn questions(open: Vec<SharedString>) -> Accordion {
    Accordion::new("questions")
        .expand_icons(IconName::AddFilled, IconName::SubtractFilled)
        .item(AccordionItem::new("returns", "Can I return it?").child("Within 30 days."))
        .item(AccordionItem::new("delivery", "When will it arrive?").child("In a week."))
        .open_items(open)
        .collapsible(true)
}
```

## Variants

On `Accordion`:

| What | Builder | Values |
| --- | --- | --- |
| Items | `item(AccordionItem)`, `items(impl IntoIterator<Item = AccordionItem>)` | Added after the others, in order |
| Open items | `open_items(impl IntoIterator<Item = impl Into<SharedString>>)` | The values of the open items. None by default |
| Change | `on_open_items_change(impl Fn(&[SharedString], &mut Window, &mut App) + 'static)` | Called with the open items a click, Enter or Space would leave |
| More than one open | `multiple(bool)` | Off: opening an item closes the others |
| All closed | `collapsible(bool)` | Off: the last open item cannot be closed |
| Header size | `with_accordion_size(AccordionSize)` | `Small` (32px, 12px text), `Medium` (44px, 14px text, default), `Large` (44px, 16px text), `ExtraLarge` (44px, 20px text) |
| Size by tier | `small()`, `medium()`, `large()` (`Sizable`) | `AccordionSize::Small`, `Medium`, `Large` |
| Chevron | `with_expand_icon_position(AccordionExpandIconPosition)` | `Start` (default): before the label, pointing at it while closed and down while open. `End`: at the far end, pointing down while closed and up while open |
| In the chevron's place | `expand_icons(closed: IconName, open: IconName)` | A glyph for every closed item's header and one for every open item's, 20px, in the header's colour, at the chevron's end. Neither is turned |
| Header width | `inline(bool)` | Off: each header is as wide as the accordion. On: as wide as its content |
| Heading level | `heading_level(usize)` | Counted from 1, 3 by default |

On `AccordionItem`:

| What | Builder |
| --- | --- |
| Header focus | `track_focus(&FocusHandle)` targets this enabled header |
| Icon before the label | `icon(impl Into<Icon>)`, 20px, or 16px like the chevron in a small header of a [compact application](icon.md#in-a-compact-application), in the header's colour unless it has its own |
| In the chevron's place | `expand_icons(closed: IconName, open: IconName)`: this item's glyphs, whatever the accordion's are |
| Disabled | `disabled(bool)`: the header ignores the pointer and the keyboard |

The chevron turns over a short transition; a glyph in its place changes
with the item and is not turned. The readers `open_values()`,
`expand_icon_position()`, `custom_expand_icons()`, `AccordionItem::value()`,
`AccordionItem::is_disabled()` and `AccordionItem::custom_expand_icons()`
report what the builders set.
`toggled(&SharedString)` returns the open items that activating a header
would leave, which is what `on_open_items_change` is called with.
`Accordion` is `Styled`. Under a right-to-left layout direction, the header
order, paddings, inline alignment and panel text alignment mirror, and a
closed `Start` chevron points left toward the label.

## Keyboard and accessibility

Pass a stable handle to `AccordionItem::track_focus(&handle)` for each
header you want to target. Calling `handle.focus(window, cx)` moves focus
to that enabled header without changing which panels are open.

The roles, the expanded state and the heading level come from Base's
accordion. The accordion is `Role::Group`. Each header is `Role::Heading`
holding a `Role::Button`, named by the label, that says whether its item is
expanded; an open item's content is `Role::Region`. A disabled header's
button is disabled.

Each enabled header is a tab stop; Tab skips a disabled one. Enter and Space
toggle the focused header's item, as a click does. Keyboard focus draws a
ring around the header. A click on a header does not reach a clickable
element the accordion is inside.

## Differences from Fluent UI React

`openItems` and `onToggle` are `open_items` and `on_open_items_change`, which
is told the next open items rather than the toggled one. `defaultOpenItems`
is not built: the open items are always the application's. `expandIconPosition`
is `with_expand_icon_position`.

Fluent's `expandIcon` is a slot on each `AccordionHeader`, which the
application fills with the element for the item's state. Here it is
`expand_icons`, a pair of bundled glyphs the accordion chooses between, set
once on the accordion or on one item.
