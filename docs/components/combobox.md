# Combobox

A combobox is a text field with a list of options to choose from, filtered
by what is typed. Use it for one value from a list long enough that the user
would rather type part of it than read through it, such as a country or a
time zone. For a short list to read through, use a `Dropdown`; for several
values shown as tags, a `TagPicker`.

![Outlined comboboxes at each size, in each state](images/combobox.png)

## Usage

The options and the selection are the application's, as a dropdown's are:
it gives them each frame, and the combobox reports the selection it would
like next without applying it. The text field, whether the list is open and
what has been typed are kept in a `ComboboxState` the view keeps.

```rust
use gpui_fluent_ui::{
    component::{Combobox, ComboboxState, ListboxOption},
    *,
};

struct Profile {
    country: Entity<ComboboxState>,
    chosen: Option<SharedString>,
}

impl Profile {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            country: cx.new(|cx| ComboboxState::new(window, cx)),
            chosen: None,
        }
    }
}

impl Render for Profile {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Combobox::new("country", &self.country)
            .accessibility_label("Country")
            .placeholder("Type a country")
            .options([
                ListboxOption::new("ca", "Canada"),
                ListboxOption::new("fr", "France"),
                ListboxOption::new("jp", "Japan"),
            ])
            .selected_values(self.chosen.iter().cloned())
            .on_select(cx.listener(|this, value: &SharedString, _, cx| {
                this.chosen = Some(value.clone());
                cx.notify();
            }))
    }
}
```

The field shows the chosen option's text. What the user types filters the
list, ignoring case and matching inside a word; it chooses nothing until an
option is chosen, and Escape puts the selection's text back.

## Variants

| What | Builder | Values |
| --- | --- | --- |
| Options | `option(ListboxOption)`, `options(..)`, `group(ListboxGroup)` | As a `Dropdown`'s: `ListboxOption::new(value, text)`, with `disabled(bool)`; `ListboxGroup::new(label)`, which ends in a line across the list unless it is the list's last entry |
| Selection | `selected_values(impl IntoIterator<Item = impl Into<SharedString>>)` | The chosen values: one, or several in a multiselect combobox |
| Change | `on_change(impl Fn(&[SharedString], &mut Window, &mut App) + 'static)` | Every value the combobox would like chosen, or none when it is cleared |
| Select | `on_select(impl Fn(&SharedString, &mut Window, &mut App) + 'static)` | The value of the chosen option. Not called in a multiselect combobox, nor when the selection is cleared. With both set, `on_change` is called first |
| Multiselect | `multiselect(bool)` | Several options can be chosen, each with a checkbox. The field is then only for typing a query, and the list stays open as options are chosen |
| Clearable | `clearable(bool)` | A button that clears the selection, in the chevron's place while something is chosen |
| Size | `small()`, `medium()`, `large()` (`Sizable`) | 24px, 32px (default) and 40px tall. Single-line options are 24px in a small field and 32px otherwise, 2px apart. The 24px ones touch in a [compact application](README.md#compact-controls) |
| Option size | `with_listbox_size(FluentSize)` | Overrides the field tier for options and group labels. Use `Medium` to keep Fluent UI React’s 32px rows, and the 2px between them, in a compact field |
| Appearance | `with_appearance(InputAppearance)` | `Outline` (default), `Underline`, `FilledDarker`, `FilledLighter`, as an `Input`'s. `FilledLighter` has Background 1's fill (`neutral_background_1`) and is for a surface that is not: Fluent shows it on Background 3 (`neutral_background_3`), and `FilledDarker` on Background 1 |
| Placeholder | `placeholder(impl Into<SharedString>)` | What the empty field shows |
| Width | `with_min_width(Pixels)` | 250px unless set, Fluent's minimum for a field. A width set through `Styled` cannot go below it |
| Invalid | `invalid(bool)` | Marks the selection as failing validation, as on an `Input` |
| Disabled | `disabled(bool)` | Shows the combobox without letting it be typed in, opened or focused |
| Name | `accessibility_label(impl Into<SharedString>)` | The name of the field and of its list |

The open list hangs below the frame and is as wide. The readers
`selection()`, `is_multiselect()`, `appearance()`, `is_invalid()` and
`is_disabled()` give back what the builders set, and `Combobox` is
`Styled`. `ComboboxState::new(window, cx)` makes the state. It has
`input()`, the text field's `InputState`; `is_open()` and `set_open(bool,
cx)`, where closing puts the selection's text back; `active()`; and
`query()`, what has been typed since the field last showed the selection.
It is `Focusable`.

## Several values shown as tags

Fluent's "multiselect with tags" story is not a builder but a composition:
the chosen options shown as small buttons above a multiselect combobox,
each removing its option when pressed. It is built here the same way. For
chosen values that live inside the field as tags, with Backspace removing
the last, use a `TagPicker`, which is Fluent's component for it.

```rust
use gpui_fluent_ui::{
    assets::IconName,
    component::{
        Button, Combobox, ComboboxState, IconPosition, Label, ListboxOption, Sizable as _,
    },
    *,
};

