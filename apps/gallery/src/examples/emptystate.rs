//! EmptyState examples.

use gpui_fluent_ui::assets::IconName;
use gpui_fluent_ui::component::layout::{Space, stack};
use gpui_fluent_ui::component::{Button, EmptyState, InputState, PoliteStatus, SearchBox};
use gpui_fluent_ui::{
    App, Focusable as _, IntoElement, ParentElement, SharedString, Styled as _, Window,
};

pub const SOURCE: &str = include_str!("emptystate.rs");

/// A search with no results: the field's `PoliteStatus` says so to a screen
/// reader, since the empty state does not announce itself.
pub fn lead(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let query = window.use_keyed_state("emptystate-example/query", cx, |window, cx| {
        InputState::new(window, cx).default_value("invoice")
    });
    let value = query.read(cx).value();
    let focus = query.read(cx).focus_handle(cx);
    let title = (!value.is_empty())
        .then(|| SharedString::from(format!("No results for \u{201c}{value}\u{201d}")));
    stack(Space::S)
        .w_full()
        .child(SearchBox::new(&query).accessibility_label("Search messages"))
        .child(
            PoliteStatus::new("emptystate-example/status")
                .message(title.clone())
                .focus(&focus),
        )
        .children(title.map(|title| {
            let query = query.clone();
            EmptyState::new("emptystate-example/results", title)
                .with_heading_level(3)
                .icon(IconName::Search)
                .description("Search looks in subjects, senders and recipients.")
                .action(
                    Button::new("emptystate-example/clear")
                        .label("Clear search")
                        .on_click(move |_, window, cx| {
                            query.update(cx, |query, cx| {
                                query.set_value("", window, cx);
                                // The button goes away with the results.
                                query.focus(window, cx);
                            })
                        }),
                )
        }))
}
