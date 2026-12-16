//! Proves the instrument: that a capture is headless and deterministic, that
//! the bundled font shapes the text, that the measured box and the crop are
//! right, that simulated input really produces hover, pressed and keyboard
//! focus, and that a capture's parts can be found and its clock advanced.
//!
//! Every state is checked on a secondary medium `Button`, against the active
//! theme's tokens, in all three appearances and at both scales.

use fluent_components::Button;
use fluent_snapshot::{Capture, FONT_SAMPLE, Harness, Interaction, Rect, Spec, rgba8, rgba8_over};
use fluent_theme::FluentAppearance;
use gpui_kit::{Hsla, IntoElement as _, ParentElement as _, Styled as _, div, px};
use image::Rgba;

const THEMES: [FluentAppearance; 3] = [
    FluentAppearance::Light,
    FluentAppearance::Dark,
    FluentAppearance::HighContrast,
];
const SCALES: [f32; 2] = [1., 2.];

fn button(harness: &mut Harness, spec: Spec) -> Capture {
    harness
        .capture(spec, |_, _| Button::new("specimen").label("Button"))
        .expect("the button captures")
}

/// The fill a button's label never reaches: mid-height, inside its 12px
/// horizontal padding.
fn fill(capture: &Capture) -> Rgba<u8> {
    capture
        .pixel(6., capture.height / 2.)
        .expect("inside the image")
}

/// The middle of the top stroke.
fn border(capture: &Capture) -> Rgba<u8> {
    capture
        .pixel(capture.width / 2., 0.5)
        .expect("inside the image")
}

/// The secondary button's fill and stroke tokens in one state.
struct Tokens {
    canvas: Hsla,
    background: Hsla,
    stroke: Hsla,
}

impl Tokens {
    fn fill(&self) -> Rgba<u8> {
        rgba8_over(self.background, rgba8(self.canvas))
    }

    fn border(&self) -> Rgba<u8> {
        rgba8_over(self.stroke, self.fill())
    }
}

fn the_bundled_font_shapes_text() {
    let mut harness = Harness::new().expect("the harness starts");
    let report = harness.font_report().clone();
    println!("font check: {report:?}");

    assert_eq!(report.family, "Inter");
    let weights: Vec<u16> = report
        .sample_widths
        .iter()
        .map(|(weight, _)| *weight)
        .collect();
    assert_eq!(weights, [400, 500, 600, 700]);
    for pair in report.sample_widths.windows(2) {
        assert!(
            pair[0].1 < pair[1].1,
            "each bundled weight is its own face, so a heavier one sets wider: {pair:?}"
        );
    }
    for (weight, width) in &report.sample_widths {
        assert!(
            (width - report.fallback_width).abs() > 0.5,
            "weight {weight} must not shape like the fallback face"
        );
    }

    // The same sample, measured by Chromium on the reference page, which lays
    // text out with the font's own advances as GPUI does. Chromium keeps an
    // advance to a 64th of a pixel, so over the sample's 32 glyphs the two
    // sums may differ by 32 half-steps: a quarter of a pixel. On Linux they
    // are within 0.02px.
    let chromium = fluent_snapshot::reference::manifest()
        .pointer("/fontDiagnostics/fontFingerprint/reference")
        .cloned()
        .expect("the manifest records the reference page's font fingerprint");
    for (weight, width) in &report.sample_widths {
        let reference = chromium[weight.to_string()]
            .as_f64()
            .unwrap_or_else(|| panic!("the fingerprint has no weight {weight}"))
            as f32;
        assert!(
            (width - reference).abs() <= 0.25,
            "\"{FONT_SAMPLE}\" at 14px and weight {weight} is {width}px here and \
             {reference}px in the reference: the two no longer shape text alike"
        );
    }

    let regular = harness.text_width(FONT_SAMPLE, 14., gpui_kit::FontWeight::NORMAL);
    assert_eq!(regular, report.sample_widths[0].1);
}

