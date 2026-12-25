//! Tag, InteractionTag and TagGroup: a short label for a thing, which may be
//! removed, or pressed, or both.
//!
//! Fluent has two tags. A [`Tag`] is one thing: a label, or one button whose
//! activation removes it. An [`InteractionTag`] is two buttons side by side:
//! a primary one that does something with the tag, and an optional secondary
//! one that removes it, the two drawn as one shape with a stroke between
//! them. A [`TagGroup`] lays tags out in a row, gives them one size and
//! appearance, and moves focus between them with the arrow keys; with
//! [`overflow`](TagGroup::overflow) it hides the tags it has no room for
//! behind a tag reading "+N", which opens a menu of them.
//!
//! Either tag may lead with [`media`](Tag::media), an [`Avatar`] the tag
//! sizes and shapes to itself, and may have a
//! [`secondary_text`](Tag::secondary_text) under its label.
//!
//! Activation, focus, disabled handling and the button role are
//! [`gpui_kit::base::Button`]'s, and a group's arrow keys and toolbar role
//! are [`gpui_kit::base::Toolbar`]'s. This file owns Fluent's presentation,
//! the Delete and Backspace keys, and where focus goes when a tag is removed.

use std::rc::Rc;
use std::sync::Arc;

use fluent_assets::IconName;
use fluent_theme::{ActiveFluentTheme as _, FluentTheme};
use gpui_kit::base::{LogicalStyledExt as _, Selectable, StyledExt as _, TestSupportExt as _};
use gpui_kit::{
    AnyElement, App, BoxShadow, ClickEvent, Div, ElementId, FocusHandle, Hsla,
    InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _, Pixels, RenderOnce,
    Rgba, SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled, Toggled, Window,
    canvas, div, prelude::FluentBuilder as _, px,
};
use smallvec::SmallVec;

use crate::focus::{is_focus_visible, outline, snapped_stroke};
use crate::icon::{IconSlot, dismiss_icon, glyph_pair};
use crate::paint::border_on;
use crate::pointer::{GroupPressStyle as _, Hover, HoverStyle as _};
use crate::{
    Avatar, AvatarShape, AvatarSize, FluentSize, Icon, Menu, MenuItem, MenuTrigger, Overflow,
    OverflowItem, Sizable, Text, TextRole,
};

/// The element ids of a tag's parts, below the tag's own id.
///
/// With `test-support` each part is observed under its id, so a UI test or
/// the reference suite can find the box the part was laid out at. Each is
/// the name `reference/cases/tag.md` measures the part under.
pub mod part {
    /// The glyph before the label, with the space Fluent pads it with.
    pub const ICON: &str = "icon";
    /// The label, with the space Fluent pads it with.
    pub const PRIMARY_TEXT: &str = "primaryText";
    /// The dismiss glyph of a dismissible [`Tag`](super::Tag), padded.
    pub const DISMISS_ICON: &str = "dismissIcon";
    /// The primary button of an [`InteractionTag`](super::InteractionTag).
    pub const PRIMARY: &str = "primary";
    /// The secondary button of an [`InteractionTag`](super::InteractionTag).
    pub const SECONDARY: &str = "secondary";
    /// The media before the label: the slot the avatar is in, with the
    /// space Fluent pads it with.
    pub const MEDIA: &str = "media";
    /// The second line under the label, with the space Fluent pads it with.
    pub const SECONDARY_TEXT: &str = "secondaryText";
    /// The tag of a [`TagGroup`](super::TagGroup) with overflow that reads
    /// "+N" and opens a menu of the tags it hides.
    pub const OVERFLOW_TRIGGER: &str = "trigger";
}

/// The group a primary button's parts follow its press through.
const PRIMARY_GROUP: &str = "fluent-tag-primary";
/// The group a secondary button's parts follow its press through.
const SECONDARY_GROUP: &str = "fluent-tag-secondary";

/// A tag's height at each size. Fluent states these as numbers,
/// `tagHeights`, and the reference measures them: 20, 24 and 32px.
const HEIGHT_EXTRA_SMALL: Pixels = px(20.);
const HEIGHT_SMALL: Pixels = px(24.);
const HEIGHT_MEDIUM: Pixels = px(32.);

/// A tag's glyph edge at each size: the reference measures 12, 16 and 20px,
/// and no token holds a glyph size.
const GLYPH_EXTRA_SMALL: Pixels = px(12.);
pub(crate) const GLYPH_SMALL: Pixels = px(16.);
const GLYPH_MEDIUM: Pixels = px(20.);

/// The space before a tag's media: Fluent pads the media slot with `1px` on
/// its start side, a number in no token.
const MEDIA_INSET: Pixels = px(1.);

/// How far a label with a second line under it is pulled up: Fluent's
/// `marginTop: -2px` on the label, a number in no token.
const PRIMARY_PULL: Pixels = px(2.);

/// The id of the menu a [`TagGroup`] with overflow lists its hidden tags in.
const OVERFLOW_MENU: &str = "overflow-menu";

/// The id of the row a [`TagGroup`] with overflow lays its tags out in.
const OVERFLOW_ROW: &str = "overflow";

type DismissHandler = Rc<dyn Fn(&(), &mut Window, &mut App)>;
type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;
type GroupDismissHandler = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;

/// How large a tag is, on Fluent's own scale for tags.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum TagSize {
    /// 20px tall.
    ExtraSmall,
    /// 24px tall.
    Small,
    /// 32px tall: the default.
    #[default]
    Medium,
}

impl TagSize {
    /// The control tier whose icons the size draws: a tag smaller than small
    /// is a small one.
    fn tier(self) -> FluentSize {
        match self {
            Self::ExtraSmall | Self::Small => FluentSize::Small,
            Self::Medium => FluentSize::Medium,
        }
    }
}

/// The three control tiers on the tag scale: small and medium are the tag
/// sizes of the same name, and large, which tags do not have, is medium.
/// [`TagSize::ExtraSmall`] has no tier and is set by name.
impl From<FluentSize> for TagSize {
    fn from(size: FluentSize) -> Self {
        match size {
            FluentSize::Small => Self::Small,
            FluentSize::Medium | FluentSize::Large => Self::Medium,
        }
    }
}

/// How a tag is painted.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum TagAppearance {
    /// A neutral fill: the default.
    #[default]
    Filled,
    /// A stroke and no fill.
    Outline,
    /// A fill tinted with the brand colour.
    Brand,
}

/// A tag's corner treatment.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum TagShape {
    /// Fluent's medium corner radius: the default.
    #[default]
    Rounded,
    /// A pill.
    Circular,
}

/// The colours one surface paints in one state.
#[derive(Clone, Copy)]
struct Facet {
    background: Hsla,
    foreground: Hsla,
    /// The stroke as Fluent states it.
    stroke: Hsla,
}

impl Facet {
    fn new(background: Hsla, foreground: Hsla, stroke: Hsla) -> Self {
        let ink = crate::row::ink().filter(|_| background.a == 0.);
        Self {
            background,
            foreground: ink.unwrap_or(foreground),
            stroke: ink.unwrap_or(stroke),
        }
    }

    /// The colour to paint the border in. A selected tag's stroke is its
    /// fill's own colour, and is left unpainted.
    fn border(&self) -> Hsla {
        border_on(self.background, self.stroke)
    }

    /// What shows where the border is: the stroke, over the fill that a
    /// clear stroke lets through.
    fn edge(&self) -> Hsla {
        self.background.blend(self.stroke)
    }
}

/// A button of a tag in each of its states.
#[derive(Clone, Copy)]
struct Palette {
    rest: Facet,
    hover: Facet,
    pressed: Facet,
    disabled: Facet,
}

impl Palette {
    /// A [`Tag`], or the primary button of an [`InteractionTag`].
    ///
    /// A `Tag` is drawn the same under the pointer as at rest, so it reads
    /// only `rest` and `disabled`.
    fn primary(appearance: TagAppearance, selected: bool, theme: &FluentTheme) -> Self {
        let c = &theme.colors;
        let disabled = match appearance {
            TagAppearance::Filled | TagAppearance::Brand => Facet::new(
                c.neutral_background_disabled,
                c.neutral_foreground_disabled,
                c.transparent_stroke_disabled,
            ),
            TagAppearance::Outline => Facet::new(
                c.subtle_background,
                c.neutral_foreground_disabled,
                c.neutral_stroke_disabled,
            ),
        };
        if selected {
            let facet = |background| {
                Facet::new(background, c.neutral_foreground_on_brand, c.brand_stroke_1)
            };
            return Self {
                rest: facet(c.brand_background),
                hover: facet(c.brand_background_hover),
                pressed: facet(c.brand_background_pressed),
                disabled,
            };
        }
        match appearance {
            TagAppearance::Filled => Self {
                rest: Facet::new(
                    c.neutral_background_3,
                    c.neutral_foreground_2,
                    c.transparent_stroke,
                ),
                hover: Facet::new(
                    c.neutral_background_3_hover,
                    c.neutral_foreground_2_hover,
                    c.transparent_stroke,
                ),
                pressed: Facet::new(
                    c.neutral_background_3_pressed,
                    c.neutral_foreground_2_pressed,
                    c.transparent_stroke,
                ),
                disabled,
            },
            TagAppearance::Outline => Self {
                rest: Facet::new(
                    c.subtle_background,
                    c.neutral_foreground_2,
                    c.neutral_stroke_1,
                ),
                hover: Facet::new(
                    c.subtle_background_hover,
                    c.neutral_foreground_2_hover,
                    c.neutral_stroke_1,
                ),
                pressed: Facet::new(
                    c.subtle_background_pressed,
                    c.neutral_foreground_2_pressed,
                    c.neutral_stroke_1,
                ),
                disabled,
            },
            TagAppearance::Brand => Self {
                rest: Facet::new(
                    c.brand_background_2,
                    c.brand_foreground_2,
                    c.transparent_stroke,
                ),
                hover: Facet::new(
                    c.brand_background_2_hover,
                    c.compound_brand_foreground_1_hover,
                    c.transparent_stroke,
                ),
                pressed: Facet::new(
                    c.brand_background_2_pressed,
                    c.compound_brand_foreground_1_pressed,
                    c.transparent_stroke,
                ),
                disabled,
            },
        }
    }

