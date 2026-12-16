//! The Rating page's examples.

use gpui_fluent_ui::component::layout::{Space, row, stack};
use gpui_fluent_ui::component::{
    Rating, RatingColor, RatingDisplay, RatingStep, Sizable as _, Text,
};
use gpui_fluent_ui::{App, IntoElement, ParentElement, Window};

pub const SOURCE: &str = include_str!("rating.rs");

/// Store the selected rating and use it to show a matching description.
pub fn lead(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let given = window.use_keyed_state("rating-example/given", cx, |_, _| 0f32);
    let value = *given.read(cx);
    stack(Space::S)
        .child(Text::new("How was your stay?"))
        .child(
            Rating::new("rating-example/stay")
                .accessibility_label("How was your stay?")
                .with_color(RatingColor::Marigold)
                .with_value(value)
                .on_change(move |value, _, cx| {
                    let value = *value;
                    given.update(cx, |given, cx| {
                        *given = value;
                        cx.notify();
                    })
                }),
        )
        .child(
            Text::new(match value as u32 {
                0 => "Not rated yet",
                1 => "Poor",
                2 => "Fair",
                3 => "Good",
                4 => "Very good",
                _ => "Excellent",
            })
            .secondary(),
        )
}

/// Set `RatingStep::Half` to accept half stars.
pub fn halves(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let given = window.use_keyed_state("rating-example/halves", cx, |_, _| 3.5f32);
    let value = *given.read(cx);
    row(Space::M)
        .child(
            Rating::new("rating-example/half")
                .accessibility_label("Difficulty")
                .with_step(RatingStep::Half)
                .with_color(RatingColor::Brand)
                .with_value(value)
                .on_change(move |value, _, cx| {
                    let value = *value;
                    given.update(cx, |given, cx| {
                        *given = value;
                        cx.notify();
                    })
                }),
        )
        .child(Text::new(format!("{value} of 5")).secondary())
}

/// Use `RatingDisplay` to show a read-only average and review count.
pub fn display() -> impl IntoElement {
    stack(Space::S)
        .child(
            RatingDisplay::new("rating-example/average")
                .accessibility_label("Rated 4.3 of 5 by 1,208 people")
                .with_color(RatingColor::Marigold)
                .with_value(4.3)
                .with_count(1208),
        )
        .child(
            RatingDisplay::new("rating-example/compact")
                .accessibility_label("Rated 4.3 of 5 by 1,208 people")
                .with_value(4.3)
                .with_count(1208)
                .compact(true)
                .small(),
        )
}
