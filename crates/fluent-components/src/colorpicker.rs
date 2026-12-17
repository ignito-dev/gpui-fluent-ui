//! Fluent 2's ColorPicker: a colour chosen on a square of saturation and
//! brightness and on rails of hue, of one channel, and of opacity.
//!
//! Fluent offers four components over one HSV colour, and so does this
//! module:
//!
//! - [`ColorArea`]: the square. Across is saturation, up is brightness
//!   (HSV's value), over the colour's hue; a round thumb marks the colour.
//! - [`ColorSlider`]: a rail of hues, or of the colour with one channel,
//!   saturation or value, running from none to full.
//! - [`AlphaSlider`]: a rail from transparent to the colour over a checker
//!   pattern, or the other way round with `transparency`.
//! - [`ColorPicker`]: a column of the three, as Fluent's stories compose
//!   it, or of whatever parts are given to it.
//!
//! The colour lives in a [`ColorPickerState`] the application owns, as an
//! HSV colour with alpha ([`HsvColor`]), which is what Fluent keeps. An HSL
//! colour cannot be the store: at black or white HSL has no saturation to
//! keep, and the area's thumb would jump to the side when the brightness
//! reaches nought. Every part reads the colour from the state and writes the
//! colour a person picks back to it, emits [`ColorPickerEvent::Change`] from
//! it, and calls its own `on_change`.
//!
//! The two sliders stand on Base's slider (`gpui_kit::base::slider`): focus,
//! the keys (arrows a step, Page Up and Page Down ten, Home and End to the
//! ends), the pointer, and the role, value, range and orientation they
//! announce. Base has nothing that moves two values with one thumb, so the
//! area is written here, as Fluent writes it: a press or a drag sets both
//! values, Left and Right move the saturation a hundredth and Up and Down
//! the brightness, whatever modifier is held, and Home, End, Page Up and
//! Page Down do to the focused axis what they do to a range input. To
//! assistive technology the area is two sliders, as Fluent's two hidden
//! range inputs are: a horizontal one for the saturation and a vertical one
//! for the brightness, each from 0 to 100. The horizontal one takes the tab
//! stop until Up or Down is pressed, and the vertical one after, as Fluent
//! moves `tabIndex`; a press does not focus the area, since Fluent's
//! `pointerdown` handler prevents it.
//!
//! # Drawing
//!
//! Every surface that is a gradient (the area's three layers, the hue rail's
//! seven stops, a channel rail, the alpha rail over its checker) is
//! rasterised from SVG by GPUI's SVG renderer and painted as an image, not
//! drawn with GPUI's `linear_gradient`. GPUI's Linux renderer mixes a
//! gradient's stops as if they were linear light (gpui-pre-wgpu 0.3.16
//! `src/shaders.wgsl:411-413`, see `known-differences/swatchpicker.txt`),
//! where CSS mixes them in sRGB; the SVG renderer mixes them as CSS does on
//! every platform. A thumb's rings and fills are rasterised the same way,
//! over GPUI's shadow: GPUI antialiases a quad's border by its distance from
//! each edge, which covers the pixels a one-pixel ring crosses at 45° by a
//! third more than Skia does.
//!
//! Each picture is kept, per window, by what it depends on and its size in
//! device pixels (see `Surface` and `SurfaceKey`): the area by its hue
//! alone, a channel rail by its two end colours and its direction, the alpha
//! rail by the opaque colour and its direction, the hue rail by its
//! direction, a thumb by its colours and ring widths. So a change of
//! saturation or brightness draws no surface again but the channel rail of
//! the other channel and the alpha rail (whose colour it is), and the
//! thumbs filled with the colour, each a 22px disc; a change of hue draws
//! the area and every rail but the hue rail; a change of alpha draws the
//! alpha thumb alone. A picture shown before is not drawn again while it is
//! kept: the 96 painted last in each window are, and an older one is given
//! back to the window's atlas.

use std::fmt::Write as _;
use std::rc::Rc;
use std::sync::Arc;

use fluent_theme::{ActiveFluentTheme as _, FluentTheme};
use gpui_kit::base::slider::{SliderEvent, SliderState};
use gpui_kit::base::{
    ElementExt as _, LayoutDirection, SliderIndicator, SliderTrack, StyledExt as _,
    TestSupportExt as _,
};
use gpui_kit::{
    AccessibleAction, AnyElement, App, AppContext as _, Axis, Bounds, BoxShadow, Context, Corners,
    DevicePixels, ElementId, Empty, Entity, EntityId, EventEmitter, FocusHandle, Global, Hsla,
    InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent, Orientation,
    ParentElement, Pixels, Point, Render, RenderImage, RenderOnce, Rgba, Role, SharedString,
    StatefulInteractiveElement as _, StyleRefinement, Styled, Subscription, SvgSize, Window,
    WindowId, accesskit::ActionData, canvas, div, point, prelude::FluentBuilder as _, px, relative,
    size,
};
use smallvec::SmallVec;

use crate::focus::{is_focus_visible, outline};
use crate::raster::paint_outer_box_shadow;
use crate::slider::Geometry;
use crate::{FluentSize, Sizable};

/// The element ids of the parts, below each component's own id.
///
/// With `test-support` each part is observed under its id, so a UI test or
/// the reference suite can find the box it was laid out at. The names are
/// those of `reference/cases/colorpicker.md`.
pub mod part {
    /// The area's thumb.
    pub const AREA_THUMB: &str = "area-thumb";
    /// The area's horizontal slider, the saturation, to assistive technology.
    pub const AREA_X: &str = "area-x";
    /// The area's vertical slider, the brightness.
    pub const AREA_Y: &str = "area-y";
    /// A slider's rail: the hue or channel gradient, or the alpha rail with
    /// its border.
    pub const RAIL: &str = "rail";
    /// A slider's thumb.
    pub const THUMB: &str = "thumb";
    /// A [`ColorPicker`](super::ColorPicker)'s own area.
    pub const AREA: &str = "area";
    /// A picker's own hue slider.
    pub const HUE: &str = "hue";
    /// A picker's own alpha slider.
    pub const ALPHA: &str = "alpha";
}

/// A horizontal slider's shortest width: Fluent's `min-width`.
const SLIDER_MIN_WIDTH: Pixels = px(200.);

/// A vertical slider's height: Fluent's `min-height`.
const SLIDER_MIN_HEIGHT: Pixels = px(280.);

/// The area's side: Fluent's `min-width` and `min-height` of 300px.
const AREA_SIDE: Pixels = px(300.);
/// Keep the area in proportion to the slider thumb (16px instead of 20px).
const SMALL_AREA_SIDE: Pixels = px(240.);

/// The checker under the alpha rail: Fluent's
/// `transparent-pattern.png`, a 10px tile with a 5px square of `#eaeaea`
/// in its top-left and bottom-right quarters, transparent elsewhere.
const CHECKER_TILE: f32 = 10.;
const CHECKER_COLOR: &str = "#eaeaea";

/// How many rasterised surfaces a window keeps.
///
/// A picker shows three, and a page of pickers a few dozen; keeping more
/// than are on screen means scrolling back draws none of them again.
const CACHED_SURFACES: usize = 96;

/// A colour as hue, saturation, value (brightness) and alpha: Fluent's
/// `HsvColor`.
///
/// `h` is in degrees, 0 to 360; `s`, `v` and `a` are from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HsvColor {
    /// The hue, in degrees from 0 to 360.
    pub h: f32,
    /// The saturation, from 0 to 1.
    pub s: f32,
    /// The value, or brightness, from 0 to 1.
    pub v: f32,
    /// The alpha, from 0 (transparent) to 1.
    pub a: f32,
}

impl HsvColor {
    /// A colour from its hue in degrees and its saturation, value and alpha
    /// from 0 to 1.
    pub fn new(h: f32, s: f32, v: f32, a: f32) -> Self {
        Self { h, s, v, a }
    }

    /// The same colour as HSL, as Fluent's `createHslColor` converts it.
    pub fn to_hsla(self) -> Hsla {
        let l = self.v * (1. - self.s / 2.);
        let s = if l <= 0. || l >= 1. {
            0.
        } else {
            (self.v - l) / l.min(1. - l)
        };
        Hsla {
            h: (self.h / 360.).rem_euclid(1.),
            s: s.clamp(0., 1.),
            l: l.clamp(0., 1.),
            a: self.a.clamp(0., 1.),
        }
    }

    /// The same colour as RGB.
    pub fn to_rgba(self) -> Rgba {
        let [r, g, b] = rgb(self);
        Rgba {
            r,
            g,
            b,
            a: self.a.clamp(0., 1.),
        }
    }

