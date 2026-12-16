//! The Select page's examples.

use gpui_fluent_ui::component::layout::{Space, row, stack};
use gpui_fluent_ui::component::{
    DropdownState, Field, InputAppearance, ListboxOption, Select, Sizable as _,
};
use gpui_fluent_ui::{App, Entity, IntoElement, ParentElement, SharedString, Styled, Window};

use crate::layout::FIELD_WIDTH;

pub const SOURCE: &str = include_str!("select.rs");

/// Keep option values stable when changing display labels.
fn deliveries() -> [ListboxOption; 3] {
    [
        ListboxOption::new("standard", "Standard"),
        ListboxOption::new("express", "Express"),
        ListboxOption::new("collect", "Collect in store"),
    ]
}

/// Store the selected value separately from the dropdown state.
fn delivery(
    id: &'static str,
    state: &Entity<DropdownState>,
    chosen: Entity<SharedString>,
    cx: &App,
) -> Select {
    Select::new(id, state)
        .options(deliveries())
        .selected_value(chosen.read(cx).clone())
        .on_change(move |value: &SharedString, _, cx| {
            let value = value.clone();
            chosen.update(cx, |chosen, cx| {
                *chosen = value;
                cx.notify();
            })
        })
}

/// Wrap the select in a labelled field and initialise it with an option value.
pub fn lead(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let state = window.use_keyed_state("select-example/state", cx, DropdownState::new);
    let chosen = window.use_keyed_state("select-example/chosen", cx, |_, _| {
        SharedString::from("express")
    });
    Field::new("select-example/field", "Delivery")
        .control(delivery("select-example/delivery", &state, chosen, cx))
        .w(FIELD_WIDTH)
        .max_w_full()
}

/// Use `with_appearance` to compare outline, underline and filled selects.
pub fn appearances(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let select = |key: &'static str, appearance, window: &mut Window, cx: &mut App| {
        let state = window.use_keyed_state((key, 0usize), cx, DropdownState::new);
        let chosen =
            window.use_keyed_state((key, 1usize), cx, |_, _| SharedString::from("standard"));
        delivery(key, &state, chosen, cx)
            .with_appearance(appearance)
            .accessibility_label("Delivery")
            .w(FIELD_WIDTH)
            .max_w_full()
    };
    stack(Space::S)
        .items_start()
        .w_full()
        .child(select(
            "select-example/outline",
            InputAppearance::Outline,
            window,
            cx,
        ))
        .child(select(
            "select-example/underline",
            InputAppearance::Underline,
            window,
            cx,
        ))
        .child(select(
            "select-example/filled-darker",
            InputAppearance::FilledDarker,
            window,
            cx,
        ))
        .child(select(
            "select-example/filled-lighter",
            InputAppearance::FilledLighter,
            window,
            cx,
        ))
}

/// Use `small` or `large` to adjust the default medium select.
pub fn sizes(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let select = |key: &'static str, window: &mut Window, cx: &mut App| {
        let state = window.use_keyed_state((key, 0usize), cx, DropdownState::new);
        let chosen =
            window.use_keyed_state((key, 1usize), cx, |_, _| SharedString::from("standard"));
        delivery(key, &state, chosen, cx).accessibility_label("Delivery")
    };
    row(Space::S)
        .flex_wrap()
        .child(select("select-example/small", window, cx).small())
        .child(select("select-example/medium", window, cx))
        .child(select("select-example/large", window, cx).large())
}
