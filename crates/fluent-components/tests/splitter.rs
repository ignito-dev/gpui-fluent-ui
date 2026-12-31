//! UI integration tests for [`fluent_components::Splitter`].
//!
//! A splitter has no Fluent UI React reference, so the numbers of the
//! tokens table in `docs/components/splitter.md` are asserted here, one by
//! one.

mod common;

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use common::{PaintedBox, bounds_of, mount, on, painted_boxes, settle_frames};
use fluent_components::Splitter;
use fluent_components::splitter::part;
use fluent_theme::ActiveFluentTheme as _;
use gpui_kit::test::{TestEventExt as _, TestWindowExt as _};
use gpui_kit::{
    Along as _, AnyWindowHandle, Axis, Bounds, Hsla, IntoElement as _, MouseButton,
    ParentElement as _, Pixels, Point, Role, Styled as _, TestAppContext, Window, div, point, px,
    size,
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

/// A splitter in a box of the given size, telling `shares` and `sizes` what
/// it reports. A test changes an input, then asks for [`Shared::start`].
struct Shared {
    window: AnyWindowHandle,
    /// The splitter's box.
    room: Rc<Cell<(f32, f32)>>,
    /// What `start_fraction` is given.
    share: Rc<Cell<f32>>,
    /// What `start_size` is given instead, when set.
    pixels: Rc<Cell<Option<f32>>>,
    axis: Rc<Cell<Axis>>,
    min: Rc<Cell<f32>>,
    /// Whether the splitter is in the window.
    shown: Rc<Cell<bool>>,
    /// Whether the app gives a reported share straight back.
    echo: Rc<Cell<bool>>,
    /// Whether the app has an `on_resize_fraction`.
    listen: Rc<Cell<bool>>,
    shares: Rc<RefCell<Vec<f32>>>,
    sizes: Rc<RefCell<Vec<Pixels>>>,
}

fn mount_shared(cx: &mut TestAppContext, axis: Axis, share: f32) -> Shared {
    let room = Rc::new(Cell::new(ROOM));
    let share = Rc::new(Cell::new(share));
    let pixels = Rc::new(Cell::new(None));
    let axis = Rc::new(Cell::new(axis));
    let min = Rc::new(Cell::new(100.));
    let shown = Rc::new(Cell::new(true));
    let echo = Rc::new(Cell::new(false));
    let listen = Rc::new(Cell::new(true));
    let shares = Rc::new(RefCell::new(Vec::new()));
    let sizes = Rc::new(RefCell::new(Vec::new()));
    let window = mount(cx, size(px(1300.), px(700.)), {
        let (room, share, pixels) = (room.clone(), share.clone(), pixels.clone());
        let (axis, min, shown) = (axis.clone(), min.clone(), shown.clone());
        let (echo, shares, sizes) = (echo.clone(), shares.clone(), sizes.clone());
        let listen = listen.clone();
        move |_, _| {
            if !shown.get() {
                return Vec::new();
            }
            let (echo, input) = (echo.clone(), share.clone());
            let (shares, sizes) = (shares.clone(), sizes.clone());
            let (width, height) = room.get();
            let splitter = Splitter::new("split")
                .axis(axis.get())
                .start(div().size_full())
                .end(div().size_full())
                .min_size(px(min.get()))
                .on_resize(move |size, _, _| sizes.borrow_mut().push(*size));
            let splitter = if listen.get() {
                splitter.on_resize_fraction(move |share, window, _| {
                    shares.borrow_mut().push(*share);
                    if echo.get() {
                        input.set(*share);
                        window.refresh();
                    }
                })
            } else {
                splitter
            };
            let splitter = match pixels.get() {
                Some(size) => splitter.start_size(px(size)),
                None => splitter.start_fraction(share.get()),
            };
            vec![
                div()
                    .w(px(width))
                    .h(px(height))
                    .child(splitter)
                    .into_any_element(),
            ]
        }
    });
    Shared {
        window,
        room,
        share,
        pixels,
        axis,
        min,
        shown,
        echo,
        listen,
        shares,
        sizes,
    }
}

impl Shared {
    /// Draws one frame, for the test's changed inputs, lets whatever that
    /// scheduled run with no forced draw, and reads the start pane's length.
    fn start(&self, cx: &mut TestAppContext) -> Pixels {
        on(cx, self.window, |window, cx| window.render_frame(cx));
        settle_frames(cx, self.window);
        self.drawn(cx, part::START)
    }

    /// A pane's length in the last frame.
    fn drawn(&self, cx: &mut TestAppContext, pane: &'static str) -> Pixels {
        let axis = self.axis.get();
        on(cx, self.window, |window, _| {
            window.within("split").find(pane).bounds().size.along(axis)
        })
    }

    /// The line's accessible value in the last frame.
    fn value(&self, cx: &mut TestAppContext) -> Option<f64> {
        on(cx, self.window, |window, _| {
            window.within("split").find(part::LINE).numeric_value()
        })
    }

    fn press(&self, cx: &mut TestAppContext, key: &str) {
        on(cx, self.window, |window, cx| window.press(key, cx));
        settle_frames(cx, self.window);
    }

    /// Takes the line and moves it sideways `by`, without letting go. Returns
    /// where the pointer took it.
    fn grab(&self, cx: &mut TestAppContext, by: f32) -> Point<Pixels> {
        on(cx, self.window, |window, cx| {
            let from = line(window).center();
            window.pointer_down(from, MouseButton::Left, cx);
            window.pointer_move(point(from.x + px(by), from.y), Some(MouseButton::Left), cx);
            window.render_frame(cx);
            from
        })
    }

    /// Moves the pointer to `at` and lets go.
    fn drop_at(&self, cx: &mut TestAppContext, at: Point<Pixels>) {
        on(cx, self.window, |window, cx| {
            window.pointer_move(at, Some(MouseButton::Left), cx);
            window.pointer_up(at, MouseButton::Left, cx);
        });
        settle_frames(cx, self.window);
    }

    /// Drags the line `by` along the axis.
    fn drag(&self, cx: &mut TestAppContext, by: f32) {
        let axis = self.axis.get();
        on(cx, self.window, |window, cx| {
            let from = line(window).center();
            let to = from.apply_along(axis, |at| at + px(by));
            window.drag(from, to, cx);
        });
        settle_frames(cx, self.window);
    }
}

/// `start_fraction` divides the splitter from its first frame, side by side
/// and stacked, and the line's value is that share in percent.
#[gpui_kit::test]
fn start_fraction_sizes_the_start_pane_by_share(cx: &mut TestAppContext) {
    for (axis, length) in [(Axis::Horizontal, ROOM.0), (Axis::Vertical, ROOM.1)] {
        let split = mount_shared(cx, axis, 0.6);
        assert_eq!(split.start(cx), px(length * 0.6));
        on(cx, split.window, |window, _| {
            let line = window.within("split").find(part::LINE);
            assert_eq!(line.numeric_value(), Some(60.));
        });
        assert!(split.shares.borrow().is_empty(), "nobody moved the line");
        assert!(split.sizes.borrow().is_empty(), "nothing resized");
    }
}

/// Numbers outside 0 to 1 are the nearest end, which the least size of a
/// pane then limits; NaN is as if not called.
#[gpui_kit::test]
fn start_fraction_is_clamped_and_nan_is_ignored(cx: &mut TestAppContext) {
    for (share, width) in [
        (-1., 100.),
        (0., 100.),
        (f32::NEG_INFINITY, 100.),
        (1., 500.),
        (7., 500.),
        (f32::INFINITY, 500.),
        (f32::NAN, 300.),
    ] {
        let split = mount_shared(cx, Axis::Horizontal, share);
        assert_eq!(split.start(cx), px(width), "{share}");
    }
}

/// The share stays when the room changes. A room too small for it gives the
/// pane its least size, and a larger one brings the share back. Only
/// `on_resize` hears of it.
#[gpui_kit::test]
fn the_share_stays_when_the_room_changes(cx: &mut TestAppContext) {
    let split = mount_shared(cx, Axis::Horizontal, 0.25);
    assert_eq!(split.start(cx), px(150.));
    split.room.set((1200., 300.));
    assert_eq!(split.start(cx), px(300.));
    assert_eq!(split.sizes.borrow().last(), Some(&px(300.)));
    split.room.set((240., 300.));
    assert_eq!(split.start(cx), px(100.));
    split.room.set((160., 300.));
    assert_eq!(split.start(cx), px(80.));
    split.room.set((800., 300.));
    assert_eq!(split.start(cx), px(200.));
    assert_eq!(split.sizes.borrow().last(), Some(&px(200.)));
    assert!(split.shares.borrow().is_empty());
}

/// Keys step by 16px, as with a pixel size, and report the share; the share
/// the user chose is the one a resize holds.
#[gpui_kit::test]
fn keys_and_drags_report_the_share_and_it_is_held(cx: &mut TestAppContext) {
    let split = mount_shared(cx, Axis::Horizontal, 0.5);
    split.start(cx);
    split.press(cx, "tab");
    split.press(cx, "right");
    assert_eq!(split.shares.borrow().as_slice(), [316. / 600.]);
    assert_eq!(split.sizes.borrow().last(), Some(&px(316.)));
    split.room.set((1200., 300.));
    assert_eq!(split.start(cx), px(632.));

    on(cx, split.window, |window, cx| {
        let from = line(window).center();
        window.drag(from, point(from.x - px(332.), from.y), cx);
        window.render_frame(cx);
    });
    // The pointer started on the middle of the 1px line.
    let dragged = *split.shares.borrow().last().expect("a share");
    assert!((dragged - 0.25).abs() < 0.001, "{dragged}");
    split.room.set((600., 300.));
    let held = split.start(cx);
    assert!((held - px(150.)).abs() <= px(1.), "{held:?}");
}

/// In a room that holds the pane at its least size, a key that cannot move
/// the line does not replace the share.
#[gpui_kit::test]
fn a_key_that_cannot_move_the_line_keeps_the_share(cx: &mut TestAppContext) {
    let split = mount_shared(cx, Axis::Horizontal, 0.2);
    split.room.set((300., 300.));
    assert_eq!(split.start(cx), px(100.));
    split.press(cx, "tab");
    split.press(cx, "left");
    split.press(cx, "home");
    assert!(split.shares.borrow().is_empty());
    split.room.set((1000., 300.));
    assert_eq!(split.start(cx), px(200.));
}

/// A new `start_fraction` on a later render moves the line, and calls nothing.
#[gpui_kit::test]
fn changing_start_fraction_moves_the_line(cx: &mut TestAppContext) {
    let split = mount_shared(cx, Axis::Horizontal, 0.5);
    split.start(cx);
    split.share.set(0.75);
    assert_eq!(split.start(cx), px(450.));
    assert!(split.shares.borrow().is_empty());
    assert!(split.sizes.borrow().is_empty());
}

/// Of `start_size` and `start_fraction`, the one called last counts, and a
/// NaN share leaves the pixel size in place.
#[gpui_kit::test]
fn the_last_start_size_called_counts(cx: &mut TestAppContext) {
    for (case, width) in [(0, 150.), (1, 220.), (2, 220.)] {
        let window = mount(cx, size(px(700.), px(400.)), move |_, _| {
            let splitter = Splitter::new("split")
                .start(div().size_full())
                .end(div().size_full());
            let splitter = match case {
                0 => splitter.start_size(px(220.)).start_fraction(0.25),
                1 => splitter.start_fraction(0.25).start_size(px(220.)),
                _ => splitter.start_size(px(220.)).start_fraction(f32::NAN),
            };
            vec![
                div()
                    .w(px(ROOM.0))
                    .h(px(ROOM.1))
                    .child(splitter)
                    .into_any_element(),
            ]
        });
        on(cx, window, |window, cx| {
            window.render_frame(cx);
            let start = window.within("split").find(part::START).bounds();
            assert_eq!(start.size.width, px(width), "case {case}");
        });
    }
}

/// Right to left, the share is still the start pane's, on the right edge, and
/// Left grows it.
#[gpui_kit::test]
fn a_share_is_the_start_panes_right_to_left(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::base::LayoutDirection::set_global(gpui_kit::base::LayoutDirection::Rtl, cx)
    });
    let split = mount_shared(cx, Axis::Horizontal, 0.25);
    assert_eq!(split.start(cx), px(150.));
    on(cx, split.window, |window, _| {
        let room = bounds_of(window, "split");
        let start = window.within("split").find(part::START).bounds();
        assert_eq!(start.right(), room.right());
    });
    split.press(cx, "tab");
    split.press(cx, "left");
    assert_eq!(split.shares.borrow().as_slice(), [166. / 600.]);
}

