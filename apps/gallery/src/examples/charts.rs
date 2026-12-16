//! Chart examples with shared sample data and theme colours.

use gpui_fluent_ui::base::{ObservedElement, TestSupportExt as _, h_flex, v_flex};
use gpui_fluent_ui::component::chart::{
    AreaChart, BarChart, CandlestickChart, GaugeChart, GaugeSegment, Legend, LegendItem,
    LegendShape, LineChart, PieChart, RadarChart, SankeyChart, Sparkline, StackedBarChart,
    StackedBarSegment, area_fill, bearish_color, bullish_color, plot::shape::SankeyLink,
    series_color, series_fill,
};
use gpui_fluent_ui::component::{Text, TextRole};
use gpui_fluent_ui::theme::ActiveFluentTheme as _;
use gpui_fluent_ui::{
    App, Background, Div, Hsla, InteractiveElement as _, IntoElement, ParentElement, SharedString,
    Stateful, Styled, div,
};

use crate::layout::upstream::{
    CHART_HEIGHT, DONUT_SIZE, GAUGE_HEIGHT, GAUGE_SEGMENTED_HEIGHT, GAUGE_WIDTH, SPARKLINE_HEIGHT,
    SPARKLINE_WIDTH,
};

pub const SOURCE: &str = include_str!("charts.rs");

/// A month of the year the Cartesian charts plot.
#[derive(Clone, Copy)]
struct Month {
    name: &'static str,
    /// Tasks completed in the month.
    done: f64,
    /// Hours logged in the month.
    hours: f64,
}

const MONTHS: [Month; 12] = [
    Month::new("Jan", 42., 310.),
    Month::new("Feb", 51., 342.),
    Month::new("Mar", 64., 398.),
    Month::new("Apr", 58., 371.),
    Month::new("May", 73., 420.),
    Month::new("Jun", 81., 455.),
    Month::new("Jul", 69., 402.),
    Month::new("Aug", 55., 348.),
    Month::new("Sep", 78., 441.),
    Month::new("Oct", 92., 497.),
    Month::new("Nov", 87., 468.),
    Month::new("Dec", 60., 356.),
];

impl Month {
    const fn new(name: &'static str, done: f64, hours: f64) -> Self {
        Self { name, done, hours }
    }
}

/// A categorical share of the whole plotted by the pie and multi-series bar.
#[derive(Clone, Copy)]
struct Share {
    /// Which series colour it is drawn in.
    series: usize,
    name: &'static str,
    count: f32,
}

const TEAMS: [Share; 6] = [
    Share::new(0, "Design", 24.),
    Share::new(1, "Web", 41.),
    Share::new(2, "Mobile", 33.),
    Share::new(3, "Data", 18.),
    Share::new(4, "Platform", 29.),
    Share::new(5, "Support", 12.),
];

impl Share {
    const fn new(series: usize, name: &'static str, count: f32) -> Self {
        Self {
            series,
            name,
            count,
        }
    }
}

/// A semantic task status slice plotted by the donut chart.
#[derive(Clone, Copy)]
enum TaskStatus {
    Done,
    InProgress,
    Blocked,
}

#[derive(Clone, Copy)]
struct StatusShare {
    status: TaskStatus,
    name: &'static str,
    count: f32,
}

const STATUSES: [StatusShare; 3] = [
    StatusShare {
        status: TaskStatus::Done,
        name: "Done",
        count: 64.,
    },
    StatusShare {
        status: TaskStatus::InProgress,
        name: "In progress",
        count: 38.,
    },
    StatusShare {
        status: TaskStatus::Blocked,
        name: "Blocked",
        count: 9.,
    },
];

/// Use distinct series colours when high contrast overrides status colours.
fn status_color(status: TaskStatus, cx: &App) -> Hsla {
    let theme = cx.fluent();
    if theme.appearance.is_high_contrast() {
        return match status {
            TaskStatus::Done => series_color(0, cx),
            TaskStatus::InProgress => series_color(1, cx),
            TaskStatus::Blocked => series_color(2, cx),
        };
    }
    let c = &theme.colors;
    match status {
        TaskStatus::Done => c.status_success_border_active,
        TaskStatus::InProgress => c.neutral_foreground_3,
        TaskStatus::Blocked => c.status_danger_border_active,
    }
}

