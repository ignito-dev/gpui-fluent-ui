//! UI integration tests for [`fluent_components::Splitter`].
//!
//! A splitter has no Fluent UI React reference, so the numbers of the
//! tokens table in `docs/components/splitter.md` are asserted here, one by
//! one.

mod common;

use std::cell::Cell;
use std::rc::Rc;

use common::{PaintedBox, bounds_of, mount, on, painted_boxes};
use fluent_components::Splitter;
use fluent_components::splitter::part;
use fluent_theme::ActiveFluentTheme as _;
use gpui_kit::test::{TestEventExt as _, TestWindowExt as _};
use gpui_kit::{
    AnyWindowHandle, Axis, Bounds, Hsla, IntoElement as _, MouseButton, ParentElement as _, Pixels,
    Role, Styled as _, TestAppContext, Window, div, point, px, size,
};

/// The room the splitter shares in every test.
const ROOM: (f32, f32) = (600., 300.);

fn painted_at(window: &Window, bounds: Bounds<Pixels>) -> Vec<PaintedBox> {
    painted_boxes(window)
        .into_iter()
        .filter(|painted| painted.bounds == bounds)
        .collect()
}

/// A splitter of `axis` in a box of [`ROOM`], its start pane 200px, telling
/// `resized` each size it is moved to.
fn mount_splitter(
    cx: &mut TestAppContext,
    axis: Axis,
    resized: Rc<Cell<Option<Pixels>>>,
) -> AnyWindowHandle {
    mount(cx, size(px(700.), px(400.)), move |_, _| {
        let resized = resized.clone();
        vec![
            div()
                .w(px(ROOM.0))
                .h(px(ROOM.1))
                .child(
                    Splitter::new("split")
                        .axis(axis)
                        .start(div().size_full())
                        .end(div().size_full())
                        .start_size(px(200.))
                        .accessibility_label("Resize the views")
                        .on_resize(move |size, _, _| resized.set(Some(*size))),
                )
                .into_any_element(),
        ]
    })
}

fn line(window: &mut Window) -> Bounds<Pixels> {
    window.within("split").find(part::LINE).bounds()
}

fn line_colour(window: &mut Window, cx: &gpui_kit::App) -> Option<Hsla> {
    let colors = &cx.fluent().colors;
    let bounds = line(window);
    let painted = painted_at(window, bounds);
    [
        colors.neutral_stroke_2,
        colors.neutral_stroke_1_hover,
        colors.compound_brand_stroke,
    ]
    .into_iter()
    .find(|colour| painted.iter().any(|quad| quad.has_background(*colour)))
}

/// The line is a 1px colorNeutralStroke2 hairline down the splitter's whole
/// height, where the start pane ends; the panes share the rest.
#[gpui_kit::test]
fn the_line_is_a_1px_stroke_2_hairline_between_the_panes(cx: &mut TestAppContext) {
    let window = mount_splitter(cx, Axis::Horizontal, Rc::default());
    on(cx, window, |window, cx| window.render_frame(cx));
    on(cx, window, |window, cx| {
        let split = bounds_of(window, "split");
        let start = window.within("split").find(part::START).bounds();
        let end = window.within("split").find(part::END).bounds();
        let line = line(window);
        assert_eq!(cx.fluent().stroke.thin, px(1.));
        assert_eq!(line.size.width, px(1.));
        assert_eq!(line.size.height, split.size.height);
        assert_eq!(start.size.width, px(200.));
        assert_eq!(line.left(), start.right());
        assert_eq!(end.right(), split.right());
        assert_eq!(start.size.width + end.size.width, split.size.width);
        assert_eq!(
            line_colour(window, cx),
            Some(cx.fluent().colors.neutral_stroke_2)
        );
    });
}

/// Base's band takes the pointer 4px either side of the line: 9px.
#[gpui_kit::test]
fn the_band_is_the_line_and_4px_either_side(cx: &mut TestAppContext) {
    let window = mount_splitter(cx, Axis::Horizontal, Rc::default());
    on(cx, window, |window, _| {
        let band = window.within("split").find_all(part::BAND);
        assert_eq!(band.len(), 1);
        let band = band[0].bounds();
        let line = line(window);
        assert_eq!(band.size.width, px(9.));
        assert_eq!(line.left() - band.left(), px(4.));
        assert_eq!(band.right() - line.right(), px(4.));
    });
}