fn simulated_input_produces_each_state() {
    let mut harness = Harness::new().expect("the harness starts");
    for theme in THEMES {
        let (rest, hover, pressed, focus_stroke) = harness.with_theme(theme, |theme, _| {
            let c = &theme.colors;
            let state = |background, stroke| Tokens {
                canvas: c.neutral_background_1,
                background,
                stroke,
            };
            (
                state(c.neutral_background_1, c.neutral_stroke_1),
                state(c.neutral_background_1_hover, c.neutral_stroke_1_hover),
                state(c.neutral_background_1_pressed, c.neutral_stroke_1_pressed),
                c.stroke_focus_2,
            )
        });

        for scale in SCALES {
            let spec = Spec::new().theme(theme).scale(scale);
            let at = format!("{theme:?} at {scale}x");

            let capture = button(&mut harness, spec);
            assert_eq!(fill(&capture), rest.fill(), "rest fill, {at}");
            assert_eq!(border(&capture), rest.border(), "rest stroke, {at}");

            let capture = button(&mut harness, spec.interaction(Interaction::Hover));
            assert_eq!(fill(&capture), hover.fill(), "hover fill, {at}");
            assert_eq!(border(&capture), hover.border(), "hover stroke, {at}");

            // A press is a pointer press: it takes the pressed tokens and
            // paints no focus indicator.
            let capture = button(&mut harness, spec.interaction(Interaction::Pressed));
            assert_eq!(fill(&capture), pressed.fill(), "pressed fill, {at}");
            assert_eq!(border(&capture), pressed.border(), "pressed stroke, {at}");

            // Keyboard focus recolours the stroke and thickens it with an
            // inset ring one more pixel deep, and leaves the fill at rest.
            let capture = button(&mut harness, spec.interaction(Interaction::FocusVisible));
            let focus = rgba8_over(focus_stroke, rest.fill());
            assert_eq!(fill(&capture), rest.fill(), "focus fill, {at}");
            assert_eq!(border(&capture), focus, "focus stroke, {at}");
            assert_eq!(
                capture.pixel(capture.width / 2., 1.5),
                Some(focus),
                "focus inset ring, {at}"
            );
        }
    }
}

fn the_states_differ_where_the_tokens_do() {
    // The assertions above compare against tokens. This one guards against a
    // theme whose tokens happen to coincide making them vacuous.
    let mut harness = Harness::new().expect("the harness starts");
    let spec = Spec::new();
    let rest = button(&mut harness, spec);
    for interaction in [
        Interaction::Hover,
        Interaction::Pressed,
        Interaction::FocusVisible,
    ] {
        let state = button(&mut harness, spec.interaction(interaction));
        assert_ne!(
            state.image.as_raw(),
            rest.image.as_raw(),
            "{interaction:?} must not look like rest"
        );
        assert_eq!(
            state.size(),
            rest.size(),
            "{interaction:?} must not move the box"
        );
    }
}

fn the_same_spec_gives_the_same_bytes() {
    let mut harness = Harness::new().expect("the harness starts");
    let mut another = Harness::new().expect("a second harness starts");
    for theme in THEMES {
        for scale in SCALES {
            for interaction in [
                Interaction::Rest,
                Interaction::Hover,
                Interaction::Pressed,
                Interaction::FocusVisible,
            ] {
                let spec = Spec::new()
                    .theme(theme)
                    .scale(scale)
                    .padding(4.)
                    .interaction(interaction);
                let first = button(&mut harness, spec);
                let again = button(&mut harness, spec);
                let elsewhere = button(&mut another, spec);
                assert!(
                    first.image.as_raw() == again.image.as_raw(),
                    "{spec:?} captured twice by one harness"
                );
                assert!(
                    first.image.as_raw() == elsewhere.image.as_raw(),
                    "{spec:?} captured by two harnesses"
                );
            }
        }
    }
}

fn no_state_leaks_into_the_next_capture() {
    let mut harness = Harness::new().expect("the harness starts");
    let spec = Spec::new();
    let before = button(&mut harness, spec);
    for interaction in [
        Interaction::Pressed,
        Interaction::Hover,
        Interaction::FocusVisible,
    ] {
        button(&mut harness, spec.interaction(interaction));
        let after = button(&mut harness, spec);
        assert!(
            before.image.as_raw() == after.image.as_raw(),
            "a rest capture after a {interaction:?} one must still be at rest"
        );
    }
}

