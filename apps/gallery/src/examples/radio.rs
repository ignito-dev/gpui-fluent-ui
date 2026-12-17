//! The Radio page's examples.

use gpui_fluent_ui::component::layout::{Space, stack};
use gpui_fluent_ui::component::{Radio, RadioGroup, RadioGroupLayout, Sizable as _, Text};
use gpui_fluent_ui::{App, IntoElement, ParentElement, Window};

pub const SOURCE: &str = include_str!("radio.rs");

/// Each delivery option has a stable ID, label and supporting text.
const DELIVERY: [(&str, &str, &str); 3] = [
    (
        "radio-example/standard",
        "Standard",
        "3 to 5 working days, free",
    ),
    (
        "radio-example/express",
        "Express",
        "Next working day, £4.95",
    ),
    (
        "radio-example/collect",
        "Collect in store",
        "Ready in 2 hours, free",
    ),
];

/// Use the selected index to keep the checked option and delivery summary in sync.
pub fn lead(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let chosen = window.use_keyed_state("radio-example/delivery", cx, |_, _| 0usize);
    let index = *chosen.read(cx);
    stack(Space::M)
        .child(
            RadioGroup::new("radio-example/delivery-group")
                .accessibility_label("Delivery")
                .radios(
                    DELIVERY.iter().map(|(id, label, subtext)| {
                        Radio::new(*id).label(*label).subtext(*subtext)
                    }),
                )
                .selected_index(index)
                .on_change(move |index, _, cx| {
                    let index = *index;
                    chosen.update(cx, |chosen, cx| {
                        *chosen = index;
                        cx.notify();
                    })
                }),
        )
        .child(Text::new(format!("Delivery: {}", DELIVERY[index].1)).secondary())
}

/// Set the size once on the group for a compact row of choices.
pub fn horizontal(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let chosen = window.use_keyed_state("radio-example/theme", cx, |_, _| 2usize);
    RadioGroup::new("radio-example/theme-group")
        .small()
        .accessibility_label("Theme")
        .with_layout(RadioGroupLayout::Horizontal)
        .radios([
            Radio::new("radio-example/light").label("Light"),
            Radio::new("radio-example/dark").label("Dark"),
            Radio::new("radio-example/system").label("System"),
        ])
        .selected_index(*chosen.read(cx))
        .on_change(move |index, _, cx| {
            let index = *index;
            chosen.update(cx, |chosen, cx| {
                *chosen = index;
                cx.notify();
            })
        })
}

/// Disable a single unavailable option or the entire group.
pub fn disabled(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let chosen = window.use_keyed_state("radio-example/seat", cx, |_, _| 0usize);
    stack(Space::M)
        .child(
            RadioGroup::new("radio-example/seat-group")
                .accessibility_label("Seat")
                .radios([
                    Radio::new("radio-example/window").label("Window"),
                    Radio::new("radio-example/aisle").label("Aisle"),
                    Radio::new("radio-example/exit")
                        .label("Exit row")
                        .subtext("Sold out")
                        .disabled(true),
                ])
                .selected_index(*chosen.read(cx))
                .on_change(move |index, _, cx| {
                    let index = *index;
                    chosen.update(cx, |chosen, cx| {
                        *chosen = index;
                        cx.notify();
                    })
                }),
        )
        .child(
            RadioGroup::new("radio-example/meal-group")
                .accessibility_label("Meal")
                .disabled(true)
                .radios([
                    Radio::new("radio-example/meal").label("Meal"),
                    Radio::new("radio-example/none").label("No meal"),
                ])
                .selected_index(0),
        )
}