/// Without `start_fraction`, `on_resize_fraction` still reports the share.
#[gpui_kit::test]
fn a_pixel_splitter_can_report_its_share(cx: &mut TestAppContext) {
    let shares = Rc::new(RefCell::new(Vec::new()));
    let window = mount(cx, size(px(700.), px(400.)), {
        let shares = shares.clone();
        move |_, _| {
            let shares = shares.clone();
            vec![
                div()
                    .w(px(ROOM.0))
                    .h(px(ROOM.1))
                    .child(
                        Splitter::new("split")
                            .start(div().size_full())
                            .end(div().size_full())
                            .start_size(px(200.))
                            .on_resize_fraction(move |share, _, _| {
                                shares.borrow_mut().push(*share)
                            }),
                    )
                    .into_any_element(),
            ]
        }
    });
    on(cx, window, |window, cx| {
        window.press("tab", cx);
        window.press("right", cx);
        window.render_frame(cx);
    });
    assert_eq!(shares.borrow().as_slice(), [216. / 600.]);
}

/// The first frame a splitter is ever drawn in has the panes at their share.
/// Too small a room for Base's least size takes one settling frame.
#[gpui_kit::test]
fn the_first_frame_has_the_share(cx: &mut TestAppContext) {
    for (axis, room, first, settled) in [
        (Axis::Horizontal, (600., 300.), 150., 150.),
        (Axis::Vertical, (600., 600.), 150., 150.),
        (Axis::Horizontal, (160., 300.), 100., 80.),
    ] {
        let fresh = mount_shared(cx, axis, 0.25);
        fresh.shown.set(false);
        on(cx, fresh.window, |window, cx| window.render_frame(cx));
        fresh.room.set(room);
        fresh.shown.set(true);
        let drawn = on(cx, fresh.window, |window, cx| {
            window.render_frame(cx);
            window
                .within("split")
                .find(part::START)
                .bounds()
                .size
                .along(axis)
        });
        assert_eq!(drawn, px(first), "first frame of {room:?}");
        settle_frames(cx, fresh.window);
        assert_eq!(fresh.drawn(cx, part::START), px(settled), "{room:?}");
        assert!(fresh.shares.borrow().is_empty());
        assert!(fresh.sizes.borrow().is_empty());
    }
}

