//! The Switch page.

use gpui_fluent_ui::component::{Sizable as _, Switch, SwitchLabelPosition};
use gpui_fluent_ui::{
    AnyElement, AnyView, App, AppContext as _, Context, FocusHandle, IntoElement, Render,
    ScrollHandle, Styled as _, Window, px,
};

use super::{Frame, Group, Isolation, Page};
use crate::case::{Case, Size, State};
use crate::example;
use crate::specimen::{self, Lane, Row};

pub static PAGE: Page = Page {
    slug: "switch",
    label: "Switch",
    group: Group::Inputs,
    cases,
    open: |_, cx| cx.new(|_| SwitchPage::new(None)).into(),
    specimen: |case, _, cx| {
        let spec = find(case)?;
        Some(isolated(spec, cx.focus_handle().tab_stop(true), cx))
    },
    isolate,
};

/// The two values, with the name segment and title of each.
const VALUES: &[(bool, &str, &str)] = &[
    (false, "unchecked", "Unchecked"),
    (true, "checked", "Checked"),
];

/// The two tiers Fluent publishes for a switch, in the reference's order.
const SIZES: &[Size] = &[Size::MEDIUM, Size::SMALL];

/// How a switch is labelled: where its label is, or `None` for no label.
const LABELLINGS: &[(Option<SwitchLabelPosition>, &str, &str)] = &[
    (
        Some(SwitchLabelPosition::After),
        "label-after",
        "Label after",
    ),
    (
        Some(SwitchLabelPosition::Before),
        "label-before",
        "Label before",
    ),
    (
        Some(SwitchLabelPosition::Above),
        "label-above",
        "Label above",
    ),
    (None, "no-label", "No label"),
];

/// The states a required switch is shown in: the marker is the label's, and
/// the label has two colours.
const REQUIRED_STATES: &[State] = &[State::Rest, State::Disabled];

/// The name segment of a required switch, in the place of its value.
const REQUIRED: &str = "required";

/// One switch specimen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Spec {
    checked: bool,
    /// Whether the switch is required. The reference's required switches are
    /// unchecked and labelled.
    required: bool,
    size: Size,
    labelling: Option<SwitchLabelPosition>,
    state: State,
    /// Whether the label is the long one of Fluent's LabelWrapping story,
    /// in a switch that may be 400px wide.
    wrapping: bool,
}

/// The label of Fluent's LabelWrapping story.
const LONG_LABEL: &str =
    "Here is an example of a Switch with a long label and it starts to wrap to a second line.";

impl Spec {
    /// The switch of Fluent's LabelWrapping story.
    const WRAPPING: Spec = Spec {
        checked: false,
        required: false,
        size: Size::MEDIUM,
        labelling: Some(SwitchLabelPosition::After),
        state: State::Rest,
        wrapping: true,
    };

    fn case(self) -> Case {
        Case::new(
            &[
                PAGE.slug,
                if self.required {
                    REQUIRED
                } else {
                    value_segment(self.checked)
                },
                self.size.segment,
                if self.wrapping {
                    "label-wrapping"
                } else {
                    labelling_segment(self.labelling)
                },
                self.state.segment(),
            ],
            self.state,
            self.state.support(),
        )
    }
}

fn value_segment(checked: bool) -> &'static str {
    VALUES
        .iter()
        .find(|(candidate, _, _)| *candidate == checked)
        .map_or("unchecked", |(_, segment, _)| segment)
}

fn labelling_segment(labelling: Option<SwitchLabelPosition>) -> &'static str {
    LABELLINGS
        .iter()
        .find(|(candidate, _, _)| *candidate == labelling)
        .map_or("label-after", |(_, segment, _)| segment)
}

/// Every specimen, in the order of `reference/cases/switch.md`: the values,
/// the required switches, then the label that wraps.
fn specs() -> impl Iterator<Item = Spec> {
    let values = VALUES.iter().flat_map(|(checked, _, _)| {
        SIZES.iter().flat_map(move |size| {
            LABELLINGS.iter().flat_map(move |(labelling, _, _)| {
                State::CONTROL.iter().map(move |state| Spec {
                    checked: *checked,
                    required: false,
                    size: *size,
                    labelling: *labelling,
                    state: *state,
                    wrapping: false,
                })
            })
        })
    });
    let required = SIZES.iter().flat_map(|size| {
        required_labellings().flat_map(move |(labelling, _, _)| {
            REQUIRED_STATES.iter().map(move |state| Spec {
                checked: false,
                required: true,
                size: *size,
                labelling: *labelling,
                state: *state,
                wrapping: false,
            })
        })
    });
    values.chain(required).chain([Spec::WRAPPING])
}

