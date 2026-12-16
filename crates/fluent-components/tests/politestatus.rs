//! Public live-region behaviour as seen in the window's AccessKit tree.

mod common;

use std::cell::Cell;
use std::rc::Rc;

use common::{
    SMALL_WINDOW, activate, announced_statuses, assert_single_status, mount, on,
    statuses_in_last_frame,
};
use fluent_components::{Dialog, DialogHandle, PoliteStatus};
use gpui_kit::{
    AnyWindowHandle, AppContext as _, Context, Entity, FocusHandle, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, StyleRefinement, Styled as _, TestAppContext,
    VisualTestContext, Window, deferred, div,
};

struct Editor {
    focus: FocusHandle,
    suggestion: Option<&'static str>,
    renders: usize,
}

impl Editor {
    fn new(cx: &mut Context<Self>) -> Self {
        Self {
            focus: cx.focus_handle(),
            suggestion: None,
            renders: 0,
        }
    }
}

impl Render for Editor {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.renders += 1;
        div()
            .child(div().id("editor").track_focus(&self.focus))
            .child(
                PoliteStatus::new("completion")
                    .message(self.suggestion.map(Into::into))
                    .focus(&self.focus),
            )
    }
}

fn suggest(cx: &mut TestAppContext, editor: &Entity<Editor>, text: Option<&'static str>) {
    editor.update(cx, |editor, cx| {
        editor.suggestion = text;
        cx.notify();
    });
}

fn focus(cx: &mut TestAppContext, window: AnyWindowHandle, editor: &Entity<Editor>) {
    activate(cx, window);
    on(cx, window, |window, cx| {
        let handle = editor.read(cx).focus.clone();
        handle.focus(window, cx);
    });
}

fn mount_editor(cx: &mut TestAppContext) -> (AnyWindowHandle, Entity<Editor>) {
    let editor = cx.new(Editor::new);
    let window = mount(cx, SMALL_WINDOW, {
        let editor = editor.clone();
        move |_, _| vec![editor.clone().into_any_element()]
    });
    focus(cx, window, &editor);
    (window, editor)
}

#[gpui_kit::test]
fn changes_and_clears_the_focused_editors_status(cx: &mut TestAppContext) {
    let (window, editor) = mount_editor(cx);
    let id = assert_single_status(&announced_statuses(cx, window), None);
    for text in [
        Some("print, 1 of 2"),
        Some("println, 2 of 2"),
        None,
        Some("print, 1 of 1"),
        Some(""),
    ] {
        suggest(cx, &editor, text);
        assert_eq!(
            assert_single_status(
                &announced_statuses(cx, window),
                text.filter(|s| !s.is_empty())
            ),
            id
        );
    }
}

#[gpui_kit::test]
fn unchanged_text_keeps_the_same_node_and_payload(cx: &mut TestAppContext) {
    let (window, editor) = mount_editor(cx);
    suggest(cx, &editor, Some("print"));
    let first = announced_statuses(cx, window);
    assert_single_status(&first, Some("print"));
    // A fresh render must give the platform no change to announce.
    suggest(cx, &editor, Some("print"));
    assert_eq!(announced_statuses(cx, window), first);
}

#[gpui_kit::test]
fn unfocused_editor_is_silent(cx: &mut TestAppContext) {
    let (window, editor) = mount_editor(cx);
    suggest(cx, &editor, Some("print"));
    assert_single_status(&announced_statuses(cx, window), Some("print"));
    on(cx, window, |window, cx| window.blur(cx));
    suggest(cx, &editor, Some("println"));
    assert_single_status(&announced_statuses(cx, window), None);
}

#[gpui_kit::test]
fn inactive_window_is_silent(cx: &mut TestAppContext) {
    let (window, editor) = mount_editor(cx);
    suggest(cx, &editor, Some("print"));
    assert_single_status(&announced_statuses(cx, window), Some("print"));
    VisualTestContext::from_window(window, cx).deactivate_window();
    suggest(cx, &editor, Some("println"));
    assert_single_status(&announced_statuses(cx, window), None);
}

