//! UI integration tests for [`fluent_components::chart`].
//!
//! The charts are upstream's. These prove they still work through this
//! crate: the pointer finds the datum under it and the tooltip is that
//! datum's, a chart is named for assistive technology, and everything a chart
//! draws is the Fluent theme's and follows it.

mod common;

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::rc::Rc;
use std::time::Duration;

use common::{
    Fixture, announced, announced_node, bounds_of, mount, on, painted_boxes, painted_boxes_within,
};
use fluent_components::chart::{
    BarChart, GaugeChart, GaugeSegment, HIGH_CONTRAST_SERIES_COLORS, LEGEND_SWATCH_SIZE, Legend,
    LegendItem, LegendShape, LineChart, PieChart, SERIES_COLORS, Sparkline, StackedBarChart,
    StackedBarSegment, area_fill, bearish_color, bullish_color, part, series_color, series_fill,
};
use fluent_theme::{ActiveFluentTheme as _, FluentAppearance, FluentTheme};
use fluent_tokens::BrandRamp;
use gpui_kit::base::{ReduceMotionPreference, TestSupportExt as _, set_reduce_motion_preference};
use gpui_kit::component::{Theme as UpstreamTheme, ThemeMode};
use gpui_kit::test::{TestEventExt as _, TestQueryExt as _, TestWindowExt as _};
use gpui_kit::{
    AnyElement, AnyWindowHandle, Background, Bounds, Context, Hsla, InteractiveElement as _,
    IntoElement as _, ParentElement as _, Pixels, Role, SharedString, Size, Styled as _,
    TestAppContext, VisualTestContext, div, hsla, point, px, size,
};

/// The box a chart is given.
const CHART: Size<Pixels> = size(px(400.), px(240.));
/// The window the chart is mounted in.
const WINDOW: Size<Pixels> = size(px(640.), px(480.));

const THEMES: [FluentAppearance; 3] = [
    FluentAppearance::Light,
    FluentAppearance::Dark,
    FluentAppearance::HighContrast,
];

#[derive(Clone, Copy, Debug, PartialEq)]
struct Month {
    ix: usize,
    name: &'static str,
    sales: f64,
}

fn months() -> Vec<Month> {
    [("Jan", 40.), ("Feb", 65.), ("Mar", 52.), ("Apr", 80.)]
        .into_iter()
        .enumerate()
        .map(|(ix, (name, sales))| Month { ix, name, sales })
        .collect()
}

/// A chart of the four months, in the box `"chart"`.
fn in_box(chart: impl gpui_kit::IntoElement) -> Vec<AnyElement> {
    vec![
        div()
            .id("chart")
            .test_support()
            .w(CHART.width)
            .h(CHART.height)
            .child(chart)
            .into_any_element(),
    ]
}

fn bars() -> BarChart<Month, SharedString, f64> {
    BarChart::new(months())
        .id("bars")
        .band(|month: &Month| SharedString::from(month.name))
        .value(|month: &Month| month.sales)
}

/// The id of the tooltip content of datum `ix`.
fn tip(ix: usize) -> (&'static str, usize) {
    ("tip", ix)
}

/// A bar chart whose tooltip content is an element under [`tip`] of its datum.
fn mount_bars(cx: &mut TestAppContext) -> AnyWindowHandle {
    mount(cx, WINDOW, |_, _: &mut Context<Fixture>| {
        in_box(bars().tooltip_content(|month: &Month, _, _| {
            div().id(tip(month.ix)).test_support().child(month.name)
        }))
    })
}

fn frame(cx: &mut TestAppContext, window: AnyWindowHandle) {
    on(cx, window, |window, cx| window.render_frame(cx));
}

/// Lets every transition a chart has started run out, and draws.
fn settle(cx: &mut TestAppContext, window: AnyWindowHandle) {
    frame(cx, window);
    cx.executor().advance_clock(Duration::from_secs(2));
    frame(cx, window);
    frame(cx, window);
}

fn chart_bounds(cx: &mut TestAppContext, window: AnyWindowHandle) -> Bounds<Pixels> {
    on(cx, window, |window, _| bounds_of(window, "chart"))
}

/// Moves the pointer to `fraction` of the way across and down the chart.
fn hover(cx: &mut TestAppContext, window: AnyWindowHandle, fraction: (f32, f32)) {
    let bounds = chart_bounds(cx, window);
    let position = point(
        bounds.left() + bounds.size.width * fraction.0,
        bounds.top() + bounds.size.height * fraction.1,
    );
    on(cx, window, |window, cx| {
        window.pointer_move(position, None, cx)
    });
    settle(cx, window);
}

/// Moves the pointer off the chart.
fn leave(cx: &mut TestAppContext, window: AnyWindowHandle) {
    on(cx, window, |window, cx| {
        window.pointer_move(point(px(1.), px(1.)), None, cx)
    });
    settle(cx, window);
}

/// The data whose tooltip the last frame drew.
fn tips(cx: &mut TestAppContext, window: AnyWindowHandle) -> Vec<usize> {
    on(cx, window, |window, _| {
        (0..months().len())
            .filter(|ix| window.try_find(tip(*ix)).is_some())
            .collect()
    })
}

/// How far across the chart the middle of band `ix` of four is.
fn band(ix: usize) -> f32 {
    (ix as f32 + 0.5) / 4.
}

fn change(cx: &mut TestAppContext, window: AnyWindowHandle, appearance: FluentAppearance) {
    cx.update(|cx| FluentTheme::change(appearance, cx));
    settle(cx, window);
}

/// A ramp no published theme uses.
fn sentinel_ramp() -> BrandRamp {
    let mut ramp = BrandRamp::web();
    for (step, slot) in [
        &mut ramp.slot_10,
        &mut ramp.slot_20,
        &mut ramp.slot_30,
        &mut ramp.slot_40,
        &mut ramp.slot_50,
        &mut ramp.slot_60,
        &mut ramp.slot_70,
        &mut ramp.slot_80,
        &mut ramp.slot_90,
        &mut ramp.slot_100,
        &mut ramp.slot_110,
        &mut ramp.slot_120,
        &mut ramp.slot_130,
        &mut ramp.slot_140,
        &mut ramp.slot_150,
        &mut ramp.slot_160,
    ]
    .into_iter()
    .enumerate()
    {
        *slot = hsla(0.33, 1., 0.05 + step as f32 * 0.05, 1.);
    }
    ramp
}

