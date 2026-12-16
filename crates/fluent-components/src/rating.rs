//! Fluent 2's Rating and RatingDisplay: a row of stars to pick a score
//! with, and a row of stars that shows one.
//!
//! Rating is a radio group: each star is one radio, or two in half steps,
//! a radio for each half. The group's behaviour is Base's `RadioGroup` and
//! `Radio`: one tab stop, on the checked value or the first star, and the
//! arrow keys move through the values, choosing each. The pointer previews
//! the value under it until it leaves the rating.
//!
//! RatingDisplay is a picture of a score, read as one image, with the score
//! and the number of ratings beside it.

use std::rc::Rc;
use std::sync::Arc;

use fluent_theme::{ActiveFluentTheme as _, FluentTheme};
use gpui_kit::HoverListenerMode;
use gpui_kit::base::{
    LogicalStyledExt as _, Radio, RadioGroup, StyledExt as _, TestSupportExt as _,
};
use gpui_kit::{
    AnyElement, App, Axis, ElementId, FocusHandle, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    StyleRefinement, Styled, Window, canvas, div, prelude::FluentBuilder as _, px,
};

use crate::focus::{focus_outline, is_focus_visible};
use crate::raster::sized_painted;
use crate::raster::{ArcStrKey, ColorKey, RasterKey, f32_bits, paint_svg_keyed, svg_fill};
use crate::{FluentSize, Sizable, Text, TextRole};

/// The element ids of a rating's parts.
///
/// With `test-support` each part is observed under its id, so a UI test or
/// the reference suite can find the box the part was laid out at. Every
/// star is observed under [`item`](part::item) of its value, and the parts
/// inside a star under the ids here; the names the reference measures each
/// part under are given with it.
pub mod part {
    use gpui_kit::ElementId;

    /// A rating's radio group, inside the box its id is on.
    pub const GROUP: &str = "fluent-rating-group";
    /// A star, as [`item`] names it: `item` for the first, and `star<n>`
    /// for the n-th.
    pub const ITEM: &str = "fluent-rating-item";
    /// The radio over a star's first half, in half steps: `halfInput`.
    pub const HALF: &str = "fluent-rating-half";
    /// The radio for a star's whole value, over its second half in half
    /// steps and over all of it otherwise: `fullInput`.
    pub const FULL: &str = "fluent-rating-full";
    /// The filled icon, clipped to the first half for a half-filled star:
    /// `filled<n>`, and `thirdFill` for the third star.
    pub const SELECTED: &str = "fluent-rating-selected";
    /// The icon an unfilled or half-filled star shows under any fill:
    /// `unfilled<n>`, and `thirdOutline` for the third star.
    pub const UNSELECTED: &str = "fluent-rating-unselected";
    /// The keyboard focus ring around the star that holds focus:
    /// `focusRing`.
    pub const FOCUS_RING: &str = "fluent-rating-focus-ring";
    /// A display's score: `valueText`.
    pub const VALUE: &str = "fluent-rating-value";
    /// A display's number of ratings: `countText`.
    pub const COUNT: &str = "fluent-rating-count";

    /// The element id of the star for `value`, from 1.
    pub fn item(value: usize) -> ElementId {
        ElementId::named_usize(ITEM, value)
    }
}

/// Fluent's `StarFilled` and `StarRegular`, from `@fluentui/react-icons`.
/// Neither is among the bundled icons.
const STAR_FILLED: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20"><path d="M9.1 2.9a1 1 0 0 1 1.8 0l1.93 3.91 4.31.63a1 1 0 0 1 .56 1.7l-3.12 3.05.73 4.3a1 1 0 0 1-1.45 1.05L10 15.51l-3.86 2.03a1 1 0 0 1-1.45-1.05l.74-4.3L2.3 9.14a1 1 0 0 1 .56-1.7l4.31-.63z"/></svg>"#;
const STAR_REGULAR: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20"><path d="M9.1 2.9a1 1 0 0 1 1.8 0l1.93 3.91 4.31.63a1 1 0 0 1 .56 1.7l-3.12 3.05.73 4.3a1 1 0 0 1-1.45 1.05L10 15.51l-3.86 2.03a1 1 0 0 1-1.45-1.05l.74-4.3L2.3 9.14a1 1 0 0 1 .56-1.7l4.31-.63zm.9.44L8.07 7.25a1 1 0 0 1-.75.55L3 8.43l3.12 3.04a1 1 0 0 1 .3.89l-.75 4.3 3.87-2.03a1 1 0 0 1 .93 0l3.86 2.03-.74-4.3a1 1 0 0 1 .29-.89L17 8.43l-4.32-.63a1 1 0 0 1-.75-.55z"/></svg>"#;

