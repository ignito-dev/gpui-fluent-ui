//! The Slider page.

use gpui_fluent_ui::base::slider::SliderState;
use gpui_fluent_ui::component::{Sizable as _, Slider};
use gpui_fluent_ui::{
    AnyElement, AnyView, App, AppContext as _, Axis, Context, Entity, FocusHandle, IntoElement,
    Render, ScrollHandle, Window,
};

use super::{Frame, Group, Isolation, Page};
use crate::case::{Case, Size, State};
use crate::example;
use crate::specimen::{self, Lane, Row};

pub static PAGE: Page = Page {
    slug: "slider",
    label: "Slider",
    group: Group::Inputs,
    cases,
    open: |_, cx| cx.new(|cx| SliderPage::new(None, cx)).into(),
    specimen: |case, _, cx| {
        let spec = find(case)?;
        Some(isolated(spec, cx.focus_handle().tab_stop(true), cx))
    },
    isolate,
};

/// The two tiers Fluent publishes for a slider, in the reference's order.
const SIZES: &[Size] = &[Size::MEDIUM, Size::SMALL];

const AXES: &[(Axis, &str, &str)] = &[
    (Axis::Horizontal, "horizontal", "Horizontal"),
    (Axis::Vertical, "vertical", "Vertical"),
];

/// The range every specimen shows, as the reference page's sliders do.
const MIN: f32 = 0.;
const MAX: f32 = 100.;
/// The step of a stepped specimen, which marks the rail in quarters.
const STEP: f32 = 25.;

/// What a specimen holds: a value, and whether the range is stepped.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Value {
    value: f32,
    stepped: bool,
    segment: &'static str,
}

const VALUE_50: Value = Value {
    value: 50.,
    stepped: false,
    segment: "value-50",
};

/// The specimens after the five states of the middle value, in the
/// reference's order: each end of the range, and a stepped range at rest and
/// disabled.
const OTHERS: &[(Value, State)] = &[
    (
        Value {
            value: 0.,
            stepped: false,
            segment: "value-0",
        },
        State::Rest,
    ),
    (
        Value {
            value: 100.,
            stepped: false,
            segment: "value-100",
        },
        State::Rest,
    ),
    (
        Value {
            value: 50.,
            stepped: true,
            segment: "stepped-50",
        },
        State::Rest,
    ),
    (
        Value {
            value: 50.,
            stepped: true,
            segment: "stepped-50",
        },
        State::Disabled,
    ),
];

/// One slider specimen.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Spec {
    size: Size,
    axis: Axis,
    value: Value,
    state: State,
}

impl Spec {
    fn case(self) -> Case {
        Case::new(
            &[
                PAGE.slug,
                self.size.segment,
                axis_segment(self.axis),
                self.value.segment,
                self.state.segment(),
            ],
            self.state,
            self.state.support(),
        )
    }

    /// The value a specimen's state is made with.
    fn slider_state(self) -> SliderState {
        let state = SliderState::new().min(MIN).max(MAX);
        let state = if self.value.stepped {
            state.step(STEP)
        } else {
            state
        };
        state.default_value(self.value.value)
    }
}

fn axis_segment(axis: Axis) -> &'static str {
    AXES.iter()
        .find(|(candidate, _, _)| *candidate == axis)
        .map_or("horizontal", |(_, segment, _)| segment)
}

/// The specimens of one size and axis, in the reference's order.
fn variants(size: Size, axis: Axis) -> impl Iterator<Item = Spec> {
    let middle = State::CONTROL.iter().map(move |state| Spec {
        size,
        axis,
        value: VALUE_50,
        state: *state,
    });
    let others = OTHERS.iter().map(move |(value, state)| Spec {
        size,
        axis,
        value: *value,
        state: *state,
    });
    middle.chain(others)
}

fn specs() -> impl Iterator<Item = Spec> {
    SIZES.iter().flat_map(|size| {
        AXES.iter()
            .flat_map(move |(axis, _, _)| variants(*size, *axis))
    })
}

fn cases() -> Vec<Case> {
    specs().map(Spec::case).collect()
}

/// The specimen a case names.
fn find(case: &Case) -> Option<Spec> {
    specs().find(|spec| spec.case() == *case)
}

/// One specimen alone, focusable through `handle`.
fn isolated(spec: Spec, handle: FocusHandle, cx: &mut App) -> AnyView {
    cx.new(|cx| SliderPage::new(Some((spec, handle)), cx))
        .into()
}

