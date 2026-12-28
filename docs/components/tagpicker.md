# TagPicker

A tag picker is a field that holds the options the user has chosen as tags,
beside a text field that filters the list the rest are chosen from. Use it
to choose several items from a long list, such as the people on a task. For
one item from a list, use a `Dropdown` or a `Combobox`; for tags that are
only shown or removed, a `TagGroup`.

![Outlined tag pickers at the three Fluent UI React sizes, holding two tags, in each state](images/tagpicker.png)

## Usage

The options and the selection are the application's: it gives the options
and the chosen values each frame, and the picker reports the selection it
would like through `on_change` without applying it. Its text field, the
focus of its tags and whether its list is open are kept in a
`TagPickerState` the view keeps. Given to a `Field` with `control`, the
picker is named by the field's label.

```rust
use gpui_fluent_ui::{
    component::{Field, TagPicker, TagPickerOption, TagPickerState},
    *,
};

struct Task {
    people: Entity<TagPickerState>,
    assigned: Vec<SharedString>,
}

impl Task {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            people: cx.new(|cx| TagPickerState::new(window, cx)),
            assigned: vec!["sam".into()],
        }
    }
}

impl Render for Task {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Field::new("assigned-field", "Assigned to").control(
            TagPicker::new("assigned", &self.people)
                .placeholder("Add people")
                .tags_label("Assigned people")
                .options([
                    TagPickerOption::new("alex", "Alex Morgan"),
                    TagPickerOption::new("sam", "Sam Patel"),
                    TagPickerOption::new("kai", "Kai Chen"),
                ])
                .selected_values(self.assigned.iter().cloned())
                .on_change(cx.listener(|this, values: &[SharedString], _, cx| {
                    this.assigned = values.to_vec();
                    cx.notify();
                })),
        )
    }
}
```

Every option given is listed, chosen or not, and choosing a chosen option
removes it. If you leave chosen options out, keep their keys in
`selected_values` so the picker can confirm a choice. It can only draw
tags for options you supply.

### People, and a secondary action

Fluent's examples are pickers of people: each option leads with the
person's avatar and may have a second line, each tag shows the avatar, and
a button beside the chevron clears the selection. The avatar is given as a
function that makes it, since the picker draws it twice: in the option's
row as it is made, and on the tag at the tag's own size and shape.

```rust
use gpui_fluent_ui::{
    component::{
        Avatar, AvatarShape, Button, ButtonShape, Sizable as _, TagPicker, TagPickerOption,
        TagPickerState,
    },
    *,
};

struct Team {
    people: Entity<TagPickerState>,
    chosen: Vec<SharedString>,
}

impl Render for Team {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let person = |value: &'static str, name: &'static str| {
            TagPickerOption::new(value, name)
                .media(move || Avatar::new(value).name(name).with_shape(AvatarShape::Square))
                .secondary_text("Full time")
        };
        TagPicker::new("team", &self.people)
            .accessibility_label("Team")
            .options([person("mira", "Mira Castell"), person("tomas", "Tomas Reyes")])
            .selected_values(self.chosen.iter().cloned())
            .on_change(cx.listener(|this, values: &[SharedString], _, cx| {
                this.chosen = values.to_vec();
                cx.notify();
            }))
            .secondary_action(
                Button::new("clear-team")
                    .label("Clear all")
                    .transparent()
                    .small()
                    .with_shape(ButtonShape::Rounded)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.chosen.clear();
                        cx.notify();
                    })),
            )
            .w(px(400.))
    }
}
```

The secondary action is as tall as the frame's content, with its own
content centred, and stays at the frame's end as the tags take more lines.
It is the application's: the picker does not disable it with itself.

## Variants

