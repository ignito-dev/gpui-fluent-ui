//! The Menu page's examples.

use gpui_fluent_ui::Styled as _;
use gpui_fluent_ui::assets::IconName;
use gpui_fluent_ui::component::layout::{Space, row};
use gpui_fluent_ui::component::{
    Button, Menu, MenuItem, MenuList, Sizable as _, Text, shortcut_label,
};
use gpui_fluent_ui::{
    App, Entity, IntoElement, Keystroke, ParentElement, Pixels, SharedString, Window,
};

pub const SOURCE: &str = include_str!("menu.rs");

/// Format shortcut hints using the platform’s modifier keys.
fn shortcut(keys: &str, cx: &App) -> SharedString {
    let os = cx.platform_info().os;
    let key = Keystroke::parse_with_os(keys, os).expect("a menu shortcut");
    shortcut_label(&key, os)
}

/// Display the chosen command beside its menu.
fn item(id: &'static str, label: &'static str, said: &Entity<SharedString>) -> MenuItem {
    let said = said.clone();
    MenuItem::new(id, label).on_click(move |_, _, cx| {
        said.update(cx, |said, cx| {
            *said = format!("Chose {label}").into();
            cx.notify();
        })
    })
}

/// Group related commands and separate Delete from the other actions.
pub fn lead(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let said = window.use_keyed_state("menu-example/said", cx, |_, _| SharedString::default());
    row(Space::S)
        .flex_wrap()
        .child(
            Menu::new("menu-example/menu")
                .trigger(Button::new("menu-example/trigger").label("Report"))
                .list(
                    MenuList::new()
                        .entry(
                            item("menu-example/open", "Open", &said)
                                .icon(IconName::Open)
                                .shortcut(shortcut("secondary-o", cx)),
                        )
                        .entry(
                            item("menu-example/copy", "Copy", &said)
                                .icon(IconName::Copy)
                                .shortcut(shortcut("secondary-c", cx)),
                        )
                        .entry(item("menu-example/share", "Share", &said).icon(IconName::Share))
                        .divider()
                        .entry(item("menu-example/delete", "Delete", &said).icon(IconName::Delete)),
                ),
        )
        .child(Text::new(said.read(cx).clone()).secondary())
}

/// Use a checkbox for the ruler and radio items for mutually exclusive zoom
/// levels.
pub fn choices(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let ruler = window.use_keyed_state("menu-example/ruler", cx, |_, _| true);
    let zoom = window.use_keyed_state("menu-example/zoom", cx, |_, _| 100_u32);
    let (shows_ruler, level) = (*ruler.read(cx), *zoom.read(cx));
    let zoom_item = |id: &'static str, percent: u32| {
        let zoom = zoom.clone();
        MenuItem::new(id, format!("{percent}%"))
            .radio(level == percent)
            .on_change(move |_, _, cx| {
                zoom.update(cx, |zoom, cx| {
                    *zoom = percent;
                    cx.notify();
                })
            })
    };
    row(Space::S)
        .flex_wrap()
        .child(
            Menu::new("menu-example/view")
                .trigger(Button::new("menu-example/view-trigger").label("View"))
                .list(
                    MenuList::new()
                        .entry(
                            MenuItem::new("menu-example/ruler-item", "Ruler")
                                .checkbox(shows_ruler)
                                .on_change(move |checked: &bool, _, cx| {
                                    let checked = *checked;
                                    ruler.update(cx, |ruler, cx| {
                                        *ruler = checked;
                                        cx.notify();
                                    })
                                }),
                        )
                        .divider()
                        .header("Zoom")
                        .entry(zoom_item("menu-example/zoom-50", 50))
                        .entry(zoom_item("menu-example/zoom-100", 100))
                        .entry(zoom_item("menu-example/zoom-200", 200)),
                ),
        )
        .child(
            Text::new(format!(
                "Ruler {}, zoom {level}%",
                if shows_ruler { "shown" } else { "hidden" }
            ))
            .secondary(),
        )
}

/// Group export formats in a submenu and explain why Print is disabled.
pub fn submenu(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let said = window.use_keyed_state("menu-example/sub-said", cx, |_, _| SharedString::default());
    row(Space::S)
        .flex_wrap()
        .child(
            Menu::new("menu-example/file")
                .trigger(Button::new("menu-example/file-trigger").label("File"))
                .list(
                    MenuList::new()
                        .entry(item("menu-example/new", "New", &said))
                        .entry(
                            MenuItem::new("menu-example/export", "Export").submenu(
                                MenuList::new()
                                    .entry(item("menu-example/pdf", "PDF", &said))
                                    .entry(item("menu-example/csv", "CSV", &said)),
                            ),
                        )
                        .entry(
                            MenuItem::new("menu-example/print", "Print")
                                .sub_text("No printer is set up")
                                .disabled(true),
                        ),
                ),
        )
        .child(Text::new(said.read(cx).clone()).secondary())
}

