# TitleBar

A title bar is the caption of the application's window, drawn by the
application so that it is the same on macOS, Windows and Linux: the window's
title, whatever the application puts beside it, and the buttons that
minimise, maximise and close. Use one at the top of every window opened with
`TitleBar::window_options`. Commands that belong to the content go in a
`Toolbar` under it.

![Planner's title bar: a navigation button, the application's name, a search box, the account and the window's three buttons](images/title_bar.png)

## Usage

The window is opened with `TitleBar::window_options()`, which asks the
platform to leave the caption to the application, and the bar is the first
child of the window's root.

```rust
use gpui_fluent_ui::{
    base::v_flex,
    component::{Button, Sizable as _, TitleBar},
    *,
};

struct Notes {
    saved: bool,
}

impl Render for Notes {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .size_full()
            .child(
                TitleBar::new().title("Notes").child(
                    Button::new("save")
                        .subtle()
                        .small()
                        .label(if self.saved { "Saved" } else { "Save" })
                        .on_click(cx.listener(|notes, _, _, cx| {
                            notes.saved = true;
                            cx.notify();
                        })),
                ),
            )
            .child(div().flex_1())
    }
}

fn open(cx: &mut App) {
    let options = WindowOptions {
        window_min_size: Some(size(px(480.), px(320.))),
        ..TitleBar::window_options()
    };
    gpui_fluent_ui::open_window(options, cx, |_, cx| cx.new(|_| Notes { saved: false })).detach();
}
```

The bar is 32px tall (`TITLE_BAR_HEIGHT`) and fills its parent's width
(`w_full()`) by default; an explicit width set through `Styled` overrides it.
Its children follow the title in a row, centred on the bar's height and 8px
apart; a child with `flex_1()` pushes what follows it to the end. A control
inside the bar is clicked as anywhere else: a press it takes does not start
moving the window, and a press nothing in the bar takes does.

Window chrome is not app content. Under an open menu or picker popup, or
while a modal `Dialog` is open, a primary press on the bar's own free space
(the part of the bar no direct child covers, including its padding and gaps),
on the bar's `.title(...)` text, on an explicit drag strip owned by a library
control (such as `DocumentTabs`), on a caption button (minimise, maximise or
restore, close), or on a window resize edge works in one press—closing open
popups and starting the move, resize or window action while leaving a modal
open. Every direct child the application puts in `TitleBar` is treated as app
content over its whole bounds—whether or not it holds an interactive control,
including a spacer or text child—so it stays consumed on a menu-dismissing
press and blocked behind a modal scrim. Each direct child must contain its
controls within its own bounds: what a child draws outside them, other than a
popup, is in the bar's free space, and a press there is the bar's.

If you build your own modal with `base::Dialog`, wrap its full-window
backdrop in [`modal_backdrop`](dialog.md#your-own-modal-backdrop) to keep
the window controls usable. Fluent's `Dialog` already does this.

A modal dialog's scrim covers the whole window. The bar draws its chrome
over the scrim so the caption buttons stay undimmed. On the first frame of
a page modal, chrome drawn before the bar knows about the scrim is still
under it. A press there goes to the scrim. Chrome already raised for another
modal, or built after the dialog's prepaint, can act on that first frame.

A bar that is cut by an element around it with `overflow_hidden` is cut under a
modal dialog as well. Its window buttons and free space take a press only where
they can be seen, and none in a strip of no height.

Opening a dialog in a hidden part of the page leaves the bar alone. Close
a visible dialog before hiding or removing its view. If its handle stays
open, a press on a drawer on the first frame without the scrim can reach
the bar or an application control behind the drawer.

This holds for a modal dialog inside another overlay as well: in another
dialog's content, in an overlay `Drawer` or in a `Popover`. The chrome is then
drawn over that overlay too. Once the dialog closes, any part of the bar the
overlay covers belongs to the overlay again. An overlay `Drawer` opened from a
modal dialog takes the presses on the part of the bar it covers, though window
buttons there can still be seen: lay it out `within` `TitleBar::content_bounds`
to keep them working.

GPUI 0.3.0 has three limits to keep in mind.

- Keep the bar within four nested `deferred` layers. Hiding a modal can
  otherwise exceed GPUI's limit of ten rounds and panic. The bar uses up
  to six rounds to keep its buttons above a modal. A scrim more than six
  rounds deeper than the bar can take presses on the buttons. Count the
  dialog's own deferred layer too.
- GPUI paints deferred draws in priority order, but puts the hitboxes of nested
  deferred draws above those of everything deferred once, whatever the
  priorities
  ([zed-industries/gpui#410](https://github.com/zed-industries/gpui/issues/410)).
  Content the application draws through two or more nested `deferred` wrappers
  inside a direct child, other than one of this library's own popups, can
  therefore receive pointer input under a modal dialog: presses, the wheel,
  hover and drags, a tab strip's selection and reordering among them. Content
  drawn directly or through one `deferred` wrapper is inert. Until the GPUI
  fault is fixed, do not nest `deferred` wrappers round controls in the bar.
- On Windows, do not put the title bar, or a tab strip that is in the title
  bar, inside a cached view (`Entity::cached`). GPUI does not replay
  window-control areas when it draws a view from its cache, so the caption
  buttons and the drag regions stop answering until the view is next drawn in
  full. On every platform, a cached view needs definite dimensions in its cache
  style (for example `w_full()` and `TITLE_BAR_HEIGHT` or
  `TITLE_BAR_TALL_HEIGHT`), because GPUI lays out a cached root from that style
  rather than measuring its contents; and a bar or a drag strip in a cached
  view is drawn over a modal dialog's scrim only when the view is next drawn,
  which the dialog asks of every view once it has been drawn itself (a press
  before that is a press on the scrim). Content that grows with the text scale
  needs a taller cache style as well.

A standard bar holds only controls of the small size: a medium one is as
tall as the bar and touches both its edges. A bar with a search box, a
person's picture or any other medium control in it is `tall()`: 48px
(`TITLE_BAR_TALL_HEIGHT`), which is what Windows 11 makes a title bar for
the same reason.

Both heights are the least a bar takes. One whose content needs more, such as
[document tabs](documenttabs.md) at a large text scale, grows with it, and the
window buttons, the macOS traffic lights and `content_bounds` follow. A height
set on the bar itself (`.h(…)`) is kept as it is; use `.min_h(…)` for one that
may grow.

```rust
use gpui_fluent_ui::component::{SearchBox, TitleBar};
use gpui_fluent_ui::base::input::InputState;
use gpui_fluent_ui::*;

fn bar(search: &Entity<InputState>) -> TitleBar {
    TitleBar::new()
        .tall()
        .title("Notes")
        .child(div().flex_1())
        .child(SearchBox::new(search).w(px(320.)))
        .child(div().flex_1())
}
```

## Variants

| What | Builder | Values |
| --- | --- | --- |
| Title | `title(text)` | Shown at the start in the caption type, and given to the system as the window's title. Without it the bar shows only its children |
| Height | `tall()` | At least 48px in place of 32, for a bar that holds medium controls. `is_tall()` reads it |
| Translucent | `translucent(bool)` | Off by default (`is_translucent()` reads it). On, draws the bar's resolved background (default `neutral_background_1` or any `.bg(...)` set through `Styled`) at 80% opacity over a system backdrop while keeping text, controls and window buttons opaque. In High Contrast the bar stays solid. Turn it on only when the window shows a backdrop |
| Content | `child(…)`, `children(…)` | Any elements, after the title |
| Window buttons | `window_controls(bool)` | `true` (default) draws minimise, maximise and close on Windows and Linux; `false` leaves them to the application's own children. It changes nothing on macOS |
| Close | `on_close_window(handler)` | Handles the bar's close button on Linux. See [Unsaved changes](#unsaved-changes) |

### Unsaved changes

On Linux, use **both** handlers to ask about unsaved changes. Without
`on_close_window`, the bar's X calls `window.remove_window()` directly.
That skips `Window::on_window_should_close`. The system still uses
`on_window_should_close` for requests such as Alt+F4. On Windows and macOS
the system handles the close button too.

Register the system handler once when the window opens. Here both paths
call `can_close`. If it opens a question, it returns `false`. The answer
handler calls `window.remove_window()` only after the user agrees.

```rust
use gpui_fluent_ui::{component::{DialogHandle, TitleBar}, *};

#[derive(Clone)]
struct Document {
    dirty: Entity<bool>,
    confirm: DialogHandle,
}

impl Document {
    fn can_close(&self, window: &mut Window, cx: &mut App) -> bool {
        if !*self.dirty.read(cx) {
            return true;
        }
        self.confirm.open(window, cx);
        false
    }

    fn setup(&self, window: &mut Window, cx: &mut App) {
        let doc = self.clone();
        window.on_window_should_close(cx, move |window, cx| doc.can_close(window, cx));
    }

    fn bar(&self) -> TitleBar {
        let doc = self.clone();
        TitleBar::new().on_close_window(move |_, window, cx| {
            if doc.can_close(window, cx) {
                window.remove_window();
            }
        })
    }
}
```

### Window options

`TitleBar::window_options()` returns the `WindowOptions` to open the window
with, and `TitleBar::title_bar_options()` only the `TitlebarOptions` inside
them, for an application that builds the rest itself. `TitleBar` is `Styled`.

What each platform does with the bar:

| | macOS | Windows | Linux |
| --- | --- | --- | --- |
| Window buttons | The system's traffic lights, at the start; the bar keeps 76px clear for them | Drawn by the bar at the end, 46px wide each | Drawn by the bar, at whichever end the desktop's button layout puts each; a button the compositor cannot honour is left out |
| In a tall bar | The traffic lights move to the middle of the bar's height, 16px from the window's edge, and the bar keeps 84px clear | The buttons are as tall as the bar, their glyphs in its middle; content starts 16px from the edge | As Windows |
| Dragging the bar | Moves the window | Moves the window, through the system's own caption handling, so snap layouts work | Moves the window |
| Double click | What the system setting says a title bar double click does | The system's | Maximises or restores |
| Right click | Not handled by the bar | Not handled by the bar (`Alt+Space` opens the system menu) | The window menu, when the application draws the window's frame |

On Windows, removing the system's own title bar stops Windows' default window
procedure from opening the system menu on a caption right-click, and GPUI
0.3.0's `Window::show_window_menu` is implemented on Linux only; `Alt+Space`
still opens the system menu.

In native full screen on macOS the traffic lights are hidden. Content starts
at the ordinary leading margin (12px, or 16px in a tall bar). Leaving full
screen restores the 76px or 84px clearance, including when the system
shortcut switches modes.

The maximise button shows the restore glyph while the window is maximised.
In Light and Dark, Close shows a white glyph on red while hovered or pressed.
In High Contrast, it shows a black glyph on white while hovered and on cyan
while pressed. In High Contrast the custom minimise, maximise and restore
glyphs also use black while their buttons are cyan. In Light and Dark they
keep their glyph colour on hover.

Under a right-to-left layout direction, the content row (title and children)
flows right-to-left with its logical start padding moved to the right edge.
Platform window caption buttons stay where the platform places them (and on
macOS any reserved left clearance for native traffic lights stays on the
left).

`TitleBar::content_bounds(window)` is the window's area under the bar, at
the height of the bar the window last drew, standard, tall or grown with its
content. Bottom padding for content that extends below the caption is excluded
from this height. An overlay drawer covers the whole window unless it is told otherwise, the bar
included, and on macOS the system's traffic lights are then painted over the
drawer's header. `Drawer::within(TitleBar::content_bounds(window))` keeps it
under the bar.

## Keyboard and accessibility

The bar and the buttons it draws are for the pointer. The buttons are not
tab stops and have no role or name in the accessibility tree: the keyboard
and assistive technology close, minimise and maximise the window through the
system's own window commands. The title is read as text. A control the
application puts in the bar keeps its own role, name and place in the tab
order.

The window is named by the bar's `title`: the system is given the same text,
for the taskbar, the window switcher and a screen reader, and on macOS draws
none of it. A bar that shows the application's name as a child instead, as
Planner's does, leaves the window unnamed unless the window is opened with a
title of its own:

```rust,ignore
let options = WindowOptions {
    titlebar: Some(TitlebarOptions {
        title: Some("Planner".into()),
        ..TitleBar::title_bar_options()
    }),
    ..TitleBar::window_options()
};
```

## Differences from Fluent UI React

Fluent UI React has no title bar: on the web the browser owns the window.
This one follows the Windows 11 caption in its height, its button width and
its red close button, on all three platforms. The two heights are Windows
11's: "The standard title bar has a height of 32px", and "Increase the size
of the title bar to 48px when you include a searchbox", or a person's
picture ([Title bar design](https://learn.microsoft.com/en-us/windows/apps/design/basics/titlebar-design)).
