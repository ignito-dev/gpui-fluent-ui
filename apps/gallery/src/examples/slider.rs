//! The Slider page's examples.

use gpui_fluent_ui::component::layout::{Space, row, stack};
use gpui_fluent_ui::component::{Label, Sizable as _, Slider, SliderState, Text};
use gpui_fluent_ui::{App, IntoElement, ParentElement, Styled as _, Window};

use crate::layout::{CARD_WIDTH, CONTROL_NARROW_WIDTH, SLIDER_VERTICAL_HEIGHT};

pub const SOURCE: &str = include_str!("slider.rs");

/// Read the current volume from `SliderState` to display a percentage.
pub fn lead(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let volume = window.use_keyed_state("slider-example/volume", cx, |_, _| {
        SliderState::new().min(0.).max(100.).default_value(60.)
    });
    let value = volume.read(cx).value().end();
    stack(Space::Xs)
        .w(CARD_WIDTH)
        .max_w_full()
        .child(Label::new("Volume"))
        .child(
            row(Space::M)
                .child(Slider::new(&volume).accessibility_label("Volume").flex_1())
                .child(Text::new(format!("{value:.0}%")).secondary()),
        )
}

/// Combine a unit step with visible marks for five discrete levels.
pub fn steps(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let level = window.use_keyed_state("slider-example/level", cx, |_, _| {
        SliderState::new()
            .min(1.)
            .max(5.)
            .step(1.)
            .default_value(3.)
    });
    let value = level.read(cx).value().end();
    stack(Space::Xs)
        .w(CARD_WIDTH)
        .max_w_full()
        .child(Label::new("Spiciness"))
        .child(
            Slider::new(&level)
                .accessibility_label("Spiciness")
                .step_marks(true)
                .w_full(),
        )
        .child(Text::new(format!("{value:.0} of 5")).secondary())
}

/// Set an explicit height for a vertical slider and a width for horizontal sliders.
pub fn other_forms(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let small = window.use_keyed_state("slider-example/small", cx, |_, _| {
        SliderState::new().min(0.).max(100.).default_value(30.)
    });
    let upright = window.use_keyed_state("slider-example/upright", cx, |_, _| {
        SliderState::new().min(0.).max(100.).default_value(70.)
    });
    let off = window.use_keyed_state("slider-example/off", cx, |_, _| {
        SliderState::new().min(0.).max(100.).default_value(50.)
    });
    row(Space::L)
        .items_center()
        .child(
            stack(Space::M)
                .w(CONTROL_NARROW_WIDTH)
                .child(
                    Slider::new(&small)
                        .accessibility_label("Brightness")
                        .small()
                        .w_full(),
                )
                .child(
                    Slider::new(&off)
                        .accessibility_label("Balance")
                        .disabled(true)
                        .w_full(),
                ),
        )
        .child(
            Slider::new(&upright)
                .accessibility_label("Bass")
                .vertical()
                .h(SLIDER_VERTICAL_HEIGHT),
        )
}
