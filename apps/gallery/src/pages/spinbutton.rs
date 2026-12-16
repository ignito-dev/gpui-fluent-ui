//! The SpinButton page.

use std::collections::HashMap;

use gpui_fluent_ui::base::input::InputState;
use gpui_fluent_ui::component::{Sizable as _, SpinButton, SpinButtonAppearance};
use gpui_fluent_ui::theme::ActiveFluentTheme as _;
use gpui_fluent_ui::{
    AnyElement, AnyView, App, AppContext as _, Context, Entity, Hsla, IntoElement, Render,
    ScrollHandle, SharedString, Window,
};

use super::{Frame, Group, Isolation, Page, on_surface};
use crate::case::{Case, Size, State};
use crate::example;
use crate::specimen::{self, Lane, Row};

pub static PAGE: Page = Page {
    slug: "spinbutton",
    label: "Spin button",
    group: Group::Inputs,
    cases,
    open: |window, cx| -> AnyView {
        cx.new(|cx| SpinButtonPage::new(specs().collect(), Shown::Page, window, cx))
            .into()
    },
    specimen: |case, window, cx| {
        let spec = find(case)?;
        Some(isolated(spec, Shown::Alone, window, cx))
    },
    isolate,
};

const APPEARANCES: &[(SpinButtonAppearance, &str, &str)] = &[
    (SpinButtonAppearance::Outline, "outline", "Outline"),
    (SpinButtonAppearance::Underline, "underline", "Underline"),
    (
        SpinButtonAppearance::FilledDarker,
        "filled-darker",
        "Filled darker",
    ),
    (
        SpinButtonAppearance::FilledLighter,
        "filled-lighter",
        "Filled lighter",
    ),
];

/// Fluent's spin button has no large size.
const SIZES: &[Size] = &[Size::SMALL, Size::MEDIUM];

/// The range every specimen has, and the value it shows: the reference's.
const MIN: f64 = 0.;
const MAX: f64 = 10.;
const VALUE: &str = "5";

/// What a specimen shows, which is the last segment of its name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shows {
    /// The spin button in one of the shared states.
    State(State),
    /// The value failing validation.
    Invalid,
    /// The pointer over a step button, or pressing it. The pointer is on the
    /// frame too.
    Step(Step, State),
    /// The value at a bound, which disables the button that steps past it.
    AtMax,
    AtMin,
}

/// One of the two step buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Increment,
    Decrement,
}

/// What every spin button is shown with, in the reference's order.
const SHOWN: &[(Shows, &str)] = &[
    (Shows::State(State::Rest), "rest"),
    (Shows::State(State::Hover), "hover"),
    (Shows::State(State::Focus), "focus"),
    (Shows::State(State::Disabled), "disabled"),
    (Shows::State(State::Readonly), "readonly"),
    (Shows::Invalid, "invalid"),
    (
        Shows::Step(Step::Increment, State::Hover),
        "increment-hover",
    ),
    (
        Shows::Step(Step::Increment, State::Pressed),
        "increment-pressed",
    ),
    (
        Shows::Step(Step::Decrement, State::Hover),
        "decrement-hover",
    ),
    (
        Shows::Step(Step::Decrement, State::Pressed),
        "decrement-pressed",
    ),
    (Shows::AtMax, "at-max"),
    (Shows::AtMin, "at-min"),
];

impl Shows {
    fn segment(self) -> &'static str {
        SHOWN
            .iter()
            .find(|(shows, _)| *shows == self)
            .map_or("rest", |(_, segment)| segment)
    }

    /// The state the specimen is in. A step button's hover or press is the
    /// pointer's, so its case says so: the comparison suite puts the pointer
    /// on the button, and a real window cannot be made to.
    fn state(self) -> State {
        match self {
            Self::State(state) | Self::Step(_, state) => state,
            Self::Invalid | Self::AtMax | Self::AtMin => State::Rest,
        }
    }

    fn value(self) -> String {
        match self {
            Self::AtMax => format!("{MAX}"),
            Self::AtMin => format!("{MIN}"),
            _ => VALUE.to_string(),
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::State(state) => match state {
                State::Rest => "Rest",
                State::Hover => "Hover",
                State::Focus => "Focus",
                State::Disabled => "Disabled",
                State::Readonly => "Read-only",
                State::Pressed => "Pressed",
            },
            Self::Invalid => "Invalid",
            Self::Step(Step::Increment, State::Hover) => "Increment, hover",
            Self::Step(Step::Increment, _) => "Increment, pressed",
            Self::Step(Step::Decrement, State::Hover) => "Decrement, hover",
            Self::Step(Step::Decrement, _) => "Decrement, pressed",
            Self::AtMax => "At the maximum",
            Self::AtMin => "At the minimum",
        }
    }
}

/// One spin button specimen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Spec {
    appearance: SpinButtonAppearance,
    size: Size,
    shows: Shows,
}

impl Spec {
    fn case(self) -> Case {
        let state = self.shows.state();
        Case::new(
            &[
                PAGE.slug,
                appearance_segment(self.appearance),
                self.size.segment,
                self.shows.segment(),
            ],
            state,
            state.support(),
        )
    }
}

