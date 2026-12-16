//! The ContextMenu page's examples.

use gpui_fluent_ui::assets::IconName;
use gpui_fluent_ui::component::layout::{Space, stack};
use gpui_fluent_ui::component::{
    Button, Card, CardHeader, ContextMenu, MenuItem, MenuList, Sizable as _, Text, TextRole,
    shortcut_label,
};
use gpui_fluent_ui::{
    App, IntoElement, Keystroke, OperatingSystem, ParentElement as _, SharedString, Styled as _,
    Window,
};

use crate::layout::{CARD_WIDTH, CONTEXT_FOLDER_HEIGHT, PREVIEW_HEIGHT};

pub const SOURCE: &str = include_str!("contextmenu.rs");

/// Give each file a stable ID independent of its display name.
const FILES: &[(&str, &str)] = &[
    ("budget-file", "Q3 budget.xlsx"),
    ("photos-file", "Holiday photos.zip"),
    ("roadmap-file", "Team roadmap.pdf"),
];

/// Format the shortcut label with the platform’s key names.
fn shortcut(source: &str, os: OperatingSystem) -> SharedString {
    let keystroke = Keystroke::parse_with_os(source, os).expect("a keystroke");
    shortcut_label(&keystroke, os)
}

/// Group sharing options in a submenu and separate Delete with a divider.
fn file_commands(os: OperatingSystem) -> MenuList {
    MenuList::new()
        .entry(MenuItem::new("open", "Open").icon(IconName::Open))
        .entry(
            MenuItem::new("rename", "Rename")
                .icon(IconName::Edit)
                .shortcut(shortcut("f2", os)),
        )
        .entry(
            MenuItem::new("copy-path", "Copy path")
                .icon(IconName::Copy)
                .shortcut(shortcut("secondary-shift-c", os)),
        )
        .entry(
            MenuItem::new("share", "Share")
                .icon(IconName::Share)
                .submenu(
                    MenuList::new()
                        .entry(MenuItem::new("share-mail", "By email"))
                        .entry(MenuItem::new("share-link", "As a link")),
                ),
        )
        .divider()
        .entry(
            MenuItem::new("delete", "Delete")
                .icon(IconName::Delete)
                .shortcut(shortcut("delete", os)),
        )
}

/// Keep unavailable commands such as Paste visible but disabled.
fn folder_commands(os: OperatingSystem) -> MenuList {
    MenuList::new()
        .entry(
            MenuItem::new("new-file", "New file")
                .icon(IconName::Document)
                .shortcut(shortcut("secondary-n", os)),
        )
        .entry(MenuItem::new("new-folder", "New folder").icon(IconName::Folder))
        .divider()
        .entry(
            MenuItem::new("paste", "Paste")
                .icon(IconName::ClipboardPaste)
                .shortcut(shortcut("secondary-v", os))
                .disabled(true),
        )
}

/// Right-click a file or the space around it to compare their menus.
pub fn lead(_: &mut Window, cx: &mut App) -> impl IntoElement {
    let os = cx.platform_info().os;
    let files = FILES.iter().map(|(id, name)| {
        ContextMenu::new(SharedString::from(format!("{id}-menu")))
            .w_full()
            .target(
                Button::new(*id)
                    .subtle()
                    .icon(IconName::Document)
                    .label(*name)
                    .w_full()
                    .justify_start(),
            )
            .list(file_commands(os))
    });
    ContextMenu::new("folder-menu")
        .target(
            Card::new("folder")
                .w(CARD_WIDTH)
                .h(CONTEXT_FOLDER_HEIGHT)
                .header(
                    CardHeader::new()
                        .header(Text::new("Documents").with_role(TextRole::Body1Strong)),
                )
                .child(stack(Space::Xxs).w_full().children(files)),
        )
        .list(folder_commands(os))
}

/// Tab to the file and press Shift+F10 or the Menu key to open its menu.
pub fn from_the_keyboard(_: &mut Window, cx: &mut App) -> impl IntoElement {
    let os = cx.platform_info().os;
    ContextMenu::new("roadmap-menu")
        .target(
            Button::new("roadmap")
                .icon(IconName::Document)
                .label("Team roadmap.pdf"),
        )
        .list(file_commands(os))
}

/// Right-click anywhere in the document to open the menu at the pointer.
pub fn document(_: &mut Window, cx: &mut App) -> impl IntoElement {
    let os = cx.platform_info().os;
    ContextMenu::new("document-menu")
        .size_full()
        .min_h(PREVIEW_HEIGHT)
        .target(
            stack(Space::Xs)
                .size_full()
                .p(Space::L)
                .child(Text::new("Holiday album").with_role(TextRole::Body1Strong))
                .child(Text::new("Right-click anywhere here.").with_role(TextRole::Caption1)),
        )
        .list(file_commands(os))
}

/// Pair small file buttons with compact context menus in a dense folder view.
pub fn small(_: &mut Window, cx: &mut App) -> impl IntoElement {
    let os = cx.platform_info().os;
    let files = FILES.iter().map(|(id, name)| {
        ContextMenu::new(SharedString::from(format!("small-{id}-menu")))
            .small()
            .w_full()
            .target(
                Button::new(SharedString::from(format!("small-{id}")))
                    .subtle()
                    .small()
                    .icon(IconName::Document)
                    .label(*name)
                    .w_full()
                    .justify_start(),
            )
            .list(file_commands(os))
    });
    ContextMenu::new("small-folder-menu")
        .small()
        .target(
            Card::new("small-folder")
                .w(CARD_WIDTH)
                .h(CONTEXT_FOLDER_HEIGHT)
                .header(
                    CardHeader::new()
                        .header(Text::new("Documents (small)").with_role(TextRole::Body1Strong)),
                )
                .child(stack(Space::Xxs).w_full().children(files)),
        )
        .list(folder_commands(os))
}
