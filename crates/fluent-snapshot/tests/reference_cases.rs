//! The proof suite: a handful of reference cases, built with
//! `fluent_components`, captured headlessly and judged against
//! `reference/manifest.json`.
//!
//! For each case three things are checked, in decreasing order of what a test
//! can honestly assert:
//!
//! 1. **The box.** The measured height equals the manifest's, always. The
//!    width does too wherever something other than the label's own width
//!    decides it — a minimum width, a fixed width.
//! 2. **Structure pixels.** Points that carry no text — the middle of each
//!    stroke, the fill inside the padding, a focus ring — are exactly the
//!    colour the manifest's computed style says.
//! 3. **The whole image**, against the reference PNG. Reported and written to
//!    `target/fluent-snapshot/proof/` for a person to look at, and never
//!    asserted: two text rasterizers do not agree on a glyph's edge pixels.
//!
//! The light theme is asserted at 1x and 2x. The other two themes run the
//! same checks and report what they find.

use std::fmt::Write as _;

use fluent_components::{Button, Checkbox, Input};
use fluent_snapshot::reference::{self, BoxShadow, Style};
use fluent_snapshot::{
    Capture, Harness, Interaction, Probe, Spec, compare, compare_band, compare_probes,
    compare_with_tolerance, ink_bounds, output_dir, write_side_by_side,
};
use fluent_theme::FluentAppearance;
use gpui_kit::base::input::InputState;
use gpui_kit::{
    AnyElement, App, IntoElement as _, ParentElement as _, Styled as _, Window, div, px,
};
use image::Rgba;

/// What decides a case's width.
#[derive(Clone, Copy, PartialEq)]
enum Width {
    /// Something in the control: a minimum width. The component is on the
    /// hook for it.
    Control,
    /// This test: Fluent's `Input` takes its width from the native `<input>`
    /// element's intrinsic size, which has no GPUI counterpart, so the
    /// specimen is put in a box of the manifest's width.
    Fixture,
    /// The label's shaped width, which two text systems do not agree on.
    Text,
}

/// Which structure a case paints, and so which points to sample.
#[derive(Clone, Copy)]
enum Kind {
    Button,
    Checkbox,
    Input,
}

struct Case {
    name: &'static str,
    kind: Kind,
    interaction: Interaction,
    width: Width,
    build: fn(&mut Window, &mut App) -> AnyElement,
}

/// The reference page's Input width, which the fixture reproduces.
const INPUT_WIDTH: f32 = 244.;

fn secondary(_: &mut Window, _: &mut App) -> AnyElement {
    Button::new("specimen").label("Button").into_any_element()
}

fn secondary_disabled(_: &mut Window, _: &mut App) -> AnyElement {
    Button::new("specimen")
        .label("Button")
        .disabled(true)
        .into_any_element()
}

fn primary(_: &mut Window, _: &mut App) -> AnyElement {
    Button::new("specimen")
        .primary()
        .label("Button")
        .into_any_element()
}

fn checkbox(_: &mut Window, _: &mut App) -> AnyElement {
    Checkbox::new("specimen")
        .label("Checkbox")
        .checked(true)
        .into_any_element()
}

fn input(window: &mut Window, cx: &mut App) -> AnyElement {
    let state = window.use_keyed_state("specimen-state", cx, |window, cx| {
        InputState::new(window, cx).placeholder("Placeholder")
    });
    div()
        .w(px(INPUT_WIDTH))
        .child(Input::new(&state))
        .into_any_element()
}

