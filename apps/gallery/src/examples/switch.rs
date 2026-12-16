//! The Switch page's examples.

use gpui_fluent_ui::component::layout::{Space, stack};
use gpui_fluent_ui::component::{Switch, SwitchLabelPosition, Text};
use gpui_fluent_ui::{App, IntoElement, ParentElement, Styled as _, Window};

pub const SOURCE: &str = include_str!("switch.rs");

/// Update the connection message as soon as the switch changes.
pub fn lead(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let on = window.use_keyed_state("switch-example/wifi", cx, |_, _| true);
    let is_on = *on.read(cx);
    stack(Space::S)
        .items_start()
        .child(
            Switch::new("switch-example/wifi-switch")
                .label("Wi-Fi")
                .checked(is_on)
                .on_change(move |checked, _, cx| {
                    let checked = *checked;
                    on.update(cx, |on, cx| {
                        *on = checked;
                        cx.notify();
                    })
                }),
        )
        .child(
            Text::new(if is_on {
                "Connected to Allotment Shed"
            } else {
                "Not connected"
            })
            .secondary(),
        )
}

/// Place labels before or above the switches to suit the settings layout.
pub fn label_positions(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let alerts = window.use_keyed_state("switch-example/alerts", cx, |_, _| false);
    let sounds = window.use_keyed_state("switch-example/sounds", cx, |_, _| true);
    stack(Space::M)
        .items_start()
        .child(
            Switch::new("switch-example/alerts-switch")
                .label("Desktop alerts")
                .with_label_position(SwitchLabelPosition::Before)
                .checked(*alerts.read(cx))
                .on_change(move |checked, _, cx| {
                    let checked = *checked;
                    alerts.update(cx, |alerts, cx| {
                        *alerts = checked;
                        cx.notify();
                    })
                }),
        )
        .child(
            Switch::new("switch-example/sounds-switch")
                .label("Sounds")
                .with_label_position(SwitchLabelPosition::Above)
                .checked(*sounds.read(cx))
                .on_change(move |checked, _, cx| {
                    let checked = *checked;
                    sounds.update(cx, |sounds, cx| {
                        *sounds = checked;
                        cx.notify();
                    })
                }),
        )
}

/// Disable a managed setting and keep a required switch interactive.
pub fn disabled_and_required(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let sharing = window.use_keyed_state("switch-example/sharing", cx, |_, _| false);
    stack(Space::M)
        .items_start()
        .child(
            Switch::new("switch-example/managed")
                .label("Automatic updates, set by your organisation")
                .checked(true)
                .disabled(true),
        )
        .child(
            Switch::new("switch-example/required")
                .label("Share usage data")
                .required(true)
                .checked(*sharing.read(cx))
                .on_change(move |checked, _, cx| {
                    sharing.update(cx, |sharing, cx| {
                        *sharing = *checked;
                        cx.notify();
                    })
                }),
        )
}