/// Shrinking far below both least sizes at once: what is reported and read
/// out is what is drawn.
#[gpui_kit::test]
fn shrinking_far_reports_what_is_drawn(cx: &mut TestAppContext) {
    for share in [0.25, 0.75] {
        let split = mount_shared(cx, Axis::Horizontal, share);
        split.start(cx);
        split.room.set((160., 300.));
        assert_eq!(split.start(cx), px(80.), "{share}");
        assert_eq!(split.drawn(cx, part::END), px(80.));
        assert_eq!(split.sizes.borrow().as_slice(), [px(80.)]);
        assert_eq!(split.value(cx), Some(50.));
        assert!(split.shares.borrow().is_empty());
        split.room.set((600., 300.));
        assert_eq!(split.start(cx), px(600. * share));
        assert_eq!(split.sizes.borrow().as_slice(), [px(80.), px(600. * share)]);
        assert_eq!(split.value(cx), Some(f64::from(share) * 100.));
        assert!(split.shares.borrow().is_empty());
    }
}

/// A lower least size alone lets the line reach the share it was held from,
/// and the first arrow key moves it.
#[gpui_kit::test]
fn a_lowered_minimum_frees_the_share(cx: &mut TestAppContext) {
    let split = mount_shared(cx, Axis::Horizontal, 0.2);
    split.min.set(200.);
    assert_eq!(split.start(cx), px(200.));
    split.min.set(100.);
    assert_eq!(split.start(cx), px(120.));
    assert_eq!(split.drawn(cx, part::END), px(480.));
    assert_eq!(split.value(cx), Some(20.));
    split.press(cx, "tab");
    split.press(cx, "left");
    assert_eq!(split.drawn(cx, part::START), px(104.));
}

