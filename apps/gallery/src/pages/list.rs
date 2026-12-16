//! The List page.

use gpui_fluent_ui::component::{
    Button, FluentSize, List, ListAppearance, ListRow, ListSelectionMode, ListState, Sizable as _,
    Text, TextRole, list::part,
};
use gpui_fluent_ui::theme::ActiveFluentTheme as _;
use gpui_fluent_ui::{
    AnyElement, App, AppContext as _, Context, Entity, IntoElement, ParentElement, Render,
    ScrollHandle, Styled, Window, div, px,
};

use super::{Frame, Group, Isolation, Page};
use crate::case::{Case, State};
use crate::example;
use crate::specimen::{self, Lane, Row};

pub static PAGE: Page = Page {
    slug: "list",
    label: "List",
    group: Group::Content,
    cases,
    open: |_, cx| cx.new(|cx| ListPage::new(None, cx)).into(),
    specimen: |case, _, cx| {
        let spec = find(case)?;
        Some(cx.new(|cx| ListPage::new(Some(spec), cx)).into())
    },
    isolate,
};

/// Whether a list's rows are plain, or hold a control of their own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Navigation {
    Items,
    Composite,
}

impl Navigation {
    const ALL: &'static [Navigation] = &[Navigation::Items, Navigation::Composite];

    fn segment(self) -> &'static str {
        match self {
            Self::Items => "items",
            Self::Composite => "composite",
        }
    }
}

/// The three selection modes, in the reference's order.
const MODES: &[ListSelectionMode] = &[
    ListSelectionMode::None,
    ListSelectionMode::Single,
    ListSelectionMode::Multiselect,
];

fn mode_segment(mode: ListSelectionMode) -> &'static str {
    match mode {
        ListSelectionMode::None => "none",
        ListSelectionMode::Single => "single",
        ListSelectionMode::Multiselect => "multiselect",
        _ => unreachable!("the page shows the modes of `MODES`"),
    }
}

fn mode_title(mode: ListSelectionMode) -> &'static str {
    match mode {
        ListSelectionMode::None => "No selection",
        ListSelectionMode::Single => "Single selection",
        ListSelectionMode::Multiselect => "Multiselect",
        _ => unreachable!("the page shows the modes of `MODES`"),
    }
}

/// The states a mode is captured in. A row is disabled by having its
/// selection disabled, which a list with no selection cannot show.
fn states(mode: ListSelectionMode) -> impl Iterator<Item = State> {
    State::CONTROL
        .iter()
        .copied()
        .filter(move |state| mode != ListSelectionMode::None || !state.is_disabled())
}

/// Whether the middle row is selected. A list with no selection has only
/// the first.
fn selections(mode: ListSelectionMode) -> &'static [bool] {
    match mode {
        ListSelectionMode::None => &[false],
        _ => &[false, true],
    }
}

fn selected_segment(selected: bool) -> &'static str {
    if selected { "selected" } else { "unselected" }
}

/// One list specimen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Spec {
    appearance: ListAppearance,
    navigation: Navigation,
    mode: ListSelectionMode,
    selected: bool,
    state: State,
}

impl Spec {
    fn case(self) -> Case {
        let slug = PAGE.slug;
        let navigation = self.navigation.segment();
        let mode = mode_segment(self.mode);
        let selected = selected_segment(self.selected);
        let state = self.state.segment();
        if self.appearance == ListAppearance::Subtle {
            Case::new(
                &[slug, "subtle", navigation, mode, selected, state],
                self.state,
                self.state.support(),
            )
            .picture_only()
        } else {
            Case::new(
                &[slug, navigation, mode, selected, state],
                self.state,
                self.state.support(),
            )
        }
    }
}

