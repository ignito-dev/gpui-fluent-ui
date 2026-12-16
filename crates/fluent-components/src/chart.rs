//! Charts: bar, line, area, pie and donut, candlestick, radar and Sankey from
//! upstream, alongside Fluent-native [`StackedBarChart`], [`Sparkline`],
//! [`GaugeChart`], and [`Legend`].
//!
//! Upstream's chart types ([`gpui_kit::component::chart`]) are restyled from
//! upstream, not rebuilt: the scales, shapes, axes, hover, tooltip and draw-in
//! are all upstream's. They take every colour, radius and duration from
//! upstream's theme, so what this module does is keep that theme a projection
//! of the Fluent one: [`crate::init`] writes it from the active
//! [`FluentTheme`], and again whenever that changes.
//!
//! What upstream has no notion of is here as well: Fluent's categorical
//! colours ([`series_color`], [`series_fill`], [`area_fill`]), directional
//! candlestick colours ([`bullish_color`], [`bearish_color`]), a [`Legend`],
//! and Fluent-native [`StackedBarChart`], [`Sparkline`] and [`GaugeChart`]
//! built directly on Fluent tokens and GPUI Kit's plotting shapes.
//!
//! This module is behind the `charts` feature, the one feature of this crate
//! that compiles GPUI Kit's styled layer.
//!
//! ```ignore
//! use gpui_fluent_ui::component::chart::{BarChart, Legend, series_color};
//!
//! // In `render`:
//! let color = series_color(0, cx);
//! div().h_64().child(
//!     BarChart::new(self.months.clone())
//!         .id("sales")
//!         .band(|month: &Month| month.name.clone())
//!         .value(|month: &Month| month.sales)
//!         .fill(move |_, _, _, _| color)
//!         .value_axis(true)
//!         .grid_dashed(false)
//!         .accessibility_label("Sales by month"),
//! )
//! ```

use std::f32::consts::PI;

use fluent_theme::{ActiveFluentTheme as _, FluentAppearance, FluentTheme};
use fluent_tokens::CubicBezier;
use gpui_kit::base::{
    Easing, LayoutDirection, LogicalStyledExt as _, PlotMotion, PlotTheme, Spring, StyledExt as _,
    TestSupportExt as _, Transition,
};
use gpui_kit::component::{Theme as UpstreamTheme, ThemeColor, ThemeMode};
use gpui_kit::{
    App, Axis, Background, Bounds, ElementId, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, PathBuilder, Pixels, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, StyleRefinement, Styled, Window, div, pattern_slash, point,
    prelude::FluentBuilder as _, px, relative, size,
};

use crate::text::{Text, TextRole};

pub use gpui_kit::component::chart::{
    AreaChart, BarChart, CandlestickChart, LineChart, PieChart, RadarChart, RadarLabel,
    SankeyChart, SankeyLabel,
};
/// Upstream's plotting substrate, for what a chart's builders take:
/// `plot::AxisLabelPlacement`, `plot::shape::BarAlignment`, the scales.
pub use gpui_kit::component::plot;

/// The element ids of chart parts, below a chart's or legend's own id.
pub mod part {
    /// One entry of a [`Legend`](super::Legend): `(ITEM, index)`.
    pub const ITEM: &str = "item";
    /// An entry's swatch in a [`Legend`](super::Legend): `(SWATCH, index)`.
    pub const SWATCH: &str = "swatch";
    /// The bar track of a [`StackedBarChart`](super::StackedBarChart).
    pub const TRACK: &str = "track";
    /// One proportional segment of a [`StackedBarChart`](super::StackedBarChart):
    /// `(SEGMENT, index)`.
    pub const SEGMENT: &str = "segment";
    /// The target/benchmark tick of a [`StackedBarChart`](super::StackedBarChart).
    pub const BENCHMARK: &str = "benchmark";
    /// The arc plot surface of a [`GaugeChart`](super::GaugeChart).
    pub const GAUGE_ARC: &str = "arc";
    /// The primary value readout of a [`GaugeChart`](super::GaugeChart).
    pub const GAUGE_VALUE: &str = "value";
}

/// How many colours [`series_color`] gives before it starts again, in the
/// light and dark themes.
pub const SERIES_COLORS: usize = 8;

/// How many colours [`series_color`] gives before it starts again in high
/// contrast, where the palette has three inks and no more.
pub const HIGH_CONTRAST_SERIES_COLORS: usize = 3;

/// The edge length of a [`Legend`] swatch (12px, three 4px base units).
pub const LEGEND_SWATCH_SIZE: Pixels = px(12.);

/// The default height of a [`StackedBarChart`]'s bar (12px, three 4px base
/// units, matching Fluent UI Charting's horizontal stacked bar).
pub const STACKED_BAR_HEIGHT: Pixels = px(12.);

/// The translucent tint opacity used by [`area_fill`] in Light and Dark modes.
const AREA_FILL_OPACITY: f32 = 0.3;

/// Half of `PI`, matching [`plot::shape::Arc`]'s 12 o'clock zero reference.
const HALF_PI: f32 = PI / 2.;

/// Inner-to-outer radius ratio of a [`GaugeChart`]'s semicircular arc.
const GAUGE_INNER_RATIO: f32 = 0.72;

/// Angular gap in radians between adjacent [`GaugeChart`] segments.
const GAUGE_SEGMENT_PAD: f32 = 0.03;

/// The colour of series `index`: Fluent's categorical colours, in an order
/// that keeps neighbours apart.
///
/// The first is the brand colour, so a chart of one series follows the brand.
/// The rest are the shared palette's hues at the shade Fluent draws a
/// coloured stroke in, which is one shade in the light theme and a lighter one
/// in the dark theme. Every colour meets at least WCAG 1.4.11 3:1 contrast
/// against `neutral_background_1` and `neutral_background_2` in both light and
/// dark themes. After [`SERIES_COLORS`] the colours repeat.
///
/// High contrast has no hues: every palette colour is the same highlight
/// there. Its three inks are used instead (the highlight, the text colour and
/// the link colour), so series repeat after [`HIGH_CONTRAST_SERIES_COLORS`].
/// Do not let colour alone tell series apart: name them in a [`Legend`] and in
/// the tooltip, and where a chart fills areas use [`series_fill`] or
/// [`area_fill`], which hatch the repeats.
pub fn series_color(index: usize, cx: &App) -> Hsla {
    series_color_of(index, cx.fluent())
}

fn series_color_of(index: usize, theme: &FluentTheme) -> Hsla {
    let c = &theme.colors;
    if theme.appearance == FluentAppearance::HighContrast {
        return [
            c.compound_brand_background,
            c.neutral_foreground_1,
            c.brand_foreground_link,
        ][index % HIGH_CONTRAST_SERIES_COLORS];
    }
    [
        c.compound_brand_background,
        c.palette_berry_border_active,
        c.palette_teal_border_active,
        c.palette_brass_border_active,
        c.palette_purple_border_active,
        c.palette_dark_orange_border_active,
        c.palette_green_border_active,
        c.palette_cornflower_border_active,
    ][index % SERIES_COLORS]
}

