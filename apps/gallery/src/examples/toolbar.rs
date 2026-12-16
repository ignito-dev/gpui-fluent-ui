//! The Toolbar page's examples.

use gpui_fluent_ui::assets::IconName;
use gpui_fluent_ui::component::layout::{Space, stack};
use gpui_fluent_ui::component::{Text, Toolbar, ToolbarButton, ToolbarDivider, ToolbarGroup};
use gpui_fluent_ui::{App, Entity, IntoElement, ParentElement as _, Window};

pub const SOURCE: &str = include_str!("toolbar.rs");

/// Give each alignment icon an accessible name.
const ALIGNMENTS: [(&str, IconName, &str); 2] = [
    (
        "toolbar-example/left",
        IconName::TextAlignLeft,
        "Align left",
    ),
    (
        "toolbar-example/center",
        IconName::TextAlignCenter,
        "Centre",
    ),
];

/// Group mutually exclusive alignment buttons separately from commands and toggles.
pub fn lead(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let bold = window.use_keyed_state("toolbar-example/bold", cx, |_, _| false);
    let align = window.use_keyed_state("toolbar-example/align", cx, |_, _| 0usize);
    let last = window.use_keyed_state("toolbar-example/last", cx, |_, _| "Nothing yet");
    // Each handler needs its own handle to the shared status.
    let said = |last: &Entity<&'static str>| {
        let last = last.clone();
        move |what: &'static str, cx: &mut App| {
            last.update(cx, |last, cx| {
                *last = what;
                cx.notify();
            })
        }
    };
    let is_bold = *bold.read(cx);
    let aligned = *align.read(cx);
    let done = *last.read(cx);
    stack(Space::S)
        .child(
            Toolbar::new("toolbar-example/editor")
                .accessibility_label("Formatting")
                .child(
                    ToolbarButton::new("toolbar-example/cut")
                        .icon(IconName::Cut)
                        .accessibility_label("Cut")
                        .on_click({
                            let said = said(&last);
                            move |_, _, cx| said("Cut", cx)
                        }),
                )
                .child(
                    ToolbarButton::new("toolbar-example/paste")
                        .icon(IconName::ClipboardPaste)
                        .accessibility_label("Paste")
                        .on_click({
                            let said = said(&last);
                            move |_, _, cx| said("Pasted", cx)
                        }),
                )
                .child(ToolbarDivider::new("toolbar-example/divider-1"))
                .child(
                    ToolbarButton::toggle("toolbar-example/bold", is_bold)
                        .icon(IconName::TextBold)
                        .accessibility_label("Bold")
                        .on_change({
                            let said = said(&last);
                            move |checked, _, cx| {
                                let checked = *checked;
                                bold.update(cx, |bold, cx| {
                                    *bold = checked;
                                    cx.notify();
                                });
                                said(if checked { "Bold on" } else { "Bold off" }, cx);
                            }
                        }),
                )
                .child(ToolbarDivider::new("toolbar-example/divider-2"))
                .child(
                    ToolbarGroup::radio("toolbar-example/alignment")
                        .accessibility_label("Alignment")
                        .children(ALIGNMENTS.iter().enumerate().map(
                            |(index, (id, icon, name))| {
                                let align = align.clone();
                                let said = said(&last);
                                ToolbarButton::radio(*id, aligned == index)
                                    .icon(*icon)
                                    .accessibility_label(*name)
                                    .on_change(move |_, _, cx| {
                                        align.update(cx, |align, cx| {
                                            *align = index;
                                            cx.notify();
                                        });
                                        said(name, cx);
                                    })
                            },
                        )),
                ),
        )
        .child(Text::new(format!("Last: {done}")).secondary())
}

/// Give icon-only tools accessible names when the toolbar has no labels.
pub fn labelled_and_vertical(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let last = window.use_keyed_state("toolbar-example/board-last", cx, |_, _| "Nothing yet");
    let done = *last.read(cx);
    let tool = |id: &'static str, icon: IconName, name: &'static str| {
        let last = last.clone();
        ToolbarButton::new(id).icon(icon).on_click(move |_, _, cx| {
            last.update(cx, |last, cx| {
                *last = name;
                cx.notify();
            })
        })
    };
    stack(Space::M)
        .child(
            Toolbar::new("toolbar-example/board")
                .accessibility_label("Board")
                .child(tool("toolbar-example/new", IconName::Add, "New task").label("New task"))
                .child(tool("toolbar-example/filter", IconName::Filter, "Filter").label("Filter"))
                .child(tool("toolbar-example/sort", IconName::ArrowSort, "Sort").label("Sort")),
        )
        .child(
            Toolbar::new("toolbar-example/side")
                .vertical()
                .accessibility_label("Tools")
                .child(
                    tool("toolbar-example/search", IconName::Search, "Search")
                        .accessibility_label("Search"),
                )
                .child(
                    tool("toolbar-example/settings", IconName::Settings, "Settings")
                        .accessibility_label("Settings"),
                ),
        )
        .child(Text::new(format!("Last: {done}")).secondary())
}
