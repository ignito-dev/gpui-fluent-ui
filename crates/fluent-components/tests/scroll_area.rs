//! UI integration tests for [`fluent_components::layout::ScrollArea`].

mod common;

use common::{SMALL_WINDOW, bounds_of, mount, on, scrollbar_thumb, settle_frames};
use fluent_components::layout::{ScrollArea, part};
use fluent_theme::ActiveFluentTheme as _;
use gpui_kit::base::{LayoutDirection, ScrollbarMode, TestSupportExt as _};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    AnyWindowHandle, InteractiveElement as _, IntoElement as _, ParentElement as _, Pixels,
    ScrollDelta, ScrollHandle, Styled as _, TestAppContext, div, point, px, size,
};

const WIDTH: Pixels = px(200.);
const HEIGHT: Pixels = px(120.);
const ROW: Pixels = px(40.);

fn rows(count: usize) -> impl Iterator<Item = gpui_kit::AnyElement> {
    (0..count).map(|index| {
        div()
            .id(("row", index as u64))
            .test_support()
            .h(ROW)
            .w_full()
            .into_any_element()
    })
}

/// Mounts `"area"` in a box of `WIDTH` by `HEIGHT`.
fn mount_area(
    cx: &mut TestAppContext,
    build: impl Fn() -> ScrollArea + 'static,
) -> AnyWindowHandle {
    let window = mount(cx, SMALL_WINDOW, move |_, _| {
        vec![div().w(WIDTH).h(HEIGHT).child(build()).into_any_element()]
    });
    // The scrollbar reads the region's size from the frame before.
    on(cx, window, |window, cx| window.render_frame(cx));
    window
}

fn wheel(cx: &mut TestAppContext, window: AnyWindowHandle, x: Pixels, y: Pixels) {
    on(cx, window, |window, cx| {
        window.scroll("area", ScrollDelta::Pixels(point(x, y)), cx);
    });
    on(cx, window, |window, cx| window.render_frame(cx));
}

fn top(cx: &mut TestAppContext, window: AnyWindowHandle, index: usize) -> Pixels {
    on(cx, window, |window, _| {
        bounds_of(window, ("row", index as u64)).top() - bounds_of(window, "area").top()
    })
}

#[gpui_kit::test]
fn it_fills_its_parent_and_scrolls_rows_at_their_own_height(cx: &mut TestAppContext) {
    let window = mount_area(cx, || ScrollArea::new("area").children(rows(10)));

    on(cx, window, |window, _| {
        assert_eq!(bounds_of(window, "area").size, size(WIDTH, HEIGHT));
        assert_eq!(bounds_of(window, ("row", 0u64)).size.height, ROW);
    });
    wheel(cx, window, px(0.), -ROW);
    assert_eq!(top(cx, window, 1), px(0.));
}

#[gpui_kit::test]
fn a_largest_height_is_enough_to_bound_it(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            ScrollArea::new("area")
                .h_auto()
                .max_h(HEIGHT)
                .w(WIDTH)
                .children(rows(10))
                .into_any_element(),
        ]
    });

    on(cx, window, |window, _| {
        assert_eq!(bounds_of(window, "area").size.height, HEIGHT);
        let viewport = window.within("area").find(part::SCROLL_AREA_VIEWPORT);
        assert_eq!(viewport.bounds().size.height, HEIGHT);
    });
    wheel(cx, window, px(0.), -ROW);
    assert_eq!(top(cx, window, 1), px(0.));
}

#[gpui_kit::test]
fn padding_and_gap_surround_the_children(cx: &mut TestAppContext) {
    let window = mount_area(cx, || {
        ScrollArea::new("area")
            .p(px(8.))
            .gap(px(4.))
            .children(rows(10))
    });

    assert_eq!(top(cx, window, 0), px(8.));
    assert_eq!(top(cx, window, 1), ROW + px(12.));
}

#[gpui_kit::test]
fn the_scrollbar_is_fluents_and_shows_while_scrolling(cx: &mut TestAppContext) {
    let window = mount_area(cx, || ScrollArea::new("area").children(rows(10)));
    let thumb = |cx: &mut TestAppContext| {
        on(cx, window, |window, cx| {
            scrollbar_thumb(window, bounds_of(window, "area"), cx)
        })
    };

    assert_eq!(thumb(cx), None, "hidden at rest, as a list's is");
    wheel(cx, window, px(0.), -ROW);
    settle_frames(cx, window);
    let drawn = thumb(cx).expect("a thumb after scrolling");
    on(cx, window, |window, _| {
        assert!(drawn.right() > bounds_of(window, "area").right() - px(12.));
    });
}

#[gpui_kit::test]
fn in_right_to_left_the_scrollbar_is_on_the_left(cx: &mut TestAppContext) {
    cx.update(|cx| LayoutDirection::Rtl.set_global(cx));
    let window = mount_area(cx, || {
        ScrollArea::new("area")
            .scrollbar_mode(ScrollbarMode::Always)
            .children(rows(10))
    });

    on(cx, window, |window, cx| {
        let area = bounds_of(window, "area");
        let inset = cx.fluent().spacing.horizontal.xs;
        let thumb = scrollbar_thumb(window, area, cx).expect("a thumb");
        assert_eq!(thumb.left(), area.left() + inset);
    });
}

#[gpui_kit::test]
fn sideways_and_both_ways(cx: &mut TestAppContext) {
    let wide = || div().id("wide").test_support().w(px(600.)).h(px(20.));
    let handle = ScrollHandle::new();
    let window = mount_area(cx, {
        let handle = handle.clone();
        move || {
            ScrollArea::new("area")
                .horizontal()
                .track_scroll(&handle)
                .child(wide())
        }
    });
    on(cx, window, |window, _| {
        assert_eq!(bounds_of(window, "wide").size.width, px(600.));
    });
    assert_eq!(handle.max_offset().x, px(600.) - WIDTH);
    assert_eq!(handle.max_offset().y, px(0.));

    let handle = ScrollHandle::new();
    mount_area(cx, {
        let handle = handle.clone();
        move || {
            ScrollArea::new("area")
                .both()
                .track_scroll(&handle)
                .child(wide())
                .children(rows(10))
        }
    });
    assert_eq!(handle.max_offset().x, px(600.) - WIDTH);
    assert_eq!(handle.max_offset().y, ROW * 10. + px(20.) - HEIGHT);
}
