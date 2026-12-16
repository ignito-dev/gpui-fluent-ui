//! The TeachingPopover page's examples.

use gpui_fluent_ui::component::layout::{Space, row, stack};
use gpui_fluent_ui::component::{
    Button, TeachingPage, TeachingPopover, TeachingPopoverMedia, Text,
};
use gpui_fluent_ui::{App, IntoElement, ParentElement, Styled, Window};
use showcase_assets::Scene;

use super::pictures;

pub const SOURCE: &str = include_str!("teachingpopover.rs");

/// Record the primary action and let the secondary action dismiss the tip.
pub fn lead(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let learned = window.use_keyed_state("teachingpopover-example/learned", cx, |_, _| false);
    let shown = *learned.read(cx);
    stack(Space::S)
        .items_start()
        .child(
            TeachingPopover::new("teachingpopover-example/tip")
                .trigger(Button::new("teachingpopover-example/board").label("Board view"))
                .header("New")
                .media(
                    pictures::scene(Scene::ToolWall),
                    TeachingPopoverMedia::Short,
                )
                .title("Plan by the week")
                .child("Board view lays out a week of tasks side by side.")
                .primary_action("Show me", move |_, _, cx| {
                    learned.update(cx, |learned, cx| {
                        *learned = true;
                        cx.notify();
                    })
                })
                .secondary_action("Not now", |_, _, _| {}),
        )
        .child(
            Text::new(if shown {
                "Board view was shown."
            } else {
                "Board view has not been shown."
            })
            .secondary(),
        )
}

/// Store the active page as the tour advances and reset it on Finish.
pub fn tour(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let shown = window.use_keyed_state("teachingpopover-example/page", cx, |_, _| 0usize);
    let page = *shown.read(cx);
    let tip =
        |title: &'static str, text: &'static str| TeachingPage::new().title(title).child(text);
    row(Space::M).child(
        TeachingPopover::new("teachingpopover-example/tour")
            .trigger(Button::new("teachingpopover-example/start").label("Take the tour"))
            .header("Getting started")
            .pages([
                tip("Add a task", "Type in the box at the top and press Enter."),
                tip("Set a date", "Choose a day for a task from its menu."),
                tip("Share a plan", "Invite the team from the Share button."),
            ])
            .with_active_page(page)
            .on_page_change({
                let shown = shown.clone();
                move |page, _, cx| {
                    let page = *page;
                    shown.update(cx, |shown, cx| {
                        *shown = page;
                        cx.notify();
                    })
                }
            })
            .on_finish(move |_, _, cx| {
                shown.update(cx, |shown, cx| {
                    *shown = 0;
                    cx.notify();
                })
            }),
    )
}