/// How many stars a rating has unless told otherwise: Fluent's `max`.
const DEFAULT_MAX: usize = 5;

/// The edge of one star, which is also its box: Fluent's `RatingItem`
/// gives each size a literal `font-size`, `width` and `height`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum RatingSize {
    /// 12px stars.
    Small,
    /// 16px stars: a RatingDisplay's default.
    Medium,
    /// 20px stars.
    Large,
    /// 28px stars: a Rating's default.
    #[default]
    ExtraLarge,
}

impl RatingSize {
    fn edge(self) -> Pixels {
        match self {
            Self::Small => px(12.),
            Self::Medium => px(16.),
            Self::Large => px(20.),
            Self::ExtraLarge => px(28.),
        }
    }
}

/// The colour of a rating's stars.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum RatingColor {
    /// The neutral foreground.
    #[default]
    Neutral,
    /// The brand foreground.
    Brand,
    /// Marigold, the colour of a star.
    Marigold,
}

/// The smallest change a rating's value takes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum RatingStep {
    /// Whole stars.
    #[default]
    Whole,
    /// Half stars: each star has a radio for each half.
    Half,
}

type ChangeHandler = Rc<dyn Fn(&f32, &mut Window, &mut App)>;

/// The pictures a rating draws its stars with: SVG documents, painted in
/// the rating's colours.
#[derive(Clone)]
struct Icons {
    filled: Arc<str>,
    outline: Arc<str>,
}

impl Default for Icons {
    fn default() -> Self {
        Self {
            filled: Arc::from(STAR_FILLED),
            outline: Arc::from(STAR_REGULAR),
        }
    }
}

/// An SVG document as text, or the default when it is not UTF-8.
fn document(svg: Arc<[u8]>, fallback: &str) -> Arc<str> {
    String::from_utf8(svg.to_vec())
        .map(Arc::from)
        .unwrap_or_else(|_| Arc::from(fallback))
}

/// The colours a star is painted in: its fill, and under any part of it
/// not filled, the unfilled icon and its stroke.
#[derive(Clone, Copy)]
struct Palette {
    selected: Hsla,
    unselected: Hsla,
    /// Fluent strokes a display's unfilled star with
    /// `colorTransparentStroke`, which only high contrast paints.
    unselected_stroke: Option<Hsla>,
}

impl Palette {
    /// A Rating draws an unfilled star as an outline in its fill colour; a
    /// RatingDisplay draws it filled, in a quiet background colour.
    fn new(theme: &FluentTheme, color: RatingColor, interactive: bool) -> Self {
        let colors = &theme.colors;
        if let Some(ink) = crate::row::ink() {
            return Self {
                selected: ink,
                unselected: if interactive {
                    ink
                } else {
                    colors.transparent_background
                },
                unselected_stroke: (!interactive).then_some(ink),
            };
        }
        let selected = match color {
            RatingColor::Neutral => colors.neutral_foreground_1,
            RatingColor::Brand => colors.brand_foreground_1,
            RatingColor::Marigold => colors.palette_marigold_border_active,
        };
        if interactive {
            return Self {
                selected,
                unselected: selected,
                unselected_stroke: None,
            };
        }
        let unselected = match color {
            RatingColor::Neutral => colors.neutral_background_6,
            RatingColor::Brand => colors.brand_background_2,
            RatingColor::Marigold => colors.palette_marigold_background_2,
        };
        let stroke = colors.transparent_stroke;
        Self {
            selected,
            unselected,
            unselected_stroke: (stroke.a > 0.).then_some(stroke),
        }
    }
}

/// How much of the star for `item` is filled at `displayed`: all of it,
/// half, or none, as Fluent's `useRatingItem` decides.
fn fill_of(item: usize, displayed: f32) -> f32 {
    let item = item as f32;
    if displayed >= item {
        1.
    } else if displayed >= item - 0.5 {
        0.5
    } else {
        0.
    }
}

/// A value to the nearest half star, as Fluent rounds it.
fn rounded(value: f32) -> f32 {
    (value * 2.).round() / 2.
}