/// Turning the splitter in the same box holds the share against the new
/// length.
#[gpui_kit::test]
fn a_changed_axis_holds_the_share(cx: &mut TestAppContext) {
    let split = mount_shared(cx, Axis::Horizontal, 0.2);
    split.start(cx);
    split.axis.set(Axis::Vertical);
    assert_eq!(split.start(cx), px(100.));
    assert_eq!(split.value(cx), Some(33.));
    split.press(cx, "tab");
    split.press(cx, "down");
    assert_eq!(split.drawn(cx, part::START), px(116.));
}

/// A new start size given while the splitter has no room is carried out when
/// it has some, in pixels or by share.
#[gpui_kit::test]
fn a_size_given_at_no_width_is_kept(cx: &mut TestAppContext) {
    for (first, then, width) in [
        (None, Some(220.), 220.),
        (Some(220.), None, 150.),
        (Some(220.), Some(400.), 400.),
    ] {
        let split = mount_shared(cx, Axis::Horizontal, 0.25);
        split.pixels.set(first);
        split.start(cx);
        split.room.set((0., 300.));
        split.start(cx);
        split.pixels.set(then);
        split.start(cx);
        split.room.set((600., 300.));
        assert_eq!(split.start(cx), px(width), "{first:?} then {then:?}");
    }
}

/// A drag that cannot move the line reports no share; one that can reports it
/// once. `on_resize` hears of every drag, as before.
#[gpui_kit::test]
fn a_blocked_drag_in_pixels_reports_no_share(cx: &mut TestAppContext) {
    let split = mount_shared(cx, Axis::Horizontal, 0.5);
    split.pixels.set(Some(100.));
    split.start(cx);
    split.drag(cx, -60.);
    assert!(split.shares.borrow().is_empty(), "{:?}", split.shares);
    assert_eq!(split.sizes.borrow().as_slice(), [px(100.)]);

    let split = mount_shared(cx, Axis::Horizontal, 0.5);
    split.pixels.set(Some(200.));
    split.start(cx);
    split.drag(cx, -300.);
    assert_eq!(split.shares.borrow().as_slice(), [100. / 600.]);
    split.drag(cx, -60.);
    assert_eq!(split.shares.borrow().as_slice(), [100. / 600.]);
}

