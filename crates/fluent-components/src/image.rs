//! Image: a picture in a frame, sized and cropped as Fluent's `Image` is.
//!
//! GPUI's own `img` element lays a picture out and paints it. This component
//! does both itself instead, for three things `img` cannot be asked for:
//!
//! - Fluent's sizing. An image with a width and no height is as tall as the
//!   picture's proportions make it, whether the width is a length or a share
//!   of its parent's ([`Image::block`]); `img` does that for a length only.
//! - `fit="none"`, which puts the picture's top-left corner at the frame's.
//!   GPUI's `ObjectFit::None` centres it.
//! - A border. The picture is drawn inside it, in what is left of the frame,
//!   with corners that follow the border's inner edge.
//!
//! So the component decodes the picture through GPUI's asset cache, as `img`
//! does, reads its size, and paints it with `Window::paint_image`.
//!
//! One more thing is done for a picture drawn larger than it is. GPUI
//! samples a picture between its pixels, and at the picture's edge the pixel
//! beyond is the empty one next to it in the renderer's atlas (gpui-pre
//! 0.3.16 `src/window.rs:5912-5913`: the sprite is the whole tile), so the
//! outermost pixels of an enlarged picture fade out: at one and a quarter
//! times its size a white picture's last row is `rgb(232, 232, 232)`. A
//! browser repeats the edge. So does this component: a picture it decodes
//! is kept with its outermost pixels repeated once all round
//! (`with_margin`), and painted so that the margin is what lies beyond
//! the edge.

use std::future::Future;
use std::sync::Arc;

use fluent_theme::ActiveFluentTheme as _;
use gpui_kit::base::{StyledExt as _, TestSupportExt as _};
use gpui_kit::{
    AnyElement, App, Asset, Bounds, Corners, DefiniteLength, ElementId, ImageCacheError,
    ImageFormat, ImgResourceLoader, InteractiveElement as _, IntoElement, Length,
    ParentElement as _, Pixels, RenderImage, RenderOnce, Resource, Role, SMOOTH_SVG_SCALE_FACTOR,
    SharedString, Size, StatefulInteractiveElement as _, StyleRefinement, Styled, Window, canvas,
    div, point, prelude::FluentBuilder as _, px, relative, size,
};
use smallvec::smallvec;

/// Where a picture comes from: a path, a URL, an embedded asset's name,
/// bytes held as a GPUI image, or a picture that is already decoded. It is
/// GPUI's own type, and everything that converts into it for `img` does here.
pub use gpui_kit::ImageSource;

/// The element ids of an image's parts, below the image's own id.
///
/// With `test-support` each part is observed under its id, so a UI test or
/// the reference suite can find the box the part was laid out at.
pub mod part {
    /// The box the picture is drawn in: the frame, less its border. It is
    /// there once the picture has loaded.
    pub const PICTURE: &str = "picture";
    /// The box what is shown in place of a picture that failed is laid out
    /// in: the frame, less its border.
    pub const FALLBACK: &str = "fallback";
}

/// How a picture is fitted to a frame that is not its own size.
///
/// The names are Fluent's `fit` values.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ImageFit {
    /// The picture is stretched to the frame, whatever its proportions. An
    /// image given one dimension only keeps them, so this distorts only an
    /// image given both.
    #[default]
    Default,
    /// The picture at its own size, its top-left corner at the frame's.
    /// What does not fit is cut off.
    None,
    /// The picture at its own size, centred. What does not fit is cut off.
    Center,
    /// The picture scaled to the largest size that fits whole, centred. The
    /// frame shows through beside it.
    Contain,
    /// The picture scaled to the smallest size that covers the frame,
    /// centred. What does not fit is cut off.
    Cover,
}

