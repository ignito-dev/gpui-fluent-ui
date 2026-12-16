//! PresenceBadge: a person's availability as one small glyph.

use fluent_assets::IconName;
use fluent_theme::{ActiveFluentTheme as _, FluentTheme};
use gpui_kit::base::{StyledExt as _, TestSupportExt as _};
use gpui_kit::{
    App, ElementId, Hsla, InteractiveElement as _, IntoElement, ParentElement as _, Pixels,
    RenderOnce, Role, SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled,
    Window, div, px,
};

use crate::{BadgeSize, FluentSize, Icon, PresenceStatus, Sizable};

/// The element ids of a presence badge's parts, below the badge's own id.
///
/// With `test-support` each part is observed under its id, so a UI test or
/// the reference suite can find the box the part was laid out at.
pub mod part {
    /// The glyph's box, which is the badge's own.
    /// `reference/cases/presencebadge.md` measures it as `icon`.
    pub const ICON: &str = "icon";
    /// The disc in the page's colour under the glyph. The reference measures
    /// no such part: it is the root's own fill there, clipped to its content
    /// box.
    pub const FILL: &str = "fill";
}

// A presence badge's edge per size, which is its glyph's. Fluent writes
// `tiny`, `large` and `extra-large` as literals in `usePresenceBadgeStyles`
// and lets the glyph's own size decide the others; no token holds them.
// Measured: `reference/measurements/presencebadge.md`, note 1.
const EDGE_TINY: Pixels = px(6.);
const EDGE_EXTRA_SMALL: Pixels = px(10.);
const EDGE_SMALL: Pixels = px(12.);
const EDGE_MEDIUM: Pixels = px(16.);
const EDGE_LARGE: Pixels = px(20.);
const EDGE_EXTRA_LARGE: Pixels = px(28.);

// How far inside the badge's edge its fill stops: Fluent's `padding: 1px`
// with `background-clip: content-box`, which keeps the fill from showing
// round the glyph's anti-aliased edge. Every presence glyph has an outline
// at least that wide. Measured: `style.paddingLeft`, note 5.
const FILL_INSET: Pixels = px(1.);

/// A Fluent 2 presence badge: whether a person is available, away, busy and
/// so on, as a coloured glyph on a disc in the page's colour.
///
/// It is not interactive and has no behaviour, so nothing here comes from
/// `gpui_kit::base`, which has no badge.
///
/// To assistive technology it is an image named by its status in Fluent's
/// words, "away" or "busy out of office", unless
/// [`accessibility_label`](Self::accessibility_label) names it otherwise.
///
/// ```ignore
/// PresenceBadge::new("presence", PresenceStatus::Away).out_of_office(true)
/// ```
#[derive(IntoElement)]
#[must_use]
pub struct PresenceBadge {
    id: ElementId,
    status: PresenceStatus,
    out_of_office: bool,
    size: BadgeSize,
    accessibility_label: Option<SharedString>,
    style: StyleRefinement,
}

impl PresenceBadge {
    /// A badge for `status`, at the medium size.
    pub fn new(id: impl Into<ElementId>, status: PresenceStatus) -> Self {
        Self {
            id: id.into(),
            status,
            out_of_office: false,
            size: BadgeSize::default(),
            accessibility_label: None,
            style: StyleRefinement::default(),
        }
    }

    /// Marks the person as out of office while in this status: the glyph
    /// becomes its hollow form, and an away or offline person the
    /// out-of-office arrow.
    pub fn out_of_office(mut self, out_of_office: bool) -> Self {
        self.out_of_office = out_of_office;
        self
    }

    /// Sets the size on Fluent's six-step scale, which a presence badge
    /// shares with [`Badge`](crate::Badge) by name and not by length: 6, 10,
    /// 12, 16, 20 and 28px. [`Sizable`] sets it by the three common tiers
    /// instead.
    pub fn with_badge_size(mut self, size: BadgeSize) -> Self {
        self.size = size;
        self
    }