    /// The colour with a different alpha.
    #[must_use]
    pub fn with_alpha(self, a: f32) -> Self {
        Self { a, ..self }
    }
}

/// White, Fluent's `INITIAL_COLOR_HSV`.
impl Default for HsvColor {
    fn default() -> Self {
        Self::new(0., 0., 1., 1.)
    }
}

impl From<Hsla> for HsvColor {
    fn from(color: Hsla) -> Self {
        let v = color.l + color.s * color.l.min(1. - color.l);
        let s = if v <= 0. { 0. } else { 2. * (1. - color.l / v) };
        Self::new(color.h * 360., s.clamp(0., 1.), v.clamp(0., 1.), color.a)
    }
}

impl From<HsvColor> for Hsla {
    fn from(color: HsvColor) -> Self {
        color.to_hsla()
    }
}

impl From<Rgba> for HsvColor {
    fn from(color: Rgba) -> Self {
        let max = color.r.max(color.g).max(color.b);
        let min = color.r.min(color.g).min(color.b);
        let delta = max - min;
        let h = if delta <= 0. {
            0.
        } else if max == color.r {
            60. * ((color.g - color.b) / delta).rem_euclid(6.)
        } else if max == color.g {
            60. * ((color.b - color.r) / delta + 2.)
        } else {
            60. * ((color.r - color.g) / delta + 4.)
        };
        let s = if max <= 0. { 0. } else { delta / max };
        Self::new(h, s, max, color.a)
    }
}

/// The colour's red, green and blue, from 0 to 1, by the usual HSV
/// formula.
fn rgb(color: HsvColor) -> [f32; 3] {
    let h = (color.h / 60.).rem_euclid(6.);
    let s = color.s.clamp(0., 1.);
    let v = color.v.clamp(0., 1.);
    let c = v * s;
    let x = c * (1. - ((h % 2.) - 1.).abs());
    let (r, g, b) = match h as u32 {
        0 => (c, x, 0.),
        1 => (x, c, 0.),
        2 => (0., c, x),
        3 => (0., x, c),
        4 => (x, 0., c),
        _ => (c, 0., x),
    };
    let m = v - c;
    [r + m, g + m, b + m]
}

/// The colour's red, green and blue in 8 bits, as a browser resolves a CSS
/// colour: what a rasterised surface is kept by.
fn rgb8(color: HsvColor) -> [u8; 3] {
    rgb(color).map(|channel| (channel * 255.).round().clamp(0., 255.) as u8)
}

/// The colour as Fluent's `createHslColorString` writes it for CSS: HSL
/// with the saturation and lightness rounded to a hundredth of a percent.
/// The area's thumb, a channel slider's thumb and a channel rail's two ends
/// are this colour; the rounding moves a channel by up to a level.
fn fluent_hsla(color: HsvColor) -> Hsla {
    let hsla = color.to_hsla();
    let round = |value: f32| (value * 10_000.).round() / 10_000.;
    Hsla {
        s: round(hsla.s),
        l: round(hsla.l),
        ..hsla
    }
}

/// An HSL colour's red, green and blue in 8 bits.
fn hsla_rgb8(color: Hsla) -> [u8; 3] {
    let Rgba { r, g, b, .. } = Rgba::from(color);
    [r, g, b].map(|channel| (channel * 255.).round().clamp(0., 255.) as u8)
}

/// What a [`ColorPickerState`] emits.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub enum ColorPickerEvent {
    /// A person picked a colour with one of the parts, which the state now
    /// holds.
    Change(HsvColor),
}

/// The colour a picker and its parts show and change.
///
/// Create it with `cx.new(|_| ColorPickerState::new(color))`, keep the
/// entity, and give it to each part. A part writes the colour a person picks
/// to it and emits [`ColorPickerEvent::Change`]; [`set_color`] changes it
/// from the application and emits nothing.
///
/// [`set_color`]: ColorPickerState::set_color
pub struct ColorPickerState {
    color: HsvColor,
}

impl ColorPickerState {
    /// A state holding `color`: an [`HsvColor`], or anything that converts
    /// to one, such as an `Hsla` or an `Rgba`.
    pub fn new(color: impl Into<HsvColor>) -> Self {
        Self {
            color: color.into(),
        }
    }

    /// The colour.
    pub fn color(&self) -> HsvColor {
        self.color
    }

    /// Changes the colour, and the parts with it, without emitting an event.
    pub fn set_color(&mut self, color: impl Into<HsvColor>, cx: &mut Context<Self>) {
        self.color = color.into();
        cx.notify();
    }

    /// The colour a person picked: stored, then announced.
    fn pick(&mut self, color: HsvColor, cx: &mut Context<Self>) {
        if color == self.color {
            return;
        }
        self.color = color;
        cx.emit(ColorPickerEvent::Change(color));
        cx.notify();
    }
}

impl EventEmitter<ColorPickerEvent> for ColorPickerState {}

/// The corners of the area and the rails: Fluent's `shape`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ColorPickerShape {
    /// `radius.medium` corners, the default.
    #[default]
    Rounded,
    /// Square corners.
    Square,
}

impl ColorPickerShape {
    fn radius(self, theme: &FluentTheme) -> Pixels {
        match self {
            Self::Rounded => theme.radius.medium,
            Self::Square => theme.radius.none,
        }
    }
}

/// What a [`ColorSlider`] changes: Fluent's `channel`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ColorChannel {
    /// The hue, from 0 to 360 degrees, on a rail of every hue. The default.
    #[default]
    Hue,
    /// The saturation, from 0 to 100, on a rail from the colour without
    /// saturation to the colour at full saturation.
    Saturation,
    /// The value (brightness), from 0 to 100, on a rail from black to the
    /// colour at full brightness.
    Value,
}

/// A colour change handler: the colour picked, the window, the app.
type ChangeHandler = Rc<dyn Fn(&HsvColor, &mut Window, &mut App)>;

/// Calls `handler`, if any, with the colour a part just stored.
fn notify_change(
    handler: Option<&ChangeHandler>,
    color: &HsvColor,
    window: &mut Window,
    cx: &mut App,
) {
    if let Some(handler) = handler {
        handler(color, window, cx);
    }
}

/// The element id of a part's piece of state, under the part's own id.
fn state_id(scope: &ElementId, name: &'static str) -> ElementId {
    ElementId::NamedChild(Arc::new(scope.clone()), name.into())
}

/// A Fluent 2 colour area: saturation across and brightness up, over the
/// colour's hue, with a round thumb at the colour.
///
/// ```ignore
/// ColorArea::new("area", &self.color)
///     .x_accessibility_label("Saturation")
///     .y_accessibility_label("Brightness")
/// ```
#[derive(IntoElement)]
#[must_use]
pub struct ColorArea {
    id: ElementId,
    size: Option<FluentSize>,
    state: Entity<ColorPickerState>,
    shape: ColorPickerShape,
    x_label: Option<SharedString>,
    y_label: Option<SharedString>,
    value_text: Option<SharedString>,
    on_change: Option<ChangeHandler>,
    tab_index: isize,
    tab_stop: bool,
    style: StyleRefinement,
}

