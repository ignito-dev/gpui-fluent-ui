//! UI integration tests for [`fluent_components::Image`].

mod common;

use std::sync::{Arc, LazyLock};

use common::{SMALL_WINDOW, bounds_of, mount, on, painted_boxes, reference};
use fluent_components::image::part;
use fluent_components::{Image, ImageFit, ImageShape};
use fluent_theme::ActiveFluentTheme as _;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    AnyElement, AnyWindowHandle, Bounds, ImageFormat, InteractiveElement as _, IntoElement as _,
    ParentElement as _, Pixels, RenderImage, Role, Styled as _, TestAppContext, div, point, px,
    size,
};

/// The reference's picture, 320 by 240.
static PICTURE: LazyLock<Arc<gpui_kit::Image>> = LazyLock::new(|| {
    Arc::new(gpui_kit::Image::from_bytes(
        ImageFormat::Png,
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../reference/src/assets/test-picture.png"
        ))
        .to_vec(),
    ))
});

/// Bytes that are not a picture.
static BROKEN: LazyLock<Arc<gpui_kit::Image>> =
    LazyLock::new(|| Arc::new(gpui_kit::Image::from_bytes(ImageFormat::Png, vec![0; 3])));

/// The picture's own size.
const NATURAL: (f32, f32) = (320., 240.);

/// An image of the picture, `"image"`.
fn image() -> Image {
    Image::new("image", PICTURE.clone())
}

/// Decodes whatever the last frame asked for and draws the frame after.
fn settle(cx: &mut TestAppContext, window: AnyWindowHandle) {
    cx.run_until_parked();
    on(cx, window, |window, cx| window.render_frame(cx));
}

/// Mounts what `build` returns and draws it with its picture decoded.
fn mount_settled(
    cx: &mut TestAppContext,
    build: impl Fn() -> AnyElement + 'static,
) -> AnyWindowHandle {
    let window = mount(cx, SMALL_WINDOW, move |_, _| vec![build()]);
    settle(cx, window);
    window
}

/// The size the settled frame gave `"image"`.
fn settled_size(
    cx: &mut TestAppContext,
    build: impl Fn() -> AnyElement + 'static,
) -> (Pixels, Pixels) {
    let window = mount_settled(cx, build);
    on(cx, window, |window, _| {
        let bounds = bounds_of(window, "image");
        (bounds.size.width, bounds.size.height)
    })
}

/// A box of a fixed size with `image` in it.
fn boxed(width: f32, height: Option<f32>, image: Image) -> AnyElement {
    let container = div().flex_none().w(px(width));
    match height {
        Some(height) => container.h(px(height)),
        None => container,
    }
    .child(image)
    .into_any_element()
}

#[gpui_kit::test]
fn an_image_with_no_size_is_its_pictures(cx: &mut TestAppContext) {
    let window = mount_settled(cx, || image().into_any_element());
    let wanted = reference().case("image/default/plain");
    on(cx, window, |window, _| {
        let frame = bounds_of(window, "image");
        assert_eq!(frame.size, wanted.rendered());
        assert_eq!(frame.size, size(px(NATURAL.0), px(NATURAL.1)));
        // With no border the picture is drawn in the whole frame.
        assert_eq!(window.find(part::PICTURE).bounds(), frame);
    });

    // A border is added to the picture's size, and the picture is inside it.
    let window = mount_settled(cx, || image().bordered(true).into_any_element());
    let wanted = reference().case("image/default/bordered");
    on(cx, window, |window, _| {
        let frame = bounds_of(window, "image");
        assert_eq!(frame.size, wanted.rendered());
        assert_eq!(
            window.find(part::PICTURE).bounds(),
            Bounds::new(
                frame.origin + point(px(1.), px(1.)),
                size(px(NATURAL.0), px(NATURAL.1)),
            )
        );
    });
}

// A picture is decoded off the main thread, so the first frame has none.
#[gpui_kit::test]
fn an_image_has_no_size_until_its_picture_is_decoded(cx: &mut TestAppContext) {
    // Bytes of its own, so that no other test has decoded them.
    let fresh = Arc::new(gpui_kit::Image::from_bytes(
        ImageFormat::Png,
        PICTURE.bytes().to_vec(),
    ));
    let window = mount(cx, SMALL_WINDOW, move |_, _| {
        vec![Image::new("image", fresh.clone()).into_any_element()]
    });
    on(cx, window, |window, _| {
        assert_eq!(bounds_of(window, "image").size, size(px(0.), px(0.)));
        assert!(window.try_find(part::PICTURE).is_none());
    });
    settle(cx, window);
    on(cx, window, |window, _| {
        assert_eq!(
            bounds_of(window, "image").size,
            size(px(NATURAL.0), px(NATURAL.1))
        );
        assert!(window.try_find(part::PICTURE).is_some());
    });
}

