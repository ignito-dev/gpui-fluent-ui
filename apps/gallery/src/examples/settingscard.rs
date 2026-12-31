//! Settings card examples.

use gpui_fluent_ui::component::layout::{Space, stack};
use gpui_fluent_ui::component::{
    Button, FieldValidationState, IconName, Input, InputState, SettingsCard, SettingsExpander,
    Switch,
};
use gpui_fluent_ui::{App, AppContext as _, IntoElement, ParentElement, Styled as _, Window};

use crate::layout::FIELD_WIDTH;
use crate::layout::desktop::SETTINGS_CARD_WIDTH;

pub const SOURCE: &str = include_str!("settingscard.rs");

/// Keep each setting independent when the group closes and reopens.
pub fn lead(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let mut setting = |id: &'static str, title: &'static str, initial: bool| {
        let enabled = window.use_keyed_state(id, cx, |_, _| initial);
        SettingsCard::new(id).title(title).control(
            Switch::new("enabled")
                .accessibility_label(title)
                .checked(*enabled.read(cx))
                .on_change(move |checked, _, cx| {
                    enabled.update(cx, |enabled, cx| {
                        *enabled = *checked;
                        cx.notify();
                    })
                }),
        )
    };
    SettingsExpander::new("settingscard-example/notifications")
        .icon(IconName::Settings)
        .title("Notifications")
        .description("Choose when to receive a notification")
        .default_open(true)
        .item(setting("settingscard-example/mentions", "Mentions", true))
        .item(setting("settingscard-example/replies", "Replies", false))
        .w(SETTINGS_CARD_WIDTH)
        .max_w_full()
}

/// Focus the shortcut, then press Enter to move to the Sound header.
pub fn direct_focus(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let group = window.use_keyed_state("sound/group", cx, |_, cx| cx.focus_handle());
    let group = group.read(cx).clone();
    let sound = window.use_keyed_state("sound/row", cx, |_, cx| cx.focus_handle());
    let sound = sound.read(cx).clone();
    let settings = SettingsExpander::new("sound")
        .title("Sound")
        .track_focus(&group)
        .item(
            SettingsCard::new("output")
                .title("Output device")
                .description("Built-in speakers"),
        );
    let shortcut = SettingsCard::new("sound-shortcut")
        .title("Go to sound settings")
        .track_focus(&sound)
        .on_click(move |_, window, cx| group.focus(window, cx));
    stack(Space::S)
        .w(SETTINGS_CARD_WIDTH)
        .max_w_full()
        .child(
            Button::new("jump-sound")
                .self_start()
                .label("Focus shortcut")
                .on_click(move |_, window, cx| sound.focus(window, cx)),
        )
        .child(shortcut)
        .child(settings)
}

/// Type something other than a number to see the port's error message.
pub fn validation(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let port = window.use_keyed_state("settingscard-example/port-state", cx, |window, cx| {
        cx.new(|cx| InputState::new(window, cx).default_value("smtp"))
    });
    let port = port.read(cx).clone();
    let card = SettingsCard::new("settingscard-example/port")
        .title("Port")
        .description("Where the server listens")
        .field_control(Input::new(&port).w(FIELD_WIDTH))
        .w(SETTINGS_CARD_WIDTH)
        .max_w_full();
    if port.read(cx).value().parse::<u16>().is_ok() {
        card
    } else {
        card.with_validation(FieldValidationState::Error, "Enter a port number.")
    }
}
