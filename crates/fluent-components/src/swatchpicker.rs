//! Fluent 2's SwatchPicker: a row or a grid of swatches, one of which is
//! chosen.
//!
//! A swatch is a colour (or a two-stop gradient), a picture, or an empty
//! frame a colour can later go in. The picker gives every swatch its size,
//! shape and spacing, draws the chosen one with a thicker ring, and tells
//! the application which swatch a person picks; the choice itself stays the
//! application's.
//!
//! The keyboard is Fluent's (`useArrowNavigationGroup`, circular, with the
//! focused swatch remembered): the picker is one tab stop, the arrow keys
//! move focus between the swatches without choosing, Home and End go to the
//! first and last, and Enter or Space chooses the focused swatch. In a grid
//! Left and Right run through the swatches in reading order and Up and Down
//! move by a row. With [`SwatchPickerFocusMode::Tab`] every swatch is a tab
//! stop of its own and the arrow keys do nothing. Disabled swatches never
//! take focus.
//!
//! Base has no part for this. `base::ColorSwatch` is a single solid-colour
//! swatch whose click reports an `Hsla`, which a gradient, a picture, or an
//! empty swatch has not got; and `base::RadioGroup` checks the radio its
//! arrows move to, where Fluent's arrows only move focus. So the swatches are
//! drawn and wired here, with the roles Fluent gives them: radios in a radio
//! group for a row, and grid cells in rows of a grid for a grid.

use std::future::Future;
use std::rc::Rc;
use std::sync::Arc;

use fluent_theme::{ActiveFluentTheme as _, FluentTheme};
use gpui_kit::HoverListenerMode;
use gpui_kit::base::{
    A11yDisabledExt as _, LayoutDirection, LogicalStyledExt as _, StyledExt as _,
    TestSupportExt as _,
};
use gpui_kit::{
    AnyElement, App, Asset, Background, Bounds, BoxShadow, ContentMask, Corners, ElementId,
    FocusHandle, Hsla, ImageCacheError, ImageSource, ImgResourceLoader, InteractiveElement as _,
    IntoElement, KeyDownEvent, MouseButton, ParentElement as _, Pixels, RenderImage, RenderOnce,
    Resource, Role, SharedString, Size, StatefulInteractiveElement as _, StyleRefinement, Styled,
    Toggled, Window, accesskit, canvas, div, fill, point, prelude::FluentBuilder as _, px, size,
};

use crate::raster::{ColorKey, RasterKey, f32_bits, paint_svg_keyed, svg_fill};
use crate::{FluentSize, Sizable};

/// The element ids of a swatch picker's parts, below the picker's own id.
///
/// With `test-support` each part is observed under its id, so a UI test or
/// the reference suite can find the box it was laid out at. The names the
/// reference measures each part under are given with it.
pub mod part {
    use gpui_kit::ElementId;

    /// A swatch, as [`swatch`] names it: `swatch<n>`.
    pub const SWATCH: &str = "fluent-swatch";
    /// A row of a grid, as [`row`] names it: `row<n>`.
    pub const ROW: &str = "fluent-swatch-row";
    /// The icon a colour swatch shows over its colour: `icon`.
    pub const ICON: &str = "fluent-swatch-icon";
    /// The icon across a disabled colour swatch: `disabledIcon`.
    pub const DISABLED_ICON: &str = "fluent-swatch-disabled-icon";
    /// The picture of an image swatch.
    pub const PICTURE: &str = "fluent-swatch-picture";

    /// The element id of the swatch at `index`, counted from 1 in reading
    /// order.
    pub fn swatch(index: usize) -> ElementId {
        ElementId::named_usize(SWATCH, index)
    }

    /// The element id of a grid's row at `index`, counted from 1.
    pub fn row(index: usize) -> ElementId {
        ElementId::named_usize(ROW, index)
    }
}

/// Fluent's `ProhibitedFilled`, from `@fluentui/react-icons`: the 20px
/// drawing, which Fluent shows at the size of its font. It is not among the
/// bundled icons.
const PROHIBITED: &str = "M18 10a8 8 0 1 1-16 0 8 8 0 0 1 16 0m-1.5 0c0-1.52-.53-2.93-1.4-4.04L5.96 15.1A6.5 6.5 0 0 0 16.5 10M4.9 14.04l9.14-9.14a6.5 6.5 0 0 0-9.13 9.13";

/// The edge of the grid `PROHIBITED` is drawn on.
const PROHIBITED_GRID: f32 = 20.;

/// The disabled icon's shadow: `filter: drop-shadow(0 1px 1px rgb(0 0 0 /
/// 1))`, measured as `drop-shadow(rgb(0, 0, 0) 0px 1px 1px)` in
/// `reference/measurements/swatchpicker.md`. It is in no token.
const DISABLED_SHADOW_OFFSET: f32 = 1.;
/// The shadow's blur. In `drop-shadow()` the blur length is the Gaussian's
/// standard deviation, where a `box-shadow`'s is twice it.
const DISABLED_SHADOW_BLUR: f32 = 1.;

/// How many pixels go round the icon when it is rasterised: room for the
/// shadow's offset and three deviations of its blur.
const DISABLED_SHADOW_ROOM: f32 = 4.;

/// The edge of each swatch, which is also its box: Fluent's `size`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum SwatchSize {
    /// 20px swatches.
    ExtraSmall,
    /// 24px swatches.
    Small,
    /// 28px swatches, the default.
    #[default]
    Medium,
    /// 32px swatches.
    Large,
}

