//! InfoLabel: a label followed by an info button, which opens a small
//! surface that says more about what the label names.
//!
//! The label is a [`Label`] and takes its size, weight and required marker.
//! The button is a [`gpui_kit::base::Button`] and the surface a
//! [`gpui_kit::base::Popover`]: opening on a click or on Enter and Space,
//! closing on Escape and on a press outside, and where focus goes and
//! returns to are Base's. This file owns the Fluent look of both, and where
//! the surface sits: above the button and starting beside it, its arrow on
//! the button's centre, which is Fluent UI React's `above-start`.

use std::rc::Rc;

use fluent_assets::IconName;
use fluent_theme::{ActiveFluentTheme as _, FluentTheme};
use gpui_kit::base::{
    LayoutDirection, LogicalStyledExt as _, Selectable, StyledExt as _, TestSupportExt as _,
};
use gpui_kit::{
    Anchor, AnyElement, App, Div, ElementId, FocusHandle, FontFeatures, Hsla,
    InteractiveElement as _, IntoElement, ParentElement, Pixels, RenderOnce, Role, SharedString,
    Stateful, StatefulInteractiveElement as _, StyleRefinement, Styled, Window, div,
    prelude::FluentBuilder as _, px,
};
use smallvec::SmallVec;

use crate::access_key::AccessKey;
use crate::focus::{focus_outline, is_focus_visible};
use crate::paint::border_on;
use crate::pointer::{GroupPressStyle as _, Hover, HoverStyle as _};
use crate::popover::{
    ARROW_HEIGHT_MEDIUM, ARROW_HEIGHT_SMALL, SurfacePlacement, SurfaceShape, elevated, entrance,
};
use crate::{FluentSize, Icon, Label, LabelWeight, Sizable, TextRole};

/// The element ids of an info label's parts, below the info label's own id.
///
/// With `test-support` each part is observed under its id, so a UI test or
/// the reference suite can find the box the part was laid out at. Named as
/// `reference/cases/infolabel.md` names them.
pub mod part {
    /// The label, a [`Label`](crate::Label).
    pub const LABEL: &str = "info-label-text";
    /// The required marker, inside the label.
    pub const REQUIRED: &str = crate::label::part::REQUIRED;
    /// The info button.
    pub const INFO_BUTTON: &str = "info-button";
    /// The box of the button's glyph, regular or filled.
    pub const ICON: &str = "info-icon";
    /// The surface the button opens: the box that carries the fill, the
    /// stroke, the corner radius and the padding. It is laid out in the
    /// window's overlay layer, not in the info label's box.
    pub const SURFACE: &str = "info-surface";
    /// The box the surface's arrow is laid out in: the bounds of the rotated
    /// square whose corner points at the button.
    pub const ARROW: &str = "info-surface-arrow";
}

/// What the button is called when nothing else is said: Fluent UI React's
/// `aria-label`. The label's text is read before it.
const INFO_BUTTON_LABEL: &str = "information";

/// The widest the surface's content gets before its text wraps. Fluent's own
/// length, in no token: `maxWidth: '264px'` on the InfoButton's surface.
const SURFACE_MAX_WIDTH: Pixels = px(264.);

/// How far the large button's box stands out of the label's line, above and
/// below. Fluent's own length, in no token: `marginTop: '-1px'`.
const LARGE_BUTTON_OUTSET: Pixels = px(1.);

/// The name of the group the button's glyph follows a press by. The
/// pointer's place is the button's one [`Hover`] answer.
const BUTTON_GROUP: &str = "fluent-info-button";

type OpenChangeHandler = Rc<dyn Fn(&bool, &mut Window, &mut App)>;

/// What the surface holds.
enum Info {
    /// Words, which wrap at the surface's maximum width.
    Text(SharedString),
    /// Anything else.
    Content(AnyElement),
}

