//! The Tree page's examples.

use gpui_fluent_ui::assets::IconName;
use gpui_fluent_ui::component::layout::{Space, stack};
use gpui_fluent_ui::component::{
    ContextMenu, MenuItem, MenuList, RowPress, Text, Tree, TreeEvent, TreeItem, TreeItemLayout,
    TreeSelectionMode, TreeState,
};
use gpui_fluent_ui::{
    App, Entity, IntoElement, ParentElement as _, SharedString, Styled as _, Window,
};

use crate::layout::FIELD_WIDTH;

pub const SOURCE: &str = include_str!("tree.rs");

/// Give each item a stable path and expand the Plans folder initially.
fn files() -> [TreeItem; 2] {
    [
        TreeItem::new("plans", "Plans")
            .expanded(true)
            .child(TreeItem::new("plans/beds", "Raised beds"))
            .child(TreeItem::new("plans/glasshouse", "Glasshouse"))
            .child(
                TreeItem::new("plans/orchard", "Orchard")
                    .child(TreeItem::new("plans/orchard/apples", "Apples"))
                    .child(TreeItem::new("plans/orchard/pears", "Pears")),
            ),
        TreeItem::new("orders", "Orders")
            .child(TreeItem::new("orders/seeds", "Seeds"))
            .child(TreeItem::new("orders/tools", "Tools")),
    ]
}

/// Subscribe to `TreeEvent::Confirm` once when creating the tree state.
pub fn lead(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let opened = window.use_keyed_state("tree-example/opened", cx, |_, _| None::<SharedString>);
    let state = window.use_keyed_state("tree-example/files", cx, |_, cx| {
        let opened = opened.clone();
        cx.subscribe_self(move |_, event: &TreeEvent, cx| {
            if let TreeEvent::Confirm { value, .. } = event {
                let value = value.clone();
                opened.update(cx, |opened, cx| {
                    *opened = Some(value);
                    cx.notify();
                })
            }
        })
        .detach();
        TreeState::new(cx).with_items(files(), cx)
    });
    let label = opened.read(cx).clone();
    let row_label = |value: &SharedString, state: &TreeState| {
        state
            .rows()
            .iter()
            .find(|row| row.value() == value)
            .map(|row| row.label().clone())
    };
    let name = label.and_then(|value| row_label(&value, state.read(cx)));
    stack(Space::S)
        .child(
            Tree::new("tree-example/tree", &state)
                .accessibility_label("Project files")
                .item(|row, _, _| {
                    TreeItemLayout::new().icon(if row.is_branch() {
                        IconName::Folder
                    } else {
                        IconName::Document
                    })
                })
                .w(FIELD_WIDTH),
        )
        .child(
            Text::new(match name {
                Some(name) => format!("Opened {name}"),
                None => "Open a file".to_string(),
            })
            .secondary(),
        )
}

/// Enable multiselect so checking a folder also checks its descendants.
pub fn checks(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let state = window.use_keyed_state("tree-example/checks", cx, |_, cx| {
        TreeState::new(cx)
            .with_selection_mode(TreeSelectionMode::Multiselect)
            .with_items(files(), cx)
    });
    let checked = state.read(cx).checked_values().len();
    stack(Space::S)
        .child(
            Tree::new("tree-example/check-tree", &state)
                .accessibility_label("Files to back up")
                .w(FIELD_WIDTH),
        )
        .child(Text::new(format!("{checked} checked")).secondary())
}

/// Include the row value in each command ID and the row name in its label.
fn row_menu(value: &str, label: &str, note: &Entity<SharedString>) -> MenuList {
    let command = |id: &str, action: &str| {
        let note = note.clone();
        let title = format!("{action} {label}");
        MenuItem::new(format!("tree-menu/{id}/{value}"), title.clone()).on_click(move |_, _, cx| {
            note.update(cx, |note, cx| {
                *note = format!("Selected {title}").into();
                cx.notify();
            })
        })
    };
    MenuList::new()
        .entry(command("open", "Open"))
        .entry(command("rename", "Rename"))
        .entry(command("delete", "Delete"))
}

/// Build a menu for the pressed row or use the current cursor in an enclosing menu.
pub fn context_menus(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let own = window.use_keyed_state("tree-example/row-menu", cx, |_, cx| {
        TreeState::new(cx)
            .with_selection_mode(TreeSelectionMode::Single)
            .with_items(files(), cx)
    });
    let enclosed = window.use_keyed_state("tree-example/enclosing-menu", cx, |_, cx| {
        TreeState::new(cx)
            .with_selection_mode(TreeSelectionMode::Single)
            .with_items(files(), cx)
    });
    let note = window.use_keyed_state("tree-example/row-menu-note", cx, |_, _| {
        SharedString::from("Right-click a file or folder to open its menu")
    });
    let shown = note.read(cx).clone();
    let report = |state: Entity<TreeState>, menu: &'static str| {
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

    let row_note = note.clone();
    let own_tree = Tree::new("tree-example/row-menu-tree", &own)
        .accessibility_label("Project files, with their own row menu")
        .w(FIELD_WIDTH)
        .on_row_secondary_click(report(own.clone(), "row"))
        .context_menu(move |row, _, _| row_menu(row.value(), row.label(), &row_note));

    let enclosing = ContextMenu::new("tree-example/enclosing-row-menu")
        .target(
            Tree::new("tree-example/enclosing-menu-tree", &enclosed)
                .accessibility_label("Project files, with an enclosing menu")
                .w(FIELD_WIDTH)
                .on_row_secondary_click(report(enclosed.clone(), "enclosing")),
        )
        .list_with(move |_, cx| {
            let state = enclosed.read(cx);
            match state.rows().get(state.cursor(cx)) {
                Some(row) => row_menu(row.value(), row.label(), &note),
                None => MenuList::new(),
            }
        });

    stack(Space::S)
        .child(own_tree)
        .child(enclosing)
        .child(Text::new(shown).secondary())
}
