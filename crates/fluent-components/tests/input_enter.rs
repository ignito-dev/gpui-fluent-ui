//! Enter in an [`Input`] and the things it shares a state or a dialog with.

mod common;

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use common::{SMALL_WINDOW, mount, on};
use fluent_components::{Button, Dialog, DialogHandle, Input};
use gpui_kit::base::input::InputState;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    AppContext as _, Entity, Focusable as _, InputEvent as _, InteractiveElement as _,
    IntoElement as _, KeyDownEvent, Keystroke, Modifiers, ParentElement as _, Styled as _,
    TestAppContext, Window, div, px,
};

/// Dispatches a plain Enter key-down without a draw before or after, as a
/// platform event arrives.
fn dispatch_enter_raw(window: &mut Window, modifiers: Modifiers, cx: &mut gpui_kit::App) {
    let key = Keystroke {
        modifiers,
        key: "enter".into(),
        key_char: None,
    };
    window.dispatch_event(
        KeyDownEvent {
            keystroke: key,
            is_held: false,
            prefer_character_input: false,
        }
        .to_platform_input(),
        cx,
    );
}

struct DropCounter(Rc<Cell<usize>>);

impl Drop for DropCounter {
    fn drop(&mut self) {
        self.0.set(self.0.get() + 1);
    }
}

// `on_enter` runs during the key event, before the dialog's default action,
// and sees the value the press was made on.
#[gpui_kit::test]
fn on_enter_runs_before_the_dialog_default_action_and_sees_the_value(cx: &mut TestAppContext) {
    let log: Rc<RefCell<Vec<String>>> = Rc::default();
    let dialog = DialogHandle::new(true);
    let state_slot: Rc<RefCell<Option<Entity<InputState>>>> = Rc::default();
    let window = mount(cx, SMALL_WINDOW, {
        let log = log.clone();
        let dialog = dialog.clone();
        let state_slot = state_slot.clone();
        move |window, cx| {
            let state = state_slot
                .borrow_mut()
                .get_or_insert_with(|| {
                    cx.new(|cx| InputState::new(window, cx).default_value("hello"))
                })
                .clone();
            let log_enter = log.clone();
            let log_default = log.clone();
            let state_for_enter = state.clone();
            let state_for_default = state.clone();
            vec![
                Dialog::new("d1", &dialog)
                    .title("Rename")
                    .child(Input::new(&state).id("name").on_enter(move |_, _, cx| {
                        log_enter
                            .borrow_mut()
                            .push(format!("on_enter:{}", state_for_enter.read(cx).value()));
                    }))
                    .default_action(Button::new("save").primary().label("Save").on_click(
                        move |_, window, cx| {
                            log_default
                                .borrow_mut()
                                .push(format!("default:{}", state_for_default.read(cx).value()));
                            state_for_default.update(cx, |s, cx| s.set_value("", window, cx));
                        },
                    ))
                    .into_any_element(),
            ]
        }
    });
    let state = state_slot.borrow().clone().unwrap();
    on(cx, window, |window, cx| {
        state.read(cx).focus_handle(cx).focus(window, cx);
        window.render_frame(cx);
        window.press("enter", cx);
    });
    assert_eq!(
        *log.borrow(),
        vec!["on_enter:hello".to_string(), "default:hello".to_string()],
        "on_enter runs before the default action and sees the field's value"
    );
}

// A default action that closes the dialog does not drop or delay `on_enter`.
#[gpui_kit::test]
fn on_enter_is_not_dropped_when_the_default_action_closes_the_dialog(cx: &mut TestAppContext) {
    let dialog = DialogHandle::new(true);
    let enter = Rc::new(Cell::new(0));
    let default = Rc::new(Cell::new(0));
    let state_slot: Rc<RefCell<Option<Entity<InputState>>>> = Rc::default();
    let window = mount(cx, SMALL_WINDOW, {
        let dialog = dialog.clone();
        let enter = enter.clone();
        let default = default.clone();
        let state_slot = state_slot.clone();
        move |window, cx| {
            let state = state_slot
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| InputState::new(window, cx)))
                .clone();
            let enter = enter.clone();
            let default = default.clone();
            let d_close = dialog.clone();
            vec![
                Dialog::new("d2", &dialog)
                    .title("Rename")
                    .child(
                        Input::new(&state)
                            .id("name")
                            .on_enter(move |_, _, _| enter.set(enter.get() + 1)),
                    )
                    .default_action(Button::new("save").primary().label("Save").on_click(
                        move |_, window, cx| {
                            default.set(default.get() + 1);
                            d_close.close(window, cx);
                        },
                    ))
                    .into_any_element(),
            ]
        }
    });
    let state = state_slot.borrow().clone().unwrap();
    on(cx, window, |window, cx| {
        state.read(cx).focus_handle(cx).focus(window, cx);
        window.render_frame(cx);
        window.press("enter", cx);
    });
    assert_eq!((enter.get(), default.get()), (1, 1));
}

