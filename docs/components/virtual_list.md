# VirtualList

A virtual list builds only the items in view, however many it has, under a
Fluent scrollbar. Use it for a long run of rows or columns that are the
application's own elements. For rows the user moves through, selects and
activates, use a `List` or a `Tree` with `virtualized`; for rows of fields in
columns, a `DataGrid`.

![Three virtual lists: a hundred thousand rows, rows of different heights, and columns](images/virtual_list.png)

## Usage

The view keeps two things: the size of every item, known up front, and a
`VirtualListScrollHandle`. The list asks the view to render the range of
items in view.

```rust
use std::rc::Rc;

use gpui_fluent_ui::{
    component::{
        VirtualList, VirtualListScrollHandle,
        virtual_list::{ScrollStrategy, ScrollbarMode},
    },
    *,
};

struct Inbox {
    subjects: Vec<SharedString>,
    sizes: Rc<Vec<Size<Pixels>>>,
    scroll: VirtualListScrollHandle,
}

impl Inbox {
    fn new() -> Self {
        let subjects: Vec<SharedString> =
            (0..10_000).map(|ix| format!("Message {ix}").into()).collect();
        let sizes = Rc::new(vec![size(px(320.), px(36.)); subjects.len()]);
        Self {
            subjects,
            sizes,
            scroll: VirtualListScrollHandle::new(),
        }
    }

    fn show_last(&mut self, cx: &mut Context<Self>) {
        self.scroll
            .scroll_to_item(self.subjects.len() - 1, ScrollStrategy::Top);
        cx.notify();
    }
}

impl Render for Inbox {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The list fills its parent: the box gives it a height.
        div().h_96().child(
            VirtualList::vertical(
                "inbox",
                cx.entity(),
                self.sizes.clone(),
                &self.scroll,
                |inbox, range, _, _| {
                    range
                        .map(|ix| div().w_full().h(px(36.)).child(inbox.subjects[ix].clone()))
                        .collect()
                },
            )
            .scrollbar_mode(ScrollbarMode::Always)
            .accessibility_label("Inbox"),
        )
    }
}
```

The sizes are an `Rc<Vec<Size<Pixels>>>` with one entry per item. Only the
height counts in a vertical list and only the width in a horizontal one; the
list never builds an item to measure it. Build the sizes once, and replace
the `Rc` when the items change, not on every frame.

The list fills its parent, so give the parent a height, or a width for a
horizontal list. Each item is laid out as a root element rather than a
stretched flex child: a block-level row already spans the list's width, but a
row whose root is a flex container sizes to its content, so give it
`.w_full()`; in a horizontal list any row needs `.h_full()` to span the
height. `.gap(..)` and padding given to the list go around and between the
items, inside the scrolled content; every other style goes on the frame.

## Variants

| What | Where | Values |
| --- | --- | --- |
| Axis | `VirtualList::vertical(id, view, sizes, &scroll, render)`, `VirtualList::horizontal(..)` | Rows top to bottom, or columns start to end. `render` is `Fn(&mut V, Range<usize>, &mut Window, &mut Context<V>) -> Vec<R>` |
| Scrollbar | `scrollbar_mode(ScrollbarMode)` | `Scrolling` (the theme's default): the thumb shows while the list scrolls, then fades. `Hover`. `Always` |
| Sizing | `with_sizing_behavior(ListSizingBehavior)` | Whether the list takes the size of its parent or of its items |
| Measured item | `with_item_to_measure_index(usize)` | The item measured for the list's size across its axis; the first unless set |
| Name | `accessibility_label(impl Into<SharedString>)` | Makes the frame a list with that name |

The readers `item_count()` and `is_vertical()` give back what it was made
with. `VirtualList` is `Styled`.

`VirtualListScrollHandle` scrolls the list: `scroll_to_item(ix,
ScrollStrategy::Top)` or `ScrollStrategy::Center`, and `scroll_to_bottom()`.
Call `cx.notify()` after. The handle derefs to GPUI's `ScrollHandle`, so
`offset()` and `set_offset()` are there too.

For a scrollbar somewhere else, or a list laid out by hand, upstream's own
pieces are re-exported from `gpui_fluent_ui::component::virtual_list`:
`v_virtual_list`, `h_virtual_list`, and `scrollbar_styles(cx)`, which gives
Base's `Scrollbar::styles` the Fluent thumb.

A region of your own that scrolls needs none of that: use
[`ScrollArea`](../layout.md#scrolling-regions), from the layout module.

## Keyboard and accessibility

With `accessibility_label` the frame is `Role::List` with that name; without
one it is not in the tree, which suits a list that is part of something with
a role of its own, such as a grid. The rows are the application's elements
and carry the role and name it gives them, usually `Role::ListItem`. Only
the rows in view exist, so only they are in the tree: the list does not
report how many items it has or where a row is among them.

The vertical scrollbar sits on the right in LTR and on the left in RTL.
The list has no keys of its own. It scrolls by the wheel, by dragging the
thumb and through the handle. The scrollbar is not in the tree and takes no
focus. Arrow keys, Home, End and a selection are the application's to add.

## Upstream and this library

The virtualization is GPUI Kit's `gpui_base::VirtualList`, untouched.
`VirtualList` here is that element and Base's `Scrollbar`, drawn in Fluent's
`colorScrollbarOverlay`, in one frame. The thumb's colour, width, inset and
radius are this library's. How long the thumb stays after the last scroll,
two seconds, and its fade are Base's defaults, the same as every other
scrollbar in the application. Fluent UI React has no virtual list, so there
is no reference to compare it with.
