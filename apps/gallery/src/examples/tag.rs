//! The Tag page's examples.

use gpui_fluent_ui::Styled as _;
use gpui_fluent_ui::assets::IconName;
use gpui_fluent_ui::component::layout::{Space, row, stack};
use gpui_fluent_ui::component::{
    Avatar, InteractionTag, PresenceStatus, Tag, TagAppearance, TagGroup, TagShape, TagSize, Text,
};
use gpui_fluent_ui::{
    App, IntoElement, ParentElement, SharedString, Window, prelude::FluentBuilder as _,
};

use super::pictures;
use crate::layout::GRID_WIDTH;

pub const SOURCE: &str = include_str!("tag.rs");

/// Remove dismissed filters and show a message when none remain.
pub fn lead(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let filters = window.use_keyed_state("tag-example/filters", cx, |_, _| {
        ["Due this week", "Mine", "High priority"]
            .map(SharedString::from)
            .to_vec()
    });
    let shown = filters.read(cx).clone();
    let dismissing = filters.clone();
    if shown.is_empty() {
        return row(Space::S)
            .flex_wrap()
            .child(Text::new("No filters").secondary());
    }
    row(Space::S).flex_wrap().child(
        TagGroup::new("tag-example/group")
            .accessibility_label("Filters")
            .on_dismiss(move |value: &SharedString, _, cx| {
                let value = value.clone();
                dismissing.update(cx, |filters, cx| {
                    filters.retain(|filter| *filter != value);
                    cx.notify();
                })
            })
            .tags(shown.into_iter().map(|filter| {
                Tag::new(
                    SharedString::from(format!("tag-example/filter/{filter}")),
                    filter,
                )
            })),
    )
}

/// Use `with_appearance` to switch from filled tags to outline or brand styling.
pub fn appearances() -> impl IntoElement {
    row(Space::S)
        .flex_wrap()
        .child(Tag::new("tag-example/filled", "Filled"))
        .child(Tag::new("tag-example/outline", "Outline").with_appearance(TagAppearance::Outline))
        .child(Tag::new("tag-example/brand", "Brand").with_appearance(TagAppearance::Brand))
}

/// Add an icon before each label and use `with_shape` to round the ends.
pub fn content() -> impl IntoElement {
    row(Space::S)
        .flex_wrap()
        .child(Tag::new("tag-example/calendar", "Friday").icon(IconName::CalendarLtr))
        .child(Tag::new("tag-example/person", "Ana Lopez").icon(IconName::Person))
        .child(
            Tag::new("tag-example/circular", "Circular")
                .icon(IconName::Tag)
                .with_shape(TagShape::Circular),
        )
}

/// Use smaller tags to fit more labels in a compact layout.
pub fn sizes() -> impl IntoElement {
    row(Space::S)
        .flex_wrap()
        .child(
            Tag::new("tag-example/extra-small", "Extra small").with_tag_size(TagSize::ExtraSmall),
        )
        .child(Tag::new("tag-example/small", "Small").with_tag_size(TagSize::Small))
        .child(Tag::new("tag-example/medium", "Medium"))
}

/// Bind each interaction tag's selected state to the active topic.
pub fn interaction(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let chosen =
        window.use_keyed_state("tag-example/topic", cx, |_, _| SharedString::from("Design"));
    let current = chosen.read(cx).clone();
    let topic = |id: &'static str, label: &'static str| {
        let chosen = chosen.clone();
        InteractionTag::new(id, label)
            .selected(current.as_ref() == label)
            .on_click(move |_, _, cx| {
                chosen.update(cx, |chosen, cx| {
                    *chosen = label.into();
                    cx.notify();
                })
            })
    };
    stack(Space::S)
        .items_start()
        .child(
            row(Space::S)
                .flex_wrap()
                .child(topic("tag-example/design", "Design"))
                .child(topic("tag-example/build", "Build"))
                .child(topic("tag-example/research", "Research")),
        )
        .child(Text::new(format!("Showing {current}")).secondary())
}

