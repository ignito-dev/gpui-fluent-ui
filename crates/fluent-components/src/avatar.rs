//! Avatar: a person, as their picture, their initials or a generic glyph,
//! with their presence and whether they are active.
//!
//! The coloured disc is a child over a root with no fill, as Fluent's is.
//! The picture, where there is one, covers the initials, which stay beneath
//! it. Base's `Avatar` renders its picture slot *instead of* its fallback, so
//! this composes Base's two slots, `AvatarFallback` and `AvatarImage`, itself.

use std::time::Duration;

use fluent_assets::IconName;
use fluent_theme::{ActiveFluentTheme as _, FluentTheme};
use fluent_tokens::CubicBezier;
use gpui_kit::base::{
    AvatarFallback, AvatarImage, Easing, LayoutDirection, StyledExt as _, TestSupportExt as _,
    Transition, transition,
};
use gpui_kit::{
    App, Bounds, BoxShadow, ElementId, Hsla, ImageSource, InteractiveElement as _, IntoElement,
    ObjectFit, ParentElement as _, PathBuilder, Pixels, Point, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, StyleRefinement, Styled, StyledImage as _, Window, canvas,
    div, point, prelude::FluentBuilder as _, px, transparent_black,
};

use crate::raster::paint_outer_box_shadow;
use crate::{FluentSize, Icon, Sizable};

/// The element ids of an avatar's parts, below the avatar's own id.
///
/// With `test-support` each part is observed under its id, so a UI test or
/// the reference suite can find the box the part was laid out at. Each is
/// the name `reference/cases/avatar.md` measures the part under.
pub mod part {
    /// The disc with the initials on it.
    pub const INITIALS: &str = "initials";
    /// The initials' line box, on the disc. The reference measures no such
    /// part: the initials are the disc's own text there.
    pub const TEXT: &str = "text";
    /// The disc with the person glyph on it, where there is no name.
    pub const ICON: &str = "icon";
    /// The picture.
    pub const IMAGE: &str = "image";
    /// The presence badge's disc.
    pub const BADGE: &str = "badge";
    /// The presence badge's glyph.
    pub const BADGE_ICON: &str = "badgeIcon";
    /// The ring around an active avatar.
    pub const RING: &str = "ring";
    /// The shadow under an active avatar.
    pub const SHADOW: &str = "shadow";
}

/// How large an avatar is: its edge, one of Fluent's fourteen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum AvatarSize {
    /// 16px.
    Size16,
    /// 20px.
    Size20,
    /// 24px.
    Size24,
    /// 28px.
    Size28,
    /// 32px.
    #[default]
    Size32,
    /// 36px.
    Size36,
    /// 40px.
    Size40,
    /// 48px.
    Size48,
    /// 56px.
    Size56,
    /// 64px.
    Size64,
    /// 72px.
    Size72,
    /// 96px.
    Size96,
    /// 120px.
    Size120,
    /// 128px.
    Size128,
}

/// An avatar's outline.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum AvatarShape {
    /// A circle.
    #[default]
    Circular,
    /// A square with corners rounded by an amount that grows with the size.
    Square,
}

/// The colour of an avatar's disc and of what is on it: neutral, the brand,
/// or one of Fluent's thirty named pairs, each a pale tint under a dark
/// shade of the same hue (the other way round in the dark theme).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum AvatarColor {
    /// Grey: the default, for a person with no colour of their own.
    #[default]
    Neutral,
    /// The brand colour.
    Brand,
    /// Fluent's dark red pair.
    DarkRed,
    /// Fluent's cranberry pair.
    Cranberry,
    /// Fluent's red pair.
    Red,
    /// Fluent's pumpkin pair.
    Pumpkin,
    /// Fluent's peach pair.
    Peach,
    /// Fluent's marigold pair.
    Marigold,
    /// Fluent's gold pair.
    Gold,
    /// Fluent's brass pair.
    Brass,
    /// Fluent's brown pair.
    Brown,
    /// Fluent's forest pair.
    Forest,
    /// Fluent's seafoam pair.
    Seafoam,
    /// Fluent's dark green pair.
    DarkGreen,
    /// Fluent's light teal pair.
    LightTeal,
    /// Fluent's teal pair.
    Teal,
    /// Fluent's steel pair.
    Steel,
    /// Fluent's blue pair.
    Blue,
    /// Fluent's royal blue pair.
    RoyalBlue,
    /// Fluent's cornflower pair.
    Cornflower,
    /// Fluent's navy pair.
    Navy,
    /// Fluent's lavender pair.
    Lavender,
    /// Fluent's purple pair.
    Purple,
    /// Fluent's grape pair.
    Grape,
    /// Fluent's lilac pair.
    Lilac,
    /// Fluent's pink pair.
    Pink,
    /// Fluent's magenta pair.
    Magenta,
    /// Fluent's plum pair.
    Plum,
    /// Fluent's beige pair.
    Beige,
    /// Fluent's mink pair.
    Mink,
    /// Fluent's platinum pair.
    Platinum,
    /// Fluent's anchor pair.
    Anchor,
}

/// Whether the person is active, which an avatar shows by a ring, a shadow
/// or both, and by shrinking and fading when they are not.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum AvatarActivity {
    /// Neither: the avatar as it is.
    #[default]
    Unset,
    /// Active: the ring, the shadow or both, as the active appearance says.
    Active,
    /// Not active: smaller and faded.
    Inactive,
}