impl SwatchSize {
    /// The swatch's edge: Fluent gives each size a literal width and height.
    fn edge(self) -> Pixels {
        match self {
            Self::ExtraSmall => px(20.),
            Self::Small => px(24.),
            Self::Medium => px(28.),
            Self::Large => px(32.),
        }
    }

    /// The size of the icons a swatch shows: the icon slot's `font-size`.
    fn icon(self) -> Pixels {
        match self {
            Self::ExtraSmall | Self::Small => px(16.),
            Self::Medium => px(20.),
            Self::Large => px(24.),
        }
    }

    /// Whether the size draws the lighter rings of Fluent's two smaller
    /// sizes.
    fn is_small(self) -> bool {
        matches!(self, Self::ExtraSmall | Self::Small)
    }
}

/// The corners of the swatches: Fluent's `shape`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum SwatchShape {
    /// Square corners, the default.
    #[default]
    Square,
    /// Corners of `radius.medium`.
    Rounded,
    /// Circles.
    Circular,
}

/// The gap between swatches, and between the rows of a grid: Fluent's
/// `spacing`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum SwatchSpacing {
    /// 2px.
    Small,
    /// 4px, the default.
    #[default]
    Medium,
}

impl SwatchSpacing {
    /// The gap. Fluent writes both as literals (`gap: '2px'`, `'4px'`),
    /// which are the theme's `xxs` and `xs` horizontal spacing.
    fn gap(self, theme: &FluentTheme) -> Pixels {
        match self {
            Self::Small => theme.spacing.horizontal.xxs,
            Self::Medium => theme.spacing.horizontal.xs,
        }
    }
}

/// How a picker lays its swatches out: Fluent's `layout`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum SwatchPickerLayout {
    /// One row, the default.
    #[default]
    Row,
    /// Rows of `columns` swatches, as Fluent's `renderSwatchPickerGrid`
    /// lays them out.
    Grid {
        /// How many swatches each row holds. The last row may hold fewer.
        columns: usize,
    },
}

/// How keyboard focus moves between swatches: Fluent's `focusMode`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum SwatchPickerFocusMode {
    /// The picker is one tab stop and the arrow keys move focus, the
    /// default.
    #[default]
    Arrow,
    /// Every swatch is a tab stop and the arrow keys do nothing.
    Tab,
}

/// What a swatch shows.
enum Content {
    /// A colour or a two-stop gradient.
    Color(Background),
    /// A picture, covering the swatch from its top-left corner.
    Image(ImageSource),
    /// A dashed frame with nothing in it.
    Empty,
}

/// One swatch of a [`SwatchPicker`]: Fluent's `ColorSwatch`, `ImageSwatch`
/// or `EmptySwatch`.
///
/// A swatch is as large as its picker's size says. Its own styles, applied
/// last, can make it another size, as Fluent's stories size their image
/// swatches by a class.
#[must_use]
pub struct Swatch {
    value: SharedString,
    content: Content,
    border_color: Option<Hsla>,
    icon: Option<AnyElement>,
    disabled: bool,
    accessibility_label: Option<SharedString>,
    style: StyleRefinement,
}

impl Swatch {
    /// A swatch of a colour, or of a gradient such as
    /// `linear_gradient(0., …, …)`. `value` is what the picker reports when
    /// it is chosen and what [`SwatchPicker::selected_value`] names.
    pub fn color(value: impl Into<SharedString>, color: impl Into<Background>) -> Self {
        Self::new(value.into(), Content::Color(color.into()))
    }

    /// A swatch of a picture, which covers it from its top-left corner.
    pub fn image(value: impl Into<SharedString>, source: impl Into<ImageSource>) -> Self {
        Self::new(value.into(), Content::Image(source.into()))
    }

    /// An empty swatch: a dashed frame that holds a place for a colour to
    /// come. It cannot be chosen.
    pub fn empty() -> Self {
        Self::new(SharedString::default(), Content::Empty)
    }

    fn new(value: SharedString, content: Content) -> Self {
        Self {
            value,
            content,
            border_color: None,
            icon: None,
            disabled: false,
            accessibility_label: None,
            style: StyleRefinement::default(),
        }
    }

    /// A border for a colour that would not stand out from the page, such
    /// as white. It shows only while the swatch draws no ring.
    pub fn border_color(mut self, color: impl Into<Hsla>) -> Self {
        self.border_color = Some(color.into());
        self
    }

    /// An icon in the middle of a colour swatch, such as
    /// `Icon::new(IconName::HeartFilled)`.
    pub fn icon(mut self, icon: impl IntoElement) -> Self {
        self.icon = Some(icon.into_any_element());
        self
    }

    /// Disables the swatch: it cannot be chosen or focused, and a colour
    /// swatch shows a "prohibited" icon across its colour.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// What assistive technology calls the swatch, such as "Red". The
    /// default is its value.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// What the picker reports when the swatch is chosen.
    pub fn value(&self) -> &SharedString {
        &self.value
    }

    /// Whether the swatch is disabled.
    pub fn is_disabled(&self) -> bool {
        self.disabled
    }

    /// Whether the swatch can take focus and be chosen.
    fn is_choosable(&self) -> bool {
        !self.disabled && !matches!(self.content, Content::Empty)
    }
}