fn the_crop_is_the_measured_box_plus_padding() {
    let mut harness = Harness::new().expect("the harness starts");
    let canvas = harness.with_theme(FluentAppearance::Light, |theme, _| {
        rgba8(theme.colors.neutral_background_1)
    });
    for scale in SCALES {
        let tight = button(&mut harness, Spec::new().scale(scale));
        assert_eq!(tight.size(), (96., 32.));
        assert_eq!(tight.origin, (0., 0.));
        assert_eq!(
            tight.image.dimensions(),
            ((96. * scale) as u32, (32. * scale) as u32)
        );
        assert_eq!(tight.pixel(-0.5, 16.), None, "nothing outside a tight crop");

        let padded = button(&mut harness, Spec::new().scale(scale).padding(6.));
        assert_eq!(padded.size(), (96., 32.));
        assert_eq!(padded.origin, (6., 6.));
        assert_eq!(padded.canvas, canvas);
        assert_eq!(
            padded.image.dimensions(),
            ((108. * scale) as u32, (44. * scale) as u32)
        );
        // The padding is canvas on every side, and the box starts where the
        // measurement says it does.
        for (x, y) in [(-3., 16.), (99., 16.), (48., -3.), (48., 35.), (-5.5, -5.5)] {
            assert_eq!(padded.pixel(x, y), Some(canvas), "canvas at ({x}, {y})");
        }
        assert_ne!(padded.pixel(48., 0.5), Some(canvas), "the top stroke");
        assert_ne!(padded.pixel(0.5, 16.), Some(canvas), "the left stroke");
        assert_ne!(padded.pixel(95.5, 16.), Some(canvas), "the right stroke");
        assert_ne!(padded.pixel(48., 31.5), Some(canvas), "the bottom stroke");
        assert_eq!(padded.pixel(-6.5, 16.), None);

        // The specimen region is the same pixels however the capture was padded.
        assert!(padded.specimen(0.).as_raw() == tight.image.as_raw());
    }
}

fn a_fractional_box_is_never_cropped_inside() {
    let mut harness = Harness::new().expect("the harness starts");
    let red = gpui_kit::rgb(0xff0000);
    for scale in SCALES {
        let capture = harness
            .capture(Spec::new().scale(scale), move |_, _| {
                div().w(px(40.5)).h(px(20.)).bg(red)
            })
            .expect("the box captures");
        println!(
            "a 40.5 x 20 box at {scale}x measured {:?}, image {:?}",
            capture.size(),
            capture.image.dimensions()
        );
        // What the layout engine does with half a pixel is its business; the
        // harness reports the box it was given and never crops inside it.
        let (width, height) = capture.size();
        assert_eq!(height, 20.);
        assert!((40. ..=41.).contains(&width), "measured {width}");
        assert!(capture.image.width() as f32 >= width * scale);
        assert_eq!(capture.image.height() as f32, 20. * scale);
        assert_eq!(capture.pixel(20., 10.), Some(Rgba([255, 0, 0, 255])));
    }
}

fn a_view_and_extra_input_can_be_captured() {
    let mut harness = Harness::new().expect("the harness starts");
    let spec = Spec::new();

    // Input dispatched by the caller is the same input the harness dispatches.
    let hovered = button(&mut harness, spec.interaction(Interaction::Hover));
    let driven = harness
        .capture_driven(
            spec,
            |_, _| Button::new("specimen").label("Button"),
            |window, cx, bounds| {
                use gpui_kit::InputEvent as _;
                window.dispatch_event(
                    gpui_kit::MouseMoveEvent {
                        position: fluent_snapshot::point_in(bounds, (0.5, 0.5)),
                        pressed_button: None,
                        modifiers: gpui_kit::Modifiers::default(),
                    }
                    .to_platform_input(),
                    cx,
                );
            },
        )
        .expect("the driven capture");
    assert!(hovered.image.as_raw() == driven.image.as_raw());

    // A specimen that is a view is built once and drawn like any other.
    struct Swatch;
    impl gpui_kit::Render for Swatch {
        fn render(
            &mut self,
            _: &mut gpui_kit::Window,
            _: &mut gpui_kit::Context<Self>,
        ) -> impl gpui_kit::IntoElement {
            div()
                .size(px(24.))
                .bg(gpui_kit::rgb(0x00ff00))
                .child(div().size(px(8.)).bg(gpui_kit::rgb(0x0000ff)))
        }
    }
    let view = harness
        .capture_view(spec, |_, cx| {
            use gpui_kit::AppContext as _;
            cx.new(|_| Swatch).into()
        })
        .expect("the view captures");
    assert_eq!(view.size(), (24., 24.));
    assert_eq!(view.pixel(4., 4.), Some(Rgba([0, 0, 255, 255])));
    assert_eq!(view.pixel(16., 16.), Some(Rgba([0, 255, 0, 255])));
}

