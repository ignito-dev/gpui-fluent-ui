//! Editors for source code and wrapped text.

use gpui_fluent_ui::base::TestSupportExt as _;
use gpui_fluent_ui::component::editor::{
    Diagnostic, DiagnosticSeverity, Editor, EditorState, Position,
};
use gpui_fluent_ui::component::layout::{Space, stack};
use gpui_fluent_ui::component::{Button, Text};
use gpui_fluent_ui::{
    App, InteractiveElement as _, IntoElement, ParentElement, Styled, Window, div,
};

use crate::layout::upstream::{EDITOR_WIDTH, PLAIN_EDITOR_HEIGHT, SOURCE_EDITOR_HEIGHT};

pub const SOURCE: &str = include_str!("editor.rs");

/// The unused binding and misspelled key demonstrate warning and error ranges.
const SAMPLE: &str = r#"use std::collections::HashMap;

/// Counts how often each word appears.
fn count_words(text: &str) -> HashMap<&str, usize> {
    let mut counts = HashMap::new();
    let unused_total = text.len(); // Remove this unused binding.
    for word in text.split_whitespace() {
        *counts.entry(word).or_insert(0) += 1;
    }
    counts
}

fn main() {
    let counts = count_words("the quick brown fox");
    println!("{}", counts["teh"]); // Try "the" instead.
}
"#;

/// Use the editor’s diagnostics for both underlines and keyboard-accessible shortcuts.
pub fn source(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let source = window.use_keyed_state("editor-example/source", cx, |window, cx| {
        let mut state = EditorState::new(window, cx).default_value(SAMPLE);
        if let Some(diagnostics) = state.diagnostics_mut() {
            diagnostics.push(
                Diagnostic::new(
                    Position::new(5, 8)..Position::new(5, 20),
                    "unused variable: `unused_total`",
                )
                .with_severity(DiagnosticSeverity::Warning),
            );
            diagnostics.push(
                Diagnostic::new(
                    Position::new(14, 19)..Position::new(14, 32),
                    "no entry for the key \"teh\": this index panics",
                )
                .with_severity(DiagnosticSeverity::Error),
            );
        }
        state
    });
    let select = Button::new("editor/select")
        .label("Select count_words")
        .on_click({
            let source = source.clone();
            move |_, window, cx| {
                source.update(cx, |state, cx| {
                    state.focus(window, cx);
                    if let Some(start) = state.value().find("count_words") {
                        state.set_selected_range(start..start + "count_words".len(), cx);
                    }
                });
            }
        });
    // Edits clear the sample diagnostics. Rebuild the list from the current set.
    let issues = source
        .read(cx)
        .diagnostics()
        .into_iter()
        .flat_map(|set| set.iter())
        .enumerate()
        .map(|(index, entry)| {
            let start = entry.diagnostic.range.start;
            let source = source.clone();
            Button::new(("editor/issue", index))
                .subtle()
                .label(format!(
                    "{:?} at line {}, column {}: {}",
                    entry.severity,
                    start.line + 1,
                    start.character + 1,
                    entry.message
                ))
                .max_w_full()
                .wrap_label(true)
                .on_click(move |_, window, cx| {
                    source.update(cx, |state, cx| state.set_cursor_position(start, window, cx));
                })
        });
    stack(Space::S)
        .items_start()
        .w_full()
        .child(select)
        .children(issues)
        .child(
            div()
                .id("editor/source")
                .test_support()
                .w(EDITOR_WIDTH)
                .max_w_full()
                .h(SOURCE_EDITOR_HEIGHT)
                .child(Editor::new(&source).accessibility_label("Source of words.rs")),
        )
        .child(
            Text::new(
                "Press F8 on an underline to inspect it. Editing clears the sample diagnostics.",
            )
            .secondary(),
        )
}

/// Wrap long lines without inserting breaks into the saved text.
pub fn plain(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let notes = window.use_keyed_state("editor-example/notes", cx, |window, cx| {
        EditorState::new(window, cx)
            .line_number(false)
            .folding(false)
            .soft_wrap(true)
            .default_value("Resize the window to see this paragraph wrap. The text stays on one line when you copy it.\n\nPress Enter to start a new paragraph.")
    });
    div()
        .id("editor/plain")
        .test_support()
        .w(EDITOR_WIDTH)
        .max_w_full()
        .h(PLAIN_EDITOR_HEIGHT)
        .child(Editor::new(&notes).accessibility_label("Notes"))
}