#[gpui_kit::test]
fn hovering_a_bar_shows_the_tooltip_of_its_datum(cx: &mut TestAppContext) {
    let window = mount_bars(cx);
    settle(cx, window);
    assert_eq!(tips(cx, window), Vec::<usize>::new());

    hover(cx, window, (band(2), 0.5));
    assert_eq!(tips(cx, window), vec![2]);

    hover(cx, window, (band(0), 0.5));
    assert_eq!(tips(cx, window), vec![0]);

    // Between two bars the nearer one is hovered: there is no dead gap.
    hover(cx, window, (band(3) - 0.1, 0.2));
    assert_eq!(tips(cx, window), vec![3]);
}

#[gpui_kit::test]
fn the_tooltip_goes_when_the_pointer_leaves(cx: &mut TestAppContext) {
    let window = mount_bars(cx);
    hover(cx, window, (band(1), 0.5));
    assert_eq!(tips(cx, window), vec![1]);

    leave(cx, window);
    assert_eq!(tips(cx, window), Vec::<usize>::new());
}

#[gpui_kit::test]
fn a_chart_that_is_not_interactive_has_no_tooltip(cx: &mut TestAppContext) {
    let window = mount(cx, WINDOW, |_, _: &mut Context<Fixture>| {
        in_box(
            bars()
                .interactive(false)
                .tooltip_content(|month: &Month, _, _| {
                    div().id(tip(month.ix)).test_support().child(month.name)
                }),
        )
    });
    hover(cx, window, (band(1), 0.5));
    assert_eq!(tips(cx, window), Vec::<usize>::new());
}

#[gpui_kit::test]
fn a_line_chart_reads_the_point_under_the_pointer(cx: &mut TestAppContext) {
    let seen: Rc<RefCell<Vec<usize>>> = Rc::default();
    let window = mount(cx, WINDOW, {
        let seen = seen.clone();
        move |_, _: &mut Context<Fixture>| {
            let seen = seen.clone();
            in_box(
                LineChart::new(months())
                    .id("line")
                    .x(|month: &Month| SharedString::from(month.name))
                    .y(|month: &Month| month.sales)
                    .tooltip_title(move |month: &Month| {
                        seen.borrow_mut().push(month.ix);
                        month.name.into()
                    }),
            )
        }
    });
    settle(cx, window);
    assert!(seen.borrow().is_empty(), "no tooltip before the pointer");

    // A line's points run from one edge of the plot to the other.
    hover(cx, window, (0.02, 0.5));
    assert_eq!(seen.borrow().last(), Some(&0));
    hover(cx, window, (0.98, 0.5));
    assert_eq!(seen.borrow().last(), Some(&3));
    hover(cx, window, (0.34, 0.5));
    assert_eq!(seen.borrow().last(), Some(&1));
}

#[gpui_kit::test]
fn a_pie_reads_the_slice_under_the_pointer(cx: &mut TestAppContext) {
    let seen: Rc<RefCell<Vec<usize>>> = Rc::default();
    let window = mount(cx, WINDOW, {
        let seen = seen.clone();
        move |_, _: &mut Context<Fixture>| {
            let seen = seen.clone();
            in_box(
                PieChart::new(months())
                    .id("pie")
                    // Four equal slices: one a quadrant.
                    .value(|_: &Month| 1.)
                    .tooltip_name(move |month: &Month| {
                        seen.borrow_mut().push(month.ix);
                        month.name.into()
                    }),
            )
        }
    });
    settle(cx, window);
    assert!(seen.borrow().is_empty(), "no tooltip before the pointer");

    // The pie is a circle in the middle of its box, as wide as the box is
    // tall: a point a fifth of the height from the middle is in a quadrant.
    let across = 0.2 * CHART.height / CHART.width;
    let mut slices = BTreeSet::new();
    for (x, y) in [(1., -1.), (1., 1.), (-1., 1.), (-1., -1.)] {
        hover(cx, window, (0.5 + across * x, 0.5 + 0.2 * y));
        slices.insert(*seen.borrow().last().expect("the slice was read"));
    }
    assert_eq!(
        slices.into_iter().collect::<Vec<_>>(),
        vec![0, 1, 2, 3],
        "each quadrant is its own slice"
    );
}

/// The fills of the four bars, which are the four tallest boxes in the chart
/// that are not as wide as it.
fn bar_fills(cx: &mut TestAppContext, window: AnyWindowHandle) -> Vec<Background> {
    let bounds = chart_bounds(cx, window);
    on(cx, window, |window, _| {
        common::distinct_boxes(painted_boxes_within(window, bounds))
            .into_iter()
            .filter(|painted| {
                painted.bounds.size.width > px(8.)
                    && painted.bounds.size.width < bounds.size.width / 4.
                    && painted.bounds.size.height > px(40.)
            })
            .map(|painted| painted.background)
            .collect()
    })
}

#[gpui_kit::test]
fn bars_are_the_first_series_colour_and_follow_the_theme(cx: &mut TestAppContext) {
    let window = mount(cx, WINDOW, |_, _: &mut Context<Fixture>| in_box(bars()));
    for appearance in THEMES {
        change(cx, window, appearance);
        let expected: Background = cx
            .update(|cx| {
                assert_eq!(
                    series_color(0, cx),
                    cx.fluent().colors.compound_brand_background
                );
                series_color(0, cx)
            })
            .into();
        assert_eq!(
            bar_fills(cx, window),
            vec![expected; 4],
            "{appearance:?}: four bars in the first series colour"
        );
    }
}