struct Pets {
    combobox: Entity<ComboboxState>,
    chosen: Vec<SharedString>,
}

impl Render for Pets {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let focus = self.combobox.read(cx).focus_handle(cx);
        let tags = self.chosen.iter().map(|pet| {
            let (pet, focus) = (pet.clone(), focus.clone());
            Button::new(SharedString::from(format!("remove-{pet}")))
                .label(pet.clone())
                .icon(IconName::Dismiss)
                .with_icon_position(IconPosition::After)
                .primary()
                .circular()
                .small()
                .accessibility_label(format!("Remove {pet}"))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.chosen.retain(|chosen| *chosen != pet);
                    // The button is gone: focus goes back to the combobox.
                    focus.focus(window, cx);
                    cx.notify();
                }))
        });
        div()
            .flex()
            .flex_col()
            .items_start()
            .gap(px(2.))
            .child(Label::new("Best pets"))
            .child(div().flex().gap(px(2.)).children(tags))
            .child(
                Combobox::new("pets", &self.combobox)
                    .accessibility_label("Best pets")
                    .multiselect(true)
                    .placeholder("Select one or more animals")
                    .options(["Cat", "Dog", "Ferret"].map(|pet| ListboxOption::new(pet, pet)))
                    .selected_values(self.chosen.clone())
                    .on_change(cx.listener(|this, values: &[SharedString], _, cx| {
                        this.chosen = values.to_vec();
                        cx.notify();
                    })),
            )
    }
}
```

The example is on the gallery's Combobox page. It has no reference case:
it is two components that have theirs.

An arrow appears at each edge where more rows are out of view. Hover
over an arrow to scroll by row. Click or tap to move a page with one
row of overlap.

## Keyboard and accessibility

The text field exposes `Role::EditableComboBox` with its `accessibility_label`,
current text, placeholder and expanded state. GPUI Kit's outer `Role::ComboBox`
frame also carries the name, committed selection value, expanded state, and
`Expand`/`Collapse` actions.
The list is a `Role::ListBox` of `Role::ListBoxOption`s that say whether
they are chosen. While the list is open and navigated by keyboard or committed
filtering, a polite `Role::Status` live region announces the active option's
label, state and position in the filtered list, excluding group headings.
In a multiselect list, Enter clears the filter. When the application supplies
the new selection, the combobox announces the option in the full list.
Adding Tuesday says "Tuesday, selected, 2 of 5" and removing
it says "Tuesday, 2 of 5". A single choice updates the field and closes the
list without a second announcement. The live region stays silent for pointer
actions and during IME composition.

Keeping that live region continuously mounted across `.cached(...)`
views requires Fluent's window `Root` (without `Root`, GPUI's cached prepaint
reuse omits AccessKit nodes on cache hits, and the local fallback suppresses
stale text when a cached view rebuilds).
A disabled combobox's field is out of the tree, and the frame carries the
name, the chosen text as its value, and the disabled flag.

While the field has marked text, movement, Enter and both Tab directions
stay in the field without opening the list or picking an option. Escape
unmarks the text once without opening a closed list or changing an open
list's active option.

| Key | Does |
| --- | --- |
| Typing | Opens the list, filtered to what was typed. A query nothing matches shows no list |
| Down | Opens the list on the selected option; Up and Down move the active option, stopping at either end |
| Enter | Chooses the active option and puts its text in the field. In a multiselect list, adds or removes the option and keeps the list open. Does nothing on a disabled option |
| Escape | Closes the list and puts the selection back |

A primary click on the chevron opens or closes the list and focuses the field,
text editing and caret movement stay inside the field, and while the list is
open the first press on the clear button inside the field clears the selection;
any other button on the trigger closes the list and passes through without
being consumed. A primary or middle press outside closes the list and is
consumed along with its paired release so nothing underneath receives the
click, pressed state, release action or focus change, unless it lands inside
another open menu or picker surface (running ahead of application and control
capture handlers requires Fluent's window root). A right-click (on macOS a
Control+click arrives as a right-click) or another button such as Back or
Forward closes it and passes through so a context menu or navigation can act in
the same press. Deactivating the window closes it without consuming input in another window,
and opening a modal dialog above its layer dismisses it. Under
`LayoutDirection::Rtl`, the closed control mirrors its start/end paddings and
moves the chevron and clear button to the left of the input, and the open
listbox mirrors its option rows and check marks right to left. The field and
placeholder default to the start edge. Set the [text alignment](input.md#keyboard-and-accessibility)
on the combobox.

## High Contrast on rows

On a highlighted row, transparent fields use the row foreground for their
contents, visible strokes and focus underline. A field with its own opaque
surface retains its own colours.

## Differences from Fluent UI React

Fluent's `selectedOptions` and `onOptionSelect` are `selected_values`, and
`on_change` or `on_select`; its uncontrolled `defaultSelectedOptions` and
`defaultValue` are not built. A typed value that matches no option chooses
nothing: Fluent's `freeform` is not built.
