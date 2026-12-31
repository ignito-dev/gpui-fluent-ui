//! Pictures GPUI cannot paint with its own primitives, rasterised from SVG by
//! GPUI's SVG renderer and painted as images: a popover's and a tooltip's
//! drop shadow and arrow, and an outer box shadow that stays outside its box.
//! What is rasterised is kept per window, so a picture that is shown again
//! is not rasterised again.

use std::fmt::Write as _;
use std::sync::Arc;

use gpui_kit::{
    App, Bounds, BoxShadow, Corners, DevicePixels, Global, Hsla, Pixels, RenderImage, Rgba,
    SharedString, SvgSize, Window, WindowId, point, px, size,
};
use smallvec::SmallVec;

#[inline]
pub(crate) fn f32_bits(value: f32) -> u32 {
    if value == 0. {
        0.0_f32.to_bits()
    } else {
        value.to_bits()
    }
}

/// Compact `Copy` representation of an `Hsla` colour matching [`svg_fill`].
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct ColorKey {
    rgb: [u8; 3],
    alpha: u32,
}

impl ColorKey {
    pub(crate) fn from_hsla(color: Hsla) -> Self {
        let Rgba { r, g, b, a } = Rgba::from(color);
        let channel = |value: f32| (value.clamp(0., 1.) * 255.).round() as u8;
        Self {
            rgb: [channel(r), channel(g), channel(b)],
            alpha: f32_bits(a),
        }
    }
}

/// Ref-counted byte slice key with O(1) pointer fast-path equality.
#[derive(Clone)]
pub(crate) struct ArcBytesKey(pub(crate) Arc<[u8]>);

impl PartialEq for ArcBytesKey {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0) || *self.0 == *other.0
    }
}

impl Eq for ArcBytesKey {}

/// Ref-counted string key with O(1) pointer fast-path equality.
#[derive(Clone)]
pub(crate) struct ArcStrKey(pub(crate) Arc<str>);

impl PartialEq for ArcStrKey {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0) || *self.0 == *other.0
    }
}

impl Eq for ArcStrKey {}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct ShadowLayerKey {
    offset_x: u32,
    offset_y: u32,
    blur_radius: u32,
    spread_radius: u32,
    color: ColorKey,
}

/// Lookup key for [`RasterImages`].
///
/// Using a typed key lets callers check the cache without allocating and
/// formatting an SVG document string on every cache hit.
#[derive(Clone, PartialEq, Eq)]
pub(crate) enum RasterKey {
    /// Raw SVG document string (fallback for callers without a typed key).
    Svg(String),
    /// A static SVG `<path d="..."/>` in a square `viewBox`, optionally flipped.
    StaticPath {
        path: &'static str,
        flip: bool,
        view_box: u32,
        edge: u32,
        color: ColorKey,
    },
    /// Subpixel-shifted menu/split button chevron.
    WrappedChevron {
        shift: u32,
        edge: u32,
        width: u32,
        color: ColorKey,
    },
    /// Bundled icon asset resized to `edge` device pixels and tinted.
    AssetGlyph {
        path: SharedString,
        edge: u32,
        color: ColorKey,
    },
    /// Inline SVG bytes resized to `edge` device pixels and tinted.
    SvgBytesGlyph {
        bytes: ArcBytesKey,
        edge: u32,
        color: ColorKey,
    },
    /// [`SvgBytesGlyph`](Self::SvgBytesGlyph) for bytes that live as long as
    /// the program, as an [`Icon::from_svg`](crate::Icon::from_svg) does.
    StaticSvgGlyph {
        bytes: &'static [u8],
        edge: u32,
        color: ColorKey,
    },
    /// Inline SVG document resized to `edge` device pixels with fill + optional stroke.
    DocumentGlyph {
        document: ArcStrKey,
        edge: u32,
        fill: ColorKey,
        stroke: Option<ColorKey>,
    },
    /// SwatchPicker disabled prohibited icon with drop shadow.
    ProhibitedIcon {
        whole: u32,
        around: u32,
        offset: u32,
        deviation: u32,
        color: ColorKey,
    },
    /// Outer CSS box-shadow layers.
    OuterBoxShadow {
        width: u32,
        height: u32,
        margin: u32,
        radius: u32,
        scale: u32,
        layers: SmallVec<[ShadowLayerKey; 2]>,
    },
}

