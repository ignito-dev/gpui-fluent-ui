# Rating

The rating module has two components. `Rating` is a row of stars a person
picks a score with. `RatingDisplay` shows a score, with the number of
ratings it comes from, and takes no input. Use `Rating` in a form or a
review; use `RatingDisplay` in a list of items or a summary. For a number
with no stars, use a `SpinButton` or a `Slider`.

![Ratings in the brand colour at each size and value](images/rating.png)

## Usage

The value is the application's: `Rating` shows `with_value` and calls
`on_change` with the value a person picks. It does not change its value
itself.

```rust
use gpui_fluent_ui::{
    component::{Rating, RatingDisplay},
    *,
};

struct Review {
    score: f32,
}

impl Render for Review {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                Rating::new("score")
                    .accessibility_label("Rate the report")
                    .with_value(self.score)
                    .on_change(cx.listener(|this, value: &f32, _, cx| {
                        this.score = *value;
                        cx.notify();
                    })),
            )
            .child(RatingDisplay::new("average").with_value(4.5).with_count(48))
    }
}
```

## Variants

On `Rating`:

| What | Builder | Values |
| --- | --- | --- |
| Value | `with_value(f32)` | From 0 for none to the number of stars, shown to the nearest half star |
| Change | `on_change(impl Fn(&f32, &mut Window, &mut App) + 'static)` | Called with the value picked by the pointer or the arrow keys |
| Number of stars | `with_max(usize)` | 5 by default |
| Step | `with_step(RatingStep)` | `Whole` (default); `Half`, a radio for each half of each star |
| Size | `with_rating_size(RatingSize)` | `Small` (12px stars), `Medium` (16px), `Large` (20px), `ExtraLarge` (28px, default) |
| Size by tier | `small()`, `medium()`, `large()` (`Sizable`) | `small()` is `RatingSize::Large`; `medium()` and `large()` are both `ExtraLarge` |
| Colour | `with_color(RatingColor)` | `Neutral` (default), `Brand`, `Marigold` |
| Other icons | `icon_svg(filled, outline)`, each `impl Into<Arc<[u8]>>` | SVG documents for a chosen star and for the rest, painted in the rating's colour. A colour set on a shape shows |
| Name | `accessibility_label(impl Into<SharedString>)` | Such as "Rate the report" |

While the pointer is over a star, the rating previews the value that star
would pick; leaving the rating shows its value again.

On `RatingDisplay`:

| What | Builder | Values |
| --- | --- | --- |
| Score | `with_value(f32)` | Shown in stars to the nearest half and as a number. None by default |
| Count | `with_count(u64)` | The number of ratings, shown after the score |
| Compact | `compact(bool)` | One filled star in place of the row |
| Number of stars | `with_max(usize)` | 5 by default |
| Size | `with_rating_size(RatingSize)`, or `small()`, `medium()`, `large()` | `Medium` (16px) by default; the tiers are the sizes of the same names |
| Colour | `with_color(RatingColor)` | As on `Rating` |
| Other icon | `icon_svg(impl Into<Arc<[u8]>>)` | An SVG document, coloured as on `Rating` |
| Name | `accessibility_label(impl Into<SharedString>)` | Replaces the score and count as its name |

The readers `value()`, `max()`, `step()`, `rating_size()` and `color()` on
`Rating`, and `value()`, `count()`, `is_compact()`, `rating_size()` and
`color()` on `RatingDisplay`, report what the builders set.
`rating::part::item(usize)` is the element id of the star for a value, from
1, beside the ids of a star's other parts in `rating::part`. Both are
`Styled`.

## Keyboard and accessibility

`Rating` is a radio group, from Base's `RadioGroup` and `Radio`, named by
`accessibility_label`. Each star is a `Role::RadioButton` named by its value
("3"), checked when it is the value; in half steps each half is a radio of
its own ("2.5"). The group is one tab stop, on the checked value or the
first star. The arrow keys move through the values and pick each one as
they go (in `LayoutDirection::Rtl`, stars run and fill from right to left,
half-star hit areas swap sides, and Left raises / Right lowers the value to
follow visual direction). The star holding keyboard focus shows a focus ring. A click on a
star does not reach a clickable element the rating is inside, such as a
list row.

`RatingDisplay` is one `Role::Image`, named by its score and count ("2.5
48") unless given an `accessibility_label`. Under `LayoutDirection::Rtl`,
its stars fill from the right with the score and count to their left. Give it a label that says what
the numbers are.

## High Contrast on rows

On a highlighted row, filled stars and star outlines use the row foreground.
Empty stars let the row show through.

## Differences from Fluent UI React

Fluent's `Rating` with `defaultValue` (uncontrolled) is not built: the value
is always the application's. Fluent's `iconFilled` and `iconOutline` are
`icon_svg`. A `RatingDisplay` is a pixel or two wider than in the browser,
because the score and the count are each rounded up to a whole pixel.