/// Under the pointer the line is colorNeutralStroke1Hover with a centred
/// 3px × 24px pill grip, and held down both take colorCompoundBrandStroke.
#[gpui_kit::test]
fn the_line_darkens_under_the_pointer_and_takes_the_brand_while_held(cx: &mut TestAppContext) {
    let window = mount_splitter(cx, Axis::Horizontal, Rc::default());
    let has_grip = |window: &Window, color: Hsla| {
        painted_boxes(window)
            .into_iter()
            .any(|quad| quad.bounds.size == size(px(3.), px(24.)) && quad.has_background(color))
    };
    on(cx, window, |window, cx| {
        let colors = cx.fluent().colors;
        assert!(!has_grip(window, colors.neutral_stroke_2));
        assert!(!has_grip(window, colors.neutral_stroke_1_hover));
        let centre = line(window).center();
        window.pointer_move(centre, None, cx);
        window.render_frame(cx);
        assert_eq!(line_colour(window, cx), Some(colors.neutral_stroke_1_hover));
        assert!(has_grip(window, colors.neutral_stroke_1_hover));
        window.pointer_down(centre, MouseButton::Left, cx);
        window.render_frame(cx);
        assert_eq!(line_colour(window, cx), Some(colors.compound_brand_stroke));
        assert!(has_grip(window, colors.compound_brand_stroke));
    });
}

/// Dragging the line moves it, and the application is told the start
/// pane's new size when the drag ends.
#[gpui_kit::test]
fn dragging_the_line_resizes_the_panes(cx: &mut TestAppContext) {
    let resized = Rc::new(Cell::new(None));
    let window = mount_splitter(cx, Axis::Horizontal, resized.clone());
    on(cx, window, |window, cx| {
        let from = line(window).center();
        window.drag(from, point(from.x + px(80.), from.y), cx);
        window.render_frame(cx);
        let start = window.within("split").find(part::START).bounds();
        assert!(
            (start.size.width - px(280.)).abs() <= px(1.),
            "{:?}",
            start.size.width
        );
        assert_eq!(resized.get(), Some(start.size.width));
    });
}

/// The line is a tab stop; Right and Left move it by spacingHorizontalL
/// (16px), Home and End as far as it goes, and each move is reported.
#[gpui_kit::test]
fn the_arrow_keys_move_the_line_by_16px(cx: &mut TestAppContext) {
    let resized = Rc::new(Cell::new(None));
    let window = mount_splitter(cx, Axis::Horizontal, resized.clone());
    on(cx, window, |window, cx| {
        assert_eq!(cx.fluent().spacing.horizontal.l, px(16.));
        window.press("tab", cx);
        assert_eq!(
            window.within("split").find(part::LINE).focused(),
            Some(true)
        );
        window.press("right", cx);
        window.render_frame(cx);
        assert_eq!(resized.get(), Some(px(216.)));
        let start = window.within("split").find(part::START).bounds();
        assert_eq!(start.size.width, px(216.));
        window.press("left", cx);
        window.press("left", cx);
        window.render_frame(cx);
        assert_eq!(resized.get(), Some(px(184.)));
        // Up and Down belong to a vertical splitter.
        window.press("down", cx);
        assert_eq!(resized.get(), Some(px(184.)));
        // Home and End go as far as the least size of a pane, 100px.
        window.press("home", cx);
        window.render_frame(cx);
        assert_eq!(resized.get(), Some(px(100.)));
        window.press("end", cx);
        window.render_frame(cx);
        assert_eq!(resized.get(), Some(px(ROOM.0 - 100.)));
    });
}

/// Up and Down move a vertical splitter's level line.
#[gpui_kit::test]
fn up_and_down_move_a_vertical_line(cx: &mut TestAppContext) {
    let resized = Rc::new(Cell::new(None));
    let window = mount_splitter(cx, Axis::Vertical, resized.clone());
    on(cx, window, |window, cx| {
        let split = bounds_of(window, "split");
        let line = line(window);
        assert_eq!(line.size.height, px(1.));
        assert_eq!(line.size.width, split.size.width);
        window.press("tab", cx);
        // 200 of 300 leaves the end pane its least 100px: Up first.
        window.press("up", cx);
        window.render_frame(cx);
        assert_eq!(resized.get(), Some(px(184.)));
        window.press("down", cx);
        window.render_frame(cx);
        assert_eq!(resized.get(), Some(px(200.)));
        window.press("right", cx);
        assert_eq!(resized.get(), Some(px(200.)));
    });
}