impl Styled for Swatch {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

type ChangeHandler = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;

/// A row or a grid of swatches to choose one from.
///
/// The choice is the application's: the picker draws the swatch whose value
/// [`selected_value`](SwatchPicker::selected_value) names as
/// chosen, and calls [`on_change`](SwatchPicker::on_change) with the value
/// of the swatch a person picks, by pointer or by Enter or Space.
#[derive(IntoElement)]
#[must_use]
pub struct SwatchPicker {
    id: ElementId,
    swatches: Vec<Swatch>,
    selected: Option<SharedString>,
    layout: SwatchPickerLayout,
    size: SwatchSize,
    shape: SwatchShape,
    spacing: SwatchSpacing,
    focus_mode: SwatchPickerFocusMode,
    accessibility_label: Option<SharedString>,
    on_change: Option<ChangeHandler>,
    style: StyleRefinement,
}

impl SwatchPicker {
    /// An empty picker: a row of 28px square swatches, 4px apart.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            swatches: Vec::new(),
            selected: None,
            layout: SwatchPickerLayout::default(),
            size: SwatchSize::default(),
            shape: SwatchShape::default(),
            spacing: SwatchSpacing::default(),
            focus_mode: SwatchPickerFocusMode::default(),
            accessibility_label: None,
            on_change: None,
            style: StyleRefinement::default(),
        }
    }

    /// Adds a swatch after the others.
    pub fn swatch(mut self, swatch: Swatch) -> Self {
        self.swatches.push(swatch);
        self
    }

    /// Adds swatches after the others, in reading order.
    pub fn swatches(mut self, swatches: impl IntoIterator<Item = Swatch>) -> Self {
        self.swatches.extend(swatches);
        self
    }

    /// Sets the chosen swatch’s value. Omit this call for no choice.
    pub fn selected_value(mut self, value: impl Into<SharedString>) -> Self {
        self.selected = Some(value.into());
        self
    }

    /// A row, the default, or rows of a number of swatches.
    pub fn with_layout(mut self, layout: SwatchPickerLayout) -> Self {
        self.layout = layout;
        self
    }

    /// Sets the swatches' size on Fluent's own four-step scale. [`Sizable`]
    /// sets it by the three common tiers instead.
    pub fn with_swatch_size(mut self, size: SwatchSize) -> Self {
        self.size = size;
        self
    }

    /// Sets the swatches' corners.
    pub fn with_shape(mut self, shape: SwatchShape) -> Self {
        self.shape = shape;
        self
    }

    /// Sets the gap between swatches and between rows.
    pub fn with_spacing(mut self, spacing: SwatchSpacing) -> Self {
        self.spacing = spacing;
        self
    }

    /// Sets how keyboard focus moves between the swatches.
    pub fn with_focus_mode(mut self, mode: SwatchPickerFocusMode) -> Self {
        self.focus_mode = mode;
        self
    }

    /// What assistive technology calls the picker, such as "Accent colour".
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// Called with the value of the swatch a person picks, the chosen one
    /// included. The picker does not change its choice itself.
    pub fn on_change(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    /// The value of the chosen swatch, if there is one.
    pub fn selection(&self) -> Option<&SharedString> {
        self.selected.as_ref()
    }

    /// How the swatches are laid out.
    pub fn layout(&self) -> SwatchPickerLayout {
        self.layout
    }

    /// The swatches' size on Fluent's four-step scale.
    pub fn swatch_size(&self) -> SwatchSize {
        self.size
    }

    /// The swatches' corners.
    pub fn shape(&self) -> SwatchShape {
        self.shape
    }

    /// The gap between swatches.
    pub fn spacing(&self) -> SwatchSpacing {
        self.spacing
    }

    /// How keyboard focus moves between the swatches.
    pub fn focus_mode(&self) -> SwatchPickerFocusMode {
        self.focus_mode
    }

    /// The swatches, in reading order.
    pub fn swatch_list(&self) -> &[Swatch] {
        &self.swatches
    }
}

/// `Small`, `Medium` (the default) and `Large` are the swatch sizes of the
/// same names: 24, 28 and 32px.
impl Sizable for SwatchPicker {
    fn with_size(self, size: FluentSize) -> Self {
        self.with_swatch_size(match size {
            FluentSize::Small => SwatchSize::Small,
            FluentSize::Large => SwatchSize::Large,
            _ => SwatchSize::Medium,
        })
    }
}

impl Styled for SwatchPicker {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// What the pointer or the keyboard is doing to a swatch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Interaction {
    Rest,
    Hover,
    Pressed,
    Focus,
}

/// The two inset rings a swatch draws in a state: the outer ring `outer`
/// deep in `color`, and inside it `stroke_focus_1` to the depth `inner`.
struct Rings {
    outer: Pixels,
    color: Hsla,
    inner: Pixels,
}

