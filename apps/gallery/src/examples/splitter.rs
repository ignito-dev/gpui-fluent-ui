//! Splitter examples.

use gpui_fluent_ui::component::layout::{Space, stack};
use gpui_fluent_ui::component::{Button, Splitter, Text, TextRole};
use gpui_fluent_ui::theme::ActiveFluentTheme as _;
use gpui_fluent_ui::{App, Hsla, IntoElement, ParentElement, Styled as _, Window, div};

use crate::layout::{PANEL_WIDTH, desktop::SPLITTER_SPECIMEN_ROOM};

pub const SOURCE: &str = include_str!("splitter.rs");

/// Use `on_resize` to keep the file list width in sync with the divider.
pub fn lead(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let width = window.use_keyed_state("splitter-example/width", cx, |_, _| PANEL_WIDTH);
    let current = *width.read(cx);
    let theme = cx.fluent();
    let pane = |label: &'static str, background: Hsla| {
        div()
            .size_full()
            .bg(background)
            .p(Space::M)
            .child(Text::new(label).with_role(TextRole::Body1Strong))
    };
    stack(Space::S)
        .w_full()
        .child(
            div()
                .w_full()
                .h(SPLITTER_SPECIMEN_ROOM.height)
                .rounded(theme.radius.medium)
                .border(theme.stroke.thin)
                .border_color(theme.colors.neutral_stroke_2)
                .overflow_hidden()
                .child(
                    Splitter::new("splitter-example/files")
                        .accessibility_label("Resize file list")
                        .start(pane("Files", theme.colors.neutral_background_2))
                        .end(pane("Preview", theme.colors.neutral_background_1))
                        .start_size(current)
                        .on_resize(move |size, _, cx| {
                            width.update(cx, |width, cx| {
                                *width = *size;
                                cx.notify();
                            })
                        }),
                ),
        )
        .child(Text::new(format!("File list width: {:.0} px", f32::from(current))).secondary())
}

/// `start_fraction` and `on_resize_fraction` keep one number that fits any
/// window size.
pub fn share(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let share = window.use_keyed_state("splitter-example/share", cx, |_, _| 0.3_f32);
    let current = *share.read(cx);
    let theme = cx.fluent();
    stack(Space::S)
        .w_full()
        .child(
            div()
                .w_full()
                .h(SPLITTER_SPECIMEN_ROOM.height)
                .rounded(theme.radius.medium)
                .border(theme.stroke.thin)
                .border_color(theme.colors.neutral_stroke_2)
                .overflow_hidden()
                .child(
                    Splitter::new("splitter-example/mail")
                        .accessibility_label("Resize message list")
                        .start(div().p(Space::M).child(Text::new("Messages")))
                        .end(div().p(Space::M).child(Text::new("Message")))
                        .start_fraction(current)
                        .on_resize_fraction(move |new, _, cx| {
                            share.update(cx, |share, cx| {
                                *share = *new;
                                cx.notify();
                            })
                        }),
                ),
        )
        .child(Text::new(format!("Message list share: {:.0}%", current * 100.)).secondary())
}

/// Focus the divider and use Left or Right to resize the file list.
pub fn direct_focus(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let focus = window.use_keyed_state("files/divider", cx, |_, cx| cx.focus_handle());
    let focus = focus.read(cx).clone();
    let panes = Splitter::new("files")
        .track_focus(&focus)
        .accessibility_label("Resize file list")
        .start(Text::new("Files"))
        .end(Text::new("Preview"));
    stack(Space::S)
        .w_full()
        .child(
            Button::new("resize-files")
                .self_start()
                .label("Focus divider")
                .on_click(move |_, window, cx| focus.focus(window, cx)),
        )
        .child(div().w_full().h(SPLITTER_SPECIMEN_ROOM.height).child(panes))
}
