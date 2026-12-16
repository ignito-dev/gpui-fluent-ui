//! Local theme previews for the Foundations pages.

use gpui_fluent_ui::component::layout::{Space, stack};
use gpui_fluent_ui::component::{Slider, SliderState, Switch, Text};
use gpui_fluent_ui::theme::{ActiveFluentTheme as _, ContrastPalette, FluentTheme};
use gpui_fluent_ui::{App, IntoElement, ParentElement, Styled, Window, rgb};

pub const SOURCE: &str = include_str!("foundations.rs");

/// Try a light or dark canvas. The canvas colour doubles as text on a highlight.
/// Install the theme at startup to use the same colours across the app.
pub fn contrast(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let light = window.use_keyed_state("contrast/light", cx, |_, _| false);
    let is_light = *light.read(cx);
    let palette = if is_light {
        ContrastPalette {
            canvas: rgb(0xfffce8).into(),
            text: rgb(0x171717).into(),
            highlight: rgb(0x422080).into(),
            link: rgb(0x002991).into(),
            disabled: rgb(0x545454).into(),
        }
    } else {
        ContrastPalette {
            canvas: rgb(0x111827).into(),
            text: rgb(0xffffff).into(),
            highlight: rgb(0xffcc00).into(),
            link: rgb(0x44eeff).into(),
            disabled: rgb(0xb0b0b0).into(),
        }
    };
    let preview = FluentTheme::high_contrast().with_contrast_palette(palette);
    let colors = &preview.colors;
    stack(Space::M)
        .w_full()
        .child(
            Switch::new("contrast/canvas")
                .label("Light canvas")
                .checked(is_light)
                .on_change(move |checked, _, cx| {
                    light.update(cx, |value, cx| {
                        *value = *checked;
                        cx.notify();
                    });
                }),
        )
        .child(
            stack(Space::S)
                .p(Space::M)
                .bg(colors.neutral_background_1)
                .border(preview.stroke.thin)
                .border_color(colors.neutral_stroke_1)
                .child(Text::new("Recent documents").with_color(colors.neutral_foreground_1))
                .child(
                    Text::new("Selected · Meeting notes")
                        .p(Space::S)
                        .bg(colors.neutral_background_1_selected)
                        .with_color(colors.neutral_foreground_1_selected),
                )
                .child(
                    Text::new("Offline · Archive").with_color(colors.neutral_foreground_disabled),
                )
                .child(Text::new("Link colour").with_color(colors.brand_foreground_link)),
        )
}

/// Increase text size and line height together. Let the paragraph wrap and
/// grow vertically, keeping the slider and the surrounding spacing unchanged.
pub fn text_scale(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let scale = window.use_keyed_state("typography/scale", cx, |_, _| {
        SliderState::new()
            .min(100.)
            .max(225.)
            .step(25.)
            .default_value(100.)
    });
    let percent = scale.read(cx).value().end();
    let preview = cx.fluent().clone().with_text_scale(percent / 100.);
    let body = preview.typography.body_1;
    stack(Space::S)
        .w_full()
        .min_w_0()
        .child(Text::new(format!("Text size · {percent:.0}%")))
        .child(Slider::new(&scale).accessibility_label("Text size in percent").w_full())
        .child(
            Text::new(
                "The library opens at nine. Return books at the desk or use the drop box by the front door.",
            )
            .w_full()
            .text_size(body.size)
            .line_height(body.line_height)
            .font_weight(body.weight),
        )
}
