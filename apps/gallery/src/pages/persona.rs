//! The Persona page.

use gpui_fluent_ui::component::layout::Space;
use gpui_fluent_ui::component::{
    Persona, PersonaSize, PersonaTextAlignment, PersonaTextPosition, PresenceStatus,
};
use gpui_fluent_ui::{
    AnyElement, AnyView, App, AppContext as _, Context, IntoElement, ParentElement, Render,
    ScrollHandle, Styled, Window, div, prelude::FluentBuilder as _, px,
};

use super::{Frame, Group, Isolation, Page};
use crate::case::{Case, State, Support};
use crate::example;
use crate::specimen;

pub static PAGE: Page = Page {
    slug: "persona",
    label: "Persona",
    group: Group::Content,
    cases,
    open: |_, cx| cx.new(|_| PersonaPage::new(None)).into(),
    specimen: |case, _, cx| Some(isolated(find(case)?, cx)),
    isolate,
};

/// The sizes, with the name segment and heading of each.
const SIZES: &[(PersonaSize, &str, &str)] = &[
    (PersonaSize::ExtraSmall, "extra-small", "Extra small"),
    (PersonaSize::Small, "small", "Small"),
    (PersonaSize::Medium, "medium", "Medium"),
    (PersonaSize::Large, "large", "Large"),
    (PersonaSize::ExtraLarge, "extra-large", "Extra large"),
    (PersonaSize::Huge, "huge", "Huge"),
];

const POSITIONS: &[(PersonaTextPosition, &str)] = &[
    (PersonaTextPosition::After, "after"),
    (PersonaTextPosition::Before, "before"),
    (PersonaTextPosition::Below, "below"),
];

const ALIGNMENTS: &[(PersonaTextAlignment, &str)] = &[
    (PersonaTextAlignment::Start, "start"),
    (PersonaTextAlignment::Center, "center"),
];

/// How many lines a specimen has, by its name's last segment.
const LINES: &[(usize, &str)] = &[
    (1, "one-line"),
    (2, "two-lines"),
    (3, "three-lines"),
    (4, "four-lines"),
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

/// The reference's person and what it says of them.
const NAME: &str = "Alex Morgan";
const SECONDARY: &str = "Product design";
const TERTIARY: &str = "Design systems";
const QUATERNARY: &str = "London";

/// The reference's person with a long name, the long line under it, and the
/// width of the box both wrap in.
const WRAPPED_NAME: &str = "Alexandria Montgomery-Whitfield";
const WRAPPED_SECONDARY: &str = "Principal product designer for design systems";
const WRAP_WIDTH: f32 = 200.;

/// The sizes a wrapped persona is published at.
const WRAPPED_SIZES: &[(PersonaSize, &str)] = &[
    (PersonaSize::Medium, "medium"),
    (PersonaSize::Large, "large"),
];

/// One persona specimen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Spec {
    size: PersonaSize,
    position: PersonaTextPosition,
    alignment: PersonaTextAlignment,
    lines: usize,
    presence: Option<PresenceStatus>,
    presence_only: bool,
    /// Whether it is the long-named person in a box too narrow for them.
    wrapped: bool,
}

