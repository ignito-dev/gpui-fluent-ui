//! The Tooltip page's examples.

use gpui_fluent_ui::assets::IconName;
use gpui_fluent_ui::component::layout::{Space, row, stack};
use gpui_fluent_ui::component::{
    Button, SurfacePlacement, Text, Tooltip, TooltipAppearance, TooltipRelationship,
};
use gpui_fluent_ui::{App, IntoElement, ParentElement as _, Styled as _, Window};

pub const SOURCE: &str = include_str!("tooltip.rs");

/// Use `TooltipRelationship::Label` to give each icon button an accessible name.
pub fn lead(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let last = window.use_keyed_state("tooltip-example/last", cx, |_, _| "Nothing yet");
    let done = *last.read(cx);
    let tool = |id: &'static str, icon: IconName, name: &'static str| {
        let last = last.clone();
        Tooltip::new((id, 0usize), name)
            .with_relationship(TooltipRelationship::Label)
            .trigger(
                Button::new(id)
                    .subtle()
                    .icon(icon)
                    .on_click(move |_, _, cx| {
                        last.update(cx, |last, cx| {
                            *last = name;
                            cx.notify();
                        })
                    }),
            )
    };
    stack(Space::S)
        .child(
            row(Space::Xs)
                .child(tool("tooltip-example/cut", IconName::Cut, "Cut"))
                .child(tool("tooltip-example/copy", IconName::Copy, "Copy"))
                .child(tool(
                    "tooltip-example/paste",
                    IconName::ClipboardPaste,
                    "Paste",
                ))
                .child(tool("tooltip-example/undo", IconName::ArrowUndo, "Undo")),
        )
        .child(Text::new(format!("Last: {done}")).secondary())
}

/// Use a descriptive tooltip to explain what a labelled button does.
pub fn description(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let last = window.use_keyed_state("tooltip-example/action", cx, |_, _| "Nothing yet");
    let done = *last.read(cx);
    let action = |id: &'static str, label: &'static str, icon| {
        let last = last.clone();
        Button::new(id)
            .icon(icon)
            .label(label)
            .on_click(move |_, _, cx| {
                last.update(cx, |last, cx| {
                    *last = label;
                    cx.notify();
                })
            })
    };
    let actions = row(Space::S)
        .flex_wrap()
        .child(
            Tooltip::new(
                "tooltip-example/share-tip",
                "Anyone with the link can view, not edit",
            )
            .with_placement(SurfacePlacement::Below)
            .with_arrow(true)
            .trigger(action("tooltip-example/share", "Share", IconName::Share)),
        )
        .child(
            Tooltip::new(
                "tooltip-example/archive-tip",
                "Moves the board out of the list",
            )
            .with_appearance(TooltipAppearance::Inverted)
            .with_arrow(true)
            .trigger(action(
                "tooltip-example/archive",
                "Archive",
                IconName::Archive,
            )),
        );
    stack(Space::S)
        .child(actions)
        .child(Text::new(format!("Last: {done}")).secondary())
}
