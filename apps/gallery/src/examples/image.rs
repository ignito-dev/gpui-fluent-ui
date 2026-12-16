//! The Image page's examples.

use gpui_fluent_ui::component::layout::{Space, row, stack};
use gpui_fluent_ui::component::{Image, ImageFit, ImageShape, Text};
use gpui_fluent_ui::{IntoElement, ParentElement, Styled as _};
use showcase_assets::Scene;

use crate::layout::{CARD_WIDTH, IMAGE_FIT_SIZE, IMAGE_PREVIEW_HEIGHT, IMAGE_SHAPE_SIZE};

pub const SOURCE: &str = include_str!("image.rs");

/// Give the image a descriptive accessible name alongside its visible caption.
pub fn lead() -> impl IntoElement {
    let scene = Scene::RaisedBeds;
    stack(Space::S)
        .w(CARD_WIDTH)
        .max_w_full()
        .child(
            Image::new("image-example/garden", scene)
                .accessibility_label(scene.description())
                .with_fit(ImageFit::Cover)
                .with_shape(ImageShape::Rounded)
                .w_full()
                .h(IMAGE_PREVIEW_HEIGHT),
        )
        .child(Text::new("The community garden in May").secondary())
}

/// Compare how Cover, Contain and Center fit the same photo into a square.
pub fn fits() -> impl IntoElement {
    let scene = Scene::PotteryShelves;
    let framed = |id: &'static str, fit: ImageFit, name: &'static str| {
        stack(Space::Xs)
            .child(
                Image::new(id, scene)
                    .accessibility_label(scene.description())
                    .with_fit(fit)
                    .bordered(true)
                    .size(IMAGE_FIT_SIZE),
            )
            .child(Text::new(name).secondary())
    };
    row(Space::M)
        .flex_wrap()
        .child(framed("image-example/cover", ImageFit::Cover, "Cover"))
        .child(framed(
            "image-example/contain",
            ImageFit::Contain,
            "Contain",
        ))
        .child(framed("image-example/center", ImageFit::Center, "Center"))
}

/// Keep the crop fixed while comparing square, rounded and circular frames.
pub fn shapes() -> impl IntoElement {
    let scene = Scene::Seedlings;
    let shaped = |id: &'static str, shape: ImageShape| {
        Image::new(id, scene)
            .accessibility_label(scene.description())
            .with_fit(ImageFit::Cover)
            .with_shape(shape)
            .size(IMAGE_SHAPE_SIZE)
    };
    row(Space::M)
        .flex_wrap()
        .child(shaped("image-example/square", ImageShape::Square))
        .child(shaped("image-example/rounded", ImageShape::Rounded))
        .child(shaped("image-example/circular", ImageShape::Circular).shadow(true))
}
