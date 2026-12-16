//! The Link page.

use gpui_fluent_ui::component::{Link, LinkAppearance};
use gpui_fluent_ui::{
    AnyElement, AnyView, App, AppContext as _, Context, IntoElement, Render, ScrollHandle, Window,
};

use super::{Frame, Group, Isolation, Page};
use crate::case::{Case, State};
use crate::example;
use crate::specimen::{self, Lane, Row};

pub static PAGE: Page = Page {
    slug: "link",
    label: "Link",
    group: Group::Actions,
    cases,
    open: |_, cx| cx.new(|_| LinkPage::new(None)).into(),
    specimen: |case, _, cx| Some(isolated(find(case)?, cx)),
    isolate,
};

/// The text every case is set in.
const TEXT: &str = "Link text";

/// The target of the reference's anchors.
const HREF: &str = "#reference";

const APPEARANCES: &[(LinkAppearance, &str, &str)] = &[
    (LinkAppearance::Default, "default", "Default"),
    (LinkAppearance::Subtle, "subtle", "Subtle"),
];

/// What the link is: an anchor on its own, an anchor in a sentence, or an
/// action with no target, which the reference renders as a `<button>`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Standalone,
    Inline,
    Button,
}

const KINDS: &[(Kind, &str)] = &[
    (Kind::Standalone, "standalone"),
    (Kind::Inline, "inline"),
    (Kind::Button, "button"),
];

/// One link specimen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Spec {
    appearance: LinkAppearance,
    appearance_segment: &'static str,
    kind: Kind,
    kind_segment: &'static str,
    state: State,
}

impl Spec {
    fn case(self) -> Case {
        Case::new(
            &[
                PAGE.slug,
                self.appearance_segment,
                self.kind_segment,
                self.state.segment(),
            ],
            self.state,
            self.state.support(),
        )
    }
}

/// Every specimen, in the order of `reference/cases/link.md`.
fn specs() -> impl Iterator<Item = Spec> {
    APPEARANCES
        .iter()
        .flat_map(|(appearance, appearance_segment, _)| {
            KINDS.iter().flat_map(move |(kind, kind_segment)| {
                State::CONTROL.iter().map(move |state| Spec {
                    appearance: *appearance,
                    appearance_segment,
                    kind: *kind,
                    kind_segment,
                    state: *state,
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
    cx.new(|_| LinkPage::new(Some(spec))).into()
}

fn isolate(case: &Case, window: &mut Window, cx: &mut App) -> Option<Isolation> {
    let spec = find(case).filter(|_| case.is_supported())?;
    let keyboard_focus = spec.state == State::Focus;
    if keyboard_focus {
        // The link owns its focus handle.
        super::focus_first_tab_stop(window);
    }
    Some(Isolation {
        view: isolated(spec, cx),
        frame: Frame::Fit,
        keyboard_focus,
    })
}

/// Every link specimen, or one of them.
struct LinkPage {
    isolated: Option<Spec>,
    /// Where the full page is scrolled to.
    scroll: ScrollHandle,
}

impl LinkPage {
    fn new(isolated: Option<Spec>) -> Self {
        Self {
            isolated,
            scroll: ScrollHandle::new(),
        }
    }
}

/// The specimen of one case, built from the values its name carries. The
/// anchors go nowhere when activated, as the reference's `#reference` does
/// not leave its page.
fn specimen(spec: Spec) -> AnyElement {
    let link = Link::new(spec.case().element_id(), TEXT)
        .with_appearance(spec.appearance)
        .inline(spec.kind == Kind::Inline)
        .disabled(spec.state.is_disabled());
    match spec.kind {
        Kind::Standalone | Kind::Inline => link.href(HREF).open_with(|_, _, _, _| {}),
        Kind::Button => link.on_click(|_, _, _| {}),
    }
    .into_any_element()
}

impl Render for LinkPage {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        if let Some(spec) = self.isolated {
            return specimen(spec);
        }

        let columns: Vec<&'static str> = KINDS.iter().map(|(_, segment)| *segment).collect();
        let groups = APPEARANCES
            .iter()
            .map(|(appearance, appearance_segment, title)| {
                let rows = specimen::state_rows(State::CONTROL)
                    .map(|state| {
                        let cells = KINDS
                            .iter()
                            .map(|(kind, kind_segment)| {
                                specimen(Spec {
                                    appearance: *appearance,
                                    appearance_segment,
                                    kind: *kind,
                                    kind_segment,
                                    state,
                                })
                            })
                            .collect();
                        Row::for_state(state, true, cells)
                    })
                    .collect();
                specimen::states(*title, specimen::matrix(&columns, rows, Lane::Rems(9.)))
            });

        let header = specimen::page_header(
            PAGE.label,
            "Use descriptive link text so people know where it leads.",
        )
        .examples([
            example!(lead, link::lead()),
            example!("Appearance", link::appearances()),
            example!("Disabled", link::disabled()),
        ]);
        specimen::component_page(&self.scroll, header, groups).into_any_element()
    }
}
