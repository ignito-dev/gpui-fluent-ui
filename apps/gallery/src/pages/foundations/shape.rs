//! The Shapes page: the three things Fluent defines a shape by. Its forms,
//! on the components that take them; the corner radii; and the stroke
//! widths, each drawn at its own size.

use gpui_fluent_ui::base::{TestSupportExt as _, h_flex, v_flex};
use gpui_fluent_ui::component::layout::{Grid, Space, Span, rhythm, row, stack};
use gpui_fluent_ui::component::{Avatar, Button, Popover, Switch, Text, TextRole};
use gpui_fluent_ui::theme::{ActiveFluentTheme as _, FluentTheme};
use gpui_fluent_ui::{
    AnyElement, AppContext as _, Context, Div, InteractiveElement as _, IntoElement, ParentElement,
    Pixels, Render, SharedString, Styled, Window, div,
};

use crate::layout;
use crate::pages::Page;
use crate::specimen::{self, Reading};

pub static PAGE: Page = Page::foundation("shape", "Shapes", |_, cx| {
    cx.new(|cx| ShapePage {
        reading: Reading::new(cx),
    })
    .into()
});

/// One length token: its name, and how to read it from a theme.
type Length = (&'static str, fn(&FluentTheme) -> Pixels);

const RADII: &[Length] = &[
    ("borderRadiusNone", |theme| theme.radius.none),
    ("borderRadiusSmall", |theme| theme.radius.small),
    ("borderRadiusMedium", |theme| theme.radius.medium),
    ("borderRadiusLarge", |theme| theme.radius.large),
    ("borderRadiusXLarge", |theme| theme.radius.xlarge),
    ("borderRadius2XLarge", |theme| theme.radius.xxlarge),
    ("borderRadius3XLarge", |theme| theme.radius.xxxlarge),
    ("borderRadius4XLarge", |theme| theme.radius.x4large),
    ("borderRadius5XLarge", |theme| theme.radius.x5large),
    ("borderRadius6XLarge", |theme| theme.radius.x6large),
    ("borderRadiusCircular", |theme| theme.radius.circular),
];

const STROKES: &[Length] = &[
    ("strokeWidthThin", |theme| theme.stroke.thin),
    ("strokeWidthThick", |theme| theme.stroke.thick),
    ("strokeWidthThicker", |theme| theme.stroke.thicker),
    ("strokeWidthThickest", |theme| theme.stroke.thickest),
];

/// The element id of the shape that draws the token named `name`.
pub fn shape_id(name: &str) -> SharedString {
    format!("shape/{name}").into()
}

/// A token's name over its value.
fn caption(name: impl Into<SharedString>, length: Pixels, cx: &Context<ShapePage>) -> Div {
    v_flex()
        .child(specimen::token_name(name, cx))
        .child(specimen::token_value(specimen::pixels(length), cx))
}

struct ShapePage {
    reading: Reading,
}

impl ShapePage {
    /// Fluent's four forms, each on a component that takes it, two columns
    /// of the grid each.
    fn render_forms(&self) -> Grid {
        let form = |name: &'static str, shown: AnyElement| {
            stack(rhythm::HEADING)
                .child(Text::new(name).with_role(TextRole::Body1Strong))
                .child(row(Space::S).h(layout::VISUAL_HEIGHT).child(shown))
        };
        let forms = [
            form(
                "Rectangle",
                Button::new("shape/rectangle")
                    .label("Button")
                    .into_any_element(),
            ),
            form(
                "Circle",
                Avatar::new("shape/circle")
                    .name("Ana Ruiz")
                    .into_any_element(),
            ),
            form(
                "Pill",
                Switch::new("shape/pill")
                    .accessibility_label("Switch")
                    .into_any_element(),
            ),
            form(
                "Beak",
                Popover::new("shape/beak")
                    .with_arrow(true)
                    .trigger(Button::new("shape/beak-trigger").label("Open a popover"))
                    .child(Text::new("The beak points at what opened it."))
                    .into_any_element(),
            ),
        ];
        Grid::new("shape/forms").items(Span::new(2), forms)
    }

    fn render_radii(&self, cx: &Context<Self>) -> Div {
        let theme = cx.fluent();
        let cells = RADII.iter().map(|(name, read)| {
            let radius = read(theme);
            v_flex()
                .flex_none()
                .w(layout::HUE_LANE_WIDTH)
                .gap(Space::S)
                .child(
                    div()
                        .id(shape_id(name))
                        .test_support()
                        .size(layout::SHAPE_SAMPLE_SIZE)
                        .rounded(radius)
                        .bg(theme.colors.neutral_background_3)
                        .border(theme.stroke.thin)
                        .border_color(theme.colors.neutral_stroke_accessible),
                )
                .child(caption(*name, radius, cx))
        });
        h_flex()
            .flex_wrap()
            .items_start()
            .gap_x(Space::Xxl)
            .gap_y(Space::L)
            .children(cells)
    }

    /// A rule of each stroke width.
    fn render_strokes(&self, cx: &Context<Self>) -> Div {
        let theme = cx.fluent();
        let rows = STROKES.iter().map(|(name, read)| {
            let width = read(theme);
            h_flex()
                .gap(Space::L)
                .child(
                    div()
                        .flex_none()
                        .w(layout::ELEVATION_CARD_WIDTH)
                        .child(caption(*name, width, cx)),
                )
                .child(
                    div()
                        .id(shape_id(name))
                        .test_support()
                        .flex_none()
                        .w(layout::ELEVATION_CARD_WIDTH)
                        .h(width)
                        .bg(theme.colors.neutral_stroke_accessible),
                )
        });
        v_flex().gap(Space::M).children(rows)
    }
}

impl Render for ShapePage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let radii = specimen::group("Corner radius")
            .w_full()
            .child(self.render_radii(cx));
        let strokes = specimen::group("Stroke width").child(self.render_strokes(cx));
        let forms = specimen::group("Forms").child(self.render_forms());

        let header = specimen::foundation_header(
            PAGE.label,
            "Compare corner radii and stroke widths to see how they define the edges of a \
             control.",
        );
        specimen::reading_page(&self.reading, header, [forms, radii, strokes])
    }
}
