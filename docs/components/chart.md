# Chart

Bar, line, area, pie and donut charts, with upstream's candlestick, radar and
Sankey charts, drawn in Fluent's series colours; Fluent's own stacked bar,
sparkline and gauge; and a `Legend` that names the series. Use a chart to
show the shape of numbers at a glance. Put the numbers themselves in text or
a `DataGrid` beside it as well: nothing inside one of upstream's charts
reaches the keyboard or assistive technology.

Charts need the `charts` feature, which compiles GPUI Kit's styled layer:

```toml
gpui-fluent-ui = { version = "=0.1.0-alpha.1", features = ["charts"] }
```

![A bar chart in the brand colour, and a bar chart with a colour a series and a legend](images/chart.png)

## Usage

A chart is made from a `Vec` of the application's data and functions that
read a band and a value from each item. It fills its parent, so the parent
gives it a size.

```rust
use gpui_fluent_ui::{
    component::chart::{BarChart, Legend, LegendItem, series_fill},
    *,
};

#[derive(Clone)]
struct Team {
    series: usize,
    name: SharedString,
    open: f64,
}

struct Workload {
    teams: Vec<Team>,
}

impl Render for Workload {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let fills: Vec<Background> = self
            .teams
            .iter()
            .map(|team| series_fill(team.series, cx))
            .collect();
        let legend = Legend::new("teams").items(self.teams.iter().map(|team| {
            LegendItem::new(team.name.clone(), fills[team.series]).value(format!("{}", team.open))
        }));
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                // A chart fills its parent: the box sizes it.
                div().w_96().h_56().child(
                    BarChart::new(self.teams.clone())
                        .id("open-tasks")
                        .name("Open tasks")
                        .band(|team: &Team| team.name.clone())
                        .value(|team: &Team| team.open)
                        .fill(move |team: &Team, _, _, _| fills[team.series])
                        .value_axis(true)
                        .grid_dashed(false)
                        .accessibility_label("Open tasks by team"),
                ),
            )
            .child(legend)
    }
}
```

Upstream's grid is dashed unless told otherwise; Fluent's is solid, so pass
`.grid_dashed(false)`.

## Colours

| Function | Gives |
| --- | --- |
| `series_color(index, cx) -> Hsla` | The colour of series `index`: the brand colour, then berry, teal, brass, purple, dark orange, green and cornflower from the shared palette, at the shade Fluent draws a coloured stroke in. They repeat after `SERIES_COLORS` (8). A chart given no colour draws in the first |
| `series_fill(index, cx) -> Background` | `series_color` as a fill, for `BarChart::fill`, `StackedBarSegment::new` and a legend's swatch. Hatched in high contrast from the fourth series on (below) |
| `area_fill(index, cx) -> Background` | The fill under a curve, for `AreaChart::fill`, `RadarChart::fill` and `Sparkline::fill`: `series_color` at 30% in the light and dark themes, so the grid and an overlapping series show through, and a hatch in high contrast |
| `bullish_color(cx)`, `bearish_color(cx) -> Hsla` | A rise and a fall: green and red in the light and dark themes, the highlight and the link colour in high contrast. `CandlestickChart` draws its candles in them already; use them for its legend and for any other mark that goes up or down |

Every series colour, and the rise and fall colours, have at least 3:1
contrast (WCAG 1.4.11) against `neutral_background_1` and
`neutral_background_2` in the light and dark themes. That is why the fourth
is brass: marigold, which it replaced, did not.

```rust
use gpui_fluent_ui::{
    component::chart::{AreaChart, Legend, LegendItem, LegendShape, area_fill, series_color},
    *,
};

#[derive(Clone)]
struct Month {
    name: SharedString,
    done: f64,
}

fn completed(months: Vec<Month>, cx: &App) -> impl IntoElement {
    let stroke = series_color(2, cx);
    let fill = area_fill(2, cx);
    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(
            Legend::new("completed-legend")
                .item(LegendItem::new("Completed", stroke).shape(LegendShape::Line)),
        )
        .child(
            div().w_96().h_56().child(
                AreaChart::new(months)
                    .id("completed")
                    .x(|month: &Month| month.name.clone())
                    .y(|month: &Month| month.done)
                    .stroke(stroke)
                    .fill(fill)
                    .grid_dashed(false)
                    .accessibility_label("Tasks completed by month"),
            ),
        )
}
```

