//! Minimal bare GPUI Kit application (one window, one root, one label) used
//! as the size baseline next to [`minimal_fluent`].

use gpui_kit::base::Root;
use gpui_kit::{
    AppContext as _, Bounds, Context, IntoElement, ParentElement as _, Render, Styled as _, Window,
    WindowBounds, WindowOptions, div, px, size,
};

struct BareView;

impl Render for BareView {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().p(px(16.)).child("Hello GPUI Kit")
    }
}

fn main() {
    gpui_kit::application().run(|cx| {
        gpui_kit::base::init(cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                None,
                size(px(640.), px(420.)),
                cx,
            ))),
            ..Default::default()
        };
        let opening = cx.open_window(options, |window, cx| {
            let view = cx.new(|_| BareView);
            cx.new(|cx| Root::new(view, window, cx))
        });
        cx.spawn(async move |_| {
            let _ = opening.await;
        })
        .detach();
    });
}