/// The colour of a rising (bullish) candle or positive directional mark.
///
/// Uses `palette_green_border_active` in light and dark themes (both above 5:1
/// contrast against `neutral_background_1`), and `compound_brand_background`
/// (`#1aebff`) in high contrast so bullish and bearish marks stay distinct.
pub fn bullish_color(cx: &App) -> Hsla {
    bullish_color_of(cx.fluent())
}

fn bullish_color_of(theme: &FluentTheme) -> Hsla {
    let c = &theme.colors;
    if theme.appearance == FluentAppearance::HighContrast {
        c.compound_brand_background
    } else {
        c.palette_green_border_active
    }
}

/// The colour of a falling (bearish) candle or negative directional mark.
///
/// Uses `palette_red_border_active` in light and dark themes (both above 4.9:1
/// contrast against `neutral_background_1`), and `brand_foreground_link`
/// (`#ffff00`) in high contrast so bullish and bearish marks stay distinct.
pub fn bearish_color(cx: &App) -> Hsla {
    bearish_color_of(cx.fluent())
}

fn bearish_color_of(theme: &FluentTheme) -> Hsla {
    let c = &theme.colors;
    if theme.appearance == FluentAppearance::HighContrast {
        c.brand_foreground_link
    } else {
        c.palette_red_border_active
    }
}

/// The fill of series `index`: [`series_color`], solid.
///
/// In high contrast, where the colours repeat after three, the second three
/// are hatched in the same inks, so six series can be told apart by a bar's
/// or a stacked segment's fill. Give it to `BarChart::fill`,
/// [`StackedBarSegment::new`] or a [`Legend`] item. A line or a pie slice
/// takes a plain colour and cannot be hatched; an area fill should use
/// [`area_fill`].
pub fn series_fill(index: usize, cx: &App) -> Background {
    let theme = cx.fluent();
    let color = series_color_of(index, theme);
    let hatched = theme.appearance == FluentAppearance::HighContrast
        && (index / HIGH_CONTRAST_SERIES_COLORS) % 2 == 1;
    if hatched {
        let stroke = f32::from(theme.stroke.thick);
        pattern_slash(color, stroke, stroke * 2.)
    } else {
        color.into()
    }
}

/// The translucent fill of series `index` under an area, radar or sparkline
/// curve.
///
/// In light and dark themes this is [`series_color`] at a soft translucent
/// tint so gridlines and overlapping series remain legible. In high contrast,
/// alpha-blending an ink over black produces muddy non-system colours, so this
/// returns a full-opacity diagonal hatch (`pattern_slash`) in the series' high
/// contrast ink instead (using a finer hatch for the first three series and a
/// bolder hatch for the next three).
pub fn area_fill(index: usize, cx: &App) -> Background {
    area_fill_of(series_color_of(index, cx.fluent()), index, cx.fluent())
}

fn area_fill_of(color: Hsla, index: usize, theme: &FluentTheme) -> Background {
    if theme.appearance == FluentAppearance::HighContrast {
        let repeated = (index / HIGH_CONTRAST_SERIES_COLORS) % 2 == 1;
        if repeated {
            let stroke = f32::from(theme.stroke.thick);
            let gap = f32::from(theme.spacing.horizontal.s);
            pattern_slash(color, stroke, gap)
        } else {
            let stroke = f32::from(theme.stroke.thin);
            let gap = f32::from(theme.spacing.horizontal.s_nudge);
            pattern_slash(color, stroke, gap)
        }
    } else {
        color.opacity(AREA_FILL_OPACITY).into()
    }
}

/// A Fluent curve token as a Base easing.
fn easing(curve: CubicBezier) -> Easing {
    Easing::CubicBezier {
        x1: curve.x1,
        y1: curve.y1,
        x2: curve.x2,
        y2: curve.y2,
    }
}

/// Upstream's colours, as far as a chart reads them, from the Fluent theme.
///
/// A chart reads thirteen of upstream's colours; the rest stay unset, because
/// nothing this crate publishes draws with them.
fn upstream_colors(theme: &FluentTheme) -> ThemeColor {
    let c = &theme.colors;
    let mut colors = ThemeColor::default();
    // The surface a chart sits on: the ring around a hovered point is drawn
    // in it.
    colors.background = c.neutral_background_1;
    // Value labels on bars and slices, and the hover band.
    colors.foreground = c.neutral_foreground_1;
    // Axis labels, a tooltip's row names and reference lines.
    colors.muted_foreground = c.neutral_foreground_2;
    // The axis line and a pie label's leader.
    colors.border = c.neutral_stroke_1;
    colors.chart_grid = c.neutral_stroke_2;
    // The tooltip's surface: Fluent's tooltip.
    colors.popover = c.neutral_background_1;
    colors.popover_foreground = c.neutral_foreground_1;
    // Upstream draws a chart given no colour in `chart_2`, so that one is the
    // first of the series colours and `chart_1` the second.
    colors.chart_1 = series_color_of(1, theme);
    colors.chart_2 = series_color_of(0, theme);
    colors.chart_3 = series_color_of(2, theme);
    colors.chart_4 = series_color_of(3, theme);
    colors.chart_5 = series_color_of(4, theme);
    // A candlestick's rise and fall.
    colors.chart_bullish = bullish_color_of(theme);
    colors.chart_bearish = bearish_color_of(theme);
    colors
}

/// Projects the active Fluent theme onto upstream's, which is the one the
/// charts draw from, and the plot motion onto Base's.
///
/// [`crate::init`] calls this and then calls it again on every change of the
/// Fluent theme, whichever way the change was made, so an application has no
/// reason to call it.
///
/// Upstream's own `Theme::change` and `Theme::update` are not for an
/// application that uses this crate: they replace Base's theme with
/// upstream's projection, which undoes [`FluentTheme::sync_base`].
pub(crate) fn sync_theme(cx: &mut App) {
    let theme = cx.fluent();
    let mut upstream = UpstreamTheme::from(&upstream_colors(theme));
    upstream.mode = if theme.is_dark() {
        ThemeMode::Dark
    } else {
        ThemeMode::Light
    };
    upstream.font_family = theme.font_family.clone();
    upstream.mono_font_family = theme.mono_family.clone();
    // The tooltip's corner; a swatch in it is half this.
    upstream.radius = theme.radius.medium;
    upstream.radius_lg = theme.radius.large;
    upstream.motion.duration_fast = theme.duration.fast;
    upstream.motion.duration_normal = theme.duration.normal;
    upstream.motion.duration_slow = theme.duration.slow;
    upstream.motion.easing_enter = easing(theme.curve.decelerate_mid);
    upstream.motion.easing_exit = easing(theme.curve.accelerate_mid);
    upstream.motion.easing_move = easing(theme.curve.easy_ease);
    // A hovered pie slice lifts on this spring.
    upstream.motion.spring_control = Spring::new(theme.duration.normal);

    // The hover fades in and out and the crosshair follows the pointer on
    // Fluent's fast tier; the data draws in over its longest duration.
    let motion = PlotMotion::default()
        .with_pointer(Spring::new(theme.duration.fast))
        .with_enter(Transition::new(theme.duration.fast).easing(easing(theme.curve.decelerate_mid)))
        .with_exit(Transition::new(theme.duration.fast).easing(easing(theme.curve.accelerate_mid)))
        .with_appear(
            Transition::new(theme.duration.ultra_slow).easing(easing(theme.curve.decelerate_max)),
        );

    cx.set_global(upstream);
    gpui_kit::base::Theme::global_mut(cx).plot = PlotTheme::new().with_motion(motion);
}

