//! The PresenceBadge page.

use gpui_fluent_ui::component::{BadgeSize, PresenceBadge, PresenceStatus};
use gpui_fluent_ui::{
    AnyElement, AnyView, App, AppContext as _, Context, IntoElement, Render, ScrollHandle, Window,
};

use super::{Frame, Group, Isolation, Page};
use crate::case::{Case, State, Support};
use crate::example;
use crate::specimen::{self, Lane, Row};

pub static PAGE: Page = Page {
    slug: "presencebadge",
    label: "Presence badge",
    group: Group::Content,
    cases,
    open: |_, cx| cx.new(|_| PresenceBadgePage::new(None)).into(),
    specimen: |case, _, cx| Some(isolated(find(case)?, cx)),
    isolate,
};

/// Fluent's two stories of the statuses: the badge as it is, and the same
/// badge with the person out of office. Each with its name segment and
/// heading.
const STORIES: &[(bool, &str, &str)] = &[
    (false, "status", "Status"),
    (true, "out-of-office", "Out of office"),
];

/// The statuses, with the name segment and row heading of each, in the
/// order of Fluent's stories, which is the reference's.
const STATUSES: &[(PresenceStatus, &str, &str)] = &[
    (PresenceStatus::Available, "available", "Available"),
    (PresenceStatus::Away, "away", "Away"),
    (PresenceStatus::Busy, "busy", "Busy"),
    (
        PresenceStatus::DoNotDisturb,
        "do-not-disturb",
        "Do not disturb",
    ),
    (PresenceStatus::Offline, "offline", "Offline"),
    (
        PresenceStatus::OutOfOffice,
        "out-of-office",
        "Out of office",
    ),
    (PresenceStatus::Blocked, "blocked", "Blocked"),
    (PresenceStatus::Unknown, "unknown", "Unknown"),
];

/// The sizes, with the name segment and column heading of each.
const SIZES: &[(BadgeSize, &str, &str)] = &[
    (BadgeSize::Tiny, "tiny", "Tiny"),
    (BadgeSize::ExtraSmall, "extra-small", "Extra small"),
    (BadgeSize::Small, "small", "Small"),
    (BadgeSize::Medium, "medium", "Medium"),
    (BadgeSize::Large, "large", "Large"),
    (BadgeSize::ExtraLarge, "extra-large", "Extra large"),
];

/// One presence badge specimen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Spec {
    out_of_office: bool,
    story: &'static str,
    status: PresenceStatus,
    status_segment: &'static str,
    size: BadgeSize,
    size_segment: &'static str,
}

impl Spec {
    /// The case's name is its reference name, segment for segment. A
    /// presence badge has no states, so every case is at rest and a window
    /// can show it.
    fn case(self) -> Case {
        Case::new(
            &[
                PAGE.slug,
                self.story,
                self.status_segment,
                self.size_segment,
            ],
            State::Rest,
            Support::Supported,
        )
    }
}

/// Every specimen, in the order of `reference/cases/presencebadge.md`.
fn specs() -> impl Iterator<Item = Spec> {
    STORIES.iter().flat_map(|(out_of_office, story, _)| {
        STATUSES
            .iter()
            .flat_map(move |(status, status_segment, _)| {
                SIZES.iter().map(move |(size, size_segment, _)| Spec {
                    out_of_office: *out_of_office,
                    story,
                    status: *status,
                    status_segment,
                    size: *size,
                    size_segment,
                })
            })
    })
}

fn cases() -> Vec<Case> {
    specs().map(Spec::case).collect()
}

/// The specimen a case names.
fn find(case: &Case) -> Option<Spec> {
    specs().find(|spec| spec.case() == *case)
}

/// One specimen alone.
fn isolated(spec: Spec, cx: &mut App) -> AnyView {
    cx.new(|_| PresenceBadgePage::new(Some(spec))).into()
}

fn isolate(case: &Case, _: &mut Window, cx: &mut App) -> Option<Isolation> {
    let spec = find(case).filter(|_| case.is_supported())?;
    Some(Isolation {
        view: isolated(spec, cx),
        frame: Frame::Fit,
        keyboard_focus: false,
    })
}

/// Every presence badge specimen, or one of them.
struct PresenceBadgePage {
    isolated: Option<Spec>,
    /// Where the full page is scrolled to.
    scroll: ScrollHandle,
}

impl PresenceBadgePage {
    fn new(isolated: Option<Spec>) -> Self {
        Self {
            isolated,
            scroll: ScrollHandle::new(),
        }
    }
}

/// The specimen of one case: what the reference page renders under that
/// name.
fn specimen(spec: Spec) -> PresenceBadge {
    PresenceBadge::new(spec.case().element_id(), spec.status)
        .out_of_office(spec.out_of_office)
        .with_badge_size(spec.size)
}

impl Render for PresenceBadgePage {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        if let Some(spec) = self.isolated {
            return specimen(spec).into_any_element();
        }

        let size_columns: Vec<&'static str> = SIZES.iter().map(|(_, _, label)| *label).collect();
        let groups = STORIES.iter().map(|(out_of_office, story, title)| {
            let rows = STATUSES
                .iter()
                .map(|(status, status_segment, label)| {
                    let cells: Vec<AnyElement> = SIZES
                        .iter()
                        .map(|(size, size_segment, _)| {
                            specimen(Spec {
                                out_of_office: *out_of_office,
                                story,
                                status: *status,
                                status_segment,
                                size: *size,
                                size_segment,
                            })
                            .into_any_element()
                        })
                        .collect();
                    Row::new(label, cells)
                })
                .collect();
            specimen::states(
                *title,
                // 6rem: the lane Badge's sizes have, so the two pages line up.
                specimen::matrix(&size_columns, rows, Lane::Rems(6.)),
            )
        });

        let header = specimen::page_header(
            PAGE.label,
            "Show a person’s availability with a distinct icon for each status.",
        )
        .examples([
            example!(lead, presencebadge::lead()),
            example!("Out of office", presencebadge::out_of_office()),
            example!("Size", presencebadge::sizes()),
        ]);
        specimen::component_page(&self.scroll, header, groups).into_any_element()
    }
}
