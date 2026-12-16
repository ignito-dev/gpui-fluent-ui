//! Status bar examples.

use gpui_fluent_ui::component::layout::{Space, stack};
use gpui_fluent_ui::component::{StatusBar, StatusItem, Text};
use gpui_fluent_ui::{App, IntoElement, ParentElement, Styled as _, Window};

use crate::layout::desktop::{STATUS_BAR_ITEM_MIN_WIDTH, STATUS_BAR_WIDTH};

pub const SOURCE: &str = include_str!("statusbar.rs");

/// Reserve room for a changing count so the next item stays in place.
pub fn lead(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let count = window.use_keyed_state("statusbar-example/count", cx, |_, _| 8usize);
    let current = *count.read(cx);
    let bar = StatusBar::new("statusbar-live-min-width")
        .start(
            StatusItem::new("live-count", format!("{current} items"))
                .with_min_width(STATUS_BAR_ITEM_MIN_WIDTH)
                .accessibility_label(format!("{current} items, change count"))
                .on_click(move |_, _, cx| {
                    count.update(cx, |count, cx| {
                        *count = match *count {
                            8 => 128,
                            128 => 2048,
                            _ => 8,
                        };
                        cx.notify();
                    })
                }),
        )
        .start(StatusItem::new("live-selection", "3 items selected"))
        .end(StatusItem::new("live-sync", "Synced"))
        .separators(true)
        .w(STATUS_BAR_WIDTH)
        .max_w_full();
    stack(Space::S)
        .w_full()
        .child(Text::new("Select the item count to change it.").secondary())
        .child(bar)
}
