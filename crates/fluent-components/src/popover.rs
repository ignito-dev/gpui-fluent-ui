//! Popover: a surface of content that opens next to its trigger, and the
//! placement it shares with Tooltip.

use std::cell::Cell;
use std::fmt::Write as _;
use std::panic::Location;
use std::rc::Rc;

use fluent_theme::{ActiveFluentTheme as _, FluentTheme};
use gpui_kit::base::animation::{EffectTransition, cubic_bezier};
use gpui_kit::base::{
    FocusTrapElement as _, LayoutDirection, Selectable, StyledExt as _, TestSupportExt as _,
};
use gpui_kit::{
    AbsoluteLength, Anchor, AnyElement, App, Bounds, BoxShadow, DefiniteLength, Div, Element,
    ElementId, FontFeatures, GlobalElementId, Hsla, InspectorElementId, InteractiveElement as _,
    IntoElement, LayoutId, Length, Overflow, ParentElement, Pixels, Point, RenderOnce, Rgba, Role,
    SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled, Window, WindowId,
    canvas, div, prelude::FluentBuilder as _, px, relative,
};
use smallvec::SmallVec;

use crate::access_key::{AccessKeyReach, AccessKeySurface};
use crate::paint::border_on;
use crate::raster::{paint_svg, svg_fill};
use crate::{FluentSize, Sizable};

#[cfg(feature = "dialog")]
pub(crate) use crate::dialog::is_popup_blocked_by_modal;

#[cfg(not(feature = "dialog"))]
pub(crate) fn is_popup_blocked_by_modal(_: &ElementId, _: &mut Window, _: &App) -> bool {
    false
}

/// The element ids of a popover's parts.
///
/// With `test-support` each part is observed under its id, so a UI test or
/// the screenshot harness can find the box the part was laid out at.
pub mod part {
    /// The surface: the box that carries the fill, the stroke, the corner
    /// radius and the padding. Fluent UI React's `PopoverSurface`.
    pub const SURFACE: &str = "fluent-popover-surface";
    /// The box the arrow is laid out in: the bounds of the rotated square
    /// whose corner points at the trigger.
    pub const ARROW: &str = "fluent-popover-arrow";
}

/// The side of its trigger a surface opens on: a placement, which
/// [`Popover`] and `Tooltip` take through `with_placement`.
///
/// The names are Fluent UI React's `positioning` values. `Before` and `After`
/// are the start and end of the line, so they swap sides in a right-to-left
/// layout.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SurfacePlacement {
    /// Above the trigger, centred on it.
    #[default]
    Above,
    /// Below the trigger, centred on it.
    Below,
    /// Beside the trigger, at the start of the line.
    Before,
    /// Beside the trigger, at the end of the line.
    After,
}

/// How a popover's surface is coloured.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum PopoverAppearance {
    /// The neutral surface colour.
    #[default]
    Default,
    /// The brand colour, for a teaching moment.
    Brand,
    /// The static dark surface, the same in the light and the dark theme.
    Inverted,
}

/// The height of the arrow of a small surface, tip to base.
///
/// Fluent UI React writes its arrow heights as numbers (`arrowHeights`), not
/// as tokens, so there is no token to read them from.
pub(crate) const ARROW_HEIGHT_SMALL: Pixels = px(6.);
/// The height of the arrow of a medium or large surface.
pub(crate) const ARROW_HEIGHT_MEDIUM: Pixels = px(8.);

// ---------------------------------------------------------------------------
// What Popover and Tooltip share: the elevation, the arrow and the entrance.
// ---------------------------------------------------------------------------

/// What is painted around a surface that floats over the page: its drop
/// shadow and, when it has one, its arrow.
#[derive(Clone)]
pub(crate) struct SurfaceShape {
    /// The side of the trigger the surface is on. The arrow is on the
    /// opposite edge, pointing back at the trigger.
    pub(crate) position: SurfacePlacement,
    /// The arrow's height, or `None` for a surface without one.
    pub(crate) arrow: Option<Pixels>,
    pub(crate) fill: Hsla,
    pub(crate) stroke: Hsla,
    pub(crate) stroke_width: Pixels,
    pub(crate) radius: Pixels,
    /// The radius of the arrow's tip.
    pub(crate) tip_radius: Pixels,
    /// The layers of the drop shadow, in the order CSS chains them.
    pub(crate) shadow: Vec<BoxShadow>,
}

