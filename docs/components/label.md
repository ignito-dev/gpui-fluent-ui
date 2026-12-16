# Label

A label is the visible name of a control: the word "Name" above a text
field. It is text and nothing else, with no padding, no behaviour and no
place in the accessibility tree. For a label together with its control, a
validation message and a hint, use a `Field`, which lays them out and names
the control. `Checkbox`, `Radio` and `Switch` draw their own labels.

![Labels at each size, regular and semibold, required and disabled](images/label.png)

## Usage

A label does not know which control it names. Give the control the same
text as its `accessibility_label`.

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
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let label = Label::new("Name").required(true);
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
| Id | `with_id(impl Into<ElementId>)` | An id under which a test finds the label's box and its marker, `label::part::REQUIRED` |

`Label` is `Styled`. The readers `text()`, `size()`, `weight()`,
`is_required()` and `is_disabled()` report what the builders set.

## Keyboard and accessibility

A label has no role and is not in the accessibility tree. Assistive
technology hears its text only as the name of the control it labels, which
the application passes on as that control's `accessibility_label`.

The required marker is drawn only. A control that must be filled in has to
say so itself; `Field` adds ", required" to the name it gives its control.

A label takes no click and no focus. A click on the label of a `Field`
focuses the field's text control; a bare label does nothing.

## High Contrast on rows

On a highlighted row, the label and required marker use the row foreground,
including for disabled labels.

## Differences from Fluent UI React

Fluent's label is a `<label>` tied to its control with `htmlFor`, so the
browser names the control by it and focuses the control when it is clicked.
A label here cannot point at a control: the application gives the control
its name, and `Field` does both for the controls it sets up. `weight` is
`with_weight`.
