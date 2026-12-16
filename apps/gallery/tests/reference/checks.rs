//! What a case is checked with: the reference's record for it, the capture's
//! box and parts, a recorder for the findings, and the measurements every
//! control shares — a box's fill, its strokes, its corners, what is painted
//! around it, where its text's ink is, and where its parts are.
//!
//! Every tolerance is a constant here, with its reason. A check that is not
//! exact says so in the report, case by case.

// A toolkit: each component's module uses the part of it its cases need, and
// a helper no registered component uses yet is not dead.
#![allow(dead_code)]

use std::fmt::Write as _;

use fluent_snapshot::reference::{self, BoxShadow, Reference, Style};
use fluent_snapshot::{
    Capture, CastShadow, Corner, CornerModel, Layer, PixelRect, Rect, Side, View, edge_run,
    fit_corner_radius_over, ink_box, ink_peak,
};
use gpui_fluent_ui::ElementId;
use gpui_fluent_ui::theme::FluentAppearance;
use image::Rgba;

/// How much wider than the reference a box whose width its text decides may
/// be, in pixels at 1x. It may not be narrower at all.
///
/// The reference and GPUI shape text with the same fractional advances, so a
/// label is the same width in both. Chromium lays the box out at that width:
/// a medium checkbox with its label is 110.66px wide. GPUI rounds a text's
/// width up to a whole pixel before laying it out, so the same checkbox is
/// 111px. The difference is therefore always in one direction and always
/// less than a pixel, and a box that is narrower than the reference, or a
/// whole pixel wider, has a cause other than this one.
pub const TEXT_WIDTH_CEILING: f32 = 1.;

/// How far a measured length may be from the reference's and still be the
/// same length: the manifest writes lengths to two decimal places.
pub const LENGTH_EPSILON: f32 = 0.01;

/// How far a part that is centred in its box may be from where the reference
/// has it, in pixels at 1x.
///
/// GPUI's layout puts every box on whole pixels. CSS does not: a 20px icon
/// centred in a 31px content box sits at 5.5px. The part is then half a pixel
/// to one side in the capture, and never more.
pub const CENTRING_TOLERANCE: f32 = 0.5;

/// How far a part whose place depends on a text's width may be from where
/// the reference has it, in pixels at 1x. It must be nearer than this.
///
/// GPUI rounds a text's width up by less than a pixel
/// ([`TEXT_WIDTH_CEILING`]), and what is laid out around the text moves with
/// it. A part that follows the text starts that much later. A text aligned
/// to the end of its box starts that much earlier. A text centred in its box
/// starts half of it earlier, and is then put on a whole pixel
/// ([`CENTRING_TOLERANCE`]). In each case the part is less than a whole
/// pixel from the reference's place, so a part a whole pixel out has
/// another cause.
pub const TEXT_SHIFT: f32 = 1.;

/// How far the edges of a label's ink may be from the reference PNG's, in
/// pixels at 1x.
///
/// The glyphs are at the same fractional positions in both, give or take the
/// part of a pixel [`TEXT_WIDTH_CEILING`] moves a centred label by. What is
/// left is the two rasterizers disagreeing about which edge pixel a stem's
/// anti-aliasing reaches, and a reference PNG whose control sat at a
/// fractional x on the page: one pixel covers both.
pub const INK_TOLERANCE: i64 = 1;

/// How far the share of a glyph's box its ink covers may be from the
/// reference PNG's, as a fraction of the box.
///
/// This is what tells a glyph's filled variant from its regular one, which
/// have the same ink box: the filled calendar covers 44% of its box and the
/// regular one 16%. The two rasterizers draw one outline with coverage a few
/// hundredths apart, which this allows and a wrong variant is far beyond.
pub const INK_WEIGHT_TOLERANCE: f32 = 0.08;

/// How far the most covered pixel of a text's ink may be from the text's
/// colour, in levels per channel.
///
/// A stem that covers a whole pixel paints the text's colour exactly, and at
/// every size and weight here some stem very nearly does: across all the
/// cases the peak is never more than one level short on Linux. The allowance
/// is a little wider than that for another platform's rasterizer, and far
/// narrower than the distance between any two text colours of a theme.
pub const TEXT_COLOR_TOLERANCE: u8 = 8;

/// How far a painted colour may be from one the reference composites, in
/// levels per channel.
///
/// A translucent CSS colour over an opaque one is blended by the browser and
/// by GPUI's renderer separately, and the two round the result differently.
pub const BLEND_TOLERANCE: u8 = 1;

/// How far a stroke's pixels may be from its colour where the edge is an arc
/// all the way along, in levels per channel.
///
/// A circular button has no straight run on its short sides, so even the
/// pixel on the tangent is a few percent uncovered.
pub const ARC_TOLERANCE: u8 = 6;

/// How far the coverage of a hairline's most covered pixel may be from the
/// reference's, as a fraction of full coverage.
///
/// A chevron is a diagonal about a pixel wide, so no pixel of it is covered
/// whole, and what its most covered pixel shows is the ink's colour blended
/// with the fill by however much of the pixel the rasterizer says is inked.
/// Rasterizers disagree about that by a few percent. Where the reference's
/// white chevron on black peaks at 218, a coverage of 0.855, GPUI's Linux
/// renderer peaks at 231 (0.906): it puts an icon's coverage through the
/// contrast and gamma correction it gives text (`fs_mono_sprite`, gpui-pre-wgpu
/// 0.3.16 `src/shaders.wgsl:1402`, calling `apply_contrast_and_gamma_correction`
/// at `:65`). Metal on macOS peaks lower than the reference instead: 211 where
/// the reference has 224 (0.827 against 0.878). Both are 0.05 away, in
/// opposite directions.
///
/// The correction moves a half-covered pixel furthest. The widest gap in any
/// case is the Dropdown's 20px chevron drawn one pixel to one, whose diagonal
/// lies evenly across pairs of pixels: 184 in the reference, 0.72, and 208 on
/// Linux, 0.82, which is 0.094 apart.
///
/// The allowance is a share of the distance from the fill to the ink in each
/// channel, so it is a wider band where the two are far apart and none at all
/// in a channel they share: a chevron of the wrong hue fails however faint,
/// and one in a neighbouring colour of the theme is several times this away.
pub const HAIRLINE_COVERAGE: f32 = 0.10;