#[gpui_kit::test]
fn bars_follow_a_change_of_brand(cx: &mut TestAppContext) {
    let window = mount(cx, WINDOW, |_, _: &mut Context<Fixture>| in_box(bars()));
    settle(cx, window);
    let before = bar_fills(cx, window);

    cx.update(|cx| FluentTheme::change_brand(sentinel_ramp(), cx));
    settle(cx, window);
    let brand: Background = cx
        .update(|cx| cx.fluent().colors.compound_brand_background)
        .into();
    let after = bar_fills(cx, window);
    assert_eq!(after, vec![brand; 4]);
    assert_ne!(after, before, "the sentinel ramp is not Microsoft's blue");
}

#[gpui_kit::test]
fn the_tooltip_is_drawn_as_fluents_surface(cx: &mut TestAppContext) {
    let window = mount(cx, WINDOW, |_, _: &mut Context<Fixture>| {
        in_box(bars().name("Sales"))
    });
    for appearance in THEMES {
        change(cx, window, appearance);
        hover(cx, window, (band(1), 0.5));
        let (surface, radius, swatch, swatch_radius) = cx.update(|cx| {
            let theme = cx.fluent();
            (
                theme.colors.neutral_background_1,
                theme.radius.medium,
                series_color(0, cx),
                theme.radius.medium / 2.,
            )
        });
        on(cx, window, |window, _| {
            let boxes = painted_boxes(window);
            assert!(
                boxes.iter().any(|painted| painted.has_background(surface)
                    && painted.has_uniform_radius(radius)
                    && painted.bounds.size.width >= px(150.)),
                "{appearance:?}: the tooltip's box is colorNeutralBackground1 at the medium radius"
            );
            assert!(
                boxes.iter().any(|painted| painted.has_background(swatch)
                    && painted.has_uniform_radius(swatch_radius)
                    && painted.bounds.size.width == px(8.)),
                "{appearance:?}: the row's swatch is the series colour"
            );
        });
        leave(cx, window);
    }
}

#[gpui_kit::test]
fn chart_mode_tracks_the_custom_high_contrast_canvas(cx: &mut TestAppContext) {
    let window = mount(cx, WINDOW, |_, _: &mut Context<Fixture>| in_box(bars()));
    change(cx, window, FluentAppearance::HighContrast);
    cx.update(|cx| {
        assert_eq!(UpstreamTheme::global(cx).mode, ThemeMode::Dark);
        let palette = fluent_theme::ContrastPalette {
            canvas: gpui_kit::rgb(0xfffce8).into(),
            text: gpui_kit::rgb(0x171717).into(),
            highlight: gpui_kit::rgb(0x422080).into(),
            link: gpui_kit::rgb(0x002991).into(),
            disabled: gpui_kit::rgb(0x545454).into(),
        };
        FluentTheme::update(|theme| theme.set_contrast_palette(Some(palette)), cx);
    });
    settle(cx, window);
    cx.update(|cx| {
        let upstream = UpstreamTheme::global(cx);
        assert_eq!(upstream.mode, ThemeMode::Light);
        assert_eq!(upstream.background, cx.fluent().colors.neutral_background_1);
    });
}

#[gpui_kit::test]
fn upstreams_theme_is_a_projection_of_fluents_and_bases_is_untouched(cx: &mut TestAppContext) {
    let window = mount(cx, WINDOW, |_, _: &mut Context<Fixture>| in_box(bars()));
    for appearance in THEMES {
        change(cx, window, appearance);
        cx.update(|cx| {
            let fluent = cx.fluent().clone();
            let c = &fluent.colors;
            let upstream = UpstreamTheme::global(cx);
            assert_eq!(upstream.background, c.neutral_background_1);
            assert_eq!(upstream.foreground, c.neutral_foreground_1);
            assert_eq!(upstream.muted_foreground, c.neutral_foreground_2);
            assert_eq!(upstream.border, c.neutral_stroke_1);
            assert_eq!(upstream.chart_grid, c.neutral_stroke_2);
            assert_eq!(upstream.popover, c.neutral_background_1);
            assert_eq!(upstream.popover_foreground, c.neutral_foreground_1);
            assert_eq!(upstream.chart_2, c.compound_brand_background);
            assert_eq!(upstream.chart_bullish, bullish_color(cx));
            assert_eq!(upstream.chart_bearish, bearish_color(cx));
            assert_eq!(upstream.radius, fluent.radius.medium);
            assert_eq!(upstream.font_family, fluent.font_family);

            // Base's theme is still the Fluent projection: installing
            // upstream's theme did not replace it.
            let base = gpui_kit::base::Theme::global(cx);
            assert_eq!(base.tokens.colors.primary, c.brand_background);
            assert_eq!(base.tokens.colors.border, c.neutral_stroke_1);
            assert_eq!(base.tokens.radius.md, fluent.radius.medium);
        });
    }
}

#[gpui_kit::test]
fn the_series_colours_are_apart_in_every_theme(cx: &mut TestAppContext) {
    let window = mount(cx, WINDOW, |_, _: &mut Context<Fixture>| in_box(bars()));
    let distinct = |colors: Vec<Hsla>| {
        let mut seen: Vec<Hsla> = Vec::new();
        for color in colors {
            if !seen.contains(&color) {
                seen.push(color);
            }
        }
        seen.len()
    };
    for appearance in [FluentAppearance::Light, FluentAppearance::Dark] {
        change(cx, window, appearance);
        cx.update(|cx| {
            let colors: Vec<Hsla> = (0..SERIES_COLORS).map(|ix| series_color(ix, cx)).collect();
            assert_eq!(distinct(colors), SERIES_COLORS, "{appearance:?}");
            assert_eq!(series_color(SERIES_COLORS, cx), series_color(0, cx));
            for ix in 0..SERIES_COLORS * 2 {
                assert_eq!(
                    series_fill(ix, cx),
                    Background::from(series_color(ix, cx)),
                    "{appearance:?}: every fill is solid"
                );
            }
        });
    }

    change(cx, window, FluentAppearance::HighContrast);
    cx.update(|cx| {
        let colors: Vec<Hsla> = (0..SERIES_COLORS).map(|ix| series_color(ix, cx)).collect();
        assert_eq!(distinct(colors), HIGH_CONTRAST_SERIES_COLORS);
        // The colours repeat after three, and the fills of the second three
        // are hatched, so six fills are apart.
        let fills: Vec<Background> = (0..HIGH_CONTRAST_SERIES_COLORS * 2)
            .map(|ix| series_fill(ix, cx))
            .collect();
        for (ix, fill) in fills.iter().enumerate() {
            for other in &fills[..ix] {
                assert_ne!(fill, other, "fill {ix} repeats an earlier one");
            }
        }
    });
}