/// How an active avatar shows it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum AvatarActiveAppearance {
    /// A brand-coloured ring around the avatar.
    #[default]
    Ring,
    /// A shadow under the avatar.
    Shadow,
    /// Both the ring and the shadow.
    RingShadow,
}

/// A person's availability, shown by a badge in the avatar's corner.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum PresenceStatus {
    /// Available: a green tick.
    Available,
    /// Away: a yellow clock.
    Away,
    /// Busy: a red disc.
    Busy,
    /// Do not disturb: a red bar.
    DoNotDisturb,
    /// Offline: a grey cross.
    Offline,
    /// Out of office: a purple arrow.
    OutOfOffice,
    /// Unknown: a grey ring.
    Unknown,
    /// Blocked: a red barred circle.
    Blocked,
}

impl PresenceStatus {
    /// The status in words, as Fluent's `PresenceBadge` names it to
    /// assistive technology.
    pub fn label(self) -> &'static str {
        match self {
            Self::Available => "available",
            Self::Away => "away",
            Self::Busy => "busy",
            Self::DoNotDisturb => "do not disturb",
            Self::Offline => "offline",
            Self::OutOfOffice => "out of office",
            Self::Unknown => "unknown",
            Self::Blocked => "blocked",
        }
    }
}

/// A person: their picture, else their initials, else a person glyph.
///
/// It is an image to assistive technology, named by the person's name (or
/// [`Avatar::accessibility_label`]) and described by their presence and by
/// whether they are active.
#[derive(IntoElement)]
#[must_use]
pub struct Avatar {
    id: ElementId,
    name: Option<SharedString>,
    initials: Option<SharedString>,
    image: Option<ImageSource>,
    size: AvatarSize,
    shape: AvatarShape,
    color: AvatarColor,
    activity: AvatarActivity,
    active_appearance: AvatarActiveAppearance,
    presence: Option<PresenceStatus>,
    accessibility_label: Option<SharedString>,
    style: StyleRefinement,
}

impl Avatar {
    /// A 32px avatar showing the person glyph, until given a name, initials
    /// or a picture.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            name: None,
            initials: None,
            image: None,
            size: AvatarSize::default(),
            shape: AvatarShape::default(),
            color: AvatarColor::default(),
            activity: AvatarActivity::default(),
            active_appearance: AvatarActiveAppearance::default(),
            presence: None,
            accessibility_label: None,
            style: StyleRefinement::default(),
        }
    }

    /// The person's name: it names the avatar, and its initials are shown
    /// where there is no picture.
    pub fn name(mut self, name: impl Into<SharedString>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// Shows these initials instead of the ones taken from the name.
    pub fn initials(mut self, initials: impl Into<SharedString>) -> Self {
        self.initials = Some(initials.into());
        self
    }

    /// The person's picture, over their initials.
    pub fn image(mut self, source: impl Into<ImageSource>) -> Self {
        self.image = Some(source.into());
        self
    }

    /// Sets the edge on Fluent's own fourteen-step scale. [`Sizable`] sets
    /// it by the three common tiers instead.
    pub fn with_avatar_size(mut self, size: AvatarSize) -> Self {
        self.size = size;
        self
    }

    /// Sets the outline: a circle, or a rounded square.
    pub fn with_shape(mut self, shape: AvatarShape) -> Self {
        self.shape = shape;
        self
    }

    /// Sets the colour of the disc and of what is on it.
    pub fn with_color(mut self, color: AvatarColor) -> Self {
        self.color = color;
        self
    }

    /// Says whether the person is active.
    pub fn with_activity(mut self, activity: AvatarActivity) -> Self {
        self.activity = activity;
        self
    }

    /// Sets how an active avatar shows it.
    pub fn with_active_appearance(mut self, appearance: AvatarActiveAppearance) -> Self {
        self.active_appearance = appearance;
        self
    }

    /// Shows the person's presence in a badge in the corner.
    pub fn presence(mut self, status: PresenceStatus) -> Self {
        self.presence = Some(status);
        self
    }

    /// Names the avatar for assistive technology, over the person's name.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// The name assistive technology reads.
    pub fn accessible_name(&self) -> Option<&SharedString> {
        self.accessibility_label.as_ref().or(self.name.as_ref())
    }

    /// The initials shown where there is no picture: those given, or the
    /// name's, as Fluent's `getInitials` takes them, and only the first at
    /// 16px, as Fluent's `useAvatar` asks for (`firstInitialOnly: size <=
    /// 16`). `None` shows the person glyph instead.
    pub fn shown_initials(&self) -> Option<SharedString> {
        if let Some(initials) = &self.initials {
            return Some(initials.clone());
        }
        initials_of(self.name.as_deref()?, self.size == AvatarSize::Size16)
    }
}

/// `Small` is a 24px avatar, `Medium` 32px and `Large` 40px.
impl Sizable for Avatar {
    fn with_size(self, size: FluentSize) -> Self {
        self.with_avatar_size(match size {
            FluentSize::Small => AvatarSize::Size24,
            FluentSize::Large => AvatarSize::Size40,
            _ => AvatarSize::Size32,
        })
    }
}

