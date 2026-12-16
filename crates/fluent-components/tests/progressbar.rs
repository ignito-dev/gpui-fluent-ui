//! UI integration tests for [`fluent_components::ProgressBar`].

mod common;

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use common::{SMALL_WINDOW, bounds_of, mount, on, painted_boxes, reference};
use fluent_components::{
    FluentSize, ProgressBar, ProgressBarColor, ProgressBarShape, Sizable as _, progressbar::part,
};
use fluent_theme::{ActiveFluentTheme as _, FluentAppearance, FluentTheme};
use gpui_kit::base::{LayoutDirection, ReduceMotionPreference, set_reduce_motion_preference};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    AnyWindowHandle, Hsla, IntoElement as _, ParentElement as _, Pixels, Role, Styled as _,
    TestAppContext, div, px,
};

/// The width of the box the reference renders every bar in.
const BOX: Pixels = px(240.);

/// Mounts one bar, `"progress"`, in the reference's 240px box, with motion
/// allowed or not.
fn mount_bar(
    cx: &mut TestAppContext,
    reduce_motion: bool,
    build: impl Fn() -> ProgressBar + 'static,
) -> AnyWindowHandle {
    cx.update(|cx| {
        let preference = if reduce_motion {
            ReduceMotionPreference::Reduce
        } else {
            ReduceMotionPreference::Allow
        };
        set_reduce_motion_preference(preference, cx);
    });
    mount(cx, SMALL_WINDOW, move |_, _| {
        vec![div().w(BOX).child(build()).into_any_element()]
    })
}

/// Moves the clock on and draws the frames that are due.
fn advance(cx: &mut TestAppContext, window: AnyWindowHandle, by: Duration) {
    cx.executor().advance_clock(by);
    cx.run_until_parked();
    on(cx, window, |window, cx| window.render_frame(cx));
}

/// The bar's place and width along the track, from the track's start.
fn bar_along_track(cx: &mut TestAppContext, window: AnyWindowHandle) -> (Pixels, Pixels) {
    on(cx, window, |window, _| {
        let track = bounds_of(window, "progress");
        let bar = bounds_of(window, part::BAR);
        (bar.origin.x - track.origin.x, bar.size.width)
    })
}

#[gpui_kit::test]
fn a_bar_is_a_named_progress_indicator(cx: &mut TestAppContext) {
    let window = mount_bar(cx, true, || {
        ProgressBar::new("progress")
            .value(0.4)
            .accessibility_label("Uploading")
    });
    on(cx, window, |window, _| {
        let progress = window.find("progress");
        assert_eq!(progress.role(), Some(Role::ProgressIndicator));
        assert_eq!(progress.label(), Some("Uploading"));
    });
}

#[test]
fn the_value_is_a_fraction_of_the_maximum() {
    assert_eq!(ProgressBar::new("a").value(0.4).fraction(), Some(0.4));
    assert_eq!(
        ProgressBar::new("b").value(30.).max(120.).fraction(),
        Some(0.25)
    );
    // Out of range is held to the ends, as Fluent's `clampValue` does.
    assert_eq!(ProgressBar::new("c").value(2.).fraction(), Some(1.));
    assert_eq!(ProgressBar::new("d").value(-1.).fraction(), Some(0.));
    // No value is indeterminate.
    let indeterminate = ProgressBar::new("e");
    assert!(indeterminate.is_indeterminate());
    assert_eq!(indeterminate.fraction(), None);
    assert!(!ProgressBar::new("f").value(0.).is_indeterminate());
}

/// The bar is the value's share of the track, at both thicknesses.
#[gpui_kit::test]
fn the_bar_is_the_values_share_of_the_track(cx: &mut TestAppContext) {
    for (size, name) in [(FluentSize::Medium, "medium"), (FluentSize::Large, "large")] {
        for (value, case) in [
            (0., "determinate-0"),
            (0.4, "determinate-40"),
            (1., "determinate-100"),
        ] {
            let window = mount_bar(cx, true, move || {
                ProgressBar::new("progress").with_size(size).value(value)
            });
            let measured = reference().case(&format!("progressbar/{name}/rounded/brand/{case}"));
            on(cx, window, |window, _| {
                assert_eq!(
                    bounds_of(window, "progress").size,
                    measured.rendered(),
                    "{name}"
                );
                assert_eq!(
                    bounds_of(window, part::BAR).size,
                    measured.part("bar").rendered(),
                    "{name} {case}"
                );
            });
        }
    }
}