impl ImageFit {
    /// Where a picture `natural` in size is drawn in `frame`: the box of the
    /// whole picture, of which only what is inside `frame` shows.
    pub fn picture_bounds(self, frame: Bounds<Pixels>, natural: Size<Pixels>) -> Bounds<Pixels> {
        let centred = |picture: Size<Pixels>| Bounds {
            origin: point(
                frame.origin.x + (frame.size.width - picture.width) / 2.,
                frame.origin.y + (frame.size.height - picture.height) / 2.,
            ),
            size: picture,
        };
        let scaled = |scale: f32| size(natural.width * scale, natural.height * scale);
        if natural.width <= px(0.) || natural.height <= px(0.) {
            return frame;
        }
        let across = frame.size.width / natural.width;
        let down = frame.size.height / natural.height;
        match self {
            ImageFit::Default => frame,
            ImageFit::None => Bounds {
                origin: frame.origin,
                size: natural,
            },
            ImageFit::Center => centred(natural),
            ImageFit::Contain => centred(scaled(across.min(down))),
            ImageFit::Cover => centred(scaled(across.max(down))),
        }
    }
}

/// The shape of an image's frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ImageShape {
    /// Square corners.
    #[default]
    Square,
    /// Slightly rounded corners.
    Rounded,
    /// Fully rounded: a circle when the frame is square, a pill otherwise.
    Circular,
}

/// A Fluent 2 image.
///
/// With no size it is the picture's own. Give it a width, a height or both
/// with the usual style methods; with one of them the other follows the
/// picture's proportions. With a [fit](Self::with_fit) and no size it fills
/// its parent, which is how a picture is made to fill a card's preview or a
/// carousel's card:
///
/// ```ignore
/// div()
///     .w(px(320.))
///     .h(px(180.))
///     .child(Image::new("cover", "pictures/harbour.jpg").with_fit(ImageFit::Cover))
/// ```
///
/// The picture is decoded off the main thread the first time it is drawn,
/// so an image with no size of its own has none for a frame or two; a
/// picture that is already decoded (an `Arc<RenderImage>`) is drawn at
/// once. A picture that fails to load leaves the frame, with
/// [`fallback`](Self::fallback) in it if there is one.
///
/// A picture drawn larger than it is keeps its outermost pixels whole at
/// the frame's edge, as in a browser. One given already decoded is drawn
/// as GPUI draws it, and its outermost pixels fade there.
///
/// [`accessibility_label`](Self::accessibility_label) says what the picture
/// shows, as Fluent's `alt` does. Without it the image is decoration and is
/// not announced.
///
/// An animated picture shows its first frame.
#[derive(IntoElement)]
#[must_use]
pub struct Image {
    id: ElementId,
    source: ImageSource,
    fit: ImageFit,
    shape: ImageShape,
    bordered: bool,
    shadow: bool,
    block: bool,
    accessibility_label: Option<SharedString>,
    fallback: Option<AnyElement>,
    style: StyleRefinement,
}

impl Image {
    /// An image of `source`, at the picture's own size.
    pub fn new(id: impl Into<ElementId>, source: impl Into<ImageSource>) -> Self {
        Self {
            id: id.into(),
            source: source.into(),
            fit: ImageFit::default(),
            shape: ImageShape::default(),
            bordered: false,
            shadow: false,
            block: false,
            accessibility_label: None,
            fallback: None,
            style: StyleRefinement::default(),
        }
    }

    /// Sets how the picture is fitted to the frame. With any fit but
    /// [`ImageFit::Default`], an image given no width and no height fills
    /// its parent.
    pub fn with_fit(mut self, fit: ImageFit) -> Self {
        self.fit = fit;
        self
    }

    /// Sets the shape of the frame.
    pub fn with_shape(mut self, shape: ImageShape) -> Self {
        self.shape = shape;
        self
    }

    /// Draws a thin border round the picture. The border is part of a size
    /// the image is given and is added to the picture's own.
    // `bordered`, `shadow` and `block` are Fluent's names. The last two are
    // also style methods of GPUI's; on an image they mean Fluent's.
    pub fn bordered(mut self, bordered: bool) -> Self {
        self.bordered = bordered;
        self
    }

    /// Lifts the image off the page with a shadow.
    pub fn shadow(mut self, shadow: bool) -> Self {
        self.shadow = shadow;
        self
    }

    /// Makes the image as wide as its parent. Its height follows the
    /// picture's proportions unless it is given one.
    pub fn block(mut self, block: bool) -> Self {
        self.block = block;
        self
    }

