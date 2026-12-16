//! Live previews of Fluent principles, foundations and components.
//!
//! Build the cards and summary from the same page registry as navigation.

use gpui_fluent_ui::assets::IconName;
use gpui_fluent_ui::base::{TestSupportExt as _, h_flex, v_flex};
use gpui_fluent_ui::component::layout::{
    Across, Grid, Page as LayoutPage, Section, SizeClass, Space, row,
};
use gpui_fluent_ui::component::{
    Button, Card, Icon, Sizable as _, Text, TextRole, Tooltip, TooltipRelationship,
};
use gpui_fluent_ui::theme::{ActiveFluentTheme as _, FluentTheme};
use gpui_fluent_ui::{
    AnyElement, App, AppContext as _, Context, ElementId, Hsla, InteractiveElement as _,
    IntoElement, ParentElement, Render, ScrollHandle, Styled, Window, div,
};

use super::stickers::{self, Sticker};
use super::{FOUNDATIONS, Group, Page};
use crate::layout;
use crate::shell::open_page;
use crate::specimen;

pub static PAGE: Page = Page {
    slug: "home",
    label: "Home",
    group: Group::Home,
    cases: Vec::new,
    open: |window, cx| cx.new(|cx| HomePage::new(window, cx)).into(),
    specimen: |_, _, _| None,
    isolate: |_, _, _| None,
};

/// Pair Fluent's opening line with a practical example from the gallery.
struct Principle {
    name: &'static str,
    fluent: &'static str,
    example: &'static str,
}

const PRINCIPLES: &[Principle] = &[
    Principle {
        name: "Natural on every platform",
        fluent: "You want to know what to do.",
        example: "Use familiar window controls and shortcuts on each platform. The title bar \
                  shows traffic lights on macOS and caption buttons on Windows and Linux.",
    },
    Principle {
        name: "Built for focus",
        fluent: "You want to stay in the flow.",
        example: "Keep surfaces neutral and use the brand colour to highlight actions. \
                  The gallery skips page transitions when you turn on reduced motion.",
    },
    Principle {
        name: "One for all, all for one",
        fluent: "You want to be included.",
        example: "Try the high contrast theme, navigate with the keyboard or use a screen \
                  reader to explore the controls.",
    },
    Principle {
        name: "Unmistakably Microsoft",
        fluent: "You want to recognize what you\u{2019}re looking for.",
        example: "Use Fluent System Icons and design tokens to give desktop and workspace \
                  controls the same visual language as Fluent UI React.",
    },
];

/// Give each grid a column limit. `Grid::balanced` distributes cards
/// evenly across rows as the page changes size.
fn card_across() -> Across {
    Across::new(1)
        .at_least(SizeClass::Medium, 2)
        .at_least(SizeClass::Large, 3)
        .at_least(SizeClass::XLarge, 4)
}

struct HomePage {
    /// Reveal focused cards as keyboard users move through the grids.
    scroll: ScrollHandle,
    /// Component previews in navigation order.
    sheet: Vec<(Group, Vec<Sticker>)>,
}

