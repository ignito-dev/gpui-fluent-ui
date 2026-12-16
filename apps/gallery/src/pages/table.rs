//! The Table page.
//!
//! Every case is the reference page's table: four columns of files, their
//! authors and when each was last changed, over three rows whose last cell
//! wraps. A case varies the size, the File column's cell (primary, with
//! actions, truncated), the header's sort, or a selection column, and puts
//! the pointer on a row or a header, or the keyboard on a control.

use std::collections::BTreeSet;

use gpui_fluent_ui::component::layout::Space;
use gpui_fluent_ui::component::{
    Avatar, Button, IconName, PresenceStatus, Table, TableCell, TableCellLayout, TableColumn,
    TableRow, TableRowAppearance, TableSelectionType, TableSize, TableSort, TableSortDirection,
    Text, TextRole,
};
use gpui_fluent_ui::{
    App, AppContext as _, Context, Entity, FocusHandle, IntoElement, ParentElement, Pixels, Render,
    ScrollHandle, Styled, Window, div, prelude::FluentBuilder as _, px,
};

use super::{Frame, Group, Isolation, Page};
use crate::case::{Case, State, Support};
use crate::example;
use crate::specimen;

pub static PAGE: Page = Page {
    slug: "table",
    label: "Table",
    group: Group::Content,
    cases,
    open: |_, cx| cx.new(TablePage::new).into(),
    specimen: |case, _, cx| {
        let spec = find(case)?;
        Some(cx.new(|cx| Specimen::new(spec, None, false, cx)).into())
    },
    isolate,
};

/// The width of the reference page's fixture: four columns of 160px.
pub const WIDTH: Pixels = px(640.);
/// The width of the selection column the fixture is wider by.
pub const SELECTION_WIDTH: Pixels = px(44.);

/// The element id of a specimen's table.
pub const TABLE: &str = "table/table";
/// The element ids of the four columns: of their header cells, and of each
/// row's cell in them.
pub const FILE: &str = "table/file";
pub const AUTHOR: &str = "table/author";
pub const UPDATED: &str = "table/updated";
pub const UPDATE: &str = "table/update";
/// The element ids of the first row's two actions.
pub const EDIT: &str = "table/edit";
pub const MORE: &str = "table/more";

/// One row of the reference page's data.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Item {
    /// The reference's name for the row: `budget`, `launch`, `survey`.
    pub key: &'static str,
    /// The element id of the item's row.
    pub row: &'static str,
    pub file: &'static str,
    pub icon: IconName,
    pub author: &'static str,
    pub status: PresenceStatus,
    pub updated: &'static str,
    pub update: &'static str,
    pub update_icon: IconName,
}

/// The reference page's items, in its order.
pub const ITEMS: [Item; 3] = [
    Item {
        key: "budget",
        row: "table/row/budget",
        file: "Budget review",
        icon: IconName::Document,
        author: "Alex Morgan",
        status: PresenceStatus::Available,
        updated: "2h ago",
        update: "You edited this",
        update_icon: IconName::Edit,
    },
    Item {
        key: "launch",
        row: "table/row/launch",
        file: "Launch plan",
        icon: IconName::Folder,
        author: "Sam Patel",
        status: PresenceStatus::Busy,
        updated: "Yesterday at 1:45 PM",
        update: "You opened this",
        update_icon: IconName::Open,
    },
    Item {
        key: "survey",
        row: "table/row/survey",
        file: "Survey results",
        icon: IconName::Archive,
        author: "Robin Green",
        status: PresenceStatus::Away,
        updated: "Tue at 9:30 AM",
        update: "You shared this in a group chat",
        update_icon: IconName::People,
    },
];

/// The last row's Last update in a `wrap` case: three lines of its column.
const LONG_UPDATE: &str = "You shared this with everyone in the planning group";
/// The first row's file in the `truncate` case: longer than its column.
const LONG_FILE: &str = "Budget review for the coming financial year";

const SIZES: [(&str, TableSize); 3] = [
    ("extra-small", TableSize::ExtraSmall),
    ("small", TableSize::Small),
    ("medium", TableSize::Medium),
];

const APPEARANCES: [(&str, TableRowAppearance); 3] = [
    ("brand", TableRowAppearance::Brand),
    ("neutral", TableRowAppearance::Neutral),
    ("none", TableRowAppearance::None),
];

const SORTS: [(&str, Option<TableSortDirection>); 3] = [
    ("none", None),
    ("ascending", Some(TableSortDirection::Ascending)),
    ("descending", Some(TableSortDirection::Descending)),
];