const CASES: &[Case] = &[
    Case {
        name: "button/secondary/medium/rest",
        kind: Kind::Button,
        interaction: Interaction::Rest,
        width: Width::Control,
        build: secondary,
    },
    Case {
        name: "button/secondary/medium/hover",
        kind: Kind::Button,
        interaction: Interaction::Hover,
        width: Width::Control,
        build: secondary,
    },
    Case {
        name: "button/secondary/medium/pressed",
        kind: Kind::Button,
        interaction: Interaction::Pressed,
        width: Width::Control,
        build: secondary,
    },
    Case {
        name: "button/secondary/medium/focus",
        kind: Kind::Button,
        interaction: Interaction::FocusVisible,
        width: Width::Control,
        build: secondary,
    },
    Case {
        name: "button/secondary/medium/disabled",
        kind: Kind::Button,
        interaction: Interaction::Rest,
        width: Width::Control,
        build: secondary_disabled,
    },
    Case {
        name: "button/primary/medium/rest",
        kind: Kind::Button,
        interaction: Interaction::Rest,
        width: Width::Control,
        build: primary,
    },
    Case {
        name: "button/primary/medium/focus",
        kind: Kind::Button,
        interaction: Interaction::FocusVisible,
        width: Width::Control,
        build: primary,
    },
    Case {
        name: "checkbox/checked/medium/label-after/rest",
        kind: Kind::Checkbox,
        interaction: Interaction::Rest,
        width: Width::Text,
        build: checkbox,
    },
    Case {
        name: "checkbox/checked/medium/label-after/focus",
        kind: Kind::Checkbox,
        interaction: Interaction::FocusVisible,
        width: Width::Text,
        build: checkbox,
    },
    Case {
        name: "input/outline/medium/placeholder/rest",
        kind: Kind::Input,
        interaction: Interaction::Rest,
        width: Width::Fixture,
        build: input,
    },
];

/// A probe and the colour the manifest says is there.
struct Expected {
    probe: Probe,
    color: Rgba<u8>,
    /// Which manifest value the colour came from.
    source: &'static str,
}

/// `color` painted over `under`, as a browser composites it.
fn over(color: Rgba<u8>, under: Rgba<u8>) -> Rgba<u8> {
    let alpha = color[3] as f32 / 255.;
    let blend = |channel: usize| {
        (color[channel] as f32 * alpha + under[channel] as f32 * (1. - alpha)).round() as u8
    };
    Rgba([blend(0), blend(1), blend(2), 255])
}

fn style_color(style: &Style, property: &str) -> Rgba<u8> {
    reference::color(style, property)
        .unwrap_or_else(|| panic!("the manifest has no colour for {property}"))
}

fn style_px(style: &Style, property: &str) -> f32 {
    style
        .get(property)
        .and_then(|value| reference::parse_px(value))
        .unwrap_or_else(|| panic!("the manifest has no length for {property}"))
}

/// A case's CSS outline, as its width and colour, if it paints anything.
fn visible_outline(style: &Style) -> Option<(f32, Rgba<u8>)> {
    let color = style_color(style, "outlineColor");
    (style["outlineStyle"] != "none" && color[3] > 0)
        .then(|| (style_px(style, "outlineWidth"), color))
}

/// Probes for a ring drawn outside a `size` box, from `band.0` to `band.1`
/// logical pixels out: both halves of the ring's width in the middle of each
/// side, and the canvas just past it.
fn outside_ring(
    expected: &mut Vec<Expected>,
    name: &str,
    size: (f32, f32),
    band: (f32, f32),
    (color, canvas): (Rgba<u8>, Rgba<u8>),
    source: &'static str,
) {
    let (width, height) = size;
    let (inner, outer) = band;
    let stroke = outer - inner;
    for (half, distance) in [
        ("inner", inner + stroke * 0.25),
        ("outer", inner + stroke * 0.75),
    ] {
        let points = [
            ("top", width / 2., -distance),
            ("right", width + distance, height / 2.),
            ("bottom", width / 2., height + distance),
            ("left", -distance, height / 2.),
        ];
        for (side, x, y) in points {
            expected.push(Expected {
                probe: Probe::new(format!("{name}-{side}-{half}"), x, y),
                color,
                source,
            });
        }
    }
    expected.push(Expected {
        probe: Probe::new(format!("past-{name}"), -(outer + 0.5), height / 2.),
        color: canvas,
        source: "canvas",
    });
}

