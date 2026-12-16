//! UI integration tests for keyboard focus order across the styled controls.

mod common;

use std::{cell::OnceCell, rc::Rc};

use common::{SMALL_WINDOW, mount, on};
use fluent_components::{Button, Checkbox, Input};
use gpui_kit::base::{h_flex, input::InputState};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, Entity, IntoElement as _, ParentElement as _,
    Styled as _, TestAppContext, Window, px,
};

/// The controls a form mounts, in reading order.
const FORM: [&str; 5] = ["name-label", "name", "remember", "cancel", "save"];

struct Form {
    window: AnyWindowHandle,
    name: Entity<InputState>,
}

/// Mounts a small form: a button, an input, a checkbox, then a row of two
/// buttons. `disabled` names the controls to disable.
fn mount_form(cx: &mut TestAppContext, disabled: &'static [&'static str]) -> Form {
    let name = Rc::new(OnceCell::new());
    let window = mount(cx, SMALL_WINDOW, {
        let name = name.clone();
        move |window, cx| {
            let name = name
                .get_or_init(|| {
                    let state = cx.new(|cx| InputState::new(window, cx));
                    if disabled.contains(&"name") {
                        state.update(cx, |state, cx| state.set_disabled(true, cx));
                    }
                    state
                })
                .clone();
            let is_disabled = |id: &str| disabled.contains(&id);
            vec![
                Button::new("name-label")
                    .label("Name")
                    .disabled(is_disabled("name-label"))
                    .into_any_element(),
                Input::new(&name).w(px(240.)).into_any_element(),
                Checkbox::new("remember")
                    .label("Remember me")
                    .disabled(is_disabled("remember"))
                    .into_any_element(),
                h_flex()
                    .gap(px(8.))
                    .child(
                        Button::new("cancel")
                            .label("Cancel")
                            .disabled(is_disabled("cancel")),
                    )
                    .child(
                        Button::new("save")
                            .primary()
                            .label("Save")
                            .disabled(is_disabled("save")),
                    )
                    .into_any_element(),
            ]
        }
    });
    let name = name.get().expect("the form has rendered").clone();
    Form { window, name }
}

impl Form {
    /// Which of the form's controls holds keyboard focus.
    fn focused(&self, window: &Window, cx: &App) -> Option<&'static str> {
        let input_focused = self
            .name
            .read(cx)
            .presentation()
            .focus_handle()
            .is_focused(window);
        let mut focused: Vec<&'static str> = FORM
            .into_iter()
            .filter(|id| match *id {
                "name" => input_focused,
                id => window.find(id).focused() == Some(true),
            })
            .collect();
        assert!(
            focused.len() <= 1,
            "several controls report focus: {focused:?}"
        );
        focused.pop()
    }

    /// Presses `key` once per expected stop and returns where focus landed.
    fn walk(
        &self,
        key: &str,
        stops: usize,
        window: &mut Window,
        cx: &mut App,
    ) -> Vec<&'static str> {
        (0..stops)
            .map(|_| {
                window.press(key, cx);
                self.focused(window, cx).unwrap_or("<nothing>")
            })
            .collect()
    }
}

#[gpui_kit::test]
fn nothing_is_focused_before_the_first_tab(cx: &mut TestAppContext) {
    let form = mount_form(cx, &[]);

    on(cx, form.window, |window, cx| {
        assert_eq!(form.focused(window, cx), None);
        assert_eq!(window.focused(cx), None);
    });
}

#[gpui_kit::test]
fn tab_moves_focus_in_reading_order(cx: &mut TestAppContext) {
    let form = mount_form(cx, &[]);

    on(cx, form.window, |window, cx| {
        assert_eq!(form.walk("tab", FORM.len(), window, cx), FORM);
    });
}

#[gpui_kit::test]
fn shift_tab_moves_focus_in_reverse_reading_order(cx: &mut TestAppContext) {
    let form = mount_form(cx, &[]);

    on(cx, form.window, |window, cx| {
        // Walk to the end first, so the reverse walk starts from a known stop.
        form.walk("tab", FORM.len(), window, cx);
        assert_eq!(
            form.walk("shift-tab", FORM.len() - 1, window, cx),
            ["cancel", "remember", "name", "name-label"]
        );
    });
}

