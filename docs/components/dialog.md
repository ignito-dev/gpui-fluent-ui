# Dialog

A dialog is a floating surface over the window that asks for a decision or
holds a short task, such as a rename, a confirmation or a floating tool panel.
By default it is modal and the rest of the window waits behind a backdrop until
it closes; `non_modal()` (or `with_modal_type(DialogModalType::NonModal)`)
omits the backdrop and focus trap so the rest of the window stays interactive.
For a panel at an edge of the window use a `Drawer`, and for a few controls
that belong to one button a `Popover`.

![The dialog page's trigger and the parts of the dialog it opens](images/dialog.png)

## Usage

The view keeps a `DialogHandle`, which says whether the dialog is open, and
renders the dialog in every frame, open or not. Anything with the handle
opens and closes it: a button's click, an action's handler, Escape, a press
on the backdrop, or the close button of a dialog that is given one.

```rust
use gpui_fluent_ui::{
    component::{Button, Dialog, DialogHandle},
    *,
};

struct Project {
    dialog: DialogHandle,
    deleted: bool,
}

impl Project {
    fn new() -> Self {
        Self {
            dialog: DialogHandle::new(false),
            deleted: false,
        }
    }
}

impl Render for Project {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let open = self.dialog.clone();
        let cancel = self.dialog.clone();
        let close = self.dialog.clone();
        div()
            .child(
                Button::new("delete-project")
                    .label("Delete project…")
                    .on_click(move |_, window, cx| open.open(window, cx)),
            )
            .child(
                Dialog::new("delete", &self.dialog)
                    .title("Delete this project?")
                    .description("Its tasks are deleted with it.")
                    .action(
                        Button::new("cancel")
                            .label("Cancel")
                            .on_click(move |_, window, cx| cancel.close(window, cx)),
                    )
                    .action(Button::new("confirm-delete").primary().label("Delete").on_click(
                        cx.listener(move |this, _: &ClickEvent, window, cx| {
                            this.deleted = true;
                            close.close(window, cx);
                            cx.notify();
                        }),
                    )),
            )
    }
}
```

## Variants

| What | Builder | Values |
| --- | --- | --- |
| Title | `title(impl Into<SharedString>)` | The heading, which is also the dialog's accessible name unless `accessibility_label` gives another |
| Accessible name | `accessibility_label(impl Into<SharedString>)` | Names the dialog for assistive technology in place of its title. A dialog without a `title` needs this so screen readers can announce it |
| Description | `description(impl Into<SharedString>)` | One line of text under the title. For anything longer, or a form, add children: `Dialog` is a `ParentElement` |
| Modality | `with_modal_type(DialogModalType)`, or `non_modal()` | `Modal` (default): a backdrop covers the window, focus is trapped inside, and Escape or a press on the backdrop closes the dialog. `NonModal`: no backdrop and no focus trap, the rest of the window stays interactive, clicking outside leaves the dialog open, and Escape closes it while focus is inside |
| Close button | `closable(bool)` | Defaults to `false` for a modal dialog and `true` for a non-modal one, matching Fluent UI React's `DialogTitle`: a modal is answered with its actions and dismissed by Escape or a press on the backdrop, while a non-modal dialog has no backdrop and relies on a close button. A closable non-modal dialog always shows its close button, with or without a title. Passing `closable(true)` or `closable(false)` overrides the default for either kind. The button is 32px, or 24px with a 12px cross in a [compact dialog](#density) |
| Density | `with_density(FluentSize)` | The room around and between the parts: Fluent's 24px (`Medium`, default, and `Large`) or 16px (`Small`). Follows `change_control_size` when unset. See [Density](#density) |
| Width | `with_max_width(Pixels)` | Replaces Fluent's 600px maximum. The surface narrows with a narrow window |
| Actions | `action(impl IntoElement)` | A button in the action row, which is at the end of the dialog and keeps the order given. Fluent puts the secondary action first and the primary one last |
| Initial focus | `initial_focus(&FocusHandle)` | Focus the control that tracks this handle when the dialog opens. If it is absent or outside the dialog, the usual first tab stop wins |
| Default action | `default_action(Button)` | Places `Button` in the trailing action row and runs its `on_click` handler (with a keyboard `ClickEvent` carrying the button's painted bounds) on plain Enter unless the focused control uses Enter itself; an `Input` whose own Enter handling should win sets `default_action_on_enter(false)`. See below for the full rule |
| Start actions | `start_action(impl IntoElement)` | A button at the start of the action row, apart from the others, for an action that is not an answer to the dialog, such as "More options". The start group comes first in the tab order. Fluent's `DialogActions position="start"` |
| Letters without Alt | `access_keys_without_alt(bool)` | Off by default. When on, a plain letter (when the character typed is the letter itself, ignoring case, so Shift works and AltGr does not) presses the control with that access key without Alt, as in a Windows message box. Intended for dialogs without a text field; yields to Fluent text fields, editors, IME composition, held keys and focused lists, trees, pickers or menus with type-ahead. Does nothing on macOS |
| Open change | `on_open_change(impl Fn(&bool, &mut Window, &mut App) + 'static)` | Called when the dialog opens and when it closes, with whether it is now open, whatever the cause. Dropping / unmounting the dialog detaches the listener |

The handle holds the state, so `on_open_change` reports a change that has
happened, not one being asked for, unlike a popover's. It is where a view
clears a form when its dialog is dismissed. `modal_type()`, `is_closable()`,
`density()` (`None` when it follows the application) and
`has_default_action()` read back their settings, and `Dialog` is `Styled`. The
handle is Base's, exported beside the dialog: `DialogHandle::new(false)` is a
closed dialog, and `open` and `close` change it.

When the surface would be taller than the window, only the description and
children scroll. The title, close button and actions stay in place. Shorter
content keeps its natural height.

At 1× scale, the minimum client height for long content is twice the
24px padding and 1px border, plus the title and action row heights, 8px
per gap between rows and 32px for content less two 2px negative margins
(158px with two 32px rows, and 126px for a compact dialog with two 24px rows
and 16px of padding). Below that height the surface stays clamped
and its bottom padding is the first to be cut; the actions themselves pass
the window edge only below their own bottom edge (133px in that example)
and stay reachable by keyboard.

On release of Tab, Shift+Tab or a control's access key, the body scrolls
vertically to show the direct child that contains focus. For a group taller
than the viewport, wrap each row in `layout::KeptInView` so the body can show
the focused row. A nested scroll area needs its own
[`layout::reveal_tab_focus`](../layout.md#keyboard).

For programmatic focus in a long form, give the form its own bounded scroll
area that fits the available space, with each row a direct child of a
`.overflow_y_scroll().track_scroll(&scroll)` container. Keep the
`ScrollHandle` in the view. Register `cx.on_focus` for each control once
and keep the returned `Subscription` (or `detach` it). A subscription made
afresh every frame is dropped before the focus change it should hear. In
the listener call `scroll.scroll_to_item(row_index)` and
`window.refresh()`.

With `test-support`, find an open dialog by the id passed to `Dialog::new`.
Test lookups share the window's id space, so a child must not reuse that id.
For example, `window.within("delete").find(dialog::part::CLOSE)` finds its
close button when one is shown.

### Density

| | Medium and Large | Small | Small, in an application whose size is small |
| --- | --- | --- | --- |
| Around the content | 24px | 16px | 16px |
| Between the description and the children | 12px | 8px | 8px |
| Title | `Subtitle1`, 20px | `Subtitle1`, 20px | `Subtitle2`, 16px |
| Close button | 32px | 32px | 24px, with a 12px cross |

A dialog without a density has the one `change_control_size` has set, so every
dialog of a compact application is in the last column.
`with_density(FluentSize::Medium)` gives one of them Fluent's sizes. The
description is `Body1` and the gap between the title, the content and the
actions 8px at every density. The controls and the actions in the dialog
follow the application's size, not the dialog's.

### Default action on Enter

`default_action(Button)` does not change the button's appearance (normally
`.primary()`), leaves closing the dialog to its handler, and does nothing
while the button is disabled, `disabled_focusable`, or loading. Calling
`default_action` more than once replaces the default while keeping earlier
buttons in the row as plain actions. The dialog handles plain, unmodified
Enter in the bubble phase.

**When Enter runs the default action**

- The dialog surface itself.
- An enabled single-line `Input` outside IME composition with
  `default_action_on_enter(true)` (the default). Its `on_enter` runs first,
  synchronously, and sees the field's value at the press; then the default
  action runs unless `on_enter` closed the dialog. Subscribers to the state
  also receive `InputEvent::PressEnter`.
- An enabled `Slider`, `ColorArea`, `ColorSlider`, `AlphaSlider`, or `Splitter`.
- A checked `Radio` or `Rating` star, or either without a change handler.
- A `Link` with neither a destination nor a click handler, a dismissible
  `Tag` or `InteractionTag` dismiss button without `on_dismiss`, or the current
  `BreadcrumbItem`.
- A `Checkbox` or `Switch` without `on_change`, a tab whose `TabList` has no
  `on_select`, or an item whose `Accordion` has no `on_open_items_change`.

**When Enter stays with the focused control**

- Buttons, even without a click handler. Breadcrumb ancestors keep Enter
  even without `on_select` because activation remembers the item for keyboard
  navigation.
- Controls that act on Enter, including links with a destination or click
  handler, checkboxes and switches with `on_change`, unchecked radios and stars with a
  change handler, active tabs and accordions, pickers, dropdowns, selects,
  menus, calendars, and swatches.
- `SearchBox`, `SpinButton`, `Textarea`, `Editor`, `DatePicker`, `FindBar`,
  `CommandPalette`, and raw Base text inputs.
- Disabled and `disabled_focusable` controls always suppress the default action.
- Controls inside a nested `Popover` (Fluent or Base), `TeachingPopover`,
  `Drawer`, `DatePicker` popup, `Table`, `DataGrid`, `List`, `Tree`, or
  `Dialog` keep Enter within that surface. Inside other raw GPUI Kit popups
  (such as `Popup` or `HoverCard`), opt the field out with
  `Input::default_action_on_enter(false)`.
- Application-defined focusable elements, including a focused plain `div`.
  Handle Enter there and call the same handler as the default button.

To opt out, set `Input::default_action_on_enter(false)` or call
`cx.stop_propagation()` in an `on_key_down` listener between the control and
the dialog. In a window with the Fluent root, after a dialog's default action
runs on Enter, held repeats and the release of that key press do nothing until
a fresh press (a control that acts on a bound action, such as a `Select` or
`Dropdown` that regains focus, can still respond to a held Enter because GPUI
dispatches bound actions before raw key capture). In a window without the
Fluent root, swallowing held repeats and the release is not guaranteed. Mount a
`Dialog` outside popup content (for example at page level) and open it from the
popup through its `DialogHandle`: a dialog mounted inside a `Popover`'s content
cannot receive raw Enter because Base's `Popover` consumes `Confirm` before raw
key dispatch.

`on_open_change` runs synchronously inside the call that opens or closes the
dialog (`DialogHandle::open`, `DialogHandle::close`, backdrop click, close
button, or Escape). If a view calls `open` or `close` while it is itself being
updated (for instance inside `cx.listener`), updating that same entity directly
from `on_open_change` panics on re-entrancy. Defer entity updates with
`window.defer`:

```rust
use gpui_fluent_ui::{
    component::{Button, Dialog, DialogHandle},
    *,
};

struct RenameDialog {
    dialog: DialogHandle,
    draft: SharedString,
}

impl Render for RenameDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity().downgrade();
        Dialog::new("rename", &self.dialog)
            .title("Rename")
            .on_open_change(move |open, window, cx| {
                if !open {
                    let view = view.clone();
                    window.defer(cx, move |_, cx| {
                        let _ = view.update(cx, |this, cx| {
                            this.draft = SharedString::default();
                            cx.notify();
                        });
                    });
                }
            })
            .action(Button::new("close").label("Close").on_click(cx.listener(
                |this, _: &ClickEvent, window, cx| {
                    this.dialog.close(window, cx);
                },
            )))
    }
}
```

## Your own modal backdrop

If you build a modal with `base::Dialog`, wrap its full-window backdrop in
`modal_backdrop` (the `dialog` feature). The window buttons, drag regions
and resize edges stay usable. Use it only for a modal backdrop that covers
the title bar. Fluent's `Dialog` already handles this.

```rust
use gpui_fluent_ui::{base, component::modal_backdrop, *};

fn review(cx: &mut App, handle: &base::DialogHandle) -> base::Dialog {
    let shade = div().size_full().bg(rgba(0x00000066)).occlude();
    base::Dialog::new(cx)
        .handle(handle.clone())
        .backdrop(modal_backdrop(shade))
        .popup(base::DialogPopup::new().child("Review changes"))
}
```

The helper does not trap focus, block popups, handle Escape or decide when
to close. Your app and Base still own those choices. Give stacked Base
dialogs distinct layers. The helper follows the painted backdrop, including
in a cached view. Showing or hiding it can take one extra frame to update
the [title bar](title_bar.md). There is no cleanup call.

## Keyboard and accessibility

The dialog is `Role::Dialog`, named by `accessibility_label` or its title (a
titleless dialog needs `accessibility_label`), and marked modal only when
`modal_type()` is `DialogModalType::Modal`. A close button, where there is one,
uses the [application translation](../localization.md) of "Close".
Use `close_label("Cerrar")` to override it for this dialog. This leaves its visibility unchanged.
Open dialogs stack in open order regardless of render order:
the most recently opened dialog is on top, and an open modal blocks pointer
presses, hover, cursor changes, wheel scrolling, keyboard focus, and hover or
focus `Tooltip` bubbles belonging to layers behind its scrim (the page, any
drawer opened before it, and any dialog opened before it—dismissing any active
blocked hover or focus tooltip and keeping it from following its anchor above
the scrim on resize or layout shifts; a tooltip held open with `.visible(true)`
stays painted below the scrim, dimmed with the page). Under an open modal,
window chrome—the `TitleBar`'s own free space (padding, gaps, and areas no
direct child covers), its `.title(...)` text, explicit drag strips owned by
library controls such as `DocumentTabs`, caption controls, and window resize
edges—continues to work in one press, while every direct child placed in
`TitleBar` (whether or not it holds a control, including spacer or text
children) is treated as app content over its whole bounds and stays blocked.
The scrim covers the whole window. On the first frame it can take a press
on the chrome before the bar draws the chrome over it. Close a visible
dialog before hiding or removing its view. Otherwise a press on a drawer
can reach a control behind it for one frame. The chrome works under a modal
dialog drawn inside another overlay (another dialog's content, a `Drawer`, a
`Popover`) as well: see [TitleBar](title_bar.md) for this and the limits of what
stays in reach. One limit is on the scrim itself: content the
application draws through two or more nested GPUI `deferred` wrappers, other
than one of this library's own popups, can receive pointer input under a modal
dialog until
[zed-industries/gpui#410](https://github.com/zed-industries/gpui/issues/410)
is fixed, because GPUI 0.3.0 puts its hitboxes above the scrim's. Content
drawn directly or through one `deferred` wrapper is inert. Opening a
modal dialog dismisses any open light-dismiss popup (`Menu`, `MenuBar`,
`ContextMenu`, `Dropdown`, `Select`, `Combobox`, `DatePicker`, `TagPicker`,
`FontPicker` and `CommandPalette`) in a layer below it (controlled popups
receive one close request). An overlay `Drawer` opened from
inside an open modal dialog paints above that dialog, closes on Escape without
closing the dialog, and returns focus into the dialog. Only the topmost modal
and dialogs opened after it can hold focus;
a non-modal dialog opened above a modal traps Tab until that modal closes, then
returns to not trapping. Escape closes the dialog that holds focus — with a
non-modal dialog above a modal, Escape with focus in the modal closes the modal
and leaves the non-modal open as an ordinary non-modal dialog (close it from
`on_open_change` if it should not outlive the modal). While no modal is below
it, a non-modal dialog leaves controls outside its surface clickable and
focusable.

A `Popover`, `TeachingPopover` or `InfoLabel` surface that is open in a layer
below a modal dialog is closed while the dialog is open, unless the dialog is
drawn in that surface's own content. A controlled surface (`open(true)`)
returns when the dialog closes; an uncontrolled one that was open stays
closed. A surface that holds the dialog stays open: it is drawn above the
dialog's scrim, so it is not dimmed with the page, but the scrim takes the
presses on it. This holds for a dialog in a cached view as well. Of two such
surfaces that each hold an open modal, the one holding the dialog that opened
last stays and the other is closed with its dialog until that one closes.

A popup that was open before a modal dialog can stay live until the frame
after the dialog is first drawn. On that one frame a `Popover`,
`TeachingPopover` or `InfoLabel` surface can still take a press or the wheel.
A Base popover pinned open before a modal opens can still appear above its backdrop and receive
clicks for as long as it is open. Close such popovers when opening a modal.

On its first draw, a dialog takes keyboard focus on its surface during
prepaint. This also applies to a dialog that starts open. After the draw,
as long as the dialog is still the topmost open dialog and no control
inside it has already taken focus from the surface, it moves focus to the
preferred control or the first tab stop. With neither, focus stays on the
surface. Closing the dialog cancels that transfer, even if the same dialog
reopens before it runs. The opening frame's focus path and accessibility
tree can still report the opener. The next draw reflects the new focus.
To start on Cancel, keep a `FocusHandle` in the view and pass it to both
`Dialog::initial_focus` and the Cancel button's `track_focus`. The handle
must be rendered inside the dialog. `default_action` does not choose
initial focus or change the tab order.

An open dialog under a hidden (display-none) ancestor waits until it is
drawn to take focus. `.invisible()` still participates in focus handling.

A change of focus draws the window again, so keep an open dialog at one
place in the element tree. Under an element that gets a new id on every
render, it is a new dialog each time, takes focus each time, and the
window does not stop drawing.

When a dialog closes with focus inside, the previous control gets focus
back if it is still rendered as focusable on the post-close frame and
allowed by any remaining modal scope. If it has disappeared, is hidden, or
became disabled during close, it never receives focus and the top remaining
dialog takes focus as on opening (skipping an `initial_focus` handle that
is no longer rendered as focusable). If no dialog remains, the first
available tab stop in the innermost focus trap that held the opener takes
focus, or the trap itself if it has no tab stops. If there was no trap or
it has disappeared, the first available tab stop in the window takes focus.
Focus clears if there is no such stop or if nothing had focus when the last
dialog opened.

The dialog chooses what gets focus back using the last completed frame,
and gives it focus only once the next frame has finished drawing. If that
update removes the control from the focus tree, it receives no
`on_focus_in` event, and the dialog falls back as above using the new
frame. The first accessibility update can report the window root before
the next draw reports the restored control. An enabled opener can still
receive focus even if it switches to `tab_stop(false)`.

Until that frame has drawn, focus can stay on the closing control.
A dialog or drawer opened in the same update inherits the return target,
including when opened inside `on_open_change(false)`. If it draws and
takes focus, it returns focus to the original opener when it closes.
A hidden replacement or a drawer with `takes_focus(false)` leaves the
original return in place. A dialog closed and reopened in one update takes
focus in its new content. Closing two stacked dialogs together returns
focus to the opener of the first.

A close handler can focus another control. That choice wins if the next
frame draws it and the remaining modal scope allows it. Otherwise the
same fallback order applies. Closing a non-modal dialog while focus is
elsewhere leaves that control's own focus handling in charge. For example,
a list whose focused row scrolls out of view takes focus on the list.

Restoration runs once. If only the focused child disappears later, an
unhandled Tab, Shift+Tab or Escape recovers focus within the active modal
scope, or at the first available window tab stop.

For a custom opener, call `track_focus` only when
`!disabled || handle.is_focused(window)` if it should lose focus eligibility
when disabled. GPUI determines eligibility from the rendered focus handles.
Marking a control with `a11y_disabled(true)` alone leaves a tracked handle
eligible. Controls designed to remain focusable, such as a Button with
`disabled_focusable(true)`, can still receive focus. If a handler explicitly
focuses a control and then disables it, the focused control can remain
tracked. Without a separate eligibility signal, the dialog cannot detect
that change. Move focus to an enabled control instead.

Tab order starts with the close button if present, then the content and
finally the actions. Put the safest action first.

| Key | Does |
| --- | --- |
| Tab, Shift+Tab | In a modal dialog, move through its controls and stay inside it. In a non-modal dialog, move on out to the rest of the window unless an open modal sits underneath it |
| Escape | Closes the dialog that holds focus. From the window outside a non-modal dialog it does nothing |
| Enter, Space | Activate the control that has focus. Plain, unmodified Enter runs the `default_action` button's `on_click` handler (when the button is neither disabled nor loading) from the yielding controls listed under [Default action on Enter](#default-action-on-enter) |

The [access keys](README.md#when-the-letters-show) in it are underlined from the
start when the keyboard opened it, and otherwise once Alt is pressed. A dialog
with `access_keys_without_alt(true)` keeps the same underline rule; pass it
only on dialogs without a text field, such as a confirmation prompt.

Under `LayoutDirection::Rtl`, the title sits on the right with the close
button on the left (including on a titleless closable non-modal dialog), the
vertical scrollbar moves to the left edge, `start_action` groups sit on the
right, trailing `action` groups align to the left edge, and button reading
order within each group runs right to left.

## Differences from Fluent UI React

The open state is a `DialogHandle` the view keeps, where Fluent has `open`
and `defaultOpen` on the dialog. `DialogTrigger` is not built: the trigger
is any button that calls `open` on the handle. The modal types are `Modal` and
`NonModal`. Escape and a press on the modal backdrop dismiss it. Fluent's
`DialogTitle` takes any element as its `action`; `closable(bool)` is the one
action here: the subtle button with the dismiss glyph that Fluent's non-modal
dialog renders by default and its "Title custom action" story passes to a
modal.
Each group of actions is as wide as its buttons, as with Fluent's `fluid`
actions: there is no separate builder for them. Below a 480px window
Fluent stacks the actions in a column; that layout is not built.
A paragraph in the dialog can wrap one word sooner than in the browser,
because GPUI counts the space at the end of a line toward the line's width.
