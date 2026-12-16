//! The FindBar page: a find and replace bar for documents, messages and other
//! content.
//!
//! Fluent UI React has no find bar, so the cases are this page's own, named
//! `findbar/<form>/<what it shows>/<state>`. `<form>` is `floating` (the
//! card at the top end of the content) or `docked` (the strip above it). The
//! focus cases name the part Tab reaches: `focus-field`, `focus-next`. The
//! bar searches nothing, so each specimen is given the text, the toggles and
//! the count an application would give it.

use gpui_fluent_ui::component::{FindBar, FindOption, FindState, FluentSize, Sizable as _};
use gpui_fluent_ui::{
    AnyElement, AnyView, App, AppContext as _, Context, Entity, IntoElement, Render, ScrollHandle,
    Styled as _, Window,
};

use crate::case::{Case, State, Support};
use crate::example;
use crate::layout::desktop::FIND_BAR_DOCKED_WIDTH;
use crate::pages::{Frame, Isolation, Page};
use crate::specimen::{self, Lane, Row};

pub static PAGE: Page = Page::desktop(
    "findbar",
    "Find bar",
    cases,
    |window, cx| cx.new(|cx| FindBarPage::new(None, window, cx)).into(),
    |case, window, cx| Some(isolated(find(case)?, window, cx)),
    isolate,
);

/// What a specimen shows: the fields' text, the toggles, the count and the
/// replace row, as an application would have set them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Show {
    segment: &'static str,
    heading: &'static str,
    find: &'static str,
    replace: &'static str,
    options: &'static [FindOption],
    /// The count: the match the application is on, and how many there are.
    matches: Option<(Option<usize>, usize)>,
    invalid: Option<&'static str>,
    replace_open: bool,
    /// Only match case, and no replace row: an application whose search
    /// cannot do more, such as one over read-only text.
    limited: bool,
}

const fn show(segment: &'static str, heading: &'static str) -> Show {
    Show {
        segment,
        heading,
        find: "",
        replace: "",
        options: &[],
        matches: None,
        invalid: None,
        replace_open: false,
        limited: false,
    }
}

const FLIGHT: Show = Show {
    find: "flight",
    matches: Some((Some(2), 17)),
    ..show("count", "A count")
};

/// The cases of each form, in the page's order.
const SHOWN: &[Show] = &[
    show("empty", "Empty"),
    FLIGHT,
    Show {
        find: "luggage",
        matches: Some((None, 0)),
        ..show("no-results", "No results")
    },
    Show {
        options: &[FindOption::MatchCase],
        ..FLIGHT.with("match-case", "Match case on")
    },
    Show {
        options: &[FindOption::WholeWord],
        ..FLIGHT.with("whole-word", "Whole word on")
    },
    Show {
        options: &[FindOption::Regex],
        find: "flight.*",
        ..FLIGHT.with("regex", "Regular expression on")
    },
    Show {
        options: &[
            FindOption::MatchCase,
            FindOption::WholeWord,
            FindOption::Regex,
        ],
        ..FLIGHT.with("all-options", "Every toggle on")
    },
    Show {
        options: &[FindOption::Regex],
        find: "(flight",
        matches: None,
        invalid: Some("Unclosed group"),
        ..show("invalid", "Invalid pattern")
    },
    Show {
        replace: "train",
        replace_open: true,
        ..FLIGHT.with("replace", "Replace open")
    },
    Show {
        limited: true,
        ..FLIGHT.with("limited", "Match case only, no replace")
    },
];

impl Show {
    const fn with(self, segment: &'static str, heading: &'static str) -> Show {
        Show {
            segment,
            heading,
            ..self
        }
    }
}

/// The parts a focus case reaches, each by its number of Tabs from outside
/// the bar, in the bar with its replace row open.
pub const FOCUSED: &[(&str, &str, usize)] = &[
    ("focus-expand", "Chevron", 1),
    ("focus-field", "Find field", 2),
    ("focus-toggle", "Match case", 3),
    ("focus-next", "Next match", 7),
    ("focus-close", "Close", 8),
    ("focus-replace-field", "Replace field", 9),
    ("focus-replace-all", "Replace all", 11),
];

