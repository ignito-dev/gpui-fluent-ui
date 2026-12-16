//! Persona: a person, as their avatar beside up to four lines about them,
//! or their presence alone beside the same lines.
//!
//! Fluent lays a persona out on a grid. Every case of it is a row or a
//! column of two things, the media and the lines, so it is laid out here as
//! one: the media beside or above a column of lines. The avatar is this
//! crate's [`Avatar`], badge, ring and all.

use fluent_assets::IconName;
use fluent_theme::{ActiveFluentTheme as _, FluentTheme};
use gpui_kit::base::{LayoutDirection, LogicalStyledExt as _, StyledExt as _, TestSupportExt as _};
use gpui_kit::{
    App, ElementId, Hsla, ImageSource, InteractiveElement as _, IntoElement, ParentElement as _,
    Pixels, RenderOnce, Role, SharedString, StatefulInteractiveElement as _, StyleRefinement,
    Styled, Window, div, prelude::FluentBuilder as _, px,
};

use crate::avatar::{Avatar, AvatarColor, AvatarShape, AvatarSize, PresenceStatus};
use crate::{FluentSize, Icon, Sizable, Text, TextRole};

/// The element ids of a persona's parts, below the persona's own id.
///
/// With `test-support` each part is observed under its id, so a UI test or
/// the reference suite can find the box the part was laid out at. Each is
/// the name `reference/cases/persona.md` measures the part under. The avatar's
/// own parts, its presence badge among them, are [`crate::avatar::part`]'s.
pub mod part {
    /// The avatar.
    pub const AVATAR: &str = "avatar";
    /// The presence badge of a persona that shows its presence alone.
    pub const PRESENCE: &str = "presence";
    /// That badge's glyph.
    pub const PRESENCE_ICON: &str = "presenceIcon";
    /// The first line: the person's name.
    pub const PRIMARY: &str = "primary";
    /// The second line.
    pub const SECONDARY: &str = "secondary";
    /// The third line.
    pub const TERTIARY: &str = "tertiary";
    /// The fourth line.
    pub const QUATERNARY: &str = "quaternary";
}

/// How large a persona is: its avatar and, at the two largest, its lines.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum PersonaSize {
    /// A 20px avatar.
    ExtraSmall,
    /// A 28px avatar.
    Small,
    /// A 32px avatar.
    #[default]
    Medium,
    /// A 36px avatar.
    Large,
    /// A 40px avatar, and a Subtitle 2 first line.
    ExtraLarge,
    /// A 56px avatar, a Subtitle 2 first line and Body 1 lines after it.
    Huge,
}

/// Where the lines are, from the avatar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PersonaTextPosition {
    /// After it, on the side reading goes to.
    #[default]
    After,
    /// Before it, on the side reading comes from, set against the avatar.
    Before,
    /// Under it, each centred on it.
    Below,
}

/// How the avatar and the lines beside it are aligned top to bottom.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PersonaTextAlignment {
    /// Both from the top.
    #[default]
    Start,
    /// Each centred on the other.
    Center,
}

/// What scales with a persona's size, from
/// `reference/measurements/persona.md`.
struct Metrics {
    /// Between the avatar and the lines.
    spacing: Pixels,
    /// The edge of the badge of a persona that shows its presence alone.
    badge: f32,
    /// Between that badge and the lines.
    badge_spacing: Pixels,
    primary: TextRole,
    /// The role of every line after the first, beside an avatar.
    supporting: TextRole,
}

impl PersonaSize {
    /// The avatar a persona of this size shows: Fluent's `avatarSizes`.
    pub fn avatar(self) -> AvatarSize {
        match self {
            Self::ExtraSmall => AvatarSize::Size20,
            Self::Small => AvatarSize::Size28,
            Self::Medium => AvatarSize::Size32,
            Self::Large => AvatarSize::Size36,
            Self::ExtraLarge => AvatarSize::Size40,
            Self::Huge => AvatarSize::Size56,
        }
    }

