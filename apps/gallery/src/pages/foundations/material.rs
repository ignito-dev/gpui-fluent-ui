//! Use theme tokens for solid surfaces and smoke. Offer a title bar
//! backdrop only when the platform provides one.

use gpui_fluent_ui::base::v_flex;
use gpui_fluent_ui::component::layout::{READING_WIDTH, Space, rhythm, row, stack};
use gpui_fluent_ui::component::{Switch, Text, TextRole};
use gpui_fluent_ui::theme::{ActiveFluentTheme as _, FluentTheme};
use gpui_fluent_ui::{
    App, AppContext as _, Context, Div, Hsla, IntoElement, ParentElement, Render, SharedString,
    Styled, Window, prelude::FluentBuilder as _,
};

use crate::pages::Page;
use crate::specimen::{self, Reading, SwatchSize};
use crate::{example, material};

pub static PAGE: Page = Page::foundation("material", "Material", |_, cx| {
    cx.new(|cx| MaterialPage {
        reading: Reading::new(cx),
    })
    .into()
});

/// One colour token: its name, and how to read it from a theme.
type Colour = (&'static str, fn(&FluentTheme) -> Hsla);

/// The solid surfaces, from the page's own layer back to the window's base.
const SOLID: &[Colour] = &[
    ("colorNeutralBackground1", |theme| {
        theme.colors.neutral_background_1
    }),
    ("colorNeutralBackground2", |theme| {
        theme.colors.neutral_background_2
    }),
    ("colorNeutralBackground3", |theme| {
        theme.colors.neutral_background_3
    }),
    ("colorNeutralBackground4", |theme| {
        theme.colors.neutral_background_4
    }),
];

const SMOKE: Colour = ("colorBackgroundOverlay", |theme| {
    theme.colors.background_overlay
});

/// Describe the gallery's platform fallbacks alongside the live sample.
const PLATFORMS: &[(&str, &str)] = &[
    ("Windows 11", "The title bar supports Mica."),
    (
        "macOS",
        "The system can blur the background behind the title bar.",
    ),
    (
        "Linux",
        "The title bar stays solid because the gallery cannot verify compositor blur.",
    ),
    (
        "Menus, popovers and tooltips",
        "These surfaces stay solid on every platform.",
    ),
    ("High contrast", "All surfaces stay solid."),
];

/// The element id of the swatch that draws the token named `name`.
pub fn material_id(name: &str) -> SharedString {
    format!("material/{name}").into()
}

/// A colour token: its swatch over its name and its value.
fn token((name, read): &Colour, cx: &App) -> Div {
    let colour = read(cx.fluent());
    v_flex()
        .flex_none()
        .gap(Space::S)
        .child(specimen::swatch(
            material_id(name),
            colour,
            SwatchSize::Step,
            cx,
        ))
        .child(
            v_flex()
                .child(specimen::token_name(*name, cx))
                .child(specimen::token_value(specimen::colour_value(colour), cx)),
        )
}

struct MaterialPage {
    reading: Reading,
}

impl MaterialPage {
    fn render_solid(&self, cx: &Context<Self>) -> Div {
        row(Space::L)
            .flex_wrap()
            .items_start()
            .children(SOLID.iter().map(|colour| token(colour, cx)))
    }

    /// Pair the overlay token with a dialog that uses it.
    fn render_smoke(&self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        stack(rhythm::HEADING)
            .items_start()
            .child(token(&SMOKE, cx))
            .child(specimen::examples([example!(
                lead,
                dialog::lead(window, cx)
            )]))
    }

    /// The system's backdrop behind this window, where there is one.
    fn render_backdrop(&self, cx: &Context<Self>) -> Div {
        let high_contrast = cx.fluent().appearance.is_high_contrast();
        let stack = stack(Space::S).items_start();
        let Some(backdrop) = material::offered() else {
            return stack.child(Text::new(
                "The gallery uses a solid window background on this platform.",
            ));
        };
        stack
            .child(
                Switch::new("material/backdrop-switch")
                    .label(format!("Show {} behind the title bar", backdrop.name))
                    .checked(material::backdrop_shown(cx))
                    .disabled(high_contrast)
                    .on_change(|shown: &bool, window, cx| {
                        material::show_backdrop(*shown, window, cx);
                    }),
            )
            .when(high_contrast, |stack| {
                stack.child(Text::new("High contrast turns off the backdrop.").secondary())
            })
    }

    fn render_platforms(&self, _: &Context<Self>) -> Div {
        let rows = PLATFORMS.iter().map(|(platform, gets)| {
            v_flex()
                .max_w(READING_WIDTH)
                .child(Text::new(*platform).with_role(TextRole::Body1Strong))
                .child(Text::new(*gets))
        });
        stack(rhythm::HEADING).children(rows)
    }
}

impl Render for MaterialPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let solid = specimen::group("Solid").child(self.render_solid(cx));
        let smoke = specimen::group("Smoke").child(self.render_smoke(window, cx));
        let backdrop = specimen::group("Mica and acrylic").child(self.render_backdrop(cx));
        let platforms = specimen::group("On each platform").child(self.render_platforms(cx));

        let header = specimen::foundation_header(
            PAGE.label,
            "Compare solid surfaces, window backdrops and the smoke layer behind a dialog.",
        );
        specimen::reading_page(&self.reading, header, [solid, smoke, backdrop, platforms])
    }
}