/// The same from the first frame, with nothing drawn since.
#[gpui_kit::test]
fn a_blocked_first_drag_reports_no_share(cx: &mut TestAppContext) {
    let split = mount_shared(cx, Axis::Horizontal, 0.5);
    split.shown.set(false);
    on(cx, split.window, |window, cx| window.render_frame(cx));
    split.pixels.set(Some(100.));
    split.shown.set(true);
    on(cx, split.window, |window, cx| window.render_frame(cx));
    cx.run_until_parked();
    split.drag(cx, -60.);
    assert!(split.shares.borrow().is_empty(), "{:?}", split.shares);
}

/// `start_fraction` is followed when it changes, not on every frame: an app
/// that gives the reported share back exactly leaves the line alone, a rounded
/// one moves it to the rounded value, and a late one wins over a newer move.
#[gpui_kit::test]
fn a_share_given_back_is_followed_when_it_changes(cx: &mut TestAppContext) {
    let split = mount_shared(cx, Axis::Horizontal, 0.5);
    split.echo.set(true);
    split.start(cx);
    split.press(cx, "tab");
    split.press(cx, "right");
    assert_eq!(split.share.get(), 316. / 600.);
    assert_eq!(split.drawn(cx, part::START), px(316.));

    split.echo.set(false);
    split.share.set(0.5);
    assert_eq!(split.start(cx), px(300.));
    split.press(cx, "right");
    // Rounded to what was given before: nothing changed, nothing moves.
    split.share.set(0.5);
    assert_eq!(split.start(cx), px(316.));
    // Rounded to a new value: the line goes there.
    split.share.set(0.53);
    assert_eq!(split.start(cx), px(318.));

    split.press(cx, "right");
    let earlier = *split.shares.borrow().last().expect("a share");
    split.press(cx, "right");
    split.share.set(earlier);
    assert_eq!(split.start(cx), px(334.));
}

/// A change of direction during a drag ends the drag without a report, and the
/// line is back at the share.
#[gpui_kit::test]
fn a_direction_change_during_a_drag(cx: &mut TestAppContext) {
    for pixels in [None, Some(150.)] {
        let split = mount_shared(cx, Axis::Horizontal, 0.25);
        split.pixels.set(pixels);
        split.start(cx);
        let from = split.grab(cx, 90.);
        cx.update(|cx| {
            gpui_kit::base::LayoutDirection::set_global(gpui_kit::base::LayoutDirection::Rtl, cx)
        });
        split.start(cx);
        split.drop_at(cx, from);
        assert_eq!(split.start(cx), px(150.), "{pixels:?}");
        assert_eq!(split.value(cx), Some(25.));
        assert!(split.shares.borrow().is_empty(), "{pixels:?}");
        assert!(split.sizes.borrow().is_empty(), "{pixels:?}");
        cx.update(|cx| {
            gpui_kit::base::LayoutDirection::set_global(gpui_kit::base::LayoutDirection::Ltr, cx)
        });
    }
}

/// A new start size during a drag wins: the drag is over, and says nothing.
#[gpui_kit::test]
fn a_new_size_during_a_drag(cx: &mut TestAppContext) {
    for (first, then, width) in [
        ((Some(150.), 0.), (Some(400.), 0.), 400.),
        ((Some(150.), 0.), (None, 0.75), 450.),
        ((None, 0.25), (Some(400.), 0.25), 400.),
        ((None, 0.25), (None, 0.75), 450.),
    ] {
        let split = mount_shared(cx, Axis::Horizontal, first.1);
        split.pixels.set(first.0);
        split.start(cx);
        let from = split.grab(cx, 30.);
        split.pixels.set(then.0);
        split.share.set(then.1);
        split.start(cx);
        split.drop_at(cx, point(from.x + px(60.), from.y));
        assert_eq!(split.start(cx), px(width), "{first:?} then {then:?}");
        assert!(split.shares.borrow().is_empty(), "{:?}", split.shares);
        assert!(split.sizes.borrow().is_empty(), "{:?}", split.sizes);
        split.room.set((1200., 300.));
        assert_eq!(split.start(cx), px(width * 2.));
    }
}

