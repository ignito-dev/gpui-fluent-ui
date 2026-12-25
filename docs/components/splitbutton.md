# SplitButton

A split button is a primary action and, joined to it, a button that opens a
menu of related actions: Save, and beside it a chevron for Save a copy and
Save as template. The action is one click away, and the alternatives are
one more. Each half is a `Button`: the first a plain one, the second a
[menu button](menubutton.md) with its chevron and nothing else. For a button
that only opens a menu, use a menu button; for one whose action has no
alternatives, a [Button](button.md).

![Secondary and primary split buttons, in each state and open](images/splitbutton.png)

## Usage

Give the split button to a [Menu](menu.md) as its trigger. Only the chevron
half toggles the menu and shows whether it is open. The action half runs
its own `on_click`. While the menu is open, a primary or middle press on
the action half closes the menu and consumes the press and its release.
The next primary click runs the action. A right-click on either half closes
the menu and passes through, so a context menu can open in the same press.
On macOS, GPUI delivers Control+click as a right-click.

```rust
use gpui_fluent_ui::{
    component::{Menu, MenuItem, SplitButton},
    *,
};

struct Editor {
    saved: &'static str,
}

impl Render for Editor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Menu::new("save-menu")
            .trigger(
                SplitButton::new("save")
                    .label("Save")
                    .primary()
                    .menu_accessibility_label("More ways to save")
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.saved = "saved";
                        cx.notify();
                    })),
            )
            .item(MenuItem::new("save/copy", "Save a copy").on_click(cx.listener(
                |this, _: &ClickEvent, _, cx| {
                    this.saved = "saved a copy";
                    cx.notify();
                },
            )))
            .item(
                MenuItem::new("save/template", "Save as template").on_click(cx.listener(
                    |this, _: &ClickEvent, _, cx| {
                        this.saved = "saved as a template";
                        cx.notify();
                    },
                )),
            )
    }
}
```

A split button whose second half opens something other than a `Menu` sets
`on_menu_click` and says whether it is open with `expanded(bool)`.

## Variants

| What | Builder | Values |
| --- | --- | --- |
| Appearance | `with_appearance(...)`, `primary()`, `outline()`, `subtle()`, `transparent()` | Both halves take it. Secondary is the default. The line between the halves is the primary half's trailing border: white on a primary split button, the halves' own stroke on secondary and outline, and none on subtle and transparent until the pointer is on the control |
| Size | `small()`, `large()`, `with_size(...)` | 24, 32 or 40px tall. The menu half is 24px wide at small and medium, and 31px at large, where its chevron is 16px |
| Shape | `with_shape(...)`, `circular()` | Rounded by default, pill-shaped or square. Only the outer corners: where the halves meet they are always square |
| Glyph | `icon(...)`, `with_icon_position(...)` | A glyph before the action's label, or after it. With no label the action half is a square glyph-only button; give it an `accessibility_label` |
| Menu glyph | `menu_icon(...)` | A glyph of the application's own in the chevron's place, as Fluent's `menuIcon` |
| Open | `expanded(bool)` | While `true` the menu half takes its appearance's selected colours. A `Menu` sets it |
| Disabled | `disabled(true)` | Both halves refuse activation and leave the tab order |
| Disabled, still focusable | `disabled_focusable(true)` | Both halves look and are announced disabled, and refuse activation, but stay tab stops |
| Access key | `access_key(impl Into<AccessKey>)` | Alt and the key do the action, not open the menu. See [Access keys](README.md#access-keys) |

Each half has its own hover, pressed and focus look, and its own focus ring,
square on the side where the halves meet. `track_focus` and
`track_menu_focus` give each half a focus handle of the application's own.
With `max_w_full()` (or a `min_w`), the primary half shrinks in a row —
including when the split button is a `Menu`'s trigger — while the menu half
keeps its width.

## Keyboard and accessibility

The halves are two tab stops, the action first. Enter and Space activate
the one with focus: the action, or the menu, which then takes the keyboard
as [Menu](menu.md) describes and gives focus back to the menu half when it
closes.

Both halves are `Role::Button`. The action half is named by its label or
its `accessibility_label`. The menu half is named the same way, as Fluent
labels it by the action half, unless `menu_accessibility_label` gives it a
name of its own, such as "More ways to save". It says that it opens a menu,
and whether the menu is expanded or collapsed.

Under `LayoutDirection::Rtl`, the primary action half moves to the right and
the menu half to the left, with their shared divider, joined square corners,
and focus rings mirrored to match.

## High Contrast on rows

The two halves take the row foreground on a highlighted row wherever the row
shows through. A visible separator on that fill follows the same colour.

## Differences from Fluent UI React

Fluent's split button is one component with two button slots; here the
halves are `Button`s and the slots' props are the split button's builders.
Fluent names the menu half with `aria-labelledby` pointing at the action
half; GPUI has no relation between nodes, so the menu half carries the same
name as its own.

The line between the halves and each half's focus ring are drawn as
elements: a GPUI border has one colour, and a GPUI inset shadow is as wide on
every side, while Fluent's menu half has no leading border and its primary
half's trailing border keeps its own colour while focused.

With `wrap_label(true)` and a constrained width, the primary label wraps
as in Fluent's WithLongText story. Both halves grow together so the line
between them spans the control's height.

The menu half's 12px glyph has thin strokes that GPUI rasterizes a little
differently from Chromium: the chevron on Linux, and a filter glyph on macOS
on the high-contrast hover fill. An icon-only split button's chevron sits
half a pixel left of where Chromium centres it. All three are GPUI's
(`apps/gallery/tests/known-differences/splitbutton.txt`).