    /// Names the badge for assistive technology in place of its status's
    /// own words: for another language, or to say whose presence it is.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// The status the badge shows.
    pub fn status(&self) -> PresenceStatus {
        self.status
    }

    /// Whether the person is marked as out of office.
    pub fn is_out_of_office(&self) -> bool {
        self.out_of_office
    }

    /// The badge's edge: it is a square as large as its glyph.
    pub fn edge(&self) -> Pixels {
        edge(self.size)
    }

    /// The glyph the badge draws: the status's, in its hollow form for a
    /// person out of office, in the drawing Fluent publishes for the size.
    pub fn glyph(&self) -> IconName {
        glyph(self.status, self.out_of_office, self.size)
    }

    /// What the badge is called when no
    /// [`accessibility_label`](Self::accessibility_label) is set: the status
    /// in Fluent's words, then "out of office" for a person who is that as
    /// well (`usePresenceBadge.js`, `DEFAULT_STRINGS`).
    pub fn status_label(&self) -> SharedString {
        let status = self.status.label();
        if self.out_of_office && self.status != PresenceStatus::OutOfOffice {
            format!("{status} {}", PresenceStatus::OutOfOffice.label()).into()
        } else {
            status.into()
        }
    }
}

/// `Small`, `Medium` and `Large` are the badge sizes of the same names.
impl Sizable for PresenceBadge {
    fn with_size(self, size: FluentSize) -> Self {
        self.with_badge_size(match size {
            FluentSize::Small => BadgeSize::Small,
            FluentSize::Large => BadgeSize::Large,
            _ => BadgeSize::Medium,
        })
    }
}

