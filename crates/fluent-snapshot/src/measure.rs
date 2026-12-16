//! Reading geometry back out of pixels.
//!
//! [`compare_probes`](crate::compare_probes) answers "is this point that
//! colour". The functions here answer the questions a comparison against
//! measured CSS needs next: how thick is this stroke, what radius is this
//! corner, what colour is this text, where is its ink. Each one reads the
//! rendered image, so it says what was drawn rather than what a component
//! asked for, and none of them needs to know how the component built it.
//!
//! Everything works on a [`View`]: an image and the position of a specimen's
//! top-left corner in it, addressed in whole device pixels from that corner.
//! A [`Capture`](crate::Capture) and a
//! [`Reference`](crate::reference::Reference) both give one, so the same
//! measurement can be taken from the GPUI render and from the browser's.

use image::{Rgba, RgbaImage};

/// An image, addressed in device pixels from a specimen's top-left corner.
///
/// Pixel `(0, 0)` is the specimen's first pixel; negative coordinates reach
/// into whatever the image has around it.
#[derive(Clone, Copy, Debug)]
pub struct View<'a> {
    image: &'a RgbaImage,
    left: i64,
    top: i64,
}

impl<'a> View<'a> {
    /// A view of `image` whose specimen starts at device pixel `(left, top)`.
    pub fn new(image: &'a RgbaImage, left: i64, top: i64) -> Self {
        Self { image, left, top }
    }

    /// The same image addressed from `(x, y)` of this view: a view of
    /// something inside the specimen, from its own corner.
    pub fn shifted(&self, x: i64, y: i64) -> Self {
        Self {
            image: self.image,
            left: self.left + x,
            top: self.top + y,
        }
    }

    /// The pixel at `(x, y)` from the specimen's corner, or `None` outside
    /// the image.
    pub fn pixel(&self, x: i64, y: i64) -> Option<Rgba<u8>> {
        let (column, row) = (self.left + x, self.top + y);
        if column < 0 || row < 0 {
            return None;
        }
        self.image
            .get_pixel_checked(column as u32, row as u32)
            .copied()
    }

    /// The part of the image that can be addressed, as a rectangle in this
    /// view's coordinates.
    pub fn extent(&self) -> PixelRect {
        PixelRect {
            x: -self.left,
            y: -self.top,
            width: self.image.width() as i64,
            height: self.image.height() as i64,
        }
    }
}

/// A rectangle of whole device pixels, in a [`View`]'s coordinates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PixelRect {
    pub x: i64,
    pub y: i64,
    pub width: i64,
    pub height: i64,
}

impl PixelRect {
    pub fn new(x: i64, y: i64, width: i64, height: i64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// One past the last column.
    pub fn right(&self) -> i64 {
        self.x + self.width
    }

    /// One past the last row.
    pub fn bottom(&self) -> i64 {
        self.y + self.height
    }

    /// The rectangle moved in by `amount` on every side.
    pub fn inset(&self, amount: i64) -> Self {
        Self {
            x: self.x + amount,
            y: self.y + amount,
            width: (self.width - 2 * amount).max(0),
            height: (self.height - 2 * amount).max(0),
        }
    }
}

/// A side of a box.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Side {
    Top,
    Right,
    Bottom,
    Left,
}

impl Side {
    pub const ALL: [Side; 4] = [Side::Top, Side::Right, Side::Bottom, Side::Left];

    /// The side's name as CSS spells it in a property: `Top`, `Right`, ….
    pub fn css(self) -> &'static str {
        match self {
            Self::Top => "Top",
            Self::Right => "Right",
            Self::Bottom => "Bottom",
            Self::Left => "Left",
        }
    }
}

/// A corner of a box.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Corner {
    TopLeft,
    TopRight,
    BottomRight,
    BottomLeft,
}

impl Corner {
    pub const ALL: [Corner; 4] = [
        Corner::TopLeft,
        Corner::TopRight,
        Corner::BottomRight,
        Corner::BottomLeft,
    ];