/// Native row fills have no counterpart in the React List.
fn subtle_specs() -> impl Iterator<Item = Spec> {
    let plain = Spec {
        appearance: ListAppearance::Subtle,
        navigation: Navigation::Items,
        mode: ListSelectionMode::Single,
        selected: false,
        state: State::Rest,
    };
    let selected = Spec {
        selected: true,
        ..plain
    };
    State::CONTROL
        .iter()
        .map(move |&state| Spec { state, ..plain })
        .chain([
            selected,
            Spec {
                state: State::Hover,
                ..selected
            },
            Spec {
                navigation: Navigation::Composite,
                ..selected
            },
        ])
}

fn specs() -> impl Iterator<Item = Spec> {
    MODES
        .iter()
        .flat_map(|mode| {
            Navigation::ALL.iter().flat_map(move |navigation| {
                selections(*mode).iter().flat_map(move |selected| {
                    states(*mode).map(move |state| Spec {
                        appearance: ListAppearance::Transparent,
                        navigation: *navigation,
                        mode: *mode,
                        selected: *selected,
                        state,
                    })
                })
            })
        })
        .chain(subtle_specs())
}

fn cases() -> Vec<Case> {
    specs().map(Spec::case).collect()
}

/// The specimen a case names.
fn find(case: &Case) -> Option<Spec> {
    specs().find(|spec| spec.case() == *case)
}

fn isolate(case: &Case, _: &mut Window, cx: &mut App) -> Option<Isolation> {
    let spec = find(case).filter(|_| case.is_supported())?;
    Some(Isolation {
        view: cx.new(|cx| ListPage::new(Some(spec), cx)).into(),
        frame: Frame::Fit,
        keyboard_focus: spec.state == State::Focus,
    })
}

/// The number of the row a case's state belongs to: the middle one.
const TARGET: usize = 1;

/// The state of one specimen: three rows, the middle one selected or with
/// its selection disabled as the case says, and the keyboard on it.
fn state(spec: Spec, cx: &mut App) -> Entity<ListState> {
    cx.new(|cx| {
        let mut state = ListState::new(cx)
            .with_selection_mode(spec.mode)
            .with_rows([
                ListRow::new("notes", "Notes"),
                ListRow::new("reports", "Reports").disabled_selection(spec.state.is_disabled()),
                ListRow::new("archive", "Archive"),
            ])
            .with_selected(spec.selected.then_some("reports"));
        state.set_cursor(TARGET, cx);
        state
    })
}

/// Every list specimen, or one of them.
///
/// Each specimen has a state of its own, as each list on the reference page
/// has. A click changes it, as it does there.
struct ListPage {
    isolated: Option<Spec>,
    states: Vec<(Spec, Entity<ListState>)>,
    /// Whether an isolated focus specimen has had focus moved into it.
    focused: bool,
    /// Where the full page is scrolled to.
    scroll: ScrollHandle,
}

impl ListPage {
    fn new(isolated: Option<Spec>, cx: &mut App) -> Self {
        let states = match isolated {
            Some(spec) => vec![(spec, state(spec, cx))],
            None => specs().map(|spec| (spec, state(spec, cx))).collect(),
        };
        Self {
            isolated,
            states,
            focused: false,
            scroll: ScrollHandle::new(),
        }
    }

    /// The specimen of one case: what the reference page renders under that
    /// name. Every case is the same list, 290px wide, of Notes, Reports and
    /// Archive; a composite list's middle row holds a Details button.
    fn specimen(&self, spec: Spec) -> AnyElement {
        let Some((_, state)) = self.states.iter().find(|(held, _)| *held == spec) else {
            return div().into_any_element();
        };
        let list = List::new(spec.case().element_id(), state)
            .with_appearance(spec.appearance)
            .accessibility_label("Documents")
            .w(px(290.));
        match spec.navigation {
            Navigation::Items => list.into_any_element(),
            Navigation::Composite => list
                .composite(true)
                .content(move |index, row, _, cx| {
                    let label = Text::new(row.label().clone())
                        .with_id(part::LABEL)
                        .with_role(TextRole::Body1);
                    let label = if spec.appearance == ListAppearance::Subtle {
                        label
                    } else {
                        label.with_color(cx.fluent().colors.neutral_foreground_1)
                    };
                    div()
                        .flex()
                        .child(label)
                        .children((index == TARGET).then(|| {
                            Button::new("action")
                                .label("Details")
                                .with_size(FluentSize::Small)
                        }))
                })
                .into_any_element(),
        }
    }
}

