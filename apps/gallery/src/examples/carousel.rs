//! The Carousel page's examples.

use gpui_fluent_ui::component::layout::{Space, stack};
use gpui_fluent_ui::component::{
    Button, Carousel, CarouselAlign, CarouselAppearance, CarouselCard, CarouselNavLayout, Text,
};
use gpui_fluent_ui::{
    App, Entity, IntoElement, ParentElement, Pixels, SharedString, Styled, Window,
};
use showcase_assets::Scene;

use super::pictures::scene;
use crate::layout::{
    CAROUSEL_CARD_HEIGHT, CAROUSEL_CARD_WIDTH, CAROUSEL_SLIDE_HEIGHT, CAROUSEL_THUMBNAIL_MARGIN,
    CAROUSEL_THUMBNAIL_SLIDE_HEIGHT, CAROUSEL_WIDTH,
};

pub const SOURCE: &str = include_str!("carousel.rs");

/// Use the same order for the slides and their captions.
const STUDIOS: [Scene; 5] = [
    Scene::PotteryShelves,
    Scene::PaintersTable,
    Scene::ToolWall,
    Scene::WindowTable,
    Scene::Glasshouse,
];

/// Give each slide an accessible description of its image.
fn scene_card(picture: Scene, height: Pixels) -> CarouselCard {
    CarouselCard::new()
        .accessibility_label(picture.description())
        .h(height)
        .child(scene(picture))
}

/// Keep a separate page index for each carousel.
fn page(key: &'static str, window: &mut Window, cx: &mut App) -> Entity<usize> {
    window.use_keyed_state(key, cx, |_, _| 0)
}

/// The slideshow starts paused. Start autoplay, then Tab back into the
/// slideshow to stop it and save a studio.
pub fn lead(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let shown = page("carousel-example/studios", window, cx);
    let playing = window.use_keyed_state("carousel-example/playing", cx, |_, _| false);
    let saved = window.use_keyed_state("carousel-example/saved", cx, |_, _| [false; STUDIOS.len()]);
    let index = *shown.read(cx);
    let picture = STUDIOS[index];
    let cards = STUDIOS.into_iter().enumerate().map(|(i, studio)| {
        let saved = saved.clone();
        let save = Button::new(("save-studio", i))
            .label("Save studio")
            .selected(saved.read(cx)[i])
            .on_click(move |_, _, cx| {
                saved.update(cx, |saved, cx| {
                    saved[i] = !saved[i];
                    cx.notify();
                });
            });
        CarouselCard::new()
            .accessibility_label(studio.description())
            .child(
                stack(Space::S)
                    .items_start()
                    .child(scene(studio).h(CAROUSEL_SLIDE_HEIGHT))
                    .child(save),
            )
    });
    stack(Space::S)
        .items_start()
        .child(
            Carousel::new("carousel-example/studios-carousel")
                .w(CAROUSEL_WIDTH)
                .max_w_full()
                .accessibility_label("Open studios")
                .circular(true)
                .autoplay(*playing.read(cx))
                .active_index(index)
                .announcement(|index, total| format!("Studio {} of {total}", index + 1).into())
                .cards(cards)
                .on_active_index_change(move |index, _, cx| {
                    let index = *index;
                    shown.update(cx, |shown, cx| {
                        *shown = index;
                        cx.notify();
                    })
                })
                // Store the requested state on both keyboard entry and toggle clicks.
                .on_autoplay_change(move |on, _, cx| {
                    let on = *on;
                    playing.update(cx, |playing, cx| {
                        *playing = on;
                        cx.notify();
                    })
                }),
        )
        .child(Text::new(SharedString::from(picture.description())).secondary())
}

/// Reserve space below the image for thumbnail navigation.
pub fn thumbnails(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let shown = page("carousel-example/garden", window, cx);
    let garden = [Scene::RaisedBeds, Scene::Seedlings, Scene::Glasshouse];
    Carousel::new("carousel-example/garden-carousel")
        .w(CAROUSEL_WIDTH)
        .max_w_full()
        .accessibility_label("Station garden")
        .with_appearance(CarouselAppearance::Elevated)
        .with_nav_layout(CarouselNavLayout::OverlayExpanded)
        .viewport_margin_bottom(CAROUSEL_THUMBNAIL_MARGIN)
        .thumbnails(garden)
        .active_index(*shown.read(cx))
        .cards(garden.map(|picture| scene_card(picture, CAROUSEL_THUMBNAIL_SLIDE_HEIGHT)))
        .on_active_index_change(move |index, _, cx| {
            let index = *index;
            shown.update(cx, |shown, cx| {
                *shown = index;
                cx.notify();
            })
        })
}

/// Enable dragging to browse several cards at a time.
pub fn several(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let shown = page("carousel-example/workshop", window, cx);
    Carousel::new("carousel-example/workshop-carousel")
        .w(CAROUSEL_WIDTH)
        .max_w_full()
        .accessibility_label("Workshop fit-out")
        .with_align(CarouselAlign::Start)
        .draggable(true)
        .active_index(*shown.read(cx))
        .cards(Scene::ALL.map(|picture| {
            CarouselCard::new()
                .auto_size(true)
                .accessibility_label(picture.description())
                .pr(Space::S)
                .child(
                    scene(picture)
                        .w(CAROUSEL_CARD_WIDTH)
                        .h(CAROUSEL_CARD_HEIGHT),
                )
        }))
        .on_active_index_change(move |index, _, cx| {
            let index = *index;
            shown.update(cx, |shown, cx| {
                *shown = index;
                cx.notify();
            })
        })
}