/// With keyboard focus the line has a strokeWidthThick colorStrokeFocus2
/// ring just outside it; a press on the line does not focus it.
#[gpui_kit::test]
fn keyboard_focus_rings_the_line_and_a_press_does_not_focus_it(cx: &mut TestAppContext) {
    let window = mount_splitter(cx, Axis::Horizontal, Rc::default());
    on(cx, window, |window, cx| {
        let centre = line(window).center();
        window.pointer_down(centre, MouseButton::Left, cx);
        window.pointer_up(centre, MouseButton::Left, cx);
        window.render_frame(cx);
        assert_ne!(
            window.within("split").find(part::LINE).focused(),
            Some(true)
        );

        window.press("tab", cx);
        let theme = cx.fluent().clone();
        assert_eq!(theme.stroke.thick, px(2.));
        let ring = window.within("split").find(part::FOCUS_INDICATOR).bounds();
        let line = line(window);
        assert_eq!(line.left() - ring.left(), px(2.));
        assert_eq!(ring.right() - line.right(), px(2.));
        assert_eq!(ring.top(), line.top());
        assert_eq!(ring.bottom(), line.bottom());
        let painted = painted_at(window, ring);
        assert!(
            painted
                .iter()
                .any(|quad| quad.border_color == theme.colors.stroke_focus_2
                    && quad.has_uniform_border(px(2.))
                    && quad.has_uniform_radius(theme.radius.small)),
            "{painted:?}"
        );
    });
}

/// The line is a splitter named by its label, upright between side-by-side
/// panes, whose value is the start pane's share of the room in percent.
#[gpui_kit::test]
fn the_line_is_a_named_splitter_whose_value_is_its_place(cx: &mut TestAppContext) {
    let window = mount_splitter(cx, Axis::Horizontal, Rc::default());
    on(cx, window, |window, cx| window.render_frame(cx));
    on(cx, window, |window, _| {
        let line = window.within("split").find(part::LINE);
        assert_eq!(line.role(), Some(Role::Splitter));
        assert_eq!(line.label(), Some("Resize the views"));
        // 200 of 600.
        assert_eq!(line.numeric_value(), Some(33.));
    });
}

#[test]
fn readers_report_what_the_builders_set() {
    assert!(!Splitter::new("split").is_vertical());
    assert!(Splitter::new("split").vertical().is_vertical());
    assert!(Splitter::new("split").axis(Axis::Vertical).is_vertical());
}

/// Updating `start_size` on a later rebuild resizes the start pane, and
/// round-tripping `on_resize` -> store -> `start_size` works after frame 1.
#[gpui_kit::test]
fn changing_start_size_on_rebuild_updates_the_first_panel(cx: &mut TestAppContext) {
    let start_size = Rc::new(Cell::new(px(200.)));
    let window = mount(cx, size(px(700.), px(400.)), {
        let start_size = start_size.clone();
        move |_, _| {
            let store = start_size.clone();
            vec![
                div()
                    .w(px(ROOM.0))
                    .h(px(ROOM.1))
                    .child(
                        Splitter::new("split")
                            .start(div().size_full())
                            .end(div().size_full())
                            .start_size(start_size.get())
                            .on_resize(move |size, _, _| store.set(*size)),
                    )
                    .into_any_element(),
            ]
        }
    });
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.within("split").find(part::START).bounds().size.width,
            px(200.)
        );
        // Dragging stores the new size via on_resize and round-trips cleanly.
        let from = line(window).center();
        window.drag(from, point(from.x + px(80.), from.y), cx);
        window.render_frame(cx);
        let after_drag = window.within("split").find(part::START).bounds().size.width;
        assert!((after_drag - px(280.)).abs() <= px(1.), "{after_drag:?}");
        assert_eq!(start_size.get(), after_drag);

        // Programmatically changing `start_size` on rebuild moves the divider.
        start_size.set(px(360.));
        window.render_frame(cx);
        window.render_frame(cx);
        assert_eq!(
            window.within("split").find(part::START).bounds().size.width,
            px(360.)
        );
        assert_eq!(
            window.within("split").find(part::END).bounds().size.width,
            px(ROOM.0 - 360.)
        );
    });
}