/// What a case's state is put on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    /// The row of the item with this key: the pointer on it.
    Row(&'static str),
    /// The File header cell.
    Header,
    /// The first row's Edit button under the pointer or focused by keyboard.
    Action,
}

/// Which cell's text is long.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Long {
    /// The last row's Last update runs to three lines.
    Update,
    /// The first row's file is longer than its column.
    File,
}

/// One table specimen: the reference fixture's props.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Spec {
    segments: Vec<&'static str>,
    pub state: State,
    pub target: Target,
    pub size: TableSize,
    /// `None` when the headers do not sort; else the File column's sort.
    pub sort: Option<Option<TableSortDirection>>,
    pub selection: Option<TableSelectionType>,
    pub appearance: TableRowAppearance,
    pub subtle: bool,
    pub primary: bool,
    /// `None` without actions; `Some(true)` when they always show.
    pub actions: Option<bool>,
    pub long: Option<Long>,
    pub truncate: bool,
}

impl Spec {
    fn new(segments: &[&'static str]) -> Self {
        Self {
            segments: segments.to_vec(),
            state: State::Rest,
            target: Target::Row(ITEMS[0].key),
            size: TableSize::Medium,
            sort: None,
            selection: None,
            appearance: TableRowAppearance::Brand,
            subtle: false,
            primary: false,
            actions: None,
            long: None,
            truncate: false,
        }
    }

    fn state(mut self, state: State) -> Self {
        self.state = state;
        self
    }

    fn target(mut self, target: Target) -> Self {
        self.target = target;
        self
    }

    pub fn case(&self) -> Case {
        let support = match (self.state, self.target) {
            (State::Focus, Target::Header) => Support::Unsupported(
                "the keyboard is on the header's button, whose focus the table keeps; the \
                 reference suite tabs to it",
            ),
            (state, _) => state.support(),
        };
        Case::new(&self.segments, self.state, support)
    }

    /// The width of the box the reference renders the case in.
    pub fn width(&self) -> Pixels {
        match self.selection {
            Some(_) => WIDTH + SELECTION_WIDTH,
            None => WIDTH,
        }
    }

    /// The sort the table shows to begin with.
    fn initial_sort(&self) -> Option<TableSort> {
        self.sort
            .flatten()
            .map(|direction| TableSort::new(0, direction))
    }
}

/// Every specimen, in the order of `reference/cases/table.md`.
fn specs() -> Vec<Spec> {
    let slug = PAGE.slug;
    let pointer = [State::Rest, State::Hover, State::Pressed];
    let mut specs = Vec::new();
    for (segment, size) in SIZES {
        for state in pointer {
            let mut spec = Spec::new(&[slug, "default", segment, state.segment()]).state(state);
            spec.size = size;
            specs.push(spec);
        }
        let mut spec = Spec::new(&[slug, "wrap", segment, "rest"]);
        spec.size = size;
        spec.long = Some(Long::Update);
        specs.push(spec);
    }
    for state in [State::Rest, State::Hover, State::Focus] {
        let mut spec = Spec::new(&[slug, "primary", state.segment()]).state(state);
        spec.primary = true;
        spec.actions = Some(false);
        if state == State::Focus {
            spec.target = Target::Action;
        }
        specs.push(spec);
    }
    for state in [State::Rest, State::Hover, State::Pressed, State::Focus] {
        let mut spec = Spec::new(&[slug, "cell-actions", state.segment()]).state(state);
        spec.actions = Some(false);
        if state == State::Focus {
            spec.target = Target::Action;
        }
        specs.push(spec);
    }
    let mut visible = Spec::new(&[slug, "cell-actions", "visible"]);
    visible.actions = Some(true);
    specs.push(visible);
    let mut edit_hover = Spec::new(&[slug, "cell-actions", "edit-hover"])
        .state(State::Hover)
        .target(Target::Action);
    edit_hover.actions = Some(false);
    specs.push(edit_hover);
    for (segment, direction) in SORTS {
        for state in [State::Rest, State::Hover, State::Pressed, State::Focus] {
            let mut spec = Spec::new(&[slug, "sort", segment, state.segment()])
                .state(state)
                .target(Target::Header);
            spec.sort = Some(direction);
            specs.push(spec);
        }
    }
    for (kind, selection) in [
        ("checkbox", TableSelectionType::Checkbox),
        ("radio", TableSelectionType::Radio),
    ] {
        for (segment, appearance) in APPEARANCES {
            for state in pointer {
                let mut spec =
                    Spec::new(&[slug, "selection", kind, segment, state.segment()]).state(state);
                spec.selection = Some(selection);
                spec.appearance = appearance;
                specs.push(spec);
            }
        }
    }
    for (segment, size) in &SIZES[..2] {
        let mut spec = Spec::new(&[slug, "selection", "size", segment]);
        spec.selection = Some(TableSelectionType::Checkbox);
        spec.size = *size;
        specs.push(spec);
    }
    for (state, target) in [(State::Rest, ITEMS[0].key), (State::Hover, ITEMS[1].key)] {
        let mut spec = Spec::new(&[slug, "selection", "subtle", state.segment()])
            .state(state)
            .target(Target::Row(target));
        spec.selection = Some(TableSelectionType::Checkbox);
        spec.subtle = true;
        specs.push(spec);
    }
    for state in [State::Rest, State::Hover] {
        let mut spec =
            Spec::new(&[slug, "selection", "cell-actions", state.segment()]).state(state);
        spec.selection = Some(TableSelectionType::Checkbox);
        spec.actions = Some(false);
        specs.push(spec);
    }
    let mut truncate = Spec::new(&[slug, "truncate", "rest"]);
    truncate.long = Some(Long::File);
    truncate.truncate = true;
    specs.push(truncate);
    // `noNativeElements` lays the same table out in boxes: so does this.
    specs.push(Spec::new(&[slug, "non-native", "rest"]));
    specs
}

fn cases() -> Vec<Case> {
    specs().iter().map(Spec::case).collect()
}

/// The specimen a case names.
pub fn find(case: &Case) -> Option<Spec> {
    specs().into_iter().find(|spec| spec.case() == *case)
}

fn isolate(case: &Case, window: &mut Window, cx: &mut App) -> Option<Isolation> {
    let spec = find(case).filter(|_| case.is_supported())?;
    let keyboard_focus = spec.state == State::Focus;
    // The keyboard on the first row's Edit button.
    let edit = keyboard_focus.then(|| cx.focus_handle().tab_stop(true));
    if let Some(edit) = &edit {
        window.focus(edit, cx);
    }
    Some(Isolation {
        view: cx.new(|cx| Specimen::new(spec, edit, false, cx)).into(),
        frame: Frame::Fit,
        keyboard_focus,
    })
}

const COLUMNS: [(&str, &str); 4] = [
    (FILE, "File"),
    (AUTHOR, "Author"),
    (UPDATED, "Last updated"),
    (UPDATE, "Last update"),
];

/// One case's specimen: the table, in a box as wide as the reference's. It
/// keeps the sort and the selection the table asks for, as an application
/// would; until one is asked for it shows the case's.
struct Specimen {
    spec: Spec,
    /// The first row's Edit button, when an isolated specimen focused it.
    edit: Option<FocusHandle>,
    /// Whether the specimen is shown inside the gallery page and should give
    /// way to narrower windows instead of overflowing sideways.
    constrain: bool,
    sort: Option<TableSort>,
    /// The keys of the selected items.
    selected: BTreeSet<&'static str>,
}

impl Specimen {
    fn new(spec: Spec, edit: Option<FocusHandle>, constrain: bool, _: &mut Context<Self>) -> Self {
        Self {
            sort: spec.initial_sort(),
            selected: spec.selection.map(|_| ITEMS[0].key).into_iter().collect(),
            spec,
            edit,
            constrain,
        }
    }

