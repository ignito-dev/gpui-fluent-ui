//! The Combobox page's examples.

use gpui_fluent_ui::assets::IconName;
use gpui_fluent_ui::component::layout::{Space, row, stack};
use gpui_fluent_ui::component::{
    Button, Combobox, ComboboxState, Field, IconPosition, Label, ListboxOption, Sizable as _,
};
use gpui_fluent_ui::{
    App, Entity, Focusable as _, IntoElement, ParentElement, SharedString, Styled, Window,
};

use crate::layout::{FIELD_LEAST_WIDTH, FIELD_WIDTH};

pub const SOURCE: &str = include_str!("combobox.rs");

/// Use stable IDs for selection and full names for display.
fn people() -> [ListboxOption; 6] {
    [
        ListboxOption::new("ana", "Ana Lopez"),
        ListboxOption::new("ben", "Ben Okafor"),
        ListboxOption::new("chen", "Chen Wei"),
        ListboxOption::new("dara", "Dara Singh"),
        ListboxOption::new("eli", "Eli Novak"),
        ListboxOption::new("fay", "Fay Haddad"),
    ]
}

/// Store the selected IDs separately from the search text.
fn person(
    id: &'static str,
    state: &Entity<ComboboxState>,
    chosen: Entity<Vec<SharedString>>,
    cx: &App,
) -> Combobox {
    Combobox::new(id, state)
        .options(people())
        .selected_values(chosen.read(cx).clone())
        .placeholder("Type a name")
        .with_min_width(FIELD_LEAST_WIDTH)
        .on_change(move |values: &[SharedString], _, cx| {
            let values = values.to_vec();
            chosen.update(cx, |chosen, cx| {
                *chosen = values;
                cx.notify();
            })
        })
}

/// Type part of a name to filter the list, then select an assignee.
pub fn lead(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let state = window.use_keyed_state("combobox-example/state", cx, ComboboxState::new);
    let chosen = window.use_keyed_state("combobox-example/chosen", cx, |_, _| {
        Vec::<SharedString>::new()
    });
    Field::new("combobox-example/field", "Assigned to")
        .control(person("combobox/example/person", &state, chosen, cx))
        .w(FIELD_WIDTH)
        .max_w_full()
}

/// Enable multiselect to keep the list open while choosing reviewers.
pub fn multiselect(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let state = window.use_keyed_state("combobox-example/team-state", cx, ComboboxState::new);
    let chosen = window.use_keyed_state("combobox-example/team", cx, |_, _| {
        vec![SharedString::from("ana"), SharedString::from("chen")]
    });
    person("combobox/example/team-box", &state, chosen, cx)
        .multiselect(true)
        .accessibility_label("Reviewers")
        .w(FIELD_WIDTH)
        .max_w_full()
}

/// Use `clearable` to let users remove the current owner in one step.
pub fn clearable(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let state = window.use_keyed_state("combobox-example/owner-state", cx, ComboboxState::new);
    let chosen = window.use_keyed_state("combobox-example/owner", cx, |_, _| {
        vec![SharedString::from("dara")]
    });
    person("combobox/example/owner-box", &state, chosen, cx)
        .clearable(true)
        .accessibility_label("Owner")
        .w(FIELD_WIDTH)
        .max_w_full()
}

/// Compare the same list in small, medium and large comboboxes.
pub fn sizes(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let combobox = |key: &'static str, window: &mut Window, cx: &mut App| {
        let state = window.use_keyed_state((key, 0usize), cx, ComboboxState::new);
        let chosen = window.use_keyed_state((key, 1usize), cx, |_, _| Vec::<SharedString>::new());
        person(key, &state, chosen, cx).accessibility_label("Person")
    };
    row(Space::S)
        .flex_wrap()
        .child(combobox("combobox/example/small", window, cx).small())
        .child(combobox("combobox/example/medium", window, cx))
        .child(combobox("combobox/example/large", window, cx).large())
}

/// Show each selection as a removable button above the field.
pub fn tags(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let state = window.use_keyed_state("combobox-example/pets-state", cx, ComboboxState::new);
    let chosen = window.use_keyed_state("combobox-example/pets", cx, |_, _| {
        vec![SharedString::from("Cat"), SharedString::from("Fish")]
    });
    let focus = state.read(cx).focus_handle(cx);
    let tags = chosen.read(cx).iter().map(|pet| {
        let (chosen, pet, focus) = (chosen.clone(), pet.clone(), focus.clone());
        Button::new(SharedString::from(format!("combobox-example/remove/{pet}")))
            .label(pet.clone())
            .icon(IconName::Dismiss)
            .with_icon_position(IconPosition::After)
            .primary()
            .circular()
            .small()
            .accessibility_label(format!("Remove {pet}"))
            .on_click(move |_, window, cx| {
                chosen.update(cx, |chosen, cx| {
                    chosen.retain(|each| *each != pet);
                    cx.notify();
                });
                // Return focus to the field when the button disappears.
                focus.focus(window, cx);
            })
    });
    let pets = ["Cat", "Dog", "Ferret", "Fish", "Hamster", "Snake"];
    stack(Space::S)
        .items_start()
        .child(Label::new("Best pets"))
        .child(row(Space::S).flex_wrap().children(tags))
        .child(
            Combobox::new("combobox/example/pets", &state)
                .multiselect(true)
                .placeholder("Select one or more animals")
                .accessibility_label("Best pets")
                .options(pets.map(|pet| ListboxOption::new(pet, pet)))
                .selected_values(chosen.read(cx).clone())
                .on_change(move |values: &[SharedString], _, cx| {
                    let values = values.to_vec();
                    chosen.update(cx, |chosen, cx| {
                        *chosen = values;
                        cx.notify();
                    })
                })
                .w(FIELD_WIDTH)
                .max_w_full(),
        )
}