/// With motion, the indeterminate bar crosses the track: it starts a whole
/// bar before the track and, at a quarter of its period, is at the track's
/// start, where the reference froze it.
#[gpui_kit::test]
fn the_indeterminate_bar_crosses_the_track(cx: &mut TestAppContext) {
    let window = mount_bar(cx, false, || ProgressBar::new("progress"));
    let (start, width) = bar_along_track(cx, window);
    assert_eq!(start, -width);

    advance(cx, window, Duration::from_millis(750));
    let (quarter, _) = bar_along_track(cx, window);
    assert_eq!(quarter, px(0.));

    advance(cx, window, Duration::from_millis(750));
    let (half, _) = bar_along_track(cx, window);
    assert!(half > px(0.) && half < BOX, "{half:?}");

    // GPUI's repeat() displays the endpoint at exactly one period.
    advance(cx, window, Duration::from_millis(1_500));
    let (end, _) = bar_along_track(cx, window);
    assert!((end - BOX * 0.99).abs() <= px(0.5), "{end:?}");
    advance(cx, window, Duration::from_millis(750));
    assert_eq!(bar_along_track(cx, window).0, quarter);
}

/// Under reduced motion the indeterminate bar stands still in the middle of
/// the track, faded at both ends: busy, without moving.
#[gpui_kit::test]
fn under_reduced_motion_the_indeterminate_bar_stands_in_the_middle(cx: &mut TestAppContext) {
    let window = mount_bar(cx, true, || ProgressBar::new("progress"));
    let (at, width) = bar_along_track(cx, window);
    let centred = (BOX - width) / 2.;
    assert!((at - centred).abs() <= px(0.5), "{at:?} for {centred:?}");

    advance(cx, window, Duration::from_millis(1_000));
    assert_eq!(bar_along_track(cx, window).0, at);
}

/// A new value is reached over Fluent's 300ms width transition, and at once
/// under reduced motion.
#[gpui_kit::test]
fn a_new_value_moves_the_bar_over_the_transition(cx: &mut TestAppContext) {
    for reduce_motion in [false, true] {
        let value = Rc::new(Cell::new(0.));
        let window = mount_bar(cx, reduce_motion, {
            let value = value.clone();
            move || ProgressBar::new("progress").value(value.get())
        });
        assert_eq!(bar_along_track(cx, window).1, px(0.));

        value.set(1.);
        on(cx, window, |window, _| window.refresh());
        advance(cx, window, Duration::from_millis(100));
        let early = bar_along_track(cx, window).1;
        if reduce_motion {
            assert_eq!(early, BOX);
        } else {
            assert!(early > px(0.) && early < BOX, "{early:?}");
        }

        advance(cx, window, Duration::from_millis(400));
        assert_eq!(bar_along_track(cx, window).1, BOX);
    }
}

#[gpui_kit::test]
fn rtl_fills_determinate_bar_from_the_right_and_sweeps_indeterminate_left(cx: &mut TestAppContext) {
    let window = mount_bar(cx, true, || ProgressBar::new("progress").value(0.25));
    on(cx, window, |window, _| {
        let track = bounds_of(window, "progress");
        let bar = bounds_of(window, part::BAR);
        assert_eq!(bar.left(), track.left());
    });

    cx.update(|cx| LayoutDirection::Rtl.set_global(cx));
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        let track = bounds_of(window, "progress");
        let bar = bounds_of(window, part::BAR);
        assert_eq!(
            bar.right(),
            track.right(),
            "determinate bar should anchor to the right edge in RTL: track={track:?}, bar={bar:?}"
        );
        assert!(bar.left() > track.center().x);
    });

    let indeterminate = mount_bar(cx, false, || ProgressBar::new("progress"));
    advance(cx, indeterminate, Duration::from_millis(600));
    let (early, _) = bar_along_track(cx, indeterminate);
    advance(cx, indeterminate, Duration::from_millis(600));
    let (later, _) = bar_along_track(cx, indeterminate);
    assert!(
        later < early,
        "indeterminate bar should sweep right-to-left in RTL: early={early:?}, later={later:?}"
    );
    cx.update(|cx| LayoutDirection::Ltr.set_global(cx));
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

