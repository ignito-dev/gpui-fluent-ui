//! The SearchBox page's examples.

use gpui_fluent_ui::component::layout::{Space, stack};
use gpui_fluent_ui::component::{InputState, SearchBox, SearchBoxAppearance, Text};
use gpui_fluent_ui::{App, IntoElement, ParentElement, Styled as _, Window};

use crate::layout::FIELD_WIDTH;

pub const SOURCE: &str = include_str!("searchbox.rs");

/// Sample names to filter as the user types.
const PLANTS: [&str; 8] = [
    "Basil",
    "Bay",
    "Chives",
    "Coriander",
    "Dill",
    "Mint",
    "Parsley",
    "Rosemary",
];

/// Filter the list as the query changes and let Escape clear the field.
pub fn lead(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let query = window.use_keyed_state("searchbox-example/query", cx, |window, cx| {
        InputState::new(window, cx).placeholder("Search herbs")
    });
    let text = query.read(cx).value().to_lowercase();
    let found: Vec<&str> = PLANTS
        .into_iter()
        .filter(|plant| plant.to_lowercase().contains(&text))
        .collect();
    stack(Space::S)
        .items_start()
        .child(
            SearchBox::new(&query)
                .accessibility_label("Search herbs")
                .clear_on_escape(true)
                .w(FIELD_WIDTH)
                .max_w_full(),
        )
        .child(if found.is_empty() {
            Text::new("No herb has that name").secondary()
        } else {
            Text::new(found.join(", "))
        })
}

/// Give each search box its own input state and accessible name.
pub fn appearances(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let field = |key: &'static str,
                 appearance: SearchBoxAppearance,
                 label: &'static str,
                 window: &mut Window,
                 cx: &mut App| {
        let state = window.use_keyed_state(key, cx, move |window, cx| {
            InputState::new(window, cx).placeholder(label)
        });
        SearchBox::new(&state)
            .with_appearance(appearance)
            .accessibility_label(label)
            .w(FIELD_WIDTH)
            .max_w_full()
    };
    stack(Space::S)
        .items_start()
        .w_full()
        .child(field(
            "searchbox-example/outline",
            SearchBoxAppearance::Outline,
            "Outline",
            window,
            cx,
        ))
        .child(field(
            "searchbox-example/underline",
            SearchBoxAppearance::Underline,
            "Underline",
            window,
            cx,
        ))
        .child(field(
            "searchbox-example/filled-darker",
            SearchBoxAppearance::FilledDarker,
            "Filled darker",
            window,
            cx,
        ))
        .child(field(
            "searchbox-example/filled-lighter",
            SearchBoxAppearance::FilledLighter,
            "Filled lighter",
            window,
            cx,
        ))
}