/// The rings Fluent draws for a state (react-swatch-picker
/// `useColorSwatchStyles`, the same in `useImageSwatchStyles`), as measured
/// in `reference/measurements/swatchpicker.md`. A swatch at rest draws
/// none.
fn rings(
    theme: &FluentTheme,
    size: SwatchSize,
    selected: bool,
    state: Interaction,
) -> Option<Rings> {
    let c = &theme.colors;
    let s = &theme.stroke;
    let small = size.is_small();
    let (outer, color, inner) = match (selected, state) {
        (false, Interaction::Rest) => return None,
        (false, Interaction::Hover) if size == SwatchSize::ExtraSmall => {
            (s.thin, c.brand_stroke_1, s.thick)
        }
        (false, Interaction::Hover) => (s.thick, c.brand_stroke_1, s.thicker),
        (false, Interaction::Pressed) if small => {
            (s.thick, c.compound_brand_stroke_pressed, s.thicker)
        }
        (false, Interaction::Pressed) => (s.thicker, c.compound_brand_stroke_pressed, s.thickest),
        (false, Interaction::Focus) => (s.thick, c.stroke_focus_2, s.thicker),
        (true, Interaction::Rest) if small => (s.thick, c.brand_stroke_1, s.thicker),
        // 5px, 6px and 7px are literals in Fluent's selected styles.
        (true, Interaction::Rest) => (s.thicker, c.brand_stroke_1, px(5.)),
        (true, Interaction::Hover) if small => (s.thick, c.compound_brand_stroke_hover, s.thicker),
        (true, Interaction::Hover) => (s.thickest, c.compound_brand_stroke_hover, px(6.)),
        (true, Interaction::Pressed) if small => {
            (s.thicker, c.compound_brand_stroke_pressed, s.thickest)
        }
        (true, Interaction::Pressed) => (s.thickest, c.compound_brand_stroke_pressed, px(7.)),
        (true, Interaction::Focus) => (s.thicker, c.stroke_focus_2, px(5.)),
    };
    Some(Rings {
        outer,
        color,
        inner,
    })
}

impl Rings {
    /// The rings as GPUI's inset shadows. GPUI measures an inset shadow's
    /// spread from the border box, as CSS does for a box with no border,
    /// which a ringed swatch has not; and it paints its shadows in list
    /// order where CSS paints the first on top, so the deeper ring comes
    /// first.
    fn shadows(&self, theme: &FluentTheme) -> Vec<BoxShadow> {
        let ring = |spread: Pixels, color: Hsla| {
            BoxShadow::new(px(0.), px(0.), color)
                .spread_radius(spread)
                .inset()
        };
        vec![
            ring(self.inner, theme.colors.stroke_focus_1),
            ring(self.outer, self.color),
        ]
    }
}

/// The swatch the pointer is over and the one it is pressing, kept across
/// frames for the picker.
#[derive(Default)]
struct PointerState {
    hovered: Option<usize>,
    pressed: Option<usize>,
}

/// The swatch that last held focus, which the picker's one tab stop goes
/// back to: Fluent's `memorizeCurrent`.
#[derive(Default)]
struct Memory {
    focused: Option<usize>,
}

/// Where a key moves focus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Next,
    Previous,
    RowBelow,
    RowAbove,
    First,
    Last,
}

/// The swatch focus moves to from `current` by `step`, among `count`
/// swatches of which `choosable` can take focus, laid out in rows of
/// `columns` (a row is one row of all of them). Movement wraps at both
/// ends, as Fluent's circular navigation does, and passes over a swatch
/// that cannot take focus. `None` when nothing else can take it.
fn step_from(
    current: usize,
    step: Step,
    count: usize,
    columns: usize,
    choosable: &dyn Fn(usize) -> bool,
) -> Option<usize> {
    if count == 0 {
        return None;
    }
    let linear = |forward: bool| {
        (1..=count)
            .map(|offset| {
                if forward {
                    (current + offset) % count
                } else {
                    (current + count - offset % count) % count
                }
            })
            .find(|&index| choosable(index))
    };
    match step {
        Step::Next => linear(true),
        Step::Previous => linear(false),
        Step::First => (0..count).find(|&index| choosable(index)),
        Step::Last => (0..count).rev().find(|&index| choosable(index)),
        Step::RowBelow | Step::RowAbove => {
            let columns = columns.max(1);
            let rows = count.div_ceil(columns);
            let (row, column) = (current / columns, current % columns);
            (1..=rows)
                .map(|offset| {
                    let row = if step == Step::RowBelow {
                        (row + offset) % rows
                    } else {
                        (row + rows - offset % rows) % rows
                    };
                    row * columns + column
                })
                .find(|&index| index < count && choosable(index))
        }
    }
}

impl RenderOnce for SwatchPicker {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let scope = Arc::new(self.id.clone());
        let count = self.swatches.len();
        let columns = match self.layout {
            SwatchPickerLayout::Row => count.max(1),
            SwatchPickerLayout::Grid { columns } => columns.max(1),
        };
        let grid = matches!(self.layout, SwatchPickerLayout::Grid { .. });
        let gap = self.spacing.gap(cx.fluent());

        let pointer = window.use_keyed_state(
            ElementId::NamedChild(scope.clone(), "fluent-swatch-pointer".into()),
            cx,
            |_, _| PointerState::default(),
        );
        let memory = window.use_keyed_state(
            ElementId::NamedChild(scope.clone(), "fluent-swatch-memory".into()),
            cx,
            |_, _| Memory::default(),
        );
        let handles: Vec<FocusHandle> = (0..count)
            .map(|index| {
                window
                    .use_keyed_state(
                        ElementId::NamedChild(
                            scope.clone(),
                            format!("fluent-swatch-{index}").into(),
                        ),
                        cx,
                        |_, cx| cx.focus_handle(),
                    )
                    .read(cx)
                    .clone()
            })
            .collect();
        let choosable: Vec<bool> = self.swatches.iter().map(Swatch::is_choosable).collect();