    /// The corner's name as CSS spells it in a property: `TopLeft`, ….
    pub fn css(self) -> &'static str {
        match self {
            Self::TopLeft => "TopLeft",
            Self::TopRight => "TopRight",
            Self::BottomRight => "BottomRight",
            Self::BottomLeft => "BottomLeft",
        }
    }

    /// Whether the corner is on the box's bottom edge.
    pub fn is_bottom(self) -> bool {
        matches!(self, Self::BottomLeft | Self::BottomRight)
    }
}

/// The pixels along a line through one side of `rect`, perpendicular to it.
///
/// `along` is how far down the side the line is, in pixels from the side's
/// start (its left end for a horizontal side, its top for a vertical one).
/// The result runs from depth `from` to depth `to`, exclusive, where depth 0
/// is the box's outermost pixel on that side, depth 1 the one inside it, and
/// depth -1 the first pixel outside the box.
///
/// This is how a stroke is read: its colour is the pixel at depth 0, and its
/// width is how many pixels in the same colour follow.
pub fn edge_run(
    view: &View<'_>,
    rect: PixelRect,
    side: Side,
    along: i64,
    from: i64,
    to: i64,
) -> Vec<Option<Rgba<u8>>> {
    (from..to)
        .map(|depth| {
            let (x, y) = match side {
                Side::Top => (rect.x + along, rect.y + depth),
                Side::Bottom => (rect.x + along, rect.bottom() - 1 - depth),
                Side::Left => (rect.x + depth, rect.y + along),
                Side::Right => (rect.right() - 1 - depth, rect.y + along),
            };
            view.pixel(x, y)
        })
        .collect()
}

fn channel_distance(a: Rgba<u8>, b: Rgba<u8>) -> u8 {
    (0..3).map(|c| a[c].abs_diff(b[c])).max().unwrap_or(0)
}

/// The bounding box of everything in `region` that is not the `ground`
/// colour, or `None` if the region is all ground.
///
/// A pixel is ink when some colour channel is more than `tolerance` from the
/// ground. Pointed at the area a label is laid out in, this is where the
/// label's glyphs are — which is how to compare where two renderers put the
/// same text without comparing an anti-aliased pixel.
pub fn ink_box(
    view: &View<'_>,
    region: PixelRect,
    ground: Rgba<u8>,
    tolerance: u8,
) -> Option<PixelRect> {
    let mut bounds: Option<(i64, i64, i64, i64)> = None;
    for y in region.y..region.bottom() {
        for x in region.x..region.right() {
            let Some(pixel) = view.pixel(x, y) else {
                continue;
            };
            if channel_distance(pixel, ground) <= tolerance {
                continue;
            }
            bounds = Some(match bounds {
                None => (x, y, x + 1, y + 1),
                Some((l, t, r, b)) => (l.min(x), t.min(y), r.max(x + 1), b.max(y + 1)),
            });
        }
    }
    bounds.map(|(l, t, r, b)| PixelRect::new(l, t, r - l, b - t))
}

/// The pixel in `region` that is furthest from the `ground` colour, or `None`
/// if nothing there differs from it.
///
/// For anti-aliased ink this is its most covered pixel: where a glyph's stem
/// or a filled shape covers a whole pixel, it is the ink's own colour exactly,
/// and where the strokes are thinner than a pixel it falls short of it by the
/// uncovered fraction.
pub fn ink_peak(view: &View<'_>, region: PixelRect, ground: Rgba<u8>) -> Option<Rgba<u8>> {
    let mut peak: Option<(u32, Rgba<u8>)> = None;
    for y in region.y..region.bottom() {
        for x in region.x..region.right() {
            let Some(pixel) = view.pixel(x, y) else {
                continue;
            };
            let distance: u32 = (0..3)
                .map(|c| {
                    let d = pixel[c].abs_diff(ground[c]) as u32;
                    d * d
                })
                .sum();
            if distance > 0 && peak.is_none_or(|(best, _)| distance > best) {
                peak = Some((distance, pixel));
            }
        }
    }
    peak.map(|(_, pixel)| pixel)
}