#[gpui_kit::test]
fn a_decoded_picture_is_drawn_in_the_first_frame(cx: &mut TestAppContext) {
    let decoded: Arc<RenderImage> = cx
        .update(|cx| PICTURE.to_image_data(cx.svg_renderer()))
        .expect("the picture decodes");
    let window = mount(cx, SMALL_WINDOW, move |_, _| {
        vec![Image::new("image", decoded.clone()).into_any_element()]
    });
    on(cx, window, |window, _| {
        assert_eq!(
            bounds_of(window, "image").size,
            size(px(NATURAL.0), px(NATURAL.1))
        );
        assert!(window.try_find(part::PICTURE).is_some());
    });
}

#[gpui_kit::test]
fn one_dimension_follows_the_pictures_proportions(cx: &mut TestAppContext) {
    let across = settled_size(cx, || image().w(px(200.)).into_any_element());
    let wanted = reference().case("image/sized/width").rendered();
    assert_eq!(across, (wanted.width, wanted.height));
    assert_eq!(across, (px(200.), px(150.)));

    let down = settled_size(cx, || image().h(px(120.)).into_any_element());
    let wanted = reference().case("image/sized/height").rendered();
    assert_eq!(down, (wanted.width, wanted.height));
    assert_eq!(down, (px(160.), px(120.)));

    // The proportions are the picture's, so the border is taken out of the
    // width before the height is worked out, and added to it after.
    let bordered = settled_size(cx, || image().bordered(true).w(px(202.)).into_any_element());
    assert_eq!(bordered, (px(202.), px(152.)));
}

#[gpui_kit::test]
fn a_stated_size_includes_the_border(cx: &mut TestAppContext) {
    let window = mount_settled(cx, || {
        image().bordered(true).size(px(200.)).into_any_element()
    });
    let wanted = reference().case("image/shape/square/bordered");
    on(cx, window, |window, _| {
        let frame = bounds_of(window, "image");
        assert_eq!(frame.size, wanted.rendered());
        assert_eq!(
            window.find(part::PICTURE).bounds(),
            Bounds::new(
                frame.origin + point(px(1.), px(1.)),
                size(px(198.), px(198.)),
            )
        );
    });
}

#[gpui_kit::test]
fn a_fit_with_no_size_fills_its_parent(cx: &mut TestAppContext) {
    for fit in [
        ImageFit::None,
        ImageFit::Center,
        ImageFit::Contain,
        ImageFit::Cover,
    ] {
        let filled = settled_size(cx, move || boxed(400., Some(350.), image().with_fit(fit)));
        assert_eq!(filled, (px(400.), px(350.)), "{fit:?}");
    }
    assert_eq!(
        reference().case("image/fit/contain/tall").rendered(),
        size(px(400.), px(350.))
    );

    // The default fit does not: the picture keeps its own size in any box.
    let natural = settled_size(cx, || boxed(400., Some(350.), image()));
    assert_eq!(natural, (px(NATURAL.0), px(NATURAL.1)));

    // And a fit with a size keeps the size.
    let sized = settled_size(cx, || {
        boxed(
            400.,
            Some(350.),
            image().with_fit(ImageFit::Contain).size(px(200.)),
        )
    });
    let wanted = reference().case("image/sized/contain/rounded").rendered();
    assert_eq!(sized, (wanted.width, wanted.height));
}

// Fluent's `height: 100%` is of a parent that has a height. Of one that has
// none it is no height at all, and the picture's proportions decide.
#[gpui_kit::test]
fn a_fit_in_a_parent_with_no_height_keeps_the_pictures_proportions(cx: &mut TestAppContext) {
    let filled = settled_size(cx, || boxed(400., None, image().with_fit(ImageFit::Cover)));
    assert_eq!(filled, (px(400.), px(300.)));
}

