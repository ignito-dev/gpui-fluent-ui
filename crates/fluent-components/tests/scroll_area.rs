//! UI integration tests for [`fluent_components::layout::ScrollArea`].

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use common::{SMALL_WINDOW, bounds_of, mount, on, scrollbar_thumb, settle_frames};
use fluent_components::Button;
use fluent_components::layout::{ScrollArea, part};
use fluent_theme::ActiveFluentTheme as _;
use gpui_kit::base::{LayoutDirection, ScrollbarMode, TestSupportExt as _};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    AnyWindowHandle, InputEvent as _, InteractiveElement as _, IntoElement as _, KeyDownEvent,
    KeyUpEvent, Keystroke, ParentElement as _, Pixels, Role, ScrollDelta, ScrollHandle,
    Styled as _, TestAppContext, div, point, px, size,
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

/// A tall spacer between two buttons, under a header that does not scroll.
fn mount_controls(cx: &mut TestAppContext) -> AnyWindowHandle {
    mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            div()
                .w(WIDTH)
                .h(HEIGHT + ROW)
                .flex()
                .flex_col()
                .child(div().h(ROW).flex_none())
                .child(
                    ScrollArea::new("area")
                        .child(Button::new("near").label("Near"))
                        .child(div().h(px(400.)))
                        .child(Button::new("far").label("Far")),
                )
                .into_any_element(),
        ]
    })
}

#[gpui_kit::test]
fn tab_and_shift_tab_bring_the_focused_control_into_view(cx: &mut TestAppContext) {
    let window = mount_controls(cx);
    on(cx, window, |window, cx| window.render_frame(cx));
    let in_view = |cx: &mut TestAppContext, id: &'static str| {
        on(cx, window, |window, cx| window.render_frame(cx));
        on(cx, window, |window, _| {
            assert_eq!(window.find(id).focused(), Some(true));
            let (area, control) = (bounds_of(window, "area"), bounds_of(window, id));
            assert!(
                control.top() >= area.top() && control.bottom() <= area.bottom(),
                "{id} at {control:?} is outside {area:?}"
            );
        });
    };

    on(cx, window, |window, cx| window.press("tab", cx));
    in_view(cx, "near");
    on(cx, window, |window, cx| window.press("tab", cx));
    in_view(cx, "far");
    on(cx, window, |window, cx| window.press("shift-tab", cx));
    in_view(cx, "near");
}

/// A form in one column taller than the area: Tab brings the control itself
/// into view, with the key let go in an event of its own, as a person does.
#[gpui_kit::test]
fn tab_reveals_a_control_deep_in_one_tall_child(cx: &mut TestAppContext) {
    let window = mount_area(cx, || {
        ScrollArea::new("area").child(
            div()
                .flex()
                .flex_col()
                .child(div().h(px(400.)))
                .child(Button::new("save").label("Save"))
                .child(div().h(px(400.))),
        )
    });
    let keystroke = Keystroke::parse("tab").unwrap();
    let down = KeyDownEvent {
        keystroke: keystroke.clone(),
        is_held: false,
        prefer_character_input: false,
    };
    for event in [
        down.to_platform_input(),
        KeyUpEvent { keystroke }.to_platform_input(),
    ] {
        on(cx, window, |window, cx| window.dispatch_event(event, cx));
    }
    on(cx, window, |window, cx| window.render_frame(cx));
    on(cx, window, |window, _| {
        assert_eq!(window.find("save").focused(), Some(true));
        let (area, save) = (bounds_of(window, "area"), bounds_of(window, "save"));
        assert!(
            save.top() >= area.top() && save.bottom() <= area.bottom(),
            "{save:?} is outside {area:?}"
        );
    });
}

