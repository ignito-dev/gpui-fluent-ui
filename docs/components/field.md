# Field

A field lays out a label, one control, a validation message and a hint, and
names the control for assistive technology. Use it for every labelled
control of a form. For a label on its own, use a `Label`.

![Horizontal fields, small and medium, plain, required, with a hint and with error, warning and success messages](images/field.png)

## Usage

One of the library's text fields and pickers is given with `control`: the
field sizes it, makes it as wide as the field, marks it invalid while the
message is an error and names it. The control's own state stays with the
view, as it does without a field.

```rust
use gpui_fluent_ui::{
    component::{Field, FieldValidationState, Input, InputState},
    *,
};

struct Profile {
    name: Entity<InputState>,
    missing: bool,
}

impl Profile {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            name: cx.new(|cx| InputState::new(window, cx)),
            missing: false,
        }
    }
}

impl Render for Profile {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut field = Field::new("name", "Name")
            .required(true)
            .hint("As on your passport")
            .w_72();
        if self.missing {
            field = field.with_validation(FieldValidationState::Error, "Enter a name");
        }
        field.control(
            Input::new(&self.name).on_change(cx.listener(|this, text: &SharedString, _, cx| {
                this.missing = text.is_empty();
                cx.notify();
            })),
        )
    }
}
```

Any other control is a child of the field. The field lays it out and does
nothing else to it, so the application names it from the field:

```rust
use gpui_fluent_ui::{
    component::{Field, Radio, RadioGroup},
    *,
};

struct Lists {
    density: Option<usize>,
}

impl Render for Lists {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let field = Field::new("density", "Density").hint("Applies to every list");
        let group = RadioGroup::new("density-choice")
            .accessibility_label(field.accessible_name())
            .radio(Radio::new("compact").label("Compact"))
            .radio(Radio::new("comfortable").label("Comfortable"))
            .selected_index(self.density)
            .on_change(cx.listener(|this, index: &usize, _, cx| {
                this.density = Some(*index);
                cx.notify();
            }));
        field.child(group)
    }
}
```

## Variants

`Field::new(id, label)` takes the label's text. A field around a control
with a label of its own, such as a `Checkbox`, is given an empty label and
then has no label's row: its control starts at its top, with the hint under
it, as Fluent's ComponentExamples story shows it. A `Checkbox` or a `Switch`
given as a child is laid out as a block, as wide as the field; set a
checkbox in a row (`div().flex().child(checkbox)`) to keep it as wide as its
label, as Fluent's is, and give a `Slider` `w_full()` for the field's
width.

| What | Builder | Values |
| --- | --- | --- |
| Control | `control(impl FieldControl + 'static)` | An `Input`, `Textarea`, `SpinButton`, `SearchBox`, `Dropdown`, `Combobox`, `Select`, `TagPicker`, `DatePicker`, `TimePicker`, `AutoSuggestBox` or `FontPicker`, which the field sets up. A second call replaces the first control |
| Other control | `child(impl IntoElement)` (`ParentElement`) | Anything else, which the application sets up |
| Direction | `axis(Axis)`, or `vertical()` and `horizontal()` | `Axis::Vertical` (default): the label above the control. `Axis::Horizontal`: the label in a column beside it, a third of the field's width |
| Size | `small()`, `medium()`, `large()` (`Sizable`) | The size of the label and of a control given with `control`. Medium by default |
| Required | `required(bool)` | The label carries the required marker, and the control's name says so |
| Validation | `with_validation(FieldValidationState, impl Into<SharedString>)` | The message under the control and what it says of the value. `None` (default): a message with no verdict and no icon. `Error`: the message and its icon are red, and the control is marked invalid. `Warning` and `Success`: a neutral message with a coloured icon |
| Hint | `hint(impl Into<SharedString>)` | Small text under everything else, which says what the field wants |
| Access key | `access_key(impl Into<AccessKey>)` | Alt and the key focus the control, or the first tab stop of a child. It selects the text of a field of one line. The key is underlined in the label. See [Access keys](README.md#access-keys) |
| Disabled | `disabled(bool)` | Greys the label, for a field whose control is disabled |

A text field, a spin button, a search box, a dropdown, a combobox, a select
or a tag picker given with `control` tells the field itself when it is
disabled, and the label is greyed with it. `disabled` is for a `DatePicker` and for a control that is a child.

A control given with `control` is named by the field whatever name it was
built with. A control the application marked invalid stays invalid in a
field with no error.

`Field` is `Styled`: give it the width the label and the control share.
The readers are `label()`, `is_vertical()`, `size()`, `is_required()`,
`is_disabled()`, `validation_state()`, `validation_message()` and
`hint_text()`. `FieldControl` cannot be implemented outside the library.

## Keyboard and accessibility

The field itself has no role and takes no focus. Tab goes to its control. A
click on the label focuses an enabled control given with `control`. Custom
children handle focus themselves. The field's access key focuses either.

The label, the message and the hint are text, which assistive technology
does not reach on its own, and a control cannot point at them. So the field
puts their words into the control:

- `accessible_name()` is the label: "Name".
- `accessible_description()` is the rest, as sentences: that the field is
  required, the validation message with its verdict in words, and the hint.
  "Required. Error: Enter a name. As on your passport". It is `None` for a
  field with none of the three.
- A control given with `control` is named with both in one label, "Name,
  required. Error: Enter a name. As on your passport", because none of those
  controls can carry a description apart from its name.

Give `accessible_name()` to a control that is a child as its
`accessibility_label`, and `accessible_description()` as its description
where it has one, or after its name where it has only a name.

A text field cannot say that it is required or invalid except in those
words: the red strokes of an invalid control are drawn only.

Under `LayoutDirection::Rtl`, a vertical field right-aligns its label, hint
and validation message and anchors the validation icon to the right edge; a
horizontal field places the label column on the right beside the control.

## Differences from Fluent UI React

Fluent's `Field` takes any single child and ties it to the label, the
message and the hint with `htmlFor`, `aria-describedby` and
`aria-invalid`. Here the field sets up the eight controls of `control` and
puts the same words into their names; any other child is named by the
application. `validationState` and `validationMessage` are one builder,
`with_validation`, and `orientation` is `axis`. A validation message with a
custom icon (`validationMessageIcon`) is not built.
