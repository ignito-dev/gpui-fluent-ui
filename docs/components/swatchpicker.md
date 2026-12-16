# SwatchPicker

`SwatchPicker` is a row or a grid of swatches, one of which is chosen. A
swatch is a colour (a solid colour or a two-stop gradient), a picture, or an
empty place a colour can go in later. Use it where a person picks from a
small, fixed set: a label's colour, a highlight, a cover picture. For any
colour at all, use a colour picker; for choices that are words, use a
`Radio` group or a `Dropdown`.

![A row of swatches with one chosen and one disabled, and grids at both spacings](images/swatchpicker.png)

## Usage

The choice is the application's: the picker shows `selected_value`
and calls `on_change` with the value of the swatch a person picks. It does
not change its choice itself.

```rust
use gpui_fluent_ui::{
    component::{Swatch, SwatchPicker},
    *,
};

struct LabelColour {
    chosen: SharedString,
}

impl Render for LabelColour {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        SwatchPicker::new("label-colour")
            .accessibility_label("Label colour")
            .selected_value(self.chosen.clone())
            .swatch(Swatch::color("Cranberry", rgb(0xd13438)).accessibility_label("Cranberry"))
            .swatch(Swatch::color("Teal", rgb(0x038387)).accessibility_label("Teal"))
            .swatch(Swatch::color("Blue", rgb(0x0f6cbd)).accessibility_label("Blue"))
            .on_change(cx.listener(|this, value: &SharedString, _, cx| {
                this.chosen = value.clone();
                cx.notify();
            }))
    }
}
```

## Variants

On `SwatchPicker`:

| What | Builder | Values |
| --- | --- | --- |
| Swatches | `swatch(Swatch)`, `swatches(impl IntoIterator<Item = Swatch>)` | In reading order |
| Choice | `selected_value(impl Into<SharedString>)` | Sets the chosen swatch’s value. Omit this call for no choice. |
| Change | `on_change(impl Fn(&SharedString, &mut Window, &mut App) + 'static)` | Called with the value of the swatch picked by a click, Enter or Space |
| Layout | `with_layout(SwatchPickerLayout)` | `Row` (default); `Grid { columns }`, rows of that many |
| Size | `with_swatch_size(SwatchSize)` | `ExtraSmall` (20px), `Small` (24px), `Medium` (28px, default), `Large` (32px) |
| Size by tier | `small()`, `medium()`, `large()` (`Sizable`) | The sizes of the same names |
| Shape | `with_shape(SwatchShape)` | `Square` (default), `Rounded`, `Circular` |
| Spacing | `with_spacing(SwatchSpacing)` | `Medium` (4px, default), `Small` (2px), between swatches and rows |
| Focus | `with_focus_mode(SwatchPickerFocusMode)` | `Arrow` (default), one tab stop and the arrow keys; `Tab`, every swatch a tab stop |
| Name | `accessibility_label(impl Into<SharedString>)` | Such as "Label colour" |

On `Swatch`:

| What | Builder | Values |
| --- | --- | --- |
| A colour | `Swatch::color(value, impl Into<Background>)` | A solid colour, or a `linear_gradient` |
| A picture | `Swatch::image(value, impl Into<ImageSource>)` | Covers the swatch from its top-left corner |
| An empty place | `Swatch::empty()` | A dashed frame; it cannot be chosen. It has no value to be named by: give it an `accessibility_label` |
| Border | `border_color(Hsla)` | For a colour close to the page's, such as white |
| Icon | `icon(impl IntoElement)` | Shown over the colour, centred |
| Disabled | `disabled(bool)` | Shown with a prohibited sign; it cannot be chosen or focused |
| Name | `accessibility_label(impl Into<SharedString>)` | The value is the name otherwise |

A swatch is `Styled`, so a picture can be given a larger box than the
picker's size: `Swatch::image(..).size(px(64.))`. The readers
`selection()`, `layout()`, `swatch_size()`, `shape()`, `spacing()`,
`focus_mode()` and `swatch_list()` on the picker, and `value()` and
`is_disabled()` on a swatch, report what the builders set.
`swatchpicker::part::swatch(usize)` is the element id of a swatch, from 1,
beside the ids of the other parts in `swatchpicker::part`.

## Keyboard and accessibility

A row is a `Role::RadioGroup` of `Role::RadioButton`s, checked when chosen;
a grid is a `Role::Grid` of `Role::Row`s of `Role::GridCell`s, selected
when chosen. The picker is named by `accessibility_label`, and each swatch
by its own label or its value: give a colour a name a person would say.

The picker is one tab stop: on the swatch focused last, or else the first
that can be chosen. The arrow keys move focus between the swatches without
choosing, wrapping round at the ends; in a grid Left and Right move visually
left and right (mirroring under `LayoutDirection::Rtl`) and Up and Down move
by a row. Under `LayoutDirection::Rtl`, both single-row and grid rows run
right to left to match the arrow keys. Home and End
go to the first and last. Enter or Space chooses the focused swatch.
Disabled swatches and empty places are passed over. With
`SwatchPickerFocusMode::Tab` every swatch is a tab stop and the arrow keys
do nothing. A click on a swatch does not reach a clickable element the
picker is inside.

## Differences from Fluent UI React

Fluent's uncontrolled `defaultSelectedValue` is not built: the choice is
always the application's. Fluent's `renderSwatch` and the `SwatchPickerRow`
a grid is built from are the `Grid { columns }` layout. A gradient swatch
with a rounded or circular shape spreads its gradient across the swatch's
border as well as inside it, where the browser starts it inside the border
and repeats it under the transparent border; a square swatch, and a solid
colour of any shape, is drawn as the browser draws it. At rest a picture
swatch shows the page through its transparent border where the browser
shows its own grey button face.