    fn metrics(self, theme: &FluentTheme, presence_only: bool) -> Metrics {
        let gap = &theme.spacing.horizontal;
        // The badge's edge is Fluent's `presenceSizes`: tiny, extra-small,
        // small, medium and large twice.
        let (spacing, badge, badge_spacing) = match self {
            Self::ExtraSmall => (gap.s_nudge, 6., gap.s_nudge),
            Self::Small => (gap.s, 10., gap.s_nudge),
            Self::Medium => (gap.s, 12., gap.s),
            Self::Large => (gap.m_nudge, 16., gap.m_nudge),
            Self::ExtraLarge => (gap.m_nudge, 20., gap.m_nudge),
            Self::Huge => (gap.m, 20., gap.m),
        };
        Metrics {
            spacing,
            badge,
            badge_spacing,
            primary: match self {
                Self::ExtraLarge | Self::Huge => TextRole::Subtitle2,
                _ => TextRole::Body1,
            },
            // The largest persona sets its other lines in body text, beside
            // its avatar only: beside a presence alone they stay captions.
            supporting: match self {
                Self::Huge if !presence_only => TextRole::Body1,
                _ => TextRole::Caption1,
            },
        }
    }
}

/// How far the second line is pulled up under the first: Fluent's
/// `secondLineSpacing`, a `margin-top` of -2px, which no token holds.
const SECOND_LINE_PULL: Pixels = px(2.);

/// The glyph's colour in a presence badge. The same as an avatar's badge
/// paints it; `avatar.rs` keeps its own to itself.
fn presence_color(status: PresenceStatus, theme: &FluentTheme) -> Hsla {
    let c = &theme.colors;
    match status {
        PresenceStatus::Available => c.palette_light_green_foreground_3,
        PresenceStatus::Away => c.palette_marigold_background_3,
        PresenceStatus::Busy | PresenceStatus::DoNotDisturb | PresenceStatus::Blocked => {
            c.palette_red_background_3
        }
        PresenceStatus::Offline | PresenceStatus::Unknown => c.neutral_foreground_3,
        PresenceStatus::OutOfOffice => c.palette_berry_foreground_3,
    }
}

/// The glyph for a presence badge `edge` wide: Fluent's `PresenceBadge`
/// draws the 10px glyph at its two smallest sizes, then the 12, 16 and 20px
/// ones.
fn presence_glyph(status: PresenceStatus, edge: f32) -> IconName {
    use IconName::*;
    let set = match edge {
        edge if edge <= 10. => 0,
        edge if edge <= 12. => 1,
        edge if edge <= 16. => 2,
        _ => 3,
    };
    let glyphs = match status {
        PresenceStatus::Available => [
            PresenceAvailable10Filled,
            PresenceAvailable12Filled,
            PresenceAvailable16Filled,
            PresenceAvailable20Filled,
        ],
        PresenceStatus::Away => [
            PresenceAway10Filled,
            PresenceAway12Filled,
            PresenceAway16Filled,
            PresenceAway20Filled,
        ],
        PresenceStatus::Busy => [
            PresenceBusy10Filled,
            PresenceBusy12Filled,
            PresenceBusy16Filled,
            PresenceBusy20Filled,
        ],
        PresenceStatus::DoNotDisturb => [
            PresenceDnd10Filled,
            PresenceDnd12Filled,
            PresenceDnd16Filled,
            PresenceDnd20Filled,
        ],
        PresenceStatus::Offline => [
            PresenceOffline10Regular,
            PresenceOffline12Regular,
            PresenceOffline16Regular,
            PresenceOffline20Regular,
        ],
        PresenceStatus::OutOfOffice => [
            PresenceOof10Regular,
            PresenceOof12Regular,
            PresenceOof16Regular,
            PresenceOof20Regular,
        ],
        PresenceStatus::Unknown => [
            PresenceUnknown10Regular,
            PresenceUnknown12Regular,
            PresenceUnknown16Regular,
            PresenceUnknown20Regular,
        ],
        PresenceStatus::Blocked => [
            PresenceBlocked10Regular,
            PresenceBlocked12Regular,
            PresenceBlocked16Regular,
            PresenceBlocked20Regular,
        ],
    };
    glyphs[set]
}