/// Installs upstream's theme as a projection of the Fluent one and keeps it
/// one.
pub(crate) fn init(cx: &mut App) {
    sync_theme(cx);
    cx.observe_global::<FluentTheme>(sync_theme).detach();
}

/// The shape of a [`LegendItem`]'s swatch.
///
/// Matches the mark the chart draws: a square for bars, areas and slices, a
/// horizontal stroke for line charts, and a circle for point marks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum LegendShape {
    /// A rounded square swatch ([`LEGEND_SWATCH_SIZE`] square, `radius.small`).
    #[default]
    Square,
    /// A horizontal line segment ([`LEGEND_SWATCH_SIZE`] wide by
    /// `stroke.thick` tall, with circular caps).
    Line,
    /// A circular dot ([`LEGEND_SWATCH_SIZE`] diameter, `radius.circular`).
    Circle,
}

/// One entry of a [`Legend`].
#[derive(Clone, Debug)]
#[must_use]
pub struct LegendItem {
    label: SharedString,
    fill: Background,
    value: Option<SharedString>,
    shape: LegendShape,
    accessibility_label: Option<SharedString>,
}

impl LegendItem {
    /// An entry named `label` whose swatch is `fill`: a series colour, or a
    /// [`series_fill`].
    pub fn new(label: impl Into<SharedString>, fill: impl Into<Background>) -> Self {
        Self {
            label: label.into(),
            fill: fill.into(),
            value: None,
            shape: LegendShape::Square,
            accessibility_label: None,
        }
    }

    /// Text after the name, such as the series' total.
    pub fn value(mut self, value: impl Into<SharedString>) -> Self {
        self.value = Some(value.into());
        self
    }

    /// Sets the swatch's shape to match the chart's mark.
    pub fn shape(mut self, shape: LegendShape) -> Self {
        self.shape = shape;
        self
    }

    /// Overrides the name assistive technology reads for this entry (defaults
    /// to `label`, or `"{label}, {value}"` when a value is set).
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// The entry's name.
    pub fn label(&self) -> &SharedString {
        &self.label
    }

    /// The entry's swatch shape.
    pub fn swatch_shape(&self) -> LegendShape {
        self.shape
    }
}

/// The key to a chart's colours: a swatch and a name for each series.
///
/// Upstream's charts have no legend. This one is static: it names the series,
/// and does not hide or highlight one.
#[derive(IntoElement)]
#[must_use]
pub struct Legend {
    id: ElementId,
    items: Vec<LegendItem>,
    axis: Axis,
    label: SharedString,
    style: StyleRefinement,
}

impl Legend {
    /// A legend with no entries, laid out in a row, named "Legend".
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            items: Vec::new(),
            axis: Axis::Horizontal,
            label: "Legend".into(),
            style: StyleRefinement::default(),
        }
    }

    /// Adds an entry: `LegendItem::new(label, fill)`, with a value if it has
    /// one.
    pub fn item(mut self, item: LegendItem) -> Self {
        self.items.push(item);
        self
    }

    /// Adds entries.
    pub fn items(mut self, items: impl IntoIterator<Item = LegendItem>) -> Self {
        self.items.extend(items);
        self
    }

    /// Sets which way the entries run: `Axis::Horizontal` (the default) in
    /// a row that wraps, or `Axis::Vertical` stacked in a column.
    pub fn axis(mut self, axis: Axis) -> Self {
        self.axis = axis;
        self
    }

    /// Stacks the entries in a column: `axis(Axis::Vertical)`.
    pub fn vertical(self) -> Self {
        self.axis(Axis::Vertical)
    }

    /// The name assistive technology reads for the legend: "Legend" unless
    /// given.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self
    }

    /// How many entries the legend has.
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Whether the legend has no entry.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Whether the entries are stacked in a column.
    pub fn is_vertical(&self) -> bool {
        self.axis == Axis::Vertical
    }
}

impl Styled for Legend {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Legend {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let rtl = LayoutDirection::global(cx).is_rtl();
        let theme = cx.fluent();
        let spacing = theme.spacing.horizontal;
        let radius_small = theme.radius.small;
        let radius_circular = theme.radius.circular;
        let line_thickness = theme.stroke.thick;
        let count = self.items.len();
        div()
            .id(self.id)
            .test_support()
            .role(Role::List)
            .aria_label(self.label)
            // The platforms read the set's size from the list, never from an
            // entry.
            .aria_size_of_set(count)
            .flex()
            .map(|this| {
                if self.axis == Axis::Vertical {
                    this.flex_col()
                        .gap(spacing.xs)
                        .when(rtl, |this| this.items_end())
                } else {
                    this.flex_row_dir(cx)
                        .flex_wrap()
                        .gap_x(spacing.l)
                        .gap_y(spacing.xs)
                }
            })
            .children(self.items.into_iter().enumerate().map(|(ix, item)| {
                let name: SharedString =
                    item.accessibility_label
                        .unwrap_or_else(|| match &item.value {
                            Some(value) => format!("{}, {}", item.label, value).into(),
                            None => item.label.clone(),
                        });
                let swatch = div()
                    .id((part::SWATCH, ix))
                    .test_support()
                    .flex_none()
                    .bg(item.fill)
                    .map(|el| match item.shape {
                        LegendShape::Square => el.size(LEGEND_SWATCH_SIZE).rounded(radius_small),
                        LegendShape::Line => el
                            .w(LEGEND_SWATCH_SIZE)
                            .h(line_thickness)
                            .rounded(radius_circular),
                        LegendShape::Circle => el.size(LEGEND_SWATCH_SIZE).rounded(radius_circular),
                    });
                div()
                    .id((part::ITEM, ix))
                    .test_support()
                    .role(Role::ListItem)
                    .aria_label(name)
                    // AccessKit counts places from 0, unlike ARIA, and the
                    // platforms add one.
                    .aria_position_in_set(ix)
                    .aria_size_of_set(count)
                    .flex_row_dir(cx)
                    .items_center()
                    .gap(spacing.s_nudge)
                    .child(swatch)
                    .child(
                        Text::new(item.label)
                            .presentational(true)
                            .with_role(TextRole::Caption1),
                    )
                    .children(item.value.map(|value| {
                        Text::new(value)
                            .presentational(true)
                            .with_role(TextRole::Caption1)
                            .secondary()
                    }))
            }))
            .refine_style(&self.style)
    }
}