impl ColorArea {
    /// An area over `state`'s colour.
    pub fn new(id: impl Into<ElementId>, state: &Entity<ColorPickerState>) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            size: None,
            shape: ColorPickerShape::default(),
            x_label: None,
            y_label: None,
            value_text: None,
            on_change: None,
            tab_index: 0,
            tab_stop: true,
            style: StyleRefinement::default(),
        }
    }

    /// The explicit size, or `None` to follow the application density.
    pub fn size(&self) -> Option<FluentSize> {
        self.size
    }

    /// Sets the corners: rounded, the default, or square.
    pub fn with_shape(mut self, shape: ColorPickerShape) -> Self {
        self.shape = shape;
        self
    }

    /// The corners.
    pub fn shape(&self) -> ColorPickerShape {
        self.shape
    }

    /// Names the horizontal slider, the saturation, for assistive
    /// technology: Fluent's `inputX` `aria-label`.
    pub fn x_accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.x_label = Some(label.into());
        self
    }

    /// Names the vertical slider, the brightness: Fluent's `inputY`
    /// `aria-label`.
    pub fn y_accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.y_label = Some(label.into());
        self
    }

    /// Sets the text both sliders announce as their value in place of the
    /// number: Fluent's `aria-valuetext`, which its stories give both
    /// inputs.
    pub fn accessibility_value_text(mut self, text: impl Into<SharedString>) -> Self {
        self.value_text = Some(text.into());
        self
    }

    /// Called with the colour a person picks, after the state holds it.
    pub fn on_change(
        mut self,
        handler: impl Fn(&HsvColor, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    /// Sets the focus traversal index of the slider that takes the tab stop.
    pub fn tab_index(mut self, tab_index: isize) -> Self {
        self.tab_index = tab_index;
        self
    }

    /// Sets whether Tab stops on the area.
    pub fn tab_stop(mut self, tab_stop: bool) -> Self {
        self.tab_stop = tab_stop;
        self
    }
}

impl Sizable for ColorArea {
    fn with_size(mut self, size: FluentSize) -> Self {
        self.size = Some(size);
        self
    }
}

impl Styled for ColorArea {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// What an area remembers between frames.
#[derive(Default)]
struct AreaMemory {
    /// Where the area was laid out, for a press.
    bounds: Bounds<Pixels>,
    /// The axis the last arrow key moved, which takes the tab stop.
    active: Option<Axis>,
}

/// The drag of an area's thumb, by the area's memory.
#[derive(Clone)]
struct AreaDrag(EntityId);

impl Render for AreaDrag {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Empty
    }
}

/// Fluent's `getCoordinates`: the point's place across and up the area's
/// box, each rounded to a hundredth and kept from 0 to 1.
fn area_point(bounds: Bounds<Pixels>, position: Point<Pixels>) -> (f32, f32) {
    let round = |value: f32| ((value * 100.).round() / 100.).clamp(0., 1.);
    let width = f32::from(bounds.size.width).max(1.);
    let height = f32::from(bounds.size.height).max(1.);
    (
        round(f32::from(position.x - bounds.left()) / width),
        round(1. - f32::from(position.y - bounds.top()) / height),
    )
}

/// The colour with the area's axis `axis` set to `value`, from 0 to 1.
fn with_axis(color: HsvColor, axis: Axis, value: f32) -> HsvColor {
    let value = value.clamp(0., 1.);
    match axis {
        Axis::Horizontal => HsvColor { s: value, ..color },
        Axis::Vertical => HsvColor { v: value, ..color },
    }
}

/// The area's axis `axis` of `color`, from 0 to 1.
fn axis_of(color: HsvColor, axis: Axis) -> f32 {
    match axis {
        Axis::Horizontal => color.s,
        Axis::Vertical => color.v,
    }
}

/// The colour an area key asks for, and whether it was an arrow, with the
/// axis it moved; `None` for any other key.
///
/// The arrows are Fluent's own handler: a hundredth of the saturation or
/// the brightness, with or without a modifier. Home, End, Page Up and Page
/// Down are left by Fluent to the focused range input, which goes to 0 or
/// 100 or moves by a tenth of its range from its whole-number value.
fn area_key(key: &str, color: HsvColor, focused: Axis) -> Option<(HsvColor, Option<Axis>)> {
    let arrow = |axis: Axis, delta: f32| {
        Some((
            with_axis(color, axis, axis_of(color, axis) + delta / 100.),
            Some(axis),
        ))
    };
    let native = |target: f32| {
        Some((
            with_axis(color, focused, target.clamp(0., 100.) / 100.),
            None,
        ))
    };
    let current = (axis_of(color, focused) * 100.).round();
    match key {
        "up" => arrow(Axis::Vertical, 1.),
        "down" => arrow(Axis::Vertical, -1.),
        "left" => arrow(Axis::Horizontal, -1.),
        "right" => arrow(Axis::Horizontal, 1.),
        "home" => native(0.),
        "end" => native(100.),
        "pageup" => native(current + 10.),
        "pagedown" => native(current - 10.),
        _ => None,
    }
}

impl RenderOnce for ColorArea {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let color = self.state.read(cx).color();
        let memory =
            window.use_keyed_state(state_id(&self.id, "fluent-area-memory"), cx, |_, _| {
                AreaMemory::default()
            });
        let handles: [FocusHandle; 2] = ["fluent-area-x", "fluent-area-y"].map(|name| {
            window
                .use_keyed_state(state_id(&self.id, name), cx, |_, cx| cx.focus_handle())
                .read(cx)
                .clone()
        });
        let [handle_x, handle_y] = handles;
        let active = memory.read(cx).active;
        let focus_visible =
            is_focus_visible(&handle_x, window) || is_focus_visible(&handle_y, window);

        let theme = cx.fluent();
        let tier = crate::size::resolve_control_size(self.size, cx);
        let thumb_edge = Geometry::of(tier).thumb;
        let (side, margin) = if tier == FluentSize::Small {
            (SMALL_AREA_SIDE, theme.spacing.vertical.xs)
        } else {
            (AREA_SIDE, theme.spacing.vertical.s_nudge)
        };
        // Fluent puts the thumb at the whole percentage of each axis.
        let x = (color.s.clamp(0., 1.) * 100.).round() / 100.;
        let y = (color.v.clamp(0., 1.) * 100.).round() / 100.;
        let radius = self.shape.radius(theme);
        let border = theme.stroke.thin;
        let hue = rgb8(HsvColor::new(color.h, 1., 1., 1.));

        let surface = canvas(
            |_, _, _| {},
            move |bounds, _, window, cx| {
                paint_surface(bounds, Surface::Area { hue }, border, radius, window, cx)
            },
        )
        .absolute()
        .size_full();
        let frame = div()
            .absolute()
            .inset_0()
            .border(border)
            .border_color(theme.colors.neutral_stroke_1)
            .rounded(radius);

        let picked = {
            let state = self.state.clone();
            let on_change = self.on_change.clone();
            move |next: HsvColor, window: &mut Window, cx: &mut App| {
                state.update(cx, |state, cx| state.pick(next, cx));
                notify_change(on_change.as_ref(), &next, window, cx);
            }
        };
        let picked = Rc::new(picked);

        let slider_node = |axis: Axis, handle: &FocusHandle, label: Option<SharedString>| {
            let value = (axis_of(color, axis).clamp(0., 1.) * 100.).round();
            let takes_stop = match axis {
                Axis::Horizontal => active != Some(Axis::Vertical),
                Axis::Vertical => active == Some(Axis::Vertical),
            };
            let step = {
                let state = self.state.clone();
                let picked = picked.clone();
                move |delta: f32, window: &mut Window, cx: &mut App| {
                    let color = state.read(cx).color();
                    let current = (axis_of(color, axis) * 100.).round();
                    picked(with_axis(color, axis, (current + delta) / 100.), window, cx);
                }
            };
            let step = Rc::new(step);
            let axis_element = div()
                .id(match axis {
                    Axis::Horizontal => part::AREA_X,
                    Axis::Vertical => part::AREA_Y,
                })
                .test_support()
                .absolute()
                .inset_0()
                .track_focus(
                    &handle
                        .clone()
                        .tab_index(self.tab_index)
                        .tab_stop(self.tab_stop && takes_stop),
                );
            #[cfg(feature = "dialog")]
            let axis_element =
                axis_element.on_key_down(crate::dialog::yield_default_action_for(handle.clone()));
            axis_element
                .role(Role::Slider)
                .when_some(label, |this, label| this.aria_label(label))
                .when_some(self.value_text.clone(), |this, text| this.aria_value(text))
                .aria_numeric_value(value as f64)
                .aria_min_numeric_value(0.)
                .aria_max_numeric_value(100.)
                .aria_numeric_value_step(1.)
                .aria_orientation(match axis {
                    Axis::Horizontal => Orientation::Horizontal,
                    Axis::Vertical => Orientation::Vertical,
                })
                .on_a11y_action(AccessibleAction::Increment, {
                    let step = step.clone();
                    move |_, window, cx| step(1., window, cx)
                })
                .on_a11y_action(AccessibleAction::Decrement, {
                    let step = step.clone();
                    move |_, window, cx| step(-1., window, cx)
                })
                .on_a11y_action(AccessibleAction::SetValue, {
                    let state = self.state.clone();
                    let picked = picked.clone();
                    move |data, window, cx| {
                        let Some(ActionData::NumericValue(target)) = data else {
                            return;
                        };
                        if !target.is_finite() {
                            return;
                        }
                        let color = state.read(cx).color();
                        picked(
                            with_axis(color, axis, (*target as f32).round() / 100.),
                            window,
                            cx,
                        );
                    }
                })
        };

        let thumb_look = ThumbLook::of(theme, fluent_hsla(color), None, false, focus_visible);
        let thumb = thumb_element(part::AREA_THUMB, thumb_edge + border * 2., thumb_look);
        // The thumb's place is a share of the box inside the border, as
        // Fluent's `left` and `bottom` are of the area's padding box.
        let travel = div().absolute().inset(border).child(
            div()
                .absolute()
                .left(relative(x))
                .top(relative(1. - y))
                .size_0()
                .child(
                    thumb
                        .absolute()
                        .left(-(thumb_edge / 2. + border))
                        .top(-(thumb_edge / 2. + border)),
                ),
        );

        let on_key = {
            let state = self.state.clone();
            let memory = memory.clone();
            let picked = picked.clone();
            let handle_y = handle_y.clone();
            move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
                let color = state.read(cx).color();
                let focused = if handle_y.is_focused(window) {
                    Axis::Vertical
                } else {
                    Axis::Horizontal
                };
                let Some((next, moved)) = area_key(event.keystroke.key.as_str(), color, focused)
                else {
                    return;
                };
                cx.stop_propagation();
                if let Some(axis) = moved {
                    memory.update(cx, |memory, cx| {
                        if memory.active != Some(axis) {
                            memory.active = Some(axis);
                            cx.notify();
                        }
                    });
                }
                picked(next, window, cx);
            }
        };
        let memory_id = memory.entity_id();
        let pressed = {
            let memory = memory.clone();
            let state = self.state.clone();
            let picked = picked.clone();
            move |event: &MouseDownEvent, window: &mut Window, cx: &mut App| {
                cx.stop_propagation();
                let bounds = memory.read(cx).bounds;
                let (s, v) = area_point(bounds, event.position);
                let color = state.read(cx).color();
                picked(HsvColor { s, v, ..color }, window, cx);
            }
        };
        let dragged = {
            let state = self.state.clone();
            let picked = picked.clone();
            move |event: &gpui_kit::DragMoveEvent<AreaDrag>, window: &mut Window, cx: &mut App| {
                if event.drag(cx).0 != memory_id {
                    return;
                }
                let (s, v) = area_point(event.bounds, event.event.position);
                let color = state.read(cx).color();
                picked(HsvColor { s, v, ..color }, window, cx);
            }
        };

        div()
            .id(self.id.clone())
            .test_support()
            .map(crate::row::block_row_keys)
            .relative()
            .flex_none()
            .size(side)
            .min_w(side)
            .min_h(side)
            .mb(margin)
            .on_key_down(on_key)
            // Fluent's `pointerdown` prevents the default: a press moves the
            // thumb and does not focus the area. Prevented before the
            // sliders inside see the press, it does not move focus to them.
            .capture_any_mouse_down(|event, window, _| {
                if event.button == MouseButton::Left {
                    window.prevent_default();
                }
            })
            .on_mouse_down(MouseButton::Left, pressed)
            .on_drag(AreaDrag(memory_id), |drag, _, _, cx| {
                cx.new(|_| drag.clone())
            })
            .on_drag_move(dragged)
            .on_prepaint({
                let memory = memory.clone();
                move |bounds, _, cx| {
                    if memory.read(cx).bounds != bounds {
                        memory.update(cx, |memory, _| memory.bounds = bounds);
                    }
                }
            })
            .child(surface)
            .child(frame)
            .child(slider_node(Axis::Horizontal, &handle_x, self.x_label))
            .child(slider_node(Axis::Vertical, &handle_y, self.y_label))
            .child(travel)
            .refine_style(&self.style)
    }
}

