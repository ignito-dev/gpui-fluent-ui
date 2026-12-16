//! The Radio page.

use gpui_fluent_ui::component::{Field, Radio, RadioGroup, RadioGroupLayout, RadioLabelPosition};
use gpui_fluent_ui::{
    AnyElement, AnyView, App, AppContext as _, Context, FocusHandle, IntoElement, ParentElement,
    Render, ScrollHandle, Styled, Window, px,
};

use super::{Frame, Group, Isolation, Page};
use crate::case::{Case, State};
use crate::example;
use crate::specimen::{self, Lane, Row};

pub static PAGE: Page = Page {
    slug: "radio",
    label: "Radio",
    group: Group::Inputs,
    cases,
    open: |_, cx| cx.new(|_| RadioPage::new(None)).into(),
    specimen: |case, _, cx| {
        let spec = find(case)?;
        Some(isolated(spec, cx.focus_handle().tab_stop(true), cx))
    },
    isolate,
};

/// The two values, with the name segment and group title of each.
const VALUES: &[(bool, &str, &str)] = &[
    (false, "unchecked", "Unchecked"),
    (true, "checked", "Checked"),
];

/// How a lone radio is labelled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Labelling {
    After,
    Below,
    /// No visible label: the circle and its margins alone.
    None,
}

const LABELLINGS: &[(Labelling, &str, &str)] = &[
    (Labelling::After, "label-after", "Label after"),
    (Labelling::Below, "label-below", "Label below"),
    (Labelling::None, "no-label", "No label"),
];

const LAYOUTS: &[(RadioGroupLayout, &str, &str)] = &[
    (RadioGroupLayout::Vertical, "vertical", "Vertical"),
    (RadioGroupLayout::Horizontal, "horizontal", "Horizontal"),
    (
        RadioGroupLayout::HorizontalStacked,
        "horizontal-stacked",
        "Horizontal, stacked",
    ),
];

/// The states a group is published in.
const GROUP_STATES: &[State] = &[State::Rest, State::Disabled];

/// The radios of a group specimen: the id of each, which is the reference's
/// name for it as a part of the case, and its label.
const ITEMS: &[(&str, &str)] = &[("item1", "First"), ("item2", "Second"), ("item3", "Third")];

/// The radio of a group specimen that is checked, counted from zero.
const GROUP_CHOICE: usize = 1;

/// The states a radio with a second line is published in: the line takes
/// the label's colour, which the plain radios show in every state.
const SUBTEXT_STATES: &[State] = &[State::Rest, State::Disabled];

/// Where the label of a radio with a second line is.
const SUBTEXT_LABELLINGS: &[Labelling] = &[Labelling::After, Labelling::Below];

/// The second line of a lone radio's label.
const SUBTEXT: &str = "A second line of text";

/// The radios of the group whose labels have a second line: the id, the
/// label and the second line of each.
const SUBTEXT_ITEMS: &[(&str, &str, &str)] = &[
    ("item1", "First", "The first of two choices"),
    ("item2", "Second", "The other one"),
];

/// The label of the field the required group is in, and the group's name.
const REQUIRED_LABEL: &str = "Choice";

/// The width of the box the reference renders the required group's field in.
const REQUIRED_WIDTH: f32 = 280.;

/// One radio specimen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Spec {
    /// A radio alone.
    Radio {
        checked: bool,
        labelling: Labelling,
        state: State,
    },
    /// A group of three radios with the second checked.
    Group {
        layout: RadioGroupLayout,
        state: State,
    },
    /// A radio alone whose label has a second line, as Fluent's
    /// LabelSubtext story composes it.
    Subtext {
        checked: bool,
        labelling: Labelling,
        state: State,
    },
    /// A group of two radios whose labels have a second line, the second
    /// checked.
    GroupSubtext,
    /// Fluent's Required story: a required group of three radios, the
    /// second checked, in a required field.
    GroupRequired,
}

impl Spec {
    fn state(self) -> State {
        match self {
            Self::Radio { state, .. } | Self::Group { state, .. } | Self::Subtext { state, .. } => {
                state
            }
            Self::GroupSubtext | Self::GroupRequired => State::Rest,
        }
    }

