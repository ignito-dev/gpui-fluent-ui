//! UI integration tests for [`fluent_components::Skeleton`].

mod advanced;
mod common;

use std::time::Duration;

use advanced::measured;
use common::{SMALL_WINDOW, bounds_of, mount, on, painted_boxes_within};
use fluent_components::{
    Skeleton, SkeletonAnimation, SkeletonAppearance, SkeletonItem, SkeletonShape, skeleton::part,
};
use fluent_theme::ActiveFluentTheme as _;
use gpui_kit::base::{ReduceMotionPreference, set_reduce_motion_preference};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    AnyWindowHandle, Hsla, IntoElement as _, ParentElement as _, Pixels, Role, Styled as _,
    TestAppContext, Window, div, px,
};

/// The width of the skeleton the reference puts a rectangle in.
const RECTANGLE_WIDTH: Pixels = px(152.);

/// Mounts what `build` returns, with motion allowed or not.
fn mount_with(
    cx: &mut TestAppContext,
    reduce_motion: bool,
    build: impl Fn() -> Skeleton + 'static,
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
        vec![div().child(build()).into_any_element()]
    })
}

/// A skeleton of one item, `"item"`, as the reference's story renders it.
fn single(
    shape: SkeletonShape,
    size: f32,
    appearance: SkeletonAppearance,
    animation: SkeletonAnimation,
) -> Skeleton {
    let width = match shape {
        SkeletonShape::Rectangle => RECTANGLE_WIDTH,
        SkeletonShape::Circle | SkeletonShape::Square => px(size),
        _ => unreachable!("the tests cover the three shapes"),
    };
    Skeleton::new("skeleton")
        .accessibility_label("Loading")
        .w(width)
        .child(
            SkeletonItem::new("item")
                .with_shape(shape)
                .with_item_size(px(size))
                .with_appearance(appearance)
                .with_animation(animation),
        )
}

/// Moves the clock on and draws the frames that are due.
fn advance(cx: &mut TestAppContext, window: AnyWindowHandle, by: Duration) {
    cx.executor().advance_clock(by);
    cx.run_until_parked();
    on(cx, window, |window, cx| window.render_frame(cx));
}

/// What the last frame painted inside the item, after its own background:
/// each box's background, as GPUI's `Debug` writes it.
fn overlay_paint(window: &Window) -> Vec<String> {
    let item = bounds_of(window, "item");
    painted_boxes_within(window, item)
        .into_iter()
        .map(|painted| format!("{:?}", painted.background))
        .collect()
}

#[gpui_kit::test]
fn a_skeleton_is_a_named_progress_indicator(cx: &mut TestAppContext) {
    let window = mount_with(cx, true, || {
        single(
            SkeletonShape::Rectangle,
            16.,
            SkeletonAppearance::Opaque,
            SkeletonAnimation::Wave,
        )
    });
    on(cx, window, |window, _| {
        let skeleton = window.find("skeleton");
        assert_eq!(skeleton.role(), Some(Role::ProgressIndicator));
        assert_eq!(skeleton.label(), Some("Loading"));
    });
}

#[test]
fn an_item_is_fluents_default_until_told_otherwise() {
    let item = SkeletonItem::new("item");
    assert_eq!(item.shape(), SkeletonShape::Rectangle);
    assert_eq!(item.item_size(), px(16.));
    assert_eq!(item.appearance(), SkeletonAppearance::Opaque);
    assert_eq!(item.animation(), SkeletonAnimation::Wave);
}

/// Every shape at every size is the reference's box, and its overlay covers
/// it.
#[gpui_kit::test]
fn every_item_is_the_references_box(cx: &mut TestAppContext) {
    for (shape, name) in [
        (SkeletonShape::Circle, "circle"),
        (SkeletonShape::Square, "square"),
        (SkeletonShape::Rectangle, "rectangle"),
    ] {
        for size in [8., 16., 48., 128.] {
            let window = mount_with(cx, true, move || {
                single(
                    shape,
                    size,
                    SkeletonAppearance::Opaque,
                    SkeletonAnimation::Wave,
                )
            });
            let measured = measured(&format!("skeleton/opaque/wave/{name}/{size}"));
            on(cx, window, |window, _| {
                let item = bounds_of(window, "item");
                assert_eq!(item.size, measured.size(), "{name} {size}");
                assert_eq!(bounds_of(window, part::OVERLAY), item, "{name} {size}");
            });
        }
    }
}