/// Wraps `body` in what makes it a floating surface.
///
/// Fluent UI React lifts a tooltip and a popover with `filter: drop-shadow`,
/// which follows the outline of the surface *and* its arrow, and draws the
/// arrow as a square rotated by 45 degrees whose far corner is rounded. GPUI
/// can paint neither: a quad cannot be rotated, and a shadow is the shadow of
/// a rounded rectangle (`Window::paint_drop_shadows`). GPUI's own SVG
/// renderer can, though, so the shadow and the arrow are each rasterised from
/// a small SVG written here, at the window's device scale, and painted as
/// images: the shadow behind the body, the arrow over the body's fill and
/// stroke and under its content, which is the order CSS paints them in.
///
/// `body` carries the fill, the stroke and the padding; `content` becomes its
/// children, after the arrow. `arrow_id` is the id the arrow's box is observed
/// under.
pub(crate) fn elevated<B>(
    shape: SurfaceShape,
    arrow_id: &'static str,
    body: B,
    content: impl IntoIterator<Item = AnyElement>,
) -> Div
where
    B: ParentElement + IntoElement,
{
    // Where the arrow's box was laid out, for the shadow to follow. The arrow
    // is prepainted before anything is painted, so the shadow, although it is
    // painted first, finds the value set.
    let arrow_centre = Rc::new(Cell::new(None));
    let arrow = shape
        .arrow
        .map(|height| arrow_box(&shape, height, arrow_id, arrow_centre.clone()));
    let shadow = {
        let shape = shape.clone();
        canvas(
            |_, _, _| (),
            move |bounds, _, window, cx| {
                paint_shadow(&shape, bounds, arrow_centre.get(), window, cx);
            },
        )
        .absolute()
        .inset_0()
    };
    let surface = div().relative().map(crate::row::block_popup_row_keys);
    #[cfg(feature = "dialog")]
    let surface = surface.on_key_down(crate::dialog::block_default_action_bubble);
    surface
        .child(shadow)
        .child(body.children(arrow).children(content))
}

/// The entrance of a floating surface: it fades in while it slides 10px away
/// from its trigger into place.
///
/// The duration and the curve are what `@fluentui/react-motion` animates a
/// `PopoverSurface` with: 400ms on `cubic-bezier(0, 0, 0, 1)`. Under reduced
/// motion the surface is simply there.
pub(crate) fn entrance(
    surface: Div,
    id: impl Into<ElementId>,
    position: SurfacePlacement,
    cx: &App,
) -> AnyElement {
    if cx.reduce_motion() {
        return surface.into_any_element();
    }
    let theme = cx.fluent();
    let curve = theme.curve.decelerate_mid;
    let transition = EffectTransition::new(theme.duration.slower)
        .ease(cubic_bezier(curve.x1, curve.y1, curve.x2, curve.y2))
        .fade(0., 1.);
    // The surface starts nearer its trigger than it ends.
    let vertical = theme.spacing.vertical.m_nudge;
    let horizontal = theme.spacing.horizontal.m_nudge;
    let transition = match position {
        SurfacePlacement::Above => transition.slide_y(vertical, px(0.)),
        SurfacePlacement::Below => transition.slide_y(-vertical, px(0.)),
        SurfacePlacement::Before => transition.slide_x(horizontal, px(0.)),
        SurfacePlacement::After => transition.slide_x(-horizontal, px(0.)),
    };
    transition.apply(surface, id).into_any_element()
}

/// The box of the arrow: the bounds of a square of side `height * sqrt(2)`
/// turned by 45 degrees, centred on the surface's padding edge.
fn arrow_box(
    shape: &SurfaceShape,
    height: Pixels,
    id: &'static str,
    centre: Rc<Cell<Option<Point<Pixels>>>>,
) -> impl IntoElement + use<> {
    let paint = shape.clone();
    let half = relative(0.5);
    // Insets of an absolute child are measured from the padding edge, which
    // is where Fluent centres the square: one stroke inside the border box.
    let base = div().id(id).absolute().size(height * 2.);
    let base = match shape.position {
        SurfacePlacement::Above => base.bottom(-height).left(half).ml(-height),
        SurfacePlacement::Below => base.top(-height).left(half).ml(-height),
        SurfacePlacement::Before => base.right(-height).top(half).mt(-height),
        SurfacePlacement::After => base.left(-height).top(half).mt(-height),
    };
    base.test_support().child(
        canvas(
            move |bounds: Bounds<Pixels>, _, _| centre.set(Some(bounds.center())),
            move |bounds, _, window, cx| paint_arrow(&paint, height, bounds, window, cx),
        )
        .size_full(),
    )
}

/// The rotation, in degrees, that turns a square's bottom-right corner to
/// point from the surface at its trigger.
fn arrow_rotation(position: SurfacePlacement) -> f32 {
    match position {
        // The surface is above its trigger, so the arrow points down.
        SurfacePlacement::Above => 45.,
        SurfacePlacement::Below => -135.,
        SurfacePlacement::Before => -45.,
        SurfacePlacement::After => 135.,
    }
}