#[gpui_kit::test]
fn modal_silences_the_editor_on_the_opening_frame(cx: &mut TestAppContext) {
    let editor = cx.new(Editor::new);
    let dialog = DialogHandle::new(false);
    let window = mount(cx, SMALL_WINDOW, {
        let (editor, dialog) = (editor.clone(), dialog.clone());
        move |_, _| {
            vec![
                editor.clone().into_any_element(),
                Dialog::new("confirm", &dialog)
                    .title("Save?")
                    .into_any_element(),
            ]
        }
    });
    focus(cx, window, &editor);
    suggest(cx, &editor, Some("print"));
    assert_single_status(&announced_statuses(cx, window), Some("print"));
    on(cx, window, |window, cx| {
        dialog.open(window, cx);
        window.draw(cx).clear(cx);
        assert_single_status(&statuses_in_last_frame(window), None);
    });
    suggest(cx, &editor, Some("println"));
    assert_single_status(&announced_statuses(cx, window), None);
}

#[gpui_kit::test]
fn cached_editor_survives_cache_hits_and_updates_inside_deferred_layers(cx: &mut TestAppContext) {
    let editor = cx.new(Editor::new);
    let window = mount(cx, SMALL_WINDOW, {
        let editor = editor.clone();
        move |_, _| {
            let view = editor
                .clone()
                .cached(StyleRefinement::default().size_full());
            vec![deferred(deferred(view)).into_any_element()]
        }
    });
    focus(cx, window, &editor);
    suggest(cx, &editor, Some("print"));
    let id = assert_single_status(&announced_statuses(cx, window), Some("print"));
    let renders = editor.read_with(cx, |editor, _| editor.renders);
    assert_eq!(
        assert_single_status(&announced_statuses(cx, window), Some("print")),
        id
    );
    assert_eq!(editor.read_with(cx, |editor, _| editor.renders), renders);
    suggest(cx, &editor, Some("println"));
    assert_eq!(
        assert_single_status(&announced_statuses(cx, window), Some("println")),
        id
    );
}

#[gpui_kit::test]
fn two_controls_can_use_the_same_local_status_id(cx: &mut TestAppContext) {
    let first = cx.new(Editor::new);
    let second = cx.new(Editor::new);
    let window = mount(cx, SMALL_WINDOW, {
        let (first, second) = (first.clone(), second.clone());
        move |_, _| {
            vec![
                first.clone().into_any_element(),
                second.clone().into_any_element(),
            ]
        }
    });
    suggest(cx, &first, Some("print"));
    suggest(cx, &second, Some("paste"));
    focus(cx, window, &first);
    let before = announced_statuses(cx, window);
    assert_eq!(before.len(), 2);
    let first_id = &before.iter().find(|s| s.2["label"] == "print").unwrap().0;
    let second_id = &before
        .iter()
        .find(|s| s.2.get("label").is_none())
        .unwrap()
        .0;
    assert_ne!(first_id, second_id);
    focus(cx, window, &second);
    let after = announced_statuses(cx, window);
    assert_eq!(after.len(), 2);
    assert!(
        after
            .iter()
            .any(|s| &s.0 == first_id && s.2.get("label").is_none())
    );
    assert!(
        after
            .iter()
            .any(|s| &s.0 == second_id && s.2["label"] == "paste")
    );
}

#[gpui_kit::test]
fn unmount_removes_the_status_on_the_first_draw(cx: &mut TestAppContext) {
    let editor = cx.new(Editor::new);
    let mounted = Rc::new(Cell::new(true));
    let window = mount(cx, SMALL_WINDOW, {
        let (editor, mounted) = (editor.clone(), mounted.clone());
        move |_, _| {
            if mounted.get() {
                vec![editor.clone().into_any_element()]
            } else {
                Vec::new()
            }
        }
    });
    focus(cx, window, &editor);
    suggest(cx, &editor, Some("print"));
    assert_single_status(&announced_statuses(cx, window), Some("print"));
    mounted.set(false);
    assert!(announced_statuses(cx, window).is_empty());
}