    fn case(self) -> Case {
        let state = self.state();
        let variant: &[&str] = match self {
            Self::Radio {
                checked, labelling, ..
            } => &[value_segment(checked), labelling_segment(labelling)],
            Self::Group { layout, .. } => &["group", layout_segment(layout)],
            Self::Subtext {
                checked, labelling, ..
            } => &[
                "subtext",
                value_segment(checked),
                labelling_segment(labelling),
            ],
            Self::GroupSubtext => &["group", "subtext"],
            Self::GroupRequired => &["group", "required"],
        };
        let mut segments = vec![PAGE.slug];
        segments.extend_from_slice(variant);
        segments.push(state.segment());
        Case::new(&segments, state, state.support())
    }
}

fn value_segment(checked: bool) -> &'static str {
    VALUES
        .iter()
        .find(|(candidate, _, _)| *candidate == checked)
        .map_or("unchecked", |(_, segment, _)| segment)
}

fn labelling_segment(labelling: Labelling) -> &'static str {
    LABELLINGS
        .iter()
        .find(|(candidate, _, _)| *candidate == labelling)
        .map_or("label-after", |(_, segment, _)| segment)
}

fn layout_segment(layout: RadioGroupLayout) -> &'static str {
    LAYOUTS
        .iter()
        .find(|(candidate, _, _)| *candidate == layout)
        .map_or("vertical", |(_, segment, _)| segment)
}

fn specs() -> impl Iterator<Item = Spec> {
    let radios = VALUES.iter().flat_map(|(checked, _, _)| {
        LABELLINGS.iter().flat_map(move |(labelling, _, _)| {
            State::CONTROL.iter().map(move |state| Spec::Radio {
                checked: *checked,
                labelling: *labelling,
                state: *state,
            })
        })
    });
    let groups = LAYOUTS.iter().flat_map(|(layout, _, _)| {
        GROUP_STATES.iter().map(move |state| Spec::Group {
            layout: *layout,
            state: *state,
        })
    });
    let subtexts = VALUES.iter().flat_map(|(checked, _, _)| {
        SUBTEXT_LABELLINGS.iter().flat_map(move |labelling| {
            SUBTEXT_STATES.iter().map(move |state| Spec::Subtext {
                checked: *checked,
                labelling: *labelling,
                state: *state,
            })
        })
    });
    radios
        .chain(groups)
        .chain(subtexts)
        .chain([Spec::GroupSubtext, Spec::GroupRequired])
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
    cx.new(|_| RadioPage::new(Some((spec, handle)))).into()
}