/// The path of the half of a square that shows past the surface: the square
/// has half-side `half` and is centred on the origin, its bottom-right corner
/// is rounded by `radius`, and the half is the one on that corner's side of
/// the other diagonal.
///
/// Fluent clips the square to that triangle (`clip-path: polygon(0% 0%, 100%
/// 100%, 0% 100%)` on the shape), so the half that lies over the surface is
/// never painted. With an opaque fill and no stroke that cannot be seen; in
/// high contrast it is why the arrow's outline is on its two outer edges only
/// and the surface's own outline stops where the arrow leaves it.
fn arrow_path(half: f32, radius: f32) -> String {
    let radius = radius.clamp(0., half);
    let inner = half - radius;
    format!(
        "M{half} {neg}V{inner}A{radius} {radius} 0 0 1 {inner} {half}H{neg}Z",
        neg = -half
    )
}

/// Half the side of the square the arrow is drawn as, stroke included, in
/// device pixels.
///
/// The side is `height * sqrt(2)` and a stroke either side: 10.47px for the
/// 6px arrow. Chromium snaps a box to whole device pixels before it rotates
/// it, so the reference's arrow is a 10px square turned, not a 10.47px one;
/// this does the same, which also keeps the arrow's edges as crisp as a
/// diagonal can be.
fn arrow_half_side(shape: &SurfaceShape, height: Pixels, scale: f32) -> f32 {
    let side = f32::from(height) * std::f32::consts::SQRT_2 + f32::from(shape.stroke_width) * 2.;
    (side * scale).round() / 2.
}

/// The arrow as SVG paths around the origin, in device pixels.
///
/// Fluent draws the arrow's shape as the square's `::before`: the square
/// grown by a stroke on every side, filled with the surface colour under a
/// border in the surface's stroke colour, and clipped to the half that points
/// away from the surface. The stroke is transparent except in high contrast,
/// where it outlines the arrow as it does the surface.
fn arrow_paths(shape: &SurfaceShape, height: Pixels, scale: f32) -> String {
    let stroke = f32::from(shape.stroke_width) * scale;
    let outer_half = arrow_half_side(shape, height, scale);
    let inner_half = outer_half - stroke;
    let tip = f32::from(shape.tip_radius) * scale;
    let outer = arrow_path(outer_half, tip);
    let mut paths = format!("<path d=\"{outer}\" {}/>", svg_fill(shape.fill));
    if shape.stroke.a > 0. && shape.stroke != shape.fill {
        let inner = arrow_path(inner_half, tip - stroke);
        let _ = write!(
            paths,
            "<path d=\"{outer}\" {}/><path d=\"{inner}\" {}/>",
            svg_fill(shape.stroke),
            svg_fill(shape.fill)
        );
    }
    paths
}

/// Paints the arrow, centred on the box laid out for it.
fn paint_arrow(
    shape: &SurfaceShape,
    height: Pixels,
    bounds: Bounds<Pixels>,
    window: &mut Window,
    cx: &mut App,
) {
    let scale = window.scale_factor();
    // The box is a whole number of pixels from the surface's corner, so
    // snapping its corner moves the arrow exactly as far as the surface's
    // quad is moved when it is painted.
    let origin = window.pixel_snap_point(bounds.origin);
    let centre_x = (f32::from(origin.x) + f32::from(bounds.size.width) / 2.) * scale;
    let centre_y = (f32::from(origin.y) + f32::from(bounds.size.height) / 2.) * scale;
    // The corners of the grown square are its half-diagonal from the centre.
    let reach = ((f32::from(height) + f32::from(shape.stroke_width) * std::f32::consts::SQRT_2)
        * scale)
        .ceil()
        + 2.;
    let left = centre_x.floor() - reach;
    let top = centre_y.floor() - reach;
    let side = reach * 2. + 2.;
    let svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{side}\" height=\"{side}\" \
         viewBox=\"0 0 {side} {side}\"><g transform=\"translate({x} {y}) rotate({angle})\">{paths}\
         </g></svg>",
        x = centre_x - left,
        y = centre_y - top,
        angle = arrow_rotation(shape.position),
        paths = arrow_paths(shape, height, scale),
    );
    paint_svg(svg, left, top, side, side, scale, window, cx);
}

/// The standard deviation, in pixels, a shadow token's layer is blurred by as
/// a `filter: drop-shadow()`.
///
/// The length a `drop-shadow()` is given is the Gaussian's standard deviation
/// itself, where a `box-shadow` takes twice its deviation: the same token is
/// twice as soft as a filter. The theme's tokens carry a box shadow's
/// deviation, half the token's length, so the filter's is twice theirs.
fn filter_deviation(layer: &BoxShadow) -> f32 {
    f32::from(layer.blur_radius) * 2.
}

