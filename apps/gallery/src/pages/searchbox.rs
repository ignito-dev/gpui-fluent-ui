//! The SearchBox page.

use std::collections::HashMap;

use gpui_fluent_ui::base::input::InputState;
use gpui_fluent_ui::component::{SearchBox, SearchBoxAppearance, Sizable as _};
use gpui_fluent_ui::theme::ActiveFluentTheme as _;
use gpui_fluent_ui::{
    AnyElement, AnyView, App, AppContext as _, Context, Entity, Hsla, IntoElement, ParentElement,
    Render, ScrollHandle, SharedString, Styled, Window, div, px,
};

use super::{Frame, Group, Isolation, Page, on_surface};
use crate::case::{Case, Size, State};
use crate::example;
use crate::specimen::{self, Lane, Row};

pub static PAGE: Page = Page {
    slug: "searchbox",
    label: "Search box",
    group: Group::Inputs,
    cases,
    open: |window, cx| -> AnyView {
        cx.new(|cx| SearchBoxPage::new(specs().collect(), Shown::Page, window, cx))
            .into()
    },
    specimen: |case, window, cx| {
        let spec = find(case)?;
        Some(isolated(spec, Shown::Alone, window, cx))
    },
    isolate,
};

const APPEARANCES: &[(SearchBoxAppearance, &str, &str)] = &[
    (SearchBoxAppearance::Outline, "outline", "Outline"),
    (SearchBoxAppearance::Underline, "underline", "Underline"),
    (
        SearchBoxAppearance::FilledDarker,
        "filled-darker",
        "Filled darker",
    ),
    (
        SearchBoxAppearance::FilledLighter,
        "filled-lighter",
        "Filled lighter",
    ),
    (
        SearchBoxAppearance::FilledDarkerShadow,
        "filled-darker-shadow",
        "Filled darker, shadow",
    ),
    (
        SearchBoxAppearance::FilledLighterShadow,
        "filled-lighter-shadow",
        "Filled lighter, shadow",
    ),
];

/// The prompt an empty field shows, and the value a full one holds: the
/// reference page's.
const PLACEHOLDER: &str = "Search files";
const VALUE: &str = "Reports";

/// The width of the column the reference page puts each search box in. An
/// invalid box is inside a Field, which stretches it to that width when it
/// is narrower, and lets it be wider.
const FIELD_WIDTH: f32 = 246.;

/// Whether the field holds a value, the fourth segment of a name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Content {
    Empty,
    Value,
}

impl Content {
    const ALL: [Content; 2] = [Content::Empty, Content::Value];

    fn segment(self) -> &'static str {
        match self {
            Self::Empty => "empty",
            Self::Value => "value",
        }
    }
}

/// One search box specimen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Spec {
    appearance: SearchBoxAppearance,
    size: Size,
    content: Content,
    invalid: bool,
    state: State,
}

impl Spec {
    fn case(self) -> Case {
        Case::new(
            &[
                PAGE.slug,
                appearance_segment(self.appearance),
                self.size.segment,
                self.content.segment(),
                if self.invalid { "invalid" } else { "valid" },
                self.state.segment(),
            ],
            self.state,
            self.state.support(),
        )
    }
}

/// How a page of specimens is shown.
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

fn appearance_segment(appearance: SearchBoxAppearance) -> &'static str {
    APPEARANCES
        .iter()
        .find(|(candidate, _, _)| *candidate == appearance)
        .map_or("outline", |(_, segment, _)| segment)
}