/// One thing compared for one case.
#[derive(Clone, Debug)]
pub struct Check {
    /// What was compared, in the manifest's property names where it has one.
    pub property: String,
    pub expected: String,
    pub actual: String,
    pub pass: bool,
    /// Whether the expectation came from the reference PNG rather than the
    /// manifest.
    pub png: bool,
    /// For a check that passed inside a tolerance: how far off it was.
    pub note: Option<String>,
}

/// Everything found for one case in one theme.
#[derive(Clone, Debug)]
pub struct CaseResult {
    pub case: String,
    pub checks: Vec<Check>,
    /// The PNG-dependent checks that could not run because the reference PNG
    /// is not there, by property.
    pub skipped: Vec<String>,
    /// Where the mismatch image was written, when there is one.
    pub image: Option<String>,
}

impl CaseResult {
    pub fn mismatches(&self) -> impl Iterator<Item = &Check> {
        self.checks.iter().filter(|check| !check.pass)
    }

    pub fn is_match(&self) -> bool {
        self.mismatches().next().is_none()
    }
}

/// Collects one case's checks.
pub struct Recorder {
    result: CaseResult,
}

impl Recorder {
    pub fn new(case: &str) -> Self {
        Self {
            result: CaseResult {
                case: case.to_string(),
                checks: Vec::new(),
                skipped: Vec::new(),
                image: None,
            },
        }
    }

    pub fn finish(self) -> CaseResult {
        self.result
    }

    /// The name of the case being checked.
    pub fn case(&self) -> &str {
        &self.result.case
    }

    pub fn has_mismatch(&self) -> bool {
        !self.result.is_match()
    }

    pub fn set_image(&mut self, path: String) {
        self.result.image = Some(path);
    }

    fn push(&mut self, property: &str, expected: String, actual: String, pass: bool) {
        self.result.checks.push(Check {
            property: property.to_string(),
            expected,
            actual,
            pass,
            png: false,
            note: None,
        });
    }

    /// A check that could not be made at all, recorded as a mismatch.
    pub fn fail(&mut self, property: &str, expected: &str, actual: impl Into<String>) {
        self.push(property, expected.to_string(), actual.into(), false);
    }

    /// Two descriptions that must be the same.
    pub fn text(&mut self, property: &str, expected: impl Into<String>, actual: impl Into<String>) {
        let (expected, actual) = (expected.into(), actual.into());
        let pass = expected == actual;
        self.push(property, expected, actual, pass);
    }

    /// A length that must be exactly the reference's.
    pub fn px(&mut self, property: &str, expected: f32, actual: f32) {
        let pass = (expected - actual).abs() < LENGTH_EPSILON;
        self.push(property, px(expected), px(actual), pass);
    }

    /// The width of a box its text decides: the reference's, or up to
    /// [`TEXT_WIDTH_CEILING`] more. The excess is kept as a note.
    pub fn px_text(&mut self, property: &str, expected: f32, actual: f32) {
        let difference = actual - expected;
        let pass = difference > -LENGTH_EPSILON && difference < TEXT_WIDTH_CEILING;
        self.push(property, px(expected), px(actual), pass);
        if pass && difference >= LENGTH_EPSILON {
            self.note(format!(
                "{difference:+.2}px: GPUI lays a text out at its width rounded up to a whole pixel"
            ));
        }
    }

    /// Where a part is along one axis, as exactly as `placing` allows. A
    /// difference inside a tolerance is kept as a note.
    pub fn px_placed(&mut self, property: &str, expected: f32, actual: f32, placing: Placing) {
        match placing {
            Placing::Exact => self.px(property, expected, actual),
            Placing::Centred => self.px_within(property, expected, actual, CENTRING_TOLERANCE),
            Placing::ByText => {
                let difference = actual - expected;
                let pass = difference.abs() < TEXT_SHIFT;
                self.push(property, px(expected), px(actual), pass);
                if pass && difference.abs() >= LENGTH_EPSILON {
                    self.note(format!(
                        "{difference:+.2}px: its place depends on a text, which GPUI lays out \
                         at its width rounded up to a whole pixel"
                    ));
                }
            }
        }
    }

    /// A length that may be within `tolerance` of the reference's. A
    /// difference inside the tolerance is kept as a note.
    pub fn px_within(&mut self, property: &str, expected: f32, actual: f32, tolerance: f32) {
        let difference = actual - expected;
        let pass = difference.abs() <= tolerance + LENGTH_EPSILON;
        self.push(property, px(expected), px(actual), pass);
        if pass && difference.abs() >= LENGTH_EPSILON {
            self.note(format!(
                "{difference:+}px, inside the ±{tolerance}px allowed"
            ));
        }
    }

    /// A colour that must be the reference's, within `tolerance` levels per
    /// channel. `None` is a point outside the capture.
    pub fn color(
        &mut self,
        property: &str,
        expected: Rgba<u8>,
        actual: Option<Rgba<u8>>,
        tolerance: u8,
    ) {
        let pass = actual.is_some_and(|actual| distance(expected, actual) <= tolerance);
        self.push(
            property,
            rgb(expected),
            actual.map_or_else(|| "nothing".to_string(), rgb),
            pass,
        );
        if let (true, Some(actual)) = (pass, actual) {
            let off = distance(expected, actual);
            if off > 0 {
                self.note(format!("{off} levels off, inside the ±{tolerance} allowed"));
            }
        }
    }

    /// Two ink boxes, from the capture and the reference PNG, whose edges must
    /// be within [`INK_TOLERANCE`] of each other.
    pub fn ink(&mut self, property: &str, expected: Option<PixelRect>, actual: Option<PixelRect>) {
        let edges = |ink: PixelRect| [ink.x, ink.y, ink.right(), ink.bottom()];
        let worst = match (expected, actual) {
            (Some(expected), Some(actual)) => edges(expected)
                .into_iter()
                .zip(edges(actual))
                .map(|(expected, actual)| (expected - actual).abs())
                .max(),
            (None, None) => Some(0),
            _ => None,
        };
        let pass = worst.is_some_and(|worst| worst <= INK_TOLERANCE);
        let describe = |ink: Option<PixelRect>| match ink {
            Some(ink) => format!(
                "x {}..{}, y {}..{}",
                ink.x,
                ink.right(),
                ink.y,
                ink.bottom()
            ),
            None => "no ink".to_string(),
        };
        self.push(property, describe(expected), describe(actual), pass);
        if let Some(check) = self.result.checks.last_mut() {
            check.png = true;
        }
        if let (true, Some(worst)) = (pass, worst)
            && worst > 0
        {
            self.note(format!(
                "an edge {worst}px off, inside the ±{INK_TOLERANCE}px allowed"
            ));
        }
    }