/// Formats a numeric chart value cleanly without trailing `.0`.
fn format_metric(value: f64) -> String {
    if !value.is_finite() {
        return "0".to_string();
    }
    if (value - value.round()).abs() < 1e-6 {
        format!("{}", value.round() as i64)
    } else {
        format!("{value:.1}")
    }
}

/// One proportional segment of a [`StackedBarChart`].
#[derive(Clone, Debug)]
#[must_use]
pub struct StackedBarSegment {
    label: SharedString,
    value: f64,
    fill: Background,
    value_label: Option<SharedString>,
}

impl StackedBarSegment {
    /// A segment named `label` with numeric magnitude `value` and swatch/bar
    /// fill `fill` (typically [`series_fill`], so high contrast hatches
    /// repeats automatically).
    pub fn new(label: impl Into<SharedString>, value: f64, fill: impl Into<Background>) -> Self {
        Self {
            label: label.into(),
            value: if value.is_finite() { value.max(0.) } else { 0. },
            fill: fill.into(),
            value_label: None,
        }
    }

    /// Overrides the formatted value shown in the legend and read by assistive
    /// technology (for example `"64 GB"` instead of `"64"`).
    pub fn value_label(mut self, label: impl Into<SharedString>) -> Self {
        self.value_label = Some(label.into());
        self
    }

    /// The segment's name.
    pub fn label(&self) -> &SharedString {
        &self.label
    }

    /// The segment's non-negative numeric value.
    pub fn value(&self) -> f64 {
        self.value
    }

    fn formatted_value(&self) -> SharedString {
        self.value_label
            .clone()
            .unwrap_or_else(|| format_metric(self.value).into())
    }
}

/// A Fluent-native horizontal stacked bar chart showing proportional parts of
/// a whole, with an optional capacity total, benchmark tick and [`Legend`].
///
/// Unlike upstream canvas charts, every segment is exposed to assistive
/// technology as a `Role::ListItem` with its name, formatted value and share,
/// and supports [`series_fill`] hatching directly in high contrast.
#[derive(IntoElement)]
#[must_use]
pub struct StackedBarChart {
    id: ElementId,
    segments: Vec<StackedBarSegment>,
    total: Option<f64>,
    benchmark: Option<f64>,
    bar_height: Pixels,
    title: Option<SharedString>,
    summary: Option<SharedString>,
    show_legend: bool,
    label: SharedString,
    style: StyleRefinement,
}

impl StackedBarChart {
    /// An empty stacked bar chart with default height [`STACKED_BAR_HEIGHT`]
    /// and a legend shown below it.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            segments: Vec::new(),
            total: None,
            benchmark: None,
            bar_height: STACKED_BAR_HEIGHT,
            title: None,
            summary: None,
            show_legend: true,
            label: "Stacked bar chart".into(),
            style: StyleRefinement::default(),
        }
    }

    /// Appends one segment.
    pub fn segment(mut self, segment: StackedBarSegment) -> Self {
        self.segments.push(segment);
        self
    }

    /// Appends segments from an iterator.
    pub fn segments(mut self, segments: impl IntoIterator<Item = StackedBarSegment>) -> Self {
        self.segments.extend(segments);
        self
    }

    /// Sets the full capacity represented by 100% of the track. When larger
    /// than the sum of segment values, the remainder stays visible as unfilled
    /// track.
    pub fn total(mut self, total: f64) -> Self {
        self.total = Some(total);
        self
    }

    /// Draws a crisp vertical target/benchmark tick across the bar at `value`
    /// along `0..=total`.
    pub fn benchmark(mut self, value: f64) -> Self {
        self.benchmark = Some(value);
        self
    }

    /// Overrides the bar height (defaults to [`STACKED_BAR_HEIGHT`]).
    pub fn bar_height(mut self, height: impl Into<Pixels>) -> Self {
        self.bar_height = height.into();
        self
    }

    /// Sets a heading drawn flush-left above the bar.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Sets a secondary summary drawn flush-right above the bar (for example
    /// `"92 / 128 GB"`).
    pub fn summary(mut self, summary: impl Into<SharedString>) -> Self {
        self.summary = Some(summary.into());
        self
    }

    /// Shows or hides the companion [`Legend`] below the bar (on by default).
    pub fn show_legend(mut self, show: bool) -> Self {
        self.show_legend = show;
        self
    }

    /// Names the chart for assistive technology.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self
    }

    /// How many segments the chart holds.
    pub fn len(&self) -> usize {
        self.segments.len()
    }

    /// Whether the chart has no segments.
    pub fn is_empty(&self) -> bool {
        self.segments.is_empty()
    }
}

impl Styled for StackedBarChart {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for StackedBarChart {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.fluent();
        let c = &theme.colors;
        let is_hc = theme.appearance == FluentAppearance::HighContrast;
        let spacing_v = theme.spacing.vertical;
        let radius = theme.radius.small;
        let stroke_thin = theme.stroke.thin;
        let stroke_thick = theme.stroke.thick;
        let separator = c.neutral_background_1;
        let track_bg = if is_hc {
            c.neutral_background_1
        } else {
            c.neutral_background_6
        };
        let track_border = c.neutral_stroke_1;
        let benchmark_color = c.neutral_foreground_1;

        let used: f64 = self.segments.iter().map(|seg| seg.value).sum();
        let denominator = self
            .total
            .filter(|t| t.is_finite() && *t > used)
            .unwrap_or(used);
        let count = self.segments.len();
        let has_legend = self.show_legend && count > 0;
        let segment_share = |value: f64| -> (f32, u32) {
            let fraction = if denominator > 0. {
                (value / denominator).clamp(0., 1.) as f32
            } else {
                0.
            };
            (fraction, (fraction * 100.).round() as u32)
        };

        let legend_items: Vec<LegendItem> = if has_legend {
            self.segments
                .iter()
                .map(|seg| {
                    let (_, pct) = segment_share(seg.value);
                    let formatted = seg.formatted_value();
                    let aria: SharedString =
                        format!("{}, {} ({pct}%)", seg.label, formatted).into();
                    LegendItem::new(seg.label.clone(), seg.fill)
                        .value(formatted)
                        .accessibility_label(aria)
                })
                .collect()
        } else {
            Vec::new()
        };

        let benchmark_fraction = self
            .benchmark
            .filter(|v| v.is_finite() && denominator > 0.)
            .map(|v| (v / denominator).clamp(0., 1.) as f32);

        let bar_height = self.bar_height;
        let wrapper_height = if benchmark_fraction.is_some() {
            bar_height + stroke_thick * 2.
        } else {
            bar_height
        };

