//! The Field page.

use std::collections::HashMap;

use gpui_fluent_ui::component::layout::Space;
use gpui_fluent_ui::component::{
    Checkbox, Combobox, ComboboxState, Field, FieldValidationState, Input, InputState,
    ListboxOption, Radio, RadioGroup, Sizable as _, Slider, SliderState, SpinButton, Switch,
    Textarea, TextareaState,
};
use gpui_fluent_ui::{
    AnyElement, AnyView, App, AppContext as _, Axis, Context, Entity, IntoElement, ParentElement,
    Render, ScrollHandle, SharedString, Styled, Window, div, px,
};

use super::{Frame, Group, Isolation, Page};
use crate::case::{Case, Size, State, Support};
use crate::example;
use crate::layout;
use crate::specimen::{self, Lane, Row};

pub static PAGE: Page = Page {
    slug: "field",
    label: "Field",
    group: Group::Inputs,
    cases,
    open: |window, cx| -> AnyView {
        cx.new(|cx| FieldPage::new(specs().collect(), false, window, cx))
            .into()
    },
    specimen: |case, window, cx| Some(isolated(find(case)?, window, cx)),
    isolate,
};

/// The label every case has.
const LABEL: &str = "Field label";

/// The value every case's input holds.
const VALUE: &str = "Value text";

const ORIENTATIONS: &[(Axis, &str, &str)] = &[
    (Axis::Vertical, "vertical", "Vertical"),
    (Axis::Horizontal, "horizontal", "Horizontal"),
];

/// The width of the box the reference sets a field in, by orientation.
fn box_width(orientation: Axis) -> f32 {
    match orientation {
        Axis::Vertical => 320.,
        Axis::Horizontal => 480.,
    }
}

/// What a field holds besides its label and its input, as the last segment
/// of a name spells it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Content {
    segment: &'static str,
    required: bool,
    validation: Option<(FieldValidationState, &'static str)>,
    hint: bool,
}

const fn content(
    segment: &'static str,
    required: bool,
    validation: Option<(FieldValidationState, &'static str)>,
    hint: bool,
) -> Content {
    Content {
        segment,
        required,
        validation,
        hint,
    }
}

const ERROR: Option<(FieldValidationState, &str)> =
    Some((FieldValidationState::Error, "Error message"));

/// The contents of `reference/src/sections/field.jsx`, in its order.
const CONTENTS: &[Content] = &[
    content("plain", false, None, false),
    content("required", true, None, false),
    content("hint", false, None, true),
    content("error", false, ERROR, false),
    content(
        "warning",
        false,
        Some((FieldValidationState::Warning, "Warning message")),
        false,
    ),
    content(
        "success",
        false,
        Some((FieldValidationState::Success, "Success message")),
        false,
    ),
    content(
        "none",
        false,
        Some((FieldValidationState::None, "Neutral message")),
        false,
    ),
    content("error-hint", false, ERROR, true),
    content("required-error-hint", true, ERROR, true),
];

/// The hint of every case that has one.
const HINT: &str = "Hint text";

/// A field of Fluent's ComponentExamples story: the control it is around.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Example {
    Input,
    Textarea,
    Combobox,
    SpinButton,
    Checkbox,
    Slider,
    Switch,
    RadioGroup,
}

impl Example {
    /// The story's fields, in its order.
    const ALL: &'static [Example] = &[
        Example::Input,
        Example::Textarea,
        Example::Combobox,
        Example::SpinButton,
        Example::Checkbox,
        Example::Slider,
        Example::Switch,
        Example::RadioGroup,
    ];

    fn segment(self) -> &'static str {
        match self {
            Self::Input => "input",
            Self::Textarea => "textarea",
            Self::Combobox => "combobox",
            Self::SpinButton => "spinbutton",
            Self::Checkbox => "checkbox",
            Self::Slider => "slider",
            Self::Switch => "switch",
            Self::RadioGroup => "radiogroup",
        }
    }

    /// The field's label, which is the control's name in the story. The
    /// checkbox has its own label and its field none.
    fn label(self) -> &'static str {
        match self {
            Self::Input => "Input",
            Self::Textarea => "Textarea",
            Self::Combobox => "Combobox",
            Self::SpinButton => "SpinButton",
            Self::Checkbox => "",
            Self::Slider => "Slider",
            Self::Switch => "Switch",
            Self::RadioGroup => "RadioGroup",
        }
    }
}