// In high contrast the white track vanishes into the highlight, and the cyan
// bar into the white track: the outline is what separates the bar from either
// surface, and the separator is what makes a partial bar's edge readable.
#[gpui_kit::test]
fn high_contrast_track_outline_and_fill_edge_are_legible(cx: &mut TestAppContext) {
    cx.update(|cx| FluentTheme::change(FluentAppearance::HighContrast, cx));
    let thin = cx.update(|cx| cx.fluent().stroke.thin);
    for (value, case) in [(0.4, "partial"), (1., "full")] {
        for rtl in [false, true] {
            cx.update(|cx| {
                if rtl {
                    LayoutDirection::Rtl.set_global(cx);
                } else {
                    LayoutDirection::Ltr.set_global(cx);
                }
            });
            for surface_name in ["neutral_background_1", "subtle_background_selected"] {
                let window = mount(cx, SMALL_WINDOW, move |_, cx| {
                    let colors = &cx.fluent().colors;
                    let surface = match surface_name {
                        "neutral_background_1" => colors.neutral_background_1,
                        _ => colors.subtle_background_selected,
                    };
                    vec![
                        div()
                            .w(BOX)
                            .bg(surface)
                            .child(ProgressBar::new("progress").value(value))
                            .into_any_element(),
                    ]
                });
                on(cx, window, |window, cx| {
                    let colors = &cx.fluent().colors;
                    let surface = match surface_name {
                        "neutral_background_1" => colors.neutral_background_1,
                        _ => colors.subtle_background_selected,
                    };
                    let context = format!("{case}, rtl: {rtl}, on {surface_name}");
                    let track_bounds = bounds_of(window, "progress");
                    let bar_bounds = bounds_of(window, part::BAR);
                    let painted = painted_boxes(window);

                    painted
                        .iter()
                        .find(|painted| {
                            painted.bounds == track_bounds
                                && painted.has_background(colors.neutral_foreground_1)
                        })
                        .unwrap_or_else(|| panic!("{context}: the track is the page foreground"));

                    painted
                        .iter()
                        .find(|painted| {
                            painted.bounds == bar_bounds
                                && painted.has_background(colors.compound_brand_background)
                        })
                        .unwrap_or_else(|| panic!("{context}: the bar is the highlight colour"));

                    painted
                        .iter()
                        .find(|painted| {
                            painted.has_uniform_border(thin)
                                && painted.border_color == colors.neutral_background_1
                                && painted.bounds.left() == track_bounds.left() - thin
                                && painted.bounds.right() == track_bounds.right() + thin
                                && painted.bounds.top() == track_bounds.top() - thin
                                && painted.bounds.bottom() == track_bounds.bottom() + thin
                        })
                        .unwrap_or_else(|| panic!("{context}: a 1px outline sits outside the bar"));

                    let exterior = contrast_ratio(colors.neutral_foreground_1, surface)
                        .max(contrast_ratio(colors.neutral_background_1, surface));
                    assert!(
                        exterior >= 3.0,
                        "{context}: the track or its outline is {exterior:.2}:1 against the surface"
                    );

                    if value < 1. {
                        let separator = painted
                            .iter()
                            .find(|painted| {
                                painted.bounds.size.width == thin
                                    && painted.bounds.size.height == bar_bounds.size.height
                                    && painted.bounds.top() == bar_bounds.top()
                                    && painted.has_background(colors.neutral_background_1)
                                    && painted.bounds.left() >= bar_bounds.left()
                                    && painted.bounds.right() <= bar_bounds.right()
                            })
                            .unwrap_or_else(|| {
                                panic!("{context}: a 1px separator marks the fill edge")
                            });
                        if rtl {
                            assert_eq!(
                                separator.bounds.left(),
                                bar_bounds.left(),
                                "{context}: the separator is on the moving edge"
                            );
                        } else {
                            assert_eq!(
                                separator.bounds.right(),
                                bar_bounds.right(),
                                "{context}: the separator is on the moving edge"
                            );
                        }
                        let on_fill = contrast_ratio(
                            colors.neutral_background_1,
                            colors.compound_brand_background,
                        );
                        let on_track = contrast_ratio(
                            colors.neutral_background_1,
                            colors.neutral_foreground_1,
                        );
                        assert!(
                            on_fill >= 3.0 && on_track >= 3.0,
                            "{context}: the separator is {on_fill:.2}:1 on the fill and {on_track:.2}:1 on the track"
                        );
                    } else {
                        assert!(
                            !painted.iter().any(|painted| {
                                painted.bounds.size.width == thin
                                    && painted.bounds.size.height == bar_bounds.size.height
                                    && painted.bounds.top() == bar_bounds.top()
                                    && painted.has_background(colors.neutral_background_1)
                            }),
                            "{context}: a full bar has no moving edge to mark"
                        );
                        let edge = contrast_ratio(
                            colors.compound_brand_background,
                            colors.neutral_background_1,
                        );
                        assert!(
                            edge >= 3.0,
                            "{context}: the full bar's edge is {edge:.2}:1 against its outline"
                        );
                    }
                });
            }
        }
    }
    cx.update(|cx| {
        LayoutDirection::Ltr.set_global(cx);
        FluentTheme::change(FluentAppearance::Light, cx);
    });
}