fn isolate(case: &Case, window: &mut Window, cx: &mut App) -> Option<Isolation> {
    let spec = find(case).filter(|_| case.is_supported())?;
    let keyboard_focus = spec.state() == State::Focus;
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
struct RadioPage {
    isolated: Option<(Spec, FocusHandle)>,
    /// Where the full page is scrolled to.
    scroll: ScrollHandle,
}

impl RadioPage {
    fn new(isolated: Option<(Spec, FocusHandle)>) -> Self {
        Self {
            isolated,
            scroll: ScrollHandle::new(),
        }
    }
}

fn specimen(spec: Spec, focus: Option<&FocusHandle>) -> AnyElement {
    let id = spec.case().element_id();
    let disabled = spec.state().is_disabled();
    match spec {
        Spec::Radio {
            checked, labelling, ..
        } => {
            let radio = Radio::new(id).checked(checked).disabled(disabled);
            let radio = match labelling {
                Labelling::After => radio.label("Radio"),
                Labelling::Below => radio
                    .label("Radio")
                    .with_label_position(RadioLabelPosition::Below),
                // The reference's bare radio is named the same way, by
                // `aria-label`.
                Labelling::None => radio.accessibility_label("Radio"),
            };
            match focus {
                Some(handle) => radio.track_focus(handle),
                None => radio,
            }
            .into_any_element()
        }
        Spec::Group { layout, .. } => RadioGroup::new(id)
            .accessibility_label("Position")
            .with_layout(layout)
            .radios(
                ITEMS
                    .iter()
                    .map(|(id, label)| Radio::new(*id).label(*label)),
            )
            .selected_index(GROUP_CHOICE)
            .disabled(disabled)
            .into_any_element(),
        Spec::Subtext {
            checked, labelling, ..
        } => {
            let radio = Radio::new(id)
                .label("Radio")
                .subtext(SUBTEXT)
                .checked(checked)
                .disabled(disabled)
                .with_label_position(match labelling {
                    Labelling::Below => RadioLabelPosition::Below,
                    Labelling::After | Labelling::None => RadioLabelPosition::After,
                });
            match focus {
                Some(handle) => radio.track_focus(handle),
                None => radio,
            }
            .into_any_element()
        }
        Spec::GroupSubtext => RadioGroup::new(id)
            .accessibility_label("Position")
            .radios(
                SUBTEXT_ITEMS
                    .iter()
                    .map(|(id, label, subtext)| Radio::new(*id).label(*label).subtext(*subtext)),
            )
            .selected_index(GROUP_CHOICE)
            .into_any_element(),
        // The mark is the field's label's; the group says it is required
        // and draws nothing for it.
        Spec::GroupRequired => {
            let field = Field::new(id, REQUIRED_LABEL)
                .required(true)
                .w(px(REQUIRED_WIDTH));
            let group = RadioGroup::new("group")
                .accessibility_label(field.accessible_name())
                .required(true)
                .radios(
                    ITEMS
                        .iter()
                        .map(|(id, label)| Radio::new(*id).label(*label)),
                )
                .selected_index(GROUP_CHOICE);
            field.child(group).into_any_element()
        }
    }
}

impl Render for RadioPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some((spec, handle)) = &self.isolated {
            return specimen(*spec, Some(handle));
        }

        let columns: Vec<&'static str> = LABELLINGS.iter().map(|(_, _, title)| *title).collect();
        let values = VALUES.iter().map(|(checked, _, title)| {
            let rows = specimen::state_rows(State::CONTROL)
                .map(|state| {
                    let cells = LABELLINGS
                        .iter()
                        .map(|(labelling, _, _)| {
                            let spec = Spec::Radio {
                                checked: *checked,
                                labelling: *labelling,
                                state,
                            };
                            specimen(spec, None)
                        })
                        .collect();
                    Row::for_state(state, true, cells)
                })
                .collect();
            specimen::states(*title, specimen::matrix(&columns, rows, Lane::Rems(8.)))
        });

        let layouts: Vec<&'static str> = LAYOUTS.iter().map(|(_, _, title)| *title).collect();
        let rows = GROUP_STATES
            .iter()
            .map(|state| {
                let cells = LAYOUTS
                    .iter()
                    .map(|(layout, _, _)| {
                        let spec = Spec::Group {
                            layout: *layout,
                            state: *state,
                        };
                        specimen(spec, None)
                    })
                    .collect();
                Row::for_state(*state, true, cells)
            })
            .collect();
        let group = specimen::states("Group", specimen::matrix(&layouts, rows, Lane::Rems(17.)));

        let subtext_columns: Vec<&'static str> = VALUES
            .iter()
            .flat_map(|(_, _, value)| {
                SUBTEXT_LABELLINGS
                    .iter()
                    .map(move |labelling| match (*value, labelling) {
                        ("Unchecked", Labelling::Below) => "Unchecked, label below",
                        ("Unchecked", _) => "Unchecked, label after",
                        (_, Labelling::Below) => "Checked, label below",
                        _ => "Checked, label after",
                    })
            })
            .collect();
        let rows = SUBTEXT_STATES
            .iter()
            .map(|state| {
                let cells = VALUES
                    .iter()
                    .flat_map(|(checked, _, _)| {
                        SUBTEXT_LABELLINGS.iter().map(move |labelling| {
                            let spec = Spec::Subtext {
                                checked: *checked,
                                labelling: *labelling,
                                state: *state,
                            };
                            specimen(spec, None)
                        })
                    })
                    .collect();
                Row::for_state(*state, true, cells)
            })
            .collect();
        let subtext = specimen::states(
            "Second line",
            specimen::matrix(&subtext_columns, rows, Lane::Rems(12.)),
        );

        let composed = specimen::states(
            "Group, with second lines and required",
            specimen::matrix(
                &["Second lines", "Required, in a field"],
                vec![Row::for_state(
                    State::Rest,
                    true,
                    vec![
                        specimen(Spec::GroupSubtext, None),
                        specimen(Spec::GroupRequired, None),
                    ],
                )],
                Lane::Rems(19.),
            ),
        );

        let header = specimen::page_header(
            PAGE.label,
            "Use a radio group when people need to compare visible options and choose just one.",
        )
        .examples([
            example!(lead, radio::lead(window, cx)),
            example!("In a row", radio::horizontal(window, cx)),
            example!("Disabled", radio::disabled(window, cx)),
        ]);
        specimen::component_page(
            &self.scroll,
            header,
            values.chain([group, subtext, composed]),
        )
        .into_any_element()
    }
}
