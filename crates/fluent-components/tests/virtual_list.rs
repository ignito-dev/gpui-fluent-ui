//! UI integration tests for [`fluent_components::VirtualList`].
//!
//! The virtualization is upstream's. These prove it still works through the
//! Fluent wrapper: only the rows in view are built, the wheel and the
//! scrollbar scroll it, the handle scrolls it to an item, and the one thing
//! the wrapper draws, the scrollbar, is in the theme's colour.

mod common;

use std::rc::Rc;

use common::{Fixture, announced, announced_node, bounds_of, mount, on, painted_boxes_within};
use fluent_components::virtual_list::{ScrollStrategy, ScrollbarMode};
use fluent_components::{VirtualList, VirtualListScrollHandle};
use fluent_theme::{ActiveFluentTheme as _, FluentAppearance, FluentTheme};
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::test::{TestEventExt as _, TestWindowExt as _};
use gpui_kit::{
    AnyElement, AnyWindowHandle, Bounds, Context, ElementId, InteractiveElement as _,
    IntoElement as _, MouseButton, ParentElement as _, Pixels, Role, ScrollDelta, Size,
    Styled as _, TestAppContext, Window, div, point, px, size,
};

/// How many rows the lists under test hold: far more than a window shows.
const ROWS: usize = 10_000;
/// The height of every row of the uniform list.
const ROW: Pixels = px(32.);
/// The box the list is given.
const VIEWPORT: Size<Pixels> = size(px(300.), px(320.));
/// The window the list is mounted in.
const WINDOW: Size<Pixels> = size(px(640.), px(480.));

fn row_id(ix: usize) -> ElementId {
    ("row", ix).into()
}

fn row(ix: usize, height: Pixels) -> AnyElement {
    div()
        .id(row_id(ix))
        .test_support()
        .w_full()
        .h(height)
        .child(format!("Row {ix}"))
        .into_any_element()
}

/// Mounts a vertical list, `"list"`, of rows whose heights are `sizes`.
fn mount_rows(
    cx: &mut TestAppContext,
    sizes: Vec<Pixels>,
    scroll: &VirtualListScrollHandle,
    build: impl Fn(VirtualList) -> VirtualList + 'static,
) -> AnyWindowHandle {
    let sizes: Rc<Vec<Size<Pixels>>> = Rc::new(
        sizes
            .into_iter()
            .map(|height| size(VIEWPORT.width, height))
            .collect(),
    );
    let scroll = scroll.clone();
    mount(cx, WINDOW, move |_, cx: &mut Context<Fixture>| {
        let heights = sizes.clone();
        let list = VirtualList::vertical(
            "list",
            cx.entity(),
            sizes.clone(),
            &scroll,
            move |_: &mut Fixture, range, _: &mut Window, _: &mut Context<Fixture>| {
                range
                    .map(|ix| row(ix, heights[ix].height))
                    .collect::<Vec<_>>()
            },
        );
        vec![
            div()
                .w(VIEWPORT.width)
                .h(VIEWPORT.height)
                .child(build(list))
                .into_any_element(),
        ]
    })
}

fn mount_uniform(cx: &mut TestAppContext, scroll: &VirtualListScrollHandle) -> AnyWindowHandle {
    mount_rows(cx, vec![ROW; ROWS], scroll, |list| list)
}

/// The rows the last frame built, in order.
fn built_rows(cx: &mut TestAppContext, window: AnyWindowHandle) -> Vec<usize> {
    on(cx, window, |window, _| {
        (0..ROWS)
            .filter(|ix| window.try_find(row_id(*ix)).is_some())
            .collect()
    })
}

fn frame(cx: &mut TestAppContext, window: AnyWindowHandle) {
    on(cx, window, |window, cx| window.render_frame(cx));
}

fn row_bounds(cx: &mut TestAppContext, window: AnyWindowHandle, ix: usize) -> Bounds<Pixels> {
    on(cx, window, |window, _| bounds_of(window, row_id(ix)))
}

