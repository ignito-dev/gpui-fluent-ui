# Dropdown

A dropdown is a button showing the chosen option, which opens a list to
choose from. Use it in a form for one value, or a few, from a short list the
user reads through. When the user should type to find or enter a value, use
a `Combobox`; for several choices shown as tags, a `TagPicker`; for a few
options that all fit on the page, a `RadioGroup`.

![Outlined and underlined dropdowns at each size, in each state](images/dropdown.png)

## Usage

The options and the selection are the application's: it gives them each
frame, and the dropdown reports the selection it would like next without
applying it. Whether the list is open, the option the keyboard is on and the
trigger's focus are kept in a `DropdownState` the view keeps.

```rust
use gpui_fluent_ui::{
    component::{Dropdown, DropdownState, ListboxGroup, ListboxOption},
    *,
};

struct Order {
    fruit: Entity<DropdownState>,
    chosen: SharedString,
}

impl Order {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            fruit: cx.new(|cx| DropdownState::new(window, cx)),
            chosen: "apple".into(),
        }
    }
}

impl Render for Order {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Dropdown::new("fruit", &self.fruit)
            .accessibility_label("Fruit")
            .option(ListboxOption::new("apple", "Apple"))
            .option(ListboxOption::new("pear", "Pear"))
            .group(
                ListboxGroup::new("Out of season")
                    .option(ListboxOption::new("cherry", "Cherry").disabled(true)),
            )
            .selected_values([self.chosen.clone()])
            .on_select(cx.listener(|this, value: &SharedString, _, cx| {
                this.chosen = value.clone();
                cx.notify();
            }))
    }
}
```

`on_select` is for a dropdown where one option is chosen at a time. A
multiselect or clearable dropdown reports through `on_change`, which is told
every value it would like chosen, or none.

## Variants

