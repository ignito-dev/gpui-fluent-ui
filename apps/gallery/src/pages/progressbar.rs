//! The ProgressBar page.

use gpui_fluent_ui::component::{
    FluentSize, ProgressBar, ProgressBarColor, ProgressBarShape, Sizable as _,
};
use gpui_fluent_ui::{
    AnyElement, AnyView, App, AppContext as _, Context, IntoElement, ParentElement, Render,
    ScrollHandle, Styled, Window, div, px,
};

use super::{Frame, Group, Isolation, Page};
use crate::case::{Case, State, Support};
use crate::example;
use crate::specimen::{self, Lane, Row};

pub static PAGE: Page = Page {
    slug: "progressbar",
    label: "Progress bar",
    group: Group::Feedback,
    cases,
    open: |_, cx| cx.new(|_| ProgressBarPage::new(None)).into(),
    specimen: |case, _, cx| Some(isolated(find(case)?, cx)),
    isolate,
};

/// The thicknesses, with the name segment and heading of each.
const THICKNESSES: &[(FluentSize, &str, &str)] = &[
    (FluentSize::Medium, "medium", "Medium"),
    (FluentSize::Large, "large", "Large"),
];

const SHAPES: &[(ProgressBarShape, &str, &str)] = &[
    (ProgressBarShape::Rounded, "rounded", "rounded"),
    (ProgressBarShape::Square, "square", "square"),
];

const COLORS: &[(ProgressBarColor, &str, &str)] = &[
    (ProgressBarColor::Brand, "brand", "Brand"),
    (ProgressBarColor::Error, "error", "Error"),
    (ProgressBarColor::Warning, "warning", "Warning"),
    (ProgressBarColor::Success, "success", "Success"),
];

/// The values: a fraction of the reference's `max` of 1, or none, with the
/// name segment and column heading of each.
const VALUES: &[(Option<f32>, &str, &str)] = &[
    (Some(0.), "determinate-0", "0%"),
    (Some(0.4), "determinate-40", "40%"),
    (Some(1.), "determinate-100", "100%"),
    (None, "indeterminate", "Indeterminate"),
];

/// The width of the box the reference renders every bar in.
const BOX_WIDTH: f32 = 240.;

/// One progress bar specimen: an index into each axis.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Spec {
    thickness: usize,
    shape: usize,
    color: usize,
    value: usize,
}

impl Spec {
    /// The case's name is its reference name, segment for segment. A progress
    /// bar has no states, so every case is at rest and a window can show it.
    fn case(self) -> Case {
        Case::new(
            &[
                PAGE.slug,
                THICKNESSES[self.thickness].1,
                SHAPES[self.shape].1,
                COLORS[self.color].1,
                VALUES[self.value].1,
            ],
            State::Rest,
            Support::Supported,
        )
    }
}

/// Every specimen, in the order of `reference/cases/progressbar.md`.
fn specs() -> impl Iterator<Item = Spec> {
    (0..THICKNESSES.len()).flat_map(|thickness| {
        (0..SHAPES.len()).flat_map(move |shape| {
            (0..COLORS.len()).flat_map(move |color| {
                (0..VALUES.len()).map(move |value| Spec {
                    thickness,
                    shape,
                    color,
                    value,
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
    cx.new(|_| ProgressBarPage::new(Some(spec))).into()
}

fn isolate(case: &Case, _: &mut Window, cx: &mut App) -> Option<Isolation> {
    let spec = find(case).filter(|_| case.is_supported())?;
    Some(Isolation {
        view: isolated(spec, cx),
        frame: Frame::Fit,
        keyboard_focus: false,
    })
}

/// Every progress bar specimen, or one of them.
struct ProgressBarPage {
    isolated: Option<Spec>,
    /// Where the full page is scrolled to.
    scroll: ScrollHandle,
}

impl ProgressBarPage {
    fn new(isolated: Option<Spec>) -> Self {
        Self {
            isolated,
            scroll: ScrollHandle::new(),
        }
    }
}

/// The specimen of one case: the bar in the reference's 240px-wide box, with
/// the reference's `max` of 1.
fn specimen(spec: Spec) -> AnyElement {
    let (value, _, label) = VALUES[spec.value];
    let bar = ProgressBar::new(spec.case().element_id())
        .with_size(THICKNESSES[spec.thickness].0)
        .with_shape(SHAPES[spec.shape].0)
        .with_color(COLORS[spec.color].0)
        .accessibility_label(label);
    let bar = match value {
        Some(value) => bar.value(value).max(1.),
        None => bar,
    };
    div().w(px(BOX_WIDTH)).child(bar).into_any_element()
}

impl Render for ProgressBarPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(spec) = self.isolated {
            return specimen(spec);
        }

        let columns: Vec<&'static str> = VALUES.iter().map(|(_, _, label)| *label).collect();
        let mut groups = Vec::new();
        for (thickness, (_, _, thickness_label)) in THICKNESSES.iter().enumerate() {
            for (shape, (_, _, shape_label)) in SHAPES.iter().enumerate() {
                let rows = (0..COLORS.len())
                    .map(|color| {
                        let cells = (0..VALUES.len())
                            .map(|value| {
                                specimen(Spec {
                                    thickness,
                                    shape,
                                    color,
                                    value,
                                })
                            })
                            .collect();
                        Row::new(COLORS[color].2, cells)
                    })
                    .collect();
                groups.push(specimen::states(
                    format!("{thickness_label}, {shape_label}"),
                    // 17rem: room for the reference's 240px box.
                    specimen::matrix(&columns, rows, Lane::Rems(17.)),
                ));
            }
        }

        let header = specimen::page_header(
            PAGE.label,
            "Show how much of a task is complete, or use an indeterminate bar while progress is \
             unknown.",
        )
        .examples([
            example!(lead, progressbar::lead(window, cx)),
            example!("Progress ring", progressbar::ring(window, cx)),
            example!("Indeterminate", progressbar::indeterminate()),
            example!("Colour and shape", progressbar::colours()),
        ]);
        specimen::component_page(&self.scroll, header, groups).into_any_element()
    }
}