/// How a star is drawn.
struct Star {
    edge: Pixels,
    fill: f32,
    palette: Palette,
    icons: Icons,
    /// Whether the unfilled part is the outline icon, as a Rating's is, or
    /// the filled one in the unselected colour, as a display's is.
    outline: bool,
}

impl Star {
    /// The star's icons, laid over each other in its box: the unfilled icon
    /// whole, and the filled one over it, clipped to the first half when the
    /// star is half filled.
    fn icons(&self, cx: &App) -> Vec<AnyElement> {
        let mut layers = Vec::with_capacity(2);
        if self.fill < 1. {
            let document = if self.outline {
                self.icons.outline.clone()
            } else {
                self.icons.filled.clone()
            };
            layers.push(
                div()
                    .id(part::UNSELECTED)
                    .test_support()
                    .absolute()
                    .inset_0()
                    .child(icon(
                        document,
                        self.edge,
                        self.palette.unselected,
                        self.palette.unselected_stroke,
                        cx,
                    ))
                    .into_any_element(),
            );
        }
        if self.fill > 0. {
            layers.push(
                div()
                    .id(part::SELECTED)
                    .test_support()
                    .absolute()
                    .top_0()
                    .inset_s(px(0.), cx)
                    .h(self.edge)
                    .w(self.edge * self.fill)
                    .overflow_hidden()
                    .child(icon(
                        self.icons.filled.clone(),
                        self.edge,
                        self.palette.selected,
                        None,
                        cx,
                    ))
                    .into_any_element(),
            );
        }
        layers
    }
}

/// An icon document rasterised at `edge` and painted as an image, at the
/// start corner of its box.
///
/// It is not drawn with `svg()`: GPUI paints an `svg()` as a mono sprite,
/// whose shader corrects its coverage for contrast (gpui-pre-wgpu 0.3.16
/// `src/shaders.wgsl:1402`), which draws a 12px outline star's strokes
/// heavier than the reference does; and a mono sprite has one colour, where
/// a display's unfilled star in high contrast is filled in one and stroked
/// in another.
fn icon(
    document: Arc<str>,
    edge: Pixels,
    fill: Hsla,
    stroke: Option<Hsla>,
    cx: &App,
) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, window, cx| {
            let scale = window.scale_factor();
            let origin = window.pixel_snap_point(bounds.origin);
            let device = (f32::from(edge) * scale).round();
            let key = RasterKey::DocumentGlyph {
                document: ArcStrKey(document.clone()),
                edge: f32_bits(device),
                fill: ColorKey::from_hsla(fill),
                stroke: stroke.map(ColorKey::from_hsla),
            };
            paint_svg_keyed(
                key,
                f32::from(origin.x) * scale,
                f32::from(origin.y) * scale,
                device,
                device,
                scale,
                |_| {
                    let mut paint = svg_fill(fill);
                    if let Some(stroke) = stroke {
                        // SVG's default stroke is one unit of the icon's own grid
                        // wide, which is what Fluent leaves it at.
                        paint.push(' ');
                        paint.push_str(&svg_fill(stroke).replace("fill", "stroke"));
                    }
                    Some(sized_painted(&document, device, &paint))
                },
                window,
                cx,
            );
        },
    )
    .absolute()
    .top_0()
    .inset_s(px(0.), cx)
    .size(edge)
}

/// A row of stars to choose a score with.
///
/// The value is the application's: the rating shows it, and calls
/// [`on_change`](Rating::on_change) with the value a person picks, by
/// pointer or by the arrow keys. While the pointer is over a star, the
/// rating previews the value it would pick.
#[derive(IntoElement)]
#[must_use]
pub struct Rating {
    id: ElementId,
    value: f32,
    max: usize,
    step: RatingStep,
    size: RatingSize,
    color: RatingColor,
    icons: Icons,
    accessibility_label: Option<SharedString>,
    on_change: Option<ChangeHandler>,
    style: StyleRefinement,
}