fn list_bounds(cx: &mut TestAppContext, window: AnyWindowHandle) -> Bounds<Pixels> {
    on(cx, window, |window, _| bounds_of(window, "list"))
}

#[gpui_kit::test]
fn only_the_rows_in_view_are_built(cx: &mut TestAppContext) {
    let scroll = VirtualListScrollHandle::new();
    let window = mount_uniform(cx, &scroll);

    let built = built_rows(cx, window);
    // Ten rows fill the box; upstream builds a couple past the edge.
    assert_eq!(built.first(), Some(&0));
    assert!(built.len() >= 10, "{built:?}");
    assert!(built.len() <= 13, "{built:?}");
    assert_eq!(built, (0..built.len()).collect::<Vec<_>>());

    // The list fills the box it was given, and the first row starts at its top.
    let list = list_bounds(cx, window);
    assert_eq!(list.size, VIEWPORT);
    let first = row_bounds(cx, window, 0);
    assert_eq!(first.origin, list.origin);
    assert_eq!(first.size.height, ROW);
}

#[gpui_kit::test]
fn the_wheel_scrolls_the_rows(cx: &mut TestAppContext) {
    let scroll = VirtualListScrollHandle::new();
    let window = mount_uniform(cx, &scroll);

    // A hundred rows down.
    on(cx, window, |window, cx| {
        window.scroll(
            "list",
            ScrollDelta::Pixels(point(px(0.), -(ROW * 100.))),
            cx,
        );
    });
    frame(cx, window);

    let built = built_rows(cx, window);
    assert_eq!(built.first(), Some(&100), "{built:?}");
    assert!(built.len() <= 13, "{built:?}");
    assert_eq!(scroll.offset().y, -(ROW * 100.));
    let list = list_bounds(cx, window);
    assert_eq!(row_bounds(cx, window, 100).origin.y, list.origin.y);
}

#[gpui_kit::test]
fn the_handle_scrolls_to_an_item(cx: &mut TestAppContext) {
    let scroll = VirtualListScrollHandle::new();
    let window = mount_uniform(cx, &scroll);
    let list = list_bounds(cx, window);

    // An item below the view is brought to the bottom edge.
    scroll.scroll_to_item(5_000, ScrollStrategy::Top);
    frame(cx, window);
    let target = row_bounds(cx, window, 5_000);
    assert_eq!(target.bottom(), list.bottom());
    assert!(built_rows(cx, window).contains(&5_000));

    // An item above the view is brought to the top edge.
    scroll.scroll_to_item(40, ScrollStrategy::Top);
    frame(cx, window);
    assert_eq!(row_bounds(cx, window, 40).origin.y, list.origin.y);

    // Centred, the item's middle is the list's.
    scroll.scroll_to_item(700, ScrollStrategy::Center);
    frame(cx, window);
    let centred = row_bounds(cx, window, 700);
    assert_eq!(
        centred.origin.y + centred.size.height / 2.,
        list.origin.y + list.size.height / 2.
    );
}

#[gpui_kit::test]
fn the_handle_scrolls_to_the_bottom(cx: &mut TestAppContext) {
    let scroll = VirtualListScrollHandle::new();
    let window = mount_uniform(cx, &scroll);

    scroll.scroll_to_bottom();
    frame(cx, window);

    let built = built_rows(cx, window);
    assert_eq!(built.last(), Some(&(ROWS - 1)), "{built:?}");
    let list = list_bounds(cx, window);
    assert_eq!(row_bounds(cx, window, ROWS - 1).bottom(), list.bottom());
}

