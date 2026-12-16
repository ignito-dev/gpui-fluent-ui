//! The CounterBadge page's examples.

use gpui_fluent_ui::component::layout::{Space, row, stack};
use gpui_fluent_ui::component::{
    BadgeSize, Button, CounterBadge, CounterBadgeAppearance, CounterBadgeColor, CounterBadgeShape,
    Text,
};
use gpui_fluent_ui::{App, IntoElement, ParentElement, Styled as _, Window};

pub const SOURCE: &str = include_str!("counterbadge.rs");

/// Display “99+” while keeping the exact count in the accessible label.
pub fn lead(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let unread = window.use_keyed_state("counterbadge-example/unread", cx, |_, _| 3_u32);
    let count = *unread.read(cx);
    let (more, read) = (unread.clone(), unread);
    stack(Space::M)
        .items_start()
        .child(
            row(Space::S).child(Text::new("Inbox")).child(
                CounterBadge::new("counterbadge-example/inbox")
                    .count(count)
                    .overflow_count(99)
                    .accessibility_label(format!("{count} unread")),
            ),
        )
        .child(
            row(Space::S)
                .child(
                    Button::new("counterbadge-example/arrive")
                        .label("Receive a message")
                        .on_click(move |_, _, cx| {
                            more.update(cx, |count, cx| {
                                *count += 1;
                                cx.notify();
                            })
                        }),
                )
                .child(
                    Button::new("counterbadge-example/read")
                        .label("Mark all as read")
                        .disabled(count == 0)
                        .on_click(move |_, _, cx| {
                            read.update(cx, |count, cx| {
                                *count = 0;
                                cx.notify();
                            })
                        }),
                ),
        )
}

/// Use a ghost badge for a count that needs less emphasis.
pub fn colours() -> impl IntoElement {
    let badge =
        |id: &'static str, count, color| CounterBadge::new(id).count(count).with_color(color);
    row(Space::M)
        .flex_wrap()
        .items_center()
        .child(badge(
            "counterbadge-example/brand",
            4,
            CounterBadgeColor::Brand,
        ))
        .child(badge(
            "counterbadge-example/danger",
            12,
            CounterBadgeColor::Danger,
        ))
        .child(badge(
            "counterbadge-example/important",
            7,
            CounterBadgeColor::Important,
        ))
        .child(badge(
            "counterbadge-example/informative",
            2,
            CounterBadgeColor::Informative,
        ))
        .child(
            CounterBadge::new("counterbadge-example/ghost")
                .count(5)
                .with_appearance(CounterBadgeAppearance::Ghost),
        )
}

/// Use a dot for new activity and `show_zero` when zero is meaningful.
pub fn forms() -> impl IntoElement {
    row(Space::M)
        .flex_wrap()
        .items_center()
        .child(
            row(Space::S).child(Text::new("Updates")).child(
                CounterBadge::new("counterbadge-example/dot")
                    .dot(true)
                    .accessibility_label("New updates"),
            ),
        )
        .child(
            row(Space::S).child(Text::new("Errors")).child(
                CounterBadge::new("counterbadge-example/zero")
                    .count(0)
                    .show_zero(true),
            ),
        )
        .child(
            CounterBadge::new("counterbadge-example/rounded")
                .count(1200)
                .overflow_count(999)
                .with_shape(CounterBadgeShape::Rounded),
        )
        .child(
            CounterBadge::new("counterbadge-example/small")
                .count(8)
                .with_badge_size(BadgeSize::Small),
        )
        .child(
            CounterBadge::new("counterbadge-example/large")
                .count(8)
                .with_badge_size(BadgeSize::Large),
        )
}