#[gpui_kit::test]
fn high_contrast_status_colours_square_outline_zero_indeterminate_and_transition(
    cx: &mut TestAppContext,
) {
    cx.update(|cx| FluentTheme::change(FluentAppearance::HighContrast, cx));
    let thin = cx.update(|cx| cx.fluent().stroke.thin);

    // Every status colour collapses to the highlight colour, and a square bar
    // keeps square outer corners on its 1px outline.
    for color in [
        ProgressBarColor::Brand,
        ProgressBarColor::Error,
        ProgressBarColor::Warning,
        ProgressBarColor::Success,
    ] {
        let window = mount_bar(cx, true, move || {
            ProgressBar::new("progress")
                .with_color(color)
                .with_shape(ProgressBarShape::Square)
                .value(0.5)
        });
        on(cx, window, |window, cx| {
            let colors = &cx.fluent().colors;
            let track_bounds = bounds_of(window, "progress");
            let bar_bounds = bounds_of(window, part::BAR);
            let painted = painted_boxes(window);

            assert!(
                painted.iter().any(|box_| {
                    box_.bounds == bar_bounds
                        && box_.has_background(colors.compound_brand_background)
                }),
                "{color:?}: fill must resolve to the highlight in High Contrast"
            );
            // GPUI decomposes a sharp (radius-0) border into four edge quads
            // sharing the outer bounds, each with corner_radii == 0.
            let outline_quads = painted
                .iter()
                .filter(|box_| {
                    box_.border_color == colors.neutral_background_1
                        && box_.has_uniform_radius(px(0.))
                        && box_.bounds.left() == track_bounds.left() - thin
                        && box_.bounds.right() == track_bounds.right() + thin
                        && box_.bounds.top() == track_bounds.top() - thin
                        && box_.bounds.bottom() == track_bounds.bottom() + thin
                })
                .count();
            assert_eq!(
                outline_quads, 4,
                "{color:?}: square bar outline must paint four sharp-cornered border edges"
            );
        });
    }

    // Zero and indeterminate bars get the white track and 1px outline, with no
    // fill-edge separator.
    for value in [Some(0.), None] {
        let window = mount_bar(cx, false, move || match value {
            Some(v) => ProgressBar::new("progress").value(v),
            None => ProgressBar::new("progress"),
        });
        if value.is_none() {
            advance(cx, window, Duration::from_millis(750));
        }
        on(cx, window, |window, cx| {
            let colors = &cx.fluent().colors;
            let track_bounds = bounds_of(window, "progress");
            let painted = painted_boxes(window);
            assert!(painted.iter().any(|box_| {
                box_.bounds == track_bounds && box_.has_background(colors.neutral_foreground_1)
            }));
            assert!(painted.iter().any(|box_| {
                box_.has_uniform_border(thin)
                    && box_.border_color == colors.neutral_background_1
                    && box_.bounds.left() == track_bounds.left() - thin
                    && box_.bounds.right() == track_bounds.right() + thin
                    && box_.bounds.top() == track_bounds.top() - thin
                    && box_.bounds.bottom() == track_bounds.bottom() + thin
            }));
            assert!(
                !painted.iter().any(|box_| {
                    box_.bounds.size.width == thin
                        && box_.bounds.size.height == track_bounds.size.height
                        && box_.bounds.top() == track_bounds.top()
                        && box_.has_background(colors.neutral_background_1)
                }),
                "value={value:?}: must not draw a fill-edge separator"
            );
        });
    }

    // While a partial bar animates toward 1.0, the separator stays on the
    // moving edge until the bar actually finishes filling the track.
    let target = Rc::new(Cell::new(0.4));
    let window = mount_bar(cx, false, {
        let target = target.clone();
        move || ProgressBar::new("progress").value(target.get())
    });
    target.set(1.);
    on(cx, window, |window, _| window.refresh());
    advance(cx, window, Duration::from_millis(100));
    on(cx, window, |window, cx| {
        let colors = &cx.fluent().colors;
        let bar_bounds = bounds_of(window, part::BAR);
        assert!(bar_bounds.size.width > px(0.) && bar_bounds.size.width < BOX);
        assert!(
            painted_boxes(window).iter().any(|box_| {
                box_.bounds.size.width == thin
                    && box_.bounds.size.height == bar_bounds.size.height
                    && box_.bounds.top() == bar_bounds.top()
                    && box_.bounds.right() == bar_bounds.right()
                    && box_.has_background(colors.neutral_background_1)
            }),
            "separator must remain while animating toward full"
        );
    });
    advance(cx, window, Duration::from_millis(400));
    on(cx, window, |window, cx| {
        let colors = &cx.fluent().colors;
        let bar_bounds = bounds_of(window, part::BAR);
        assert_eq!(bar_bounds.size.width, BOX);
        assert!(
            !painted_boxes(window).iter().any(|box_| {
                box_.bounds.size.width == thin
                    && box_.bounds.size.height == bar_bounds.size.height
                    && box_.bounds.top() == bar_bounds.top()
                    && box_.has_background(colors.neutral_background_1)
            }),
            "separator must disappear once settled at full"
        );
    });

    cx.update(|cx| FluentTheme::change(FluentAppearance::Light, cx));
}

