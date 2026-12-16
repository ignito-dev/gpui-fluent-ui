//! The Overflow page's examples.

use gpui_fluent_ui::assets::IconName;
use gpui_fluent_ui::component::layout::{Space, stack};
use gpui_fluent_ui::component::{Button, Menu, MenuItem, Overflow, OverflowItem, Text};
use gpui_fluent_ui::{
    App, ElementId, Entity, IntoElement, ParentElement as _, Styled as _, Window,
};

use crate::layout::OVERFLOW_WIDTH;

pub const SOURCE: &str = include_str!("overflow.rs");

/// Share action IDs and labels between the toolbar and menu.
const ACTIONS: [(&str, &str, IconName); 5] = [
    ("overflow-example/new", "New task", IconName::Add),
    ("overflow-example/share", "Share", IconName::Share),
    ("overflow-example/pin", "Pin", IconName::Pin),
    ("overflow-example/copy", "Copy link", IconName::Copy),
    ("overflow-example/delete", "Delete", IconName::Delete),
];

/// Update the same status for both ways of invoking an action.
fn ran(last: &Entity<&'static str>, label: &'static str, cx: &mut App) {
    last.update(cx, |last, cx| {
        *last = label;
        cx.notify();
    })
}

/// Use hidden item IDs to reuse toolbar actions in the overflow menu.
pub fn lead(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let last = window.use_keyed_state("overflow-example/last", cx, |_, _| "Nothing yet");
    let done = *last.read(cx);
    let menu_last = last.clone();
    let overflow = ACTIONS.iter().fold(
        Overflow::new("overflow-example/bar").accessibility_label("Board actions"),
        |overflow, (id, label, icon)| {
            let last = last.clone();
            overflow.item(OverflowItem::new(
                *id,
                Button::new(*id)
                    .subtle()
                    .icon(*icon)
                    .label(*label)
                    .on_click(move |_, _, cx| ran(&last, label, cx)),
            ))
        },
    );
    stack(Space::S)
        .child(
            overflow
                .menu(move |hidden| {
                    let items = hidden.iter().filter_map(|hidden| {
                        let (id, label, _) = ACTIONS
                            .iter()
                            .find(|(id, _, _)| ElementId::from(*id) == *hidden)?;
                        let last = menu_last.clone();
                        Some(
                            MenuItem::new(*id, *label)
                                .on_click(move |_, _, cx| ran(&last, label, cx)),
                        )
                    });
                    Menu::new("overflow-example/menu")
                        .trigger(
                            Button::new("overflow-example/more")
                                .subtle()
                                .icon(IconName::MoreHorizontal)
                                .accessibility_label(format!("{} more actions", hidden.len())),
                        )
                        .entries(items)
                        .into_any_element()
                })
                .w(OVERFLOW_WIDTH)
                .max_w_full(),
        )
        .child(Text::new(format!("Last: {done}")).secondary())
}