/// How a page of spin button specimens is shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shown {
    /// Every specimen, in the gallery's matrices.
    Page,
    /// One specimen and nothing else.
    Alone,
    /// One specimen and nothing else, focused when it is built if its case is
    /// a focus case.
    AloneFocused,
}

fn appearance_segment(appearance: SpinButtonAppearance) -> &'static str {
    APPEARANCES
        .iter()
        .find(|(candidate, _, _)| *candidate == appearance)
        .map_or("outline", |(_, segment, _)| segment)
}

/// Every specimen, in the reference's order: by appearance, then size, then
/// what it shows.
fn specs() -> impl Iterator<Item = Spec> {
    APPEARANCES.iter().flat_map(|(appearance, _, _)| {
        SIZES.iter().flat_map(move |size| {
            SHOWN.iter().map(move |(shows, _)| Spec {
                appearance: *appearance,
                size: *size,
                shows: *shows,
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
fn isolated(spec: Spec, shown: Shown, window: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|cx| SpinButtonPage::new(vec![spec], shown, window, cx))
        .into()
}

fn isolate(case: &Case, window: &mut Window, cx: &mut App) -> Option<Isolation> {
    let spec = find(case).filter(|_| case.is_supported())?;
    Some(Isolation {
        view: isolated(spec, Shown::AloneFocused, window, cx),
        frame: Frame::Fit,
        keyboard_focus: spec.shows.state() == State::Focus,
    })
}

/// Every spin button specimen, or one of them, with the editor state each
/// retains.
struct SpinButtonPage {
    /// One retained editor per specimen, keyed by case name.
    states: HashMap<SharedString, Entity<InputState>>,
    /// The one specimen an isolated page shows.
    isolated: Option<Spec>,
    /// Where the full page is scrolled to.
    scroll: ScrollHandle,
}

impl SpinButtonPage {
    fn new(specs: Vec<Spec>, shown: Shown, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let states = specs
            .iter()
            .map(|spec| {
                let value = spec.shows.value();
                let state = cx.new(|cx| InputState::new(window, cx).default_value(value));
                state.update(cx, |state, cx| match spec.shows {
                    Shows::State(State::Disabled) => state.set_disabled(true, cx),
                    Shows::State(State::Readonly) => state.set_readonly(true, cx),
                    // Only a specimen shown alone in a real window takes focus
                    // when it is built: the page must not steal it from the
                    // navigation, and the comparison suite tabs to it.
                    Shows::State(State::Focus) if shown == Shown::AloneFocused => {
                        state.focus(window, cx)
                    }
                    _ => {}
                });
                (spec.case().name().clone(), state)
            })
            .collect();
        Self {
            states,
            isolated: (shown != Shown::Page).then(|| specs[0]),
            scroll: ScrollHandle::new(),
        }
    }

    fn specimen(&self, spec: Spec, surface: Hsla) -> AnyElement {
        let case = spec.case();
        let Some(state) = self.states.get(case.name()) else {
            return specimen::empty_cell();
        };
        let control = SpinButton::new(state)
            .with_appearance(spec.appearance)
            .with_size(spec.size.tier)
            .min(MIN)
            .max(MAX)
            .invalid(spec.shows == Shows::Invalid)
            .accessibility_label(case.name().clone());
        // A filled-lighter field has the page's own fill: it is shown on
        // Background 3, as Fluent's Appearance story shows it.
        if spec.appearance == SpinButtonAppearance::FilledLighter {
            on_surface(&case, control, surface)
        } else {
            control.into_any_element()
        }
    }
}

impl Render for SpinButtonPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let surface = cx.fluent().colors.neutral_background_3;
        if let Some(spec) = self.isolated {
            return self.specimen(spec, surface);
        }

        let sizes: Vec<&'static str> = SIZES.iter().map(|size| size.label).collect();

        // One group per appearance: a row per state, a column per size.
        let groups = APPEARANCES.iter().map(|(appearance, _, label)| {
            let rows = SHOWN
                .iter()
                .map(|(shows, _)| {
                    let cells = SIZES
                        .iter()
                        .map(|size| {
                            self.specimen(
                                Spec {
                                    appearance: *appearance,
                                    size: *size,
                                    shows: *shows,
                                },
                                surface,
                            )
                        })
                        .collect();
                    match shows {
                        Shows::State(state) => Row::for_state(*state, false, cells),
                        _ => Row::new(shows.label(), cells),
                    }
                })
                .collect();
            specimen::states(*label, specimen::matrix(&sizes, rows, Lane::FieldLarge))
        });

        let header = specimen::page_header(
            PAGE.label,
            "Let people type an exact number or change it in fixed steps.",
        )
        .examples([
            example!(lead, spinbutton::lead(window, cx)),
            example!("Quarter steps", spinbutton::steps(window, cx)),
            example!("Appearance", spinbutton::appearances(window, cx)),
            example!("Decimal comma", spinbutton::decimal_comma(window, cx)),
        ]);
        specimen::component_page(&self.scroll, header, groups).into_any_element()
    }
}
