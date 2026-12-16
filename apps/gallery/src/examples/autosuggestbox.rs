//! Free-text queries with local suggestions.

use gpui_fluent_ui::component::{AutoSuggestBox, AutoSuggestBoxState, Field, ListboxOption};
use gpui_fluent_ui::{App, IntoElement, Styled, Window};

use crate::layout::FIELD_WIDTH;

pub const SOURCE: &str = include_str!("autosuggestbox.rs");

/// Type part of a city, or press Down to browse. Any destination is valid.
pub fn lead(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let state = window.use_keyed_state("destination", cx, AutoSuggestBoxState::new);
    let query = state.read(cx).input().read(cx).value().to_lowercase();
    let cities = ["Lisbon", "London", "Madrid", "Paris", "Tokyo"];
    let matches = cities
        .into_iter()
        .filter(|city| city.to_lowercase().contains(&query))
        .map(|city| ListboxOption::new(city, city));
    Field::new("destination-field", "Destination")
        .control(AutoSuggestBox::new("city", &state).suggestions(matches))
        .w(FIELD_WIDTH)
        .max_w_full()
}

/// Press Enter for free text, or choose a recent query to submit it immediately.
pub fn recent(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let state = window.use_keyed_state("files", cx, AutoSuggestBoxState::new);
    let result = window.use_keyed_state("submitted", cx, |_, _| {
        String::from("Try a recent search or type your own.")
    });
    Field::new("files-field", "Search files")
        .hint(result.read(cx).clone())
        .control(
            AutoSuggestBox::new("query", &state)
                .suggestions(
                    ["Invoices", "Trip photos", "Receipts"].map(|s| ListboxOption::new(s, s)),
                )
                .on_query_submitted(move |query, _, cx| {
                    let source = if query.suggestion.is_some() {
                        "Recent"
                    } else {
                        "New"
                    };
                    result.update(cx, |hint, cx| {
                        *hint = format!("{source} search for “{}”", query.text);
                        cx.notify();
                    });
                }),
        )
        .w(FIELD_WIDTH)
        .max_w_full()
}
