//! The Popover page's examples.

use gpui_fluent_ui::component::layout::{Space, row, stack};
use gpui_fluent_ui::component::{
    Button, Popover, PopoverAppearance, Sizable as _, SurfacePlacement, Switch, Text, TextRole,
};
use gpui_fluent_ui::{App, IntoElement, ParentElement, Styled as _, Window};

use crate::layout::PANEL_WIDTH;

pub const SOURCE: &str = include_str!("popover.rs");

/// Let the trigger toggle the popover and store the captions setting separately.
pub fn lead(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let captions = window.use_keyed_state("popover-example/captions", cx, |_, _| true);
    let on = *captions.read(cx);
    Popover::new("popover-example/settings")
        .accessibility_label("Playback settings")
        .with_placement(SurfacePlacement::Below)
        .trigger(Button::new("popover-example/open").label("Playback settings"))
        .child(
            stack(Space::S)
                .w(PANEL_WIDTH)
                .child(Text::new("Playback").with_role(TextRole::Body1Strong))
                .child(
                    Switch::new("popover-example/captions-switch")
                        .label("Captions")
                        .checked(on)
                        .on_change(move |checked, _, cx| {
                            let checked = *checked;
                            captions.update(cx, |captions, cx| {
                                *captions = checked;
                                cx.notify();
                            })
                        }),
                ),
        )
}

/// Point an arrow at the trigger on a brand or inverted popover.
pub fn appearances() -> impl IntoElement {
    let note = |id: &'static str, appearance: PopoverAppearance, label: &'static str| {
        Popover::new(id)
            .accessibility_label(label)
            .with_appearance(appearance)
            .with_arrow(true)
            .with_placement(SurfacePlacement::Above)
            .trigger(Button::new((id, 0usize)).label(label))
            .child(Text::new("Drag a card to another column to move it."))
    };
    row(Space::S)
        .flex_wrap()
        .child(note(
            "popover-example/brand",
            PopoverAppearance::Brand,
            "Brand",
        ))
        .child(note(
            "popover-example/inverted",
            PopoverAppearance::Inverted,
            "Inverted",
        ))
}

/// Share open state with the Done button so it can close the popover.
pub fn controlled(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let open = window.use_keyed_state("popover-example/open-state", cx, |_, _| false);
    let is_open = *open.read(cx);
    let set = move |value: bool, cx: &mut App| {
        open.update(cx, |open, cx| {
            *open = value;
            cx.notify();
        })
    };
    let set = std::rc::Rc::new(set);
    let close = set.clone();
    Popover::new("popover-example/controlled")
        .accessibility_label("Share")
        .small()
        .open(is_open)
        .on_open_change(move |value, _, cx| set(*value, cx))
        .with_placement(SurfacePlacement::After)
        .trigger(Button::new("popover-example/share").label("Share"))
        .child(
            stack(Space::S)
                .child(Text::new("Anyone with the link can view this board."))
                .child(
                    Button::new("popover-example/done")
                        .small()
                        .primary()
                        .label("Done")
                        .on_click(move |_, _, cx| close(false, cx)),
                ),
        )
}
