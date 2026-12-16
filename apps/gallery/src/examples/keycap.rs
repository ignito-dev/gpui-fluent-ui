//! The Keycap page's examples.

use gpui_fluent_ui::component::layout::{Space, row, stack};
use gpui_fluent_ui::component::{Keycap, Text, TextRole, chord_label, shortcut_label};
use gpui_fluent_ui::{
    App, IntoElement, Keystroke, OperatingSystem, ParentElement, Styled as _, Window,
};

use crate::layout::FIELD_WIDTH;

pub const SOURCE: &str = include_str!("keycap.rs");

/// Resolve `secondary` to Command on macOS and Ctrl elsewhere.
fn keys(source: &str, cx: &App) -> Keystroke {
    Keystroke::parse_with_os(source, cx.platform_info().os).expect("a keystroke")
}

/// Align shortcuts at the trailing edge of each row.
fn command(name: &'static str, caps: Keycap) -> impl IntoElement {
    row(Space::L)
        .w(FIELD_WIDTH)
        .justify_between()
        .child(Text::new(name))
        .child(caps)
}

/// Display shortcuts and multi-step chords using the current platform’s key
/// names.
pub fn lead(_: &mut Window, cx: &mut App) -> impl IntoElement {
    stack(Space::S)
        .child(command("Save", Keycap::new(keys("secondary-s", cx))))
        .child(command(
            "Export",
            Keycap::new(keys("secondary-shift-e", cx)),
        ))
        .child(command("Find", Keycap::new(keys("secondary-f", cx))))
        .child(command("Zoom in", Keycap::new(keys("secondary-=", cx))))
        .child(command(
            "Reset view",
            Keycap::chord([keys("secondary-k", cx), keys("secondary-0", cx)]),
        ))
}

/// Override the platform to compare modifier names and ordering for one
/// shortcut.
pub fn platforms() -> impl IntoElement {
    let shortcut = || Keystroke::parse("ctrl-alt-shift-cmd-n").expect("a keystroke");
    stack(Space::S)
        .child(command(
            "Windows",
            Keycap::new(shortcut()).with_os(OperatingSystem::Windows),
        ))
        .child(command(
            "macOS",
            Keycap::new(shortcut()).with_os(OperatingSystem::Mac),
        ))
        .child(command(
            "Linux",
            Keycap::new(shortcut()).with_os(OperatingSystem::Linux),
        ))
}

/// Format shortcuts as plain text for tooltips and menu items.
pub fn as_text(_: &mut Window, cx: &mut App) -> impl IntoElement {
    let os = cx.platform_info().os;
    let new_window = shortcut_label(&keys("secondary-n", cx), os);
    let reset = chord_label(&[keys("secondary-k", cx), keys("secondary-0", cx)], os);
    stack(Space::S)
        .child(Text::new(format!("New window ({new_window})")))
        .child(Text::new(format!("Reset view ({reset})")).with_role(TextRole::Caption1))
}