/// Paints the drop shadow of the surface at `bounds` and of its arrow.
fn paint_shadow(
    shape: &SurfaceShape,
    bounds: Bounds<Pixels>,
    arrow_centre: Option<Point<Pixels>>,
    window: &mut Window,
    cx: &mut App,
) {
    if shape.shadow.iter().all(|layer| layer.color.a <= 0.) {
        return;
    }
    let scale = window.scale_factor();
    let body = window.pixel_snap_bounds(bounds);
    let width = (f32::from(body.size.width) * scale).round();
    let height = (f32::from(body.size.height) * scale).round();
    if width <= 0. || height <= 0. {
        return;
    }
    // How far past the surface the image has to reach: each layer's blur
    // fades out over three standard deviations, and each layer is cast by the
    // surface together with the layers before it.
    let arrow_reach = shape.arrow.map_or(0., f32::from);
    let reach = shape
        .shadow
        .iter()
        .map(|layer| {
            filter_deviation(layer) * 3.
                + f32::from(layer.offset.x)
                    .abs()
                    .max(f32::from(layer.offset.y).abs())
        })
        .sum::<f32>()
        + arrow_reach
        + f32::from(shape.stroke_width) * 2.;
    let margin = (reach * scale).ceil() + 1.;
    let image_width = width + margin * 2.;
    let image_height = height + margin * 2.;

    // What casts the shadow: the surface and the arrow, as one outline.
    let mut source = format!(
        "<rect x=\"{margin}\" y=\"{margin}\" width=\"{width}\" height=\"{height}\" rx=\"{radius}\"/>",
        radius = f32::from(shape.radius) * scale,
    );
    if let Some((arrow, centre)) = shape.arrow.zip(arrow_centre) {
        let half = arrow_half_side(shape, arrow, scale);
        let _ = write!(
            source,
            "<path transform=\"translate({x} {y}) rotate({angle})\" d=\"{path}\"/>",
            x = (f32::from(centre.x) - f32::from(bounds.origin.x)) * scale + margin,
            y = (f32::from(centre.y) - f32::from(bounds.origin.y)) * scale + margin,
            angle = arrow_rotation(shape.position),
            path = arrow_path(half, f32::from(shape.tip_radius) * scale),
        );
    }

    // `filter: drop-shadow(a) drop-shadow(b)` casts `b` from the surface
    // *with* `a` under it, so each layer blurs what the last one left. Only
    // the shadows are kept: the surface is painted by its own element.
    let mut primitives = String::new();
    let mut cast_by = String::from("SourceGraphic");
    for (index, layer) in shape.shadow.iter().enumerate() {
        let Rgba { r, g, b, a } = Rgba::from(layer.color);
        let channel = |value: f32| (value.clamp(0., 1.) * 255.).round() as u8;
        let _ = write!(
            primitives,
            "<feGaussianBlur in=\"{cast_by}\" stdDeviation=\"{deviation}\" result=\"b{index}\"/>\
             <feOffset in=\"b{index}\" dx=\"{dx}\" dy=\"{dy}\" result=\"o{index}\"/>\
             <feFlood flood-color=\"#{red:02x}{green:02x}{blue:02x}\" flood-opacity=\"{a}\" \
             result=\"c{index}\"/>\
             <feComposite in=\"c{index}\" in2=\"o{index}\" operator=\"in\" result=\"s{index}\"/>\
             <feMerge result=\"m{index}\"><feMergeNode in=\"s{index}\"/>\
             <feMergeNode in=\"{cast_by}\"/></feMerge>",
            deviation = filter_deviation(layer) * scale,
            dx = f32::from(layer.offset.x) * scale,
            dy = f32::from(layer.offset.y) * scale,
            red = channel(r),
            green = channel(g),
            blue = channel(b),
        );
        cast_by = format!("m{index}");
    }
    primitives.push_str("<feMerge>");
    for index in (0..shape.shadow.len()).rev() {
        let _ = write!(primitives, "<feMergeNode in=\"s{index}\"/>");
    }
    primitives.push_str("</feMerge>");

    let svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{image_width}\" \
         height=\"{image_height}\" viewBox=\"0 0 {image_width} {image_height}\"><defs>\
         <filter id=\"f\" filterUnits=\"userSpaceOnUse\" x=\"0\" y=\"0\" width=\"{image_width}\" \
         height=\"{image_height}\" color-interpolation-filters=\"sRGB\">{primitives}</filter>\
         </defs><g filter=\"url(#f)\">{source}</g></svg>"
    );
    paint_svg(
        svg,
        f32::from(body.origin.x) * scale - margin,
        f32::from(body.origin.y) * scale - margin,
        image_width,
        image_height,
        scale,
        window,
        cx,
    );
}

// ---------------------------------------------------------------------------
// Popover
// ---------------------------------------------------------------------------

/// Intrinsic minimum width floor of a trigger when its own `StyleRefinement`
/// does not set an explicit `min_w`.
#[derive(Clone, Copy, Default)]
pub(crate) enum IntrinsicMin {
    #[default]
    Zero,
    #[cfg(feature = "button")]
    Button(crate::button::ButtonMinInfo),
    #[cfg(feature = "splitbutton")]
    SplitButton(Option<FluentSize>),
}

