//! The ColorPicker page's examples.

use gpui_fluent_ui::component::layout::{Space, stack};
use gpui_fluent_ui::component::{
    ColorPicker, ColorPickerShape, ColorPickerState, Field, FieldValidationState, HsvColor, Input,
    InputState, Swatch, SwatchPicker, Text,
};
use gpui_fluent_ui::{
    App, IntoElement, ParentElement, Rgba, Styled, Window, prelude::FluentBuilder as _, rgb,
};

pub const SOURCE: &str = include_str!("colorpicker.rs");

fn rgb_hex(color: HsvColor) -> String {
    let Rgba { r, g, b, .. } = color.to_rgba();
    let byte = |channel: f32| (channel * 255.).round() as u8;
    format!("#{:02x}{:02x}{:02x}", byte(r), byte(g), byte(b))
}

/// Include opacity for translucent colours.
fn hex(color: HsvColor) -> String {
    let rgb = rgb_hex(color);
    let a = color.a;
    if a < 1. {
        format!("{rgb}, {}% opaque", (a * 100.).round())
    } else {
        rgb
    }
}

/// Read the shared picker state to update the highlight colour and opacity.
pub fn lead(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let color = window.use_keyed_state("colorpicker-example/highlight", cx, |_, _| {
        ColorPickerState::new(HsvColor::new(204., 0.8, 0.85, 1.))
    });
    let shown = hex(color.read(cx).color());
    stack(Space::S)
        .items_start()
        .child(ColorPicker::new(
            "colorpicker-example/highlight-colour",
            &color,
        ))
        .child(Text::new(format!("Highlight: {shown}")).secondary())
}

/// Hide the alpha slider when the text colour must stay opaque.
pub fn opaque(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let color = window.use_keyed_state("colorpicker-example/text", cx, |_, _| {
        ColorPickerState::new(HsvColor::new(0., 0., 0.2, 1.))
    });
    ColorPicker::new("colorpicker-example/text-colour", &color)
        .with_shape(ColorPickerShape::Square)
        .alpha(false)
}

/// Use the colour names as accessible labels for the swatches.
const THEME_COLOURS: [(u32, &str); 6] = [
    (0x0f6cbd, "Blue"),
    (0x038387, "Teal"),
    (0x13a10e, "Green"),
    (0xeaa300, "Marigold"),
    (0xd13438, "Cranberry"),
    (0x8764b8, "Lavender"),
];

/// Select a swatch, then fine-tune the accent colour with the picker.
pub fn with_swatches(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let color = window.use_keyed_state("colorpicker-example/accent", cx, |_, _| {
        ColorPickerState::new(HsvColor::from(rgb(0x0f6cbd)))
    });
    // Compare byte values to ignore rounding from HSV conversion.
    let current = hex(color.read(cx).color());
    let selected = THEME_COLOURS
        .into_iter()
        .find(|(colour, _)| hex(HsvColor::from(rgb(*colour))) == current)
        .map(|(_, name)| name);
    let swatches = THEME_COLOURS
        .into_iter()
        .map(|(colour, name)| Swatch::color(name, rgb(colour)).accessibility_label(name));
    let picked = color.clone();
    stack(Space::M)
        .items_start()
        .child(
            SwatchPicker::new("colorpicker-example/accent-start")
                .accessibility_label("Accent colour")
                .when_some(selected, |picker, value| picker.selected_value(value))
                .swatches(swatches)
                .on_change(move |value, _, cx| {
                    if let Some((colour, _)) = THEME_COLOURS
                        .into_iter()
                        .find(|(_, name)| *name == value.as_ref())
                    {
                        picked.update(cx, |state, cx| {
                            state.set_color(HsvColor::from(rgb(colour)), cx)
                        });
                    }
                }),
        )
        .child(ColorPicker::new("colorpicker-example/accent", &color).alpha(false))
}

/// Only a complete RGB triplet changes the picker.
fn parse_hex(text: &str, alpha: f32) -> Option<HsvColor> {
    let text = text.trim();
    let digits = text.strip_prefix('#').unwrap_or(text);
    if digits.len() != 6 || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let value = u32::from_str_radix(digits, 16).ok()?;
    Some(HsvColor::from(rgb(value)).with_alpha(alpha))
}

/// Pair exact hex entry with the picker and preserve the current opacity.
pub fn exact(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let color = window.use_keyed_state("colorpicker-example/exact", cx, |_, _| {
        ColorPickerState::new(HsvColor::new(204., 0.8, 0.85, 0.75))
    });
    let current = color.read(cx).color();
    let draft = window.use_keyed_state("colorpicker-example/draft", cx, |window, cx| {
        InputState::new(window, cx).default_value(rgb_hex(current))
    });
    let picker = ColorPicker::new("colorpicker-example/picker", &color).on_change({
        let draft = draft.clone();
        move |next, window, cx| {
            // Moving only the alpha slider must preserve an unfinished draft.
            if current.with_alpha(next.a) != *next {
                draft.update(cx, |input, cx| input.set_value(rgb_hex(*next), window, cx));
            }
        }
    });
    let input = Input::new(&draft).on_change(move |text, _, cx| {
        if let Some(next) = parse_hex(text, color.read(cx).color().a) {
            color.update(cx, |state, cx| state.set_color(next, cx));
        }
    });
    let field = Field::new("colorpicker-example/hex-field", "Hex colour")
        .control(input)
        .max_w_full();
    let field = if parse_hex(&draft.read(cx).value(), current.a).is_some() {
        field.hint("Enter six hex digits, such as #0f6cbd.")
    } else {
        field.with_validation(FieldValidationState::Error, "Enter six hex digits.")
    };
    stack(Space::S).items_start().child(picker).child(field)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_entry_preserves_alpha_and_ignores_incomplete_or_malformed_drafts() {
        for input in ["#0F6cBD", "0F6CBD", " #0f6cbd\n"] {
            let color = parse_hex(input, 0.375).unwrap();
            assert_eq!(rgb_hex(color), "#0f6cbd");
            assert_eq!(color.a, 0.375);
        }
        for input in [
            "", "#", "12345", "1234567", "+12345", "abcdéf", "##12345", "#11223z",
        ] {
            assert!(parse_hex(input, 0.5).is_none(), "{input}");
        }
    }
}