// The same without the draw `Window::press` does: `on_enter` still runs before
// the dialog is closed.
#[gpui_kit::test]
fn on_enter_runs_before_the_default_action_closes_without_a_draw(cx: &mut TestAppContext) {
    let dialog = DialogHandle::new(true);
    let enter = Rc::new(Cell::new(0));
    let default = Rc::new(Cell::new(0));
    let open_when_enter_ran = Rc::new(Cell::new(true));
    let state_slot: Rc<RefCell<Option<Entity<InputState>>>> = Rc::default();
    let window = mount(cx, SMALL_WINDOW, {
        let dialog = dialog.clone();
        let enter = enter.clone();
        let default = default.clone();
        let open_when_enter_ran = open_when_enter_ran.clone();
        let state_slot = state_slot.clone();
        move |window, cx| {
            let state = state_slot
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| InputState::new(window, cx)))
                .clone();
            let enter = enter.clone();
            let default = default.clone();
            let open_when_enter_ran = open_when_enter_ran.clone();
            let d_read = dialog.clone();
            let d_close = dialog.clone();
            vec![
                Dialog::new("d3", &dialog)
                    .title("Rename")
                    .child(Input::new(&state).id("name").on_enter(move |_, _, _| {
                        enter.set(enter.get() + 1);
                        open_when_enter_ran.set(d_read.is_open());
                    }))
                    .default_action(Button::new("save").primary().label("Save").on_click(
                        move |_, window, cx| {
                            default.set(default.get() + 1);
                            d_close.close(window, cx);
                        },
                    ))
                    .into_any_element(),
            ]
        }
    });
    let state = state_slot.borrow().clone().unwrap();
    on(cx, window, |window, cx| {
        state.read(cx).focus_handle(cx).focus(window, cx);
        window.render_frame(cx);
        dispatch_enter_raw(window, Modifiers::none(), cx);
    });
    assert_eq!((enter.get(), default.get()), (1, 1));
    assert!(
        open_when_enter_ran.get(),
        "on_enter runs while the dialog is still open"
    );
}

// A dialog closed by `on_enter` does not run its default action.
#[gpui_kit::test]
fn closing_the_dialog_in_on_enter_skips_the_default_action(cx: &mut TestAppContext) {
    let dialog = DialogHandle::new(true);
    let enter = Rc::new(Cell::new(0));
    let default = Rc::new(Cell::new(0));
    let state_slot: Rc<RefCell<Option<Entity<InputState>>>> = Rc::default();
    let window = mount(cx, SMALL_WINDOW, {
        let dialog = dialog.clone();
        let enter = enter.clone();
        let default = default.clone();
        let state_slot = state_slot.clone();
        move |window, cx| {
            let state = state_slot
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| InputState::new(window, cx)))
                .clone();
            let enter = enter.clone();
            let default = default.clone();
            let d_close = dialog.clone();
            vec![
                Dialog::new("d4", &dialog)
                    .title("Rename")
                    .child(
                        Input::new(&state)
                            .id("name")
                            .on_enter(move |_, window, cx| {
                                enter.set(enter.get() + 1);
                                d_close.close(window, cx);
                            }),
                    )
                    .default_action(
                        Button::new("save")
                            .primary()
                            .label("Save")
                            .on_click(move |_, _, _| default.set(default.get() + 1)),
                    )
                    .into_any_element(),
            ]
        }
    });
    let state = state_slot.borrow().clone().unwrap();
    on(cx, window, |window, cx| {
        state.read(cx).focus_handle(cx).focus(window, cx);
        window.render_frame(cx);
        window.press("enter", cx);
    });
    assert_eq!(enter.get(), 1);
    assert_eq!(default.get(), 0, "a closed dialog runs no default action");
}