#[gpui_kit::test]
fn a_named_chart_is_an_image_and_an_unnamed_one_is_not_in_the_tree(cx: &mut TestAppContext) {
    let window = mount(cx, WINDOW, |_, _: &mut Context<Fixture>| {
        in_box(bars().accessibility_label("Sales by month"))
    });
    assert_eq!(images_in_tree(cx, window), ["Sales by month"]);

    let window = mount(cx, WINDOW, |_, _: &mut Context<Fixture>| in_box(bars()));
    assert_eq!(images_in_tree(cx, window), Vec::<String>::new());
}

/// The names of the images in the accessibility tree GPUI builds once
/// assistive technology has connected. A chart is not an element Base makes
/// observable, so its node is read from the tree itself.
fn images_in_tree(cx: &mut TestAppContext, window: AnyWindowHandle) -> Vec<String> {
    VisualTestContext::from_window(window, cx).simulate_accessibility_activation();
    let tree = on(cx, window, |window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
        window
            .debug_a11y_tree_json()
            .expect("an accessibility tree once assistive technology is connected")
    });
    let tree: serde_json::Value = serde_json::from_str(&tree).expect("the tree is JSON");
    let mut names = Vec::new();
    let mut pending = vec![&tree];
    while let Some(value) = pending.pop() {
        match value {
            serde_json::Value::Object(node) => {
                if let Some(aria) = node.get("aria")
                    && aria.get("role").and_then(|role| role.as_str()) == Some("Image")
                {
                    names.push(
                        aria.get("label")
                            .and_then(|label| label.as_str())
                            .unwrap_or_default()
                            .to_owned(),
                    );
                }
                pending.extend(node.values());
            }
            serde_json::Value::Array(items) => pending.extend(items),
            _ => {}
        }
    }
    names
}

#[gpui_kit::test]
fn a_legend_is_a_list_of_its_series_with_swatches_from_the_theme(cx: &mut TestAppContext) {
    let window = mount(cx, WINDOW, |_, cx: &mut Context<Fixture>| {
        vec![
            Legend::new("legend")
                .item(LegendItem::new("Design", series_color(0, cx)))
                .items([LegendItem::new("Build", series_color(1, cx)).value("12")])
                .into_any_element(),
        ]
    });
    for appearance in THEMES {
        change(cx, window, appearance);
        let (first, second, swatch, radius) = cx.update(|cx| {
            let theme = cx.fluent();
            (
                series_color(0, cx),
                series_color(1, cx),
                LEGEND_SWATCH_SIZE,
                theme.radius.small,
            )
        });
        on(cx, window, |window, _| {
            let legend = window.find("legend");
            assert_eq!(legend.role(), Some(Role::List));
            assert_eq!(legend.label(), Some("Legend"));

            let items = window.find_all_by_role(Role::ListItem);
            assert_eq!(
                items.iter().map(|item| item.label()).collect::<Vec<_>>(),
                vec![Some("Design"), Some("Build, 12")]
            );

            for (ix, color) in [first, second].into_iter().enumerate() {
                let bounds = bounds_of(window, (part::SWATCH, ix));
                assert_eq!(bounds.size, size(swatch, swatch), "{appearance:?}");
                assert!(
                    painted_boxes(window).into_iter().any(|painted| {
                        painted.bounds == bounds
                            && painted.has_background(color)
                            && painted.has_uniform_radius(radius)
                    }),
                    "{appearance:?}: swatch {ix} is its series colour at the small radius"
                );
            }
        });
    }
}

// AccessKit counts places from 0, and the platforms add one; they read the
// set's size from the entry's container, never from the entry.
#[gpui_kit::test]
fn a_screen_reader_hears_each_entrys_place_in_the_legend(cx: &mut TestAppContext) {
    let window = mount(cx, WINDOW, |_, cx: &mut Context<Fixture>| {
        vec![
            Legend::new("legend")
                .items(
                    ["Design", "Build", "Test"]
                        .into_iter()
                        .enumerate()
                        .map(|(ix, label)| LegendItem::new(label, series_color(ix, cx))),
                )
                .into_any_element(),
        ]
    });
    let nodes = announced(cx, window);
    assert_eq!(
        announced_node(&nodes, "legend")["size_of_set"].as_u64(),
        Some(3)
    );
    let mut places: Vec<(String, Option<u64>)> = nodes
        .iter()
        .filter(|(_, aria)| aria["role"] == "ListItem")
        .map(|(_, aria)| {
            (
                aria["label"].as_str().unwrap_or_default().to_string(),
                aria["position_in_set"].as_u64(),
            )
        })
        .collect();
    places.sort_by_key(|(_, place)| *place);
    assert_eq!(
        places,
        [
            ("Design".to_string(), Some(0)),
            ("Build".to_string(), Some(1)),
            ("Test".to_string(), Some(2)),
        ]
    );
}

#[gpui_kit::test]
fn with_reduced_motion_a_chart_is_whole_in_its_first_frame(cx: &mut TestAppContext) {
    cx.update(|cx| set_reduce_motion_preference(ReduceMotionPreference::Reduce, cx));
    let window = mount(cx, WINDOW, |_, _: &mut Context<Fixture>| in_box(bars()));
    frame(cx, window);
    let first = bar_fills(cx, window).len();
    let bounds = chart_bounds(cx, window);
    let tallest = on(cx, window, |window, _| {
        painted_boxes_within(window, bounds)
            .into_iter()
            .map(|painted| painted.bounds.size.height)
            .fold(px(0.), |tallest, height| tallest.max(height))
    });
    settle(cx, window);
    let settled = on(cx, window, |window, _| {
        painted_boxes_within(window, bounds)
            .into_iter()
            .map(|painted| painted.bounds.size.height)
            .fold(px(0.), |tallest, height| tallest.max(height))
    });
    assert_eq!(first, 4, "all four bars are drawn at once");
    assert_eq!(tallest, settled, "and at their full height");
}

