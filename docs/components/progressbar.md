# ProgressBar

A progress bar shows how far along a task is, or, with no value, that a task
is under way. Use it for work whose share done is known, such as an upload,
or for a long task in a line of its own. For a short wait with no measure,
use a `Spinner`.

![Medium progress bars, rounded and square, in each colour and value](images/progressbar.png)

## Usage

```rust
use gpui_fluent_ui::{component::ProgressBar, *};

struct Upload {
    sent: u64,
    total: u64,
}

impl Render for Upload {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w_64().child(
            ProgressBar::new("upload")
                .value(self.sent as f32)
                .max(self.total as f32)
                .accessibility_label("Uploading report.pdf"),
        )
    }
}
```

A value is a fraction of `max`, which is 1 unless set, so
`ProgressBar::new("p").value(0.5)` is half full. A value outside 0 to `max`
is held to the ends. The linear bar is as wide as its container.

For a compact indicator with a known total, use
`ProgressBar::ring("copy", 3.).max(4.).accessibility_label("Files copied")`.
The ring fills clockwise from the top in either layout direction. At zero
only the track is visible. At completion the fill forms an unbroken circle.
The ring shares the linear bar's value transition, status colours and
accessible percentage. Use [Spinner](spinner.md) when the total is unknown.

## Variants

| What | Builder | Values |
| --- | --- | --- |
| Value | `value(f32)` | Makes the bar determinate. Without it the bar is indeterminate |
| Maximum | `max(f32)` | 1 by default |
| Fill colour | `with_color(ProgressBarColor)` | `Brand` (default): under way. `Error`: failed. `Warning`: needs attention. `Success`: done |
| Linear ends | `with_shape(ProgressBarShape)` | `Rounded` (default), `Square` |
| Ring diameter | `small()`, `medium()`, `large()` (`Sizable`) | 24px, 32px (default), 40px |
| Thickness | `small()`, `medium()`, `large()` (`Sizable`) | 2px for `small()` and `medium()` (Fluent publishes no thinner bar), 4px for `large()` |

An indeterminate bar is always in the brand colour, whatever `with_color`
says: a third of the track crosses it every three seconds. When the app asks
for reduced motion it stands still in the middle of the track with faded
ends. A new value is reached over a 300ms transition, or at once under
reduced motion.

The readers `is_indeterminate()` and `fraction()` (the filled share, from 0
to 1, or `None` when indeterminate) report what the builders set.
`ProgressBar` is `Styled`. Under a right-to-left layout direction, a
determinate bar fills from the right edge and an indeterminate bar sweeps
right to left.

In the High Contrast appearance the track is the page foreground and every
bar—whatever `ProgressBarColor` is set—is the highlight colour, so colour
alone does not convey error, warning or success status there; pair the bar
with text or an icon when the state matters. A 1px outline in the page
background surrounds the whole bar, drawn outside it so the bar keeps its
thickness. A partial determinate bar also carries a 1px separator in the page
background at its moving edge, on the right in a left-to-right layout and on
the left in a right-to-left one; a full bar has no moving edge and no
separator. In High Contrast a ring has an outline along its inner and outer
edges and a separator at each end of a partial arc.

## Keyboard and accessibility

The role, range and value come from Base's `Progress`. A progress bar is
`Role::ProgressIndicator`, not a tab stop, with a range of 0 to 100 and, when
determinate, its filled share as a number in that range. It has no text of
its own, so name every bar with `accessibility_label(impl Into<SharedString>)`.

## Differences from Fluent UI React

Fluent's `thickness` prop is the size tier: `large()` is
`thickness="large"`.

The determinate ring is a desktop extension of the linear ProgressBar.
