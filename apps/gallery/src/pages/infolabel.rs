//! The InfoLabel page.

use std::collections::HashMap;

use gpui_fluent_ui::component::layout::Space;
use gpui_fluent_ui::component::{Field, InfoLabel, Input, InputState, Sizable as _};
use gpui_fluent_ui::{
    AnyElement, AnyView, App, AppContext as _, Axis, Context, Div, ElementId, Entity, IntoElement,
    ParentElement, Pixels, Render, ScrollHandle, SharedString, Styled, Window, div, px,
};

use super::{Frame, Group, Isolation, Page};
use crate::case::{Case, Size, State, Support};
use crate::example;
use crate::specimen::{self, Lane, Row};

pub static PAGE: Page = Page {
    slug: "infolabel",
    label: "Info label",
    group: Group::Inputs,
    cases,
    open: |window, cx| -> AnyView {
        cx.new(|cx| InfoLabelPage::new(specs().collect(), false, window, cx))
            .into()
    },
    specimen: |case, window, cx| Some(isolated(find(case)?, window, cx)),
    isolate,
};

/// The element id of the info label of a specimen shown alone. A field's is
/// the field's own.
pub const ROOT: &str = "infolabel/specimen";

/// The text every label reads.
const LABEL: &str = "Paper size";

/// The value every field's input holds.
const VALUE: &str = "A4";

/// What a surface says, with the name segment: one line, and a text longer
/// than the surface's maximum width.
const TEXTS: &[(&str, &str)] = &[
    ("short", "Used for every page."),
    (
        "long",
        "Used for every page of the document and for each page that is added to it later.",
    ),
];

/// What every label's surface says but a surface case's own.
const INFO: &str = TEXTS[0].1;

/// Whether the label carries the required marker, with the name segment.
const CONTENTS: &[(bool, &str)] = &[(false, "plain"), (true, "required")];

/// The states of the info button, in the reference's order. `open` is the
/// button at rest with its surface open.
const BUTTON_STATES: &[(State, &str)] = &[
    (State::Rest, "rest"),
    (State::Hover, "hover"),
    (State::Pressed, "pressed"),
    (State::Focus, "focus"),
    (State::Rest, OPEN),
];

/// The name segment of the case whose surface is open.
const OPEN: &str = "open";

const ORIENTATIONS: &[(Axis, &str, &str, &[Size])] = &[
    (Axis::Vertical, "vertical", "Vertical", Size::ALL),
    (
        Axis::Horizontal,
        "horizontal",
        "Horizontal",
        &[Size::MEDIUM],
    ),
];

/// The box an open specimen is laid out in, with the label at its bottom:
/// room above for the surface. The reference's `Stage`.
const OPEN_STAGE: (Pixels, Pixels) = (px(260.), px(96.));

/// The padding of the box a surface case is laid out in, which keeps the
/// surface's shadow inside it.
const SURFACE_STAGE_PADDING: Pixels = Space::Xxl.pixels();

/// The box a surface case is laid out in: 420px wide, and tall enough for
/// three lines of a large label's surface.
fn surface_stage(size: Size) -> (Pixels, Pixels) {
    let height = if size == Size::LARGE { 176. } else { 150. };
    (px(420.), px(height))
}

/// The width of the box the reference sets a field in, by orientation.
fn box_width(orientation: Axis) -> f32 {
    match orientation {
        Axis::Vertical => 320.,
        Axis::Horizontal => 480.,
    }
}

/// What a case is, which is how its specimen is laid out and what the
/// reference crops of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    /// The label and its button, the button in a state the pointer or the
    /// keyboard puts it in.
    Label,
    /// The same with the surface open above it. The case is still the
    /// label.
    Open,
    /// The open surface, with the label and the button outside it.
    Surface,
    /// A field whose label has an info button.
    Field,
}

impl Form {
    /// What the case named `name` is.
    pub fn of(name: &str) -> Option<Form> {
        let segments: Vec<&str> = name.split('/').collect();
        match segments.as_slice() {
            [_, "field", ..] => Some(Form::Field),
            [_, _, "surface", _] => Some(Form::Surface),
            [_, _, _, OPEN] => Some(Form::Open),
            [_, _, _, _] => Some(Form::Label),
            _ => None,
        }
    }
}

/// One specimen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Spec {
    /// The label and its button in one state.
    Label {
        size: Size,
        required: bool,
        content: &'static str,
        state: State,
        segment: &'static str,
    },
    /// The open surface of a plain label.
    Surface {
        size: Size,
        text: &'static str,
        segment: &'static str,
    },
    /// A field around an input.
    Field {
        orientation: Axis,
        orientation_segment: &'static str,
        size: Size,
        required: bool,
        content: &'static str,
    },
}

