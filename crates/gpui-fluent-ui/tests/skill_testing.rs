//! A UI test of an application's view.

// The test macro writes paths into a crate named `gpui`.
extern crate gpui_fluent_ui as gpui;

// Name what you import: a glob would bring GPUI's `test` in place of Rust's.
use gpui_fluent_ui::base::Root;
use gpui_fluent_ui::component::Button;
use gpui_fluent_ui::test::TestWindowExt as _;
use gpui_fluent_ui::{
    AppContext as _, Context, IntoElement, Render, TestAppContext, Window, px, size,
};

struct Editor {
    saves: usize,
}

impl Render for Editor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Button::new("save")
            .label("Save")
            .on_click(cx.listener(|this, _, _, cx| {
                this.saves += 1;
                cx.notify();
            }))
    }
}

#[gpui_fluent_ui::test]
fn a_click_saves(cx: &mut TestAppContext) {
    cx.update(|cx| gpui_fluent_ui::init(cx).expect("the bundled font must load"));
    let view = cx.new(|_| Editor { saves: 0 });
    let window = cx.open_window(size(px(400.), px(300.)), {
        let view = view.clone();
        |window, cx| Root::new(view, window, cx)
    });
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("save", cx);
    })
    .expect("the window is open");
    view.read_with(cx, |view, _| assert_eq!(view.saves, 1));
}