#[gpui_kit::test]
fn only_a_visible_indeterminate_bar_requests_another_frame(cx: &mut TestAppContext) {
    use gpui_kit::{InteractiveElement as _, ScrollHandle, StatefulInteractiveElement as _, point};

    cx.update(|cx| set_reduce_motion_preference(ReduceMotionPreference::Allow, cx));
    let scroll = ScrollHandle::new();
    let handle = scroll.clone();
    let window = mount(cx, SMALL_WINDOW, move |_, _| {
        vec![
            div()
                .id("viewport")
                .size(px(64.))
                .overflow_y_scroll()
                .track_scroll(&handle)
                .child(div().h(px(64.)))
                .child(ProgressBar::new("progress").accessibility_label("Loading"))
                .into_any_element(),
        ]
    });

    let clock = cx.executor();
    on(cx, window, |window, cx| {
        window.simulate_next_frame(cx);
        let mut frames_at = |offset| {
            scroll.set_offset(point(px(0.), px(offset)));
            window.render_frame(cx);
            window.simulate_next_frame(cx)
        };
        assert_eq!(frames_at(0.), 0, "clipped bar requests no frame");
        assert_eq!(frames_at(-1.), 1, "one pixel of the bar is visible");
        assert_eq!(frames_at(0.), 0, "scrolling back out stops frame requests");
        // Make a stale start time observable on the first frame back.
        clock.advance_clock(Duration::from_millis(500));
        assert_eq!(frames_at(-32.), 1, "scrolling back in restarts the sweep");
    });

    // Advancing the clock after scrolling back in moves the sweep across the track.
    let (at_restart, width) = bar_along_track(cx, window);
    assert_eq!(at_restart, -width);
    advance(cx, window, Duration::from_millis(750));
    let (at_quarter, _) = bar_along_track(cx, window);
    assert_eq!(at_quarter, px(0.));

    on(cx, window, |window, cx| {
        window.simulate_next_frame(cx);
        set_reduce_motion_preference(ReduceMotionPreference::Reduce, cx);
        window.render_frame(cx);
        assert_eq!(window.simulate_next_frame(cx), 0);
    });
}

