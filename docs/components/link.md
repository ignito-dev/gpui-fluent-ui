# Link

A link is text that goes somewhere or does something when it is activated:
it opens a URL, or runs a handler. Use it for navigation and for an action
that reads as part of the text around it. For a command that stands on its
own, use a `Button`.

![Standalone, inline and button links in both appearances and each state](images/link.png)

## Usage

A link with an `href` opens it with the platform when it is activated. A
link with a handler and no `href` acts like a button that looks like a link.

```rust
use gpui_fluent_ui::{component::Link, *};

struct Help {
    retries: usize,
}

impl Render for Help {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(Link::new("docs", "Read the documentation").href("https://example.com/docs"))
            .child(Link::new("retry", "Try again").on_click(cx.listener(
                |this, _: &ClickEvent, _, cx| {
                    this.retries += 1;
                    cx.notify();
                },
            )))
    }
}
```

## Variants

`Link::new(id, text)` takes the text the link shows.

| What | Builder | Values |
| --- | --- | --- |
| Destination | `href(impl Into<SharedString>)` | Opened with `App::open_url` when the link is activated |
| Another way to open | `open_with(impl Fn(&str, &ClickEvent, &mut Window, &mut App) + 'static)` | Called with the `href` instead of `App::open_url`: an internal route, an embedded view |
| Click | `on_click(impl Fn(&ClickEvent, &mut Window, &mut App) + 'static)` | Called for a click, Enter and Space, after the `href` is opened |
| Appearance | `with_appearance(LinkAppearance)` | `Default`: brand-coloured. `Subtle`: neutral, for links among other neutral text |
| Ground | `with_background_appearance(LinkBackgroundAppearance)` | `Inverted`: on an inverted background, such as an inverted toast's. `Brand`: on a brand-coloured background. Either gives the link that ground's colours whichever appearance it has. Not set, the link is on a neutral background |
| Inline | `inline(bool)` | Part of a sentence: underlined at rest, so it is told from the words around it by more than colour. A standalone link is underlined only under the pointer |
| Disabled | `disabled(bool)` | Ignores the pointer and the keyboard, leaves the tab order and is greyed. A disabled link is never underlined |
| Name | `accessibility_label(impl Into<SharedString>)` | Replaces the text as the link's name |
| Focus | `track_focus(&FocusHandle)`, `tab_index(isize)` (0 by default), `tab_stop(bool)` (on by default) | A link that is not a tab stop can still be focused by the pointer or through its handle |

A link takes its font size and line height from the text it is in, and is
`Styled`. It is as wide as its text where there is room, and wraps where there
is not, with an underline under each line. In a crowded row the link keeps
room for its longest word, up to eight times the font size. Set `min_w_0()`
to let it shrink further, or give it a width such as `w_full()`.

Use `whitespace_nowrap()` on the link or its parent to keep the text on one
line. Use `truncate()` to cut it short with an ellipsis. A screen reader still
gets the full name.

The readers `text()`, `href_value()`, `appearance()`,
`background_appearance()`, `is_inline()` and `is_disabled()` report what the
builders set.

## Keyboard and accessibility

A link is `Role::Link`, from Base's `Link`, named by its text or by its
`accessibility_label`. It is a tab stop unless `tab_stop(false)`. Enter and
Space activate it as a click does: the `href` is opened, then the handler
runs.

Keyboard focus is shown by a double underline in the focus colour, with the
text in its colour at rest. A click focuses the link without it.

A disabled link takes no click and no key, is passed over by Tab and offers
assistive technology no action.

A click on a link does not reach a clickable element the link is inside.

## High Contrast on rows

On a highlighted row, link text and underlines use the row foreground,
including both lines of the keyboard focus indicator.

## Differences from Fluent UI React

`backgroundAppearance` is `with_background_appearance`. Fluent's inline link
runs on in the sentence around it and breaks where the sentence does; this one
is a box of its own beside the text, and its lines are inside that box. A link
with a handler and no `href` is Fluent's link rendered as a button.