/// What a slider's rail shows and its value is.
#[derive(Clone, Copy, Debug, PartialEq)]
enum RailKind {
    Channel(ColorChannel),
    Alpha { transparency: bool },
}

impl RailKind {
    /// The largest value: 360 degrees of hue, or 100.
    fn max(self) -> f32 {
        match self {
            Self::Channel(ColorChannel::Hue) => 360.,
            _ => 100.,
        }
    }

    /// The slider's value for `color`, kept in its range.
    fn value_of(self, color: HsvColor) -> f32 {
        let value = match self {
            Self::Channel(ColorChannel::Hue) => color.h,
            Self::Channel(ColorChannel::Saturation) => color.s * 100.,
            Self::Channel(ColorChannel::Value) => color.v * 100.,
            Self::Alpha { transparency } => {
                let alpha = color.a * 100.;
                if transparency { 100. - alpha } else { alpha }
            }
        };
        value.clamp(0., self.max())
    }

    /// `color` with the slider's channel at `value`.
    fn with_value(self, color: HsvColor, value: f32) -> HsvColor {
        let value = value.clamp(0., self.max());
        match self {
            Self::Channel(ColorChannel::Hue) => HsvColor { h: value, ..color },
            Self::Channel(ColorChannel::Saturation) => HsvColor {
                s: value / 100.,
                ..color
            },
            Self::Channel(ColorChannel::Value) => HsvColor {
                v: value / 100.,
                ..color
            },
            Self::Alpha { transparency } => HsvColor {
                a: if transparency { 100. - value } else { value } / 100.,
                ..color
            },
        }
    }
}

/// A slider's link between Base's slider state, which moves by the pointer
/// and the keys, and the colour, which the application holds.
struct SliderLink {
    slider: Entity<SliderState>,
    target: Entity<ColorPickerState>,
    kind: RailKind,
    on_change: Option<ChangeHandler>,
    _subscription: Subscription,
}

impl SliderLink {
    /// Base's slider moved to `value`: the colour follows.
    fn moved(&mut self, value: f32, window: &mut Window, cx: &mut Context<Self>) {
        let color = self.target.read(cx).color();
        let next = self.kind.with_value(color, value);
        if next == color {
            return;
        }
        self.target.update(cx, |state, cx| state.pick(next, cx));
        notify_change(self.on_change.as_ref(), &next, window, cx);
    }
}

/// What a slider draws, by kind and orientation.
struct RailSlider {
    id: ElementId,
    size: Option<FluentSize>,
    state: Entity<ColorPickerState>,
    kind: RailKind,
    axis: Axis,
    shape: ColorPickerShape,
    label: Option<SharedString>,
    on_change: Option<ChangeHandler>,
    focus_handle: Option<FocusHandle>,
    tab_index: isize,
    tab_stop: bool,
    style: StyleRefinement,
}

impl RailSlider {
    fn new(id: ElementId, state: &Entity<ColorPickerState>, kind: RailKind) -> Self {
        Self {
            id,
            state: state.clone(),
            size: None,
            kind,
            axis: Axis::Horizontal,
            shape: ColorPickerShape::default(),
            label: None,
            on_change: None,
            focus_handle: None,
            tab_index: 0,
            tab_stop: true,
            style: StyleRefinement::default(),
        }
    }

