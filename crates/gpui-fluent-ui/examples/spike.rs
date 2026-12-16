//! Render four controls and a title bar on one
//! screen, for a side-by-side comparison with the Fluent UI React v9
//! reference page.
//!
//! ```text
//! cargo run -p gpui-fluent-ui --example spike
//! ```

use gpui_fluent_ui::assets::IconName;
use gpui_fluent_ui::base::input::InputState;
use gpui_fluent_ui::base::{CheckboxState, DialogHandle, h_flex, v_flex};
use gpui_fluent_ui::component::{
    Button, ButtonAppearance, Checkbox, Dialog, FluentSize, IconPosition, Input, InputAppearance,
    Sizable as _, Text, TextRole, TitleBar,
};
use gpui_fluent_ui::theme::{ActiveFluentTheme as _, FluentAppearance, FluentTheme};
use gpui_fluent_ui::*;
use std::time::Duration;

struct Spike {
    focus: FocusHandle,
    primary_focus: FocusHandle,
    checkbox_focus: FocusHandle,
    text: Entity<InputState>,
    filled: Entity<InputState>,
    disabled: Entity<InputState>,
    invalid: Entity<InputState>,
    checked: bool,
    dialog: DialogHandle,
}

impl Spike {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let text = cx.new(|cx| InputState::new(window, cx).placeholder("Placeholder"));
        let filled = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Filled")
                .default_value("Typed value")
        });
        let disabled = cx.new(|cx| InputState::new(window, cx).placeholder("Disabled"));
        disabled.update(cx, |state, cx| state.set_disabled(true, cx));
        let invalid = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Invalid")
                .default_value("not-an-email")
        });
        // The spike is screenshotted headlessly, where nothing can press Tab, so
        // the surface can be asked to start with one control focused. `main`
        // then flips the window's input modality, which is what makes the
        // focus ring visible; see the note there.
        let focus = cx.focus_handle().tab_stop(true);
        let checkbox_focus = cx.focus_handle().tab_stop(true);
        let primary_focus = cx.focus_handle().tab_stop(true);
        match std::env::var("SPIKE_FOCUS").as_deref() {
            Ok("primary") => window.focus(&primary_focus, cx),
            Ok("input") => text.update(cx, |state, cx| state.focus(window, cx)),
            Ok("checkbox") => window.focus(&checkbox_focus, cx),
            Ok(_) => window.focus(&focus, cx),
            Err(_) => {}
        }
        Self {
            focus,
            primary_focus,
            checkbox_focus,
            text,
            filled,
            disabled,
            invalid,
            checked: true,
            dialog: DialogHandle::new(std::env::var_os("SPIKE_DIALOG").is_some()),
        }
    }

    fn section(&self, title: &'static str, cx: &App) -> Div {
        v_flex()
            .gap_2()
            .child(Text::new(title).with_role(TextRole::Subtitle2))
            .child(
                div()
                    .h(px(1.))
                    .w_full()
                    .bg(cx.fluent().colors.neutral_stroke_2),
            )
    }

    fn buttons(&self, cx: &App) -> impl IntoElement {
        let appearances = [
            ("secondary", ButtonAppearance::Secondary),
            ("primary", ButtonAppearance::Primary),
            ("outline", ButtonAppearance::Outline),
            ("subtle", ButtonAppearance::Subtle),
            ("transparent", ButtonAppearance::Transparent),
        ];
        let sizes = [
            ("small", FluentSize::Small),
            ("medium", FluentSize::Medium),
            ("large", FluentSize::Large),
        ];
        self.section("Button", cx).child(
            v_flex()
                .gap_3()
                .children(appearances.map(|(name, appearance)| {
                    h_flex()
                        .gap_3()
                        .items_center()
                        .children(sizes.map(|(size_name, size)| {
                            Button::new(SharedString::from(format!("{name}-{size_name}")))
                                .with_appearance(appearance)
                                .with_size(size)
                                .label(name)
                        }))
                        .child(
                            Button::new(SharedString::from(format!("{name}-disabled")))
                                .with_appearance(appearance)
                                .label("disabled")
                                .disabled(true),
                        )
                }))
                .child(
                    h_flex()
                        .gap_3()
                        .items_center()
                        .children(sizes.map(|(size_name, size)| {
                            Button::new(SharedString::from(format!("icon-only-{size_name}")))
                                .with_size(size)
                                .icon(IconName::Edit)
                                .accessibility_label("Edit")
                        }))
                        .children(sizes.map(|(size_name, size)| {
                            Button::new(SharedString::from(format!("icon-label-{size_name}")))
                                .with_size(size)
                                .icon(IconName::Edit)
                                .label("Edit")
                        }))
                        .child(
                            Button::new("icon-label-primary")
                                .primary()
                                .icon(IconName::Add)
                                .label("New task"),
                        )
                        .child(
                            Button::new("icon-after")
                                .subtle()
                                .icon(IconName::ChevronDown)
                                .with_icon_position(IconPosition::After)
                                .label("More"),
                        ),
                ),
        )
    }

    fn inputs(&self, cx: &App) -> impl IntoElement {
        self.section("Input", cx).child(
            h_flex()
                .gap_3()
                .items_start()
                .child(div().w(px(180.)).child(Input::new(&self.text)))
                .child(
                    div().w(px(180.)).child(
                        Input::new(&self.filled).with_appearance(InputAppearance::FilledDarker),
                    ),
                )
                .child(div().w(px(180.)).child(Input::new(&self.disabled)))
                .child(
                    div()
                        .w(px(180.))
                        .child(Input::new(&self.invalid).invalid(true)),
                ),
        )
    }

    fn checkboxes(&self, cx: &App) -> impl IntoElement {
        self.section("Checkbox", cx).child(
            h_flex()
                .gap_6()
                .items_center()
                .child(Checkbox::new("unchecked").label("Unchecked"))
                .child(
                    Checkbox::new("checked")
                        .label("Checked")
                        .checked(self.checked)
                        .track_focus(&self.checkbox_focus),
                )
                .child(
                    Checkbox::new("mixed")
                        .label("Mixed")
                        .state(CheckboxState::Indeterminate),
                )
                .child(
                    Checkbox::new("disabled")
                        .label("Disabled")
                        .checked(true)
                        .disabled(true),
                ),
        )
    }
}

