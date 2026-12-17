//! Slider: a value picked from a range by dragging a thumb along a rail.

use std::{cell::RefCell, rc::Rc};

use fluent_theme::{ActiveFluentTheme as _, FluentTheme};
pub use gpui_kit::base::slider::{SliderEvent, SliderState, SliderValue};
use gpui_kit::base::{
    LogicalStyledExt as _, SliderIndicator, SliderThumb, SliderTrack, StyledExt as _,
    TestSupportExt as _,
};
use gpui_kit::{
    App, Axis, Bounds, Entity, FocusHandle, Hsla, InteractiveElement as _, IntoElement,
    MouseButton, ParentElement as _, Pixels, RenderOnce, SharedString, StyleRefinement, Styled,
    Subscription, Window, canvas, div, fill, point, prelude::FluentBuilder as _, px, relative,
    size,
};

use crate::pointer::Hover;
use crate::{
    FluentSize, Sizable,
    focus::{is_focus_visible, outline},
};

/// The slider's length along its axis when nothing sets one: 129px.
///
/// This is the width the reference's slider has, which is Chromium's default
/// width for the `<input type="range">` Fluent builds the slider on
/// (`reference/measurements/slider.md`). Fluent itself sets only a minimum.
/// Set a width (or a height, vertical) to change it.
const DEFAULT_LENGTH: Pixels = px(129.);

/// The slider's shortest length along its axis: Fluent's `min-width` (or
/// `min-height`, vertical) of 120px.
const MIN_LENGTH: Pixels = px(120.);

/// How far a horizontal slider's focus ring is inside it at each end, and a
/// vertical one's outside it at each side.
///
/// The reference's ring is the root's `::after` at `left: 2px; right: 2px`
/// horizontally and `left: -6px; right: -6px` vertically, flush with the
/// root's other two sides (`reference/measurements/slider.md`).
const FOCUS_INSET_ALONG: Pixels = px(2.);
const FOCUS_OUTSET_ACROSS: Pixels = px(6.);

/// How wide the ring in the page's colour round the thumb's middle is, as a
/// part of the thumb's diameter.
///
/// The reference draws it as an inset `box-shadow` of 4px on the medium 20px
/// thumb and 3.2px on the small 16px one (`reference/measurements/slider.md`,
/// part `thumb`): a fifth of the thumb either way.
const THUMB_RING: f32 = 0.2;

/// A slider's measured dimensions in one size tier.
pub(crate) struct Geometry {
    /// The control's height (width, vertical): Fluent's `min-height`.
    pub cross: Pixels,
    pub thumb: Pixels,
    /// The rail's thickness.
    rail: Pixels,
    /// How far the thumb's centre stays from each end of the rail.
    inset: Pixels,
}

impl Geometry {
    /// The measured sizes of `reference/measurements/slider.md`: a 32px
    /// control with a 20px thumb on a 4px rail, or a 24px one with a 16px
    /// thumb on a 2px rail. The thumb's centre comes no nearer an end of the
    /// rail than the thumb's radius less its ring: 6px and 5px, which is
    /// where the reference puts it at the minimum and the maximum.
    pub fn of(size: FluentSize) -> Self {
        match size {
            FluentSize::Small => Self {
                cross: px(24.),
                thumb: px(16.),
                rail: px(2.),
                inset: px(5.),
            },
            FluentSize::Medium | FluentSize::Large => Self {
                cross: px(32.),
                thumb: px(20.),
                rail: px(4.),
                inset: px(6.),
            },
        }
    }
}

/// The element ids of a slider's parts, below the slider's own id.
///
/// With `test-support` each part is observed under its id, so a UI test or
/// the reference suite can find the box the part was laid out at. The names
/// are those of `reference/cases/slider.md`.
pub mod part {
    /// The rail the thumb moves along.
    pub const RAIL: &str = "rail";
    /// The thumb.
    pub const THUMB: &str = "thumb";
}

/// What a slider's `on_change` is called with: the value after the change.
type ChangeHandler = Rc<dyn Fn(&SliderValue, &mut Window, &mut App)>;

/// The subscription behind a slider's `on_change`, kept in element state for
/// as long as the slider is rendered.
struct ChangeRelay {
    /// The handler of the latest render. The subscription is made once and the
    /// handler is new every frame, so the one reads the other from here.
    handler: Rc<RefCell<Option<ChangeHandler>>>,
    _subscription: Subscription,
}