#[gpui_kit::test]
fn rows_of_different_heights_are_laid_out_by_their_own(cx: &mut TestAppContext) {
    let scroll = VirtualListScrollHandle::new();
    let heights = vec![px(20.), px(48.), px(32.), px(64.), px(20.), px(400.)];
    let window = mount_rows(cx, heights, &scroll, |list| list.gap(px(4.)));
    let list = list_bounds(cx, window);

    // Each row starts where the rows above it, and the gaps between, end.
    let mut top = list.origin.y;
    for (ix, height) in [px(20.), px(48.), px(32.), px(64.), px(20.)]
        .into_iter()
        .enumerate()
    {
        let row = row_bounds(cx, window, ix);
        assert_eq!(row.origin.y, top, "row {ix}");
        assert_eq!(row.size.height, height, "row {ix}");
        top += height + px(4.);
    }

    // The gap went to the rows and not to the frame, which holds the list
    // and the scrollbar: it still fills its box.
    assert_eq!(list.size, VIEWPORT);
}

#[gpui_kit::test]
fn padding_is_around_the_rows(cx: &mut TestAppContext) {
    let scroll = VirtualListScrollHandle::new();
    let window = mount_rows(cx, vec![ROW; 100], &scroll, |list| list.p(px(8.)));
    let list = list_bounds(cx, window);

    let first = row_bounds(cx, window, 0);
    assert_eq!(first.origin.y, list.origin.y + px(8.));
    assert_eq!(first.origin.x, list.origin.x + px(8.));
    assert_eq!(list.size, VIEWPORT);
}

#[gpui_kit::test]
fn a_horizontal_list_builds_the_columns_in_view(cx: &mut TestAppContext) {
    let scroll = VirtualListScrollHandle::new();
    let column = px(80.);
    let sizes: Rc<Vec<Size<Pixels>>> = Rc::new(vec![size(column, px(40.)); 2_000]);
    let handle = scroll.clone();
    let window = mount(cx, WINDOW, move |_, cx: &mut Context<Fixture>| {
        let list = VirtualList::horizontal(
            "list",
            cx.entity(),
            sizes.clone(),
            &handle,
            move |_: &mut Fixture, range, _: &mut Window, _: &mut Context<Fixture>| {
                range
                    .map(|ix| {
                        div()
                            .id(row_id(ix))
                            .test_support()
                            .w(column)
                            .h(px(40.))
                            .child(format!("{ix}"))
                    })
                    .collect::<Vec<_>>()
            },
        );
        assert!(!list.is_vertical());
        assert_eq!(list.item_count(), 2_000);
        vec![div().w(px(400.)).h(px(40.)).child(list).into_any_element()]
    });

    let built = built_rows(cx, window);
    assert_eq!(built.first(), Some(&0));
    assert!(built.len() >= 5 && built.len() <= 8, "{built:?}");

    scroll.scroll_to_item(1_000, ScrollStrategy::Center);
    frame(cx, window);
    let list = list_bounds(cx, window);
    let centred = row_bounds(cx, window, 1_000);
    assert_eq!(
        centred.origin.x + centred.size.width / 2.,
        list.origin.x + list.size.width / 2.
    );
}

/// The scrollbar's thumb: the one box inside the list painted in `color`.
fn thumb(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    color: gpui_kit::Hsla,
) -> Option<Bounds<Pixels>> {
    on(cx, window, |window, _| {
        let list = bounds_of(window, "list");
        painted_boxes_within(window, list)
            .into_iter()
            .find(|painted| painted.has_background(color))
            .map(|painted| painted.bounds)
    })
}

#[gpui_kit::test]
fn the_scrollbar_is_drawn_from_the_theme_and_follows_it(cx: &mut TestAppContext) {
    let scroll = VirtualListScrollHandle::new();
    let window = mount_rows(cx, vec![ROW; ROWS], &scroll, |list| {
        list.scrollbar_mode(ScrollbarMode::Always)
    });
    // The scrollbar reads the list's size from the frame before.
    frame(cx, window);

    let light = cx.read(|cx| cx.fluent().colors.scrollbar_overlay);
    let spacing = cx.read(|cx| cx.fluent().spacing.horizontal);
    let list = list_bounds(cx, window);
    let drawn = thumb(cx, window, light).expect("a thumb in the light theme's colour");
    // At rest: the spacing ladder's 6px, 4px in from the list's edge.
    assert_eq!(drawn.size.width, spacing.s_nudge);
    assert_eq!(list.right() - drawn.right(), spacing.xs);

    for appearance in [FluentAppearance::Dark, FluentAppearance::HighContrast] {
        cx.update(|cx| FluentTheme::change(appearance, cx));
        frame(cx, window);
        let color = cx.read(|cx| cx.fluent().colors.scrollbar_overlay);
        assert_ne!(color, light);
        assert!(
            thumb(cx, window, color).is_some(),
            "no thumb in the colour of {appearance:?}"
        );
        assert!(thumb(cx, window, light).is_none());
    }
}