/// One trading session for the candlestick chart.
#[derive(Clone, Copy)]
struct Candle {
    day: &'static str,
    open: f64,
    high: f64,
    low: f64,
    close: f64,
}

const CANDLES: [Candle; 8] = [
    Candle::new("Mon", 142., 151., 139., 149.),
    Candle::new("Tue", 149., 153., 143., 145.),
    Candle::new("Wed", 145., 158., 144., 156.),
    Candle::new("Thu", 156., 162., 152., 160.),
    Candle::new("Fri", 160., 161., 148., 150.),
    Candle::new("Mon 2", 150., 157., 147., 155.),
    Candle::new("Tue 2", 155., 156., 146., 148.),
    Candle::new("Wed 2", 148., 164., 147., 163.),
];

impl Candle {
    const fn new(day: &'static str, open: f64, high: f64, low: f64, close: f64) -> Self {
        Self {
            day,
            open,
            high,
            low,
            close,
        }
    }
}

/// One dimension of the product-health radar chart.
#[derive(Clone, Copy)]
struct Metric {
    name: &'static str,
    current: f64,
    target: f64,
}

const METRICS: [Metric; 6] = [
    Metric::new("Speed", 84., 90.),
    Metric::new("Quality", 92., 88.),
    Metric::new("Reach", 68., 82.),
    Metric::new("Stability", 95., 94.),
    Metric::new("Adoption", 74., 85.),
    Metric::new("Clarity", 81., 90.),
];

impl Metric {
    const fn new(name: &'static str, current: f64, target: f64) -> Self {
        Self {
            name,
            current,
            target,
        }
    }
}

/// One node of the Sankey flow diagram.
#[derive(Clone, Copy)]
struct FlowNode {
    series: usize,
    name: &'static str,
}

const FLOW_NODES: [FlowNode; 7] = [
    FlowNode::new(0, "Search"),
    FlowNode::new(1, "Direct"),
    FlowNode::new(2, "Social"),
    FlowNode::new(3, "Docs"),
    FlowNode::new(4, "Gallery"),
    FlowNode::new(6, "Adopt"),
    FlowNode::new(5, "Leave"),
];

impl FlowNode {
    const fn new(series: usize, name: &'static str) -> Self {
        Self { series, name }
    }
}

/// Give the chart a fixed height and let it fill the available width.
fn chart_box(id: &'static str) -> ObservedElement<Stateful<Div>> {
    div()
        .id(id)
        .test_support()
        .flex_none()
        .w_full()
        .h(CHART_HEIGHT)
}

/// Include counts so the legend is useful without the plot.
fn legend<F: Into<Background>>(
    id: &'static str,
    shares: &[Share],
    fill: impl Fn(usize) -> F,
) -> Legend {
    Legend::new(id).items(shares.iter().map(|share| {
        LegendItem::new(share.name, fill(share.series)).value(format!("{}", share.count))
    }))
}

/// Map each month to a category and its completed tasks to the bar height.
pub fn bar(cx: &App) -> Div {
    let fill = series_fill(0, cx);
    v_flex().w_full().child(
        chart_box("charts/bar").child(
            BarChart::new(MONTHS)
                .id("bar")
                .name("Completed")
                .band(|month: &Month| SharedString::from(month.name))
                .value(|month: &Month| month.done)
                .fill(move |_, _, _, _| fill)
                .value_axis(true)
                .grid_dashed(false)
                .accessibility_label("Tasks completed by month"),
        ),
    )
}

/// Use the same series index for each bar and its legend swatch.
pub fn bar_series(cx: &App) -> Div {
    let fills: Vec<_> = TEAMS
        .iter()
        .map(|team| series_fill(team.series, cx))
        .collect();
    v_flex()
        .w_full()
        .gap(cx.fluent().spacing.vertical.m)
        // Flush-left above the plot area, matching Fluent DataViz guidance.
        .child(legend("charts/bar-legend", &TEAMS, |series| {
            series_fill(series, cx)
        }))
        .child(
            chart_box("charts/bar-series").child(
                BarChart::new(TEAMS)
                    .id("bar-series")
                    .name("Open tasks")
                    .band(|team: &Share| SharedString::from(team.name))
                    .value(|team: &Share| team.count as f64)
                    .fill(move |team: &Share, _, _, _| fills[team.series])
                    .label(|team: &Share| format!("{}", team.count))
                    .grid_dashed(false)
                    .accessibility_label("Open tasks by team"),
            ),
        )
}

