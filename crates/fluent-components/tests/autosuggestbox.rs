//! Free text, explicit acceptance and keyboard ownership.
mod common;

use common::{
    SMALL_WINDOW, activate, announced_statuses, assert_list_at_end, assert_list_at_start,
    assert_option_ring_is_whole, assert_single_status, mount, on,
};
use fluent_components::dropdown::part;
use fluent_components::{AutoSuggestBox, AutoSuggestBoxState, ListboxOption};
use gpui_kit::test::{TestInput, TestQueryExt as _, TestWindowExt as _};
use gpui_kit::{
    AnyWindowHandle, AppContext as _, ElementInputHandler, Entity, Focusable as _, IntoElement,
    TestAppContext,
};
use std::{cell::RefCell, rc::Rc};

struct Fixture {
    window: AnyWindowHandle,
    state: Entity<AutoSuggestBoxState>,
    events: Rc<RefCell<Vec<String>>>,
}

impl Fixture {
    fn new(cx: &mut TestAppContext) -> Self {
        let state: Rc<RefCell<Option<Entity<AutoSuggestBoxState>>>> = Rc::default();
        let events: Rc<RefCell<Vec<String>>> = Rc::default();
        let window = mount(cx, SMALL_WINDOW, {
            let state = state.clone();
            let events = events.clone();
            move |window, cx| {
                let state = state
                    .borrow_mut()
                    .get_or_insert_with(|| cx.new(|cx| AutoSuggestBoxState::new(window, cx)))
                    .clone();
                let text = state.read(cx).input().read(cx).value();
                let edit = events.clone();
                let choose = events.clone();
                let submit = events.clone();
                vec![
                    AutoSuggestBox::new("fruit", &state)
                        .accessibility_label("Fruit")
                        .suggestions(
                            [
                                ListboxOption::new("a", "Apple"),
                                ListboxOption::new("p", "Pear"),
                                ListboxOption::new("x", "Plum").disabled(true),
                            ]
                            .into_iter()
                            .filter(|item| item.text().to_lowercase().contains(text.as_ref())),
                        )
                        .on_change(move |text, _, _| edit.borrow_mut().push(format!("edit {text}")))
                        .on_suggestion_chosen(move |item, _, _| {
                            choose.borrow_mut().push(format!("choose {}", item.value()))
                        })
                        .on_query_submitted(move |query, _, _| {
                            submit.borrow_mut().push(format!(
                                "submit {} {}",
                                query.text,
                                query
                                    .suggestion
                                    .as_ref()
                                    .map_or("-", |item| item.value().as_ref())
                            ))
                        })
                        .into_any_element(),
                ]
            }
        });
        activate(cx, window);
        let state = state.borrow().clone().unwrap();
        let fixture = Self {
            window,
            state,
            events,
        };
        fixture.press(cx, "tab");
        fixture
    }
    fn press(&self, cx: &mut TestAppContext, key: &str) {
        on(cx, self.window, |window, cx| {
            window.press(key, cx);
            window.render_frame(cx);
        });
    }
    fn type_text(&self, cx: &mut TestAppContext, text: &str) {
        on(cx, self.window, |window, cx| window.input(text, cx));
        cx.run_until_parked();
        on(cx, self.window, |window, cx| window.render_frame(cx));
    }
    fn status(&self, cx: &mut TestAppContext, text: Option<&str>) {
        assert_single_status(&announced_statuses(cx, self.window), text);
    }
}

#[gpui_kit::test]
fn enter_submits_free_text_with_or_without_matches(cx: &mut TestAppContext) {
    let f = Fixture::new(cx);
    f.type_text(cx, "p");
    f.status(cx, Some("3 suggestions"));
    f.press(cx, "enter");
    f.status(cx, None);
    f.type_text(cx, "ie ");
    f.status(cx, Some("No suggestions"));
    f.press(cx, "enter");
    assert_eq!(
        *f.events.borrow(),
        ["edit p", "submit p -", "edit pie ", "submit pie  -"]
    );
}

