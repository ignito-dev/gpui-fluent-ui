//! The ProgressBar page's examples.

use gpui_fluent_ui::component::layout::{Space, row, stack};
use gpui_fluent_ui::component::{
    Button, ProgressBar, ProgressBarColor, ProgressBarShape, Sizable as _, Text,
};
use gpui_fluent_ui::{App, IntoElement, ParentElement, Styled as _, Window};

use crate::layout::CARD_WIDTH;

pub const SOURCE: &str = include_str!("progressbar.rs");

/// Total number of photos in the simulated upload.
const PHOTOS: f32 = 12.;

/// Use the same upload count for the bar value and the progress message.
pub fn lead(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let sent = window.use_keyed_state("progressbar-example/sent", cx, |_, _| 4.);
    let done = *sent.read(cx);
    let again = sent.clone();
    stack(Space::S)
        .w(CARD_WIDTH)
        .max_w_full()
        .child(Text::new("Uploading the album"))
        .child(
            ProgressBar::new("progressbar-example/upload")
                .accessibility_label("Uploading the album")
                .value(done)
                .max(PHOTOS),
        )
        .child(Text::new(format!("{done} of {PHOTOS} photographs")).secondary())
        .child(
            row(Space::S)
                .child(
                    Button::new("progressbar-example/next")
                        .small()
                        .label("Upload one more")
                        .disabled(done >= PHOTOS)
                        .on_click(move |_, _, cx| {
                            sent.update(cx, |sent, cx| {
                                *sent = (*sent + 1.).min(PHOTOS);
                                cx.notify();
                            })
                        }),
                )
                .child(
                    Button::new("progressbar-example/again")
                        .small()
                        .subtle()
                        .label("Start again")
                        .on_click(move |_, _, cx| {
                            again.update(cx, |sent, cx| {
                                *sent = 0.;
                                cx.notify();
                            })
                        }),
                ),
        )
}

/// Omit `value` while the total amount of work is unknown.
pub fn indeterminate() -> impl IntoElement {
    stack(Space::S)
        .w(CARD_WIDTH)
        .max_w_full()
        .child(Text::new("Checking for updates"))
        .child(
            ProgressBar::new("progressbar-example/checking")
                .accessibility_label("Checking for updates"),
        )
}

/// Pair each status colour with a message that explains the result.
pub fn colours() -> impl IntoElement {
    let bar = |id: &'static str, color: ProgressBarColor, value: f32, says: &'static str| {
        stack(Space::Xs)
            .child(
                ProgressBar::new(id)
                    .accessibility_label(says)
                    .with_color(color)
                    .value(value),
            )
            .child(Text::new(says).secondary())
    };
    stack(Space::M)
        .w(CARD_WIDTH)
        .max_w_full()
        .child(bar(
            "progressbar-example/success",
            ProgressBarColor::Success,
            1.,
            "Backup finished",
        ))
        .child(bar(
            "progressbar-example/warning",
            ProgressBarColor::Warning,
            0.9,
            "90% of your storage is used",
        ))
        .child(bar(
            "progressbar-example/error",
            ProgressBarColor::Error,
            0.35,
            "The download stopped at 35%",
        ))
        .child(
            stack(Space::Xs)
                .child(
                    ProgressBar::new("progressbar-example/square")
                        .accessibility_label("Step 2 of 5")
                        .with_shape(ProgressBarShape::Square)
                        .value(0.4)
                        .large(),
                )
                .child(Text::new("Step 2 of 5, square and large").secondary()),
        )
}

/// Show a known amount of work in a compact space.
pub fn ring(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let count = window.use_keyed_state("progressbar-example/count", cx, |_, _| 2_u8);
    let done = *count.read(cx);
    row(Space::S)
        .items_center()
        .flex_wrap()
        .child(
            ProgressBar::ring("progressbar-example/ring", f32::from(done))
                .max(4.)
                .accessibility_label("Files copied"),
        )
        .child(Text::new(format!("{done} of 4 files copied")))
        .child(
            Button::new("progressbar-example/copy")
                .small()
                .label(if done == 4 { "Reset" } else { "Copy next" })
                .on_click(move |_, _, cx| {
                    count.update(cx, |done, cx| {
                        *done = (*done + 1) % 5;
                        cx.notify();
                    })
                }),
        )
}
