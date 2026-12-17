//! The TagPicker page's examples.

use gpui_fluent_ui::component::layout::{Space, stack};
use gpui_fluent_ui::component::{
    Avatar, Button, ButtonShape, Field, Sizable as _, TagPicker, TagPickerOption,
    TagPickerOptionGroup, TagPickerState,
};
use gpui_fluent_ui::{
    App, IntoElement, ParentElement, SharedString, Styled as _, Window, prelude::FluentBuilder as _,
};

use super::pictures;
use crate::layout::FIELD_WIDTH;

pub const SOURCE: &str = include_str!("tagpicker.rs");

/// Use stable values for assignees so display names can change.
fn people() -> TagPickerOptionGroup {
    TagPickerOptionGroup::new("People")
        .option(TagPickerOption::new("nora", "Nora Wrenwick"))
        .option(TagPickerOption::new("tari", "Tari Alderwick"))
        .option(TagPickerOption::new("iona", "Iona Mossvale"))
        .option(TagPickerOption::new("kit", "Kit Ferncombe"))
        .option(TagPickerOption::new("mina", "Mina Dovewell"))
}

/// Store the full selection from `on_change` to keep assignee tags in sync.
pub fn lead(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let picker = window.use_keyed_state("tagpicker-example/assignees", cx, TagPickerState::new);
    let chosen = window.use_keyed_state("tagpicker-example/chosen", cx, |_, _| {
        vec![SharedString::from("kit")]
    });
    Field::new("tagpicker-example/assignees-field", "Assigned to")
        .control(
            TagPicker::new("tagpicker-example/assignees-picker", &picker)
                .group(people())
                .accessibility_label("Assigned to")
                .tags_label("People assigned")
                .selected_values(chosen.read(cx).clone())
                .placeholder("Add a person")
                .on_change(move |values, _, cx| {
                    let values = values.to_vec();
                    chosen.update(cx, |chosen, cx| {
                        *chosen = values;
                        cx.notify();
                    })
                }),
        )
        .hint("Everyone assigned is told when the task changes.")
        .w(FIELD_WIDTH)
        .max_w_full()
}

/// Use `select_only` for a short list of days that needs no text search.
pub fn select_only(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let picker = window.use_keyed_state("tagpicker-example/days", cx, TagPickerState::new);
    let chosen = window.use_keyed_state("tagpicker-example/days-chosen", cx, |_, _| {
        vec![SharedString::from("sat")]
    });
    stack(Space::S).child(
        Field::new("tagpicker-example/days-field", "Open on")
            .small()
            .control(
                TagPicker::new("tagpicker-example/days-picker", &picker)
                    .select_only(true)
                    .accessibility_label("Open on")
                    .tags_label("Days open")
                    .option(TagPickerOption::new("thu", "Thursday"))
                    .option(TagPickerOption::new("fri", "Friday"))
                    .option(TagPickerOption::new("sat", "Saturday"))
                    .option(TagPickerOption::new("sun", "Sunday"))
                    .selected_values(chosen.read(cx).clone())
                    .placeholder("Choose days")
                    .on_change(move |values, _, cx| {
                        let values = values.to_vec();
                        chosen.update(cx, |chosen, cx| {
                            *chosen = values;
                            cx.notify();
                        })
                    }),
            )
            .w(FIELD_WIDTH)
            .max_w_full(),
    )
}

/// Show an avatar and role to distinguish reviewers with similar names.
fn member(value: &'static str, name: &'static str, role: &'static str) -> TagPickerOption {
    TagPickerOption::new(value, name)
        .media(move || {
            Avatar::new(SharedString::from(format!(
                "tagpicker-example/avatar/{value}"
            )))
            .name(name)
            .when_some(pictures::small_portrait(name), Avatar::image)
        })
        .secondary_text(role)
}

/// Add a secondary action to clear all reviewers at once.
pub fn team(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let picker = window.use_keyed_state("tagpicker-example/team", cx, TagPickerState::new);
    let chosen = window.use_keyed_state("tagpicker-example/team-chosen", cx, |_, _| {
        vec![SharedString::from("nora"), SharedString::from("rafi")]
    });
    let clearing = chosen.clone();
    Field::new("tagpicker-example/team-field", "Review team")
        .control(
            TagPicker::new("tagpicker-example/team-picker", &picker)
                .accessibility_label("Review team")
                .tags_label("People reviewing")
                .options([
                    member("nora", "Nora Wrenwick", "Designer"),
                    member("kit", "Kit Ferncombe", "Engineer"),
                    member("rafi", "Rafi Larkden", "Researcher"),
                    member("odile", "Odile Fenwright", "Writer"),
                ])
                .selected_values(chosen.read(cx).clone())
                .placeholder("Add a reviewer")
                .on_change(move |values, _, cx| {
                    let values = values.to_vec();
                    chosen.update(cx, |chosen, cx| {
                        *chosen = values;
                        cx.notify();
                    })
                })
                .secondary_action(
                    Button::new("tagpicker-example/team-clear")
                        .label("Clear all")
                        .transparent()
                        .small()
                        .with_shape(ButtonShape::Rounded)
                        .on_click(move |_, _, cx| {
                            clearing.update(cx, |chosen, cx| {
                                chosen.clear();
                                cx.notify();
                            })
                        }),
                ),
        )
        .w(FIELD_WIDTH)
        .max_w_full()
}
