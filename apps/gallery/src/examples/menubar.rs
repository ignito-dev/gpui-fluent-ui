//! The MenuBar page's examples.

use gpui_fluent_ui::component::layout::{Space, stack};
use gpui_fluent_ui::component::{
    MenuBar, MenuBarMenu, MenuItem, MenuList, Sizable as _, Text, shortcut_label,
};
use gpui_fluent_ui::{App, Entity, IntoElement, Keystroke, ParentElement, SharedString, Window};

pub const SOURCE: &str = include_str!("menubar.rs");

/// Resolve `secondary` to Command on macOS and Ctrl elsewhere.
fn shortcut(keys: &str, cx: &App) -> SharedString {
    let os = cx.platform_info().os;
    let keystroke = Keystroke::parse_with_os(keys, os).expect("a keystroke");
    shortcut_label(&keystroke, os)
}

/// Display the chosen command below the menu bar.
fn command(id: &'static str, label: &'static str, said: &Entity<SharedString>) -> MenuItem {
    let said = said.clone();
    MenuItem::new(id, label).on_click(move |_, _, cx| {
        said.update(cx, |said, cx| {
            *said = format!("Ran {label}").into();
            cx.notify();
        })
    })
}

/// Press Alt or F10 to navigate menus, or Alt plus an access key to open one.
pub fn lead(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let said = window.use_keyed_state("menubar-example/said", cx, |_, _| SharedString::default());
    let sidebar = window.use_keyed_state("menubar-example/sidebar", cx, |_, _| true);
    let show_sidebar = *sidebar.read(cx);
    let file = MenuBarMenu::new("menubar-example/file", "File")
        .access_key('f')
        .item(
            command("menubar-example/new", "New", &said)
                .access_key('n')
                .shortcut(shortcut("secondary-n", cx)),
        )
        .item(
            command("menubar-example/open", "Open…", &said)
                .access_key('o')
                .shortcut(shortcut("secondary-o", cx)),
        )
        .item(
            command("menubar-example/save", "Save", &said)
                .access_key('s')
                .shortcut(shortcut("secondary-s", cx)),
        )
        .item(command("menubar-example/share", "Share", &said).access_key('h'))
        .divider()
        .item(command("menubar-example/exit", "Exit", &said).access_key('x'));
    let edit = MenuBarMenu::new("menubar-example/edit", "Edit")
        .access_key('e')
        .item(
            command("menubar-example/undo", "Undo", &said)
                .access_key('u')
                .shortcut(shortcut("secondary-z", cx)),
        )
        .divider()
        .item(
            command("menubar-example/cut", "Cut", &said)
                .access_key('t')
                .shortcut(shortcut("secondary-x", cx)),
        )
        .item(
            command("menubar-example/copy", "Copy", &said)
                .access_key('c')
                .shortcut(shortcut("secondary-c", cx)),
        )
        .item(
            command("menubar-example/paste", "Paste", &said)
                .access_key('p')
                .shortcut(shortcut("secondary-v", cx)),
        )
        .divider()
        .item(command("menubar-example/preferences", "Preferences…", &said).access_key('r'));
    let view = MenuBarMenu::new("menubar-example/view", "View")
        .access_key('v')
        .item(
            MenuItem::new("menubar-example/sidebar", "Show sidebar")
                .access_key('s')
                .checkbox(show_sidebar)
                .on_change(move |checked: &bool, _, cx| {
                    let checked = *checked;
                    sidebar.update(cx, |sidebar, cx| {
                        *sidebar = checked;
                        cx.notify();
                    })
                }),
        )
        .item(
            MenuItem::new("menubar-example/zoom", "Zoom")
                .access_key('z')
                .submenu(
                    MenuList::new()
                        .entry(command("menubar-example/zoom-in", "Zoom in", &said).access_key('i'))
                        .entry(
                            command("menubar-example/zoom-out", "Zoom out", &said).access_key('o'),
                        ),
                ),
        );
    stack(Space::S)
        .child(
            MenuBar::new("menubar-example/bar")
                .menu(file)
                .menu(edit)
                .menu(view),
        )
        .child(
            Text::new(format!(
                "{} Sidebar is {}.",
                said.read(cx),
                if show_sidebar { "shown" } else { "hidden" }
            ))
            .secondary(),
        )
}

/// Collapse the menus behind a single button in narrow windows.
pub fn collapsed(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let said = window.use_keyed_state("menubar-example/collapsed-said", cx, |_, _| {
        SharedString::default()
    });
    let file = MenuBarMenu::new("menubar-example/c-file", "File")
        .access_key('f')
        .item(command("menubar-example/c-new", "New", &said).access_key('n'))
        .item(command("menubar-example/c-open", "Open…", &said).access_key('o'));
    let edit = MenuBarMenu::new("menubar-example/c-edit", "Edit")
        .access_key('e')
        .item(command("menubar-example/c-undo", "Undo", &said).access_key('u'))
        .item(command("menubar-example/c-paste", "Paste", &said).access_key('p'));
    stack(Space::S)
        .child(
            MenuBar::new("menubar-example/collapsed")
                .collapsed(true)
                // Let only the first menu bar handle Alt and F10 for this window.
                .window_keys(false)
                .menu(file)
                .menu(edit),
        )
        .child(Text::new(said.read(cx).clone()).secondary())
}

/// Use a small menu bar when vertical space is limited.
pub fn small(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let said = window.use_keyed_state("menubar-example/small-said", cx, |_, _| {
        SharedString::default()
    });
    let file = MenuBarMenu::new("menubar-example/s-file", "File")
        .access_key('f')
        .item(
            command("menubar-example/s-new", "New", &said)
                .access_key('n')
                .shortcut(shortcut("secondary-n", cx)),
        )
        .item(
            command("menubar-example/s-open", "Open…", &said)
                .access_key('o')
                .shortcut(shortcut("secondary-o", cx)),
        )
        .item(
            command("menubar-example/s-save", "Save", &said)
                .access_key('s')
                .shortcut(shortcut("secondary-s", cx)),
        );
    let edit = MenuBarMenu::new("menubar-example/s-edit", "Edit")
        .access_key('e')
        .item(command("menubar-example/s-undo", "Undo", &said).access_key('u'))
        .item(command("menubar-example/s-cut", "Cut", &said).access_key('t'))
        .item(command("menubar-example/s-copy", "Copy", &said).access_key('c'));
    let view = MenuBarMenu::new("menubar-example/s-view", "View")
        .access_key('v')
        .item(command("menubar-example/s-zoom-in", "Zoom in", &said).access_key('i'))
        .item(command("menubar-example/s-zoom-out", "Zoom out", &said).access_key('o'));
    stack(Space::S)
        .child(
            MenuBar::new("menubar-example/small")
                .small()
                .window_keys(false)
                .menu(file)
                .menu(edit)
                .menu(view),
        )
        .child(Text::new(said.read(cx).clone()).secondary())
}
