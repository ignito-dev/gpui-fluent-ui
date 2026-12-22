//! The Button page's examples.

use gpui_fluent_ui::Styled as _;
use gpui_fluent_ui::assets::IconName;
use gpui_fluent_ui::component::layout::{Space, row, stack};
use gpui_fluent_ui::component::{
    Button, ButtonShape, Checkbox, CheckboxState, IconPosition, Sizable as _, Text, Tooltip,
    TooltipRelationship,
};
use gpui_fluent_ui::{App, ClickEvent, Entity, IntoElement, ParentElement, Window};

pub const SOURCE: &str = include_str!("button.rs");

/// Give “Save changes” primary styling and keep “Discard” secondary.
pub fn lead(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let status = window.use_keyed_state("button-example/status", cx, |_, _| "Not saved yet");
    let message = *status.read(cx);
    row(Space::S)
        .flex_wrap()
        .child(
            Button::new("button-example/save")
                .primary()
                .icon(IconName::Save)
                .label("Save changes")
                // Hold Alt to see the letter underlined; Alt+S saves.
                .access_key('s')
                .on_click(set_status(&status, "Changes saved")),
        )
        .child(
            Button::new("button-example/discard")
                .label("Discard")
                .access_key('d')
                .on_click(set_status(&status, "Changes discarded")),
        )
        .child(Text::new(message).secondary())
}

/// Share one status message across the buttons in a group.
fn set_status(
    status: &Entity<&'static str>,
    message: &'static str,
) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    let status = status.clone();
    move |_, _, cx| {
        status.update(cx, |status, cx| {
            *status = message;
            cx.notify();
        })
    }
}

