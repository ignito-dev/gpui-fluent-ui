//! Comparing a capture with an expected image.
//!
//! Two different questions are kept apart here. [`compare`] asks how much of
//! the whole image differs, which for a control with a label is dominated by
//! glyph anti-aliasing: two text rasterizers never agree on edge pixels, so
//! that number is for a human to read alongside the side-by-side image, not
//! for a gate. `compare_probes` (in `fluent-snapshot`, where a capture is)
//! asks whether named points that carry no text — a border, a fill — are the
//! same colour, which is exact and is what a test can assert.

use std::fmt;
use std::path::Path;

use anyhow::Result;
use image::{Rgba, RgbaImage};

/// How two images differ.
///
/// Pixels are compared where the images overlap, aligned at their top-left
/// corners. A pixel one image has and the other lacks counts as differing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Diff {
    /// The actual image's size, in device pixels.
    pub actual_size: (u32, u32),
    /// The expected image's size, in device pixels.
    pub expected_size: (u32, u32),
    /// The per-channel difference a pixel may have and still count as equal.
    pub tolerance: u8,
    /// How many pixels were considered: the union of both images' areas, or
    /// the part of it a narrower comparison selected.
    pub pixels: u64,
    /// How many of those differ by more than the tolerance in some channel,
    /// including every pixel outside the overlap.
    pub differing: u64,
    /// The largest difference in any channel of any overlapping pixel.
    pub max_channel_error: u8,
    /// The mean difference per channel over the overlapping pixels.
    pub mean_channel_error: f64,
}

impl Diff {
    /// Whether both images have the same dimensions.
    pub fn same_size(&self) -> bool {
        self.actual_size == self.expected_size
    }

    /// The fraction of pixels that differ, from 0 to 1.
    pub fn fraction(&self) -> f64 {
        if self.pixels == 0 {
            0.
        } else {
            self.differing as f64 / self.pixels as f64
        }
    }

    /// Whether the images are the same size and no pixel differs by more than
    /// the tolerance.
    pub fn is_match(&self) -> bool {
        self.same_size() && self.differing == 0
    }
}

impl fmt::Display for Diff {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}x{} vs {}x{}{}: {} of {} px differ by more than {} ({:.2}%), max channel error {}, mean {:.3}",
            self.actual_size.0,
            self.actual_size.1,
            self.expected_size.0,
            self.expected_size.1,
            if self.same_size() {
                ""
            } else {
                " (sizes differ)"
            },
            self.differing,
            self.pixels,
            self.tolerance,
            self.fraction() * 100.,
            self.max_channel_error,
            self.mean_channel_error,
        )
    }
}

/// Compares two images exactly: any difference in any channel counts.
pub fn compare(actual: &RgbaImage, expected: &RgbaImage) -> Diff {
    compare_with_tolerance(actual, expected, 0)
}

/// Compares two images, treating a pixel as equal when every channel is
/// within `tolerance` of the expected one.
pub fn compare_with_tolerance(actual: &RgbaImage, expected: &RgbaImage, tolerance: u8) -> Diff {
    compare_where(actual, expected, tolerance, |_, _| true)
}

/// Compares only the frame of two images: the pixels within `band` device
/// pixels of the nearest edge of the larger image.
///
/// For a control whose label sits inside padding wider than the band, this is
/// its geometry without its text: the stroke, the corners, and whatever it
/// paints outside itself. It is a coarse cut — everything in the middle is
/// left out, text or not — so use `compare_probes` for the fill.
pub fn compare_band(actual: &RgbaImage, expected: &RgbaImage, band: u32, tolerance: u8) -> Diff {
    let width = actual.width().max(expected.width());
    let height = actual.height().max(expected.height());
    compare_where(actual, expected, tolerance, |x, y| {
        x < band || y < band || x + band >= width || y + band >= height
    })
}

