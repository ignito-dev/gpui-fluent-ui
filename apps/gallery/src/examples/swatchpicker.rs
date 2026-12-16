//! The SwatchPicker page's examples.

use gpui_fluent_ui::component::layout::{Space, stack};
use gpui_fluent_ui::component::{
    Swatch, SwatchPicker, SwatchPickerLayout, SwatchShape, SwatchSize, SwatchSpacing, Text,
};
use gpui_fluent_ui::{
    App, IntoElement, ParentElement, SharedString, Styled, Window, prelude::FluentBuilder as _, rgb,
};
use showcase_assets::Scene;

use crate::layout::TILE_SIZE;

pub const SOURCE: &str = include_str!("swatchpicker.rs");

const LABEL_COLOURS: [(u32, &str); 8] = [
    (0xd13438, "Cranberry"),
    (0xf7630c, "Pumpkin"),
    (0xeaa300, "Marigold"),
    (0x13a10e, "Green"),
    (0x038387, "Teal"),
    (0x0f6cbd, "Blue"),
    (0x8764b8, "Lavender"),
    (0x69797e, "Storm"),
];

/// Use the colour name as both the value and the accessible label.
fn label_swatches() -> impl Iterator<Item = Swatch> {
    LABEL_COLOURS
        .into_iter()
        .map(|(colour, name)| Swatch::color(name, rgb(colour)).accessibility_label(name))
}

/// Show the selected swatch name below the colour choices.
pub fn lead(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let chosen = window.use_keyed_state("swatchpicker-example/label", cx, |_, _| {
        SharedString::from("Teal")
    });
    let shown = chosen.read(cx).clone();
    stack(Space::S)
        .items_start()
        .child(
            SwatchPicker::new("swatchpicker-example/label-colour")
                .accessibility_label("Label colour")
                .selected_value(shown.clone())
                .swatches(label_swatches())
                .on_change(move |value, _, cx| {
                    let value = value.clone();
                    chosen.update(cx, |chosen, cx| {
                        *chosen = value;
                        cx.notify();
                    })
                }),
        )
        .child(Text::new(format!("Label colour: {shown}")).secondary())
}

/// Set the column count so Up and Down move between rows of swatches.
pub fn grid(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let chosen = window.use_keyed_state("swatchpicker-example/grid", cx, |_, _| {
        SharedString::from("Blue")
    });
    let shown = chosen.read(cx).clone();
    stack(Space::S).items_start().child(
        SwatchPicker::new("swatchpicker-example/grid-colour")
            .accessibility_label("Highlight colour")
            .with_layout(SwatchPickerLayout::Grid { columns: 4 })
            .with_shape(SwatchShape::Circular)
            .with_spacing(SwatchSpacing::Small)
            .selected_value(shown)
            .swatches(label_swatches())
            .on_change(move |value, _, cx| {
                let value = value.clone();
                chosen.update(cx, |chosen, cx| {
                    *chosen = value;
                    cx.notify();
                })
            }),
    )
}

/// Give each cover image a descriptive name and enough space for a preview.
pub fn pictures(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let chosen = window.use_keyed_state("swatchpicker-example/cover", cx, |_, _| {
        SharedString::from("Glasshouse")
    });
    let shown = chosen.read(cx).clone();
    let cover = |name: &'static str, scene: Scene| {
        Swatch::image(name, scene)
            .accessibility_label(name)
            .size(TILE_SIZE)
    };
    stack(Space::S).items_start().child(
        SwatchPicker::new("swatchpicker-example/cover")
            .accessibility_label("Cover")
            .with_shape(SwatchShape::Rounded)
            .selected_value(shown)
            .swatch(cover("Glasshouse", Scene::Glasshouse))
            .swatch(cover("Tool wall", Scene::ToolWall))
            .swatch(cover("Painter's table", Scene::PaintersTable))
            .on_change(move |value, _, cx| {
                let value = value.clone();
                chosen.update(cx, |chosen, cx| {
                    *chosen = value;
                    cx.notify();
                })
            }),
    )
}

/// Reserve empty slots for future colours and disable unavailable swatches.
pub fn recent(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let chosen = window.use_keyed_state("swatchpicker-example/recent-choice", cx, |_, _| {
        None::<SharedString>
    });
    stack(Space::S).items_start().child(
        SwatchPicker::new("swatchpicker-example/recent")
            .accessibility_label("Recent colours")
            .when_some(chosen.read(cx).clone(), SwatchPicker::selected_value)
            .on_change(move |value, _, cx| {
                chosen.update(cx, |chosen, cx| {
                    *chosen = Some(value.clone());
                    cx.notify();
                })
            })
            .with_swatch_size(SwatchSize::Small)
            .with_shape(SwatchShape::Rounded)
            .swatch(Swatch::color("Pumpkin", rgb(0xf7630c)).accessibility_label("Pumpkin"))
            .swatch(Swatch::color("Teal", rgb(0x038387)).accessibility_label("Teal"))
            .swatch(
                Swatch::color("Storm", rgb(0x69797e))
                    .accessibility_label("Storm, not available")
                    .disabled(true),
            )
            .swatch(Swatch::empty().accessibility_label("Empty"))
            .swatch(Swatch::empty().accessibility_label("Empty")),
    )
}