/// One filled, rounded shape of a [`CornerModel`]: the box moved in by
/// `inset` on every side, painted in `color`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layer {
    /// How far inside the box's edge this shape's edge is.
    pub inset: f32,
    /// The opaque colour the shape paints.
    pub color: Rgba<u8>,
}

/// What a box's corner is expected to be made of, for [`fit_corner_radius`].
///
/// A CSS box paints concentric shapes: the border box in the border colour,
/// the padding box in the fill, and an inset shadow's ring between them. Each
/// is the box moved in by some distance, with its corner radius reduced by the
/// same distance. The model lists them from the outside in.
#[derive(Clone, Debug, PartialEq)]
pub struct CornerModel {
    /// The colour around the box.
    pub ground: Rgba<u8>,
    /// The shapes, outermost first. The first has inset 0.
    pub layers: Vec<Layer>,
    /// For a box whose horizontal edge has its own stroke colour: that
    /// colour. CSS joins two differently coloured borders along the corner's
    /// diagonal, so the part of the outermost layer nearer the horizontal
    /// edge takes this colour and the rest keeps the layer's.
    pub horizontal_stroke: Option<Rgba<u8>>,
    /// A band along the horizontal edge, as its height and colour, that
    /// paints over everything inside the box: a text field's focus underline.
    pub band: Option<(f32, Rgba<u8>)>,
}

impl CornerModel {
    /// The colour the model paints at a point `u` pixels in from the box's
    /// vertical edge and `v` pixels in from its horizontal edge, for a corner
    /// of the given radius.
    #[cfg(test)]
    fn color_at(&self, radius: f32, u: f32, v: f32) -> Rgba<u8> {
        self.paint_at(radius, u, v).unwrap_or(self.ground)
    }

    /// What the box itself paints at that point, or `None` where the point is
    /// outside the box and whatever is around it shows.
    fn paint_at(&self, radius: f32, u: f32, v: f32) -> Option<Rgba<u8>> {
        let inside = |inset: f32| {
            if u < inset || v < inset {
                return false;
            }
            let r = (radius - inset).max(0.);
            let (du, dv) = (inset + r - u, inset + r - v);
            // Outside the quarter circle only in the square that holds it.
            !(du > 0. && dv > 0. && du * du + dv * dv > r * r)
        };
        let mut color = None;
        for (index, layer) in self.layers.iter().enumerate() {
            if !inside(layer.inset) {
                break;
            }
            color = Some(match (index, self.horizontal_stroke) {
                (0, Some(horizontal)) if v < u => horizontal,
                _ => layer.color,
            });
        }
        match (color, self.band) {
            (None, _) => None,
            (Some(_), Some((height, band))) if v < height => Some(band),
            (Some(color), _) => Some(color),
        }
    }
}

/// One outer shadow a box casts, for [`fit_corner_radius_over`].
///
/// A CSS `box-shadow` layer is the box's own shape, grown by the spread,
/// moved by the offset and blurred with a Gaussian whose standard deviation
/// is half the blur the CSS states.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CastShadow {
    /// How far the shadow is moved right and down, in pixels.
    pub offset: (f32, f32),
    /// The standard deviation of the blur, in pixels: half a CSS blur.
    pub sigma: f32,
    /// How far the shadow's shape reaches past the box on every side.
    pub spread: f32,
    /// The shadow's colour, with its opacity.
    pub color: Rgba<u8>,
}

/// How many steps a side of the square that holds a corner's arc is cut into
/// to add up the part of a shadow the rounding takes away.
const NOTCH_STEPS: usize = 16;

