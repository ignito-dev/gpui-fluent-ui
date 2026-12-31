# Colour and type

A hard-coded colour or font breaks dark mode, High Contrast, brand colours and
the user's choice. Components colour themselves. For what you draw, read
`cx.fluent()` (`theme::ActiveFluentTheme`):

| For | Use |
| --- | --- |
| Surfaces | `colors.neutral_background_1` to `neutral_background_6` |
| Text | `colors.neutral_foreground_1` (main), `neutral_foreground_2` (supporting) |
| Lines | `colors.neutral_stroke_2`, width `stroke` |
| Brand fill and text on it | `colors.brand_background`, `colors.neutral_foreground_on_brand` |
| Corners, code face | `radius`, `mono_family` |
| Spacing | `component::layout::Space` |

Text is `component::Text` with a `TextRole`, not `text_sm()` and friends: a
role is size, line height and weight together, and follows the theme's font.
`Title3` to `Title1` for pages, `Subtitle1` and `Subtitle2` for panels, `Body1`
(default) and `Body1Strong` for rows, `Caption1` for second lines. `secondary`
and `danger` set the tone. A `Text` is one line unless it has `wrap(true)`.

```rust
use gpui_fluent_ui::component::{Text, TextRole};
use gpui_fluent_ui::theme::ActiveFluentTheme as _;
use gpui_fluent_ui::{App, Div, ParentElement as _, Styled as _, div};

fn summary(cx: &App) -> Div {
    div()
        .border_1()
        .border_color(cx.fluent().colors.neutral_stroke_2)
        .child(Text::new("Build log").with_role(TextRole::Subtitle2))
        .child(
            div()
                .font_family(cx.fluent().mono_family.clone())
                .child("cargo build"),
        )
}
```

Appearance: `FluentTheme::change`, or
[follow the system](app-shell.md#following-the-system-theme). Brand:
`FluentTheme::change_brand`.
