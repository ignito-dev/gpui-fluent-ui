//! The Label page's examples.

use gpui_fluent_ui::component::layout::{Space, row, stack};
use gpui_fluent_ui::component::{Input, InputState, Label, LabelWeight, Sizable as _};
use gpui_fluent_ui::{App, IntoElement, ParentElement, Styled as _, Window};

use crate::layout::FIELD_WIDTH;

pub const SOURCE: &str = include_str!("label.rs");

/// Match the input’s accessible name to its visible label and mark the label as
/// required.
pub fn lead(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let name = window.use_keyed_state("label-example/name", cx, |window, cx| {
        InputState::new(window, cx).placeholder("Nora Wrenwick")
    });
    stack(Space::Xs)
        .items_start()
        .child(Label::new("Full name").required(true))
        .child(
            Input::new(&name)
                .accessibility_label("Full name")
                .w(FIELD_WIDTH)
                .max_w_full(),
        )
}

/// Compare regular and semibold labels at each size.
pub fn sizes() -> impl IntoElement {
    stack(Space::S)
        .items_start()
        .child(
            row(Space::L)
                .child(Label::new("Small").small())
                .child(Label::new("Medium"))
                .child(Label::new("Large").large()),
        )
        .child(
            row(Space::L)
                .child(
                    Label::new("Small")
                        .small()
                        .with_weight(LabelWeight::Semibold),
                )
                .child(Label::new("Medium").with_weight(LabelWeight::Semibold))
                .child(
                    Label::new("Large")
                        .large()
                        .with_weight(LabelWeight::Semibold),
                ),
        )
}

/// Disable the label along with its control and retain any required marker.
pub fn disabled() -> impl IntoElement {
    row(Space::L)
        .child(Label::new("Account number").disabled(true))
        .child(Label::new("Sort code").disabled(true).required(true))
}