/// A room that changes during a drag ends it: the share the user had is kept,
/// whether the pointer had moved the line or not.
#[gpui_kit::test]
fn a_room_that_changes_during_a_drag(cx: &mut TestAppContext) {
    for (share, by, room, width) in [(0.1, -40., 900., 100.), (0.25, 50., 900., 225.)] {
        for wait in [true, false] {
            let split = mount_shared(cx, Axis::Horizontal, share);
            split.start(cx);
            let from = split.grab(cx, by);
            split.room.set((room, 300.));
            if wait {
                split.start(cx);
                split.drop_at(cx, from);
            } else {
                // Let go right after the frame, before anything it queued.
                on(cx, split.window, |window, cx| {
                    window.render_frame(cx);
                    window.pointer_up(from, MouseButton::Left, cx);
                });
            }
            let drawn = split.start(cx);
            assert!((drawn - px(width)).abs() <= px(0.5), "{room}: {drawn:?}");
            assert!(split.shares.borrow().is_empty(), "{:?}", split.shares);
            assert_eq!(split.sizes.borrow().as_slice(), [px(width)]);
            split.room.set((1200., 300.));
            assert_eq!(split.start(cx), px(1200. * share));
        }
    }
}

/// A key or a drag that cannot move the line reports no share after the room
/// shrank either, with a size in pixels as with a share.
#[gpui_kit::test]
fn a_blocked_move_after_a_shrink_reports_no_share(cx: &mut TestAppContext) {
    for pixels in [None, Some(150.)] {
        for key in [Some("home"), None] {
            let split = mount_shared(cx, Axis::Horizontal, 0.25);
            split.pixels.set(pixels);
            split.start(cx);
            split.room.set((300., 300.));
            assert_eq!(split.start(cx), px(100.));
            assert_eq!(split.value(cx), Some(33.));
            match key {
                Some(key) => {
                    split.press(cx, "tab");
                    split.press(cx, key);
                }
                None => split.drag(cx, -60.),
            }
            assert!(split.shares.borrow().is_empty(), "{pixels:?} {key:?}");
            split.room.set((600., 300.));
            assert_eq!(split.start(cx), px(150.), "{pixels:?} {key:?}");

            split.press(cx, "tab");
            split.press(cx, "right");
            assert_eq!(split.shares.borrow().as_slice(), [166. / 600.]);
        }
    }
}

/// A key that arrives with the frame that resized the splitter, before what
/// that frame queued, still starts from where the line belongs.
#[gpui_kit::test]
fn a_key_right_after_a_resize(cx: &mut TestAppContext) {
    for (room, key, share, width) in [
        (160., "home", None, 80.),
        (160., "end", None, 80.),
        (1200., "right", Some(316. / 1200.), 316.),
        (1200., "home", Some(100. / 1200.), 100.),
    ] {
        let split = mount_shared(cx, Axis::Horizontal, 0.25);
        split.start(cx);
        split.press(cx, "tab");
        split.room.set((room, 300.));
        on(cx, split.window, |window, cx| {
            window.render_frame(cx);
            window.press(key, cx);
        });
        settle_frames(cx, split.window);
        assert_eq!(split.drawn(cx, part::START), px(width), "{room} {key}");
        assert_eq!(
            split.shares.borrow().as_slice(),
            share.as_slice(),
            "{room} {key}"
        );
        split.room.set((600., 300.));
        let held = share.unwrap_or(0.25) * 600.;
        assert_eq!(split.start(cx), px(held.max(100.)), "{room} {key}");
    }
}

/// A drag held while the splitter has no width is over: a size given then is
/// the one that counts.
#[gpui_kit::test]
fn a_drag_does_not_outlive_a_splitter_with_no_width(cx: &mut TestAppContext) {
    let split = mount_shared(cx, Axis::Horizontal, 0.25);
    split.start(cx);
    let from = split.grab(cx, 50.);
    split.room.set((0., 300.));
    split.start(cx);
    split.share.set(0.75);
    split.start(cx);
    split.room.set((600., 300.));
    split.start(cx);
    split.drop_at(cx, point(from.x + px(60.), from.y));
    assert_eq!(split.start(cx), px(450.));
    assert!(split.shares.borrow().is_empty(), "{:?}", split.shares);
    assert!(split.sizes.borrow().is_empty(), "{:?}", split.sizes);
}

/// A new axis or least size during a drag ends it too.
#[gpui_kit::test]
fn a_new_axis_or_minimum_during_a_drag(cx: &mut TestAppContext) {
    for (axis, min, width) in [(Axis::Vertical, 100., 100.), (Axis::Horizontal, 50., 150.)] {
        let split = mount_shared(cx, Axis::Horizontal, 0.25);
        split.start(cx);
        let from = split.grab(cx, 50.);
        split.axis.set(axis);
        split.min.set(min);
        split.start(cx);
        split.drop_at(cx, point(from.x + px(60.), from.y));
        assert_eq!(split.start(cx), px(width), "{axis:?} {min}");
        assert!(split.shares.borrow().is_empty(), "{:?}", split.shares);
    }
}

