# Tooltip

A tooltip is a short line of text about a control, shown beside it while the
pointer rests on it or the keyboard focus is on it. Use it to name an
icon-only button or to add a few words to a control that has a name. For
content the user reads at length or acts on, use a `Popover`.

![The tooltip page's triggers, one for each colouring, side and arrow; the tooltips show on hover](images/tooltip.png)

## Usage

A tooltip wraps the control it is about, its trigger, and keeps its own
showing and hiding. Rebuild it with the same id and new text to update
an open bubble immediately, even while the pointer stays still.

```rust
use gpui_fluent_ui::{
    component::{Button, Icon, IconName, Tooltip, TooltipRelationship},
    *,
};

struct Editor {
    saves: usize,
}

impl Render for Editor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .gap_2()
            .child(
                // An icon-only button: the tooltip's text is its name.
                Tooltip::new("save-tip", "Save")
                    .with_relationship(TooltipRelationship::Label)
                    .trigger(
                        Button::new("save")
                            .icon(Icon::new(IconName::Save))
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                this.saves += 1;
                                cx.notify();
                            })),
                    ),
            )
            .child(
                // A button with a name: the tooltip's text describes it.
                Tooltip::new("share-tip", "Anyone with the link can view")
                    .trigger(Button::new("share").label("Share")),
            )
    }
}
```

## Variants

| What | Builder | Values |
| --- | --- | --- |
| Colouring | `with_appearance(TooltipAppearance)`, or `inverted()` | `Normal` (default): the page's own surface colour. `Inverted`: the opposite of the page, dark on a light theme |
| Placement | `with_placement(SurfacePlacement)` | `Above` (default), `Below`, `Before`, `After`. `Before` and `After` are the start and end of the line. Where the window has no room on that side, the tooltip shows on the opposite one |
| Arrow | `with_arrow(bool)` | Off by default. On, an arrow points at the trigger |
| Relationship | `with_relationship(TooltipRelationship)` | `Description` (default): the text is read after the trigger's name. `Label`: the text is the trigger's name, for a control with no visible text. `Inaccessible`: the text is for pointer users only, and the application says the same thing some other way |
| Held shown or hidden | `visible(bool)` | Shows or hides the tooltip whatever the pointer and the focus do. There is no `default_visible`: a tooltip left to itself starts hidden. A tooltip held shown with `visible(true)` whose owner sits behind an open modal `Dialog` stays painted below the scrim, dimmed with the page |
| Delay | `show_delay(Duration)` | How long the pointer rests on the trigger before the tooltip shows. Without it the wait is Base's `TooltipDefaults`, set once for all of an application's tooltips |
| Visibility change | `on_visible_change(impl Fn(&bool, &mut Window, &mut App) + 'static)` | Called with `true` when the pointer or the focus arrives on the trigger and `false` when it leaves or Escape is pressed, at once, before any delay |

`trigger` takes anything that is a `TooltipTarget`: every GPUI element that
takes accessibility attributes, and `Button`. The readers `appearance()`,
`placement()`, `has_arrow()` and `relationship()` give back what the
builders set.

A trigger with a `min_w` of its own, a `max_w` (such as `max_w_full()`), or
`overflow_hidden()`, shrinks in a row or column as far as it would without
the tooltip, so a long name can end in an ellipsis. A trigger with none of
those keeps its content's width, and one that is `flex_none()` keeps its
size.

The window has one tooltip at a time. It waits before showing, lingers for a
grace period after the pointer leaves, and moves at once to the next trigger
the pointer reaches inside that period. One line is 28px tall, and a longer
text wraps at 240px.

## Finding shown tooltips

`Tooltip::shown_bounds(window, cx) -> Vec<Bounds<Pixels>>` returns the window
coordinates of every tooltip currently shown in `window` (or an empty vector
when none is shown). It covers tooltips brought up by the pointer or keyboard
— including those created internally by other components — as well as
controlled tooltips held open with `visible(true)`. When a tooltip has an
arrow, its reported bounds cover both the bubble and the arrow. When several
tooltips are shown at once, each is reported separately so an application can
test overlap against any region:

```rust
use gpui_fluent_ui::{component::Tooltip, *};

fn is_covered(region: Bounds<Pixels>, window: &Window, cx: &App) -> bool {
    Tooltip::shown_bounds(window, cx)
        .iter()
        .any(|bounds| bounds.intersects(&region))
}
```

Bounds are recorded as tooltips prepaint in each frame: in an input or click
handler after a frame has drawn, `shown_bounds` reflects the frame on screen;
during `Render::render` of a frame in which a tooltip appears, moves, resizes
or closes (before deferred overlays have laid out), it reflects the last
completed frame.

`Tooltip::observe_shown(handler, window, cx) -> Subscription` notifies a view
whenever the shown tooltip bounds in `window` change (when a tooltip appears,
moves, resizes, closes or has its owner removed). `handler` has the standard
`Fn(&[Bounds<Pixels>], &mut Window, &mut App)` shape, so a view can pass
`cx.listener(...)` directly, and runs right after the frame in which the change
was drawn.

For a question or confirmation that must not accept an answer while covered,
combine both: check `Tooltip::shown_bounds(window, cx)` inside the click or
action handler (which already sees a tooltip on its very first frame, before
an observer-triggered repaint has drawn) and use `Tooltip::observe_shown` to
update the view's visual state:

```rust
use gpui_fluent_ui::{component::Tooltip, *};

struct Guard {
    region: Bounds<Pixels>,
    covered: bool,
    _tooltips: Subscription,
}

impl Guard {
    fn new(region: Bounds<Pixels>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let _tooltips = Tooltip::observe_shown(
            cx.listener(|this, bounds: &[Bounds<Pixels>], _, cx| {
                this.covered = bounds.iter().any(|b| b.intersects(&this.region));
                cx.notify();
            }),
            window,
            cx,
        );
        Self {
            region,
            covered: false,
            _tooltips,
        }
    }

    fn can_accept(&self, window: &Window, cx: &App) -> bool {
        !Tooltip::shown_bounds(window, cx)
            .iter()
            .any(|bounds| bounds.intersects(&self.region))
    }
}
```

Only `Tooltip` instances are tracked: GPUI's native `.tooltip(...)` (including
`base::SelectableText` link tooltips), `Editor`'s hover diagnostic and LSP
popovers, `base::HoverCard`, and upstream chart hover overlays are not. While
an uncontrolled tooltip behind an open modal `Dialog` is dismissed and omitted,
a controlled `visible(true)` tooltip stays painted beneath the modal scrim and
stays in `shown_bounds`.

## Keyboard and accessibility

The bubble is `Role::Tooltip`. Its text is also given to the trigger: as its
description by default, or as its name with `TooltipRelationship::Label`.
With `Inaccessible` the trigger is given nothing.

The tooltip shows at once when the keyboard focus arrives on the trigger and
hides when the focus leaves. A click that focuses the trigger does not bring
it up. Escape hides a tooltip that the focus or the pointer brought up. Under
`LayoutDirection::Rtl`, `SurfacePlacement::Before` opens to the right of the
trigger and `After` to the left, with the arrow mirrored to point back at the
trigger.

## Differences from Fluent UI React

Fluent's `relationship` is required; here it defaults to `Description`.
`positioning` is `with_placement`, with four sides and no alignment along
them. `withArrow` is `with_arrow`, and `visible` and `onVisibleChange` are
`visible` and `on_visible_change`. The tooltip takes its trigger with
`trigger` rather than as its child.
