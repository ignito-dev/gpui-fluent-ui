//! The MenuButton page's examples.

use gpui_fluent_ui::Styled as _;
use gpui_fluent_ui::component::layout::{Space, row, stack};
use gpui_fluent_ui::component::{Button, ButtonAppearance, Menu, MenuItem, MenuList, Text};
use gpui_fluent_ui::{App, ElementId, Entity, IntoElement, ParentElement, SharedString, Window};

pub const SOURCE: &str = include_str!("menubutton.rs");

/// Report the chosen sort order next to the trigger.
fn sort_by(
    id: impl Into<ElementId>,
    label: &'static str,
    sorted: &Entity<SharedString>,
) -> MenuItem {
    let sorted = sorted.clone();
    MenuItem::new(id, label).on_click(move |_, _, cx| {
        sorted.update(cx, |sorted, cx| {
            *sorted = format!("Sorted {}", label.to_lowercase()).into();
            cx.notify();
        })
    })
}

/// Use the menu chevron to signal that Sort opens a list of choices.
pub fn lead(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let sorted = window.use_keyed_state("menubutton-example/sorted", cx, |_, _| {
        SharedString::new_static("Sorted by due date")
    });
    row(Space::S)
        .flex_wrap()
        .child(
            Menu::new("menubutton-example/menu")
                .trigger(
                    Button::new("menubutton-example/trigger")
                        .label("Sort")
                        .menu_button(),
                )
                .list(
                    MenuList::new()
                        .entry(sort_by("menubutton-example/due", "By due date", &sorted))
                        .entry(sort_by("menubutton-example/name", "By name", &sorted))
                        .entry(sort_by("menubutton-example/owner", "By owner", &sorted)),
                ),
        )
        .child(Text::new(sorted.read(cx).clone()).secondary())
}

/// Share the selected sort order across all five button appearances.
pub fn appearances(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let sorted = window.use_keyed_state("menubutton-example/sorted-by-appearance", cx, |_, _| {
        SharedString::new_static("Sorted by due date")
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
                        SharedString::from(format!("menubutton-example/{label}-{part}"))
                    };
                    Menu::new(id("menu"))
                        .trigger(
                            Button::new(id("trigger"))
                                .with_appearance(appearance)
                                .label(label)
                                .menu_button(),
                        )
                        .list(
                            MenuList::new()
                                .entry(sort_by(id("due"), "By due date", &sorted))
                                .entry(sort_by(id("name"), "By name", &sorted)),
                        )
                }),
            ),
        )
        .child(Text::new(sorted.read(cx).clone()).secondary())
}