impl CastShadow {
    /// How much of this shadow lies over a point in corner coordinates, from
    /// 0 to 1, for a `size` box whose corners have the given radius.
    ///
    /// A blurred rectangle is two error functions multiplied. The box's
    /// rounding takes away, at the corner being fitted, the part of its
    /// square outside the quarter circle; that part's blur is added up on a
    /// grid and subtracted. The other three corners are left square: they
    /// are further from the window than any blur Fluent uses reaches with
    /// enough weight to show.
    fn coverage(&self, corner: Corner, size: (f32, f32), radius: f32, u: f32, v: f32) -> f64 {
        let (right, down) = self.offset;
        let u = match corner {
            Corner::TopLeft | Corner::BottomLeft => u - right,
            Corner::TopRight | Corner::BottomRight => u + right,
        } + self.spread;
        let v = match corner {
            Corner::TopLeft | Corner::TopRight => v - down,
            Corner::BottomLeft | Corner::BottomRight => v + down,
        } + self.spread;
        let (u, v) = (f64::from(u), f64::from(v));
        let width = f64::from(size.0 + 2. * self.spread);
        let height = f64::from(size.1 + 2. * self.spread);
        // CSS grows a rounded corner with the spread and leaves a square one
        // square.
        let radius = if radius > 0. {
            f64::from((radius + self.spread).max(0.))
        } else {
            0.
        };
        let outside_arc =
            |du: f64, dv: f64| du > 0. && dv > 0. && du * du + dv * dv > radius * radius;

        let sigma = f64::from(self.sigma);
        if sigma <= 0. {
            let within = (0. ..width).contains(&u) && (0. ..height).contains(&v);
            return if within && !outside_arc(radius - u, radius - v) {
                1.
            } else {
                0.
            };
        }

        let below = |x: f64| 0.5 * (1. + erf(x / (sigma * std::f64::consts::SQRT_2)));
        let rectangle = (below(u) - below(u - width)) * (below(v) - below(v - height));
        if radius <= 0. {
            return rectangle;
        }
        let density = |x: f64| {
            (-x * x / (2. * sigma * sigma)).exp() / (sigma * (2. * std::f64::consts::PI).sqrt())
        };
        let step = radius / NOTCH_STEPS as f64;
        let at = |index: usize| (index as f64 + 0.5) * step;
        let across: [f64; NOTCH_STEPS] = std::array::from_fn(|i| density(u - at(i)));
        let along: [f64; NOTCH_STEPS] = std::array::from_fn(|j| density(v - at(j)));
        let mut notch = 0.;
        for (i, across) in across.iter().enumerate() {
            for (j, along) in along.iter().enumerate() {
                if outside_arc(radius - at(i), radius - at(j)) {
                    notch += across * along;
                }
            }
        }
        (rectangle - notch * step * step).clamp(0., 1.)
    }
}

/// The error function, to about 1.5e-7 (Abramowitz and Stegun 7.1.26).
fn erf(x: f64) -> f64 {
    let t = 1. / (1. + 0.327_591_1 * x.abs());
    let polynomial = t
        * (0.254_829_592
            + t * (-0.284_496_736
                + t * (1.421_413_741 + t * (-1.453_152_027 + t * 1.061_405_429))));
    let value = 1. - polynomial * (-x * x).exp();
    if x < 0. { -value } else { value }
}

/// The colour around a box at a point in corner coordinates: `ground` with
/// the box's shadows over it. The first shadow listed is painted last.
fn shadowed_ground(
    ground: Rgba<u8>,
    shadows: &[CastShadow],
    corner: Corner,
    size: (f32, f32),
    radius: f32,
    u: f32,
    v: f32,
) -> [f64; 3] {
    let mut color = [0, 1, 2].map(|channel| f64::from(ground[channel]));
    for shadow in shadows.iter().rev() {
        let alpha = f64::from(shadow.color[3]) / 255. * shadow.coverage(corner, size, radius, u, v);
        for (channel, value) in color.iter_mut().enumerate() {
            *value += (f64::from(shadow.color[channel]) - *value) * alpha;
        }
    }
    color
}

/// The result of [`fit_corner_radius`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RadiusFit {
    /// The radius whose model is nearest the image, in pixels.
    pub radius: f32,
    /// The mean squared channel error of that model against the image.
    pub error: f64,
    /// The same error for the next nearest radius. The further this is above
    /// `error`, the more the image says about the radius.
    pub runner_up: f64,
}