    fn render(self, window: &mut Window, cx: &mut App) -> AnyElement {
        let color = self.state.read(cx).color();
        let kind = self.kind;
        let vertical = self.axis == Axis::Vertical;
        let rtl = LayoutDirection::global(cx).is_rtl();
        let wanted = kind.value_of(color);

        let link = window.use_keyed_state(state_id(&self.id, "fluent-color-slider"), cx, {
            let state = self.state.clone();
            move |window, cx| {
                let slider = cx.new(|_| {
                    SliderState::new()
                        .min(0.)
                        .max(kind.max())
                        .step(1.)
                        .default_value(wanted)
                });
                let subscription = cx.subscribe_in(
                    &slider,
                    window,
                    |link: &mut SliderLink, _, event: &SliderEvent, window, cx| {
                        if let SliderEvent::Change(value) = event {
                            link.moved(value.end(), window, cx);
                        }
                    },
                );
                SliderLink {
                    slider,
                    target: state,
                    kind,
                    on_change: None,
                    _subscription: subscription,
                }
            }
        });
        let slider = link.update(cx, |link, _| {
            link.target = self.state.clone();
            link.kind = kind;
            link.on_change = self.on_change.clone();
            link.slider.clone()
        });
        // The colour is the application's: Base's state follows it.
        if (slider.read(cx).value().end() - wanted).abs() > 1e-4 {
            slider.update(cx, |slider, cx| slider.set_value(wanted, window, cx));
        }

        let focus_handle = self.focus_handle.clone().unwrap_or_else(|| {
            window
                .use_keyed_state(
                    state_id(&self.id, "fluent-color-slider-focus"),
                    cx,
                    |_, cx| cx.focus_handle(),
                )
                .read(cx)
                .clone()
        });
        let focus_visible = is_focus_visible(&focus_handle, window);

        let theme = cx.fluent();
        let fraction = wanted / kind.max();
        let radius = self.shape.radius(theme);
        let thin = theme.stroke.thin;
        // A vertical rail runs from the bottom up, and a horizontal one from
        // the right in right-to-left text.
        let along = if vertical || rtl {
            1. - fraction
        } else {
            fraction
        };

        // The rail: a hue or channel gradient filling it, or the alpha
        // gradient over the checker with a border round it, outside the
        // rail's box as Fluent's content-box border is.
        let (surface, border) = match kind {
            RailKind::Channel(ColorChannel::Hue) => (Surface::Hue { vertical }, px(0.)),
            RailKind::Channel(channel) => {
                let at = |level: f32| {
                    let base = HsvColor { a: 1., ..color };
                    hsla_rgb8(fluent_hsla(match channel {
                        ColorChannel::Saturation => HsvColor { s: level, ..base },
                        _ => HsvColor { v: level, ..base },
                    }))
                };
                let toward = toward(vertical, rtl, false);
                (
                    Surface::Channel {
                        low: at(0.),
                        high: at(1.),
                        toward,
                    },
                    px(0.),
                )
            }
            RailKind::Alpha { transparency } => (
                Surface::Alpha {
                    color: rgb8(HsvColor { a: 1., ..color }),
                    toward: toward(vertical, rtl, transparency),
                },
                thin,
            ),
        };
        let rail_box = div()
            .id(part::RAIL)
            .test_support()
            .absolute()
            .inset(-border)
            .rounded(radius)
            .child(
                canvas(
                    |_, _, _| {},
                    move |bounds, _, window, cx| {
                        paint_surface(bounds, surface, border, radius, window, cx)
                    },
                )
                .absolute()
                .size_full(),
            )
            .when(border > px(0.), |this| {
                this.child(
                    div()
                        .absolute()
                        .inset_0()
                        .border(border)
                        .border_color(theme.colors.neutral_stroke_1)
                        .rounded(radius),
                )
            })
            // Fluent's rail has a 1px `colorTransparentStroke` outline, which
            // shows only in high contrast. Chromium rounds an outline's outer
            // edge half its width wider than the radius plus the width: the
            // reference's corner pixels fit a 5.5px arc round a 4px rail.
            .child(outline(
                window,
                px(0.),
                thin,
                theme.colors.transparent_stroke,
                if radius > px(0.) {
                    radius + thin * 1.5
                } else {
                    px(0.)
                },
            ));
        let indicator = SliderIndicator::new(&slider)
            .relative()
            .size_full()
            .child(rail_box);

        let (fill, inner) = match kind {
            RailKind::Channel(ColorChannel::Hue) => {
                (HsvColor::new(wanted, 1., 1., 1.).to_hsla(), None)
            }
            RailKind::Channel(_) => (fluent_hsla(color), None),
            RailKind::Alpha { .. } => (theme.colors.neutral_background_1, Some(color.to_hsla())),
        };
        let look = ThumbLook::of(theme, fill, inner, focus_visible, false);
        let stroke = look.stroke_width;
        // The gradient rail is as thick as the thumb inside its border.
        let geometry = Geometry::of(crate::size::resolve_control_size(self.size, cx));
        let half = geometry.thumb / 2. + stroke;
        let thumb = thumb_element(part::THUMB, half * 2., look).absolute();
        let holder = div()
            .absolute()
            .size_0()
            .map(|this| match vertical {
                true => this.left_0().top(relative(along)),
                false => this.top_0().left(relative(along)),
            })
            .child(match vertical {
                true => thumb.left(-stroke).top(-half),
                false => thumb.top(-stroke).left(-half),
            });

        let lane = SliderTrack::new(&slider)
            .axis(self.axis)
            .relative()
            .flex_none()
            .cursor_pointer()
            .map(|this| match vertical {
                true => this.w(geometry.thumb).h_full(),
                false => this.h(geometry.thumb).w_full(),
            })
            .child(indicator)
            .child(holder);

        let control = gpui_kit::base::Slider::new(&slider)
            .axis(self.axis)
            .track_focus(
                &focus_handle
                    .clone()
                    .tab_index(self.tab_index)
                    .tab_stop(self.tab_stop),
            )
            .when_some(self.label, |this, label| this.accessibility_label(label))
            .relative()
            .size_full()
            .flex()
            .map(|this| match vertical {
                true => this.flex_row().justify_center(),
                false => this.flex_col().justify_center(),
            })
            .child(lane);

        // The slider's own box, which the caller's styles size: Fluent's
        // minimum length and the same height as a Slider of this tier.
        let frame = div()
            .id(self.id)
            .test_support()
            .map(crate::row::block_row_keys);
        #[cfg(feature = "dialog")]
        let frame = frame.on_key_down(crate::dialog::yield_default_action_for(focus_handle));
        frame
            .flex()
            .flex_none()
            .map(|this| match vertical {
                true => this
                    .w(geometry.thumb)
                    .h(SLIDER_MIN_HEIGHT)
                    .min_h(SLIDER_MIN_HEIGHT),
                false => this
                    .w_full()
                    .min_w(SLIDER_MIN_WIDTH)
                    .h(geometry.cross)
                    .min_h(geometry.cross),
            })
            .child(control)
            .refine_style(&self.style)
            .into_any_element()
    }
}

/// Which end of a rail its colour is at: where Fluent's gradient runs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Toward {
    Right,
    Left,
    Top,
    Bottom,
}

/// Where a rail's full colour is: the end of the slider's maximum, or with
/// `reversed` (an alpha slider's `transparency`) its minimum.
fn toward(vertical: bool, rtl: bool, reversed: bool) -> Toward {
    match (vertical, rtl != reversed) {
        (true, false) => Toward::Top,
        (true, true) => Toward::Bottom,
        (false, false) => Toward::Right,
        (false, true) => Toward::Left,
    }
}

/// A Fluent 2 colour slider: the hue, or one channel of the colour, on a
/// rail of its range.
///
/// ```ignore
/// ColorSlider::new("hue", &self.color).accessibility_label("Hue")
/// ColorSlider::new("value", &self.color).with_channel(ColorChannel::Value).vertical()
/// ```
#[derive(IntoElement)]
#[must_use]
pub struct ColorSlider {
    inner: RailSlider,
}

impl ColorSlider {
    /// A horizontal hue slider over `state`'s colour.
    pub fn new(id: impl Into<ElementId>, state: &Entity<ColorPickerState>) -> Self {
        Self {
            inner: RailSlider::new(id.into(), state, RailKind::Channel(ColorChannel::Hue)),
        }
    }

    /// Sets what the slider changes: the hue, the default, the saturation or
    /// the value.
    pub fn with_channel(mut self, channel: ColorChannel) -> Self {
        self.inner.kind = RailKind::Channel(channel);
        self
    }

    /// What the slider changes.
    pub fn channel(&self) -> ColorChannel {
        match self.inner.kind {
            RailKind::Channel(channel) => channel,
            RailKind::Alpha { .. } => ColorChannel::Hue,
        }
    }
}

/// A Fluent 2 alpha slider: the colour's opacity, on a rail from
/// transparent to the colour over a checker pattern.
///
/// ```ignore
/// AlphaSlider::new("alpha", &self.color).accessibility_label("Alpha")
/// ```
#[derive(IntoElement)]
#[must_use]
pub struct AlphaSlider {
    inner: RailSlider,
}

impl AlphaSlider {
    /// A horizontal alpha slider over `state`'s colour.
    pub fn new(id: impl Into<ElementId>, state: &Entity<ColorPickerState>) -> Self {
        Self {
            inner: RailSlider::new(
                id.into(),
                state,
                RailKind::Alpha {
                    transparency: false,
                },
            ),
        }
    }

    /// Turns the slider round to set transparency: full at the minimum and
    /// none at the maximum, Fluent's `transparency`.
    pub fn transparency(mut self, transparency: bool) -> Self {
        self.inner.kind = RailKind::Alpha { transparency };
        self
    }

    /// Whether the slider sets transparency rather than opacity.
    pub fn is_transparency(&self) -> bool {
        matches!(self.inner.kind, RailKind::Alpha { transparency: true })
    }
}

