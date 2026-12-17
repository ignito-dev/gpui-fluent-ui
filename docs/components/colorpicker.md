# ColorPicker

`ColorPicker` is a colour chosen on a square of saturation and brightness
and on rails of hue and opacity. Use it where any colour at all can be
chosen: a highlight, a theme's accent, a chart series. For a small, fixed
set of colours, use a `SwatchPicker`; the two go well together, the
swatches to start from and the picker to adjust.

![Six colour pickers: the square of saturation and brightness over a hue rail and an opacity rail, at three colours, with the sliders first, square, and beside a preview of the colour](images/colorpicker.png)

It is four components over one colour:

- `ColorArea`, the square: across is saturation, up is brightness, over
  the colour's hue, with a round thumb at the colour.
- `ColorSlider`, a rail of every hue, or of the colour with one channel
  (saturation or brightness) from none to full.
- `AlphaSlider`, a rail from transparent to the colour over a checker
  pattern, or the other way round with `transparency(true)`.
- `ColorPicker`, a column of the area, the hue slider and the alpha
  slider, or of whichever parts are given to it.

## Usage

The colour lives in a `ColorPickerState` the application owns, as an
`HsvColor` (hue in degrees, saturation, brightness and alpha from 0 to 1).
Every part reads it from the state and writes the colour a person picks
back to it, emits `ColorPickerEvent::Change`, and calls its own
`on_change`. `ColorPickerState::set_color` changes it from the application
without an event.

```rust
use gpui_fluent_ui::{
    component::{ColorPicker, ColorPickerEvent, ColorPickerState, HsvColor},
    *,
};

struct Highlight {
    color: Entity<ColorPickerState>,
    _changes: Subscription,
}

impl Highlight {
    fn new(cx: &mut Context<Self>) -> Self {
        let color = cx.new(|_| ColorPickerState::new(HsvColor::new(204., 0.8, 0.85, 1.)));
        let _changes = cx.subscribe(&color, |_, _, event, cx| match event {
            ColorPickerEvent::Change(_) => cx.notify(),
            _ => {}
        });
        Self { color, _changes }
    }
}

impl Render for Highlight {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        ColorPicker::new("highlight", &self.color)
    }
}
```

Given children, the picker lays them out in its column in their place, as
Fluent's stories compose theirs:

```rust
# use gpui_fluent_ui::{component::*, *};
# fn sliders_first(color: &Entity<ColorPickerState>) -> impl IntoElement {
ColorPicker::new("accent", color)
    .child(ColorSlider::new("hue", color).accessibility_label("Hue"))
    .child(AlphaSlider::new("alpha", color).accessibility_label("Alpha"))
    .child(
        ColorArea::new("area", color)
            .x_accessibility_label("Saturation")
            .y_accessibility_label("Brightness"),
    )
# }
```

## Exact hex entry

Keep an `InputState` for the draft alongside the picker state. Only apply
complete six-digit values. Preserve opacity when typing and leave unfinished
text alone when the alpha slider moves.

```rust
# use gpui_fluent_ui::{component::HsvColor, rgb};
fn parse_hex(text: &str, alpha: f32) -> Option<HsvColor> {
    let text = text.trim();
    let digits = text.strip_prefix('#').unwrap_or(text);
    if digits.len() != 6 || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let value = u32::from_str_radix(digits, 16).ok()?;
    Some(HsvColor::from(rgb(value)).with_alpha(alpha))
}
```

Use `ColorPickerState::set_color` after a successful parse. Observe the picker state so
each render captures the current colour. In `on_change`, call
`InputState::set_value` only when `current.with_alpha(next.a) != *next`.
This comparison ignores changes to opacity alone.
Both setters are silent, so the fields can update each other without a loop.
The gallery's **Hex colour** example shows both directions.

## Variants

The picker and all three parts implement `Sizable`. They follow the application
density unless explicitly sized. With `.small()` the area is 240px square,
the horizontal sliders are 24px tall, and the thumbs and gradient rails
are 16px across before borders. Medium and large use a 300px area, 32px
sliders and 20px thumbs and rails. The picker passes its size to the parts
it builds. Custom children take their own sizes.