/// The profile's avatar, title and description are where the reference has
/// them.
#[gpui_kit::test]
fn the_profile_is_laid_out_as_the_references(cx: &mut TestAppContext) {
    let window = mount_with(cx, true, || {
        let item = |id: &'static str, shape, size: f32| {
            SkeletonItem::new(id)
                .with_shape(shape)
                .with_item_size(px(size))
        };
        Skeleton::new("skeleton")
            .w(px(240.))
            .flex()
            .items_center()
            .gap(px(12.))
            .child(item("avatar", SkeletonShape::Circle, 48.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_grow(1.)
                    .gap(px(8.))
                    .child(item("title", SkeletonShape::Rectangle, 16.))
                    .child(item("description", SkeletonShape::Rectangle, 12.)),
            )
    });
    let measured = measured("skeleton/opaque/wave/profile");
    on(cx, window, |window, _| {
        let skeleton = bounds_of(window, "skeleton");
        assert_eq!(skeleton.size, measured.size());
        for name in ["avatar", "title", "description"] {
            let part = measured.part(name);
            let found = bounds_of(window, name);
            assert_eq!(found.size, part.size, "{name}");
            assert_eq!(found.origin - skeleton.origin, part.origin, "{name}");
        }
    });
}

/// With motion, the wave is a gradient that moves across the item; under
/// reduced motion there is none, as there is none once Fluent's one 0.01ms
/// iteration has run.
#[gpui_kit::test]
fn the_wave_crosses_the_item_with_motion_only(cx: &mut TestAppContext) {
    let build = || {
        single(
            SkeletonShape::Rectangle,
            16.,
            SkeletonAppearance::Opaque,
            SkeletonAnimation::Wave,
        )
    };
    let window = mount_with(cx, false, build);
    advance(cx, window, Duration::from_millis(1_000));
    let first = on(cx, window, |window, _| overlay_paint(window));
    assert!(
        first.iter().any(|paint| paint.contains("LinearGradient")),
        "{first:?}"
    );
    advance(cx, window, Duration::from_millis(500));
    let later = on(cx, window, |window, _| overlay_paint(window));
    assert_ne!(first, later);

    let window = mount_with(cx, true, build);
    advance(cx, window, Duration::from_millis(1_000));
    let still = on(cx, window, |window, _| overlay_paint(window));
    assert!(
        !still.iter().any(|paint| paint.contains("LinearGradient")),
        "{still:?}"
    );
}

/// A pulsing item is its stencil, faded to 0.4 half way through a pulse and
/// back to all of it at the end; under reduced motion it stays at all of it.
#[gpui_kit::test]
fn the_pulse_fades_the_item_and_back(cx: &mut TestAppContext) {
    let build = || {
        single(
            SkeletonShape::Square,
            32.,
            SkeletonAppearance::Opaque,
            SkeletonAnimation::Pulse,
        )
    };
    let painted = |cx: &mut TestAppContext, window, color: Hsla| {
        on(cx, window, |window, _| {
            let item = bounds_of(window, "item");
            painted_boxes_within(window, item)
                .iter()
                .any(|painted| painted.has_background(color))
        })
    };

    let window = mount_with(cx, false, build);
    let stencil = cx.update(|cx| cx.fluent().colors.neutral_stencil_1);
    let faded = |alpha: f32| Hsla {
        a: alpha,
        ..stencil
    };
    advance(cx, window, Duration::from_millis(500));
    assert!(painted(cx, window, faded(0.4)));
    advance(cx, window, Duration::from_millis(500));
    assert!(painted(cx, window, faded(1.)));

    let window = mount_with(cx, true, build);
    advance(cx, window, Duration::from_millis(500));
    assert!(painted(cx, window, faded(1.)));

    // Base keeps the playback clock while showing its reduced-motion frame.
    cx.update(|cx| set_reduce_motion_preference(ReduceMotionPreference::Allow, cx));
    on(cx, window, |window, cx| window.render_frame(cx));
    assert!(painted(cx, window, faded(0.4)));
}

