//! Test how the gallery renders theme and brand colour changes
//! at runtime with no restart.
//!
//! `tests/gate.rs` proves the switch against what the window was told to
//! paint. This target proves it against what was rendered. Each test opens
//! the real [`Gallery`] view in one off-screen window, captures it, clicks a
//! button of the gallery's own toolbar, and captures the same window again —
//! the view is built once, so the second image is the first window repainted,
//! not a second window. It then checks that the two images differ where the
//! switch reaches and nowhere else.
//!
//! This target is its own `main` (`harness = false`) for the reason
//! `tests/reference/main.rs` is: the headless app has to start on the main
//! thread on macOS. On Windows it draws with GPUI's Direct3D renderer off
//! screen, in a signed-in session; over SSH the tests are skipped with a
//! message.
//!
//! ```text
//! cargo test -p fluent-gallery --test gate_pixels
//! ```
//!
//! # Capture Gallery screenshots
//!
//! `target/gallery-captures/` holds the gallery in each theme and in two brand
//! ramps. They are written by the `evidence` test, and only when it is told
//! where to put them — a normal `cargo test` writes nothing:
//!
//! ```text
//! FLUENT_GATE_EVIDENCE=target/gallery-captures \
//!     cargo test -p fluent-gallery --test gate_pixels -- evidence
//! ```
//!
//! Every image of a page comes from one window, switched by its toolbar
//! between captures.

use std::cell::OnceCell;
use std::path::PathBuf;

use anyhow::{Context as _, Result, ensure};
use fluent_gallery::brand::{APPEARANCES, Brand, appearance_slug, derived_slots};
use fluent_gallery::pages::{self, Page};
use fluent_gallery::shell::{BRAND_BUTTON, Gallery, NAVIGATION_REGION, THEME_BUTTON};
use fluent_gallery::specimen::PAGE_REGION;
use fluent_snapshot::{Capture, Harness, Rect, Session, Spec, rgba8, rgba8_over};
use gpui_fluent_ui::component::layout::part::PAGE as FRAME_PAGE;
use gpui_fluent_ui::component::nav::part::INDICATOR;
use gpui_fluent_ui::test::{TestEventExt as _, TestQueryExt as _, TestWindowExt as _};
use gpui_fluent_ui::theme::{ActiveFluentTheme as _, FluentAppearance, FluentTheme};
use gpui_fluent_ui::{
    AnyView, App, AppContext as _, ElementId, Hsla, MouseButton, Pixels, Point, ScrollDelta,
    Window, point, px,
};
use image::{Rgba, RgbaImage};

/// The size the gallery is captured at: large enough for the toolbar, the
/// navigation and a page's first groups, small enough to keep as evidence.
const VIEWPORT: (f32, f32) = (1280., 800.);

/// The item for `appearance` in the theme's menu in the title bar.
fn theme_item(appearance: FluentAppearance) -> String {
    format!("theme/{}", appearance_slug(appearance))
}

/// The item for `brand` in the brand colour's menu.
fn brand_item(brand: Brand) -> String {
    format!("brand/{}", brand.slug())
}

/// The theme the gallery shows after its toolbar has picked `appearance` and
/// `brand`: what the pixels are checked against.
fn theme(appearance: FluentAppearance, brand: Brand) -> FluentTheme {
    FluentTheme::new(appearance).with_brand(brand.ramp())
}

