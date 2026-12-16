//! Minimal `gpui-fluent-ui` application (one window with a few common components:
//! `TitleBar`, `Button`, `Input`, `Checkbox`, `Menu`, `Text`) used by
//! `tools/bench` to measure the library's binary-size contribution next to a
//! bare GPUI Kit app.

use gpui_fluent_ui::component::layout::{Space, stack};
use gpui_fluent_ui::component::{
    Button, ButtonAppearance, Checkbox, CheckboxState, Input, InputState, Menu, MenuItem, MenuList,
    Text, TextRole, TitleBar,
};
use gpui_fluent_ui::{
    AppContext as _, Bounds, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _,
    Window, WindowBounds, WindowOptions, div, px, size,
};

struct MinimalApp {
    input: Entity<InputState>,
    checked: CheckboxState,
}

impl MinimalApp {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| InputState::new(window, cx).placeholder("Type here"));
        Self {
            input,
            checked: CheckboxState::Unchecked,
        }
    }
}

impl Render for MinimalApp {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .size_full()
            .child(TitleBar::new())
            .child(
                stack(Space::M)
                    .p(Space::L.pixels())
                    .child(Text::new("Minimal gpui-fluent-ui").with_role(TextRole::Title3))
                    .child(Input::new(&self.input))
                    .child(
                        Checkbox::new("minimal-check")
                            .label("Enable option")
                            .checked(matches!(self.checked, CheckboxState::Checked))
                            .on_change(cx.listener(|this, checked: &CheckboxState, _, cx| {
                                this.checked = *checked;
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("minimal-action")
                            .label("Save")
                            .with_appearance(ButtonAppearance::Primary),
                    )
                    .child(
                        Menu::new("minimal-menu")
                            .trigger(Button::new("minimal-menu-trigger").label("Options"))
                            .list(
                                MenuList::new()
                                    .entry(MenuItem::new("opt-a", "Action A"))
                                    .entry(MenuItem::new("opt-b", "Action B")),
                            ),
                    ),
            )
    }
}

fn main() {
    gpui_fluent_ui::application()
        .with_assets(gpui_fluent_ui::assets::Assets)
        .run(|cx| {
            gpui_fluent_ui::init(cx).expect("gpui-fluent-ui init");
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                    None,
                    size(px(640.), px(420.)),
                    cx,
                ))),
                ..TitleBar::window_options()
            };
            let opening = gpui_fluent_ui::open_window(options, cx, |window, cx| {
                cx.new(|cx| MinimalApp::new(window, cx))
            });
            cx.spawn(async move |_| {
                let _ = opening.await;
            })
            .detach();
        });
}
