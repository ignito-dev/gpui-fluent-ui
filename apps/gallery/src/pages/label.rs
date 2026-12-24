//! The Label page.

use gpui_fluent_ui::component::{Label, LabelWeight, Sizable as _};
use gpui_fluent_ui::{
    AnyElement, AnyView, App, AppContext as _, Context, IntoElement, Render, ScrollHandle, Window,
};

use super::{Frame, Group, Isolation, Page};
use crate::case::{Case, Size, State, Support};
use crate::example;
use crate::specimen::{self, Lane, Row};

pub static PAGE: Page = Page {
    slug: "label",
    label: "Label",
    group: Group::Inputs,
    cases,
    open: |_, cx| cx.new(|_| LabelPage::new(None)).into(),
    specimen: |case, _, cx| Some(isolated(find(case)?, cx)),
    isolate,
};

/// The text every case is set in.
const TEXT: &str = "Label";

const WEIGHTS: &[(LabelWeight, &str)] = &[
    (LabelWeight::Regular, "regular"),
    (LabelWeight::Semibold, "semibold"),
];

/// Whether the label carries the required marker, with the name segment.
const CONTENTS: &[(bool, &str)] = &[(false, "plain"), (true, "required")];

/// A label is not interactive: it is published at rest and disabled only.
const STATES: &[State] = &[State::Rest, State::Disabled];

/// One label specimen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Spec {
    size: Size,
    weight: LabelWeight,
    weight_segment: &'static str,
    required: bool,
    content: &'static str,
    state: State,
}

impl Spec {
    fn case(self) -> Case {
        Case::new(
            &[
                PAGE.slug,
                self.size.segment,
                self.weight_segment,
                self.content,
                self.state.segment(),
            ],
            self.state,
            Support::Supported,
        )
    }
}

/// Every specimen, in the order of `reference/cases/label.md`.
fn specs() -> impl Iterator<Item = Spec> {
    Size::ALL.iter().flat_map(|size| {
        WEIGHTS.iter().flat_map(move |(weight, weight_segment)| {
            CONTENTS.iter().flat_map(move |(required, content)| {
                STATES.iter().map(move |state| Spec {
                    size: *size,
                    weight: *weight,
                    weight_segment,
                    required: *required,
                    content,
                    state: *state,
                })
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
    cx.new(|_| LabelPage::new(Some(spec))).into()
}

fn isolate(case: &Case, _: &mut Window, cx: &mut App) -> Option<Isolation> {
    let spec = find(case).filter(|_| case.is_supported())?;
    Some(Isolation {
        view: isolated(spec, cx),
        frame: Frame::Fit,
        keyboard_focus: false,
    })
}

/// Every label specimen, or one of them.
struct LabelPage {
    isolated: Option<Spec>,
    /// Where the full page is scrolled to.
    scroll: ScrollHandle,
}

impl LabelPage {
    fn new(isolated: Option<Spec>) -> Self {
        Self {
            isolated,
            scroll: ScrollHandle::new(),
        }
    }
}

/// The specimen of one case, built from the values its name carries.
fn specimen(spec: Spec) -> AnyElement {
    Label::new(TEXT)
        .with_id(spec.case().element_id())
        .with_size(spec.size.tier)
        .with_weight(spec.weight)
        .required(spec.required)
        .disabled(spec.state.is_disabled())
        .into_any_element()
}

/// The columns of a size's matrix: each weight with and without the marker.
const COLUMNS: &[&str] = &[
    "regular",
    "regular, required",
    "semibold",
    "semibold, required",
];

impl Render for LabelPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(spec) = self.isolated {
            return specimen(spec);
        }

        let groups = Size::ALL.iter().map(|size| {
            let rows = STATES
                .iter()
                .map(|state| {
                    let cells = specs()
                        .filter(|spec| spec.size == *size && spec.state == *state)
                        .map(specimen)
                        .collect();
                    Row::for_state(*state, false, cells)
                })
                .collect();
            specimen::states(size.label, specimen::matrix(COLUMNS, rows, Lane::Rems(9.)))
        });

        let header = specimen::page_header(
            PAGE.label,
            "Give a control a visible name and mark it as required when a response is \
             necessary.",
        )
        .examples([
            example!(lead, label::lead(window, cx)),
            example!("Focusing the control", label::for_control(window, cx)),
            example!("Size and weight", label::sizes()),
            example!("Disabled", label::disabled()),
        ]);
        specimen::component_page(&self.scroll, header, groups).into_any_element()
    }
}
