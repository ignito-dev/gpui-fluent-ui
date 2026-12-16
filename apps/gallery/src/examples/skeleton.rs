//! The Skeleton page's examples.

use gpui_fluent_ui::component::layout::{Space, row, stack};
use gpui_fluent_ui::component::{
    Avatar, Button, Sizable as _, Skeleton, SkeletonAnimation, SkeletonItem, SkeletonShape, Text,
    TextRole,
};
use gpui_fluent_ui::{App, IntoElement, ParentElement, Styled as _, Window};

use crate::layout::{
    CARD_WIDTH, PANEL_WIDTH, SKELETON_LINE_WIDTH, SKELETON_SHORT_WIDTH, TILE_SIZE,
};

pub const SOURCE: &str = include_str!("skeleton.rs");

/// Match the placeholders to the avatar and text they replace while loading.
pub fn lead(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let loaded = window.use_keyed_state("skeleton-example/loaded", cx, |_, _| false);
    let is_loaded = *loaded.read(cx);
    let card = if is_loaded {
        row(Space::M)
            .child(Avatar::new("skeleton-example/avatar").name("Kit Ferncombe"))
            .child(
                stack(Space::None)
                    .child(Text::new("Kit Ferncombe").with_role(TextRole::Body1Strong))
                    .child(Text::new("Head gardener").secondary()),
            )
            .into_any_element()
    } else {
        Skeleton::new("skeleton-example/person")
            .accessibility_label("Loading a person")
            .flex()
            .items_center()
            .gap(Space::M)
            .w(PANEL_WIDTH)
            .child(
                SkeletonItem::new("skeleton-example/face")
                    .with_shape(SkeletonShape::Circle)
                    .with_item_size(Space::Xxxl.pixels()),
            )
            .child(
                stack(Space::S)
                    .flex_1()
                    .child(
                        SkeletonItem::new("skeleton-example/name")
                            .with_item_size(Space::L.pixels()),
                    )
                    .child(
                        SkeletonItem::new("skeleton-example/role")
                            .with_item_size(Space::M.pixels())
                            .w(SKELETON_SHORT_WIDTH),
                    ),
            )
            .into_any_element()
    };
    stack(Space::M).items_start().child(card).child(
        Button::new("skeleton-example/toggle")
            .small()
            .label(if is_loaded {
                "Load again"
            } else {
                "Finish loading"
            })
            .on_click(move |_, _, cx| {
                loaded.update(cx, |loaded, cx| {
                    *loaded = !*loaded;
                    cx.notify();
                })
            }),
    )
}

/// Shorten the last placeholder line to suggest a paragraph.
pub fn paragraph() -> impl IntoElement {
    Skeleton::new("skeleton-example/paragraph")
        .accessibility_label("Loading the article")
        .flex()
        .flex_col()
        .gap(Space::S)
        .w(CARD_WIDTH)
        .max_w_full()
        .child(SkeletonItem::new("skeleton-example/line-1").with_item_size(Space::M.pixels()))
        .child(SkeletonItem::new("skeleton-example/line-2").with_item_size(Space::M.pixels()))
        .child(
            SkeletonItem::new("skeleton-example/line-3")
                .with_item_size(Space::M.pixels())
                .w(SKELETON_LINE_WIDTH),
        )
}

/// Set each picture placeholder to pulse while it loads.
pub fn pulse() -> impl IntoElement {
    let tile = |id: &'static str| {
        SkeletonItem::new(id)
            .with_shape(SkeletonShape::Square)
            .with_animation(SkeletonAnimation::Pulse)
            .with_item_size(TILE_SIZE)
    };
    Skeleton::new("skeleton-example/tiles")
        .accessibility_label("Loading pictures")
        .child(
            row(Space::S)
                .child(tile("skeleton-example/tile-1"))
                .child(tile("skeleton-example/tile-2"))
                .child(tile("skeleton-example/tile-3")),
        )
}