/// Plot monthly hours against a fixed scale so peaks stay comparable.
pub fn line(cx: &App) -> Div {
    let color = series_color(0, cx);
    v_flex()
        .w_full()
        .gap(cx.fluent().spacing.vertical.m)
        .child(
            Legend::new("charts/line-legend")
                .item(LegendItem::new("Hours logged", color).shape(LegendShape::Line)),
        )
        .child(
            chart_box("charts/line").child(
                LineChart::new(MONTHS)
                    .id("line")
                    .name("Hours")
                    .x(|month: &Month| SharedString::from(month.name))
                    .y(|month: &Month| month.hours)
                    .stroke(color)
                    .dot()
                    .tick_margin(2)
                    .y_axis(true)
                    .y_domain(0., 600.)
                    .y_padding(0., 0.)
                    .y_tick_count(4)
                    .grid_dashed(false)
                    .accessibility_label("Hours logged by month"),
            ),
        )
}

/// Pair a line with a translucent fill to emphasise volume over time.
pub fn area(cx: &App) -> Div {
    let stroke = series_color(2, cx);
    let fill = area_fill(2, cx);
    let swatch: Background = if cx.fluent().appearance.is_high_contrast() {
        fill
    } else {
        stroke.into()
    };
    v_flex()
        .w_full()
        .gap(cx.fluent().spacing.vertical.m)
        .child(Legend::new("charts/area-legend").item(LegendItem::new("Completed", swatch)))
        .child(
            chart_box("charts/area").child(
                AreaChart::new(MONTHS)
                    .id("area")
                    .name("Completed")
                    .x(|month: &Month| SharedString::from(month.name))
                    .y(|month: &Month| month.done)
                    .stroke(stroke)
                    .fill(fill)
                    .natural()
                    .tick_margin(2)
                    .y_axis(true)
                    .y_domain(0., 100.)
                    .y_padding(0., 0.)
                    .grid_dashed(false)
                    .accessibility_label("Tasks completed by month, as an area"),
            ),
        )
}

/// Match each status slice to a labelled count in the legend.
pub fn donut(cx: &App) -> Div {
    let colors: Vec<_> = STATUSES
        .iter()
        .map(|item| status_color(item.status, cx))
        .collect();
    h_flex()
        .items_center()
        .gap(cx.fluent().spacing.horizontal.xxl)
        .child(
            div()
                .id("charts/donut")
                .test_support()
                .flex_none()
                .size(DONUT_SIZE)
                .child(
                    PieChart::new(STATUSES.iter().enumerate().map(|(ix, item)| (ix, *item)))
                        .id("donut")
                        .value(|(_, status): &(usize, StatusShare)| status.count)
                        .color(move |(ix, _): &(usize, StatusShare)| colors[*ix])
                        .inner_radius_ratio(0.6)
                        .pad_angle(0.02)
                        .tooltip_name(|(_, status): &(usize, StatusShare)| status.name.into())
                        .accessibility_label("Tasks by status"),
                ),
        )
        .child(
            Legend::new("charts/donut-legend")
                .items(STATUSES.iter().map(|item| {
                    LegendItem::new(item.name, status_color(item.status, cx))
                        .value(format!("{}", item.count))
                }))
                .vertical(),
        )
}

/// Use a category label and a tooltip to identify each slice.
pub fn pie(cx: &App) -> Div {
    let colors: Vec<_> = TEAMS
        .iter()
        .map(|team| series_color(team.series, cx))
        .collect();
    h_flex().w_full().child(
        chart_box("charts/pie").child(
            PieChart::new(TEAMS)
                .id("pie")
                .value(|team: &Share| team.count)
                .color(move |team: &Share| colors[team.series])
                .label(|team: &Share| team.name.into())
                .tooltip_name(|team: &Share| team.name.into())
                .accessibility_label("Open tasks by team, as a pie"),
        ),
    )
}