/// Custom `min_size` applies to both start and end panes horizontally and
/// vertically, and clamps to at most half the container.
#[gpui_kit::test]
fn custom_min_size_applies_to_both_panes_horizontally_and_vertically(cx: &mut TestAppContext) {
    // Horizontal with min_size < 100px: end pane is not stuck at Base's 100px default.
    let window = mount(cx, size(px(700.), px(400.)), |_, _| {
        vec![
            div()
                .w(px(600.))
                .h(px(300.))
                .child(
                    Splitter::new("split")
                        .start(div().size_full())
                        .end(div().size_full())
                        .start_size(px(300.))
                        .min_size(px(40.)),
                )
                .into_any_element(),
        ]
    });
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        window.press("tab", cx);
        window.press("home", cx);
        window.render_frame(cx);
        assert_eq!(
            window.within("split").find(part::START).bounds().size.width,
            px(40.)
        );
        window.press("end", cx);
        window.render_frame(cx);
        assert_eq!(
            window.within("split").find(part::START).bounds().size.width,
            px(560.)
        );
        assert_eq!(
            window.within("split").find(part::END).bounds().size.width,
            px(40.)
        );
    });

    // Vertical with custom min_size > 100px and < 100px.
    for min in [px(40.), px(120.)] {
        let window = mount(cx, size(px(700.), px(400.)), move |_, _| {
            vec![
                div()
                    .w(px(400.))
                    .h(px(300.))
                    .child(
                        Splitter::new("split")
                            .vertical()
                            .start(div().size_full())
                            .end(div().size_full())
                            .start_size(px(150.))
                            .min_size(min),
                    )
                    .into_any_element(),
            ]
        });
        on(cx, window, |window, cx| {
            window.render_frame(cx);
            window.press("tab", cx);
            window.press("home", cx);
            window.render_frame(cx);
            assert_eq!(
                window
                    .within("split")
                    .find(part::START)
                    .bounds()
                    .size
                    .height,
                min,
                "vertical start min {min:?}"
            );
            window.press("end", cx);
            window.render_frame(cx);
            assert_eq!(
                window.within("split").find(part::END).bounds().size.height,
                min,
                "vertical end min {min:?}"
            );
        });
    }

    // `min_size` larger than half the container clamps to half so panes do not overflow.
    let window = mount(cx, size(px(700.), px(400.)), |_, _| {
        vec![
            div()
                .w(px(300.))
                .h(px(200.))
                .child(
                    Splitter::new("split")
                        .start(div().size_full())
                        .end(div().size_full())
                        .min_size(px(200.)),
                )
                .into_any_element(),
        ]
    });
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
        let start = window.within("split").find(part::START).bounds().size.width;
        let end = window.within("split").find(part::END).bounds().size.width;
        assert_eq!(start, px(150.));
        assert_eq!(end, px(150.));
    });
}

/// Resizing the container reports the rescaled start size through `on_resize`.
#[gpui_kit::test]
fn container_resize_reports_updated_start_size(cx: &mut TestAppContext) {
    let container_width = Rc::new(Cell::new(px(600.)));
    let resized = Rc::new(Cell::new(None::<Pixels>));
    let window = mount(cx, size(px(1000.), px(400.)), {
        let (container_width, resized) = (container_width.clone(), resized.clone());
        move |_, _| {
            let resized = resized.clone();
            vec![
                div()
                    .w(container_width.get())
                    .h(px(300.))
                    .child(
                        Splitter::new("split")
                            .start(div().size_full())
                            .end(div().size_full())
                            .start_size(px(200.))
                            .on_resize(move |size, _, _| resized.set(Some(*size))),
                    )
                    .into_any_element(),
            ]
        }
    });
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
    });
    cx.run_until_parked();
    assert_eq!(
        resized.get(),
        None,
        "initial mount should not fire on_resize"
    );

    container_width.set(px(900.));
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
    });
    cx.run_until_parked();
    let expected = on(cx, window, |window, _| {
        window.within("split").find(part::START).bounds().size.width
    });
    assert!((expected - px(300.)).abs() <= px(1.), "{expected:?}");
    assert_eq!(resized.get(), Some(expected));
}

