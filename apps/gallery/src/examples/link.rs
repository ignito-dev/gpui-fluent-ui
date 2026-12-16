//! The Link page's examples.

use gpui_fluent_ui::component::layout::{Space, row, stack};
use gpui_fluent_ui::component::{Link, LinkAppearance, Text};
use gpui_fluent_ui::{IntoElement, ParentElement, Styled as _};

pub const SOURCE: &str = include_str!("link.rs");

const FLUENT: &str = "https://fluent2.microsoft.design";

/// Underline links within a sentence so readers can identify them without
/// relying on colour.
pub fn lead() -> impl IntoElement {
    row(Space::None)
        .flex_wrap()
        .child(Text::new("These components follow "))
        .child(
            Link::new("link-example/inline", "Fluent 2's design guidance")
                .href(FLUENT)
                .inline(true),
        )
        .child(Text::new(", which says when to use each."))
}

/// Use the subtle style for lower-priority links that stand alone.
pub fn appearances() -> impl IntoElement {
    row(Space::L)
        .flex_wrap()
        .child(
            Link::new("link-example/default", "Fluent 2 components")
                .href("https://fluent2.microsoft.design/components/web/react"),
        )
        .child(
            Link::new("link-example/subtle", "Fluent 2 colour")
                .with_appearance(LinkAppearance::Subtle)
                .href("https://fluent2.microsoft.design/color"),
        )
}

/// Explain when the download will become available next to the disabled link.
pub fn disabled() -> impl IntoElement {
    stack(Space::Xs)
        .items_start()
        .child(Link::new("link-example/disabled", "Download the report").disabled(true))
        .child(Text::new("The report is ready at the end of the month.").secondary())
}