/// Every case, with its specimen, in the order of
/// `reference/cases/persona.md`.
fn specs() -> Vec<(Case, Spec)> {
    let case = |segments: &[&str]| {
        let mut all = vec![PAGE.slug];
        all.extend_from_slice(segments);
        // A persona has no states: every case is at rest.
        Case::new(&all, State::Rest, Support::Supported)
    };
    let mut specs = Vec::new();
    for &(size, size_name, _) in SIZES {
        for &(position, position_name) in POSITIONS {
            for &(alignment, alignment_name) in ALIGNMENTS {
                for &(lines, lines_name) in LINES {
                    specs.push((
                        case(&[size_name, position_name, alignment_name, lines_name]),
                        Spec {
                            size,
                            position,
                            alignment,
                            lines,
                            presence: None,
                            presence_only: false,
                            wrapped: false,
                        },
                    ));
                }
            }
        }
        for (presence_only, media) in [(false, "with-avatar"), (true, "presence-only")] {
            for &(status, status_name) in STATUSES {
                specs.push((
                    case(&[size_name, media, status_name]),
                    Spec {
                        size,
                        position: PersonaTextPosition::After,
                        alignment: PersonaTextAlignment::Start,
                        lines: 2,
                        presence: Some(status),
                        presence_only,
                        wrapped: false,
                    },
                ));
            }
        }
    }
    for &(size, size_name) in WRAPPED_SIZES {
        for &(position, position_name) in POSITIONS {
            for &(alignment, alignment_name) in ALIGNMENTS {
                specs.push((
                    case(&["wrapped", size_name, position_name, alignment_name]),
                    Spec {
                        size,
                        position,
                        alignment,
                        lines: 2,
                        presence: None,
                        presence_only: false,
                        wrapped: true,
                    },
                ));
            }
        }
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
    cx.new(|_| PersonaPage::new(Some((case, spec)))).into()
}

fn isolate(case: &Case, _: &mut Window, cx: &mut App) -> Option<Isolation> {
    let found = find(case).filter(|_| case.is_supported())?;
    Some(Isolation {
        view: isolated(found, cx),
        frame: Frame::Fit,
        keyboard_focus: false,
    })
}

/// Every persona specimen, or one of them.
struct PersonaPage {
    isolated: Option<(Case, Spec)>,
    /// Where the full page is scrolled to.
    scroll: ScrollHandle,
}

impl PersonaPage {
    fn new(isolated: Option<(Case, Spec)>) -> Self {
        Self {
            isolated,
            scroll: ScrollHandle::new(),
        }
    }
}

/// The specimen of one case.
fn specimen(case: &Case, spec: Spec) -> AnyElement {
    let (name, secondary) = match spec.wrapped {
        true => (WRAPPED_NAME, WRAPPED_SECONDARY),
        false => (NAME, SECONDARY),
    };
    Persona::new(case.element_id())
        .name(name)
        .with_persona_size(spec.size)
        .with_text_position(spec.position)
        .with_text_alignment(spec.alignment)
        .presence_only(spec.presence_only)
        // The reference's box: the persona is no wider, and its lines wrap.
        .when(spec.wrapped, |this| this.max_w(px(WRAP_WIDTH)))
        .when(spec.lines >= 2, |this| this.secondary_text(secondary))
        .when(spec.lines >= 3, |this| this.tertiary_text(TERTIARY))
        .when(spec.lines >= 4, |this| this.quaternary_text(QUATERNARY))
        .when_some(spec.presence, |this, status| this.presence(status))
        .into_any_element()
}

impl Render for PersonaPage {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        if let Some((case, spec)) = &self.isolated {
            return specimen(case, *spec);
        }

        let all = specs();
        let mut groups = Vec::new();
        for &(_, size_name, size_title) in SIZES {
            let kinds = POSITIONS
                .iter()
                .map(|(_, position)| (*position, "<alignment>/<lines>"))
                .chain([("with-avatar", "<status>"), ("presence-only", "<status>")]);
            for (kind, _) in kinds {
                let prefix = format!("{}/{size_name}/{kind}/", PAGE.slug);
                let cells: Vec<AnyElement> = all
                    .iter()
                    .filter(|(case, _)| case.name().starts_with(&prefix))
                    .map(|(case, spec)| {
                        div()
                            .p(Space::M)
                            .child(specimen(case, *spec))
                            .into_any_element()
                    })
                    .collect();
                groups.push(specimen::figure(
                    format!("{size_title}, {}", kind.replace('-', " ")),
                    div().flex().flex_wrap().items_start().children(cells),
                ));
            }
        }
        let prefix = format!("{}/wrapped/", PAGE.slug);
        let cells: Vec<AnyElement> = all
            .iter()
            .filter(|(case, _)| case.name().starts_with(&prefix))
            .map(|(case, spec)| {
                div()
                    .p(Space::M)
                    .child(specimen(case, *spec))
                    .into_any_element()
            })
            .collect();
        groups.push(specimen::figure(
            format!("Wrapped in {WRAP_WIDTH}px"),
            div().flex().flex_wrap().items_start().children(cells),
        ));

        let header = specimen::page_header(
            PAGE.label,
            "Pair a name and avatar with details that help identify someone, such as their role \
             or team.",
        )
        .examples([
            example!(lead, persona::lead()),
            example!("Lines", persona::lines()),
            example!("Text position", persona::positions()),
            example!("Without a photograph", persona::without_a_photograph()),
        ]);
        specimen::component_page(&self.scroll, header, groups).into_any_element()
    }
}