impl Render for Spike {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let dialog = self.dialog.clone();
        v_flex()
            .size_full()
            .child(TitleBar::new().title("Fluent 2 for GPUI — spike"))
            .child(
                v_flex()
                    .flex_1()
                    .gap_6()
                    .p_6()
                    .child(self.buttons(cx))
                    .child(self.inputs(cx))
                    .child(self.checkboxes(cx))
                    .child(
                        h_flex()
                            .gap_3()
                            .child(
                                Button::new("open-dialog")
                                    .primary()
                                    .label("Open dialog")
                                    .track_focus(&self.primary_focus)
                                    .on_click({
                                        let dialog = dialog.clone();
                                        move |_, window, cx| dialog.open(window, cx)
                                    }),
                            )
                            .child(
                                Button::new("focused")
                                    .label("Focused")
                                    .track_focus(&self.focus),
                            )
                            .child(Button::new("to-dark").label("Dark").on_click(|_, _, cx| {
                                FluentTheme::change(FluentAppearance::Dark, cx)
                            }))
                            .child(Button::new("to-light").label("Light").on_click(|_, _, cx| {
                                FluentTheme::change(FluentAppearance::Light, cx)
                            })),
                    ),
            )
            .child(
                Dialog::new("spike", &self.dialog)
                    .title("Rename project")
                    .description("This name is shown wherever the project appears.")
                    .child(Input::new(&self.text))
                    // A modal has no close button of its own: its actions
                    // are how it is answered.
                    .action(Button::new("cancel").label("Cancel").on_click({
                        let dialog = self.dialog.clone();
                        move |_, window, cx| dialog.close(window, cx)
                    }))
                    .action(Button::new("save").primary().label("Save").on_click({
                        let dialog = self.dialog.clone();
                        move |_, window, cx| dialog.close(window, cx)
                    })),
            )
    }
}

fn main() {
    gpui_fluent_ui::application()
        .with_assets(gpui_fluent_ui::assets::Assets)
        .run(|cx| {
            gpui_fluent_ui::init(cx).expect("the bundled font must load");
            match std::env::var("SPIKE_THEME").as_deref() {
                Ok("dark") => FluentTheme::change(FluentAppearance::Dark, cx),
                Ok("high-contrast") => FluentTheme::change(FluentAppearance::HighContrast, cx),
                _ => {}
            }
            let options = WindowOptions {
                // Small enough for the work area of a 1024x768 screen on every
                // platform, which is what a CI runner has: a window the system
                // has to shrink is a different size on each, and the captures
                // are compared across them.
                window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                    None,
                    size(px(1000.), px(660.)),
                    cx,
                ))),
                ..TitleBar::window_options()
            };
            let open = gpui_fluent_ui::open_window(options, cx, |window, cx| {
                cx.new(|cx| Spike::new(window, cx))
            });
            cx.spawn(async move |cx| {
                let (window, _view) = open.await?;
                if std::env::var_os("SPIKE_FOCUS").is_some() {
                    // Fluent's focus ring is a `focus_visible` style, which GPUI
                    // applies only while the last input the window saw was a key
                    // (`Window::last_input_was_keyboard`). Under Xvfb nothing can
                    // press one, and there is no public setter for the modality,
                    // so dispatch a keystroke no component binds: it flips the
                    // modality and moves nothing.
                    cx.background_executor()
                        .timer(Duration::from_millis(400))
                        .await;
                    cx.update_window(window, |_, window, cx| {
                        window.dispatch_keystroke(
                            Keystroke::parse("f13").expect("f13 is a keystroke"),
                            cx,
                        );
                    })?;
                }
                anyhow::Ok(())
            })
            .detach();
        });
}