        // When the legend is shown, it carries the single accessible Role::List
        // for the chart's parts so each part is announced once; the bar track
        // stays visual only. When the legend is hidden (or there are no parts),
        // the track carries the list instead.
        let chart_label = self.label;
        let track = div()
            .id(part::TRACK)
            .test_support()
            .when(!has_legend, |this| {
                this.role(Role::List)
                    .aria_label(chart_label.clone())
                    .aria_size_of_set(count)
            })
            .flex()
            .flex_row()
            .w_full()
            .h(bar_height)
            .rounded(radius)
            .overflow_hidden()
            .bg(track_bg)
            .when(is_hc, |this| {
                this.border(stroke_thin).border_color(track_border)
            })
            .children(self.segments.into_iter().enumerate().map(|(ix, seg)| {
                let (fraction, pct) = segment_share(seg.value);
                let aria: SharedString =
                    format!("{}, {} ({pct}%)", seg.label, seg.formatted_value()).into();
                div()
                    .id((part::SEGMENT, ix))
                    .test_support()
                    .when(!has_legend, |this| {
                        this.role(Role::ListItem)
                            .aria_label(aria)
                            .aria_position_in_set(ix)
                            .aria_size_of_set(count)
                    })
                    .h_full()
                    .w(relative(fraction))
                    .bg(seg.fill)
                    .when(ix > 0 && fraction > 0., |this| {
                        this.border_l(stroke_thick).border_color(separator)
                    })
            }));

        let has_header = self.title.is_some() || self.summary.is_some();

        div()
            .id(self.id.clone())
            .test_support()
            .flex()
            .flex_col()
            .w_full()
            .gap(spacing_v.s)
            .when(has_header, |this| {
                this.child(
                    div()
                        .flex_row_dir(cx)
                        .items_baseline()
                        .justify_between()
                        .gap(theme.spacing.horizontal.m)
                        .children(self.title.map(|title| {
                            Text::new(title)
                                .with_id("title")
                                .with_role(TextRole::Body1Strong)
                        }))
                        .children(self.summary.map(|summary| {
                            Text::new(summary)
                                .with_id("summary")
                                .with_role(TextRole::Caption1)
                                .secondary()
                        })),
                )
            })
            .child(
                div()
                    .relative()
                    .w_full()
                    .h(wrapper_height)
                    .flex()
                    .items_center()
                    .child(track)
                    .when_some(benchmark_fraction, |this, fraction| {
                        this.child(
                            div()
                                .id(part::BENCHMARK)
                                .test_support()
                                .absolute()
                                .top_0()
                                .bottom_0()
                                .left(relative(fraction))
                                .w(stroke_thick)
                                .rounded(theme.radius.circular)
                                .bg(benchmark_color),
                        )
                    }),
            )
            .when(has_legend, |this| {
                this.child(
                    Legend::new((self.id, "legend"))
                        .accessibility_label(chart_label)
                        .items(legend_items),
                )
            })
            .refine_style(&self.style)
    }
}

/// A compact inline trend line for KPI cards, summary rows and table cells.
///
/// Built directly on GPUI Kit's plotting shapes ([`plot::shape::Line`] and
/// [`plot::shape::Area`]) with Fluent's stroke thickness, series colours and
/// high contrast hatching when [`Sparkline::area`] is enabled.
#[derive(IntoElement)]
#[must_use]
pub struct Sparkline {
    id: ElementId,
    values: Vec<f64>,
    color: Option<Hsla>,
    fill: Option<Background>,
    show_area: bool,
    curve: plot::Curve,
    end_dot: bool,
    accessibility_label: Option<SharedString>,
    style: StyleRefinement,
}

impl Sparkline {
    /// A sparkline plotting `values` left to right.
    pub fn new(id: impl Into<ElementId>, values: impl IntoIterator<Item = f64>) -> Self {
        Self {
            id: id.into(),
            values: values.into_iter().filter(|v| v.is_finite()).collect(),
            color: None,
            fill: None,
            show_area: false,
            curve: plot::Curve::Natural,
            end_dot: true,
            accessibility_label: None,
            style: StyleRefinement::default(),
        }
    }

    /// Sets the stroke colour (defaults to [`series_color`]`(0, cx)`).
    pub fn color(mut self, color: impl Into<Hsla>) -> Self {
        self.color = Some(color.into());
        self
    }

    /// Fills the area under the line using [`area_fill`] (a soft tint in light
    /// and dark themes, and a crisp high contrast hatch in high contrast).
    pub fn area(mut self, show: bool) -> Self {
        self.show_area = show;
        self
    }

    /// Sets a custom area fill under the line and enables area painting.
    pub fn fill(mut self, fill: impl Into<Background>) -> Self {
        self.fill = Some(fill.into());
        self.show_area = true;
        self
    }

    /// Sets how points connect (`Natural`, `Linear` or `StepAfter`).
    pub fn curve(mut self, curve: plot::Curve) -> Self {
        self.curve = curve;
        self
    }

    /// Connects points with straight segments (`Curve::Linear`).
    pub fn linear(self) -> Self {
        self.curve(plot::Curve::Linear)
    }

    /// Draws or hides the emphasis dot on the final datum (on by default).
    pub fn end_dot(mut self, show: bool) -> Self {
        self.end_dot = show;
        self
    }

    /// Names the sparkline for assistive technology as a `Role::Image`.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }
}