#[gpui_kit::test]
fn a_block_image_is_as_wide_as_its_parent(cx: &mut TestAppContext) {
    for (width, case) in [(400., "image/block/wide"), (160., "image/block/narrow")] {
        let block = settled_size(cx, move || boxed(width, None, image().block(true)));
        let wanted = reference().case(case).rendered();
        assert_eq!(block, (wanted.width, wanted.height), "{case}");
    }

    // A height of its own is kept, and the default fit then stretches.
    let short = settled_size(cx, || boxed(400., None, image().block(true).h(px(100.))));
    assert_eq!(short, (px(400.), px(100.)));

    // The border is part of the width, and the height follows what is left.
    let bordered = settled_size(cx, || boxed(402., None, image().block(true).bordered(true)));
    assert_eq!(bordered, (px(402.), px(302.)));
}

#[gpui_kit::test]
fn each_fit_puts_the_picture_where_fluent_does(_: &mut TestAppContext) {
    let frame =
        |width: f32, height: f32| Bounds::new(point(px(10.), px(20.)), size(px(width), px(height)));
    let natural = size(px(NATURAL.0), px(NATURAL.1));
    let at = |x: f32, y: f32, width: f32, height: f32| {
        Bounds::new(point(px(10. + x), px(20. + y)), size(px(width), px(height)))
    };
    let bounds =
        |fit: ImageFit, width: f32, height: f32| fit.picture_bounds(frame(width, height), natural);

    // The default stretches to the frame.
    assert_eq!(
        bounds(ImageFit::Default, 200., 200.),
        at(0., 0., 200., 200.)
    );
    // `none` is the top-left corner at the picture's own size, in a frame
    // that is smaller and in one that is larger.
    assert_eq!(bounds(ImageFit::None, 240., 160.), at(0., 0., 320., 240.));
    assert_eq!(bounds(ImageFit::None, 400., 300.), at(0., 0., 320., 240.));
    // `center` is the middle, at the picture's own size.
    assert_eq!(
        bounds(ImageFit::Center, 240., 160.),
        at(-40., -40., 320., 240.)
    );
    assert_eq!(
        bounds(ImageFit::Center, 400., 300.),
        at(40., 30., 320., 240.)
    );
    // `contain` is the whole picture, as large as fits.
    assert_eq!(
        bounds(ImageFit::Contain, 400., 300.),
        at(0., 0., 400., 300.)
    );
    assert_eq!(
        bounds(ImageFit::Contain, 400., 350.),
        at(0., 25., 400., 300.)
    );
    assert_eq!(
        bounds(ImageFit::Contain, 450., 300.),
        at(25., 0., 400., 300.)
    );
    assert_eq!(
        bounds(ImageFit::Contain, 160., 160.),
        at(0., 20., 160., 120.)
    );
    // `cover` is the frame filled, and the rest cut off evenly.
    assert_eq!(
        bounds(ImageFit::Cover, 400., 250.),
        at(0., -25., 400., 300.)
    );
    assert_eq!(
        bounds(ImageFit::Cover, 200., 300.),
        at(-100., 0., 400., 300.)
    );
    assert_eq!(
        bounds(ImageFit::Cover, 120., 120.),
        at(-20., 0., 160., 120.)
    );
}

#[gpui_kit::test]
fn an_image_is_named_by_its_label(cx: &mut TestAppContext) {
    let window = mount_settled(cx, || {
        image()
            .accessibility_label("A sail in front of a low sun")
            .into_any_element()
    });
    on(cx, window, |window, _| {
        let picture = window.find("image");
        assert_eq!(picture.role(), Some(Role::Image));
        assert_eq!(picture.label(), Some("A sail in front of a low sun"));
    });

    // Without it the picture is decoration, and is not announced as one.
    let window = mount_settled(cx, || image().into_any_element());
    on(cx, window, |window, _| {
        let picture = window.find("image");
        assert_ne!(picture.role(), Some(Role::Image));
        assert_eq!(picture.label(), None);
    });
}

#[gpui_kit::test]
fn a_picture_that_fails_keeps_its_frame(cx: &mut TestAppContext) {
    let window = mount_settled(cx, || {
        Image::new("image", BROKEN.clone())
            .accessibility_label("A sail in front of a low sun")
            .bordered(true)
            .size(px(200.))
            .into_any_element()
    });
    let wanted = reference().case("image/fallback/broken");
    on(cx, window, |window, _| {
        let picture = window.find("image");
        assert_eq!(picture.bounds().size, wanted.rendered());
        // It is still named: the name is all there is of it.
        assert_eq!(picture.role(), Some(Role::Image));
        assert_eq!(picture.label(), Some("A sail in front of a low sun"));
        assert!(window.try_find(part::PICTURE).is_none());
        assert!(window.try_find(part::FALLBACK).is_none());
    });
}

