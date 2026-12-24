//! The Checkbox page.

use gpui_fluent_ui::base::CheckboxState;
use gpui_fluent_ui::component::{Checkbox, CheckboxLabelPosition, Sizable as _};
use gpui_fluent_ui::{
    AnyView, App, AppContext as _, Context, FocusHandle, IntoElement, Render, ScrollHandle,
    Styled as _, Window, px,
};

use super::{Frame, Group, Isolation, Page};
use crate::case::{Case, Size, State};
use crate::example;
use crate::specimen::{self, Lane, Row};

pub static PAGE: Page = Page {
    slug: "checkbox",
    label: "Checkbox",
    group: Group::Inputs,
    cases,
    open: |_, cx| cx.new(|_| CheckboxPage::new(None)).into(),
    specimen: |case, _, cx| {
        let spec = find(case)?;
        Some(isolated(spec, cx.focus_handle().tab_stop(true), cx))
    },
    isolate,
};

/// The three values, with the name segment and group title of each. The
/// reference calls the indeterminate value `mixed`, after its ARIA state.
const VALUES: &[(CheckboxState, &str, &str)] = &[
    (CheckboxState::Unchecked, "unchecked", "Unchecked"),
    (CheckboxState::Checked, "checked", "Checked"),
    (CheckboxState::Indeterminate, "mixed", "Mixed"),
];

const POSITIONS: &[(CheckboxLabelPosition, &str)] = &[
    (CheckboxLabelPosition::After, "label-after"),
    (CheckboxLabelPosition::Before, "label-before"),
];

/// What a specimen shows besides its size, label position and state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Variant {
    /// A square checkbox with one of the three values.
    Value(CheckboxState),
    /// An unchecked checkbox whose label is marked required.
    Required,
    /// A circular checkbox with one of the three values.
    Circular(CheckboxState),
}

impl Variant {
    fn segment(self) -> &'static str {
        match self {
            Self::Value(value) => value_segment(value),
            Self::Required => "required",
            Self::Circular(CheckboxState::Checked) => "circular-checked",
            Self::Circular(CheckboxState::Indeterminate) => "circular-mixed",
            Self::Circular(_) => "circular-unchecked",
        }
    }

    fn value(self) -> CheckboxState {
        match self {
            Self::Value(value) | Self::Circular(value) => value,
            Self::Required => CheckboxState::Unchecked,
        }
    }
}

/// The states a required checkbox is published in: the marker's colour is
/// all that changes, and only while disabled.
const REQUIRED_STATES: &[State] = &[State::Rest, State::Disabled];

/// One checkbox specimen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Spec {
    variant: Variant,
    size: Size,
    position: CheckboxLabelPosition,
    state: State,
    /// Whether the label is the long one of Fluent's LabelWrapping story,
    /// in a checkbox that may be 400px wide.
    wrapping: bool,
}

/// The label of Fluent's LabelWrapping story.
const LONG_LABEL: &str =
    "Here is an example of a checkbox with a long label and it starts to wrap to a second line";

impl Spec {
    /// The checkbox of Fluent's LabelWrapping story.
    const WRAPPING: Spec = Spec {
        variant: Variant::Value(CheckboxState::Unchecked),
        size: Size::MEDIUM,
        position: CheckboxLabelPosition::After,
        state: State::Rest,
        wrapping: true,
    };

    fn case(self) -> Case {
        Case::new(
            &[
                PAGE.slug,
                self.variant.segment(),
                self.size.segment,
                if self.wrapping {
                    "label-wrapping"
                } else {
                    position_segment(self.position)
                },
                self.state.segment(),
            ],
            self.state,
            self.state.support(),
        )
    }
}

fn value_segment(value: CheckboxState) -> &'static str {
    VALUES
        .iter()
        .find(|(candidate, _, _)| *candidate == value)
        .map_or("unchecked", |(_, segment, _)| segment)
}

fn position_segment(position: CheckboxLabelPosition) -> &'static str {
    POSITIONS
        .iter()
        .find(|(candidate, _)| *candidate == position)
        .map_or("label-after", |(_, segment)| segment)
}

/// The columns of a value's matrix: each size with each label position.
fn layouts() -> impl Iterator<Item = (Size, CheckboxLabelPosition)> {
    Size::CHECKBOX.iter().flat_map(|size| {
        POSITIONS
            .iter()
            .map(move |(position, _)| (*size, *position))
    })
}

/// The states a circular checkbox is published in at `size`: every state at
/// medium, and rest at large, as the reference publishes them.
fn circular_states(size: Size) -> &'static [State] {
    if size == Size::LARGE {
        &[State::Rest]
    } else {
        State::CONTROL
    }
}