    /// The secondary button of an [`InteractionTag`]. `border` is the stroke
    /// of its top, right and bottom; its left one is [`divider`].
    ///
    /// The reference never puts the pointer on the secondary button of a
    /// selected tag. It is given the primary button's colours there, which
    /// is what Fluent's own styles say.
    fn secondary(appearance: TagAppearance, selected: bool, theme: &FluentTheme) -> Self {
        let c = &theme.colors;
        let primary = Self::primary(appearance, selected, theme);
        if selected {
            return primary;
        }
        let (hover, pressed) = match appearance {
            TagAppearance::Filled | TagAppearance::Outline => (
                c.neutral_foreground_2_brand_hover,
                c.neutral_foreground_2_brand_pressed,
            ),
            TagAppearance::Brand => (
                c.compound_brand_foreground_1_hover,
                c.compound_brand_foreground_1_pressed,
            ),
        };
        Self {
            hover: Facet {
                foreground: hover,
                ..primary.hover
            },
            pressed: Facet {
                foreground: pressed,
                ..primary.pressed
            },
            ..primary
        }
    }
}

/// The stroke between the two buttons of an [`InteractionTag`]: the
/// secondary button's left border.
fn divider(appearance: TagAppearance, selected: bool, disabled: bool, theme: &FluentTheme) -> Hsla {
    let c = &theme.colors;
    if appearance == TagAppearance::Outline
        && (disabled || !selected)
        && let Some(ink) = crate::row::ink()
    {
        return ink;
    }
    if disabled {
        return c.neutral_stroke_disabled;
    }
    if selected {
        return c.neutral_stroke_on_brand_2;
    }
    match appearance {
        TagAppearance::Filled | TagAppearance::Outline => c.neutral_stroke_1,
        TagAppearance::Brand => c.brand_stroke_2,
    }
}

/// A tag's geometry at one size.
#[derive(Clone, Copy)]
struct Metrics {
    height: Pixels,
    radius: Pixels,
    border: Pixels,
    /// The space between a tag's stroke and what is nearest it: the label's
    /// own padding, or a glyph.
    inline: Pixels,
    /// The space between a glyph and the label's own padding.
    glyph_gap: Pixels,
    /// The label's own padding, at each side and under it.
    text_padding: Pixels,
    /// The space either side of the secondary button's glyph.
    secondary_inline: Pixels,
    glyph: Pixels,
    role: TextRole,
    /// The space between the tags of a group.
    group_gap: Pixels,
    /// The edge of a tag's avatar: Fluent maps a tag's size to an avatar's
    /// in `useTag`, 16, 20 and 28px.
    avatar: AvatarSize,
    /// The space between a tag's media and the label's own padding.
    media_gap: Pixels,
    /// The space between a label and the second line under it. Fluent lays
    /// the two out in two rows of a grid as tall as the tag, which share
    /// the height the lines leave, and centres each line in its row: the
    /// lines are half that height apart, a pixel at medium, and none where
    /// they are taller than the tag. Each is a quarter of it below its
    /// row's top, half a pixel at medium, which is rounded down the page
    /// for both, so the two keep their distance and fill the tag.
    line_gap: Pixels,
}

impl Metrics {
    fn new(size: TagSize, shape: TagShape, theme: &FluentTheme) -> Self {
        let spacing = &theme.spacing.horizontal;
        let border = theme.stroke.thin;
        let radius = match shape {
            TagShape::Rounded => theme.radius.medium,
            TagShape::Circular => theme.radius.circular,
        };
        // Fluent states each padding as the spacing step less the stroke
        // that sits outside it, so the content stands a whole step from the
        // tag's edge.
        let line_gap = |height: Pixels| {
            let lines = TextRole::Caption1.token(theme).line_height - PRIMARY_PULL
                + TextRole::Caption2.token(theme).line_height;
            ((height - border * 2. - lines) / 2.).max(px(0.))
        };
        match size {
            TagSize::ExtraSmall => Self {
                height: HEIGHT_EXTRA_SMALL,
                radius,
                border,
                inline: spacing.s_nudge - border,
                glyph_gap: spacing.xxs,
                text_padding: spacing.xxs,
                secondary_inline: spacing.s_nudge - border,
                glyph: GLYPH_EXTRA_SMALL,
                role: TextRole::Caption1,
                group_gap: spacing.xs,
                avatar: AvatarSize::Size16,
                media_gap: spacing.s_nudge,
                line_gap: line_gap(HEIGHT_EXTRA_SMALL),
            },
            TagSize::Small => Self {
                height: HEIGHT_SMALL,
                radius,
                border,
                inline: spacing.s_nudge - border,
                glyph_gap: spacing.xxs,
                text_padding: spacing.xxs,
                secondary_inline: spacing.xs - border,
                glyph: GLYPH_SMALL,
                role: TextRole::Caption1,
                group_gap: spacing.s_nudge,
                avatar: AvatarSize::Size20,
                media_gap: spacing.s_nudge,
                line_gap: line_gap(HEIGHT_SMALL),
            },
            TagSize::Medium => Self {
                height: HEIGHT_MEDIUM,
                radius,
                border,
                inline: spacing.s - border,
                glyph_gap: spacing.xs,
                text_padding: spacing.xxs,
                secondary_inline: spacing.s_nudge - border,
                glyph: GLYPH_MEDIUM,
                role: TextRole::Body1,
                group_gap: spacing.s,
                avatar: AvatarSize::Size28,
                media_gap: spacing.s,
                line_gap: line_gap(HEIGHT_MEDIUM),
            },
        }
    }

    /// The outer radius of a focus outline around a corner of this radius.
    /// A browser's outline follows the corner it goes round.
    fn outline_radius(&self, theme: &FluentTheme) -> Pixels {
        self.radius + theme.stroke.thick
    }
}

/// A focus outline: a `stroke.thick` ring of `stroke_focus_2` just outside
/// a box, following its corners, as a browser draws a CSS outline.
///
/// The ring also paints the box's own border, in `edge`, the colour that
/// shows there, and the box leaves its border unpainted while it has focus.
/// GPUI anti-aliases a border and a ring round it separately, so at a
/// corner the pixels they share would be covered twice and the corner would
/// come out tighter than its radius; drawn as two rings of one element, the
/// outer is laid over the inner as a browser lays it. `edge` is `None` for
/// a box that keeps painting its own border.
///
/// `offset` is the border of the element the ring is a child of, which an
/// absolute child is placed inside of.
fn focus_ring(
    window: &Window,
    theme: &FluentTheme,
    metrics: &Metrics,
    offset: Pixels,
    edge: Option<Hsla>,
) -> Div {
    let width = theme.stroke.thick;
    let focus = crate::row::ink().unwrap_or(theme.colors.stroke_focus_2);
    let ring = |spread: Pixels, color: Hsla| {
        BoxShadow::new(px(0.), px(0.), color)
            .spread_radius(spread)
            .inset()
    };
    let mut rings = Vec::with_capacity(2);
    match edge {
        // Two rings in one colour are painted as the one they look like.
        Some(edge) if edge == focus => rings.push(ring(width + metrics.border, focus)),
        Some(edge) if edge.a > 0. => {
            // GPUI paints shadows in list order, so the wider ring is first.
            rings.push(ring(width + metrics.border, edge));
            rings.push(ring(width, focus));
        }
        _ => rings.push(ring(width, focus)),
    }
    outline(
        window,
        offset,
        width,
        gpui_kit::transparent_black(),
        metrics.outline_radius(theme),
    )
    .shadow(rings)
}

/// The focus outline of the primary button of a tag of two: [`focus_ring`]
/// with the right side square, as the button's own is, and with `edge`
/// painted at the top, left and bottom only, where the button has a border.
///
/// The border is a ring of its own, under the outline and cut off at the
/// button's right edge: it is drawn in a box that reaches past that edge by
/// more than its width, inside one that ends there and clips it.
fn joined_focus_ring(
    window: &Window,
    theme: &FluentTheme,
    metrics: &Metrics,
    edge: Hsla,
    cx: &App,
) -> impl IntoElement {
    let width = theme.stroke.thick;
    let square = px(0.);
    let border = (edge.a > 0.).then(|| {
        let outset = -snapped_stroke(window, width);
        let band = width + metrics.border;
        let radius = metrics.outline_radius(theme);
        div()
            .absolute()
            .top(outset)
            .bottom(outset)
            .inset_s(outset, cx)
            .inset_e(px(0.), cx)
            .overflow_hidden()
            .child(
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .inset_s(px(0.), cx)
                    .inset_e(-band * 2., cx)
                    .rounded_s(radius, cx)
                    .shadow(vec![
                        BoxShadow::new(px(0.), px(0.), edge)
                            .spread_radius(band)
                            .inset(),
                    ]),
            )
    });
    div()
        .absolute()
        .inset_0()
        .when_some(border, |this, border| this.child(border))
        .child(focus_ring(window, theme, metrics, px(0.), None).rounded_e(square, cx))
}

