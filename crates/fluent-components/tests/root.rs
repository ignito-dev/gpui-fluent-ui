//! UI integration tests for the Fluent window surface
//! ([`fluent_components::root`]).
//!
//! The test platform decorates its windows server-side, so the client-side
//! frame, shadow and resize edges Linux draws are not reachable here.

mod common;

use common::{SMALL_WINDOW, mount, on, painted_boxes};
use fluent_components::root::{window_content_insets, window_corner_radii};
use fluent_components::{Button, Text};
use fluent_theme::{ActiveFluentTheme as _, FluentAppearance, FluentTheme};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    AnyWindowHandle, Bounds, Corners, Decorations, Edges, Hsla, IntoElement as _, TestAppContext,
    Window, px,
};

fn mount_surface(cx: &mut TestAppContext) -> AnyWindowHandle {
    mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            Text::new("Settings").into_any_element(),
            Button::new("save").label("Save").into_any_element(),
        ]
    })
}

/// Whether the last frame filled the whole viewport with `color`.
fn canvas_is(window: &Window, color: Hsla) -> bool {
    let viewport = Bounds::new(Default::default(), window.viewport_size());
    painted_boxes(window)
        .iter()
        .any(|painted| painted.bounds == viewport && painted.has_background(color))
}

#[gpui_kit::test]
fn window_rem_is_fluents_base_font_size(cx: &mut TestAppContext) {
    let window = mount_surface(cx);

    on(cx, window, |window, cx| {
        assert_eq!(cx.fluent().font_size.base_400, px(16.));
        assert_eq!(window.rem_size(), px(16.));
    });
}

#[gpui_kit::test]
fn window_surface_fills_the_viewport_with_the_canvas_colour(cx: &mut TestAppContext) {
    let window = mount_surface(cx);

    on(cx, window, |window, cx| {
        assert_eq!(window.viewport_size(), SMALL_WINDOW);
        assert!(canvas_is(window, cx.fluent().colors.neutral_background_1));
    });
}

#[gpui_kit::test]
fn window_surface_follows_a_theme_change(cx: &mut TestAppContext) {
    let window = mount_surface(cx);
    let light = FluentTheme::light().colors.neutral_background_1;

    for appearance in [FluentAppearance::Dark, FluentAppearance::HighContrast] {
        cx.update(|cx| FluentTheme::change(appearance, cx));
        on(cx, window, |window, cx| window.render_frame(cx));

        on(cx, window, |window, _| {
            let canvas = FluentTheme::new(appearance).colors.neutral_background_1;
            assert!(canvas_is(window, canvas), "{appearance:?}");
            assert!(!canvas_is(window, light), "{appearance:?}");
        });
    }
}

#[gpui_kit::test]
fn server_decorated_window_has_square_corners_and_no_insets(cx: &mut TestAppContext) {
    let window = mount_surface(cx);

    on(cx, window, |window, _| {
        assert!(matches!(window.window_decorations(), Decorations::Server));
        assert_eq!(window_corner_radii(window), Corners::default());
        assert_eq!(window_content_insets(window), Edges::default());
    });
}