/// Compares the pixels `included` selects, by position.
fn compare_where(
    actual: &RgbaImage,
    expected: &RgbaImage,
    tolerance: u8,
    included: impl Fn(u32, u32) -> bool,
) -> Diff {
    let has = |image: &RgbaImage, x: u32, y: u32| x < image.width() && y < image.height();
    let mut pixels = 0u64;
    let mut overlapping = 0u64;
    let mut differing = 0u64;
    let mut max_channel_error = 0u8;
    let mut total_error = 0u64;
    for y in 0..actual.height().max(expected.height()) {
        for x in 0..actual.width().max(expected.width()) {
            let (in_actual, in_expected) = (has(actual, x, y), has(expected, x, y));
            if !(in_actual || in_expected) || !included(x, y) {
                continue;
            }
            pixels += 1;
            if !(in_actual && in_expected) {
                differing += 1;
                continue;
            }
            overlapping += 1;
            let error = channel_errors(*actual.get_pixel(x, y), *expected.get_pixel(x, y));
            let worst = error.into_iter().max().unwrap_or(0);
            max_channel_error = max_channel_error.max(worst);
            total_error += error.iter().map(|channel| *channel as u64).sum::<u64>();
            if worst > tolerance {
                differing += 1;
            }
        }
    }
    Diff {
        actual_size: actual.dimensions(),
        expected_size: expected.dimensions(),
        tolerance,
        pixels,
        differing,
        max_channel_error,
        mean_channel_error: if overlapping == 0 {
            0.
        } else {
            total_error as f64 / (overlapping * 4) as f64
        },
    }
}

fn channel_errors(a: Rgba<u8>, b: Rgba<u8>) -> [u8; 4] {
    [0, 1, 2, 3].map(|channel| a[channel].abs_diff(b[channel]))
}

/// Writes a PNG a person can judge a difference from: the actual image, the
/// expected image, and a map of where they differ, side by side on a neutral
/// ground and magnified `zoom` times without smoothing.
///
/// In the map a matching pixel is white, a differing one runs from pale to
/// saturated red with the size of its worst channel error, and a pixel only
/// one image has is blue.
pub fn write_side_by_side(
    actual: &RgbaImage,
    expected: &RgbaImage,
    zoom: u32,
    path: impl AsRef<Path>,
) -> Result<()> {
    const GAP: u32 = 8;
    const GROUND: Rgba<u8> = Rgba([128, 128, 128, 255]);

    let zoom = zoom.max(1);
    let width = actual.width().max(expected.width());
    let height = actual.height().max(expected.height());

    let mut map = RgbaImage::from_pixel(width, height, Rgba([40, 80, 220, 255]));
    for y in 0..actual.height().min(expected.height()) {
        for x in 0..actual.width().min(expected.width()) {
            let worst = channel_errors(*actual.get_pixel(x, y), *expected.get_pixel(x, y))
                .into_iter()
                .max()
                .unwrap_or(0);
            let pixel = if worst == 0 {
                Rgba([255, 255, 255, 255])
            } else {
                // Even a one-step error is visibly tinted; a full-range one is pure red.
                let fade = 200 - (worst as u32 * 200 / 255) as u8;
                Rgba([255, fade, fade, 255])
            };
            map.put_pixel(x, y, pixel);
        }
    }

    let mut sheet = RgbaImage::from_pixel(width * 3 + GAP * 4, height + GAP * 2, GROUND);
    for (index, panel) in [actual, expected, &map].into_iter().enumerate() {
        let left = GAP + index as u32 * (width + GAP);
        image::imageops::replace(&mut sheet, panel, left as i64, GAP as i64);
    }
    let sheet = image::imageops::resize(
        &sheet,
        sheet.width() * zoom,
        sheet.height() * zoom,
        image::imageops::FilterType::Nearest,
    );
    crate::write_png(&sheet, path.as_ref())
}