/// The id of the control of an example whose control is a child of the
/// field, which is how the comparison finds its own box.
pub const EXAMPLE_CONTROL: &str = "field-example-control";

/// The hint of the story's checkbox field.
const CHECKBOX_HINT: &str = "Checkboxes use their own label instead of the Field label.";

/// One field specimen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Spec {
    orientation: Axis,
    orientation_segment: &'static str,
    size: Size,
    content: Content,
    /// The field of the ComponentExamples story this is, in place of the
    /// field around an input.
    example: Option<Example>,
}

impl Spec {
    /// A field of the ComponentExamples story: vertical and medium.
    fn example(example: Example) -> Self {
        Self {
            orientation: Axis::Vertical,
            orientation_segment: "vertical",
            size: Size::MEDIUM,
            content: CONTENTS[0],
            example: Some(example),
        }
    }

    /// The case's name is its reference name, segment for segment. A field
    /// has no states of its own, so every case is at rest.
    fn case(self) -> Case {
        if let Some(example) = self.example {
            return Case::new(
                &[PAGE.slug, "component-examples", example.segment()],
                State::Rest,
                Support::Supported,
            );
        }
        Case::new(
            &[
                PAGE.slug,
                self.orientation_segment,
                self.size.segment,
                self.content.segment,
            ],
            State::Rest,
            Support::Supported,
        )
    }
}

/// Every specimen, in the order of `reference/cases/field.md`.
fn specs() -> impl Iterator<Item = Spec> {
    ORIENTATIONS
        .iter()
        .flat_map(|(orientation, orientation_segment, _)| {
            Size::ALL.iter().flat_map(move |size| {
                CONTENTS.iter().map(move |content| Spec {
                    orientation: *orientation,
                    orientation_segment,
                    size: *size,
                    content: *content,
                    example: None,
                })
            })
        })
        .chain(Example::ALL.iter().map(|example| Spec::example(*example)))
}

fn cases() -> Vec<Case> {
    specs().map(Spec::case).collect()
}

/// The specimen a case names.
fn find(case: &Case) -> Option<Spec> {
    specs().find(|spec| spec.case() == *case)
}

/// One specimen alone.
fn isolated(spec: Spec, window: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|cx| FieldPage::new(vec![spec], true, window, cx))
        .into()
}

fn isolate(case: &Case, window: &mut Window, cx: &mut App) -> Option<Isolation> {
    let spec = find(case).filter(|_| case.is_supported())?;
    Some(Isolation {
        view: isolated(spec, window, cx),
        frame: Frame::Fit,
        keyboard_focus: false,
    })
}

/// Every field specimen, or one of them, with the editor state each retains.
struct FieldPage {
    /// One retained editor per specimen, keyed by case name.
    states: HashMap<SharedString, Entity<InputState>>,
    /// The states of the ComponentExamples controls that have one.
    textarea: Entity<TextareaState>,
    combobox: Entity<ComboboxState>,
    slider: Entity<SliderState>,
    /// The one specimen an isolated page shows.
    isolated: Option<Spec>,
    /// Where the full page is scrolled to.
    scroll: ScrollHandle,
}

impl FieldPage {
    fn new(specs: Vec<Spec>, alone: bool, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let states = specs
            .iter()
            .map(|spec| {
                let state = cx.new(|cx| {
                    let state = InputState::new(window, cx);
                    // The story's controls are empty, and its spin button
                    // shows the 0 Fluent's starts at.
                    match spec.example {
                        Some(Example::SpinButton) => state.default_value("0"),
                        Some(_) => state,
                        None => state.default_value(VALUE),
                    }
                });
                (spec.case().name().clone(), state)
            })
            .collect();
        Self {
            states,
            textarea: cx.new(|cx| TextareaState::new(window, cx)),
            combobox: cx.new(|cx| ComboboxState::new(window, cx)),
            // Fluent's slider runs from 0 to 100, and the story's is at 25.
            slider: cx.new(|_| SliderState::new().min(0.).max(100.).default_value(25.)),
            isolated: alone.then(|| specs[0]),
            scroll: ScrollHandle::new(),
        }
    }