/// One find bar specimen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Spec {
    size: Option<FluentSize>,
    docked: bool,
    show: Show,
    /// The focus case's segment, for a focus case.
    focus: Option<&'static str>,
}

impl Spec {
    fn form(self) -> &'static str {
        if self.docked { "docked" } else { "floating" }
    }

    fn state(self) -> State {
        if self.focus.is_some() {
            State::Focus
        } else {
            State::Rest
        }
    }

    fn case(self) -> Case {
        let state = self.state();
        match self.size {
            Some(FluentSize::Small) => Case::new(
                &[
                    PAGE.slug,
                    "small",
                    self.form(),
                    self.focus.unwrap_or(self.show.segment),
                    state.segment(),
                ],
                state,
                Support::Supported,
            ),
            _ => Case::new(
                &[
                    PAGE.slug,
                    self.form(),
                    self.focus.unwrap_or(self.show.segment),
                    state.segment(),
                ],
                state,
                Support::Supported,
            ),
        }
    }

    /// The state the bar is given: what the application would have set.
    fn state_entity(self, window: &mut Window, cx: &mut App) -> Entity<FindState> {
        let show = self.show;
        cx.new(|cx| {
            let mut state = FindState::new(window, cx);
            state
                .find_input()
                .update(cx, |input, cx| input.set_value(show.find, window, cx));
            state
                .replace_input()
                .update(cx, |input, cx| input.set_value(show.replace, window, cx));
            for option in show.options {
                state.set_option(*option, true, cx);
            }
            if let Some((current, total)) = show.matches {
                state.set_matches(current, total, cx);
            }
            state.set_invalid(show.invalid.map(Into::into), cx);
            state.set_replace_open(show.replace_open, cx);
            state
        })
    }

    fn bar(self, state: &Entity<FindState>) -> FindBar {
        let bar = FindBar::new(self.case().element_id(), state).docked(self.docked);
        let bar = match self.size {
            Some(size) => bar.with_size(size),
            None => bar,
        };
        let bar = if self.show.limited {
            bar.options([FindOption::MatchCase]).replaceable(false)
        } else {
            bar
        };
        if self.docked {
            bar.w(FIND_BAR_DOCKED_WIDTH)
        } else {
            bar
        }
    }
}

/// Every specimen: the floating bar's cases, its focus cases, then the
/// docked bar's, followed by Small-tier cases.
fn specs() -> impl Iterator<Item = Spec> {
    let shown = |docked| {
        SHOWN.iter().map(move |show| Spec {
            size: None,
            docked,
            show: *show,
            focus: None,
        })
    };
    let focused = FOCUSED.iter().map(|(segment, _, _)| Spec {
        size: None,
        docked: false,
        show: Show {
            replace: "train",
            replace_open: true,
            ..FLIGHT
        },
        focus: Some(segment),
    });
    let small_floating = SHOWN
        .iter()
        .filter(|show| {
            matches!(
                show.segment,
                "count" | "all-options" | "invalid" | "replace"
            )
        })
        .map(|show| Spec {
            size: Some(FluentSize::Small),
            docked: false,
            show: *show,
            focus: None,
        });
    let small_focused = FOCUSED
        .iter()
        .filter(|(segment, _, _)| matches!(*segment, "focus-field" | "focus-toggle"))
        .map(|(segment, _, _)| Spec {
            size: Some(FluentSize::Small),
            docked: false,
            show: Show {
                replace: "train",
                replace_open: true,
                ..FLIGHT
            },
            focus: Some(segment),
        });
    let small_docked = SHOWN
        .iter()
        .filter(|show| show.segment == "replace")
        .map(|show| Spec {
            size: Some(FluentSize::Small),
            docked: true,
            show: *show,
            focus: None,
        });
    shown(false)
        .chain(focused)
        .chain(
            shown(true).filter(|spec| {
                matches!(spec.show.segment, "empty" | "count" | "replace" | "limited")
            }),
        )
        .chain(small_floating)
        .chain(small_focused)
        .chain(small_docked)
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
    cx.new(|cx| FindBarPage::new(Some(spec), window, cx)).into()
}