impl IntrinsicMin {
    fn resolve(self, cx: &App) -> Pixels {
        let _ = cx;
        match self {
            Self::Zero => px(0.),
            #[cfg(feature = "button")]
            Self::Button(info) => crate::Button::resolve_min_width(info, cx),
            #[cfg(feature = "splitbutton")]
            Self::SplitButton(size) => crate::splitbutton::intrinsic_min_width(size, cx),
        }
    }
}

fn abs_margin(edge: Option<Length>) -> Option<AbsoluteLength> {
    match edge {
        None => Some(AbsoluteLength::Pixels(px(0.))),
        Some(Length::Definite(DefiniteLength::Absolute(len))) => Some(len),
        Some(Length::Auto | Length::Definite(DefiniteLength::Fraction(_))) => None,
    }
}

/// Width constraints copied from a trigger's own style onto the wrapper box(es)
/// a menu, popover or tooltip puts around it, so the wrapper lets a trigger
/// that allows shrinking or sets a maximum width shrink as it would on its own,
/// while a trigger with none keeps its content's width.
#[derive(Clone, Copy, Default)]
pub(crate) struct TriggerLimits {
    /// Explicit pixel/rem `min_w` from the trigger's own style.
    explicit_min: Option<AbsoluteLength>,
    /// Intrinsic minimum width when `explicit_min` is `None`.
    intrinsic_min: IntrinsicMin,
    /// Horizontal margins of the trigger, added to the wrapper's `min_w` so the
    /// wrapper never shrinks narrower than trigger + its own margins.
    margin_x: Option<(AbsoluteLength, AbsoluteLength)>,
    /// Whether the trigger may shrink below its content width.
    shrinks: bool,
    /// Whether the trigger caps its width (wrappers cap at `100%` so the
    /// trigger's own `max_w` and horizontal margins are never squeezed).
    cap_max_width: bool,
}

impl TriggerLimits {
    pub(crate) fn from_style(style: &StyleRefinement) -> Self {
        Self::from_style_with_min(style, IntrinsicMin::Zero)
    }

    pub(crate) fn from_style_with_min(
        style: &StyleRefinement,
        intrinsic_min: IntrinsicMin,
    ) -> Self {
        let cap_max_width = match style.max_size.width {
            Some(Length::Definite(DefiniteLength::Absolute(_))) => true,
            Some(Length::Definite(DefiniteLength::Fraction(f))) if f >= 1. => true,
            _ => false,
        };
        let (shrinks, explicit_min) = if style.flex_shrink == Some(0.) {
            (false, None)
        } else {
            match style.min_size.width {
                Some(Length::Definite(DefiniteLength::Absolute(len))) => (true, Some(len)),
                Some(Length::Definite(DefiniteLength::Fraction(_))) => (false, None),
                Some(Length::Auto) | None => {
                    let shrinks_by_overflow = style.overflow.x.is_some_and(|overflow| {
                        matches!(overflow, Overflow::Hidden | Overflow::Scroll)
                    });
                    (shrinks_by_overflow || cap_max_width, None)
                }
            }
        };
        let margin_x = abs_margin(style.margin.left).zip(abs_margin(style.margin.right));
        Self {
            explicit_min,
            intrinsic_min,
            margin_x,
            shrinks,
            cap_max_width,
        }
    }

    pub(crate) fn constrains(self) -> bool {
        self.shrinks || self.cap_max_width
    }

    fn resolved_min_width(self, window: &Window, cx: &App) -> Option<Pixels> {
        if !self.shrinks {
            return None;
        }
        let (ml, mr) = self.margin_x?;
        let rem = window.rem_size();
        let base = match self.explicit_min {
            Some(len) => len.to_pixels(rem),
            None => self.intrinsic_min.resolve(cx),
        };
        Some(base + ml.to_pixels(rem) + mr.to_pixels(rem))
    }

    /// Applies these limits to a wrapper box around a trigger: keeps the
    /// trigger's minimum width (including its own horizontal margins) and caps
    /// at `100%` of its parent so the trigger's own `max_w` and margins are
    /// never squeezed. Leaves the wrapper's display mode untouched so a block
    /// inner wrapper avoids flexbox's intrinsic max-size + margin clamping.
    pub(crate) fn apply<S: Styled>(self, mut element: S, window: &Window, cx: &App) -> S {
        if let Some(width) = self.resolved_min_width(window, cx) {
            element = element.min_w(width);
        }
        if self.cap_max_width {
            element = element.max_w_full();
        }
        element
    }
}