/// A Fluent 2 info label: a label with an info button after it.
///
/// The button opens a small surface above itself that holds the
/// [`info`](Self::info). Without any, there is no button and this is a
/// [`Label`].
///
/// The open state lives in Base, keyed by the info label's id. Pass
/// [`open`](Self::open) to control it and
/// [`on_open_change`](Self::on_open_change) to hear what it would like next.
///
/// ```ignore
/// InfoLabel::new("paper-size", "Paper size")
///     .info("Used for every page of the document.")
///     .required(true)
/// ```
#[derive(IntoElement)]
#[must_use]
pub struct InfoLabel {
    id: ElementId,
    text: SharedString,
    info: Option<Info>,
    size: Option<FluentSize>,
    weight: LabelWeight,
    required: bool,
    disabled: bool,
    /// What to underline for a control that has the access key itself.
    underline_key: Option<AccessKey>,
    access_key: Option<AccessKey>,
    control: Option<FocusHandle>,
    button_label: SharedString,
    open: Option<bool>,
    default_open: bool,
    on_open_change: Option<OpenChangeHandler>,
    focus_handle: Option<FocusHandle>,
    tab_index: isize,
    tab_stop: bool,
    style: StyleRefinement,
}

impl InfoLabel {
    /// A regular, medium label that shows `text`, with no info yet.
    pub fn new(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            text: text.into(),
            info: None,
            size: None,
            weight: LabelWeight::default(),
            required: false,
            disabled: false,
            underline_key: None,
            access_key: None,
            control: None,
            button_label: SharedString::new_static(INFO_BUTTON_LABEL),
            open: None,
            default_open: false,
            on_open_change: None,
            focus_handle: None,
            tab_index: 0,
            tab_stop: true,
            style: StyleRefinement::default(),
        }
    }

    /// Underlines `key` in the label while the window shows its access keys.
    #[cfg(feature = "field")]
    pub(crate) fn underline_key(mut self, key: Option<AccessKey>) -> Self {
        self.underline_key = key;
        self
    }

    /// The control the label names, which a click on the text focuses: see
    /// [`Label::for_control`]. The info button still opens the surface.
    pub fn for_control(mut self, control: &FocusHandle) -> Self {
        self.control = Some(control.clone());
        self
    }

    /// The access key: Alt and the key focus the control that
    /// [`for_control`](Self::for_control) names, not the info button. See
    /// [`Label::access_key`].
    pub fn access_key(mut self, key: impl Into<AccessKey>) -> Self {
        self.access_key = Some(key.into());
        self
    }

    /// The label's text, which is also the name of the control it labels.
    pub fn text(&self) -> &SharedString {
        &self.text
    }

    /// Sets what the surface says, as words: they wrap at the surface's
    /// maximum width, and are what a screen reader is told the surface says.
    pub fn info(mut self, info: impl Into<SharedString>) -> Self {
        self.info = Some(Info::Text(info.into()));
        self
    }

    /// Sets what the surface holds to any element, for more than words: a
    /// text with a link after it, say. The element is laid out in a box no
    /// wider than the surface's maximum width.
    pub fn info_content(mut self, content: impl IntoElement) -> Self {
        self.info = Some(Info::Content(content.into_any_element()));
        self
    }

    /// Whether there is info, and so a button.
    pub fn has_info(&self) -> bool {
        self.info.is_some()
    }

    /// The size set on this component; `None` when it follows
    /// [`control_size`](crate::control_size).
    pub fn size(&self) -> Option<FluentSize> {
        self.size
    }

    /// Sets the label's weight. A large label is semibold whatever this
    /// says.
    pub fn with_weight(mut self, weight: LabelWeight) -> Self {
        self.weight = weight;
        self
    }

    /// The weight asked for.
    pub fn weight(&self) -> LabelWeight {
        self.weight
    }

    /// Marks the label as naming a control that must be filled in, with a
    /// `*` after the text and before the button.
    ///
    /// The marker is drawn only: see [`Label::required`].
    pub fn required(mut self, required: bool) -> Self {
        self.required = required;
        self
    }

    /// Whether the label carries the required marker.
    pub fn is_required(&self) -> bool {
        self.required
    }

    /// Greys the label, its marker included, to match a disabled control.
    /// The button is not disabled: what a control is for can be read while
    /// the control is off.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Whether the label is greyed.
    pub fn is_disabled(&self) -> bool {
        self.disabled
    }

    /// Sets what the button is called after the label's text: a button
    /// beside "Paper size" is named "Paper size information" unless this
    /// says otherwise.
    pub fn info_button_label(mut self, label: impl Into<SharedString>) -> Self {
        self.button_label = label.into();
        self
    }

    /// Controls whether the surface is open.
    ///
    /// A controlled info label still reports every change it would like
    /// through [`on_open_change`](Self::on_open_change); the caller decides.
    pub fn open(mut self, open: bool) -> Self {
        self.open = Some(open);
        self
    }

    /// Whether an uncontrolled info label starts with its surface open.
    pub fn default_open(mut self, open: bool) -> Self {
        self.default_open = open;
        self
    }

    /// Called with the open state the surface would like next: `true` when
    /// the button is activated, `false` on Escape, on a press outside, and
    /// when the button is activated again.
    pub fn on_open_change(
        mut self,
        handler: impl Fn(&bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_open_change = Some(Rc::new(handler));
        self
    }

    /// Uses a focus handle the caller owns for the info button. The control
    /// that the label names is [`for_control`](Self::for_control)'s.
    pub fn track_focus(mut self, focus_handle: &FocusHandle) -> Self {
        self.focus_handle = Some(focus_handle.clone());
        self
    }

    /// Sets the button's focus traversal index. The default is `0`.
    pub fn tab_index(mut self, tab_index: isize) -> Self {
        self.tab_index = tab_index;
        self
    }

    /// Sets whether Tab stops at the button. The default is `true`.
    pub fn tab_stop(mut self, tab_stop: bool) -> Self {
        self.tab_stop = tab_stop;
        self
    }
}