impl Rating {
    /// Five empty stars, 28px each, picked whole.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            value: 0.,
            max: DEFAULT_MAX,
            step: RatingStep::default(),
            size: RatingSize::default(),
            color: RatingColor::default(),
            icons: Icons::default(),
            accessibility_label: None,
            on_change: None,
            style: StyleRefinement::default(),
        }
    }

    /// The chosen value, from 0 for none to the number of stars. It is shown
    /// to the nearest half star.
    pub fn with_value(mut self, value: f32) -> Self {
        self.value = value;
        self
    }

    /// How many stars there are. The default is five.
    pub fn with_max(mut self, max: usize) -> Self {
        self.max = max;
        self
    }

    /// Whether a person picks whole stars or halves.
    pub fn with_step(mut self, step: RatingStep) -> Self {
        self.step = step;
        self
    }

    /// Sets the stars' size on Fluent's own four-step scale. [`Sizable`]
    /// sets it by the three common tiers instead.
    pub fn with_rating_size(mut self, size: RatingSize) -> Self {
        self.size = size;
        self
    }

    /// Sets the colour of the filled stars.
    pub fn with_color(mut self, color: RatingColor) -> Self {
        self.color = color;
        self
    }

    /// Draws the stars with other icons, from their SVG documents: `filled`
    /// for a chosen star and `outline` for the rest. Both are painted in the
    /// rating's colour, over any colour they were given.
    pub fn icon_svg(mut self, filled: impl Into<Arc<[u8]>>, outline: impl Into<Arc<[u8]>>) -> Self {
        self.icons = Icons {
            filled: document(filled.into(), STAR_FILLED),
            outline: document(outline.into(), STAR_REGULAR),
        };
        self
    }

    /// What assistive technology calls the rating, such as "Rate the
    /// report". Each star's radio is named by its value.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// Called with the value a person picks. The rating does not change its
    /// value itself.
    pub fn on_change(mut self, handler: impl Fn(&f32, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    /// The chosen value.
    pub fn value(&self) -> f32 {
        self.value
    }

    /// How many stars there are.
    pub fn max(&self) -> usize {
        self.max
    }

    /// Whether a person picks whole stars or halves.
    pub fn step(&self) -> RatingStep {
        self.step
    }

    /// The stars' size on Fluent's four-step scale.
    pub fn rating_size(&self) -> RatingSize {
        self.size
    }

    /// The colour of the filled stars.
    pub fn color(&self) -> RatingColor {
        self.color
    }
}

/// `Small` is 20px stars ([`RatingSize::Large`]); `Medium`, the default,
/// and `Large` are 28px ones ([`RatingSize::ExtraLarge`]), Fluent's largest.
impl Sizable for Rating {
    fn with_size(self, size: FluentSize) -> Self {
        self.with_rating_size(match size {
            FluentSize::Small => RatingSize::Large,
            _ => RatingSize::ExtraLarge,
        })
    }
}

impl Styled for Rating {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

#[derive(Default)]
struct RatingKept {
    preview: Option<f32>,
    step: RatingStep,
    radios: Vec<(ElementId, FocusHandle, SharedString)>,
}

impl RatingKept {
    fn sync(&mut self, id: &ElementId, count: usize, step: RatingStep, cx: &mut App) {
        // Whole values keep their focus handles when half steps are added
        // or removed. As before, a choice that disappears loses its handle.
        if self.step == step && self.radios.len() == count {
            return;
        }
        let mut previous = std::collections::HashMap::new();
        if self.step != step {
            previous.extend(self.radios.drain(..).map(|(key, focus, _)| (key, focus)));
            self.step = step;
        }
        self.radios.truncate(count);
        if self.radios.len() == count {
            return;
        }
        let scope = Arc::new(id.clone());
        self.radios
            .extend((self.radios.len()..count).map(|position| {
                let value = choice_value(position, step);
                let name = crate::ids::id_text(format_args!("fluent-rating-radio-{}", value * 2.));
                let key = ElementId::NamedChild(scope.clone(), name);
                let focus = previous.remove(&key).unwrap_or_else(|| cx.focus_handle());
                (key, focus, format_value(value))
            }));
    }
}

fn choice_value(position: usize, step: RatingStep) -> f32 {
    let value = (position + 1) as f32;
    match step {
        RatingStep::Whole => value,
        RatingStep::Half => value / 2.,
    }
}

impl RenderOnce for Rating {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let edge = self.size.edge();
        let palette = Palette::new(cx.fluent(), self.color, true);
        let value = rounded(self.value);
        let halves = self.step == RatingStep::Half;
        let per_star = if halves { 2 } else { 1 };
        let count = self.max * per_star;
        let kept =
            window.use_keyed_state((self.id.clone(), "fluent-rating-preview"), cx, |_, _| {
                RatingKept::default()
            });
        kept.update(cx, |state, cx| state.sync(&self.id, count, self.step, cx));
        let state = kept.read(cx);
        let displayed = state.preview.unwrap_or(value);
        let set_preview = {
            let kept = kept.clone();
            move |value: Option<f32>, cx: &mut App| {
                kept.update(cx, |state, cx| {
                    if state.preview != value {
                        state.preview = value;
                        cx.notify();
                    }
                });
            }
        };

        let mut items = Vec::with_capacity(self.max);
        for (index, choices) in state.radios.chunks_exact(per_star).enumerate() {
            let item = index + 1;
            let star = Star {
                edge,
                fill: fill_of(item, displayed),
                palette,
                icons: self.icons.clone(),
                outline: true,
            };
            let mut focused = false;
            let mut radios = Vec::with_capacity(per_star);
            for (offset, (_, handle, label)) in choices.iter().enumerate() {
                let position = index * per_star + offset;
                let picked = choice_value(position, self.step);
                let half = halves && offset == 0;
                #[cfg(feature = "dialog")]
                let yields_enter = value == picked || self.on_change.is_none();
                focused |= is_focus_visible(handle, window);
                let on_change = self.on_change.clone();
                let hover = set_preview.clone();
                let radio = Radio::new(if half { part::HALF } else { part::FULL })
                    .track_focus(handle)
                    .checked(value == picked)
                    .accessibility_label(label.clone())
                    .set_position(position + 1, count)
                    .when_some(on_change, |this, on_change| {
                        this.on_change(move |_, _, window, cx| {
                            // The star handles the click: it does not also reach
                            // a clickable element the rating is in.
                            cx.stop_propagation();
                            on_change(&picked, window, cx);
                        })
                    });
                #[cfg(feature = "dialog")]
                let radio = radio.when(yields_enter, |this| {
                    this.on_key_down(crate::dialog::yield_default_action_for(handle.clone()))
                });
                let radio = radio
                    // The preview stays while the keyboard is used under a
                    // still pointer, as a control's hover look does.
                    .hover_listener_mode(HoverListenerMode::InputModalityIndependent)
                    .on_hover(move |hovered, _, cx| {
                        if *hovered {
                            hover(Some(picked), cx);
                        }
                    })
                    .absolute()
                    .top_0()
                    .h(edge)
                    .map(|radio| match (halves, half) {
                        (false, _) => radio.inset_s(px(0.), cx).w(edge),
                        (true, true) => radio.inset_s(px(0.), cx).w(edge / 2.),
                        (true, false) => radio.inset_s(edge / 2., cx).w(edge / 2.),
                    });
                radios.push(radio);
            }

            items.push(
                div()
                    .id(part::item(item))
                    .test_support()
                    .relative()
                    .flex_none()
                    .size(edge)
                    .children(star.icons(cx))
                    .children(radios)
                    .when(focused, |item| {
                        item.child(
                            focus_outline(cx.fluent(), window)
                                .id(part::FOCUS_RING)
                                .test_support(),
                        )
                    }),
            );
        }

        let clear = set_preview.clone();
        // Base's radio group is not an element of its own that a test can
        // observe, so the rating's id is on a box around it, which takes the
        // rating's style; the group shrinks with it and wraps its stars.
        div()
            .id(self.id)
            .test_support()
            .flex()
            .child(
                RadioGroup::new(part::GROUP)
                    .axis(Axis::Horizontal)
                    .when(count == 0, |group| group.aria_size_of_set(0))
                    .when_some(self.accessibility_label, |group, label| {
                        group.aria_label(label)
                    })
                    .hover_listener_mode(HoverListenerMode::InputModalityIndependent)
                    .on_hover(move |hovered, _, cx| {
                        if !*hovered {
                            clear(None, cx);
                        }
                    })
                    .flex_row_dir(cx)
                    .flex_wrap()
                    .min_w_0()
                    .children(items),
            )
            .refine_style(&self.style)
    }
}

/// A value as a person reads it and JavaScript writes it: `2`, `2.5`.
fn format_value(value: f32) -> SharedString {
    crate::ids::id_text(format_args!("{value}"))
}

/// A count with its thousands grouped by commas, as `toLocaleString`
/// writes it in English.
fn format_count(count: u64) -> String {
    let digits = count.to_string();
    let mut grouped = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    grouped
}

/// A picture of a score: a row of stars, the score, and the number of
/// ratings it comes from.
///
/// It is one image to assistive technology, named by the score and the
/// count unless given a name of its own.
#[derive(IntoElement)]
#[must_use]
pub struct RatingDisplay {
    id: ElementId,
    value: Option<f32>,
    count: Option<u64>,
    compact: bool,
    max: usize,
    size: RatingSize,
    color: RatingColor,
    icon: Option<Arc<str>>,
    accessibility_label: Option<SharedString>,
    style: StyleRefinement,
}

impl RatingDisplay {
    /// Five empty 16px stars with no score.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            value: None,
            count: None,
            compact: false,
            max: DEFAULT_MAX,
            size: RatingSize::Medium,
            color: RatingColor::default(),
            icon: None,
            accessibility_label: None,
            style: StyleRefinement::default(),
        }
    }

    /// The score, shown in stars to the nearest half and as a number.
    pub fn with_value(mut self, value: f32) -> Self {
        self.value = Some(value);
        self
    }

    /// How many ratings the score comes from, shown after it.
    pub fn with_count(mut self, count: u64) -> Self {
        self.count = Some(count);
        self
    }

    /// Shows one filled star in place of the row.
    pub fn compact(mut self, compact: bool) -> Self {
        self.compact = compact;
        self
    }

    /// How many stars the row has. The default is five.
    pub fn with_max(mut self, max: usize) -> Self {
        self.max = max;
        self
    }

    /// Sets the stars' size on Fluent's own four-step scale. [`Sizable`]
    /// sets it by the three common tiers instead.
    pub fn with_rating_size(mut self, size: RatingSize) -> Self {
        self.size = size;
        self
    }

    /// Sets the colour of the filled stars.
    pub fn with_color(mut self, color: RatingColor) -> Self {
        self.color = color;
        self
    }

    /// Draws the stars with another icon, from its SVG document, painted in
    /// the display's colours.
    pub fn icon_svg(mut self, svg: impl Into<Arc<[u8]>>) -> Self {
        self.icon = Some(document(svg.into(), STAR_FILLED));
        self
    }

    /// What assistive technology calls the display, in place of the score
    /// and count.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// The score, if there is one.
    pub fn value(&self) -> Option<f32> {
        self.value
    }

    /// How many ratings the score comes from, if that is shown.
    pub fn count(&self) -> Option<u64> {
        self.count
    }

    /// Whether one star stands for the row.
    pub fn is_compact(&self) -> bool {
        self.compact
    }

    /// The stars' size on Fluent's four-step scale.
    pub fn rating_size(&self) -> RatingSize {
        self.size
    }

    /// The colour of the filled stars.
    pub fn color(&self) -> RatingColor {
        self.color
    }
}