/// The points to sample for a case, with the colours its manifest record
/// says they are. `width` and `height` are the capture's measured box.
fn expectations(
    theme: FluentAppearance,
    case: &Case,
    canvas: Rgba<u8>,
    width: f32,
    height: f32,
) -> Vec<Expected> {
    let style = reference::case_style(theme, case.name).expect("the case is in the manifest");
    let fill = over(style_color(&style, "backgroundColor"), canvas);
    let expect = |probe: Probe, color: Rgba<u8>, source: &'static str| Expected {
        probe,
        color,
        source,
    };
    let mut expected = Vec::new();

    match case.kind {
        Kind::Button | Kind::Input => {
            // The middle of each stroke, clear of the rounded corners. A
            // transparent stroke shows the fill it is drawn over.
            let border = style_px(&style, "borderTopWidth");
            let sources = [
                "borderTopColor",
                "borderRightColor",
                "borderBottomColor",
                "borderLeftColor",
            ];
            for (probe, source) in Probe::border_edges(width, height, border)
                .into_iter()
                .zip(sources)
            {
                expected.push(expect(
                    probe,
                    over(style_color(&style, source), fill),
                    source,
                ));
            }
            // The fill, inside the horizontal padding where no text reaches.
            for probe in Probe::fill_sides(width, height, 6.) {
                expected.push(expect(probe, fill, "backgroundColor"));
            }
            // A button's focus indicator is inset shadows: rings inside the
            // stroke, the first layer on top. Sample each ring's own band,
            // then the fill just past the deepest.
            let shadows = reference::parse_box_shadows(&style["boxShadow"])
                .expect("the manifest's box-shadow parses");
            let rings: Vec<&BoxShadow> = shadows.iter().filter(|shadow| shadow.inset).collect();
            let mut depth = border;
            for ring in &rings {
                if ring.spread + border > depth {
                    let middle = (depth + ring.spread + border) / 2.;
                    expected.push(expect(
                        Probe::new(format!("ring-{}px", ring.spread), width / 2., middle),
                        over(ring.color, fill),
                        "boxShadow (inset)",
                    ));
                    depth = ring.spread + border;
                }
            }
            if !rings.is_empty() {
                expected.push(expect(
                    Probe::new("fill-inside-rings", width / 2., depth + 0.5),
                    fill,
                    "backgroundColor",
                ));
            }
        }
        Kind::Checkbox => {
            // Fluent gives the indicator a `spacingHorizontalS` margin, which
            // is where it sits in the control's box.
            const MARGIN: f32 = 8.;
            let (edge, _) = reference::part_box(theme, case.name, "indicator")
                .expect("the checkbox records its indicator");
            let indicator = reference::part_style(theme, case.name, "indicator")
                .expect("the checkbox records its indicator");
            let indicator_fill = over(style_color(&indicator, "backgroundColor"), canvas);
            let middle = MARGIN + edge / 2.;
            let sides = [
                (
                    "indicator-border-top",
                    middle,
                    MARGIN + 0.5,
                    "borderTopColor",
                ),
                (
                    "indicator-border-right",
                    MARGIN + edge - 0.5,
                    middle,
                    "borderRightColor",
                ),
                (
                    "indicator-border-bottom",
                    middle,
                    MARGIN + edge - 0.5,
                    "borderBottomColor",
                ),
                (
                    "indicator-border-left",
                    MARGIN + 0.5,
                    middle,
                    "borderLeftColor",
                ),
            ];
            for (name, x, y, source) in sides {
                expected.push(expect(
                    Probe::new(name, x, y),
                    over(style_color(&indicator, source), indicator_fill),
                    source,
                ));
            }
            // Just inside the left stroke, outside the 12px glyph.
            expected.push(expect(
                Probe::new("indicator-fill", MARGIN + 1.5, middle),
                indicator_fill,
                "indicator backgroundColor",
            ));
            // The control's own box has no fill: the margin shows the canvas.
            expected.push(expect(
                Probe::new("margin", MARGIN / 2., middle),
                fill,
                "backgroundColor",
            ));
            // Focus is a ring on `::after`, outside the box by its own offset.
            if let Some(ring) = reference::case_after(theme, case.name) {
                let outer = -style_px(&ring, "top");
                let stroke = style_px(&ring, "borderTopWidth");
                let color = over(style_color(&ring, "borderTopColor"), canvas);
                outside_ring(
                    &mut expected,
                    "ring",
                    (width, height),
                    (outer - stroke, outer),
                    (color, canvas),
                    "::after border",
                );
            }
        }
    }
    // A focused button also has a CSS outline, just outside its box. Fluent
    // gives it the transparent stroke role, which only high contrast shows.
    if let Some((outline, color)) = visible_outline(&style) {
        outside_ring(
            &mut expected,
            "outline",
            (width, height),
            (0., outline),
            (over(color, canvas), canvas),
            "outlineColor",
        );
    }
    expected
}