#[gpui_kit::test]
fn no_focus_handle_never_announces(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            PoliteStatus::new("completion")
                .message(Some("print".into()))
                .into_any_element(),
        ]
    });
    activate(cx, window);
    assert!(announced_statuses(cx, window).is_empty());
}

#[gpui_kit::test]
fn local_fallback_works_without_root(cx: &mut TestAppContext) {
    cx.update(fluent_components::init);
    let window = cx.open_window(SMALL_WINDOW, |_, cx| Editor::new(cx));
    let editor = window.root(cx).unwrap();
    let window = window.into();
    focus(cx, window, &editor);
    let id = assert_single_status(&announced_statuses(cx, window), None);
    suggest(cx, &editor, Some("print"));
    assert_eq!(
        assert_single_status(&announced_statuses(cx, window), Some("print")),
        id
    );
}

#[gpui_kit::test]
fn status_inside_modal_announces_while_page_status_is_silenced(cx: &mut TestAppContext) {
    let page_editor = cx.new(Editor::new);
    let modal_editor = cx.new(Editor::new);
    let dialog = DialogHandle::new(false);
    let window = mount(cx, SMALL_WINDOW, {
        let (page_editor, modal_editor, dialog) =
            (page_editor.clone(), modal_editor.clone(), dialog.clone());
        move |_, _| {
            vec![
                page_editor.clone().into_any_element(),
                Dialog::new("confirm", &dialog)
                    .title("Quick open")
                    .child(modal_editor.clone())
                    .into_any_element(),
            ]
        }
    });
    focus(cx, window, &page_editor);
    suggest(cx, &page_editor, Some("print"));
    let page_id = assert_single_status(&announced_statuses(cx, window), Some("print"));

    on(cx, window, |window, cx| dialog.open(window, cx));
    focus(cx, window, &modal_editor);
    suggest(cx, &modal_editor, Some("format"));
    let statuses = announced_statuses(cx, window);
    assert_eq!(
        statuses.len(),
        2,
        "expected page and modal status nodes: {statuses:?}"
    );
    assert!(
        statuses
            .iter()
            .any(|s| s.0 == page_id && s.2.get("label").is_none() && s.2.get("value").is_none()),
        "page status must stay silent behind modal: {statuses:?}"
    );
    assert!(
        statuses.iter().any(|s| {
            s.0 != page_id
                && s.2["label"].as_str() == Some("format")
                && s.2["value"].as_str() == Some("format")
        }),
        "modal status must announce on its own foreground layer: {statuses:?}"
    );
}

#[gpui_kit::test]
fn closing_window_cleans_up_without_affecting_another_window(cx: &mut TestAppContext) {
    let (first_window, first_editor) = mount_editor(cx);
    suggest(cx, &first_editor, Some("print"));
    assert_single_status(&announced_statuses(cx, first_window), Some("print"));
    // A leaked status entry would keep its copy of the focus handle alive.
    let first_focus = first_editor.read_with(cx, |editor, _| editor.focus.downgrade());
    drop(first_editor);

    let (second_window, second_editor) = mount_editor(cx);
    suggest(cx, &second_editor, Some("paste"));
    let second_id = assert_single_status(&announced_statuses(cx, second_window), Some("paste"));

    on(cx, first_window, |window, _| window.remove_window());
    cx.run_until_parked();
    assert!(
        first_focus.upgrade().is_none(),
        "closed window retained focus"
    );

    suggest(cx, &second_editor, Some("paste as text"));
    assert_eq!(
        assert_single_status(
            &announced_statuses(cx, second_window),
            Some("paste as text")
        ),
        second_id
    );
}