// The parts a comparison measures are found by the ids their elements were
// observed under, in the specimen's own coordinates.
fn observed_elements_are_found_by_id() {
    use gpui_kit::InteractiveElement as _;
    use gpui_kit::base::TestSupportExt as _;

    let mut harness = Harness::new().expect("the harness starts");
    let capture = harness
        .capture(Spec::new().padding(4.), |_, _| {
            div()
                .id("outer")
                .test_support()
                .p(px(6.))
                .bg(gpui_kit::rgb(0x00ff00))
                .child(
                    div()
                        .id("inner")
                        .test_support()
                        .w(px(20.))
                        .h(px(10.))
                        .bg(gpui_kit::rgb(0x0000ff)),
                )
        })
        .expect("the specimen captures");

    assert_eq!(capture.rect(), Rect::new(0., 0., 32., 22.));
    assert_eq!(capture.element("outer"), Some(capture.rect()));
    let inner = capture
        .element("inner")
        .expect("the inner box was observed");
    assert_eq!(inner, Rect::new(6., 6., 20., 10.));
    assert_eq!(capture.element_within("outer", "inner"), Some(inner));
    assert_eq!(capture.element_within("inner", "outer"), None);
    assert_eq!(capture.element("absent"), None);

    // The same coordinates address the pixels.
    let view = capture.view();
    assert_eq!(view.pixel(6, 6), Some(Rgba([0, 0, 255, 255])));
    assert_eq!(view.pixel(5, 5), Some(Rgba([0, 255, 0, 255])));
    assert_eq!(view.pixel(-1, -1), Some(capture.canvas));
}

// A specimen laid out against the window — a modal — is captured as the
// whole viewport, and its parts are placed in it.
fn a_specimen_can_fill_the_window() {
    use gpui_kit::InteractiveElement as _;
    use gpui_kit::base::TestSupportExt as _;

    let mut harness = Harness::new().expect("the harness starts");
    let capture = harness
        .capture(
            Spec::new().viewport(300., 200.).fill_window(true),
            |_, _| {
                div()
                    .size_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .id("surface")
                            .test_support()
                            .w(px(100.))
                            .h(px(40.))
                            .bg(gpui_kit::rgb(0x0000ff)),
                    )
            },
        )
        .expect("the specimen captures");

    assert_eq!(capture.size(), (300., 200.));
    assert_eq!(capture.image.dimensions(), (300, 200));
    assert_eq!(
        capture.element("surface"),
        Some(Rect::new(100., 80., 100., 40.))
    );
    assert_eq!(capture.pixel(150., 100.), Some(Rgba([0, 0, 255, 255])));
    assert_eq!(capture.pixel(10., 10.), Some(capture.canvas));
}

// Nothing in a capture waits on real time, so what a timer drives stays in
// its first phase unless the clock is moved on.
fn the_clock_can_be_advanced_before_the_screenshot() {
    use std::time::Duration;

    use gpui_kit::AppContext as _;

    const BEFORE: u32 = 0x00ff00;
    const AFTER: u32 = 0x0000ff;

    /// A swatch that changes colour half a second after it is made.
    struct Timed {
        elapsed: bool,
    }
    impl gpui_kit::Render for Timed {
        fn render(
            &mut self,
            _: &mut gpui_kit::Window,
            _: &mut gpui_kit::Context<Self>,
        ) -> impl gpui_kit::IntoElement {
            div()
                .size(px(24.))
                .bg(gpui_kit::rgb(if self.elapsed { AFTER } else { BEFORE }))
        }
    }

    let mut harness = Harness::new().expect("the harness starts");
    let mut after = |advance: u64| {
        harness
            .capture_view(
                Spec::new().advance(Duration::from_millis(advance)),
                |_, cx| {
                    cx.new(|cx| {
                        cx.spawn(async move |this, cx| {
                            cx.background_executor()
                                .timer(Duration::from_millis(500))
                                .await;
                            this.update(cx, |this: &mut Timed, cx| {
                                this.elapsed = true;
                                cx.notify();
                            })
                            .ok();
                        })
                        .detach();
                        Timed { elapsed: false }
                    })
                    .into()
                },
            )
            .expect("the swatch captures")
            .pixel(12., 12.)
    };

    assert_eq!(after(0), Some(rgba8(gpui_kit::rgb(BEFORE).into())));
    assert_eq!(after(400), Some(rgba8(gpui_kit::rgb(BEFORE).into())));
    assert_eq!(after(600), Some(rgba8(gpui_kit::rgb(AFTER).into())));
}

