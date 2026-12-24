# Label

A label is the visible name of a control: the word "Name" above a text
field. It is text with no padding and no place in the accessibility tree. Told
which control it names, it focuses that control when it is clicked. For a label together with its control, a
validation message and a hint, use a `Field`, which lays them out and names
the control. `Checkbox`, `Radio` and `Switch` draw their own labels.

![Labels at each size, regular and semibold, required and disabled](images/label.png)

## Usage

Give the control the same text as its `accessibility_label`, and the label the
control's focus handle with `for_control`, so that a click on the label focuses
the control.

```rust
use gpui_fluent_ui::{
    component::{Input, InputState, Label},
    *,
};

struct Profile {
    name: Entity<InputState>,
}

impl Profile {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            name: cx.new(|cx| InputState::new(window, cx)),
        }
    }
}

impl Render for Profile {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let label = Label::new("Name")
            .required(true)
            .access_key('n')
            .for_control(&self.name.focus_handle(cx));
        let name = label.text().clone();
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(label)
            .child(Input::new(&self.name).accessibility_label(name))
    }
}
```

## Variants

`Label::new(text)` takes the text. A label needs no id.

| What | Builder | Values |
| --- | --- | --- |
| Size | `small()`, `medium()`, `large()` (`Sizable`) | 12px, 14px (default) and 16px text: the size of the label of a control of the same tier |
| Weight | `with_weight(LabelWeight)` | `Regular` (default) or `Semibold`. A large label is semibold whichever is asked for |
| Required | `required(bool)` | A red `*` after the text (on the left under a right-to-left layout direction) |
| Disabled | `disabled(bool)` | Greys the label, its marker included, to match a disabled control |
| Control | `for_control(&FocusHandle)` | The control the label names: `state.focus_handle(cx)` of a text field or a picker, or the handle given to a control's `track_focus`. A click on the label focuses it |
| Access key | `access_key(impl Into<AccessKey>)` | Alt and the key focus the control of `for_control`, and select the text of a field of one line. The letter is underlined. It does nothing without `for_control`. See [Access keys](README.md#access-keys) |
| Id | `with_id(impl Into<ElementId>)` | An id under which a test finds the label's box and its marker, `label::part::REQUIRED` |

`Label` is `Styled`. The readers `text()`, `size()`, `weight()`,
`is_required()` and `is_disabled()` report what the builders set.

## Keyboard and accessibility

A label has no role and is not in the accessibility tree. Assistive
technology hears its text only as the name of the control it labels, which
the application passes on as that control's `accessibility_label`.

The required marker is drawn only. A control that must be filled in has to
say so itself; `Field` adds ", required" to the name it gives its control.

A label takes no focus itself. With `for_control`, a click on it or its access
key focuses the control and does nothing else to it: a `Dropdown` stays closed
and a `Switch` as it was. The click does not reach a row or a card the label is
in. Nothing happens while the label is `disabled`, so disable it with its
control, or while the control is not drawn. Where the control has the same access
key itself, its own key is what works it.

A label without `for_control` does nothing. A `Field` sees to this for the label
it draws, and needs no `for_control`.

## High Contrast on rows

On a highlighted row, the label and required marker use the row foreground,
including for disabled labels.

## Differences from Fluent UI React

Fluent's label is a `<label>` tied to its control with `htmlFor`, so the
browser names the control by it and focuses the control when it is clicked.
Here `for_control` takes the control's focus handle and does the second only: the
application gives the control its name. `Field` does both for the controls it
sets up. `weight` is
`with_weight`.
