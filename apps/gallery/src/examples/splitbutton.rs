//! The SplitButton page's examples.

use gpui_fluent_ui::component::layout::{Space, row, stack};
use gpui_fluent_ui::component::{ButtonAppearance, Menu, MenuItem, MenuList, SplitButton, Text};
use gpui_fluent_ui::{App, Entity, IntoElement, ParentElement, SharedString, Styled as _, Window};

pub const SOURCE: &str = include_str!("splitbutton.rs");

/// Report which save option the user selected.
fn save_as(id: &'static str, label: &'static str, saved: &Entity<SharedString>) -> MenuItem {
    let saved = saved.clone();
    MenuItem::new(id, label).on_click(move |_, _, cx| {
        saved.update(cx, |saved, cx| {
            *saved = format!("{label}: done").into();
            cx.notify();
        })
    })
}

/// Keep Save on the main button and put alternative actions in the menu.
pub fn lead(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let saved = window.use_keyed_state("splitbutton-example/saved", cx, |_, _| {
        SharedString::new_static("Not saved yet")
    });
    let on_save = saved.clone();
    row(Space::S)
        .flex_wrap()
        .child(
            Menu::new("splitbutton-example/menu")
                .trigger(
                    SplitButton::new("splitbutton-example/trigger")
                        .primary()
                        .label("Save")
                        .menu_accessibility_label("More ways to save")
                        .on_click(move |_, _, cx| {
                            on_save.update(cx, |saved, cx| {
                                *saved = "Saved".into();
                                cx.notify();
                            })
                        }),
                )
                .list(
                    MenuList::new()
                        .entry(save_as("splitbutton-example/copy", "Save a copy", &saved))
                        .entry(save_as(
                            "splitbutton-example/template",
                            "Save as template",
                            &saved,
                        )),
                ),
        )
        .child(Text::new(saved.read(cx).clone()).secondary())
}

/// Give each split button a distinct menu label and report which action ran.
pub fn appearances(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let saved = window.use_keyed_state("splitbutton-example/saved-by-appearance", cx, |_, _| {
        SharedString::new_static("Not saved yet")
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
                    let id = |part: &str| {
                        SharedString::from(format!("splitbutton-example/{label}-{part}"))
                    };
                    let on_save = saved.clone();
                    let copy = saved.clone();
                    Menu::new(id("menu"))
                        .trigger(
                            SplitButton::new(id("trigger"))
                                .with_appearance(appearance)
                                .label(label)
                                .menu_accessibility_label(format!("More ways to save, {label}"))
                                .on_click(move |_, _, cx| {
                                    on_save.update(cx, |saved, cx| {
                                        *saved = format!("Saved from {label}").into();
                                        cx.notify();
                                    })
                                }),
                        )
                        .list(MenuList::new().entry(
                            MenuItem::new(id("copy"), "Save a copy").on_click(move |_, _, cx| {
                                copy.update(cx, |saved, cx| {
                                    *saved = format!("Copy saved from {label}").into();
                                    cx.notify();
                                })
                            }),
                        ))
                }),
            ),
        )
        .child(Text::new(saved.read(cx).clone()).secondary())
}