/// The bounding box of everything in a region of `image` that is not the
/// `ground` colour, as `(left, top, right, bottom)` in device pixels with the
/// right and bottom edges exclusive, or `None` if the region is all ground.
///
/// Pointed at a control's fill, inside its stroke, this is the box its label's
/// ink occupies — which is how to say where two renderers put the same text
/// without comparing a single anti-aliased pixel. `region` is `(left, top,
/// width, height)`; a pixel counts as ink when some channel is more than
/// `tolerance` from the ground.
pub fn ink_bounds(
    image: &RgbaImage,
    region: (u32, u32, u32, u32),
    ground: Rgba<u8>,
    tolerance: u8,
) -> Option<(u32, u32, u32, u32)> {
    let (left, top, width, height) = region;
    let mut bounds: Option<(u32, u32, u32, u32)> = None;
    for y in top..(top + height).min(image.height()) {
        for x in left..(left + width).min(image.width()) {
            let error = channel_errors(*image.get_pixel(x, y), ground);
            if error.into_iter().max().unwrap_or(0) <= tolerance {
                continue;
            }
            bounds = Some(match bounds {
                None => (x, y, x + 1, y + 1),
                Some((l, t, r, b)) => (l.min(x), t.min(y), r.max(x + 1), b.max(y + 1)),
            });
        }
    }
    bounds
}

/// A named point to sample, in logical pixels from the specimen's top-left
/// corner.
///
/// A probe is where a test says "this pixel is structure, not text": the
/// middle of a border edge, a patch of fill inside the padding. Coordinates
/// name a position, so `0.5` is the centre of the first pixel at 1x.
#[derive(Clone, Debug, PartialEq)]
pub struct Probe {
    pub name: String,
    pub x: f32,
    pub y: f32,
}

impl Probe {
    pub fn new(name: impl Into<String>, x: f32, y: f32) -> Self {
        Self {
            name: name.into(),
            x,
            y,
        }
    }

    /// The middle of each edge of a `width` x `height` box, half of
    /// `border` in from the edge: the four border colours, clear of the
    /// rounded corners.
    pub fn border_edges(width: f32, height: f32, border: f32) -> Vec<Self> {
        let inset = border / 2.;
        vec![
            Self::new("border-top", width / 2., inset),
            Self::new("border-right", width - inset, height / 2.),
            Self::new("border-bottom", width / 2., height - inset),
            Self::new("border-left", inset, height / 2.),
        ]
    }

    /// Two points of fill at mid-height, `inset` in from the left and right
    /// edges: inside a control's horizontal padding, where no label reaches.
    pub fn fill_sides(width: f32, height: f32, inset: f32) -> Vec<Self> {
        vec![
            Self::new("fill-left", inset, height / 2.),
            Self::new("fill-right", width - inset, height / 2.),
        ]
    }
}

/// What one probe read from each image.
#[derive(Clone, Debug, PartialEq)]
pub struct ProbeResult {
    pub probe: Probe,
    /// `None` when the point is outside the image.
    pub actual: Option<Rgba<u8>>,
    /// `None` when the point is outside the image.
    pub expected: Option<Rgba<u8>>,
}

impl ProbeResult {
    /// The largest channel difference, or `None` if either image lacks the
    /// point.
    pub fn error(&self) -> Option<u8> {
        let (actual, expected) = (self.actual?, self.expected?);
        channel_errors(actual, expected).into_iter().max()
    }

    /// Whether both images have the point and agree within `tolerance`.
    pub fn matches(&self, tolerance: u8) -> bool {
        self.error().is_some_and(|error| error <= tolerance)
    }
}