#[gpui_kit::test]
fn rtl_places_the_vertical_scrollbar_on_the_left(cx: &mut TestAppContext) {
    cx.update(|cx| gpui_kit::base::LayoutDirection::Rtl.set_global(cx));
    let scroll = VirtualListScrollHandle::new();
    let window = mount_rows(cx, vec![ROW; ROWS], &scroll, |list| {
        list.scrollbar_mode(ScrollbarMode::Always)
    });
    frame(cx, window);
    let list = list_bounds(cx, window);
    let color = cx.read(|cx| cx.fluent().colors.scrollbar_overlay);
    let drawn = thumb(cx, window, color).expect("a vertical scrollbar thumb");
    assert_eq!(
        drawn.left() - list.left(),
        cx.read(|cx| cx.fluent().spacing.horizontal.xs)
    );
}

#[gpui_kit::test]
fn dragging_the_thumb_scrolls_the_list(cx: &mut TestAppContext) {
    let scroll = VirtualListScrollHandle::new();
    let window = mount_rows(cx, vec![ROW; 200], &scroll, |list| {
        list.scrollbar_mode(ScrollbarMode::Always)
    });
    frame(cx, window);
    let color = cx.read(|cx| cx.fluent().colors.scrollbar_overlay);
    let before = thumb(cx, window, color).expect("a thumb");
    let from = before.center();
    let to = point(from.x, from.y + px(100.));

    on(cx, window, |window, cx| {
        window.pointer_move(from, None, cx);
        window.pointer_down(from, MouseButton::Left, cx);
        window.pointer_move(to, Some(MouseButton::Left), cx);
        window.pointer_up(to, MouseButton::Left, cx);
    });
    frame(cx, window);

    assert!(scroll.offset().y < px(0.), "{:?}", scroll.offset());
    let built = built_rows(cx, window);
    assert!(built.first().is_some_and(|first| *first > 0), "{built:?}");
}

#[gpui_kit::test]
fn a_named_list_is_a_list_and_an_unnamed_one_is_not_in_the_tree(cx: &mut TestAppContext) {
    let scroll = VirtualListScrollHandle::new();
    let window = mount_rows(cx, vec![ROW; 50], &scroll, |list| {
        list.accessibility_label("Tasks")
    });
    on(cx, window, |window, _| {
        let list = window.find("list");
        assert_eq!(list.role(), Some(Role::List));
        assert_eq!(list.label(), Some("Tasks"));
    });

    let scroll = VirtualListScrollHandle::new();
    let window = mount_rows(cx, vec![ROW; 50], &scroll, |list| list);
    on(cx, window, |window, _| {
        let list = window.find("list");
        assert_eq!(list.role(), None);
        assert_eq!(list.label(), None);
    });
}

// The rows out of view are not built, so only the list can say how many
// there are; the platforms read the set's size from it and never from a row.
#[gpui_kit::test]
fn a_named_list_says_how_many_items_it_holds_in_view_or_not(cx: &mut TestAppContext) {
    let scroll = VirtualListScrollHandle::new();
    let window = mount_rows(cx, vec![ROW; ROWS], &scroll, |list| {
        list.accessibility_label("Tasks")
    });
    let built = built_rows(cx, window);
    assert!(built.len() < ROWS, "only the rows in view are built");
    let nodes = announced(cx, window);
    let list = announced_node(&nodes, "list");
    assert_eq!(list["role"], "List");
    assert_eq!(list["size_of_set"].as_u64(), Some(ROWS as u64));
}