| What | Builder | Values |
| --- | --- | --- |
| Options | `option(TagPickerOption)`, `options(..)`, `group(TagPickerOptionGroup)` | `TagPickerOption::new(value, text)`: `value` is its key, which the selection names it by, and `text` its label in the list and on its tag. `icon(IconName)` puts a glyph before its text in the list; `media(impl Fn() -> Avatar)` an avatar instead, in the list as made and on the option's tag at the tag's size; `secondary_text(..)` a smaller second line under its text in the list; and `disabled(bool)` shows it without letting it be chosen. `TagPickerOptionGroup::new(label)` holds options under a label, added with `option` or `options`. A group that is not the list's last entry ends in a line across the list; the last has none |
| Selection | `selected_values(impl IntoIterator<Item = impl Into<SharedString>>)` | The values of the chosen options, in the order their tags stand |
| Change | `on_change(impl Fn(&[SharedString], &mut Window, &mut App) + 'static)` | The selection the picker would like next: with an option chosen, or with a tag removed |
| Size | `with_tag_picker_size(TagPickerSize)`, or `small()`, `medium()`, `large()` (`Sizable`) | `Small` is 24px tall including the strokes, with extra small tags. Outlined pickers are 34px tall at `Medium` (default) with extra small tags, 42px at `Large` with small tags and 46px at `ExtraLarge` with medium tags. Underlined pickers at these three sizes are a pixel shorter. Set `ExtraLarge` by name only |
| Appearance | `with_appearance(InputAppearance)` | `Outline` (default), `Underline`, `FilledDarker`, `FilledLighter`: the field's frame, as an `Input`'s. `FilledLighter` has Background 1's fill (`neutral_background_1`) and is for a surface that is not: Fluent shows it on Background 3 (`neutral_background_3`), and `FilledDarker` on Background 1 |
| Select only | `select_only(bool)` | A button in the text field's place: the list is opened and walked, and nothing is typed |
| Placeholder | `placeholder(impl Into<SharedString>)` | What the empty text field shows, or what the select-only button says |
| Invalid | `invalid(bool)` | Marks the selection as failing validation, as on an `Input` |
| Disabled | `disabled(bool)` | Keeps the picker from being focused, opened or changed |
| Read only | `read_only(bool)` | Keeps the text field from being typed in; the tags can still be removed |
| Secondary action | `secondary_action(impl IntoElement)` | A control of the application's at the frame's end, beside the chevron, such as a small transparent button that clears the selection. The tags and the text field keep clear of it |
| Names | `accessibility_label(impl Into<SharedString>)`, `tags_label(impl Into<SharedString>)` | The name of the field and its list, and the name of the group of tags |
| Width | `with_min_width(Pixels)` | The narrowest the control may be laid out |

Unsized, the picker is 250px wide, Fluent's minimum; give it a width for
more room. Tags that do not fit on one line take another, and the control
grows taller. The open list hangs below the control and is as wide. The
readers `selection()`, `is_select_only()`, `appearance()`,
`tag_picker_size()`, `is_invalid()`, `is_disabled()`, `is_read_only()` and
`has_secondary_action()` give back what the builders set, as `has_media()`
and `secondary()` do on an option, and `TagPicker` is `Styled`.

`TagPickerState::new(window, cx)` makes the state. It has `input()`, the
text field's `InputState`; `is_open()` and `set_open(bool, cx)`; `active()`,
the value of the option the keyboard is on; and `query()`, what has been
typed. It is `Focusable`, and emits no events: the selection is not in it.

## Keyboard and accessibility

The editable field exposes `Role::EditableComboBox` with its
`accessibility_label`, current query, placeholder and expanded state.
GPUI Kit's outer `Role::ComboBox` wrapper also carries the name, committed
selection value, expanded state, and `Expand`/`Collapse` actions. A read-only
field and a select-only button keep `Role::ComboBox`.