impl Styled for Sparkline {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

struct SparklinePlot {
    values: Vec<f64>,
    stroke: Hsla,
    fill: Option<Background>,
    stroke_width: Pixels,
    dot_size: Pixels,
    dot_halo: Hsla,
    curve: plot::Curve,
    end_dot: bool,
}

impl plot::Plot for SparklinePlot {
    fn paint(&mut self, bounds: Bounds<Pixels>, window: &mut Window, _: &mut App) {
        if self.values.len() < 2 {
            return;
        }
        let width = f32::from(bounds.size.width);
        let height = f32::from(bounds.size.height);
        let pad = f32::from(self.dot_size) * 0.75;
        if width <= pad * 2. || height <= pad * 2. {
            return;
        }

        let mut min_v = f64::INFINITY;
        let mut max_v = f64::NEG_INFINITY;
        for &v in &self.values {
            min_v = min_v.min(v);
            max_v = max_v.max(v);
        }
        if (max_v - min_v).abs() < f64::EPSILON {
            min_v -= 1.;
            max_v += 1.;
        }

        let count = self.values.len();
        let x_scale = plot::scale::ScaleLinear::new([0., (count - 1) as f64], [pad, width - pad]);
        let y_scale = plot::scale::ScaleLinear::new([min_v, max_v], [height - pad, pad]);
        let points: Vec<(f32, f32)> = self
            .values
            .iter()
            .enumerate()
            .filter_map(|(ix, &v)| {
                let x = plot::scale::Scale::tick(&x_scale, &(ix as f64))?;
                let y = plot::scale::Scale::tick(&y_scale, &v)?;
                Some((x, y))
            })
            .collect();
        if points.len() < 2 {
            return;
        }

        if let Some(fill) = self.fill {
            plot::shape::Area::new()
                .data(points.clone())
                .x(|p: &(f32, f32)| Some(p.0))
                .y0(height - pad)
                .y1(|p: &(f32, f32)| Some(p.1))
                .fill(fill)
                .stroke(gpui_kit::transparent_black())
                .curve(self.curve)
                .paint(&bounds, window);
        }

        plot::shape::Line::new()
            .data(points.clone())
            .x(|p: &(f32, f32)| Some(p.0))
            .y(|p: &(f32, f32)| Some(p.1))
            .stroke(self.stroke)
            .stroke_width(self.stroke_width)
            .curve(self.curve)
            .paint(&bounds, window);

        if self.end_dot
            && let Some(&(lx, ly)) = points.last()
        {
            let center = point(bounds.origin.x + px(lx), bounds.origin.y + px(ly));
            let radius = self.dot_size * 0.5;
            let halo_radius = radius + px(1.5);
            let draw_circle = |r: Pixels, color: Hsla, window: &mut Window| {
                let mut builder = PathBuilder::fill();
                builder.move_to(point(center.x + r, center.y));
                builder.arc_to(
                    point(r, r),
                    px(0.),
                    false,
                    true,
                    point(center.x - r, center.y),
                );
                builder.arc_to(
                    point(r, r),
                    px(0.),
                    false,
                    true,
                    point(center.x + r, center.y),
                );
                if let Ok(path) = builder.build() {
                    window.paint_path(path, color);
                }
            };
            draw_circle(halo_radius, self.dot_halo, window);
            draw_circle(radius, self.stroke, window);
        }
    }
}

impl IntoElement for SparklinePlot {
    type Element = plot::PlotElement<Self>;

    fn into_element(self) -> Self::Element {
        plot::PlotElement::new(self)
    }
}

impl RenderOnce for Sparkline {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.fluent();
        let stroke = self.color.unwrap_or_else(|| series_color_of(0, theme));
        let fill = if self.show_area {
            Some(self.fill.unwrap_or_else(|| area_fill_of(stroke, 0, theme)))
        } else {
            None
        };
        let plot = SparklinePlot {
            values: self.values,
            stroke,
            fill,
            stroke_width: theme.stroke.thick,
            dot_size: theme.spacing.horizontal.s_nudge,
            dot_halo: theme.colors.neutral_background_1,
            curve: self.curve,
            end_dot: self.end_dot,
        };
        div()
            .id(self.id)
            .test_support()
            .size_full()
            .when_some(self.accessibility_label, |this, label| {
                this.role(Role::Image).aria_label(label)
            })
            .child(plot)
            .refine_style(&self.style)
    }
}

/// One coloured zone band of a segmented [`GaugeChart`].
#[derive(Clone, Debug)]
#[must_use]
pub struct GaugeSegment {
    label: SharedString,
    size: f64,
    color: Hsla,
}

impl GaugeSegment {
    /// A zone band named `label`, spanning `size` units in `color`.
    pub fn new(label: impl Into<SharedString>, size: f64, color: impl Into<Hsla>) -> Self {
        Self {
            label: label.into(),
            size: if size.is_finite() { size.max(0.) } else { 0. },
            color: color.into(),
        }
    }

    /// The zone's name.
    pub fn label(&self) -> &SharedString {
        &self.label
    }

    /// The zone's span in value units.
    pub fn size(&self) -> f64 {
        self.size
    }
}

/// The index of the zone containing `position`, where the zones partition
/// `0..=total` in order, each spanning its own size.
///
/// A position exactly on the boundary between two zones belongs to the zone
/// that starts there, and the top of the scale belongs to the last zone. A
/// zone with no size contains nothing, and a gauge with no zone has nothing
/// to contain a position.
fn segment_at(segments: &[GaugeSegment], position: f64) -> Option<usize> {
    if !position.is_finite() || position < 0. {
        return None;
    }
    let mut start = 0.;
    let mut last = None;
    for (ix, segment) in segments.iter().enumerate() {
        let size = segment.size();
        if size <= 0. {
            continue;
        }
        let end = start + size;
        if position < end {
            return Some(ix);
        }
        start = end;
        last = Some(ix);
    }
    if position == start { last } else { None }
}

/// A Fluent-native semicircular 180° gauge chart for KPI targets and ranges.
///
/// Supports two modes matching Fluent UI Charting's `GaugeChart`:
/// - **Single-value** (no segments added): fills the arc from `min` to `value`
///   over a subtle theme track (an airy high contrast hatch when high contrast
///   is active).
/// - **Segmented** (one or more [`GaugeSegment`]s added): renders distinct
///   coloured range zones with a high-contrast radial needle marking `value`,
///   and a compact legend naming each zone beneath the arc.
#[derive(IntoElement)]
#[must_use]
pub struct GaugeChart {
    id: ElementId,
    value: f64,
    min: f64,
    max: f64,
    color: Option<Hsla>,
    segments: Vec<GaugeSegment>,
    value_label: Option<SharedString>,
    sublabel: Option<SharedString>,
    min_label: Option<SharedString>,
    max_label: Option<SharedString>,
    show_legend: bool,
    accessibility_label: Option<SharedString>,
    style: StyleRefinement,
}

impl GaugeChart {
    /// A gauge showing `value` on `0..=100`.
    pub fn new(id: impl Into<ElementId>, value: f64) -> Self {
        Self {
            id: id.into(),
            value: if value.is_finite() { value } else { 0. },
            min: 0.,
            max: 100.,
            color: None,
            segments: Vec::new(),
            value_label: None,
            sublabel: None,
            min_label: None,
            max_label: None,
            show_legend: true,
            accessibility_label: None,
            style: StyleRefinement::default(),
        }
    }

    /// Sets the numeric range `min..=max` (defaults to `0..=100`).
    pub fn range(mut self, min: f64, max: f64) -> Self {
        if min.is_finite() && max.is_finite() && max > min {
            self.min = min;
            self.max = max;
        }
        self
    }

    /// Sets the filled arc colour in single-value mode (defaults to
    /// [`series_color`]`(0, cx)`).
    pub fn color(mut self, color: impl Into<Hsla>) -> Self {
        self.color = Some(color.into());
        self
    }

    /// Appends one zone band, switching the gauge to segmented mode with a
    /// radial indicator needle.
    pub fn segment(mut self, segment: GaugeSegment) -> Self {
        self.segments.push(segment);
        self
    }

    /// Appends zone bands from an iterator.
    pub fn segments(mut self, segments: impl IntoIterator<Item = GaugeSegment>) -> Self {
        self.segments.extend(segments);
        self
    }

    /// Overrides the centered primary value readout (defaults to the formatted
    /// numeric value).
    pub fn value_label(mut self, label: impl Into<SharedString>) -> Self {
        self.value_label = Some(label.into());
        self
    }

