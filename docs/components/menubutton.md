# MenuButton

A menu button is a button that opens a menu: a chevron after its label says
so, and while the menu is open the button is drawn selected. It is a
`Button` made with `menu_button()`, so it has every appearance, size and
shape a button has. For a button whose own action is one click away and
whose menu holds alternatives, there is [SplitButton](splitbutton.md).

![Secondary and primary menu buttons, in each state and open](images/menubutton.png)

## Usage

Give the button to a `Menu` as its trigger. The menu opens from it, and
tells it whether the menu is open, which draws it selected.

```rust
use gpui_fluent_ui::{
    component::{Button, Menu, MenuItem},
    *,
};

struct Board {
    sort: &'static str,
}

impl Render for Board {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Menu::new("sort-menu")
            .trigger(Button::new("sort").label("Sort").menu_button())
            .item(
                MenuItem::new("sort/due", "By due date").on_click(cx.listener(
                    |this, _: &ClickEvent, _, cx| {
                        this.sort = "due";
                        cx.notify();
                    },
                )),
            )
            .item(
                MenuItem::new("sort/name", "By name").on_click(cx.listener(
                    |this, _: &ClickEvent, _, cx| {
                        this.sort = "name";
                        cx.notify();
                    },
                )),
            )
    }
}
```

A button that opens something else, a `Popover` or a surface of the
application's own, says whether it is open with `expanded(bool)`.

## Variants

Everything in [Button](button.md)'s table applies. What `menu_button()`
changes:

| What | Builder | Values |
| --- | --- | --- |
| Chevron | `menu_button()` | Fluent's `ChevronDownRegular` after the content: 12px on a small or medium button, 16px on a large one, in the label's colour |
| Open | `expanded(bool)` | While `true` the button takes its appearance's selected colours, and an outline button its 3px stroke. A `Menu` sets it on its trigger |
| Glyph only | `icon(...)` with no label | A square button with the glyph and no chevron, as in Fluent. Give it an `accessibility_label` |

A glyph is always before the label of a menu button, whatever
`with_icon_position` says: the chevron is the one thing after it.
`is_menu_button()` reports whether the button is one.

## Keyboard and accessibility

A menu button is `Role::Button`, named by its label or its
`accessibility_label`. It says that it opens a menu, and whether the menu is
expanded or collapsed.
Enter and Space open the menu, as a click does, and the menu takes the
keyboard from there: see [Menu](menu.md).

## High Contrast on rows

On a highlighted row, subtle, transparent and outline buttons use the row
foreground for exposed labels, icons and visible strokes. Primary and
secondary faces keep their own colour pairs. This also applies to toggle and
menu buttons.

## Differences from Fluent UI React

Use `Button::wrap_label(true)` with a constrained width to reproduce the
WithLongText story. The chevron stays vertically centred beside the label.

`MenuButton` is `menu_button()` on a `Button`, not a component of its own.
Fluent's `aria-haspopup="menu"` is written on the button's node directly,
GPUI having no setter for it.
Fluent's `menuIcon` slot, which replaces the chevron, is not built.
