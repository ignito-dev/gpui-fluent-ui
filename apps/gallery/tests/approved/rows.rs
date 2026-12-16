//! High Contrast only. Each picture shows the same three controls on a
//! highlighted row, once under the pointer and once with keyboard focus.

use fluent_gallery::{
    case::{Case, State},
    pages::{Page, datagrid::WIDTH},
};
use fluent_snapshot::{Spec, Target};
use gpui_fluent_ui::{
    AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _, Window,
    assets::IconName,
    component::{
        Button, DataGrid, DataGridCellFocusMode, DataGridColumn, DataGridSelectionAppearance,
        DataGridSelectionMode, DataGridState, Link, List, ListRow, ListSelectionMode, ListState,
        Sizable as _, Switch, Tree, TreeCheck, TreeItem, TreeItemLayout, TreeSelectionMode,
        TreeState, layout::Space,
    },
    div,
    theme::FluentAppearance,
};

use crate::{
    checks::CaseResult,
    store::Set,
    suite::{self, CheckCase, Worker},
};

/// Enumeration, packing and the completeness check must agree on which
/// pictures belong to each atlas.
pub fn cases(page: &Page, set: Set) -> Vec<(Case, Option<CheckCase>)> {
    let mut cases: Vec<(Case, Option<CheckCase>)> = (page.cases)()
        .into_iter()
        .map(|case| (case, None))
        .collect();
    if set.theme.is_high_contrast() && matches!(page.slug, "tree" | "list" | "datagrid") {
        for (selection, state) in [("unselected", State::Hover), ("selected", State::Focus)] {
            cases.push((
                Case::new(
                    &[page.slug, "controls", "single", selection, state.segment()],
                    state,
                    state.support(),
                ),
                Some(capture),
            ));
        }
    }
    cases
}

fn controls() -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .gap(Space::M.pixels())
        .child(
            Button::new("more")
                .small()
                .subtle()
                .icon(IconName::MoreHorizontal)
                .label("More"),
        )
        .child(Link::new("details", "Details").inline(true))
        .child(Switch::new("show").small().label("Show"))
}

enum Row {
    Tree(Entity<TreeState>),
    List(Entity<ListState>),
    Grid(Entity<DataGridState>, bool),
}

impl Render for Row {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let collection = match self {
            Self::Tree(state) => Tree::new("tree", state)
                .selection_indicator(false)
                .item(|_, _, _| TreeItemLayout::new().aside(controls()))
                .into_any_element(),
            Self::List(state) => List::new("list", state)
                .composite(true)
                .selection_indicator(false)
                .content(|_, row, _, _| {
                    div()
                        .flex()
                        .flex_1()
                        .items_center()
                        .justify_between()
                        .child(row.label().clone())
                        .child(controls())
                })
                .into_any_element(),
            Self::Grid(state, selected) => DataGrid::new("grid", state)
                .column(DataGridColumn::new("name", "Name"))
                .column(
                    DataGridColumn::new("actions", "Actions")
                        .with_focus_mode(DataGridCellFocusMode::Group),
                )
                .row_count(1)
                .row_id(|_| "reports".into())
                .with_selection_mode(DataGridSelectionMode::Single)
                .with_selection_appearance(DataGridSelectionAppearance::Neutral)
                .selection_column(false)
                .selected_rows(selected.then_some(0))
                .cell(|cell, _, _| {
                    if cell.column() == 0 {
                        cell.text("Reports").into_any_element()
                    } else {
                        controls().into_any_element()
                    }
                })
                .into_any_element(),
        };
        div().w(WIDTH).child(collection)
    }
}

fn capture(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
) -> CaseResult {
    let selected = case.state() == State::Focus;
    let capture = worker.harness().and_then(|harness| {
        harness
            .session_view(
                Spec::new().theme(theme).padding(suite::PADDING),
                move |_, cx| {
                    cx.new(|cx| match page.slug {
                        "tree" => Row::Tree(cx.new(|cx| {
                            TreeState::new(cx)
                                .with_selection_mode(TreeSelectionMode::Single)
                                .with_checked(selected.then_some(("reports", TreeCheck::Checked)))
                                .with_items([TreeItem::new("reports", "Reports")], cx)
                        })),
                        "list" => Row::List(cx.new(|cx| {
                            ListState::new(cx)
                                .with_selection_mode(ListSelectionMode::Single)
                                .with_rows([ListRow::new("reports", "Reports")])
                                .with_selected(selected.then_some("reports"))
                        })),
                        "datagrid" => Row::Grid(cx.new(DataGridState::new), selected),
                        _ => unreachable!(),
                    })
                    .into()
                },
                |session| {
                    if selected {
                        session.tab()?;
                        if page.slug == "datagrid" {
                            session.key("down")?;
                        }
                    } else {
                        session.hover(&Target::element("reports"))?;
                    }
                    session.capture()
                },
            )
            .map_err(|error| format!("{error:#}"))
    });
    suite::pictured(case, theme, capture)
}
