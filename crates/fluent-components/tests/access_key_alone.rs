//! Access keys with only the controls that have them built: neither menus nor
//! dialogs are needed. Run with
//! `--no-default-features --features button,checkbox`.
#![cfg(all(feature = "button", feature = "checkbox"))]

mod common;

use std::{cell::Cell, rc::Rc};

use common::{SMALL_WINDOW, activate, is_focused, mount, on};
use fluent_components::{Button, Checkbox};
use gpui_kit::test::{TestEventExt as _, TestWindowExt as _};
use gpui_kit::{IntoElement as _, Modifiers, OperatingSystem, PlatformInfo, TestAppContext};

#[gpui_kit::test]
fn a_button_and_a_checkbox_answer_and_underline_their_keys(cx: &mut TestAppContext) {
    let info = cx.read(|cx| cx.platform_info());
    let os = OperatingSystem::Linux;
    cx.set_platform_info(PlatformInfo { os, ..info });
    let (clicks, changes) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(0)));
    let window = mount(cx, SMALL_WINDOW, {
        let (clicks, changes) = (clicks.clone(), changes.clone());
        move |_, _| {
            let (clicks, changes) = (clicks.clone(), changes.clone());
            vec![
                Button::new("save")
                    .label("Save")
                    .access_key('s')
                    .on_click(move |_, _, _| clicks.set(clicks.get() + 1))
                    .into_any_element(),
                Checkbox::new("case")
                    .label("Match case")
                    .access_key('c')
                    .on_change(move |_, _, _| changes.set(changes.get() + 1))
                    .into_any_element(),
            ]
        }
    });
    activate(cx, window);
    on(cx, window, |window, cx| {
        // Nothing has focus yet: the key works, and Alt is not heard.
        window.press("alt-s", cx);
        assert_eq!((clicks.get(), changes.get()), (1, 0));
        assert!(is_focused(window, "save"));
        window.press("alt-c", cx);
        assert_eq!((clicks.get(), changes.get()), (1, 1));
        assert!(is_focused(window, "case"));
        let alt = Modifiers {
            alt: true,
            ..Modifiers::default()
        };
        window.change_modifiers(alt, cx);
        window.render_frame(cx);
        assert_eq!(window.painted_underlines().len(), 2);
        window.change_modifiers(Modifiers::default(), cx);
        window.render_frame(cx);
        assert_eq!(window.painted_underlines().len(), 0);
    });
}