/// The colour half way between two: what one pixel shows of a corner where
/// two strokes of different colours meet along its diagonal.
fn between(a: Hsla, b: Hsla) -> Hsla {
    let (a, b) = (Rgba::from(a), Rgba::from(b));
    Hsla::from(Rgba {
        r: (a.r + b.r) / 2.,
        g: (a.g + b.g) / 2.,
        b: (a.b + b.b) / 2.,
        a: (a.a + b.a) / 2.,
    })
}

/// The label of a tag: the text inside Fluent's padding for it.
fn primary_text(label: SharedString, metrics: &Metrics) -> impl IntoElement {
    div()
        .id(part::PRIMARY_TEXT)
        .test_support()
        .flex_none()
        .px(metrics.text_padding)
        .pb(metrics.text_padding)
        // No colour of its own: it follows its tag's through every state.
        .child(
            Text::new(label)
                .presentational(true)
                .with_role(metrics.role),
        )
}

/// The label of a tag, and the second line under it where there is one,
/// each inside Fluent's padding for it.
///
/// Alone, the label is in the tag's text style and padded underneath. Over a
/// second line it is caption 1, pulled up by [`PRIMARY_PULL`], and the
/// second line is caption 2, `line_gap` under it; the two are as wide as the wider of them, as
/// the cells of one column of Fluent's grid are, and centred in the tag
/// together.
fn text_block(
    label: SharedString,
    secondary: Option<SharedString>,
    metrics: &Metrics,
) -> AnyElement {
    let Some(secondary) = secondary else {
        return primary_text(label, metrics).into_any_element();
    };
    let line = |id: &'static str, text: SharedString, role: TextRole| {
        div()
            .id(id)
            .test_support()
            .px(metrics.text_padding)
            .child(Text::new(text).presentational(true).with_role(role))
    };
    div()
        .flex()
        .flex_col()
        .flex_none()
        .pt((metrics.line_gap / 2.).ceil())
        .child(line(part::PRIMARY_TEXT, label, TextRole::Caption1).mt(-PRIMARY_PULL))
        .child(line(part::SECONDARY_TEXT, secondary, TextRole::Caption2).mt(metrics.line_gap))
        .into_any_element()
}

/// The media slot of a tag: its avatar, sized and shaped by the tag as
/// Fluent's tag does it through the avatar's context, after
/// [`MEDIA_INSET`] and before the tag's media gap.
fn media_slot(avatar: Avatar, metrics: &Metrics, shape: TagShape, cx: &App) -> impl IntoElement {
    let shape = match shape {
        TagShape::Rounded => AvatarShape::Square,
        TagShape::Circular => AvatarShape::Circular,
    };
    div()
        .id(part::MEDIA)
        .test_support()
        .flex_row_dir(cx)
        .flex_none()
        .ps(MEDIA_INSET, cx)
        .pe(metrics.media_gap, cx)
        .child(avatar.with_avatar_size(metrics.avatar).with_shape(shape))
}

/// The name a button of a tag is read by: the caller's, or the label, and
/// the second line after it, as Fluent's button is named by its text.
fn read_as(
    given: Option<SharedString>,
    label: &SharedString,
    secondary: Option<&SharedString>,
) -> SharedString {
    given.unwrap_or_else(|| match secondary {
        Some(secondary) => crate::ids::id_text(format_args!("{label}, {secondary}")),
        None => label.clone(),
    })
}

/// The key under which a part of the element `id` keeps its focus handle.
fn key(id: &ElementId, part: &'static str) -> ElementId {
    ElementId::NamedChild(Arc::new(id.clone()), part.into())
}

/// The focus handle a button keeps between frames, unless the caller owns
/// one.
fn focus_handle(
    given: Option<FocusHandle>,
    key: ElementId,
    window: &mut Window,
    cx: &mut App,
) -> FocusHandle {
    given.unwrap_or_else(|| {
        window
            .use_keyed_state(key, cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone()
    })
}

/// Whether `event` is one of the keys that remove a tag.
fn removes(event: &KeyDownEvent) -> bool {
    matches!(event.keystroke.key.as_str(), "delete" | "backspace")
}

/// A Fluent 2 tag: a label for a thing, which may be removed.
///
/// A tag that is not [`dismissible`](Self::dismissible) is text and nothing
/// else. A dismissible one is a button, and a click, Enter, Space, Delete or
/// Backspace calls [`on_dismiss`](Self::on_dismiss). The tag never removes
/// itself: the caller owns the list it is in.
///
/// A tag may lead with [`media`](Self::media), usually a person's
/// [`Avatar`], and have a [`secondary_text`](Self::secondary_text) under its
/// label:
///
/// ```ignore
/// use gpui_fluent_ui::component::{Avatar, PresenceStatus, Tag};
///
/// let tag = Tag::new("mira", "Mira Castell")
///     .media(Avatar::new("mira-avatar").name("Mira Castell").presence(PresenceStatus::Busy))
///     .secondary_text("Designer");
/// ```
#[derive(IntoElement)]
#[must_use]
pub struct Tag {
    id: ElementId,
    label: SharedString,
    value: Option<SharedString>,
    icon: Option<Icon>,
    /// Boxed, so that a tag without one, the usual tag, stays small.
    media: Option<Box<Avatar>>,
    secondary_text: Option<SharedString>,
    /// `None` for a tag that has no selected state to announce.
    selected: Option<bool>,
    appearance: TagAppearance,
    size: Option<TagSize>,
    shape: TagShape,
    disabled: bool,
    dismissible: bool,
    on_dismiss: Option<DismissHandler>,
    dismiss_label: Option<SharedString>,
    accessibility_label: Option<SharedString>,
    focus_handle: Option<FocusHandle>,
    tab_index: isize,
    tab_stop: bool,
    style: StyleRefinement,
}

impl Tag {
    /// A medium, filled tag reading `label`, which cannot be dismissed.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            value: None,
            icon: None,
            media: None,
            secondary_text: None,
            selected: None,
            appearance: TagAppearance::default(),
            size: None,
            shape: TagShape::default(),
            disabled: false,
            dismissible: false,
            on_dismiss: None,
            dismiss_label: None,
            accessibility_label: None,
            focus_handle: None,
            tab_index: 0,
            tab_stop: true,
            style: StyleRefinement::default(),
        }
    }

    /// The tag's label.
    pub fn label(&self) -> &SharedString {
        &self.label
    }

    /// Sets what a [`TagGroup`] names this tag by when it is dismissed. The
    /// label, unless this is set.
    pub fn value(mut self, value: impl Into<SharedString>) -> Self {
        self.value = Some(value.into());
        self
    }

    /// What a [`TagGroup`] names this tag by: its value, or its label.
    pub fn shown_value(&self) -> SharedString {
        self.value.clone().unwrap_or_else(|| self.label.clone())
    }

    /// Sets the glyph shown before the label. A tag with
    /// [`media`](Self::media) shows that instead.
    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// Sets the media shown before the label: an avatar, usually of the
    /// person the tag stands for.
    ///
    /// The tag sizes the avatar to itself, 16, 20 or 28px for an extra
    /// small, small or medium tag, and shapes it: square in a rounded tag
    /// and round in a circular one, as Fluent's tag does. Whatever size and
    /// shape the avatar was given are replaced; its name, picture, colour
    /// and presence are kept. The tag's padding before it goes, so the
    /// avatar sits a pixel from the tag's edge. Media takes the place of an
    /// [`icon`](Self::icon).
    pub fn media(mut self, avatar: Avatar) -> Self {
        self.media = Some(Box::new(avatar));
        self
    }

    /// Whether the tag has media.
    pub fn has_media(&self) -> bool {
        self.media.is_some()
    }

    /// Sets a second line, under the label.
    ///
    /// With one, the label is drawn a step smaller (caption 1) and the
    /// second line smaller again (caption 2), the two centred in the tag
    /// together. A dismissible tag is read by its label and this line.
    pub fn secondary_text(mut self, text: impl Into<SharedString>) -> Self {
        self.secondary_text = Some(text.into());
        self
    }

    /// The second line, if the tag has one.
    pub fn secondary(&self) -> Option<&SharedString> {
        self.secondary_text.as_ref()
    }

    /// Paints the tag in the brand colour, as selected, and says whether it
    /// is.
    ///
    /// Fluent's tag takes `selected` to mark one chosen among others. A
    /// dismissible tag, which is a button, is announced as a toggle that is
    /// pressed or not; a tag that is only a label has nothing to announce
    /// it on. A disabled tag is painted disabled whether it is selected or
    /// not. Calling this at all is what gives the tag a selected state, so
    /// pass it both ways.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = Some(selected);
        self
    }

    /// Whether the tag is selected.
    pub fn is_selected(&self) -> bool {
        self.selected == Some(true)
    }

    /// Sets the appearance.
    pub fn with_appearance(mut self, appearance: TagAppearance) -> Self {
        self.appearance = appearance;
        self
    }

    /// The tag's appearance.
    pub fn appearance(&self) -> TagAppearance {
        self.appearance
    }

    /// Sets the size on Fluent's tag scale. [`Sizable::with_size`] sets it
    /// from a control tier.
    pub fn with_tag_size(mut self, size: TagSize) -> Self {
        self.size = Some(size);
        self
    }

    /// The size set on this component; `None` when it follows
    /// [`control_size`](crate::control_size).
    pub fn tag_size(&self) -> Option<TagSize> {
        self.size
    }

    /// Sets the corner treatment.
    pub fn with_shape(mut self, shape: TagShape) -> Self {
        self.shape = shape;
        self
    }

    /// The tag's corner treatment.
    pub fn shape(&self) -> TagShape {
        self.shape
    }

    /// Paints the tag as unavailable, and stops it being dismissed.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Whether the tag is disabled.
    pub fn is_disabled(&self) -> bool {
        self.disabled
    }

    /// Makes the tag a button that removes it, and shows the dismiss glyph.
    pub fn dismissible(mut self, dismissible: bool) -> Self {
        self.dismissible = dismissible;
        self
    }

    /// Whether the tag can be dismissed.
    pub fn is_dismissible(&self) -> bool {
        self.dismissible
    }

    /// Makes the tag dismissible and sets what is called when it is
    /// dismissed: by a click, or by Enter, Space, Delete or Backspace while
    /// it has focus.
    pub fn on_dismiss(mut self, handler: impl Fn(&(), &mut Window, &mut App) + 'static) -> Self {
        self.dismissible = true;
        self.on_dismiss = Some(Rc::new(handler));
        self
    }

    /// Sets what assistive technology is told activating the tag does.
    /// "Remove", unless this is set.
    pub fn dismiss_label(mut self, label: impl Into<SharedString>) -> Self {
        self.dismiss_label = Some(label.into());
        self
    }

    /// Sets the name assistive technology reads for a dismissible tag. The
    /// label, and the [`secondary_text`](Self::secondary_text) after it,
    /// unless this is set.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// Uses a caller-owned focus handle, for a dismissible tag.
    pub fn track_focus(mut self, handle: &FocusHandle) -> Self {
        self.focus_handle = Some(handle.clone());
        self
    }

    /// Sets the focus traversal index of a dismissible tag.
    pub fn tab_index(mut self, tab_index: isize) -> Self {
        self.tab_index = tab_index;
        self
    }

    /// Sets whether Tab reaches a dismissible tag. It does, unless this is
    /// `false`; the tag can still be focused by a click or by its handle.
    pub fn tab_stop(mut self, tab_stop: bool) -> Self {
        self.tab_stop = tab_stop;
        self
    }
}