        // The swatch that has focus now is the one the tab stop comes back
        // to. It is written down without a redraw: nothing on screen
        // depends on it until focus leaves.
        let focused = handles.iter().position(|handle| handle.is_focused(window));
        if let Some(focused) = focused {
            memory.update(cx, |memory, _| memory.focused = Some(focused));
        }
        let remembered = memory
            .read(cx)
            .focused
            .filter(|&index| choosable.get(index) == Some(&true));
        let stop = remembered.or_else(|| choosable.iter().position(|&choosable| choosable));
        let (hovered, pressed) = {
            let pointer = pointer.read(cx);
            (pointer.hovered, pointer.pressed)
        };

        let on_key = {
            let handles = handles.clone();
            let choosable = choosable.clone();
            let mode = self.focus_mode;
            move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
                if mode == SwatchPickerFocusMode::Tab || event.keystroke.modifiers.modified() {
                    return;
                }
                let Some(current) = handles.iter().position(|handle| handle.is_focused(window))
                else {
                    return;
                };
                let rtl = LayoutDirection::global(cx).is_rtl();
                let step = match (event.keystroke.key.as_str(), grid) {
                    ("right", _) if rtl => Step::Previous,
                    ("right", _) => Step::Next,
                    ("left", _) if rtl => Step::Next,
                    ("left", _) => Step::Previous,
                    ("down", false) => Step::Next,
                    ("up", false) => Step::Previous,
                    ("down", true) => Step::RowBelow,
                    ("up", true) => Step::RowAbove,
                    ("home", _) => Step::First,
                    ("end", _) => Step::Last,
                    _ => return,
                };
                let target = step_from(current, step, handles.len(), columns, &|index| {
                    choosable[index]
                });
                cx.stop_propagation();
                window.prevent_default();
                if let Some(target) = target {
                    window.focus(&handles[target], cx);
                }
            }
        };

        let edge = self.size.edge();
        let radius = {
            let theme = cx.fluent();
            match self.shape {
                SwatchShape::Square => theme.radius.none,
                SwatchShape::Rounded => theme.radius.medium,
                SwatchShape::Circular => theme.radius.circular,
            }
        };
        let selected = self.selected.clone();
        let mut cells: Vec<AnyElement> = Vec::with_capacity(count);
        for (index, swatch) in self.swatches.into_iter().enumerate() {
            let is_selected = swatch.is_choosable()
                && selected
                    .as_ref()
                    .is_some_and(|value| *value == swatch.value);
            let handle = &handles[index];
            let interaction = if !swatch.is_choosable() {
                Interaction::Rest
            } else if pressed == Some(index) && hovered == Some(index) {
                Interaction::Pressed
            } else if crate::focus::is_focus_visible(handle, window) {
                Interaction::Focus
            } else if hovered == Some(index) {
                Interaction::Hover
            } else {
                Interaction::Rest
            };
            let tab_stop = match self.focus_mode {
                SwatchPickerFocusMode::Tab => true,
                SwatchPickerFocusMode::Arrow => stop == Some(index),
            };
            let look = Look {
                edge,
                icon_edge: self.size.icon(),
                radius,
                rings: rings(cx.fluent(), self.size, is_selected, interaction),
            };
            cells.push(swatch_element(
                swatch,
                SwatchContext {
                    index,
                    count,
                    grid,
                    selected: is_selected,
                    tab_stop,
                    handle: handle.clone(),
                    look,
                    pointer: pointer.clone(),
                    on_change: self.on_change.clone(),
                },
                window,
                cx,
            ));
        }

        let root = div()
            .id(self.id)
            .test_support()
            .map(crate::row::block_row_keys)
            .gap(gap)
            .when_some(self.accessibility_label, |root, label| {
                root.aria_label(label)
            })
            .on_key_down(on_key);
        if grid {
            let mut rows: Vec<AnyElement> = Vec::new();
            let mut cells = cells.into_iter();
            let mut row_index = 0;
            loop {
                let row: Vec<AnyElement> = cells.by_ref().take(columns).collect();
                if row.is_empty() {
                    break;
                }
                row_index += 1;
                rows.push(
                    div()
                        .id(part::row(row_index))
                        .test_support()
                        .role(Role::Row)
                        .flex_row_dir(cx)
                        .gap(gap)
                        .children(row)
                        .into_any_element(),
                );
            }
            root.role(Role::Grid)
                .aria_row_count(rows.len())
                .aria_column_count(columns)
                .flex()
                .flex_col()
                .children(rows)
                .refine_style(&self.style)
        } else {
            // AccessKit reads the set's size from the group, not from the
            // radios, which give it too.
            root.role(Role::RadioGroup)
                .aria_orientation(accesskit::Orientation::Horizontal)
                .aria_size_of_set(count)
                .flex_row_dir(cx)
                .children(cells)
                .refine_style(&self.style)
        }
    }
}

/// How a swatch is drawn.
struct Look {
    edge: Pixels,
    icon_edge: Pixels,
    radius: Pixels,
    rings: Option<Rings>,
}

/// What a swatch needs from its picker.
struct SwatchContext {
    index: usize,
    count: usize,
    grid: bool,
    selected: bool,
    tab_stop: bool,
    handle: FocusHandle,
    look: Look,
    pointer: gpui_kit::Entity<PointerState>,
    on_change: Option<ChangeHandler>,
}