fn impossible_requests_are_errors_not_wrong_pictures() {
    let mut harness = Harness::new().expect("the harness starts");
    let disabled = |_: &mut gpui_kit::Window, _: &mut gpui_kit::App| {
        Button::new("specimen").label("Button").disabled(true)
    };

    // A disabled button is not a tab stop, so there is no focus to show.
    let error = harness
        .capture(Spec::new().interaction(Interaction::FocusVisible), disabled)
        .expect_err("a disabled button cannot take keyboard focus");
    assert!(
        error.to_string().contains("Tab focused nothing"),
        "{error:#}"
    );

    let error = harness
        .capture(Spec::new().scale(0.), disabled)
        .expect_err("a zero scale");
    assert!(error.to_string().contains("scale"), "{error:#}");

    let error = harness
        .capture(Spec::new().viewport(64., 64.), |_, _| {
            div().w(px(200.)).h(px(10.)).flex_none().into_any_element()
        })
        .expect_err("a specimen wider than the viewport");
    assert!(error.to_string().contains("does not fit"), "{error:#}");

    // The harness is still usable afterwards.
    assert_eq!(button(&mut harness, Spec::new()).size(), (96., 32.));
}

/// A button that turns primary when it is clicked, keeping that in the
/// window it is drawn in: a second window would start secondary again.
fn latching_button(window: &mut gpui_kit::Window, cx: &mut gpui_kit::App) -> Button {
    let latched = window.use_keyed_state("latched", cx, |_, _| false);
    let button = Button::new("specimen").label("Button");
    let button = if *latched.read(cx) {
        button.primary()
    } else {
        button
    };
    button.on_click(move |_, _, cx| {
        latched.update(cx, |latched, cx| {
            *latched = true;
            cx.notify();
        });
    })
}

/// Clicks the middle of the specimen.
fn click_specimen(
    window: &mut gpui_kit::Window,
    cx: &mut gpui_kit::App,
    bounds: gpui_kit::Bounds<gpui_kit::Pixels>,
) {
    use gpui_kit::test::TestEventExt as _;
    let centre = bounds.center();
    window.pointer_down(centre, gpui_kit::MouseButton::Left, cx);
    window.pointer_up(centre, gpui_kit::MouseButton::Left, cx);
    // Away again, so the capture is of the button at rest.
    window.pointer_move(gpui_kit::Point::default(), None, cx);
}

fn a_session_captures_one_window_before_and_after_input() {
    let mut harness = Harness::new().expect("the harness starts");
    for theme in THEMES {
        let (secondary, primary) = harness.with_theme(theme, |theme, _| {
            let c = &theme.colors;
            let canvas = rgba8(c.neutral_background_1);
            (
                rgba8_over(c.neutral_background_1, canvas),
                rgba8_over(c.brand_background, canvas),
            )
        });
        assert_ne!(secondary, primary, "{theme:?}");

        let (before, after, again) = harness
            .session(Spec::new().theme(theme), latching_button, |session| {
                let before = session.capture()?;
                session.drive(click_specimen)?;
                let after = session.capture()?;
                // A capture is a reading: taking one changes nothing.
                Ok((before, after, session.capture()?))
            })
            .expect("the session captures");

        assert_eq!(fill(&before), secondary, "{theme:?}");
        // The click reached the window the first capture was taken from: the
        // latch it set is that window's own state.
        assert_eq!(fill(&after), primary, "{theme:?}");
        assert_eq!(before.size(), after.size(), "{theme:?}");
        assert_eq!(before.image.dimensions(), after.image.dimensions());
        assert_ne!(before.image, after.image, "{theme:?}");
        assert_eq!(after.image, again.image, "{theme:?}");
        assert!(after.element("specimen").is_some(), "{theme:?}");
    }

    // The latch belonged to the session's window, which is gone.
    let fresh = harness
        .capture(Spec::new(), latching_button)
        .expect("the button captures");
    assert_eq!(fresh.image, button(&mut harness, Spec::new()).image);
}