    /// Says what the picture shows, for assistive technology: the image is
    /// then announced as an image with this name. Leave it out for a picture
    /// that is decoration.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// What to show in the frame if the picture fails to load.
    pub fn fallback(mut self, fallback: impl IntoElement) -> Self {
        self.fallback = Some(fallback.into_any_element());
        self
    }

    /// How the picture is fitted to the frame.
    pub fn fit(&self) -> ImageFit {
        self.fit
    }

    /// The shape of the frame.
    pub fn shape(&self) -> ImageShape {
        self.shape
    }

    /// Whether the image has a border.
    pub fn is_bordered(&self) -> bool {
        self.bordered
    }

    /// Whether the image casts a shadow.
    pub fn has_shadow(&self) -> bool {
        self.shadow
    }

    /// Whether the image is as wide as its parent.
    pub fn is_block(&self) -> bool {
        self.block
    }

    /// The name assistive technology reads: what the picture shows.
    pub fn accessible_name(&self) -> Option<&SharedString> {
        self.accessibility_label.as_ref()
    }
}

impl Styled for Image {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// How many pixels of margin [`with_margin`] puts round a picture.
const MARGIN: i32 = 1;

/// A copy of a decoded picture with its outermost pixels repeated
/// [`MARGIN`] deep all round: see the module's account. Only the first frame
/// is kept, which is the one an image shows.
///
/// A picture with no pixels is returned as it is; it is then not drawn.
fn with_margin(data: Arc<RenderImage>) -> Arc<RenderImage> {
    let pixels = data.size(0);
    let (width, height) = (
        pixels.width.0.max(0) as usize,
        pixels.height.0.max(0) as usize,
    );
    let Some(bytes) = data.as_bytes(0).filter(|_| width > 0 && height > 0) else {
        return data;
    };
    let margin = MARGIN as usize;
    let mut framed = Vec::with_capacity((width + 2 * margin) * (height + 2 * margin) * 4);
    let mut row = |y: usize| {
        let line = &bytes[y * width * 4..(y + 1) * width * 4];
        for _ in 0..margin {
            framed.extend_from_slice(&line[..4]);
        }
        framed.extend_from_slice(line);
        for _ in 0..margin {
            framed.extend_from_slice(&line[(width - 1) * 4..]);
        }
    };
    for _ in 0..margin {
        row(0);
    }
    for y in 0..height {
        row(y);
    }
    for _ in 0..margin {
        row(height - 1);
    }
    match image::RgbaImage::from_raw(
        (width + 2 * margin) as u32,
        (height + 2 * margin) as u32,
        framed,
    ) {
        Some(buffer) => Arc::new(RenderImage::new(smallvec![image::Frame::new(buffer)])),
        None => data,
    }
}

/// Decodes a GPUI image held as bytes, and gives it its margin. It keeps
/// the error if the bytes cannot be decoded: `gpui::Image::use_render_image`
/// answers a failure and a picture still loading the same way, and a
/// fallback is shown for the first only.
enum FromBytes {}

impl Asset for FromBytes {
    type Source = Arc<gpui_kit::Image>;
    type Output = Result<Arc<RenderImage>, ImageCacheError>;

    fn load(
        source: Self::Source,
        cx: &mut App,
    ) -> impl Future<Output = Self::Output> + Send + 'static {
        let renderer = cx.svg_renderer();
        async move {
            source
                .to_image_data(renderer)
                .map(with_margin)
                .map_err(Into::into)
        }
    }
}

/// Loads and decodes a picture from a path, a URL or an embedded asset, as
/// `img` does, and gives it its margin.
enum FromResource {}

impl Asset for FromResource {
    type Source = Resource;
    type Output = Result<Arc<RenderImage>, ImageCacheError>;

    fn load(
        source: Self::Source,
        cx: &mut App,
    ) -> impl Future<Output = Self::Output> + Send + 'static {
        let picture = ImgResourceLoader::load(source, cx);
        async move { picture.await.map(with_margin) }
    }
}

/// What there is to draw.
enum Picture {
    /// Not decoded yet. The view is drawn again when it is.
    Loading,
    /// It cannot be loaded or decoded.
    Failed,
    /// Decoded.
    Ready {
        data: Arc<RenderImage>,
        /// The picture's own size in logical pixels.
        natural: Size<Pixels>,
        /// Its size in its own pixels, without the margin.
        pixels: Size<f32>,
        /// How many pixels of margin `data` has round the picture.
        margin: f32,
    },
}

