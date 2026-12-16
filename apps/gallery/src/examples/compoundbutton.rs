//! The CompoundButton page's examples.

use gpui_fluent_ui::assets::IconName;
use gpui_fluent_ui::component::layout::{Space, row, stack};
use gpui_fluent_ui::component::{ButtonAppearance, CompoundButton, Text};
use gpui_fluent_ui::{
    App, ClickEvent, IntoElement, ParentElement, SharedString, Styled as _, Window,
};

pub const SOURCE: &str = include_str!("compoundbutton.rs");

/// Use the second line to explain what each starting option does.
pub fn lead(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let started = window.use_keyed_state("compoundbutton-example/started", cx, |_, _| {
        SharedString::new_static("Nothing started yet")
    });
    let start = |id: &'static str, label: &'static str| {
        let started = started.clone();
        move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
            started.update(cx, |started, cx| {
                *started = format!("Started: {label} ({id})").into();
                cx.notify();
            })
        }
    };
    stack(Space::S)
        .items_start()
        .child(
            row(Space::S)
                .flex_wrap()
                .child(
                    CompoundButton::new("compoundbutton-example/blank")
                        .primary()
                        .icon(IconName::Document)
                        .label("Blank plan")
                        .secondary_content("Start with an empty board")
                        .on_click(start("blank", "Blank plan")),
                )
                .child(
                    CompoundButton::new("compoundbutton-example/template")
                        .icon(IconName::Board)
                        .label("From a template")
                        .secondary_content("Pick one of your saved boards")
                        .on_click(start("template", "From a template")),
                ),
        )
        .child(Text::new(started.read(cx).clone()).secondary())
}

/// Compare the five appearances with the same icon and supporting text.
pub fn appearances(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let opened = window.use_keyed_state("compoundbutton-example/opened", cx, |_, _| {
        SharedString::new_static("No folder opened yet")
    });
    stack(Space::S)
        .child(
            row(Space::S).flex_wrap().children(
                [
                    ("Secondary", ButtonAppearance::Secondary),
                    ("Primary", ButtonAppearance::Primary),
                    ("Outline", ButtonAppearance::Outline),
                    ("Subtle", ButtonAppearance::Subtle),
                    ("Transparent", ButtonAppearance::Transparent),
                ]
                .map(|(label, appearance)| {
                    let opened = opened.clone();
                    CompoundButton::new(SharedString::from(format!(
                        "compoundbutton-example/{label}"
                    )))
                    .with_appearance(appearance)
                    .icon(IconName::Folder)
                    .selected_icon(IconName::FolderFilled)
                    .label(label)
                    .secondary_content("Opens a folder")
                    .on_click(move |_, _, cx| {
                        opened.update(cx, |opened, cx| {
                            *opened = format!("Opened from {label}").into();
                            cx.notify();
                        })
                    })
                }),
            ),
        )
        .child(Text::new(opened.read(cx).clone()).secondary())
}
