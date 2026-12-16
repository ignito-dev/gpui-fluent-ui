//! The AvatarGroup page's examples.

use gpui_fluent_ui::Styled as _;
use gpui_fluent_ui::component::layout::{Space, row};
use gpui_fluent_ui::component::{
    AvatarGroup, AvatarGroupIndicator, AvatarGroupItem, AvatarGroupLayout,
};
use gpui_fluent_ui::{App, IntoElement, ParentElement};

use super::pictures;

pub const SOURCE: &str = include_str!("avatargroup.rs");

/// Place the people who should stay visible at the end of a row.
const TEAM: [&str; 8] = [
    "Bryn Ashmere",
    "Eden Flintmarsh",
    "Rafi Larkden",
    "Mina Dovewell",
    "Nora Wrenwick",
    "Tari Alderwick",
    "Iona Mossvale",
    "Kit Ferncombe",
];

/// Keep the name available for initials and the overflow list.
fn person(name: &'static str) -> AvatarGroupItem {
    let item = AvatarGroupItem::new().name(name);
    match pictures::small_portrait(name) {
        Some(picture) => item.image(picture),
        None => item,
    }
}

/// Reserve one of the five inline slots for the overflow count.
pub fn lead(_: &App) -> impl IntoElement {
    AvatarGroup::new("avatargroup-example/team")
        .with_layout(AvatarGroupLayout::Stack)
        .items(TEAM.map(person))
        .max_inline_items(5)
        .accessibility_label("Project team")
}

/// Open the pie to see all members, including those outside its three slices.
pub fn layouts() -> impl IntoElement {
    let group = |id: &'static str, layout| {
        AvatarGroup::new(id)
            .with_layout(layout)
            .items(TEAM[3..].iter().copied().map(person))
            .max_inline_items(4)
    };
    row(Space::S)
        .flex_wrap()
        .child(group(
            "avatargroup-example/spread",
            AvatarGroupLayout::Spread,
        ))
        .child(group("avatargroup-example/stack", AvatarGroupLayout::Stack))
        .child(group("avatargroup-example/pie", AvatarGroupLayout::Pie))
}

/// Choose a count or an icon to open the list of hidden members.
pub fn overflow() -> impl IntoElement {
    let group = |id: &'static str, indicator| {
        AvatarGroup::new(id)
            .items(TEAM.map(person))
            .max_inline_items(3)
            .with_indicator(indicator)
    };
    row(Space::S)
        .flex_wrap()
        .child(group(
            "avatargroup-example/count",
            AvatarGroupIndicator::Count,
        ))
        .child(group(
            "avatargroup-example/icon",
            AvatarGroupIndicator::Icon,
        ))
}
