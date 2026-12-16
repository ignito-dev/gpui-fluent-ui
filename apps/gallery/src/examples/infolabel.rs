//! The InfoLabel page's examples.

use gpui_fluent_ui::component::layout::{Space, row, stack};
use gpui_fluent_ui::component::{
    InfoLabel, Input, InputState, LabelWeight, Link, Sizable as _, Text,
};
use gpui_fluent_ui::{App, IntoElement, ParentElement, Styled as _, Window};

use crate::layout::FIELD_WIDTH;

pub const SOURCE: &str = include_str!("infolabel.rs");

/// Explain where to find the membership number beside the field label.
pub fn lead(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let code = window.use_keyed_state("infolabel-example/code", cx, |window, cx| {
        InputState::new(window, cx).placeholder("0000 0000 0000")
    });
    stack(Space::Xs)
        .items_start()
        .child(
            InfoLabel::new("infolabel-example/code-label", "Membership number")
                .required(true)
                .info("The twelve digits on the back of your card, under the barcode."),
        )
        .child(
            Input::new(&code)
                .accessibility_label("Membership number")
                .w(FIELD_WIDTH)
                .max_w_full(),
        )
}

/// Include a link in the popover when people may need more detail.
pub fn with_a_link() -> impl IntoElement {
    InfoLabel::new("infolabel-example/link-label", "Text contrast")
        .with_weight(LabelWeight::Semibold)
        .info_content(
            row(Space::None)
                .flex_wrap()
                .child(Text::new(
                    "Body text needs a contrast of 4.5:1 with its background. ",
                ))
                .child(
                    Link::new("infolabel-example/link", "WCAG 2.2 on contrast")
                        .href("https://www.w3.org/TR/WCAG22/#contrast-minimum")
                        .inline(true),
                ),
        )
}

/// Match the label and info button to the size of the associated control.
pub fn sizes() -> impl IntoElement {
    row(Space::L)
        .flex_wrap()
        .child(
            InfoLabel::new("infolabel-example/small", "Small")
                .small()
                .info("A small label, for a small control."),
        )
        .child(InfoLabel::new("infolabel-example/medium", "Medium").info("The default size."))
        .child(
            InfoLabel::new("infolabel-example/large", "Large")
                .large()
                .info("A large label, for a large control."),
        )
}