impl HomePage {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            scroll: ScrollHandle::new(),
            sheet: stickers::sheet(window, cx),
        }
    }

    fn summary(&self) -> String {
        let components: usize = self.sheet.iter().map(|(_, stickers)| stickers.len()).sum();
        format!(
            "Explore {components} components and {} design foundations for GPUI. \
             Change the theme or brand colour in the title bar to update the live previews.",
            FOUNDATIONS.len(),
        )
    }

    fn principles() -> Section {
        let cards = PRINCIPLES.iter().enumerate().map(|(index, principle)| {
            let id = ElementId::Name(format!("card/principle/{index}").into());
            Card::new(id)
                .child(card_title(principle.name).with_id(CARD_HEADING))
                .child(Text::new(principle.fluent))
                .child(Text::new(principle.example).secondary())
        });
        specimen::section("Design principles")
            .child(Grid::new("home/principles").balanced(card_across(), cards))
    }

    fn foundations(cx: &App) -> Section {
        let theme = cx.fluent();
        let cards = FOUNDATIONS.iter().map(|page| {
            Card::new(card_id("foundation", page))
                .child(heading_row(page))
                .child(
                    row(Space::S)
                        .h(layout::VISUAL_HEIGHT)
                        .children(foundation(page.slug, theme)),
                )
        });
        specimen::section("Foundations")
            .child(Grid::new("home/foundations").balanced(card_across(), cards))
    }

    fn group(group: Group, stickers: &[Sticker], window: &mut Window, cx: &mut App) -> Section {
        let cards = stickers.iter().map(|sticker| {
            let stage = sticker.stage(window, cx);
            Card::new(card_id("sticker", sticker.page()))
                .overflow_hidden()
                .child(heading_row(sticker.page()))
                .child(div().id(CARD_STAGE).test_support().child(stage))
        });
        specimen::section(group.label()).child(
            Grid::new(ElementId::Name(format!("home/{}", group.label()).into()))
                .balanced(card_across(), cards),
        )
    }
}

/// Stable selectors scoped to each home page card.
pub const CARD_HEADING: &str = "card-heading";
pub const CARD_STAGE: &str = "card-stage";

/// Identify a foundation or component card independently of grid position.
pub fn card_id(kind: &str, page: &Page) -> ElementId {
    ElementId::Name(format!("card/{kind}/{}", page.slug).into())
}

/// Keep the heading hierarchy independent of the compact visual style.
fn card_title(title: &'static str) -> Text {
    Text::new(title)
        .with_heading_level(3)
        .with_role(TextRole::Body1Strong)
}

fn heading_row(page: &'static Page) -> impl IntoElement {
    let open = Button::new(ElementId::Name(format!("open/{}", page.slug).into()))
        .subtle()
        .small()
        .icon(IconName::ArrowRight)
        .on_click(move |_, _, cx| open_page(page, cx));
    h_flex()
        .id(CARD_HEADING)
        .test_support()
        .justify_between()
        .gap(Space::S)
        .child(card_title(page.label))
        .child(
            Tooltip::new("open-tip", format!("Open {}", page.label))
                .with_relationship(TooltipRelationship::Label)
                .trigger(open),
        )
}