impl Sizable for InfoLabel {
    fn with_size(mut self, size: FluentSize) -> Self {
        self.size = Some(size);
        self
    }
}

impl Styled for InfoLabel {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// The lengths of the button at one size.
#[derive(Clone, Copy)]
struct ButtonMetrics {
    /// The edge of the glyph: Fluent draws one for each size of label.
    glyph: Pixels,
    /// The padding round the glyph.
    padding: Pixels,
    /// How far the button stands out of the label's line, above and below.
    outset: Pixels,
    regular: IconName,
    filled: IconName,
}

impl ButtonMetrics {
    fn new(size: FluentSize, theme: &FluentTheme) -> Self {
        let spacing = &theme.spacing.vertical;
        match size {
            FluentSize::Small => Self {
                glyph: px(12.),
                padding: spacing.xs,
                outset: spacing.xxs,
                regular: IconName::Info12,
                filled: IconName::Info12Filled,
            },
            FluentSize::Medium => Self {
                glyph: px(16.),
                padding: spacing.xs,
                outset: spacing.xxs,
                regular: IconName::Info16,
                filled: IconName::Info16Filled,
            },
            FluentSize::Large => Self {
                glyph: px(20.),
                padding: spacing.xxs,
                outset: LARGE_BUTTON_OUTSET,
                regular: IconName::Info,
                filled: IconName::InfoFilled,
            },
        }
    }

    /// The edge of the button's box.
    fn edge(&self) -> Pixels {
        self.glyph + self.padding * 2.
    }
}

/// The info button, as the trigger Base's popover marks open.
#[derive(IntoElement)]
struct InfoButton {
    metrics: ButtonMetrics,
    name: SharedString,
    focus_handle: FocusHandle,
    tab_index: isize,
    tab_stop: bool,
    open: bool,
}

impl Selectable for InfoButton {
    fn selected(mut self, selected: bool) -> Self {
        self.open = selected;
        self
    }