impl Spec {
    /// The case's name is its reference name, segment for segment.
    fn case(self) -> Case {
        match self {
            Spec::Label {
                size,
                content,
                state,
                segment,
                ..
            } => Case::new(
                &[PAGE.slug, size.segment, content, segment],
                state,
                state.support(),
            ),
            Spec::Surface { size, segment, .. } => Case::new(
                &[PAGE.slug, size.segment, "surface", segment],
                State::Rest,
                Support::Supported,
            ),
            Spec::Field {
                orientation_segment,
                size,
                content,
                ..
            } => Case::new(
                &[
                    PAGE.slug,
                    "field",
                    orientation_segment,
                    size.segment,
                    content,
                ],
                State::Rest,
                Support::Supported,
            ),
        }
    }

    fn is_open(self) -> bool {
        matches!(self, Spec::Label { segment: OPEN, .. })
    }
}

/// The label specimens of one size, in the reference's order.
fn labels(size: Size) -> impl Iterator<Item = Spec> {
    CONTENTS.iter().flat_map(move |(required, content)| {
        BUTTON_STATES
            .iter()
            .map(move |(state, segment)| Spec::Label {
                size,
                required: *required,
                content,
                state: *state,
                segment,
            })
    })
}

/// The surface specimens of one size.
fn surfaces(size: Size) -> impl Iterator<Item = Spec> {
    TEXTS.iter().map(move |(segment, text)| Spec::Surface {
        size,
        text,
        segment,
    })
}

/// The field specimens.
fn fields() -> impl Iterator<Item = Spec> {
    ORIENTATIONS
        .iter()
        .flat_map(|(orientation, orientation_segment, _, sizes)| {
            sizes.iter().flat_map(move |size| {
                CONTENTS.iter().map(move |(required, content)| Spec::Field {
                    orientation: *orientation,
                    orientation_segment,
                    size: *size,
                    required: *required,
                    content,
                })
            })
        })
}

/// Every specimen, in the order of `reference/cases/infolabel.md`.
fn specs() -> impl Iterator<Item = Spec> {
    Size::ALL
        .iter()
        .flat_map(|size| labels(*size).chain(surfaces(*size)))
        .chain(fields())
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
    cx.new(|cx| InfoLabelPage::new(vec![spec], true, window, cx))
        .into()
}

fn isolate(case: &Case, window: &mut Window, cx: &mut App) -> Option<Isolation> {
    let spec = find(case).filter(|_| case.is_supported())?;
    let keyboard_focus = case.state() == State::Focus;
    if keyboard_focus {
        // The info button owns its focus handle.
        super::focus_first_tab_stop(window);
    }
    Some(Isolation {
        view: isolated(spec, window, cx),
        frame: Frame::Fit,
        keyboard_focus,
    })
}

/// Every info label specimen, or one of them, with the editor state each
/// field retains.
struct InfoLabelPage {
    /// One retained editor per field specimen, keyed by case name.
    states: HashMap<SharedString, Entity<InputState>>,
    /// The one specimen an isolated page shows.
    isolated: Option<Spec>,
    /// Where the full page is scrolled to.
    scroll: ScrollHandle,
}

/// The info label of a label or surface specimen, under `id`, as its name
/// says and no more: what holds it open or shut is the caller's.
fn info_label(spec: Spec, id: ElementId) -> InfoLabel {
    match spec {
        Spec::Label { size, required, .. } => InfoLabel::new(id, LABEL)
            .info(INFO)
            .with_size(size.tier)
            .required(required),
        Spec::Surface { size, text, .. } => {
            InfoLabel::new(id, LABEL).info(text).with_size(size.tier)
        }
        Spec::Field { .. } => InfoLabel::new(id, LABEL),
    }
}

/// A box of the reference's `Stage` with what is in it at the bottom, at
/// the start.
fn stage((width, height): (Pixels, Pixels)) -> Div {
    div().flex().flex_none().items_end().w(width).h(height)
}

impl InfoLabelPage {
    fn new(specs: Vec<Spec>, alone: bool, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let states = specs
            .iter()
            .filter(|spec| matches!(spec, Spec::Field { .. }))
            .map(|spec| {
                let state = cx.new(|cx| InputState::new(window, cx).default_value(VALUE));
                (spec.case().name().clone(), state)
            })
            .collect();
        Self {
            states,
            isolated: alone.then(|| specs[0]),
            scroll: ScrollHandle::new(),
        }
    }

