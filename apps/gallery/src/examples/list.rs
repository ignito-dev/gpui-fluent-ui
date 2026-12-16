//! The List page's examples.

use gpui_fluent_ui::component::layout::{Space, stack};
use gpui_fluent_ui::component::{
    ContextMenu, List, ListRow, ListSelectionMode, ListState, MenuItem, MenuList, RowPress, Text,
};
use gpui_fluent_ui::{App, Entity, IntoElement, ParentElement, SharedString, Styled as _, Window};

use crate::layout::FIELD_WIDTH;

pub const SOURCE: &str = include_str!("list.rs");

/// Give each job a stable value so its label can change independently.
fn jobs() -> [ListRow; 5] {
    [
        ListRow::new("sow", "Sow the broad beans"),
        ListRow::new("water", "Water the glasshouse"),
        ListRow::new("prune", "Prune the roses"),
        ListRow::new("compost", "Turn the compost"),
        ListRow::new("order", "Order seed potatoes"),
    ]
}

/// Read the selected row from the retained list state to display the next job.
pub fn lead(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let state = window.use_keyed_state("list-example/jobs", cx, |_, cx| {
        ListState::new(cx)
            .with_selection_mode(ListSelectionMode::Single)
            .with_rows(jobs())
    });
    let list = state.read(cx);
    let chosen = list
        .selected()
        .first()
        .and_then(|value| list.rows().iter().find(|row| row.value() == value))
        .map(|row| row.label().clone());
    stack(Space::S)
        .child(
            List::new("list-example/jobs-list", &state)
                .accessibility_label("This week's jobs")
                .w(FIELD_WIDTH),
        )
        .child(
            Text::new(match chosen {
                Some(job) => format!("Next: {job}"),
                None => "Choose the next job".to_string(),
            })
            .secondary(),
        )
}

/// Allow multiple selections while keeping one job visible but unavailable.
pub fn multiselect(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let state = window.use_keyed_state("list-example/done", cx, |_, cx| {
        let [sow, water, prune, compost, order] = jobs();
        ListState::new(cx)
            .with_selection_mode(ListSelectionMode::Multiselect)
            .with_rows([sow, water, prune.disabled_selection(true), compost, order])
            .with_selected(["water"])
    });
    let done = state.read(cx).selected().len();
    stack(Space::S)
        .child(
            List::new("list-example/done-list", &state)
                .accessibility_label("Jobs done")
                .w(FIELD_WIDTH),
        )
        .child(Text::new(format!("{done} of 5 done")).secondary())
}

/// Hide the checkbox to indicate the single selection with a filled row.
pub fn without_checkboxes(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let state = window.use_keyed_state("list-example/shown", cx, |_, cx| {
        ListState::new(cx)
            .with_selection_mode(ListSelectionMode::Single)
            .with_rows(jobs())
            .with_selected(["prune"])
    });
    List::new("list-example/shown-list", &state)
        .accessibility_label("Job shown")
        .selection_indicator(false)
        .w(FIELD_WIDTH)
}

/// Use Ctrl+click (Cmd+click on macOS) to toggle a row or Shift+click to select
/// a range.
pub fn extended(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let state = window.use_keyed_state("list-example/batch", cx, |_, cx| {
        ListState::new(cx)
            .with_selection_mode(ListSelectionMode::Extended)
            .with_rows(jobs())
            .with_selected(["sow", "water"])
    });
    let chosen = state.read(cx).selected().len();
    stack(Space::S)
        .child(
            List::new("list-example/batch-list", &state)
                .accessibility_label("Jobs to move")
                .w(FIELD_WIDTH),
        )
        .child(Text::new(format!("{chosen} chosen")).secondary())
}

/// Include the job name in each command and report the chosen command.
fn row_menu(row: &ListRow, note: &Entity<SharedString>) -> MenuList {
    let command = |action: &str| {
        let id = format!("row-menu/{}/{}", action.to_lowercase(), row.value());
        let label = format!("{action} job “{}”", row.label());
        let note = note.clone();
        MenuItem::new(id, label.clone()).on_click(move |_, _, cx| {
            note.update(cx, |note, cx| {
                *note = format!("Chose {label}").into();
                cx.notify();
            });
        })
    };
    MenuList::new()
        .entry(command("Open"))
        .entry(command("Rename"))
        .entry(command("Delete"))
}

/// Compare a menu built for the clicked row with a surrounding menu that reads
/// the list cursor.
pub fn context_menus(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let own = window.use_keyed_state("list-example/row-menu", cx, |_, cx| {
        ListState::new(cx)
            .with_selection_mode(ListSelectionMode::Single)
            .with_rows(jobs())
    });
    let enclosed = window.use_keyed_state("list-example/enclosing-menu", cx, |_, cx| {
        ListState::new(cx)
            .with_selection_mode(ListSelectionMode::Single)
            .with_rows(jobs())
    });
    let note = window.use_keyed_state("list-example/row-menu-note", cx, |_, _| {
        SharedString::from("Right-click a job to open its menu")
    });
    let shown = note.read(cx).clone();
    let own_note = note.clone();
    let enclosing_note = note.clone();
    let report = move |state: Entity<ListState>, menu: &'static str| {
        let note = note.clone();
        move |press: &RowPress, _: &mut Window, cx: &mut App| {
            let rows = state.read(cx).rows();
            if let Some(row) = rows.iter().find(|row| row.value() == press.value()) {
                let label = row.label().clone();
                note.update(cx, |note, cx| {
                    *note = format!("Opened the {menu} menu for “{label}”").into();
                    cx.notify();
                });
            }
        }
    };

    let own_list = List::new("list-example/row-menu-list", &own)
        .accessibility_label("This week's jobs, with their own row menu")
        .w(FIELD_WIDTH)
        .on_row_secondary_click(report(own.clone(), "row"))
        .context_menu(move |row, _, _| row_menu(row, &own_note));

    let enclosing = ContextMenu::new("list-example/enclosing-row-menu")
        .target(
            List::new("list-example/enclosing-menu-list", &enclosed)
                .accessibility_label("This week's jobs, with an enclosing menu")
                .w(FIELD_WIDTH)
                .on_row_secondary_click(report(enclosed.clone(), "enclosing")),
        )
        .list_with(move |_, cx| {
            let state = enclosed.read(cx);
            match state.rows().get(state.cursor()) {
                Some(row) => row_menu(row, &enclosing_note),
                None => MenuList::new(),
            }
        });

    stack(Space::S)
        .child(own_list)
        .child(enclosing)
        .child(Text::new(shown).secondary())
}