/// What one capture of one case found.
struct Outcome {
    case: &'static str,
    theme: FluentAppearance,
    scale: f32,
    failures: Vec<String>,
    row: String,
}

fn run_case(harness: &mut Harness, theme: FluentAppearance, dpr: u32, case: &Case) -> Outcome {
    let scale = dpr as f32;
    let slug = reference::theme_slug(theme);
    // The reference crop's own padding, which the comparison with its PNG
    // uses, and enough canvas beyond that to see an outline the crop cut off.
    let padding = reference::case_pad(theme, case.name);
    let style = reference::case_style(theme, case.name).expect("the case is in the manifest");
    let outline = visible_outline(&style).map_or(0., |(width, _)| width + 1.);
    let spec = Spec::new()
        .theme(theme)
        .scale(scale)
        .padding(padding.max(outline))
        .interaction(case.interaction);
    let capture: Capture = harness
        .capture(spec, case.build)
        .unwrap_or_else(|error| panic!("{}: {error:#}", case.name));
    let mut failures = Vec::new();

    // (a) The box.
    let (box_width, box_height) =
        reference::case_box(theme, case.name).expect("the case is in the manifest");
    if capture.height != box_height {
        failures.push(format!(
            "height {} != manifest {box_height}",
            capture.height
        ));
    }
    if case.width == Width::Control && capture.width != box_width {
        failures.push(format!("width {} != manifest {box_width}", capture.width));
    }
    let width_note = match case.width {
        Width::Control => "",
        Width::Fixture => " (set by the fixture)",
        Width::Text => " (text decides)",
    };

    // (b) Structure pixels against the manifest's computed colours.
    let expected = expectations(theme, case, capture.canvas, capture.width, capture.height);
    let mut matched = 0;
    for point in &expected {
        let actual = capture.pixel(point.probe.x, point.probe.y);
        if actual == Some(point.color) {
            matched += 1;
        } else {
            failures.push(format!(
                "{} at ({}, {}): {actual:?} != {:?} from {}",
                point.probe.name, point.probe.x, point.probe.y, point.color, point.source
            ));
        }
    }

    // (c) The whole image against the reference PNG: reported only.
    let directory = output_dir()
        .join("proof")
        .join(slug)
        .join(format!("{dpr}x"));
    let file = case.name.replace('/', "__");
    capture
        .save(directory.join(format!("{file}.png")))
        .expect("the capture is written");
    let against_png = match reference::load(theme, dpr, case.name) {
        None => "no reference PNG (run `node capture.mjs` in reference/)".to_string(),
        Some(expected_png) => {
            let actual = capture.specimen(padding);
            let wanted = expected_png.specimen(padding);
            write_side_by_side(
                &actual,
                &wanted,
                4,
                directory.join(format!("{file}.diff.png")),
            )
            .expect("the side-by-side is written");
            let exact = compare(&actual, &wanted);
            let loose = compare_with_tolerance(&actual, &wanted, 16);
            // Three logical pixels: the stroke and corners of a button, inside
            // its 5px vertical padding, so no label pixel is in the band.
            let band = compare_band(&actual, &wanted, (3. * scale) as u32, 16);
            let probes: Vec<Probe> = expected.iter().map(|point| point.probe.clone()).collect();
            let results = compare_probes(&capture, &expected_png, &probes);
            let agreeing = results.iter().filter(|result| result.matches(0)).count();
            let disagreeing: Vec<String> = results
                .iter()
                .filter(|result| !result.matches(0))
                .map(ToString::to_string)
                .collect();
            // Where each renderer put the label: the ink inside the box,
            // clear of the stroke and, for a checkbox, of the indicator.
            let ink = |image: &image::RgbaImage| {
                let device = |logical: f32| (logical * scale).round() as u32;
                let left = match case.kind {
                    Kind::Checkbox => 26.,
                    Kind::Button | Kind::Input => 4.,
                };
                let ground = *image.get_pixel(device(padding + left), device(padding + 16.));
                ink_bounds(
                    image,
                    (
                        device(padding + left),
                        device(padding + 4.),
                        device(box_width - left - 4.),
                        device(box_height - 8.),
                    ),
                    ground,
                    48,
                )
                .map(|(l, t, r, b)| {
                    let logical = |value: u32| value as f32 / scale - padding;
                    format!(
                        "x {}..{} y {}..{}",
                        logical(l),
                        logical(r),
                        logical(t),
                        logical(b)
                    )
                })
                .unwrap_or_else(|| "none".to_string())
            };
            let (ink_actual, ink_wanted) = (ink(&actual), ink(&wanted));
            let mut text = format!(
                "{}x{} vs {}x{}; differing {:.1}% exact, {:.1}% beyond 16/255 (max {}, mean {:.2}); \
                 3px frame {:.1}% beyond 16/255; probes {agreeing}/{} equal{}",
                exact.actual_size.0,
                exact.actual_size.1,
                exact.expected_size.0,
                exact.expected_size.1,
                exact.fraction() * 100.,
                loose.fraction() * 100.,
                exact.max_channel_error,
                exact.mean_channel_error,
                band.fraction() * 100.,
                results.len(),
                if expected_png.is_aligned() {
                    ""
                } else {
                    " (PNG is off the pixel grid)"
                },
            );
            for line in disagreeing {
                write!(text, "\n      PNG probe: {line}").unwrap();
            }
            write!(
                text,
                "\n    label ink box: GPUI {ink_actual}; Chromium {ink_wanted}"
            )
            .unwrap();
            text
        }
    };

    let row = format!(
        "{} [{slug} {dpr}x]\n    box: measured {}x{}, manifest {box_width}x{box_height}{width_note}\n    \
         manifest colours: {matched}/{} probes exact\n    reference PNG: {against_png}",
        case.name,
        capture.width,
        capture.height,
        expected.len(),
    );
    Outcome {
        case: case.name,
        theme,
        scale,
        failures,
        row,
    }
}

