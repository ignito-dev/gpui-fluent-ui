# Switch

A switch is a setting that is on or off and takes effect at once: Wi-Fi,
dark mode, notifications. For an option that is applied later with the rest
of a form, use a `Checkbox`.

![Small switches off and medium switches on, with the label after, before and above, in each state](images/switch.png)

## Usage

The value is the application's. The switch shows `checked` and calls
`on_change` with the value it would change to.

```rust
use gpui_fluent_ui::{component::Switch, *};

struct Network {
    wifi: bool,
}

impl Render for Network {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Switch::new("wifi")
            .label("Wi-Fi")
            .checked(self.wifi)
            .on_change(cx.listener(|this, on: &bool, _, cx| {
                this.wifi = *on;
                cx.notify();
            }))
    }
}
```

## Variants

| What | Builder | Values |
| --- | --- | --- |
| Value | `checked(bool)` | Whether the switch is on. Off by default |
| Change | `on_change(impl Fn(&bool, &mut Window, &mut App) + 'static)` | Called with the value the switch asks to change to |
| Access key | `access_key(impl Into<AccessKey>)` | Alt and the key flip the switch. See [Access keys](README.md#access-keys) |
| Label | `label(impl Into<SharedString>)` | The text beside the track, which is also the switch's name. In a switch narrower than its label (`max_w(px(400.))`, or a narrow column) the label wraps under itself and the track stays at the first line |
| Label side | `with_label_position(SwitchLabelPosition)` | `After` the track (default). `Before` it, for a settings row whose switches line up at the end. `Above` it |
| Size | `small()`, `medium()`, `large()` (`Sizable`) | Medium (default): a 40px by 20px track. Small: 32px by 16px, in a control 32px tall, or 24px once `change_control_size` has made the application small. Fluent has no large switch: `large()` is drawn as medium |
| Disabled | `disabled(bool)` | Prevents activation |
| Required | `required(bool)` | Marks the label with Fluent's `*`, in red, or grey on a disabled switch, and says "Required" after the switch's name |
| Name | `accessibility_label(impl Into<SharedString>)` | For a switch with no visible label, or whose label is not its name |
| Focus | `track_focus(&FocusHandle)`, `tab_index(isize)` (0 by default), `tab_stop(bool)` (on by default) | A switch that is not a tab stop can still be focused by the pointer or through its handle |

The label is part of the control: a click on it changes the switch. When
the value changes, the thumb slides to the other end and the track's colours
change with it; under reduced motion both change at once. Under a
right-to-left layout direction, the thumb rests on the right when off and
slides left when on, label-to-track order and padding mirror, and an `Above`
label and track align to the right edge.

A required switch is one that must be answered before a form goes on, such
as agreeing to terms:

```rust
use gpui_fluent_ui::{component::Switch, *};

fn terms(agreed: bool) -> Switch {
    Switch::new("terms")
        .label("I agree to the terms")
        .required(true)
        .checked(agreed)
}
```

The mark belongs to the label, so a required switch with no label draws
none. A required label is set on one line and does not wrap.

`Switch` is `Styled`. The readers are `is_checked()`, `is_disabled()` and
`is_required()`.

## Keyboard and accessibility

A switch is `Role::Switch`, from Base's `Switch`, and says whether it is
on. Its name is its label, or its `accessibility_label` when it has one.

It is a tab stop unless `tab_stop(false)`. Space and Enter change it, as a
click does. Keyboard focus draws an outline round the whole control, label
included.

A required switch says "Required" as its description, read after its name
and value. GPUI has no required flag to set, so it is said in words, as a
`Field` says it of its control. The `*` itself is not read.

A disabled switch says it is disabled and still says whether it is on. It
reports nothing for a click or a key and is passed over by Tab.

A click on a switch does not reach a clickable element the switch is
inside, such as a settings row.

## High Contrast on rows

On a highlighted row, the label, the empty track and its thumb use the row
foreground. A filled track keeps its contrasting thumb.

## Differences from Fluent UI React

Fluent's uncontrolled `defaultChecked` is not built: the value is always
the application's. `labelPosition` is `with_label_position`.