impl Styled for Tag {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl Sizable for Tag {
    fn with_size(self, size: FluentSize) -> Self {
        self.with_tag_size(size.into())
    }
}

impl RenderOnce for Tag {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let handle = self
            .dismissible
            .then(|| focus_handle(self.focus_handle.clone(), self.id.clone(), window, cx));
        let focus_visible = !self.disabled
            && handle
                .as_ref()
                .is_some_and(|handle| is_focus_visible(handle, window));

        let size = crate::size::resolve_size(self.size, TagSize::default(), TagSize::from, cx);
        let theme = cx.fluent();
        let metrics = Metrics::new(size, self.shape, theme);
        let icon_slot = IconSlot::at(metrics.glyph, size.tier(), cx);
        let palette = Palette::primary(self.appearance, self.is_selected(), theme);
        let state = if self.disabled {
            palette.disabled
        } else {
            palette.rest
        };

        let glyph = |icon: Icon, id: &'static str, before: Pixels, after: Pixels| {
            div()
                .id(id)
                .test_support()
                .flex()
                .flex_none()
                .ps(before, cx)
                .pe(after, cx)
                .child(
                    icon.into_svg(icon_slot, state.foreground)
                        .id("glyph")
                        .test_support(),
                )
        };
        let lead = match self.media {
            Some(avatar) => Some(media_slot(*avatar, &metrics, self.shape, cx).into_any_element()),
            None => self.icon.map(|icon| {
                glyph(icon, part::ICON, metrics.inline, metrics.glyph_gap).into_any_element()
            }),
        };
        let dismiss = self.dismissible.then(|| {
            glyph(
                Icon::new(dismiss_icon(IconName::Dismiss, size.tier(), cx)),
                part::DISMISS_ICON,
                metrics.glyph_gap,
                metrics.inline,
            )
        });
        let label = text_block(self.label.clone(), self.secondary_text.clone(), &metrics);

        let leading = if lead.is_some() {
            px(0.)
        } else {
            metrics.inline
        };
        // A tag with no dismiss glyph keeps the space on its right that it
        // has on its left.
        let trailing = if dismiss.is_some() {
            px(0.)
        } else {
            metrics.inline
        };
        let text = metrics.role.token(theme);
        let font_family = theme.font_family.clone();
        let font_features = theme.font_features.clone();
        // While the tag has keyboard focus its border is the ring's to
        // paint: see `focus_ring`.
        let focus = focus_visible
            .then(|| focus_ring(window, theme, &metrics, metrics.border, Some(state.edge())));
        let border = if focus_visible {
            gpui_kit::transparent_black()
        } else {
            state.border()
        };

        let Some(handle) = handle else {
            return div()
                .id(self.id)
                .test_support()
                .flex_row_dir(cx)
                .flex_none()
                .items_center()
                .h(metrics.height)
                .ps(leading, cx)
                .pe(trailing, cx)
                .rounded(metrics.radius)
                .border(metrics.border)
                .border_color(border)
                .bg(state.background)
                .text_color(state.foreground)
                .text_size(text.size)
                .line_height(text.line_height)
                .font_family(font_family)
                .font_features(font_features)
                .when(self.disabled, |this| this.cursor_not_allowed())
                .when_some(lead, |this, lead| this.child(lead))
                .child(label)
                .refine_style(&self.style)
                .into_any_element();
        };

        let on_dismiss = self.on_dismiss;
        // A dismissible tag without an `on_dismiss` handler is focusable but
        // does nothing on Enter, so it yields to an enclosing dialog's default.
        let yields_enter = !self.disabled && on_dismiss.is_none();
        let name = read_as(
            self.accessibility_label,
            &self.label,
            self.secondary_text.as_ref(),
        );
        let description = self
            .dismiss_label
            .unwrap_or_else(|| SharedString::new_static("Remove"));
        let disabled_facet = palette.disabled;
        gpui_kit::base::Button::new(self.id)
            .disabled(self.disabled)
            .tab_index(self.tab_index)
            .tab_stop(self.tab_stop)
            .track_focus(&handle)
            .when(yields_enter, |this| {
                this.on_key_down(crate::dialog::yield_default_action_for(handle.clone()))
            })
            .relative()
            .flex_row_dir(cx)
            .flex_none()
            // Base centres a button's content; a tag's starts at its edge.
            .justify_flex_start()
            .h(metrics.height)
            .ps(leading, cx)
            .pe(trailing, cx)
            .rounded(metrics.radius)
            .border(metrics.border)
            .border_color(border)
            .bg(state.background)
            .text_color(state.foreground)
            .text_size(text.size)
            .line_height(text.line_height)
            .font_family(font_family)
            .font_features(font_features)
            .when(self.disabled, |this| this.cursor_not_allowed())
            .styles(|styles| {
                styles.disabled(move |style| {
                    style
                        .bg(disabled_facet.background)
                        .border_color(disabled_facet.border())
                        .text_color(disabled_facet.foreground)
                })
            })
            .accessibility_label(name)
            .aria_description(description)
            .when_some(self.selected, |this, selected| {
                this.aria_toggled(if selected {
                    Toggled::True
                } else {
                    Toggled::False
                })
            })
            .when_some(on_dismiss.filter(|_| !self.disabled), |this, on_dismiss| {
                let by_key = on_dismiss.clone();
                // The tag handled the click: a clickable row it sits in
                // does not hear it too.
                this.on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    on_dismiss(&(), window, cx);
                })
                .on_key_down(move |event: &KeyDownEvent, window, cx| {
                    if removes(event) {
                        by_key(&(), window, cx);
                        cx.stop_propagation();
                    }
                })
            })
            .when_some(lead, |this, lead| this.child(lead))
            .child(label)
            .when_some(dismiss, |this, dismiss| this.child(dismiss))
            .when_some(focus, |this, focus| this.child(focus))
            .refine_style(&self.style)
            .into_any_element()
    }
}

/// A Fluent 2 interaction tag: a tag that is a button, with an optional
/// second button that removes it.
///
/// The primary button calls [`on_click`](Self::on_click). The secondary
/// button, which a tag has once [`on_dismiss`](Self::on_dismiss) or
/// [`dismissible`](Self::dismissible) is set, calls `on_dismiss` on a click,
/// Enter, Space, Delete or Backspace. Each is its own tab stop.
///
/// The primary button may lead with [`media`](Self::media) and have a
/// [`secondary_text`](Self::secondary_text), as a [`Tag`] may.
///
/// An interaction tag is a [`MenuTrigger`]: given to
/// [`Menu::trigger`](crate::Menu::trigger), its primary button opens the
/// menu and says whether it is open.
#[derive(IntoElement)]
#[must_use]
pub struct InteractionTag {
    id: ElementId,
    label: SharedString,
    value: Option<SharedString>,
    icon: Option<Icon>,
    /// Boxed, so that a tag without one, the usual tag, stays small.
    hover_icon: Option<Box<Icon>>,
    /// Boxed, as `hover_icon` is.
    media: Option<Box<Avatar>>,
    secondary_text: Option<SharedString>,
    /// Whether the menu the primary button opens is open, for a tag that is
    /// a menu's trigger.
    expanded: Option<bool>,
    appearance: TagAppearance,
    size: Option<TagSize>,
    shape: TagShape,
    disabled: bool,
    /// `None` for a tag that has no selected state to announce.
    selected: Option<bool>,
    dismissible: bool,
    on_click: Option<ClickHandler>,
    on_dismiss: Option<DismissHandler>,
    dismiss_label: Option<SharedString>,
    accessibility_label: Option<SharedString>,
    focus_handle: Option<FocusHandle>,
    dismiss_focus_handle: Option<FocusHandle>,
    is_menu_trigger: bool,
    tab_index: isize,
    tab_stop: bool,
    style: StyleRefinement,
}

