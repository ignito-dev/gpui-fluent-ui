//! The Label page's examples.

use gpui_fluent_ui::component::layout::{Space, row, stack};
use gpui_fluent_ui::component::{InfoLabel, Input, InputState, Label, LabelWeight, Sizable as _};
use gpui_fluent_ui::{App, Focusable as _, IntoElement, ParentElement, Styled as _, Window};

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

/// Tell a label which control it names. A click on the label focuses the control,
/// and so do Alt and the letter that is underlined while Alt is held.
pub fn for_control(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let city = window.use_keyed_state("label-example/city", cx, InputState::new);
    let code = window.use_keyed_state("label-example/code", cx, InputState::new);
    row(Space::L)
        .flex_wrap()
        .child(
            stack(Space::Xs)
                .items_start()
                .child(
                    Label::new("City")
                        .access_key('c')
                        .for_control(&city.focus_handle(cx)),
                )
                .child(Input::new(&city).accessibility_label("City")),
        )
        .child(
            stack(Space::Xs)
                .items_start()
                .child(
                    InfoLabel::new("label-example/code-label", "Postal code")
                        .info("Used to find the nearest shop.")
                        .access_key('p')
                        .for_control(&code.focus_handle(cx)),
                )
                .child(Input::new(&code).accessibility_label("Postal code")),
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
