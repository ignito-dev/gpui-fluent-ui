//! The Dialog page's examples.

use gpui_fluent_ui::Styled as _;
use gpui_fluent_ui::component::layout::{Space, row};
use gpui_fluent_ui::component::{Button, Dialog, DialogHandle, Input, InputState, Text};
use gpui_fluent_ui::{App, IntoElement, ParentElement, SharedString, Window};

pub const SOURCE: &str = include_str!("dialog.rs");

/// Name the project and describe the consequences before asking for
/// confirmation.
pub fn lead(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let handle = window
        .use_keyed_state("dialog-example/handle", cx, |_, _| DialogHandle::new(false))
        .read(cx)
        .clone();
    let deleted = window.use_keyed_state("dialog-example/deleted", cx, |_, _| false);
    let is_deleted = *deleted.read(cx);
    let (open, cancel, close) = (handle.clone(), handle.clone(), handle.clone());
    row(Space::S)
        .flex_wrap()
        .child(
            Button::new("dialog-example/open")
                .label("Delete project\u{2026}")
                .disabled(is_deleted)
                .on_click(move |_, window, cx| open.open(window, cx)),
        )
        .child(Text::new(if is_deleted { "Project deleted" } else { "" }).secondary())
        .child(
            Dialog::new("dialog-example/dialog", &handle)
                .title("Delete \u{201c}Quarterly report\u{201d}?")
                .description(
                    "Deleting this project also deletes its 12 tasks. You can’t undo this action.",
                )
                .action(
                    Button::new("dialog-example/cancel")
                        .label("Cancel")
                        .on_click(move |_, window, cx| cancel.close(window, cx)),
                )
                .action(
                    Button::new("dialog-example/delete")
                        .primary()
                        .label("Delete")
                        .on_click(move |_, window, cx| {
                            deleted.update(cx, |deleted, cx| {
                                *deleted = true;
                                cx.notify();
                            });
                            close.close(window, cx);
                        }),
                ),
        )
}

/// Name the close button in the language of the dialog.
pub fn closable(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let handle = window
        .use_keyed_state("dialog-example/about-handle", cx, |_, _| {
            DialogHandle::new(false)
        })
        .read(cx)
        .clone();
    let (open, done) = (handle.clone(), handle.clone());
    row(Space::S)
        .flex_wrap()
        .child(
            Button::new("dialog-example/about")
                .label("Acerca del informe")
                .on_click(move |_, window, cx| open.open(window, cx)),
        )
        .child(
            Dialog::new("dialog-example/about-dialog", &handle)
                .title("Acerca del informe")
                .description(
                    "Incluye las tareas cerradas entre el 1 de julio y el 30 de septiembre.",
                )
                .closable(true)
                .close_label("Cerrar")
                .action(
                    Button::new("dialog-example/done")
                        .primary()
                        .label("Aceptar")
                        .on_click(move |_, window, cx| done.close(window, cx)),
                ),
        )
}

/// Use Enter to save a nonempty name unless another action has focus.
pub fn default_action(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let handle = window
        .use_keyed_state("dialog-example/rename-handle", cx, |_, _| {
            DialogHandle::new(false)
        })
        .read(cx)
        .clone();
    let saved = window.use_keyed_state("dialog-example/rename-saved", cx, |_, _| {
        SharedString::from("Quarterly report")
    });
    let input = window.use_keyed_state("dialog-example/rename-input", cx, |window, cx| {
        InputState::new(window, cx).default_value("Quarterly report")
    });
    let current = saved.read(cx).clone();
    let empty = input.read(cx).value().trim().is_empty();
    let (open, cancel, save) = (handle.clone(), handle.clone(), handle.clone());
    row(Space::S)
        .flex_wrap()
        .child(
            Button::new("dialog-example/rename-open")
                .label("Rename\u{2026}")
                .on_click(move |_, window, cx| open.open(window, cx)),
        )
        .child(Text::new(current).secondary())
        .child(
            Dialog::new("dialog-example/rename-dialog", &handle)
                .title("Rename project")
                .child(
                    Input::new(&input)
                        .id("dialog-example/rename-field")
                        .accessibility_label("Project name")
                        .w_full(),
                )
                .action(
                    Button::new("dialog-example/rename-cancel")
                        .label("Cancel")
                        .on_click(move |_, window, cx| cancel.close(window, cx)),
                )
                .default_action(
                    Button::new("dialog-example/rename-save")
                        .primary()
                        .label("Save")
                        .disabled(empty)
                        .on_click(move |_, window, cx| {
                            let next = input.read(cx).value();
                            saved.update(cx, |saved, cx| {
                                *saved = next;
                                cx.notify();
                            });
                            save.close(window, cx);
                        }),
                ),
        )
}

/// Keep the page counter interactive while the inspector is open.
pub fn non_modal(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let handle = window
        .use_keyed_state("dialog-example/non-modal-handle", cx, |_, _| {
            DialogHandle::new(false)
        })
        .read(cx)
        .clone();
    let count = window.use_keyed_state("dialog-example/non-modal-count", cx, |_, _| 0usize);
    let current = *count.read(cx);
    let (open, close) = (handle.clone(), handle.clone());
    row(Space::S)
        .flex_wrap()
        .child(
            Button::new("dialog-example/non-modal-open")
                .label("Open non-modal\u{2026}")
                .on_click(move |_, window, cx| open.open(window, cx)),
        )
        .child(
            Button::new("dialog-example/non-modal-bump")
                .label(format!("Page clicks: {current}"))
                .on_click(move |_, _, cx| {
                    count.update(cx, |count, cx| {
                        *count += 1;
                        cx.notify();
                    });
                }),
        )
        .child(
            Dialog::new("dialog-example/non-modal-dialog", &handle)
                .non_modal()
                .title("Inspector")
                .description("Try the page counter while this dialog is open.")
                .action(
                    Button::new("dialog-example/non-modal-close")
                        .label("Close")
                        .on_click(move |_, window, cx| close.close(window, cx)),
                ),
        )
}
