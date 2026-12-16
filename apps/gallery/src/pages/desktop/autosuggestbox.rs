//! The AutoSuggestBox page and its isolated examples.

use gpui_fluent_ui::{
    AnyView, App, AppContext as _, Context, IntoElement, Render, ScrollHandle, Styled, Window,
};

use crate::case::{Case, State, Support};
use crate::pages::{Frame, Isolation, Page};
use crate::specimen::{Lane, Row};
use crate::{example, specimen};
use gpui_fluent_ui::component::{AutoSuggestBox, AutoSuggestBoxState, ListboxOption};

pub static PAGE: Page = Page::desktop(
    "autosuggestbox",
    "Auto suggest box",
    cases,
    |_, cx| view(None, cx),
    |case, _, cx| Some(view(Some(find(case)?), cx)),
    |case, _, cx| {
        Some(Isolation {
            view: view(Some(find(case)?), cx),
            frame: Frame::Fit,
            keyboard_focus: false,
        })
    },
);

const STATES: &[(State, &str)] = &[
    (State::Rest, "Editable"),
    (State::Readonly, "Read-only"),
    (State::Disabled, "Disabled"),
];

fn cases() -> Vec<Case> {
    STATES
        .iter()
        .map(|(state, _)| {
            Case::new(
                &[PAGE.slug, "query", state.segment()],
                *state,
                Support::Supported,
            )
        })
        .collect()
}

fn find(case: &Case) -> Option<State> {
    cases().contains(case).then_some(case.state())
}

fn field(state: State, window: &mut Window, cx: &mut App) -> AutoSuggestBox {
    let id = state.segment();
    let model = window.use_keyed_state(id, cx, |window, cx| {
        let model = AutoSuggestBoxState::new(window, cx);
        model.input().update(cx, |editor, cx| {
            editor.set_value("Travel", window, cx);
            editor.set_readonly(state == State::Readonly, cx);
            editor.set_disabled(state == State::Disabled, cx);
        });
        model
    });
    AutoSuggestBox::new(id, &model)
        .w_full()
        .accessibility_label("Search notes")
        .suggestions(["Travel plans", "Travel expenses"].map(|text| ListboxOption::new(text, text)))
}

fn view(isolated: Option<State>, cx: &mut App) -> AnyView {
    cx.new(|_| SuggestPage {
        isolated,
        scroll: ScrollHandle::new(),
    })
    .into()
}

struct SuggestPage {
    isolated: Option<State>,
    scroll: ScrollHandle,
}

impl Render for SuggestPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(state) = self.isolated {
            return field(state, window, cx).into_any_element();
        }
        let rows = STATES
            .iter()
            .map(|(state, title)| {
                Row::new(title, vec![field(*state, window, cx).into_any_element()])
            })
            .collect();
        let fields = specimen::states(
            "Queries",
            specimen::matrix(&["Search notes"], rows, Lane::Field),
        );
        let header = specimen::page_header(PAGE.label,
            "Type a query or choose a suggestion. Press Down to browse and Escape to keep what you typed.")
            .examples([
                example!(lead, autosuggestbox::lead(window, cx)),
                example!("Recent searches", autosuggestbox::recent(window, cx)),
            ]);
        specimen::component_page(&self.scroll, header, [fields]).into_any_element()
    }
}