#[gpui_kit::test]
fn rtl_sweeps_skeleton_wave_from_right_to_left(cx: &mut TestAppContext) {
    let peak_stop = |paints: &[String]| -> f32 {
        // Each gradient quad's debug string lists `LinearColorStop { color: ..., percentage: X }`.
        // The two halves meet at the peak stop (`offset + 0.5`), which appears as the second
        // stop of the first half or the first stop of the second half.
        let mut stops = Vec::new();
        for paint in paints {
            if !paint.contains("LinearGradient") {
                continue;
            }
            for part in paint.split("percentage: ").skip(1) {
                let num: String = part
                    .chars()
                    .take_while(|c| c.is_ascii_digit() || *c == '.' || *c == '-')
                    .collect();
                if let Ok(v) = num.parse::<f32>() {
                    stops.push(v);
                }
            }
        }
        // Two halves produce 4 stops `[offset, middle, middle, offset+1]`; the middle
        // appears twice (or is the stop inside [0, 1]).
        assert!(
            !stops.is_empty(),
            "expected LinearGradient stops in {paints:?}"
        );
        if stops.len() >= 2 { stops[1] } else { stops[0] }
    };

    let sample = |cx: &mut TestAppContext, dir: gpui_kit::base::LayoutDirection| {
        cx.update(|cx| gpui_kit::base::LayoutDirection::set_global(dir, cx));
        let window = mount_with(cx, false, || {
            single(
                SkeletonShape::Rectangle,
                16.,
                SkeletonAppearance::Opaque,
                SkeletonAnimation::Wave,
            )
        });
        advance(cx, window, Duration::from_millis(1_000));
        let p1 = peak_stop(&on(cx, window, |window, _| overlay_paint(window)));
        advance(cx, window, Duration::from_millis(500));
        let p2 = peak_stop(&on(cx, window, |window, _| overlay_paint(window)));
        (p1, p2)
    };

    let (ltr_1, ltr_2) = sample(cx, gpui_kit::base::LayoutDirection::Ltr);
    let (rtl_1, rtl_2) = sample(cx, gpui_kit::base::LayoutDirection::Rtl);

    assert!(
        ltr_1 < ltr_2,
        "LTR wave should sweep rightwards ({ltr_1} -> {ltr_2})"
    );
    assert!(
        rtl_1 > rtl_2,
        "RTL wave should sweep leftwards ({rtl_1} -> {rtl_2})"
    );
    assert!(
        rtl_1 > 0.5 && ltr_1 < 0.5,
        "at 1s the RTL wave should be on the right half ({rtl_1}) and LTR on the left ({ltr_1})"
    );
}

fn assert_only_a_visible_skeleton_requests_another_frame(
    cx: &mut TestAppContext,
    animation: SkeletonAnimation,
) {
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
                .child(
                    Skeleton::new("skeleton")
                        .accessibility_label("Loading")
                        .w(px(64.))
                        .child(
                            SkeletonItem::new("item")
                                .with_item_size(px(16.))
                                .with_animation(animation),
                        ),
                )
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
        assert_eq!(frames_at(0.), 0, "{animation:?}: clipped requests no frame");
        assert_eq!(
            frames_at(-1.),
            1,
            "{animation:?}: one pixel visible requests one frame"
        );
        assert_eq!(
            frames_at(0.),
            0,
            "{animation:?}: scrolling out stops frame requests"
        );
        // Make a stale start time observable on the first frame back.
        clock.advance_clock(Duration::from_millis(500));
        assert_eq!(
            frames_at(-32.),
            1,
            "{animation:?}: scrolling back in restarts animation"
        );
    });

    // Both start with just the fully opaque stencil.
    on(cx, window, |window, cx| {
        let item = bounds_of(window, "item");
        let paints = painted_boxes_within(window, item);
        let stencil = cx.fluent().colors.neutral_stencil_1;
        assert!(!paints.is_empty());
        assert!(paints.iter().all(|paint| paint.has_background(stencil)));
    });

    // Advancing the clock after restart drives the animation visibly.
    match animation {
        SkeletonAnimation::Wave => {
            advance(cx, window, Duration::from_millis(1_000));
            let first = on(cx, window, |window, _| overlay_paint(window));
            assert!(
                first.iter().any(|paint| paint.contains("LinearGradient")),
                "Wave should paint moving gradient after restart: {first:?}"
            );
            advance(cx, window, Duration::from_millis(500));
            let later = on(cx, window, |window, _| overlay_paint(window));
            assert_ne!(first, later);
        }
        SkeletonAnimation::Pulse => {
            let stencil = cx.update(|cx| cx.fluent().colors.neutral_stencil_1);
            let faded = Hsla { a: 0.4, ..stencil };
            advance(cx, window, Duration::from_millis(500));
            let has_faded = on(cx, window, |window, _| {
                let item = bounds_of(window, "item");
                painted_boxes_within(window, item)
                    .iter()
                    .any(|painted| painted.has_background(faded))
            });
            assert!(
                has_faded,
                "Pulse should reach 0.4 opacity 500ms after restart"
            );
        }
        _ => unreachable!("unexpected animation: {animation:?}"),
    }

    on(cx, window, |window, cx| {
        window.simulate_next_frame(cx);
        set_reduce_motion_preference(ReduceMotionPreference::Reduce, cx);
        window.render_frame(cx);
        assert_eq!(
            window.simulate_next_frame(cx),
            0,
            "{animation:?}: reduced motion requests no frame"
        );
    });
}