    /// The share of a glyph's box its ink covers, in the capture and in the
    /// reference PNG, which must be within [`INK_WEIGHT_TOLERANCE`].
    pub fn ink_weight(&mut self, property: &str, expected: Option<f32>, actual: Option<f32>) {
        let off = match (expected, actual) {
            (Some(expected), Some(actual)) => Some((expected - actual).abs()),
            _ => None,
        };
        let pass = off.is_some_and(|off| off <= INK_WEIGHT_TOLERANCE);
        let describe = |weight: Option<f32>| match weight {
            Some(weight) => format!("{:.0}% of the box", weight * 100.),
            None => "nothing to read".to_string(),
        };
        self.push(property, describe(expected), describe(actual), pass);
        if let Some(check) = self.result.checks.last_mut() {
            check.png = true;
        }
    }

    /// A colour read from the reference PNG that the capture must have too.
    pub fn png_color(
        &mut self,
        property: &str,
        expected: Option<Rgba<u8>>,
        actual: Option<Rgba<u8>>,
        tolerance: u8,
    ) {
        match expected {
            Some(expected) => self.color(property, expected, actual, tolerance),
            None => self.push(
                property,
                "nothing".to_string(),
                actual.map_or_else(|| "nothing".to_string(), rgb),
                actual.is_none(),
            ),
        }
        if let Some(check) = self.result.checks.last_mut() {
            check.png = true;
        }
    }

    /// The most covered pixel of a hairline, read from the reference PNG and
    /// from the capture, which must be the same blend of `ink` over `ground`
    /// to within [`HAIRLINE_COVERAGE`] of coverage, and [`BLEND_TOLERANCE`] of
    /// rounding on top.
    pub fn png_hairline(
        &mut self,
        property: &str,
        ink: Rgba<u8>,
        ground: Rgba<u8>,
        expected: Option<Rgba<u8>>,
        actual: Option<Rgba<u8>>,
    ) {
        let allowed = |channel: usize| {
            let span = f32::from(ink[channel].abs_diff(ground[channel]));
            (span * HAIRLINE_COVERAGE).ceil() as u8 + BLEND_TOLERANCE
        };
        let describe = |colour: Option<Rgba<u8>>| colour.map_or_else(|| "nothing".to_string(), rgb);
        let pass = match (expected, actual) {
            (Some(expected), Some(actual)) => (0..3)
                .all(|channel| expected[channel].abs_diff(actual[channel]) <= allowed(channel)),
            (None, None) => true,
            _ => false,
        };
        self.push(property, describe(expected), describe(actual), pass);
        if let Some(check) = self.result.checks.last_mut() {
            check.png = true;
        }
        if let (true, Some(expected), Some(actual)) = (pass, expected, actual) {
            let off = distance(expected, actual);
            if off > 0 {
                let widest = (0..3).map(allowed).max().unwrap_or(0);
                self.note(format!(
                    "{off} levels off, a hairline's coverage: inside the ±{widest} allowed"
                ));
            }
        }
    }

    /// A PNG-dependent check that did not run: the reference PNG is absent.
    pub fn png_skipped(&mut self, property: &str) {
        self.result.skipped.push(property.to_string());
    }

    fn note(&mut self, note: String) {
        if let Some(check) = self.result.checks.last_mut() {
            check.note = Some(note);
        }
    }
}

fn px(value: f32) -> String {
    format!("{value}px")
}

/// A colour the way the manifest writes one.
pub fn rgb(color: Rgba<u8>) -> String {
    format!("rgb({}, {}, {})", color[0], color[1], color[2])
}

/// The largest difference between two colours in any channel.
pub fn distance(a: Rgba<u8>, b: Rgba<u8>) -> u8 {
    (0..3).map(|c| a[c].abs_diff(b[c])).max().unwrap_or(0)
}

/// A CSS colour with straight alpha, painted over an opaque one.
pub fn over(color: Rgba<u8>, backdrop: Rgba<u8>) -> Rgba<u8> {
    let alpha = color[3] as f32 / 255.;
    let blend =
        |source: u8, under: u8| (source as f32 * alpha + under as f32 * (1. - alpha)).round() as u8;
    Rgba([
        blend(color[0], backdrop[0]),
        blend(color[1], backdrop[1]),
        blend(color[2], backdrop[2]),
        255,
    ])
}

/// How exactly a painted colour must match one the manifest gives as `css`.
pub fn tolerance_for(css: Rgba<u8>) -> u8 {
    if css[3] == 0 || css[3] == 255 {
        0
    } else {
        BLEND_TOLERANCE
    }
}

/// The reference's record of one case: its box and its computed styles, with
/// its manifest's defaults merged in.
///
/// The case is found by name in whichever file records it —
/// `reference/manifest.json` or `reference/manifests/<component>.json` — so a
/// component's checks never name a file.
pub struct Expected {
    theme: FluentAppearance,
    case: reference::Case,
    pub size: (f32, f32),
    pub style: Style,
    /// The `::before` pseudo-element, where the case recorded one.
    pub before: Option<Style>,
    /// The `::after` pseudo-element, where the case recorded one.
    pub after: Option<Style>,
}

impl Expected {
    pub fn load(theme: FluentAppearance, case: &str) -> Option<Self> {
        let case = reference::case(theme, case)?;
        Some(Self {
            theme,
            case,
            size: case.size(),
            style: case.style(),
            before: case.before(),
            after: case.after(),
        })
    }

    pub fn theme(&self) -> FluentAppearance {
        self.theme
    }

    /// The case's name.
    pub fn name(&self) -> &'static str {
        self.case.name()
    }

    /// The case's whole record, for what the fields here leave out: the
    /// canvas its PNG keeps around it ([`reference::Case::pad`]), and through
    /// [`reference::Case::manifest`] the recorded motion and frozen time.
    pub fn case(&self) -> reference::Case {
        self.case
    }

    /// A named part's size and style.
    pub fn part(&self, part: &str) -> Option<((f32, f32), Style)> {
        let part = self.case.part(part)?;
        Some((part.size, part.style))
    }

    /// Everything the manifest records of a named part: its size, where it
    /// is in the case's box, whether it is a pseudo-element or outside the
    /// box, and its style.
    pub fn part_record(&self, part: &str) -> Option<reference::Part> {
        self.case.part(part)
    }
}