fn a_session_follows_a_theme_changed_inside_it() {
    use fluent_theme::FluentTheme;

    let mut harness = Harness::new().expect("the harness starts");
    let canvas_of = |harness: &mut Harness, theme| {
        harness.with_theme(theme, |theme, _| rgba8(theme.colors.neutral_background_1))
    };
    let light = canvas_of(&mut harness, FluentAppearance::Light);
    let dark = canvas_of(&mut harness, FluentAppearance::Dark);
    assert_ne!(light, dark);

    let spec = Spec::new().theme(FluentAppearance::Light).padding(8.);
    let (before, after) = harness
        .session(
            spec,
            |_, _| Button::new("specimen").label("Button"),
            |session| {
                let before = session.capture()?;
                session.drive(|_, cx, _| FluentTheme::change(FluentAppearance::Dark, cx))?;
                Ok((before, session.capture()?))
            },
        )
        .expect("the session captures");

    // The padding is canvas, and the capture says which canvas it was.
    assert_eq!(before.pixel(-4., -4.), Some(light));
    assert_eq!(before.canvas, light);
    assert_eq!(after.pixel(-4., -4.), Some(dark));
    assert_eq!(after.canvas, dark);
    assert_eq!(before.image.dimensions(), after.image.dimensions());

    // The next capture starts in the theme its own spec names.
    let next = button(&mut harness, spec);
    assert_eq!(next.image, before.image);
}

// A session that fails leaves nothing behind either.
fn a_session_leaves_nothing_behind_when_it_fails() {
    let mut harness = Harness::new().expect("the harness starts");
    let error = harness
        .session(Spec::new(), latching_button, |session| {
            session.drive(click_specimen)?;
            Err::<(), _>(anyhow::anyhow!("the caller gave up"))
        })
        .expect_err("the session's error is the caller's");
    assert!(error.to_string().contains("gave up"), "{error:#}");

    // Nothing of the failed session is left: not its window, not its latch.
    assert_eq!(
        harness
            .capture(Spec::new(), latching_button)
            .expect("the button captures")
            .image,
        button(&mut harness, Spec::new()).image
    );
}

/// Two observed swatches side by side that answer the pointer, and a third
/// pair under another id scope, for input aimed at a part.
fn swatches(_: &mut gpui_kit::Window, _: &mut gpui_kit::App) -> gpui_kit::Div {
    use gpui_kit::InteractiveElement as _;
    use gpui_kit::StatefulInteractiveElement as _;
    use gpui_kit::base::TestSupportExt as _;

    let swatch = |id: &'static str| {
        div()
            .id(id)
            .test_support()
            .size(px(20.))
            .bg(gpui_kit::rgb(REST))
            .hover(|style| style.bg(gpui_kit::rgb(HOVERED)))
            .active(|style| style.bg(gpui_kit::rgb(PRESSED)))
    };
    div()
        .flex()
        .gap(px(10.))
        .child(swatch("first"))
        .child(swatch("second"))
        .child(
            div()
                .id("group")
                .test_support()
                .flex()
                .gap(px(10.))
                .child(swatch("first"))
                .child(swatch("third")),
        )
}

const REST: u32 = 0x102030;
const HOVERED: u32 = 0x00ff00;
const PRESSED: u32 = 0xff0000;

fn swatch_color(hex: u32) -> Rgba<u8> {
    Rgba([(hex >> 16) as u8, (hex >> 8) as u8, hex as u8, 255])
}

// A state that belongs to one part of a control — the pointer over a spin
// button's increment arrow, a slider's thumb held down — is reached by
// aiming at the part, by the id it is observed under.
fn a_session_aims_the_pointer_at_a_part() {
    use fluent_snapshot::Target;

    let mut harness = Harness::new().expect("the harness starts");
    let (rest, hovered, pressed) = (
        swatch_color(REST),
        swatch_color(HOVERED),
        swatch_color(PRESSED),
    );
    // The centres of the four swatches, left to right: `first`, `second`,
    // and the group's `first` and `third`.
    let read = |capture: &Capture| {
        [10., 40., 70., 100.].map(|x| capture.pixel(x, 10.).expect("inside the specimen"))
    };
    harness
        .session(Spec::new(), swatches, |session| {
            assert_eq!(read(&session.capture()?), [rest; 4]);

            session.hover(&Target::element("second"))?;
            assert_eq!(read(&session.capture()?), [rest, hovered, rest, rest]);

            session.press(&Target::element("third"))?;
            assert_eq!(read(&session.capture()?), [rest, rest, rest, pressed]);
            // The button stays down until it is let go, where the pointer is.
            session.release()?;
            assert_eq!(read(&session.capture()?), [rest, rest, rest, hovered]);

            // An id two elements share needs the ancestor that tells them
            // apart, and says so rather than picking one.
            let ambiguous = session
                .hover(&Target::element("first"))
                .expect_err("two elements are observed as `first`");
            assert!(
                ambiguous.to_string().contains("2 elements"),
                "{ambiguous:#}"
            );
            session.hover(&Target::within("group", "first"))?;
            assert_eq!(read(&session.capture()?), [rest, rest, hovered, rest]);

            let missing = session
                .hover(&Target::element("fourth"))
                .expect_err("nothing is observed as `fourth`");
            assert!(missing.to_string().contains("no element"), "{missing:#}");

            // A point is in the specimen's own coordinates, as a pixel is.
            session.hover(&Target::point(10., 10.))?;
            assert_eq!(read(&session.capture()?), [hovered, rest, rest, rest]);

            // A click leaves the pointer where it clicked.
            session.click(&Target::Specimen)?;
            session.hover(&Target::element("second"))?;
            assert_eq!(read(&session.capture()?), [rest, hovered, rest, rest]);
            Ok(())
        })
        .expect("the session runs");

    // None of it outlives the session.
    let after = harness.capture(Spec::new(), swatches).expect("a capture");
    assert_eq!(read(&after), [rest; 4]);
}