/// Map each trading day to its opening, high, low and closing prices.
pub fn candlestick(cx: &App) -> Div {
    v_flex()
        .w_full()
        .gap(cx.fluent().spacing.vertical.m)
        .child(
            Legend::new("charts/candlestick-legend")
                .item(LegendItem::new("Rise", bullish_color(cx)))
                .item(LegendItem::new("Fall", bearish_color(cx))),
        )
        .child(
            chart_box("charts/candlestick").child(
                CandlestickChart::new(CANDLES)
                    .id("candlestick")
                    .x(|candle: &Candle| SharedString::from(candle.day))
                    .open(|candle: &Candle| candle.open)
                    .high(|candle: &Candle| candle.high)
                    .low(|candle: &Candle| candle.low)
                    .close(|candle: &Candle| candle.close)
                    .accessibility_label("Daily price range, open to close"),
            ),
        )
}

/// Use one scale for both series so the gap to each target is visible.
pub fn radar(cx: &App) -> Div {
    let stroke_0 = series_color(0, cx);
    let fill_0 = area_fill(0, cx);
    let stroke_1 = series_color(1, cx);
    let fill_1 = area_fill(1, cx);
    v_flex()
        .w_full()
        .gap(cx.fluent().spacing.vertical.m)
        .child(
            Legend::new("charts/radar-legend")
                .item(LegendItem::new("Current", stroke_0).shape(LegendShape::Line))
                .item(LegendItem::new("Target", stroke_1).shape(LegendShape::Line)),
        )
        .child(
            chart_box("charts/radar").child(
                RadarChart::new(METRICS)
                    .id("radar")
                    .label(|metric: &Metric| metric.name)
                    .value(|metric: &Metric| metric.current)
                    .stroke(stroke_0)
                    .fill(fill_0)
                    .name("Current")
                    .value(|metric: &Metric| metric.target)
                    .stroke(stroke_1)
                    .fill(fill_1)
                    .name("Target")
                    .max_value(100.)
                    .dot()
                    .accessibility_label("Product health across six dimensions"),
            ),
        )
}

/// Connect source and target node indices with weighted links.
pub fn sankey(cx: &App) -> Div {
    let colors: Vec<_> = FLOW_NODES
        .iter()
        .map(|node| series_color(node.series, cx))
        .collect();
    let links = [
        SankeyLink::new(0, 3, 42.),
        SankeyLink::new(0, 4, 28.),
        SankeyLink::new(1, 3, 18.),
        SankeyLink::new(1, 4, 34.),
        SankeyLink::new(2, 4, 22.),
        SankeyLink::new(3, 5, 48.),
        SankeyLink::new(3, 6, 12.),
        SankeyLink::new(4, 5, 62.),
        SankeyLink::new(4, 6, 22.),
    ];
    let radius = cx.fluent().radius.small;
    v_flex().w_full().child(
        chart_box("charts/sankey").child(
            SankeyChart::new(FLOW_NODES.iter().enumerate().map(|(ix, n)| (ix, *n)), links)
                .id("sankey")
                .node_color(move |(ix, _): &(usize, FlowNode)| colors[*ix])
                .node_label(|(_, node): &(usize, FlowNode)| SharedString::from(node.name))
                .tooltip_name(|(_, node): &(usize, FlowNode)| SharedString::from(node.name))
                .node_corner_radius(radius)
                .accessibility_label("Visitor flow from channel to outcome"),
        ),
    )
}

/// Set a total to show unused capacity and a benchmark to mark the target.
pub fn stacked_bar(cx: &App) -> impl IntoElement {
    v_flex()
        .id("charts/stacked-bar")
        .test_support()
        .w_full()
        .gap(cx.fluent().spacing.vertical.xxl)
        .child(
            StackedBarChart::new("charts/stacked-storage")
                .title("Workspace storage")
                .summary("94 / 128 GB · 100 GB target")
                .total(128.)
                .benchmark(100.)
                .accessibility_label("Workspace storage usage against 100 GB target")
                .segment(
                    StackedBarSegment::new("Builds", 44., series_fill(0, cx)).value_label("44 GB"),
                )
                .segment(
                    StackedBarSegment::new("Captures", 32., series_fill(1, cx))
                        .value_label("32 GB"),
                )
                .segment(
                    StackedBarSegment::new("Cache", 18., series_fill(2, cx)).value_label("18 GB"),
                ),
        )
        .child(
            StackedBarChart::new("charts/stacked-teams")
                .title("Open tasks by team")
                .summary("157 open")
                .accessibility_label("Open tasks across six teams")
                .segments(TEAMS.iter().map(|team| {
                    StackedBarSegment::new(
                        team.name,
                        team.count as f64,
                        series_fill(team.series, cx),
                    )
                })),
        )
}

