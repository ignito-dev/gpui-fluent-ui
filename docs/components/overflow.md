# Overflow

An overflow is a row or column of items that hides the ones that do not fit
and shows a menu in their place. Use it for a bar of actions in a region
whose width changes: a window's command bar, the header of a resizable
pane. For a bar that always fits, use a `Toolbar` or a plain row.

![A bar of five actions at full width, and narrower with two of them behind a menu, hidden from the start and from the end](images/overflow.png)

## Usage

The application gives the overflow its items, each under an id, and a
function that builds the menu from the ids of the hidden ones. The overflow
decides which items to hide while the frame is drawn, from the room it has
in that frame. It keeps nothing between frames.

```rust
use gpui_fluent_ui::{
    assets::IconName,
    component::{Button, Menu, MenuItem, Overflow, OverflowItem},
    *,
};

const ACTIONS: [&str; 5] = ["New", "Open", "Save", "Print", "Share"];

struct Commands {
    last: Option<&'static str>,
}

impl Commands {
    fn run(&mut self, action: &'static str, cx: &mut Context<Self>) {
        self.last = Some(action);
        cx.notify();
    }
}

impl Render for Commands {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        let mut bar = Overflow::new("commands")
            .role(Role::Group)
            .accessibility_label("File actions")
            .item_gap(px(4.))
            .w_full();
        for action in ACTIONS {
            let button = Button::new(action).label(action).on_click(cx.listener(
                move |this, _: &ClickEvent, _, cx| this.run(action, cx),
            ));
            bar = bar.item(OverflowItem::new(action, button));
        }
        bar.menu(move |hidden| {
            let items = ACTIONS
                .into_iter()
                .filter(|action| hidden.contains(&ElementId::from(*action)))
                .map(|action| {
                    let view = view.clone();
                    MenuItem::new(format!("menu-{action}"), action).on_click(move |_, _, cx| {
                        view.update(cx, |this, cx| this.run(action, cx));
                    })
                });
            Menu::new("more")
                .trigger(
                    Button::new("more-trigger")
                        .icon(IconName::MoreHorizontal)
                        .accessibility_label(format!("{} more actions", hidden.len())),
                )
                .entries(items)
                .into_any_element()
        })
    }
}
```

The menu builder is called while the frame is drawn, after the view's
`render` has returned, so it cannot use `cx.listener`. It reaches the view
through a handle taken in `render`, as above.

What the builder returns is shown after the visible items while any item is
hidden. Its box is part of what has to fit, so return the menu's trigger, a
button, with the menu's surface floating over the page. The builder is
called a second time in a frame when the trigger's own size moves another
item into the menu.

## Variants

On `Overflow`:

| What | Builder | Values |
| --- | --- | --- |
| Direction | `axis(Axis)`, or `vertical()` for `axis(Axis::Vertical)` | `Axis::Horizontal` (default): a row, measured by width. `Axis::Vertical`: a column, measured by height, with every item stretched to the width of the widest |
| Which end goes first | `direction(OverflowDirection)` | Among items of the same priority. `End` (default): the last items are hidden first. `Start`: the first ones |
| Room kept free | `padding(Pixels)` | Room left at the end of the container, which the gaps between items are expected to fit in. 10px by default |
| Least shown | `minimum_visible(usize)` | How many items stay visible whatever the room. 0 by default |
| Gap | `item_gap(Pixels)` | The space between neighbouring items, the menu included. None by default |
| Items | `item(OverflowItem)` | In the order they are added |
| Dividers | `divider(OverflowDivider)` | In its place among the items |
| Menu | `menu(impl Fn(&[ElementId]) -> AnyElement + 'static)` | Builds what stands for the hidden items, from their ids in their order |
| Role | `role(Role)` | The container's role. It has none unless given one |
| Name | `accessibility_label(impl Into<SharedString>)` | The container's name |

On `OverflowItem::new(id, element)`:

| What | Builder | Values |
| --- | --- | --- |
| Priority | `priority(i32)` | Items of higher priority are hidden later. 0 by default |
| Pinned | `pinned(bool)` | A pinned item is never hidden |
| Group | `group(impl Into<SharedString>)` | The group whose divider is shown while any of its items is |

`OverflowDivider::new(group, element)` is shown while any item of `group`
is visible, and hidden with the last of them. Its element is anything: a
`ToolbarDivider`, a `Divider`.

Gaps are not counted when the overflow decides what fits; `padding` is the
room kept for them.

`Overflow` is `Styled`: give it the width, or for a column the height, it
is to fit its items in, such as `w_full()`. It asks for the room all its
items take and shrinks to what its parent gives it. Horizontal rows centre
items on their cross axis by default and vertical columns stretch items to
the width of the widest; `items_start()`, `items_center()`, `items_end()` and
`items_stretch()` override that alignment. `is_vertical()` reports the axis.

## Keyboard and accessibility

The container has no role and no name unless given them with `role` and
`accessibility_label`; `Role::Group` with a name suits a bar of actions. The
items keep their own roles, names and keys.

A hidden item is not drawn and takes no pointer, no focus and no tab stop:
Tab goes from the last visible item to the menu's trigger. The hidden
actions are reached through the menu, whose items the application builds.

Under a right-to-left layout direction, a horizontal `Overflow` lays visible
items out from the right edge leftward, hides overflowing items from the
logical end (`OverflowDirection::End` = left edge), and places the overflow
menu trigger on the left.

## Differences from Fluent UI React

In Fluent UI React the items, the dividers and the menu register themselves
with the `Overflow` around them. Here they are given to the container, and
the menu is built from the ids of the hidden items. The algorithm that picks
the items to hide is Fluent's, and so is the default `padding` of 10px.
`overflowAxis` is `axis`, `overflowDirection` is `direction` and
`minimumVisible` is `minimum_visible`.