// Something a specimen opens — a menu's surface, a tooltip — is not in the
// specimen's box. A capture can be cropped to any observed element instead,
// and is then measured from that element's corner.
fn a_capture_can_be_cropped_to_an_observed_element() {
    use fluent_snapshot::Target;

    let mut harness = Harness::new().expect("the harness starts");
    let spec = Spec::new().padding(4.);
    let (whole, part) = harness
        .session(spec, swatches, |session| {
            session.hover(&Target::element("third"))?;
            Ok((
                session.capture()?,
                session.capture_of(&Target::element("group"))?,
            ))
        })
        .expect("the session captures");

    assert_eq!(whole.size(), (110., 20.));
    assert_eq!(part.size(), (50., 20.));
    assert_eq!(part.origin, (4., 4.));
    assert_eq!(part.image.dimensions(), (58, 28));
    // The same pixels, addressed from the group's corner.
    assert_eq!(part.pixel(40., 10.), Some(swatch_color(HOVERED)));
    assert_eq!(part.pixel(40., 10.), whole.pixel(100., 10.));
    // The padding takes in what is beside the element: the gap, in the
    // canvas's colour.
    assert_eq!(part.pixel(-2., 10.), Some(part.canvas));
    // Observed elements are relative to it too.
    assert_eq!(
        part.element("third"),
        Some(Rect::new(30., 0., 20., 20.)),
        "{:?}",
        part.elements
    );
    assert_eq!(part.element("group"), Some(Rect::new(0., 0., 50., 20.)));
}

// Keys go to whatever has the focus, as key events: an arrow key moves a
// roving focus, Enter activates, and neither types anything.
fn a_session_sends_keys_to_the_focus() {
    let mut harness = Harness::new().expect("the harness starts");
    let (secondary, primary) = harness.with_theme(FluentAppearance::Light, |theme, _| {
        let c = &theme.colors;
        let canvas = rgba8(c.neutral_background_1);
        (
            rgba8_over(c.neutral_background_1, canvas),
            rgba8_over(c.brand_background, canvas),
        )
    });
    harness
        .session(Spec::new(), latching_button, |session| {
            assert_eq!(fill(&session.capture()?), secondary);
            // Nothing has the focus yet, so the key reaches nothing.
            session.key("enter")?;
            assert_eq!(fill(&session.capture()?), secondary);
            session.tab()?;
            session.key("enter")?;
            assert_eq!(fill(&session.capture()?), primary);
            Ok(())
        })
        .expect("the session runs");

    let error = harness
        .session(Spec::new(), latching_button, |session| session.key("a-b"))
        .expect_err("a keystroke that does not parse is refused");
    assert!(error.to_string().contains("not a keystroke"), "{error:#}");
}