/// Opens the gallery on `page` in one off-screen window and hands it to
/// `run`. The view is built on the window's first frame and kept, so every
/// capture `run` takes is of the same `Gallery`.
fn with_gallery<R>(
    harness: &mut Harness,
    page: &'static Page,
    run: impl FnOnce(&mut Session<'_>) -> Result<R>,
) -> Result<R> {
    let spec = Spec::new()
        .viewport(VIEWPORT.0, VIEWPORT.1)
        .fill_window(true);
    let view: OnceCell<AnyView> = OnceCell::new();
    harness.session(
        spec,
        move |window: &mut Window, cx: &mut App| {
            view.get_or_init(|| {
                cx.new(|cx| Gallery::new(page, Brand::default(), window, cx))
                    .into()
            })
            .clone()
        },
        |session| {
            // A session before this one that left another ramp behind would
            // make every expectation below wrong for a reason of its own.
            let brand = session.read(|_, cx| cx.fluent().brand)?;
            ensure!(
                brand == Brand::default().ramp(),
                "the app does not start in the default brand ramp"
            );
            run(session)
        },
    )
}

/// Clicks the gallery control `id`, then parks the pointer where a capture
/// starts with it, so the control is not left hovered.
fn click(session: &mut Session<'_>, id: String) -> Result<()> {
    session.drive(move |window, cx, _| {
        window.click(id, cx);
        window.pointer_move(Point::default(), None, cx);
    })
}

/// Opens the menu `button` in the title bar, chooses `item` in it, and
/// closes it again: a menu of choices stays open while one is chosen.
fn choose(session: &mut Session<'_>, button: &'static str, item: String) -> Result<()> {
    click(session, button.to_owned())?;
    click(session, item)?;
    // A press outside the menu closes it, and leaves no focus ring behind
    // as Escape would: the bar's corner, where nothing else is.
    session.drive(|window, cx, _| {
        let corner = point(px(4.), px(4.));
        window.pointer_down(corner, MouseButton::Left, cx);
        window.pointer_up(corner, MouseButton::Left, cx);
        window.pointer_move(Point::default(), None, cx);
    })
}

/// Chooses `appearance` from the title bar.
fn pick_theme(session: &mut Session<'_>, appearance: FluentAppearance) -> Result<()> {
    choose(session, THEME_BUTTON, theme_item(appearance))
}

/// Chooses `brand` from the title bar.
fn pick_brand(session: &mut Session<'_>, brand: Brand) -> Result<()> {
    choose(session, BRAND_BUTTON, brand_item(brand))
}

/// The Button page's specimens these tests read.
const BUTTONS: &[&str] = &[
    "button/primary/medium/rest",
    "button/secondary/medium/rest",
    "button/outline/medium/rest",
    "button/subtle/medium/rest",
];

/// Scrolls the page until the highest of `ids` is a little below the top of
/// the scrolling region. A component page opens on its examples; the table
/// of its states, which these tests read, is below them.
fn bring_into_view(session: &mut Session<'_>, ids: &'static [&'static str]) -> Result<()> {
    session.drive(move |window, cx, _| {
        let region = window.find(PAGE_REGION).bounds();
        let top = ids
            .iter()
            .map(|id| window.find(*id).bounds().top())
            .reduce(Pixels::min)
            .expect("there is an element to bring into view");
        let distance = top - region.top() - px(64.);
        if distance > px(0.) {
            window.scroll(
                PAGE_REGION,
                ScrollDelta::Pixels(point(px(0.), -distance)),
                cx,
            );
            window.pointer_move(Point::default(), None, cx);
        }
    })
}

/// The id a swatch, a button or a specimen was observed under, when it is a
/// name.
fn name_of(id: &ElementId) -> Option<&str> {
    match id {
        ElementId::Name(name) => Some(name.as_ref()),
        _ => None,
    }
}

/// The pixel `fraction` of the way across and down `rect`.
fn pixel_in(capture: &Capture, rect: Rect, fraction: (f32, f32)) -> Option<Rgba<u8>> {
    capture.pixel(
        rect.x + rect.width * fraction.0,
        rect.y + rect.height * fraction.1,
    )
}

fn contains(outer: Rect, inner: Rect) -> bool {
    inner.x >= outer.x
        && inner.y >= outer.y
        && inner.right() <= outer.right()
        && inner.bottom() <= outer.bottom()
}

/// The colour-role swatches of the Colour page that are wholly in view, as
/// the role's index in the palette and the swatch's box.
fn swatches_in_view(capture: &Capture) -> Result<Vec<(usize, Rect)>> {
    let region = capture
        .element(PAGE_REGION)
        .context("the page has no scrolling region")?;
    let names: Vec<_> = FluentTheme::light()
        .colors
        .roles()
        .map(|(name, _)| name)
        .collect();
    Ok(capture
        .elements
        .iter()
        .filter_map(|observed| {
            let name = name_of(observed.path.last()?)?;
            let role = names.iter().position(|role| *role == name)?;
            contains(region, observed.rect).then_some((role, observed.rect))
        })
        .collect())
}

/// How far a blended pixel may be from the arithmetic, in levels per channel.
/// A renderer rounds a translucent colour over an opaque one its own way; the
/// reference comparison allows the same single level for the same reason. An
/// opaque colour is allowed nothing, unless it [`rounds_either_way`].
const BLEND_TOLERANCE: u8 = 1;

/// How near a half level a channel has to be, in levels, for the renderer and
/// [`rgba8`] to be free to round it to different sides.
const TIE: f32 = 0.05;

/// Whether a channel of `colour` lies so near the middle of two 8-bit levels
/// that which one it becomes depends on who converts it.
///
/// A brand made by rotating a hue has channels at any fraction of a level.
/// GPUI hands the renderer the colour as hue, saturation and lightness, and
/// the shader converts it in its own single-precision arithmetic: on macOS
/// the purple ramp's `colorBrandForegroundLinkHover` is painted with red 88
/// where the conversion on the CPU rounds to 89. Such a colour may be a level
/// either side; every other opaque colour is still exact.
fn rounds_either_way(colour: Hsla) -> bool {
    let colour = gpui_fluent_ui::Rgba::from(colour);
    [colour.r, colour.g, colour.b].into_iter().any(|channel| {
        let level = channel.clamp(0., 1.) * 255.;
        (level.fract() - 0.5).abs() <= TIE
    })
}

/// Checks every swatch in view against `theme`: on the canvas half it is the
/// role over the canvas, and on the other half the role over the canvas's
/// inverse. Returns how many swatches that was.
fn check_swatches(capture: &Capture, theme: &FluentTheme, at: &str) -> Result<usize> {
    let roles: Vec<_> = theme.colors.roles().collect();
    let canvas = rgba8(theme.colors.neutral_background_1);
    let inverse = rgba8(theme.colors.neutral_background_inverted);
    let swatches = swatches_in_view(capture)?;
    for (role, rect) in &swatches {
        let (name, colour) = roles[*role];
        let allowed = if colour.a < 1. || rounds_either_way(colour) {
            BLEND_TOLERANCE
        } else {
            0
        };
        for (fraction, ground) in [(0.25, canvas), (0.75, inverse)] {
            let painted = pixel_in(capture, *rect, (fraction, 0.5));
            let expected = rgba8_over(colour, ground);
            let near = painted.is_some_and(|painted| {
                (painted.0.iter().zip(expected.0)).all(|(a, b)| a.abs_diff(b) <= allowed)
            });
            ensure!(
                near,
                "{at}: the {name} swatch is {painted:?} at {fraction} of its width, \
                 not {expected:?}"
            );
        }
    }
    Ok(swatches.len())
}

/// How much of the two images differs, as a share of their pixels.
fn share_differing(before: &RgbaImage, after: &RgbaImage) -> f32 {
    let differing = before
        .pixels()
        .zip(after.pixels())
        .filter(|(before, after)| before != after)
        .count();
    differing as f32 / (before.width() * before.height()) as f32
}

/// Whether the two images are the same over `rect`.
fn same_within(before: &Capture, after: &Capture, rect: Rect) -> bool {
    let crop = |capture: &Capture| {
        image::imageops::crop_imm(
            &capture.image,
            rect.x.round() as u32,
            rect.y.round() as u32,
            rect.width.round() as u32,
            rect.height.round() as u32,
        )
        .to_image()
    };
    crop(before) == crop(after)
}

/// The navigation's scrolling region: every heading and page button in view.
fn navigation(capture: &Capture) -> Result<Rect> {
    capture
        .element(NAVIGATION_REGION)
        .context("the gallery has no navigation")
}

/// Checks that a brand switch reached the selected page's bar in the
/// navigation and nothing else there: the rest of it is neutral.
fn check_navigation_follows_the_brand(before: &Capture, after: &Capture) -> Result<()> {
    let bar = |capture: &Capture| {
        capture
            .element_within(NAVIGATION_REGION, INDICATOR)
            .context("the navigation has no selected page")
    };
    let bar = {
        let (was, now) = (bar(before)?, bar(after)?);
        ensure!(was == now, "the selected page's bar moved");
        now
    };
    ensure!(
        !same_within(before, after, bar),
        "the selected page's bar did not change"
    );
    let region = navigation(before)?;
    ensure!(region == navigation(after)?, "the navigation moved");
    let inside = |rect: Rect, x: u32, y: u32| {
        (rect.x.floor() as u32..(rect.x + rect.width).ceil() as u32).contains(&x)
            && (rect.y.floor() as u32..(rect.y + rect.height).ceil() as u32).contains(&y)
    };
    let changed = before
        .image
        .enumerate_pixels()
        .zip(after.image.pixels())
        .find(|((x, y, was), now)| was != now && inside(region, *x, *y) && !inside(bar, *x, *y));
    ensure!(
        changed.is_none(),
        "the navigation changed beside the selected page's bar: {changed:?}"
    );
    Ok(())
}

/// The colour the gallery's frame paints the page layer in, under every
/// page: Background 2, a step off the window's canvas, with the navigation
/// on Background 4 beside it (`AppFrame`, in the library's layout module).
fn page_ground(theme: &FluentTheme) -> Rgba<u8> {
    rgba8(theme.colors.neutral_background_2)
}

/// The page layer where nothing is drawn on it: its bottom-left corner,
/// inside the page's margin.
///
/// The frame's own layer, not the page's scrolling region, whose box is the
/// page's to choose: the Colour page's region is its list, which starts at
/// the margin's inner edge and runs to the bottom of the window, so a corner
/// of it lands on whatever swatch the list is scrolled to.
fn page_pixel(capture: &Capture) -> Result<Option<Rgba<u8>>> {
    let layer = capture
        .element(FRAME_PAGE)
        .context("the gallery's frame has no page layer")?;
    Ok(capture.pixel(layer.x + 4., layer.bottom() - 4.))
}

/// A button's fill, where its label never reaches: mid-height, inside its
/// inline padding.
fn button_fill(capture: &Capture, id: &str) -> Result<Option<Rgba<u8>>> {
    let button = capture
        .element(id.to_string())
        .with_context(|| format!("the frame has no `{id}`"))?;
    Ok(capture.pixel(button.x + 6., button.y + button.height / 2.))
}

fn a_theme_switch_repaints_the_colour_page_in_the_same_window() {
    let mut harness = Harness::new().expect("the harness starts");
    let page = pages::page("colour").expect("the gallery has a Colour page");
    with_gallery(&mut harness, page, |session| {
        let mut last = session.capture()?;
        let mut last_theme = theme(FluentAppearance::Light, Brand::Blue);
        ensure!(check_swatches(&last, &last_theme, "at first")? >= 20);

        // Round the three appearances and back to the first.
        for appearance in [
            FluentAppearance::Dark,
            FluentAppearance::HighContrast,
            FluentAppearance::Light,
        ] {
            let at = format!("after switching to {appearance:?}");
            pick_theme(session, appearance)?;
            let capture = session.capture()?;
            let next = theme(appearance, Brand::Blue);

            ensure!(
                capture.image.dimensions() == last.image.dimensions(),
                "{at}: the image changed size"
            );
            // The canvas, the page under it and every swatch are the new
            // theme's, and the page is no longer the old one's.
            let canvas = rgba8(next.colors.neutral_background_1);
            ensure!(capture.canvas == canvas, "{at}: the capture's canvas");
            ensure!(
                page_pixel(&capture)? == Some(page_ground(&next)),
                "{at}: the page"
            );
            ensure!(
                page_pixel(&last)? == Some(page_ground(&last_theme)),
                "{at}: the page before"
            );
            ensure!(page_pixel(&capture)? != page_pixel(&last)?, "{at}");
            let checked = check_swatches(&capture, &next, &at)?;
            ensure!(checked >= 20, "{at}: only {checked} swatches were in view");
            // Nothing moved: the same swatches are in the same places.
            ensure!(
                swatches_in_view(&capture)? == swatches_in_view(&last)?,
                "{at}: the swatches moved"
            );
            // A palette switch reaches most of the window.
            let share = share_differing(&last.image, &capture.image);
            ensure!(share > 0.5, "{at}: only {share:.3} of the pixels changed");

            (last, last_theme) = (capture, next);
        }
        Ok(())
    })
    .expect("the gallery switches theme");
}

fn a_theme_switch_repaints_the_button_page_in_the_same_window() {
    let mut harness = Harness::new().expect("the harness starts");
    let page = pages::page("button").expect("the gallery has a Button page");
    with_gallery(&mut harness, page, |session| {
        bring_into_view(session, BUTTONS)?;
        let mut last = session.capture()?;
        for appearance in [
            FluentAppearance::Dark,
            FluentAppearance::HighContrast,
            FluentAppearance::Light,
        ] {
            let at = format!("after switching to {appearance:?}");
            pick_theme(session, appearance)?;
            let capture = session.capture()?;
            let next = theme(appearance, Brand::Blue);
            let colors = &next.colors;
            let canvas = page_ground(&next);

            ensure!(capture.image.dimensions() == last.image.dimensions());
            ensure!(page_pixel(&capture)? == Some(canvas), "{at}: the page");
            ensure!(
                button_fill(&capture, "button/secondary/medium/rest")?
                    == Some(rgba8_over(colors.neutral_background_1, canvas)),
                "{at}: the secondary button"
            );
            ensure!(
                button_fill(&capture, "button/primary/medium/rest")?
                    == Some(rgba8_over(colors.brand_background, canvas)),
                "{at}: the primary button"
            );
            ensure!(
                button_fill(&capture, "button/primary/medium/rest")?
                    != button_fill(&last, "button/primary/medium/rest")?,
                "{at}: the primary button did not change"
            );
            // The specimen is where it was.
            ensure!(
                capture.element("button/primary/medium/rest")
                    == last.element("button/primary/medium/rest"),
                "{at}: the primary button moved"
            );
            let share = share_differing(&last.image, &capture.image);
            ensure!(share > 0.5, "{at}: only {share:.3} of the pixels changed");
            last = capture;
        }
        Ok(())
    })
    .expect("the gallery switches theme");
}

fn a_brand_switch_repaints_only_what_the_ramp_reaches() {
    let mut harness = Harness::new().expect("the harness starts");
    let page = pages::page("colour").expect("the gallery has a Colour page");
    for appearance in [FluentAppearance::Light, FluentAppearance::Dark] {
        with_gallery(&mut harness, page, |session| {
            pick_theme(session, appearance)?;
            // Show the roles the ramp reaches beside ones it does not.
            session.drive(|window, cx, _| {
                window.click(pages::foundations::colour::FILTER, cx);
                window.input("brand", cx);
                window.pointer_move(Point::default(), None, cx);
            })?;
            let mut last = session.capture()?;
            let mut last_theme = theme(appearance, Brand::Blue);
            let derived = derived_slots(&last_theme);

            for brand in [Brand::Purple, Brand::Teal, Brand::Blue] {
                let at = format!("{appearance:?}, after switching to {brand:?}");
                pick_brand(session, brand)?;
                let capture = session.capture()?;
                let next = theme(appearance, brand);

                ensure!(capture.image.dimensions() == last.image.dimensions());
                check_swatches(&capture, &next, &at)?;
                let swatches = swatches_in_view(&capture)?;
                ensure!(
                    swatches == swatches_in_view(&last)?,
                    "{at}: the swatches moved"
                );

                // A swatch the ramp reaches changed; one it does not is the
                // same pixels as before.
                let (mut followed, mut stayed) = (0, 0);
                for (role, rect) in swatches {
                    let name = next.colors.roles().nth(role).expect("valid role index").0;
                    let same = same_within(&last, &capture, rect);
                    if derived[role].is_some() {
                        ensure!(!same, "{at}: {name} follows the ramp and did not change");
                        followed += 1;
                    } else {
                        ensure!(same, "{at}: {name} does not follow the ramp and changed");
                        stayed += 1;
                    }
                }
                // Neither check above is of nothing.
                ensure!(
                    followed >= 5 && stayed >= 3,
                    "{at}: only {followed} swatches that follow the ramp and {stayed} that \
                     do not were in view"
                );

                // The page is neutral, and so the same.
                ensure!(
                    page_pixel(&capture)? == Some(page_ground(&next)),
                    "{at}: the page"
                );
                ensure!(
                    page_pixel(&capture)? == page_pixel(&last)?,
                    "{at}: the page changed"
                );
                check_navigation_follows_the_brand(&last, &capture).with_context(|| at.clone())?;
                ensure!(last_theme.colors.neutral_background_1 == next.colors.neutral_background_1);
                // So a brand switch is a small part of the window.
                let share = share_differing(&last.image, &capture.image);
                ensure!(
                    share > 0. && share < 0.2,
                    "{at}: {share:.3} of the pixels changed"
                );

                (last, last_theme) = (capture, next);
            }
            Ok(())
        })
        .expect("the gallery switches brand");
    }
}

fn a_brand_switch_repaints_the_primary_buttons_and_no_others() {
    let mut harness = Harness::new().expect("the harness starts");
    let page = pages::page("button").expect("the gallery has a Button page");
    with_gallery(&mut harness, page, |session| {
        bring_into_view(session, BUTTONS)?;
        let before = session.capture()?;
        pick_brand(session, Brand::Purple)?;
        let after = session.capture()?;
        pick_brand(session, Brand::Blue)?;
        let back = session.capture()?;

        let fill = |brand: Brand| -> Rgba<u8> {
            let colors = theme(FluentAppearance::Light, brand).colors;
            rgba8_over(colors.brand_background, rgba8(colors.neutral_background_1))
        };
        ensure!(before.image.dimensions() == after.image.dimensions());
        ensure!(button_fill(&before, "button/primary/medium/rest")? == Some(fill(Brand::Blue)));
        ensure!(button_fill(&after, "button/primary/medium/rest")? == Some(fill(Brand::Purple)));
        ensure!(fill(Brand::Blue) != fill(Brand::Purple));

        for id in [
            "button/secondary/medium/rest",
            "button/outline/medium/rest",
            "button/subtle/medium/rest",
        ] {
            let button = before.element(id).with_context(|| format!("no `{id}`"))?;
            ensure!(same_within(&before, &after, button), "{id} changed");
        }
        check_navigation_follows_the_brand(&before, &after)?;
        let page = page_ground(&theme(FluentAppearance::Light, Brand::Blue));
        ensure!(page_pixel(&before)? == Some(page));
        ensure!(page_pixel(&after)? == Some(page));

        // And the way back is exact: the first image again, pixel for pixel.
        ensure!(
            back.image == before.image,
            "blue again is not what blue was"
        );
        Ok(())
    })
    .expect("the gallery switches brand");
}

/// What a specimen's own state looks like is the only way to read it from
/// outside: an input does not announce its text. So this types into one, and
/// follows what it draws through the switches.
fn text_typed_into_a_specimen_is_still_drawn_after_a_switch() {
    let mut harness = Harness::new().expect("the harness starts");
    let page = pages::page("input").expect("the gallery has an Input page");
    with_gallery(&mut harness, page, |session| {
        let case = "input/outline/medium/value/rest";
        let frame = |session: &mut Session<'_>| -> Result<Rect> {
            session.read(|window, _| {
                let bounds = window.find_by_label(case).bounds();
                Rect {
                    x: bounds.origin.x.into(),
                    y: bounds.origin.y.into(),
                    width: bounds.size.width.into(),
                    height: bounds.size.height.into(),
                }
            })
        };
        // The table of states is below the page's examples.
        session.drive(move |window, cx, _| {
            let region = window.find(PAGE_REGION).bounds();
            let top = window.find_by_label(case).bounds().top();
            let distance = top - region.top() - px(64.);
            if distance > px(0.) {
                window.scroll(
                    PAGE_REGION,
                    ScrollDelta::Pixels(point(px(0.), -distance)),
                    cx,
                );
                window.pointer_move(Point::default(), None, cx);
            }
        })?;
        let input = frame(session)?;
        let untouched = session.capture()?;

        // Focus it with a click, as a person would, and type.
        let focus = move |window: &mut Window, cx: &mut App| {
            let centre = window.find_by_label(case).bounds().center();
            window.pointer_move(centre, None, cx);
            window.pointer_down(centre, MouseButton::Left, cx);
            window.pointer_up(centre, MouseButton::Left, cx);
        };
        session.drive(move |window, cx, _| {
            focus(window, cx);
            window.press("end", cx);
            window.input("Kept", cx);
        })?;

        // A click on the toolbar takes the focus with it, so from here the
        // input is drawn at rest: its text, and no caret.
        pick_theme(session, FluentAppearance::Dark)?;
        let dark = session.capture()?;
        ensure!(frame(session)? == input, "the input moved");
        pick_theme(session, FluentAppearance::Light)?;
        let light = session.capture()?;
        ensure!(
            !same_within(&untouched, &light, input),
            "the input draws what it drew before anything was typed"
        );
        ensure!(
            !same_within(&dark, &light, input),
            "the input was not restyled"
        );

        // Round again: each theme is the image it was, to the pixel, so the
        // text is drawn the same after a switch as before it.
        pick_theme(session, FluentAppearance::Dark)?;
        ensure!(
            session.capture()?.image == dark.image,
            "dark again is not what dark was"
        );
        pick_theme(session, FluentAppearance::Light)?;
        ensure!(
            session.capture()?.image == light.image,
            "light again is not what light was"
        );

        // And the text is there to be edited: taking off the four characters
        // typed before the switches gives back the input as it first was.
        session.drive(move |window, cx, _| {
            focus(window, cx);
            window.press("end", cx);
            for _ in 0..4 {
                window.press("backspace", cx);
            }
        })?;
        pick_theme(session, FluentAppearance::Light)?;
        let emptied = session.capture()?;
        ensure!(
            same_within(&untouched, &emptied, input),
            "the input is not what it was before the text was typed"
        );
        Ok(())
    })
    .expect("the input keeps its text");
}

/// Where the evidence images go, if they were asked for.
fn evidence_dir() -> Option<PathBuf> {
    let dir = PathBuf::from(std::env::var_os("FLUENT_GATE_EVIDENCE")?);
    Some(if dir.is_absolute() {
        dir
    } else {
        // Cargo runs a test in its package's directory; the name is given
        // from the workspace's.
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(dir)
    })
}

/// Writes the gallery in each theme, and in a second brand ramp, for the
/// Colour page and the Button page. Each page's images are one window,
/// switched by its toolbar.
fn evidence() {
    let Some(dir) = evidence_dir() else {
        println!(
            "evidence: nothing written. Set FLUENT_GATE_EVIDENCE to a directory to write \
             the images."
        );
        return;
    };
    let mut harness = Harness::new().expect("the harness starts");
    for slug in ["colour", "button"] {
        let page = pages::page(slug).expect("the gallery has the page");
        with_gallery(&mut harness, page, |session| {
            let save = |session: &mut Session<'_>, name: String| -> Result<()> {
                let path = dir.join(format!("{name}.png"));
                session.capture()?.save(&path)?;
                println!("evidence: wrote {}", path.display());
                Ok(())
            };
            for (appearance, theme, _) in APPEARANCES {
                pick_theme(session, *appearance)?;
                save(session, format!("{slug}-{theme}"))?;
            }
            for appearance in [FluentAppearance::Light, FluentAppearance::Dark] {
                pick_theme(session, appearance)?;
                pick_brand(session, Brand::Purple)?;
                save(
                    session,
                    format!("{slug}-{}-purple", appearance_slug(appearance)),
                )?;
                pick_brand(session, Brand::Blue)?;
            }
            Ok(())
        })
        .expect("the gallery is captured");
    }
}

/// The tests capture, so they run on the main thread: see
/// [`fluent_snapshot::runner`].
fn main() -> std::process::ExitCode {
    fluent_snapshot::runner::main(fluent_snapshot::capture_tests![
        a_theme_switch_repaints_the_colour_page_in_the_same_window,
        a_theme_switch_repaints_the_button_page_in_the_same_window,
        a_brand_switch_repaints_only_what_the_ramp_reaches,
        a_brand_switch_repaints_the_primary_buttons_and_no_others,
        text_typed_into_a_specimen_is_still_drawn_after_a_switch,
        evidence,
    ])
}