fn isolate(case: &Case, window: &mut Window, cx: &mut App) -> Option<Isolation> {
    let spec = find(case).filter(|_| case.is_supported())?;
    let keyboard_focus = spec.state == State::Focus;
    let handle = cx.focus_handle().tab_stop(true);
    if keyboard_focus {
        window.focus(&handle, cx);
    }
    Some(Isolation {
        view: isolated(spec, handle, cx),
        frame: Frame::Fit,
        keyboard_focus,
    })
}

/// Let people adjust sliders on the full page. Keep the isolated slider’s
/// focus handle across renders.
struct SliderPage {
    isolated: Option<(Spec, FocusHandle)>,
    /// One state per specimen, in the order of [`specs`].
    states: Vec<(Spec, Entity<SliderState>)>,
    /// Where the full page is scrolled to.
    scroll: ScrollHandle,
}

impl SliderPage {
    fn new(isolated: Option<(Spec, FocusHandle)>, cx: &mut Context<Self>) -> Self {
        let states = match &isolated {
            Some((spec, _)) => vec![(*spec, cx.new(|_| spec.slider_state()))],
            None => specs()
                .map(|spec| (spec, cx.new(|_| spec.slider_state())))
                .collect(),
        };
        Self {
            isolated,
            states,
            scroll: ScrollHandle::new(),
        }
    }

    fn state_of(&self, spec: Spec) -> Option<&Entity<SliderState>> {
        self.states
            .iter()
            .find(|(candidate, _)| *candidate == spec)
            .map(|(_, state)| state)
    }
}

fn specimen(spec: Spec, state: &Entity<SliderState>, focus: Option<&FocusHandle>) -> Slider {
    let slider = Slider::new(state)
        .axis(spec.axis)
        .with_size(spec.size.tier)
        .step_marks(spec.value.stepped)
        .disabled(spec.state.is_disabled())
        // The reference's sliders are named the same way, by `aria-label`.
        .accessibility_label("Slider");
    match focus {
        Some(handle) => slider.track_focus(handle),
        None => slider,
    }
}

impl Render for SliderPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some((spec, handle)) = &self.isolated {
            return match self.state_of(*spec) {
                Some(state) => specimen(*spec, state, Some(handle)).into_any_element(),
                None => gpui_fluent_ui::div().into_any_element(),
            };
        }

        let mut groups = Vec::new();
        for size in SIZES {
            for (axis, _, title) in AXES {
                let row_of = |label: Option<&'static str>, specs: Vec<Spec>| {
                    let state = specs[0].state;
                    let cells: Vec<AnyElement> = specs
                        .into_iter()
                        .filter_map(|spec| {
                            let slider_state = self.state_of(spec)?;
                            Some(specimen(spec, slider_state, None).into_any_element())
                        })
                        .collect();
                    match label {
                        Some(label) => Row::new(label, cells),
                        None => Row::for_state(state, true, cells),
                    }
                };
                let mut rows: Vec<Row> = specimen::state_rows(State::CONTROL)
                    .map(|state| {
                        row_of(
                            None,
                            vec![Spec {
                                size: *size,
                                axis: *axis,
                                value: VALUE_50,
                                state,
                            }],
                        )
                    })
                    .collect();
                for (value, state) in OTHERS {
                    let label = match (value.segment, state) {
                        ("value-0", _) => "Minimum",
                        ("value-100", _) => "Maximum",
                        (_, State::Disabled) => "Stepped, disabled",
                        _ => "Stepped",
                    };
                    rows.push(row_of(
                        Some(label),
                        vec![Spec {
                            size: *size,
                            axis: *axis,
                            value: *value,
                            state: *state,
                        }],
                    ));
                }
                groups.push(specimen::states(
                    format!("{}, {}", size.label, title.to_lowercase()),
                    specimen::matrix(&[*title], rows, Lane::Rems(10.)),
                ));
            }
        }

        let header = specimen::page_header(
            PAGE.label,
            "Let people adjust a value within a range when its relative position matters more \
             than precision.",
        )
        .examples([
            example!(lead, slider::lead(window, cx)),
            example!("Steps", slider::steps(window, cx)),
            example!(
                "Small, upright and disabled",
                slider::other_forms(window, cx)
            ),
        ]);
        specimen::component_page(&self.scroll, header, groups).into_any_element()
    }
}