#[gpui_kit::test]
fn navigation_keeps_the_query_and_explicit_acceptance_precedes_submit(cx: &mut TestAppContext) {
    let f = Fixture::new(cx);
    f.type_text(cx, "p");
    f.press(cx, "down");
    f.status(cx, Some("Apple, 1 of 3"));
    f.press(cx, "escape");
    f.status(cx, None);
    on(cx, f.window, |window, cx| {
        assert!(!f.state.read(cx).is_open());
        assert_eq!(f.state.read(cx).input().read(cx).value(), "p");
        assert!(f.state.read(cx).focus_handle(cx).is_focused(window));
    });
    f.press(cx, "up");
    f.status(cx, Some("Plum, disabled, 3 of 3"));
    f.press(cx, "enter");
    assert_eq!(*f.events.borrow(), ["edit p"]);
    f.press(cx, "up");
    f.press(cx, "enter");
    assert_eq!(*f.events.borrow(), ["edit p", "choose p", "submit Pear p"]);
    f.status(cx, None);
}

#[gpui_kit::test]
fn a_scrolled_list_keeps_its_padding_at_the_ends_and_the_ring_whole(cx: &mut TestAppContext) {
    let state: Rc<RefCell<Option<Entity<AutoSuggestBoxState>>>> = Rc::default();
    let window = mount(cx, SMALL_WINDOW, move |window, cx| {
        let state = state
            .borrow_mut()
            .get_or_insert_with(|| cx.new(|cx| AutoSuggestBoxState::new(window, cx)))
            .clone();
        vec![
            AutoSuggestBox::new("fruit", &state)
                .accessibility_label("Fruit")
                .suggestions(
                    (0..30).map(|at| ListboxOption::new(format!("f{at}"), format!("Fruit {at}"))),
                )
                .into_any_element(),
        ]
    });
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        window.press("tab", cx);
        window.render_frame(cx);
        // Up in a closed list opens it on the last suggestion.
        window.press("up", cx);
        window.render_frame(cx);
        assert_list_at_end(window, part::LISTBOX, "f29", "opened", cx);
        for at in (0..29).rev() {
            window.press("up", cx);
            window.render_frame(cx);
            assert_option_ring_is_whole(window, part::LISTBOX, &format!("f{at}"), "up", cx);
        }
        assert_list_at_start(window, part::LISTBOX, "f0", "at the first", cx);
    });
}

#[gpui_kit::test]
fn pointer_choice_keeps_focus_and_does_not_emit_an_edit(cx: &mut TestAppContext) {
    let f = Fixture::new(cx);
    f.type_text(cx, "p");
    on(cx, f.window, |window, cx| {
        window.click("a", cx);
        window.render_frame(cx);
        assert!(f.state.read(cx).focus_handle(cx).is_focused(window));
        assert_eq!(f.state.read(cx).input().read(cx).value(), "Apple");
    });
    cx.run_until_parked();
    assert_eq!(*f.events.borrow(), ["edit p", "choose a", "submit Apple a"]);
}

#[gpui_kit::test]
fn composition_defers_edits_navigation_and_submission_until_commit(cx: &mut TestAppContext) {
    let f = Fixture::new(cx);
    let input = on(cx, f.window, |window, cx| {
        let input = f.state.read(cx).input().clone();
        let bounds = window.find(fluent_components::input::part::FIELD).bounds();
        TestInput::new(ElementInputHandler::new(bounds, input.clone()), window)
            .compose_text(None, "p", None, cx);
        input
    });
    cx.run_until_parked();
    f.press(cx, "down");
    f.press(cx, "enter");
    f.status(cx, None);
    assert!(f.events.borrow().is_empty());
    on(cx, f.window, |window, cx| {
        let bounds = window.find(fluent_components::input::part::FIELD).bounds();
        TestInput::new(ElementInputHandler::new(bounds, input.clone()), window)
            .commit_text("pe", cx);
    });
    cx.run_until_parked();
    f.status(cx, Some("1 suggestion"));
    assert_eq!(*f.events.borrow(), ["edit pe"]);
}

