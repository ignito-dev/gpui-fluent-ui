//! The MessageBar page's examples.

use gpui_fluent_ui::component::layout::{Space, stack};
use gpui_fluent_ui::component::{
    Button, MessageBar, MessageBarIntent, MessageBarLayout, Sizable as _,
};
use gpui_fluent_ui::{App, ClickEvent, IntoElement, ParentElement, Styled as _, Window};

pub const SOURCE: &str = include_str!("messagebar.rs");

/// Move focus to the restore button when the warning is dismissed.
pub fn lead(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let shown = window.use_keyed_state("messagebar-example/shown", cx, |_, _| true);
    let renewed = window.use_keyed_state("messagebar-example/renewed", cx, |_, _| false);
    let renew_focus = window.use_keyed_state("messagebar-example/renew-focus", cx, |_, cx| {
        cx.focus_handle()
    });
    let show_focus = window.use_keyed_state("messagebar-example/show-focus", cx, |_, cx| {
        cx.focus_handle()
    });
    let renew_focus = renew_focus.read(cx).clone();
    let show_focus = show_focus.read(cx).clone();
    if !*shown.read(cx) {
        return Button::new("messagebar-example/show")
            .track_focus(&show_focus)
            .label("Show the message again")
            .on_click(move |_, window, cx| {
                shown.update(cx, |shown, cx| {
                    *shown = true;
                    cx.notify();
                });
                renewed.update(cx, |renewed, cx| {
                    *renewed = false;
                    cx.notify();
                });
                window.focus(&renew_focus, cx);
            })
            .into_any_element();
    }
    let hide = move |_: &ClickEvent, window: &mut Window, cx: &mut App| {
        shown.update(cx, |shown, cx| {
            *shown = false;
            cx.notify();
        });
        window.focus(&show_focus, cx);
    };
    let is_renewed = *renewed.read(cx);
    let (intent, title, body, label) = if is_renewed {
        (
            MessageBarIntent::Success,
            "Renewed",
            "Your subscription runs until June next year.",
            "Renewed",
        )
    } else {
        (
            MessageBarIntent::Warning,
            "Renew soon",
            "Your subscription ends in 3 days.",
            "Renew",
        )
    };
    MessageBar::new("messagebar-example/subscription", body)
        .with_intent(intent)
        .title(title)
        .action(
            Button::new("messagebar-example/renew")
                .track_focus(&renew_focus)
                .small()
                .label(label)
                .disabled_focusable(is_renewed)
                .on_click(move |_, _, cx| {
                    renewed.update(cx, |renewed, cx| {
                        *renewed = true;
                        cx.notify();
                    })
                }),
        )
        .on_dismiss(hide)
        .w_full()
        .into_any_element()
}

/// Match the message intent to the outcome and explain how to recover from
/// errors.
pub fn intents() -> impl IntoElement {
    stack(Space::S)
        .w_full()
        .child(MessageBar::new(
            "messagebar-example/info",
            "Editing is turned off while the file syncs.",
        ))
        .child(
            MessageBar::new("messagebar-example/success", "Your changes are saved.")
                .with_intent(MessageBarIntent::Success),
        )
        .child(
            MessageBar::new(
                "messagebar-example/warning",
                "Two people are editing this file.",
            )
            .with_intent(MessageBarIntent::Warning),
        )
        .child(
            MessageBar::new(
                "messagebar-example/error",
                "The file could not be saved. Check your connection.",
            )
            .with_intent(MessageBarIntent::Error),
        )
}

/// Put the main issue in the title and the supporting details on separate
/// lines.
pub fn multiline() -> impl IntoElement {
    MessageBar::new(
        "messagebar-example/multiline",
        "Four pictures in this document have no description. A screen reader \
         says only \"image\" for each of them.",
    )
    .with_layout(MessageBarLayout::Multiline)
    .title("Missing descriptions")
    .w_full()
}
