# Popover

A popover is a surface of content that opens next to its trigger when the
trigger is pressed, and closes on Escape or a press outside. Use it for a
small task or a few controls that belong to one button, such as filters. For
a list of commands use a `Menu`; for a line of text that names or describes a
control use a `Tooltip`; for a decision the rest of the window waits on use a
`Dialog`.

![The popover page's triggers, one for each appearance, size, side and arrow; the surfaces open on a press](images/popover.png)

## Usage

Left to itself, a popover keeps whether it is open, by its element id: a
press on the trigger opens it and Escape, a press outside or a second press
on the trigger closes it. A view that needs to know, or to open it from
somewhere else, holds the state and passes it in with `open`:

```rust
use gpui_fluent_ui::{
    component::{Button, Popover, SurfacePlacement, Text},
    *,
};

struct Filters {
    open: bool,
}

impl Render for Filters {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Popover::new("filters")
            .trigger(Button::new("filters-button").label("Filters"))
            .with_placement(SurfacePlacement::Below)
            .with_arrow(true)
            .accessibility_label("Filters")
            .open(self.open)
            .on_open_change(cx.listener(|this, open: &bool, _, cx| {
                this.open = *open;
                cx.notify();
            }))
            .child(Text::new("Show only the tasks assigned to you."))
            .child(Button::new("apply").primary().label("Apply"))
    }
}
```

## Variants

| What | Builder | Values |
| --- | --- | --- |
| Colouring | `with_appearance(PopoverAppearance)`, or `brand()`, `inverted()` | `Default`: the neutral surface. `Brand`: the brand colour, for a teaching moment. `Inverted`: the static dark surface, the same in the light and the dark theme |
| Size | `small()`, `medium()`, `large()` (`Sizable`) | The padding around the content: 12px, 16px (default), 20px |
| Placement | `with_placement(SurfacePlacement)` | `Above` (default), `Below`, `Before`, `After`, centred on the trigger. `Before` and `After` are the start and end of the line. The surface slides along its side to stay inside the window; it does not move to the opposite side |
| Arrow | `with_arrow(bool)` | Off by default: the surface touches its trigger. On, it stands off by the arrow's height, 6px small and 8px medium or large |
| Open, controlled | `open(bool)` | The popover shows this, and still reports every change it would like |
| Open, uncontrolled | `default_open(bool)` | Whether a popover never given `open` starts open |
| Focus trap | `trap_focus(bool)` | Off by default: Tab leaves the surface for the page. On, Tab and Shift+Tab stay inside it while it is open |
| Press outside | `overlay_closable(bool)` | On by default. Off, only Escape and the trigger close it |
| Name | `accessibility_label(impl Into<SharedString>)` | Names the surface |
| Open change | `on_open_change(impl Fn(&bool, &mut Window, &mut App) + 'static)` | Called with `true` when the trigger is activated, and `false` on Escape, on a press outside and when the trigger is activated again |

`trigger` takes any element that is `Selectable`, usually a `Button`. A
trigger with a pixel/rem `min_w` or `max_w`, `max_w_full()`, or
`overflow_hidden()` shrinks in a row or column as it does without a popover.
The surface's content is the popover's children (`Popover` is a
`ParentElement`), and `Popover` is `Styled`. The readers `appearance()`,
`placement()`, `has_arrow()`, `is_focus_trapped()` and
`is_overlay_closable()` give back what the builders set. The surface slides
into place as it opens, and under reduced motion it is simply there. Under
`LayoutDirection::Rtl`, `SurfacePlacement::Before` opens to the right of the
trigger and `After` to the left, with the arrow and entrance slide mirrored to
match.

Keep a popover at one place in the element tree. Under an element that is
given a new id on every render it is a new popover each time; one that is
controlled open opens again each time, which draws the window again, and the
window does not stop drawing.

A menu, list or calendar that opens from a control in the popover belongs to
it, and so does a [command palette](commandpalette.md): a press in one leaves
the popover open. A primary press outside both closes the menu, and the next one
the popover.

See [Dialog](dialog.md#keyboard-and-accessibility) for the first frame of
a modal dialog, when a popover can still take input, and for which surfaces
stay open or return when the dialog closes.

## Keyboard and accessibility

Base's `Popover` owns the behaviour. The surface is `Role::Dialog`; given an
`accessibility_label`, it holds a `Role::Group` with that name, since Base's
dialog node takes none. The trigger says whether the popover is open,
through `Selectable::open`, which on a `Button` is `expanded`. When
`overlay_closable` is enabled, Base's `Popover` closes on an outside press
and lets that press reach the underlying target.

| Key | Does |
| --- | --- |
| Enter, Space | On the trigger, open the popover |
| Tab | Opening moves focus to the surface; the first Tab goes to the first control inside. Without `trap_focus`, Tab goes on out of the surface |
| Escape | Closes the popover and gives focus back to the trigger, also when `overlay_closable` is off |

The [access keys](README.md#when-the-letters-show) in it are underlined from the
start when the keyboard opened it, and otherwise once Alt is pressed.

With `trap_focus(false)` in a composite list row or a navigable grid cell,
Shift+Tab from the first stop returns to the trigger. Tab from the last
stop continues to the next control after the trigger. The popover stays
open in both cases.

## Differences from Fluent UI React

Fluent's `positioning` is `with_placement`, with four sides and no
alignment along them, and a surface that runs out of room slides along its
side rather than flipping. `withArrow` is `with_arrow`, `trapFocus` is
`trap_focus`, and the inline and hover-to-open forms are not built.