/// The builders the two sliders share.
macro_rules! rail_slider_builders {
    ($type:ty) => {
        impl Sizable for $type {
            fn with_size(mut self, size: FluentSize) -> Self {
                self.inner.size = Some(size);
                self
            }
        }

        impl $type {
            /// The explicit size, or `None` to follow the application density.
            pub fn size(&self) -> Option<FluentSize> {
                self.inner.size
            }

            /// Lays the slider out along `axis`. Horizontal is the default;
            /// a vertical slider's minimum is at the bottom.
            pub fn axis(mut self, axis: Axis) -> Self {
                self.inner.axis = axis;
                self
            }

            /// Lays the slider out vertically, its minimum at the bottom.
            pub fn vertical(self) -> Self {
                self.axis(Axis::Vertical)
            }

            /// Whether the slider is laid out vertically.
            pub fn is_vertical(&self) -> bool {
                self.inner.axis == Axis::Vertical
            }

            /// Sets the rail's corners: rounded, the default, or square.
            pub fn with_shape(mut self, shape: ColorPickerShape) -> Self {
                self.inner.shape = shape;
                self
            }

            /// The rail's corners.
            pub fn shape(&self) -> ColorPickerShape {
                self.inner.shape
            }

            /// Sets the name exposed to accessibility clients.
            pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
                self.inner.label = Some(label.into());
                self
            }

            /// Called with the colour a person picks, after the state holds
            /// it.
            pub fn on_change(
                mut self,
                handler: impl Fn(&HsvColor, &mut Window, &mut App) + 'static,
            ) -> Self {
                self.inner.on_change = Some(Rc::new(handler));
                self
            }

            /// Uses a caller-owned focus handle.
            pub fn track_focus(mut self, handle: &FocusHandle) -> Self {
                self.inner.focus_handle = Some(handle.clone());
                self
            }

            /// Sets the focus traversal index.
            pub fn tab_index(mut self, tab_index: isize) -> Self {
                self.inner.tab_index = tab_index;
                self
            }

            /// Sets whether Tab stops on the slider.
            pub fn tab_stop(mut self, tab_stop: bool) -> Self {
                self.inner.tab_stop = tab_stop;
                self
            }
        }

        impl Styled for $type {
            fn style(&mut self) -> &mut StyleRefinement {
                &mut self.inner.style
            }
        }

        impl RenderOnce for $type {
            fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
                self.inner.render(window, cx)
            }
        }
    };
}

rail_slider_builders!(ColorSlider);
rail_slider_builders!(AlphaSlider);

/// How a thumb is painted.
#[derive(Clone)]
struct ThumbLook {
    /// The thumb's background, under its border: the colour, or for an alpha
    /// slider the page's colour.
    face: Hsla,
    /// The alpha slider's `::before` background: the colour with its alpha,
    /// over the face, inside the border.
    inner: Option<Hsla>,
    /// The border: `colorNeutralForeground4`, or a focused slider's
    /// `colorStrokeFocus2`, or none on a focused area.
    stroke: Hsla,
    stroke_width: Pixels,
    /// The ring inside the border, `colorNeutralBackground1`.
    ring: Hsla,
    ring_width: Pixels,
    /// A focused area's ring, its `::after`, a pixel outside the thumb.
    focus_ring: Option<(Hsla, Pixels)>,
    /// A focused slider's outline, `colorTransparentStroke`.
    outline: Option<(Hsla, Pixels)>,
    shadows: Vec<BoxShadow>,
}

impl ThumbLook {
    /// The look of a thumb filled with `face`, focused as a slider's or as
    /// an area's.
    fn of(
        theme: &FluentTheme,
        face: Hsla,
        inner: Option<Hsla>,
        slider_focus: bool,
        area_focus: bool,
    ) -> Self {
        let c = &theme.colors;
        let thick = theme.stroke.thick;
        let (stroke, stroke_width) = if slider_focus {
            (c.stroke_focus_2, thick)
        } else if area_focus {
            (gpui_kit::transparent_black(), theme.stroke.thin)
        } else {
            (c.neutral_foreground_4, theme.stroke.thin)
        };
        Self {
            face,
            inner,
            stroke,
            stroke_width,
            ring: c.neutral_background_1,
            ring_width: thick,
            focus_ring: area_focus.then_some((c.stroke_focus_2, thick)),
            outline: slider_focus.then_some((c.transparent_stroke, thick)),
            shadows: theme.shadows.shadow_4.clone(),
        }
    }
}

/// A thumb `side` across, its border box, observed under `id` and painted
/// by `look`.
fn thumb_element(id: &'static str, side: Pixels, look: ThumbLook) -> impl IntoElement + Styled {
    div().id(id).test_support().flex_none().size(side).child(
        canvas(
            |_, _, _| {},
            move |bounds, _, window, cx| paint_thumb(bounds, &look, window, cx),
        )
        .absolute()
        .size_full(),
    )
}

/// Paints a thumb whose border box is `bounds`: GPUI's shadow, then the
/// rings and fills rastered from SVG, in CSS's order (the background, the
/// border, the `::before` with its ring, and the area's `::after` ring or
/// the slider's outline on top).
///
/// The rings are rastered, not drawn as GPUI quads: a quad's border is
/// antialiased by its distance from each edge, which covers a pixel that a
/// one-pixel ring crosses at 45° by up to a third more than the ring's
/// share of it. Skia, which Chromium draws with, and the SVG renderer both
/// cover a pixel by the area inside the ring.
fn paint_thumb(bounds: Bounds<Pixels>, look: &ThumbLook, window: &mut Window, cx: &mut App) {
    paint_outer_box_shadow(bounds, bounds.size.width / 2., &look.shadows, window, cx);
    let scale = window.scale_factor();
    let device = |length: Pixels| (f32::from(length) * scale).round().max(1.) as u32;
    let stroke = (look.stroke_width, look.stroke);
    let ring_reach = |(width, color): (Pixels, Hsla)| (color.a > 0.).then_some(width);
    // How far past the border box the rings reach.
    let margin = [
        look.focus_ring.map(|(_, width)| width - look.stroke_width),
        look.outline
            .and_then(|(color, width)| ring_reach((width, color))),
    ]
    .into_iter()
    .flatten()
    .fold(px(0.), Pixels::max);
    let grown = Bounds::new(
        point(bounds.origin.x - margin, bounds.origin.y - margin),
        size(
            bounds.size.width + margin * 2.,
            bounds.size.height + margin * 2.,
        ),
    );
    let body = window.pixel_snap_bounds(grown);
    let width = (f32::from(body.size.width) * scale).round();
    if width < 1. {
        return;
    }
    let surface = Surface::Thumb(ThumbRings {
        side: device(bounds.size.width),
        face: rgba8(look.face),
        inner: look.inner.map(rgba8),
        stroke: (device(stroke.0), rgba8(stroke.1)),
        ring: (device(look.ring_width), rgba8(look.ring)),
        focus_ring: look
            .focus_ring
            .map(|(color, width)| (device(width), rgba8(color))),
        outline: look
            .outline
            .filter(|(color, _)| color.a > 0.)
            .map(|(color, width)| (device(width), rgba8(color))),
    });
    let key = SurfaceKey {
        surface,
        width: width as u32,
        height: width as u32,
        border: 0,
        radius: 0,
    };
    let Some(image) = surface_image(key, scale, window, cx) else {
        return;
    };
    let _ = window.paint_image(body, body, Corners::default(), image, 0, false);
}

/// A colour as 8-bit sRGB with alpha.
fn rgba8(color: Hsla) -> [u8; 4] {
    let Rgba { r, g, b, a } = color.to_rgb();
    [r, g, b, a].map(|channel| (channel.clamp(0., 1.) * 255.).round() as u8)
}

/// A Fluent 2 colour picker: the area, the hue slider and the alpha slider
/// in a column, over one [`ColorPickerState`].
///
/// With no children it draws the three as Fluent's Default story composes
/// them, named as its stories name them ("Saturation", "Brightness", "Hue",
/// "Alpha"). Given children, it is the column alone, with Fluent's gap, and
/// the children are whatever parts the application composes.
///
/// `gpui_fluent_ui::base::ColorPicker` is Base's unstyled popup trigger, a
/// different thing.
///
/// ```ignore
/// let color = cx.new(|_| ColorPickerState::new(HsvColor::new(109., 1., 0.9, 1.)));
/// // in render:
/// ColorPicker::new("fill", &self.color).on_change(cx.listener(Self::fill_changed))
/// ```
#[derive(IntoElement)]
#[must_use]
pub struct ColorPicker {
    id: ElementId,
    size: Option<FluentSize>,
    state: Entity<ColorPickerState>,
    shape: ColorPickerShape,
    alpha: bool,
    on_change: Option<ChangeHandler>,
    children: SmallVec<[AnyElement; 3]>,
    style: StyleRefinement,
}

