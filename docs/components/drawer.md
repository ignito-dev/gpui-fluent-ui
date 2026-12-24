# Drawer

A drawer is a panel at one edge of the window or of a layout: settings for
the page, the details of a selected item, navigation. An overlay drawer
floats over the page, with or without a backdrop; an inline drawer takes room
in the page's layout and pushes its neighbours aside. For a decision the
window waits on use a `Dialog`, and for a few controls by one button a
`Popover`.

![The drawer page's triggers: modal, non-modal and alert drawers at each edge and size](images/drawer.png)

## Usage

The view says whether the drawer is shown with `open`, and renders the
drawer in every frame, open or not. The drawer asks to close through
`on_open_change` (its close button, Escape, a press on a modal drawer's
backdrop) and does not close itself; the view renders it with the new value.

```rust
use gpui_fluent_ui::{
    component::{Button, Drawer, DrawerPlacement, Text},
    *,
};

struct Report {
    settings_open: bool,
}

impl Render for Report {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .child(Button::new("settings").label("Settings").on_click(cx.listener(
                |this, _: &ClickEvent, _, cx| {
                    this.settings_open = true;
                    cx.notify();
                },
            )))
            .child(
                Drawer::new("report-settings")
                    .open(self.settings_open)
                    .with_placement(DrawerPlacement::End)
                    .title("Report settings")
                    .closable(true)
                    .child(Text::new("Choose which changes to include."))
                    .action(Button::new("save").primary().label("Save"))
                    .on_open_change(cx.listener(|this, open: &bool, _, cx| {
                        this.settings_open = *open;
                        cx.notify();
                    })),
            )
    }
}
```

A drawer never given `open` keeps the value itself, from `default_open`: it
closes when it asks to and still reports that. Nothing opens it again, since
a drawer has no trigger of its own, so that is for a panel that starts open
and can be put away.

## Variants

| What | Builder | Values |
| --- | --- | --- |
| Type | `with_type(DrawerType)`, or `overlay()`, `inline()` | `Overlay` (default): over the page, at an edge of the window. `Inline`: a flex item in the page's layout. Put it in a row beside the content for the start and end edges, and under it in a column for the bottom one |
| Modality | `with_modal_type(DrawerModalType)` | For an overlay drawer. `Modal` (default): a backdrop covers the page, focus stays inside, and a press on the backdrop or Escape asks to close. `NonModal`: no backdrop, and the page stays in use beside the drawer. `Alert`: modal, but a press on the backdrop does nothing |
| Edge | `with_placement(DrawerPlacement)` | `Start` (default, the left), `End` (the right), `Bottom`. A side drawer is as tall as the window; a bottom one as wide, and its size is its height |
| Size | `with_drawer_size(DrawerSize)`, or `small()`, `medium()`, `large()` (`Sizable`) | `Small` (default): 320px. `Medium`: 592px. `Large`: 940px. `Full`, through `with_drawer_size` only: all of the window, or of the layout an inline drawer is in. This sets the drawer's extent and does not follow `change_control_size` |
| Density | `with_density(FluentSize)` | Padding around the header, body and footer: 24px (`Medium`, default, and `Large`) or 16px (`Small`). Follows `change_control_size` automatically when unset. A drawer at `Small` density in an application whose size is small has a 16px title (`Subtitle2`) and a 24px close button with a 12px cross; any other has a 20px title and a 32px button |
| Flush | `flush(bool)` | Off by default. On, removes the body's padding so children meet the drawer's edges: for content that keeps its own padding or a compact bottom sheet |
| Separator | `separator(bool)`, `separator_stroke(bool)` | For an inline drawer: a line along the edge it shares with the page. It is Fluent's `colorNeutralBackground3` unless `separator_stroke(true)` draws it in `colorNeutralStroke2`, which shows in high contrast too |
| Open, controlled | `open(bool)` | Whether the drawer is shown |
| Open, uncontrolled | `default_open(bool)` | Whether a drawer never given `open` starts shown |
| Title | `title(impl Into<SharedString>)` | The heading, which is also the drawer's name |
| Navigation | `navigation(impl IntoElement)` | A row above the title, as wide as the header, which lays out what it is given as a block. Fluent's examples give it a Back button at its start and a `Toolbar` at its end, the toolbar's last button closing the drawer, and give the title no action: `div().flex().justify_between().child(back).child(toolbar)` |
| Title action | `title_action(impl IntoElement)` | At the end of the title row, in place of the close button, wherever that would be |
| Close button | `closable(bool)` | Off by default. On, the title row ends in a close button that asks to close. In a drawer with a navigation row the button is at the end of that row instead, in the box a toolbar gives its buttons, and the title has its row to itself, as in Fluent's examples: the navigation is then the first item of a row and the row is 40px tall. Its glyph is Fluent's 24px dismiss drawing in a 20px slot (`IconName::Dismiss24`), which is what Fluent's own Drawer examples pass (or a 24px button with a 12px cross at `Small` density in a compact application); give a button of your own in the header the same kind (`IconName::ArrowLeft24` for Back) so the two match |
| Actions | `action(impl IntoElement)` | A button in the footer, laid out from the leading edge in the order given. Fluent puts the primary action first |
| Region | `within(Bounds<Pixels>)` | Lays an overlay drawer, and its backdrop, over part of the window: the area under a title bar (`TitleBar::content_bounds(window)`), or one pane. Without it the drawer covers the whole window, the title bar included |
| Name | `accessibility_label(impl Into<SharedString>)` | Names the drawer in place of its title |
| Open change | `on_open_change(impl Fn(&bool, &mut Window, &mut App) + 'static)` | Called with `false` when the drawer would like to close |
| Focus state | `with_state(&Entity<DrawerState>)` | See below |

The body is the drawer's children (`Drawer` is a `ParentElement`). It
scrolls, with a scrollbar over its end edge, when it holds more than fits.
`Drawer` is `Styled`, and the style reaches the surface. The readers
`drawer_type()`, `modal_type()`, `placement()`, `drawer_size()`, `density()`,
`is_flush()`, `has_separator()`, `has_separator_stroke()`, `is_open()` and
`is_closable()` give back what the builders set. `density()` returns
`Option<FluentSize>`, with `None` when the drawer follows the application
setting. `DrawerSize::extent()` is a size's length, or `None` for `Full`.
An overlay drawer slides in from its edge and appears immediately under
reduced motion.

### Filling the drawer

The body is a scrolling block. Give its child the body's inner height with
`size_full()`, then use a flex column to split that space between a fixed
toolbar and a scrolling list. With `flex_1().min_h_0()`, the list takes the
remaining height. The layout accounts for padding and borders automatically
with either `flush(false)` or `flush(true)`.

The example uses `DrawerSize::Full`, which fills the window by default.
For a 160px sheet, add `.within(region)` to the drawer and pass the bounds
of the bottom 160px of the content area.

```rust
use gpui_fluent_ui::{
    base::v_flex,
    component::{Drawer, DrawerModalType, DrawerPlacement, DrawerSize, Text},
    *,
};

fn bottom_sheet(open: bool) -> impl IntoElement {
    Drawer::new("search-results")
        .with_placement(DrawerPlacement::Bottom)
        .with_drawer_size(DrawerSize::Full)
        .with_modal_type(DrawerModalType::NonModal)
        .flush(true)
        .open(open)
        .child(
            v_flex()
                .size_full()
                .child(div().flex_none().h(px(32.)).child(Text::new("Matches")))
                .child(div().id("matches").flex_1().min_h_0().overflow_y_scroll()),
        )
}
```

### Focus management

An overlay drawer takes focus when it first draws and moves to its first
control once the frame is complete. A drawer under a hidden ancestor
waits until it is drawn. An inline drawer manages focus only when given a
`DrawerState`. Keep that state in the view with `cx.new(DrawerState::new)`
to remember the opener across changes to the layout. `DrawerState::focus`
also waits for the drawer to draw before moving focus into it.

When a drawer closes with focus inside, it follows the
[Dialog focus rules](dialog.md#keyboard-and-accessibility). If the opener
is hidden, disabled or removed, even before the drawer closes, the drawer
tries a remaining open dialog, then the opener's focus trap, then the first
reachable window tab stop. Focus clears if no stop is available. If nothing
had focus before opening, only a remaining dialog can take focus.

Focus returns after the next draw. A dialog or drawer opened by the close
handler can take focus and later return it to the original opener. A
hidden replacement leaves that return in place. An explicit focus choice
wins if it is drawn and allowed by the remaining modal scope. Closing a
non-modal drawer with focus elsewhere leaves that control in charge.

Hiding or omitting a focused drawer without rendering `open(false)` can
still return focus to a surviving opener. If just the focused child
disappears, an unhandled Tab, Shift+Tab or Escape recovers focus inside
the active modal scope or at the first window tab stop. A modal drawer
without controls takes focus on the sheet itself.

An enabled opener can receive focus with `tab_stop(false)`. For a custom
opener that should be skipped while disabled, call `track_focus` only when
`!disabled || handle.is_focused(window)`. Marking it with
`a11y_disabled(true)` alone leaves a tracked handle eligible. If a handler
explicitly focuses a control and then disables it, that control can remain
tracked. Without a separate eligibility signal, the drawer cannot detect
that change. Move focus to an enabled control instead.

## Keyboard and accessibility

An overlay drawer is `Role::Dialog`, or `Role::AlertDialog` for an alert
drawer, named by its title or its `accessibility_label`. An inline drawer
with a name is a `Role::Group` with that name. The close button is named
"Close".

| Key | Does |
| --- | --- |
| Tab | In a modal or alert drawer, stays inside it. In a non-modal drawer, goes on out to the page |
| Escape | With focus in an overlay drawer, or in an inline drawer given a `DrawerState`, asks to close. From the page behind a non-modal drawer it does nothing |
| Enter, Space | Activate the close button and the actions |

On release of Tab, Shift+Tab or a control's access key, the drawer body scrolls
vertically to reveal the direct child that contains focus. For a group taller
than the viewport, wrap each row in `layout::KeptInView` so the body can show
the focused row. A nested scroll region can opt in with
[`layout::reveal_tab_focus`](../layout.md#keyboard).

The [access keys](README.md#when-the-letters-show) in an overlay drawer are
underlined from the start when the keyboard opened it, and otherwise once Alt is
pressed.

A drawer that closes or reports a close request on Escape stops the key.
If the caller keeps the drawer open, the next press reports once again.

A modal or alert drawer held open with `open(true)` and no `on_open_change`
passes Escape to the page or to an enclosing Popover. Inside a Dialog or
another overlay Drawer it stops the key so the outer panel stays open.
A non-modal overlay or an inline drawer with a `DrawerState` always stops
Escape from inside, even when the caller ignores it. An inline drawer
without a state leaves Escape to its surroundings.

A modal or alert drawer keeps the pointer from what is behind it. An overlay
drawer opened from inside an open modal dialog paints above that dialog,
closes on Escape without closing the dialog, and returns focus into the
dialog; one opened before the modal stays behind the modal's scrim. Focus the
user has moved to the page is not taken back when a drawer closes.

Under `LayoutDirection::Rtl`, `DrawerPlacement::Start` anchors and slides in
from the right edge (and `End` from the left edge), inline separator borders
swap sides, the header title sits on the right with its close button on the
left, the vertical scrollbar moves to the left edge, and footer actions run
right to left.

## Differences from Fluent UI React

Fluent's `OverlayDrawer` and `InlineDrawer` are one `Drawer`, told apart by
`with_type`. `position` is `with_placement`, `size` is `with_drawer_size`,
`modalType` is `with_modal_type` and `mountNode` is `within`. The header,
body and footer are builders on the drawer, not separate components. In High
Contrast, a bottom overlay drawer draws a 1px top border in
`colorTransparentStroke` so the panel separates from the black page where its
shadow is invisible; Light and Dark keep no border.