/// Reads the trigger's own style constraints (and intrinsic minimum width) for
/// known library triggers (`Button`, `SplitButton`, `InteractionTag`,
/// `gpui_kit::base::Button`).
pub(crate) fn known_trigger_limits<T: 'static>(trigger: &mut T) -> Option<TriggerLimits> {
    let any: &mut dyn std::any::Any = trigger;
    #[cfg(feature = "button")]
    if let Some(button) = any.downcast_mut::<crate::Button>() {
        let min = IntrinsicMin::Button(button.trigger_min_info());
        return Some(TriggerLimits::from_style_with_min(button.style(), min));
    }
    #[cfg(feature = "splitbutton")]
    if let Some(split) = any.downcast_mut::<crate::SplitButton>() {
        let min = IntrinsicMin::SplitButton(split.configured_size());
        return Some(TriggerLimits::from_style_with_min(split.style(), min));
    }
    #[cfg(feature = "tag")]
    if let Some(tag) = any.downcast_mut::<crate::InteractionTag>() {
        return Some(TriggerLimits::from_style(tag.style()));
    }
    if let Some(button) = any.downcast_mut::<gpui_kit::base::Button>() {
        return Some(TriggerLimits::from_style(button.style()));
    }
    None
}

/// Reads the trigger's own style constraints for any [`Selectable`] control
/// whose style is known (`Button`, `InteractionTag`, `gpui_kit::base::Button`).
pub(crate) fn selectable_trigger_limits<T: 'static>(trigger: &mut T) -> TriggerLimits {
    known_trigger_limits(trigger).unwrap_or_default()
}

type OpenChangeHandler = Rc<dyn Fn(&bool, &mut Window, &mut App)>;
pub(crate) type TriggerBuilder = Box<dyn FnOnce(bool, &Window, &App) -> AnyElement>;

/// Keep Base Popover's Selectable semantics for every trigger. The extra
/// element scopes the popover's activation handler to the trigger alone.
/// A wrapper can build its Button in RenderOnce, long after open returns.
pub(crate) fn trigger_builder<T: Selectable + IntoElement + 'static>(trigger: T) -> TriggerBuilder {
    Box::new(move |open, _, _| {
        let open = trigger.is_open() || open;
        Trigger(trigger.open(open).into_any_element()).into_any_element()
    })
}

thread_local! {
    static TRIGGER_WINDOW: Cell<Option<WindowId>> = const { Cell::new(None) };
}

/// Only a Button under Base Popover's trigger can send Confirm to it.
pub(crate) fn in_trigger(window: &Window) -> bool {
    TRIGGER_WINDOW.get() == Some(window.window_handle().window_id())
}

struct TriggerScope(Option<WindowId>);

impl TriggerScope {
    fn enter(window: &Window) -> Self {
        Self(TRIGGER_WINDOW.replace(Some(window.window_handle().window_id())))
    }
}

impl Drop for TriggerScope {
    fn drop(&mut self) {
        TRIGGER_WINDOW.set(self.0);
    }
}

/// Pass through the child's layout and identity. Keep the scope active
/// during each phase in which a wrapper can lay out children lazily.
struct Trigger(AnyElement);

impl Element for Trigger {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let _scope = TriggerScope::enter(window);
        (self.0.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let _scope = TriggerScope::enter(window);
        self.0.prepaint(window, cx);
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let _scope = TriggerScope::enter(window);
        self.0.paint(window, cx);
    }
}

/// A Fluent 2 popover: a surface of content that opens next to its trigger.
///
/// Opening on a click of the trigger or on Enter and Space, moving focus into
/// the surface and back to the trigger, closing on Escape and on a press
/// outside, and the surface's dialog role all belong to
/// [`gpui_kit::base::Popover`]. This type owns the Fluent surface: its
/// colours, padding, elevation, arrow and entrance.
///
/// The open state lives in Base, keyed by the popover's id. Pass
/// [`open`](Self::open) to control it and [`on_open_change`](Self::on_open_change)
/// to hear what it would like next.
///
/// ```ignore
/// Popover::new("filters")
///     .trigger(Button::new("filters-button").label("Filters"))
///     .with_arrow(true)
///     .accessibility_label("Filters")
///     .child(Checkbox::new("unread").label("Unread only"))
/// ```
#[derive(IntoElement)]
#[must_use]
pub struct Popover {
    id: ElementId,
    trigger: Option<TriggerBuilder>,
    trigger_limits: TriggerLimits,
    children: SmallVec<[AnyElement; 2]>,
    appearance: PopoverAppearance,
    size: FluentSize,
    placement: SurfacePlacement,
    arrow: bool,
    open: Option<bool>,
    default_open: bool,
    trap_focus: bool,
    overlay_closable: bool,
    label: Option<SharedString>,
    on_open_change: Option<OpenChangeHandler>,
    style: StyleRefinement,
}

