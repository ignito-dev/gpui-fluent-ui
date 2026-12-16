//! The Elevation page: Fluent's shadows, on the surfaces they are cast from.

use gpui_fluent_ui::base::{TestSupportExt as _, h_flex, v_flex};
use gpui_fluent_ui::component::layout::Space;
use gpui_fluent_ui::component::{Text, TextRole, TextTone};
use gpui_fluent_ui::theme::{ActiveFluentTheme as _, FluentTheme};
use gpui_fluent_ui::{
    AppContext as _, BoxShadow, Context, Div, Hsla, InteractiveElement as _, IntoElement,
    ParentElement, Render, SharedString, Styled, Window, div,
};

use crate::layout;

use crate::pages::Page;
use crate::specimen::{self, Reading};

pub static PAGE: Page = Page::foundation("elevation", "Elevation", |_, cx| {
    cx.new(|cx| ElevationPage {
        reading: Reading::new(cx),
    })
    .into()
});

/// One shadow token: its name, what it is for, and how to read it from a
/// theme.
type Shadow = (
    &'static str,
    &'static str,
    fn(&FluentTheme) -> &Vec<BoxShadow>,
);

const NEUTRAL: &[Shadow] = &[
    ("shadow2", "A control at rest", |theme| {
        &theme.shadows.shadow_2
    }),
    ("shadow4", "A card", |theme| &theme.shadows.shadow_4),
    ("shadow8", "A menu or popover", |theme| {
        &theme.shadows.shadow_8
    }),
    ("shadow16", "A dialog or panel", |theme| {
        &theme.shadows.shadow_16
    }),
    ("shadow28", "A modal dialog", |theme| {
        &theme.shadows.shadow_28
    }),
    ("shadow64", "The top of the stack", |theme| {
        &theme.shadows.shadow_64
    }),
];

const BRAND: &[Shadow] = &[
    ("shadow2Brand", "A control at rest", |theme| {
        &theme.shadows.shadow_2_brand
    }),
    ("shadow4Brand", "A card", |theme| {
        &theme.shadows.shadow_4_brand
    }),
    ("shadow8Brand", "A menu or popover", |theme| {
        &theme.shadows.shadow_8_brand
    }),
    ("shadow16Brand", "A dialog or panel", |theme| {
        &theme.shadows.shadow_16_brand
    }),
    ("shadow28Brand", "A modal dialog", |theme| {
        &theme.shadows.shadow_28_brand
    }),
    ("shadow64Brand", "The top of the stack", |theme| {
        &theme.shadows.shadow_64_brand
    }),
];

/// The element id of the card that casts the shadow named `name`.
pub fn card_id(name: &str) -> SharedString {
    format!("elevation/{name}").into()
}

/// A shadow's layers as CSS writes them: offset, blur, and how opaque. A CSS
/// blur is twice the `blur_radius` the tokens carry for GPUI.
fn layers(shadow: &[BoxShadow]) -> String {
    shadow
        .iter()
        .map(|layer| {
            format!(
                "{} {} {} at {:.0}%",
                f32::from(layer.offset.x),
                specimen::pixels(layer.offset.y),
                specimen::pixels(layer.blur_radius * 2.),
                layer.color.a * 100.
            )
        })
        .collect::<Vec<_>>()
        .join(", ")
}

struct ElevationPage {
    reading: Reading,
}

impl ElevationPage {
    /// A surface with one card per shadow of `shadows` on it.
    fn surface(
        shadows: &[Shadow],
        ground: Hsla,
        card: Hsla,
        tone: TextTone,
        cx: &Context<Self>,
    ) -> Div {
        let theme = cx.fluent();
        let cards = shadows.iter().map(|(name, purpose, read)| {
            let shadow = read(theme);
            v_flex()
                .flex_none()
                .w(layout::ELEVATION_CARD_WIDTH)
                .gap(Space::M)
                .child(
                    div()
                        .id(card_id(name))
                        .test_support()
                        .h(layout::ELEVATION_CARD_HEIGHT)
                        .p(Space::M)
                        .rounded(theme.radius.xlarge)
                        // Fluent's own answer to a shadow nobody can see: a
                        // stroke that is transparent until high contrast,
                        // where a shadow on black says nothing.
                        .border(theme.stroke.thin)
                        .border_color(theme.colors.transparent_stroke)
                        .bg(card)
                        .shadow(shadow.clone())
                        .child(
                            Text::new(*name)
                                .with_role(TextRole::Body1Strong)
                                .with_tone(tone),
                        )
                        .child(
                            Text::new(*purpose)
                                .with_role(TextRole::Caption1)
                                .with_tone(tone),
                        ),
                )
                .child(specimen::token_value(layers(shadow), cx))
        });
        // Room on every side for the largest shadow to fall inside the
        // surface rather than be cut off at its edge.
        h_flex()
            .flex_wrap()
            .items_start()
            .p(layout::ELEVATION_SURFACE_PADDING)
            .gap_x(layout::ELEVATION_SURFACE_PADDING)
            .gap_y(layout::ELEVATION_ROW_GAP)
            .rounded(theme.radius.xlarge)
            .bg(ground)
            .children(cards)
    }
}

impl Render for ElevationPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = cx.fluent().colors;

        let neutral = specimen::section("Neutral").w_full().child(Self::surface(
            NEUTRAL,
            colors.neutral_background_2,
            colors.neutral_background_1,
            TextTone::Primary,
            cx,
        ));
        let brand = specimen::section("Brand").w_full().child(Self::surface(
            BRAND,
            colors.neutral_background_2,
            colors.brand_background,
            TextTone::OnBrand,
            cx,
        ));

        let header = specimen::foundation_header(
            PAGE.label,
            "Use shadows to show how far a surface sits above its background and draw attention \
             to raised content.",
        );
        specimen::reading_page(&self.reading, header, [neutral, brand])
    }
}
