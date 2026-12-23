# MessageBar

A message bar is a message about the state of the region it sits in, in the
colours of its intent, with an optional title, link, actions and dismiss
button. It stays where it is put until the application stops rendering it.
Use it for a condition the user should see while working there, such as a
failed save or a read-only document. For a passing notice about something
that just happened, use a `Toast`.

![Info message bars on one line, on two lines and wrapping where they are narrow, with and without an action and a dismiss button](images/messagebar.png)

## Usage

The bar does not hide itself: its dismiss button runs the handler, and the
view stops rendering the bar.

```rust
use gpui_fluent_ui::{
    component::{Button, Link, MessageBar, MessageBarIntent, Sizable as _},
    *,
};

struct Document {
    error_shown: bool,
    retries: usize,
}

impl Render for Document {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().children(self.error_shown.then(|| {
            MessageBar::new("save-failed", "Your changes could not be saved.")
                .with_intent(MessageBarIntent::Error)
                .title("Not saved")
                .link(Link::new("save-failed-why", "Why?"))
                .action(Button::new("retry").label("Try again").small().on_click(
                    cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.retries += 1;
                        cx.notify();
                    }),
                ))
                .on_dismiss(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.error_shown = false;
                    cx.notify();
                }))
        }))
    }
}
```

## Variants

| What | Builder | Values |
| --- | --- | --- |
| Intent | `with_intent(MessageBarIntent)` | `Info` (default): something to know. `Success`: something that worked. `Warning`: something that may need attention. `Error`: something that failed. Each has its colours and glyph |
| Shape | `with_shape(MessageBarShape)` | `Rounded` (default): Fluent's medium radius. `Square`: for a bar that spans its region edge to edge |
| Layout | `with_layout(MessageBarLayout)` | `Auto` (default): one line until the line does not fit, then wrapped, and one line again once the bar is as wide as the line needed. `Singleline`: one line that does not wrap. `Multiline`: the body wraps, and the actions are a row of their own under it |
| Title | `title(impl Into<SharedString>)` | A few words before the body, in a heavier weight, naming the condition |
| Link | `link(Link)` | A link after the body, part of its sentence, underlined at rest. It does not break across lines |
| Actions | `action(impl IntoElement)` | Fluent's actions are small buttons: `Button::new(..).small()` |
| Dismiss | `on_dismiss(impl Fn(&ClickEvent, &mut Window, &mut App) + 'static)` | Shows the dismiss button, which runs the handler |
| Dismiss disabled | `dismiss_disabled(bool)` | |
| Names | `dismiss_label(impl Into<SharedString>)`, `accessibility_label(impl Into<SharedString>)` | The dismiss button uses the [application translation](../localization.md) of "Dismiss" unless set. The bar is named by its title, or by its body when it has no title, unless set |

The title, the message and the link are one paragraph and wrap together.
The readers `body()`, `intent()`, `shape()`, `layout()` (as it was asked
for: `Auto` is not resolved), `title_text()` and `is_dismissible()` give
back what the builders set. `MessageBar` is `Styled`.

## Keyboard and accessibility

The bar is a `Role::Group`, named by its title and described by its body
("Not saved", "Your changes could not be saved."), or named by its
`accessibility_label`. A screen reader announces the name and then the body
when the bar appears, and again only when that text changes: an info bar when
the reader is next idle, the others at once. The link and the buttons are not
announced. The announcement is a `Role::Status` or `Role::Alert` of its own,
which leaves the accessibility tree after a second, so the text is then there
once. In a cached view this needs GPUI Kit's `Root` as the window's root.
Tab reaches the link, then the actions, then the
dismiss button. A disabled dismiss button does nothing.

Under `LayoutDirection::Rtl`, the status icon sits on the right, the body text
right-aligns, actions run right to left (and align to the left edge when
wrapped), and the dismiss button moves to the left edge.

## Groups

A `MessageBarGroup` stacks bars in a column, each the group's width, one
under the next with nothing between them, and animates them as they come
and go: a bar that is dismissed fades out over Fluent's `durationGentle`
(250ms) before the bars under it move up. The bars are held by a
`MessageBarGroupState` entity, as a toaster's toasts are, under keys the
application chooses. Each bar is built again whenever the group is drawn,
so what it says can follow the application's state.

```rust
use gpui_fluent_ui::{
    component::{MessageBar, MessageBarGroup, MessageBarGroupState, MessageBarIntent},
    *,
};

struct Editor {
    bars: Entity<MessageBarGroupState>,
}

impl Editor {
    fn new(cx: &mut Context<Self>) -> Self {
        Self {
            bars: cx.new(MessageBarGroupState::new),
        }
    }

    /// Shows a bar, with a dismiss button that takes it out of the group.
    fn went_offline(&mut self, cx: &mut Context<Self>) {
        self.bars.update(cx, |bars, cx| {
            let group = cx.entity().downgrade();
            bars.push(
                "offline",
                move |_, _| {
                    let group = group.clone();
                    MessageBar::new("offline", "Changes are saved when you are back online.")
                        .with_intent(MessageBarIntent::Warning)
                        .title("Offline")
                        .on_dismiss(move |_, _, cx| {
                            group
                                .update(cx, |bars, cx| bars.dismiss("offline", cx))
                                .ok();
                        })
                },
                cx,
            )
        });
    }
}

impl Render for Editor {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        MessageBarGroup::new(&self.bars).w(px(480.))
    }
}
```

On `MessageBarGroupState`:

| What | Builder or method | Values |
| --- | --- | --- |
| Animation | `with_animation(MessageBarGroupAnimation)`, reader `animation()` | `ExitOnly` (default): a new bar is simply there. `Both`: a new bar also fades in and slides down from its own height above, over 250ms |
| First bars | `with_bar(key, build)` | Bars the group starts with, drawn at once, as Fluent's group shows its first children |
| Add | `push(key, build, cx)`, `insert(index, key, build, cx)` | `build` is `Fn(&mut Window, &mut App) -> MessageBar`. A key already shown keeps its place and is built from the new `build`; a key whose bar is fading out comes back as a new bar |
| Remove | `dismiss(key, cx)`, `dismiss_all(cx)` | The bar leaves the group at once and fades out |
| Readers | `keys()`, `is_empty()` | The bars in the group, those fading out aside |

Under reduced motion bars come and go at once. The group adds no node to the
accessibility tree: each bar is announced as it is alone.

## Differences from Fluent UI React

Fluent's `MessageBarBody`, `MessageBarTitle` and `MessageBarActions` are
builders on the bar: `title`, `link` and `action`, and its `containerAction`
is the dismiss button `on_dismiss` shows. `intent` is `with_intent` and
`layout` is `with_layout`. The body takes text, a title and one link, not
any content.

Fluent's `MessageBarGroup` animates whichever children it is rendered with,
keyed by React. Here the bars are pushed to and dismissed from a
`MessageBarGroupState`, so the group knows a bar is leaving while it still
draws it. Its `animate` is `with_animation`.