/// A length a style gives a property. Zero when it is absent or not a length,
/// which is what `normal` and `auto` come to for the properties read here.
pub fn length(style: &Style, property: &str) -> f32 {
    style
        .get(property)
        .and_then(|value| reference::parse_px(value))
        .unwrap_or(0.)
}

/// A colour a style gives a property, with straight alpha. Transparent when
/// the property is absent.
pub fn css_color(style: &Style, property: &str) -> Rgba<u8> {
    reference::color(style, property).unwrap_or(Rgba([0, 0, 0, 0]))
}

/// The box being checked: a capture, addressed from that box's corner, with
/// the parts the frame observed inside it.
pub struct Subject<'a> {
    /// The capture's pixels, with `(0, 0)` at the box's top-left corner.
    pub view: View<'a>,
    pub width: f32,
    pub height: f32,
    /// The opaque colour around the box.
    pub ground: Rgba<u8>,
    /// The observed elements inside the box, by their own id, relative to
    /// the box's corner.
    parts: Vec<(ElementId, Rect)>,
}

impl<'a> Subject<'a> {
    /// The whole specimen of a capture.
    pub fn whole(capture: &'a Capture) -> Self {
        Self {
            view: capture.view(),
            width: capture.width,
            height: capture.height,
            ground: capture.canvas,
            parts: capture
                .elements
                .iter()
                .filter_map(|observed| Some((observed.path.last()?.clone(), observed.rect)))
                .collect(),
        }
    }

    /// The observed element `id` inside this subject as a subject of its
    /// own, on `ground`, with everything else observed as its parts: a
    /// control on a surface, where the specimen is the surface.
    ///
    /// The capture is at 1x, as every capture the suite checks is, so a
    /// logical pixel of the element's place is a pixel of the view.
    pub fn within(&self, id: &'static str, ground: Rgba<u8>) -> Option<Self> {
        let rect = self.part(id)?;
        let scope = ElementId::from(id);
        Some(Self {
            view: self
                .view
                .shifted(rect.x.round() as i64, rect.y.round() as i64),
            width: rect.width,
            height: rect.height,
            ground,
            parts: self
                .parts
                .iter()
                .filter(|(part, _)| *part != scope)
                .map(|(part, inner)| {
                    (
                        part.clone(),
                        Rect::new(
                            inner.x - rect.x,
                            inner.y - rect.y,
                            inner.width,
                            inner.height,
                        ),
                    )
                })
                .collect(),
        })
    }

    /// The observed element `id` of a capture, and what is inside it, on
    /// `ground`.
    pub fn element(capture: &'a Capture, id: &'static str, ground: Rgba<u8>) -> Option<Self> {
        let scope = ElementId::from(id);
        let rect = capture.element(scope.clone())?;
        let origin = (
            (capture.origin.0 + rect.x) * capture.scale,
            (capture.origin.1 + rect.y) * capture.scale,
        );
        Some(Self {
            view: View::new(
                &capture.image,
                origin.0.round() as i64,
                origin.1.round() as i64,
            ),
            width: rect.width,
            height: rect.height,
            ground,
            parts: capture
                .elements
                .iter()
                .filter_map(|observed| {
                    let (last, ancestors) = observed.path.split_last()?;
                    ancestors.contains(&scope).then(|| {
                        (
                            last.clone(),
                            Rect::new(
                                observed.rect.x - rect.x,
                                observed.rect.y - rect.y,
                                observed.rect.width,
                                observed.rect.height,
                            ),
                        )
                    })
                })
                .collect(),
        })
    }

    /// The box of the one part whose id is `id`.
    pub fn part(&self, id: &'static str) -> Option<Rect> {
        let id = ElementId::from(id);
        let mut found = self.parts.iter().filter(|(part, _)| *part == id);
        let first = found.next()?;
        found.next().is_none().then_some(first.1)
    }

    /// Every element observed as `id`, for a specimen in which several
    /// share it: a field's label and the labels of the radios in it.
    pub fn parts_named(&self, id: &'static str) -> Vec<Rect> {
        let id = ElementId::from(id);
        self.parts
            .iter()
            .filter(|(part, _)| *part == id)
            .map(|(_, rect)| *rect)
            .collect()
    }

    /// The box itself, in whole pixels.
    pub fn rect(&self) -> PixelRect {
        PixelRect::new(0, 0, self.width.round() as i64, self.height.round() as i64)
    }
}

/// How a part's width is decided, which is how exactly it can be compared.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sizing {
    /// By lengths: the width is the reference's exactly.
    Exact,
    /// By the text in it: see [`TEXT_WIDTH_CEILING`].
    Text,
}

/// How a part's place along one axis is decided, which is how exactly it can
/// be compared.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Placing {
    /// By lengths: where the reference has it exactly.
    Exact,
    /// Centred in a box whose size is fixed: see [`CENTRING_TOLERANCE`].
    Centred,
    /// After a text, or as a text that is centred or aligned to the end of
    /// its box: see [`TEXT_SHIFT`].
    ByText,
}

/// How exactly a part's box can be compared with the reference's: say what
/// decides its place and its width, and the tolerance that goes with each is
/// applied and reported. Its height is always exact.
///
/// Start from [`Fit::EXACT`], or from [`Fit::TEXT`] for a part whose width
/// its own text decides, and change an axis with [`Fit::x`] or [`Fit::y`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fit {
    x: Placing,
    y: Placing,
    width: Sizing,
}

impl Fit {
    /// A part laid out by lengths alone.
    pub const EXACT: Fit = Fit {
        x: Placing::Exact,
        y: Placing::Exact,
        width: Sizing::Exact,
    };

    /// A part as wide as the text in it, placed by lengths.
    pub const TEXT: Fit = Fit {
        x: Placing::Exact,
        y: Placing::Exact,
        width: Sizing::Text,
    };

    /// The same, with its place along x decided as `placing` says.
    pub const fn x(mut self, placing: Placing) -> Self {
        self.x = placing;
        self
    }

    /// The same, with its place along y decided as `placing` says.
    pub const fn y(mut self, placing: Placing) -> Self {
        self.y = placing;
        self
    }
}

