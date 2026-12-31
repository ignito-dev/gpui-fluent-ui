# Splitter

Two panes side by side, or one above the other, with a line between them
that is dragged, or moved with the arrow keys, to share the room
differently: a folder tree beside a message list, or a master list above a
preview pane, in a window without a dock.

![Two panes side by side and two one above the other, each with its line at rest](images/splitter.png)

## Parts and tokens

WinUI has no splitter of its own (the Community Toolkit's `GridSplitter` is
the nearest). The resting hairline matches the Dock's divider, and hovering
or dragging reveals a centred pill grip inside the hit band; every number
below is asserted by `crates/fluent-components/tests/splitter.rs`.

| part | state | token | px |
| --- | --- | --- | --- |
| line | | `strokeWidthThin` across the splitter's full length | 1 |
| line colour | rest | `colorNeutralStroke2` | |
| line colour | hover | `colorNeutralStroke1Hover` | |
| line colour | pressed, dragging | `colorCompoundBrandStroke` | |
| grip pill | hover, pressed, dragging | `strokeWidthThicker` × `spacingVerticalXXL` (or horizontal), `borderRadiusCircular`, in the line's active colour | 3 × 24 |
| band that takes the pointer | | Base's resize handle: the line and 4px either side | 9 |
| focus ring | focus | `strokeWidthThick` `colorStrokeFocus2`, 2px either side of the line and flush with its ends, `borderRadiusSmall` | 2 |
| arrow key step | | `spacingHorizontalL` | 16 |
| least pane size | | Base's default, unless `min_size` says otherwise | 100 |

The part ids are `splitter::part::START` and `END` (the panes), `LINE` (the
painted line and tab stop) and `FOCUS_INDICATOR`. Base's band is observed as
`("resizable-handle", 0)`.

## Usage

```rust
use gpui_fluent_ui::{
    component::{Splitter, Text},
    *,
};

struct MailLayout {
    folder_width: Pixels,
}

impl Render for MailLayout {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(
            Splitter::new("views")
                .start(Text::new("Folders"))
                .end(Text::new("Messages"))
                .start_size(self.folder_width)
                .accessibility_label("Resize the folder pane")
                .on_resize(cx.listener(|this, width: &Pixels, _, cx| {
                    this.folder_width = *width;
                    cx.notify();
                })),
        )
    }
}
```

## Variants

| What | Builder | Values |
| --- | --- | --- |
| Focus | `track_focus(&FocusHandle)` | Targets the divider |
| The panes | `start(impl IntoElement)`, `end(impl IntoElement)` | each fills its pane, clipped to it |
| Which way | `axis(Axis)`, `vertical()` | side by side by default; `vertical()` puts the start pane on top |
| The start pane's size | `start_size(Pixels)` | the panes share the room equally without it; updating it on a later render resizes the start pane |
| The start pane's share | `start_fraction(f32)` | 0 to 1, in place of a pixel size; [below](#by-share-of-the-space) |
| The least size of a pane | `min_size(Pixels)` | 100px by default, applied to both panes and clamped to at most half the container |
| The line's name | `accessibility_label(impl Into<SharedString>)` | "Resize" by default |
| After a move | `on_resize(Fn(&Pixels, &mut Window, &mut App))` | the start pane's size, at the end of a drag, at each key, and when the container resizes |
| After the user moves it | `on_resize_fraction(Fn(&f32, &mut Window, &mut App))` | the start pane's share, at the end of a drag and at each key that moves the line |

`Splitter` is `Styled`, and fills its parent. Reader: `is_vertical()`.

## By share of the space

Save one number that fits a window of any size: give it to `start_fraction`
and keep what `on_resize_fraction` reports.

```rust
use gpui_fluent_ui::{
    component::{Splitter, Text},
    *,
};

struct MailLayout {
    folder_share: f32,
}

impl Render for MailLayout {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(
            Splitter::new("views")
                .start(Text::new("Folders"))
                .end(Text::new("Messages"))
                .start_fraction(self.folder_share)
                .accessibility_label("Resize the folder pane")
                .on_resize_fraction(cx.listener(|this, share: &f32, _, _| {
                    this.folder_share = *share;
                })),
        )
    }
}
```