impl Styled for PresenceBadge {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// The badge's edge at `size`.
fn edge(size: BadgeSize) -> Pixels {
    match size {
        BadgeSize::Tiny => EDGE_TINY,
        BadgeSize::ExtraSmall => EDGE_EXTRA_SMALL,
        BadgeSize::Small => EDGE_SMALL,
        BadgeSize::Medium => EDGE_MEDIUM,
        BadgeSize::Large => EDGE_LARGE,
        BadgeSize::ExtraLarge => EDGE_EXTRA_LARGE,
    }
}

/// The glyph's colour: `usePresenceBadgeStyles`, each class identified by
/// the one token that holds the measured value in all three themes. Out of
/// office, an away or offline person takes the out-of-office colour with its
/// arrow; every other status keeps its own.
fn color(status: PresenceStatus, out_of_office: bool, theme: &FluentTheme) -> Hsla {
    use PresenceStatus::*;
    let c = &theme.colors;
    match status {
        Available => c.palette_light_green_foreground_3,
        Busy | DoNotDisturb | Blocked => c.palette_red_background_3,
        Unknown => c.neutral_foreground_3,
        OutOfOffice => c.palette_berry_foreground_3,
        Away if out_of_office => c.palette_berry_foreground_3,
        Away => c.palette_marigold_background_3,
        Offline if out_of_office => c.palette_berry_foreground_3,
        Offline => c.neutral_foreground_3,
    }
}

/// The four drawings Fluent publishes of one presence glyph, at 10, 12, 16
/// and 20px.
type Drawings = [IconName; 4];

/// The glyph: `iconMap` of `usePresenceBadge.js` for the drawing's family,
/// and `presenceIcons.js` for which of its four sizes a badge size draws.
/// `Tiny` draws the 10px glyph at 6px and `ExtraLarge` the 20px one at 28px,
/// since Fluent publishes neither size.
fn glyph(status: PresenceStatus, out_of_office: bool, size: BadgeSize) -> IconName {
    use IconName::*;
    use PresenceStatus::*;
    const AVAILABLE: Drawings = [
        PresenceAvailable10Filled,
        PresenceAvailable12Filled,
        PresenceAvailable16Filled,
        PresenceAvailable20Filled,
    ];
    const AVAILABLE_HOLLOW: Drawings = [
        PresenceAvailable10Regular,
        PresenceAvailable12Regular,
        PresenceAvailable16Regular,
        PresenceAvailable20Regular,
    ];
    const AWAY: Drawings = [
        PresenceAway10Filled,
        PresenceAway12Filled,
        PresenceAway16Filled,
        PresenceAway20Filled,
    ];
    const BUSY: Drawings = [
        PresenceBusy10Filled,
        PresenceBusy12Filled,
        PresenceBusy16Filled,
        PresenceBusy20Filled,
    ];
    const DO_NOT_DISTURB: Drawings = [
        PresenceDnd10Filled,
        PresenceDnd12Filled,
        PresenceDnd16Filled,
        PresenceDnd20Filled,
    ];
    const DO_NOT_DISTURB_HOLLOW: Drawings = [
        PresenceDnd10Regular,
        PresenceDnd12Regular,
        PresenceDnd16Regular,
        PresenceDnd20Regular,
    ];
    const OFFLINE: Drawings = [
        PresenceOffline10Regular,
        PresenceOffline12Regular,
        PresenceOffline16Regular,
        PresenceOffline20Regular,
    ];
    const OUT_OF_OFFICE: Drawings = [
        PresenceOof10Regular,
        PresenceOof12Regular,
        PresenceOof16Regular,
        PresenceOof20Regular,
    ];
    const UNKNOWN: Drawings = [
        PresenceUnknown10Regular,
        PresenceUnknown12Regular,
        PresenceUnknown16Regular,
        PresenceUnknown20Regular,
    ];
    const BLOCKED: Drawings = [
        PresenceBlocked10Regular,
        PresenceBlocked12Regular,
        PresenceBlocked16Regular,
        PresenceBlocked20Regular,
    ];
    let drawings = match (status, out_of_office) {
        (Available, false) => AVAILABLE,
        (Available, true) => AVAILABLE_HOLLOW,
        (Away, false) => AWAY,
        (Busy, false) => BUSY,
        // A busy person out of office is the ring an unknown one has, in
        // busy's colour.
        (Busy, true) | (Unknown, _) => UNKNOWN,
        (DoNotDisturb, false) => DO_NOT_DISTURB,
        (DoNotDisturb, true) => DO_NOT_DISTURB_HOLLOW,
        (Offline, false) => OFFLINE,
        (Away | Offline, true) | (OutOfOffice, _) => OUT_OF_OFFICE,
        (Blocked, _) => BLOCKED,
    };
    drawings[match size {
        BadgeSize::Tiny | BadgeSize::ExtraSmall => 0,
        BadgeSize::Small => 1,
        BadgeSize::Medium => 2,
        BadgeSize::Large | BadgeSize::ExtraLarge => 3,
    }]
}

impl RenderOnce for PresenceBadge {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.fluent();
        let edge = edge(self.size);
        let glyph = self.glyph();
        let label = self
            .accessibility_label
            .clone()
            .unwrap_or_else(|| self.status_label());
        // `tiny` unsets the clip: at 6px its fill covers the whole badge.
        let fill_inset = match self.size {
            BadgeSize::Tiny => px(0.),
            _ => FILL_INSET,
        };

        div()
            .id(self.id)
            .test_support()
            .role(Role::Image)
            .aria_label(label)
            .relative()
            .flex_none()
            .size(edge)
            // The disc that keeps whatever is behind the badge out of a
            // hollow glyph.
            .child(
                div()
                    .id(part::FILL)
                    .test_support()
                    .absolute()
                    .inset(fill_inset)
                    .rounded(theme.radius.circular)
                    .bg(theme.colors.neutral_background_1),
            )
            .child(
                div()
                    .id(part::ICON)
                    .test_support()
                    .absolute()
                    .inset_0()
                    .child(Icon::new(glyph).with_edge(edge).with_color(color(
                        self.status,
                        self.out_of_office,
                        theme,
                    ))),
            )
            // Last, so the caller's styles win.
            .refine_style(&self.style)
    }
}