impl Popover {
    /// A closed popover with no trigger and nothing on its surface.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            trigger: None,
            trigger_limits: TriggerLimits::default(),
            children: SmallVec::new(),
            appearance: PopoverAppearance::default(),
            size: FluentSize::default(),
            placement: SurfacePlacement::default(),
            arrow: false,
            open: None,
            default_open: false,
            trap_focus: false,
            overlay_closable: true,
            label: None,
            on_open_change: None,
            style: StyleRefinement::default(),
        }
    }

    /// Sets the element that opens the popover, usually a `Button`.
    ///
    /// Base marks it as expanded while the popover is open, through
    /// [`Selectable::open`]. A trigger with a pixel/rem `min_w` or `max_w`,
    /// `max_w_full()`, or `overflow_hidden()` shrinks in a row or column as
    /// it does without a popover.
    pub fn trigger<T>(mut self, mut trigger: T) -> Self
    where
        T: Selectable + IntoElement + 'static,
    {
        self.trigger_limits = selectable_trigger_limits(&mut trigger);
        self.trigger = Some(trigger_builder(trigger));
        self
    }

    /// Sets how the surface is coloured.
    pub fn with_appearance(mut self, appearance: PopoverAppearance) -> Self {
        self.appearance = appearance;
        self
    }

    /// The brand-coloured surface.
    pub fn brand(self) -> Self {
        self.with_appearance(PopoverAppearance::Brand)
    }

    /// The static dark surface.
    pub fn inverted(self) -> Self {
        self.with_appearance(PopoverAppearance::Inverted)
    }

    /// How the surface is coloured.
    pub fn appearance(&self) -> PopoverAppearance {
        self.appearance
    }

    /// Sets the side of the trigger the surface opens on. The default is
    /// [`SurfacePlacement::Above`].
    ///
    /// Base keeps the surface inside the window by sliding it along that
    /// side; it does not move it to the opposite one.
    pub fn with_placement(mut self, placement: SurfacePlacement) -> Self {
        self.placement = placement;
        self
    }

    /// The side of the trigger the surface opens on.
    pub fn placement(&self) -> SurfacePlacement {
        self.placement
    }

    /// Whether the surface has an arrow pointing at the trigger. The default
    /// is `false`.
    pub fn with_arrow(mut self, arrow: bool) -> Self {
        self.arrow = arrow;
        self
    }

    /// Whether the surface has an arrow.
    pub fn has_arrow(&self) -> bool {
        self.arrow
    }

    /// Controls whether the popover is open.
    ///
    /// A controlled popover still reports every change it would like through
    /// [`on_open_change`](Self::on_open_change); the caller decides.
    pub fn open(mut self, open: bool) -> Self {
        self.open = Some(open);
        self
    }

    /// Whether an uncontrolled popover starts open.
    pub fn default_open(mut self, open: bool) -> Self {
        self.default_open = open;
        self
    }

    /// Keeps Tab and Shift-Tab inside the surface while it is open. The
    /// default is `false`: Tab leaves the surface for the page.
    pub fn trap_focus(mut self, trap: bool) -> Self {
        self.trap_focus = trap;
        self
    }

    /// Whether Tab is kept inside the surface.
    pub fn is_focus_trapped(&self) -> bool {
        self.trap_focus
    }

    /// Whether a press outside the surface closes it. The default is `true`.
    pub fn overlay_closable(mut self, closable: bool) -> Self {
        self.overlay_closable = closable;
        self
    }

    /// Whether a press outside the surface closes it.
    pub fn is_overlay_closable(&self) -> bool {
        self.overlay_closable
    }

    /// Names the surface for assistive technology.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Called with the open state the popover would like next: `true` when
    /// its trigger is activated, `false` on Escape, on a press outside, and
    /// when the trigger is activated again.
    pub fn on_open_change(
        mut self,
        handler: impl Fn(&bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_open_change = Some(Rc::new(handler));
        self
    }
}

impl Sizable for Popover {
    fn with_size(mut self, size: FluentSize) -> Self {
        self.size = size;
        self
    }
}