/// Checks where a part is and how large, against `parts.<name>.box`.
///
/// `id` is the element id the component observes the part under — a constant
/// of its `part` module — and `name` the manifest's name for it, which the
/// findings are reported under: `<name>.x`, `<name>.y`, `<name>.width`,
/// `<name>.height`, each relative to the subject's corner. A pseudo-element
/// the manifest records no position for is checked for its size alone.
/// `fit` says what decides the part's place and width; see [`Fit`].
///
/// Returns the part's observed box and its record, for the checks of what it
/// paints; `None`, with a mismatch recorded, when either is missing.
pub fn check_part_box(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    expected: &Expected,
    name: &str,
    id: &'static str,
    fit: Fit,
) -> Option<(Rect, reference::Part)> {
    let Some(record) = expected.part_record(name) else {
        rec.fail(name, "a part of the case", "not in the manifest");
        return None;
    };
    let Some(found) = subject.part(id) else {
        rec.fail(
            name,
            "a part of the control",
            format!("no one element observed as `{id}`"),
        );
        return None;
    };
    if let Some((x, y)) = record.position {
        rec.px_placed(&format!("{name}.x"), x, found.x, fit.x);
        rec.px_placed(&format!("{name}.y"), y, found.y, fit.y);
    }
    match fit.width {
        Sizing::Exact => rec.px(&format!("{name}.width"), record.size.0, found.width),
        Sizing::Text => rec.px_text(&format!("{name}.width"), record.size.0, found.width),
    }
    rec.px(&format!("{name}.height"), record.size.1, found.height);
    Some((found, record))
}

/// Checks what a part paints as a CSS box: its fill, the colour and width of
/// its strokes, and its corner radii, reported as `<name>.backgroundColor`,
/// `<name>.strokeTop` and so on.
///
/// `rect` is the part's box in the subject, as [`check_part_box`] returns it,
/// and `ground` the opaque colour the part is painted on: the subject's own
/// ground for a part on the canvas, or the fill of the part under it.
/// `sides` are the sides whose strokes are read, [`Side::ALL`] unless
/// something is painted just inside one: see [`check_strokes_on`].
/// Returns the fill found, which is the ground of whatever is inside.
pub fn check_part_paint(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    name: &str,
    style: &Style,
    rect: Rect,
    ground: Rgba<u8>,
    sides: &[Side],
) -> Rgba<u8> {
    let model = BoxModel::from_style(style, pixels(rect), ground);
    let prefix = format!("{name}.");
    let fill = check_fill(
        rec,
        &subject.view,
        &model,
        &format!("{name}.backgroundColor"),
    );
    check_strokes_on(rec, &subject.view, &model, fill, &prefix, sides);
    check_radii(rec, &subject.view, &model, &prefix);
    fill
}

/// Checks the colour of the text in a part, read from the most covered pixel
/// of its ink and reported as `<name>.color`.
pub fn check_part_text_color(
    rec: &mut Recorder,
    subject: &Subject<'_>,
    name: &str,
    style: &Style,
    rect: Rect,
    ground: Rgba<u8>,
) {
    check_ink_color(
        rec,
        &subject.view,
        &format!("{name}.color"),
        pixels(rect),
        ground,
        css_color(style, "color"),
        TEXT_COLOR_TOLERANCE,
    );
}

/// The box of a pseudo-element that is positioned against its host by
/// `left`, `top`, `right` and `bottom`, as Fluent's focus rings are: the
/// host's box moved in by each offset, or out by a negative one.
pub fn pseudo_rect(pseudo: &Style, host: PixelRect) -> PixelRect {
    let offset = |side: &str| length(pseudo, side);
    PixelRect::new(
        host.x + offset("left").round() as i64,
        host.y + offset("top").round() as i64,
        host.width - (offset("left") + offset("right")).round() as i64,
        host.height - (offset("top") + offset("bottom")).round() as i64,
    )
}

/// Whether a pseudo-element draws a border: Fluent's focus ring is the
/// root's `::after` with a solid border, and is recorded with none at rest.
pub fn has_border(pseudo: &Style) -> bool {
    pseudo
        .get("borderTopStyle")
        .is_some_and(|style| style == "solid")
        && length(pseudo, "borderTopWidth") > 0.
}

/// Checks a pseudo-element that is a bordered box laid over or around its
/// host — a focus ring: the strokes along its sides, its corner radii, and
/// that nothing is painted past it. Reported under `prefix`.
///
/// `rect` is the pseudo-element's box in the subject: [`pseudo_rect`] of the
/// host for one positioned by offsets, or the recorded box of a pseudo part.
/// `ground` is what shows through the middle of the ring and around it.
///
/// The manifest records the two left radii of a pseudo-element; they are
/// taken for the right ones too, which is how every Fluent ring is drawn.
pub fn check_ring(
    rec: &mut Recorder,
    view: &View<'_>,
    pseudo: &Style,
    rect: PixelRect,
    ground: Rgba<u8>,
    prefix: &str,
) {
    let mut style = pseudo.clone();
    for (recorded, mirrored) in [("TopLeft", "TopRight"), ("BottomLeft", "BottomRight")] {
        if !style.contains_key(&format!("border{mirrored}Radius"))
            && let Some(radius) = pseudo.get(&format!("border{recorded}Radius")).cloned()
        {
            style.insert(format!("border{mirrored}Radius"), radius);
        }
    }
    let model = BoxModel::from_style(&style, rect, ground);
    check_strokes(rec, view, &model, ground, prefix);
    check_radii(rec, view, &model, prefix);
    check_outside(rec, view, &model, prefix);
}

/// Lays a pseudo-element's bottom border over the bottom of a box's model:
/// the focus underline of a text field, which follows the box's corners.
/// The model's strokes and corners are then checked as usual.
pub fn overlay_underline(model: &mut BoxModel, pseudo: &Style) {
    let stroke = (
        length(pseudo, "borderBottomWidth").round() as i64,
        over(css_color(pseudo, "borderBottomColor"), model.fill),
    );
    model.strokes[2] = normalized(vec![stroke], model.fill);
    model.band = Some(stroke);
}

/// A layout box in whole pixels.
pub fn pixels(rect: Rect) -> PixelRect {
    PixelRect::new(
        rect.x.round() as i64,
        rect.y.round() as i64,
        rect.width.round() as i64,
        rect.height.round() as i64,
    )
}

/// One stroke along an edge: how many pixels deep, and its opaque colour.
pub type Stroke = (i64, Rgba<u8>);