    fn is_selected(&self) -> bool {
        self.open
    }
}

impl RenderOnce for InfoButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let pointer = Hover::of(part::INFO_BUTTON, window);
        let hovered = pointer.is_on();
        let theme = cx.fluent();
        let c = &theme.colors;
        let metrics = self.metrics;
        // The fill is transparent in the light and the dark theme in every
        // state; high contrast fills a hovered, pressed or open button.
        let (fill, glyph) = match self.open {
            true => (
                c.transparent_background_selected,
                c.neutral_foreground_2_brand_selected,
            ),
            false => (c.transparent_background, c.neutral_foreground_2),
        };
        let (hover_fill, hover_glyph) = (
            c.transparent_background_hover,
            c.neutral_foreground_2_brand_hover,
        );
        let (pressed_fill, pressed_glyph) = (
            c.transparent_background_pressed,
            c.neutral_foreground_2_brand_pressed,
        );

        // Fluent shows the regular glyph at rest and the filled one under
        // the pointer and while the surface is open. GPUI paints a glyph in
        // the colour set on the glyph itself, so the pointer's colour goes
        // on the glyph, and a press reaches it as a member of the button's
        // group.
        let over_box = |name: IconName, id: &'static str| {
            Icon::new(name)
                .into_svg(metrics.glyph, glyph)
                .id(id)
                .absolute()
                .top_0()
                .left_0()
        };
        let regular = (!self.open).then(|| {
            over_box(metrics.regular, "regular").when(hovered, |regular| regular.invisible())
        });
        let filled = over_box(metrics.filled, "filled")
            .when(!self.open && !hovered, |filled| filled.invisible())
            .when(hovered, |filled| filled.text_color(hover_glyph))
            .group_pressed(BUTTON_GROUP, |style| style.text_color(pressed_glyph));

        let focused = is_focus_visible(&self.focus_handle, window);
        let button = gpui_kit::base::Button::new(part::INFO_BUTTON)
            .track_focus(&self.focus_handle)
            .tab_index(self.tab_index)
            .tab_stop(self.tab_stop)
            .accessibility_label(self.name)
            .aria_expanded(self.open)
            .map(|button| crate::expand::popover(button, self.open, &self.focus_handle))
            .group(BUTTON_GROUP)
            .relative()
            .flex_none()
            .size(metrics.edge())
            .rounded(theme.radius.medium)
            .bg(fill)
            .hover_on(hovered, |style| style.bg(hover_fill))
            .cursor_pointer()
            .active(|style| style.bg(pressed_fill))
            .child(
                div()
                    .id(part::ICON)
                    .test_support()
                    .relative()
                    .flex_none()
                    .size(metrics.glyph)
                    .children(regular)
                    .child(filled),
            )
            // The ring is outside the button's box, as Fluent's is.
            .when(focused, |this| this.child(focus_outline(theme, window)));
        pointer.track(button)
    }
}

/// The surface's resolved presentation.
struct Surface {
    shape: SurfaceShape,
    foreground: Hsla,
    padding: Pixels,
    text_size: Pixels,
    line_height: Pixels,
    font_family: SharedString,
    font_features: FontFeatures,
    /// Where the arrow's centre is, from the start edge of the surface's
    /// box.
    arrow_centre: Pixels,
    /// How far the surface's start edge is from the button's.
    shift: Pixels,
    rtl: bool,
}