#[gpui_kit::test]
fn cached_indeterminate_bar_restarts_without_window_refresh(cx: &mut TestAppContext) {
    use gpui_kit::{
        AnyElement, AppContext as _, Context, InteractiveElement as _, IntoElement, Render,
        ScrollHandle, StatefulInteractiveElement as _, StyleRefinement, Window, point,
    };

    struct Pane {
        renders: Rc<Cell<usize>>,
        build: Box<dyn Fn() -> AnyElement>,
    }

    impl Render for Pane {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            self.renders.set(self.renders.get() + 1);
            (self.build)()
        }
    }

    cx.update(|cx| set_reduce_motion_preference(ReduceMotionPreference::Allow, cx));
    let scroll = ScrollHandle::new();
    let bar_renders = Rc::new(Cell::new(0));
    let sibling_renders = Rc::new(Cell::new(0));
    let bar_pane = cx.new({
        let renders = Rc::clone(&bar_renders);
        move |_| Pane {
            renders,
            build: Box::new(|| {
                div()
                    .w(BOX)
                    .child(ProgressBar::new("progress").accessibility_label("Loading"))
                    .into_any_element()
            }),
        }
    });
    let sibling_pane = cx.new({
        let renders = Rc::clone(&sibling_renders);
        move |_| Pane {
            renders,
            build: Box::new(|| div().size_full().into_any_element()),
        }
    });
    let root_entity = Rc::new(Cell::new(None));
    let root_slot = Rc::clone(&root_entity);
    let handle = scroll.clone();
    let window = mount(cx, SMALL_WINDOW, move |_, cx| {
        root_slot.set(Some(cx.entity().entity_id()));
        vec![
            div()
                .id("viewport")
                .w(BOX)
                .h(px(64.))
                .overflow_y_scroll()
                .track_scroll(&handle)
                .child(div().h(px(64.)))
                .child(
                    bar_pane
                        .clone()
                        .cached(StyleRefinement::default().w(BOX).h(px(16.))),
                )
                .into_any_element(),
            sibling_pane
                .clone()
                .cached(StyleRefinement::default().size(px(16.)))
                .into_any_element(),
        ]
    });
    let root_id = root_entity.get().expect("root entity mounted");

    // Drain initial frame callbacks and verify clipped cached view stays idle.
    on(cx, window, |window, cx| {
        assert_eq!(
            window.simulate_next_frame(cx),
            0,
            "clipped cached bar requests no frame on mount"
        );
    });

    // Scroll into view and notify only the root view (no window.refresh(), no pane notify).
    sibling_renders.set(0);
    let renders_before = bar_renders.get();
    scroll.set_offset(point(px(0.), px(-32.)));
    cx.update(|cx| cx.notify(root_id));
    assert_eq!(
        sibling_renders.get(),
        0,
        "sibling cached view must stay replayed without window.refresh()"
    );
    assert!(
        bar_renders.get() > renders_before,
        "scrolled cached view must redraw when bounds change"
    );

    // At restart (t = 0) the bar sits at -width and has queued one frame callback.
    let (at_restart, width) = bar_along_track(cx, window);
    assert_eq!(at_restart, -width);

    // Advance the clock and deliver the queued frame (like the platform frame loop):
    // the callback notifies the cached view itself, so GPUI redraws only it without
    // window.refresh(), moving the bar and queueing one more frame.
    let renders_before_tick = bar_renders.get();
    cx.executor().advance_clock(Duration::from_millis(750));
    on(cx, window, |window, cx| {
        assert_eq!(
            window.simulate_next_frame(cx),
            1,
            "scrolling cached bar into view restarts animation immediately"
        );
    });
    assert_eq!(sibling_renders.get(), 0);
    assert!(bar_renders.get() > renders_before_tick);
    let (at_quarter, _) = bar_along_track(cx, window);
    assert_eq!(at_quarter, px(0.));

    // Scrolling back out stops frame requests without window.refresh().
    scroll.set_offset(point(px(0.), px(0.)));
    on(cx, window, |window, cx| {
        assert_eq!(window.simulate_next_frame(cx), 1);
        cx.notify(root_id);
    });
    on(cx, window, |window, cx| {
        assert_eq!(window.simulate_next_frame(cx), 0);
    });
}