/// `Small`, `Medium` (the default) and `Large` are the rating sizes of the
/// same names: 12, 16 and 20px stars.
impl Sizable for RatingDisplay {
    fn with_size(self, size: FluentSize) -> Self {
        self.with_rating_size(match size {
            FluentSize::Small => RatingSize::Small,
            FluentSize::Large => RatingSize::Large,
            _ => RatingSize::Medium,
        })
    }
}

impl Styled for RatingDisplay {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for RatingDisplay {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.fluent();
        let edge = self.size.edge();
        let palette = Palette::new(theme, self.color, false);
        let displayed = rounded(self.value.unwrap_or(0.));
        let filled = self.icon.unwrap_or_else(|| Arc::from(STAR_FILLED));
        let icons = Icons {
            outline: filled.clone(),
            filled,
        };

        let stars = if self.compact { 1 } else { self.max };
        let items = (1..=stars).map(|item| {
            let star = Star {
                edge,
                fill: if self.compact {
                    1.
                } else {
                    fill_of(item, displayed)
                },
                palette,
                icons: icons.clone(),
                outline: false,
            };
            div()
                .id(part::item(item))
                .test_support()
                .relative()
                .flex_none()
                .size(edge)
                .children(star.icons(cx))
        });

        // The labels: Fluent's `caption1` beside the two smaller sizes, and
        // its 300 and 400 steps beside the larger two, the score semibold.
        let spacing = &theme.spacing.horizontal;
        let (value_role, count_role, gap) = match self.size {
            RatingSize::Small | RatingSize::Medium => {
                (TextRole::Caption1Strong, TextRole::Caption1, spacing.xs)
            }
            RatingSize::Large => (TextRole::Body1Strong, TextRole::Body1, spacing.s_nudge),
            RatingSize::ExtraLarge => (TextRole::Subtitle2, TextRole::Body2, spacing.s),
        };
        let value_text = self.value.map(format_value);
        let count_text = self.count.map(|count| {
            let count = format_count(count);
            // Fluent puts a middle dot before the count when the score is
            // shown, as its `::before`.
            match value_text {
                Some(_) => format!("· {count}"),
                None => count,
            }
        });
        let label = self.accessibility_label.or_else(|| {
            let parts: Vec<String> = [
                value_text.as_ref().map(ToString::to_string),
                self.count.map(format_count),
            ]
            .into_iter()
            .flatten()
            .collect();
            (!parts.is_empty()).then(|| parts.join(" ").into())
        });