/// Calls `handler` with the new value on each [`SliderEvent::Change`], for as
/// long as the slider that asked keeps being rendered. `None` stops the calls.
fn relay_change(
    state: &Entity<SliderState>,
    handler: Option<ChangeHandler>,
    window: &mut Window,
    cx: &mut App,
) {
    let key = ("fluent-slider-change", state.entity_id());
    let relay = window.use_keyed_state(key, cx, |window, cx| {
        let slot: Rc<RefCell<Option<ChangeHandler>>> = Rc::default();
        let subscription = window.subscribe(state, cx, {
            let slot = slot.clone();
            move |_, event: &SliderEvent, window, cx| {
                let SliderEvent::Change(value) = event else {
                    return;
                };
                // Cloned out, so a handler that causes a render does not find
                // the slot borrowed.
                let handler = slot.borrow().clone();
                if let Some(handler) = handler {
                    handler(value, window, cx);
                }
            }
        });
        ChangeRelay {
            handler: slot,
            _subscription: subscription,
        }
    });
    *relay.read(cx).handler.borrow_mut() = handler;
}

/// A Fluent 2 slider: a value picked from a continuous or stepped range.
///
/// The value lives in a [`SliderState`] the application owns, as with Base's
/// slider: its range, step and value are set there, and it emits
/// [`SliderEvent`] as the value changes. Focus,
/// the keyboard (arrows by a step, Page Up and Page Down by ten, Home and
/// End to the ends), the pointer and the accessibility role, value, range,
/// step and orientation belong to [`gpui_kit::base::Slider`]; this type owns
/// Fluent's rail, fill, step marks, thumb and focus ring.
///
/// A slider has one value. A range, [`SliderValue::Range`], is not
/// supported: Fluent's slider has none, and Base's moves and announces only
/// a range's end from the keyboard and to assistive technology. Given one,
/// this slider draws a single thumb at the range's end and fills the rail
/// from the minimum to it; the range's start is not drawn, though a press
/// on the rail nearer the start than the end still moves it. Give the state
/// an `f32`.
///
/// ```ignore
/// let volume = cx.new(|_| SliderState::new().min(0.).max(100.).default_value(50.));
/// // in render:
/// Slider::new(&self.volume).accessibility_label("Volume")
/// ```
#[derive(IntoElement)]
#[must_use]
pub struct Slider {
    state: Entity<SliderState>,
    axis: Axis,
    size: Option<FluentSize>,
    disabled: bool,
    step_marks: bool,
    accessibility_label: Option<SharedString>,
    on_change: Option<ChangeHandler>,
    focus_handle: Option<FocusHandle>,
    tab_index: isize,
    tab_stop: bool,
    style: StyleRefinement,
}

impl Slider {
    /// A horizontal, medium slider over `state`.
    pub fn new(state: &Entity<SliderState>) -> Self {
        Self {
            state: state.clone(),
            axis: Axis::Horizontal,
            size: None,
            disabled: false,
            step_marks: false,
            accessibility_label: None,
            on_change: None,
            focus_handle: None,
            tab_index: 0,
            tab_stop: true,
            style: StyleRefinement::default(),
        }
    }

    /// Lays the slider out along `axis`. Horizontal is the default; a
    /// vertical slider's minimum is at the bottom.
    pub fn axis(mut self, axis: Axis) -> Self {
        self.axis = axis;
        self
    }

    /// Lays the slider out vertically, its minimum at the bottom.
    pub fn vertical(self) -> Self {
        self.axis(Axis::Vertical)
    }

    /// Whether the slider is laid out vertically.
    pub fn is_vertical(&self) -> bool {
        self.axis == Axis::Vertical
    }

    /// Prevents changes from the pointer, the keyboard and assistive
    /// technology.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Whether the slider is disabled.
    pub fn is_disabled(&self) -> bool {
        self.disabled
    }

    /// Marks every step of the state's range on the rail, as Fluent does for
    /// a slider given a `step`. Base's state always has a step, one by
    /// default, so the marks are asked for here rather than read from it.
    pub fn step_marks(mut self, step_marks: bool) -> Self {
        self.step_marks = step_marks;
        self
    }