On `ColorPicker`:

| What | Builder | Values |
| --- | --- | --- |
| Shape | `with_shape(ColorPickerShape)` | `Rounded` (default), `Square`; given to the parts it builds |
| Opacity | `alpha(bool)` | `true` (default) shows the alpha slider among the parts it builds |
| Change | `on_change(impl Fn(&HsvColor, &mut Window, &mut App) + 'static)` | Called by the parts it builds |
| Parts | `child`, `children` (`ParentElement`) | In place of its own three |

On `ColorArea`:

| What | Builder | Values |
| --- | --- | --- |
| Shape | `with_shape(ColorPickerShape)` | `Rounded` (default), `Square` |
| Names | `x_accessibility_label`, `y_accessibility_label` | Such as "Saturation" and "Brightness" |
| Value text | `accessibility_value_text(impl Into<SharedString>)` | Read in place of the number, such as a colour's name |
| Change | `on_change(…)` | Called with each colour picked |
| Focus | `tab_index(isize)`, `tab_stop(bool)` | Where the area is in the tab order, and whether it is in it |

On `ColorSlider` and `AlphaSlider`:

| What | Builder | Values |
| --- | --- | --- |
| Channel | `with_channel(ColorChannel)` (colour slider) | `Hue` (default), from 0 to 360; `Saturation`, `Value`, from 0 to 100 |
| Transparency | `transparency(bool)` (alpha slider) | `false` (default): from transparent to the colour; `true`: the other way, the value how transparent it is |
| Direction | `axis(Axis)`, `vertical()` | Horizontal (default), at least 200px long; vertical, at least 280px tall |
| Shape | `with_shape(ColorPickerShape)` | `Rounded` (default), `Square` |
| Name | `accessibility_label(impl Into<SharedString>)` | Such as "Hue" |
| Change | `on_change(…)` | Called with each colour picked |
| Focus | `track_focus(&FocusHandle)`, `tab_index(isize)`, `tab_stop(bool)` | |

Every part is `Styled`: a horizontal slider fills its width by default, and
the area can be resized with width, height and minimum dimensions. The readers `shape()`,
`has_alpha()`, `channel()`, `is_transparency()` and `is_vertical()` report
what the builders set. `colorpicker::part` has the element ids of the
parts: the thumbs, the rails, the area's two sliders, and the picker's own
area and sliders.

## Keyboard and accessibility

Each slider is Base's slider: one tab stop, `Role::Slider` named by its
label, with its value, its range and its orientation. The arrow keys move
it by a step (a degree of hue, a hundredth of a channel or of opacity),
Page Up and Page Down by ten steps, Home and End to its ends.

The area is two sliders to assistive technology, as Fluent's two hidden
range inputs are: a horizontal one for saturation and a vertical one for
brightness, each from 0 to 100, named by `x_accessibility_label` and
`y_accessibility_label`. Left and Right move the saturation by a hundredth
and Up and Down the brightness, whatever modifier is held; Home, End, Page
Up and Page Down move the focused one to its ends or by ten. The
saturation takes the tab stop until Up or Down is pressed, then the
brightness does, as Fluent moves `tabIndex`. A press or a drag on the area
moves the thumb there and does not focus it.

## Differences from Fluent UI React

Fluent's uncontrolled `defaultColor` is not built: the colour is always in
the application's state. Fluent's ColorSlider root is an unnamed
`role="group"` around its input; here the slider alone is announced. Page
Up and Page Down on a hue slider move ten degrees, Base's ten steps, where
Chromium's range input moves a tenth of the range, 36 degrees. Fluent
places a thumb at a fraction of a pixel; GPUI paints it on the nearest
whole pixel. The picker's own parts carry English names ("Saturation",
"Brightness", "Hue", "Alpha"), the stories'; compose the parts to name
them otherwise.

`gpui_kit::base` has a `ColorPicker` of its own: an unstyled root that
opens a popup, over an HSL state with sliders of hue, saturation,
lightness and alpha and a hex field. It has no two-axis area and keeps HSL,
so it is not this one's base; the sliders here stand on Base's slider.