fn isolate(case: &Case, window: &mut Window, cx: &mut App) -> Option<Isolation> {
    let spec = find(case).filter(|_| case.is_supported())?;
    Some(Isolation {
        view: isolated(spec, window, cx),
        frame: Frame::Fit,
        keyboard_focus: false,
    })
}

/// Every find bar specimen, or one of them.
struct FindBarPage {
    /// The specimens and the state each was given, in page order.
    specimens: Vec<(Spec, Entity<FindState>)>,
    isolated: bool,
    /// Where the full page is scrolled to.
    scroll: ScrollHandle,
}

impl FindBarPage {
    fn new(isolated: Option<Spec>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let specs: Vec<Spec> = match isolated {
            Some(spec) => vec![spec],
            None => specs().collect(),
        };
        let specimens = specs
            .into_iter()
            .map(|spec| (spec, spec.state_entity(window, cx)))
            .collect();
        Self {
            specimens,
            isolated: isolated.is_some(),
            scroll: ScrollHandle::new(),
        }
    }

    fn specimen(&self, wanted: impl Fn(&Spec) -> bool) -> Option<AnyElement> {
        self.specimens
            .iter()
            .find(|(spec, _)| wanted(spec))
            .map(|(spec, state)| spec.bar(state).into_any_element())
    }
}

impl Render for FindBarPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.isolated {
            let (spec, state) = &self.specimens[0];
            return spec.bar(state).into_any_element();
        }

        // 33.5rem: the floating bar's 520px and a little.
        let lane = Lane::Rems(33.5);
        let rows = |docked: bool, size: Option<FluentSize>, page: &Self| -> Vec<Row> {
            SHOWN
                .iter()
                .filter_map(|show| {
                    let cell = page.specimen(|spec| {
                        spec.size == size
                            && spec.docked == docked
                            && spec.focus.is_none()
                            && spec.show == *show
                    })?;
                    Some(Row::new(show.heading, vec![cell]))
                })
                .collect()
        };
        let focus_rows = FOCUSED
            .iter()
            .filter_map(|(segment, heading, _)| {
                let cell =
                    self.specimen(|spec| spec.size.is_none() && spec.focus == Some(*segment))?;
                Some(Row::new(heading, vec![cell]))
            })
            .collect();
        let groups = [
            specimen::states(
                "Floating",
                specimen::matrix(&["Floating"], rows(false, None, self), lane),
            ),
            specimen::states(
                "Small (floating)",
                specimen::matrix(&["Small"], rows(false, Some(FluentSize::Small), self), lane),
            ),
            specimen::states(
                "Focus on each part",
                specimen::matrix(&["Press Tab to focus"], focus_rows, lane),
            ),
            specimen::states(
                "Docked",
                specimen::matrix(&["Docked"], rows(true, None, self), Lane::Rems(37.5)),
            ),
            specimen::states(
                "Small (docked)",
                specimen::matrix(
                    &["Small docked"],
                    rows(true, Some(FluentSize::Small), self),
                    Lane::Rems(37.5),
                ),
            ),
        ];

        let header = specimen::page_header(
            PAGE.label,
            "Let people find and replace text without leaving the document.",
        )
        .examples([
            example!(lead, findbar::lead(window, cx)),
            example!("Docked with Spanish labels", findbar::docked(window, cx)),
            example!("Small", findbar::small(window, cx)),
        ]);
        specimen::component_page(&self.scroll, header, groups).into_any_element()
    }
}