impl Styled for Popover {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl ParentElement for Popover {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

/// A popover's resolved presentation.
struct Resolved {
    shape: SurfaceShape,
    foreground: Hsla,
    padding: Pixels,
    /// How far the surface is from its trigger.
    gap: Pixels,
    text_size: Pixels,
    line_height: Pixels,
    font_family: SharedString,
    font_features: FontFeatures,
}

impl Resolved {
    fn new(
        theme: &FluentTheme,
        appearance: PopoverAppearance,
        size: FluentSize,
        position: SurfacePlacement,
        arrow: bool,
    ) -> Self {
        let c = &theme.colors;
        let (fill, foreground) = match appearance {
            PopoverAppearance::Default => (c.neutral_background_1, c.neutral_foreground_1),
            PopoverAppearance::Brand => (c.brand_background, c.neutral_foreground_on_brand),
            PopoverAppearance::Inverted => (
                c.neutral_background_static,
                c.neutral_foreground_static_inverted,
            ),
        };
        let padding = match size {
            FluentSize::Small => theme.spacing.horizontal.m,
            FluentSize::Medium => theme.spacing.horizontal.l,
            FluentSize::Large => theme.spacing.horizontal.xl,
        };
        let arrow = arrow.then_some(match size {
            FluentSize::Small => ARROW_HEIGHT_SMALL,
            FluentSize::Medium | FluentSize::Large => ARROW_HEIGHT_MEDIUM,
        });
        let text = theme.typography.body_1;
        Self {
            shape: SurfaceShape {
                position,
                arrow,
                fill,
                stroke: c.transparent_stroke,
                stroke_width: theme.stroke.thin,
                radius: theme.radius.medium,
                tip_radius: theme.radius.small,
                shadow: theme.shadows.shadow_16.clone(),
            },
            foreground,
            padding,
            // A surface without an arrow touches its trigger; one with an
            // arrow stands off by the arrow's height.
            gap: arrow.unwrap_or(px(0.)),
            text_size: text.size,
            line_height: text.line_height,
            font_family: theme.font_family.clone(),
            font_features: theme.font_features.clone(),
        }
    }
}

/// Resolves a logical [`SurfacePlacement`] (`Before`/`After`) to the physical
/// side of the trigger under the current [`LayoutDirection`].
pub(crate) fn physical_placement(position: SurfacePlacement, cx: &App) -> SurfacePlacement {
    if LayoutDirection::global(cx).is_rtl() {
        match position {
            SurfacePlacement::Before => SurfacePlacement::After,
            SurfacePlacement::After => SurfacePlacement::Before,
            other => other,
        }
    } else {
        position
    }
}

impl RenderOnce for Popover {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        // Closed while a modal dialog it does not host is open over it.
        let blocked = crate::popover::is_popup_blocked_by_modal(&self.id, window, cx);
        let host_id = self.id.clone();
        let physical = physical_placement(self.placement, cx);
        let style = Resolved::new(
            cx.fluent(),
            self.appearance,
            self.size,
            physical,
            self.arrow,
        );
        // Base anchors a corner or an edge of the popup to the trigger and
        // flips horizontal anchors itself under RTL: the popup's bottom edge
        // for a surface above it, and so on round.
        let anchor = match self.placement {
            SurfacePlacement::Above => Anchor::BottomCenter,
            SurfacePlacement::Below => Anchor::TopCenter,
            SurfacePlacement::Before => Anchor::RightCenter,
            SurfacePlacement::After => Anchor::LeftCenter,
        };
        let trap_focus = self.trap_focus;
        let label = self.label;
        let children = self.children;
        let refinement = self.style;
        let entrance_id = self.id.clone();
        // Where the trigger is in the tab order, for Tab out of the
        // surface in a row of a list or a cell of a grid.
        let (opener, marker) =
            crate::row::focus::Opener::after_trigger(self.id.clone(), window, cx);

        let popover = gpui_kit::base::Popover::new(self.id)
            .anchor(anchor)
            .offset(style.gap)
            .default_open(self.default_open && !blocked)
            .overlay_closable(self.overlay_closable)
            .when_some(
                if blocked { Some(false) } else { self.open },
                |this, open| this.open(open),
            )
            .when_some(self.on_open_change, |this, handler| {
                this.on_open_change(move |open, window, cx| handler(open, window, cx))
            })
            .content(move |state, _, cx| {
                let focus_handle = gpui_kit::Focusable::focus_handle(state, cx);
                let body = div()
                    .id(part::SURFACE)
                    // Base's own node is the dialog, and it cannot be given a
                    // name, so the name is a group's directly inside it.
                    .when_some(label, |this, label| {
                        this.role(Role::Group).aria_label(label)
                    })
                    .test_support()
                    .p(style.padding)
                    .rounded(style.shape.radius)
                    .border(style.shape.stroke_width)
                    .border_color(border_on(style.shape.fill, style.shape.stroke))
                    .bg(style.shape.fill)
                    .text_color(style.foreground)
                    .text_size(style.text_size)
                    .line_height(style.line_height)
                    .font_family(style.font_family.clone())
                    .font_features(style.font_features.clone())
                    .refine_style(&refinement);
                let surface = elevated(style.shape.clone(), part::ARROW, body, children);
                let surface = opener.popup(surface, &focus_handle);
                let surface = entrance(surface, entrance_id, physical, cx);
                let surface = if trap_focus {
                    div()
                        .focus_trap("fluent-popover-trap", &focus_handle)
                        .child(surface)
                        .into_any_element()
                } else {
                    surface
                };
                crate::layer::in_base_popup(
                    AccessKeySurface::new(&focus_handle, surface)
                        .with_reach(AccessKeyReach::trapping(trap_focus)),
                )
            });
        let popover = match self.trigger {
            Some(trigger) => popover.trigger_with(trigger),
            None => popover,
        };
        let popover = self.trigger_limits.apply(popover, window, cx);
        // Base's Popover anchors its surface to its own box, which a block
        // parent would stretch to its width, and the trigger with it. In a
        // row of its own the popover is as wide as its trigger and no wider,
        // so a surface is centred on the trigger and not on the parent.
        // The row carries the popover's id, so that a dialog drawn in the
        // surface is known to be inside this popover.
        self.trigger_limits
            .apply(div().id(host_id).flex().items_start(), window, cx)
            .child(popover)
            .child(marker)
    }
}
