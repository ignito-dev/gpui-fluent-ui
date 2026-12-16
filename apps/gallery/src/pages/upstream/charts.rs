//! Each chart exposes its own data, mappings and legend through Show code.

use gpui_fluent_ui::{AppContext as _, Context, IntoElement, Render, ScrollHandle, Window};

use crate::example;
use crate::pages::Page;
use crate::specimen;

pub static PAGE: Page = Page::upstream("charts", "Charts", |_, cx| {
    cx.new(|_| ChartsPage::default()).into()
});

/// The element ids a test or a picture drives the page by: the box each
/// chart is drawn in.
pub mod id {
    /// The bar chart of one series.
    pub const BAR: &str = "charts/bar";
    /// The bar chart whose bars are a series each.
    pub const BAR_SERIES: &str = "charts/bar-series";
    /// The line chart.
    pub const LINE: &str = "charts/line";
    /// The area chart.
    pub const AREA: &str = "charts/area";
    /// The donut.
    pub const DONUT: &str = "charts/donut";
    /// The pie.
    pub const PIE: &str = "charts/pie";
    /// The legend beside the donut.
    pub const DONUT_LEGEND: &str = "charts/donut-legend";
    /// The candlestick chart.
    pub const CANDLESTICK: &str = "charts/candlestick";
    /// The radar chart.
    pub const RADAR: &str = "charts/radar";
    /// The Sankey diagram.
    pub const SANKEY: &str = "charts/sankey";
    /// The Fluent-native horizontal stacked bar chart.
    pub const STACKED_BAR: &str = "charts/stacked-bar";
    /// The Fluent-native sparkline specimens.
    pub const SPARKLINE: &str = "charts/sparkline";
    /// The Fluent-native semicircular gauge charts.
    pub const GAUGE: &str = "charts/gauge";
}

#[derive(Default)]
struct ChartsPage {
    page: ScrollHandle,
}

impl Render for ChartsPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let header = specimen::foundation_header(
            PAGE.label,
            "Compare values, show trends or track progress using colours from the active theme.",
        );
        let charts = specimen::examples([
            example!("Bar", charts::bar(cx)),
            example!("Bar, a colour a series", charts::bar_series(cx)),
            example!("Line", charts::line(cx)),
            example!("Area", charts::area(cx)),
            example!("Donut", charts::donut(cx)),
            example!("Pie", charts::pie(cx)),
            example!("Candlestick", charts::candlestick(cx)),
            example!("Radar", charts::radar(cx)),
            example!("Sankey", charts::sankey(cx)),
            example!("Stacked bar", charts::stacked_bar(cx)),
            example!("Sparkline", charts::sparkline(cx)),
            example!("Gauge", charts::gauge(cx)),
        ]);
        specimen::page(&self.page, header, [charts])
    }
}