/// WCAG 2.1 relative luminance of an opaque sRGB colour.
fn relative_luminance(color: Hsla) -> f32 {
    let rgba = gpui_kit::Rgba::from(color);
    let linear = |channel: f32| {
        if channel <= 0.03928 {
            channel / 12.92
        } else {
            ((channel + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(rgba.r) + 0.7152 * linear(rgba.g) + 0.0722 * linear(rgba.b)
}

/// WCAG 2.1 contrast ratio between two opaque colours (1.0..=21.0).
fn contrast_ratio(a: Hsla, b: Hsla) -> f32 {
    let l1 = relative_luminance(a);
    let l2 = relative_luminance(b);
    let (light, dark) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
    (light + 0.05) / (dark + 0.05)
}

#[gpui_kit::test]
fn every_series_colour_meets_contrast_in_light_dark_and_high_contrast(cx: &mut TestAppContext) {
    let window = mount(cx, WINDOW, |_, _: &mut Context<Fixture>| in_box(bars()));
    for appearance in [FluentAppearance::Light, FluentAppearance::Dark] {
        change(cx, window, appearance);
        cx.update(|cx| {
            let colors = &cx.fluent().colors;
            for ix in 0..SERIES_COLORS {
                let swatch = series_color(ix, cx);
                for (surface_name, surface) in [
                    ("neutral_background_1", colors.neutral_background_1),
                    ("neutral_background_2", colors.neutral_background_2),
                ] {
                    let ratio = contrast_ratio(swatch, surface);
                    assert!(
                        ratio >= 3.0,
                        "{appearance:?}: series {ix} has {ratio:.2}:1 contrast on {surface_name}, below WCAG 3:1"
                    );
                }
            }
        });
    }

    change(cx, window, FluentAppearance::HighContrast);
    cx.update(|cx| {
        let surface = cx.fluent().colors.neutral_background_1;
        for ix in 0..HIGH_CONTRAST_SERIES_COLORS {
            let swatch = series_color(ix, cx);
            let ratio = contrast_ratio(swatch, surface);
            assert!(
                ratio >= 7.0,
                "HighContrast: series {ix} has {ratio:.2}:1 contrast on canvas"
            );
        }
    });
}

#[gpui_kit::test]
fn candlestick_colours_meet_contrast_and_stay_apart_in_high_contrast(cx: &mut TestAppContext) {
    let window = mount(cx, WINDOW, |_, _: &mut Context<Fixture>| in_box(bars()));
    for appearance in THEMES {
        change(cx, window, appearance);
        cx.update(|cx| {
            let upstream = UpstreamTheme::global(cx);
            let surface = cx.fluent().colors.neutral_background_1;
            let bullish_ratio = contrast_ratio(upstream.chart_bullish, surface);
            let bearish_ratio = contrast_ratio(upstream.chart_bearish, surface);
            assert!(
                bullish_ratio >= 3.0,
                "{appearance:?}: chart_bullish has {bullish_ratio:.2}:1 contrast, below 3:1"
            );
            assert!(
                bearish_ratio >= 3.0,
                "{appearance:?}: chart_bearish has {bearish_ratio:.2}:1 contrast, below 3:1"
            );
            assert_ne!(
                upstream.chart_bullish, upstream.chart_bearish,
                "{appearance:?}: bullish and bearish candles must be distinguishable"
            );
        });
    }
}

#[gpui_kit::test]
fn area_fill_is_translucent_in_light_and_dark_and_hatched_in_high_contrast(
    cx: &mut TestAppContext,
) {
    let window = mount(cx, WINDOW, |_, _: &mut Context<Fixture>| in_box(bars()));
    for appearance in [FluentAppearance::Light, FluentAppearance::Dark] {
        change(cx, window, appearance);
        cx.update(|cx| {
            for ix in 0..SERIES_COLORS {
                let fill = area_fill(ix, cx);
                let base = series_color(ix, cx);
                assert_ne!(
                    fill,
                    Background::from(base),
                    "{appearance:?}: area fill should be softer than the solid stroke"
                );
                assert_eq!(fill, Background::from(base.opacity(0.3)));
            }
        });
    }

    change(cx, window, FluentAppearance::HighContrast);
    cx.update(|cx| {
        let fills: Vec<Background> = (0..HIGH_CONTRAST_SERIES_COLORS * 2)
            .map(|ix| area_fill(ix, cx))
            .collect();
        for (ix, fill) in fills.iter().enumerate() {
            let base = series_color(ix, cx);
            assert_ne!(
                *fill,
                Background::from(base.opacity(0.3)),
                "HC area fill must never dim an ink with raw alpha"
            );
            assert_ne!(
                *fill,
                Background::from(base),
                "HC area fill must be hatched so the curve and grid stay legible"
            );
            for other in &fills[..ix] {
                assert_ne!(fill, other, "HC area fill {ix} repeats an earlier one");
            }
        }
    });
}

#[gpui_kit::test]
fn legend_shapes_render_square_line_and_circle_swatches(cx: &mut TestAppContext) {
    let window = mount(cx, WINDOW, |_, cx: &mut Context<Fixture>| {
        vec![
            Legend::new("shaped-legend")
                .item(LegendItem::new("Bars", series_color(0, cx)).shape(LegendShape::Square))
                .item(LegendItem::new("Trend", series_color(1, cx)).shape(LegendShape::Line))
                .item(LegendItem::new("Points", series_color(2, cx)).shape(LegendShape::Circle))
                .into_any_element(),
        ]
    });
    settle(cx, window);
    let (line_h, radius_small) = cx.update(|cx| {
        let t = cx.fluent();
        (t.stroke.thick, t.radius.small)
    });
    on(cx, window, |window, _| {
        let sq = bounds_of(window, (part::SWATCH, 0usize));
        let ln = bounds_of(window, (part::SWATCH, 1usize));
        let ci = bounds_of(window, (part::SWATCH, 2usize));
        assert_eq!(sq.size, size(LEGEND_SWATCH_SIZE, LEGEND_SWATCH_SIZE));
        assert_eq!(ln.size, size(LEGEND_SWATCH_SIZE, line_h));
        assert_eq!(ci.size, size(LEGEND_SWATCH_SIZE, LEGEND_SWATCH_SIZE));

        let boxes = painted_boxes(window);
        assert!(
            boxes
                .iter()
                .any(|p| p.bounds == sq && p.has_uniform_radius(radius_small)),
            "square swatch uses radius.small"
        );
        // GPUI clamps `radius.circular` to half the box's shortest side.
        assert!(
            boxes
                .iter()
                .any(|p| p.bounds == ci && p.has_uniform_radius(LEGEND_SWATCH_SIZE / 2.)),
            "circle swatch is rounded to a full circle"
        );
    });
}

#[gpui_kit::test]
fn stacked_bar_chart_sizes_segments_exposes_a11y_and_renders_benchmark(cx: &mut TestAppContext) {
    let window = mount(cx, WINDOW, |_, cx: &mut Context<Fixture>| {
        vec![
            div()
                .w(px(400.))
                .child(
                    StackedBarChart::new("storage")
                        .title("Storage")
                        .summary("75 / 100 GB")
                        .total(100.)
                        .benchmark(80.)
                        .accessibility_label("Storage usage")
                        .segment(
                            StackedBarSegment::new("Documents", 50., series_fill(0, cx))
                                .value_label("50 GB"),
                        )
                        .segment(
                            StackedBarSegment::new("Media", 25., series_fill(1, cx))
                                .value_label("25 GB"),
                        ),
                )
                .into_any_element(),
        ]
    });
    for appearance in THEMES {
        change(cx, window, appearance);
        on(cx, window, |window, _| {
            let legend = window.find((gpui_kit::ElementId::from("storage"), "legend"));
            assert_eq!(legend.role(), Some(Role::List));
            assert_eq!(legend.label(), Some("Storage usage"));

            let seg0 = bounds_of(window, (part::SEGMENT, 0usize));
            let seg1 = bounds_of(window, (part::SEGMENT, 1usize));
            assert!(
                seg0.size.width > seg1.size.width * 1.8 && seg0.size.width < seg1.size.width * 2.2,
                "{appearance:?}: 50 GB segment should be about twice the 25 GB segment ({:?} vs {:?})",
                seg0.size.width,
                seg1.size.width
            );

            let bench = bounds_of(window, part::BENCHMARK);
            assert!(
                bench.left() > seg1.right(),
                "{appearance:?}: 80% benchmark should sit past the 75% filled bar"
            );

            let items = window.find_all_by_role(Role::ListItem);
            assert!(
                items
                    .iter()
                    .any(|item| item.label() == Some("Documents, 50 GB (50%)")),
                "{appearance:?}: segment 0 is announced with value and percentage"
            );
        });
    }
}

#[gpui_kit::test]
fn stacked_bar_chart_announces_each_part_once_with_accessible_legend(cx: &mut TestAppContext) {
    let with_legend = mount(cx, WINDOW, |_, cx: &mut Context<Fixture>| {
        vec![
            div()
                .w(px(400.))
                .child(
                    StackedBarChart::new("storage")
                        .total(100.)
                        .accessibility_label("Storage usage")
                        .segment(
                            StackedBarSegment::new("Documents", 50., series_fill(0, cx))
                                .value_label("50 GB"),
                        )
                        .segment(
                            StackedBarSegment::new("Media", 25., series_fill(1, cx))
                                .value_label("25 GB"),
                        ),
                )
                .into_any_element(),
        ]
    });
    for appearance in THEMES {
        change(cx, with_legend, appearance);
        on(cx, with_legend, |window, _| {
            let lists = window.find_all_by_role(Role::List);
            assert_eq!(
                lists.len(),
                1,
                "{appearance:?}: with the legend on, only one List is exposed"
            );
            let legend = window.find((gpui_kit::ElementId::from("storage"), "legend"));
            assert_eq!(legend.role(), Some(Role::List));
            assert_eq!(legend.label(), Some("Storage usage"));
            assert_eq!(
                window.find(part::TRACK).role(),
                None,
                "{appearance:?}: the bar track is visual only while the legend carries the list"
            );
            assert_eq!(window.find((part::SEGMENT, 0usize)).role(), None);

            let items: Vec<_> = window
                .find_all_by_role(Role::ListItem)
                .into_iter()
                .filter_map(|item| item.label().map(str::to_owned))
                .collect();
            assert_eq!(
                items,
                vec!["Documents, 50 GB (50%)", "Media, 25 GB (25%)"],
                "{appearance:?}: each part is announced once, with value and share"
            );
        });
    }

    let without_legend = mount(cx, WINDOW, |_, cx: &mut Context<Fixture>| {
        vec![
            div()
                .w(px(400.))
                .child(
                    StackedBarChart::new("storage-bar-only")
                        .total(100.)
                        .show_legend(false)
                        .accessibility_label("Storage usage")
                        .segment(
                            StackedBarSegment::new("Documents", 50., series_fill(0, cx))
                                .value_label("50 GB"),
                        )
                        .segment(
                            StackedBarSegment::new("Media", 25., series_fill(1, cx))
                                .value_label("25 GB"),
                        ),
                )
                .into_any_element(),
        ]
    });
    settle(cx, without_legend);
    on(cx, without_legend, |window, _| {
        let lists = window.find_all_by_role(Role::List);
        assert_eq!(lists.len(), 1);
        let track = window.find(part::TRACK);
        assert_eq!(track.role(), Some(Role::List));
        assert_eq!(track.label(), Some("Storage usage"));
        assert!(
            window
                .try_find((gpui_kit::ElementId::from("storage-bar-only"), "legend"))
                .is_none()
        );
        let items: Vec<_> = window
            .find_all_by_role(Role::ListItem)
            .into_iter()
            .filter_map(|item| item.label().map(str::to_owned))
            .collect();
        assert_eq!(items, vec!["Documents, 50 GB (50%)", "Media, 25 GB (25%)"]);
    });
}

#[gpui_kit::test]
fn sparkline_and_gauge_chart_render_across_themes_with_accessibility(cx: &mut TestAppContext) {
    let window = mount(cx, WINDOW, |_, cx: &mut Context<Fixture>| {
        vec![
            div()
                .flex()
                .flex_col()
                .gap(px(16.))
                .child(
                    div().w(px(160.)).h(px(40.)).child(
                        Sparkline::new("spark", [12., 18., 15., 26., 22., 34.])
                            .area(true)
                            .accessibility_label("Weekly trend, rising to 34"),
                    ),
                )
                .child(
                    div().w(px(224.)).h(px(144.)).child(
                        GaugeChart::new("gauge", 72.)
                            .range(0., 100.)
                            .value_label("72%")
                            .sublabel("On track")
                            .range_labels("0%", "100%")
                            .segment(GaugeSegment::new("Low", 40., series_color(0, cx)))
                            .segment(GaugeSegment::new("Target", 40., series_color(1, cx)))
                            .segment(GaugeSegment::new("High", 20., series_color(2, cx)))
                            .accessibility_label("Sprint completion"),
                    ),
                )
                .into_any_element(),
        ]
    });
    for appearance in THEMES {
        change(cx, window, appearance);
        on(cx, window, |window, _| {
            let spark = window.find("spark");
            assert_eq!(spark.role(), Some(Role::Image));
            assert_eq!(spark.label(), Some("Weekly trend, rising to 34"));

            let gauge = window.find("gauge");
            assert_eq!(gauge.role(), Some(Role::ProgressIndicator));
            assert_eq!(gauge.label(), Some("Sprint completion"));
            let announced = gauge.value().unwrap_or_default();
            assert!(
                announced.contains("Target"),
                "{appearance:?}: the announced value names the zone the needle sits in ({announced:?})"
            );
            assert!(
                announced.contains("On track"),
                "{appearance:?}: the announced value keeps the sublabel ({announced:?})"
            );
            let zones = window.find_all_by_role(Role::ListItem);
            for zone in ["Low", "Target", "High"] {
                assert!(
                    zones.iter().any(|item| item.label() == Some(zone)),
                    "{appearance:?}: zone {zone} is named in the legend"
                );
            }
            assert!(
                bounds_of(window, part::GAUGE_ARC).size.height > px(60.),
                "{appearance:?}: gauge arc box has non-trivial height"
            );
        });
    }
}

#[gpui_kit::test]
fn gauge_chart_legend_is_sibling_of_progress_indicator_and_skips_empty_zones(
    cx: &mut TestAppContext,
) {
    let window = mount(cx, WINDOW, |_, cx: &mut Context<Fixture>| {
        vec![
            div()
                .w(px(260.))
                .h(px(180.))
                .child(
                    GaugeChart::new("gauge-zones", 72.)
                        .range(0., 100.)
                        .value_label("72%")
                        .sublabel("On track")
                        .range_labels("0%", "100%")
                        .segment(GaugeSegment::new("Empty", 0., series_color(3, cx)))
                        .segment(GaugeSegment::new("Low", 40., series_color(0, cx)))
                        .segment(GaugeSegment::new("Target", 40., series_color(1, cx)))
                        .segment(GaugeSegment::new("High", 20., series_color(2, cx)))
                        .accessibility_label("Sprint completion"),
                )
                .into_any_element(),
        ]
    });
    settle(cx, window);
    let expected_gap = cx.update(|cx| cx.fluent().spacing.vertical.s);
    on(cx, window, |window, _| {
        let gauge = window.find("gauge-zones");
        assert_eq!(gauge.role(), Some(Role::ProgressIndicator));

        let legend = window.find((gpui_kit::ElementId::from("gauge-zones"), "legend"));
        assert_eq!(legend.role(), Some(Role::List));
        assert!(
            !legend
                .path()
                .iter()
                .any(|id| *id == gpui_kit::ElementId::from("gauge-zones")),
            "Legend must be a sibling of Role::ProgressIndicator, not nested inside it: {:?}",
            legend.path()
        );

        let gap = legend.bounds().top() - gauge.bounds().bottom();
        assert!(
            (gap - expected_gap).abs() <= px(0.5),
            "parent should separate the gauge and its legend by spacing.vertical.s ({expected_gap:?}), got {gap:?}"
        );

        let items: Vec<_> = window
            .find_all_by_role(Role::ListItem)
            .into_iter()
            .filter_map(|item| item.label().map(str::to_owned))
            .collect();
        assert_eq!(items, vec!["Low", "Target", "High"]);
    });

    // `show_legend(false)` omits the legend while keeping the zone in the
    // announced value; empty zone labels are never spliced as `, `.
    let hidden = mount(cx, WINDOW, |_, cx: &mut Context<Fixture>| {
        vec![
            div()
                .flex()
                .flex_col()
                .gap(px(16.))
                .child(
                    div().w(px(224.)).h(px(144.)).child(
                        GaugeChart::new("gauge-no-legend", 72.)
                            .range(0., 100.)
                            .value_label("72%")
                            .segment(GaugeSegment::new("Low", 40., series_color(0, cx)))
                            .segment(GaugeSegment::new("Target", 40., series_color(1, cx)))
                            .segment(GaugeSegment::new("High", 20., series_color(2, cx)))
                            .show_legend(false)
                            .accessibility_label("Sprint completion"),
                    ),
                )
                .child(
                    div().w(px(224.)).h(px(144.)).child(
                        GaugeChart::new("gauge-blank-zone", 20.)
                            .range(0., 100.)
                            .value_label("20%")
                            .sublabel("Steady")
                            .segment(GaugeSegment::new("", 50., series_color(0, cx)))
                            .segment(GaugeSegment::new("High", 50., series_color(1, cx)))
                            .accessibility_label("Load"),
                    ),
                )
                .into_any_element(),
        ]
    });
    settle(cx, hidden);
    on(cx, hidden, |window, _| {
        let g = window.find("gauge-no-legend");
        assert_eq!(g.value(), Some("72%, Target"));
        assert!(
            window
                .try_find((gpui_kit::ElementId::from("gauge-no-legend"), "legend"))
                .is_none()
        );

        let blank = window.find("gauge-blank-zone");
        assert_eq!(blank.value(), Some("20%, Steady"));
        let items: Vec<_> = window
            .find_all_by_role(Role::ListItem)
            .into_iter()
            .filter_map(|item| item.label().map(str::to_owned))
            .collect();
        assert_eq!(items, vec!["High"]);
    });
}

#[gpui_kit::test]
fn rtl_mirrors_chart_legend_and_stacked_bar_header_while_keeping_plot_ltr(cx: &mut TestAppContext) {
    use gpui_kit::base::LayoutDirection;

    let measure = |cx: &mut TestAppContext, dir: LayoutDirection| {
        cx.update(|cx| LayoutDirection::set_global(dir, cx));
        let window = mount(cx, WINDOW, |_, cx: &mut Context<Fixture>| {
            vec![
                div()
                    .flex()
                    .flex_col()
                    .gap(px(16.))
                    .w(px(360.))
                    .child(
                        Legend::new("v-legend")
                            .vertical()
                            .w_full()
                            .item(LegendItem::new("Alpha", series_fill(0, cx)).value("40"))
                            .item(LegendItem::new("Beta", series_fill(1, cx)).value("20")),
                    )
                    .child(
                        StackedBarChart::new("storage")
                            .title("Storage")
                            .summary("60 / 100 GB")
                            .total(100.)
                            .segment(
                                StackedBarSegment::new("Alpha", 40., series_fill(0, cx))
                                    .value_label("40 GB"),
                            )
                            .segment(
                                StackedBarSegment::new("Beta", 20., series_fill(1, cx))
                                    .value_label("20 GB"),
                            ),
                    )
                    .into_any_element(),
            ]
        });
        settle(cx, window);
        on(cx, window, |window, _| {
            let v_legend = bounds_of(window, "v-legend");
            let v_item0 = window
                .within("v-legend")
                .find((part::ITEM, 0usize))
                .bounds();
            let v_swatch0 = window
                .within("v-legend")
                .find((part::SWATCH, 0usize))
                .bounds();

            let h_legend_id = (gpui_kit::ElementId::from("storage"), "legend");
            let h_item0 = window
                .within(h_legend_id.clone())
                .find((part::ITEM, 0usize))
                .bounds();
            let h_item1 = window
                .within(h_legend_id.clone())
                .find((part::ITEM, 1usize))
                .bounds();
            let h_swatch0 = window
                .within(h_legend_id)
                .find((part::SWATCH, 0usize))
                .bounds();

            let seg0 = window
                .within("storage")
                .find((part::SEGMENT, 0usize))
                .bounds();
            let seg1 = window
                .within("storage")
                .find((part::SEGMENT, 1usize))
                .bounds();

            let title = window.within("storage").find("title").bounds();
            let summary = window.within("storage").find("summary").bounds();

            (
                v_legend, v_item0, v_swatch0, h_item0, h_item1, h_swatch0, seg0, seg1, title,
                summary,
            )
        })
    };

    let (
        ltr_vl,
        ltr_vi0,
        ltr_vs0,
        ltr_hi0,
        ltr_hi1,
        ltr_hs0,
        ltr_seg0,
        ltr_seg1,
        ltr_title,
        ltr_summary,
    ) = measure(cx, LayoutDirection::Ltr);
    let (
        rtl_vl,
        rtl_vi0,
        rtl_vs0,
        rtl_hi0,
        rtl_hi1,
        rtl_hs0,
        rtl_seg0,
        rtl_seg1,
        rtl_title,
        rtl_summary,
    ) = measure(cx, LayoutDirection::Rtl);

    // Horizontal legend entries run left-to-right in LTR and right-to-left in RTL.
    assert!(ltr_hi0.right() <= ltr_hi1.left());
    assert!(
        rtl_hi1.right() <= rtl_hi0.left(),
        "horizontal Legend entries should flow right-to-left in RTL"
    );
    // Swatch leads the label (left in LTR, right in RTL).
    assert!(ltr_hs0.center().x < ltr_hi0.center().x);
    assert!(
        rtl_hs0.center().x > rtl_hi0.center().x,
        "Legend swatch should move to the right of its label in RTL"
    );

    // Vertical legend aligns items to the right edge in RTL, with swatch on the right.
    assert!(ltr_vs0.left() - ltr_vl.left() < ltr_vl.right() - ltr_vs0.right());
    assert!(
        rtl_vl.right() - rtl_vi0.right() < rtl_vi0.left() - rtl_vl.left(),
        "vertical Legend entries should align to the right edge in RTL"
    );
    assert!(ltr_vs0.center().x < ltr_vi0.center().x);
    assert!(
        rtl_vs0.center().x > rtl_vi0.center().x,
        "vertical Legend swatch should sit on the right of its label in RTL"
    );

    // StackedBarChart header swaps title and summary in RTL.
    assert!(ltr_title.right() <= ltr_summary.left());
    assert!(
        rtl_summary.right() <= rtl_title.left(),
        "StackedBarChart title should move to the right and summary to the left in RTL"
    );

    // Plot segments stay left-to-right (value axis is not mirrored).
    assert!(ltr_seg0.right() <= ltr_seg1.left());
    assert!(
        rtl_seg0.right() <= rtl_seg1.left(),
        "StackedBarChart plot segments should remain left-to-right in RTL"
    );

    cx.update(|cx| LayoutDirection::set_global(LayoutDirection::Ltr, cx));
}