/// One swatch: its frame and what it shows, its rings, and its input.
fn swatch_element(
    swatch: Swatch,
    context: SwatchContext,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let SwatchContext {
        index,
        count,
        grid,
        selected,
        tab_stop,
        handle,
        look,
        pointer,
        on_change,
    } = context;
    let choosable = swatch.is_choosable();
    let label = swatch
        .accessibility_label
        .clone()
        .unwrap_or_else(|| swatch.value.clone());
    let ringed = look.rings.is_some();
    // Fluent draws the disabled icon across a colour swatch only.
    let prohibited = swatch.disabled && matches!(swatch.content, Content::Color(_));
    // CSS sizes a background to the box inside the border and repeats it
    // under the border, which shows through Fluent's transparent one: a
    // gradient's far ends wrap round into the opposite edge. GPUI's
    // background spans the whole box, so a square swatch at rest is painted
    // as the tiles CSS would draw; a rounded one, whose corners a
    // rectangular clip cannot follow, keeps one background across its whole
    // box, which only a gradient tells apart.
    let tiled = matches!(swatch.content, Content::Color(_)) && !ringed && look.radius == px(0.);

    let mut element = div()
        .id(part::swatch(index + 1))
        .test_support()
        .relative()
        .flex_none()
        .size(look.edge)
        .rounded(look.radius)
        // Not `overflow_hidden`: GPUI clips a box's children to the inside
        // of its border, where a colour's tiles and a picture reach under
        // the border. Each layer clips itself.
        .flex()
        .items_center()
        .justify_center()
        .aria_label(label)
        .map(|element| {
            if grid {
                element.role(Role::GridCell).aria_selected(selected)
            } else {
                element
                    .role(Role::RadioButton)
                    .aria_toggled(if selected {
                        Toggled::True
                    } else {
                        Toggled::False
                    })
                    .aria_position_in_set(index)
                    .aria_size_of_set(count)
            }
        });

    // The frame. A ring takes the border's place, as Fluent's `border:
    // none` does; at rest the border is there, transparent unless the
    // swatch was given a colour for it.
    let thin = cx.fluent().stroke.thin;
    element = {
        let theme = cx.fluent();
        match &swatch.content {
            Content::Empty => element
                .bg(theme.colors.transparent_background)
                .border(thin)
                .border_dashed()
                .border_color(theme.colors.neutral_foreground_4),
            _ if ringed => element,
            _ => element.border(thin).border_color(
                swatch
                    .border_color
                    .unwrap_or(theme.colors.transparent_stroke),
            ),
        }
    };

    element = match swatch.content {
        Content::Color(background) if tiled => element.child(tiled_background(background, thin)),
        Content::Color(background) => element.bg(background),
        Content::Image(source) => {
            // At rest the picture covers the box inside the border, as CSS's
            // `background-origin: padding-box` has it; a ringed swatch has no
            // border, and the picture covers all of it.
            let border = if ringed { px(0.) } else { thin };
            match load(&source, window, cx) {
                Some(picture) => element.child(picture_layer(picture, border, look.radius)),
                None => element,
            }
        }
        Content::Empty => element,
    };

    let theme = cx.fluent();
    // The rings go over the picture, as CSS paints a box's inset shadows
    // over its background image; GPUI paints them under a box's children,
    // so they are a layer of their own over the picture and under the
    // icons.
    if let Some(rings) = &look.rings {
        element = element.child(
            div()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .rounded(look.radius)
                .shadow(rings.shadows(theme)),
        );
    }
    if let Some(icon) = swatch.icon {
        element = element.child(
            div()
                .id(part::ICON)
                .test_support()
                .absolute()
                .size(look.icon_edge)
                .flex()
                .items_center()
                .justify_center()
                .child(icon),
        );
    }
    if prohibited {
        // CSS clips the icon's shadow at the inside of the swatch's border,
        // which the icon is centred in.
        let inside = (look.edge - look.icon_edge) / 2. - thin;
        element = element.child(disabled_icon(
            look.icon_edge,
            inside,
            theme.colors.neutral_foreground_inverted,
        ));
    }

    if choosable {
        let hover = pointer.clone();
        let down = pointer.clone();
        let up = pointer.clone();
        let out = pointer;
        let value = swatch.value.clone();
        element = element
            .track_focus(&handle.tab_index(0).tab_stop(tab_stop))
            .cursor_pointer()
            // The swatch under a still pointer keeps its look while the
            // keyboard is used, as a control's hover look does.
            .hover_listener_mode(HoverListenerMode::InputModalityIndependent)
            .on_hover(move |hovered: &bool, _, cx| {
                hover.update(cx, |pointer, cx| {
                    if *hovered {
                        pointer.hovered = Some(index);
                    } else if pointer.hovered == Some(index) {
                        pointer.hovered = None;
                    }
                    cx.notify();
                })
            })
            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                down.update(cx, |pointer, cx| {
                    pointer.pressed = Some(index);
                    cx.notify();
                })
            })
            .on_mouse_up(MouseButton::Left, move |_, _, cx| {
                up.update(cx, |pointer, cx| {
                    pointer.pressed = None;
                    cx.notify();
                })
            })
            .on_mouse_up_out(MouseButton::Left, move |_, _, cx| {
                out.update(cx, |pointer, cx| {
                    if pointer.pressed.is_some() {
                        pointer.pressed = None;
                        cx.notify();
                    }
                })
            })
            .on_click(move |_, window, cx| {
                // The swatch handles the click: it does not also reach a
                // clickable element the picker is in.
                cx.stop_propagation();
                if let Some(on_change) = &on_change {
                    on_change(&value, window, cx);
                }
            });
    }
    element
        .refine_style(&swatch.style)
        .a11y_disabled(swatch.disabled)
        .into_any_element()
}