## Chart types

### Upstream's

Re-exported from `gpui_fluent_ui::component::chart`. Each takes `new(data)`,
`id`, `name`, `accessibility_label`, `interactive` and `appear`, and its own
builders:

| Type | Reads the data with | Other builders |
| --- | --- | --- |
| `BarChart` | `band`, `value` | `fill`, `fill_gradient`, `label`, `label_color`, `value_axis`, `value_tick_count`, `value_tick_format`, `grid`, `grid_dashed`, `alignment`, `corner_radii`, `max_band_width`, the `tooltip_*` builders |
| `LineChart` | `x`, `y` | `stroke`, `natural`, `linear`, `step_after`, `dot`, `x_axis`, `y_axis`, `y_domain`, `grid`, `grid_dashed`, `reference_line`, the `tooltip_*` builders |
| `AreaChart` | `x`, `y` | `LineChart`'s, and `fill` |
| `PieChart` | `value` | `color`, `label`, `inner_radius`, `inner_radius_ratio`, `outer_radius`, `pad_angle`, `tooltip_name`, `tooltip_value`. A donut is `inner_radius_ratio(0.6)` |
| `CandlestickChart` | `x`, `open`, `high`, `low`, `close` | Upstream's. The candles take `bullish_color` and `bearish_color` from the theme. Its grid is always dashed: `grid(false)` is the only way to a Fluent one |
| `RadarChart`, `SankeyChart` | | Upstream's, with Fluent's colours and no further change. Give a radar's areas `area_fill` |

Upstream's bar, line, area and pie charts are one series each: upstream has
no stacked or grouped bar and no chart of several lines. For the parts of a
whole, use `StackedBarChart`. `chart::plot` is upstream's plotting module,
for the types a builder takes, such as `plot::AxisLabelPlacement`,
`plot::shape::BarAlignment` and `plot::Curve`.

### Fluent's: stacked bar, sparkline and gauge

`StackedBarChart`, `Sparkline` and `GaugeChart` are this library's, after
Fluent UI Charting's, built on GPUI Kit's plotting shapes and Fluent's
tokens. They have no hover and no tooltip. Each is `Styled`.

**`StackedBarChart`** is one horizontal bar of the parts of a whole, with a
legend below it.

| Builder | Does |
| --- | --- |
| `StackedBarChart::new(id)` | An empty bar, `STACKED_BAR_HEIGHT` (12px) tall, with a legend |
| `segment(StackedBarSegment)`, `segments(impl IntoIterator<Item = StackedBarSegment>)` | Adds parts, left to right |
| `total(f64)` | What the whole bar stands for. When it is more than the parts, the rest of the track stays empty; when it is less, it is ignored |
| `benchmark(f64)` | A tick across the bar at that value, in the text colour |
| `bar_height(impl Into<Pixels>)` | The bar's height |
| `title(impl Into<SharedString>)`, `summary(impl Into<SharedString>)` | A heading on the left above the bar, and a secondary caption on the right |
| `show_legend(bool)` | The legend below the bar; on unless set |
| `accessibility_label(impl Into<SharedString>)` | The bar's name; "Stacked bar chart" unless set |

`StackedBarSegment::new(label, value, fill)` is one part; a negative or
non-finite value counts as 0. `value_label(impl Into<SharedString>)` is the
text the legend shows and a screen reader reads for its value, "44 GB"
rather than "44". The readers are `len()`, `is_empty()`, and
`StackedBarSegment::label()` and `value()`.

```rust
use gpui_fluent_ui::{
    component::chart::{StackedBarChart, StackedBarSegment, series_fill},
    *,
};

fn storage(cx: &App) -> impl IntoElement {
    div().w_96().child(
        StackedBarChart::new("storage")
            .title("Workspace storage")
            .summary("94 / 128 GB")
            .total(128.)
            .benchmark(100.)
            .segment(StackedBarSegment::new("Builds", 44., series_fill(0, cx)).value_label("44 GB"))
            .segment(StackedBarSegment::new("Captures", 32., series_fill(1, cx)).value_label("32 GB"))
            .segment(StackedBarSegment::new("Cache", 18., series_fill(2, cx)).value_label("18 GB"))
            .accessibility_label("Workspace storage against a 100 GB target"),
    )
}
```

**`Sparkline`** is a small trend line with no axes, for a card, a summary
row or a table cell. It fills its parent.