/// A person: their avatar, or their presence alone, with up to four lines.
///
/// A persona takes no input and has no role of its own: its avatar is an
/// image named by the person, its lines are read as text, and a presence
/// shown alone is an image named by the status.
///
/// A persona is as wide as its avatar and its longest line. Given less than
/// that, through [`Styled`] (`w`, `max_w`) or by what it is in, the avatar
/// keeps its size and the lines wrap in what is left, as Fluent's do. For
/// lines that stay on one line and are cut off instead, add
/// `whitespace_nowrap()` and `overflow_hidden()`.
#[derive(IntoElement)]
#[must_use]
pub struct Persona {
    id: ElementId,
    name: Option<SharedString>,
    primary: Option<SharedString>,
    secondary: Option<SharedString>,
    tertiary: Option<SharedString>,
    quaternary: Option<SharedString>,
    size: PersonaSize,
    position: PersonaTextPosition,
    alignment: PersonaTextAlignment,
    presence: Option<PresenceStatus>,
    presence_only: bool,
    image: Option<ImageSource>,
    initials: Option<SharedString>,
    avatar_color: AvatarColor,
    avatar_shape: AvatarShape,
    accessibility_label: Option<SharedString>,
    style: StyleRefinement,
}

impl Persona {
    /// A medium persona with no name, no lines and the person glyph.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            name: None,
            primary: None,
            secondary: None,
            tertiary: None,
            quaternary: None,
            size: PersonaSize::default(),
            position: PersonaTextPosition::default(),
            alignment: PersonaTextAlignment::default(),
            presence: None,
            presence_only: false,
            image: None,
            initials: None,
            avatar_color: AvatarColor::default(),
            avatar_shape: AvatarShape::default(),
            accessibility_label: None,
            style: StyleRefinement::default(),
        }
    }

    /// The person's name: it names the avatar, gives it its initials, and is
    /// the first line unless [`Persona::primary_text`] sets another.
    pub fn name(mut self, name: impl Into<SharedString>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// The first line, in place of the name.
    pub fn primary_text(mut self, text: impl Into<SharedString>) -> Self {
        self.primary = Some(text.into());
        self
    }

    /// The second line.
    pub fn secondary_text(mut self, text: impl Into<SharedString>) -> Self {
        self.secondary = Some(text.into());
        self
    }

    /// The third line.
    pub fn tertiary_text(mut self, text: impl Into<SharedString>) -> Self {
        self.tertiary = Some(text.into());
        self
    }

    /// The fourth line.
    pub fn quaternary_text(mut self, text: impl Into<SharedString>) -> Self {
        self.quaternary = Some(text.into());
        self
    }

    /// Sets the size on Fluent's own six-step scale. [`Sizable`] sets it by
    /// the three common tiers instead.
    pub fn with_persona_size(mut self, size: PersonaSize) -> Self {
        self.size = size;
        self
    }

    /// Puts the lines after the avatar (the default), before it or under
    /// it.
    pub fn with_text_position(mut self, position: PersonaTextPosition) -> Self {
        self.position = position;
        self
    }

    /// Aligns the avatar and the lines beside it from the top (the default)
    /// or centred on each other.
    pub fn with_text_alignment(mut self, alignment: PersonaTextAlignment) -> Self {
        self.alignment = alignment;
        self
    }

    /// Shows the person's presence: in a badge on the avatar, or alone with
    /// [`Persona::presence_only`].
    pub fn presence(mut self, status: PresenceStatus) -> Self {
        self.presence = Some(status);
        self
    }

    /// Shows the presence badge in place of the avatar. A persona with no
    /// presence then shows the lines alone.
    pub fn presence_only(mut self, presence_only: bool) -> Self {
        self.presence_only = presence_only;
        self
    }

    /// The person's picture, over their initials.
    pub fn image(mut self, source: impl Into<ImageSource>) -> Self {
        self.image = Some(source.into());
        self
    }

    /// Shows these initials on the avatar instead of the name's.
    pub fn initials(mut self, initials: impl Into<SharedString>) -> Self {
        self.initials = Some(initials.into());
        self
    }

    /// Sets the colour of the avatar's disc.
    pub fn with_avatar_color(mut self, color: AvatarColor) -> Self {
        self.avatar_color = color;
        self
    }

    /// Sets the avatar's outline.
    pub fn with_avatar_shape(mut self, shape: AvatarShape) -> Self {
        self.avatar_shape = shape;
        self
    }

    /// Names the avatar for assistive technology, over the person's name.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// The size on Fluent's six-step scale.
    pub fn persona_size(&self) -> PersonaSize {
        self.size
    }

    /// Where the lines are, from the avatar.
    pub fn text_position(&self) -> PersonaTextPosition {
        self.position
    }

    /// How the avatar and the lines are aligned top to bottom.
    pub fn text_alignment(&self) -> PersonaTextAlignment {
        self.alignment
    }

    /// Whether the presence badge stands in place of the avatar.
    pub fn is_presence_only(&self) -> bool {
        self.presence_only
    }

    /// The first line shown: the primary text, or the name.
    pub fn shown_primary(&self) -> Option<&SharedString> {
        self.primary.as_ref().or(self.name.as_ref())
    }

    /// The size of the avatar this persona shows.
    pub fn avatar_size(&self) -> AvatarSize {
        self.size.avatar()
    }
}