/// `fill` and `fill-opacity` attributes for a colour.
pub(crate) fn svg_fill(color: Hsla) -> String {
    let Rgba { r, g, b, a } = Rgba::from(color);
    let channel = |value: f32| (value.clamp(0., 1.) * 255.).round() as u8;
    format!(
        "fill=\"#{:02x}{:02x}{:02x}\" fill-opacity=\"{a}\"",
        channel(r),
        channel(g),
        channel(b)
    )
}

/// Paints `svg`, a document `width` by `height` device pixels, with its
/// corner at the device pixel (`left`, `top`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_svg(
    svg: String,
    left: f32,
    top: f32,
    width: f32,
    height: f32,
    scale: f32,
    window: &mut Window,
    cx: &mut App,
) {
    let pixels = size(DevicePixels(width as i32), DevicePixels(height as i32));
    let Some(image) = image_of(
        RasterKey::Svg(svg),
        pixels,
        None::<fn(&mut App) -> Option<String>>,
        window,
        cx,
    ) else {
        return;
    };
    paint_image(image, left, top, width, height, scale, window);
}

/// Paints an SVG keyed by `key`, building the SVG document lazily via
/// `build_svg` only on a cache miss so cache hits allocate zero `String`s.
#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_svg_keyed(
    key: RasterKey,
    left: f32,
    top: f32,
    width: f32,
    height: f32,
    scale: f32,
    build_svg: impl FnOnce(&mut App) -> Option<String>,
    window: &mut Window,
    cx: &mut App,
) {
    let pixels = size(DevicePixels(width as i32), DevicePixels(height as i32));
    let Some(image) = image_of(key, pixels, Some(build_svg), window, cx) else {
        return;
    };
    paint_image(image, left, top, width, height, scale, window);
}

fn paint_image(
    image: Arc<RenderImage>,
    left: f32,
    top: f32,
    width: f32,
    height: f32,
    scale: f32,
    window: &mut Window,
) {
    let bounds = Bounds::new(
        point(px(left / scale), px(top / scale)),
        size(px(width / scale), px(height / scale)),
    );
    // A failure here is the atlas refusing the texture; the element is then
    // drawn without this image rather than not at all.
    let _ = window.paint_image(bounds, bounds, Corners::default(), image, 0, false);
}

/// How many rasterised images a window keeps.
///
/// One open popover or tooltip uses two, its shadow and its arrow, an avatar
/// with a ring and a shadow one, and busy pages combine chevrons, stars,
/// status glyphs and shadows at several sizes and states. 64 keeps active
/// pages from thrashing while staying strictly bounded per window.
const CACHED_IMAGES: usize = 64;

/// The rasterised images, by window and by the key they came from.
///
/// They are kept in one place, not with each element, because an image holds
/// a texture in its window's atlas that only the window can give back
/// (`Window::drop_image`), and an element that goes away is simply not
/// rendered again: it has no last frame in which to do that.
#[derive(Default)]
struct RasterImages {
    /// Least recently painted first; most recently painted at the back.
    entries: Vec<(WindowId, RasterKey, Arc<RenderImage>)>,
}

impl Global for RasterImages {}