impl InteractionTag {
    /// A medium, filled tag reading `label`: one button, which is not a
    /// toggle and does nothing until [`on_click`](Self::on_click) is set.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            value: None,
            icon: None,
            hover_icon: None,
            media: None,
            secondary_text: None,
            expanded: None,
            appearance: TagAppearance::default(),
            size: None,
            shape: TagShape::default(),
            disabled: false,
            selected: None,
            dismissible: false,
            on_click: None,
            on_dismiss: None,
            dismiss_label: None,
            accessibility_label: None,
            focus_handle: None,
            dismiss_focus_handle: None,
            is_menu_trigger: false,
            tab_index: 0,
            tab_stop: true,
            style: StyleRefinement::default(),
        }
    }

    /// The tag's label.
    pub fn label(&self) -> &SharedString {
        &self.label
    }

    /// Sets what a [`TagGroup`] names this tag by when it is dismissed. The
    /// label, unless this is set.
    pub fn value(mut self, value: impl Into<SharedString>) -> Self {
        self.value = Some(value.into());
        self
    }

    /// What a [`TagGroup`] names this tag by: its value, or its label.
    pub fn shown_value(&self) -> SharedString {
        self.value.clone().unwrap_or_else(|| self.label.clone())
    }

    /// Sets the glyph shown before the label.
    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// Sets the glyph an outline tag shows instead of its
    /// [`icon`](Self::icon) while the pointer is on its primary button or
    /// pressing it, usually the filled variant of it.
    ///
    /// Fluent UI React's InteractionTag stories on appearance and selection
    /// pass the icon as such a pair
    /// (`bundleIcon(CalendarMonthFilled, CalendarMonthRegular)`), and only
    /// the outline appearance shows the filled half: in the brand colour,
    /// or in the tag's own foreground when the tag is selected. A filled or
    /// brand tag keeps its icon, as does a disabled one, and this does
    /// nothing without an `icon`.
    pub fn hover_icon(mut self, icon: impl Into<Icon>) -> Self {
        self.hover_icon = Some(Box::new(icon.into()));
        self
    }

    /// Sets the media shown before the label on the primary button: an
    /// avatar, sized and shaped by the tag as [`Tag::media`] says. Media
    /// takes the place of an [`icon`](Self::icon).
    pub fn media(mut self, avatar: Avatar) -> Self {
        self.media = Some(Box::new(avatar));
        self
    }

    /// Whether the tag has media.
    pub fn has_media(&self) -> bool {
        self.media.is_some()
    }

    /// Sets a second line, under the label on the primary button, drawn as
    /// [`Tag::secondary_text`] says. The primary button is read by its label
    /// and this line.
    pub fn secondary_text(mut self, text: impl Into<SharedString>) -> Self {
        self.secondary_text = Some(text.into());
        self
    }

    /// The second line, if the tag has one.
    pub fn secondary(&self) -> Option<&SharedString> {
        self.secondary_text.as_ref()
    }

    /// Sets the appearance.
    pub fn with_appearance(mut self, appearance: TagAppearance) -> Self {
        self.appearance = appearance;
        self
    }

    /// The tag's appearance.
    pub fn appearance(&self) -> TagAppearance {
        self.appearance
    }

    /// Sets the size on Fluent's tag scale. [`Sizable::with_size`] sets it
    /// from a control tier.
    pub fn with_tag_size(mut self, size: TagSize) -> Self {
        self.size = Some(size);
        self
    }

    /// The size set on this component; `None` when it follows
    /// [`control_size`](crate::control_size).
    pub fn tag_size(&self) -> Option<TagSize> {
        self.size
    }

    /// Sets the corner treatment.
    pub fn with_shape(mut self, shape: TagShape) -> Self {
        self.shape = shape;
        self
    }

    /// The tag's corner treatment.
    pub fn shape(&self) -> TagShape {
        self.shape
    }

    /// Uses a caller-owned focus handle for the primary button.
    pub fn track_focus(mut self, handle: &FocusHandle) -> Self {
        self.focus_handle = Some(handle.clone());
        self
    }

    /// Uses a caller-owned focus handle for the secondary button.
    pub fn track_dismiss_focus(mut self, handle: &FocusHandle) -> Self {
        self.dismiss_focus_handle = Some(handle.clone());
        self
    }

    /// Prevents pointer and keyboard activation of both buttons.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Whether the tag is disabled.
    pub fn is_disabled(&self) -> bool {
        self.disabled
    }

    /// Makes the primary button a toggle and sets whether it is on.
    ///
    /// A selected tag is painted in the brand colour, both buttons of it,
    /// and assistive technology hears a toggle button that is pressed or
    /// not pressed. Calling this at all is what makes the tag a toggle, so
    /// pass the state both ways and do not call it on a tag that never has
    /// a selected state.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = Some(selected);
        self
    }

    /// Whether the tag is a toggle that is on.
    pub fn is_selected(&self) -> bool {
        self.selected == Some(true)
    }

    /// Gives the tag its secondary button, which removes it.
    pub fn dismissible(mut self, dismissible: bool) -> Self {
        self.dismissible = dismissible;
        self
    }

    /// Whether the tag has a secondary button.
    pub fn is_dismissible(&self) -> bool {
        self.dismissible
    }

    /// Sets the primary button's activation handler, for pointer, Enter and
    /// Space input.
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }

    /// Gives the tag its secondary button and sets what it calls: on a
    /// click, or on Enter, Space, Delete or Backspace while it has focus.
    pub fn on_dismiss(mut self, handler: impl Fn(&(), &mut Window, &mut App) + 'static) -> Self {
        self.dismissible = true;
        self.on_dismiss = Some(Rc::new(handler));
        self
    }

    /// Sets the name assistive technology reads for the secondary button.
    /// "Remove" and the tag's label, unless this is set.
    pub fn dismiss_label(mut self, label: impl Into<SharedString>) -> Self {
        self.dismiss_label = Some(label.into());
        self
    }

    /// Sets the name assistive technology reads for the primary button. The
    /// label, and the [`secondary_text`](Self::secondary_text) after it,
    /// unless this is set.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// Sets the focus traversal index of both buttons.
    pub fn tab_index(mut self, tab_index: isize) -> Self {
        self.tab_index = tab_index;
        self
    }

    /// Sets whether Tab reaches the tag's buttons. It does, unless this is
    /// `false`; they can still be focused by a click or by their handles.
    pub fn tab_stop(mut self, tab_stop: bool) -> Self {
        self.tab_stop = tab_stop;
        self
    }
}

impl Styled for InteractionTag {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl Sizable for InteractionTag {
    fn with_size(self, size: FluentSize) -> Self {
        self.with_tag_size(size.into())
    }
}

/// The trait form of [`InteractionTag::selected`], so that code written
/// against [`Selectable`] can mark a tag.
impl Selectable for InteractionTag {
    fn selected(self, selected: bool) -> Self {
        InteractionTag::selected(self, selected)
    }

    fn is_selected(&self) -> bool {
        InteractionTag::is_selected(self)
    }
}

/// A menu's trigger: the primary button opens and closes the menu, and is
/// announced as expanded or not. It looks as it does at rest while the menu
/// is open, as Fluent's trigger in the TagGroup overflow example does.
impl MenuTrigger for InteractionTag {
    fn into_menu_trigger(
        mut self,
        open: bool,
        toggle: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> AnyElement {
        self.expanded = Some(open);
        self.is_menu_trigger = true;
        self.on_click(toggle).into_any_element()
    }

    fn style_for_menu(&mut self) -> Option<&StyleRefinement> {
        Some(self.style())
    }
}

impl RenderOnce for InteractionTag {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let primary_handle = focus_handle(
            self.focus_handle.clone(),
            key(&self.id, part::PRIMARY),
            window,
            cx,
        );
        let secondary_handle = self.dismissible.then(|| {
            focus_handle(
                self.dismiss_focus_handle.clone(),
                key(&self.id, part::SECONDARY),
                window,
                cx,
            )
        });
        let primary_focused = !self.disabled && is_focus_visible(&primary_handle, window);
        let secondary_focused = !self.disabled
            && secondary_handle
                .as_ref()
                .is_some_and(|handle| is_focus_visible(handle, window));

        let size = crate::size::resolve_size(self.size, TagSize::default(), TagSize::from, cx);
        let theme = cx.fluent();
        let metrics = Metrics::new(size, self.shape, theme);
        let icon_slot = IconSlot::at(metrics.glyph, size.tier(), cx);
        let selected = self.is_selected();
        let interactive = !self.disabled;
        // Each button draws everything the pointer changes on it from one
        // answer of its own.
        let primary_hover = Hover::of(key(&self.id, part::PRIMARY), window);
        let primary_hovered = interactive && primary_hover.is_on();
        let secondary_hover = self
            .dismissible
            .then(|| Hover::of(key(&self.id, part::SECONDARY), window));
        let text = metrics.role.token(theme);
        let clear = gpui_kit::transparent_black();
        // With a secondary button the two are one shape: the primary
        // button's right side is square and has no stroke, and its padding
        // there is wider by the stroke it does not have. The stroke between
        // the two is the secondary button's.
        let joined = self.dismissible;
        let square = px(0.);
        let secondary_width = metrics.glyph + (metrics.secondary_inline + metrics.border) * 2.;

