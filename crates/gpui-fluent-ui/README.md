# Fluent UI for GPUI

Build desktop apps for macOS, Windows and Linux (X11 or Wayland) with
Fluent 2 controls, light, dark and high-contrast themes and a customisable
brand palette. [GPUI Kit](https://gpui-kit.com) supplies focus, keyboard
navigation, text editing and accessibility through `gpui-base`.

Writing code with a coding agent, or new here? Read `agents/SKILL.md` in this
crate: which component to use for what, and the rules for a window.
`examples/app_shell.rs` is a whole window to start from.

## Open your first window

Use Rust 1.100 or newer. Linux also requires a Vulkan driver, which can be
a software renderer. Add this dependency to your application's `Cargo.toml`.

```toml
[dependencies]
gpui-fluent-ui = "=0.3.5-alpha"
```

Put this code in `src/main.rs`, then run `cargo run`. From the library
workspace, run the same example with `cargo run -p gpui-fluent-ui --example hello`.

```rust,no_run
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
```

If you use GPUI macros such as `#[derive(IntoElement)]` or `actions!`, add
this alias at the top of your crate so the macros can resolve `gpui`.

```rust
extern crate gpui_fluent_ui as gpui;
```

With the alias, a module below the root that uses those macros imports by name:
`use gpui_fluent_ui::*;` there fails with "`gpui` is ambiguous".

## Find an API

Use `gpui_fluent_ui::*` for GPUI itself and import the layers you need.

| Module | What it provides |
| --- | --- |
| `component` | Fluent controls such as Button, Input, DataGrid, Tree and Calendar |
| `theme` | Appearances, brand palette and colour roles |
| `tokens` | Fluent 2 design values |
| `assets` | Fonts and component icons |
| `base` | Unstyled behaviour from GPUI Kit |

Run `cargo doc -p gpui-fluent-ui --all-features --no-deps --open` in the
workspace to browse the API and examples.

## Choose a typeface

By default, the theme checks for Segoe UI Variable Text, then Segoe UI,
and falls back to bundled Selawik. Selawik uses Regular for Medium text.
On macOS it checks the fonts the system has: an application that registers a
Segoe font itself selects it with `set_font_family`.
For the same four UI weights on every platform, choose bundled Inter after
`gpui_fluent_ui::init(cx)` and before opening a window.

```rust
use gpui_fluent_ui::{App, theme::FluentTheme};

fn use_inter(cx: &mut App) {
    FluentTheme::update(|theme| theme.set_font_family("Inter"), cx);
}
```

## Cargo features

For a smaller build, set `default-features = false` and request the controls
you use. The first window above needs `features = ["button", "title_bar"]`.
To keep the standard controls with system fonts, disable defaults and use
`features = ["all-components"]`. Charts remain opt-in.

| Feature | Default | Effect |
| --- | --- | --- |
| `all-components` | Yes | Include the standard controls and desktop components. |
| `bundled-fonts` | Yes | Register Selawik and Inter (about 1.1 MB compressed). |
| `bundled-mono-font` | No | Register JetBrains Mono NL Regular and Bold (about 203 KB compressed / ~410 KB raw) as the monospace family. |
| `all-icons` | No | Access the full Fluent System Icons collection via `assets::FluentIcon` (about 3 MB). |
| `charts` | No | Use themed charts via `component::chart`. This feature pulls in `gpui-component`. |
| `test-support` | No | Enable GPUI's test harness and `gpui_fluent_ui::test` in `[dev-dependencies]`. |

## Compatibility and licence

The public API includes types from GPUI Kit 1.1.0 and GPUI 0.3.0. During 0.x, a new GPUI Kit version, a breaking API change or a
higher minimum Rust version raises the minor version. Other changes raise
the patch version.

The code uses Apache-2.0. See `fluent-assets` for the separate font and
icon licences. This independent project is unaffiliated with Microsoft.