/// What a CSS box paints, in the terms a capture can be read in.
#[derive(Clone, Debug)]
pub struct BoxModel {
    /// The border box, in the subject's coordinates.
    pub rect: PixelRect,
    /// The opaque colour around the box.
    pub ground: Rgba<u8>,
    /// The opaque colour of the padding box.
    pub fill: Rgba<u8>,
    /// How exactly the fill must match: see [`tolerance_for`].
    pub fill_tolerance: u8,
    /// The strokes along each side, in [`Side::ALL`] order, from the box's
    /// edge inward: its border, then any inset shadow rings. Adjacent strokes
    /// of one colour are one stroke, and a stroke in the fill's colour is no
    /// stroke.
    pub strokes: [Vec<Stroke>; 4],
    /// The corner radii, in [`Corner::ALL`] order, as the box paints them.
    pub radii: [f32; 4],
    /// A visible outline around the box: its width and colour.
    pub outline: Option<Stroke>,
    /// Whether the box casts a shadow that shows on its ground.
    pub shadow: bool,
    /// The shadows it casts on its ground, the first painted last, as
    /// [`check_radii`] needs them: what is around a corner under a shadow is
    /// the shadow.
    pub shadows: Vec<CastShadow>,
    /// A band over the bottom of the box: a text field's focus underline.
    pub band: Option<Stroke>,
}

impl BoxModel {
    /// The model of a box with the computed `style`, at `rect` on `ground`.
    pub fn from_style(style: &Style, rect: PixelRect, ground: Rgba<u8>) -> Self {
        let background = css_color(style, "backgroundColor");
        let fill = over(background, ground);
        let shadows = style
            .get("boxShadow")
            .and_then(|value| reference::parse_box_shadows(value))
            .unwrap_or_default();
        // The first inset shadow listed paints over the ones after it, so
        // from the edge inward each ring shows only past the one before.
        let mut rings: Vec<Stroke> = Vec::new();
        let mut reached = 0.;
        for shadow in shadows.iter().filter(|shadow| shadow.inset) {
            if shadow.spread > reached {
                rings.push((
                    (shadow.spread - reached).round() as i64,
                    over(shadow.color, fill),
                ));
                reached = shadow.spread;
            }
        }

        let strokes = Side::ALL.map(|side| {
            let width = length(style, &format!("border{}Width", side.css())).round() as i64;
            let color = css_color(style, &format!("border{}Color", side.css()));
            let mut strokes = vec![(width, over(color, fill))];
            strokes.extend(rings.iter().copied());
            normalized(strokes, fill)
        });

        let limit = (rect.width.min(rect.height) as f32 / 2.).floor();
        let radii = Corner::ALL
            .map(|corner| length(style, &format!("border{}Radius", corner.css())).min(limit));

        let outline_color = css_color(style, "outlineColor");
        let outline_width = length(style, "outlineWidth").round() as i64;
        let outline = (style
            .get("outlineStyle")
            .is_some_and(|value| value != "none")
            && outline_color[3] > 0
            && outline_width > 0)
            .then(|| (outline_width, over(outline_color, ground)));

        let shows = |shadow: &BoxShadow| {
            !shadow.inset
                && over(
                    Rgba([shadow.color[0], shadow.color[1], shadow.color[2], 255]),
                    ground,
                ) != ground
                && shadow.color[3] > 0
        };
        let shadow = shadows.iter().any(shows);
        let cast = shadows
            .iter()
            .filter(|shadow| shows(shadow))
            .map(|shadow| CastShadow {
                offset: (shadow.x, shadow.y),
                // CSS states a blur as twice its standard deviation.
                sigma: shadow.blur / 2.,
                spread: shadow.spread,
                color: shadow.color,
            })
            .collect();

        Self {
            rect,
            ground,
            fill,
            fill_tolerance: tolerance_for(background),
            strokes,
            radii,
            outline,
            shadow,
            shadows: cast,
            band: None,
        }
    }

    fn side(&self, side: Side) -> &[Stroke] {
        let index = Side::ALL
            .iter()
            .position(|candidate| *candidate == side)
            .unwrap_or(0);
        &self.strokes[index]
    }

    fn side_length(&self, side: Side) -> i64 {
        match side {
            Side::Top | Side::Bottom => self.rect.width,
            Side::Left | Side::Right => self.rect.height,
        }
    }

    /// Whether `side` has no straight run: its corners' arcs meet.
    fn is_arc(&self, side: Side) -> bool {
        let [top_left, top_right, bottom_right, bottom_left] = self.radii;
        let (first, second) = match side {
            Side::Top => (top_left, top_right),
            Side::Right => (top_right, bottom_right),
            Side::Bottom => (bottom_left, bottom_right),
            Side::Left => (top_left, bottom_left),
        };
        first + second >= self.side_length(side) as f32 - 0.5
    }
}

/// Strokes with adjacent equal colours merged, empty ones dropped, and any
/// run at the inner end that is the fill's own colour dropped.
pub fn normalized(strokes: Vec<Stroke>, fill: Rgba<u8>) -> Vec<Stroke> {
    let mut merged: Vec<Stroke> = Vec::new();
    for (width, color) in strokes {
        if width <= 0 {
            continue;
        }
        match merged.last_mut() {
            Some((last_width, last_color)) if *last_color == color => *last_width += width,
            _ => merged.push((width, color)),
        }
    }
    while merged.last().is_some_and(|(_, color)| *color == fill) {
        merged.pop();
    }
    merged
}

fn describe(strokes: &[Stroke]) -> String {
    if strokes.is_empty() {
        return "none".to_string();
    }
    let mut text = String::new();
    for (index, (width, color)) in strokes.iter().enumerate() {
        if index > 0 {
            text.push_str(", then ");
        }
        let _ = write!(text, "{width}px {}", rgb(*color));
    }
    text
}

/// The pixels of a run as strokes: equal neighbours merged.
fn runs(pixels: &[Option<Rgba<u8>>]) -> Vec<Stroke> {
    let mut found: Vec<Stroke> = Vec::new();
    for pixel in pixels.iter().flatten() {
        match found.last_mut() {
            Some((width, color)) if color == pixel => *width += 1,
            _ => found.push((1, *pixel)),
        }
    }
    found
}

/// Reads the box's fill and checks it; returns the colour found, which the
/// other checks read the box against.
///
/// The fill is read on the line through the middle of the top side, one
/// pixel past where the strokes end: above every label, glyph and field.
pub fn check_fill(
    rec: &mut Recorder,
    view: &View<'_>,
    model: &BoxModel,
    property: &str,
) -> Rgba<u8> {
    let depth: i64 = model
        .side(Side::Top)
        .iter()
        .map(|(width, _)| width)
        .sum::<i64>()
        + 1;
    let found = edge_run(
        view,
        model.rect,
        Side::Top,
        model.rect.width / 2,
        depth,
        depth + 1,
    )[0];
    rec.color(property, model.fill, found, model.fill_tolerance);
    found.unwrap_or(model.fill)
}

