//! The smallest Fluent application: the example in the README.
//!
//! ```text
//! cargo run -p gpui-fluent-ui --example hello
//! ```

use gpui_fluent_ui::component::{Button, TitleBar};
use gpui_fluent_ui::*;

struct Hello;

impl Render for Hello {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        gpui_fluent_ui::base::v_flex()
            .size_full()
            .child(TitleBar::new().title("Hello"))
            .child(Button::new("save").primary().label("Save"))
    }
}

fn main() {
    gpui_fluent_ui::application()
        .with_assets(gpui_fluent_ui::assets::Assets)
        .run(|cx| {
            gpui_fluent_ui::init(cx).expect("the bundled font must load");
            gpui_fluent_ui::open_window(TitleBar::window_options(), cx, |_, cx| cx.new(|_| Hello))
                .detach();
        });
}