impl ColorPicker {
    /// A picker over `state`'s colour.
    pub fn new(id: impl Into<ElementId>, state: &Entity<ColorPickerState>) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            size: None,
            shape: ColorPickerShape::default(),
            alpha: true,
            on_change: None,
            children: SmallVec::new(),
            style: StyleRefinement::default(),
        }
    }

    /// The explicit size, or `None` to follow the application density.
    pub fn size(&self) -> Option<FluentSize> {
        self.size
    }

    /// Sets the corners of the picker's own parts: rounded, the default, or
    /// square. Fluent passes its `shape` down to the parts; parts given as
    /// children take theirs from their own builders.
    pub fn with_shape(mut self, shape: ColorPickerShape) -> Self {
        self.shape = shape;
        self
    }

    /// The corners of the picker's own parts.
    pub fn shape(&self) -> ColorPickerShape {
        self.shape
    }

    /// Whether the picker's own parts include the alpha slider. They do by
    /// default.
    pub fn alpha(mut self, alpha: bool) -> Self {
        self.alpha = alpha;
        self
    }

    /// Whether the picker's own parts include the alpha slider.
    pub fn has_alpha(&self) -> bool {
        self.alpha
    }

    /// Called with the colour a person picks with one of the picker's own
    /// parts, after the state holds it.
    pub fn on_change(
        mut self,
        handler: impl Fn(&HsvColor, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

impl ParentElement for ColorPicker {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Sizable for ColorPicker {
    fn with_size(mut self, size: FluentSize) -> Self {
        self.size = Some(size);
        self
    }
}

impl Styled for ColorPicker {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for ColorPicker {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.fluent();
        let tier = crate::size::resolve_control_size(self.size, cx);
        let gap = if tier == FluentSize::Small {
            theme.spacing.vertical.xxs
        } else {
            theme.spacing.vertical.xs
        };
        let children: SmallVec<[AnyElement; 3]> = if self.children.is_empty() {
            let on_change = self.on_change.clone();
            let with_handler = move |slider: RailSlider| RailSlider {
                size: Some(tier),
                on_change: on_change.clone(),
                ..slider
            };
            let mut area = ColorArea::new(part::AREA, &self.state)
                .with_size(tier)
                .with_shape(self.shape)
                .x_accessibility_label("Saturation")
                .y_accessibility_label("Brightness");
            area.on_change = self.on_change.clone();
            let mut hue = ColorSlider::new(part::HUE, &self.state)
                .with_shape(self.shape)
                .accessibility_label("Hue");
            hue.inner = with_handler(hue.inner);
            let mut parts: SmallVec<[AnyElement; 3]> =
                SmallVec::from_iter([area.into_any_element(), hue.into_any_element()]);
            if self.alpha {
                let mut alpha = AlphaSlider::new(part::ALPHA, &self.state)
                    .with_shape(self.shape)
                    .accessibility_label("Alpha");
                alpha.inner = with_handler(alpha.inner);
                parts.push(alpha.into_any_element());
            }
            parts
        } else {
            self.children
        };
        div()
            .id(self.id)
            .test_support()
            .map(crate::row::block_row_keys)
            .flex()
            .flex_col()
            .gap(gap)
            .children(children)
            .refine_style(&self.style)
    }
}

/// A gradient surface, by what its picture depends on, which is what it is
/// kept by.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Surface {
    /// The area: its hue at full saturation and brightness, under white
    /// fading out to the right and black fading in downward.
    Area { hue: [u8; 3] },
    /// The hue rail: red, yellow, lime, aqua, blue, fuchsia and red again,
    /// from the minimum up.
    Hue { vertical: bool },
    /// A channel rail, from the channel at none to the channel at full.
    Channel {
        low: [u8; 3],
        high: [u8; 3],
        toward: Toward,
    },
    /// The alpha rail: transparent to the opaque colour over the checker.
    Alpha { color: [u8; 3], toward: Toward },
    /// A thumb's rings and fills, by their colours and widths.
    Thumb(ThumbRings),
}

/// What a thumb's picture depends on. Widths and the side are device
/// pixels; a ring is its width and its colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct ThumbRings {
    /// The border box's side.
    side: u32,
    face: [u8; 4],
    inner: Option<[u8; 4]>,
    stroke: (u32, [u8; 4]),
    ring: (u32, [u8; 4]),
    focus_ring: Option<(u32, [u8; 4])>,
    outline: Option<(u32, [u8; 4])>,
}

/// A surface at one size: what a picture is kept by. Lengths are device
/// pixels; the radius in hundredths of one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct SurfaceKey {
    surface: Surface,
    width: u32,
    height: u32,
    border: u32,
    radius: u32,
}

/// The rasterised surfaces, by window, least recently painted first.
#[derive(Default)]
struct ColorSurfaces {
    entries: Vec<(WindowId, SurfaceKey, Arc<RenderImage>)>,
}

impl Global for ColorSurfaces {}

fn hex([r, g, b]: [u8; 3]) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// The SVG of a surface: its layers, clipped to its rounded border box.
///
/// A gradient runs across the box inside the border and repeats beyond it,
/// as a CSS background image does, sized to the padding box and repeated
/// under the border. The border itself is drawn over the picture by GPUI.
/// A stop that fades out keeps its colour and loses only its opacity, which
/// is how CSS interpolates a gradient to `transparent` (premultiplied).
fn surface_svg(key: &SurfaceKey, scale: f32) -> String {
    if let Surface::Thumb(rings) = key.surface {
        return thumb_svg(&rings, key.width as f32);
    }
    let (w, h) = (key.width as f32, key.height as f32);
    let b = key.border as f32;
    let r = key.radius as f32 / 100.;
    let stop = |offset: f32, color: &str, opacity: f32| {
        format!("<stop offset=\"{offset}\" stop-color=\"{color}\" stop-opacity=\"{opacity}\"/>")
    };
    let gradient = |id: &str, (x1, y1, x2, y2): (f32, f32, f32, f32), stops: &str| {
        format!(
            "<linearGradient id=\"{id}\" gradientUnits=\"userSpaceOnUse\" x1=\"{x1}\" \
             y1=\"{y1}\" x2=\"{x2}\" y2=\"{y2}\" spreadMethod=\"repeat\">{stops}</linearGradient>"
        )
    };
    // From the start of the run to its end, across the box inside the border.
    let run = |toward: Toward| match toward {
        Toward::Right => (b, 0., w - b, 0.),
        Toward::Left => (w - b, 0., b, 0.),
        Toward::Top => (0., h - b, 0., b),
        Toward::Bottom => (0., b, 0., h - b),
    };
    let rect = |fill: &str| format!("<rect width=\"{w}\" height=\"{h}\" fill=\"{fill}\"/>");
    let mut defs = String::new();
    let mut layers = String::new();
    match key.surface {
        Surface::Area { hue } => {
            defs.push_str(&gradient(
                "w",
                run(Toward::Right),
                &(stop(0., "#fff", 1.) + &stop(1., "#fff", 0.)),
            ));
            defs.push_str(&gradient(
                "k",
                run(Toward::Bottom),
                &(stop(0., "#000", 0.) + &stop(1., "#000", 1.)),
            ));
            layers.push_str(&rect(&hex(hue)));
            layers.push_str(&rect("url(#w)"));
            layers.push_str(&rect("url(#k)"));
        }
        Surface::Hue { vertical } => {
            let colors = ["#f00", "#ff0", "#0f0", "#0ff", "#00f", "#f0f", "#f00"];
            let stops: String = colors
                .iter()
                .enumerate()
                .map(|(index, color)| stop(index as f32 / 6., color, 1.))
                .collect();
            let toward = if vertical { Toward::Top } else { Toward::Right };
            defs.push_str(&gradient("g", run(toward), &stops));
            layers.push_str(&rect("url(#g)"));
        }
        Surface::Channel { low, high, toward } => {
            defs.push_str(&gradient(
                "g",
                run(toward),
                &(stop(0., &hex(low), 1.) + &stop(1., &hex(high), 1.)),
            ));
            layers.push_str(&rect("url(#g)"));
        }
        Surface::Alpha { color, toward } => {
            let tile = CHECKER_TILE * scale;
            let half = tile / 2.;
            let _ = write!(
                defs,
                "<pattern id=\"p\" patternUnits=\"userSpaceOnUse\" x=\"{b}\" y=\"{b}\" \
                 width=\"{tile}\" height=\"{tile}\">\
                 <rect width=\"{half}\" height=\"{half}\" fill=\"{CHECKER_COLOR}\"/>\
                 <rect x=\"{half}\" y=\"{half}\" width=\"{half}\" height=\"{half}\" \
                 fill=\"{CHECKER_COLOR}\"/></pattern>"
            );
            let color = hex(color);
            defs.push_str(&gradient(
                "g",
                run(toward),
                &(stop(0., &color, 0.) + &stop(1., &color, 1.)),
            ));
            layers.push_str(&rect("url(#p)"));
            layers.push_str(&rect("url(#g)"));
        }
        // Drawn by `thumb_svg`, above.
        Surface::Thumb(_) => {}
    }
    // Under a border the surface stops halfway across it. The border, drawn
    // over it, covers the rest, and the arc of the corner is the border's
    // alone: where Chromium antialiases that arc, the background under the
    // border barely shows, and the repeated gradient there would.
    let inset = b / 2.;
    let (cw, ch, cr) = (w - 2. * inset, h - 2. * inset, (r - inset).max(0.));
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" \
         viewBox=\"0 0 {w} {h}\"><defs><clipPath id=\"c\"><rect x=\"{inset}\" \
         y=\"{inset}\" width=\"{cw}\" height=\"{ch}\" rx=\"{cr}\" ry=\"{cr}\"/>\
         </clipPath>{defs}</defs><g clip-path=\"url(#c)\">{layers}</g></svg>"
    )
}

