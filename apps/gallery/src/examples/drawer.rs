//! The Drawer page's examples.

use gpui_fluent_ui::Styled as _;
use gpui_fluent_ui::component::layout::{Space, row, stack};
use gpui_fluent_ui::component::{Button, Drawer, DrawerPlacement, DrawerSize, Switch, Text};
use gpui_fluent_ui::{App, Entity, IntoElement, ParentElement, Window};

pub const SOURCE: &str = include_str!("drawer.rs");

/// Share the open state between the trigger and its drawer.
fn opener(id: &'static str, label: &'static str, open: &Entity<bool>) -> Button {
    let open = open.clone();
    Button::new(id).label(label).on_click(move |_, _, cx| {
        open.update(cx, |open, cx| {
            *open = true;
            cx.notify();
        })
    })
}

/// Write dismissal requests back to the state that controls visibility.
fn drawer(id: &'static str, open: &Entity<bool>, cx: &App) -> Drawer {
    let closing = open.clone();
    Drawer::new(id)
        .open(*open.read(cx))
        .on_open_change(move |is_open: &bool, _, cx| {
            let is_open = *is_open;
            closing.update(cx, |open, cx| {
                *open = is_open;
                cx.notify();
            })
        })
}

/// Apply the switch immediately and close the settings drawer with Done.
pub fn lead(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let open = window.use_keyed_state("drawer-example/open", cx, |_, _| false);
    let weekly = window.use_keyed_state("drawer-example/weekly", cx, |_, _| true);
    let (is_weekly, setting, done) = (*weekly.read(cx), weekly.clone(), open.clone());
    row(Space::S)
        .flex_wrap()
        .child(opener("drawer-example/settings", "Report settings", &open))
        .child(
            drawer("drawer-example/drawer", &open, cx)
                .with_placement(DrawerPlacement::End)
                .title("Report settings")
                .closable(true)
                .child(
                    stack(Space::S)
                        .items_start()
                        .child(Text::new("Choose what the report includes."))
                        .child(
                            Switch::new("drawer-example/weekly-switch")
                                .label("A weekly summary")
                                .checked(is_weekly)
                                .on_change(move |checked: &bool, _, cx| {
                                    let checked = *checked;
                                    setting.update(cx, |weekly, cx| {
                                        *weekly = checked;
                                        cx.notify();
                                    })
                                }),
                        ),
                )
                .action(
                    Button::new("drawer-example/done")
                        .primary()
                        .label("Done")
                        .on_click(move |_, _, cx| {
                            done.update(cx, |open, cx| {
                                *open = false;
                                cx.notify();
                            })
                        }),
                ),
        )
}

/// Open navigation from the start edge and sharing options from the bottom.
pub fn placements(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let start = window.use_keyed_state("drawer-example/start", cx, |_, _| false);
    let bottom = window.use_keyed_state("drawer-example/bottom", cx, |_, _| false);
    row(Space::S)
        .flex_wrap()
        .child(opener(
            "drawer-example/open-start",
            "From the start",
            &start,
        ))
        .child(opener(
            "drawer-example/open-bottom",
            "From the bottom",
            &bottom,
        ))
        .child(
            drawer("drawer-example/start-drawer", &start, cx)
                .with_placement(DrawerPlacement::Start)
                .title("Folders")
                .closable(true)
                .child(Text::new("Inbox, Drafts, Sent.")),
        )
        .child(
            drawer("drawer-example/bottom-drawer", &bottom, cx)
                .with_placement(DrawerPlacement::Bottom)
                .title("Share")
                .closable(true)
                .child(Text::new("Copy a link, or send it to someone.")),
        )
}

/// Compare a small drawer for brief details with a large one for history.
pub fn sizes(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let small = window.use_keyed_state("drawer-example/small", cx, |_, _| false);
    let large = window.use_keyed_state("drawer-example/large", cx, |_, _| false);
    row(Space::S)
        .flex_wrap()
        .child(opener("drawer-example/open-small", "Small", &small))
        .child(opener("drawer-example/open-large", "Large", &large))
        .child(
            drawer("drawer-example/small-drawer", &small, cx)
                .with_drawer_size(DrawerSize::Small)
                .title("Details")
                .closable(true)
                .child(Text::new("Edited yesterday by Ana Lopez.")),
        )
        .child(
            drawer("drawer-example/large-drawer", &large, cx)
                .with_drawer_size(DrawerSize::Large)
                .title("History")
                .closable(true)
                .child(Text::new("Every change to the report, newest first.")),
        )
}