#[gpui_kit::test]
fn collapsed_deferred_and_virtual_list_indeterminate_bar_pause_when_clipped(
    cx: &mut TestAppContext,
) {
    use fluent_components::{VirtualList, VirtualListScrollHandle};
    use gpui_kit::{
        InteractiveElement as _, ScrollHandle, StatefulInteractiveElement as _, anchored, deferred,
        point, size,
    };

    cx.update(|cx| set_reduce_motion_preference(ReduceMotionPreference::Allow, cx));

    // Collapsed overflow-hidden panel.
    let collapsed = Rc::new(Cell::new(true));
    let window = mount(cx, SMALL_WINDOW, {
        let collapsed = Rc::clone(&collapsed);
        move |_, _| {
            let h = if collapsed.get() { px(0.) } else { px(24.) };
            vec![
                div()
                    .w(BOX)
                    .h(h)
                    .overflow_hidden()
                    .child(ProgressBar::new("collapsed-bar"))
                    .into_any_element(),
            ]
        }
    });
    on(cx, window, |window, cx| {
        assert_eq!(window.simulate_next_frame(cx), 0);
        collapsed.set(false);
        window.render_frame(cx);
        assert_eq!(window.simulate_next_frame(cx), 1);
    });

    // Deferred anchored popup with a scrollable viewport clipping the bar.
    let popup_scroll = ScrollHandle::new();
    let window = mount(cx, SMALL_WINDOW, {
        let popup_scroll = popup_scroll.clone();
        move |_, _| {
            vec![
                deferred(
                    anchored().position(point(px(20.), px(20.))).child(
                        div()
                            .id("popup-viewport")
                            .w(BOX)
                            .h(px(64.))
                            .overflow_y_scroll()
                            .track_scroll(&popup_scroll)
                            .child(div().h(px(64.)))
                            .child(ProgressBar::new("popup-bar")),
                    ),
                )
                .into_any_element(),
            ]
        }
    });
    on(cx, window, |window, cx| {
        assert_eq!(window.simulate_next_frame(cx), 0);
        popup_scroll.set_offset(point(px(0.), px(-32.)));
        window.render_frame(cx);
        assert_eq!(window.simulate_next_frame(cx), 1);
        popup_scroll.set_offset(point(px(0.), px(0.)));
        window.render_frame(cx);
        assert_eq!(window.simulate_next_frame(cx), 0);
    });

    // VirtualList row scrolled off-screen vs visible.
    let scroll = VirtualListScrollHandle::new();
    let sizes = Rc::new(vec![size(BOX, px(40.)); 20]);
    let window = mount(cx, SMALL_WINDOW, {
        let scroll = scroll.clone();
        let sizes = Rc::clone(&sizes);
        move |_, cx| {
            let list = VirtualList::vertical(
                "vl",
                cx.entity(),
                Rc::clone(&sizes),
                &scroll,
                |_, range, _, _| {
                    range
                        .map(|ix| {
                            if ix == 15 {
                                div()
                                    .w(BOX)
                                    .h(px(40.))
                                    .child(ProgressBar::new(("row-bar", ix)))
                                    .into_any_element()
                            } else {
                                div().w(BOX).h(px(40.)).into_any_element()
                            }
                        })
                        .collect()
                },
            );
            vec![div().w(BOX).h(px(80.)).child(list).into_any_element()]
        }
    });
    on(cx, window, |window, cx| {
        assert_eq!(window.simulate_next_frame(cx), 0);
        scroll.scroll_to_item(15, gpui_kit::ScrollStrategy::Top);
        window.render_frame(cx);
        assert_eq!(window.simulate_next_frame(cx), 1);
        scroll.scroll_to_item(0, gpui_kit::ScrollStrategy::Top);
        window.render_frame(cx);
        assert_eq!(window.simulate_next_frame(cx), 0);
    });
}

