# Toast

A toast is a short message about something that has just happened, shown
over a corner of the window, that goes away by itself. Use it to confirm an
action or report a background result the user need not act on now. For a
condition that stays while the user works in a region, use a `MessageBar`;
for a decision, a `Dialog`.

![Default toasts: a title alone; with a body, subtitle and Dismiss link; with footer links too; with the Dismiss link alone; and with a progress bar in the body](images/toast.png)

## Usage

The window keeps one `ToasterState`, which holds the toasts showing and
those waiting for room, and renders it with a `Toaster`. A toast is dispatched
to the state; once a toaster is rendered in a window, `dispatch_toast` reaches
it from anywhere that has the window.

```rust
use gpui_fluent_ui::{
    component::{Button, Toast, ToastIntent, Toaster, ToasterState, dispatch_toast},
    *,
};

struct Workspace {
    toasts: Entity<ToasterState>,
}

impl Workspace {
    fn new(cx: &mut Context<Self>) -> Self {
        Self {
            toasts: cx.new(ToasterState::new),
        }
    }
}

impl Render for Workspace {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .relative()
            .size_full()
            .child(
                Button::new("save").label("Save").on_click(|_, window, cx| {
                    dispatch_toast(
                        Toast::new("Report saved")
                            .with_intent(ToastIntent::Success)
                            .body("Everyone on the project can see it.")
                            .dismissible(true),
                        window,
                        cx,
                    );
                }),
            )
            // Last in the box, so it is drawn over the rest.
            .child(Toaster::new(&self.toasts))
    }
}
```

Make the `Toaster` the last child of the window's root view, so it is drawn
over the page. It fills its parent without taking room from the other
children, so it needs no box of its own, and no size or position. A column or
a row works as the parent. In a small box the toasts are placed by that box's
edges, not the window's. To show toasts over one region only, make the
`Toaster` the last child of that region.

Only the toasts take the pointer. The space around them, including the rest of
the line a toast is on, stays with what is under it. What a toast covers is not
hovered, clicked or scrolled while the toast can be seen.

A view that holds the state can dispatch to it directly:
`self.toasts.update(cx, |toasts, cx| toasts.dispatch(toast, cx))`. A toast
also renders on its own, where it is put, as a 292px surface.

## Variants

On `Toast::new(title)`:

| What | Builder | Values |
| --- | --- | --- |
| Intent | `with_intent(ToastIntent)` | `Info`, `Success`, `Warning`, `Error`: the glyph before the title, and how urgently it is announced. A toast rendered on its own with no intent has no glyph; one dispatched to a toaster with no intent is an info toast, as in Fluent |
| Colours | `with_appearance(ToastAppearance)`, or `inverted()` | `Default`: the page's own surface. `Inverted`: the opposite of the page |
| Media | `media(impl Fn(&mut Window, &mut App) -> impl IntoElement + 'static)` | Fluent's title `media`: what comes before the title instead of the intent's glyph, such as a tiny `Spinner` or a 16px `Avatar`. The title, body and footer start after it, however wide it is |
| Body | `body(impl Into<SharedString>)`, `subtitle(impl Into<SharedString>)` | The message under the title, and a smaller line under it |
| Body elements | `body_child(impl Fn(&mut Window, &mut App) -> impl IntoElement + 'static)` | An element in the body, under its text, such as a `ProgressBar`. Each call adds one |
| Links | `link(label, impl Fn(&ClickEvent, &mut Window, &mut App) + 'static)` | A link in the footer. Links that do not fit side by side go under one another |
| Dismiss | `dismissible(bool)`, `on_dismiss(impl Fn(&ClickEvent, &mut Window, &mut App) + 'static)` | A link at the end of the title, Fluent's title action, which in a toaster dismisses the toast; `on_dismiss` shows it and runs the handler too |
| Dismiss text | `dismiss_text(impl Into<SharedString>)` | The link uses the [application translation](../localization.md) of "Dismiss" unless set. A toast about something that can be taken back says "Undo", with `on_dismiss` taking it back |
| Dismiss disabled | `dismiss_disabled(bool)` | Shows the dismiss link without letting it be activated |
| Dismiss name | `dismiss_label(impl Into<SharedString>)` | The link's name for assistive technology, where its text does not say enough: "Dismiss message". Its text unless set |
| Id | `with_id(impl Into<ToastId>)` | What dismisses or updates the toast. A toaster ignores a toast dispatched with the id of one it is showing or holding. Without one, the toaster gives it one. Give a toast you draw yourself an id when others beside it can come or go, or a screen reader may hear it again |
| Time | `timeout(Duration)`, `persistent()` | How long the toast stays once it has entered; the toaster's own unless set. `persistent()` keeps it until it is dismissed |
| Placement | `with_placement(ToastPlacement)` | The toaster's own unless set |
| Politeness | `with_politeness(ToastPoliteness)` | `Polite` or `Assertive`. Without one, an info toast or one with no intent is polite and the rest assertive |
| Priority | `priority(i32)` | Which waiting toast a full toaster shows first: the highest, then the earliest dispatched |