// Two Inputs over one state each keep their own handlers.
#[gpui_kit::test]
fn two_sibling_inputs_keep_their_own_on_enter(cx: &mut TestAppContext) {
    let h1 = Rc::new(Cell::new(0));
    let h2 = Rc::new(Cell::new(0));
    let state_slot: Rc<RefCell<Option<Entity<InputState>>>> = Rc::default();
    let window = mount(cx, SMALL_WINDOW, {
        let h1 = h1.clone();
        let h2 = h2.clone();
        let state_slot = state_slot.clone();
        move |window, cx| {
            let state = state_slot
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| InputState::new(window, cx)))
                .clone();
            let h1 = h1.clone();
            let h2 = h2.clone();
            vec![
                Input::new(&state)
                    .id("first")
                    .on_enter(move |_, _, _| h1.set(h1.get() + 1))
                    .w(px(240.))
                    .into_any_element(),
                Input::new(&state)
                    .id("second")
                    .on_enter(move |_, _, _| h2.set(h2.get() + 1))
                    .w(px(240.))
                    .into_any_element(),
            ]
        }
    });
    let state = state_slot.borrow().clone().unwrap();
    on(cx, window, |window, cx| {
        state.read(cx).focus_handle(cx).focus(window, cx);
        dispatch_enter_raw(window, Modifiers::none(), cx);
    });
    assert_eq!((h1.get(), h2.get()), (1, 1));
}

// A sibling Input with no handlers of its own does not wipe the first one's.
#[gpui_kit::test]
fn a_sibling_input_without_handlers_does_not_wipe_on_enter_or_on_change(cx: &mut TestAppContext) {
    let h1_enter = Rc::new(Cell::new(0));
    let h1_change = Rc::new(Cell::new(0));
    let state_slot: Rc<RefCell<Option<Entity<InputState>>>> = Rc::default();
    let window = mount(cx, SMALL_WINDOW, {
        let h1_enter = h1_enter.clone();
        let h1_change = h1_change.clone();
        let state_slot = state_slot.clone();
        move |window, cx| {
            let state = state_slot
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| InputState::new(window, cx)))
                .clone();
            let h1_enter = h1_enter.clone();
            let h1_change = h1_change.clone();
            vec![
                Input::new(&state)
                    .id("first")
                    .on_enter(move |_, _, _| h1_enter.set(h1_enter.get() + 1))
                    .on_change(move |_, _, _| h1_change.set(h1_change.get() + 1))
                    .w(px(240.))
                    .into_any_element(),
                Input::new(&state)
                    .id("second")
                    .w(px(240.))
                    .into_any_element(),
            ]
        }
    });
    let state = state_slot.borrow().clone().unwrap();
    on(cx, window, |window, cx| {
        state.read(cx).focus_handle(cx).focus(window, cx);
        dispatch_enter_raw(window, Modifiers::none(), cx);
        state.update(cx, |s, cx| s.insert("z", window, cx));
    });
    assert_eq!((h1_enter.get(), h1_change.get()), (1, 1));
}

// Two Inputs sharing one state in different wrappers, with default local ids,
// each keep their handler: the registry keys them by their global element id.
#[gpui_kit::test]
fn wrapped_inputs_with_default_ids_over_one_state_both_keep_on_enter(cx: &mut TestAppContext) {
    let h1 = Rc::new(Cell::new(0));
    let h2 = Rc::new(Cell::new(0));
    let state_slot: Rc<RefCell<Option<Entity<InputState>>>> = Rc::default();
    let window = mount(cx, SMALL_WINDOW, {
        let h1 = h1.clone();
        let h2 = h2.clone();
        let state_slot = state_slot.clone();
        move |window, cx| {
            let state = state_slot
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| InputState::new(window, cx)))
                .clone();
            let h1 = h1.clone();
            let h2 = h2.clone();
            vec![
                div()
                    .id("wrap-1")
                    .child(
                        Input::new(&state)
                            .on_enter(move |_, _, _| h1.set(h1.get() + 1))
                            .w(px(240.)),
                    )
                    .into_any_element(),
                div()
                    .id("wrap-2")
                    .child(
                        Input::new(&state)
                            .on_enter(move |_, _, _| h2.set(h2.get() + 1))
                            .w(px(240.)),
                    )
                    .into_any_element(),
            ]
        }
    });
    let state = state_slot.borrow().clone().unwrap();
    on(cx, window, |window, cx| {
        state.read(cx).focus_handle(cx).focus(window, cx);
        dispatch_enter_raw(window, Modifiers::none(), cx);
    });
    assert_eq!((h1.get(), h2.get()), (1, 1));
}