        div()
            .id(self.id)
            .test_support()
            .role(Role::Image)
            .when_some(label, |root, label| root.aria_label(label))
            .flex_row_dir(cx)
            .flex_wrap()
            .items_center()
            .children(items)
            .when_some(value_text, |root, text| {
                root.child(
                    Text::new(text)
                        .presentational(true)
                        .with_id(part::VALUE)
                        .with_role(value_role)
                        .ms(gap, cx),
                )
            })
            .when_some(count_text, |root, text| {
                root.child(
                    Text::new(text)
                        .presentational(true)
                        .with_id(part::COUNT)
                        .with_role(count_role)
                        .ms(gap, cx),
                )
            })
            .refine_style(&self.style)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::TestAppContext;

    #[gpui_kit::test]
    fn changing_the_scale_keeps_focus_on_surviving_values(cx: &mut TestAppContext) {
        cx.update(|cx| {
            let id = ElementId::from("rating");
            let mut kept = RatingKept::default();
            kept.sync(&id, 3, RatingStep::Whole, cx);
            let second = kept.radios[1].1.clone();
            let third = kept.radios[2].1.clone();
            kept.sync(&id, 4, RatingStep::Half, cx);
            assert_eq!(kept.radios[2].2, "1.5");
            assert_eq!(
                kept.radios[3].0,
                ElementId::from((id.clone(), "fluent-rating-radio-4"))
            );
            assert_eq!(kept.radios[3].1, second);
            kept.sync(&id, 3, RatingStep::Whole, cx);
            assert_eq!(kept.radios[1].1, second);
            assert_ne!(kept.radios[2].1, third);
        });
    }