/// Checks the strokes along each side of the box: their colours and widths.
///
/// Each side is read along the line through its middle, from the edge inward
/// to two pixels past where the strokes should end, and must be the expected
/// strokes followed by the fill. `fill` is the fill actually found, so a wrong
/// fill is reported once, as the fill.
pub fn check_strokes(
    rec: &mut Recorder,
    view: &View<'_>,
    model: &BoxModel,
    fill: Rgba<u8>,
    prefix: &str,
) {
    check_strokes_on(rec, view, model, fill, prefix, &Side::ALL);
}

/// [`check_strokes`] for some of the sides: the ones where nothing else is
/// painted within two pixels of the strokes' inner edge. A switch's thumb
/// sits a pixel inside one end of its track, and that end cannot be read.
pub fn check_strokes_on(
    rec: &mut Recorder,
    view: &View<'_>,
    model: &BoxModel,
    fill: Rgba<u8>,
    prefix: &str,
    sides: &[Side],
) {
    for side in sides.iter().copied() {
        check_strokes_at(
            rec,
            view,
            model,
            fill,
            prefix,
            side,
            model.side_length(side) / 2,
        );
    }
}

/// [`check_strokes`] for one side, read along the line `along` pixels from
/// the side's start (its left end, or its top) rather than through its
/// middle: for a side whose middle has something else painted within two
/// pixels of the strokes' inner edge, and somewhere else on its straight
/// run that has not.
pub fn check_strokes_at(
    rec: &mut Recorder,
    view: &View<'_>,
    model: &BoxModel,
    fill: Rgba<u8>,
    prefix: &str,
    side: Side,
    along: i64,
) {
    let expected = model.side(side);
    let total: i64 = expected.iter().map(|(width, _)| width).sum();
    let pixels = edge_run(view, model.rect, side, along, 0, total + 2);
    let tolerance = if model.is_arc(side) { ARC_TOLERANCE } else { 0 };
    let wanted = expected
        .iter()
        .flat_map(|(width, color)| std::iter::repeat_n(*color, *width as usize))
        .chain(std::iter::repeat_n(fill, 2));
    let pass = pixels
        .iter()
        .zip(wanted)
        .all(|(found, wanted)| found.is_some_and(|found| distance(found, wanted) <= tolerance));
    let actual = if pass {
        describe(expected)
    } else {
        describe(&normalized(runs(&pixels), fill))
    };
    rec.text(
        &format!("{prefix}stroke{}", side.css()),
        describe(expected),
        actual,
    );
}

/// Checks the four corner radii, each fitted from the corner's pixels.
///
/// A corner nothing can be read from — a transparent box with a transparent
/// border — is not checked. A box that casts a shadow is fitted with that
/// shadow around it, as CSS defines it, and not on a flat ground: beside a
/// corner the shadow is further from the ground than many a filled box is.
pub fn check_radii(rec: &mut Recorder, view: &View<'_>, model: &BoxModel, prefix: &str) {
    check_radii_on(rec, view, model, prefix, &Corner::ALL);
}

/// Checks the radii of `corners` only, as [`check_radii`] checks all four:
/// for a box with something else painted over the others.
pub fn check_radii_on(
    rec: &mut Recorder,
    view: &View<'_>,
    model: &BoxModel,
    prefix: &str,
    corners: &[Corner],
) {
    for (index, corner) in Corner::ALL.into_iter().enumerate() {
        if !corners.contains(&corner) {
            continue;
        }
        let expected = model.radii[index];
        let vertical = match corner {
            Corner::TopLeft | Corner::BottomLeft => Side::Left,
            Corner::TopRight | Corner::BottomRight => Side::Right,
        };
        let horizontal = if corner.is_bottom() {
            Side::Bottom
        } else {
            Side::Top
        };

        let mut layers = Vec::new();
        if let Some((width, color)) = model.outline {
            layers.push(Layer {
                inset: -(width as f32),
                color,
            });
        }
        let mut inset = 0.;
        for (width, color) in model.side(vertical) {
            layers.push(Layer {
                inset,
                color: *color,
            });
            inset += *width as f32;
        }
        layers.push(Layer {
            inset,
            color: model.fill,
        });

        // The side's own stroke where the horizontal one is another colour:
        // CSS joins the two along the corner's diagonal.
        let side_color = model.side(vertical).first().map(|stroke| stroke.1);
        let horizontal_color = model.side(horizontal).first().map(|stroke| stroke.1);
        let horizontal_stroke = match (side_color, horizontal_color) {
            (Some(side), Some(horizontal)) if side != horizontal => Some(horizontal),
            _ => None,
        };
        let band = model
            .band
            .filter(|_| corner.is_bottom())
            .map(|(width, color)| (width as f32, color));

        let corner_model = CornerModel {
            ground: model.ground,
            layers,
            horizontal_stroke,
            band,
        };
        // Wide enough to hold the arc and a little of the straight edges
        // either side, and no wider: a large corner's window would otherwise
        // reach the label.
        let window = (expected.ceil() as i64 + if expected > 8. { 1 } else { 2 }).max(4);
        let Some(fit) = fit_corner_radius_over(
            view,
            model.rect,
            corner,
            &corner_model,
            &model.shadows,
            window,
        ) else {
            continue;
        };
        rec.px(
            &format!("{prefix}border{}Radius", corner.css()),
            expected,
            fit.radius,
        );
    }
}

/// Checks what is painted around the box: its outline, or that nothing is.
///
/// Each side is read along the line through its middle, outward from the
/// box's edge. A box with a shadow is checked for the shadow instead, below
/// its bottom edge; a shadow's blur is not something two renderers agree on
/// pixel for pixel, so only its presence is asserted.
pub fn check_outside(rec: &mut Recorder, view: &View<'_>, model: &BoxModel, prefix: &str) {
    check_outside_on(rec, view, model, prefix, &Side::ALL);
}

/// [`check_outside`] for some of the sides: the ones with nothing else
/// painted beside them. Of two boxes joined edge to edge, as a split
/// button's halves are, the side where they meet has the other box beside
/// it.
pub fn check_outside_on(
    rec: &mut Recorder,
    view: &View<'_>,
    model: &BoxModel,
    prefix: &str,
    sides: &[Side],
) {
    let reads: Vec<(Side, i64)> = sides
        .iter()
        .map(|side| (*side, model.side_length(*side) / 2))
        .collect();
    check_outside_at(rec, view, model, prefix, &reads);
}