fn image_of(
    key: RasterKey,
    pixels: gpui_kit::Size<DevicePixels>,
    build_svg: Option<impl FnOnce(&mut App) -> Option<String>>,
    window: &mut Window,
    cx: &mut App,
) -> Option<Arc<RenderImage>> {
    let window_id = window.window_handle().window_id();
    let cache = cx.default_global::<RasterImages>();
    // Search from the back: the most recently painted glyphs are at the end,
    // so repeated glyphs in the same frame hit in O(1).
    if let Some(index) = cache
        .entries
        .iter()
        .rposition(|(id, existing, _)| *id == window_id && *existing == key)
    {
        if index + 1 == cache.entries.len() {
            return Some(cache.entries[index].2.clone());
        }
        let entry = cache.entries.remove(index);
        let image = entry.2.clone();
        cache.entries.push(entry);
        return Some(image);
    }

    let built_svg = match build_svg {
        Some(build) => Some(build(cx)?),
        None => None,
    };
    let svg_str = match (&key, &built_svg) {
        (_, Some(svg)) => svg.as_str(),
        (RasterKey::Svg(svg), None) => svg.as_str(),
        _ => return None,
    };

    let renderer = cx.svg_renderer();
    let parsed = renderer.parse_svg(svg_str.as_bytes()).ok()?;
    let image = renderer
        .render_parsed(&parsed, SvgSize::Size(pixels))
        .ok()?;

    let open: SmallVec<[WindowId; 4]> = cx.windows().iter().map(|w| w.window_id()).collect();
    let cache = cx.default_global::<RasterImages>();
    // A closed window took its atlas with it.
    cache.entries.retain(|(id, _, _)| open.contains(id));
    cache.entries.push((window_id, key, image.clone()));
    let kept = cache
        .entries
        .iter()
        .filter(|(id, _, _)| *id == window_id)
        .count();
    if kept > CACHED_IMAGES
        && let Some(index) = cache.entries.iter().position(|(id, _, _)| *id == window_id)
    {
        let (_, _, stale) = cache.entries.remove(index);
        let _ = window.drop_image(stale);
    }
    Some(image)
}

/// Paints `shadows`, the layers of a CSS outer `box-shadow` in CSS's order,
/// cast by the box `bounds` with corners of `radius`, and only outside the
/// box, as CSS paints one.
///
/// GPUI's own shadow (`Styled::shadow`) is painted under the whole of its
/// box: its shaders take the alpha from the blurred rounded rectangle alone
/// and clip only an inset shadow to the element (gpui-pre-wgpu 0.3.16
/// `src/shaders.wgsl:1109-1121`, gpui-pre-apple 0.3.16
/// `src/shaders.metal:581-606`). Where the box is filled that is hidden;
/// where it is not, as for a ring round an avatar, the shadow shows through.
/// Here each layer is its box blurred by the layer's standard deviation (the
/// token's `blur_radius`: CSS's blur length is twice it), moved by its offset
/// and grown by its spread, and all of them are masked by everything but the
/// box.
#[inline]
fn is_outer_visible(layer: &BoxShadow) -> bool {
    !layer.inset && layer.color.a > 0.
}