    /// Sets a secondary caption below the primary readout.
    pub fn sublabel(mut self, sublabel: impl Into<SharedString>) -> Self {
        self.sublabel = Some(sublabel.into());
        self
    }

    /// Shows `min` and `max` captions below the left and right ends of the
    /// semicircular arc.
    pub fn range_labels(
        mut self,
        min_label: impl Into<SharedString>,
        max_label: impl Into<SharedString>,
    ) -> Self {
        self.min_label = Some(min_label.into());
        self.max_label = Some(max_label.into());
        self
    }

    /// Shows or hides the zone [`Legend`] below a segmented gauge (on by
    /// default). Has no effect in single-value mode.
    pub fn show_legend(mut self, show: bool) -> Self {
        self.show_legend = show;
        self
    }

    /// Names the gauge for assistive technology (`Role::ProgressIndicator`).
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// The clamped progress fraction in `0.0..=1.0`.
    pub fn fraction(&self) -> f32 {
        let span = self.max - self.min;
        if span <= 0. || !self.value.is_finite() {
            return 0.;
        }
        ((self.value - self.min) / span).clamp(0., 1.) as f32
    }

    /// The index of the zone the needle sits in, in segmented mode.
    ///
    /// The needle is read on the zones' own scale, so the fraction of the
    /// range becomes a position among the zones even when the zones' total
    /// size differs from the range's span.
    pub fn segment_index(&self) -> Option<usize> {
        let total: f64 = self.segments.iter().map(GaugeSegment::size).sum();
        let span = self.max - self.min;
        let position = if span <= 0. || !self.value.is_finite() {
            0.
        } else {
            ((self.value.clamp(self.min, self.max) - self.min) * total) / span
        };
        segment_at(&self.segments, position)
    }

    /// The label of the zone the needle sits in, in segmented mode.
    pub fn segment_label(&self) -> Option<&SharedString> {
        self.segment_index().map(|ix| &self.segments[ix].label)
    }
}

impl Styled for GaugeChart {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

struct GaugeArcPlot {
    fraction: f32,
    fill_color: Hsla,
    track_fill: Background,
    needle_color: Hsla,
    needle_halo: Hsla,
    needle_width: Pixels,
    segments: Vec<(f32, Hsla)>,
}

impl plot::Plot for GaugeArcPlot {
    fn paint(&mut self, bounds: Bounds<Pixels>, window: &mut Window, _: &mut App) {
        let width = f32::from(bounds.size.width);
        let height = f32::from(bounds.size.height);
        let pad = f32::from(self.needle_width) * 2.;
        let outer_radius = (width * 0.5 - pad).min(height - pad * 2.).max(0.);
        if outer_radius < 4. {
            return;
        }
        let inner_radius = outer_radius * GAUGE_INNER_RATIO;
        let center_x = f32::from(bounds.origin.x) + width * 0.5;
        let center_y = f32::from(bounds.origin.y) + height - pad;

        // `plot::shape::Arc` centers the circle in the bounds it receives.
        let arc_bounds = Bounds::new(
            point(px(center_x - outer_radius), px(center_y - outer_radius)),
            size(px(outer_radius * 2.), px(outer_radius * 2.)),
        );
        let arc = plot::shape::Arc::new()
            .inner_radius(inner_radius)
            .outer_radius(outer_radius);

        if self.segments.is_empty() {
            let split = -HALF_PI + self.fraction * PI;
            if self.fraction < 1. {
                let mut rest = plot::shape::ArcData::new(&(), 0, 1., split, HALF_PI);
                if self.fraction > 0. {
                    rest.pad_angle = GAUGE_SEGMENT_PAD * 0.5;
                }
                arc.paint(&rest, self.track_fill, &arc_bounds, window);
            }
            if self.fraction > 0. {
                let mut active = plot::shape::ArcData::new(&(), 1, 1., -HALF_PI, split);
                if self.fraction < 1. {
                    active.pad_angle = GAUGE_SEGMENT_PAD * 0.5;
                }
                arc.paint(&active, self.fill_color, &arc_bounds, window);
            }
        } else {
            let total: f32 = self.segments.iter().map(|(s, _)| *s).sum();
            if total > 0. {
                let mut cursor = -HALF_PI;
                for (ix, &(span, color)) in self.segments.iter().enumerate() {
                    if span <= 0. {
                        continue;
                    }
                    let next = cursor + (span / total) * PI;
                    let mut datum = plot::shape::ArcData::new(&(), ix, span, cursor, next);
                    datum.pad_angle = GAUGE_SEGMENT_PAD;
                    arc.paint(&datum, color, &arc_bounds, window);
                    cursor = next;
                }
            }
        }

        // Draw a crisp radial pointer notch at `fraction` with a canvas halo
        // so it stays legible over any segment hue in Light, Dark and HC.
        let theta = -PI + self.fraction * PI;
        let cos = theta.cos();
        let sin = theta.sin();
        let inner_tick = (inner_radius - pad * 0.6).max(0.);
        let outer_tick = outer_radius + pad * 0.6;
        let p0 = point(
            px(center_x + inner_tick * cos),
            px(center_y + inner_tick * sin),
        );
        let p1 = point(
            px(center_x + outer_tick * cos),
            px(center_y + outer_tick * sin),
        );

        let mut halo = PathBuilder::stroke(self.needle_width + px(3.));
        halo.move_to(p0);
        halo.line_to(p1);
        if let Ok(path) = halo.build() {
            window.paint_path(path, self.needle_halo);
        }

        let mut needle = PathBuilder::stroke(self.needle_width);
        needle.move_to(p0);
        needle.line_to(p1);
        if let Ok(path) = needle.build() {
            window.paint_path(path, self.needle_color);
        }
    }
}

impl IntoElement for GaugeArcPlot {
    type Element = plot::PlotElement<Self>;

    fn into_element(self) -> Self::Element {
        plot::PlotElement::new(self)
    }
}

impl RenderOnce for GaugeChart {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.fluent();
        let c = &theme.colors;
        let is_hc = theme.appearance == FluentAppearance::HighContrast;
        let fraction = self.fraction();
        let fill_color = self.color.unwrap_or_else(|| series_color_of(0, theme));
        let track_fill: Background = if is_hc {
            let stroke = f32::from(theme.stroke.thin);
            let gap = f32::from(theme.spacing.horizontal.s_nudge);
            pattern_slash(c.neutral_stroke_1, stroke, gap)
        } else {
            c.neutral_stroke_2.into()
        };