/// Loads `source` through GPUI's asset cache, which draws the view again
/// when a picture that was still loading is ready.
fn load(source: &ImageSource, window: &mut Window, cx: &mut App) -> Picture {
    // GPUI rasterizes an SVG at twice its size, so that it stays sharp when
    // enlarged (`SMOOTH_SVG_SCALE_FACTOR`), and does not publish the scale
    // of a decoded picture. It is known from the source: bytes say their
    // format, and a file its extension.
    //
    // A picture the caller decoded is drawn as it was given, with no
    // margin: making one would hold a second copy of a picture whose life
    // is the caller's.
    let (loaded, vector, margin) = match source {
        ImageSource::Render(data) => (Some(Ok(data.clone())), false, 0),
        ImageSource::Image(image) => (
            window.use_asset::<FromBytes>(image, cx),
            image.format() == ImageFormat::Svg,
            MARGIN,
        ),
        ImageSource::Resource(resource) => (
            window.use_asset::<FromResource>(resource, cx),
            names_svg(resource),
            MARGIN,
        ),
        ImageSource::Custom(load) => (load(window, cx), false, 0),
    };
    match loaded {
        None => Picture::Loading,
        Some(Err(_)) => Picture::Failed,
        Some(Ok(data)) => {
            let whole = data.size(0);
            let pixels = size(
                (whole.width.0 - 2 * margin) as f32,
                (whole.height.0 - 2 * margin) as f32,
            );
            let scale = if vector { SMOOTH_SVG_SCALE_FACTOR } else { 1. };
            if data.frame_count() == 0 || pixels.width <= 0. || pixels.height <= 0. {
                Picture::Failed
            } else {
                Picture::Ready {
                    data,
                    natural: size(px(pixels.width / scale), px(pixels.height / scale)),
                    pixels,
                    margin: margin as f32,
                }
            }
        }
    }
}

/// Whether a resource's name ends in `.svg`.
fn names_svg(resource: &Resource) -> bool {
    let ends = |name: &str| {
        let name = name.split(['?', '#']).next().unwrap_or(name);
        name.len() >= 4 && name[name.len() - 4..].eq_ignore_ascii_case(".svg")
    };
    match resource {
        Resource::Uri(uri) => ends(uri.as_ref()),
        Resource::Path(path) => path
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("svg")),
        Resource::Embedded(name) => ends(name.as_ref()),
    }
}

/// A length the caller gave, or `None` for one left to the image.
fn given(length: Option<Length>) -> Option<DefiniteLength> {
    match length {
        Some(Length::Definite(length)) => Some(length),
        Some(Length::Auto) | None => None,
    }
}

/// The radius of the corners a picture is cut with inside a frame whose
/// corners have the radius `outer` and whose border is `border` wide.
///
/// With no border it is the frame's. With one, the border's inner edge has
/// the radius less the border's width, and a picture cut exactly there
/// leaves a pale seam: its antialiased edge and the border's meet, and the
/// page shows through both. So the picture is cut a little wider, under the
/// border, where the border covers its edge: with the radius that puts the
/// middle of its curve under the middle of the border's.
fn inner_radius(outer: Pixels, border: Pixels) -> Pixels {
    if border <= px(0.) {
        return outer;
    }
    // A corner cut with the radius `r` in the box inside the border is, on
    // the diagonal, `(outer - border - r) * SQRT_2 + r` from the centre of
    // the frame's curve. The middle of the border is `outer - border / 2`
    // from it.
    let under = border / (2. * (std::f32::consts::SQRT_2 - 1.));
    (outer - border - under).max(px(0.))
}

