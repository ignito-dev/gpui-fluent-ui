//! The Dropdown page's examples.

use gpui_fluent_ui::component::layout::{Space, row, stack};
use gpui_fluent_ui::component::{
    Dropdown, DropdownState, Field, InputAppearance, ListboxGroup, ListboxOption, Sizable as _,
};
use gpui_fluent_ui::{App, Entity, IntoElement, ParentElement, SharedString, Styled, Window};

use crate::layout::{FIELD_LEAST_WIDTH, FIELD_WIDTH};

pub const SOURCE: &str = include_str!("dropdown.rs");

fn priorities() -> [ListboxOption; 3] {
    [
        ListboxOption::new("high", "High"),
        ListboxOption::new("medium", "Medium"),
        ListboxOption::new("low", "Low"),
    ]
}

/// Feed the values reported by `on_change` back into `selected_values`.
fn priority(
    id: &'static str,
    state: &Entity<DropdownState>,
    chosen: Entity<Vec<SharedString>>,
    cx: &App,
) -> Dropdown {
    Dropdown::new(id, state)
        .options(priorities())
        .selected_values(chosen.read(cx).clone())
        .placeholder("Choose a priority")
        .with_min_width(FIELD_LEAST_WIDTH)
        .on_change(move |values: &[SharedString], _, cx| {
            let values = values.to_vec();
            chosen.update(cx, |chosen, cx| {
                *chosen = values;
                cx.notify();
            })
        })
}

/// Wrap the dropdown in a field to keep its label visible after selection.
pub fn lead(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let state = window.use_keyed_state("dropdown-example/state", cx, DropdownState::new);
    let chosen = window.use_keyed_state("dropdown-example/chosen", cx, |_, _| {
        vec![SharedString::from("medium")]
    });
    Field::new("dropdown-example/field", "Priority")
        .control(priority("dropdown-example/priority", &state, chosen, cx))
        .w(FIELD_WIDTH)
        .max_w_full()
}

/// Keep the list open while people check multiple days.
pub fn multiselect(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let state = window.use_keyed_state("dropdown-example/days-state", cx, DropdownState::new);
    let chosen = window.use_keyed_state("dropdown-example/days", cx, |_, _| {
        vec![SharedString::from("mon"), SharedString::from("wed")]
    });
    let days = chosen.clone();
    Dropdown::new("dropdown-example/days-dropdown", &state)
        .options([
            ListboxOption::new("mon", "Monday"),
            ListboxOption::new("tue", "Tuesday"),
            ListboxOption::new("wed", "Wednesday"),
            ListboxOption::new("thu", "Thursday"),
            ListboxOption::new("fri", "Friday"),
        ])
        .multiselect(true)
        .selected_values(chosen.read(cx).clone())
        .placeholder("Choose days")
        .with_min_width(FIELD_LEAST_WIDTH)
        .accessibility_label("Days in the office")
        .on_change(move |values: &[SharedString], _, cx| {
            let values = values.to_vec();
            days.update(cx, |days, cx| {
                *days = values;
                cx.notify();
            })
        })
        .w(FIELD_WIDTH)
        .max_w_full()
}

/// Group offices by region and let people clear their selection.
pub fn groups(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let state = window.use_keyed_state("dropdown-example/place-state", cx, DropdownState::new);
    let chosen = window.use_keyed_state("dropdown-example/place", cx, |_, _| {
        Vec::<SharedString>::new()
    });
    let place = chosen.clone();
    Dropdown::new("dropdown-example/place-dropdown", &state)
        .group(
            ListboxGroup::new("Europe")
                .option(ListboxOption::new("lisbon", "Lisbon"))
                .option(ListboxOption::new("oslo", "Oslo")),
        )
        .group(
            ListboxGroup::new("Asia")
                .option(ListboxOption::new("osaka", "Osaka"))
                .option(ListboxOption::new("pune", "Pune")),
        )
        .selected_values(chosen.read(cx).clone())
        .placeholder("Choose an office")
        .with_min_width(FIELD_LEAST_WIDTH)
        .clearable(true)
        .accessibility_label("Office")
        .on_change(move |values: &[SharedString], _, cx| {
            let values = values.to_vec();
            place.update(cx, |place, cx| {
                *place = values;
                cx.notify();
            })
        })
        .w(FIELD_WIDTH)
        .max_w_full()
}