#[gpui_kit::test]
fn blur_keeps_text_and_clears_the_active_option(cx: &mut TestAppContext) {
    let f = Fixture::new(cx);
    f.type_text(cx, "p");
    f.press(cx, "down");
    on(cx, f.window, |window, cx| {
        let editors = window.find_all_by_role(gpui_kit::Role::EditableComboBox);
        assert_eq!(editors[0].label(), Some("Fruit"));
        assert_eq!(editors[0].expanded(), Some(true));
        window.blur(cx);
    });
    cx.run_until_parked();
    f.status(cx, None);
    on(cx, f.window, |_, cx| {
        let state = f.state.read(cx);
        assert!(!state.is_open());
        assert_eq!(state.active(), None);
        assert_eq!(state.input().read(cx).value(), "p");
    });
    assert_eq!(*f.events.borrow(), ["edit p"]);
}

#[gpui_kit::test]
fn read_only_blocks_choice_and_submission(cx: &mut TestAppContext) {
    let f = Fixture::new(cx);
    f.type_text(cx, "p");
    on(cx, f.window, |window, cx| {
        let input = f.state.read(cx).input().clone();
        input.update(cx, |input, cx| input.set_readonly(true, cx));
        window.render_frame(cx);
    });
    f.press(cx, "down");
    f.press(cx, "enter");
    f.status(cx, None);
    assert_eq!(*f.events.borrow(), ["edit p"]);
}

#[gpui_kit::test]
fn editing_after_navigation_forgets_the_highlight_even_if_it_still_matches(
    cx: &mut TestAppContext,
) {
    let f = Fixture::new(cx);
    f.type_text(cx, "p");
    f.press(cx, "down");
    f.press(cx, "down");
    f.status(cx, Some("Pear, 2 of 3"));
    f.type_text(cx, "e");
    f.status(cx, Some("1 suggestion"));
    f.press(cx, "enter");
    assert_eq!(*f.events.borrow(), ["edit p", "edit pe", "submit pe -"]);
}

#[gpui_kit::test]
fn translates_the_number_of_suggestions(cx: &mut TestAppContext) {
    use fluent_components::{BuiltinText, TextOverrides};
    cx.update(|cx| {
        TextOverrides::new(|key| match key {
            BuiltinText::SuggestionCount(n) => Some(format!("{n} propuestas").into()),
            _ => None,
        })
        .install(cx)
    });
    let f = Fixture::new(cx);
    f.type_text(cx, "p");
    f.status(cx, Some("3 propuestas"));
}

#[gpui_kit::test]
fn field_label_focuses_the_query(cx: &mut TestAppContext) {
    use fluent_components::{Field, field};
    let window = mount(cx, SMALL_WINDOW, |window, cx| {
        let state = window.use_keyed_state("state", cx, AutoSuggestBoxState::new);
        vec![
            Field::new("field", "Destination")
                .control(AutoSuggestBox::new("query", &state))
                .into_any_element(),
        ]
    });
    common::enable_a11y(cx, window);
    on(cx, window, |window, cx| {
        window.click(field::part::LABEL, cx);
        assert_eq!(common::said(window).1, "Destination");
    });
}

#[gpui_kit::test]
fn accepts_a_keyboard_choice_before_the_popup_paints(cx: &mut TestAppContext) {
    let f = Fixture::new(cx);
    on(cx, f.window, |window, cx| {
        window.press("down", cx);
        window.press("enter", cx);
    });
    assert_eq!(*f.events.borrow(), ["choose a", "submit Apple a"]);
}

#[gpui_kit::test]
fn escape_silences_an_empty_result_set(cx: &mut TestAppContext) {
    let f = Fixture::new(cx);
    f.type_text(cx, "xyz");
    f.status(cx, Some("No suggestions"));
    f.press(cx, "escape");
    f.status(cx, None);
}

#[gpui_kit::test]
fn disabled_suggestions_report_a_collapsed_editor(cx: &mut TestAppContext) {
    let f = Fixture::new(cx);
    on(cx, f.window, |window, cx| {
        let input = f.state.read(cx).input().clone();
        input.update(cx, |editor, cx| editor.set_disabled(true, cx));
        window.render_frame(cx);
        let editors = window.find_all_by_role(gpui_kit::Role::EditableComboBox);
        assert_eq!(editors.len(), 1);
        assert_eq!(editors[0].expanded(), Some(false));
    });
}
