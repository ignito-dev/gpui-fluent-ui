//! Fixed-height rows with a retained scroll position.

use std::rc::Rc;

use gpui_fluent_ui::component::layout::Space;
use gpui_fluent_ui::component::{Text, VirtualList, VirtualListScrollHandle};
use gpui_fluent_ui::{
    Context, InteractiveElement as _, ParentElement, Pixels, Render, Role,
    StatefulInteractiveElement as _, Styled, Window, div, size,
};

use crate::layout::upstream::LIST_ROW_HEIGHT;

pub const SOURCE: &str = include_str!("virtual_list.rs");

/// Cache row sizes and build elements only for the requested range.
pub fn lead<V: Render>(window: &mut Window, cx: &mut Context<V>) -> VirtualList {
    let state = window.use_keyed_state("virtual-list-example/state", cx, |_, _| {
        let sizes = vec![size(Pixels::ZERO, LIST_ROW_HEIGHT); 1_000];
        (Rc::new(sizes), VirtualListScrollHandle::new())
    });
    let (sizes, scroll) = state.read(cx);
    VirtualList::vertical(
        "virtual-list-example/entries",
        cx.entity(),
        sizes.clone(),
        scroll,
        |_, range, _, _| {
            range
                .map(|index| {
                    let label = format!("Entry {}", index + 1);
                    div()
                        .id(("entry", index))
                        .role(Role::ListItem)
                        .aria_label(label.clone())
                        .aria_position_in_set(index)
                        .flex()
                        .items_center()
                        .size_full()
                        .px(Space::S)
                        .child(Text::new(label).presentational(true))
                })
                .collect()
        },
    )
    .accessibility_label("Entries")
    .w_full()
    .h(LIST_ROW_HEIGHT * 5.)
}