/// Compare outline, underline and the two filled styles with the same options.
pub fn appearances(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let dropdown = |key: &'static str, appearance, window: &mut Window, cx: &mut App| {
        let state = window.use_keyed_state((key, 0usize), cx, DropdownState::new);
        let chosen = window.use_keyed_state((key, 1usize), cx, |_, _| Vec::<SharedString>::new());
        priority(key, &state, chosen, cx)
            .with_appearance(appearance)
            .accessibility_label("Priority")
            .w(FIELD_WIDTH)
            .max_w_full()
    };
    stack(Space::S)
        .items_start()
        .w_full()
        .child(dropdown(
            "dropdown-example/outline",
            InputAppearance::Outline,
            window,
            cx,
        ))
        .child(dropdown(
            "dropdown-example/underline",
            InputAppearance::Underline,
            window,
            cx,
        ))
        .child(dropdown(
            "dropdown-example/filled-darker",
            InputAppearance::FilledDarker,
            window,
            cx,
        ))
        .child(dropdown(
            "dropdown-example/filled-lighter",
            InputAppearance::FilledLighter,
            window,
            cx,
        ))
}

/// Match the dropdown size to the surrounding controls.
pub fn sizes(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let dropdown = |key: &'static str, window: &mut Window, cx: &mut App| {
        let state = window.use_keyed_state((key, 0usize), cx, DropdownState::new);
        let chosen = window.use_keyed_state((key, 1usize), cx, |_, _| Vec::<SharedString>::new());
        priority(key, &state, chosen, cx).accessibility_label("Priority")
    };
    row(Space::S)
        .flex_wrap()
        .child(dropdown("dropdown-example/small", window, cx).small())
        .child(dropdown("dropdown-example/medium", window, cx))
        .child(dropdown("dropdown-example/large", window, cx).large())
}

/// Keep the current priority visible when it cannot be changed.
pub fn disabled(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let state = window.use_keyed_state("dropdown-example/disabled-state", cx, DropdownState::new);
    Dropdown::new("dropdown-example/disabled", &state)
        .options(priorities())
        .selected_values([SharedString::from("low")])
        .disabled(true)
        .accessibility_label("Priority")
}

/// In a low window, click an arrow to page through the offices.
pub fn long(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let state = window.use_keyed_state("dropdown-example/office-state", cx, DropdownState::new);
    let chosen = window.use_keyed_state("dropdown-example/office", cx, |_, _| {
        Vec::<SharedString>::new()
    });
    let offices = [
        "Amsterdam",
        "Athens",
        "Auckland",
        "Barcelona",
        "Berlin",
        "Boston",
        "Buenos Aires",
        "Cairo",
        "Chicago",
        "Copenhagen",
        "Dublin",
        "Helsinki",
        "Lisbon",
        "London",
        "Madrid",
        "Melbourne",
        "Montreal",
        "Nairobi",
        "Osaka",
        "Oslo",
        "Paris",
        "Pune",
        "Rome",
        "Seoul",
        "Singapore",
        "Tokyo",
    ];
    Dropdown::new("dropdown-example/long", &state)
        .options(offices.map(|city| ListboxOption::new(city, city)))
        .selected_values(chosen.read(cx).clone())
        .placeholder("Choose an office")
        .accessibility_label("Office location")
        .on_change(move |values, _, cx| {
            chosen.update(cx, |chosen, cx| {
                *chosen = values.to_vec();
                cx.notify();
            })
        })
        .w(FIELD_WIDTH)
        .max_w_full()
}