// A second wrapped Input with the same local id and no handler does not wipe
// the first's.
#[gpui_kit::test]
fn a_second_wrapped_input_with_the_same_local_id_does_not_wipe_on_enter(cx: &mut TestAppContext) {
    let h1 = Rc::new(Cell::new(0));
    let state_slot: Rc<RefCell<Option<Entity<InputState>>>> = Rc::default();
    let window = mount(cx, SMALL_WINDOW, {
        let h1 = h1.clone();
        let state_slot = state_slot.clone();
        move |window, cx| {
            let state = state_slot
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| InputState::new(window, cx)))
                .clone();
            let h1 = h1.clone();
            vec![
                div()
                    .id("wrap-a")
                    .child(
                        Input::new(&state)
                            .id("query")
                            .on_enter(move |_, _, _| h1.set(h1.get() + 1))
                            .w(px(240.)),
                    )
                    .into_any_element(),
                div()
                    .id("wrap-b")
                    .child(Input::new(&state).id("query").w(px(240.)))
                    .into_any_element(),
            ]
        }
    });
    let state = state_slot.borrow().clone().unwrap();
    on(cx, window, |window, cx| {
        state.read(cx).focus_handle(cx).focus(window, cx);
        dispatch_enter_raw(window, Modifiers::none(), cx);
    });
    assert_eq!(h1.get(), 1);
}

// An Input unmounted in this update keeps no handler, even before the app's
// effects are flushed: its slot is element state and goes with the frame.
#[gpui_kit::test]
fn an_unmounted_input_is_not_called_by_a_sibling_in_the_same_update(cx: &mut TestAppContext) {
    let show_a = Rc::new(Cell::new(true));
    let h_a = Rc::new(Cell::new(0));
    let h_b = Rc::new(Cell::new(0));
    let state_slot: Rc<RefCell<Option<Entity<InputState>>>> = Rc::default();

    let window = mount(cx, SMALL_WINDOW, {
        let show_a = show_a.clone();
        let h_a = h_a.clone();
        let h_b = h_b.clone();
        let state_slot = state_slot.clone();
        move |window, cx| {
            let state = state_slot
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| InputState::new(window, cx)))
                .clone();
            let mut out = Vec::new();
            if show_a.get() {
                let h_a = h_a.clone();
                out.push(
                    Input::new(&state)
                        .id("input-a")
                        .on_enter(move |_, _, _| h_a.set(h_a.get() + 1))
                        .w(px(240.))
                        .into_any_element(),
                );
            }
            let h_b = h_b.clone();
            out.push(
                Input::new(&state)
                    .id("input-b")
                    .on_enter(move |_, _, _| h_b.set(h_b.get() + 1))
                    .w(px(240.))
                    .into_any_element(),
            );
            out
        }
    });
    let state = state_slot.borrow().clone().unwrap();

    on(cx, window, |window, cx| {
        state.read(cx).focus_handle(cx).focus(window, cx);
        dispatch_enter_raw(window, Modifiers::none(), cx);
    });
    assert_eq!((h_a.get(), h_b.get()), (1, 1));

    show_a.set(false);
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        dispatch_enter_raw(window, Modifiers::none(), cx);
    });
    assert_eq!((h_a.get(), h_b.get()), (1, 2));
}

// The same for `on_change`: an Input unmounted in this update drops its
// handler synchronously with the frame, so a later edit cannot reach it.
#[gpui_kit::test]
fn an_unmounted_input_change_handler_is_dropped_with_the_frame(cx: &mut TestAppContext) {
    let show_a = Rc::new(Cell::new(true));
    let dropped = Rc::new(Cell::new(0));
    let calls = Rc::new(Cell::new(0));
    let state_slot: Rc<RefCell<Option<Entity<InputState>>>> = Rc::default();
    let window = mount(cx, SMALL_WINDOW, {
        let show_a = show_a.clone();
        let dropped = dropped.clone();
        let calls = calls.clone();
        let state_slot = state_slot.clone();
        move |window, cx| {
            let state = state_slot
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| InputState::new(window, cx)))
                .clone();
            let mut out = Vec::new();
            if show_a.get() {
                let calls = calls.clone();
                let counter = DropCounter(dropped.clone());
                out.push(
                    Input::new(&state)
                        .id("input-a")
                        .on_change(move |_, _, _| {
                            let _ = &counter;
                            calls.set(calls.get() + 1);
                        })
                        .w(px(240.))
                        .into_any_element(),
                );
            }
            out.push(
                Input::new(&state)
                    .id("input-b")
                    .w(px(240.))
                    .into_any_element(),
            );
            out
        }
    });
    let state = state_slot.borrow().clone().unwrap();

    on(cx, window, |window, cx| {
        state.update(cx, |state, cx| state.insert("x", window, cx));
    });
    assert_eq!(calls.get(), 1);
    let before_unmount = dropped.get();

    show_a.set(false);
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        assert_eq!(
            dropped.get(),
            before_unmount + 1,
            "the unmounted Input's on_change closure goes with the frame"
        );
        state.update(cx, |state, cx| state.insert("y", window, cx));
    });
    assert_eq!(calls.get(), 1);
}