/// Render the menu list directly for commands that should always be visible.
pub fn in_place(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let said = window.use_keyed_state("menu-example/in-place-said", cx, |_, _| {
        SharedString::default()
    });
    row(Space::S)
        .items_start()
        .flex_wrap()
        .child(
            MenuList::new()
                .with_id("menu-example/in-place")
                .accessibility_label("Arrange")
                .has_icons(true)
                .entry(item("menu-example/front", "Bring to front", &said).icon(IconName::ArrowUp))
                .entry(item("menu-example/back", "Send to back", &said).icon(IconName::ArrowDown))
                .divider()
                .entry(item("menu-example/group", "Group", &said)),
        )
        .child(Text::new(said.read(cx).clone()).secondary())
}

/// Set the gap between the rows of a menu. A small menu has 2px by default, and
/// none in an application that is small throughout.
pub fn row_gap(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let said = window.use_keyed_state("menu-example/gap-said", cx, |_, _| SharedString::default());
    let list = || {
        MenuList::new()
            .entry(item("menu-example/gap-undo", "Undo", &said))
            .entry(item("menu-example/gap-redo", "Redo", &said))
            .divider()
            .entry(item("menu-example/gap-find", "Find", &said))
    };
    let menu = |id: &'static str, label: &'static str, list: MenuList| {
        Menu::new(id)
            .small()
            .trigger(
                Button::new(SharedString::from(format!("{id}/trigger")))
                    .small()
                    .label(label),
            )
            .list(list)
    };
    row(Space::S)
        .flex_wrap()
        .child(menu("menu-example/gap-default", "Default gap", list()))
        .child(menu(
            "menu-example/gap-none",
            "No gap",
            list().with_row_gap(Pixels::ZERO),
        ))
        .child(Text::new(said.read(cx).clone()).secondary())
}

/// Match a compact trigger with a small menu.
pub fn small(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let said = window.use_keyed_state("menu-example/small-said", cx, |_, _| {
        SharedString::default()
    });
    row(Space::S)
        .flex_wrap()
        .child(
            Menu::new("menu-example/small-menu")
                .small()
                .trigger(
                    Button::new("menu-example/small-trigger")
                        .small()
                        .label("Compact"),
                )
                .list(
                    MenuList::new()
                        .has_icons(true)
                        .entry(
                            item("menu-example/small-open", "Open", &said)
                                .icon(IconName::Open)
                                .shortcut(shortcut("secondary-o", cx)),
                        )
                        .entry(
                            item("menu-example/small-copy", "Copy", &said)
                                .icon(IconName::Copy)
                                .shortcut(shortcut("secondary-c", cx)),
                        )
                        .divider()
                        .entry(
                            item("menu-example/small-delete", "Delete", &said)
                                .icon(IconName::Delete),
                        ),
                ),
        )
        .child(Text::new(said.read(cx).clone()).secondary())
}

/// In a low window, rest the pointer on an arrow to scroll by command.
pub fn long(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let said = window.use_keyed_state("menu-example/long-said", cx, |_, _| SharedString::default());
    let recent = [
        "Quarterly report",
        "Launch schedule",
        "Design review",
        "Team directory",
        "Meeting notes",
        "Travel expenses",
        "Hiring plan",
        "Research summary",
        "Project budget",
        "Product roadmap",
        "Release checklist",
        "Office locations",
        "Training guide",
        "Feedback survey",
        "Customer interviews",
        "Brand guidelines",
        "Annual report",
        "Conference agenda",
        "Equipment list",
        "Workshop notes",
    ];
    let files = recent.into_iter().enumerate().map(|(i, name)| {
        let said = said.clone();
        MenuItem::new(("recent", i), name)
            .icon(IconName::Document)
            .on_click(move |_, _, cx| {
                said.update(cx, |said, cx| {
                    *said = format!("Opened {name}").into();
                    cx.notify();
                });
            })
    });
    row(Space::S)
        .flex_wrap()
        .child(
            Menu::new("menu-example/long")
                .trigger(Button::new("menu-example/long-trigger").label("Open recent"))
                .list(
                    MenuList::new()
                        .entry(
                            MenuItem::new("menu-example/places", "Open from")
                                .icon(IconName::Open)
                                .submenu(
                                    MenuList::new()
                                        .entry(item("menu-example/device", "This device", &said))
                                        .entry(item("menu-example/shared", "Shared folder", &said)),
                                ),
                        )
                        .divider()
                        .entries(files)
                        .divider()
                        .entry(
                            item("menu-example/clear", "Clear recent files", &said)
                                .icon(IconName::Delete),
                        ),
                ),
        )
        .child(Text::new(said.read(cx).clone()).secondary())
}
