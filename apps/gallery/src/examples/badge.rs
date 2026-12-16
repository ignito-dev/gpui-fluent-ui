//! The Badge page's examples.

use gpui_fluent_ui::assets::IconName;
use gpui_fluent_ui::component::layout::{Space, row, stack};
use gpui_fluent_ui::component::{
    Badge, BadgeAppearance, BadgeColor, BadgeShape, BadgeSize, IconPosition, Text,
};
use gpui_fluent_ui::{IntoElement, ParentElement, Styled as _};

pub const SOURCE: &str = include_str!("badge.rs");

/// Pair a tinted status label with the task name.
fn task(
    id: &'static str,
    name: &'static str,
    state: &'static str,
    color: BadgeColor,
) -> impl IntoElement {
    row(Space::S).child(Text::new(name)).child(
        Badge::new(id)
            .with_appearance(BadgeAppearance::Tint)
            .with_color(color)
            .label(state),
    )
}

/// Use a short badge label to show each task’s status.
pub fn lead() -> impl IntoElement {
    stack(Space::S)
        .items_start()
        .child(task(
            "badge-example/fence",
            "Mend the fence",
            "Done",
            BadgeColor::Success,
        ))
        .child(task(
            "badge-example/seeds",
            "Order seeds",
            "Waiting",
            BadgeColor::Warning,
        ))
        .child(task(
            "badge-example/shed",
            "Clear the shed",
            "Overdue",
            BadgeColor::Danger,
        ))
        .child(task(
            "badge-example/rota",
            "Write the rota",
            "Draft",
            BadgeColor::Subtle,
        ))
}

/// Compare the emphasis of filled, tint, outline and ghost badges.
pub fn appearances() -> impl IntoElement {
    row(Space::S)
        .flex_wrap()
        .child(Badge::new("badge-example/filled").label("Filled"))
        .child(
            Badge::new("badge-example/tint")
                .with_appearance(BadgeAppearance::Tint)
                .label("Tint"),
        )
        .child(
            Badge::new("badge-example/outline")
                .with_appearance(BadgeAppearance::Outline)
                .label("Outline"),
        )
        .child(
            Badge::new("badge-example/ghost")
                .with_appearance(BadgeAppearance::Ghost)
                .label("Ghost"),
        )
}

/// Pair each colour with text that conveys the same meaning.
pub fn colours() -> impl IntoElement {
    let badge = |id: &'static str, label: &'static str, color| {
        Badge::new(id).with_color(color).label(label)
    };
    row(Space::S)
        .flex_wrap()
        .child(badge("badge-example/brand", "New", BadgeColor::Brand))
        .child(badge(
            "badge-example/success",
            "Passed",
            BadgeColor::Success,
        ))
        .child(badge(
            "badge-example/warning",
            "Due soon",
            BadgeColor::Warning,
        ))
        .child(badge("badge-example/severe", "Late", BadgeColor::Severe))
        .child(badge("badge-example/danger", "Failed", BadgeColor::Danger))
        .child(badge(
            "badge-example/important",
            "Pinned",
            BadgeColor::Important,
        ))
        .child(badge(
            "badge-example/informative",
            "Draft",
            BadgeColor::Informative,
        ))
        .child(badge(
            "badge-example/subtle",
            "Archived",
            BadgeColor::Subtle,
        ))
}

/// Give an icon-only badge an accessible name such as “Flagged”.
pub fn icons_and_sizes() -> impl IntoElement {
    row(Space::S)
        .flex_wrap()
        .items_center()
        .child(
            Badge::new("badge-example/verified")
                .icon(IconName::Checkmark)
                .label("Verified"),
        )
        .child(
            Badge::new("badge-example/next")
                .with_appearance(BadgeAppearance::Outline)
                .icon(IconName::ArrowRight)
                .with_icon_position(IconPosition::After)
                .label("Next up"),
        )
        .child(
            Badge::new("badge-example/flagged")
                .with_color(BadgeColor::Danger)
                .icon(IconName::Flag)
                .accessibility_label("Flagged"),
        )
        .child(
            Badge::new("badge-example/small")
                .with_badge_size(BadgeSize::Small)
                .with_shape(BadgeShape::Rounded)
                .label("Small"),
        )
        .child(
            Badge::new("badge-example/large")
                .with_badge_size(BadgeSize::Large)
                .with_shape(BadgeShape::Square)
                .label("Large"),
        )
}
