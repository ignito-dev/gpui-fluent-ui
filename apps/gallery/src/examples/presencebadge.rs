//! The PresenceBadge page's examples.

use gpui_fluent_ui::component::layout::{Space, row, stack};
use gpui_fluent_ui::component::{BadgeSize, PresenceBadge, PresenceStatus, Text};
use gpui_fluent_ui::{IntoElement, ParentElement, Styled as _};

pub const SOURCE: &str = include_str!("presencebadge.rs");

/// Read the status label from the badge to keep its icon and text in sync.
fn person(id: &'static str, name: &'static str, status: PresenceStatus) -> impl IntoElement {
    let badge = PresenceBadge::new(id, status);
    let said = badge.status_label();
    row(Space::S)
        .child(badge)
        .child(Text::new(name))
        .child(Text::new(said).secondary())
}

/// Pair each badge with its status text so availability is clear without colour.
pub fn lead() -> impl IntoElement {
    stack(Space::S)
        .items_start()
        .child(person(
            "presencebadge-example/nora",
            "Nora Wrenwick",
            PresenceStatus::Available,
        ))
        .child(person(
            "presencebadge-example/kit",
            "Kit Ferncombe",
            PresenceStatus::Busy,
        ))
        .child(person(
            "presencebadge-example/bryn",
            "Bryn Ashmere",
            PresenceStatus::Away,
        ))
        .child(person(
            "presencebadge-example/mina",
            "Mina Dovewell",
            PresenceStatus::Offline,
        ))
}

/// Set `out_of_office` independently of the person's availability.
pub fn out_of_office() -> impl IntoElement {
    let badge = |id: &'static str, status| PresenceBadge::new(id, status).out_of_office(true);
    row(Space::M)
        .flex_wrap()
        .child(badge(
            "presencebadge-example/oof-available",
            PresenceStatus::Available,
        ))
        .child(badge(
            "presencebadge-example/oof-busy",
            PresenceStatus::Busy,
        ))
        .child(badge(
            "presencebadge-example/oof-away",
            PresenceStatus::Away,
        ))
        .child(badge(
            "presencebadge-example/oof-dnd",
            PresenceStatus::DoNotDisturb,
        ))
}

/// Choose a badge size that fits the surrounding text or avatar.
pub fn sizes() -> impl IntoElement {
    let badge = |id: &'static str, size| {
        PresenceBadge::new(id, PresenceStatus::Available).with_badge_size(size)
    };
    row(Space::M)
        .flex_wrap()
        .items_center()
        .child(badge("presencebadge-example/tiny", BadgeSize::Tiny))
        .child(badge(
            "presencebadge-example/extra-small",
            BadgeSize::ExtraSmall,
        ))
        .child(badge("presencebadge-example/small", BadgeSize::Small))
        .child(badge("presencebadge-example/medium", BadgeSize::Medium))
        .child(badge("presencebadge-example/large", BadgeSize::Large))
}