// A state replaced on one Input in this update no longer reaches that Input's
// handler from the old state, before the app's effects are flushed.
#[gpui_kit::test]
fn a_switched_away_state_no_longer_calls_on_enter_in_the_same_update(cx: &mut TestAppContext) {
    let use_b = Rc::new(Cell::new(false));
    let h_a = Rc::new(Cell::new(0));
    let h_b = Rc::new(Cell::new(0));
    let state_a_slot: Rc<RefCell<Option<Entity<InputState>>>> = Rc::default();
    let state_b_slot: Rc<RefCell<Option<Entity<InputState>>>> = Rc::default();

    let window = mount(cx, SMALL_WINDOW, {
        let use_b = use_b.clone();
        let h_a = h_a.clone();
        let h_b = h_b.clone();
        let state_a_slot = state_a_slot.clone();
        let state_b_slot = state_b_slot.clone();
        move |window, cx| {
            let state_a = state_a_slot
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| InputState::new(window, cx)))
                .clone();
            let state_b = state_b_slot
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| InputState::new(window, cx)))
                .clone();
            let active = if use_b.get() { &state_b } else { &state_a };
            let h_a = h_a.clone();
            let h_b = h_b.clone();
            vec![
                Input::new(active)
                    .id("switcher")
                    .on_enter(move |_, _, _| h_a.set(h_a.get() + 1))
                    .w(px(240.))
                    .into_any_element(),
                Input::new(&state_a)
                    .id("stay-on-a")
                    .on_enter(move |_, _, _| h_b.set(h_b.get() + 1))
                    .w(px(240.))
                    .into_any_element(),
            ]
        }
    });
    let state_a = state_a_slot.borrow().clone().unwrap();
    let state_b = state_b_slot.borrow().clone().unwrap();

    use_b.set(true);
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        state_a.read(cx).focus_handle(cx).focus(window, cx);
        dispatch_enter_raw(window, Modifiers::none(), cx);
    });
    assert_eq!((h_a.get(), h_b.get()), (0, 1));

    on(cx, window, |window, cx| {
        state_b.read(cx).focus_handle(cx).focus(window, cx);
        dispatch_enter_raw(window, Modifiers::none(), cx);
    });
    assert_eq!((h_a.get(), h_b.get()), (1, 1));
}

// A dialog closed by on_enter runs no default action, even when on_enter
// keeps focus on the same InputState as it closes.
#[gpui_kit::test]
fn closing_the_dialog_in_on_enter_skips_the_default_action_with_restored_focus(
    cx: &mut TestAppContext,
) {
    let dialog = DialogHandle::new(true);
    let enter = Rc::new(Cell::new(0));
    let default = Rc::new(Cell::new(0));
    let still_focused = Rc::new(Cell::new(false));
    let state_slot: Rc<RefCell<Option<Entity<InputState>>>> = Rc::default();

    let window = mount(cx, SMALL_WINDOW, {
        let dialog = dialog.clone();
        let enter = enter.clone();
        let default = default.clone();
        let still_focused = still_focused.clone();
        let state_slot = state_slot.clone();
        move |window, cx| {
            let state = state_slot
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| InputState::new(window, cx)))
                .clone();
            let enter = enter.clone();
            let default = default.clone();
            let still_focused = still_focused.clone();
            let d_close = dialog.clone();
            let s_refocus = state.clone();
            vec![
                Dialog::new("dlg-refocus", &dialog)
                    .title("Edit")
                    .child(
                        Input::new(&state)
                            .id("dlg-in")
                            .on_enter(move |_, window, cx| {
                                enter.set(enter.get() + 1);
                                d_close.close(window, cx);
                                s_refocus.read(cx).focus_handle(cx).focus(window, cx);
                                still_focused
                                    .set(s_refocus.read(cx).focus_handle(cx).is_focused(window));
                            }),
                    )
                    .default_action(
                        Button::new("ok")
                            .primary()
                            .label("OK")
                            .on_click(move |_, _, _| default.set(default.get() + 1)),
                    )
                    .into_any_element(),
            ]
        }
    });
    let state = state_slot.borrow().clone().unwrap();
    on(cx, window, |window, cx| {
        state.read(cx).focus_handle(cx).focus(window, cx);
        window.render_frame(cx);
        window.press("enter", cx);
    });
    assert!(still_focused.get());
    assert_eq!((enter.get(), default.get()), (1, 0));
}