impl fmt::Display for ProbeResult {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let show = |pixel: Option<Rgba<u8>>| match pixel {
            Some(Rgba([r, g, b, _])) => format!("rgb({r}, {g}, {b})"),
            None => "outside the image".to_string(),
        };
        write!(
            f,
            "{} at ({}, {}): actual {}, expected {}",
            self.probe.name,
            self.probe.x,
            self.probe.y,
            show(self.actual),
            show(self.expected)
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat(width: u32, height: u32, value: u8) -> RgbaImage {
        RgbaImage::from_pixel(width, height, Rgba([value, value, value, 255]))
    }

    #[test]
    fn identical_images_match() {
        let diff = compare(&flat(8, 4, 200), &flat(8, 4, 200));
        assert!(diff.is_match());
        assert_eq!((diff.pixels, diff.differing), (32, 0));
        assert_eq!(diff.max_channel_error, 0);
        assert_eq!(diff.mean_channel_error, 0.);
    }

    #[test]
    fn one_changed_pixel_is_counted_and_measured() {
        let mut actual = flat(8, 4, 200);
        actual.put_pixel(3, 2, Rgba([190, 200, 204, 255]));
        let diff = compare(&actual, &flat(8, 4, 200));
        assert!(!diff.is_match());
        assert_eq!(diff.differing, 1);
        assert_eq!(diff.fraction(), 1. / 32.);
        assert_eq!(diff.max_channel_error, 10);
        // Errors of 10, 0, 4 and 0 over 32 pixels of four channels.
        assert_eq!(diff.mean_channel_error, 14. / 128.);
    }

    #[test]
    fn tolerance_forgives_small_errors_only() {
        let mut actual = flat(8, 4, 200);
        actual.put_pixel(0, 0, Rgba([197, 200, 200, 255]));
        actual.put_pixel(1, 0, Rgba([150, 200, 200, 255]));
        let diff = compare_with_tolerance(&actual, &flat(8, 4, 200), 3);
        assert_eq!(diff.differing, 1);
        assert_eq!(diff.max_channel_error, 50);
    }

    #[test]
    fn pixels_only_one_image_has_differ() {
        let diff = compare(&flat(10, 4, 200), &flat(8, 5, 200));
        assert!(!diff.same_size());
        assert!(!diff.is_match());
        // The union is 10x4 plus one more row of 8; the overlap is 8x4.
        assert_eq!(diff.pixels, 48);
        assert_eq!(diff.differing, 16);
        assert_eq!(diff.max_channel_error, 0);
    }

    #[test]
    fn band_leaves_the_middle_out() {
        let mut actual = flat(10, 10, 200);
        actual.put_pixel(5, 5, Rgba([0, 0, 0, 255]));
        actual.put_pixel(9, 4, Rgba([0, 0, 0, 255]));
        let diff = compare_band(&actual, &flat(10, 10, 200), 2, 0);
        // A 10x10 image less its 6x6 middle.
        assert_eq!(diff.pixels, 64);
        assert_eq!(diff.differing, 1);
    }

    #[test]
    fn ink_is_boxed_inside_its_region() {
        let mut image = flat(20, 10, 255);
        image.put_pixel(0, 0, Rgba([0, 0, 0, 255]));
        image.put_pixel(6, 3, Rgba([0, 0, 0, 255]));
        image.put_pixel(11, 7, Rgba([250, 250, 250, 255]));
        let ground = Rgba([255, 255, 255, 255]);
        // The corner pixel is outside the region; the faint one is ink only
        // at a tolerance below its error.
        assert_eq!(
            ink_bounds(&image, (2, 2, 16, 7), ground, 0),
            Some((6, 3, 12, 8))
        );
        assert_eq!(
            ink_bounds(&image, (2, 2, 16, 7), ground, 8),
            Some((6, 3, 7, 4))
        );
        assert_eq!(ink_bounds(&image, (12, 0, 8, 10), ground, 0), None);
    }

    #[test]
    fn probes_name_the_edges_and_the_padding() {
        let edges = Probe::border_edges(96., 32., 1.);
        assert_eq!(edges[0], Probe::new("border-top", 48., 0.5));
        assert_eq!(edges[1], Probe::new("border-right", 95.5, 16.));
        assert_eq!(edges[2], Probe::new("border-bottom", 48., 31.5));
        assert_eq!(edges[3], Probe::new("border-left", 0.5, 16.));
        let fill = Probe::fill_sides(96., 32., 6.);
        assert_eq!(fill[1], Probe::new("fill-right", 90., 16.));
    }
}