fn run_theme(theme: FluentAppearance) -> Vec<Outcome> {
    let mut harness = Harness::new().expect("the harness starts");
    let mut outcomes = Vec::new();
    for dpr in [1, 2] {
        for case in CASES {
            outcomes.push(run_case(&mut harness, theme, dpr, case));
        }
    }
    let mut report = String::new();
    for outcome in &outcomes {
        writeln!(report, "{}", outcome.row).unwrap();
        for failure in &outcome.failures {
            writeln!(report, "    MISMATCH: {failure}").unwrap();
        }
    }
    println!("{report}");
    let path = output_dir()
        .join("proof")
        .join(format!("report-{}.txt", reference::theme_slug(theme)));
    std::fs::create_dir_all(path.parent().expect("the report has a directory"))
        .and_then(|()| std::fs::write(&path, &report))
        .expect("the report is written");
    println!("written to {}", path.display());
    outcomes
}

fn mismatches(outcomes: &[Outcome]) -> Vec<String> {
    outcomes
        .iter()
        .flat_map(|outcome| {
            outcome.failures.iter().map(move |failure| {
                format!(
                    "{} [{:?} {}x]: {failure}",
                    outcome.case, outcome.theme, outcome.scale
                )
            })
        })
        .collect()
}

fn light_cases_match_the_manifest() {
    let found = mismatches(&run_theme(FluentAppearance::Light));
    assert!(
        found.is_empty(),
        "{} mismatches against reference/manifest.json:\n{}",
        found.len(),
        found.join("\n")
    );
}

/// The same checks in the other two themes. Reported, not asserted: the proof
/// suite's contract is the light theme, and what this finds elsewhere is for
/// the components' owner to read.
fn dark_and_high_contrast_cases_are_reported() {
    for theme in [FluentAppearance::Dark, FluentAppearance::HighContrast] {
        let found = mismatches(&run_theme(theme));
        println!("{theme:?}: {} mismatches", found.len());
    }
}

/// The tests capture, so they run on the main thread: see
/// [`fluent_snapshot::runner`].
fn main() -> std::process::ExitCode {
    fluent_snapshot::runner::main(fluent_snapshot::capture_tests![
        light_cases_match_the_manifest,
        dark_and_high_contrast_cases_are_reported,
    ])
}