    /// Sets the name exposed to accessibility clients. A slider has no
    /// visible label of its own, so give it one here or label it from
    /// outside.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// Sets the handler that is called with the new value on each change: a
    /// drag or press on the rail, a key step, or an assistive-technology
    /// adjustment.
    ///
    /// Relays [`SliderEvent::Change`] from the state for as long as the slider
    /// is rendered; the state still emits [`SliderEvent::Change`] and
    /// [`SliderEvent::Release`] as before. [`SliderState::set_value`] emits no
    /// event, so a value the application sets itself is not reported back to it.
    pub fn on_change(
        mut self,
        handler: impl Fn(&SliderValue, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    /// Uses a caller-owned focus handle.
    pub fn track_focus(mut self, handle: &FocusHandle) -> Self {
        self.focus_handle = Some(handle.clone());
        self
    }

    /// Sets the focus traversal index.
    pub fn tab_index(mut self, tab_index: isize) -> Self {
        self.tab_index = tab_index;
        self
    }

    /// Sets whether Tab stops on the slider. A slider that is not a tab stop
    /// can still be focused by the pointer or through its handle.
    pub fn tab_stop(mut self, tab_stop: bool) -> Self {
        self.tab_stop = tab_stop;
        self
    }
}

/// Fluent's slider has two sizes, medium and small; large is drawn as
/// medium.
impl Sizable for Slider {
    fn with_size(mut self, size: FluentSize) -> Self {
        self.size = Some(size);
        self
    }
}

impl Styled for Slider {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// The colours of a slider's thumb and the filled part of its rail, which
/// move with the pointer together.
#[derive(Clone, Copy)]
struct Tone {
    /// The thumb's middle and the rail from the minimum to the value.
    fill: Hsla,
}

/// A slider's resolved colours.
struct Colors {
    rest: Tone,
    hover: Tone,
    pressed: Tone,
    /// The rail from the value to the maximum.
    rail: Hsla,
    /// The stroke round the thumb.
    thumb_stroke: Hsla,
    /// The ring inside the thumb's stroke, the step marks: the page's colour.
    ground: Hsla,
    /// The 1px outline round the rail, which shows only in high contrast.
    rail_outline: Hsla,
}

impl Colors {
    fn new(disabled: bool, theme: &FluentTheme) -> Self {
        let c = &theme.colors;
        let tone = |fill| Tone { fill };
        if disabled {
            let off = tone(c.neutral_foreground_disabled);
            return Self {
                rest: off,
                hover: off,
                pressed: off,
                rail: c.neutral_background_disabled,
                thumb_stroke: c.neutral_foreground_disabled,
                ground: c.neutral_background_1,
                rail_outline: crate::row::ink().unwrap_or(c.transparent_stroke),
            };
        }
        Self {
            rest: tone(c.compound_brand_background),
            hover: tone(c.compound_brand_background_hover),
            pressed: tone(c.compound_brand_background_pressed),
            rail: c.neutral_stroke_accessible,
            thumb_stroke: c.neutral_stroke_1,
            ground: c.neutral_background_1,
            rail_outline: crate::row::ink().unwrap_or(c.transparent_stroke),
        }
    }
}

impl RenderOnce for Slider {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let entity_id = self.state.entity_id();
        let vertical = self.axis == Axis::Vertical;
        let disabled = self.disabled;
        let interactive = !disabled;
        relay_change(&self.state, self.on_change, window, cx);

        // Base would track no focus at all without a handle: the slider makes
        // its own, keyed by its state, so it is reached with Tab.
        let focus_handle = self.focus_handle.clone().unwrap_or_else(|| {
            window
                .use_keyed_state(("fluent-slider-focus", entity_id), cx, |_, cx| {
                    cx.focus_handle()
                })
                .read(cx)
                .clone()
        });
        let focused = focus_handle.is_focused(window);
        let focus_visible = interactive && is_focus_visible(&focus_handle, window);
        // Base's thumb stops a press from bubbling, to own the drag, so the
        // press is read in the capture phase, from the whole control.
        let pressed_state =
            window.use_keyed_state(("fluent-slider-pressed", entity_id), cx, |_, _| false);
        let pressed = interactive && *pressed_state.read(cx);
        // The rail's fill and the thumb's take the hover look from one
        // answer: whether the pointer is on the track.
        let pointer = Hover::of(("fluent-slider-hover", entity_id), window);

        let state = self.state.read(cx);
        // Where the value is between the minimum and the maximum, as Base
        // maps it: linear or logarithmic.
        let fraction = state.percentage().end.clamp(0., 1.);
        let range = state.max_value() - state.min_value();
        let step = state.step_value();
        let steps = (self.step_marks && step > 0. && range > 0.)
            .then(|| (range / step).round() as usize)
            .filter(|steps| *steps > 1);

        let theme = cx.fluent();
        let size = crate::size::resolve_control_size(self.size, cx);
        let geometry = Geometry::of(size);
        let colors = Colors::new(disabled, theme);
        let half = geometry.thumb / 2.;
        // A pressed slider keeps its pressed colours under the pointer, as
        // `:active` outranks `:hover`.
        let fill = if pressed { colors.pressed } else { colors.rest };
        let fill = if interactive && !pressed && pointer.is_on() {
            colors.hover
        } else {
            fill
        };
        let rail_radius = theme.radius.xlarge.min(geometry.rail / 2.);

        // The rail: from the minimum to the value in the thumb's colour, and
        // on to the maximum in the rail's own. Fluent paints it as one
        // gradient with a hard stop at the value; GPUI dithers every pixel
        // of a gradient, so it is two boxes here, rounded at the rail's two
        // ends and meeting under the thumb.
        let filled = div()
            .flex_none()
            .map(|this| match vertical {
                true => this.w_full().h(relative(fraction)).rounded_b(rail_radius),
                false => this
                    .h_full()
                    .w(relative(fraction))
                    .rounded_s(rail_radius, cx),
            })
            .bg(fill.fill);
        let rest = div()
            .flex_1()
            .map(|this| match vertical {
                true => this.w_full().rounded_t(rail_radius),
                false => this.h_full().rounded_e(rail_radius, cx),
            })
            .bg(colors.rail);
        let marks = steps.map(|steps| step_marks(steps, vertical, colors.ground));
        let rail = div()
            .id(part::RAIL)
            .test_support()
            .relative()
            .size_full()
            .flex()
            .map(|this| match vertical {
                true => this.flex_col_reverse(),
                false => this.flex_row_dir(cx),
            })
            .child(filled)
            .child(rest)
            .children(marks)
            .child(outline(
                window,
                px(0.),
                theme.stroke.thin,
                colors.rail_outline,
                rail_radius + theme.stroke.thin,
            ));
        let indicator = SliderIndicator::new(&self.state)
            .flex_none()
            .map(|this| match vertical {
                true => this.h_full().w(geometry.rail),
                false => this.w_full().h(geometry.rail),
            })
            .child(rail);

        // The thumb: a disc in the page's colour with a stroke round it, and
        // the thumb's colour in its middle.
        let ring = geometry.thumb * THUMB_RING;
        let thumb_face = div()
            .id(part::THUMB)
            .test_support()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .rounded(theme.radius.circular)
            .bg(colors.ground)
            .border(theme.stroke.thin)
            .border_color(colors.thumb_stroke)
            .child(
                div()
                    .flex_none()
                    .size(geometry.thumb - ring * 2.)
                    .rounded(theme.radius.circular)
                    .bg(fill.fill),
            );
        let thumb = SliderThumb::new(&self.state)
            .axis(self.axis)
            .disabled(disabled)
            .absolute()
            .size(geometry.thumb)
            .map(|this| match vertical {
                true => this.left_0().top(-half),
                false => this.top_0().inset_e(-half, cx),
            })
            .child(thumb_face);

        // Where the thumb is. Its centre is at the value's place on the rail,
        // kept `inset` from either end: the end of `travel`, a box as long as
        // that place would make it, never shorter than `inset` and never so
        // long that less than `inset` is left after it.
        let travel = div()
            .relative()
            .flex_shrink_1()
            .min_w_0()
            .min_h_0()
            .map(|this| match vertical {
                true => this
                    .w(geometry.thumb)
                    .flex_basis(relative(fraction))
                    .min_h(geometry.inset),
                false => this
                    .h(geometry.thumb)
                    .flex_basis(relative(fraction))
                    .min_w(geometry.inset),
            })
            .child(thumb);
        let track_cover = div()
            .absolute()
            .flex()
            .items_center()
            .map(|this| match vertical {
                true => this
                    .left_0()
                    .right_0()
                    .top(half)
                    .bottom(half)
                    .flex_col_reverse(),
                false => this
                    .top_0()
                    .bottom_0()
                    .left(half)
                    .right(half)
                    .flex_row_dir(cx),
            })
            .child(travel)
            .child(div().flex_none().size(geometry.inset));

        let track = SliderTrack::new(&self.state)
            .axis(self.axis)
            .disabled(disabled)
            .relative()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .map(|this| match vertical {
                true => this.py(half),
                false => this.px(half),
            })
            .when(interactive, |this| {
                this.cursor_pointer()
                    .capture_any_mouse_down(press_listener(&pressed_state, true))
                    .capture_any_mouse_up(press_listener(&pressed_state, false))
                    .on_mouse_up_out(MouseButton::Left, press_listener(&pressed_state, false))
            })
            .child(indicator)
            .child(track_cover);

        // The reference's ring is the root's `::after`, inside a horizontal
        // slider at its ends and outside a vertical one at its sides.
        let focus_ring = focus_visible.then(|| {
            div()
                .absolute()
                .map(|this| match vertical {
                    true => this
                        .top_0()
                        .bottom_0()
                        .left(-FOCUS_OUTSET_ACROSS)
                        .right(-FOCUS_OUTSET_ACROSS),
                    false => this
                        .top_0()
                        .bottom_0()
                        .left(FOCUS_INSET_ALONG)
                        .right(FOCUS_INSET_ALONG),
                })
                .border(theme.stroke.thick)
                .border_color(crate::row::ink().unwrap_or(theme.colors.stroke_focus_2))
                .rounded(theme.radius.medium)
        });

        let slider = gpui_kit::base::Slider::new(&self.state)
            .axis(self.axis)
            .disabled(disabled)
            .when(interactive || focused, |this| {
                this.track_focus(
                    &focus_handle
                        .clone()
                        .tab_index(self.tab_index)
                        .tab_stop(interactive && self.tab_stop),
                )
            })
            .when_some(self.accessibility_label, |this, label| {
                this.accessibility_label(label)
            })
            .relative()
            .flex()
            .flex_none()
            .map(|this| match vertical {
                true => this.h(DEFAULT_LENGTH).min_h(MIN_LENGTH).w(geometry.thumb),
                false => this
                    .w(DEFAULT_LENGTH)
                    .min_w(MIN_LENGTH)
                    .h(geometry.cross)
                    .min_h(geometry.cross),
            })
            .child(pointer.track(track))
            .children(focus_ring)
            .refine_style(&self.style);
        #[cfg(feature = "dialog")]
        let slider = crate::dialog::yield_default_action_element(focus_handle, interactive, slider);
        slider
    }
}

/// A listener that records whether the slider is pressed.
fn press_listener<E>(
    pressed: &Entity<bool>,
    value: bool,
) -> impl Fn(&E, &mut Window, &mut App) + use<E> {
    let pressed = pressed.clone();
    move |_, _, cx| {
        pressed.update(cx, |pressed, cx| {
            if *pressed != value {
                *pressed = value;
                cx.notify();
            }
        });
    }
}

/// The step marks over a rail of `steps` steps: a pixel-wide gap in the
/// page's colour at every step, painted once the rail's bounds are known.
///
/// The reference draws them as a `repeating-linear-gradient` over the rail's
/// `::before`, which reaches a pixel past either end: each period ends with a
/// pixel of `ground`, and a browser fills a gradient pixel by the colour at its
/// centre. The same pixels are filled here, and none past the rail.
fn step_marks(steps: usize, vertical: bool, ground: Hsla) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds: Bounds<Pixels>, (), window: &mut Window, _: &mut App| {
            let scale = window.scale_factor();
            let device = |logical: Pixels| f32::from(logical) * scale;
            let logical = |device: f32| px(device / scale);
            // The marks' box: a pixel longer than the rail at each end.
            let (start, length) = if vertical {
                (bounds.bottom() + px(1.), bounds.size.height + px(2.))
            } else {
                (bounds.left() - px(1.), bounds.size.width + px(2.))
            };
            let period = device(length) / steps as f32;
            let (rail_start, rail_end) = if vertical {
                (device(bounds.top()), device(bounds.bottom()))
            } else {
                (device(bounds.left()), device(bounds.right()))
            };
            for step in 1..=steps {
                let reach = period * step as f32;
                // The device pixels whose centres the mark covers: horizontally
                // `[reach - 1px, reach)` from the start, vertically the same
                // distance up from the bottom.
                let (first, last) = if vertical {
                    let top = device(start) - reach;
                    let bottom = top + scale;
                    ((top - 0.5).floor() + 1., (bottom - 0.5).floor() + 1.)
                } else {
                    let from = device(start) + reach - scale;
                    let to = device(start) + reach;
                    ((from - 0.5).ceil(), (to - 0.5).ceil())
                };
                let (first, last) = (first.max(rail_start), last.min(rail_end));
                if first >= last {
                    continue;
                }
                let mark = if vertical {
                    Bounds::new(
                        point(bounds.left(), logical(first)),
                        size(bounds.size.width, logical(last - first)),
                    )
                } else {
                    Bounds::new(
                        point(logical(first), bounds.top()),
                        size(logical(last - first), bounds.size.height),
                    )
                };
                window.paint_quad(fill(mark, ground));
            }
        },
    )
    .absolute()
    .size_full()
}
