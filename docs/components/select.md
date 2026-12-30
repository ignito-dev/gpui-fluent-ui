# Select

A select shows one chosen option from a list and opens the list to choose
another. Use it in a form for one value that is always set, from a short
list the user reads through, such as a colour or a country's region. It is
Fluent's Select: a thin control that has Fluent's frame and opens the
`Dropdown`'s list. The `Dropdown` is the fuller control, with a placeholder,
several options chosen at once, a clear button and a text of its own on the
button; use it when one of those is needed. When the user should type to
find a value, use a `Combobox`.

![Outlined, underlined and filled selects at each size, in each state](images/select.png)

## Usage

The options and the value are the application's: it gives them each frame,
and the select reports the value it would like next without applying it.
Whether the list is open, the option the keyboard is on and the focus are
kept in a `DropdownState` the view keeps, the Dropdown's own, so a Select
and a Dropdown can stand in for each other.

```rust
use gpui_fluent_ui::{
    component::{DropdownState, ListboxOption, Select},
    *,
};

struct Paint {
    colour: Entity<DropdownState>,
    chosen: SharedString,
}

impl Paint {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            colour: cx.new(|cx| DropdownState::new(window, cx)),
            chosen: "green".into(),
        }
    }
}

impl Render for Paint {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Select::new("colour", &self.colour)
            .accessibility_label("Colour")
            .options([
                ListboxOption::new("red", "Red"),
                ListboxOption::new("green", "Green"),
                ListboxOption::new("blue", "Blue"),
            ])
            .selected_value(self.chosen.clone())
            .on_change(cx.listener(|this, value: &SharedString, _, cx| {
                this.chosen = value.clone();
                cx.notify();
            }))
    }
}
```

A select always shows a value. Without `selected_value`, or with a value no
option has, it shows its first option that is not disabled, as a form's
select does, and `value()` says which. `on_change` is called only when the
option chosen is not the one shown.

In a form, a select goes in a `Field` with `Field::control`, which gives it
the field's size and width, marks it invalid while the field shows an error,
and names it.

## Variants

| What | Builder | Values |
| --- | --- | --- |
| Options | `option(ListboxOption)`, `options(..)`, `group(ListboxGroup)` | As a `Dropdown`'s: `ListboxOption::new(value, text)`, with `disabled(bool)`; `ListboxGroup::new(label)`, which ends in a line across the list unless it is the list's last entry |
| Value | `selected_value(impl Into<SharedString>)` | The value of the chosen option |
| Change | `on_change(impl Fn(&SharedString, &mut Window, &mut App) + 'static)` | The value of the option chosen, when it is not the one shown |
| Size | `small()`, `medium()`, `large()` (`Sizable`) | 24px, 32px (default) and 40px tall. Single-line options are 24px in a small field and 32px otherwise, 2px apart. The 24px ones touch in a [compact application](README.md#compact-controls) |
| Appearance | `with_appearance(InputAppearance)` | `Outline` (default), `Underline`, `FilledDarker`, `FilledLighter`: the frame, as an `Input`'s. `FilledLighter` has Background 1's fill (`neutral_background_1`) and is for a surface that is not: Fluent shows it on Background 3 (`neutral_background_3`), and `FilledDarker` on Background 1 |
| Invalid | `invalid(bool)` | Marks the value as failing validation: a red stroke until the select has focus. A disabled select is not drawn invalid |
| Disabled | `disabled(bool)` | Shows the select without letting it be opened or focused |
| Name | `accessibility_label(impl Into<SharedString>)` | The name of the select and of its list |

A select has no least width. Laid out by itself it is as wide as its widest
option, whichever is chosen; a width set through `Styled`, or a `Field`,
makes it as wide as that, and a value too long for it is truncated. The open
list hangs below the frame and is as wide, and never narrower than 160px.
The readers `value()`, `appearance()`, `is_invalid()` and `is_disabled()`
give back what the builders set.

## How it differs from a Dropdown

The closed controls look alike and differ in Fluent's details, which are
Select's own here: the chevron is placed 1px further out and drawn in the
accessible stroke colour rather than a foreground; only the top and sides of
an outline select darken under the pointer, and focus changes no stroke;
every appearance keeps a stroke's room on all four sides, so an underline
select is as tall as the others; a filled select draws no stroke, in high
contrast too; and the focus underline keeps its colour while pressed.

An arrow appears at each edge where more rows are out of view. Hover
over an arrow to scroll by row. Click or tap to move a page with one
row of overlap.

## Keyboard and accessibility

The frame is `Role::ComboBox`, named by `accessibility_label`, with the
shown option's text as its value and saying whether its list is open and
whether it is disabled. It carries the select's own id, as Fluent's
`<select>` takes the component's `id`, so a test finds it with
`window.find(id)`; `select::part::ROOT` is the box around it. The
list is the Dropdown's: a `Role::ListBox` of `Role::ListBoxOption`s that say
whether they are chosen and their place in the list.

| Key | Does |
| --- | --- |
| Up, Down, Space | Open the list on the chosen option |
| Up, Down | With the list open, move the active option, stopping at either end. A disabled option is reached and read out |
| Home, End | Go to the first and the last option |
| A letter | Opens the list on the next option whose text starts with what has been typed in the last half second |
| Enter, Space | Choose the active option and close the list |
| Escape | Closes the list; focus stays on the select |

A primary click opens the list or closes it; any other button on the trigger
closes the list and passes through without being consumed. A primary or middle
press outside closes the list and is consumed along with its paired release so
nothing underneath receives the click, pressed state, release action or focus
change, unless it lands inside another open menu or picker surface (running
ahead of application and control capture handlers requires Fluent's window
root). A right-click (on macOS a Control+click arrives as a right-click) or
another button such as Back or Forward closes it and passes through so a
context menu or navigation can act in the same press. Focus leaving, deactivating the window, or opening a modal dialog above its
layer also dismisses it without consuming input in another window. A click on the select does not reach a clickable element it is inside. While
the list is open the focus stays on the select; because GPUI drops the
active-descendant claim of a list drawn in the popup layer, a shared polite
`Role::Status` live region hosted by Fluent's `Root` announces the
highlighted option (its name, selected and disabled states, and place in the
list) when opened or moved with the keyboard. Pointer-only opening and hovering
stay silent. Under
`LayoutDirection::Rtl`, the closed control mirrors its start/end paddings,
right-aligns its value text, and anchors the chevron to the left edge, and the
open listbox mirrors its option rows and check marks right to left.

## High Contrast on rows

On a highlighted row, transparent fields use the row foreground for their
contents, visible strokes and focus underline. A field with its own opaque
surface retains its own colours.

## Differences from Fluent UI React

Fluent's Select is the browser's own `<select>` in a Fluent frame: the frame
is Fluent's and the open list is the browser's, which looks and behaves as
each platform's does. GPUI has no native list, so this one opens the
Dropdown's, and the keys are the Dropdown's on every platform: Up and Down
do not change the value of a closed select, as they do on Windows. Options
are `ListboxOption` and `ListboxGroup` rather than `<option>` and
`<optgroup>`. Fluent's `value` and `onChange` are `selected_value` and
`on_change`; its uncontrolled `defaultValue` and the native `multiple` are
not built (a `Dropdown` chooses several).
