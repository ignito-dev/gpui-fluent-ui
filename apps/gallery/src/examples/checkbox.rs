//! The Checkbox page's examples.

use gpui_fluent_ui::Styled as _;
use gpui_fluent_ui::component::layout::{Space, row, stack};
use gpui_fluent_ui::component::{
    AccessKey, Checkbox, CheckboxLabelPosition, CheckboxState, Sizable as _,
};
use gpui_fluent_ui::{App, Entity, IntoElement, ParentElement, Window};

pub const SOURCE: &str = include_str!("checkbox.rs");

/// Bind each checkbox to a boolean and update it when the selection changes.
fn checkbox(id: &'static str, label: &'static str, value: Entity<bool>, cx: &App) -> Checkbox {
    Checkbox::new(id)
        .label(label)
        .checked(*value.read(cx))
        .on_change(move |state: &CheckboxState, _, cx| {
            let checked = *state == CheckboxState::Checked;
            value.update(cx, |value, cx| {
                *value = checked;
                cx.notify();
            })
        })
}

/// Give each notification preference an independent checkbox.
pub fn lead(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let mentions = window.use_keyed_state("checkbox-example/mentions", cx, |_, _| true);
    let replies = window.use_keyed_state("checkbox-example/replies", cx, |_, _| true);
    let digest = window.use_keyed_state("checkbox-example/digest", cx, |_, _| false);
    stack(Space::S)
        .items_start()
        .child(checkbox(
            "checkbox-example/mentions-box",
            "When someone mentions me",
            mentions,
            cx,
        ))
        .child(checkbox(
            "checkbox-example/replies-box",
            "When someone replies to me",
            replies,
            cx,
        ))
        .child(checkbox(
            "checkbox-example/digest-box",
            "A weekly summary",
            digest,
            cx,
        ))
}

/// Show a mixed state on “All teams” when only one team is selected.
pub fn mixed(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let design = window.use_keyed_state("checkbox-example/design", cx, |_, _| true);
    let build = window.use_keyed_state("checkbox-example/build", cx, |_, _| false);
    let (has_design, has_build) = (*design.read(cx), *build.read(cx));
    let all = match (has_design, has_build) {
        (true, true) => CheckboxState::Checked,
        (false, false) => CheckboxState::Unchecked,
        _ => CheckboxState::Indeterminate,
    };
    let (every_design, every_build) = (design.clone(), build.clone());
    stack(Space::S)
        .items_start()
        .child(
            Checkbox::new("checkbox-example/all")
                .label("All teams")
                .state(all)
                .on_change(move |state: &CheckboxState, _, cx| {
                    let checked = *state == CheckboxState::Checked;
                    for team in [&every_design, &every_build] {
                        team.update(cx, |team, cx| {
                            *team = checked;
                            cx.notify();
                        });
                    }
                }),
        )
        .child(checkbox(
            "checkbox-example/design-box",
            "Design",
            design,
            cx,
        ))
        .child(checkbox("checkbox-example/build-box", "Build", build, cx))
}

/// Use `CheckboxLabelPosition::Before` to move the label before the box.
pub fn label_position(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let after = window.use_keyed_state("checkbox-example/after", cx, |_, _| true);
    let before = window.use_keyed_state("checkbox-example/before", cx, |_, _| false);
    row(Space::S)
        .flex_wrap()
        .child(checkbox(
            "checkbox-example/after-box",
            "Label after",
            after,
            cx,
        ))
        .child(
            checkbox("checkbox-example/before-box", "Label before", before, cx)
                .with_label_position(CheckboxLabelPosition::Before),
        )
}

/// Compare all three sizes, including a compact 24px row.
pub fn sizes(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let small = window.use_keyed_state("checkbox-example/small", cx, |_, _| true);
    let medium = window.use_keyed_state("checkbox-example/medium", cx, |_, _| true);
    let large = window.use_keyed_state("checkbox-example/large", cx, |_, _| true);
    row(Space::S)
        .flex_wrap()
        .child(checkbox("checkbox-example/small-box", "Small", small, cx).small())
        .child(checkbox("checkbox-example/medium-box", "Medium", medium, cx).medium())
        .child(checkbox("checkbox-example/large-box", "Large", large, cx).large())
}

/// Hold Alt to see the letter that works each box. `AccessKey::at` underlines the
/// c of “case”, not the one of “Match”.
pub fn access_keys(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let case = window.use_keyed_state("checkbox-example/case", cx, |_, _| true);
    let word = window.use_keyed_state("checkbox-example/word", cx, |_, _| false);
    row(Space::S)
        .flex_wrap()
        .child(
            checkbox("checkbox-example/case-box", "Match case", case, cx)
                .access_key(AccessKey::new('c').at("Match ".len())),
        )
        .child(checkbox("checkbox-example/word-box", "Whole word", word, cx).access_key('w'))
}

/// Keep the current selection visible when a choice is disabled.
pub fn disabled() -> impl IntoElement {
    row(Space::S)
        .flex_wrap()
        .child(
            Checkbox::new("checkbox-example/disabled-off")
                .label("Not chosen")
                .disabled(true),
        )
        .child(
            Checkbox::new("checkbox-example/disabled-on")
                .label("Chosen")
                .checked(true)
                .disabled(true),
        )
}