/// An area of one row, an inner area and ten rows, the inner one of five.
fn mount_nested(cx: &mut TestAppContext) -> (AnyWindowHandle, ScrollHandle, ScrollHandle) {
    let (outer, inner) = (ScrollHandle::new(), ScrollHandle::new());
    let window = mount_area(cx, {
        let (outer, inner) = (outer.clone(), inner.clone());
        move || {
            ScrollArea::new("area")
                .track_scroll(&outer)
                .child(
                    div().h(ROW * 2.).flex_none().child(
                        ScrollArea::new("inner")
                            .track_scroll(&inner)
                            .children(rows(5)),
                    ),
                )
                .children((10..20).map(|_| div().h(ROW)))
        }
    });
    (window, outer, inner)
}

#[gpui_kit::test]
fn the_wheel_moves_the_inner_area_until_its_end(cx: &mut TestAppContext) {
    let (window, outer, inner) = mount_nested(cx);
    let down = |cx: &mut TestAppContext, by: Pixels| {
        on(cx, window, |window, cx| {
            window.scroll("inner", ScrollDelta::Pixels(point(px(0.), -by)), cx);
        });
        on(cx, window, |window, cx| window.render_frame(cx));
    };

    down(cx, ROW);
    assert_eq!((inner.offset().y, outer.offset().y), (-ROW, px(0.)));
    // Past the inner end: the rest of this turn is the inner area's too.
    down(cx, ROW * 5.);
    assert_eq!((inner.offset().y, outer.offset().y), (ROW * -3., px(0.)));
    down(cx, ROW);
    assert_eq!((inner.offset().y, outer.offset().y), (ROW * -3., -ROW));
}

#[gpui_kit::test]
fn a_named_tab_stop_is_read_with_a_pages_keys(cx: &mut TestAppContext) {
    let handle = ScrollHandle::new();
    let window = mount_area(cx, {
        let handle = handle.clone();
        move || {
            ScrollArea::new("area")
                .tab_stop("Server log")
                .track_scroll(&handle)
                .children(rows(10))
        }
    });
    let press = |cx: &mut TestAppContext, key: &'static str| {
        on(cx, window, |window, cx| window.press(key, cx));
        on(cx, window, |window, cx| window.render_frame(cx));
    };

    press(cx, "tab");
    on(cx, window, |window, _| {
        let viewport = window.within("area").find(part::SCROLL_AREA_VIEWPORT);
        assert_eq!(viewport.focused(), Some(true));
        assert_eq!(viewport.role(), Some(Role::Region));
        assert_eq!(viewport.label(), Some("Server log"));
    });
    press(cx, "end");
    assert_eq!(handle.offset().y, HEIGHT - ROW * 10.);
    press(cx, "home");
    assert_eq!(handle.offset().y, px(0.));
    press(cx, "down");
    assert!(handle.offset().y < px(0.));
}

#[gpui_kit::test]
fn an_area_is_no_tab_stop_unless_asked(cx: &mut TestAppContext) {
    let window = mount_area(cx, || ScrollArea::new("area").children(rows(10)));
    on(cx, window, |window, cx| window.press("tab", cx));
    on(cx, window, |window, _| {
        let viewport = window.within("area").find(part::SCROLL_AREA_VIEWPORT);
        assert_ne!(viewport.focused(), Some(true));
    });
}

#[gpui_kit::test]
fn a_key_that_scrolls_goes_no_further(cx: &mut TestAppContext) {
    let seen = Rc::new(RefCell::new(Vec::new()));
    let window = mount(cx, SMALL_WINDOW, {
        let seen = seen.clone();
        move |_, _| {
            let seen = seen.clone();
            vec![
                div()
                    .on_key_down(move |event, _, _| {
                        seen.borrow_mut().push(event.keystroke.key.clone());
                    })
                    .w(WIDTH)
                    .h(HEIGHT)
                    .child(ScrollArea::new("area").tab_stop("Log").children(rows(10)))
                    .into_any_element(),
            ]
        }
    });
    for key in ["tab", "space", "down", "x"] {
        on(cx, window, |window, cx| window.press(key, cx));
    }
    let seen = seen.borrow();
    assert!(seen.iter().any(|key| key == "x"), "{seen:?}");
    assert!(
        !seen.iter().any(|key| key == "space" || key == "down"),
        "{seen:?}"
    );
}
