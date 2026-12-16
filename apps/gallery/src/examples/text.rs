//! The Text page's examples.

use gpui_fluent_ui::component::layout::{Space, stack};
use gpui_fluent_ui::component::{Text, TextRole};
use gpui_fluent_ui::{IntoElement, ParentElement, Styled as _};

use crate::layout::{PROSE_WIDTH, TONE_LIST_WIDTH};

pub const SOURCE: &str = include_str!("text.rs");

/// Set the heading level separately from the title's visual role.
pub fn lead() -> impl IntoElement {
    stack(Space::S)
        .w(PROSE_WIDTH)
        .max_w_full()
        .child(
            Text::new("Spring planting")
                .with_role(TextRole::Title3)
                .with_heading_level(2),
        )
        .child(Text::new("Updated on 2 March").secondary())
        .child(Text::new(
            "Sow hardy annuals once the soil is workable. Keep fleece to hand for cold \
             nights, and water seedlings in the morning so the leaves dry by evening.",
        ))
}

/// Use Fluent text roles to establish a hierarchy from title to caption.
pub fn ramp() -> impl IntoElement {
    stack(Space::Xs)
        .child(Text::new("Title 2").with_role(TextRole::Title2))
        .child(Text::new("Subtitle 1").with_role(TextRole::Subtitle1))
        .child(Text::new("Body 1 strong").with_role(TextRole::Body1Strong))
        .child(Text::new("Body 1"))
        .child(Text::new("Caption 1").with_role(TextRole::Caption1))
}

/// Use semantic text tones and disable wrapping for a single-line file name.
pub fn tones() -> impl IntoElement {
    stack(Space::Xs)
        .w(TONE_LIST_WIDTH)
        .child(Text::new("Secondary: supporting text").secondary())
        .child(Text::new("Tertiary: the least of it").tertiary())
        .child(Text::new("Danger: the payment failed").danger())
        .child(
            Text::new("A very long file name that does not fit its column.pdf")
                .wrap(false)
                .w_full(),
        )
}
