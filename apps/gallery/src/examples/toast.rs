//! The Toast page's examples.

use gpui_fluent_ui::Styled as _;
use gpui_fluent_ui::component::layout::{Space, row};
use gpui_fluent_ui::component::{
    Button, ProgressBar, Spinner, SpinnerSize, Toast, ToastIntent, ToastPlacement, dispatch_toast,
};
use gpui_fluent_ui::{IntoElement, ParentElement};

pub const SOURCE: &str = include_str!("toast.rs");

/// Dispatch a brief success message to the window's toaster after a save.
pub fn lead() -> impl IntoElement {
    row(Space::S).flex_wrap().child(
        Button::new("toast-example/save")
            .primary()
            .label("Save report")
            .on_click(|_, window, cx| {
                dispatch_toast(
                    Toast::new("Report saved")
                        .with_intent(ToastIntent::Success)
                        .body("Everyone on the project can see it."),
                    window,
                    cx,
                );
            }),
    )
}

/// Choose an intent that matches the message's urgency and outcome.
pub fn intents() -> impl IntoElement {
    let toast = |id: &'static str, label: &'static str, intent, title: &'static str| {
        Button::new(id).label(label).on_click(move |_, window, cx| {
            dispatch_toast(Toast::new(title).with_intent(intent), window, cx);
        })
    };
    row(Space::S)
        .flex_wrap()
        .child(toast(
            "toast-example/info",
            "Info",
            ToastIntent::Info,
            "A new version is ready",
        ))
        .child(toast(
            "toast-example/success",
            "Success",
            ToastIntent::Success,
            "Invitation sent",
        ))
        .child(toast(
            "toast-example/warning",
            "Warning",
            ToastIntent::Warning,
            "The connection is slow",
        ))
        .child(toast(
            "toast-example/error",
            "Error",
            ToastIntent::Error,
            "The file was not saved",
        ))
}

/// Keep the upload warning visible until the user dismisses it.
pub fn persistent() -> impl IntoElement {
    row(Space::S).flex_wrap().child(
        Button::new("toast-example/upload")
            .label("Upload 3 files")
            .on_click(|_, window, cx| {
                dispatch_toast(
                    Toast::new("2 of 3 files uploaded")
                        .with_intent(ToastIntent::Warning)
                        .body("Budget.xlsx is larger than the 25 MB a file can be.")
                        .subtitle("Uploaded to Reports")
                        .dismissible(true)
                        .persistent(),
                    window,
                    cx,
                );
            }),
    )
}

/// Combine a spinner, a progress bar and a text count in a persistent toast.
pub fn progress() -> impl IntoElement {
    row(Space::S).flex_wrap().child(
        Button::new("toast-example/export")
            .label("Export report")
            .on_click(|_, window, cx| {
                dispatch_toast(
                    Toast::new("Exporting report")
                        .with_intent(ToastIntent::Info)
                        .media(|_, _| {
                            Spinner::new("export-spinner")
                                .with_spinner_size(SpinnerSize::Tiny)
                                .accessibility_label("Exporting")
                        })
                        .body("4 of 10 pages.")
                        .body_child(|_, _| {
                            ProgressBar::new("export-progress")
                                .value(0.4)
                                .accessibility_label("Export progress")
                        })
                        .dismissible(true)
                        .persistent(),
                    window,
                    cx,
                );
            }),
    )
}

/// Set the toast placement to the top of the window.
pub fn placement() -> impl IntoElement {
    row(Space::S).flex_wrap().child(
        Button::new("toast-example/top")
            .label("Show at the top")
            .on_click(|_, window, cx| {
                dispatch_toast(
                    Toast::new("Copied to the clipboard").with_placement(ToastPlacement::Top),
                    window,
                    cx,
                );
            }),
    )
}
