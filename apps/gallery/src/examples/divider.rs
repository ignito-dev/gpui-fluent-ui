//! The Divider page's examples.

use gpui_fluent_ui::component::layout::{Space, row, stack};
use gpui_fluent_ui::component::{
    Button, Divider, DividerAlignment, DividerAppearance, Sizable as _, Text, TextRole,
};
use gpui_fluent_ui::{App, IntoElement, ParentElement, Styled as _, Window};

pub const SOURCE: &str = include_str!("divider.rs");

/// Separate related settings with a horizontal divider.
pub fn lead() -> impl IntoElement {
    stack(Space::M)
        .w_full()
        .child(
            stack(Space::Xs)
                .child(Text::new("Notifications").with_role(TextRole::Body1Strong))
                .child(Text::new("Email and in-app alerts").secondary()),
        )
        .child(Divider::new("divider-example/line"))
        .child(
            stack(Space::Xs)
                .child(Text::new("Privacy").with_role(TextRole::Body1Strong))
                .child(Text::new("Who can see your profile").secondary()),
        )
}

/// Align a divider’s label with the content it introduces.
pub fn with_text() -> impl IntoElement {
    stack(Space::M)
        .w_full()
        .child(
            Divider::new("divider-example/start")
                .with_alignment(DividerAlignment::Start)
                .child("Today"),
        )
        .child(
            Divider::new("divider-example/center")
                .with_appearance(DividerAppearance::Brand)
                .child("New messages"),
        )
        .child(
            Divider::new("divider-example/end")
                .with_alignment(DividerAlignment::End)
                .with_appearance(DividerAppearance::Subtle)
                .child("Earlier"),
        )
        .child(
            Divider::new("divider-example/strong")
                .with_appearance(DividerAppearance::Strong)
                .child("Archive"),
        )
}

/// Give the command row a height so its vertical divider can separate action
/// groups.
pub fn vertical(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let last = window.use_keyed_state("divider-example/last", cx, |_, _| "Nothing yet");
    let done = *last.read(cx);
    let command = |id: &'static str, label: &'static str| {
        let last = last.clone();
        Button::new(id)
            .small()
            .subtle()
            .label(label)
            .on_click(move |_, _, cx| {
                last.update(cx, |last, cx| {
                    *last = label;
                    cx.notify();
                })
            })
    };
    stack(Space::S)
        .child(
            row(Space::S)
                .h(Space::Xxxl)
                .child(command("divider-example/cut", "Cut"))
                .child(command("divider-example/copy", "Copy"))
                .child(Divider::new("divider-example/upright").vertical())
                .child(command("divider-example/undo", "Undo"))
                .child(command("divider-example/redo", "Redo")),
        )
        .child(Text::new(format!("Last: {done}")).secondary())
}