        let palette = Palette::primary(self.appearance, selected, theme);
        let state = if self.disabled {
            palette.disabled
        } else {
            palette.rest
        };
        let secondary_palette = Palette::secondary(self.appearance, selected, theme);
        let secondary_state = if self.disabled {
            secondary_palette.disabled
        } else {
            secondary_palette.rest
        };
        // Filled and brand tags stroke the secondary button at its two
        // sides only, until it is disabled.
        let stroked_all_round = self.appearance == TagAppearance::Outline || self.disabled;
        let cap = if stroked_all_round {
            metrics.border
        } else {
            px(0.)
        };
        let divider_color = divider(self.appearance, selected, self.disabled, theme);

        // Fluent draws each button's focus outline over the other button,
        // whichever is focused. A child paints over its earlier siblings
        // only, so the outlines are among the tag's last children, each in
        // a box laid over the button it goes round.
        let over_button = || div().absolute().top_0().bottom_0();
        let primary_focus = primary_focused.then(|| {
            if joined {
                over_button()
                    .inset_s(px(0.), cx)
                    .inset_e(secondary_width, cx)
                    .child(joined_focus_ring(window, theme, &metrics, state.edge(), cx))
            } else {
                over_button().left_0().right_0().child(focus_ring(
                    window,
                    theme,
                    &metrics,
                    px(0.),
                    Some(state.edge()),
                ))
            }
        });
        // The secondary button's ring paints its border where that is one
        // stroke all round, as an outline tag's is; and under a ring with
        // no border inside it, the fill, so that no ground shows between
        // the ring and the fill at a corner.
        let secondary_edge = if stroked_all_round {
            Some(secondary_state.edge())
        } else if secondary_state.edge() == secondary_state.background {
            Some(secondary_state.background)
        } else {
            None
        };
        let secondary_keeps_border = !(secondary_focused && stroked_all_round);
        let secondary_focus = secondary_focused.then(|| {
            over_button().inset_e(px(0.), cx).w(secondary_width).child(
                focus_ring(window, theme, &metrics, px(0.), secondary_edge).rounded_s(px(0.), cx),
            )
        });
        // The secondary button's start stroke. GPUI strokes a box in one
        // colour and this stroke has its own, so it is a strip, laid over
        // the secondary button's ring and under the primary button's.
        // Where the strokes above and below it are another colour, CSS
        // joins them along the corner's diagonal, which in one pixel is
        // the colour between the two.
        let corner = (cap > px(0.) && divider_color != secondary_state.edge())
            .then(|| between(divider_color, secondary_state.edge()));
        let strip = self.dismissible.then(|| {
            let end = || div().flex_none().h(cap).bg(corner.unwrap_or(divider_color));
            over_button()
                .inset_e(secondary_width - metrics.border, cx)
                .w(metrics.border)
                .flex()
                .flex_col()
                .child(end())
                .child(div().flex_1().bg(divider_color))
                .child(end())
        });

        // A selected tag's stroke and fill are both opaque, and on hover
        // they are two near colours. GPUI anti-aliases a box's fill and
        // its border separately, so their shared edge at a corner would be
        // covered twice and the corner come out tighter than its radius.
        // The box is filled with the stroke's colour instead and the fill
        // is laid inside it, which is one edge each, as a browser paints.
        let layered = selected && interactive;
        let fill = layered.then(|| {
            div()
                .id("fill")
                .absolute()
                .inset_0()
                .rounded(metrics.radius - metrics.border)
                .when(joined, |fill| fill.rounded_e(square, cx))
                .bg(if primary_hovered {
                    palette.hover.background
                } else {
                    state.background
                })
                .group_pressed(PRIMARY_GROUP, |style| style.bg(palette.pressed.background))
        });

        // The filled glyph an outline tag swaps in under the pointer, and
        // its colours hovered and pressed: the tag's own foreground when it
        // is selected, and the brand's otherwise.
        let hover_icon = self
            .hover_icon
            .filter(|_| interactive && self.appearance == TagAppearance::Outline)
            .map(|icon| *icon);
        let hover_glyph = if selected {
            (palette.hover.foreground, palette.pressed.foreground)
        } else {
            (
                theme.colors.neutral_foreground_2_brand_hover,
                theme.colors.neutral_foreground_2_brand_pressed,
            )
        };
        let media = self
            .media
            .map(|avatar| media_slot(*avatar, &metrics, self.shape, cx));
        let icon = self.icon.filter(|_| media.is_none()).map(|icon| {
            div()
                .id(part::ICON)
                .test_support()
                .flex()
                .flex_none()
                .ps(metrics.inline, cx)
                .pe(metrics.glyph_gap, cx)
                .map(|slot| match hover_icon {
                    // One glyph, in the button's foreground.
                    None => slot.child(
                        icon.into_svg(icon_slot, state.foreground)
                            // Over the icon's own colour, as a hover style is.
                            .when(primary_hovered, |glyph| {
                                glyph.text_color(palette.hover.foreground)
                            })
                            .id("glyph")
                            .test_support()
                            .when(interactive, |glyph| {
                                glyph.group_pressed(PRIMARY_GROUP, |style| {
                                    style.text_color(palette.pressed.foreground)
                                })
                            }),
                    ),
                    // Fluent stacks the filled glyph over the regular one,
                    // and an outline tag shows the filled one while its
                    // primary button is hovered or pressed.
                    Some(hover_icon) => {
                        let (regular, filled) = glyph_pair(
                            icon.into_svg(icon_slot, state.foreground),
                            hover_icon
                                .into_svg(icon_slot, hover_glyph.0)
                                .id("glyph-filled")
                                .group_pressed(PRIMARY_GROUP, move |style| {
                                    style.text_color(hover_glyph.1)
                                }),
                            primary_hovered,
                            false,
                            move |style| style.text_color(hover_glyph.0),
                        );
                        slot.child(
                            div()
                                .relative()
                                .flex()
                                .flex_none()
                                .size(metrics.glyph)
                                .child(regular)
                                .child(filled),
                        )
                    }
                })
        });
        let name = read_as(
            self.accessibility_label.clone(),
            &self.label,
            self.secondary_text.as_ref(),
        );
        let leading = if icon.is_some() || media.is_some() {
            px(0.)
        } else {
            metrics.inline
        };
        // While the button has keyboard focus its border is the ring's to
        // paint: see `focus_ring`.
        let border_of = |facet: Facet| {
            if layered || primary_focused {
                clear
            } else {
                facet.border()
            }
        };
        let background_of = |facet: Facet| {
            if layered {
                facet.stroke
            } else {
                facet.background
            }
        };
        let primary = gpui_kit::base::Button::new(part::PRIMARY)
            .disabled(self.disabled)
            .tab_index(self.tab_index)
            .tab_stop(self.tab_stop)
            .track_focus(&primary_handle)
            .group(PRIMARY_GROUP)
            .relative()
            .flex_row_dir(cx)
            .flex_none()
            .justify_flex_start()
            .h(metrics.height)
            .ps(leading, cx)
            .pe(
                if joined {
                    metrics.inline + metrics.border
                } else {
                    metrics.inline
                },
                cx,
            )
            .rounded(metrics.radius)
            .border(metrics.border)
            .when(joined, |this| {
                this.rounded_e(square, cx).border_e(square, cx)
            })
            .border_color(border_of(state))
            .bg(background_of(state))
            .text_color(state.foreground)
            .text_size(text.size)
            .line_height(text.line_height)
            .cursor_pointer()
            .when(self.disabled, |this| this.cursor_not_allowed())
            .hover_on(primary_hovered, |style| {
                style
                    .bg(background_of(palette.hover))
                    .border_color(border_of(palette.hover))
                    .text_color(palette.hover.foreground)
            })
            .active(|style| {
                style
                    .bg(background_of(palette.pressed))
                    .border_color(border_of(palette.pressed))
                    .text_color(palette.pressed.foreground)
            })
            .styles(|styles| {
                let disabled = palette.disabled;
                styles.disabled(move |style| {
                    style
                        .bg(disabled.background)
                        .border_color(disabled.border())
                        .text_color(disabled.foreground)
                })
            })
            .accessibility_label(name)
            .when_some(self.selected, |this, selected| {
                this.aria_toggled(if selected {
                    Toggled::True
                } else {
                    Toggled::False
                })
            })
            .when_some(self.expanded, |this, open| {
                crate::expand::button(this, open, Some(&primary_handle), self.on_click.as_ref())
            })
            .when_some(self.on_click, |this, handler| {
                // The tag handled the click: a clickable row it sits in
                // does not hear it too.
                this.on_click(move |event, window, cx| {
                    cx.stop_propagation();
                    handler(event, window, cx);
                })
            })
            .when_some(fill, |this, fill| this.child(fill))
            .when_some(media, |this, media| this.child(media))
            .when_some(icon, |this, icon| this.child(icon))
            .child(text_block(
                self.label.clone(),
                self.secondary_text.clone(),
                &metrics,
            ));
        let primary = primary_hover.track(primary);