impl Surface {
    /// Fluent's InfoButton opens a small Popover from a small or medium
    /// label and a medium one from a large label, each with an arrow.
    fn new(size: FluentSize, button_edge: Pixels, theme: &FluentTheme, rtl: bool) -> Self {
        let c = &theme.colors;
        let (padding, arrow, text) = match size {
            FluentSize::Small | FluentSize::Medium => (
                theme.spacing.horizontal.m,
                ARROW_HEIGHT_SMALL,
                theme.typography.caption_1,
            ),
            FluentSize::Large => (
                theme.spacing.horizontal.l,
                ARROW_HEIGHT_MEDIUM,
                theme.typography.body_1,
            ),
        };
        let stroke_width = theme.stroke.thin;
        // Fluent keeps the arrow's square twice the surface's radius from
        // the corner (`arrowPadding`), inside the stroke, and the square is
        // `arrow * sqrt(2)` wide: its centre is 13.24px in for the 6px arrow
        // and 14.66px for the 8px one. GPUI lays out on whole pixels.
        let half_square = arrow * std::f32::consts::FRAC_1_SQRT_2;
        let arrow_centre = (stroke_width + theme.radius.medium * 2. + half_square).round();
        Self {
            shape: SurfaceShape {
                position: SurfacePlacement::Above,
                arrow: Some(arrow),
                fill: c.neutral_background_1,
                stroke: c.transparent_stroke,
                stroke_width,
                radius: theme.radius.medium,
                tip_radius: theme.radius.small,
                shadow: theme.shadows.shadow_16.clone(),
            },
            foreground: c.neutral_foreground_1,
            padding,
            text_size: text.size,
            line_height: text.line_height,
            font_family: theme.font_family.clone(),
            font_features: theme.font_features.clone(),
            arrow_centre,
            // The arrow points at the middle of the button.
            shift: button_edge / 2. - arrow_centre,
            rtl,
        }
    }

    /// The height of the arrow, which is how far the surface stands from
    /// the button.
    fn gap(&self) -> Pixels {
        self.shape.arrow.unwrap_or(px(0.))
    }

    fn render(self, info: Info, cx: &App) -> AnyElement {
        let stroke_width = self.shape.stroke_width;
        let fill = self.shape.fill;
        // Fluent's `note`: what it says is its name, where it is words.
        let name = match &info {
            Info::Text(text) => Some(text.clone()),
            Info::Content(_) => None,
        };
        let content = match info {
            // Drawn as plain text: the note already says the words.
            Info::Text(text) => text.into_any_element(),
            Info::Content(content) => content,
        };
        let body = div()
            .id(part::SURFACE)
            .role(Role::Note)
            .when_some(name, |this, name| this.aria_label(name))
            // The maximum is the content's: the padding and the stroke are
            // outside it.
            .max_w(SURFACE_MAX_WIDTH + (self.padding + stroke_width) * 2.)
            .p(self.padding)
            .rounded(self.shape.radius)
            .border(stroke_width)
            .border_color(border_on(fill, self.shape.stroke))
            .bg(fill)
            .text_color(self.foreground)
            .text_size(self.text_size)
            .line_height(self.line_height)
            .font_family(self.font_family)
            .font_features(self.font_features);
        // An absolute child is placed from its parent's padding edge.
        let arrow_at = self.arrow_centre - stroke_width;
        let body = ArrowAt {
            body,
            at: arrow_at,
            rtl: self.rtl,
            content,
            arrow: SmallVec::new(),
        };
        let shift = if self.rtl { -self.shift } else { self.shift };
        let surface = elevated(self.shape, part::ARROW, body, std::iter::empty()).left(shift);
        entrance(surface, part::SURFACE, SurfacePlacement::Above, cx)
    }
}

/// A surface's body whose arrow is not at the middle of its edge.
///
/// [`elevated`] gives the body its arrow as a child laid out at the middle
/// of the body's edge, which is where a Popover's and a Tooltip's is. An
/// InfoLabel's is a fixed distance from the surface's start, so the body is
/// given no other child by `elevated` (the content is already here), and
/// puts what it is given, the arrow, in a box of no width at that distance:
/// the middle of that box's edge is where the arrow belongs.
struct ArrowAt {
    body: Stateful<Div>,
    /// The arrow's centre, from the padding edge at the surface's start.
    at: Pixels,
    rtl: bool,
    content: AnyElement,
    arrow: SmallVec<[AnyElement; 1]>,
}