// The reference page is captured with reduced motion, and so is a specimen
// unless its spec says otherwise: a transition is at its end at once. The
// cases the reference froze mid-animation turn it off and move the clock.
fn motion_is_reduced_unless_a_spec_freezes_it_at_a_time() {
    use gpui_kit::base::TestSupportExt as _;
    use gpui_kit::{Animation, AnimationExt as _, InteractiveElement as _};
    use std::time::Duration;

    // A bar that grows to 80px over a second, and a block that spins forever.
    let animated = |_: &mut gpui_kit::Window, _: &mut gpui_kit::App| {
        div()
            .w(px(100.))
            .h(px(20.))
            .flex()
            .child(
                div()
                    .id("bar")
                    .test_support()
                    .h(px(10.))
                    .bg(gpui_kit::rgb(HOVERED))
                    .with_animation(
                        "grow",
                        Animation::new(Duration::from_secs(1)),
                        |bar, delta| bar.w(px(80. * delta)),
                    ),
            )
            .child(
                div()
                    .id("loop")
                    .test_support()
                    .h(px(10.))
                    .bg(gpui_kit::rgb(PRESSED))
                    .with_animation(
                        "cycle",
                        Animation::new(Duration::from_secs(1)).repeat(),
                        |block, delta| block.w(px(4. + 16. * delta)),
                    ),
            )
    };
    let widths = |capture: &Capture| {
        (
            capture.element("bar").expect("the bar is observed").width,
            capture.element("loop").expect("the loop is observed").width,
        )
    };
    let mut harness = Harness::new().expect("the harness starts");

    // Reduced, the default: a one-shot animation is at its end and a
    // repeating one at its start, whatever the clock says.
    let reduced = harness.capture(Spec::new(), animated).expect("a capture");
    assert_eq!(widths(&reduced), (80., 4.));
    let later = harness
        .capture(Spec::new().advance(Duration::from_millis(375)), animated)
        .expect("a capture");
    assert_eq!(widths(&later), (80., 4.));

    // Running: at its start until the clock moves, then exactly as far along
    // as the clock moved, since the clock is the app's own.
    let running = Spec::new().reduce_motion(false);
    let start = harness.capture(running, animated).expect("a capture");
    assert_eq!(widths(&start), (0., 4.));
    let frozen = harness
        .capture(running.advance(Duration::from_millis(375)), animated)
        .expect("a capture");
    assert_eq!(widths(&frozen), (30., 10.));
    let again = harness
        .capture(running.advance(Duration::from_millis(375)), animated)
        .expect("a capture");
    assert!(frozen.image.as_raw() == again.image.as_raw());

    // The next capture is reduced again without asking.
    let after = harness.capture(Spec::new(), animated).expect("a capture");
    assert_eq!(widths(&after), (80., 4.));
}

// A session can be opened on a view built once, as a capture can.
fn a_session_can_be_opened_on_a_view() {
    use gpui_kit::AppContext as _;

    struct Counter(u32);
    impl gpui_kit::Render for Counter {
        fn render(
            &mut self,
            _: &mut gpui_kit::Window,
            _: &mut gpui_kit::Context<Self>,
        ) -> impl gpui_kit::IntoElement {
            self.0 += 1;
            div().size(px(24.)).bg(gpui_kit::rgb(HOVERED))
        }
    }
    let mut harness = Harness::new().expect("the harness starts");
    let built = std::rc::Rc::new(std::cell::Cell::new(0));
    let size = harness
        .session_view(
            Spec::new(),
            {
                let built = built.clone();
                move |_, cx| {
                    built.set(built.get() + 1);
                    cx.new(|_| Counter(0)).into()
                }
            },
            |session| {
                let first = session.capture()?;
                session.hover(&fluent_snapshot::Target::Specimen)?;
                Ok((first.size(), session.capture()?.size()))
            },
        )
        .expect("the session runs");
    assert_eq!(size, ((24., 24.), (24., 24.)));
    assert_eq!(
        built.get(),
        1,
        "the view is built once, however many frames"
    );
}

/// The tests capture, so they run on the main thread: see
/// [`fluent_snapshot::runner`].
fn main() -> std::process::ExitCode {
    fluent_snapshot::runner::main(fluent_snapshot::capture_tests![
        the_bundled_font_shapes_text,
        simulated_input_produces_each_state,
        the_states_differ_where_the_tokens_do,
        the_same_spec_gives_the_same_bytes,
        no_state_leaks_into_the_next_capture,
        the_crop_is_the_measured_box_plus_padding,
        a_fractional_box_is_never_cropped_inside,
        a_view_and_extra_input_can_be_captured,
        observed_elements_are_found_by_id,
        a_specimen_can_fill_the_window,
        the_clock_can_be_advanced_before_the_screenshot,
        impossible_requests_are_errors_not_wrong_pictures,
        a_session_captures_one_window_before_and_after_input,
        a_session_follows_a_theme_changed_inside_it,
        a_session_leaves_nothing_behind_when_it_fails,
        a_session_aims_the_pointer_at_a_part,
        a_capture_can_be_cropped_to_an_observed_element,
        a_session_sends_keys_to_the_focus,
        motion_is_reduced_unless_a_spec_freezes_it_at_a_time,
        a_session_can_be_opened_on_a_view,
    ])
}