    #[test]
    fn stars_use_highlight_text_and_leave_unfilled_centres_clear() {
        let theme = FluentTheme::high_contrast();
        let ink = theme.colors.neutral_foreground_1_selected;
        crate::row::with_ink(Some(ink), || {
            for color in [
                RatingColor::Brand,
                RatingColor::Marigold,
                RatingColor::Neutral,
            ] {
                let interactive = Palette::new(&theme, color, true);
                assert_eq!(interactive.selected, ink);
                assert_eq!(interactive.unselected, ink);
                let display = Palette::new(&theme, color, false);
                assert_eq!(display.selected, ink);
                assert_eq!(display.unselected.a, 0.);
                assert_eq!(display.unselected_stroke, Some(ink));
            }
        });
    }

    #[test]
    fn a_star_fills_whole_half_or_not_at_all() {
        assert_eq!(fill_of(2, 2.), 1.);
        assert_eq!(fill_of(3, 2.5), 0.5);
        assert_eq!(fill_of(3, 2.), 0.);
        assert_eq!(fill_of(1, 0.), 0.);
    }

    #[test]
    fn a_value_is_shown_to_the_nearest_half() {
        assert_eq!(rounded(2.3), 2.5);
        assert_eq!(rounded(2.2), 2.);
        assert_eq!(rounded(4.8), 5.);
    }

    #[test]
    fn values_and_counts_are_written_as_fluent_writes_them() {
        assert_eq!(format_value(0.).as_ref(), "0");
        assert_eq!(format_value(2.).as_ref(), "2");
        assert_eq!(format_value(2.5).as_ref(), "2.5");
        assert_eq!(format_count(48), "48");
        assert_eq!(format_count(1234), "1,234");
        assert_eq!(format_count(1234567), "1,234,567");
    }
}