/// Measures the radius of one corner of `rect` from its pixels.
///
/// For each whole radius from 0 to half the box's shorter side, the model's
/// corner is rasterized with supersampling and compared with the image; the
/// radius that fits best is the measurement. Only the pixels within
/// `window` of the corner are compared, so choose it to hold the corner
/// being looked for and nothing else — a label, a glyph.
///
/// Returns `None` when the image has nothing to say: the window leaves the
/// image, or every radius fits equally (a box painted entirely in the colour
/// around it).
///
/// Fitting a model rather than testing single pixels is what makes this hold
/// across renderers. Two rasterizers disagree about an anti-aliased corner by
/// a few levels in each pixel; they do not disagree about which radius the
/// corner is nearest.
pub fn fit_corner_radius(
    view: &View<'_>,
    rect: PixelRect,
    corner: Corner,
    model: &CornerModel,
    window: i64,
) -> Option<RadiusFit> {
    fit_corner_radius_over(view, rect, corner, model, &[], window)
}

/// [`fit_corner_radius`] for a box that casts `shadows` on the ground around
/// it.
///
/// Under a shadow the colour around a box is not one colour: just outside a
/// corner it goes from the shadow at its strongest to the bare ground within
/// a pixel or two, and a filled box that is close to its ground in colour is
/// closer to it than its own shadow is. A model with a flat ground then fits
/// the shadow and not the corner. This one paints, around each candidate
/// corner, the shadow a box with that corner casts.
pub fn fit_corner_radius_over(
    view: &View<'_>,
    rect: PixelRect,
    corner: Corner,
    model: &CornerModel,
    shadows: &[CastShadow],
    window: i64,
) -> Option<RadiusFit> {
    // Samples per pixel, per axis.
    const SAMPLES: i64 = 4;

    // The image's pixels in corner coordinates: `u` across from the vertical
    // edge, `v` from the horizontal one.
    let mut observed = Vec::with_capacity((window * window) as usize);
    for v in 0..window {
        for u in 0..window {
            let x = match corner {
                Corner::TopLeft | Corner::BottomLeft => rect.x + u,
                Corner::TopRight | Corner::BottomRight => rect.right() - 1 - u,
            };
            let y = match corner {
                Corner::TopLeft | Corner::TopRight => rect.y + v,
                Corner::BottomLeft | Corner::BottomRight => rect.bottom() - 1 - v,
            };
            observed.push(view.pixel(x, y)?);
        }
    }

    let largest = rect.width.min(rect.height) / 2;
    let size = (rect.width as f32, rect.height as f32);
    let mut fits: Vec<(f64, f32)> = (0..=largest.max(0))
        .map(|radius| {
            let radius = radius as f32;
            let mut total = 0f64;
            for v in 0..window {
                for u in 0..window {
                    let mut sum = [0f64; 3];
                    for sv in 0..SAMPLES {
                        for su in 0..SAMPLES {
                            let point = |pixel: i64, sample: i64| {
                                pixel as f32 + (sample as f32 + 0.5) / SAMPLES as f32
                            };
                            let (u, v) = (point(u, su), point(v, sv));
                            let color = match model.paint_at(radius, u, v) {
                                Some(color) => [0, 1, 2].map(|channel| f64::from(color[channel])),
                                None if shadows.is_empty() => {
                                    [0, 1, 2].map(|channel| f64::from(model.ground[channel]))
                                }
                                None => shadowed_ground(
                                    model.ground,
                                    shadows,
                                    corner,
                                    size,
                                    radius,
                                    u,
                                    v,
                                ),
                            };
                            for (channel, sum) in sum.iter_mut().enumerate() {
                                *sum += color[channel];
                            }
                        }
                    }
                    let seen = observed[(v * window + u) as usize];
                    for (channel, sum) in sum.iter().enumerate() {
                        let expected = sum / (SAMPLES * SAMPLES) as f64;
                        let error = expected - seen[channel] as f64;
                        total += error * error;
                    }
                }
            }
            (total / (window * window * 3) as f64, radius)
        })
        .collect();
    fits.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (error, radius) = *fits.first()?;
    let runner_up = fits.get(1).map_or(f64::INFINITY, |fit| fit.0);
    // Nothing to tell the candidates apart by.
    if fits.len() > 1 && (runner_up - error).abs() < 1e-9 {
        return None;
    }
    Some(RadiusFit {
        radius,
        error,
        runner_up,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const WHITE: Rgba<u8> = Rgba([255, 255, 255, 255]);
    const GREY: Rgba<u8> = Rgba([209, 209, 209, 255]);
    const BLACK: Rgba<u8> = Rgba([0, 0, 0, 255]);
    const BLUE: Rgba<u8> = Rgba([15, 108, 189, 255]);

    /// A box with a 1px stroke drawn the way a renderer would: exact coverage
    /// per pixel from a fine supersample, which is not the fit's own grid.
    fn rounded_box(
        size: (u32, u32),
        radius: f32,
        stroke: Rgba<u8>,
        fill: Rgba<u8>,
        ground: Rgba<u8>,
    ) -> RgbaImage {
        const FINE: u32 = 9;
        let (width, height) = size;
        let inside = |x: f32, y: f32, inset: f32| {
            let r = (radius - inset).max(0.);
            let (w, h) = (width as f32, height as f32);
            if x < inset || y < inset || x > w - inset || y > h - inset {
                return false;
            }
            let dx = (inset + r - x).max(x - (w - inset - r)).max(0.);
            let dy = (inset + r - y).max(y - (h - inset - r)).max(0.);
            dx * dx + dy * dy <= r * r
        };
        RgbaImage::from_fn(width + 4, height + 4, |px, py| {
            let mut sum = [0u32; 3];
            for sy in 0..FINE {
                for sx in 0..FINE {
                    let x = px as f32 - 2. + (sx as f32 + 0.5) / FINE as f32;
                    let y = py as f32 - 2. + (sy as f32 + 0.5) / FINE as f32;
                    let color = if inside(x, y, 1.) {
                        fill
                    } else if inside(x, y, 0.) {
                        stroke
                    } else {
                        ground
                    };
                    for (channel, sum) in sum.iter_mut().enumerate() {
                        *sum += color[channel] as u32;
                    }
                }
            }
            let mean = |sum: u32| (sum as f32 / (FINE * FINE) as f32).round() as u8;
            Rgba([mean(sum[0]), mean(sum[1]), mean(sum[2]), 255])
        })
    }

    fn model(stroke: Rgba<u8>, fill: Rgba<u8>, ground: Rgba<u8>) -> CornerModel {
        CornerModel {
            ground,
            layers: vec![
                Layer {
                    inset: 0.,
                    color: stroke,
                },
                Layer {
                    inset: 1.,
                    color: fill,
                },
            ],
            horizontal_stroke: None,
            band: None,
        }
    }

    #[test]
    fn a_view_addresses_pixels_from_the_specimen_corner() {
        let mut image = RgbaImage::from_pixel(6, 6, WHITE);
        image.put_pixel(2, 3, BLACK);
        let view = View::new(&image, 2, 2);
        assert_eq!(view.pixel(0, 1), Some(BLACK));
        assert_eq!(view.pixel(-2, -2), Some(WHITE));
        assert_eq!(view.pixel(-3, 0), None);
        assert_eq!(view.pixel(4, 0), None);
        assert_eq!(view.extent(), PixelRect::new(-2, -2, 6, 6));
    }

    #[test]
    fn every_radius_is_measured_at_every_corner() {
        for radius in [0., 2., 4., 6., 8., 12., 16.] {
            let image = rounded_box((96, 32), radius, GREY, WHITE, WHITE);
            let view = View::new(&image, 2, 2);
            let rect = PixelRect::new(0, 0, 96, 32);
            for corner in Corner::ALL {
                let fit = fit_corner_radius(
                    &view,
                    rect,
                    corner,
                    &model(GREY, WHITE, WHITE),
                    radius as i64 + 2,
                )
                .expect("the corner is readable");
                assert_eq!(fit.radius, radius, "{corner:?} of a {radius}px box");
                assert!(fit.runner_up > fit.error);
            }
        }
    }

    /// The top left corner of a filled textarea with a shadow, as Chromium
    /// paints Fluent's: a #f5f5f5 box with 4px corners on white, under
    /// `0 0 2px rgba(0,0,0,.12), 0 1px 2px rgba(0,0,0,.14)`. Read from
    /// `light/textarea/filled-darker-shadow/medium/value/rest`.
    const SHADOWED_CORNER: [[u8; 4]; 4] = [
        [249, 241, 242, 244],
        [239, 245, 245, 245],
        [240, 245, 245, 245],
        [243, 245, 245, 245],
    ];

    #[test]
    fn a_corner_under_a_shadow_is_fitted_with_the_shadow_around_it() {
        let fill = Rgba([245, 245, 245, 255]);
        let mut image = RgbaImage::from_pixel(32, 32, fill);
        for (y, row) in SHADOWED_CORNER.iter().enumerate() {
            for (x, level) in row.iter().enumerate() {
                image.put_pixel(x as u32, y as u32, Rgba([*level, *level, *level, 255]));
            }
        }
        let view = View::new(&image, 0, 0);
        let rect = PixelRect::new(0, 0, 32, 32);
        let model = CornerModel {
            ground: WHITE,
            layers: vec![Layer {
                inset: 0.,
                color: fill,
            }],
            horizontal_stroke: None,
            band: None,
        };
        let shadows = [
            CastShadow {
                offset: (0., 0.),
                sigma: 1.,
                spread: 0.,
                color: Rgba([0, 0, 0, 31]),
            },
            CastShadow {
                offset: (0., 1.),
                sigma: 1.,
                spread: 0.,
                color: Rgba([0, 0, 0, 36]),
            },
        ];

        let fit = fit_corner_radius_over(&view, rect, Corner::TopLeft, &model, &shadows, 6)
            .expect("the corner is readable");
        assert_eq!(fit.radius, 4.);
        assert!(fit.runner_up > 2. * fit.error);

        // On a flat ground the same pixels are no 4px corner: the edge
        // pixels are darker than the box and its ground both.
        let flat = fit_corner_radius(&view, rect, Corner::TopLeft, &model, 6)
            .expect("the corner is readable");
        assert_ne!(flat.radius, 4.);
    }

    #[test]
    fn a_shadow_covers_what_a_blurred_box_does() {
        let shadow = CastShadow {
            offset: (0., 0.),
            sigma: 2.,
            spread: 0.,
            color: BLACK,
        };
        let size = (200., 100.);
        let at = |radius: f32, u: f32, v: f32| shadow.coverage(Corner::TopLeft, size, radius, u, v);
        // Deep inside, far outside, and half way on a straight edge.
        assert!((at(4., 50., 50.) - 1.).abs() < 1e-3);
        assert!(at(4., -20., 50.) < 1e-3);
        assert!((at(4., 0., 50.) - 0.5).abs() < 1e-3);
        // A square corner's own point is under a quarter of the blur, and a
        // rounded one under less.
        assert!((at(0., 0., 0.) - 0.25).abs() < 1e-3);
        assert!(at(8., 0., 0.) < 0.1);

        // An offset moves the shadow with it, each corner its own way.
        let moved = CastShadow {
            offset: (3., 0.),
            ..shadow
        };
        let left = moved.coverage(Corner::TopLeft, size, 0., 3., 50.);
        let right = moved.coverage(Corner::TopRight, size, 0., -3., 50.);
        assert!((left - 0.5).abs() < 1e-3 && (right - 0.5).abs() < 1e-3);

        // Without a blur the shadow is the grown shape itself.
        let hard = CastShadow {
            sigma: 0.,
            spread: 2.,
            ..shadow
        };
        assert_eq!(hard.coverage(Corner::TopLeft, size, 0., -1.5, 50.), 1.);
        assert_eq!(hard.coverage(Corner::TopLeft, size, 0., -2.5, 50.), 0.);
    }

    #[test]
    fn a_wrong_expectation_still_measures_the_real_radius() {
        // The window is sized for the 4px the caller expects; the box is 2px
        // and 6px.
        for radius in [2., 6.] {
            let image = rounded_box((96, 32), radius, BLACK, BLUE, WHITE);
            let view = View::new(&image, 2, 2);
            let fit = fit_corner_radius(
                &view,
                PixelRect::new(0, 0, 96, 32),
                Corner::TopLeft,
                &model(BLACK, BLUE, WHITE),
                6,
            )
            .expect("the corner is readable");
            assert_eq!(fit.radius, radius);
        }
    }

    #[test]
    fn a_box_in_the_ground_colour_has_no_readable_corner() {
        let image = RgbaImage::from_pixel(40, 40, WHITE);
        let view = View::new(&image, 2, 2);
        assert_eq!(
            fit_corner_radius(
                &view,
                PixelRect::new(0, 0, 36, 36),
                Corner::TopLeft,
                &model(WHITE, WHITE, WHITE),
                6,
            ),
            None
        );
        // A window that leaves the image is not readable either.
        assert_eq!(
            fit_corner_radius(
                &view,
                PixelRect::new(-4, 0, 36, 36),
                Corner::TopLeft,
                &model(GREY, WHITE, WHITE),
                6,
            ),
            None
        );
    }

    #[test]
    fn an_edge_run_reads_a_stroke_from_the_outside_in() {
        let image = rounded_box((20, 12), 0., GREY, BLUE, WHITE);
        let view = View::new(&image, 2, 2);
        let rect = PixelRect::new(0, 0, 20, 12);
        for side in Side::ALL {
            let along = match side {
                Side::Top | Side::Bottom => 10,
                Side::Left | Side::Right => 6,
            };
            assert_eq!(
                edge_run(&view, rect, side, along, -1, 2),
                vec![Some(WHITE), Some(GREY), Some(BLUE)],
                "{side:?}"
            );
        }
    }

    #[test]
    fn ink_is_boxed_and_its_peak_found() {
        let mut image = RgbaImage::from_pixel(20, 10, WHITE);
        image.put_pixel(6, 3, Rgba([120, 120, 120, 255]));
        image.put_pixel(7, 3, BLACK);
        image.put_pixel(11, 7, Rgba([250, 250, 250, 255]));
        let view = View::new(&image, 0, 0);
        let region = PixelRect::new(2, 2, 16, 7);
        assert_eq!(
            ink_box(&view, region, WHITE, 0),
            Some(PixelRect::new(6, 3, 6, 5))
        );
        assert_eq!(
            ink_box(&view, region, WHITE, 8),
            Some(PixelRect::new(6, 3, 2, 1))
        );
        assert_eq!(ink_peak(&view, region, WHITE), Some(BLACK));
        assert_eq!(ink_peak(&view, PixelRect::new(12, 0, 8, 6), WHITE), None);
        assert_eq!(ink_box(&view, PixelRect::new(12, 0, 8, 6), WHITE, 0), None);
    }

    #[test]
    fn a_split_stroke_and_a_band_are_part_of_the_model() {
        let split = CornerModel {
            horizontal_stroke: Some(BLACK),
            ..model(GREY, WHITE, WHITE)
        };
        // Square corner: the outer pixel's lower triangle is the horizontal
        // edge's, its upper triangle the vertical edge's.
        assert_eq!(split.color_at(0., 0.9, 0.1), BLACK);
        assert_eq!(split.color_at(0., 0.1, 0.9), GREY);
        assert_eq!(split.color_at(0., 5., 0.5), BLACK);
        assert_eq!(split.color_at(0., 0.5, 5.), GREY);
        assert_eq!(split.color_at(0., 5., 5.), WHITE);

        let band = CornerModel {
            band: Some((2., BLUE)),
            ..model(GREY, WHITE, WHITE)
        };
        assert_eq!(band.color_at(0., 5., 1.5), BLUE);
        assert_eq!(band.color_at(0., 5., 2.5), WHITE);
        assert_eq!(band.color_at(0., 0.5, 5.), GREY);
        // Outside a rounded corner the band paints nothing.
        assert_eq!(band.color_at(4., 0.2, 0.2), WHITE);
    }
}