/// Every specimen, in the reference's order.
fn specs() -> impl Iterator<Item = Spec> {
    let values = VALUES.iter().flat_map(|(value, _, _)| {
        layouts().flat_map(move |(size, position)| {
            State::CONTROL.iter().map(move |state| Spec {
                variant: Variant::Value(*value),
                size,
                position,
                state: *state,
                wrapping: false,
            })
        })
    });
    let required = layouts().flat_map(|(size, position)| {
        REQUIRED_STATES.iter().map(move |state| Spec {
            variant: Variant::Required,
            size,
            position,
            state: *state,
            wrapping: false,
        })
    });
    let circular = VALUES.iter().flat_map(|(value, _, _)| {
        Size::CHECKBOX.iter().flat_map(move |size| {
            circular_states(*size).iter().map(move |state| Spec {
                variant: Variant::Circular(*value),
                size: *size,
                position: CheckboxLabelPosition::After,
                state: *state,
                wrapping: false,
            })
        })
    });
    values
        .chain(required)
        .chain(circular)
        .chain([Spec::WRAPPING])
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
    cx.new(|_| CheckboxPage::new(Some((spec, handle)))).into()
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

/// Keep reference values fixed to their cases and retain each isolated specimen’s
/// focus handle across renders.
struct CheckboxPage {
    isolated: Option<(Spec, FocusHandle)>,
    /// Where the full page is scrolled to.
    scroll: ScrollHandle,
}

impl CheckboxPage {
    fn new(isolated: Option<(Spec, FocusHandle)>) -> Self {
        Self {
            isolated,
            scroll: ScrollHandle::new(),
        }
    }
}

fn specimen(spec: Spec, focus: Option<&FocusHandle>) -> Checkbox {
    let checkbox = Checkbox::new(spec.case().element_id())
        .label(if spec.wrapping {
            LONG_LABEL
        } else {
            "Checkbox"
        })
        .state(spec.variant.value())
        .with_size(spec.size.tier)
        .with_label_position(spec.position)
        .required(spec.variant == Variant::Required)
        .disabled(spec.state.is_disabled());
    let checkbox = match spec.variant {
        Variant::Circular(_) => checkbox.circular(),
        _ => checkbox,
    };
    // The story's `style={{ maxWidth: "400px" }}`.
    let checkbox = if spec.wrapping {
        checkbox.max_w(px(400.))
    } else {
        checkbox
    };
    match focus {
        Some(handle) => checkbox.track_focus(handle),
        None => checkbox,
    }
}

impl Render for CheckboxPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some((spec, handle)) = &self.isolated {
            return specimen(*spec, Some(handle)).into_any_element();
        }

        let columns = [
            "Medium, label after",
            "Medium, label before",
            "Large, label after",
            "Large, label before",
        ];
        let cell = |spec: Spec| specimen(spec, None).into_any_element();
        let mut groups: Vec<_> = VALUES
            .iter()
            .map(|(value, _, title)| {
                let rows = specimen::state_rows(State::CONTROL)
                    .map(|state| {
                        let cells = layouts()
                            .map(|(size, position)| {
                                cell(Spec {
                                    variant: Variant::Value(*value),
                                    size,
                                    position,
                                    state,
                                    wrapping: false,
                                })
                            })
                            .collect();
                        Row::for_state(state, true, cells)
                    })
                    .collect();
                specimen::states(*title, specimen::matrix(&columns, rows, Lane::Checkbox))
            })
            .collect();

        let rows = REQUIRED_STATES
            .iter()
            .map(|state| {
                let cells = layouts()
                    .map(|(size, position)| {
                        cell(Spec {
                            variant: Variant::Required,
                            size,
                            position,
                            state: *state,
                            wrapping: false,
                        })
                    })
                    .collect();
                Row::for_state(*state, true, cells)
            })
            .collect();
        groups.push(specimen::states(
            "Required",
            specimen::matrix(&columns, rows, Lane::Checkbox),
        ));

        for (value, _, title) in VALUES {
            let rows = specimen::state_rows(State::CONTROL)
                .map(|state| {
                    let cells = Size::CHECKBOX
                        .iter()
                        .map(|size| {
                            if circular_states(*size).contains(&state) {
                                cell(Spec {
                                    variant: Variant::Circular(*value),
                                    size: *size,
                                    position: CheckboxLabelPosition::After,
                                    state,
                                    wrapping: false,
                                })
                            } else {
                                specimen::empty_cell()
                            }
                        })
                        .collect();
                    Row::for_state(state, true, cells)
                })
                .collect();
            groups.push(specimen::states(
                format!("Circular, {}", title.to_lowercase()),
                specimen::matrix(&["Medium", "Large"], rows, Lane::Checkbox),
            ));
        }

        let wrapping = specimen::figure("A label that wraps", specimen(Spec::WRAPPING, None));
        groups.push(wrapping);

        let header = specimen::page_header(
            PAGE.label,
            "Use checkboxes for independent choices that take effect when the form is \
             submitted.",
        )
        .examples([
            example!(lead, checkbox::lead(window, cx)),
            example!("Mixed", checkbox::mixed(window, cx)),
            example!("Label position", checkbox::label_position(window, cx)),
            example!("Size", checkbox::sizes(window, cx)),
            example!("Access keys", checkbox::access_keys(window, cx)),
            example!("Disabled", checkbox::disabled()),
        ]);
        specimen::component_page(&self.scroll, header, groups).into_any_element()
    }
}
