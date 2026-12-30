# AutoSuggestBox

Use AutoSuggestBox when suggestions can save typing and any query is valid.
Use [Combobox](combobox.md) when the value must come from the list, or
[SearchBox](searchbox.md) for a search field without suggestions.

![Editable, read-only and disabled query fields](images/autosuggestbox.png)

## Usage

Keep one state per editor. Supply the current results on each render, in
display order. Give each suggestion a stable, unique key. Two suggestions
can share a label.

```rust
use gpui_fluent_ui::{App, IntoElement, Window};
use gpui_fluent_ui::component::{AutoSuggestBox, AutoSuggestBoxState, Field, ListboxOption};

fn destination(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let state = window.use_keyed_state("destination", cx, AutoSuggestBoxState::new);
    let query = state.read(cx).input().read(cx).value().to_lowercase();
    let matches = ["Lisbon", "London", "Madrid", "Paris", "Tokyo"]
        .into_iter()
        .filter(|city| city.to_lowercase().contains(&query))
        .map(|city| ListboxOption::new(city, city));

    Field::new("destination-field", "Destination").control(
        AutoSuggestBox::new("city", &state)
            .suggestions(matches)
            .on_query_submitted(|query, _, _| println!("{}", query.text)),
    )
}
```

Use `Field::control` to name the editor and focus it from the label.
For a standalone editor, set `accessibility_label` explicitly.
Use the retained InputState for placeholder text, initial values, read-only
mode and disabling the editor. The control uses [Input](input.md) for its
appearance, sizing and invalid state, and [Dropdown](dropdown.md) for its
popup surface and rows.

## Variants

Use `with_appearance` for the input surface and `invalid(true)` for a failed
validation. An explicit size overrides the application density. Small fields open
24px suggestion rows with caption text. Other sizes use 32px rows. The rows are
2px apart, except that 24px rows touch in a [compact
application](README.md#compact-controls).

## Events

| Interaction | Callbacks in order |
| --- | --- |
| Commit a text edit, including an IME commit | `on_change` with the full text |
| Press Enter without highlighting a result | `on_query_submitted` with the exact text and `suggestion: None` |
| Click a result or press Enter on a highlighted result | The label replaces the text, then `on_suggestion_chosen` receives the option and `on_query_submitted` receives both the text and option |
| Move through the list, dismiss it or leave the field | None |

For remote results, start work from `on_change`. Clear stale results and
discard responses for superseded queries. The application controls fetching,
debouncing, matching and ranking. Use the suggestion key for identity even
if its label happens to equal the typed text.

An arrow appears at each edge where more rows are out of view. Hover
over an arrow to scroll by row. Click or tap to move a page with one
row of overlap.

## Keyboard and accessibility

Typing opens available results without highlighting one. Down starts at
the first suggestion and Up at the last. Both stop at the ends. Disabled
results can be read but cannot be accepted. Escape dismisses the list,
and Tab moves focus normally. Both preserve the text. IME previews leave
the list closed and silent.

Focus stays in the editable combo box while browsing. It exposes its name
and expanded state. A polite status announces the number of results,
including zero, then the highlighted label, disabled state and position.
The status falls silent on dismissal or loss of focus.
Use `TextOverrides` with `BuiltinText::SuggestionCount` and
`BuiltinText::OptionAnnouncement` to localize these messages.
