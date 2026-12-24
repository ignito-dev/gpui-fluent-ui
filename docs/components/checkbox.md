# Checkbox

A checkbox is a choice that is on or off, with its label, or mixed when it
stands for a group that is partly on. Use it for an option that is applied
with the rest of a form, and for picking several items of a list. For a
setting that takes effect at once, use a `Switch`; for one choice out of
several, a `RadioGroup`.

![Checked and mixed checkboxes, medium and large, with the label after and before, in each state](images/checkbox.png)

## Usage

On a highlighted `DataGrid` row in High Contrast the label, empty outline,
mixed square and tick take the row’s foreground, including when the
pointer is over another cell.

The value is the application's. The checkbox shows the state it is given
and calls `on_change` with the state it would like next; until the
application gives that state back, it is drawn as before.

```rust
use gpui_fluent_ui::{
    component::{Checkbox, CheckboxState},
    *,
};

struct Options {
    show_hidden: bool,
}

impl Render for Options {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Checkbox::new("show-hidden")
            .label("Show hidden files")
            .checked(self.show_hidden)
            .on_change(cx.listener(|this, state: &CheckboxState, _, cx| {
                this.show_hidden = *state == CheckboxState::Checked;
                cx.notify();
            }))
    }
}
```

## Variants

| What | Builder | Values |
| --- | --- | --- |
| Value | `checked(bool)` | On or off |
| Three-state value | `state(CheckboxState)` | `Unchecked` (default), `Checked`, `Indeterminate` |
| Mixed | `indeterminate(bool)` | `true` shows the mixed state, for a checkbox that summarises a partly selected group; `false` leaves the value as it was |
| Change | `on_change(impl Fn(&CheckboxState, &mut Window, &mut App) + 'static)` | Called with the state asked for: `Checked` from unchecked and from mixed, `Unchecked` from checked |
| Access key | `access_key(impl Into<AccessKey>)` | Alt and the key change the checkbox as a click does. See [Access keys](README.md#access-keys) |
| Label | `label(impl Into<SharedString>)` | The text beside the box, which is also the checkbox's name. In a checkbox narrower than its label (`max_w(px(400.))`, or a narrow column) the label wraps under itself and the box stays at the first line |
| Label side | `with_label_position(CheckboxLabelPosition)` | `After` the box (default), or `Before` it, for a row of labelled controls in a form |
| Required | `required(bool)` | Marks the label with a red asterisk after its text, as Fluent's `Label` does, and describes the checkbox as required to a screen reader. The asterisk is grey while the checkbox is disabled |
| Shape | `with_shape(CheckboxShape)`, or `circular()` | `Square` (default), or `Circular`: a round box. A mixed circular checkbox shows a filled circle |
| Size | `small()`, `medium()`, `large()` (`Sizable`) | Small fits a 16px box and a 12px label in a 24px row. Medium (default) and large use 14px labels with 16px and 20px boxes respectively |
| Disabled | `disabled(bool)` | Prevents activation. A disabled checked box keeps its tick |
| Name | `accessibility_label(impl Into<SharedString>)` | For a checkbox with no visible label, or whose label is not its name |
| Focus | `track_focus(&FocusHandle)`, `tab_index(isize)` (0 by default), `tab_stop(bool)` (on by default) | A checkbox that is not a tab stop can still be focused by the pointer or through its handle |

The label is part of the control: a click on it changes the checkbox, and
the pointer over it shows the hover colours. A checkbox with no label is
the box and its margins.

`Checkbox` follows `change_control_size` unless given an explicit size.
`Checkbox::size(&checkbox)` returns that choice or `None` when unset.

`Checkbox` is `Styled`. `is_disabled()`, `is_required()` and `shape()`
report what the builders set. Under a right-to-left layout direction, the
box, label, label padding and required `*` marker mirror.

## Keyboard and accessibility

A checkbox is `Role::CheckBox`, from Base's `Checkbox`, and says whether it
is checked, unchecked or mixed. Its name is its label, or its
`accessibility_label` when it has one. A required checkbox's description is
"Required": GPUI has no required flag, so it is said in words, and the
asterisk is not read as part of the name.

It is a tab stop unless `tab_stop(false)`. Space and Enter ask for the next
state, as a click does. Keyboard focus draws an outline round the whole
control, label included.

A disabled checkbox says it is disabled, reports nothing for a click or a
key and is passed over by Tab.

A click on a checkbox does not reach a clickable element the checkbox is
inside, such as a list row.

## High Contrast on rows

On a highlighted row, the label, required marker and exposed parts of the indicator follow
the row foreground, including when the control is disabled.

## Differences from Fluent UI React

The compact tier is a desktop extension. Fluent UI React has medium and
large checkboxes.

Fluent's uncontrolled `defaultChecked` is not built: the value is always
the application's. `checked="mixed"` is `indeterminate(true)` or
`state(CheckboxState::Indeterminate)`, and `labelPosition` is
`with_label_position`; `shape="circular"` is `circular()`. A required
checkbox is described as required, where Fluent sets `aria-required` on its
input. Enter changes a checkbox here as Space does; a browser's checkbox
answers Space alone.
