//! The Spinner page.

use gpui_fluent_ui::component::{Spinner, SpinnerAppearance, SpinnerLabelPosition, SpinnerSize};
use gpui_fluent_ui::theme::ActiveFluentTheme as _;
use gpui_fluent_ui::{
    AnyElement, AnyView, App, AppContext as _, Context, IntoElement, ParentElement, Render,
    ScrollHandle, Styled, Window, div, prelude::FluentBuilder as _, px,
};

use super::{Frame, Group, Isolation, Page};
use crate::case::{Case, State, Support};
use crate::example;
use crate::specimen::{self, Lane, Row};

pub static PAGE: Page = Page {
    slug: "spinner",
    label: "Spinner",
    group: Group::Feedback,
    cases,
    open: |_, cx| cx.new(|_| SpinnerPage::new(None)).into(),
    specimen: |case, _, cx| Some(isolated(find(case)?, cx)),
    isolate,
};

const APPEARANCES: &[(SpinnerAppearance, &str, &str)] = &[
    (SpinnerAppearance::Primary, "primary", "Primary"),
    (SpinnerAppearance::Inverted, "inverted", "Inverted"),
];

const SIZES: &[(SpinnerSize, &str, &str)] = &[
    (SpinnerSize::ExtraTiny, "extra-tiny", "Extra tiny"),
    (SpinnerSize::Tiny, "tiny", "Tiny"),
    (SpinnerSize::ExtraSmall, "extra-small", "Extra small"),
    (SpinnerSize::Small, "small", "Small"),
    (SpinnerSize::Medium, "medium", "Medium"),
    (SpinnerSize::Large, "large", "Large"),
    (SpinnerSize::ExtraLarge, "extra-large", "Extra large"),
    (SpinnerSize::Huge, "huge", "Huge"),
];

/// No label, or the reference's "Loading" in each position, with the name
/// segment and column heading of each.
const LABELS: &[(Option<SpinnerLabelPosition>, &str, &str)] = &[
    (None, "no-label", "No label"),
    (Some(SpinnerLabelPosition::After), "label-after", "After"),
    (Some(SpinnerLabelPosition::Before), "label-before", "Before"),
    (Some(SpinnerLabelPosition::Above), "label-above", "Above"),
    (Some(SpinnerLabelPosition::Below), "label-below", "Below"),
];

/// The reference's label.
const LABEL: &str = "Loading";

/// The padding of the brand-coloured box the reference puts an inverted
/// spinner on, outside the case.
const SURFACE_PADDING: f32 = 8.;

/// One spinner specimen: an index into each axis.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Spec {
    appearance: usize,
    size: usize,
    label: usize,
}

impl Spec {
    /// The case's name is its reference name, segment for segment. A spinner
    /// has no states, so every case is at rest and a window can show it.
    fn case(self) -> Case {
        Case::new(
            &[
                PAGE.slug,
                APPEARANCES[self.appearance].1,
                SIZES[self.size].1,
                LABELS[self.label].1,
            ],
            State::Rest,
            Support::Supported,
        )
    }
}

/// Every specimen, in the order of `reference/cases/spinner.md`.
fn specs() -> impl Iterator<Item = Spec> {
    (0..APPEARANCES.len()).flat_map(|appearance| {
        (0..SIZES.len()).flat_map(move |size| {
            (0..LABELS.len()).map(move |label| Spec {
                appearance,
                size,
                label,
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
    cx.new(|_| SpinnerPage::new(Some(spec))).into()
}

fn isolate(case: &Case, _: &mut Window, cx: &mut App) -> Option<Isolation> {
    let spec = find(case).filter(|_| case.is_supported())?;
    Some(Isolation {
        view: isolated(spec, cx),
        frame: Frame::Fit,
        keyboard_focus: false,
    })
}

/// Every spinner specimen, or one of them.
struct SpinnerPage {
    isolated: Option<Spec>,
    /// Where the full page is scrolled to.
    scroll: ScrollHandle,
}

impl SpinnerPage {
    fn new(isolated: Option<Spec>) -> Self {
        Self {
            isolated,
            scroll: ScrollHandle::new(),
        }
    }
}

/// The specimen of one case. An inverted spinner is drawn for a brand
/// surface, and sits on one as the reference's does: the brand background
/// with 8px of padding, which is not part of the case.
fn specimen(spec: Spec, cx: &App) -> AnyElement {
    let (appearance, _, _) = APPEARANCES[spec.appearance];
    let (position, _, _) = LABELS[spec.label];
    let spinner = Spinner::new(spec.case().element_id())
        .with_appearance(appearance)
        .with_spinner_size(SIZES[spec.size].0)
        .when_some(position, |this, position| {
            this.label(LABEL).with_label_position(position)
        })
        .when(position.is_none(), |this| this.accessibility_label(LABEL));
    match appearance {
        SpinnerAppearance::Primary => spinner.into_any_element(),
        SpinnerAppearance::Inverted => div()
            .flex()
            .flex_none()
            .bg(cx.fluent().colors.brand_background)
            .p(px(SURFACE_PADDING))
            .child(spinner)
            .into_any_element(),
        _ => unreachable!("the page shows the two appearances above"),
    }
}

impl Render for SpinnerPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(spec) = self.isolated {
            return specimen(spec, cx);
        }

        let columns: Vec<&'static str> = LABELS.iter().map(|(_, _, heading)| *heading).collect();
        let mut groups = Vec::new();
        for (appearance, (_, _, appearance_label)) in APPEARANCES.iter().enumerate() {
            let mut rows = Vec::new();
            for (size, (_, _, size_label)) in SIZES.iter().enumerate() {
                let mut cells = Vec::new();
                for label in 0..LABELS.len() {
                    cells.push(specimen(
                        Spec {
                            appearance,
                            size,
                            label,
                        },
                        cx,
                    ));
                }
                rows.push(Row::new(size_label, cells));
            }
            groups.push(specimen::states(
                *appearance_label,
                // 10rem: room for a huge spinner with its label beside it,
                // on an inverted spinner's surface.
                specimen::matrix(&columns, rows, Lane::Rems(10.)),
            ));
        }

        let header = specimen::page_header(
            PAGE.label,
            "Show that a short task is running when its progress is unknown.",
        )
        .examples([
            example!(lead, spinner::lead(window, cx)),
            example!("Size", spinner::sizes()),
            example!("Label and appearance", spinner::labels(cx)),
        ]);
        specimen::component_page(&self.scroll, header, groups).into_any_element()
    }
}
