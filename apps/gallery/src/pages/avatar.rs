//! The Avatar page.

use std::sync::{Arc, LazyLock};

use gpui_fluent_ui::component::layout::Space;
use gpui_fluent_ui::component::{
    Avatar, AvatarActiveAppearance, AvatarActivity, AvatarColor, AvatarShape, AvatarSize,
    PresenceStatus,
};
use gpui_fluent_ui::{
    AnyElement, AnyView, App, AppContext as _, Context, Image, ImageFormat, IntoElement,
    ParentElement, Render, ScrollHandle, Styled, Window, div, prelude::FluentBuilder as _,
};

use super::{Frame, Group, Isolation, Page};
use crate::case::{Case, State, Support};
use crate::example;
use crate::specimen;

pub static PAGE: Page = Page {
    slug: "avatar",
    label: "Avatar",
    group: Group::Content,
    cases,
    open: |_, cx| cx.new(|_| AvatarPage::new(None)).into(),
    specimen: |case, _, cx| Some(isolated(find(case)?, cx)),
    isolate,
};

const SIZES: &[(AvatarSize, &str)] = &[
    (AvatarSize::Size16, "16"),
    (AvatarSize::Size20, "20"),
    (AvatarSize::Size24, "24"),
    (AvatarSize::Size28, "28"),
    (AvatarSize::Size32, "32"),
    (AvatarSize::Size36, "36"),
    (AvatarSize::Size40, "40"),
    (AvatarSize::Size48, "48"),
    (AvatarSize::Size56, "56"),
    (AvatarSize::Size64, "64"),
    (AvatarSize::Size72, "72"),
    (AvatarSize::Size96, "96"),
    (AvatarSize::Size120, "120"),
    (AvatarSize::Size128, "128"),
];

const SHAPES: &[(AvatarShape, &str)] = &[
    (AvatarShape::Circular, "circular"),
    (AvatarShape::Square, "square"),
];

const COLORS: &[(AvatarColor, &str)] = &[
    (AvatarColor::Neutral, "neutral"),
    (AvatarColor::Brand, "brand"),
    (AvatarColor::DarkRed, "dark-red"),
    (AvatarColor::Cranberry, "cranberry"),
    (AvatarColor::Red, "red"),
    (AvatarColor::Pumpkin, "pumpkin"),
    (AvatarColor::Peach, "peach"),
    (AvatarColor::Marigold, "marigold"),
    (AvatarColor::Gold, "gold"),
    (AvatarColor::Brass, "brass"),
    (AvatarColor::Brown, "brown"),
    (AvatarColor::Forest, "forest"),
    (AvatarColor::Seafoam, "seafoam"),
    (AvatarColor::DarkGreen, "dark-green"),
    (AvatarColor::LightTeal, "light-teal"),
    (AvatarColor::Teal, "teal"),
    (AvatarColor::Steel, "steel"),
    (AvatarColor::Blue, "blue"),
    (AvatarColor::RoyalBlue, "royal-blue"),
    (AvatarColor::Cornflower, "cornflower"),
    (AvatarColor::Navy, "navy"),
    (AvatarColor::Lavender, "lavender"),
    (AvatarColor::Purple, "purple"),
    (AvatarColor::Grape, "grape"),
    (AvatarColor::Lilac, "lilac"),
    (AvatarColor::Pink, "pink"),
    (AvatarColor::Magenta, "magenta"),
    (AvatarColor::Plum, "plum"),
    (AvatarColor::Beige, "beige"),
    (AvatarColor::Mink, "mink"),
    (AvatarColor::Platinum, "platinum"),
    (AvatarColor::Anchor, "anchor"),
];

const STATUSES: &[(PresenceStatus, &str)] = &[
    (PresenceStatus::Available, "available"),
    (PresenceStatus::Away, "away"),
    (PresenceStatus::Busy, "busy"),
    (PresenceStatus::DoNotDisturb, "do-not-disturb"),
    (PresenceStatus::Offline, "offline"),
    (PresenceStatus::OutOfOffice, "out-of-office"),
    (PresenceStatus::Unknown, "unknown"),
    (PresenceStatus::Blocked, "blocked"),
];

/// The reference's person.
const NAME: &str = "Ada Lovelace";

