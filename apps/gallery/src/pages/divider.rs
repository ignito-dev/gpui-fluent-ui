//! The Divider page.

use gpui_fluent_ui::component::{Divider, DividerAlignment, DividerAppearance};
use gpui_fluent_ui::{
    AnyElement, AnyView, App, AppContext as _, Axis, Context, IntoElement, ParentElement, Render,
    ScrollHandle, Styled, Window, div, px,
};

use super::{Frame, Group, Isolation, Page};
use crate::case::{Case, State, Support};
use crate::example;
use crate::specimen::{self, Lane, Row};

pub static PAGE: Page = Page {
    slug: "divider",
    label: "Divider",
    group: Group::Content,
    cases,
    open: |_, cx| cx.new(|_| DividerPage::new(None)).into(),
    specimen: |case, _, cx| Some(isolated(find(case)?, cx)),
    isolate,
};

/// The label every labelled case holds.
const TEXT: &str = "Text";

/// The width of the box the reference sets a horizontal divider in.
const HORIZONTAL_BOX: f32 = 280.;

/// The height of the box the reference sets a vertical divider in. The
/// divider is not stretched to it: it is as tall as its minimum.
const VERTICAL_BOX: f32 = 96.;

const ORIENTATIONS: &[(bool, &str, &str)] = &[
    (false, "horizontal", "Horizontal"),
    (true, "vertical", "Vertical"),
];

const APPEARANCES: &[(DividerAppearance, &str)] = &[
    (DividerAppearance::Default, "default"),
    (DividerAppearance::Subtle, "subtle"),
    (DividerAppearance::Brand, "brand"),
    (DividerAppearance::Strong, "strong"),
];

/// What the divider holds, as the last segment of a name spells it without
/// `-inset`: nothing, or a label aligned one way.
const CONTENTS: &[(Option<DividerAlignment>, &str)] = &[
    (None, "plain"),
    (Some(DividerAlignment::Center), "text-center"),
    (Some(DividerAlignment::Start), "text-start"),
    (Some(DividerAlignment::End), "text-end"),
];

/// One divider specimen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Spec {
    vertical: bool,
    orientation: &'static str,
    appearance: DividerAppearance,
    appearance_segment: &'static str,
    label: Option<DividerAlignment>,
    content: &'static str,
    inset: bool,
}

impl Spec {
    /// The case's name is its reference name, segment for segment. A divider
    /// has no states, so every case is at rest and a window can show it.
    fn case(self) -> Case {
        let last = match self.inset {
            true => format!("{}-inset", self.content),
            false => self.content.to_string(),
        };
        Case::new(
            &[PAGE.slug, self.orientation, self.appearance_segment, &last],
            State::Rest,
            Support::Supported,
        )
    }
}

/// Every specimen, in the order of `reference/cases/divider.md`.
fn specs() -> impl Iterator<Item = Spec> {
    ORIENTATIONS.iter().flat_map(|(vertical, orientation, _)| {
        APPEARANCES
            .iter()
            .flat_map(move |(appearance, appearance_segment)| {
                CONTENTS.iter().flat_map(move |(label, content)| {
                    [false, true].into_iter().map(move |inset| Spec {
                        vertical: *vertical,
                        orientation,
                        appearance: *appearance,
                        appearance_segment,
                        label: *label,
                        content,
                        inset,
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
    cx.new(|_| DividerPage::new(Some(spec))).into()
}

fn isolate(case: &Case, _: &mut Window, cx: &mut App) -> Option<Isolation> {
    let spec = find(case).filter(|_| case.is_supported())?;
    Some(Isolation {
        view: isolated(spec, cx),
        frame: Frame::Fit,
        keyboard_focus: false,
    })
}

/// Every divider specimen, or one of them.
struct DividerPage {
    isolated: Option<Spec>,
    /// Where the full page is scrolled to.
    scroll: ScrollHandle,
}

impl DividerPage {
    fn new(isolated: Option<Spec>) -> Self {
        Self {
            isolated,
            scroll: ScrollHandle::new(),
        }
    }
}

/// The divider of one case, built from the values its name carries. A
/// horizontal one fills the reference's 280px box; a vertical one is as tall
/// as its minimum, as it is in the reference's 96px box, which does not
/// stretch it.
fn divider(spec: Spec) -> Divider {
    let divider = Divider::new(spec.case().element_id())
        .axis(if spec.vertical {
            Axis::Vertical
        } else {
            Axis::Horizontal
        })
        .with_appearance(spec.appearance)
        .inset(spec.inset);
    let divider = match spec.label {
        // GPUI's own text element: the string drawn as a string is, with an
        // id, so that it is a label a screen reader reads.
        Some(alignment) => divider
            .with_alignment(alignment)
            .child(gpui_fluent_ui::text!(id = "label", TEXT)),
        None => divider,
    };
    match spec.vertical {
        true => divider,
        false => divider.w(px(HORIZONTAL_BOX)),
    }
}

/// A specimen on the full page, in the reference's box so the line lengths
/// read the same.
fn boxed(spec: Spec) -> AnyElement {
    match spec.vertical {
        true => div()
            .h(px(VERTICAL_BOX))
            .flex()
            .items_start()
            .child(divider(spec)),
        false => div().w(px(HORIZONTAL_BOX)).child(divider(spec)),
    }
    .into_any_element()
}

impl Render for DividerPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(spec) = self.isolated {
            return divider(spec).into_any_element();
        }

        let columns: Vec<&'static str> = APPEARANCES.iter().map(|(_, segment)| *segment).collect();
        let groups = ORIENTATIONS.iter().map(|(vertical, orientation, title)| {
            let rows = CONTENTS
                .iter()
                .flat_map(|(label, content)| {
                    [false, true]
                        .into_iter()
                        .map(move |inset| (label, content, inset))
                })
                .map(|(label, content, inset)| {
                    let cells = APPEARANCES
                        .iter()
                        .map(|(appearance, appearance_segment)| {
                            boxed(Spec {
                                vertical: *vertical,
                                orientation,
                                appearance: *appearance,
                                appearance_segment,
                                label: *label,
                                content,
                                inset,
                            })
                        })
                        .collect();
                    let heading = match inset {
                        true => match *content {
                            "plain" => "plain, inset",
                            "text-center" => "text-center, inset",
                            "text-start" => "text-start, inset",
                            _ => "text-end, inset",
                        },
                        false => content,
                    };
                    Row::new(heading, cells)
                })
                .collect();
            specimen::states(
                *title,
                // 18rem: room for the reference's 280px box.
                specimen::matrix(&columns, rows, Lane::Rems(18.)),
            )
        });

        let header = specimen::page_header(
            PAGE.label,
            "Separate groups of related content when spacing alone leaves the boundary unclear.",
        )
        .examples([
            example!(lead, divider::lead()),
            example!("With text", divider::with_text()),
            example!("Upright", divider::vertical(window, cx)),
        ]);
        specimen::component_page(&self.scroll, header, groups).into_any_element()
    }
}
