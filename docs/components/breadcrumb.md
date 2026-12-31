# Breadcrumb

A breadcrumb shows the path from the top of a hierarchy to the current page:
each ancestor is a link back to its place, with a chevron between each two.
Use it where the user moves down through folders or nested pages and wants a
way back up. To move between pages at the same level, use a `TabList` or a
`Nav`.

![Breadcrumbs in each focus mode, with an ancestor and the current page, and a long path whose names are cut](images/breadcrumb.png)

## Usage

```rust
use gpui_fluent_ui::{
    component::{Breadcrumb, BreadcrumbItem},
    *,
};

struct Browser {
    folder: SharedString,
}

impl Render for Browser {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Breadcrumb::new("path")
            .accessibility_label("File path")
            .item(BreadcrumbItem::new("files", "Files"))
            .item(BreadcrumbItem::new("reports", "Reports").current(true))
            .on_select(cx.listener(|this, value: &SharedString, _, cx| {
                this.folder = value.clone();
                cx.notify();
            }))
    }
}
```

`BreadcrumbItem::new(value, label)` takes the value the item is reported by,
which also names its element, and the label it shows. Activating an
ancestor, or an item in the overflow menu, calls `on_select` with its value.
The current page does nothing when activated.

## Variants

On `Breadcrumb`:

| What | Builder | Values |
| --- | --- | --- |
| Items | `item(BreadcrumbItem)`, `items(impl IntoIterator<Item = BreadcrumbItem>)` | Added at the end of the path |
| Selection | `on_select(impl Fn(&SharedString, &mut Window, &mut App) + 'static)` | |
| Size | `small()`, `medium()`, `large()` (`Sizable`) | Medium by default |
| Keyboard | `with_focus_mode(BreadcrumbFocusMode)` | `Tab` (default) or `Arrow`: see below |
| Name | `accessibility_label(impl Into<SharedString>)` | The navigation landmark's name, such as "File path" |
| Collapsing | `max_displayed_items(usize)`, `overflow_index(usize)` | 6 and 1 by default |
| Overflow button's name | `overflow_label(impl Into<SharedString>)` | "More items" by default |
| Long names | `max_name_length(usize)` | Cuts each name in the row past that many characters: see below. Names are shown whole by default |

On `BreadcrumbItem`:

| What | Builder |
| --- | --- |
| Current page | `current(bool)`: a button in a stronger weight, not a link |
| Disabled | `disabled(bool)`: not activated and not a tab stop |
| Glyph before the label | `icon(impl Into<Icon>)`, drawn at the breadcrumb's glyph size in the item's colour, whatever edge or colour the icon has |
| Glyph from an SVG document | `icon_svg(impl Into<Arc<[u8]>>)`, painted in the item's colour: see [SVG colours](#svg-colours) |
| Glyph under the pointer | `hover_icon(impl Into<Icon>)` or `hover_icon_svg(impl Into<Arc<[u8]>>)`: shown instead of the icon while an ancestor is hovered or pressed, usually the filled variant (`IconName::FolderFilled` for `IconName::Folder`), as Fluent's own examples pass it. The current page and a disabled item keep their icon |
| Tooltip held shown | `tooltip_visible(bool)`: for an item whose name is cut, holds its tooltip shown or hidden whatever the pointer and the focus do |

## SVG colours

A breadcrumb glyph is painted in the item's colour in every state. This
holds for `icon` and `icon_svg`.

- A shape with no colour of its own takes the item's colour.
- So does `currentColor`, as a `fill` or a `stroke`.
- A colour set on a shape or a group shows, such as `fill="red"`. Colour
  icons keep their colours this way.
- A `fill` on the root `<svg>` element is replaced. `fill="none"` is kept,
  so a stroked drawing stays unfilled. Give its stroke `currentColor`.
- An opacity in the document is kept, and applies to the item's colour too.
- A colour from a `style` attribute or a `<style>` element wins over the
  item's, as in any SVG.
- A document that is not valid SVG leaves the glyph's place empty.

The overflow menu draws each glyph in one colour, like every menu icon.

A path longer than `max_displayed_items` is collapsed as Fluent's is: the
items from `overflow_index` on are taken out of the row and listed in a menu
that a "more" button opens in their place. With the defaults the first item
stays and the ones after it collapse.

## Long names

Fluent's BreadcrumbWithTooltip story cuts each name longer than 30
characters to its first 30 and three full stops ("...", not an ellipsis
character), and wraps the item in a tooltip with an arrow that holds the
whole name. `max_name_length` does the same for every item in the row;
`breadcrumb::MAX_NAME_LENGTH` is Fluent's 30. The tooltip shows above the
item while the pointer rests on it or the keyboard focus is on it. The item
is still named by its whole name, and the overflow menu lists the collapsed
items' whole names.

```rust
use gpui_fluent_ui::{
    component::{Breadcrumb, BreadcrumbItem, breadcrumb::MAX_NAME_LENGTH},
    *,
};

struct Reviews;

impl Render for Reviews {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Breadcrumb::new("path")
            .accessibility_label("File path")
            .max_name_length(MAX_NAME_LENGTH)
            .item(BreadcrumbItem::new("files", "Files"))
            // Shown as "Quarterly plans for every regi...".
            .item(BreadcrumbItem::new("plans", "Quarterly plans for every region"))
            .item(BreadcrumbItem::new("reviews", "Reviews of the annual report draft").current(true))
    }
}
```

The cut is Fluent's `truncateBreadcrumbLongName`, which
`breadcrumb::truncate_long_name(content, max)` is, with
`breadcrumb::is_truncatable(content, max)` for its
`isTruncatableBreadcrumbContent`: a long name is trimmed before it is cut,
and characters are counted in UTF-16 code units, as JavaScript counts them.

The readers `focus_mode()`, `BreadcrumbItem::value()`, `label()`,
`is_current()` and `is_disabled()` report what the builders set.
`Breadcrumb` is `Styled`.

## Keyboard and accessibility

The breadcrumb is `Role::Navigation`, named by `accessibility_label`, holding
a `Role::List`. An ancestor is `Role::Link` and the current page
`Role::Button`, each named by its label. The overflow button is
`Role::Button`, named by `overflow_label`, and says whether its menu is
expanded.

- `BreadcrumbFocusMode::Tab`: every enabled item is a tab stop; the arrow
  keys do nothing.
- `BreadcrumbFocusMode::Arrow`: the breadcrumb is one tab stop. Left and
  Right move visually left and right between its items, wrapping at either
  end (mirroring under `LayoutDirection::Rtl`); Home and End go to the first
  and the last. Tab comes back to the item the keyboard left.

Under `LayoutDirection::Rtl`, the list runs right to left, item icons sit to
the right of their labels, and divider chevrons flip to point left.

Enter and Space activate a focused ancestor. A click on an item does not
reach a clickable element the breadcrumb is inside.

## Differences from Fluent UI React

The overflow trigger is a 32px subtle button at every breadcrumb size,
as in Fluent's BreadcrumbWithOverflow story. Its ellipsis fills in under
the pointer. The open menu includes the glyphs of collapsed items.

Fluent's `focusMode` is `with_focus_mode`, and `maxDisplayedItems` and
`overflowIndex` are builders on the breadcrumb itself rather than arguments
to `partitionBreadcrumbItems`. Fluent's breadcrumb does not cut names itself:
its story does, with exported helpers, which `max_name_length` applies to
every item. A small breadcrumb is a pixel and a half wider than in the
browser, and a path of long names up to two pixels wider, because each
label's width is rounded up to a whole pixel.
