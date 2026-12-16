//! The Brand ramp page: the sixteen steps of the active ramp, and the roles
//! the active appearance derives from each.

use gpui_fluent_ui::base::{h_flex, v_flex};
use gpui_fluent_ui::component::layout::Space;
use gpui_fluent_ui::component::{Text, TextRole};
use gpui_fluent_ui::theme::ActiveFluentTheme as _;
use gpui_fluent_ui::{
    AppContext as _, Context, IntoElement, ParentElement, Render, SharedString, Styled, Window,
};

use crate::brand::{SLOT_STEPS, derived_slots, slots};
use crate::example;
use crate::layout;
use crate::pages::Page;
use crate::specimen::{self, Reading, SwatchSize};

pub static PAGE: Page = Page::foundation("brand-ramp", "Brand ramp", |_, cx| {
    cx.new(|cx| BrandRampPage {
        reading: Reading::new(cx),
    })
    .into()
});

/// The element id of the swatch of the ramp step numbered `step`.
pub fn step_id(step: u16) -> SharedString {
    format!("brand-ramp/{step}").into()
}

struct BrandRampPage {
    reading: Reading,
}

impl Render for BrandRampPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.fluent();
        let ramp = slots(&theme.brand);
        let derived = derived_slots(theme);
        let high_contrast = theme.appearance.is_high_contrast();

        let steps = SLOT_STEPS.iter().zip(ramp).map(|(step, colour)| {
            v_flex()
                .flex_none()
                .gap(Space::Xs)
                .child(specimen::swatch(
                    step_id(*step),
                    colour,
                    SwatchSize::Step,
                    cx,
                ))
                .child(
                    Text::new(step.to_string())
                        .with_role(TextRole::Caption1Strong)
                        .secondary(),
                )
                .child(specimen::token_value(specimen::colour_value(colour), cx))
        });
        let strip = specimen::section("Ramp").w_full().child(
            h_flex()
                .flex_wrap()
                .items_start()
                .gap(Space::M)
                .children(steps),
        );

        // One row per step a role reads, in ramp order.
        let rows = SLOT_STEPS
            .iter()
            .zip(ramp)
            .enumerate()
            .filter_map(|(index, (step, colour))| {
                let names: Vec<&'static str> = theme
                    .colors
                    .roles()
                    .zip(&derived)
                    .filter(|(_, slot)| **slot == Some(index))
                    .map(|((name, _), _)| name)
                    .collect();
                (!names.is_empty()).then(|| {
                    h_flex()
                        .items_start()
                        .gap(Space::M)
                        .child(
                            h_flex()
                                .flex_none()
                                .w(layout::RAMP_STEP_LANE_WIDTH)
                                .gap(Space::S)
                                .child(specimen::swatch(
                                    SharedString::from(format!("brand-ramp/derived/{step}")),
                                    colour,
                                    SwatchSize::Chip,
                                    cx,
                                ))
                                .child(
                                    Text::new(step.to_string())
                                        .with_role(TextRole::Caption1Strong)
                                        .secondary(),
                                ),
                        )
                        .child(
                            h_flex()
                                .flex_1()
                                .min_w_0()
                                .flex_wrap()
                                .gap_x(Space::L)
                                .gap_y(Space::Xs)
                                .children(
                                    names.into_iter().map(|name| specimen::token_name(name, cx)),
                                ),
                        )
                })
            });
        let derivation = specimen::section("Roles by step")
            .w_full()
            .child(if high_contrast {
                v_flex().child(
                    Text::new(
                        "High contrast uses a separate palette, so no role reads the ramp \
                     and a brand switch changes nothing here.",
                    )
                    .secondary(),
                )
            } else {
                v_flex().gap(Space::M).children(rows)
            });

        let header = specimen::foundation_header(
            PAGE.label,
            "Switch between light and dark themes to see which steps supply each brand colour.",
        );
        let preview = specimen::section("Custom high contrast")
            .w_full()
            .child(specimen::examples([example!(
                lead,
                foundations::contrast(window, cx)
            )]));
        specimen::reading_page(&self.reading, header, [strip, derivation, preview])
    }
}