impl Styled for Persona {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// `Small`, `Medium` and `Large` are the persona sizes of the same names.
impl Sizable for Persona {
    fn with_size(self, size: FluentSize) -> Self {
        self.with_persona_size(match size {
            FluentSize::Small => PersonaSize::Small,
            FluentSize::Large => PersonaSize::Large,
            _ => PersonaSize::Medium,
        })
    }
}

impl RenderOnce for Persona {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let rtl = LayoutDirection::global(cx).is_rtl();
        let theme = cx.fluent();
        let metrics = self.size.metrics(theme, self.presence_only);
        let below = self.position == PersonaTextPosition::Below;
        let centred = self.alignment == PersonaTextAlignment::Center;
        let primary_height = metrics.primary.token(theme).line_height;

        // The lines. Each is a box as wide as its text, or as wide as the
        // persona leaves the lines where its text is longer than that, and
        // then it wraps; the first is the primary foreground and the rest
        // the secondary one.
        let primary = self.shown_primary().cloned();
        // The avatar is an image named for the person. A first line that
        // says the same name is what that image already told a screen
        // reader; any other line is read as text.
        let named_by_avatar = !self.presence_only
            && primary.is_some()
            && primary == self.accessibility_label.clone().or(self.name.clone());
        let supporting = crate::row::ink().unwrap_or(theme.colors.neutral_foreground_2);
        let line = |id: &'static str, text: SharedString, role: TextRole, color: Hsla| {
            Text::new(text)
                .with_id(id)
                .with_role(role)
                .with_color(color)
                .flex_none()
        };
        // The column is as wide as its widest line and no wider than the
        // persona has room for: Fluent's lines are in a grid column that
        // takes what the avatar leaves of the persona's width, and a line
        // longer than the column wraps in it (`persona/wrapped/…`). A flex
        // item is otherwise never narrower than its text, so the column's
        // least width is taken off.
        let lines = div()
            .flex()
            .flex_col()
            .flex_shrink_1()
            .min_w_0()
            .map(|this| match self.position {
                PersonaTextPosition::After => {
                    if rtl {
                        this.items_end()
                    } else {
                        this.items_start()
                    }
                }
                PersonaTextPosition::Before => {
                    if rtl {
                        this.items_start()
                    } else {
                        this.items_end()
                    }
                }
                PersonaTextPosition::Below => this.items_center(),
            })
            .when_some(primary, |this, text| {
                this.child(
                    line(
                        part::PRIMARY,
                        text,
                        metrics.primary,
                        crate::row::ink().unwrap_or(theme.colors.neutral_foreground_1),
                    )
                    .presentational(named_by_avatar),
                )
            })
            .when_some(self.secondary, |this, text| {
                this.child(
                    line(part::SECONDARY, text, metrics.supporting, supporting)
                        .mt(-SECOND_LINE_PULL),
                )
            })
            .when_some(self.tertiary, |this, text| {
                this.child(line(part::TERTIARY, text, metrics.supporting, supporting))
            })
            .when_some(self.quaternary, |this, text| {
                this.child(line(part::QUATERNARY, text, metrics.supporting, supporting))
            });