    /// The items in the order the specimen shows them: the reference's,
    /// until a header press asks for another.
    fn items(&self) -> Vec<Item> {
        let mut items = ITEMS.to_vec();
        let Some(sort) = self
            .sort
            .filter(|sort| Some(*sort) != self.spec.initial_sort())
        else {
            return items;
        };
        let key = |item: &Item| match sort.column() {
            0 => item.file,
            1 => item.author,
            2 => item.updated,
            _ => item.update,
        };
        items.sort_by_key(|item| key(item));
        if sort.direction() == TableSortDirection::Descending {
            items.reverse();
        }
        items
    }

    fn row(&self, index: usize, item: Item, cx: &mut Context<Self>) -> TableRow {
        let spec = &self.spec;
        let first = item.key == ITEMS[0].key;
        let file = match spec.long {
            Some(Long::File) if first => LONG_FILE,
            _ => item.file,
        };
        let update = match spec.long {
            Some(Long::Update) if index == ITEMS.len() - 1 => LONG_UPDATE,
            _ => item.update,
        };
        let mut layout = TableCellLayout::new(file)
            .icon(item.icon)
            .truncate(spec.truncate)
            .primary(spec.primary);
        // The reference gives only a primary cell a description.
        if spec.primary {
            layout = layout.description("Finance team");
        }
        let mut file_cell = TableCell::from(layout);
        if let Some(visible) = spec.actions {
            let edit = Button::new(if first { EDIT } else { "edit" })
                .subtle()
                .icon(IconName::Edit)
                .selected_icon(IconName::EditFilled)
                .accessibility_label("Edit");
            let edit = match (&self.edit, first) {
                (Some(handle), true) => edit.track_focus(handle),
                _ => edit,
            };
            let more = Button::new(if first { MORE } else { "more" })
                .subtle()
                .icon(IconName::MoreHorizontal)
                .selected_icon(IconName::MoreHorizontalFilled)
                .accessibility_label("More actions");
            file_cell = file_cell.actions([edit, more]).actions_visible(visible);
        }
        let selected = self.selected.contains(item.key);
        let key = item.key;
        TableRow::new(item.row)
            .cell(file_cell)
            .cell(
                TableCellLayout::new(item.author).avatar(
                    Avatar::new("avatar")
                        .name(item.author)
                        .presence(item.status),
                ),
            )
            .cell(item.updated)
            .cell(TableCellLayout::new(update).icon(item.update_icon))
            .selected(selected)
            .with_appearance(if selected {
                spec.appearance
            } else {
                TableRowAppearance::None
            })
            .select_label(format!("Select {}", item.file))
            .on_select_change(cx.listener(move |this, selected: &bool, _, cx| {
                if *selected {
                    this.selected.insert(key);
                } else {
                    this.selected.remove(key);
                }
                cx.notify();
            }))
    }
}

impl Render for Specimen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let spec = self.spec.clone();
        let sortable = spec.sort.is_some();
        let rows = self
            .items()
            .into_iter()
            .enumerate()
            .map(|(index, item)| self.row(index, item, cx))
            .collect::<Vec<_>>();
        let mut table = Table::new(TABLE)
            .accessibility_label("Files")
            .with_table_size(spec.size)
            .columns(
                COLUMNS
                    .into_iter()
                    .map(|(id, title)| TableColumn::new(id, title).sortable(sortable)),
            )
            .rows(rows)
            .sort(self.sort)
            .on_sort_change(cx.listener(|this, sort: &TableSort, _, cx| {
                this.sort = Some(*sort);
                cx.notify();
            }));
        if let Some(selection) = spec.selection {
            table = table
                .selection_cell(selection)
                .subtle_selection(spec.subtle)
                .on_select_all_change(cx.listener(|this, all: &bool, _, cx| {
                    this.selected = if *all {
                        ITEMS.iter().map(|item| item.key).collect()
                    } else {
                        BTreeSet::new()
                    };
                    cx.notify();
                }));
        }
        div()
            .w(spec.width())
            .when(self.constrain, |this| this.max_w_full())
            .child(table)
    }
}

