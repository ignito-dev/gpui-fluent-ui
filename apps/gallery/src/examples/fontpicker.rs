//! The FontPicker page's examples.

use gpui_fluent_ui::component::layout::{Space, row};
use gpui_fluent_ui::component::{
    Combobox, ComboboxState, Dropdown, DropdownState, Field, FontPicker, FontPickerState,
    ListboxOption,
};
use gpui_fluent_ui::{App, Entity, IntoElement, ParentElement, SharedString, Styled, Window};

use crate::layout::{
    CONTROL_NARROW_WIDTH, FIELD_LEAST_WIDTH, FIELD_WIDTH, FONT_SIZE_WIDTH, FONT_STYLE_WIDTH,
};

pub const SOURCE: &str = include_str!("fontpicker.rs");

/// Use the bundled families for a stable list. To offer system fonts,
/// cache the result of `cx.text_system().all_font_names()` instead.
pub const FAMILIES: [&str; 2] = ["Inter", "Selawik"];

/// Check which styles each family supports before offering them.
const STYLES: [&str; 4] = ["Regular", "Italic", "Bold", "Bold italic"];

/// Offer font sizes in points.
const SIZES: [&str; 10] = ["8", "9", "10", "11", "12", "14", "16", "20", "24", "36"];

/// Retain each control's selection across frames.
fn kept(
    window: &mut Window,
    cx: &mut App,
    key: &'static str,
    first: &'static str,
) -> Entity<SharedString> {
    window.use_keyed_state(key, cx, move |_, _| SharedString::from(first))
}

/// Store the selected value for the next render.
fn write(value: Entity<SharedString>) -> impl Fn(&SharedString, &mut Window, &mut App) {
    move |picked: &SharedString, _, cx| {
        let picked = picked.clone();
        value.update(cx, |value, cx| {
            *value = picked;
            cx.notify();
        })
    }
}

/// Type part of a family name to filter the font previews.
pub fn lead(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let state = window.use_keyed_state("fontpicker-example/state", cx, FontPickerState::new);
    let family = kept(window, cx, "fontpicker-example/family", "Inter");
    Field::new("fontpicker-example/field", "Document font")
        .control(
            FontPicker::new("fontpicker/example/font", &state)
                .families(FAMILIES)
                .selected_value(family.read(cx).clone())
                .on_change(write(family)),
        )
        .w(FIELD_WIDTH)
}

/// Pair the family picker with separate controls for style and size.
pub fn with_style_and_size(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let font = window.use_keyed_state("fontpicker-composed/font", cx, FontPickerState::new);
    let style = window.use_keyed_state("fontpicker-composed/style", cx, DropdownState::new);
    let size = window.use_keyed_state("fontpicker-composed/size", cx, ComboboxState::new);
    let family = kept(window, cx, "fontpicker-composed/family", "Inter");
    let chosen_style = kept(window, cx, "fontpicker-composed/chosen-style", "Regular");
    let points = kept(window, cx, "fontpicker-composed/points", "11");
    row(Space::S)
        .child(
            Field::new("fontpicker-composed/font-field", "Font")
                .control(
                    FontPicker::new("fontpicker/composed/font", &font)
                        .families(FAMILIES)
                        .selected_value(family.read(cx).clone())
                        .with_min_width(FIELD_LEAST_WIDTH)
                        .on_change(write(family)),
                )
                .w(CONTROL_NARROW_WIDTH),
        )
        .child(
            Field::new("fontpicker-composed/style-field", "Style")
                .control(
                    Dropdown::new("fontpicker/composed/style", &style)
                        .options(STYLES.map(|name| ListboxOption::new(name, name)))
                        .selected_values([chosen_style.read(cx).clone()])
                        .with_min_width(FONT_STYLE_WIDTH)
                        .on_select(write(chosen_style)),
                )
                .w(FONT_STYLE_WIDTH),
        )
        .child(
            Field::new("fontpicker-composed/size-field", "Size")
                .control(
                    Combobox::new("fontpicker/composed/size", &size)
                        .options(SIZES.map(|points| ListboxOption::new(points, points)))
                        .selected_values([points.read(cx).clone()])
                        .with_min_width(FONT_SIZE_WIDTH)
                        .on_select(write(points)),
                )
                .w(FONT_SIZE_WIDTH),
        )
}
