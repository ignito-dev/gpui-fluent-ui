# Slider

A slider picks a value from a range by dragging a thumb along a rail. Use
it where the place in the range matters more than the exact number: a
volume, a zoom level. For a number a person types or steps exactly, use a
`SpinButton`.

![A medium horizontal slider in each state, at its minimum and maximum, and with steps](images/slider.png)

## Usage

The value is in a `SliderState` entity the view keeps: its range, its step
and its value are set there, and the slider changes it as the thumb moves.
The view reads the value from the state, and hears of changes through
`on_change` (or by subscribing to `SliderEvent` on the state directly, for
example to hear `SliderEvent::Release`).

```rust
use gpui_fluent_ui::{
    component::{Slider, SliderState, SliderValue},
    *,
};

struct Player {
    volume: Entity<SliderState>,
    level: f32,
}

impl Player {
    fn new(cx: &mut Context<Self>) -> Self {
        Self {
            volume: cx.new(|_| SliderState::new().min(0.).max(100.).default_value(50.)),
            level: 50.,
        }
    }
}

impl Render for Player {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Slider::new(&self.volume)
            .accessibility_label("Volume")
            .on_change(cx.listener(|this, value: &SliderValue, _, cx| {
                this.level = value.end();
                cx.notify();
            }))
            .w(px(240.))
    }
}
```

## The state

`SliderState` is Base's, re-exported with `SliderEvent` and `SliderValue`.
Make one with `cx.new(|_| SliderState::new())` and its builders:

| Builder | Does |
| --- | --- |
| `min(f32)`, `max(f32)` | The ends of the range. 0 and 100 by default |
| `step(f32)` | The distance between the values the thumb stops at. 1 by default |
| `default_value(impl Into<SliderValue>)` | The value to start at; an `f32` is one. 0 by default |

`value()` reads the value, as a `SliderValue` whose `end()` is the number.
`set_value(value, window, cx)` sets it, and `set_min`, `set_max` and
`set_step` change the range and the step later. `min_value()`, `max_value()`
and `step_value()` read them back.

The state emits `SliderEvent::Change(SliderValue)` continuously while a
person changes the value, and `SliderEvent::Release(SliderValue)` once when
they let go after a drag or a press, and after each step from the keyboard.
`Slider::on_change` relays `SliderEvent::Change` for as long as the slider
is rendered; `set_value` emits no event and does not call `on_change`.

### A range is not supported

A slider has one value and one thumb. Base's `SliderValue` can also be a
range (`SliderValue::Range(start, end)`, or a tuple or a `Range<f32>` given
to `default_value`), and this slider does not support one. Given a range it
draws a single thumb at the range's end and fills the rail from the minimum
to that end. The range's start is not drawn. It is still there: a press on
the rail nearer the start than the end moves the start, which nothing
shows, and the keys and assistive technology move and report the end. Give
the state an `f32`; for two values, use two sliders or two `SpinButton`s.

Fluent's slider has no range either. Base's has two thumbs for the pointer,
and stops there: its keys, its accessibility actions and the value it
announces are the end thumb's alone (`base/slider.rs:787`, `:803`, `:811`,
`:835`), and a thumb has no role, focus stop or keys of its own
(`SliderThumb`, `base/slider.rs:1133-1166`, which leaves them to its
caller). A second thumb drawn here would be one the keyboard and a screen
reader cannot reach.

## Variants

| What | Builder | Values |
| --- | --- | --- |
| Direction | `axis(Axis)`, or `vertical()` for `axis(Axis::Vertical)` | `Axis::Horizontal` (default). A vertical slider's minimum is at the bottom |
| Size | `small()`, `medium()`, `large()` (`Sizable`) | Medium (default): a 20px thumb on a 4px rail, in a control 32px across. Small: a 16px thumb on a 2px rail, 24px across. Fluent has no large slider: `large()` is drawn as medium |
| Step marks | `step_marks(bool)` | Marks every step of the range on the rail |
| Disabled | `disabled(bool)` | Prevents changes from the pointer, the keyboard and assistive technology |
| Change | `on_change(impl Fn(&SliderValue, &mut Window, &mut App) + 'static)` | Called with the new value on each `SliderEvent::Change` for as long as the slider is rendered; `set_value` does not trigger it |
| Name | `accessibility_label(impl Into<SharedString>)` | A slider has no visible label of its own |
| Focus | `track_focus(&FocusHandle)`, `tab_index(isize)` (0 by default), `tab_stop(bool)` (on by default) | A slider that is not a tab stop can still be focused by the pointer or through its handle |

`Slider` is `Styled`. One nobody has sized is 129px long, and it is never
shorter than 120px: give it a width, or a height when vertical. The readers
are `is_vertical()` and `is_disabled()`.

The rail is filled in the brand colour from the minimum to the value. A
press on the rail moves the value to the nearest step. Under a right-to-left
layout direction, a horizontal slider's minimum is on the right edge, the
filled track and thumb mirror, and Left raises the value while Right lowers
it.

## Keyboard and accessibility

A slider is `Role::Slider`, from Base's `Slider`, with its name, its value,
its minimum, maximum and step, and its orientation. Assistive technology can
increment it, decrement it and set its value.

| Key | Does |
| --- | --- |
| Right, Up | Raise the value by one step (in a right-to-left horizontal slider, Left raises and Right lowers) |
| Left, Down | Lower it by one step |
| Page Up, Page Down | Raise and lower it by ten steps |
| Home, End | Go to the minimum and the maximum |

A vertical slider answers the same keys. The slider is a tab stop unless
`tab_stop(false)`, and keyboard focus draws a ring round it.

A disabled slider says it is disabled, ignores the pointer and the keys and
is passed over by Tab.

## High Contrast on rows

On a highlighted row, the rail outline and keyboard focus stroke use the row
foreground. The thumb and filled rail retain their own colours.

## Differences from Fluent UI React

Fluent's `value`, `min`, `max` and `step` live on `SliderState`; `onChange`
is `Slider::on_change` (which relays `SliderEvent::Change`), or a direct
subscription to `SliderEvent` on the state. As in Fluent, a slider has one
value: see "A range is not supported". Fluent marks the steps of any slider
given a `step`; the state here always has a step, so the marks are asked for
with `step_marks`.