- The share is the start pane's part of the splitter's width, or height when
  vertical. Right to left it is still the start pane's, on the right edge.
- When the splitter grows or shrinks, the share stays.
- A splitter too small for the share gives each pane at least its least size,
  which is at most half the splitter: at 300px a share of 0.2 makes panes of
  100px and 200px, at 160px two of 80px. The share comes back when there is
  room, and `on_resize_fraction` is not called, so the saved number is not
  replaced.
- A number below 0 counts as 0, above 1 as 1, and NaN is ignored. The least
  pane size applies on top, so 0 does not hide a pane, unless
  `min_size(px(0.))` allows it.
- Arrow keys still move the line 16px, and report the new share. A key or a
  drag that cannot move the line reports no share.
- A drag ends without a report if the splitter's length, direction or input
  changes under it. The line goes back to the share, or to the new input.
  `on_resize` still tells of the new length.
- With an `on_resize_fraction`, a size given with `start_size` is where the
  line starts, and its share is held from there.
- Of `start_size` and `start_fraction`, the one called last counts. So
  `.start_size(px(320.)).when_some(saved, Splitter::start_fraction)` uses the
  saved share when there is one.

A size given to the splitter seeds the split. After that the user moves the
line freely, and only a changed input moves it again, so the same number
given on every frame holds nothing back. Keep the reported share in memory
as it is, and round it only to show or store it: a rounded number that
differs from the last input moves the line to it.

A splitter in a room smaller than both least sizes takes one frame to halve
them: its very first frame there is laid out with the full least size.

With `start_size` and no `on_resize_fraction`, the panes of a resized splitter
keep their proportion too. But if a least size then holds a pane back,
`on_resize` and the line's accessible value give the proportion, not the place
of the line: 150px of 600px reports 40px at 160px, where both panes are 80px.
Size by share where that matters.

A change of layout direction while the app runs swaps the panes of a
horizontal splitter. State that
GPUI keeps inside a pane, such as a nested splitter's line, starts over;
give a nested splitter its saved share.

## Keyboard and accessibility

Pass a stable handle to `Splitter::track_focus(&handle)` and call
`handle.focus(window, cx)` to move directly to the divider. This keeps
the controls in both panes in their usual Tab order.

- The line is a tab stop, announced as a splitter with the splitter's name,
  an orientation (upright between side-by-side panes, level between stacked
  ones), and its place as a value from 0 to 100: the start pane's share of
  the room, in percent (but see [above](#by-share-of-the-space) for a size in
  pixels).
- Left and Right (Up and Down when vertical) move it by 16px, Home and End
  as far as the panes' least sizes let it go. Under a right-to-left layout
  direction, a horizontal splitter places the start pane on the right edge;
  Left and Right continue to move the divider in their visual direction
  (Left grows the start pane, Right shrinks it), and pointer dragging
  follows the pointer directly.
- A press on the line does not take focus, so dragging it leaves focus in
  the pane it was in.

## Design decisions

- **Quiet at rest, centred pill grip on hover and drag.** At rest the 1px
  `colorNeutralStroke2` hairline matches the Dock's divider. Under the
  pointer or while dragging, a centred `3px × 24px` pill grip
  (`strokeWidthThicker` × `spacingVerticalXXL`, `borderRadiusCircular`)
  appears symmetrically over the 1px line inside the 9px hit band, giving a
  clear WinUI `GridSplitter`-style drag affordance without cluttering the
  resting layout.
- **The band is 9px, not 8.** It is Base's resize handle, 4px either side of
  the 1px line; an even width cannot centre on a 1px line.
- **The focus ring is flush with the splitter's ends**, 2px either side
  across the split axis, so the line reads as a 5px bar while it has
  keyboard focus without protruding past the splitter into adjacent
  toolbars or status bars.
- **The sizes live under the splitter's id.** The application is told the
  start pane's size after each drag, key move, or container resize, and
  updating `start_size` on a later render resizes the start pane to match;
  saving it is the application's.