        let primary = if self.is_menu_trigger {
            let can_toggle = !self.disabled;
            let measure = canvas(
                move |primary, window, cx| {
                    crate::menu::record_menu_trigger_hitbox(window, primary, can_toggle, cx);
                },
                |_, _, _, _| {},
            )
            .absolute()
            .top_0()
            .left_0()
            .size_full();
            div()
                .relative()
                .flex()
                .flex_none()
                .child(primary)
                .child(measure)
                .into_any_element()
        } else {
            primary.into_any_element()
        };

        let secondary = secondary_handle
            .zip(secondary_hover)
            .map(|(handle, hover)| {
                let (palette, state) = (secondary_palette, secondary_state);
                let hovered = interactive && hover.is_on();
                let border_of = |facet: Facet| {
                    if secondary_keeps_border {
                        facet.border()
                    } else {
                        clear
                    }
                };
                // A filled or brand tag strokes this button at its right side
                // only, and CSS narrows that stroke round each corner to
                // nothing at the top and bottom: the stroke's inner edge is a
                // quarter of an ellipse, one stroke narrower than it is tall.
                // GPUI's quad shader narrows it to less than nothing: a side
                // zero wide is drawn half a pixel less than zero, so that its
                // edge is not anti-aliased (`shaders.metal`, "0-width borders
                // are reduced"), and the stroke gives out half way round. No
                // width between zero and a pixel helps: `Window::snap_stroke`
                // makes one a whole pixel.
                //
                // Where that stroke shows, the button is filled with it
                // instead and the fill laid inside, a stroke in from the right.
                // The fill's corner is a circle half a stroke tighter than the
                // button's, which is within a twelfth of a pixel of that
                // ellipse all the way round.
                let capped = !stroked_all_round && state.edge() != state.background;
                let background_of = |facet: Facet| {
                    if capped {
                        facet.edge()
                    } else {
                        facet.background
                    }
                };
                let cap_fill = capped.then(|| {
                    let radius = metrics.radius.min(metrics.height / 2.) - metrics.border / 2.;
                    div()
                        .id("fill")
                        .absolute()
                        .top_0()
                        .bottom_0()
                        .inset_s(px(0.), cx)
                        .inset_e(metrics.border, cx)
                        .rounded_e(radius, cx)
                        .bg(if hovered {
                            palette.hover.background
                        } else {
                            state.background
                        })
                        .group_pressed(SECONDARY_GROUP, |style| {
                            style.bg(palette.pressed.background)
                        })
                });
                let name = self
                    .dismiss_label
                    .clone()
                    .unwrap_or_else(|| crate::ids::id_text(format_args!("Remove {}", self.label)));
                let on_dismiss = self.on_dismiss.clone();
                let secondary_yields_enter = interactive && on_dismiss.is_none();
                let button = gpui_kit::base::Button::new(part::SECONDARY)
                    .disabled(self.disabled)
                    .tab_index(self.tab_index)
                    .tab_stop(self.tab_stop)
                    .track_focus(&handle)
                    .when(secondary_yields_enter, |this| {
                        this.on_key_down(crate::dialog::yield_default_action_for(handle.clone()))
                    })
                    .group(SECONDARY_GROUP)
                    .flex_none()
                    .h(metrics.height)
                    .w(secondary_width)
                    .rounded_e(metrics.radius, cx)
                    .relative()
                    .border_t(cap)
                    .border_b(cap)
                    .border_e(if capped { px(0.) } else { metrics.border }, cx)
                    .pe(if capped { metrics.border } else { px(0.) }, cx)
                    // The joined stroke is the strip's; this is its width, so
                    // the glyph is centred between the two side strokes.
                    .ps(metrics.border, cx)
                    .border_color(border_of(state))
                    .bg(background_of(state))
                    .cursor_pointer()
                    .when(self.disabled, |this| this.cursor_not_allowed())
                    .hover_on(hovered, |style| {
                        style
                            .bg(background_of(palette.hover))
                            .border_color(border_of(palette.hover))
                    })
                    .active(|style| {
                        style
                            .bg(background_of(palette.pressed))
                            .border_color(border_of(palette.pressed))
                    })
                    .styles(|styles| {
                        let disabled = palette.disabled;
                        styles.disabled(move |style| {
                            style
                                .bg(disabled.background)
                                .border_color(disabled.border())
                        })
                    })
                    .accessibility_label(name)
                    .when_some(on_dismiss.filter(|_| interactive), |this, on_dismiss| {
                        let by_key = on_dismiss.clone();
                        this.on_click(move |_, window, cx| {
                            cx.stop_propagation();
                            on_dismiss(&(), window, cx);
                        })
                        .on_key_down(
                            move |event: &KeyDownEvent, window, cx| {
                                if removes(event) {
                                    by_key(&(), window, cx);
                                    cx.stop_propagation();
                                }
                            },
                        )
                    })
                    .when_some(cap_fill, |this, fill| this.child(fill))
                    .child(
                        Icon::new(dismiss_icon(IconName::Dismiss, size.tier(), cx))
                            .into_svg(icon_slot, state.foreground)
                            .when(hovered, |glyph| glyph.text_color(palette.hover.foreground))
                            .id("glyph")
                            .test_support()
                            .when(interactive, |glyph| {
                                glyph.group_pressed(SECONDARY_GROUP, |style| {
                                    style.text_color(palette.pressed.foreground)
                                })
                            }),
                    );
                hover.track(button)
            });

        div()
            .id(self.id)
            .test_support()
            .relative()
            .flex_row_dir(cx)
            .flex_none()
            .items_center()
            .font_family(theme.font_family.clone())
            .font_features(theme.font_features.clone())
            .child(primary)
            .when_some(secondary, |this, secondary| this.child(secondary))
            .when_some(secondary_focus, |this, focus| this.child(focus))
            .when_some(strip, |this, strip| this.child(strip))
            .when_some(primary_focus, |this, focus| this.child(focus))
            .refine_style(&self.style)
    }
}

/// A tag of a [`TagGroup`]: either kind. Built from a [`Tag`] or an
/// [`InteractionTag`] by `into()`, which [`TagGroup::tag`] does itself.
#[non_exhaustive]
pub enum TagGroupItem {
    /// A tag that is a label, or one button that removes it.
    Tag(Tag),
    /// A tag that is a button, with an optional second one that removes it.
    Interaction(InteractionTag),
}

impl From<Tag> for TagGroupItem {
    fn from(tag: Tag) -> Self {
        Self::Tag(tag)
    }
}

impl From<InteractionTag> for TagGroupItem {
    fn from(tag: InteractionTag) -> Self {
        Self::Interaction(tag)
    }
}

/// A Fluent 2 tag group: tags in a row, in one size and appearance.
///
/// The group is a toolbar: Left and Right move focus between its tags, as
/// [`gpui_kit::base::Toolbar`] does it. A group with
/// [`on_dismiss`](Self::on_dismiss) makes every tag in it dismissible, tells
/// the handler which tag by its value, and moves focus to the tag after the
/// dismissed one, or the one before when it was the last.
///
/// A group with [`overflow`](Self::overflow) is as wide as its caller makes
/// it, and hides the tags it has no room for, the last first, behind an
/// interaction tag reading "+N" that opens a menu of them: Fluent's
/// TagGroup in its `Overflow`, as Fluent's example composes them.
///
/// ```ignore
/// use gpui_fluent_ui::component::{Avatar, InteractionTag, TagGroup};
/// use gpui_fluent_ui::{Styled as _, px};
///
/// let people = ["Mira Castell", "Jonas Petrov", "Aiko Tanabe", "Lucia Ferrand"];
/// let group = TagGroup::new("people")
///     .accessibility_label("People")
///     .overflow(true)
///     .w(px(320.))
///     .tags(people.map(|name| {
///         InteractionTag::new(name, name)
///             .media(Avatar::new(format!("{name} avatar")).name(name))
///             .secondary_text("Available")
///     }));
/// ```
#[derive(IntoElement)]
#[must_use]
pub struct TagGroup {
    id: ElementId,
    tags: SmallVec<[TagGroupItem; 4]>,
    size: Option<TagSize>,
    appearance: TagAppearance,
    disabled: bool,
    on_dismiss: Option<GroupDismissHandler>,
    accessibility_label: Option<SharedString>,
    overflow: bool,
    minimum_visible: usize,
    overflow_padding: Option<Pixels>,
    overflow_focus: Option<FocusHandle>,
    style: StyleRefinement,
}

impl TagGroup {
    /// An empty group of medium, filled tags.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            tags: SmallVec::new(),
            size: None,
            appearance: TagAppearance::default(),
            disabled: false,
            on_dismiss: None,
            accessibility_label: None,
            overflow: false,
            minimum_visible: 0,
            overflow_padding: None,
            overflow_focus: None,
            style: StyleRefinement::default(),
        }
    }

    /// Hides the tags the group has no room for behind a tag reading "+N",
    /// which opens a menu of them.
    ///
    /// The group is then as wide as its caller makes it (`w`, `w_full`, a
    /// flex parent): what it is given is what the tags must fit in, and the
    /// decision is made again every frame. Tags leave from the end. The
    /// "+N" tag is in the group's size and appearance and is announced as
    /// "N more tags"; a hidden tag is a menu item named by its label, with
    /// its [`secondary_text`](Tag::secondary_text) under it, and an
    /// interaction tag's item does what its [`on_click`](InteractionTag::on_click)
    /// does. A hidden tag is not drawn and is no tab stop, so the arrow keys
    /// pass over it.
    pub fn overflow(mut self, overflow: bool) -> Self {
        self.overflow = overflow;
        self
    }

    /// Whether the group hides what it has no room for.
    pub fn is_overflowing(&self) -> bool {
        self.overflow
    }

    /// How many tags a group with [`overflow`](Self::overflow) shows
    /// whatever its room: Fluent's `minimumVisible`. None, unless this is
    /// set.
    pub fn minimum_visible(mut self, minimum: usize) -> Self {
        self.minimum_visible = minimum;
        self
    }

    /// Room a group with [`overflow`](Self::overflow) keeps free at its end,
    /// which the gaps between its tags must fit in: Fluent's `padding`
    /// option of `Overflow`, which does not count the gaps. The gap between
    /// two tags times the number of tags that fit, unless this is set.
    pub fn overflow_padding(mut self, padding: Pixels) -> Self {
        self.overflow_padding = Some(padding);
        self
    }

    /// Uses a caller-owned focus handle for the "+N" tag of a group with
    /// [`overflow`](Self::overflow).
    pub fn track_overflow_focus(mut self, handle: &FocusHandle) -> Self {
        self.overflow_focus = Some(handle.clone());
        self
    }

    /// Adds a tag.
    pub fn tag(mut self, tag: impl Into<TagGroupItem>) -> Self {
        self.tags.push(tag.into());
        self
    }

    /// Adds tags.
    pub fn tags<T: Into<TagGroupItem>>(mut self, tags: impl IntoIterator<Item = T>) -> Self {
        self.tags.extend(tags.into_iter().map(Into::into));
        self
    }

    /// How many tags the group holds.
    pub fn len(&self) -> usize {
        self.tags.len()
    }

    /// Whether the group holds no tag.
    pub fn is_empty(&self) -> bool {
        self.tags.is_empty()
    }

    /// Sets the size of every tag in the group, on Fluent's tag scale.
    /// [`Sizable::with_size`] sets it from a control tier.
    pub fn with_tag_size(mut self, size: TagSize) -> Self {
        self.size = Some(size);
        self
    }

    /// The size set on this component; `None` when it follows
    /// [`control_size`](crate::control_size).
    pub fn tag_size(&self) -> Option<TagSize> {
        self.size
    }

    /// Sets the appearance of every tag in the group.
    pub fn with_appearance(mut self, appearance: TagAppearance) -> Self {
        self.appearance = appearance;
        self
    }

    /// The appearance of the group's tags.
    pub fn appearance(&self) -> TagAppearance {
        self.appearance
    }

    /// Disables every tag in the group.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Whether the whole group is disabled.
    pub fn is_disabled(&self) -> bool {
        self.disabled
    }

    /// Makes every tag in the group dismissible and sets what is called
    /// with the value of the one dismissed.
    pub fn on_dismiss(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_dismiss = Some(Rc::new(handler));
        self
    }

    /// Sets the name assistive technology reads for the group.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }
}