/// Fluent's disabled icon: `ProhibitedFilled` at the icon slot's size, in
/// `neutral_foreground_inverted`, with a black drop shadow a pixel below it.
///
/// It is rasterised from SVG, as the library draws what GPUI cannot: GPUI
/// draws an icon as a single-colour sprite and has no drop-shadow filter.
/// What is painted is clipped `inside` pixels round the icon's box: at the
/// inside of the swatch's border, as the swatch's `overflow: hidden` clips
/// it in CSS.
fn disabled_icon(edge: Pixels, inside: Pixels, color: Hsla) -> impl IntoElement {
    let room = px(DISABLED_SHADOW_ROOM);
    div()
        .id(part::DISABLED_ICON)
        .test_support()
        .absolute()
        .size(edge)
        .child(
            canvas(
                |_, _, _| (),
                move |bounds, _, window, cx| {
                    let scale = window.scale_factor();
                    let origin = window.pixel_snap_point(bounds.origin);
                    let device_edge = (f32::from(edge) * scale).round();
                    let device_room = (f32::from(room) * scale).round();
                    let whole = device_edge + device_room * 2.;
                    // One unit of the icon's grid in device pixels.
                    let unit = device_edge / PROHIBITED_GRID;
                    let around = device_room / unit;
                    let offset = DISABLED_SHADOW_OFFSET * scale / unit;
                    let deviation = DISABLED_SHADOW_BLUR * scale / unit;
                    let key = RasterKey::ProhibitedIcon {
                        whole: f32_bits(whole),
                        around: f32_bits(around),
                        offset: f32_bits(offset),
                        deviation: f32_bits(deviation),
                        color: ColorKey::from_hsla(color),
                    };
                    let clip = ContentMask {
                        bounds: bounds.dilate(inside),
                    };
                    window.with_content_mask(Some(clip), |window| {
                        paint_svg_keyed(
                            key,
                            f32::from(origin.x) * scale - device_room,
                            f32::from(origin.y) * scale - device_room,
                            whole,
                            whole,
                            scale,
                            |_| {
                                Some(format!(
                                    "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{whole}\" height=\"{whole}\" \
                                     viewBox=\"{min} {min} {span} {span}\">\
                                     <defs><filter id=\"s\" x=\"-50%\" y=\"-50%\" width=\"200%\" height=\"200%\">\
                                     <feDropShadow dx=\"0\" dy=\"{offset}\" stdDeviation=\"{deviation}\" \
                                     flood-color=\"#000000\" flood-opacity=\"1\"/></filter></defs>\
                                     <path d=\"{PROHIBITED}\" {paint} filter=\"url(#s)\"/></svg>",
                                    min = -around,
                                    span = PROHIBITED_GRID + around * 2.,
                                    paint = svg_fill(color),
                                ))
                            },
                            window,
                            cx,
                        )
                    });
                },
            )
            .size_full(),
        )
}

/// A background repeated in tiles the size of the box inside the border,
/// the middle tile on that box, and clipped to the border's outer edge:
/// CSS's `background-origin: padding-box` with `background-repeat: repeat`,
/// for a square element whose border is `border` wide.
///
/// The layer is laid out as an absolutely placed child, whose box is the
/// one inside its parent's border: the tile.
fn tiled_background(background: Background, border: Pixels) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |tile, _, window, _| {
            let whole = tile.dilate(border);
            window.with_content_mask(Some(ContentMask { bounds: whole }), |window| {
                for row in -1..=1 {
                    for column in -1..=1 {
                        let origin = point(
                            tile.origin.x + tile.size.width * column as f32,
                            tile.origin.y + tile.size.height * row as f32,
                        );
                        window.paint_quad(fill(
                            Bounds {
                                origin,
                                size: tile.size,
                            },
                            background,
                        ));
                    }
                }
            });
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

/// A decoded picture and its own size.
struct Picture {
    data: Arc<RenderImage>,
    /// Its size in its own pixels, without the margin.
    pixels: Size<f32>,
    /// How many pixels of margin `data` has round the picture.
    margin: f32,
}

/// The picture of an image swatch, covering the box inside the swatch's
/// border from its top-left corner: CSS's `background-size: cover` with no
/// `background-position` and no repeat. What does not fit is cut off at the
/// border's outer edge, as CSS clips a background to the border box; the
/// corners the picture reaches are rounded.
///
/// The layer is laid out as an absolutely placed child, whose box is the
/// one inside its parent's border, `border` wide.
fn picture_layer(picture: Picture, border: Pixels, radius: Pixels) -> impl IntoElement {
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
                move |inside, _, window, _| {
                    let Picture {
                        data,
                        pixels,
                        margin,
                    } = &picture;
                    let area = inside.dilate(border);
                    let scale = (inside.size.width / px(pixels.width))
                        .max(inside.size.height / px(pixels.height));
                    let whole = Bounds {
                        origin: inside.origin,
                        size: size(px(pixels.width * scale), px(pixels.height * scale)),
                    };
                    // The picture with its margin, of which only the picture
                    // is shown.
                    let around = px(margin * scale);
                    let drawn = whole.dilate(around);
                    let shown = whole.intersect(&area);
                    let half = area.size.width.min(area.size.height) / 2.;
                    let corner = (radius - border).max(px(0.)).min(half);
                    let right = shown.right() >= inside.right();
                    let bottom = shown.bottom() >= inside.bottom();
                    let radii = Corners {
                        top_left: corner,
                        top_right: if right { corner } else { px(0.) },
                        bottom_right: if right && bottom { corner } else { px(0.) },
                        bottom_left: if bottom { corner } else { px(0.) },
                    };
                    // An error is the renderer's atlas refusing the picture:
                    // there is then nothing to draw.
                    let _ = window.paint_image(shown, drawn, radii, data.clone(), 0, false);
                },
            )
            .size_full(),
        )
}

