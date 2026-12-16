//! The Textarea page's examples.

use gpui_fluent_ui::component::layout::{Space, stack};
use gpui_fluent_ui::component::{
    Field, FieldValidationState, Text, Textarea, TextareaAppearance, TextareaResize, TextareaState,
};
use gpui_fluent_ui::{App, IntoElement, ParentElement, Styled as _, Window};

use crate::layout::{FIELD_WIDTH, TEXTAREA_WIDTH};

pub const SOURCE: &str = include_str!("textarea.rs");

/// Keep excess text editable while the user corrects the note.
const LIMIT: usize = 200;

/// Replace the remaining character count with an error above the limit.
pub fn lead(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let note = window.use_keyed_state("textarea-example/note", cx, |window, cx| {
        TextareaState::new(window, cx).placeholder("Anything the driver should know")
    });
    let used = note.read(cx).value().chars().count();
    let field = Field::new("textarea-example/note-field", "Delivery note")
        .control(Textarea::new(&note))
        .w(TEXTAREA_WIDTH)
        .max_w_full();
    if used > LIMIT {
        field.with_validation(
            FieldValidationState::Error,
            format!("{} characters too many.", used - LIMIT),
        )
    } else {
        field.hint(format!("{} characters left.", LIMIT - used))
    }
}

/// Enable both axes and use the field name to identify the grip.
pub fn resizable(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let notes = window.use_keyed_state("textarea-example/resize", cx, |window, cx| {
        TextareaState::new(window, cx).placeholder("Meeting notes")
    });
    stack(Space::Xs)
        .items_start()
        .child(
            Textarea::new(&notes)
                .accessibility_label("Meeting notes")
                // Tab to the grip so arrows still move the caret while editing.
                .with_resize(TextareaResize::Both)
                .w(FIELD_WIDTH),
        )
        .child(Text::new("Drag the corner or Tab to it and use the arrow keys.").secondary())
}

/// Use `FilledDarker` for the reply field and give it an accessible name.
pub fn filled(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let reply = window.use_keyed_state("textarea-example/reply", cx, |window, cx| {
        TextareaState::new(window, cx).placeholder("Write a reply")
    });
    Textarea::new(&reply)
        .accessibility_label("Reply")
        .with_appearance(TextareaAppearance::FilledDarker)
        .w(FIELD_WIDTH)
        .max_w_full()
}