#[gpui_kit::test]
fn tab_wraps_from_the_last_control_to_the_first(cx: &mut TestAppContext) {
    let form = mount_form(cx, &[]);

    on(cx, form.window, |window, cx| {
        form.walk("tab", FORM.len(), window, cx);
        assert_eq!(form.walk("tab", 1, window, cx), ["name-label"]);
    });
}

#[gpui_kit::test]
fn shift_tab_wraps_from_the_first_control_to_the_last(cx: &mut TestAppContext) {
    let form = mount_form(cx, &[]);

    on(cx, form.window, |window, cx| {
        form.walk("tab", 1, window, cx);
        assert_eq!(form.walk("shift-tab", 1, window, cx), ["save"]);
    });
}

#[gpui_kit::test]
fn tab_skips_disabled_buttons_and_checkboxes(cx: &mut TestAppContext) {
    let form = mount_form(cx, &["name-label", "remember", "cancel"]);

    on(cx, form.window, |window, cx| {
        assert_eq!(
            form.walk("tab", 4, window, cx),
            ["name", "save", "name", "save"]
        );
    });
}

#[gpui_kit::test]
fn shift_tab_skips_disabled_buttons_and_checkboxes(cx: &mut TestAppContext) {
    let form = mount_form(cx, &["name-label", "remember", "cancel"]);

    on(cx, form.window, |window, cx| {
        form.walk("tab", 2, window, cx);
        assert_eq!(
            form.walk("shift-tab", 3, window, cx),
            ["name", "save", "name"]
        );
    });
}

// Base's `InputState` keeps its focus handle a tab stop when disabled
// (gpui-base 0.13.0 `input/base/state.rs`); the styled `Input` leaves the
// editor out of the tree while disabled so that Tab passes over it.
#[gpui_kit::test]
fn tab_skips_a_disabled_input(cx: &mut TestAppContext) {
    let form = mount_form(cx, &["name"]);

    on(cx, form.window, |window, cx| {
        assert_eq!(
            form.walk("tab", 4, window, cx),
            ["name-label", "remember", "cancel", "save"]
        );
    });
}

#[gpui_kit::test]
fn tab_from_a_clicked_control_continues_in_reading_order(cx: &mut TestAppContext) {
    let form = mount_form(cx, &[]);

    on(cx, form.window, |window, cx| {
        window.click("remember", cx);
        assert_eq!(form.focused(window, cx), Some("remember"));
        assert_eq!(form.walk("tab", 2, window, cx), ["cancel", "save"]);
    });
}

#[gpui_kit::test]
fn tab_out_of_an_input_leaves_its_text_alone(cx: &mut TestAppContext) {
    let form = mount_form(cx, &[]);

    on(cx, form.window, |window, cx| {
        form.walk("tab", 2, window, cx);
        window.input("Ada", cx);
        assert_eq!(form.walk("tab", 1, window, cx), ["remember"]);
        assert_eq!(form.walk("shift-tab", 1, window, cx), ["name"]);
        assert_eq!(form.name.read(cx).value(), "Ada");
    });
}

#[gpui_kit::test]
fn tab_index_orders_buttons_ahead_of_reading_order(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            Button::new("third")
                .label("Third")
                .tab_index(3)
                .into_any_element(),
            Button::new("first")
                .label("First")
                .tab_index(1)
                .into_any_element(),
            Button::new("second")
                .label("Second")
                .tab_index(2)
                .into_any_element(),
        ]
    });

    on(cx, window, |window, cx| {
        for expected in ["first", "second", "third"] {
            window.press("tab", cx);
            assert_eq!(
                window.find(expected).focused(),
                Some(true),
                "Tab should reach `{expected}`"
            );
        }
    });
}

#[gpui_kit::test]
fn tab_index_orders_checkboxes_ahead_of_reading_order(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            Checkbox::new("second")
                .label("Second")
                .tab_index(2)
                .into_any_element(),
            Checkbox::new("first")
                .label("First")
                .tab_index(1)
                .into_any_element(),
        ]
    });

    on(cx, window, |window, cx| {
        for expected in ["first", "second"] {
            window.press("tab", cx);
            assert_eq!(
                window.find(expected).focused(),
                Some(true),
                "Tab should reach `{expected}`"
            );
        }
    });
}