/// Use a distinct key for each group so its feedback stays independent.
fn last_action(key: &'static str, window: &mut Window, cx: &mut App) -> Entity<&'static str> {
    window.use_keyed_state(key, cx, |_, _| "Press a button")
}

/// Compare the emphasis of each appearance, from primary to transparent.
pub fn appearances(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let last = last_action("button-example/appearance-pressed", window, cx);
    stack(Space::S)
        .child(
            row(Space::S)
                .flex_wrap()
                .child(
                    Button::new("button-example/primary")
                        .primary()
                        .label("Primary")
                        .on_click(set_status(&last, "Primary pressed")),
                )
                .child(
                    Button::new("button-example/secondary")
                        .label("Secondary")
                        .on_click(set_status(&last, "Secondary pressed")),
                )
                .child(
                    Button::new("button-example/outline")
                        .outline()
                        .label("Outline")
                        .on_click(set_status(&last, "Outline pressed")),
                )
                .child(
                    Button::new("button-example/subtle")
                        .subtle()
                        .label("Subtle")
                        .on_click(set_status(&last, "Subtle pressed")),
                )
                .child(
                    Button::new("button-example/transparent")
                        .transparent()
                        .label("Transparent")
                        .on_click(set_status(&last, "Transparent pressed")),
                ),
        )
        .child(Text::new(*last.read(cx)).secondary())
}

/// Use a label tooltip to give an icon-only button an accessible name.
pub fn icons(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let last = last_action("button-example/icon-pressed", window, cx);
    stack(Space::S)
        .child(
            row(Space::S)
                .flex_wrap()
                .child(
                    Button::new("button-example/new")
                        .icon(IconName::Add)
                        .label("New task")
                        .on_click(set_status(&last, "New task pressed")),
                )
                .child(
                    Button::new("button-example/next")
                        .icon(IconName::ChevronRight)
                        .with_icon_position(IconPosition::After)
                        .label("Next")
                        .on_click(set_status(&last, "Next pressed")),
                )
                .child(
                    Tooltip::new("button-example/delete-tip", "Delete")
                        .with_relationship(TooltipRelationship::Label)
                        .trigger(
                            Button::new("button-example/delete")
                                .subtle()
                                .icon(IconName::Delete)
                                .on_click(set_status(&last, "Delete pressed")),
                        ),
                ),
        )
        .child(Text::new(*last.read(cx)).secondary())
}

/// Compare small and large buttons with the default medium size.
pub fn sizes(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let last = last_action("button-example/size-pressed", window, cx);
    stack(Space::S)
        .child(
            row(Space::S)
                .flex_wrap()
                .child(
                    Button::new("button-example/small")
                        .small()
                        .label("Small")
                        .on_click(set_status(&last, "Small pressed")),
                )
                .child(
                    Button::new("button-example/medium")
                        .label("Medium")
                        .on_click(set_status(&last, "Medium pressed")),
                )
                .child(
                    Button::new("button-example/large")
                        .large()
                        .label("Large")
                        .on_click(set_status(&last, "Large pressed")),
                ),
        )
        .child(Text::new(*last.read(cx)).secondary())
}

/// Compare the default rounded corners with circular and square buttons.
pub fn shapes(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let last = last_action("button-example/shape-pressed", window, cx);
    stack(Space::S)
        .child(
            row(Space::S)
                .flex_wrap()
                .child(
                    Button::new("button-example/rounded")
                        .label("Rounded")
                        .on_click(set_status(&last, "Rounded pressed")),
                )
                .child(
                    Button::new("button-example/circular")
                        .circular()
                        .label("Circular")
                        .on_click(set_status(&last, "Circular pressed")),
                )
                .child(
                    Button::new("button-example/square")
                        .with_shape(ButtonShape::Square)
                        .label("Square")
                        .on_click(set_status(&last, "Square pressed")),
                ),
        )
        .child(Text::new(*last.read(cx)).secondary())
}

/// Bind `selected` to the toggle state so screen readers announce it.
pub fn toggles(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let bold = window.use_keyed_state("button-example/bold", cx, |_, _| true);
    let pinned = window.use_keyed_state("button-example/pinned", cx, |_, _| false);
    let (is_bold, is_pinned) = (*bold.read(cx), *pinned.read(cx));
    row(Space::S)
        .flex_wrap()
        .child(
            Tooltip::new("button-example/bold-tip", "Bold")
                .with_relationship(TooltipRelationship::Label)
                .trigger(
                    Button::new("button-example/bold-button")
                        .subtle()
                        .icon(IconName::TextBold)
                        .selected(is_bold)
                        .on_click(move |_, _, cx| {
                            bold.update(cx, |bold, cx| {
                                *bold = !*bold;
                                cx.notify();
                            })
                        }),
                ),
        )
        .child(
            Button::new("button-example/pin")
                .icon(IconName::Pin)
                .label(if is_pinned { "Pinned" } else { "Pin" })
                .selected(is_pinned)
                .on_click(move |_, _, cx| {
                    pinned.update(cx, |pinned, cx| {
                        *pinned = !*pinned;
                        cx.notify();
                    })
                }),
        )
}

/// Keep “Continue” disabled until the user checks the box beside it.
pub fn disabled(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let agreed = window.use_keyed_state("button-example/agreed", cx, |_, _| false);
    let has_agreed = *agreed.read(cx);
    let next = last_action("button-example/continued", window, cx);
    let message = *next.read(cx);
    row(Space::S)
        .flex_wrap()
        .child(
            Checkbox::new("button-example/terms")
                .label("I have read the terms")
                .checked(has_agreed)
                .on_change(move |state: &CheckboxState, _, cx| {
                    let checked = *state == CheckboxState::Checked;
                    agreed.update(cx, |agreed, cx| {
                        *agreed = checked;
                        cx.notify();
                    })
                }),
        )
        .child(
            Button::new("button-example/continue")
                .primary()
                .label("Continue")
                .disabled(!has_agreed)
                .on_click(set_status(&next, "On to the next step")),
        )
        .children(has_agreed.then(|| Text::new(message).secondary()))
}
