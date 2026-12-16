//! The Spinner page's examples.

use gpui_fluent_ui::component::layout::{Space, row, stack};
use gpui_fluent_ui::component::{
    Button, Sizable as _, Spinner, SpinnerAppearance, SpinnerLabelPosition, SpinnerSize,
};
use gpui_fluent_ui::theme::ActiveFluentTheme as _;
use gpui_fluent_ui::{App, IntoElement, ParentElement, Styled as _, Window, div};

pub const SOURCE: &str = include_str!("spinner.rs");

/// Show a labelled spinner only while the inbox is loading.
pub fn lead(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let loading = window.use_keyed_state("spinner-example/loading", cx, |_, _| true);
    let is_loading = *loading.read(cx);
    stack(Space::M)
        .items_start()
        .children(
            is_loading.then(|| Spinner::new("spinner-example/inbox").label("Loading your inbox")),
        )
        .child(
            Button::new("spinner-example/toggle")
                .small()
                .label(if is_loading {
                    "Finish loading"
                } else {
                    "Load again"
                })
                .on_click(move |_, _, cx| {
                    loading.update(cx, |loading, cx| {
                        *loading = !*loading;
                        cx.notify();
                    })
                }),
        )
}

/// Size each spinner to fit the space reserved for loading content.
pub fn sizes() -> impl IntoElement {
    row(Space::L).items_center().flex_wrap().children(
        [
            SpinnerSize::ExtraTiny,
            SpinnerSize::Tiny,
            SpinnerSize::ExtraSmall,
            SpinnerSize::Small,
            SpinnerSize::Medium,
            SpinnerSize::Large,
            SpinnerSize::ExtraLarge,
            SpinnerSize::Huge,
        ]
        .into_iter()
        .enumerate()
        .map(|(index, size)| {
            Spinner::new(("spinner-example/size", index))
                .accessibility_label("Loading")
                .with_spinner_size(size)
        }),
    )
}

/// Put the inverted spinner on a brand surface and give it an accessible name.
pub fn labels(cx: &App) -> impl IntoElement {
    row(Space::L)
        .flex_wrap()
        .items_center()
        .child(
            Spinner::new("spinner-example/below")
                .label("Saving")
                .with_label_position(SpinnerLabelPosition::Below),
        )
        .child(
            Spinner::new("spinner-example/before")
                .label("Syncing")
                .with_label_position(SpinnerLabelPosition::Before)
                .with_spinner_size(SpinnerSize::Small),
        )
        .child(
            div()
                .flex()
                .bg(cx.fluent().colors.brand_background)
                .p(Space::S)
                .child(
                    Spinner::new("spinner-example/inverted")
                        .accessibility_label("Loading")
                        .with_appearance(SpinnerAppearance::Inverted),
                ),
        )
}