pub(crate) fn paint_outer_box_shadow(
    bounds: Bounds<Pixels>,
    radius: Pixels,
    shadows: &[BoxShadow],
    window: &mut Window,
    cx: &mut App,
) {
    let mut layer_keys: SmallVec<[ShadowLayerKey; 2]> = SmallVec::new();
    for layer in shadows {
        if is_outer_visible(layer) {
            layer_keys.push(ShadowLayerKey {
                offset_x: f32_bits(f32::from(layer.offset.x)),
                offset_y: f32_bits(f32::from(layer.offset.y)),
                blur_radius: f32_bits(f32::from(layer.blur_radius)),
                spread_radius: f32_bits(f32::from(layer.spread_radius)),
                color: ColorKey::from_hsla(layer.color),
            });
        }
    }
    if layer_keys.is_empty() {
        return;
    }
    let scale = window.scale_factor();
    let body = window.pixel_snap_bounds(bounds);
    let width = (f32::from(body.size.width) * scale).round();
    let height = (f32::from(body.size.height) * scale).round();
    if width <= 0. || height <= 0. {
        return;
    }
    // How far past the box the image has to reach: a blur fades out over
    // three standard deviations, beyond the layer's offset and spread.
    let reach = shadows
        .iter()
        .map(|layer| {
            f32::from(layer.blur_radius) * 3.
                + f32::from(layer.spread_radius).max(0.)
                + f32::from(layer.offset.x)
                    .abs()
                    .max(f32::from(layer.offset.y).abs())
        })
        .fold(0., f32::max);
    let margin = (reach * scale).ceil() + 1.;
    let image_width = width + margin * 2.;
    let image_height = height + margin * 2.;
    let radius = (f32::from(radius) * scale).min(width.min(height) / 2.);

    let key = RasterKey::OuterBoxShadow {
        width: f32_bits(width),
        height: f32_bits(height),
        margin: f32_bits(margin),
        radius: f32_bits(radius),
        scale: f32_bits(scale),
        layers: layer_keys,
    };

    paint_svg_keyed(
        key,
        f32::from(body.origin.x) * scale - margin,
        f32::from(body.origin.y) * scale - margin,
        image_width,
        image_height,
        scale,
        |_| {
            let mut filters = String::new();
            let mut layers = String::new();
            // CSS paints the first layer on top, SVG the last.
            for (index, layer) in shadows.iter().enumerate().rev() {
                if !is_outer_visible(layer) {
                    continue;
                }
                let deviation = f32::from(layer.blur_radius) * scale;
                let spread = f32::from(layer.spread_radius) * scale;
                let filter = if deviation > 0. {
                    let _ = write!(
                        filters,
                        "<filter id=\"b{index}\" filterUnits=\"userSpaceOnUse\" x=\"0\" y=\"0\" \
                         width=\"{image_width}\" height=\"{image_height}\" \
                         color-interpolation-filters=\"sRGB\">\
                         <feGaussianBlur stdDeviation=\"{deviation}\"/></filter>"
                    );
                    format!(" filter=\"url(#b{index})\"")
                } else {
                    String::new()
                };
                let _ = write!(
                    layers,
                    "<rect x=\"{x}\" y=\"{y}\" width=\"{w}\" height=\"{h}\" rx=\"{r}\" {fill}{filter}/>",
                    x = margin - spread + f32::from(layer.offset.x) * scale,
                    y = margin - spread + f32::from(layer.offset.y) * scale,
                    w = (width + spread * 2.).max(0.),
                    h = (height + spread * 2.).max(0.),
                    r = if radius > 0. {
                        (radius + spread).max(0.)
                    } else {
                        0.
                    },
                    fill = svg_fill(layer.color),
                );
            }
            Some(format!(
                "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{image_width}\" \
                 height=\"{image_height}\" viewBox=\"0 0 {image_width} {image_height}\"><defs>{filters}\
                 <mask id=\"outside\" maskUnits=\"userSpaceOnUse\" x=\"0\" y=\"0\" \
                 width=\"{image_width}\" height=\"{image_height}\">\
                 <rect width=\"{image_width}\" height=\"{image_height}\" fill=\"#fff\"/>\
                 <rect x=\"{margin}\" y=\"{margin}\" width=\"{width}\" height=\"{height}\" \
                 rx=\"{radius}\" fill=\"#000\"/></mask></defs>\
                 <g mask=\"url(#outside)\">{layers}</g></svg>"
            ))
        },
        window,
        cx,
    );
}

/// `document` sized to `edge` device pixels, with a fill on its root element
/// that every shape in it with no fill of its own inherits.
///
/// The size is written into the document because a rasterised picture is
/// kept by its document: the same glyph at two sizes is two pictures.
pub(crate) fn sized(document: &str, edge: f32, color: Hsla) -> String {
    sized_painted(document, edge, &svg_fill(color))
}

/// `document` sized to `edge` device pixels, with `paint` — presentation
/// attributes such as a fill and a stroke — on its root element, for every
/// shape in it with none of its own to inherit. Rating paints its icons
/// with this too.
pub(crate) fn sized_painted(document: &str, edge: f32, paint: &str) -> String {
    let Some(start) = document.find("<svg") else {
        return document.to_string();
    };
    let open = start + "<svg".len();
    let Some(close) = document[open..].find('>').map(|at| open + at) else {
        return document.to_string();
    };
    let mut attributes = document[open..close].to_string();
    let mut take = |name: &str| -> Option<String> {
        let key = format!(" {name}=\"");
        let at = attributes.find(&key)?;
        let value_start = at + key.len();
        let value_end = value_start + attributes[value_start..].find('"')?;
        let value = attributes[value_start..value_end].to_string();
        attributes.replace_range(at..=value_end, "");
        Some(value)
    };
    let (width, height) = (take("width"), take("height"));
    if !attributes.contains("viewBox")
        && let (Some(width), Some(height)) = (width, height)
    {
        attributes.push_str(&format!(" viewBox=\"0 0 {width} {height}\""));
    }
    format!(
        "{}<svg{attributes} width=\"{edge}\" height=\"{edge}\" {paint}{}",
        &document[..start],
        &document[close..],
    )
}
