# Radio

A radio is one choice of a set of which exactly one is checked, and a
`RadioGroup` is the set. Use them when a person should see every choice at
once and there are few of them. For a longer list, use a `Dropdown`; for
choices that are each on or off, `Checkbox`es.

![Radios unchecked and checked, with the label after and below](images/radio.png)

## Usage

A radio built in a `DataGrid` cell follows the row’s High Contrast
foreground on highlighted fills, including the dot inside a checked radio.

The choice is the application's. Give the group the index of the checked
radio, and it calls `on_change` with the index of the radio that asks to be
checked. The group never changes the choice itself.

```rust
use gpui_fluent_ui::{
    component::{Radio, RadioGroup},
    *,
};

struct Settings {
    density: Option<usize>,
}

impl Render for Settings {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        RadioGroup::new("density")
            .accessibility_label("Density")
            .radio(Radio::new("compact").label("Compact"))
            .radio(Radio::new("comfortable").label("Comfortable"))
            .radio(Radio::new("spacious").label("Spacious"))
            .selected_index(self.density)
            .on_change(cx.listener(|this, index: &usize, _, cx| {
                this.density = Some(*index);
                cx.notify();
            }))
    }
}
```

The other way is to leave `selected_index` off, give each radio its own
`checked(bool)` and listen to each radio's `on_change`.

A long label can wrap beside the circle when the radio has no subtext.

Where a label alone does not say what a choice means, give the radio a
second line. It is drawn under the label in smaller text, and a screen
reader hears it after the radio's name:

```rust
use gpui_fluent_ui::{
    component::{Radio, RadioGroup},
    *,
};

fn density(choice: Option<usize>) -> RadioGroup {
    RadioGroup::new("density")
        .accessibility_label("Density")
        .radio(
            Radio::new("compact")
                .label("Compact")
                .subtext("Fits more rows on a page"),
        )
        .radio(
            Radio::new("comfortable")
                .label("Comfortable")
                .subtext("More room round each row"),
        )
        .selected_index(choice)
}
```

A choice that has to be made is `required(true)` on the group. The group
has no label of its own to mark, so put it in a [Field](field.md) whose
label carries the `*`, and name the group with the field's name:

```rust
use gpui_fluent_ui::{
    component::{Field, Radio, RadioGroup},
    *,
};

fn delivery(choice: Option<usize>) -> Field {
    let field = Field::new("delivery", "Delivery").required(true);
    let group = RadioGroup::new("delivery-choice")
        .accessibility_label(field.accessible_name())
        .required(true)
        .radio(Radio::new("post").label("By post"))
        .radio(Radio::new("collect").label("Collect it"))
        .selected_index(choice);
    field.child(group)
}
```

## Variants

On `RadioGroup`:

| What | Builder | Values |
| --- | --- | --- |
| Radios | `radio(Radio)`, `radios(impl IntoIterator<Item = Radio>)` | Added after the ones already there |
| Choice | `selected_index(impl Into<Option<usize>>)` | Checks the radio at that index, from zero, and unchecks the others; `None` leaves every radio unchecked. A group this is not called on leaves each radio as it was built |
| Change | `on_change(impl Fn(&usize, &mut Window, &mut App) + 'static)` | Called with the index of the radio that asks to be checked. A radio's own `on_change` runs first |
| Layout | `with_layout(RadioGroupLayout)` | `Vertical` (default): one radio under another. `Horizontal`: in a row, each label after its circle. `HorizontalStacked`: in a row, each label below its circle |
| Size | `small()`, `medium()`, `large()` (`Sizable`) | Sets the tier for radios without an explicit size. An unset group follows `change_control_size` |
| Disabled | `disabled(bool)` | Disables every radio of the group |
| Required | `required(bool)` | Says that the choice has to be made: the group's accessibility description is "Required". Draws nothing; the `*` is the label's of the `Field` the group is in |
| Name | `accessibility_label(impl Into<SharedString>)` | What the choice is, such as "Density" |

On `Radio`:

| What | Builder | Values |
| --- | --- | --- |
| Value | `checked(bool)` | Whether this is the checked radio of its set |
| Change | `on_change(impl Fn(&bool, &mut Window, &mut App) + 'static)` | Called with `true` when the radio asks to be checked. A checked radio cannot uncheck itself |
| Access key | `access_key(impl Into<AccessKey>)` | Alt and the key choose the radio, inside a group or outside one. One that is chosen already only takes focus. See [Access keys](README.md#access-keys) |
| Label | `label(impl Into<SharedString>)` | The text beside the circle, which is also the radio's name |
| Second line | `subtext(impl Into<SharedString>)` | A line under the label in smaller text and the label's colour, which is also the radio's accessibility description. The circle stays beside the first line; below the circle both lines are centred |
| Label side | `with_label_position(RadioLabelPosition)` | `After` the circle (default), or `Below` it and centred on it |
| Size | `small()`, `medium()`, `large()` (`Sizable`) | Small fits a 16px circle and 12px label in a 24px row. Medium (default) and large use a 16px circle and 14px label in a 32px row |
| Disabled | `disabled(bool)` | Prevents activation |
| Name | `accessibility_label(impl Into<SharedString>)` | For a radio with no visible label, or whose label is not its name |
| Place in the set | `with_position_in_set(position, len)` | The radio's place among `len` radios, from one. A group sets it for the radios it is given |
| Focus | `track_focus(&FocusHandle)`, `tab_index(isize)`, `tab_stop(bool)` | The last two are for a radio outside a group. Inside one the group decides which radio is its tab stop |

A radio inherits the group's size, then the application size, unless it
has its own explicit size. `Radio::size(&radio)` and `RadioGroup::size(&group)`
return the explicit choice or `None` when unset. The label is part of
the control, second line included, so a click on it checks the radio. When a
radio has a second line, neither line wraps.

Both are `Styled`. The readers are `is_checked()`, `is_disabled()` and
`subtext_text()` on `Radio`, and `layout()`, `is_disabled()`,
`is_required()` and `selection()` on `RadioGroup`.
`RadioGroupLayout::axis()` is the direction the radios run in. Under a
right-to-left layout direction, each radio's circle and label mirror, a
vertical group aligns its items to the right edge, and horizontal groups run
right to left.

## Keyboard and accessibility

The group is `Role::RadioGroup`, from Base's `RadioGroup`, with its name and
its orientation. Each radio is `Role::RadioButton`, named by its label or
its `accessibility_label`, and says whether it is checked and its place in
the set. A radio's second line is its description, heard after its name.

A required group says "Required" as its description. GPUI has no property
for a required control, so it is said in words, as a `Field` says it of its
control.

| Key | Does |
| --- | --- |
| Tab | Enters the group on the checked radio, or on the first enabled one when none is checked, and leaves it: the group is one tab stop |
| Arrows | Move to the next or the previous enabled radio, wrapping at both ends, and check the radio they land on; in a right-to-left horizontal group, Left moves to the next radio (visual left) and Right to the previous |
| Space | Checks the focused radio |

Keyboard focus draws an outline round the whole radio, label included.

A disabled radio says it is disabled and still says whether it is checked.
It reports nothing for a click or a key, and the arrow keys and Tab pass it
over. A disabled group is not a tab stop.

A click on a radio does not reach a clickable element the radio is inside.

## High Contrast on rows

On a highlighted row, the label and exposed parts of the indicator follow
the row foreground, including when the control is disabled.

## Differences from Fluent UI React

The compact tier is a desktop extension. It uses tighter margins and a
10px second line under the 12px label.

Fluent's `RadioGroup` holds a `value` string and each `Radio` a `value`;
here the group is told the index of the checked radio and reports an index.
The uncontrolled `defaultValue` is not built. `layout` is `with_layout`, and
its `horizontal-stacked` is `RadioGroupLayout::HorizontalStacked`. A radio's
`labelPosition` is `with_label_position`.

Fluent's label is a slot, and its second line is whatever the application
puts in it: the story uses a line break and a `Text` of size 200. Here it is
`subtext`, one line of that size at the default tier. Fluent's `required` on the group is passed
to each radio's `<input>`; here the group says it once.