/// The corner radii to paint a picture with, where `shown` is the part of
/// it inside `frame` and `radius` the radius of the frame's corners.
///
/// GPUI clips to rectangles only (gpui-pre 0.3.16 `src/window.rs:2772`,
/// `ContentMask`), and rounds the corners of the rectangle a picture is
/// shown in (`paint_image`, `src/window.rs:5953-5955`). A corner of the picture
/// that is the frame's corner takes the frame's radius, which is exact. One
/// further in than the radius takes none, which is exact too: the frame's
/// curve does not reach it. One in between is the frame's curve cutting
/// across the picture's own corner, which a corner radius cannot draw: it
/// takes what is left of the radius, so the picture stays inside the frame.
fn corner_radii(frame: Bounds<Pixels>, shown: Bounds<Pixels>, radius: Pixels) -> Corners<Pixels> {
    let left = shown.left() - frame.left();
    let top = shown.top() - frame.top();
    let right = frame.right() - shown.right();
    let bottom = frame.bottom() - shown.bottom();
    let corner = |across: Pixels, down: Pixels| (radius - across.max(down)).max(px(0.));
    Corners {
        top_left: corner(left, top),
        top_right: corner(right, top),
        bottom_right: corner(right, bottom),
        bottom_left: corner(left, bottom),
    }
}

impl RenderOnce for Image {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let picture = load(&self.source, window, cx);
        let theme = cx.fluent();
        let border = if self.bordered {
            theme.stroke.thin
        } else {
            px(0.)
        };
        let radius = match self.shape {
            ImageShape::Square => theme.radius.none,
            ImageShape::Rounded => theme.radius.medium,
            ImageShape::Circular => theme.radius.circular,
        };
        let stroke = theme.colors.neutral_stroke_1;
        let shadow = self.shadow.then(|| theme.shadows.shadow_4.clone());

        // The size the image was given. Fluent adds `width: 100%; height:
        // 100%` for a fit with no size (react-image `useImageStyles`,
        // `fitFill`), and `width: 100%` for `block`.
        let rem_size = window.rem_size();
        let mut width = given(self.style.size.width);
        let mut height = given(self.style.size.height);
        if self.fit != ImageFit::Default && width.is_none() && height.is_none() {
            width = Some(relative(1.));
            height = Some(relative(1.));
        }
        if self.block {
            width = Some(relative(1.));
        }
        let absolute = |length: Option<DefiniteLength>| match length {
            Some(DefiniteLength::Absolute(length)) => Some(length.to_pixels(rem_size)),
            _ => None,
        };

        // What is left of it follows the picture: its own size where it was
        // given none, and its proportions where it was given one dimension.
        // Both are the picture's, so the border is added to them.
        let frame = border * 2.;
        let natural = match &picture {
            Picture::Ready { natural, .. } => Some(*natural),
            Picture::Loading | Picture::Failed => None,
        };
        let mut ratio = None;
        if let Some(natural) = natural {
            let proportion = natural.width / natural.height;
            match (width, absolute(width), height, absolute(height)) {
                (None, _, None, _) => {
                    width = Some((natural.width + frame).into());
                    height = Some((natural.height + frame).into());
                }
                (Some(_), Some(across), None, _) => {
                    let down = (across - frame).max(px(0.)) / proportion + frame;
                    height = Some(down.into());
                }
                (None, _, Some(_), Some(down)) => {
                    let across = (down - frame).max(px(0.)) * proportion + frame;
                    width = Some(across.into());
                }
                // A share of the parent's size, which is not known here: the
                // layout works the other dimension out.
                _ => ratio = Some(proportion),
            }
        }
        // A width that is a share of the parent's, with no height, or with
        // one that is a share of a parent that has none: an empty box as
        // wide as the frame's inside and in the picture's proportions holds
        // the height open. A frame with a height of its own ignores it.
        let prop = ratio
            .filter(|_| width.is_some() && absolute(height).is_none())
            .map(|ratio| div().w_full().aspect_ratio(ratio));
        // A height that is a share of the parent's, with no width.
        let own_ratio = ratio.filter(|_| width.is_none());