impl Render for ListPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(spec) = self.isolated {
            // A focus case's list takes focus the way a keyboard user gives
            // it one: Tab. The keyboard is already on the middle row.
            if spec.state == State::Focus && !self.focused {
                self.focused = true;
                cx.on_next_frame(window, |_, window, cx| window.focus_next(cx));
            }
            return self.specimen(spec);
        }

        let columns: Vec<&'static str> = vec!["Items", "Composite"];
        let mut groups: Vec<_> = MODES
            .iter()
            .flat_map(|mode| {
                selections(*mode)
                    .iter()
                    .map(move |selected| (*mode, *selected))
            })
            .map(|(mode, selected)| {
                let rows = specimen::state_rows(State::CONTROL)
                    .filter(|state| mode != ListSelectionMode::None || !state.is_disabled())
                    .map(|state| {
                        let cells: Vec<AnyElement> = Navigation::ALL
                            .iter()
                            .map(|navigation| {
                                self.specimen(Spec {
                                    appearance: ListAppearance::Transparent,
                                    navigation: *navigation,
                                    mode,
                                    selected,
                                    state,
                                })
                            })
                            .collect();
                        Row::for_state(state, true, cells)
                    })
                    .collect();
                let title = match (mode, selected) {
                    (ListSelectionMode::None, _) => mode_title(mode).to_string(),
                    (_, false) => format!("{}, nothing selected", mode_title(mode)),
                    (_, true) => format!("{}, the middle row selected", mode_title(mode)),
                };
                specimen::states(
                    title,
                    // 19rem: room for the reference's 290px list.
                    specimen::matrix(&columns, rows, Lane::Rems(19.)),
                )
            })
            .collect();

        let rows = subtle_specs()
            .filter(|spec| spec.state != State::Pressed)
            .map(|spec| {
                let cells = vec![self.specimen(spec)];
                match (spec.navigation, spec.selected, spec.state) {
                    (Navigation::Composite, _, _) => Row::new("Composite", cells),
                    (_, true, State::Hover) => Row::new("Selected, hover", cells),
                    (_, true, _) => Row::new("Selected", cells),
                    _ => Row::for_state(spec.state, true, cells),
                }
            })
            .collect();
        groups.push(specimen::states(
            "Subtle, single selection",
            specimen::matrix(&["Rows"], rows, Lane::Rems(19.)),
        ));

        let header = specimen::page_header(
            PAGE.label,
            "Let people browse, select or act on items arranged in a single column.",
        )
        .examples([
            example!(lead, list::lead(window, cx)),
            example!("Several chosen", list::multiselect(window, cx)),
            example!("Without checkboxes", list::without_checkboxes(window, cx)),
            example!("Extended selection", list::extended(window, cx)),
            example!("Row context menus", list::context_menus(window, cx)),
        ]);
        specimen::component_page(&self.scroll, header, groups).into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subtle_pictures_cover_the_row_states_and_a_composite() {
        let cases = cases();
        let names: Vec<_> = cases
            .iter()
            .map(|case| case.name().as_ref())
            .filter(|name| name.starts_with("list/subtle/"))
            .collect();
        assert_eq!(
            names,
            [
                "list/subtle/items/single/unselected/rest",
                "list/subtle/items/single/unselected/hover",
                "list/subtle/items/single/unselected/pressed",
                "list/subtle/items/single/unselected/focus",
                "list/subtle/items/single/unselected/disabled",
                "list/subtle/items/single/selected/rest",
                "list/subtle/items/single/selected/hover",
                "list/subtle/composite/single/selected/rest",
            ]
        );
    }
}