| What | Builder | Values |
| --- | --- | --- |
| Options | `option(ListboxOption)`, `options(..)`, `group(ListboxGroup)` | `ListboxOption::new(value, text)`: `value` is its key, what the selection names it by and its element id, unique in its list; `text` is what is shown and read out. `disabled(bool)` shows it without letting it be chosen. `ListboxGroup::new(label)` holds options under a label. A group that is not the list's last entry ends in a line across the list; the last has none |
| Selection | `selected_values(impl IntoIterator<Item = impl Into<SharedString>>)` | The chosen values: one, or several in a multiselect dropdown |
| Change | `on_change(impl Fn(&[SharedString], &mut Window, &mut App) + 'static)` | Every value the dropdown would like chosen, or none when it is cleared |
| Select | `on_select(impl Fn(&SharedString, &mut Window, &mut App) + 'static)` | The value of the chosen option. Not called in a multiselect dropdown, nor when the selection is cleared. With both set, `on_change` is called first |
| Multiselect | `multiselect(bool)` | Several options can be chosen, each with a checkbox, and the list stays open while they are |
| Clearable | `clearable(bool)` | A button that clears the selection in place of the chevron while something is chosen. Delete and Backspace on the trigger clear it too |
| Size | `small()`, `medium()`, `large()` (`Sizable`) | 24px, 32px (default) and 40px tall. Single-line options are 24px in a small field and 32px otherwise, 2px apart. The 24px ones touch in a [compact application](README.md#compact-controls) |
| Option size | `with_listbox_size(FluentSize)` | Overrides the field tier for options and group labels. Use `Medium` to keep Fluent UI React’s 32px rows, and the 2px between them, in a compact field |
| Appearance | `with_appearance(InputAppearance)` | `Outline` (default), `Underline`, `FilledDarker`, `FilledLighter`: the frame, as an `Input`'s. `FilledLighter` has Background 1's fill (`neutral_background_1`) and is for a surface that is not: Fluent shows it on Background 3 (`neutral_background_3`), and `FilledDarker` on Background 1 |
| Button text | `display_text(impl Into<SharedString>)`, `placeholder(impl Into<SharedString>)` | What the button shows; without it, the chosen options' texts joined by commas. A value longer than the button truncates with an ellipsis without widening the control. The placeholder is shown while nothing is chosen |
| Width | `with_min_width(Pixels)` | 250px unless set, Fluent's minimum for a field. A narrower one lets the dropdown fit a toolbar or shrink alongside siblings in a row, and the value is truncated. A width set through `Styled` cannot go below it. The open list is at least 160px |
| Invalid | `invalid(bool)` | Marks the selection as failing validation, as on an `Input` |
| Disabled | `disabled(bool)` | Shows the dropdown without letting it be opened or focused |
| Name | `accessibility_label(impl Into<SharedString>)` | The name of the dropdown and of its list |

The open list hangs below the trigger and is as wide. The readers
`selection()`, `is_multiselect()`, `appearance()`, `is_invalid()` and
`is_disabled()` give back what the builders set, and `Dropdown` is
`Styled`. `DropdownState::new(window, cx)` makes the state; it has
`is_open()`, `set_open(bool, cx)` and `active()`, and is `Focusable`, so the
view can focus the trigger.

An arrow appears at each edge where more rows are out of view. Hover
over an arrow to scroll by row. Click or tap to move a page with one
row of overlap.

## Keyboard and accessibility

The trigger is `Role::ComboBox`, named by `accessibility_label`, with the
chosen text as its value and saying whether its list is open. The open list
is `Role::ListBox` with the same name; each option is `Role::ListBoxOption`
and says whether it is chosen and its place in the list, a disabled one says
so, and a group is a `Role::Group` named by its label.

| Key | Does |
| --- | --- |
| Up, Down, Space | Open the list on the selected option, or the first |
| Up, Down | With the list open, move the active option, stopping at either end. A disabled option is reached and read out |
| Home, End | Go to the first and the last option |
| A letter | Goes to the next option whose text starts with what has been typed in the last half second; more letters narrow it |
| Enter, Space | Choose the active option. A single-select list closes; a multiselect one toggles the option and stays open |
| Escape | Closes the list; focus stays on the trigger |
| Delete, Backspace | On a clearable dropdown's trigger, clear the selection |

A primary click on the trigger opens the list or closes it, and while the list
is open the first press on the clear button inside the field clears the
selection; any other button on the trigger closes the list and passes through
without being consumed. A primary or middle press outside closes the list and
is consumed along with its paired release so nothing underneath receives the
click, pressed state, release action or focus change, unless it lands inside
another open menu or picker surface (running ahead of application and control
capture handlers requires Fluent's window root) or, for a primary press, on
window chrome, which takes the press as
[Menu](menu.md#keyboard-and-accessibility) describes. A right-click (on macOS
a Control+click arrives as a right-click) or another button such as Back or
Forward closes it and passes through so a context menu or navigation can act in
the same press. Focus leaving, deactivating the window, or opening a modal dialog above its
layer also dismisses it without consuming input in another window. A click on the field or its clear
button does not reach a clickable element the dropdown is inside. While the
list is open the focus stays on the trigger; because GPUI drops the
active-descendant claim of a list drawn in the popup layer, a shared polite
`Role::Status` live region hosted by Fluent's `Root` announces the
highlighted option (its name, selected and disabled states, and place in the
list) when opened or moved with the keyboard, and when a multiselect option is
toggled with Space or Enter. The announcement waits for the application
to supply the new selection. Pointer-only opening and hovering stay silent.

Under `LayoutDirection::Rtl`, the trigger places its label on the right with
the chevron or clear button on the left, start and end paddings swap, the
listbox aligns to the trigger's right edge, and option rows place their check
marks or checkboxes on the right with right-aligned option and group labels.

## High Contrast on rows

On a highlighted row, transparent fields use the row foreground for their
contents, visible strokes and focus underline. A field with its own opaque
surface retains its own colours.

## Differences from Fluent UI React

Fluent's `selectedOptions` and `onOptionSelect` are `selected_values`, and
`on_change` or `on_select`; its uncontrolled `defaultSelectedOptions` is not
built. Its `value`, the button's text, is `display_text`, because an
option's value here is its key. `Option` and `OptionGroup` are
`ListboxOption` and `ListboxGroup`, and take text, not any content.