/// Every table, each at rest and live: press a header to sort, a checkbox
/// to select.
struct TablePage {
    specimens: Vec<(Spec, Entity<Specimen>)>,
    scroll: ScrollHandle,
}

impl TablePage {
    fn new(cx: &mut Context<Self>) -> Self {
        let shown = specs()
            .into_iter()
            .filter(|spec| spec.state == State::Rest)
            .collect::<Vec<_>>();
        Self {
            specimens: shown
                .into_iter()
                .map(|spec| {
                    let view = cx.new(|cx| Specimen::new(spec.clone(), None, true, cx));
                    (spec, view)
                })
                .collect(),
            scroll: ScrollHandle::new(),
        }
    }
}

impl Render for TablePage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let groups = [
            ("Sizes, and a row that grows", &["default", "wrap"][..]),
            (
                "Primary cells and cell actions",
                &["primary", "cell-actions"][..],
            ),
            ("Sortable headers", &["sort"][..]),
            ("Selection cells", &["selection"][..]),
            (
                "A truncated cell, and the same table in plain boxes",
                &["truncate", "non-native"][..],
            ),
        ]
        .map(|(title, kinds)| {
            let shown = self
                .specimens
                .iter()
                .filter(|(spec, _)| kinds.contains(&spec.segments[1]));
            specimen::figure(
                title,
                div()
                    .flex()
                    .flex_col()
                    .gap(Space::Xxl)
                    .children(shown.map(|(spec, view)| {
                        div()
                            .flex()
                            .flex_col()
                            .gap(Space::S)
                            .child(
                                Text::new(spec.case().name().clone())
                                    .with_role(TextRole::Caption1)
                                    .tertiary(),
                            )
                            .child(view.clone())
                    })),
            )
        });
        let header = specimen::page_header(
            PAGE.label,
            "Arrange information in rows and columns so people can compare values across items.",
        )
        .examples([
            example!(lead, table::lead(window, cx)),
            example!("Rows chosen by checkbox", table::selection(window, cx)),
        ]);
        specimen::component_page(&self.scroll, header, groups).into_any_element()
    }
}