/// The reference's picture: two flat colours, so it needs no network and no
/// file.
const PICTURE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="128" height="128"><rect width="128" height="128" fill="#2a6f97"/><circle cx="64" cy="52" r="24" fill="#f4d58d"/><rect x="24" y="84" width="80" height="60" rx="30" fill="#f4d58d"/></svg>"##;

static IMAGE: LazyLock<Arc<Image>> = LazyLock::new(|| {
    Arc::new(Image::from_bytes(
        ImageFormat::Svg,
        PICTURE.as_bytes().to_vec(),
    ))
});

/// What an avatar shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Content {
    Initials,
    Icon,
    Image,
}

/// One avatar specimen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Spec {
    content: Content,
    size: AvatarSize,
    shape: AvatarShape,
    color: AvatarColor,
    activity: AvatarActivity,
    appearance: AvatarActiveAppearance,
    presence: Option<PresenceStatus>,
}

impl Spec {
    const fn new(content: Content, size: AvatarSize) -> Self {
        Self {
            content,
            size,
            shape: AvatarShape::Circular,
            color: AvatarColor::Neutral,
            activity: AvatarActivity::Unset,
            appearance: AvatarActiveAppearance::Ring,
            presence: None,
        }
    }
}

/// Every case, with its specimen, in the order of
/// `reference/cases/avatar.md`.
fn specs() -> Vec<(Case, Spec)> {
    let case = |segments: &[&str]| {
        let mut all = vec![PAGE.slug];
        all.extend_from_slice(segments);
        // An avatar has no states: every case is at rest.
        Case::new(&all, State::Rest, Support::Supported)
    };
    let mut specs = Vec::new();
    for (content, content_name) in [
        (Content::Initials, "initials"),
        (Content::Icon, "icon"),
        (Content::Image, "image"),
    ] {
        for &(shape, shape_name) in SHAPES {
            for &(size, size_name) in SIZES {
                specs.push((
                    case(&[content_name, shape_name, size_name]),
                    Spec {
                        shape,
                        ..Spec::new(content, size)
                    },
                ));
            }
        }
    }
    for (content, content_name) in [(Content::Initials, "initials"), (Content::Icon, "icon")] {
        for &(color, color_name) in COLORS {
            specs.push((
                case(&["color", color_name, content_name]),
                Spec {
                    color,
                    ..Spec::new(content, AvatarSize::Size32)
                },
            ));
        }
    }
    for (appearance, name) in [
        (AvatarActiveAppearance::Ring, "active-ring"),
        (AvatarActiveAppearance::Shadow, "active-shadow"),
        (AvatarActiveAppearance::RingShadow, "active-ring-shadow"),
    ] {
        for &(size, size_name) in SIZES {
            specs.push((
                case(&["activity", name, size_name]),
                Spec {
                    activity: AvatarActivity::Active,
                    appearance,
                    ..Spec::new(Content::Initials, size)
                },
            ));
        }
    }
    for &(size, size_name) in SIZES {
        specs.push((
            case(&["activity", "inactive", size_name]),
            Spec {
                activity: AvatarActivity::Inactive,
                ..Spec::new(Content::Initials, size)
            },
        ));
    }
    for (size, size_name) in [(AvatarSize::Size32, "32"), (AvatarSize::Size64, "64")] {
        specs.push((
            case(&["activity", "active-ring-shadow-square", size_name]),
            Spec {
                shape: AvatarShape::Square,
                activity: AvatarActivity::Active,
                appearance: AvatarActiveAppearance::RingShadow,
                ..Spec::new(Content::Initials, size)
            },
        ));
    }
    for &(size, size_name) in SIZES {
        specs.push((
            case(&["badge", "available", size_name]),
            Spec {
                presence: Some(PresenceStatus::Available),
                ..Spec::new(Content::Initials, size)
            },
        ));
    }
    for (size, size_name) in [(AvatarSize::Size32, "32"), (AvatarSize::Size96, "96")] {
        for &(status, status_name) in &STATUSES[1..] {
            specs.push((
                case(&["badge", status_name, size_name]),
                Spec {
                    presence: Some(status),
                    ..Spec::new(Content::Initials, size)
                },
            ));
        }
    }
    for (size, size_name) in [(AvatarSize::Size32, "32"), (AvatarSize::Size64, "64")] {
        specs.push((
            case(&["badge", "available-active-ring", size_name]),
            Spec {
                presence: Some(PresenceStatus::Available),
                activity: AvatarActivity::Active,
                ..Spec::new(Content::Initials, size)
            },
        ));
    }
    for (size, size_name) in [(AvatarSize::Size32, "32"), (AvatarSize::Size64, "64")] {
        specs.push((
            case(&["badge", "available-square", size_name]),
            Spec {
                presence: Some(PresenceStatus::Available),
                shape: AvatarShape::Square,
                ..Spec::new(Content::Initials, size)
            },
        ));
    }
    specs
}