impl Styled for TagGroup {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl Sizable for TagGroup {
    fn with_size(self, size: FluentSize) -> Self {
        self.with_tag_size(size.into())
    }
}

/// What the overflow menu of a [`TagGroup`] shows for a tag it hides, and
/// does when that item is chosen.
struct Hidden {
    id: ElementId,
    label: SharedString,
    secondary: Option<SharedString>,
    disabled: bool,
    on_click: Option<ClickHandler>,
}

/// Moves focus off a tag that is about to be removed: `forward` to the tag
/// after it, otherwise back past the `own` tab stops of the tag itself to
/// the tag before it.
fn leave(forward: bool, own: usize, window: &mut Window, cx: &mut App) {
    if forward {
        window.focus_next(cx);
    } else {
        for _ in 0..own {
            window.focus_prev(cx);
        }
    }
}

impl RenderOnce for TagGroup {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let size = crate::size::resolve_size(self.size, TagSize::default(), TagSize::from, cx);
        let theme = cx.fluent();
        let gap = Metrics::new(size, TagShape::default(), theme).group_gap;
        let count = self.tags.len();
        let (appearance, group_disabled) = (self.appearance, self.disabled);
        let on_dismiss = self.on_dismiss;

        // What a tag calls when it is dismissed: focus leaves it first, for
        // the tag after it, from the last of several tags to the one before,
        // or onward out of the group when dismissing the final remaining tag,
        // and then the group's handler hears which tag it was. A disabled tag
        // is not a tab stop, so focus passes over it either way.
        let dismiss = |index: usize, value: SharedString, own: usize| {
            on_dismiss.clone().map(move |handler| {
                let forward = index + 1 < count || count == 1;
                move |_: &(), window: &mut Window, cx: &mut App| {
                    leave(forward, own, window, cx);
                    handler(&value, window, cx);
                }
            })
        };

        let (hidden, tags): (Vec<Hidden>, Vec<AnyElement>) = self
            .tags
            .into_iter()
            .enumerate()
            .map(|(index, tag)| match tag {
                TagGroupItem::Tag(tag) => {
                    let disabled = tag.disabled || group_disabled;
                    let tag = tag
                        .with_tag_size(size)
                        .with_appearance(appearance)
                        .disabled(disabled);
                    let dismissible = tag.dismissible;
                    let tag = match dismiss(index, tag.shown_value(), 1) {
                        Some(dismiss) if tag.on_dismiss.is_none() => tag.on_dismiss(dismiss),
                        _ => tag.dismissible(dismissible),
                    };
                    let hidden = Hidden {
                        id: tag.id.clone(),
                        label: tag.label.clone(),
                        secondary: tag.secondary_text.clone(),
                        disabled,
                        on_click: None,
                    };
                    (hidden, tag.into_any_element())
                }
                TagGroupItem::Interaction(tag) => {
                    let disabled = tag.disabled || group_disabled;
                    let tag = tag
                        .with_tag_size(size)
                        .with_appearance(appearance)
                        .disabled(disabled);
                    let tag = match dismiss(index, tag.shown_value(), 2) {
                        Some(dismiss) if tag.on_dismiss.is_none() => tag.on_dismiss(dismiss),
                        _ => tag,
                    };
                    let hidden = Hidden {
                        id: tag.id.clone(),
                        label: tag.label.clone(),
                        secondary: tag.secondary_text.clone(),
                        disabled,
                        on_click: tag.on_click.clone(),
                    };
                    (hidden, tag.into_any_element())
                }
            })
            .unzip();

        let toolbar = gpui_kit::base::Toolbar::new(self.id)
            .disabled(group_disabled)
            .map(crate::row::block_row_keys)
            .flex_row_dir(cx)
            .flex_none()
            .items_center()
            .when_some(self.accessibility_label, |this, label| {
                this.aria_label(label)
            });
        if !self.overflow {
            return toolbar.gap(gap).children(tags).refine_style(&self.style);
        }

        // Fluent's `Overflow` does not count the gaps between items; the
        // room kept for them is its `padding`.
        let padding = self
            .overflow_padding
            .unwrap_or_else(|| gap * hidden.len() as f32);
        let row = hidden.iter().zip(tags).fold(
            Overflow::new(OVERFLOW_ROW)
                .w_full()
                .item_gap(gap)
                .padding(padding)
                .minimum_visible(self.minimum_visible),
            |row, (hidden, tag)| row.item(OverflowItem::new(hidden.id.clone(), tag)),
        );
        let focus = self.overflow_focus;
        let row = row.menu(move |ids| {
            let count = ids.len();
            let trigger = InteractionTag::new(part::OVERFLOW_TRIGGER, format!("+{count}"))
                .with_tag_size(size)
                .with_appearance(appearance)
                .disabled(group_disabled)
                .accessibility_label(format!("{count} more tags"))
                .when_some(focus.as_ref(), |trigger, handle| {
                    trigger.track_focus(handle)
                });
            let items = ids.iter().filter_map(|id| {
                let tag = hidden.iter().find(|tag| tag.id == *id)?;
                let item = MenuItem::new(tag.id.clone(), tag.label.clone()).disabled(tag.disabled);
                let item = match tag.secondary.clone() {
                    Some(secondary) => item.sub_text(secondary),
                    None => item,
                };
                Some(match tag.on_click.clone() {
                    Some(on_click) => {
                        item.on_click(move |event, window, cx| on_click(event, window, cx))
                    }
                    None => item,
                })
            });
            Menu::new(OVERFLOW_MENU)
                .with_size(match size {
                    TagSize::ExtraSmall | TagSize::Small => FluentSize::Small,
                    TagSize::Medium => FluentSize::Medium,
                })
                .trigger(trigger)
                .entries(items)
                .into_any_element()
        });
        toolbar.child(row).refine_style(&self.style)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_exposed_tag_divider_uses_the_row_foreground() {
        let theme = FluentTheme::high_contrast();
        let ink = theme.colors.neutral_foreground_1_selected;
        for appearance in [
            TagAppearance::Outline,
            TagAppearance::Brand,
            TagAppearance::Filled,
        ] {
            for (selected, disabled) in [(false, false), (true, false), (false, true), (true, true)]
            {
                let read = || divider(appearance, selected, disabled, &theme);
                let standalone = read();
                let expected = if appearance == TagAppearance::Outline && (disabled || !selected) {
                    ink
                } else {
                    standalone
                };
                assert_eq!(crate::row::with_ink(Some(ink), read), expected);
            }
        }
    }
}
