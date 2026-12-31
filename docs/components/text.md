# Text

Text is a run of text set in a step of Fluent 2's type ramp: a size, a line
height and a weight that belong together. Use it for headings, body text
and captions, so they follow the theme's font and sizes. For the name of a
control, use a `Label` or a `Field`.

![Text at each size of the type ramp, 100 to 1000, in the regular weight](images/text.png)

## Usage

`use gpui_fluent_ui::*` brings in GPUI's own `Text` element, so import the
component by name.

```rust
use gpui_fluent_ui::{
    component::{Text, TextRole},
    *,
};

struct Summary {
    title: SharedString,
    updated: SharedString,
}

impl Render for Summary {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_1()
            .w_72()
            .child(Text::new(self.title.clone()).with_role(TextRole::Subtitle1))
            .child(Text::new("Revenue grew in every region, and costs fell in two."))
            .child(
                Text::new(self.updated.clone())
                    .with_role(TextRole::Caption1)
                    .tertiary()
                    .truncate(),
            )
    }
}
```

## Variants

| What | Builder | Values |
| --- | --- | --- |
| Role | `with_role(TextRole)` | A step of the type ramp, below. `Body1` by default |
| Size alone | `with_font_size(TextSize)` | A size of the scale with its line height, `Size100` (10px) to `Size1000` (68px), keeping the role's weight. For a size and a weight no role pairs |
| Weight | `with_weight(TextWeight)` | `Regular` (400), `Medium` (500), `Semibold` (600), `Bold` (700), in place of the role's. A font family with no medium face draws `Medium` as regular |
| Tone | `with_tone(TextTone)`, or `secondary()`, `tertiary()`, `danger()` | `Inherit` (default): the colour the surrounding element set. `Primary`. `Secondary`: supporting text. `Tertiary`: the least prominent readable text, such as a hint. `Disabled`. `OnBrand`: on a brand-coloured surface. `Danger`: an error message |
| Colour | `with_color(Hsla)` | An exact colour in place of the tone. It does not follow the appearance |
| Alignment | `with_alignment(TextAlignment)` | `Start` (default), `Center`, `End`. `Justify` is set as `Start`. Under a right-to-left layout direction, `Start` aligns right and `End` aligns left. When unset, a `Text` inside a centred container inherits that centring in both directions; calling `with_alignment(TextAlignment::Start)` (or `Justify`) overrides an inherited alignment in both LTR and RTL |
| Wrapping | `wrap(bool)` | On by default: a text too long for its box continues on another line. Off, it stays on one line and is cut at the edge of its box: left-to-right text aligned to the right, as in a right-to-left layout, at its beginning. `truncate()` keeps the beginning and adds an ellipsis |
| Access key | `access_key(impl Into<AccessKey>)` | Underlines the letter when the surface it is drawn in shows its access keys (Alt held on the page, a keyboard-opened or Alt-activated surface, or `change_always_show_access_keys(true)`). Draws the underline only: it is not a target, answers no key and announces no shortcut. For a control whose label is built from child `Text` elements, such as a `Button` with a title over a description. Does nothing on macOS or on `Text::empty()` |
| Id | `with_id(impl Into<ElementId>)` | An id under which a UI test finds and measures the text's box |

The roles, as size over line height in pixels:

| Role | Type |
| --- | --- |
| `Caption2`, `Caption2Strong` | 10/14 regular, semibold |
| `Caption1`, `Caption1Strong`, `Caption1Stronger` | 12/16 regular, semibold, bold |
| `Body1`, `Body1Strong`, `Body1Stronger` | 14/20 regular, semibold, bold |
| `Body2` | 16/22 regular |
| `Subtitle2`, `Subtitle2Stronger` | 16/22 semibold, bold |
| `Subtitle1` | 20/28 semibold |
| `Title3`, `Title2`, `Title1` | 24/32, 28/36 and 32/40 semibold |
| `LargeTitle` | 40/52 semibold |
| `Display` | 68/92 semibold |

`TextRole::for_control(FluentSize)` is the role a control of that size
labels itself with: `Caption1`, `Body1` or `Body2`.

`Text` is `Styled`, and takes GPUI's own text styles like any element:
`italic()`, `underline()`, `line_through()`, and `truncate()`, which keeps
the text on one line and ends it with an ellipsis where its box does.

`Text::new(text)` holds a string. `Text::empty()` is an empty container in
a type role, for inline content given as children; `Text` is a
`ParentElement`. `text(content)` is `Text::new(content)`, for composing
inline.

The box is as tall as its lines: a line of body text is 20px, whatever the
glyphs in it reach. The readers `role()`, `font_size()`, `weight()`,
`alignment()` and `is_wrapped()` report what the builders set.

In the High Contrast appearance, `Secondary` and `Tertiary` text follows the
colour of the text around it, as `Inherit` does, so it stays legible on a
hovered or selected row that writes on the highlight. `with_color` still
wins, and `TextTone::color()` still reports the tone's own colour.

## Keyboard and accessibility

Text takes no focus and answers no key. A screen reader can read a `Text`
made from a string: it is a `Role::Label` whose value is the string, or a
`Role::Heading` after `with_heading_level`. A blank one, `Text::empty()`, one
marked `presentational(true)` and one inside a control that has a name are
left out.

Tab does not stop at a text, and a change to one is not announced. Put what
a person needs while using a control in that control's name or description,
and use [PoliteStatus](politestatus.md) for a change they should hear.

## High Contrast on rows

On a highlighted row, text tones and captions follow the row foreground. An
explicit colour still wins. See [drawing custom
content](../high-contrast-rows.md).

## Differences from Fluent UI React

`size` is `with_font_size`, `weight` is `with_weight` and `align` is
`with_alignment`; Fluent's typography presets, such as `Body1` and
`Title3`, are `with_role`. `italic`, `underline`, `strikethrough` and
`truncate` are GPUI's `italic()`, `underline()`, `line_through()` and
`truncate()`. `font` (monospace and numeric) and `block` are not built.

GPUI's text system sets a few things differently from a browser. An
underline and a line through the text are a pixel lower. Centred and
end-aligned paragraphs sit 2px and 4px to the left on every line but the
last, because a wrapped line is aligned with the space that ends it.
Justified text is not justified. A truncated line ends about 4px sooner,
because the space before the ellipsis is dropped.
