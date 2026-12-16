//! The Avatar page's examples.

use gpui_fluent_ui::Styled as _;
use gpui_fluent_ui::component::layout::{Space, row};
use gpui_fluent_ui::component::{
    Avatar, AvatarActivity, AvatarColor, AvatarShape, AvatarSize, PresenceStatus,
};
use gpui_fluent_ui::{IntoElement, ParentElement, prelude::FluentBuilder as _};

use super::pictures;

pub const SOURCE: &str = include_str!("avatar.rs");

/// Supply a name so the avatar can show initials when a photo is missing.
pub fn lead() -> impl IntoElement {
    let person = |id: &'static str, name: &'static str| {
        Avatar::new(id)
            .name(name)
            .when_some(pictures::small_portrait(name), Avatar::image)
    };
    row(Space::S)
        .flex_wrap()
        .child(person("avatar-example/nora", "Nora Wrenwick"))
        .child(person("avatar-example/kit", "Kit Ferncombe"))
        .child(person("avatar-example/bryn", "Bryn Ashmere"))
        .child(Avatar::new("avatar-example/unknown"))
}

/// Use smaller portraits for avatars up to 32 pixels wide.
pub fn sizes() -> impl IntoElement {
    let name = "Mina Dovewell";
    let small = |id: &'static str, size| {
        Avatar::new(id)
            .name(name)
            .with_avatar_size(size)
            .when_some(pictures::small_portrait(name), Avatar::image)
    };
    let large = |id: &'static str, size| {
        Avatar::new(id)
            .name(name)
            .with_avatar_size(size)
            .when_some(pictures::portrait(name), Avatar::image)
    };
    row(Space::S)
        .flex_wrap()
        .child(small("avatar-example/24", AvatarSize::Size24))
        .child(small("avatar-example/32", AvatarSize::Size32))
        .child(large("avatar-example/48", AvatarSize::Size48))
        .child(large("avatar-example/72", AvatarSize::Size72))
}

/// Use colour to distinguish initials and a square avatar for the team.
pub fn colours() -> impl IntoElement {
    row(Space::S)
        .flex_wrap()
        .child(
            Avatar::new("avatar-example/teal")
                .name("Bryn Ashmere")
                .with_color(AvatarColor::Teal),
        )
        .child(
            Avatar::new("avatar-example/cranberry")
                .name("Eden Flintmarsh")
                .with_color(AvatarColor::Cranberry),
        )
        .child(
            Avatar::new("avatar-example/marigold")
                .name("Rafi Larkden")
                .with_color(AvatarColor::Marigold),
        )
        .child(
            Avatar::new("avatar-example/square")
                .name("Design team")
                .with_color(AvatarColor::Brand)
                .with_shape(AvatarShape::Square),
        )
}

/// Add a presence badge to show whether each person is available.
pub fn presence() -> impl IntoElement {
    let with = |id: &'static str, name: &'static str, status| {
        Avatar::new(id)
            .name(name)
            .with_avatar_size(AvatarSize::Size40)
            .presence(status)
            .when_some(pictures::portrait(name), Avatar::image)
    };
    row(Space::S)
        .flex_wrap()
        .child(with(
            "avatar-example/available",
            "Nora Wrenwick",
            PresenceStatus::Available,
        ))
        .child(with(
            "avatar-example/busy",
            "Tari Alderwick",
            PresenceStatus::Busy,
        ))
        .child(with(
            "avatar-example/away",
            "Iona Mossvale",
            PresenceStatus::Away,
        ))
        .child(with(
            "avatar-example/offline",
            "Eden Flintmarsh",
            PresenceStatus::Offline,
        ))
}

/// Highlight the active speaker and dim inactive participants.
pub fn activity() -> impl IntoElement {
    let with = |id: &'static str, name: &'static str, activity| {
        Avatar::new(id)
            .name(name)
            .with_avatar_size(AvatarSize::Size40)
            .with_activity(activity)
            .when_some(pictures::portrait(name), Avatar::image)
    };
    row(Space::S)
        .flex_wrap()
        .child(with(
            "avatar-example/active",
            "Kit Ferncombe",
            AvatarActivity::Active,
        ))
        .child(with(
            "avatar-example/inactive",
            "Rafi Larkden",
            AvatarActivity::Inactive,
        ))
}