#[gpui_kit::test]
fn a_picture_that_fails_shows_the_fallback(cx: &mut TestAppContext) {
    let fallback = || div().id("placeholder").test_support().size_full();
    let window = mount_settled(cx, move || {
        Image::new("image", BROKEN.clone())
            .bordered(true)
            .size(px(200.))
            .fallback(fallback())
            .into_any_element()
    });
    on(cx, window, |window, _| {
        let frame = bounds_of(window, "image");
        // The fallback has the frame less its border.
        let inside = Bounds::new(
            frame.origin + point(px(1.), px(1.)),
            size(px(198.), px(198.)),
        );
        assert_eq!(window.find(part::FALLBACK).bounds(), inside);
        assert_eq!(window.find("placeholder").bounds(), inside);
    });

    // A picture that loads does not show it.
    let window = mount_settled(cx, move || image().fallback(fallback()).into_any_element());
    on(cx, window, |window, _| {
        assert!(window.try_find("placeholder").is_none());
        assert!(window.try_find(part::PICTURE).is_some());
    });
}

#[gpui_kit::test]
fn the_frame_is_painted_as_its_shape_and_border_say(cx: &mut TestAppContext) {
    // A border round square corners is painted as four filled edges, each
    // the frame's box under its own clip.
    let window = mount_settled(cx, || {
        image().bordered(true).size(px(200.)).into_any_element()
    });
    on(cx, window, |window, cx| {
        let frame = bounds_of(window, "image");
        let stroke = cx.fluent().colors.neutral_stroke_1;
        let edges = painted_boxes(window)
            .into_iter()
            .filter(|painted| painted.bounds == frame)
            .collect::<Vec<_>>();
        assert_eq!(edges.len(), 4, "{edges:?}");
        for edge in &edges {
            assert!(edge.has_background(stroke), "{edge:?}");
            assert!(edge.has_uniform_radius(px(0.)), "{edge:?}");
        }
    });

    // Round a curve it is one box with a 1px border.
    for (shape, radius) in [
        (ImageShape::Rounded, 4.),
        // A circle: half of the 200px frame.
        (ImageShape::Circular, 100.),
    ] {
        let window = mount_settled(cx, move || {
            image()
                .with_shape(shape)
                .bordered(true)
                .size(px(200.))
                .into_any_element()
        });
        on(cx, window, |window, cx| {
            let frame = bounds_of(window, "image");
            let stroke = cx.fluent().colors.neutral_stroke_1;
            let painted = painted_boxes(window);
            let border = painted
                .iter()
                .find(|painted| painted.bounds == frame && painted.has_uniform_border(px(1.)))
                .unwrap_or_else(|| panic!("{shape:?}: the frame has a 1px border"));
            assert_eq!(border.border_color, stroke, "{shape:?}");
            assert!(
                border
                    .corner_radii
                    .iter()
                    .all(|corner| (*corner).min(px(100.)) == px(radius)),
                "{shape:?}: {:?}",
                border.corner_radii
            );
        });
    }

    // Without `bordered` nothing is painted for the frame.
    let window = mount_settled(cx, || image().size(px(200.)).into_any_element());
    on(cx, window, |window, _| {
        let frame = bounds_of(window, "image");
        assert!(
            !painted_boxes(window)
                .iter()
                .any(|painted| painted.bounds == frame)
        );
    });
}

#[gpui_kit::test]
fn the_builders_set_what_they_say(_: &mut TestAppContext) {
    let plain = image();
    assert_eq!(plain.fit(), ImageFit::Default);
    assert_eq!(plain.shape(), ImageShape::Square);
    assert!(!plain.is_bordered());
    assert!(!plain.has_shadow());
    assert!(!plain.is_block());
    assert_eq!(plain.accessible_name(), None);

    let framed = image()
        .with_fit(ImageFit::Cover)
        .with_shape(ImageShape::Circular)
        .bordered(true)
        .shadow(true)
        .block(true)
        .accessibility_label("A sail");
    assert_eq!(framed.fit(), ImageFit::Cover);
    assert_eq!(framed.shape(), ImageShape::Circular);
    assert!(framed.is_bordered());
    assert!(framed.has_shadow());
    assert!(framed.is_block());
    assert_eq!(
        framed.accessible_name().map(|name| name.as_ref()),
        Some("A sail")
    );
}