| Builder | Does |
| --- | --- |
| `Sparkline::new(id, impl IntoIterator<Item = f64>)` | A line through the values, left to right; non-finite values are dropped, and fewer than two draw nothing |
| `color(impl Into<Hsla>)` | The line's colour; `series_color(0, cx)` unless set |
| `area(bool)` | Fills under the line with `area_fill` of its colour |
| `fill(impl Into<Background>)` | Fills under the line with this instead |
| `curve(plot::Curve)`, `linear()` | How points join: `Natural` unless set |
| `end_dot(bool)` | A dot on the last value; on unless set |
| `accessibility_label(impl Into<SharedString>)` | Makes it a `Role::Image` with that name |

**`GaugeChart`** is a half circle that fills to a value, or a needle over
coloured zones. It fills its parent; give it a box about twice as wide as it
is tall.

| Builder | Does |
| --- | --- |
| `GaugeChart::new(id, value)` | A gauge of `value` on 0 to 100 |
| `range(min, max)` | The range; ignored unless both are finite and `max` is greater |
| `color(impl Into<Hsla>)` | The filled arc's colour, with no zones; `series_color(0, cx)` unless set |
| `segment(GaugeSegment)`, `segments(impl IntoIterator<Item = GaugeSegment>)` | Draws zones instead of a fill, each its share of the arc |
| `value_label(impl Into<SharedString>)` | The value in the middle; the number unless set |
| `sublabel(impl Into<SharedString>)` | A caption under it |
| `range_labels(min, max)` | Captions under the two ends |
| `show_legend(bool)` | The zone legend below a segmented gauge; on unless set |
| `accessibility_label(impl Into<SharedString>)` | Its name; "Gauge" unless set |

A needle in the text colour marks the value in both forms. `GaugeSegment::new(label,
size, color)` is a zone of `size` units; in segmented mode the zones are drawn
in a `Legend` below the arc (unless `show_legend(false)`) and the zone under the
needle is included in the gauge's announced value. The readers are `fraction()`,
the value's place in the range from 0 to 1, `segment_index()` and
`segment_label()`, and `GaugeSegment::label()` and `size()`.

```rust
use gpui_fluent_ui::{
    component::chart::{GaugeChart, Sparkline, bullish_color},
    *,
};

fn sprint(cx: &App) -> impl IntoElement {
    div()
        .flex()
        .gap_4()
        .child(
            div().w_48().h_24().child(
                GaugeChart::new("sprint", 72.)
                    .value_label("72%")
                    .sublabel("Sprint complete")
                    .range_labels("0%", "100%")
                    .accessibility_label("Sprint completion"),
            ),
        )
        .child(
            div().w_32().h_8().child(
                Sparkline::new("throughput", [42., 51., 64., 58., 73., 81., 92.])
                    .color(bullish_color(cx))
                    .area(true)
                    .accessibility_label("Throughput rising from 42 to 92 tasks a month"),
            ),
        )
}
```

## Legend

Upstream has no legend; this one is this library's, and static.

| Builder | Does |
| --- | --- |
| `Legend::new(id)` | An empty legend in a row |
| `item(LegendItem)`, `items(impl IntoIterator<Item = LegendItem>)` | Adds series |
| `vertical()`, `axis(Axis)` | Stacks the items, or sets the axis |
| `accessibility_label(impl Into<SharedString>)` | Its name; "Legend" unless set |

`LegendItem::new(label, fill)` takes the series name and its fill;
`value(impl Into<SharedString>)` adds a value after the name, and
`shape(LegendShape)` sets the swatch to match the chart's mark:

| `LegendShape` | Swatch | For |
| --- | --- | --- |
| `Square` (unless set) | `LEGEND_SWATCH_SIZE` (12px) square, small radius | Bars, areas, slices, segments |
| `Line` | 12px wide, `stroke.thick` tall, round ends | Lines, and a radar's outlines |
| `Circle` | A 12px dot | Points |

The readers are `len()`, `is_empty()`, `is_vertical()`, and
`LegendItem::label()` and `swatch_shape()`.

## Right-to-left