        // The picture is drawn in the frame less its border, so its corners
        // follow the border's inner edge.
        let layer = match picture {
            Picture::Ready {
                data,
                natural,
                pixels,
                margin,
            } => {
                let fit = self.fit;
                Some(
                    div()
                        .id(part::PICTURE)
                        .test_support()
                        .absolute()
                        .top_0()
                        .left_0()
                        .size_full()
                        .child(
                            canvas(
                                |_, _, _| (),
                                move |bounds, _, window, _| {
                                    let whole = fit.picture_bounds(bounds, natural);
                                    let shown = whole.intersect(&bounds);
                                    let half = bounds.size.width.min(bounds.size.height) / 2.;
                                    let inner = inner_radius(radius.min(half + border), border);
                                    let radii = corner_radii(bounds, shown, inner.min(half));
                                    // The picture with its margin, of which
                                    // only the picture is shown.
                                    let across = whole.size.width / pixels.width * margin;
                                    let down = whole.size.height / pixels.height * margin;
                                    let drawn = Bounds {
                                        origin: point(
                                            whole.origin.x - across,
                                            whole.origin.y - down,
                                        ),
                                        size: size(
                                            whole.size.width + across * 2.,
                                            whole.size.height + down * 2.,
                                        ),
                                    };
                                    // An error is the renderer's atlas
                                    // refusing the picture: there is then
                                    // nothing to draw.
                                    let _ = window.paint_image(shown, drawn, radii, data, 0, false);
                                },
                            )
                            .size_full(),
                        )
                        .into_any_element(),
                )
            }
            Picture::Failed => self.fallback.map(|fallback| {
                div()
                    .id(part::FALLBACK)
                    .test_support()
                    .size_full()
                    .child(fallback)
                    .into_any_element()
            }),
            Picture::Loading => None,
        };

        div()
            .id(self.id)
            .test_support()
            .relative()
            .flex_none()
            // The box that holds the height open may be taller than a frame
            // with a height of its own.
            .overflow_hidden()
            .rounded(radius)
            .when(self.bordered, |this| {
                this.border(border).border_color(stroke)
            })
            .when_some(shadow, |this, shadow| this.shadow(shadow))
            .when_some(self.accessibility_label, |this, label| {
                this.role(Role::Image).aria_label(label)
            })
            .children(prop)
            .children(layer)
            // Before the sizes worked out above, so the caller's other
            // styles win and the image's own size is kept.
            .refine_style(&self.style)
            .when_some(width, |this, width| this.w(width))
            .when_some(height, |this, height| this.h(height))
            .when_some(own_ratio, |this, ratio| this.aspect_ratio(ratio))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A picture of `width` by `height` whose pixel at `(x, y)` is
    /// `[x, y, 0, 255]`.
    fn picture(width: u32, height: u32) -> Arc<RenderImage> {
        let buffer = image::RgbaImage::from_fn(width, height, |x, y| {
            image::Rgba([x as u8, y as u8, 0, 255])
        });
        Arc::new(RenderImage::new(smallvec![image::Frame::new(buffer)]))
    }

    #[test]
    fn a_margin_repeats_the_outermost_pixels() {
        let framed = with_margin(picture(3, 2));
        assert_eq!(framed.size(0), size(5.into(), 4.into()));
        let bytes = framed.as_bytes(0).expect("one frame");
        let at = |x: usize, y: usize| [bytes[(y * 5 + x) * 4], bytes[(y * 5 + x) * 4 + 1]];
        // The picture, one pixel in.
        for y in 0..2 {
            for x in 0..3 {
                assert_eq!(at(x + 1, y + 1), [x as u8, y as u8]);
            }
        }
        // The margin: each pixel is the nearest of the picture's.
        assert_eq!(at(0, 0), [0, 0]);
        assert_eq!(at(4, 0), [2, 0]);
        assert_eq!(at(0, 3), [0, 1]);
        assert_eq!(at(4, 3), [2, 1]);
        assert_eq!(at(2, 0), [1, 0]);
        assert_eq!(at(2, 3), [1, 1]);
        assert_eq!(at(0, 2), [0, 1]);
        assert_eq!(at(4, 1), [2, 0]);
    }

    #[test]
    fn a_picture_is_cut_under_its_border() {
        // No border: the frame's own radius.
        assert_eq!(inner_radius(px(4.), px(0.)), px(4.));
        // A border: inside it, and under it by half its width on the
        // diagonal.
        let inner = inner_radius(px(4.), px(1.));
        let diagonal = (px(3.) - inner) * std::f32::consts::SQRT_2 + inner;
        assert!((diagonal - px(3.5)).abs() < px(0.001), "{diagonal:?}");
        // Never less than a square corner.
        assert_eq!(inner_radius(px(1.), px(1.)), px(0.));
    }
}