        // The media: the avatar, or the presence badge alone, or nothing for
        // a persona told to show a presence it has not got, as in Fluent.
        let spacing = if self.presence_only {
            metrics.badge_spacing
        } else {
            metrics.spacing
        };
        let media = match (self.presence_only, self.presence) {
            (true, None) => None,
            (true, Some(status)) => {
                let edge = px(metrics.badge);
                let badge = div()
                    .id(part::PRESENCE)
                    .test_support()
                    .role(Role::Image)
                    .aria_label(status.label())
                    .flex_none()
                    .size(edge)
                    .rounded_full()
                    .bg(theme.colors.neutral_background_1)
                    .child(
                        div()
                            .id(part::PRESENCE_ICON)
                            .test_support()
                            .size_full()
                            .child(
                                Icon::new(presence_glyph(status, metrics.badge))
                                    .with_edge(edge)
                                    .with_color(presence_color(status, theme)),
                            ),
                    );
                // Beside the lines, from the top, the badge is centred on the
                // first line and not on the whole persona, at every size but
                // the two largest: Fluent's `alignToPrimary`.
                let on_primary = !below
                    && !centred
                    && !matches!(self.size, PersonaSize::ExtraLarge | PersonaSize::Huge);
                Some(if on_primary {
                    div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .h(primary_height)
                        .child(badge)
                        .into_any_element()
                } else {
                    badge.into_any_element()
                })
            }
            (false, presence) => Some(
                Avatar::new(part::AVATAR)
                    .with_avatar_size(self.size.avatar())
                    .with_shape(self.avatar_shape)
                    .with_color(self.avatar_color)
                    .when_some(self.name, |this, name| this.name(name))
                    .when_some(self.initials, |this, initials| this.initials(initials))
                    .when_some(self.image, |this, image| this.image(image))
                    .when_some(presence, |this, status| this.presence(status))
                    .when_some(self.accessibility_label, |this, label| {
                        this.accessibility_label(label)
                    })
                    .into_any_element(),
            ),
        };
        let media = media.map(|media| {
            div()
                .flex()
                .flex_none()
                .map(|this| match self.position {
                    PersonaTextPosition::After => this.me(spacing, cx),
                    PersonaTextPosition::Before => this.ms(spacing, cx),
                    PersonaTextPosition::Below => this.mb(spacing),
                })
                .child(media)
        });

        div()
            .id(self.id)
            .test_support()
            .flex_none()
            .font_family(theme.font_family.clone())
            .font_features(theme.font_features.clone())
            .map(|this| match (below, centred) {
                (true, _) => this.flex().flex_col().items_center(),
                (false, true) => this.flex_row_dir(cx).items_center(),
                (false, false) => this.flex_row_dir(cx).items_start(),
            })
            .map(|this| match self.position {
                PersonaTextPosition::Before => this.child(lines).children(media),
                _ => this.children(media).child(lines),
            })
            // Last, so the caller's styles win.
            .refine_style(&self.style)
    }
}