/// The labellings of a required switch: every one that has a label.
fn required_labellings()
-> impl Iterator<Item = &'static (Option<SwitchLabelPosition>, &'static str, &'static str)> {
    LABELLINGS
        .iter()
        .filter(|(labelling, _, _)| labelling.is_some())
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
    cx.new(|_| SwitchPage::new(Some((spec, handle)))).into()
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
struct SwitchPage {
    isolated: Option<(Spec, FocusHandle)>,
    /// Where the full page is scrolled to.
    scroll: ScrollHandle,
}

impl SwitchPage {
    fn new(isolated: Option<(Spec, FocusHandle)>) -> Self {
        Self {
            isolated,
            scroll: ScrollHandle::new(),
        }
    }
}

fn specimen(spec: Spec, focus: Option<&FocusHandle>) -> Switch {
    let switch = Switch::new(spec.case().element_id())
        .checked(spec.checked)
        .with_size(spec.size.tier)
        .required(spec.required)
        .disabled(spec.state.is_disabled());
    let switch = match spec.labelling {
        // The story's `style={{ maxWidth: "400px" }}`.
        Some(position) if spec.wrapping => switch
            .label(LONG_LABEL)
            .with_label_position(position)
            .max_w(px(400.)),
        Some(position) => switch.label("Switch").with_label_position(position),
        // The reference's bare switch is named the same way, by `aria-label`.
        None => switch.accessibility_label("Switch"),
    };
    match focus {
        Some(handle) => switch.track_focus(handle),
        None => switch,
    }
}

impl Render for SwitchPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some((spec, handle)) = &self.isolated {
            return specimen(*spec, Some(handle)).into_any_element();
        }

        let columns: Vec<&'static str> = LABELLINGS.iter().map(|(_, _, title)| *title).collect();
        let mut groups = Vec::new();
        for (checked, _, title) in VALUES {
            for size in SIZES {
                let rows = specimen::state_rows(State::CONTROL)
                    .map(|state| {
                        let cells: Vec<AnyElement> = LABELLINGS
                            .iter()
                            .map(|(labelling, _, _)| {
                                let spec = Spec {
                                    checked: *checked,
                                    required: false,
                                    size: *size,
                                    labelling: *labelling,
                                    state,
                                    wrapping: false,
                                };
                                specimen(spec, None).into_any_element()
                            })
                            .collect();
                        Row::for_state(state, true, cells)
                    })
                    .collect();
                groups.push(specimen::states(
                    format!("{title}, {}", size.label.to_lowercase()),
                    specimen::matrix(&columns, rows, Lane::Rems(9.)),
                ));
            }
        }

        let columns: Vec<&'static str> =
            required_labellings().map(|(_, _, title)| *title).collect();
        for size in SIZES {
            let rows = specimen::state_rows(REQUIRED_STATES)
                .map(|state| {
                    let cells: Vec<AnyElement> = required_labellings()
                        .map(|(labelling, _, _)| {
                            let spec = Spec {
                                checked: false,
                                required: true,
                                size: *size,
                                labelling: *labelling,
                                state,
                                wrapping: false,
                            };
                            specimen(spec, None).into_any_element()
                        })
                        .collect();
                    Row::for_state(state, true, cells)
                })
                .collect();
            groups.push(specimen::states(
                format!("Required, {}", size.label.to_lowercase()),
                specimen::matrix(&columns, rows, Lane::Rems(9.)),
            ));
        }
        groups.push(specimen::figure(
            "A label that wraps",
            specimen(Spec::WRAPPING, None),
        ));

        let header = specimen::page_header(
            PAGE.label,
            "Use a switch for an on or off setting that takes effect immediately.",
        )
        .examples([
            example!(lead, switch::lead(window, cx)),
            example!(
                "Label before and above",
                switch::label_positions(window, cx)
            ),
            example!(
                "Disabled and required",
                switch::disabled_and_required(window, cx)
            ),
        ]);
        specimen::component_page(&self.scroll, header, groups).into_any_element()
    }
}