impl ParentElement for ArrowAt {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.arrow.extend(elements);
    }
}

impl IntoElement for ArrowAt {
    type Element = AnyElement;

    fn into_element(self) -> Self::Element {
        let place = div().absolute().top_0().bottom_0().w(px(0.));
        let place = match self.rtl {
            true => place.right(self.at),
            false => place.left(self.at),
        };
        self.body
            .test_support()
            // Before the content, as CSS paints it: over the body's fill and
            // stroke, under what the body holds.
            .child(place.children(self.arrow))
            .child(self.content)
            .into_any_element()
    }
}

/// The key under which the button of the info label `id` keeps its focus
/// handle.
fn button_key(id: &ElementId) -> ElementId {
    ElementId::NamedChild(std::sync::Arc::new(id.clone()), part::INFO_BUTTON.into())
}

impl RenderOnce for InfoLabel {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let focus_handle = self.focus_handle.clone().unwrap_or_else(|| {
            window
                .use_keyed_state(button_key(&self.id), cx, |_, cx| cx.focus_handle())
                .read(cx)
                .clone()
        });
        let rtl = LayoutDirection::global(cx).is_rtl();
        let theme = cx.fluent();
        // Fluent's root is a line of the text it is set in, with the label
        // and the button at its top: a small label's 16px line is in a root
        // as tall as a line of body text. The reference measures 20px at
        // small and medium and 22px, the label's own line, at large.
        let size = crate::size::resolve_control_size(self.size, cx);
        let label_line = TextRole::for_control(size).token(theme).line_height;
        let line = label_line.max(theme.typography.body_1.line_height);

        let label = Label::new(self.text.clone())
            .with_id(part::LABEL)
            .with_size(size)
            .with_weight(self.weight)
            .underline_key(self.underline_key)
            .when_some(self.access_key, Label::access_key)
            .when_some(self.control.as_ref(), Label::for_control)
            .required(self.required)
            .disabled(self.disabled);
        let root = div()
            .id(self.id.clone())
            .test_support()
            .flex_row_dir(cx)
            .flex_none()
            .items_start()
            .min_h(line)
            .child(label);
        let Some(info) = self.info else {
            return root.refine_style(&self.style);
        };

        let metrics = ButtonMetrics::new(size, theme);
        let surface = Surface::new(size, metrics.edge(), theme, rtl);
        let button = InfoButton {
            metrics,
            // As Fluent names it: the label's text, then the button's own.
            name: format!("{} {}", self.text, self.button_label).into(),
            focus_handle,
            tab_index: self.tab_index,
            tab_stop: self.tab_stop,
            open: false,
        };
        // Closed while a modal dialog it does not host is open over it.
        let blocked = crate::popover::is_popup_blocked_by_modal(&self.id, window, cx);
        // Base anchors the surface's bottom corner at the button's start to
        // the button's top corner there; the surface moves along from it.
        let popover = gpui_kit::base::Popover::new("info")
            .anchor(Anchor::BottomLeft)
            .offset(surface.gap())
            .default_open(self.default_open && !blocked)
            .when_some(
                if blocked { Some(false) } else { self.open },
                |this, open| this.open(open),
            )
            .when_some(self.on_open_change, |this, handler| {
                this.on_open_change(move |open, window, cx| handler(open, window, cx))
            })
            .trigger(button)
            .content(move |_, _, cx| crate::layer::in_base_popup(surface.render(info, cx)))
            // The box Base anchors to is the button's: no gap after the
            // label, and taller than the line, out of which it stands by
            // the same amount above and below.
            .flex_none()
            .my(-metrics.outset);
        root.child(popover).refine_style(&self.style)
    }
}