/// Every specimen, in the order of `reference/cases/searchbox.md`.
fn specs() -> impl Iterator<Item = Spec> {
    APPEARANCES.iter().flat_map(|(appearance, _, _)| {
        Size::ALL.iter().flat_map(move |size| {
            Content::ALL.into_iter().flat_map(move |content| {
                [false, true].into_iter().flat_map(move |invalid| {
                    State::FIELD.iter().map(move |state| Spec {
                        appearance: *appearance,
                        size: *size,
                        content,
                        invalid,
                        state: *state,
                    })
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
fn isolated(spec: Spec, shown: Shown, window: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|cx| SearchBoxPage::new(vec![spec], shown, window, cx))
        .into()
}

fn isolate(case: &Case, window: &mut Window, cx: &mut App) -> Option<Isolation> {
    let spec = find(case).filter(|_| case.is_supported())?;
    Some(Isolation {
        view: isolated(spec, Shown::AloneFocused, window, cx),
        frame: Frame::Fit,
        keyboard_focus: spec.state == State::Focus,
    })
}

/// Every specimen, or one of them, with the editor state each retains.
struct SearchBoxPage {
    /// One retained editor per specimen, keyed by case name.
    states: HashMap<SharedString, Entity<InputState>>,
    /// The one specimen an isolated page shows.
    isolated: Option<Spec>,
    /// Where the full page is scrolled to.
    scroll: ScrollHandle,
}

impl SearchBoxPage {
    fn new(specs: Vec<Spec>, shown: Shown, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let states = specs
            .iter()
            .map(|spec| {
                let state = cx.new(|cx| {
                    let state = InputState::new(window, cx).placeholder(PLACEHOLDER);
                    match spec.content {
                        Content::Empty => state,
                        Content::Value => state.default_value(VALUE),
                    }
                });
                state.update(cx, |state, cx| match spec.state {
                    State::Disabled => state.set_disabled(true, cx),
                    State::Readonly => state.set_readonly(true, cx),
                    // Only a specimen shown alone in a real window takes focus
                    // when it is built: the page must not steal it from the
                    // navigation, and the comparison suite tabs to it.
                    State::Focus if shown == Shown::AloneFocused => state.focus(window, cx),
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

    /// The specimen of one case: a search box, and for an invalid one the
    /// room a Field gives it.
    fn specimen(&self, spec: Spec, surface: Hsla) -> AnyElement {
        let case = spec.case();
        let Some(state) = self.states.get(case.name()) else {
            return specimen::empty_cell();
        };
        let search_box = SearchBox::new(state)
            .with_appearance(spec.appearance)
            .with_size(spec.size.tier)
            .invalid(spec.invalid)
            .accessibility_label(PLACEHOLDER);
        let control = match spec.invalid {
            // A row, so the box is as wide as its content when that is the
            // wider, as a Field's grid lets it be.
            true => div()
                .flex()
                .items_start()
                .child(search_box.min_w(px(FIELD_WIDTH)))
                .into_any_element(),
            false => search_box.into_any_element(),
        };
        // A filled-lighter field has the page's own fill: it is shown on
        // Background 3, as Fluent's Appearance story shows it.
        if matches!(
            spec.appearance,
            SearchBoxAppearance::FilledLighter | SearchBoxAppearance::FilledLighterShadow
        ) {
            on_surface(&case, control, surface)
        } else {
            control
        }
    }

    /// One row per state, one column per item of `columns`.
    fn rows<T: Copy>(
        &self,
        surface: Hsla,
        columns: &[T],
        spec: impl Fn(T, State) -> Spec,
    ) -> Vec<Row> {
        specimen::state_rows(State::FIELD)
            .map(|state| {
                let cells = columns
                    .iter()
                    .map(|column| self.specimen(spec(*column, state), surface))
                    .collect();
                Row::for_state(state, false, cells)
            })
            .collect()
    }
}

/// The columns of one appearance's matrices: what the field holds and
/// whether it is valid.
const COLUMNS: &[(Content, bool, &str)] = &[
    (Content::Empty, false, "Empty"),
    (Content::Value, false, "Value"),
    (Content::Empty, true, "Empty, invalid"),
    (Content::Value, true, "Value, invalid"),
];

impl Render for SearchBoxPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let surface = cx.fluent().colors.neutral_background_3;
        if let Some(spec) = self.isolated {
            return self.specimen(spec, surface);
        }

        let labels: Vec<&'static str> = COLUMNS.iter().map(|(_, _, label)| *label).collect();
        let groups = APPEARANCES.iter().flat_map(|(appearance, _, label)| {
            Size::ALL
                .iter()
                .map(|size| {
                    let rows = self.rows(surface, COLUMNS, |(content, invalid, _), state| Spec {
                        appearance: *appearance,
                        size: *size,
                        content,
                        invalid,
                        state,
                    });
                    specimen::states(
                        format!("{label}, {}", size.label.to_lowercase()),
                        // 22rem: room for a large box with its trailing slot open.
                        specimen::matrix(&labels, rows, Lane::Rems(22.)),
                    )
                })
                .collect::<Vec<_>>()
        });

        let header = specimen::page_header(
            PAGE.label,
            "Give people a place to enter a search and a quick way to clear it.",
        )
        .examples([
            example!(lead, searchbox::lead(window, cx)),
            example!("Appearance", searchbox::appearances(window, cx)),
        ]);
        specimen::component_page(&self.scroll, header, groups).into_any_element()
    }
}