/// The SVG of a thumb's rings and fills, centred in a square `extent`
/// device pixels across.
///
/// A fill under an opaque ring reaches the middle of the ring, not its
/// edge: Chromium keeps a background from bleeding past an opaque border,
/// and two antialiased edges that meet would let what is under them show
/// through the seam.
fn thumb_svg(rings: &ThumbRings, extent: f32) -> String {
    let centre = extent / 2.;
    let outer = rings.side as f32 / 2.;
    let paint = |[r, g, b, a]: [u8; 4]| {
        format!(
            "#{r:02x}{g:02x}{b:02x}\" fill-opacity=\"{}",
            a as f32 / 255.
        )
    };
    let disc = |radius: f32, color: [u8; 4]| {
        format!(
            "<circle cx=\"{centre}\" cy=\"{centre}\" r=\"{radius}\" fill=\"{}\"/>",
            paint(color)
        )
    };
    let ring = |middle: f32, (width, [r, g, b, a]): (u32, [u8; 4])| {
        format!(
            "<circle cx=\"{centre}\" cy=\"{centre}\" r=\"{middle}\" fill=\"none\" \
             stroke=\"#{r:02x}{g:02x}{b:02x}\" stroke-opacity=\"{}\" stroke-width=\"{width}\"/>",
            a as f32 / 255.
        )
    };
    let (stroke_width, stroke_color) = rings.stroke;
    let stroke_width = stroke_width as f32;
    let (ring_width, _) = rings.ring;
    let ring_width = ring_width as f32;
    let opaque = stroke_color[3] == 255;
    let mut body = String::new();
    body.push_str(&disc(
        if opaque {
            outer - stroke_width / 2.
        } else {
            outer
        },
        rings.face,
    ));
    if stroke_color[3] > 0 {
        body.push_str(&ring(outer - stroke_width / 2., rings.stroke));
    }
    let ring_middle = outer - stroke_width - ring_width / 2.;
    if let Some(inner) = rings.inner {
        body.push_str(&disc(ring_middle, inner));
    }
    body.push_str(&ring(ring_middle, rings.ring));
    if let Some((width, color)) = rings.focus_ring {
        // Fluent's `::after`, at `inset: -2px` from the box inside the
        // border.
        let width = width as f32;
        body.push_str(&ring(
            outer - stroke_width + width / 2.,
            (width as u32, color),
        ));
    }
    if let Some((width, color)) = rings.outline {
        let width = width as f32;
        body.push_str(&ring(outer + width / 2., (width as u32, color)));
    }
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{extent}\" height=\"{extent}\" \
         viewBox=\"0 0 {extent} {extent}\">{body}</svg>"
    )
}

/// Paints `surface` over `bounds`, its border box, with a border of
/// `border` (drawn over it by the caller) and corners of `radius`.
fn paint_surface(
    bounds: Bounds<Pixels>,
    surface: Surface,
    border: Pixels,
    radius: Pixels,
    window: &mut Window,
    cx: &mut App,
) {
    let scale = window.scale_factor();
    let body = window.pixel_snap_bounds(bounds);
    let width = (f32::from(body.size.width) * scale).round();
    let height = (f32::from(body.size.height) * scale).round();
    if width < 1. || height < 1. {
        return;
    }
    let border = if border > px(0.) {
        (f32::from(border) * scale).round().max(1.)
    } else {
        0.
    };
    let radius = (f32::from(radius) * scale).min(width.min(height) / 2.);
    let key = SurfaceKey {
        surface,
        width: width as u32,
        height: height as u32,
        border: border as u32,
        radius: (radius * 100.).round() as u32,
    };
    let Some(image) = surface_image(key, scale, window, cx) else {
        return;
    };
    // A failure here is the atlas refusing the texture; the surface is then
    // left out rather than the whole control.
    let _ = window.paint_image(body, body, Corners::default(), image, 0, false);
}

/// The picture of `key`, from the window's cache or rasterised now.
fn surface_image(
    key: SurfaceKey,
    scale: f32,
    window: &mut Window,
    cx: &mut App,
) -> Option<Arc<RenderImage>> {
    let window_id = window.window_handle().window_id();
    let cache = cx.default_global::<ColorSurfaces>();
    if let Some(index) = cache
        .entries
        .iter()
        .position(|(id, kept, _)| *id == window_id && *kept == key)
    {
        let entry = cache.entries.remove(index);
        let image = entry.2.clone();
        cache.entries.push(entry);
        return Some(image);
    }

    let renderer = cx.svg_renderer();
    let parsed = renderer
        .parse_svg(surface_svg(&key, scale).as_bytes())
        .ok()?;
    let pixels = size(
        DevicePixels(key.width as i32),
        DevicePixels(key.height as i32),
    );
    let image = renderer
        .render_parsed(&parsed, SvgSize::Size(pixels))
        .ok()?;

    let open: SmallVec<[WindowId; 4]> = cx.windows().iter().map(|w| w.window_id()).collect();
    let cache = cx.default_global::<ColorSurfaces>();
    // A closed window took its atlas with it.
    cache.entries.retain(|(id, _, _)| open.contains(id));
    cache.entries.push((window_id, key, image.clone()));
    let kept = cache
        .entries
        .iter()
        .filter(|(id, _, _)| *id == window_id)
        .count();
    if kept > CACHED_SURFACES
        && let Some(index) = cache.entries.iter().position(|(id, _, _)| *id == window_id)
    {
        let (_, _, stale) = cache.entries.remove(index);
        let _ = window.drop_image(stale);
    }
    Some(image)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hsv_converts_to_hsl_as_fluent_does() {
        // Fluent's `createHslColor` of { h: 324, s: 0.5, v: 0.5 }:
        // l = 0.375, s = 0.333.
        let hsla = HsvColor::new(324., 0.5, 0.5, 1.).to_hsla();
        assert!((hsla.l - 0.375).abs() < 1e-6);
        assert!((hsla.s - 1. / 3.).abs() < 1e-6);
        assert!((hsla.h - 0.9).abs() < 1e-6);
    }

    #[test]
    fn hsl_converts_back() {
        let color = HsvColor::new(210., 0.8, 0.6, 0.5);
        let back = HsvColor::from(color.to_hsla());
        assert!((back.h - color.h).abs() < 1e-3);
        assert!((back.s - color.s).abs() < 1e-5);
        assert!((back.v - color.v).abs() < 1e-5);
        assert_eq!(back.a, color.a);
    }

    #[test]
    fn rgb_is_the_css_colour() {
        // The reference resolves the area's thumb at { h: 324, s: 0.5,
        // v: 0.5 } to rgb(127, 64, 102): Fluent's string rounds the
        // saturation to 33.33%. #2be700, the channel story's colour,
        // round-trips.
        assert_eq!(rgb8(HsvColor::new(324., 0.5, 0.5, 1.)), [128, 64, 102]);
        assert_eq!(
            hsla_rgb8(fluent_hsla(HsvColor::new(324., 0.5, 0.5, 1.))),
            [127, 64, 102]
        );
        let story = HsvColor::from(Rgba {
            r: 43. / 255.,
            g: 231. / 255.,
            b: 0.,
            a: 1.,
        });
        assert_eq!(rgb8(story), [43, 231, 0]);
    }

    #[test]
    fn area_keys_are_fluents() {
        let color = HsvColor::new(324., 0.5, 0.5, 1.);
        let (next, axis) = area_key("up", color, Axis::Horizontal).unwrap();
        assert!((next.v - 0.51).abs() < 1e-6);
        assert_eq!(axis, Some(Axis::Vertical));
        let (next, _) = area_key("left", color, Axis::Horizontal).unwrap();
        assert!((next.s - 0.49).abs() < 1e-6);
        // Page Up moves the focused input a tenth of its range.
        let (next, axis) = area_key("pageup", color, Axis::Vertical).unwrap();
        assert!((next.v - 0.6).abs() < 1e-6);
        assert_eq!(axis, None);
        let (next, _) = area_key("end", color, Axis::Horizontal).unwrap();
        assert_eq!(next.s, 1.);
        assert!(area_key("enter", color, Axis::Horizontal).is_none());
    }
}
