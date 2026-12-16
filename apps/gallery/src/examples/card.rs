//! The Card page's examples.

use gpui_fluent_ui::assets::{FluentIcon, IconName};
use gpui_fluent_ui::component::layout::{Space, row, stack};
use gpui_fluent_ui::component::{
    Avatar, Button, Card, CardAppearance, CardFooter, CardHeader, CardPreview, Icon, Menu,
    MenuItem, MenuList, Sizable as _, Text, TextRole,
};
use gpui_fluent_ui::{
    App, ClickEvent, Entity, IntoElement, ParentElement, Styled, Window, div,
    prelude::FluentBuilder as _,
};

use showcase_assets::Scene;

use super::pictures;
use crate::layout::{CARD_WIDTH, ICON_SMALL_EDGE, PREVIEW_HEIGHT};

pub const SOURCE: &str = include_str!("card.rs");

/// Place the main actions in the footer below the preview and author details.
pub fn lead(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let author = "Nora Wrenwick";
    let status = window.use_keyed_state("card-example/done", cx, |_, _| "");
    let message = *status.read(cx);
    let card = Card::new("card-example/report")
        .w(CARD_WIDTH)
        .max_w_full()
        .preview(
            CardPreview::new().child(
                div()
                    .h(PREVIEW_HEIGHT)
                    .child(pictures::scene(Scene::ToolWall)),
            ),
        )
        .header(
            CardHeader::new()
                .image(
                    Avatar::new("card-example/author")
                        .name(author)
                        .when_some(pictures::small_portrait(author), Avatar::image),
                )
                .header(Text::new("Tool library").with_role(TextRole::Body1Strong))
                .description(Text::new("Nora Wrenwick, edited yesterday")),
        )
        .footer(
            CardFooter::new()
                .child(
                    Button::new("card-example/open")
                        .primary()
                        .icon(IconName::Open)
                        .label("Open")
                        .on_click(set_status(&status, "Opened the tool library")),
                )
                .child(
                    Button::new("card-example/share")
                        .icon_element(
                            Icon::new(FluentIcon::SHARE_16_REGULAR).with_edge(ICON_SMALL_EDGE),
                        )
                        .label("Share")
                        .on_click(set_status(&status, "Link copied")),
                ),
        );
    stack(Space::S)
        .child(card)
        .when(!message.is_empty(), |this| {
            this.child(Text::new(message).secondary())
        })
}

/// Show feedback for the most recent card action.
fn set_status(
    status: &Entity<&'static str>,
    message: &'static str,
) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    let status = status.clone();
    move |_, _, cx| {
        status.update(cx, |status, cx| {
            *status = message;
            cx.notify();
        })
    }
}

/// Compare the four card surfaces with the same size and heading style.
pub fn appearances() -> impl IntoElement {
    let card = |id: &'static str, appearance, label: &'static str| {
        Card::new(id)
            .with_appearance(appearance)
            .small()
            .header(CardHeader::new().header(Text::new(label).with_role(TextRole::Body1Strong)))
    };
    row(Space::S)
        .flex_wrap()
        .child(card(
            "card-example/filled",
            CardAppearance::Filled,
            "Filled",
        ))
        .child(card(
            "card-example/filled-alternative",
            CardAppearance::FilledAlternative,
            "Filled alternative",
        ))
        .child(card(
            "card-example/outline",
            CardAppearance::Outline,
            "Outline",
        ))
        .child(card(
            "card-example/subtle",
            CardAppearance::Subtle,
            "Subtle",
        ))
}

/// Bind each card to its own selection state so both plans can be selected.
pub fn selectable(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let plan = |key: &'static str,
                name: &'static str,
                description: &'static str,
                window: &mut Window,
                cx: &mut App| {
        let selected = window.use_keyed_state(key, cx, |_, _| key.ends_with("team"));
        let is_selected = *selected.read(cx);
        Card::new(key)
            .selected(is_selected)
            .accessibility_label(name)
            .on_selection_change(move |chosen: &bool, _, cx| {
                let chosen = *chosen;
                selected.update(cx, |selected, cx| {
                    *selected = chosen;
                    cx.notify();
                })
            })
            .header(
                CardHeader::new()
                    .header(Text::new(name).with_role(TextRole::Body1Strong))
                    .description(Text::new(description)),
            )
    };
    row(Space::S)
        .flex_wrap()
        .child(plan("card-example/solo", "Solo", "One person", window, cx))
        .child(plan(
            "card-example/team",
            "Team",
            "Up to ten people",
            window,
            cx,
        ))
}

/// Place the preview beside the file details and group actions in a menu.
pub fn horizontal(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let status = window.use_keyed_state("card-example/file-done", cx, |_, _| "");
    let message = *status.read(cx);
    let item = |id: &'static str, label: &'static str, feedback: &'static str| {
        MenuItem::new(id, label).on_click(set_status(&status, feedback))
    };
    let card = Card::new("card-example/file")
        .horizontal()
        .w(CARD_WIDTH)
        .max_w_full()
        .preview(
            CardPreview::new().child(
                div()
                    .flex_none()
                    .size(PREVIEW_HEIGHT / 2.)
                    .child(pictures::scene(Scene::Glasshouse)),
            ),
        )
        .header(
            CardHeader::new()
                .header(Text::new("Glasshouse.jpg").with_role(TextRole::Body1Strong))
                .description(Text::new("Shared with the garden group"))
                .action(
                    Menu::new("card-example/file-menu")
                        .trigger(
                            Button::new("card-example/more")
                                .transparent()
                                .icon(IconName::MoreHorizontal)
                                .accessibility_label("More actions for Glasshouse.jpg"),
                        )
                        .list(
                            MenuList::new()
                                .entry(item("card-example/download", "Download", "Downloaded"))
                                .entry(item("card-example/rename", "Rename", "Renaming"))
                                .entry(item(
                                    "card-example/remove",
                                    "Remove from the group",
                                    "Removed",
                                )),
                        ),
                ),
        );
    stack(Space::S)
        .child(card)
        .when(!message.is_empty(), |this| {
            this.child(Text::new(message).secondary())
        })
}