`ToastPlacement` is `TopStart`, `Top`, `TopEnd`, `BottomStart`, `Bottom` or
`BottomEnd`; `ToastPlacement::ALL` lists them. The readers `id()`, `title()`,
`body_text()`, `intent()`, `has_media()`, `appearance()`, `is_dismissible()`,
`placement()` and `politeness()` give back what the builders set. `Toast` is
`Styled`.

A toast is cloned into its toaster and drawn there again each frame, so
`media` and `body_child` take a function that builds the element, not the
element: it runs each time the toast is drawn, and what it makes can follow
the application's state. A toast about work under way shows a spinner, and
its progress in the body; `update` replaces it when the work is done:

```rust
use gpui_fluent_ui::{
    component::{ProgressBar, Spinner, SpinnerSize, Toast, ToastIntent},
    *,
};

fn uploading(done: usize, of: usize) -> Toast {
    Toast::new("Uploading report")
        .with_intent(ToastIntent::Info)
        .media(|_, _| {
            Spinner::new("uploading")
                .with_spinner_size(SpinnerSize::Tiny)
                .accessibility_label("Uploading")
        })
        .body(format!("{done} of {of} files."))
        .body_child(move |_, _| {
            ProgressBar::new("upload")
                .value(done as f32)
                .max(of as f32)
                .accessibility_label("Upload progress")
        })
        .dismissible(true)
        .persistent()
}
```

On `ToasterState`, made with `cx.new(ToasterState::new)`:

| What | Does |
| --- | --- |
| `with_placement(ToastPlacement)` | Where toasts that name no placement appear: `BottomEnd` unless set |
| `with_timeout(Option<Duration>)` | How long toasts that name no timeout stay; `None` keeps them. Three seconds unless set |
| `with_limit(usize)` | How many toasts show at once. Those past it wait, and show as others leave. No limit unless set |
| `dispatch(toast, cx)` | Shows the toast, or queues it, and returns its `ToastId` |
| `update(&id, toast, cx)` | Replaces what a toast says, keeping its place and its time |
| `dismiss(&id, cx)`, `dismiss_all(cx)` | Start toasts leaving, and drop them from the queue |
| `titles()`, `ids()`, `queued()`, `is_paused()` | What is showing, what is waiting, and whether the timers are stopped |

`dispatch_toast(toast, window, cx)` returns the toast's id, or `None` when
no toaster has been rendered in the window. `dismiss_toast(&id, window, cx)`
dismisses one, and `window_toaster(window, cx)` is the state last rendered
there.

A toast's time counts only once it has entered, and stops while the pointer
is over a toast or the focus is in one. The newest toast is nearest the
edge. Under reduced motion a toast is simply there and its timer starts at
once.

## Keyboard and accessibility

A toast is named by its title and described by its body. In a toaster it is a
`Role::ListItem`, in a `Role::List` of the toasts at the same placement, and on
its own a `Role::Group`. A screen reader announces the title and then the body
when the toast appears, and again only when that text changes: when the reader
is next idle for a polite toast, at once for an assertive one. The announcement
is a `Role::Status` or `Role::Alert` of its own, which leaves the accessibility
tree after a second, so the text is then there once. In a toaster, each toast
is a tab stop, the oldest first; focus in one pauses every timer. The dismiss
link is `Role::Link`, named by its text or by `dismiss_label`, and is the first
stop inside its toast, before the footer's links. What `media` and `body_child`
build announces itself as it would anywhere: a `Spinner` as a progress
indicator, a `ProgressBar` with its value; neither shows words, so give each an
`accessibility_label`. The toast's description is the body's text alone.

| Key | Does |
| --- | --- |
| Delete | Dismisses the focused toast |
| Escape | Dismisses every toast of the toaster |
| Down, Up | Move the focus to the toast below or above |

Under `LayoutDirection::Rtl`, a toast's grid mirrors so media sits on the
right, text right-aligns in the middle column, footer links run right to left,
and the dismiss action sits on the left. `Toaster` mirrors `TopStart` /
`BottomStart` to the right side and `TopEnd` / `BottomEnd` to the left side.

## Differences from Fluent UI React

Fluent's `useToastController` and `dispatchToast` are `ToasterState::dispatch`
and `dispatch_toast`; `toasterId` is the `ToasterState` entity a view keeps.
`ToastTitle`, `ToastBody` and `ToastFooter` are builders on the toast:
`Toast::new`, `body`, `subtitle` and `link`; the title's `media` slot is
`media`, and what a `ToastBody` holds besides its words is `body_child`. `position` is
`with_placement`. `pauseOnHover` is not an option: a pointer over a toast
and the focus in one always pause the timers.

As in Fluent, a toaster makes a toast dispatched without an intent an info
toast, with the info glyph before its title, announced politely. A `Toast`
rendered on its own, outside a toaster, keeps no intent and has no glyph, as
Fluent's `Toast` outside a `Toaster` has none.

`ToastTitle`'s `action` takes any element in Fluent, and every one of its
stories passes a `Link`: "Dismiss" inside a `ToastTrigger`, or "Undo". Here
the action is that one link, which always dismisses the toast in a toaster,
after `on_dismiss` has run. Fluent's link without an `href` is a `<button>`
to a screen reader. Here every `Link` is `Role::Link`, so the dismiss link is
announced as a link.