/// [`check_outside_on`], each side read along the line `along` pixels from
/// its start rather than through its middle: for a side whose middle is on
/// a corner's arc, as a circular split button's narrow menu half's top is.
pub fn check_outside_at(
    rec: &mut Recorder,
    view: &View<'_>,
    model: &BoxModel,
    prefix: &str,
    reads: &[(Side, i64)],
) {
    if model.outline.is_none() && model.shadow {
        let below = edge_run(view, model.rect, Side::Bottom, model.rect.width / 2, -1, 0)[0];
        let describe = |present: bool| if present { "a shadow below" } else { "none" };
        rec.text(
            &format!("{prefix}boxShadow"),
            describe(true),
            describe(below.is_some_and(|below| below != model.ground)),
        );
        return;
    }

    let expected: Vec<Stroke> = model.outline.into_iter().collect();
    let total: i64 = expected.iter().map(|(width, _)| width).sum();
    let mut actual = describe(&expected);
    for (side, along) in reads.iter().copied() {
        // From the pixel just outside the box, outward.
        let mut pixels = edge_run(view, model.rect, side, along, -(total + 2), 0);
        pixels.reverse();
        let tolerance = if model.is_arc(side) { ARC_TOLERANCE } else { 0 };
        let wanted = expected
            .iter()
            .flat_map(|(width, color)| std::iter::repeat_n(*color, *width as usize))
            // With a shadow under the outline the ground past it is tinted.
            .chain(std::iter::repeat_n(
                model.ground,
                if model.shadow { 0 } else { 2 },
            ));
        let pass = pixels
            .iter()
            .zip(wanted)
            .all(|(found, wanted)| found.is_some_and(|found| distance(found, wanted) <= tolerance));
        if !pass {
            actual = format!(
                "{} on the {} side",
                describe(&normalized(runs(&pixels), model.ground)),
                side.css().to_lowercase()
            );
            break;
        }
    }
    rec.text(&format!("{prefix}outline"), describe(&expected), actual);
}

/// The most covered pixel of the ink in `region`, checked against a text or
/// glyph colour from the manifest.
pub fn check_ink_color(
    rec: &mut Recorder,
    view: &View<'_>,
    property: &str,
    region: PixelRect,
    ground: Rgba<u8>,
    expected: Rgba<u8>,
    tolerance: u8,
) {
    let expected = over(expected, ground);
    if expected == ground {
        // Ink in the colour of what it is on cannot be read.
        return;
    }
    rec.color(
        property,
        expected,
        ink_peak(view, region, ground),
        tolerance,
    );
}

/// Where the ink in `region` is, in an image whose ground there is `ground`.
///
/// A pixel is ink when it is more than a third of the way from the ground to
/// the most covered pixel, so the box is the same for a faint text as a
/// strong one, and the same in both renderers.
pub fn ink_in(view: &View<'_>, region: PixelRect, ground: Rgba<u8>) -> Option<PixelRect> {
    let peak = ink_peak(view, region, ground)?;
    let threshold = (distance(peak, ground) / 3).max(4);
    ink_box(view, region, ground, threshold)
}

/// The colour of a hairline glyph — a chevron, a one-pixel diagonal — in
/// `region`, checked against the reference PNG's.
///
/// No pixel of a hairline is covered whole, so neither image reaches the
/// colour the manifest gives the glyph, `ink`, and the two rasterizers differ
/// in how nearly they do: see [`HAIRLINE_COVERAGE`]. Each image's most
/// covered pixel is read against its own fill at `ground_at`, a point in the
/// region's box that is fill in both.
pub fn check_hairline_color(
    rec: &mut Recorder,
    view: &View<'_>,
    reference: Option<&Reference>,
    property: &str,
    region: PixelRect,
    ground_at: (i64, i64),
    ink: Rgba<u8>,
) {
    let Some(reference) = reference else {
        rec.png_skipped(property);
        return;
    };
    let reference = reference.view();
    let Some(ground) = reference.pixel(ground_at.0, ground_at.1) else {
        rec.fail(property, "a fill to read the glyph against", "nothing");
        return;
    };
    let read = |view: &View<'_>| {
        let ground = view.pixel(ground_at.0, ground_at.1)?;
        ink_peak(view, region, ground)
    };
    rec.png_hairline(
        property,
        over(ink, ground),
        ground,
        read(&reference),
        read(view),
    );
}

/// Compares how much of `region` is ink with how much of it is in the
/// reference PNG: the check that tells a filled glyph from a regular one.
///
/// Each pixel counts for as far as it is from the ground towards the most
/// covered pixel, so an anti-aliased edge counts for its covered part in both
/// renderers. `ground_at` is as for [`check_ink_box`].
pub fn check_ink_weight(
    rec: &mut Recorder,
    view: &View<'_>,
    reference: Option<&Reference>,
    property: &str,
    region: PixelRect,
    ground_at: (i64, i64),
) {
    let Some(reference) = reference else {
        rec.png_skipped(property);
        return;
    };
    let read = |view: &View<'_>| {
        let ground = view.pixel(ground_at.0, ground_at.1)?;
        let Some(peak) = ink_peak(view, region, ground) else {
            return Some(0.);
        };
        let full = f32::from(distance(peak, ground).max(1));
        let (mut ink, mut area) = (0., 0.);
        for y in region.y..region.bottom() {
            for x in region.x..region.right() {
                if let Some(pixel) = view.pixel(x, y) {
                    ink += (f32::from(distance(pixel, ground)) / full).min(1.);
                    area += 1.;
                }
            }
        }
        (area > 0.).then(|| ink / area)
    };
    rec.ink_weight(property, read(&reference.view()), read(view));
}

/// Compares where the ink in `region` is with where the reference PNG has it.
///
/// `ground_at` is a point in the box that is fill in both images; each image
/// is read against its own colour there, so a difference in the fill is not
/// also reported as a difference in the ink.
pub fn check_ink_box(
    rec: &mut Recorder,
    view: &View<'_>,
    reference: Option<&Reference>,
    property: &str,
    region: PixelRect,
    ground_at: (i64, i64),
) {
    let Some(reference) = reference else {
        rec.png_skipped(property);
        return;
    };
    let read = |view: &View<'_>| {
        let ground = view.pixel(ground_at.0, ground_at.1)?;
        ink_in(view, region, ground)
    };
    rec.ink(property, read(&reference.view()), read(view));
}
