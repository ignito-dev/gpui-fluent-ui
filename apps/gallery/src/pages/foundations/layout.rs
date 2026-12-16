//! Derive grid measurements from the page region on each render. Use the
//! same [`GridLines`] as the overlay so the two stay aligned on resize.

use gpui_fluent_ui::base::{TestSupportExt as _, h_flex, v_flex};
use gpui_fluent_ui::component::layout::{
    Grid, GridLines, SizeClass, Space, Span, is_grid_overlay_shown, region_width, rhythm,
    show_grid_overlay, stack,
};
use gpui_fluent_ui::component::{Switch, Text, TextRole};
use gpui_fluent_ui::theme::ActiveFluentTheme as _;
use gpui_fluent_ui::tokens::SpacingScale;
use gpui_fluent_ui::{
    App, AppContext as _, Context, Div, InteractiveElement as _, IntoElement, ParentElement,
    Pixels, Render, SharedString, Styled, Window, div,
};

use crate::layout;
use crate::pages::Page;
use crate::specimen::{self, Reading};

pub static PAGE: Page = Page::foundation("layout", "Layout", |_, cx| {
    cx.new(|cx| LayoutPage {
        reading: Reading::new(cx),
    })
    .into()
});

/// One step of a spacing ladder: the end of its token's name, and how to read
/// it from either axis.
type Step = (&'static str, fn(&SpacingScale) -> Pixels);

const SPACING: &[Step] = &[
    ("None", |scale| scale.none),
    ("XXS", |scale| scale.xxs),
    ("XS", |scale| scale.xs),
    ("SNudge", |scale| scale.s_nudge),
    ("S", |scale| scale.s),
    ("MNudge", |scale| scale.m_nudge),
    ("M", |scale| scale.m),
    ("L", |scale| scale.l),
    ("XL", |scale| scale.xl),
    ("XXL", |scale| scale.xxl),
    ("XXXL", |scale| scale.xxxl),
];

/// One kind of gap: its name, and how to read it at a size class.
type Gap = (&'static str, fn(SizeClass) -> Space);

/// The kinds of gap a page of the gallery is built with: the grid's, which
/// follow the size class, and the page's rhythm, which does not.
const GAPS: &[Gap] = &[
    ("Page margin", SizeClass::margin),
    ("Gutter", SizeClass::gutter),
    ("Card padding", |_| Space::M),
    ("Title to description", |_| rhythm::TITLE),
    ("Heading to content", |_| rhythm::HEADING),
    ("Within a section", |_| rhythm::GROUP),
    ("Between sections", |_| rhythm::SECTION),
    ("Between controls", |_| Space::S),
];

/// What a size class is called on this page.
fn class_label(class: SizeClass) -> &'static str {
    match class {
        SizeClass::Small => "small",
        SizeClass::Medium => "medium",
        SizeClass::Large => "large",
        SizeClass::XLarge => "x-large",
        SizeClass::XxLarge => "xx-large",
        SizeClass::XxxLarge => "xxx-large",
    }
}

/// The page region's grid at the width it has now.
fn lines(window: &Window, cx: &App) -> GridLines {
    GridLines::of_width(region_width(window, cx))
}

/// The element id of the bar that draws the length named `name`.
pub fn length_id(name: &str) -> SharedString {
    format!("length/{name}").into()
}

/// The element id of one column of the page's grid.
pub fn column_id(index: usize) -> SharedString {
    format!("grid-column/{index}").into()
}

/// A name over its value.
fn caption(name: impl Into<SharedString>, length: Pixels, cx: &App) -> Div {
    v_flex()
        .child(specimen::token_name(name, cx))
        .child(specimen::token_value(specimen::pixels(length), cx))
}

/// A named length beside a bar as long as it is. The bar is as tall as the
/// widest step of the ramp, so the bars of a ladder share an edge, and the
/// name takes two columns of the grid, three from large.
fn length_row(
    name: impl Into<SharedString>,
    length: Pixels,
    upright: bool,
    lines: &GridLines,
    cx: &App,
) -> Div {
    let theme = cx.fluent();
    let name = name.into();
    let across = theme.spacing.horizontal.xxxl;
    let bar = div()
        .id(length_id(&name))
        .test_support()
        .flex_none()
        .bg(theme.colors.brand_background);
    let bar = if upright {
        bar.w(across).h(length)
    } else {
        bar.w(length).h(across)
    };
    let caption_columns = Span::new(2)
        .at_least(SizeClass::Large, 3)
        .columns(lines.class());
    h_flex()
        .gap(lines.gutter())
        .child(
            div()
                .flex_none()
                .w(lines.span_width(caption_columns))
                .child(caption(name, length, cx)),
        )
        .child(h_flex().flex_none().min_w(across).h(across).child(bar))
}

struct LayoutPage {
    reading: Reading,
}

impl LayoutPage {
    /// The grid this page is on: its columns drawn where they are, and the
    /// switch that lays them over every page.
    fn render_grid(&self, window: &Window, cx: &Context<Self>) -> Div {
        let theme = cx.fluent();
        let lines = lines(window, cx);
        let summary = format!(
            "At {} wide, this page uses the {} grid with {} columns of {}, {} gutters \
             and {} margins.",
            specimen::pixels(region_width(window, cx)),
            class_label(lines.class()),
            lines.columns(),
            specimen::pixels(lines.column_width()),
            specimen::pixels(lines.gutter()),
            specimen::pixels(lines.leading_margin()),
        );
        let columns = (0..lines.columns() as usize).map(|index| {
            div()
                .id(column_id(index))
                .test_support()
                .h(layout::VISUAL_HEIGHT)
                .rounded(theme.radius.small)
                .bg(theme.colors.brand_background_2)
                // Keep column edges visible in high contrast.
                .border(theme.stroke.thin)
                .border_color(theme.colors.neutral_stroke_2)
        });
        stack(rhythm::GROUP)
            .child(div().max_w(lines.span_width(8)).child(Text::new(summary)))
            .child(Grid::new("layout/columns").items(Span::new(1), columns))
            .child(
                Switch::new("layout/grid-switch")
                    .label("Show the grid over every page")
                    .checked(is_grid_overlay_shown(cx))
                    .on_change(|shown: &bool, _, cx| {
                        show_grid_overlay(*shown, cx);
                        cx.refresh_windows();
                    }),
            )
    }

    /// Fluent's size classes, with the grid each gives a page: a table
    /// whose columns are the page's, two to a cell from large up.
    fn render_classes(&self, window: &Window, cx: &Context<Self>) -> Div {
        let here = lines(window, cx).class();
        let cell = Span::new(1).at_least(SizeClass::Large, 2);
        let row = |id: SharedString, cells: [SharedString; 5], strong: bool| {
            Grid::new(id).items(
                cell,
                cells.map(|cell| {
                    let text = Text::new(cell).truncate();
                    div().min_w_0().child(if strong {
                        text.with_role(TextRole::Body1Strong)
                    } else {
                        text
                    })
                }),
            )
        };
        let heading = row(
            "layout/classes/heading".into(),
            ["Size class", "From", "Columns", "Margin", "Gutter"].map(SharedString::from),
            true,
        );
        let rows = SizeClass::ALL.into_iter().map(|class| {
            row(
                format!("layout/classes/{}", class_label(class)).into(),
                [
                    class_label(class).into(),
                    specimen::pixels(class.min_width()).into(),
                    class.columns().to_string().into(),
                    specimen::pixels(class.margin().pixels()).into(),
                    specimen::pixels(class.gutter().pixels()).into(),
                ],
                // Use the heading weight to highlight the current size class.
                class == here,
            )
        });
        stack(Space::S).child(heading).children(rows)
    }

    /// The gaps a page is built with at this width, each at its own size.
    fn render_gaps(&self, window: &Window, cx: &Context<Self>) -> Div {
        let lines = lines(window, cx);
        let rows = GAPS
            .iter()
            .map(|(name, read)| length_row(*name, read(lines.class()).pixels(), false, &lines, cx));
        stack(Space::S).children(rows)
    }

    /// A bar as long as each step of one spacing ladder: wide for the
    /// horizontal ladder, tall for the vertical one.
    fn render_spacing(&self, horizontal: bool, window: &Window, cx: &Context<Self>) -> Div {
        let theme = cx.fluent();
        let lines = lines(window, cx);
        let (axis, scale) = if horizontal {
            ("Horizontal", &theme.spacing.horizontal)
        } else {
            ("Vertical", &theme.spacing.vertical)
        };
        let rows = SPACING.iter().map(|(step, read)| {
            length_row(
                format!("spacing{axis}{step}"),
                read(scale),
                !horizontal,
                &lines,
                cx,
            )
        });
        stack(Space::S).children(rows)
    }
}

impl Render for LayoutPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let grid = specimen::group("Grid").child(self.render_grid(window, cx));
        let classes = specimen::group("Size classes").child(self.render_classes(window, cx));
        let gaps = specimen::group("Spacing on a page").child(self.render_gaps(window, cx));
        let horizontal =
            specimen::group("Horizontal spacing").child(self.render_spacing(true, window, cx));
        let vertical =
            specimen::group("Vertical spacing").child(self.render_spacing(false, window, cx));

        let header = specimen::foundation_header(
            PAGE.label,
            "Resize the window to see how columns, gutters and margins adapt. Use the spacing \
             scale to group related controls.",
        );
        specimen::reading_page(
            &self.reading,
            header,
            [grid, classes, gaps, horizontal, vertical],
        )
    }
}