/// Let the avatar fall back to initials when no portrait is available.
fn person(name: &'static str, presence: PresenceStatus) -> Avatar {
    Avatar::new(SharedString::from(format!("tag-example/avatar/{name}")))
        .name(name)
        .presence(presence)
        .when_some(pictures::small_portrait(name), Avatar::image)
}

/// Add avatars to distinguish people and wire dismissal separately from selection.
pub fn people(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let listed = window.use_keyed_state("tag-example/nora-listed", cx, |_, _| true);
    let marked = window.use_keyed_state("tag-example/bryn-marked", cx, |_, _| false);
    let (is_listed, is_marked) = (*listed.read(cx), *marked.read(cx));
    let status = match (is_listed, is_marked) {
        (true, false) => "Nora Wrenwick is on the list.",
        (true, true) => "Nora Wrenwick is on the list; Bryn Ashmere is marked.",
        (false, false) => "Nora Wrenwick was taken off the list.",
        (false, true) => "Nora Wrenwick was taken off the list; Bryn Ashmere is marked.",
    };
    stack(Space::S)
        .items_start()
        .child(
            row(Space::S)
                .flex_wrap()
                .items_center()
                .when(is_listed, |row| {
                    row.child(
                        Tag::new("tag-example/nora", "Nora Wrenwick")
                            .media(person("Nora Wrenwick", PresenceStatus::Available))
                            .secondary_text("Designer")
                            .dismissible(true)
                            .on_dismiss(move |_, window, cx| {
                                // Move focus before removing the current tag.
                                window.focus_next(cx);
                                listed.update(cx, |listed, cx| {
                                    *listed = false;
                                    cx.notify();
                                })
                            }),
                    )
                })
                .child(
                    Tag::new("tag-example/kit", "Kit Ferncombe")
                        .media(person("Kit Ferncombe", PresenceStatus::Busy))
                        .with_shape(TagShape::Circular),
                )
                .child(
                    InteractionTag::new("tag-example/bryn", "Bryn Ashmere")
                        .media(person("Bryn Ashmere", PresenceStatus::Away))
                        .secondary_text("Away until Monday")
                        .with_appearance(TagAppearance::Outline)
                        .selected(is_marked)
                        .on_click(move |_, _, cx| {
                            marked.update(cx, |marked, cx| {
                                *marked = !*marked;
                                cx.notify();
                            })
                        }),
                ),
        )
        .child(Text::new(status).secondary())
}

/// Keep one tag visible and move extra tags into the overflow menu.
pub fn overflow(window: &mut Window, cx: &mut App) -> impl IntoElement {
    const PEOPLE: [&str; 8] = [
        "Nora Wrenwick",
        "Tari Alderwick",
        "Iona Mossvale",
        "Kit Ferncombe",
        "Mina Dovewell",
        "Rafi Larkden",
        "Bryn Ashmere",
        "Odile Fenwright",
    ];
    let chosen = window.use_keyed_state("tag-example/people-chosen", cx, |_, _| {
        SharedString::from(PEOPLE[0])
    });
    let current = chosen.read(cx).clone();
    stack(Space::S)
        .items_start()
        .w_full()
        .child(
            TagGroup::new("tag-example/people")
                .accessibility_label("People")
                .overflow(true)
                .minimum_visible(1)
                .w_full()
                .max_w(GRID_WIDTH)
                .tags(PEOPLE.map(|name| {
                    let chosen = chosen.clone();
                    InteractionTag::new(
                        SharedString::from(format!("tag-example/people/{name}")),
                        name,
                    )
                    .media(person(name, PresenceStatus::Available))
                    .secondary_text("Available")
                    .selected(current.as_ref() == name)
                    .on_click(move |_, _, cx| {
                        chosen.update(cx, |chosen, cx| {
                            *chosen = name.into();
                            cx.notify();
                        })
                    })
                })),
        )
        .child(Text::new(format!("Showing the tasks of {current}")).secondary())
}