fn cases() -> Vec<Case> {
    specs().into_iter().map(|(case, _)| case).collect()
}

/// The specimen a case names.
fn find(case: &Case) -> Option<(Case, Spec)> {
    specs().into_iter().find(|(found, _)| found == case)
}

/// One specimen alone.
fn isolated((case, spec): (Case, Spec), cx: &mut App) -> AnyView {
    cx.new(|_| AvatarPage::new(Some((case, spec)))).into()
}

fn isolate(case: &Case, _: &mut Window, cx: &mut App) -> Option<Isolation> {
    let found = find(case).filter(|_| case.is_supported())?;
    Some(Isolation {
        view: isolated(found, cx),
        frame: Frame::Fit,
        keyboard_focus: false,
    })
}

/// Every avatar specimen, or one of them.
struct AvatarPage {
    isolated: Option<(Case, Spec)>,
    /// Where the full page is scrolled to.
    scroll: ScrollHandle,
}

impl AvatarPage {
    fn new(isolated: Option<(Case, Spec)>) -> Self {
        Self {
            isolated,
            scroll: ScrollHandle::new(),
        }
    }
}

/// The specimen of one case.
fn specimen(case: &Case, spec: Spec) -> AnyElement {
    Avatar::new(case.element_id())
        .with_avatar_size(spec.size)
        .with_shape(spec.shape)
        .with_color(spec.color)
        .with_activity(spec.activity)
        .with_active_appearance(spec.appearance)
        .when(spec.content != Content::Icon, |this| this.name(NAME))
        .when(spec.content == Content::Image, |this| {
            this.image(IMAGE.clone())
        })
        .when_some(spec.presence, |this, status| this.presence(status))
        .into_any_element()
}

/// The groups of the page, by the first segments of their cases' names.
const GROUPS: &[(&str, &str)] = &[
    ("Initials, circular", "avatar/initials/circular/"),
    ("Initials, square", "avatar/initials/square/"),
    ("Icon, circular", "avatar/icon/circular/"),
    ("Icon, square", "avatar/icon/square/"),
    ("Image, circular", "avatar/image/circular/"),
    ("Image, square", "avatar/image/square/"),
    ("Colours, initials", "avatar/color/"),
    ("Active, ring", "avatar/activity/active-ring/"),
    ("Active, shadow", "avatar/activity/active-shadow/"),
    (
        "Active, ring and shadow",
        "avatar/activity/active-ring-shadow/",
    ),
    ("Inactive", "avatar/activity/inactive/"),
    (
        "Active, ring and shadow, square",
        "avatar/activity/active-ring-shadow-square/",
    ),
    ("Presence", "avatar/badge/"),
];

impl Render for AvatarPage {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        if let Some((case, spec)) = &self.isolated {
            return specimen(case, *spec);
        }

        let all = specs();
        let mut groups = Vec::new();
        for (title, prefix) in GROUPS {
            let cells: Vec<AnyElement> = all
                .iter()
                .filter(|(case, _)| case.name().starts_with(prefix))
                .filter(|(case, _)| {
                    // `active-ring-shadow-square` is its own group, not part
                    // of `active-ring-shadow`.
                    !(prefix.ends_with("active-ring-shadow/") && case.name().contains("-square/"))
                })
                .map(|(case, spec)| {
                    // Room round each for the ring and the shadow.
                    div()
                        .p(Space::M)
                        .child(specimen(case, *spec))
                        .into_any_element()
                })
                .collect();
            groups.push(specimen::figure(
                *title,
                div().flex().flex_wrap().items_center().children(cells),
            ));
        }

        let header = specimen::page_header(
            PAGE.label,
            "Represent a person with a photo, initials or a fallback icon.",
        )
        .examples([
            example!(lead, avatar::lead()),
            example!("Size", avatar::sizes()),
            example!("Colour and shape", avatar::colours()),
            example!("Presence", avatar::presence()),
            example!("Activity", avatar::activity()),
        ]);
        specimen::component_page(&self.scroll, header, groups).into_any_element()
    }
}