// A dialog closed and reopened directly in on_enter still runs no default
// action from the press that closed it.
#[gpui_kit::test]
fn a_dialog_reopened_directly_in_on_enter_runs_no_default_action(cx: &mut TestAppContext) {
    let dialog = DialogHandle::new(true);
    let enter = Rc::new(Cell::new(0));
    let default = Rc::new(Cell::new(0));
    let state_slot: Rc<RefCell<Option<Entity<InputState>>>> = Rc::default();

    let window = mount(cx, SMALL_WINDOW, {
        let dialog = dialog.clone();
        let enter = enter.clone();
        let default = default.clone();
        let state_slot = state_slot.clone();
        move |window, cx| {
            let state = state_slot
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| InputState::new(window, cx)))
                .clone();
            let enter = enter.clone();
            let default = default.clone();
            let d = dialog.clone();
            let s = state.clone();
            vec![
                Dialog::new("dlg-reopen-direct", &dialog)
                    .title("Next")
                    .child(
                        Input::new(&state)
                            .id("item-in")
                            .on_enter(move |_, window, cx| {
                                enter.set(enter.get() + 1);
                                d.close(window, cx);
                                d.open(window, cx);
                                s.read(cx).focus_handle(cx).focus(window, cx);
                            }),
                    )
                    .default_action(
                        Button::new("save")
                            .primary()
                            .label("Save")
                            .on_click(move |_, _, _| default.set(default.get() + 1)),
                    )
                    .into_any_element(),
            ]
        }
    });
    let state = state_slot.borrow().clone().unwrap();
    on(cx, window, |window, cx| {
        state.read(cx).focus_handle(cx).focus(window, cx);
        window.render_frame(cx);
        window.press("enter", cx);
    });
    assert!(dialog.is_open());
    assert_eq!(enter.get(), 1);
    assert_eq!(default.get(), 0);
}

// A dialog closed in on_enter and reopened synchronously in
// on_open_change(false) still runs no default action from that press.
#[gpui_kit::test]
fn a_dialog_reopened_in_on_open_change_runs_no_default_action(cx: &mut TestAppContext) {
    let dialog = DialogHandle::new(true);
    let reopen_once = Rc::new(Cell::new(true));
    let enter = Rc::new(Cell::new(0));
    let default = Rc::new(Cell::new(0));
    let state_slot: Rc<RefCell<Option<Entity<InputState>>>> = Rc::default();

    let window = mount(cx, SMALL_WINDOW, {
        let dialog = dialog.clone();
        let reopen_once = reopen_once.clone();
        let enter = enter.clone();
        let default = default.clone();
        let state_slot = state_slot.clone();
        move |window, cx| {
            let state = state_slot
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| InputState::new(window, cx)))
                .clone();
            let enter = enter.clone();
            let default = default.clone();
            let d_close = dialog.clone();
            let d_reopen = dialog.clone();
            let reopen_once = reopen_once.clone();
            vec![
                Dialog::new("dlg-reopen", &dialog)
                    .title("Next item")
                    .on_open_change(move |open, window, cx| {
                        if !*open && reopen_once.replace(false) {
                            d_reopen.open(window, cx);
                        }
                    })
                    .child(
                        Input::new(&state)
                            .id("item-in")
                            .on_enter(move |_, window, cx| {
                                enter.set(enter.get() + 1);
                                d_close.close(window, cx);
                            }),
                    )
                    .default_action(
                        Button::new("save")
                            .primary()
                            .label("Save")
                            .on_click(move |_, _, _| default.set(default.get() + 1)),
                    )
                    .into_any_element(),
            ]
        }
    });
    let state = state_slot.borrow().clone().unwrap();
    on(cx, window, |window, cx| {
        state.read(cx).focus_handle(cx).focus(window, cx);
        window.render_frame(cx);
        window.press("enter", cx);
    });
    assert!(dialog.is_open());
    assert_eq!(enter.get(), 1);
    assert_eq!(default.get(), 0);
}