    /// The field of one case, in the reference's box.
    fn field(&self, spec: Spec) -> AnyElement {
        let Spec::Field {
            orientation,
            size,
            required,
            ..
        } = spec
        else {
            return specimen::empty_cell();
        };
        let case = spec.case();
        let Some(state) = self.states.get(case.name()) else {
            return specimen::empty_cell();
        };
        Field::new(case.element_id(), LABEL)
            .info(INFO)
            .control(Input::new(state))
            .axis(orientation)
            .with_size(size.tier)
            .required(required)
            .w(px(box_width(orientation)))
            .into_any_element()
    }

    /// The specimen of a case as the page shows it: live, its surface
    /// opened by its button.
    fn live(&self, spec: Spec) -> AnyElement {
        match spec {
            Spec::Field { .. } => self.field(spec),
            _ => info_label(spec, spec.case().element_id()).into_any_element(),
        }
    }

    /// The specimen of a case alone, as the reference lays it out.
    fn alone(&self, spec: Spec) -> AnyElement {
        match spec {
            Spec::Field { .. } => self.field(spec),
            Spec::Surface { size, .. } => stage(surface_stage(size))
                .p(SURFACE_STAGE_PADDING)
                .child(info_label(spec, ROOT.into()).open(true))
                .into_any_element(),
            Spec::Label { .. } if spec.is_open() => stage(OPEN_STAGE)
                .child(info_label(spec, ROOT.into()).open(true))
                .into_any_element(),
            // The reference forces the button's states and opens nothing.
            // Here a press is a real one, and Base opens a popover on the
            // press, so the case holds the surface shut to show the button
            // as it is while it is held.
            Spec::Label {
                state: State::Pressed,
                ..
            } => info_label(spec, ROOT.into()).open(false).into_any_element(),
            Spec::Label { .. } => info_label(spec, ROOT.into()).into_any_element(),
        }
    }
}

impl Render for InfoLabelPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(spec) = self.isolated {
            return self.alone(spec);
        }

        let content_columns: Vec<&'static str> =
            CONTENTS.iter().map(|(_, content)| *content).collect();
        let size_columns: Vec<&'static str> = Size::ALL.iter().map(|size| size.label).collect();

        let sizes = Size::ALL.iter().map(|size| {
            // Hover and pressed are one live specimen, as on every page.
            let rows = BUTTON_STATES
                .iter()
                .filter(|(state, _)| *state != State::Pressed)
                .map(|(state, segment)| {
                    let cells = labels(*size)
                        .filter(
                            |spec| matches!(spec, Spec::Label { segment: of, .. } if of == segment),
                        )
                        .map(|spec| self.live(spec))
                        .collect();
                    match *segment {
                        OPEN => Row::new("Open: press it", cells),
                        _ => Row::for_state(*state, true, cells),
                    }
                })
                .collect();
            specimen::states(
                size.label,
                specimen::matrix(&content_columns, rows, Lane::Rems(10.)),
            )
        });

        let surface_rows = TEXTS
            .iter()
            .map(|(segment, _)| {
                let cells = Size::ALL
                    .iter()
                    .flat_map(|size| surfaces(*size))
                    .filter(
                        |spec| matches!(spec, Spec::Surface { segment: of, .. } if of == segment),
                    )
                    .map(|spec| self.live(spec))
                    .collect();
                Row::new(segment, cells)
            })
            .collect();
        let surface = specimen::states(
            "Surface",
            specimen::matrix(&size_columns, surface_rows, Lane::Rems(10.)),
        );

        let in_fields = ORIENTATIONS.iter().map(|(orientation, _, title, sizes)| {
            let columns: Vec<&'static str> = sizes.iter().map(|size| size.label).collect();
            let rows = CONTENTS
                .iter()
                .map(|(_, content)| {
                    let cells = fields()
                        .filter(|spec| {
                            matches!(
                                spec,
                                Spec::Field { orientation: axis, content: of, .. }
                                    if axis == orientation && of == content
                            )
                        })
                        .map(|spec| self.live(spec))
                        .collect();
                    Row::new(content, cells)
                })
                .collect();
            // Room for the reference's box: 320px, or 480px.
            let lane = match orientation {
                Axis::Vertical => Lane::Rems(20.5),
                Axis::Horizontal => Lane::Rems(30.5),
            };
            specimen::states(
                format!("In a field · {title}"),
                specimen::matrix(&columns, rows, lane),
            )
        });

        let groups: Vec<specimen::StateGroup> = sizes
            .chain(std::iter::once(surface))
            .chain(in_fields)
            .collect();

        let header = specimen::page_header(
            PAGE.label,
            "Put optional guidance next to a label so people can open it as needed.",
        )
        .examples([
            example!(lead, infolabel::lead(window, cx)),
            example!("With a link", infolabel::with_a_link()),
            example!("Size", infolabel::sizes()),
        ]);
        specimen::component_page(&self.scroll, header, groups).into_any_element()
    }
}