Under `LayoutDirection::Rtl`, `Legend` mirrors its entry flow (horizontal
legends run right-to-left, vertical legends right-align their entries, and each
swatch moves to the right of its label) and `StackedBarChart` swaps its title
and summary header. The plot areas themselves — bar, line, area, pie,
candlestick, radar, Sankey, `StackedBarChart` segments and benchmark,
`Sparkline`, and `GaugeChart`'s arc and range labels — keep their left-to-right
value and time axes.

## Keyboard and accessibility

Nothing here takes keyboard focus, and no bar, point, slice or zone can be
reached from the keyboard: the hover and upstream's tooltip are for the
pointer only. Put the numbers in text, a `Legend` with values or a table
for anyone who does not use one.

| Component | Announced as |
| --- | --- |
| Upstream's charts | One `Role::Image` named by `accessibility_label`; not in the tree without one. Nothing inside is: no mark has a node or a value, and the tooltip is not announced |
| `StackedBarChart` | One `Role::List` named by `accessibility_label`, giving the number of parts as its set size, of `Role::ListItem`s named by each part's label, value and share, "Builds, 44 GB (34%)", with its place from 0. With the legend on, the `Legend` carries that list and the bar track is visual only so each part is announced once; with `show_legend(false)`, the bar track carries it. The title and summary are text |
| `Sparkline` | One `Role::Image` named by `accessibility_label`; not in the tree without one. Put the trend in the name |
| `GaugeChart` | One `Role::ProgressIndicator` named by `accessibility_label`, whose value is the value label, the needle's zone (in segmented mode) and the sublabel, "72%, Target, On track". The captions are drawn only. In segmented mode, a sibling `Legend` below lists the zones unless `show_legend(false)`. It has no numeric value, minimum or maximum |
| `Legend` | A `Role::List` named "Legend", or its `accessibility_label`, of `Role::ListItem`s named by their series and value, each with its position in the set. The swatch is drawn only |

In high contrast there are three inks, not eight hues. `series_color` gives
the highlight, the text colour and the link colour and then repeats
(`HIGH_CONTRAST_SERIES_COLORS` is 3). `series_fill` hatches the second three,
so six bars or segments differ. `area_fill` is a full-strength hatch in the
series' ink, since an ink at 30% over black is no system colour: fine for the
first three, bolder for the next three. A gauge's empty track is hatched too.
A line, a pie slice and a gauge zone take a plain colour and cannot be
hatched, so name the series in a legend and in the tooltip rather than
leaving colour to tell them apart. For an area's legend swatch in high
contrast, pass the `area_fill` so the swatch matches.

## Upstream and this library

Upstream's chart types are GPUI Kit's styled layer's
(`gpui_component::chart`), re-exported untouched: scales, shapes, axes, the
hover and its tooltip, and the draw-in. They read every colour from the
styled layer's own theme, so `gpui_fluent_ui::init` keeps that theme a
projection of the Fluent one and re-projects it on every change of the
Fluent theme, appearance or brand. Do not call `gpui_component::init`,
`Theme::change` or `Theme::update`: they replace the projection. The colour
functions, `Legend`, `StackedBarChart`, `Sparkline` and `GaugeChart` are this
library's.

What the theme cannot reach stays upstream's, and cannot follow Fluent from
this side:

| What | What is drawn |
| --- | --- |
| The tooltip's ring, shadow and padding | A 1px ring of the text colour at 10%, so a black tooltip on a black page in high contrast has almost no edge; shadcn's two layers of black at 10%, not `shadow8`; 8px padding all round and a 150px minimum width, not Fluent's 4px 11px 6px; 12px text |
| The hover's dimming in high contrast | The bars and slices not hovered fade to 55% and 65%, which over black makes colours that are not high-contrast inks |
| A Sankey chart's ribbons in high contrast | A gradient from the source node's colour to the target's at `link_opacity`, 30% unless set; it cannot be hatched, so over black the ribbons are not system colours either |
| A candlestick chart's grid | Dashed, 4px on and 2px off, with no `grid_dashed`; `grid(false)` hides it |
| An axis label | 10px regular text, where Fluent's charts use the semibold |
| The keyboard | No bar, point, slice or candle can be reached from the keyboard, and none has a node |

The colours in all of these are the theme's; only the lengths, the shadow
and the opacities are not. Fluent UI React has no charts, so there is no
reference to compare them with: `apps/gallery/tests/upstream_pictures.rs`
renders the gallery's chart page in each theme instead (pass
`UPSTREAM_PICTURES=<dir>` to write the PNGs).