/// Halfway between two pixels, the line counts from the one it is drawn at:
/// the key that moves it there is no move, the other one is.
#[gpui_kit::test]
fn a_move_is_told_by_the_pixel_the_line_is_drawn_at(cx: &mut TestAppContext) {
    use gpui_kit::base::LayoutDirection::{self, Ltr, Rtl};
    for (direction, blocked, moves, drawn, moved) in [
        (Ltr, "home", "end", 100., 100.5),
        (Rtl, "end", "home", 100.5, 100.),
    ] {
        cx.update(|cx| LayoutDirection::set_global(direction, cx));
        let split = mount_shared(cx, Axis::Horizontal, 0.5);
        // A test window has two pixels to a unit: half is 100.25.
        split.room.set((200.5, 300.));
        assert_eq!(split.start(cx), px(drawn));
        split.press(cx, "tab");
        split.press(cx, blocked);
        assert!(split.shares.borrow().is_empty(), "{:?}", split.shares);
        assert_eq!(split.drawn(cx, part::START), px(drawn));
        split.press(cx, moves);
        assert_eq!(split.shares.borrow().as_slice(), [moved / 200.5]);
        assert_eq!(split.drawn(cx, part::START), px(moved));
        split.room.set((1203., 300.));
        assert_eq!(split.start(cx), px(moved * 6.));
    }
    cx.update(|cx| LayoutDirection::set_global(Ltr, cx));
}

/// The smallest step there is, one pixel of the screen, is a move.
#[gpui_kit::test]
fn a_one_pixel_move_is_a_move(cx: &mut TestAppContext) {
    let split = mount_shared(cx, Axis::Horizontal, 0.1);
    split.room.set((201., 300.));
    assert_eq!(split.start(cx), px(100.));
    split.press(cx, "tab");
    split.press(cx, "end");
    assert_eq!(split.shares.borrow().as_slice(), [101. / 201.]);
    split.press(cx, "end");
    assert_eq!(split.shares.borrow().len(), 1);
    split.press(cx, "home");
    assert_eq!(split.shares.borrow().as_slice(), [101. / 201., 100. / 201.]);
}

/// Nothing asks for frames once the line is where it belongs, at widths that
/// do not divide evenly too.
#[gpui_kit::test]
fn a_held_line_comes_to_rest(cx: &mut TestAppContext) {
    for width in [160., 201., 601.] {
        for share in [1. / 3., 0.777] {
            let split = mount_shared(cx, Axis::Horizontal, share);
            split.room.set((width, 300.));
            let drawn = split.start(cx);
            let sizes = split.sizes.borrow().len();
            assert_eq!(split.start(cx), drawn, "{width} {share}");
            assert_eq!(split.sizes.borrow().len(), sizes, "{width} {share}");
            assert!(split.shares.borrow().is_empty());
        }
    }
}

/// From a share to pixels alone: the size is applied, at no width too, and
/// from then on it is Base's.
#[gpui_kit::test]
fn a_share_replaced_by_pixels_alone(cx: &mut TestAppContext) {
    for width in [600., 0.] {
        let split = mount_shared(cx, Axis::Horizontal, 0.25);
        split.listen.set(false);
        split.start(cx);
        split.room.set((width, 300.));
        split.start(cx);
        split.pixels.set(Some(220.));
        split.start(cx);
        split.room.set((600., 300.));
        assert_eq!(split.start(cx), px(220.), "{width}");
        split.room.set((1200., 300.));
        assert_eq!(split.start(cx), px(440.), "{width}");
    }
}