#[gpui_kit::test]
fn the_uniform_list_measurement_row_restarts_the_sweep(cx: &mut TestAppContext) {
    use gpui_kit::{ScrollStrategy, UniformListScrollHandle, uniform_list};

    cx.update(|cx| set_reduce_motion_preference(ReduceMotionPreference::Allow, cx));
    let scroll = UniformListScrollHandle::new();
    let handle = scroll.clone();
    let window = mount(cx, SMALL_WINDOW, move |_, _| {
        vec![
            uniform_list("rows", 20, |range, _, _| {
                range
                    .map(|ix| {
                        let row = div().w(BOX).h(px(40.));
                        if ix == 0 {
                            row.child(ProgressBar::new("progress"))
                        } else {
                            row
                        }
                    })
                    .collect()
            })
            .track_scroll(&handle)
            .w(BOX)
            .h(px(80.))
            .into_any_element(),
        ]
    });
    advance(cx, window, Duration::from_millis(750));
    assert_eq!(bar_along_track(cx, window).0, px(0.));

    // Row zero is still laid out to measure the list while it is off screen.
    scroll.scroll_to_item(15, ScrollStrategy::Top);
    on(cx, window, |window, cx| {
        window.simulate_next_frame(cx);
        window.render_frame(cx);
        assert_eq!(window.simulate_next_frame(cx), 0);
    });
    cx.executor().advance_clock(Duration::from_millis(750));
    scroll.scroll_to_item(0, ScrollStrategy::Top);
    on(cx, window, |window, cx| window.render_frame(cx));
    let (restart, width) = bar_along_track(cx, window);
    assert_eq!(restart, -width);
    advance(cx, window, Duration::from_millis(750));
    assert_eq!(bar_along_track(cx, window).0, px(0.));
}

#[gpui_kit::test]
fn rings_report_the_same_percentage_as_linear_bars_at_every_size(cx: &mut TestAppContext) {
    for (size, diameter, value, percent) in [
        (FluentSize::Small, 24., -1., 0.),
        (FluentSize::Medium, 32., 3., 25.),
        (FluentSize::Large, 40., 13., 100.),
    ] {
        let window = mount_bar(cx, true, move || {
            ProgressBar::ring("progress", value)
                .max(12.)
                .with_size(size)
                .accessibility_label("Uploading")
        });
        let node = common::announced_node(&common::announced(cx, window), "progress");
        assert_eq!(node["min_numeric_value"], 0.);
        assert_eq!(node["max_numeric_value"], 100.);
        assert_eq!(node["numeric_value"], percent);
        on(cx, window, |window, _| {
            let progress = window.find("progress");
            assert_eq!(progress.role(), Some(Role::ProgressIndicator));
            assert_eq!(progress.label(), Some("Uploading"));
            assert_eq!(progress.numeric_value(), Some(percent));
            let bounds = bounds_of(window, "progress");
            assert_eq!(bounds.size, gpui_kit::size(px(diameter), px(diameter)));
            assert_eq!(bounds_of(window, part::BAR), bounds);
        });
    }
}

#[gpui_kit::test]
fn rings_paint_an_unbroken_track_or_fill_at_the_endpoints(cx: &mut TestAppContext) {
    for appearance in [
        FluentAppearance::Light,
        FluentAppearance::Dark,
        FluentAppearance::HighContrast,
    ] {
        cx.update(|cx| FluentTheme::change(appearance, cx));
        for value in [0., 1.] {
            let window = mount_bar(cx, true, move || {
                ProgressBar::ring("progress", value).with_color(ProgressBarColor::Success)
            });
            on(cx, window, |window, cx| {
                let theme = cx.fluent();
                let colors = &theme.colors;
                let expected = match (appearance.is_high_contrast(), value == 1.) {
                    (true, true) => colors.compound_brand_background,
                    (true, false) => colors.neutral_foreground_1,
                    (false, true) => colors.palette_green_background_3,
                    (false, false) => colors.neutral_background_6,
                };
                let bounds = bounds_of(window, "progress");
                let boxes = painted_boxes(window);
                assert!(boxes.iter().any(|b| b.bounds == bounds
                    && b.has_uniform_border(theme.stroke.thick)
                    && b.border_color == expected));
                if appearance.is_high_contrast() {
                    assert!(
                        boxes
                            .iter()
                            .any(|b| b.bounds.left() == bounds.left() - theme.stroke.thin
                                && b.border_color == colors.neutral_background_1)
                    );
                }
            });
        }
    }
}

#[gpui_kit::test]
fn a_nearly_complete_ring_fills_the_styled_square_in_rtl(cx: &mut TestAppContext) {
    cx.update(|cx| LayoutDirection::set_global(LayoutDirection::Rtl, cx));
    let window = mount_bar(cx, true, || {
        ProgressBar::ring("progress", 0.999999).size(px(64.))
    });
    on(cx, window, |window, _| {
        let bounds = bounds_of(window, part::BAR);
        assert_eq!(bounds.size, gpui_kit::size(px(64.), px(64.)));
        assert!(window.find("progress").numeric_value().unwrap() > 99.);
    });
}
