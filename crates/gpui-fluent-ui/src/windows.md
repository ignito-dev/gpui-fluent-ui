# A first window

```no_run
use gpui_fluent_ui::{component::Button, *};

struct Hello;

impl Render for Hello {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().child(Button::new("go").primary().label("Let's go"))
    }
}

fn main() {
    gpui_fluent_ui::application()
        .with_assets(gpui_fluent_ui::assets::Assets)
        .run(|cx| {
            gpui_fluent_ui::init(cx).expect("fonts must load");
            gpui_fluent_ui::open_window(
                gpui_fluent_ui::component::TitleBar::window_options(),
                cx,
                |_, cx| cx.new(|_| Hello),
            )
            .detach();
        });
}
```

# Translucent window backgrounds

Surfaces are solid by default in 0.1.0: Fluent's window plugin paints
[`base::Root`] in `neutral_background_1`, and [`WindowOptions::default`]
uses [`WindowBackgroundAppearance::Opaque`]. To let a platform backdrop
such as Windows 11 Mica (`MicaBackdrop` or `MicaAltBackdrop`) or macOS blur
(`Blurred`) show through the window chrome while keeping an opaque content
pane on top, set `window_background` on [`WindowOptions`], refine
[`base::Root`]'s background to [`transparent_black`] (which runs after
Fluent's default root style), and paint the content pane in
`neutral_background_1`:

```no_run
use gpui_fluent_ui::{
    base::{Root, v_flex},
    component::TitleBar,
    theme::ActiveFluentTheme as _,
    *,
};

struct Workspace;

impl Render for Workspace {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content_bg = cx.fluent().colors.neutral_background_1;
        v_flex()
            .size_full()
            .child(TitleBar::new().title("Workspace").translucent(true))
            .child(div().flex_1().bg(content_bg))
    }
}

fn open(cx: &mut App) {
    let options = WindowOptions {
        window_background: WindowBackgroundAppearance::MicaBackdrop,
        ..TitleBar::window_options()
    };
    cx.open_window(options, |window, cx| {
        let view = cx.new(|_| Workspace);
        cx.new(|cx| Root::new(view, window, cx).bg(transparent_black()))
    })
    .detach();
}
```

For a window opened through [`open_window`], refine the root after creation
with `Root::update(window, cx, |root, _, cx| { root.style().background =
Some(transparent_black().into()); cx.notify(); })`, and switch the platform
backdrop at runtime with `Window::set_background_appearance` (for example
back to [`WindowBackgroundAppearance::Opaque`] in
[`theme::FluentAppearance::HighContrast`]). Under Linux client-side
decorations, Fluent's own window frame still paints `neutral_background_1`
behind the surface.