/// A splitter inside another keeps to itself: the outer one resizing does not
/// count as a move of the inner line.
#[gpui_kit::test]
fn nested_splitters_keep_to_themselves(cx: &mut TestAppContext) {
    let width = Rc::new(Cell::new(900.));
    let inner_shares = Rc::new(RefCell::new(Vec::new()));
    let window = mount(cx, size(px(1300.), px(700.)), {
        let (width, shares) = (width.clone(), inner_shares.clone());
        move |_, _| {
            let shares = shares.clone();
            vec![
                div()
                    .w(px(width.get()))
                    .h(px(300.))
                    .child(
                        Splitter::new("outer")
                            .start(
                                Splitter::new("inner")
                                    .start(div().size_full())
                                    .end(div().size_full())
                                    .start_fraction(0.25)
                                    .on_resize_fraction(move |share, _, _| {
                                        shares.borrow_mut().push(*share)
                                    }),
                            )
                            .end(div().size_full())
                            .start_fraction(0.6),
                    )
                    .into_any_element(),
            ]
        }
    });
    let inner = |cx: &mut TestAppContext| {
        on(cx, window, |window, cx| window.render_frame(cx));
        settle_frames(cx, window);
        on(cx, window, |window, _| {
            let inner = window.within("inner");
            (
                inner.find(part::START).bounds().size.width,
                inner.find(part::END).bounds().size.width,
                inner.find(part::LINE).numeric_value(),
            )
        })
    };
    // 540px of 900 for the inner splitter.
    assert_eq!(inner(cx), (px(135.), px(405.), Some(25.)));
    on(cx, window, |window, cx| {
        let from = window.within("inner").find(part::LINE).bounds().center();
        window.drag(from, point(from.x + px(135.), from.y), cx);
    });
    let dragged = *inner_shares.borrow().last().expect("a share");
    inner(cx);
    // The outer room drops below both of the inner panes' least sizes.
    width.set(260.);
    let (start, end, value) = inner(cx);
    assert_eq!(start, end);
    assert_eq!(value, Some(50.));
    width.set(900.);
    let (start, _, _) = inner(cx);
    assert!((start - px(540. * dragged)).abs() <= px(1.), "{start:?}");
    cx.update(|cx| {
        gpui_kit::base::LayoutDirection::set_global(gpui_kit::base::LayoutDirection::Rtl, cx)
    });
    let (start, _, _) = inner(cx);
    assert_eq!(inner_shares.borrow().len(), 1, "only the drag");
    // A change of direction swaps the outer panes, and what is kept by the
    // frame inside them starts over: the inner line is back at its input.
    assert_eq!(start, px(135.));
}

/// A splitter sized in pixels alone, with every size it reports. `input` is
/// what it is given, and what an app that stores the size gives back.
struct InPixels {
    window: AnyWindowHandle,
    room: Rc<Cell<f32>>,
    input: Rc<Cell<f32>>,
    sizes: Rc<RefCell<Vec<Pixels>>>,
}

fn mount_in_pixels(cx: &mut TestAppContext, start: f32, echo: bool) -> InPixels {
    let room = Rc::new(Cell::new(600.));
    let input = Rc::new(Cell::new(start));
    let sizes = Rc::new(RefCell::new(Vec::new()));
    let window = mount(cx, size(px(1300.), px(400.)), {
        let (room, input, sizes) = (room.clone(), input.clone(), sizes.clone());
        move |_, _| {
            let (given, sizes) = (input.clone(), sizes.clone());
            vec![
                div()
                    .w(px(room.get()))
                    .h(px(300.))
                    .child(
                        Splitter::new("split")
                            .start(div().size_full())
                            .end(div().size_full())
                            .start_size(px(input.get()))
                            .on_resize(move |size, window, _| {
                                sizes.borrow_mut().push(*size);
                                if echo {
                                    given.set(f32::from(*size));
                                    window.refresh();
                                }
                            }),
                    )
                    .into_any_element(),
            ]
        }
    });
    InPixels {
        window,
        room,
        input,
        sizes,
    }
}

impl InPixels {
    /// Both panes' widths and the line's value, once everything has settled.
    fn settled(&self, cx: &mut TestAppContext) -> (Pixels, Pixels, Option<f64>) {
        on(cx, self.window, |window, cx| window.render_frame(cx));
        settle_frames(cx, self.window);
        on(cx, self.window, |window, _| {
            let split = window.within("split");
            (
                split.find(part::START).bounds().size.width,
                split.find(part::END).bounds().size.width,
                split.find(part::LINE).numeric_value(),
            )
        })
    }
}

/// A splitter in pixels alone is Base's to size: a new size and a new room in
/// one render, a size given at no width, and a shrink below both least sizes
/// come out as they did before there were shares.
#[gpui_kit::test]
fn a_splitter_in_pixels_alone_is_sized_by_base(cx: &mut TestAppContext) {
    for echo in [false, true] {
        let split = mount_in_pixels(cx, 200., echo);
        assert_eq!(split.settled(cx), (px(200.), px(400.), Some(33.)));
        split.input.set(300.);
        split.room.set(900.);
        assert_eq!(split.settled(cx), (px(450.), px(450.), Some(50.)));
        assert_eq!(split.sizes.borrow().as_slice(), [px(450.)], "{echo}");
    }

    let split = mount_in_pixels(cx, 220., false);
    split.settled(cx);
    split.room.set(0.);
    split.settled(cx);
    split.input.set(400.);
    split.settled(cx);
    split.room.set(600.);
    assert_eq!(split.settled(cx).0, px(220.));
    assert!(split.sizes.borrow().is_empty());

    let split = mount_in_pixels(cx, 150., false);
    split.settled(cx);
    split.room.set(160.);
    assert_eq!(split.settled(cx), (px(80.), px(80.), Some(25.)));
    assert_eq!(split.sizes.borrow().as_slice(), [px(40.)]);
}