/// How many pixels of margin a loaded picture is given: its outermost
/// pixels repeated round it, so that the edge of the picture where the
/// swatch cuts it is drawn from the picture and not blended with nothing.
const MARGIN: usize = 1;

/// A copy of a decoded picture with its outermost pixels repeated
/// [`MARGIN`] deep all round. Only the first frame is kept.
fn with_margin(data: Arc<RenderImage>) -> Arc<RenderImage> {
    let pixels = data.size(0);
    let (width, height) = (
        pixels.width.0.max(0) as usize,
        pixels.height.0.max(0) as usize,
    );
    let Some(bytes) = data.as_bytes(0).filter(|_| width > 0 && height > 0) else {
        return data;
    };
    let mut framed = Vec::with_capacity((width + 2 * MARGIN) * (height + 2 * MARGIN) * 4);
    let mut row = |y: usize| {
        let line = &bytes[y * width * 4..(y + 1) * width * 4];
        for _ in 0..MARGIN {
            framed.extend_from_slice(&line[..4]);
        }
        framed.extend_from_slice(line);
        for _ in 0..MARGIN {
            framed.extend_from_slice(&line[(width - 1) * 4..]);
        }
    };
    for _ in 0..MARGIN {
        row(0);
    }
    for y in 0..height {
        row(y);
    }
    for _ in 0..MARGIN {
        row(height - 1);
    }
    match image::RgbaImage::from_raw(
        (width + 2 * MARGIN) as u32,
        (height + 2 * MARGIN) as u32,
        framed,
    ) {
        Some(buffer) => Arc::new(RenderImage::new(smallvec::smallvec![image::Frame::new(
            buffer
        )])),
        None => data,
    }
}

/// Decodes a picture held as bytes, with its margin.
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

/// Loads and decodes a picture from a path, a URL or an embedded asset,
/// with its margin.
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

/// The picture `source` names, once GPUI's asset cache has it: `None` while
/// it loads (the view is drawn again when it is ready) and when it cannot
/// be loaded, which leaves the swatch empty.
fn load(source: &ImageSource, window: &mut Window, cx: &mut App) -> Option<Picture> {
    let (loaded, margin) = match source {
        ImageSource::Render(data) => (Some(Ok(data.clone())), 0),
        ImageSource::Image(image) => (window.use_asset::<FromBytes>(image, cx), MARGIN),
        ImageSource::Resource(resource) => (window.use_asset::<FromResource>(resource, cx), MARGIN),
        ImageSource::Custom(load) => (load(window, cx), 0),
    };
    let data = loaded?.ok()?;
    let whole = data.size(0);
    let pixels = size(
        (whole.width.0 - 2 * margin as i32) as f32,
        (whole.height.0 - 2 * margin as i32) as f32,
    );
    (data.frame_count() > 0 && pixels.width > 0. && pixels.height > 0.).then_some(Picture {
        data,
        pixels,
        margin: margin as f32,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(_: usize) -> bool {
        true
    }

    #[test]
    fn a_row_wraps_at_both_ends() {
        assert_eq!(step_from(0, Step::Next, 4, 4, &all), Some(1));
        assert_eq!(step_from(3, Step::Next, 4, 4, &all), Some(0));
        assert_eq!(step_from(0, Step::Previous, 4, 4, &all), Some(3));
    }

    #[test]
    fn a_swatch_that_cannot_take_focus_is_passed_over() {
        let not_two = |index: usize| index != 2;
        assert_eq!(step_from(1, Step::Next, 4, 4, &not_two), Some(3));
        assert_eq!(step_from(3, Step::Previous, 4, 4, &not_two), Some(1));
        assert_eq!(step_from(0, Step::First, 4, 4, &|index| index > 1), Some(2));
        assert_eq!(step_from(0, Step::Last, 4, 4, &not_two), Some(3));
    }

    #[test]
    fn up_and_down_move_by_a_row_and_wrap() {
        // Nine swatches in rows of three.
        assert_eq!(step_from(1, Step::RowBelow, 9, 3, &all), Some(4));
        assert_eq!(step_from(7, Step::RowBelow, 9, 3, &all), Some(1));
        assert_eq!(step_from(1, Step::RowAbove, 9, 3, &all), Some(7));
        // Seven in rows of three: the last row has one, and the second
        // column wraps past it.
        assert_eq!(step_from(4, Step::RowBelow, 7, 3, &all), Some(1));
    }
}