#[gpui_kit::test]
fn rtl_mirrors_splitter_panes_arrow_keys_and_drag(cx: &mut TestAppContext) {
    let resized = Rc::new(Cell::new(None));
    let window = mount_splitter(cx, Axis::Horizontal, resized.clone());
    cx.update(|cx| {
        gpui_kit::base::LayoutDirection::set_global(gpui_kit::base::LayoutDirection::Rtl, cx)
    });
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
    });
    on(cx, window, |window, cx| {
        let split = bounds_of(window, "split");
        let start = window.within("split").find(part::START).bounds();
        let end = window.within("split").find(part::END).bounds();
        let divider = line(window);

        // Start pane is on the right edge (200px wide), end pane on the left.
        assert_eq!(start.size.width, px(200.));
        assert_eq!(start.right(), split.right());
        assert_eq!(end.left(), split.left());
        assert!(start.left() > end.left());
        assert_eq!(divider.left(), start.left());

        // Left arrow moves the divider visually left, growing the start pane on the right.
        window.press("tab", cx);
        let before_x = line(window).left();
        window.press("left", cx);
        window.render_frame(cx);
        assert_eq!(resized.get(), Some(px(216.)));
        assert_eq!(line(window).left(), before_x - px(16.));

        // Right arrow moves the divider visually right, shrinking the start pane.
        window.press("right", cx);
        window.press("right", cx);
        window.render_frame(cx);
        assert_eq!(resized.get(), Some(px(184.)));
        assert_eq!(line(window).left(), before_x + px(16.));

        // Dragging the divider visually left by 80px follows the pointer (not double-flipped)
        // and grows the start pane on the right by 80px (184 -> 264).
        let from = line(window).center();
        window.drag(from, point(from.x - px(80.), from.y), cx);
        window.render_frame(cx);
        let start_after_drag = window.within("split").find(part::START).bounds();
        assert!(
            (start_after_drag.size.width - px(264.)).abs() <= px(1.),
            "dragging left in RTL should grow start pane to ~264px, got {:?}",
            start_after_drag.size.width
        );
        assert_eq!(resized.get(), Some(start_after_drag.size.width));
    });
}

#[gpui_kit::test]
fn splitter_preserves_dragged_size_across_runtime_direction_switch(cx: &mut TestAppContext) {
    let resized = Rc::new(Cell::new(None));
    let window = mount_splitter(cx, Axis::Horizontal, resized.clone());

    // Drag in LTR: grow start pane from 200px to 320px (+120px right).
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        let from = line(window).center();
        window.drag(from, point(from.x + px(120.), from.y), cx);
        window.render_frame(cx);
        let start = window.within("split").find(part::START).bounds();
        assert!(
            (start.size.width - px(320.)).abs() <= px(1.),
            "expected ~320px in LTR after drag, got {:?}",
            start.size.width
        );
    });

    // Switch to RTL at runtime: start pane moves to the right and keeps 320px.
    cx.update(|cx| {
        gpui_kit::base::LayoutDirection::set_global(gpui_kit::base::LayoutDirection::Rtl, cx)
    });
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
        let split = bounds_of(window, "split");
        let start = window.within("split").find(part::START).bounds();
        let end = window.within("split").find(part::END).bounds();
        assert_eq!(start.right(), split.right());
        assert_eq!(end.left(), split.left());
        assert!(
            (start.size.width - px(320.)).abs() <= px(1.),
            "start pane should keep its 320px size after switching LTR -> RTL, got {:?}",
            start.size.width
        );

        // Drag further in RTL: move divider left by 40px -> start pane grows to 360px.
        let from = line(window).center();
        window.drag(from, point(from.x - px(40.), from.y), cx);
        window.render_frame(cx);
        let start = window.within("split").find(part::START).bounds();
        assert!(
            (start.size.width - px(360.)).abs() <= px(1.),
            "expected ~360px in RTL after drag, got {:?}",
            start.size.width
        );
    });

    // Switch back to LTR at runtime: start pane moves back to the left and keeps 360px.
    cx.update(|cx| {
        gpui_kit::base::LayoutDirection::set_global(gpui_kit::base::LayoutDirection::Ltr, cx)
    });
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
        let split = bounds_of(window, "split");
        let start = window.within("split").find(part::START).bounds();
        let end = window.within("split").find(part::END).bounds();
        assert_eq!(start.left(), split.left());
        assert_eq!(end.right(), split.right());
        assert!(
            (start.size.width - px(360.)).abs() <= px(1.),
            "start pane should keep its 360px size after switching RTL -> LTR, got {:?}",
            start.size.width
        );
    });
}

#[gpui_kit::test]
fn direct_focus_resizes_without_tabbing_through_the_start_pane(cx: &mut TestAppContext) {
    let target = cx.update(|cx| cx.focus_handle());
    let window = mount(cx, size(px(700.), px(400.)), {
        let target = target.clone();
        move |_, _| {
            vec![
                div()
                    .w(px(ROOM.0))
                    .h(px(ROOM.1))
                    .child(
                        Splitter::new("split")
                            .track_focus(&target)
                            .start(fluent_components::Button::new("before").label("Before"))
                            .end(div())
                            .start_size(px(200.)),
                    )
                    .into_any_element(),
            ]
        }
    });
    on(cx, window, |window, cx| {
        target.focus(window, cx);
        window.press("right", cx);
        window.render_frame(cx);
        assert_eq!(
            window.within("split").find(part::START).bounds().size.width,
            px(216.)
        );
        window.press("shift-tab", cx);
        assert_eq!(window.find("before").focused(), Some(true));
    });
}