    /// The field of one case, built from the values its name carries, in the
    /// reference's box.
    fn specimen(&self, spec: Spec) -> AnyElement {
        let case = spec.case();
        let Some(state) = self.states.get(case.name()) else {
            return specimen::empty_cell();
        };
        if let Some(example) = spec.example {
            return self.example(example, &case, state);
        }
        let field = Field::new(case.element_id(), LABEL)
            .control(Input::new(state))
            .axis(spec.orientation)
            .with_size(spec.size.tier)
            .required(spec.content.required)
            .w(px(box_width(spec.orientation)));
        let field = match spec.content.validation {
            Some((validation, message)) => field.with_validation(validation, message),
            None => field,
        };
        match spec.content.hint {
            true => field.hint(HINT),
            false => field,
        }
        .into_any_element()
    }
}

impl FieldPage {
    /// A field of Fluent's ComponentExamples story, in the 320px box of the
    /// vertical cases. `state` is the editor of the two controls that are
    /// over one.
    fn example(&self, example: Example, case: &Case, state: &Entity<InputState>) -> AnyElement {
        let field = Field::new(case.element_id(), example.label()).w(px(box_width(Axis::Vertical)));
        // A control the field does not set up is named from the field.
        let name = field.accessible_name();
        match example {
            Example::Input => field.control(Input::new(state)),
            Example::Textarea => field.control(Textarea::new(&self.textarea)),
            Example::Combobox => field.control(
                Combobox::new("field-example-combobox", &self.combobox).options(
                    ["Option 1", "Option 2", "Option 3"]
                        .map(|option| ListboxOption::new(option, option)),
                ),
            ),
            Example::SpinButton => field.control(SpinButton::new(state)),
            // A field lays a child out as a block, which is as wide as the
            // field. Fluent's checkbox is never wider than its own content
            // (`max-width: fit-content`), so it is set in a row, where it is
            // as wide as its label.
            Example::Checkbox => field.hint(CHECKBOX_HINT).child(
                div()
                    .flex()
                    .child(Checkbox::new(EXAMPLE_CONTROL).label("Checkbox")),
            ),
            // A slider has a width of its own, and Fluent's field stretches
            // it: it is given the field's.
            Example::Slider => {
                field.child(Slider::new(&self.slider).accessibility_label(name).w_full())
            }
            Example::Switch => field.child(Switch::new(EXAMPLE_CONTROL).accessibility_label(name)),
            Example::RadioGroup => field.child(
                RadioGroup::new(EXAMPLE_CONTROL)
                    .accessibility_label(name)
                    .radios([
                        Radio::new("option-1").label("Option 1"),
                        Radio::new("option-2").label("Option 2"),
                        Radio::new("option-3").label("Option 3"),
                    ]),
            ),
        }
        .into_any_element()
    }
}

impl Render for FieldPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(spec) = self.isolated {
            return self.specimen(spec);
        }

        let columns: Vec<&'static str> = Size::ALL.iter().map(|size| size.label).collect();
        let groups = ORIENTATIONS
            .iter()
            .map(|(orientation, orientation_segment, title)| {
                let rows = CONTENTS
                    .iter()
                    .map(|content| {
                        let cells = Size::ALL
                            .iter()
                            .map(|size| {
                                self.specimen(Spec {
                                    orientation: *orientation,
                                    orientation_segment,
                                    size: *size,
                                    content: *content,
                                    example: None,
                                })
                            })
                            .collect();
                        Row::new(content.segment, cells)
                    })
                    .collect();
                // Room for the reference's box: 320px, or 480px.
                let lane = match orientation {
                    Axis::Vertical => Lane::Rems(20.5),
                    Axis::Horizontal => Lane::Rems(30.5),
                };
                specimen::states(*title, specimen::matrix(&columns, rows, lane))
            });

        // The fields of Fluent's ComponentExamples story, one under another.
        let examples = specimen::figure(
            "Around each control",
            gpui_fluent_ui::base::v_flex().gap(Space::L).children(
                Example::ALL
                    .iter()
                    .map(|example| self.specimen(Spec::example(*example))),
            ),
        )
        // Each field is in a box of 320 pixels.
        .fits(layout::CARD_WIDTH);
        let groups = groups.chain([examples]);

        let header = specimen::page_header(
            PAGE.label,
            "Pair a control with its label, a hint and a message explaining how to fix any \
             error.",
        )
        .examples([
            example!(lead, field::lead(window, cx)),
            example!("Label beside the control", field::horizontal(window, cx)),
            example!("Compact controls", field::other_controls(window, cx)),
        ]);
        specimen::component_page(&self.scroll, header, groups).into_any_element()
    }
}