#[gpui_kit::test]
fn only_a_visible_wave_skeleton_requests_another_frame(cx: &mut TestAppContext) {
    assert_only_a_visible_skeleton_requests_another_frame(cx, SkeletonAnimation::Wave);
}

#[gpui_kit::test]
fn only_a_visible_pulse_skeleton_requests_another_frame(cx: &mut TestAppContext) {
    assert_only_a_visible_skeleton_requests_another_frame(cx, SkeletonAnimation::Pulse);
}

fn assert_cached_skeleton_restarts_without_window_refresh(
    cx: &mut TestAppContext,
    animation: SkeletonAnimation,
) {
    use std::cell::Cell;
    use std::rc::Rc;

    use gpui_kit::{
        AnyElement, AppContext as _, Context, InteractiveElement as _, IntoElement, Render,
        ScrollHandle, StatefulInteractiveElement as _, StyleRefinement, point,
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
    let skel_renders = Rc::new(Cell::new(0));
    let sibling_renders = Rc::new(Cell::new(0));
    let skel_pane = cx.new({
        let renders = Rc::clone(&skel_renders);
        move |_| Pane {
            renders,
            build: Box::new(move || {
                Skeleton::new("skeleton")
                    .accessibility_label("Loading")
                    .w(px(64.))
                    .child(
                        SkeletonItem::new("item")
                            .with_item_size(px(16.))
                            .with_animation(animation),
                    )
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
                .size(px(64.))
                .overflow_y_scroll()
                .track_scroll(&handle)
                .child(div().h(px(64.)))
                .child(
                    skel_pane
                        .clone()
                        .cached(StyleRefinement::default().w(px(64.)).h(px(24.))),
                )
                .into_any_element(),
            sibling_pane
                .clone()
                .cached(StyleRefinement::default().size(px(16.)))
                .into_any_element(),
        ]
    });
    let root_id = root_entity.get().expect("root entity mounted");

    on(cx, window, |window, cx| {
        assert_eq!(
            window.simulate_next_frame(cx),
            0,
            "{animation:?}: clipped cached skeleton requests no frame"
        );
    });

    sibling_renders.set(0);
    let renders_before = skel_renders.get();
    scroll.set_offset(point(px(0.), px(-32.)));
    cx.update(|cx| cx.notify(root_id));
    assert_eq!(
        sibling_renders.get(),
        0,
        "{animation:?}: sibling cached view must stay replayed without window.refresh()"
    );
    assert!(skel_renders.get() > renders_before);

    // Advance the clock and deliver the queued frame (like the platform frame loop):
    // the callback notifies the cached view itself, so GPUI redraws only it without
    // window.refresh(), advancing the animation and queueing one more frame.
    let step = match animation {
        SkeletonAnimation::Wave => Duration::from_millis(1_000),
        SkeletonAnimation::Pulse => Duration::from_millis(500),
        _ => unreachable!("unexpected animation: {animation:?}"),
    };
    let renders_before_tick = skel_renders.get();
    cx.executor().advance_clock(step);
    on(cx, window, |window, cx| {
        assert_eq!(
            window.simulate_next_frame(cx),
            1,
            "{animation:?}: scrolling cached skeleton into view restarts animation"
        );
    });
    assert_eq!(sibling_renders.get(), 0);
    assert!(skel_renders.get() > renders_before_tick);
    on(cx, window, |window, cx| match animation {
        SkeletonAnimation::Wave => {
            let paints = overlay_paint(window);
            assert!(
                paints.iter().any(|p| p.contains("LinearGradient")),
                "Wave in cached view should advance without window.refresh(): {paints:?}"
            );
        }
        SkeletonAnimation::Pulse => {
            let stencil = cx.fluent().colors.neutral_stencil_1;
            let faded = Hsla { a: 0.4, ..stencil };
            let item = bounds_of(window, "item");
            assert!(
                painted_boxes_within(window, item)
                    .iter()
                    .any(|painted| painted.has_background(faded)),
                "Pulse in cached view should reach 0.4 without window.refresh()"
            );
        }
        _ => unreachable!("unexpected animation: {animation:?}"),
    });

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
fn cached_wave_skeleton_restarts_without_window_refresh(cx: &mut TestAppContext) {
    assert_cached_skeleton_restarts_without_window_refresh(cx, SkeletonAnimation::Wave);
}

#[gpui_kit::test]
fn cached_pulse_skeleton_restarts_without_window_refresh(cx: &mut TestAppContext) {
    assert_cached_skeleton_restarts_without_window_refresh(cx, SkeletonAnimation::Pulse);
}

#[gpui_kit::test]
fn collapsed_deferred_and_virtual_list_skeleton_pause_when_clipped(cx: &mut TestAppContext) {
    use std::cell::Cell;
    use std::rc::Rc;

    use fluent_components::{VirtualList, VirtualListScrollHandle};
    use gpui_kit::{
        InteractiveElement as _, ScrollHandle, StatefulInteractiveElement as _, anchored, deferred,
        point, size,
    };

    for animation in [SkeletonAnimation::Wave, SkeletonAnimation::Pulse] {
        cx.update(|cx| set_reduce_motion_preference(ReduceMotionPreference::Allow, cx));

        // Collapsed overflow-hidden panel.
        let collapsed = Rc::new(Cell::new(true));
        let window = mount(cx, SMALL_WINDOW, {
            let collapsed = Rc::clone(&collapsed);
            move |_, _| {
                let h = if collapsed.get() { px(0.) } else { px(24.) };
                vec![
                    div()
                        .w(px(64.))
                        .h(h)
                        .overflow_hidden()
                        .child(SkeletonItem::new("collapsed-item").with_animation(animation))
                        .into_any_element(),
                ]
            }
        });
        on(cx, window, |window, cx| {
            assert_eq!(window.simulate_next_frame(cx), 0, "{animation:?} collapsed");
            collapsed.set(false);
            window.render_frame(cx);
            assert_eq!(window.simulate_next_frame(cx), 1, "{animation:?} expanded");
        });

        // Deferred anchored popup with a scrollable viewport clipping the item.
        let popup_scroll = ScrollHandle::new();
        let window = mount(cx, SMALL_WINDOW, {
            let popup_scroll = popup_scroll.clone();
            move |_, _| {
                vec![
                    deferred(
                        anchored().position(point(px(20.), px(20.))).child(
                            div()
                                .id("popup-viewport")
                                .size(px(64.))
                                .overflow_y_scroll()
                                .track_scroll(&popup_scroll)
                                .child(div().h(px(64.)))
                                .child(SkeletonItem::new("popup-item").with_animation(animation)),
                        ),
                    )
                    .into_any_element(),
                ]
            }
        });
        on(cx, window, |window, cx| {
            assert_eq!(
                window.simulate_next_frame(cx),
                0,
                "{animation:?} deferred clipped"
            );
            popup_scroll.set_offset(point(px(0.), px(-32.)));
            window.render_frame(cx);
            assert_eq!(
                window.simulate_next_frame(cx),
                1,
                "{animation:?} deferred visible"
            );
            popup_scroll.set_offset(point(px(0.), px(0.)));
            window.render_frame(cx);
            assert_eq!(
                window.simulate_next_frame(cx),
                0,
                "{animation:?} deferred clipped again"
            );
        });

        // VirtualList row off-screen vs visible.
        let scroll = VirtualListScrollHandle::new();
        let sizes = Rc::new(vec![size(px(64.), px(40.)); 20]);
        let window = mount(cx, SMALL_WINDOW, {
            let scroll = scroll.clone();
            let sizes = Rc::clone(&sizes);
            move |_, cx| {
                let list = VirtualList::vertical(
                    "vl",
                    cx.entity(),
                    Rc::clone(&sizes),
                    &scroll,
                    move |_, range, _, _| {
                        range
                            .map(|ix| {
                                if ix == 15 {
                                    div()
                                        .w(px(64.))
                                        .h(px(40.))
                                        .child(
                                            SkeletonItem::new(("row-item", ix))
                                                .with_animation(animation),
                                        )
                                        .into_any_element()
                                } else {
                                    div().w(px(64.)).h(px(40.)).into_any_element()
                                }
                            })
                            .collect()
                    },
                );
                vec![div().w(px(64.)).h(px(80.)).child(list).into_any_element()]
            }
        });
        on(cx, window, |window, cx| {
            assert_eq!(
                window.simulate_next_frame(cx),
                0,
                "{animation:?} list offscreen"
            );
            scroll.scroll_to_item(15, gpui_kit::ScrollStrategy::Top);
            window.render_frame(cx);
            assert_eq!(
                window.simulate_next_frame(cx),
                1,
                "{animation:?} list visible"
            );
            scroll.scroll_to_item(0, gpui_kit::ScrollStrategy::Top);
            window.render_frame(cx);
            assert_eq!(
                window.simulate_next_frame(cx),
                0,
                "{animation:?} list offscreen again"
            );
        });
    }
}