/// Render the preview from the active theme so it follows brand changes.
fn foundation(slug: &str, theme: &FluentTheme) -> Vec<AnyElement> {
    let colors = &theme.colors;
    let swatch = |colour: Hsla| {
        div()
            .size(Space::Xxxl)
            .rounded(theme.radius.medium)
            .border(theme.stroke.thin)
            .border_color(colors.neutral_stroke_2)
            .bg(colour)
            .into_any_element()
    };
    match slug {
        "colour" => [
            colors.neutral_background_1,
            colors.neutral_foreground_1,
            colors.brand_background,
            colors.palette_green_background_3,
            colors.palette_red_background_3,
        ]
        .into_iter()
        .map(swatch)
        .collect(),
        "brand-ramp" => {
            vec![
                h_flex()
                    .rounded(theme.radius.medium)
                    .overflow_hidden()
                    .children(
                        theme
                            .brand
                            .slots()
                            .into_iter()
                            .map(|step| div().w(Space::S).h(Space::Xxxl).bg(step)),
                    )
                    .into_any_element(),
            ]
        }
        "elevation" => [
            &theme.shadows.shadow_2,
            &theme.shadows.shadow_8,
            &theme.shadows.shadow_16,
        ]
        .into_iter()
        .map(|shadow| {
            div()
                .size(Space::Xxxl)
                .mx(theme.spacing.horizontal.xs)
                .rounded(theme.radius.medium)
                .border(theme.stroke.thin)
                .border_color(colors.transparent_stroke)
                .bg(colors.neutral_background_1)
                .shadow(shadow.clone())
                .into_any_element()
        })
        .collect(),
        "icons" => [
            IconName::Home,
            IconName::Search,
            IconName::Settings,
            IconName::Heart,
            IconName::Share,
        ]
        .into_iter()
        .map(|name| {
            Icon::new(name)
                .with_color(colors.neutral_foreground_2)
                .into_any_element()
        })
        .collect(),
        "layout" => [
            theme.spacing.horizontal.xs,
            theme.spacing.horizontal.s,
            theme.spacing.horizontal.m,
            theme.spacing.horizontal.l,
            theme.spacing.horizontal.xxl,
        ]
        .into_iter()
        .map(|width| {
            div()
                .w(width)
                .h(Space::Xxxl)
                .rounded(theme.radius.small)
                .bg(colors.brand_background)
                .into_any_element()
        })
        .collect(),
        "material" => {
            vec![
                div()
                    .relative()
                    .w(layout::MATERIAL_SAMPLE_WIDTH)
                    .h(layout::VISUAL_HEIGHT)
                    .rounded(theme.radius.medium)
                    .overflow_hidden()
                    .bg(colors.brand_background)
                    .child(
                        div()
                            .absolute()
                            .top_0()
                            .bottom_0()
                            .right_0()
                            .w(layout::VISUAL_HEIGHT)
                            .bg(colors.background_overlay),
                    )
                    .into_any_element(),
            ]
        }
        "motion" => {
            vec![
                v_flex()
                    .gap(theme.spacing.vertical.xs)
                    .children(
                        [
                            theme.duration.faster,
                            theme.duration.normal,
                            theme.duration.slower,
                        ]
                        .into_iter()
                        .map(|duration| {
                            // Scale each bar by one base font size per 100 ms.
                            div()
                                .w(theme.font_size.base_400 * (duration.as_millis() as f32 / 100.))
                                .h(theme.spacing.vertical.xs)
                                .rounded(theme.radius.circular)
                                .bg(colors.brand_background)
                        }),
                    )
                    .into_any_element(),
            ]
        }
        "shape" => [
            theme.radius.none,
            theme.radius.medium,
            theme.radius.xlarge,
            theme.radius.circular,
        ]
        .into_iter()
        .map(|radius| {
            div()
                .size(Space::Xxxl)
                .rounded(radius)
                .border(theme.stroke.thick)
                .border_color(colors.brand_stroke_1)
                .into_any_element()
        })
        .collect(),
        "typography" => {
            vec![
                h_flex()
                    .items_end()
                    .gap(theme.spacing.horizontal.m)
                    .child(Text::new("Aa").with_role(TextRole::Title1))
                    .child(Text::new("Aa").with_role(TextRole::Subtitle1))
                    .child(Text::new("Aa").with_role(TextRole::Body1))
                    .child(Text::new("Aa").with_role(TextRole::Caption1))
                    .into_any_element(),
            ]
        }
        _ => Vec::new(),
    }
}

impl Render for HomePage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut page = LayoutPage::new(specimen::PAGE_REGION)
            .title("Fluent 2 for GPUI")
            .description(self.summary())
            .track_scroll(&self.scroll)
            .child(Self::principles())
            .child(Self::foundations(cx));
        for (group, stickers) in &self.sheet {
            page = page.child(Self::group(*group, stickers, window, cx));
        }
        page
    }
}

#[cfg(test)]
mod tests {
    use gpui_fluent_ui::theme::FluentTheme;

    use super::{FOUNDATIONS, PRINCIPLES, foundation};

    #[test]
    fn every_foundation_has_a_picture() {
        let theme = FluentTheme::light();
        for page in FOUNDATIONS {
            assert!(!foundation(page.slug, &theme).is_empty(), "{}", page.slug);
        }
    }

    #[test]
    fn the_principles_are_fluents_four() {
        let names: Vec<&str> = PRINCIPLES.iter().map(|principle| principle.name).collect();
        assert_eq!(
            names,
            [
                "Natural on every platform",
                "Built for focus",
                "One for all, all for one",
                "Unmistakably Microsoft",
            ]
        );
    }
}