/// Pair each compact trend with a value and a screen reader summary.
pub fn sparkline(cx: &App) -> impl IntoElement {
    let spacing = cx.fluent().spacing;
    let border = cx.fluent().colors.neutral_stroke_2;
    let stroke_thin = cx.fluent().stroke.thin;
    let row = |label: &'static str, metric: &'static str, spark: Sparkline| {
        h_flex()
            .w_full()
            .items_center()
            .justify_between()
            .py(spacing.vertical.s)
            .border_b(stroke_thin)
            .border_color(border)
            .child(
                v_flex()
                    .gap(spacing.vertical.xxs)
                    .child(Text::new(label).with_role(TextRole::Body1Strong))
                    .child(Text::new(metric).with_role(TextRole::Caption1).secondary()),
            )
            .child(
                div()
                    .flex_none()
                    .w(SPARKLINE_WIDTH)
                    .h(SPARKLINE_HEIGHT)
                    .child(spark),
            )
    };
    v_flex()
        .id("charts/sparkline")
        .test_support()
        .w_full()
        .child(row(
            "Throughput",
            "92 tasks / mo (+18%)",
            Sparkline::new(
                "charts/spark-throughput",
                [42., 51., 64., 58., 73., 81., 69., 78., 92.],
            )
            .color(bullish_color(cx))
            .area(true)
            .accessibility_label("Throughput rising from 42 to 92 tasks per month"),
        ))
        .child(row(
            "Response latency",
            "64 ms (down from 72 ms)",
            Sparkline::new(
                "charts/spark-latency",
                [72., 68., 74., 66., 63., 67., 65., 64.],
            )
            .color(series_color(0, cx))
            .accessibility_label("Response latency trending down to 64 milliseconds"),
        ))
        .child(row(
            "Error rate",
            "1.8% (down from 4.2%)",
            Sparkline::new(
                "charts/spark-errors",
                [4.2, 3.8, 3.9, 3.1, 2.7, 2.4, 2.0, 1.8],
            )
            .color(bearish_color(cx))
            .linear()
            .accessibility_label("Error rate falling from 4.2 percent to 1.8 percent"),
        ))
}

/// Set the range and add labelled segments for meaningful thresholds.
pub fn gauge(cx: &App) -> impl IntoElement {
    let spacing = cx.fluent().spacing.horizontal;
    let zone_low = status_color(TaskStatus::Done, cx);
    let zone_mid = status_color(TaskStatus::InProgress, cx);
    let zone_high = status_color(TaskStatus::Blocked, cx);
    h_flex()
        .id("charts/gauge")
        .test_support()
        .w_full()
        .items_start()
        .gap(spacing.xxl)
        .child(
            div().flex_none().w(GAUGE_WIDTH).h(GAUGE_HEIGHT).child(
                GaugeChart::new("charts/gauge-sprint", 72.)
                    .range(0., 100.)
                    .value_label("72%")
                    .sublabel("Sprint complete")
                    .range_labels("0%", "100%")
                    .accessibility_label("Sprint completion, 72 percent"),
            ),
        )
        .child(
            div()
                .flex_none()
                .w(GAUGE_WIDTH)
                .h(GAUGE_SEGMENTED_HEIGHT)
                .child(
                    GaugeChart::new("charts/gauge-latency", 64.)
                        .range(0., 100.)
                        .value_label("64 ms")
                        .sublabel("P95 latency")
                        .range_labels("0 ms", "100 ms")
                        .segment(GaugeSegment::new("Fast", 50., zone_low))
                        .segment(GaugeSegment::new("Moderate", 30., zone_mid))
                        .segment(GaugeSegment::new("Slow", 20., zone_high))
                        .accessibility_label("P95 latency, 64 milliseconds"),
                ),
        )
}