        let value_text: SharedString = self
            .value_label
            .clone()
            .unwrap_or_else(|| format_metric(self.value).into());
        // The needle's zone names the value for assistive technology, and the
        // legend below the arc draws the same zones for the eye. Both are read
        // before the segments move into the plot.
        let legend_id = (self.id.clone(), "legend");
        let legend_items: Vec<LegendItem> = if self.show_legend {
            self.segments
                .iter()
                .filter(|segment| segment.size() > 0. && !segment.label.is_empty())
                .map(|segment| LegendItem::new(segment.label.clone(), segment.color))
                .collect()
        } else {
            Vec::new()
        };
        let mut aria_value: SharedString = value_text.clone();
        if let Some(zone) = self.segment_label().filter(|zone| !zone.is_empty()) {
            aria_value = format!("{aria_value}, {zone}").into();
        }
        if let Some(sub) = &self.sublabel {
            aria_value = format!("{aria_value}, {sub}").into();
        }
        let label = self
            .accessibility_label
            .clone()
            .unwrap_or_else(|| "Gauge".into());

        let plot = GaugeArcPlot {
            fraction,
            fill_color,
            track_fill,
            needle_color: c.neutral_foreground_1,
            needle_halo: c.neutral_background_1,
            needle_width: theme.stroke.thicker,
            segments: self
                .segments
                .into_iter()
                .map(|seg| (seg.size as f32, seg.color))
                .collect(),
        };

        let has_range = self.min_label.is_some() || self.max_label.is_some();
        let has_legend = !legend_items.is_empty();

        // Keep the companion Legend as a sibling of `Role::ProgressIndicator`
        // rather than a child: ProgressIndicator is children-presentational in
        // ARIA, so a Role::List nested inside it would be hidden or misread.
        let gauge = div()
            .id(self.id)
            .test_support()
            .role(Role::ProgressIndicator)
            .aria_label(label)
            .aria_value(aria_value)
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .w_full()
            .child(
                div()
                    .id(part::GAUGE_ARC)
                    .test_support()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(plot)
                    .child(
                        div()
                            .id(part::GAUGE_VALUE)
                            .test_support()
                            .absolute()
                            .inset_0()
                            .flex()
                            .flex_col()
                            .items_center()
                            .justify_end()
                            .pb(theme.spacing.vertical.xs)
                            .child(
                                Text::new(value_text)
                                    .presentational(true)
                                    .with_role(TextRole::Title3),
                            )
                            .children(self.sublabel.map(|sub| {
                                Text::new(sub)
                                    .presentational(true)
                                    .with_role(TextRole::Caption1)
                                    .secondary()
                            })),
                    ),
            )
            .when(has_range, |this| {
                this.child(
                    div()
                        .flex()
                        .flex_row()
                        .justify_between()
                        .w_full()
                        .pt(theme.spacing.vertical.xs)
                        .child(
                            Text::new(self.min_label.unwrap_or_default())
                                .presentational(true)
                                .with_role(TextRole::Caption1)
                                .secondary(),
                        )
                        .child(
                            Text::new(self.max_label.unwrap_or_default())
                                .presentational(true)
                                .with_role(TextRole::Caption1)
                                .secondary(),
                        ),
                )
            });

        div()
            .flex()
            .flex_col()
            .size_full()
            .when(has_legend, |this| this.gap(theme.spacing.vertical.s))
            .child(gauge)
            .when(has_legend, |this| {
                this.child(Legend::new(legend_id).items(legend_items).justify_center())
            })
            .refine_style(&self.style)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn zones(sizes: &[(&str, f64)]) -> Vec<GaugeSegment> {
        sizes
            .iter()
            .map(|(label, size)| GaugeSegment::new(*label, *size, Hsla::default()))
            .collect()
    }

    #[test]
    fn a_position_falls_in_the_zone_that_spans_it() {
        let segments = zones(&[("Low", 40.), ("Target", 40.), ("High", 20.)]);
        assert_eq!(segment_at(&segments, 0.), Some(0));
        assert_eq!(segment_at(&segments, 39.5), Some(0));
        assert_eq!(segment_at(&segments, 41.), Some(1));
        assert_eq!(segment_at(&segments, 99.), Some(2));
    }

    #[test]
    fn a_position_on_a_boundary_belongs_to_the_zone_it_starts() {
        let segments = zones(&[("Low", 40.), ("Target", 40.), ("High", 20.)]);
        assert_eq!(segment_at(&segments, 40.), Some(1));
        assert_eq!(segment_at(&segments, 80.), Some(2));
        // The top of the scale is the last zone's, not past it.
        assert_eq!(segment_at(&segments, 100.), Some(2));
    }

    #[test]
    fn no_zone_contains_a_position_without_zones() {
        let none: Vec<GaugeSegment> = Vec::new();
        assert_eq!(segment_at(&none, 0.), None);
        assert_eq!(segment_at(&none, 50.), None);
    }

    #[test]
    fn a_zero_size_zone_contains_nothing() {
        let segments = zones(&[
            ("Empty", 0.),
            ("Low", 50.),
            ("Empty too", 0.),
            ("High", 50.),
        ]);
        assert_eq!(segment_at(&segments, 0.), Some(1));
        // The boundary skips the empty zone that starts there.
        assert_eq!(segment_at(&segments, 50.), Some(3));
        assert_eq!(segment_at(&segments, 100.), Some(3));
        let only_empty = zones(&[("Empty", 0.)]);
        assert_eq!(segment_at(&only_empty, 0.), None);
    }

    #[test]
    fn a_position_outside_the_scale_is_in_no_zone() {
        let segments = zones(&[("Low", 40.), ("High", 60.)]);
        assert_eq!(segment_at(&segments, -1.), None);
        assert_eq!(segment_at(&segments, 100.5), None);
        assert_eq!(segment_at(&segments, f64::NAN), None);
    }

    #[test]
    fn the_gauge_names_the_zone_under_the_needle() {
        let gauge = GaugeChart::new("gauge", 72.)
            .range(0., 100.)
            .segments(zones(&[("Bad", 60.), ("Good", 30.), ("Great", 10.)]));
        assert_eq!(gauge.segment_index(), Some(1));
        assert_eq!(
            gauge.segment_label().map(|label| label.to_string()),
            Some("Good".to_string())
        );

        // The zones are read on their own scale, so a range twice their total
        // still puts the needle in the right zone.
        let wide = GaugeChart::new("gauge", 150.)
            .range(0., 200.)
            .segments(zones(&[("Bad", 60.), ("Good", 30.), ("Great", 10.)]));
        assert_eq!(wide.segment_index(), Some(1));

        // No zones, no zone name.
        let plain = GaugeChart::new("gauge", 72.);
        assert_eq!(plain.segment_index(), None);
        assert_eq!(plain.segment_label(), None);

        // Exact boundary values must not fall back into the previous zone due to
        // f32 rounding (0.7_f32 as f64 * 100.0 == 69.9999988... < 70.0).
        let boundary_70 = GaugeChart::new("gauge", 70.)
            .range(0., 100.)
            .segments(zones(&[("Low", 70.), ("High", 30.)]));
        assert_eq!(boundary_70.segment_index(), Some(1));
        let boundary_29 = GaugeChart::new("gauge", 29.)
            .range(0., 100.)
            .segments(zones(&[("Low", 29.), ("High", 71.)]));
        assert_eq!(boundary_29.segment_index(), Some(1));
    }
}