The tags are a `Role::Toolbar` named by `tags_label`, and each
tag is a `Role::Button` named by its option's text and described by what
pressing it does ("Remove Sam Patel"). The open list is `Role::ListBox`,
named as the field is; each option is `Role::ListBoxOption`, named by its
text and its second line, and says whether it is chosen, a disabled one
says so, and a group is a `Role::Group` named by its label. While the list is
open and navigated by keyboard or committed filtering, a polite `Role::Status`
live region announces the active option's spoken name (including its second
line), state and position in the filtered list, excluding group headings.
With a text field, Enter requests a change. When the application supplies the
new selection, the picker announces the option's state in the full list.
If the application leaves out the chosen option, the picker says its name
and "selected" once, without a position. The select-only button reports its
own value.
The live region stays silent for pointer actions and during IME composition.
A read-only picker still allows keyboard navigation and selection.

Keeping the live region continuously mounted across `.cached(...)` views
requires Fluent's window `Root`. A disabled picker's field is out of the
tree, and the control carries the name, the chosen options' text as its
value, and the disabled flag.

In the editable field, movement, Enter and both Tab directions stay in
the field while text is marked for composition without opening the list
or picking an option. Escape unmarks the text once without opening a
closed list or changing an open list's active option.

| Key | Does |
| --- | --- |
| Typing | Opens the list, filtered to what was typed. A query nothing matches shows no list |
| Up, Down | Open the list, including in button mode. With the list open, move the active option |
| Enter | Chooses the active option, and leaves the list open for the next |
| Escape | Closes the list and drops what was typed |
| Backspace | In an empty text field, goes to the last tag, and a second press removes it. In a field with text, deletes text |
| Delete | Removes the focused tag; focus moves to its neighbour |

A click on a tag removes it. A primary click on the chevron opens or closes the
list and focuses the field, text editing and caret movement stay inside the
field, and while the list is open the first press on a tag's remove affordance
or the secondary action performs that action; any other button on the control
closes the list and passes through without being consumed. A primary or middle
press outside closes the list and is consumed along with its paired release so
nothing underneath receives the click, pressed state, release action or focus
change, unless it lands inside another open menu or picker surface (running
ahead of application and control capture handlers requires Fluent's window
root). A right-click (on macOS a Control+click arrives as a right-click) or
another button such as Back or Forward closes it and passes through so a
context menu or navigation can act in the same press. Deactivating the window closes it without consuming input in another window,
and opening a modal dialog above its layer dismisses it. A secondary action is a
tab stop after the text field, and a click on it is its own. A select-only
picker's button opens and walks the list with the same keys.

Under `LayoutDirection::Rtl`, selected tags and the input flow right to left,
the secondary action and expand chevron anchor to the left edge with mirrored
insets, and open option rows place their avatar or icon on the right with
right-aligned text.

Set the editable field's [text alignment](input.md#keyboard-and-accessibility)
on the picker; an explicit alignment applies to both live and disabled text in
either direction, while an unstyled LTR disabled field keeps its intrinsic text
width.

## Differences from Fluent UI React

The compact desktop size aligns with a small `Input`. Use `small()` or
`TagPickerSize::Small` to set it explicitly. An unsized picker follows
`change_control_size(FluentSize::Small, cx)`. Its editor and options use
12px text and its tags are 20px tall. Options with avatars or a second
line grow to fit their content. Options are 2px apart as Fluent's are, except
that those of a small picker touch in a [compact
application](README.md#compact-controls).

Fluent's `TagPickerControl`, `TagPickerGroup`, `TagPickerInput`,
`TagPickerButton` and `TagPickerList` are one `TagPicker`: the tags are drawn
from the selection, `select_only` is the button, and the options are given
with `option`. `selectedOptions` and `onOptionSelect` are `selected_values`
and `on_change`, which is told the whole selection it would like next.
Fluent's `size` is `with_tag_picker_size`. `TagPickerControl`'s
`secondaryAction` is `secondary_action`, and `TagPickerOption`'s `media` and
`secondaryContent` are `media` and `secondary_text`; media is an avatar, made
by a function, as every one of Fluent's examples gives one. Fluent lays an
option with a second line out as a grid of a media column and a text
column, so a second line with no media would stand to the right of the
text; here it stands under the text. The avatar in an option is read out
as an image named by the person, where Fluent's examples hide it; the
option's own name says the same.
