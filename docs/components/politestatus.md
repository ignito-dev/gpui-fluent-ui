# PoliteStatus

`PoliteStatus` is an invisible, polite live region for a control that keeps
keyboard focus while something elsewhere changes. For example, a code editor
can announce the highlighted suggestion in a separate completion popup.

## PoliteStatus or LiveRegion?

Use GPUI Kit's `gpui_kit::component::live_region::LiveRegion` (`component`
feature) for visible status text or announcements that should be heard
regardless of focus. It can also be hidden. Announcements are polite by
default, with `assertive()` for urgent updates. On a cache hit, GPUI 0.3.0
omits the cached view's `LiveRegion` node from the accessibility tree.

Use `PoliteStatus` for invisible announcements tied to keyboard focus.
Fluent's `Root` keeps the status in the accessibility tree across cache hits
and through nested deferred overlays. A focused control inside a modal
dialog can announce while controls behind it stay silent.

## Usage

Keep the status mounted next to the editor, even when the popup is closed.
Give it a stable id (unique among its siblings) and the same focus handle the
editor tracks. The popup can render in a deferred layer elsewhere in the window.

```rust
use gpui_fluent_ui::{component::PoliteStatus, *};

fn editor_with_completions(
    editor: impl IntoElement,
    focus: &FocusHandle,
    suggestions: &[SharedString],
    highlighted: Option<usize>,
) -> impl IntoElement {
    let message = highlighted.and_then(|ix| {
        let name = suggestions.get(ix)?;
        Some(format!("{name}, {} of {}", ix + 1, suggestions.len()).into())
    });
    div().child(editor).child(
        PoliteStatus::new("completion")
            .message(message)
            .focus(focus),
    )
}
```

When Up or Down moves the highlight, or typing filters the suggestions,
update the view and call `cx.notify()`. Including the position and count
lets the reader distinguish two suggestions with the same name. Pass
`None` for `highlighted` when the popup closes.

## Keyboard and accessibility

The element takes no space, handles no keys and adds no tab stop. It exposes
a `Status` node with polite live updates, so a screen reader can finish
speaking before reading the change.

- `message(Option<SharedString>)` supplies the current text. Repeating the
  same text leaves the node unchanged. `None` and empty text clear it silently.
- `focus(&FocusHandle)` gates announcements on that handle having keyboard
  focus. Omitting it keeps the status silent. The window must be active and
  the status must be on a layer unblocked by a modal dialog.

Cached views need Fluent's `Root`. Calling `gpui_fluent_ui::init` and opening
the window with `gpui_fluent_ui::open_window` installs it. The root keeps the
status in the accessibility tree when GPUI reuses the cached view. Without
`Root`, a local fallback works in uncached views. In a cached view the local
node can disappear on cache hits, and the fallback suppresses stale text
when the view rebuilds.
