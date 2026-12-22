# Spinner

A spinner is a ring with an arc that turns: it says that something is under
way, with no measure of how far. Use it when the time a task takes is
unknown and short. When the share of the work done is known, use a
`ProgressBar` with a value; to stand in for content that is still loading,
use a `Skeleton`.

![Spinners at each size, with their labels](images/spinner.png)

## Usage

```rust
use gpui_fluent_ui::{component::Spinner, *};

struct Messages {
    loading: bool,
}

impl Render for Messages {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().children(
            self.loading
                .then(|| Spinner::new("loading").label("Loading messages")),
        )
    }
}
```

The label is shown beside the ring and also names the spinner for assistive
technology. It wraps in the space left by the ring and other items in the row.

## Variants

| What | Builder | Values |
| --- | --- | --- |
| Size | `with_spinner_size(SpinnerSize)` | `ExtraTiny` (16px), `Tiny` (20px), `ExtraSmall` (24px), `Small` (28px), `Medium` (32px, default), `Large` (36px), `ExtraLarge` (40px), `Huge` (44px) |
| Size by tier | `small()`, `medium()`, `large()` (`Sizable`) | `SpinnerSize::Tiny`, `Medium`, `Large` |
| Surface | `with_appearance(SpinnerAppearance)` | `Primary` (default): the brand colour on a neutral surface. `Inverted`: white, for a brand-coloured surface |
| Label | `label(impl Into<SharedString>)` | |
| Label position | `with_label_position(SpinnerLabelPosition)` | `After` (default) and `Before` the ring on the same line; `Above` and `Below` it, centred |

Note that `small()` is the 20px `Tiny` size, not `Small`. `Spinner` is
`Styled`.

The arc turns continuously. When the app asks for reduced motion it stands
still, drawn as Fluent's animation has it a quarter of the way through its
turn.

## Keyboard and accessibility

A spinner is `Role::ProgressIndicator` with no value, and is not a tab stop.
It is named by `accessibility_label(impl Into<SharedString>)` if set, and
otherwise by its label. Give a spinner with no visible label an
accessibility label. `accessible_name()` returns the name it will have. Under
`LayoutDirection::Rtl`, `SpinnerLabelPosition::After` places the label to the
left of the ring and `Before` places it to the right.

## High Contrast on rows

On a highlighted row, the arc and label use the row foreground. The track is
clear so the arc remains visible.