impl Styled for Avatar {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// A name's initials as Fluent's `getInitials` takes them
/// (`@fluentui/react-avatar` `utils/getInitials.js`): with anything in
/// brackets and every symbol taken out, the first letter of the first word,
/// then of the second of two words or the third of three, upper-cased. A
/// name of one word, or of four or more, gives one letter, as `first_only`
/// does. A name that is a phone number, or that starts in a script Fluent
/// takes no initials from, gives none.
fn initials_of(name: &str, first_only: bool) -> Option<SharedString> {
    let name = cleaned(name);
    let first = name.chars().next()?;
    if is_unsupported(first) || is_phone_number(&name) {
        return None;
    }
    let words: Vec<&str> = name.split(' ').collect();
    let second = match words.len() {
        _ if first_only => None,
        2 => words[1].chars().next(),
        3 => words[2].chars().next(),
        _ => None,
    };
    let initials: String = std::iter::once(first)
        .chain(second)
        .flat_map(char::to_uppercase)
        .collect();
    Some(initials.into())
}

/// A name as `getInitials` reads it: brackets and what is in them out (an
/// unclosed one to the end), then symbols, then runs of white space made one
/// space, trimmed.
fn cleaned(name: &str) -> String {
    let mut kept = String::with_capacity(name.len());
    let mut chars = name.chars().peekable();
    while let Some(c) = chars.next() {
        if matches!(c, '(' | '[' | '{') {
            // To the first closing bracket of any kind, or the end.
            for c in chars.by_ref() {
                if matches!(c, ')' | ']' | '}') {
                    break;
                }
            }
            continue;
        }
        if !is_unwanted(c) {
            kept.push(c);
        }
    }
    kept.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// `UNWANTED_CHARS_REGEX`: control characters, ASCII symbols but the space,
/// Latin-1 symbols, IPA and combining marks, and the private use area on.
fn is_unwanted(c: char) -> bool {
    matches!(c,
        '\u{0}'..='\u{1F}'
        | '!'..='/'
        | ':'..='@'
        | '['..='`'
        | '{'..='\u{BF}'
        | '\u{250}'..='\u{36F}'
        | '\u{E000}'..='\u{FFFF}')
}

/// `UNSUPPORTED_TEXT_REGEX`: Arabic, Hangul, kana and CJK ideographs.
fn is_unsupported(c: char) -> bool {
    matches!(c,
        '\u{600}'..='\u{6FF}'
        | '\u{750}'..='\u{77F}'
        | '\u{8A0}'..='\u{8FF}'
        | '\u{1100}'..='\u{11FF}'
        | '\u{3130}'..='\u{318F}'
        | '\u{A960}'..='\u{A97F}'
        | '\u{AC00}'..='\u{D7AF}'
        | '\u{D7B0}'..='\u{D7FF}'
        | '\u{3040}'..='\u{309F}'
        | '\u{30A0}'..='\u{30FF}'
        | '\u{3400}'..='\u{4DBF}'
        | '\u{4E00}'..='\u{9FFF}'
        | '\u{F900}'..='\u{FAFF}')
}

/// `PHONENUMBER_REGEX`: digits with spaces between, or the same followed
/// by an extension, `ext` or `x` and digits.
fn is_phone_number(name: &str) -> bool {
    let digits = |text: &str| {
        let text = text.trim_end();
        text.len() >= 2
            && text.starts_with(|c: char| c.is_ascii_digit())
            && text.ends_with(|c: char| c.is_ascii_digit())
            && text
                .chars()
                .all(|c| c.is_ascii_digit() || c.is_whitespace())
    };
    if digits(name) {
        return true;
    }
    let lower = name.to_ascii_lowercase();
    for marker in ["ext", "x"] {
        if let Some(at) = lower.rfind(marker) {
            let (number, extension) = (&lower[..at], lower[at + marker.len()..].trim_start());
            let number = number.trim_end();
            let whole = number.len() == 1 && number.starts_with(|c: char| c.is_ascii_digit());
            if (whole || digits(number))
                && !extension.is_empty()
                && extension.chars().all(|c| c.is_ascii_digit())
            {
                return true;
            }
        }
    }
    false
}

/// What scales with an avatar's size, from `reference/measurements/avatar.md`.
#[derive(Clone)]
struct Metrics {
    edge: f32,
    /// The initials' size, which is also their line height.
    text: Pixels,
    /// The person glyph's edge.
    glyph: f32,
    /// A square avatar's corner radius.
    square_radius: Pixels,
    /// The active ring's width; it is as far from the avatar as it is wide.
    ring: Pixels,
    shadow: Vec<BoxShadow>,
    /// The presence badge's edge.
    badge: f32,
    /// How much wider than the badge the cut-out around it is, all round.
    cut_gap: Pixels,
}

impl AvatarSize {
    fn index(self) -> usize {
        self as usize
    }

    /// The edge, in pixels.
    pub fn edge(self) -> Pixels {
        px(EDGES[self.index()])
    }

    fn metrics(self, theme: &FluentTheme) -> Metrics {
        let i = self.index();
        let sizes = &theme.font_size;
        let radius = &theme.radius;
        let stroke = &theme.stroke;
        let shadows = &theme.shadows;
        // Each step, by the index of the first size it applies from.
        let step = |from: &[usize]| from.iter().filter(|&&start| i >= start).count();
        let text = [
            sizes.base_100,
            sizes.base_200,
            sizes.base_300,
            sizes.base_400,
            sizes.base_500,
            sizes.base_600,
        ][step(&[3, 4, 7, 9, 12])];
        let square_radius =
            [radius.small, radius.medium, radius.large, radius.xlarge][step(&[3, 8, 11])];
        let ring = [stroke.thick, stroke.thicker, stroke.thickest][step(&[8, 10])];
        let shadow = [
            &shadows.shadow_4,
            &shadows.shadow_8,
            &shadows.shadow_16,
            &shadows.shadow_28,
        ][step(&[4, 8, 10])]
        .clone();
        let cut_gap = [stroke.thin, stroke.thick][step(&[9])];
        Metrics {
            edge: EDGES[i],
            text,
            glyph: GLYPHS[i],
            square_radius,
            ring,
            shadow,
            badge: BADGES[i],
            cut_gap,
        }
    }
}

/// The edges, 16px to 128px.
const EDGES: [f32; 14] = [
    16., 20., 24., 28., 32., 36., 40., 48., 56., 64., 72., 96., 120., 128.,
];

/// The person glyph's edge at each size: it steps on boundaries of its own,
/// none of which a token holds (`icon.fontSize` in the reference).
const GLYPHS: [f32; 14] = [
    12., 16., 16., 20., 20., 20., 20., 24., 28., 32., 32., 48., 48., 48.,
];

/// The presence badge's edge at each size: Fluent's `PresenceBadge` sizes
/// `tiny` (6px) to `extra-large` (28px), measured as `badge.box.width`.
const BADGES: [f32; 14] = [
    6., 6., 6., 10., 10., 10., 12., 12., 16., 20., 20., 28., 28., 28.,
];

/// An inactive avatar is drawn at seven eighths of its size, as Fluent's
/// `transform: scale(0.875)` draws it.
const INACTIVE_SCALE: f32 = 0.875;

/// And at this opacity.
const INACTIVE_OPACITY: f32 = 0.8;

impl AvatarColor {
    /// The disc's colour and the colour of what is on it.
    fn pair(self, theme: &FluentTheme) -> (Hsla, Hsla) {
        let c = &theme.colors;
        match self {
            Self::Neutral => (c.neutral_background_6, c.neutral_foreground_3),
            Self::Brand => (
                c.brand_background_static,
                c.neutral_foreground_static_inverted,
            ),
            Self::DarkRed => (
                c.palette_dark_red_background_2,
                c.palette_dark_red_foreground_2,
            ),
            Self::Cranberry => (
                c.palette_cranberry_background_2,
                c.palette_cranberry_foreground_2,
            ),
            Self::Red => (c.palette_red_background_2, c.palette_red_foreground_2),
            Self::Pumpkin => (
                c.palette_pumpkin_background_2,
                c.palette_pumpkin_foreground_2,
            ),
            Self::Peach => (c.palette_peach_background_2, c.palette_peach_foreground_2),
            Self::Marigold => (
                c.palette_marigold_background_2,
                c.palette_marigold_foreground_2,
            ),
            Self::Gold => (c.palette_gold_background_2, c.palette_gold_foreground_2),
            Self::Brass => (c.palette_brass_background_2, c.palette_brass_foreground_2),
            Self::Brown => (c.palette_brown_background_2, c.palette_brown_foreground_2),
            Self::Forest => (c.palette_forest_background_2, c.palette_forest_foreground_2),
            Self::Seafoam => (
                c.palette_seafoam_background_2,
                c.palette_seafoam_foreground_2,
            ),
            Self::DarkGreen => (
                c.palette_dark_green_background_2,
                c.palette_dark_green_foreground_2,
            ),
            Self::LightTeal => (
                c.palette_light_teal_background_2,
                c.palette_light_teal_foreground_2,
            ),
            Self::Teal => (c.palette_teal_background_2, c.palette_teal_foreground_2),
            Self::Steel => (c.palette_steel_background_2, c.palette_steel_foreground_2),
            Self::Blue => (c.palette_blue_background_2, c.palette_blue_foreground_2),
            Self::RoyalBlue => (
                c.palette_royal_blue_background_2,
                c.palette_royal_blue_foreground_2,
            ),
            Self::Cornflower => (
                c.palette_cornflower_background_2,
                c.palette_cornflower_foreground_2,
            ),
            Self::Navy => (c.palette_navy_background_2, c.palette_navy_foreground_2),
            Self::Lavender => (
                c.palette_lavender_background_2,
                c.palette_lavender_foreground_2,
            ),
            Self::Purple => (c.palette_purple_background_2, c.palette_purple_foreground_2),
            Self::Grape => (c.palette_grape_background_2, c.palette_grape_foreground_2),
            Self::Lilac => (c.palette_lilac_background_2, c.palette_lilac_foreground_2),
            Self::Pink => (c.palette_pink_background_2, c.palette_pink_foreground_2),
            Self::Magenta => (
                c.palette_magenta_background_2,
                c.palette_magenta_foreground_2,
            ),
            Self::Plum => (c.palette_plum_background_2, c.palette_plum_foreground_2),
            Self::Beige => (c.palette_beige_background_2, c.palette_beige_foreground_2),
            Self::Mink => (c.palette_mink_background_2, c.palette_mink_foreground_2),
            Self::Platinum => (
                c.palette_platinum_background_2,
                c.palette_platinum_foreground_2,
            ),
            Self::Anchor => (c.palette_anchor_background_2, c.palette_anchor_foreground_2),
        }
    }
}

impl PresenceStatus {
    /// The glyph's colour.
    fn color(self, theme: &FluentTheme) -> Hsla {
        let c = &theme.colors;
        match self {
            Self::Available => c.palette_light_green_foreground_3,
            Self::Away => c.palette_marigold_background_3,
            Self::Busy | Self::DoNotDisturb | Self::Blocked => c.palette_red_background_3,
            Self::Offline | Self::Unknown => c.neutral_foreground_3,
            Self::OutOfOffice => c.palette_berry_foreground_3,
        }
    }

    /// The glyph for a badge `edge` wide: Fluent's `PresenceBadge` draws the
    /// 10px glyph at its two smallest sizes, then the 12, 16 and 20px ones,
    /// and the 20px one again at its largest.
    fn glyph(self, edge: f32) -> IconName {
        use IconName::*;
        let set = match edge {
            edge if edge <= 10. => 0,
            edge if edge <= 12. => 1,
            edge if edge <= 16. => 2,
            _ => 3,
        };
        let pick = |glyphs: [IconName; 4]| glyphs[set];
        match self {
            Self::Available => pick([
                PresenceAvailable10Filled,
                PresenceAvailable12Filled,
                PresenceAvailable16Filled,
                PresenceAvailable20Filled,
            ]),
            Self::Away => pick([
                PresenceAway10Filled,
                PresenceAway12Filled,
                PresenceAway16Filled,
                PresenceAway20Filled,
            ]),
            Self::Busy => pick([
                PresenceBusy10Filled,
                PresenceBusy12Filled,
                PresenceBusy16Filled,
                PresenceBusy20Filled,
            ]),
            Self::DoNotDisturb => pick([
                PresenceDnd10Filled,
                PresenceDnd12Filled,
                PresenceDnd16Filled,
                PresenceDnd20Filled,
            ]),
            Self::Offline => pick([
                PresenceOffline10Regular,
                PresenceOffline12Regular,
                PresenceOffline16Regular,
                PresenceOffline20Regular,
            ]),
            Self::OutOfOffice => pick([
                PresenceOof10Regular,
                PresenceOof12Regular,
                PresenceOof16Regular,
                PresenceOof20Regular,
            ]),
            Self::Unknown => pick([
                PresenceUnknown10Regular,
                PresenceUnknown12Regular,
                PresenceUnknown16Regular,
                PresenceUnknown20Regular,
            ]),
            Self::Blocked => pick([
                PresenceBlocked10Regular,
                PresenceBlocked12Regular,
                PresenceBlocked16Regular,
                PresenceBlocked20Regular,
            ]),
        }
    }
}

/// A Fluent curve token as a Base easing.
fn easing(curve: CubicBezier) -> Easing {
    Easing::CubicBezier {
        x1: curve.x1,
        y1: curve.y1,
        x2: curve.x2,
        y2: curve.y2,
    }
}

/// A shape painted as a path: a rounded square less the circle cut around
/// the badge. GPUI has no masks, so where Fluent masks the disc (and the
/// ring around it) with a radial gradient, the path leaves the cut out.
#[derive(Clone, Copy)]
struct Cut {
    /// The rounded square's corner radius.
    radius: f32,
    /// The cut's centre and radius, from the shape's corner.
    circle: (f32, f32, f32),
}

impl Cut {
    /// The disc: `border` over the whole shape, then the fill over all of it
    /// but the border's width.
    fn paint_disc(
        self,
        bounds: Bounds<Pixels>,
        border: Option<(f32, Hsla)>,
        fill: Hsla,
        window: &mut Window,
    ) {
        let edge = f32::from(bounds.size.width);
        let mut inset = 0.;
        if let Some((width, color)) = border {
            let mut path = PathBuilder::fill();
            self.add(&mut path, bounds.origin, edge, 0.);
            if let Ok(path) = path.build() {
                window.paint_path(path, color);
            }
            inset = width;
        }
        let mut path = PathBuilder::fill();
        self.add(&mut path, bounds.origin, edge, inset);
        if let Ok(path) = path.build() {
            window.paint_path(path, fill);
        }
    }

    /// The ring: the shape less the shape `width` in, by the even-odd rule,
    /// both less the cut, so the cut is left out of the ring alone.
    fn paint_ring(self, bounds: Bounds<Pixels>, width: f32, color: Hsla, window: &mut Window) {
        let edge = f32::from(bounds.size.width);
        let mut path = PathBuilder::fill();
        self.add(&mut path, bounds.origin, edge, 0.);
        self.add(&mut path, bounds.origin, edge, width);
        if let Ok(path) = path.build() {
            window.paint_path(path, color);
        }
    }

    /// Adds the outline of the square `edge` wide, inset by `inset`, less
    /// the cut, to `path`.
    ///
    /// The outline is walked clockwise in short straight steps; the part of
    /// it inside the cut is left out, and the cut's own arc, which bends into
    /// the shape, joins where the outline goes in and where it comes out.
    fn add(self, path: &mut PathBuilder, origin: Point<Pixels>, edge: f32, inset: f32) {
        let (cx, cy, cut) = self.circle;
        let size = edge - inset * 2.;
        let radius = (self.radius - inset).clamp(0., size / 2.);
        let outline = rounded_outline(inset, size, radius);
        let inside = |(x, y): (f32, f32)| (x - cx).powi(2) + (y - cy).powi(2) < cut * cut;
        let at = |(x, y): (f32, f32)| point(origin.x + px(x), origin.y + px(y));
        let first = outline.iter().position(|&p| inside(p));
        let last = outline.iter().rposition(|&p| inside(p));
        path.move_to(at(outline[0]));
        match (first, last) {
            (Some(first), Some(last)) if first > 0 && last + 1 < outline.len() => {
                let entry = crossing(outline[first - 1], outline[first], self.circle);
                let exit = crossing(outline[last + 1], outline[last], self.circle);
                for &p in &outline[1..first] {
                    path.line_to(at(p));
                }
                path.line_to(at(entry));
                // Round the cut against the outline's direction:
                // anticlockwise, the long way when the shape's corner is
                // inside the cut.
                let angle = |(x, y): (f32, f32)| (y - cy).atan2(x - cx).to_degrees();
                let swept = (angle(entry) - angle(exit)).rem_euclid(360.);
                path.arc_to(
                    point(px(cut), px(cut)),
                    px(0.),
                    swept > 180.,
                    false,
                    at(exit),
                );
                for &p in &outline[last + 1..] {
                    path.line_to(at(p));
                }
            }
            _ => {
                for &p in &outline[1..] {
                    path.line_to(at(p));
                }
            }
        }
        path.close();
    }
}

/// The point where the step from `outside` to `inside` crosses the circle.
fn crossing(outside: (f32, f32), inside: (f32, f32), (cx, cy, r): (f32, f32, f32)) -> (f32, f32) {
    let (dx, dy) = (inside.0 - outside.0, inside.1 - outside.1);
    let (fx, fy) = (outside.0 - cx, outside.1 - cy);
    let a = dx * dx + dy * dy;
    let b = 2. * (fx * dx + fy * dy);
    let c = fx * fx + fy * fy - r * r;
    let t = if a == 0. {
        0.
    } else {
        ((-b - (b * b - 4. * a * c).max(0.).sqrt()) / (2. * a)).clamp(0., 1.)
    };
    (outside.0 + dx * t, outside.1 + dy * t)
}

/// A rounded square's outline, clockwise from the top edge, as points no
/// more than a quarter of a pixel apart along its corners.
fn rounded_outline(inset: f32, size: f32, radius: f32) -> Vec<(f32, f32)> {
    let (left, top) = (inset, inset);
    let (right, bottom) = (inset + size, inset + size);
    let steps = ((radius * std::f32::consts::FRAC_PI_2) / 0.25)
        .ceil()
        .max(1.) as usize;
    let corners = [
        (right - radius, top + radius, -90.),
        (right - radius, bottom - radius, 0.),
        (left + radius, bottom - radius, 90.),
        (left + radius, top + radius, 180.),
    ];
    let mut points = Vec::with_capacity(4 * (steps + 1) + 1);
    points.push((left + radius, top));
    for (cx, cy, from) in corners {
        for step in 0..=steps {
            let angle = (from + 90. * step as f32 / steps as f32).to_radians();
            points.push((cx + radius * angle.cos(), cy + radius * angle.sin()));
        }
    }
    points
}

impl RenderOnce for Avatar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (metrics, fill, foreground, border, curve, ultra_slow, faster, slower) = {
            let theme = cx.fluent();
            let metrics = self.size.metrics(theme);
            let (fill, foreground) = self.color.pair(theme);
            // The disc's border, transparent but in high contrast. Under a
            // picture it is not drawn: the picture covers it, and in Chromium its
            // edge pixels are the picture's over the page. GPUI blends each
            // layer's coverage of an edge pixel over the layer below it, so a
            // border under the picture would show through the picture's
            // anti-aliased edge as a light fringe.
            let border = if self.image.is_some() {
                transparent_black()
            } else {
                theme.colors.transparent_stroke
            };
            let curve = match self.activity {
                AvatarActivity::Inactive => theme.curve.decelerate_mid,
                _ => theme.curve.easy_ease_max,
            };
            (
                metrics,
                fill,
                foreground,
                border,
                curve,
                theme.duration.ultra_slow,
                theme.duration.faster,
                theme.duration.slower,
            )
        };
        let initials = self.shown_initials();
        let name = self.accessible_name().cloned();

        // Fluent's transitions: the avatar shrinks and fades over
        // `durationUltraSlow` and `durationFaster`, on `curveEasyEaseMax` as
        // it becomes active and `curveDecelerateMid` as it stops being, and
        // the ring and shadow grow out over `durationUltraSlow` and fade in
        // over `durationSlower`. Under reduced motion Base jumps to the end.
        let grow = Transition::new(ultra_slow).easing(easing(curve));
        let fade = |duration: Duration| Transition::new(duration).easing(Easing::Linear);
        let inactive = self.activity == AvatarActivity::Inactive;
        let active = self.activity == AvatarActivity::Active;
        let scale = transition(
            (self.id.clone(), "scale"),
            if inactive { INACTIVE_SCALE } else { 1. },
            grow.clone(),
            window,
            cx,
        );
        let opacity = transition(
            (self.id.clone(), "opacity"),
            if inactive { INACTIVE_OPACITY } else { 1. },
            fade(faster),
            window,
            cx,
        );
        let ringed = active
            && matches!(
                self.active_appearance,
                AvatarActiveAppearance::Ring | AvatarActiveAppearance::RingShadow
            );
        let shadowed = active
            && matches!(
                self.active_appearance,
                AvatarActiveAppearance::Shadow | AvatarActiveAppearance::RingShadow
            );
        let ring_out = transition(
            (self.id.clone(), "ring"),
            if ringed { 1. } else { 0. },
            grow,
            window,
            cx,
        );
        let ring_shown = transition(
            (self.id.clone(), "ring-opacity"),
            if ringed { 1. } else { 0. },
            fade(slower),
            window,
            cx,
        );
        let shadow_shown = transition(
            (self.id.clone(), "shadow-opacity"),
            if shadowed { 1. } else { 0. },
            fade(slower),
            window,
            cx,
        );
        let theme = cx.fluent();

        // Everything is drawn at the scale, about the avatar's centre, as a
        // CSS transform draws it; the space it takes is its full size.
        let edge = metrics.edge * scale;
        let at = |length: f32| px(length * scale);
        let offset = px((metrics.edge - edge) / 2.);
        let radius = match self.shape {
            AvatarShape::Circular => edge / 2.,
            AvatarShape::Square => f32::from(metrics.square_radius) * scale,
        };
        let ring_width = f32::from(metrics.ring) * scale;
        // The radius of a box `reach` out from the avatar all round, as the
        // ring and the shadow are: still round for a round avatar, and the
        // avatar's own radius for a square one, as Fluent's `::before` and
        // `::after` keep it.
        let outer_radius = |reach: f32| match self.shape {
            AvatarShape::Circular => edge / 2. + reach,
            AvatarShape::Square => radius,
        };

        let rtl = LayoutDirection::global(cx).is_rtl();
        // The cut around the badge, from the avatar's corner: the badge's
        // circle, a gap wider all round.
        let badge_edge = metrics.badge * scale;
        let cut = self.presence.map(|_| {
            let cut_x = if rtl {
                badge_edge / 2.
            } else {
                edge - badge_edge / 2.
            };
            let cut_y = edge - badge_edge / 2.;
            (
                cut_x,
                cut_y,
                badge_edge / 2. + f32::from(metrics.cut_gap) * scale,
            )
        });

        // The ring is a ring's width away from the avatar, and the shadow is
        // the ring's box when there is a ring, else the avatar's. The cut
        // takes the ring away around the badge too.
        let ring_color = theme.colors.brand_stroke_1;
        let ring = (ring_shown > 0.).then(|| {
            let reach = ring_width * 2. * ring_out;
            let ring_radius = outer_radius(reach);
            div()
                .id(part::RING)
                .test_support()
                .absolute()
                .top(px(-reach))
                .left(px(-reach))
                .size(px(edge + reach * 2.))
                .opacity(ring_shown)
                .map(|this| match cut {
                    Some((x, y, r)) => {
                        let cut = Cut {
                            radius: ring_radius,
                            circle: (x + reach, y + reach, r),
                        };
                        this.child(
                            canvas(
                                |_, _, _| {},
                                move |bounds, (), window, _| {
                                    cut.paint_ring(bounds, ring_width, ring_color, window)
                                },
                            )
                            .size_full(),
                        )
                    }
                    None => this
                        .rounded(px(ring_radius))
                        .border(px(ring_width))
                        .border_color(ring_color),
                })
        });
        // With a ring the shadow is cast by the ring's box, and between the
        // ring and the avatar is a gap where CSS shows the page: an outer box
        // shadow is painted only outside its box. GPUI's paints under the
        // whole box, so there it is rasterised, outside the box alone
        // (`raster::paint_outer_box_shadow`), and faded with the element's
        // opacity, so the fade does not rasterise it again. Without a ring
        // the avatar covers the shadow's box, and GPUI's own does.
        let shadow = (shadow_shown > 0.).then(|| {
            let reach = if ringed {
                ring_width * 2. * ring_out
            } else {
                0.
            };
            let shadow_radius = px(outer_radius(reach));
            let base = div()
                .id(part::SHADOW)
                .test_support()
                .absolute()
                .top(px(-reach))
                .left(px(-reach))
                .size(px(edge + reach * 2.));
            if ringed {
                let shadows = metrics.shadow.clone();
                base.opacity(shadow_shown).child(
                    canvas(
                        |_, _, _| {},
                        move |bounds, (), window, cx| {
                            paint_outer_box_shadow(bounds, shadow_radius, &shadows, window, cx)
                        },
                    )
                    .size_full(),
                )
            } else {
                let shadows = metrics
                    .shadow
                    .iter()
                    .map(|shadow| BoxShadow {
                        color: shadow.color.opacity(shadow_shown),
                        ..shadow.clone()
                    })
                    .collect::<Vec<_>>();
                base.rounded(shadow_radius).shadow(shadows)
            }
        });

        // The badge.
        let badge = self.presence.map(|status| {
            let badge_x = if rtl { px(0.) } else { px(edge - badge_edge) };
            div()
                .id(part::BADGE)
                .test_support()
                .absolute()
                .left(badge_x)
                .top(px(edge - badge_edge))
                .size(px(badge_edge))
                .rounded_full()
                .bg(theme.colors.neutral_background_1)
                .child(
                    div().id(part::BADGE_ICON).test_support().size_full().child(
                        Icon::new(status.glyph(metrics.badge))
                            .with_edge(px(badge_edge))
                            .with_color(status.color(theme)),
                    ),
                )
        });
        // The disc: initials, or the person glyph, in its border.
        let border_width = f32::from(theme.stroke.thin) * scale;
        let disc_id = if initials.is_some() {
            part::INITIALS
        } else {
            part::ICON
        };
        let content = match initials {
            // The initials fill the disc's width and are centred in it as
            // text, to the fraction of a pixel a browser centres them to. A
            // box as wide as the text, centred as a box, lands on a whole
            // pixel, half a pixel or more from where Fluent's are.
            Some(initials) => div()
                .id(part::TEXT)
                .test_support()
                .w_full()
                .text_center()
                .text_size(at(f32::from(metrics.text)))
                .line_height(at(f32::from(metrics.text)))
                .font_weight(theme.font_weight.semibold)
                .font_family(theme.font_family.clone())
                .font_features(theme.font_features.clone())
                .text_color(foreground)
                .child(initials)
                .into_any_element(),
            None => Icon::new(IconName::Person)
                .with_edge(at(metrics.glyph))
                .with_color(foreground)
                .into_any_element(),
        };
        let disc = AvatarFallback::new()
            .absolute()
            .top_0()
            .left_0()
            .size(px(edge))
            .flex()
            .items_center()
            .justify_center()
            .map(|this| match cut {
                Some(circle) => {
                    let cut = Cut { radius, circle };
                    let border = (border.a > 0.).then_some((border_width, border));
                    this.child(
                        canvas(
                            |_, _, _| {},
                            move |bounds, (), window, _| {
                                cut.paint_disc(bounds, border, fill, window)
                            },
                        )
                        .absolute()
                        .top_0()
                        .left_0()
                        .size_full(),
                    )
                }
                None => this
                    .rounded(px(radius))
                    .bg(fill)
                    .border(px(border_width))
                    .border_color(border),
            })
            .child(content);
        let disc = div()
            .id(disc_id)
            .test_support()
            .absolute()
            .top_0()
            .left_0()
            .size(px(edge))
            .child(disc);

        let image = self.image.map(|source| {
            div()
                .id(part::IMAGE)
                .test_support()
                .absolute()
                .top_0()
                .left_0()
                .size(px(edge))
                .child(
                    AvatarImage::new(source)
                        .size_full()
                        .rounded(px(radius))
                        .object_fit(ObjectFit::Cover),
                )
        });

        // What the ring, the shadow, the fading and the badge show, in words:
        // Fluent reads the badge and "active" or "inactive" after the name
        // (react-avatar `useAvatar.js`, `DEFAULT_STRINGS`).
        let activity = match self.activity {
            AvatarActivity::Unset => None,
            AvatarActivity::Active => Some("active"),
            AvatarActivity::Inactive => Some("inactive"),
        };
        let description: Option<SharedString> =
            match (self.presence.map(PresenceStatus::label), activity) {
                (Some(presence), Some(activity)) => Some(format!("{presence}, {activity}").into()),
                (Some(one), None) | (None, Some(one)) => Some(one.into()),
                (None, None) => None,
            };

        let avatar = div()
            .id(self.id)
            .test_support()
            // An avatar with no name says nothing a screen reader can use,
            // so it is decoration and stays out of the tree (rule 5).
            .when_some(name, |this, name| this.role(Role::Image).aria_label(name))
            .when_some(description, |this, description| {
                this.aria_description(description)
            })
            .absolute()
            .top(offset)
            .left(offset)
            .size(px(edge))
            .opacity(opacity)
            .children(shadow)
            .children(ring)
            .child(disc)
            .children(image)
            .children(badge);

        // The space the avatar takes is its size, whatever it is drawn at.
        div()
            .relative()
            .flex_none()
            .size(px(metrics.edge))
            .child(avatar)
            .refine_style(&self.style)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initials_are_getinitials_ones() {
        let initials = |name: &str| initials_of(name, false).map(|text| text.to_string());
        assert_eq!(initials("Ada Lovelace").as_deref(), Some("AL"));
        assert_eq!(initials("ada king lovelace").as_deref(), Some("AL"));
        assert_eq!(initials("Ada").as_deref(), Some("A"));
        assert_eq!(initials("Ada Byron King Lovelace").as_deref(), Some("A"));
        assert_eq!(initials("Ada (Countess) Lovelace").as_deref(), Some("AL"));
        assert_eq!(initials("Ada Lovelace [guest").as_deref(), Some("AL"));
        assert_eq!(initials("  Ada   Lovelace! ").as_deref(), Some("AL"));
        assert_eq!(initials("  ").as_deref(), None);
        assert_eq!(initials("555 0100").as_deref(), None);
        assert_eq!(initials("555 0100 ext 12").as_deref(), None);
        assert_eq!(initials("五郎").as_deref(), None);
        assert_eq!(initials_of("Ada Lovelace", true).as_deref(), Some("A"));
    }

    #[test]
    fn the_outline_closes_on_itself() {
        let outline = rounded_outline(0., 32., 4.);
        let first = outline[0];
        let last = *outline.last().unwrap();
        assert!((first.0 - last.0).abs() < 1e-3 && (first.1 - last.1).abs() < 1e-3);
    }
}
