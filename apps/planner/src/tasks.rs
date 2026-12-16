//! Keep task titles and status visible as the inline drawer narrows the list.
//! The DataGrid is a single tab stop. Enter opens a row or moves focus into
//! its checkbox or action menu, depending on the active cell.

use std::collections::BTreeSet;
use std::rc::Rc;

use gpui_fluent_ui::assets::IconName;
use gpui_fluent_ui::base::input::{InputEvent, InputState};
use gpui_fluent_ui::base::{CheckboxState, TestSupportExt as _};
use gpui_fluent_ui::component::layout::{GridLines, Page, SizeClass, region_width, rhythm, stack};
use gpui_fluent_ui::component::{
    Avatar, AvatarSize, Badge, BadgeAppearance, BadgeColor, BadgeShape, BadgeSize, Breadcrumb,
    BreadcrumbItem, Button, Checkbox, Combobox, ComboboxState, DataGrid, DataGridCell,
    DataGridCellFocusMode, DataGridColumn, DataGridRowActivation, DataGridRowPress,
    DataGridSelectionAppearance, DataGridSelectionMode, DataGridSort, DataGridSortDirection,
    DataGridState, Dropdown, DropdownState, Input, ListboxOption, Menu, MenuItem, MenuList,
    MessageBar, PoliteStatus, ShowContextMenu, Sizable as _, Toast, ToastIntent, Toolbar,
    ToolbarButton, Tooltip, TooltipRelationship,
};
use gpui_fluent_ui::theme::ActiveFluentTheme as _;
use gpui_fluent_ui::{
    AnyElement, App, AppContext as _, Context, ElementId, Entity, EventEmitter, Focusable as _,
    InteractiveElement as _, IntoElement, ParentElement as _, Pixels, Point, Render, SharedString,
    Styled, Subscription, Window, div, prelude::FluentBuilder as _,
};
use planner_core::{
    AssigneeFilter, Date, Document, DueWindow, ModelError, PersonId, Priority, ProjectId, Status,
    TagId, Task, TaskDraft, TaskFilter, TaskId, TaskSort, TaskSortKey, WorkspaceMode,
};

use crate::form::EmptyState;
use crate::labels;
use crate::layout::{self, Columns, column};
use crate::metrics::Space;
use crate::panel::{PanelEvent, TaskPanel};
use crate::route::{Request, Route, Scope};
use crate::store::Store;
use crate::surface;
use gpui_fluent_ui::component::layout::Space as Step;

/// Element ids a test finds the screen's parts by.
pub mod id {
    pub const SCREEN: &str = "tasks";
    pub const PROJECT_MORE: &str = "project-more";
    pub const FILTER_TOGGLE: &str = "toggle-task-filters";
    pub const TOOLBAR: &str = "task-filters";
    /// The text filter, first of the filters.
    pub const TEXT_FILTER: &str = "filter-text";
    pub const STATUS: &str = "filter-status";
    pub const PRIORITY: &str = "filter-priority";
    pub const ASSIGNEE: &str = "filter-assignee";
    pub const TAG: &str = "filter-tag";
    pub const DUE: &str = "filter-due";
    /// "Clear filters": in the toolbar while the list has rows, and in the
    /// empty state when the filters have left it none.
    pub const CLEAR: &str = "clear-filters";
    pub const NEW_TASK: &str = "new-task";
    /// The card the filters and the list are in.
    pub const LIST: &str = "task-list";
    pub const GRID: &str = "task-grid";
    pub const EMPTY: &str = "no-tasks";
    pub const ARCHIVED: &str = "project-archived";
    pub const ARCHIVE: &str = "archive-project";
    pub const RESTORE: &str = "restore-project";
    pub const DELETE_PROJECT: &str = "delete-project";
    /// The row of a task: `("task-row", id)`. A press on it opens the task.
    pub const ROW: &str = "task-row";
    /// The checkbox that completes a task: `("task-done", id)`.
    pub const DONE: &str = "task-done";
    /// The button that opens a task's menu: `("task-more", id)`.
    pub const MORE: &str = "task-more";
    /// That button's tooltip: `("task-more-tip", id)`.
    pub const MORE_TIP: &str = "task-more-tip";
    /// A task's menu: `("task-menu", id)`.
    pub const MENU: &str = "task-menu";

    /// The columns of the list. A column's header cell and each row's cell in
    /// it are found under its id, inside the grid's header or the row.
    pub mod column {
        pub const DONE: &str = "done";
        pub const TITLE: &str = "title";
        pub const STATUS: &str = "status";
        pub const PRIORITY: &str = "priority";
        pub const DUE: &str = "due";
        pub const ASSIGNEE: &str = "assignee";
        pub const PROJECT: &str = "project";
        pub const MORE: &str = "more";
    }

    /// The items of a task's menu. One menu is open at a time, so these are
    /// each one element while it is.
    pub mod menu {
        pub const OPEN: &str = "menu-open";
        pub const COMPLETE: &str = "menu-complete";
        pub const STATUS: &str = "menu-status";
        pub const PRIORITY: &str = "menu-priority";
        pub const MOVE: &str = "menu-move";
        pub const DUPLICATE: &str = "menu-duplicate";
        pub const DELETE: &str = "menu-delete";
    }
}

/// The element id of the item of a task's menu that sets `value`: a status,
/// a priority or a project, as [`crate::labels`] spells them.
pub fn menu_choice(part: &'static str, value: &str) -> ElementId {
    ElementId::Name(format!("{part}/{value}").into())
}

/// The element id of a part of the row of `task`.
pub fn row_part(part: &'static str, task: TaskId) -> ElementId {
    ElementId::NamedInteger(part.into(), task.get())
}

/// The filters a person chose in the toolbar, on top of the scope's own.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Chosen {
    statuses: BTreeSet<Status>,
    priorities: BTreeSet<Priority>,
    assignee: AssigneeFilter,
    tag: Option<TagId>,
    due: Option<DueWindow>,
    text: String,
}

/// A column of the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Column {
    Done,
    Title,
    Status,
    Priority,
    Due,
    Assignee,
    Project,
    More,
}

impl Column {
    fn id(self) -> &'static str {
        match self {
            Self::Done => id::column::DONE,
            Self::Title => id::column::TITLE,
            Self::Status => id::column::STATUS,
            Self::Priority => id::column::PRIORITY,
            Self::Due => id::column::DUE,
            Self::Assignee => id::column::ASSIGNEE,
            Self::Project => id::column::PROJECT,
            Self::More => id::column::MORE,
        }
    }

    /// The column's heading. The checkbox and the menu button have none to
    /// show; [`name`](Self::name) is what theirs are called.
    fn title(self) -> &'static str {
        match self {
            Self::Done | Self::More => "",
            Self::Title => "Task",
            Self::Status => "Status",
            Self::Priority => "Priority",
            Self::Due => "Due",
            Self::Assignee => "Assignee",
            Self::Project => "Project",
        }
    }

    /// What a column with no heading is called.
    fn name(self) -> Option<&'static str> {
        match self {
            Self::Done => Some("Done"),
            Self::More => Some("Actions"),
            _ => None,
        }
    }

    /// What the list is sorted by when the column's heading is pressed.
    fn sort_key(self) -> Option<TaskSortKey> {
        Some(match self {
            Self::Done | Self::More => return None,
            Self::Title => TaskSortKey::Title,
            Self::Status => TaskSortKey::Status,
            Self::Priority => TaskSortKey::Priority,
            Self::Due => TaskSortKey::DueDate,
            Self::Assignee => TaskSortKey::Assignee,
            Self::Project => TaskSortKey::ProjectName,
        })
    }

    /// The width of the column's content. The title takes what is left.
    fn width(self) -> Option<Pixels> {
        Some(match self {
            Self::Title => return None,
            Self::Done => column::DONE,
            Self::Status => column::STATUS,
            Self::Priority => column::PRIORITY,
            Self::Due => column::DUE,
            Self::Assignee => column::ASSIGNEE,
            Self::Project => column::PROJECT,
            // Reserve a scrollbar gutter after the menu button so the grid's
            // vertical scrollbar never paints over `…`.
            Self::More => column::MORE + Step::M.pixels(),
        })
    }

    fn model(self) -> DataGridColumn {
        let model =
            DataGridColumn::new(self.id(), self.title()).sortable(self.sort_key().is_some());
        let model = match self.width() {
            Some(width) => model.with_width(width),
            None => model,
        };
        // A column with no heading holds a control: its cells are the
        // control's, and it has a name where it has no title.
        match self.name() {
            Some(name) => model
                .with_focus_mode(DataGridCellFocusMode::Group)
                .accessibility_label(name),
            None => model,
        }
    }
}

/// One row, taken out of the document so the list can draw it without it.
#[derive(Clone)]
struct Row {
    id: TaskId,
    title: SharedString,
    status: Status,
    priority: Priority,
    due: Option<SharedString>,
    overdue: bool,
    project: SharedString,
    project_id: ProjectId,
    assignee: Option<(PersonId, SharedString, SharedString)>,
}

pub struct Tasks {
    store: Entity<Store>,
    scope: Scope,
    chosen: Chosen,
    filters_expanded: bool,
    sort: TaskSort,
    status: Entity<DropdownState>,
    priority: Entity<DropdownState>,
    due: Entity<DropdownState>,
    assignee: Entity<ComboboxState>,
    tag: Entity<ComboboxState>,
    text: Entity<InputState>,
    rows: Rc<[Row]>,
    /// The columns the list had room for when it was last drawn, in order.
    columns: Vec<Column>,
    grid: Entity<DataGridState>,
    open: Option<TaskId>,
    /// The task whose menu is open.
    menu: Option<TaskId>,
    /// Where the pointer was when a secondary click opened that menu: the
    /// menu opens there. A menu its button opened hangs from the button.
    menu_at: Option<Point<Pixels>>,
    panel: Entity<TaskPanel>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<Request> for Tasks {}

impl Tasks {
    pub fn new(store: &Entity<Store>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let text = cx.new(|cx| InputState::new(window, cx).placeholder("Filter"));
        let panel = cx.new(|cx| TaskPanel::new(store, window, cx));
        let subscriptions = vec![
            cx.subscribe_in(&text, window, |tasks, text, event: &InputEvent, _, cx| {
                if matches!(event, InputEvent::Change) {
                    tasks.chosen.text = text.read(cx).value().to_string();
                    tasks.close_menu();
                    tasks.refresh(cx);
                }
            }),
            cx.observe(store, |tasks, _, cx| tasks.refresh(cx)),
            cx.subscribe_in(
                &panel,
                window,
                |tasks, _, event: &PanelEvent, window, cx| match event {
                    PanelEvent::Close => tasks.close_task(cx),
                    PanelEvent::Request(request) => cx.emit(request.clone()),
                    PanelEvent::Opened(task) => tasks.open_task(*task, window, cx),
                },
            ),
        ];
        let mut tasks = Self {
            store: store.clone(),
            scope: match store.read(cx).mode() {
                WorkspaceMode::Demo => Scope::Mine,
                WorkspaceMode::Personal => Scope::All,
            },
            chosen: Chosen::default(),
            filters_expanded: false,
            sort: TaskSort {
                key: TaskSortKey::DueDate,
                ..TaskSort::default()
            },
            status: cx.new(|cx| DropdownState::new(window, cx)),
            priority: cx.new(|cx| DropdownState::new(window, cx)),
            due: cx.new(|cx| DropdownState::new(window, cx)),
            assignee: cx.new(|cx| ComboboxState::new(window, cx)),
            tag: cx.new(|cx| ComboboxState::new(window, cx)),
            text,
            rows: Rc::from([]),
            columns: Vec::new(),
            grid: cx.new(DataGridState::new),
            open: None,
            menu: None,
            menu_at: None,
            panel,
            _subscriptions: subscriptions,
        };
        tasks.refresh(cx);
        tasks
    }

    pub fn scope(&self) -> Scope {
        self.scope
    }

    /// The task in the panel, if the panel is open.
    pub fn open_task_id(&self) -> Option<TaskId> {
        self.open
    }

    /// The tasks the list shows, in order.
    pub fn shown(&self) -> Vec<TaskId> {
        self.rows.iter().map(|row| row.id).collect()
    }

    pub fn sort(&self) -> TaskSort {
        self.sort
    }

    /// The task whose menu is open.
    pub fn menu_task(&self) -> Option<TaskId> {
        self.menu
    }

    /// Closes any open row menu and clears its pointer anchor.
    fn close_menu(&mut self) {
        self.menu = None;
        self.menu_at = None;
    }

    fn report_error(&self, title: &str, error: ModelError, cx: &mut Context<Self>) {
        cx.emit(Request::notify(
            Toast::new(title.to_owned())
                .body(error.to_string())
                .with_intent(ToastIntent::Error),
        ));
    }

    /// Shows another scope's tasks, with the filters as they were.
    pub fn set_scope(&mut self, scope: Scope, cx: &mut Context<Self>) {
        if self.scope == scope {
            return;
        }
        self.scope = scope;
        // Clear hidden filters so they cannot exclude rows in the new scope.
        if scope == Scope::Completed {
            self.chosen.statuses.clear();
            if self.chosen.due == Some(DueWindow::Overdue) {
                self.chosen.due = None;
            }
        }
        if !self.offers_assignee(cx) {
            self.chosen.assignee = AssigneeFilter::Any;
        }
        if !self.offers_due() {
            self.chosen.due = None;
        }
        self.close_menu();
        self.close_task(cx);
        self.grid.update(cx, |grid, _| {
            grid.clear_active();
            grid.scroll_to_row(0);
        });
        self.refresh(cx);
    }

    /// The task panel: an inline drawer, which the shell puts at the page's
    /// end. It is drawn whether or not a task is open: the drawer is what
    /// knows where the focus was before it opened.
    pub fn panel(&self) -> &Entity<TaskPanel> {
        &self.panel
    }

    /// Shows `task` in the panel and brings the task's row into view. The
    /// panel's drawer moves the focus into it.
    pub fn open_task(&mut self, task: TaskId, window: &mut Window, cx: &mut Context<Self>) {
        self.close_menu();
        self.open = Some(task);
        if let Some(index) = self.rows.iter().position(|row| row.id == task) {
            self.grid.read(cx).scroll_to_row(index);
        }
        self.panel
            .update(cx, |panel, cx| panel.show(task, window, cx));
        cx.notify();
    }

    /// Whether the focus is on something in the task panel.
    pub fn is_panel_focused(&self, window: &Window, cx: &App) -> bool {
        self.open.is_some() && self.panel.read(cx).contains_focus(window, cx)
    }

    /// Moves the focus into the open task panel, once it is drawn again
    /// after something that covered it has gone.
    pub fn focus_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.open.is_some() {
            self.panel.update(cx, |panel, cx| panel.focus(window, cx));
        }
    }

    /// Closes the panel. Its drawer gives the focus back to what had it.
    pub fn close_task(&mut self, cx: &mut Context<Self>) {
        if self.open.is_none() {
            return;
        }
        self.close_menu();
        self.open = None;
        self.panel.update(cx, |panel, cx| panel.clear(cx));
        cx.notify();
    }

    /// Adds a task to the project the list is showing, or to the first
    /// project that is not archived, and opens it with its title ready to
    /// type over.
    pub fn new_task(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (project, archived, assignee) = {
            let store = self.store.read(cx);
            let document = store.document();
            let (project, archived) = match self.scope {
                Scope::Project(id) => (
                    Some(id),
                    document
                        .project(id)
                        .is_some_and(|project| project.is_archived()),
                ),
                _ => (
                    document
                        .projects()
                        .find(|project| !project.is_archived())
                        .map(|project| project.id()),
                    false,
                ),
            };
            let assignee = match self.scope {
                Scope::Mine => document.active_person().map(|person| person.id()),
                _ => None,
            };
            (project, archived, assignee)
        };
        if archived {
            cx.emit(Request::notify(
                Toast::new("Restore the project to add tasks").with_intent(ToastIntent::Info),
            ));
            return;
        }
        let Some(project) = project else {
            cx.emit(Request::notify(
                Toast::new("Create a project before adding a task").with_intent(ToastIntent::Info),
            ));
            cx.emit(Request::NewProject);
            return;
        };
        let mut draft = TaskDraft::new(project, "Untitled task");
        draft.assignee = assignee;
        if self.scope == Scope::Today {
            draft.due_date = Some(self.store.read(cx).today());
        }
        let created = self.store.update(cx, |store, cx| {
            store.edit(cx, |document, today| document.create_task(draft, today))
        });
        match created {
            Ok(task) => {
                self.open_task(task, window, cx);
                self.panel
                    .update(cx, |panel, cx| panel.focus_title(window, cx));
            }
            Err(error) => self.report_error("Could not create task", error, cx),
        }
    }

    /// Marks the open task done, or open again if it was done.
    pub fn toggle_open_task_done(&mut self, cx: &mut Context<Self>) {
        if let Some(task) = self.open {
            self.toggle_done(task, cx);
        }
    }

    pub fn has_filters(&self) -> bool {
        self.chosen != Chosen::default()
    }

    pub fn clear_filters(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.chosen = Chosen::default();
        self.close_menu();
        self.text
            .update(cx, |text, cx| text.set_value("", window, cx));
        self.refresh(cx);
    }

    /// Sets the text filter, as typing in its field does.
    pub fn filter_by_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.chosen.text = text.to_owned();
        self.close_menu();
        self.text
            .update(cx, |input, cx| input.set_value(text.to_owned(), window, cx));
        self.refresh(cx);
    }

    fn offers_assignee(&self, cx: &App) -> bool {
        self.store.read(cx).mode() == WorkspaceMode::Demo
            && !matches!(self.scope, Scope::Mine | Scope::Unassigned)
    }

    fn offers_due(&self) -> bool {
        !matches!(self.scope, Scope::Today | Scope::Overdue)
    }

    /// The scope's own filter with the chosen ones on top.
    fn filter(&self, document: &Document) -> TaskFilter {
        let open = || {
            Status::ALL
                .into_iter()
                .filter(|status| status.is_open())
                .collect()
        };
        let mut filter = TaskFilter {
            statuses: self.chosen.statuses.clone(),
            priorities: self.chosen.priorities.clone(),
            assignee: self.chosen.assignee,
            tag: self.chosen.tag,
            due: self.chosen.due,
            text: self.chosen.text.clone(),
            ..TaskFilter::default()
        };
        // The counted scopes count open tasks, so that is what they list
        // until a status is asked for by name.
        let scope_statuses = match self.scope {
            Scope::Mine => {
                filter.assignee = match document.active_person() {
                    Some(person) => AssigneeFilter::Person(person.id()),
                    None => AssigneeFilter::Unassigned,
                };
                true
            }
            Scope::Completed => {
                filter.statuses = BTreeSet::from([Status::Done]);
                false
            }
            Scope::Unassigned => {
                filter.assignee = AssigneeFilter::Unassigned;
                true
            }
            Scope::Today => {
                filter.due = Some(DueWindow::Today);
                true
            }
            Scope::Overdue => {
                filter.due = Some(DueWindow::Overdue);
                false
            }
            Scope::Project(project) => {
                filter.project = Some(project);
                false
            }
            Scope::All => false,
        };
        if scope_statuses && filter.statuses.is_empty() {
            filter.statuses = open();
        }
        filter
    }

    /// Reads the rows again from the store.
    fn refresh(&mut self, cx: &mut Context<Self>) {
        let store = self.store.read(cx);
        let (document, today) = (store.document(), store.today());
        let filter = self.filter(document);
        self.rows = document
            .query_tasks(&filter, self.sort, today)
            .into_iter()
            .map(|task| row(document, task, today))
            .collect();
        if let Some(menu_task) = self.menu
            && !self.rows.iter().any(|row| row.id == menu_task)
        {
            self.close_menu();
        }
        cx.notify();
    }

    fn toggle_done(&mut self, task: TaskId, cx: &mut Context<Self>) {
        let result = self
            .store
            .update(cx, |store, cx| store.toggle_task_done(task, cx));
        if let Err(error) = result {
            self.report_error("Could not update task", error, cx);
        }
    }

    fn set_status(&mut self, task: TaskId, status: Status, cx: &mut Context<Self>) {
        let result = self.store.update(cx, |store, cx| {
            store.edit(cx, |document, today| {
                document.set_task_status(task, status, today)
            })
        });
        if let Err(error) = result {
            self.report_error("Could not update status", error, cx);
        }
    }

    /// Changes a task through its draft.
    fn update_task(
        &mut self,
        task: TaskId,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut TaskDraft),
    ) {
        let result = self.store.update(cx, |store, cx| {
            let Some(mut draft) = store.document().task(task).map(Task::to_draft) else {
                return Err(ModelError::MissingTask(task));
            };
            change(&mut draft);
            store.edit(cx, |document, today| {
                document.update_task(task, draft, today)
            })
        });
        if let Err(error) = result {
            self.report_error("Could not update task", error, cx);
        }
    }

    fn move_task(&mut self, task: TaskId, project: ProjectId, cx: &mut Context<Self>) {
        let result = self.store.update(cx, |store, cx| {
            store.edit(cx, |document, _| document.move_task(task, project))
        });
        if let Err(error) = result {
            self.report_error("Could not move task", error, cx);
        }
    }

    /// Copies a task and says so. The copy is not opened: the menu is for
    /// working down a list without leaving it.
    fn duplicate(&mut self, task: TaskId, cx: &mut Context<Self>) {
        let result = self.store.update(cx, |store, cx| {
            store.edit(cx, |document, today| {
                let copy = document.duplicate_task(task, today)?;
                Ok(document.task(copy).map(|task| task.title().to_owned()))
            })
        });
        match result {
            Ok(Some(title)) => {
                cx.emit(Request::notify(Toast::new(format!("Created \"{title}\""))));
            }
            Ok(None) => {}
            Err(error) => self.report_error("Could not duplicate task", error, cx),
        }
    }

    /// Sorts as the grid asked: by a column of the ones it was drawn with.
    fn sort_by(&mut self, sort: DataGridSort, cx: &mut Context<Self>) {
        let Some(key) = self
            .columns
            .get(sort.column())
            .and_then(|column| column.sort_key())
        else {
            return;
        };
        self.sort = TaskSort {
            key,
            direction: match sort.direction() {
                DataGridSortDirection::Ascending => planner_core::SortDirection::Ascending,
                DataGridSortDirection::Descending => planner_core::SortDirection::Descending,
            },
        };
        self.close_menu();
        self.refresh(cx);
    }

    /// The width the list has: the region the page is laid out in, less the
    /// page's margins and the inset of the card the list is in.
    fn list_width(&self, window: &Window, cx: &App) -> Pixels {
        GridLines::of_width(region_width(window, cx)).content_width() - list_inset(cx).pixels() * 2.
    }

    fn title(&self, document: &Document) -> SharedString {
        match self.scope {
            Scope::Mine => "My tasks".into(),
            Scope::All => "All tasks".into(),
            Scope::Today => "Due today".into(),
            Scope::Overdue => "Overdue".into(),
            Scope::Unassigned => "Unassigned".into(),
            Scope::Completed => "Completed".into(),
            Scope::Project(id) => document
                .project(id)
                .map(|project| project.name().to_owned().into())
                .unwrap_or_else(|| "Project".into()),
        }
    }

    fn description(&self, document: &Document) -> SharedString {
        let total = self.rows.len();
        let open = self.rows.iter().filter(|row| row.status.is_open()).count();
        let counts = match (total, open) {
            (0, _) => "No tasks".to_owned(),
            (1, 1) => "1 open task".to_owned(),
            (1, _) if self.scope == Scope::Completed => "1 completed task".to_owned(),
            (total, _) if self.scope == Scope::Completed => format!("{total} completed tasks"),
            (1, _) => "1 task, done".to_owned(),
            (total, open) if total == open => format!("{open} open tasks"),
            (total, open) => format!("{total} tasks, {open} open"),
        };
        match self.scope {
            Scope::Project(id) => match document
                .project(id)
                .map(|project| project.description().trim().trim_end_matches('.'))
            {
                Some(description) if !description.is_empty() => {
                    format!("{description} \u{00b7} {counts}").into()
                }
                _ => counts.into(),
            },
            _ => counts.into(),
        }
    }

    fn has_empty_action(&self) -> bool {
        self.rows.is_empty()
            && !self.has_filters()
            && matches!(self.scope, Scope::All | Scope::Project(_) | Scope::Today)
    }

    /// Keep project commands next to the project name.
    fn render_page(&self, document: &Document, phone: bool, cx: &Context<Self>) -> Page {
        let mut page = Page::new(id::SCREEN)
            .title(self.title(document))
            .description(self.description(document));
        let project = match self.scope {
            Scope::Project(id) => document.project(id),
            _ => None,
        };
        let archived = project.is_some_and(|project| project.is_archived());
        if let Some(project) = project {
            let id = project.id();
            let media = if archived {
                Badge::new("project-tile")
                    .icon(IconName::Archive)
                    .with_badge_size(BadgeSize::ExtraLarge)
                    .with_shape(BadgeShape::Rounded)
                    .with_appearance(BadgeAppearance::Tint)
                    .with_color(BadgeColor::Informative)
                    .into_any_element()
            } else {
                labels::project_tile("project-tile", project, AvatarSize::Size32).into_any_element()
            };
            page = page
                // The project's own mark (or a neutral archive badge when
                // archived, matching the sidebar), trail, and commands, which
                // the page puts under its name where one line will not hold
                // both.
                .media(media)
                // The trail is small at either density: it sits over the
                // heading and is not the page's first thing to read.
                .lead(
                    Breadcrumb::new("breadcrumb")
                        .accessibility_label("Breadcrumb")
                        .small()
                        .item(BreadcrumbItem::new(
                            Route::Tasks(Scope::All).value(),
                            "All tasks",
                        ))
                        .item(
                            BreadcrumbItem::new(
                                Route::Tasks(Scope::Project(project.id())).value(),
                                project.name().to_owned(),
                            )
                            .current(true),
                        )
                        .on_select(cx.listener(|_, _, _, cx| {
                            cx.emit(Request::Navigate(Route::Tasks(Scope::All)));
                        })),
                );
            let delete = Button::new(id::DELETE_PROJECT)
                .icon(IconName::Delete)
                .label("Delete project\u{2026}")
                .on_click(cx.listener(move |_, _, _, cx| {
                    cx.emit(Request::DeleteProject(id));
                }));
            page = if phone {
                page.action(
                    Menu::new("project-actions")
                        .trigger(
                            Button::new(id::PROJECT_MORE)
                                .icon(IconName::MoreHorizontal)
                                .accessibility_label("Project actions"),
                        )
                        .item(
                            MenuItem::new(
                                if archived { id::RESTORE } else { id::ARCHIVE },
                                if archived {
                                    "Restore project"
                                } else {
                                    "Archive project"
                                },
                            )
                            .on_click(cx.listener(
                                move |tasks, _, _, cx| tasks.set_archived(id, !archived, cx),
                            )),
                        )
                        .item(
                            MenuItem::new(id::DELETE_PROJECT, "Delete project\u{2026}").on_click(
                                cx.listener(move |_, _, _, cx| cx.emit(Request::DeleteProject(id))),
                            ),
                        ),
                )
            } else if archived {
                // Archived projects cannot take new tasks: promote Restore to
                // the trailing primary slot (stepping back when the task panel
                // is open) and omit disabled New task.
                page.action(delete).action(
                    Button::new(id::RESTORE)
                        .when(self.open.is_none(), Button::primary)
                        .label("Restore project")
                        .on_click(cx.listener(move |tasks, _, _, cx| {
                            tasks.set_archived(id, false, cx);
                        })),
                )
            } else {
                page.action(Button::new(id::ARCHIVE).label("Archive project").on_click(
                    cx.listener(move |tasks, _, _, cx| {
                        tasks.set_archived(id, true, cx);
                    }),
                ))
                .action(delete)
            };
        }
        // Leave the height of the list to its rows until filters are requested.
        if phone && (!self.rows.is_empty() || self.has_filters()) {
            page = page.action(
                Button::new(id::FILTER_TOGGLE)
                    .icon(IconName::Filter)
                    .label(if self.has_filters() {
                        "Filtered"
                    } else {
                        "Filters"
                    })
                    .expanded(self.filters_expanded)
                    .on_click(cx.listener(|tasks, _, _, cx| {
                        tasks.filters_expanded = !tasks.filters_expanded;
                        cx.notify();
                    })),
            );
        }
        // Let the empty state or the open drawer own the primary action.
        if !archived && self.scope != Scope::Completed && !self.has_empty_action() {
            let active = document.projects().any(|project| !project.is_archived());
            page = page.action(
                Button::new(id::NEW_TASK)
                    .when(self.open.is_none(), Button::primary)
                    .icon(IconName::Add)
                    .label(if active { "New task" } else { "New project" })
                    .on_click(cx.listener(move |tasks, _, window, cx| {
                        if active {
                            tasks.new_task(window, cx)
                        } else {
                            cx.emit(Request::NewProject)
                        }
                    })),
            );
        }
        page
    }

    fn set_archived(&mut self, project: ProjectId, archived: bool, cx: &mut Context<Self>) {
        let result = self.store.update(cx, |store, cx| {
            store.edit(cx, |document, _| {
                document.set_project_archived(project, archived)?;
                Ok(document
                    .project(project)
                    .map(|project| project.name().to_owned()))
            })
        });
        match result {
            Ok(Some(name)) => {
                let verb = if archived { "Archived" } else { "Restored" };
                cx.emit(Request::notify(Toast::new(format!("{verb} \"{name}\""))));
            }
            Ok(None) => {}
            Err(error) => {
                let title = if archived {
                    "Could not archive project"
                } else {
                    "Could not restore project"
                };
                self.report_error(title, error, cx);
            }
        }
    }

    /// Use fixed filter widths when they fit, otherwise wrap along grid lines.
    fn render_toolbar(
        &self,
        document: &Document,
        line: FilterLine,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        // A dropdown is never narrower than its least width, which in
        // columns is whatever the column comes to.
        let least = match line {
            FilterLine::Own => layout::FILTER_WIDTH,
            FilterLine::Columns(_) => Pixels::ZERO,
        };
        let narrow = matches!(
            line,
            FilterLine::Columns(columns) if columns.width(0) < layout::FILTER_LEAST
        );
        // Which filter this is on its line: the first and the last of a
        // line give the card's padding back.
        let place = std::cell::Cell::new(0);
        let next = || {
            let index = place.get();
            place.set(index + 1);
            index
        };
        let people = {
            let mut options = vec![ListboxOption::new(labels::NOBODY, "Unassigned")];
            options.extend(labels::people_options(document));
            options
        };
        let due_options = [
            DueWindow::Overdue,
            DueWindow::Today,
            DueWindow::ThisWeek,
            DueWindow::NoDate,
        ]
        .into_iter()
        .filter(|window| self.scope != Scope::Completed || *window != DueWindow::Overdue)
        .map(|window| {
            let label = labels::due_window_label(window);
            ListboxOption::new(label, label)
        });
        let assignee: Option<SharedString> = match self.chosen.assignee {
            AssigneeFilter::Any => None,
            AssigneeFilter::Unassigned => Some(labels::NOBODY.into()),
            AssigneeFilter::Person(id) => Some(labels::person_value(id)),
        };

        // Align the filters with the grid by using the card's inset only.
        Toolbar::new(id::TOOLBAR)
            .accessibility_label("Task filters")
            .p_0()
            .gap(Space::of(cx).close)
            .flex_wrap()
            .map(|toolbar| match line {
                FilterLine::Own => toolbar,
                FilterLine::Columns(columns) => toolbar.gap_x(columns.gutter),
            })
            .child(
                div()
                    .id(id::TEXT_FILTER)
                    .test_support()
                    .flex_none()
                    .map(|filter| sized(filter, layout::FILTER_TEXT_WIDTH, line, next()))
                    .child(
                        Input::new(&self.text)
                            // Drop the leading glyph only when the field drops
                            // below its least column width; "Filter" fits with
                            // the glyph at every normal width.
                            .when(!narrow, |input| {
                                input.before(
                                    gpui_fluent_ui::component::Icon::new(IconName::Filter)
                                        .with_color(cx.fluent().colors.neutral_foreground_3),
                                )
                            })
                            .accessibility_label("Filter tasks by text")
                            .w_full(),
                    )
                    .child(
                        PoliteStatus::new("filter-result-count")
                            .focus(&self.text.read(cx).focus_handle(cx))
                            .message(self.has_filters().then(|| match self.rows.len() {
                                0 => "No matching tasks".into(),
                                1 => "1 matching task".into(),
                                count => format!("{count} matching tasks").into(),
                            })),
                    ),
            )
            .when(self.scope != Scope::Completed, |toolbar| {
                toolbar.child(
                    Dropdown::new(id::STATUS, &self.status)
                        .options(labels::status_options())
                        .selected_values(
                            self.chosen
                                .statuses
                                .iter()
                                .map(|status| labels::status_value(*status)),
                        )
                        .multiselect(true)
                        .placeholder("Status")
                        .accessibility_label("Filter by status")
                        .with_min_width(least)
                        .map(|filter| sized(filter, layout::FILTER_WIDTH, line, next()))
                        .on_change(cx.listener(|tasks, values: &[SharedString], _, cx| {
                            tasks.chosen.statuses = values
                                .iter()
                                .filter_map(|value| labels::status_from(value))
                                .collect();
                            tasks.close_menu();
                            tasks.refresh(cx);
                        })),
                )
            })
            .child(
                Dropdown::new(id::PRIORITY, &self.priority)
                    .options(labels::priority_options())
                    .selected_values(
                        self.chosen
                            .priorities
                            .iter()
                            .map(|priority| labels::priority_value(*priority)),
                    )
                    .multiselect(true)
                    .placeholder("Priority")
                    .accessibility_label("Filter by priority")
                    .with_min_width(least)
                    .map(|filter| sized(filter, layout::FILTER_WIDTH, line, next()))
                    .on_change(cx.listener(|tasks, values: &[SharedString], _, cx| {
                        tasks.chosen.priorities = values
                            .iter()
                            .filter_map(|value| labels::priority_from(value))
                            .collect();
                        tasks.close_menu();
                        tasks.refresh(cx);
                    })),
            )
            .when(self.offers_assignee(cx), |toolbar| {
                toolbar.child(
                    Combobox::new(id::ASSIGNEE, &self.assignee)
                        .options(people)
                        .selected_values(assignee)
                        .clearable(true)
                        .placeholder("Assignee")
                        .accessibility_label("Filter by assignee")
                        .with_min_width(least)
                        .map(|filter| sized(filter, layout::FILTER_WIDTH, line, next()))
                        .on_change(cx.listener(|tasks, values: &[SharedString], _, cx| {
                            let store = tasks.store.read(cx);
                            tasks.chosen.assignee = match values.first() {
                                None => AssigneeFilter::Any,
                                Some(value) if value.as_ref() == labels::NOBODY => {
                                    AssigneeFilter::Unassigned
                                }
                                Some(value) => labels::person_from(store.document(), value)
                                    .map_or(AssigneeFilter::Any, |person| {
                                        AssigneeFilter::Person(person.id())
                                    }),
                            };
                            tasks.close_menu();
                            tasks.refresh(cx);
                        })),
                )
            })
            .child(
                Combobox::new(id::TAG, &self.tag)
                    .options(labels::tag_options(document))
                    .selected_values(self.chosen.tag.map(labels::tag_value))
                    .clearable(true)
                    .placeholder("Tag")
                    .accessibility_label("Filter by tag")
                    .with_min_width(least)
                    .map(|filter| sized(filter, layout::FILTER_WIDTH, line, next()))
                    .on_change(cx.listener(|tasks, values: &[SharedString], _, cx| {
                        let store = tasks.store.read(cx);
                        tasks.chosen.tag = values
                            .first()
                            .and_then(|value| labels::tag_from(store.document(), value))
                            .map(|tag| tag.id());
                        tasks.close_menu();
                        tasks.refresh(cx);
                    })),
            )
            .when(self.offers_due(), |toolbar| {
                toolbar.child(
                    Dropdown::new(id::DUE, &self.due)
                        .options(due_options)
                        .selected_values(self.chosen.due.map(labels::due_window_label))
                        .clearable(true)
                        .placeholder("Due")
                        .accessibility_label("Filter by due date")
                        .with_min_width(least)
                        .map(|filter| sized(filter, layout::FILTER_WIDTH, line, next()))
                        .on_change(cx.listener(|tasks, values: &[SharedString], _, cx| {
                            tasks.chosen.due = values
                                .first()
                                .and_then(|value| labels::due_window_from(value));
                            tasks.close_menu();
                            tasks.refresh(cx);
                        })),
                )
            })
            // The empty state provides Clear filters when there are no matches.
            .when(self.has_filters() && !self.rows.is_empty(), |toolbar| {
                toolbar.child(
                    ToolbarButton::new(id::CLEAR)
                        .icon(IconName::Dismiss)
                        .label("Clear filters")
                        .on_click(cx.listener(|tasks, _, window, cx| {
                            tasks.clear_filters(window, cx);
                        })),
                )
            })
    }

    /// The columns a list with room for `shown` has, in order.
    fn columns(&self, shown: Columns) -> Vec<Column> {
        let mut columns = vec![Column::Done, Column::Title];
        if shown.status {
            columns.push(Column::Status);
        }
        if shown.priority {
            columns.push(Column::Priority);
        }
        if shown.due {
            columns.push(Column::Due);
        }
        if shown.assignee {
            columns.push(Column::Assignee);
        }
        if shown.project && !matches!(self.scope, Scope::Project(_)) {
            columns.push(Column::Project);
        }
        columns.push(Column::More);
        columns
    }

    /// The content of one cell of the grid.
    ///
    /// Text is the grid's own cell layout, which takes its colour from the
    /// row, so it stays readable on a hovered row in high contrast. A tone
    /// of the app's own (a finished task, a date that has passed) is added
    /// only where the theme has tones to tell apart.
    fn render_cell(&self, cell: DataGridCell, cx: &Context<Self>) -> AnyElement {
        let (Some(row), Some(column)) = (
            self.rows.get(cell.row()),
            self.columns.get(cell.column()).copied(),
        ) else {
            return div().into_any_element();
        };
        let theme = cx.fluent();
        let colors = &theme.colors;
        let toned = !theme.appearance.is_high_contrast();
        let (quiet, quieter, danger) = (
            colors.neutral_foreground_2,
            colors.neutral_foreground_3,
            colors.status_danger_foreground_1,
        );
        let strong = theme.font_weight.semibold;
        let task = row.id;
        let done = row.status == Status::Done;
        match column {
            Column::Done => Checkbox::new(row_part(id::DONE, task))
                .checked(done)
                .accessibility_label(format!("{} is done", row.title))
                .on_change(cx.listener(move |tasks, _: &CheckboxState, _, cx| {
                    tasks.toggle_done(task, cx);
                }))
                .into_any_element(),
            Column::Title => cell
                .layout(row.title.clone())
                .when(done && toned, |title| title.text_color(quiet))
                .into_any_element(),
            Column::Status => labels::status_badge("badge", row.status).into_any_element(),
            Column::Priority => labels::priority_badge("badge", row.priority).into_any_element(),
            Column::Due => match &row.due {
                Some(due) if row.overdue => cell
                    .layout(due.clone())
                    .font_weight(strong)
                    .when(toned, |due| due.text_color(danger))
                    .into_any_element(),
                Some(due) => cell.layout(due.clone()).into_any_element(),
                None => cell
                    .layout("No date")
                    .when(toned, |due| due.text_color(quieter))
                    .into_any_element(),
            },
            Column::Assignee => match &row.assignee {
                Some((person, name, initials)) => cell
                    .layout(name.clone())
                    .media(
                        Avatar::new("avatar")
                            .name(name.clone())
                            .initials(initials.clone())
                            .with_avatar_size(AvatarSize::Size24)
                            .with_color(labels::avatar_color(*person))
                            .when_some(labels::portrait(name), Avatar::image),
                    )
                    .into_any_element(),
                None => cell
                    .layout("Unassigned")
                    .when(toned, |name| name.text_color(quieter))
                    .into_any_element(),
            },
            Column::Project => cell
                .layout(row.project.clone())
                .when(toned, |project| project.text_color(quiet))
                .into_any_element(),
            Column::More => self.render_menu(row, cx).into_any_element(),
        }
    }

    /// A task's menu: what the panel can do to it, without opening it. It
    /// opens from the button at the end of the row, and at the pointer from
    /// a secondary click anywhere on the row.
    fn render_menu(&self, row: &Row, cx: &Context<Self>) -> Menu {
        let task = row.id;
        let done = row.status == Status::Done;
        let statuses = Status::ALL
            .into_iter()
            .fold(MenuList::new(), |list, status| {
                let value = labels::status_value(status);
                list.entry(
                    MenuItem::new(
                        menu_choice(id::menu::STATUS, &value),
                        labels::status_label(status),
                    )
                    .radio(row.status == status)
                    .persist_on_click(false)
                    .on_change(cx.listener(move |tasks, _: &bool, _, cx| {
                        tasks.set_status(task, status, cx);
                    })),
                )
            });
        let priorities = Priority::ALL
            .into_iter()
            .fold(MenuList::new(), |list, priority| {
                let value = labels::priority_value(priority);
                list.entry(
                    MenuItem::new(
                        menu_choice(id::menu::PRIORITY, &value),
                        labels::priority_label(priority),
                    )
                    .radio(row.priority == priority)
                    .persist_on_click(false)
                    .on_change(cx.listener(move |tasks, _: &bool, _, cx| {
                        tasks.update_task(task, cx, |draft| draft.priority = priority);
                    })),
                )
            });
        let projects = self
            .store
            .read(cx)
            .document()
            .projects()
            .filter(|project| !project.is_archived() || project.id() == row.project_id)
            .fold(MenuList::new(), |list, project| {
                let id = project.id();
                let value = labels::project_value(id);
                list.entry(
                    MenuItem::new(
                        menu_choice(id::menu::MOVE, &value),
                        project.name().to_owned(),
                    )
                    .radio(row.project_id == id)
                    .persist_on_click(false)
                    .on_change(cx.listener(move |tasks, _: &bool, _, cx| {
                        tasks.move_task(task, id, cx);
                    })),
                )
            });

        let open = self.menu == Some(task);
        let selected_hc = self.open == Some(task) && cx.fluent().appearance.is_high_contrast();
        let more_button = Button::new(row_part(id::MORE, task))
            .subtle()
            .small()
            .accessibility_label(format!("Actions for {}", row.title));
        let more_button = if selected_hc {
            // On a selected High Contrast row (`#1aebff` highlight fill), a
            // subtle button's white rest icon drops to 1.5:1 contrast; paint
            // it in the row's selected foreground (`#000000`) instead.
            more_button.icon_element(
                gpui_fluent_ui::component::Icon::new(IconName::MoreHorizontal)
                    .with_color(cx.fluent().colors.neutral_foreground_1_selected),
            )
        } else {
            more_button.icon(IconName::MoreHorizontal)
        };
        let menu = Menu::new(row_part(id::MENU, task))
            .trigger_with_tooltip(
                more_button,
                // The button already has a name that says which task; the
                // tooltip is for the eye.
                Tooltip::new(row_part(id::MORE_TIP, task), "More actions")
                    .with_relationship(TooltipRelationship::Inaccessible),
            )
            .open(open)
            .on_open_change(cx.listener(move |tasks, open: &bool, _, cx| {
                if *open {
                    tasks.menu = Some(task);
                    tasks.menu_at = None;
                } else if tasks.menu == Some(task) {
                    tasks.menu = None;
                    tasks.menu_at = None;
                }
                cx.notify();
            }));
        let menu = match self.menu_at.filter(|_| open) {
            Some(pointer) => menu.at(pointer),
            None => menu,
        };
        menu.has_icons(true)
            .item(
                MenuItem::new(id::menu::OPEN, "Open")
                    .icon(IconName::Open)
                    .on_click(cx.listener(move |tasks, _, window, cx| {
                        tasks.open_task(task, window, cx);
                    })),
            )
            .item(
                MenuItem::new(
                    id::menu::COMPLETE,
                    if done { "Reopen" } else { "Mark as done" },
                )
                .icon(if done {
                    IconName::Circle
                } else {
                    IconName::Checkmark
                })
                .on_click(cx.listener(move |tasks, _, _, cx| tasks.toggle_done(task, cx))),
            )
            .divider()
            .item(MenuItem::new(id::menu::STATUS, "Status").submenu(statuses))
            .item(MenuItem::new(id::menu::PRIORITY, "Priority").submenu(priorities))
            .item(MenuItem::new(id::menu::MOVE, "Move to project").submenu(projects))
            .divider()
            .item(
                MenuItem::new(id::menu::DUPLICATE, "Duplicate")
                    .icon(IconName::Copy)
                    .on_click(cx.listener(move |tasks, _, _, cx| tasks.duplicate(task, cx))),
            )
            .divider()
            .item(
                MenuItem::new(id::menu::DELETE, "Delete\u{2026}")
                    .icon(IconName::Delete)
                    .on_click(cx.listener(move |_, _, _, cx| {
                        cx.emit(Request::DeleteTask(task));
                    })),
            )
    }

    fn render_empty(&self, document: &Document, cx: &Context<Self>) -> impl IntoElement + use<> {
        let new_task = || {
            Button::new(id::NEW_TASK)
                .when(self.open.is_none(), Button::primary)
                .icon(IconName::Add)
                .label("New task")
                .on_click(cx.listener(|tasks, _, window, cx| tasks.new_task(window, cx)))
        };
        if self.has_filters() {
            return EmptyState::new(id::EMPTY, "No tasks match these filters")
                .icon(IconName::Filter)
                .body("Change a filter, or clear them all to see every task here.")
                .action(
                    Button::new(id::CLEAR)
                        .label("Clear filters")
                        .on_click(cx.listener(|tasks, _, window, cx| {
                            tasks.clear_filters(window, cx);
                        })),
                );
        }
        if matches!(self.scope, Scope::All | Scope::Today)
            && document.projects().all(|project| project.is_archived())
        {
            return EmptyState::new(id::EMPTY, "Create a project to add tasks")
                .icon(IconName::Folder)
                .body(if document.projects().len() == 0 {
                    "Every task belongs to a project. Give your first project a name to get started."
                } else {
                    "All projects are archived. Create a project or restore one from the overview."
                })
                .action(
                    Button::new("empty-new-project")
                        .primary()
                        .icon(IconName::Add)
                        .label("New project")
                        .on_click(cx.listener(|_, _, _, cx| cx.emit(Request::NewProject))),
                );
        }
        match self.scope {
            Scope::Project(id) => {
                let archived = document
                    .project(id)
                    .is_some_and(|project| project.is_archived());
                let state =
                    EmptyState::new(id::EMPTY, "This project has no tasks").icon(if archived {
                        IconName::Archive
                    } else {
                        IconName::TaskListLtr
                    });
                if archived {
                    state.body("Restore the project to add tasks to it.")
                } else {
                    state
                        .body("Add the first thing that needs doing.")
                        .action(new_task())
                }
            }
            Scope::Mine => EmptyState::new(id::EMPTY, "Nothing is assigned to you")
                .icon(IconName::CheckmarkCircle)
                .body("Open tasks assigned to you appear here."),
            Scope::Completed => EmptyState::new(id::EMPTY, "No completed tasks yet")
                .icon(IconName::CheckmarkCircle)
                .body("Mark a task as done to see it here. You can reopen it at any time."),
            Scope::Today => EmptyState::new(id::EMPTY, "Nothing is due today")
                .icon(IconName::CalendarLtr)
                .body("Add a task here to set its due date to today.")
                .action(new_task()),
            Scope::Overdue => EmptyState::new(id::EMPTY, "Nothing is overdue")
                .icon(IconName::CheckmarkCircle)
                .body("Open tasks whose due date has passed appear here."),
            Scope::Unassigned => EmptyState::new(id::EMPTY, "Every open task has an assignee")
                .icon(IconName::Person)
                .body("Open tasks with nobody assigned appear here."),
            Scope::All => EmptyState::new(id::EMPTY, "Add your first task")
                .icon(IconName::TaskListLtr)
                .body("Give your task a name, then set a due date or add a checklist.")
                .action(new_task()),
        }
    }
}

/// What the card the list is in keeps between its edge and the list: the
/// step a card of the active density pads itself by, stated here because
/// the columns the list has room for are counted from it.
fn list_inset(cx: &App) -> Step {
    surface::padding(cx)
}

/// How the list's filters are laid out.
#[derive(Clone, Copy, PartialEq, Debug)]
enum FilterLine {
    /// On one line, each as wide as its kind is.
    Own,
    /// On the page's columns, the same number of them each.
    Columns(FilterColumns),
}

/// Filters laid on the page's columns: each over `span` of the list's card,
/// the gutter between two, and the card's padding taken from the first and
/// the last of a line, so that every split between two filters is a column
/// line of the page.
#[derive(Clone, Copy, PartialEq, Debug)]
struct FilterColumns {
    per_line: u16,
    span: Pixels,
    inset: Pixels,
    gutter: Pixels,
}

impl FilterColumns {
    /// How wide the filter at `index` is.
    fn width(self, index: usize) -> Pixels {
        let place = index % usize::from(self.per_line);
        let mut width = self.span;
        if place == 0 {
            width -= self.inset;
        }
        if place + 1 == usize::from(self.per_line) {
            width -= self.inset;
        }
        width
    }
}

impl FilterLine {
    /// The layout of `count` filters, the first of them the text filter, in
    /// a list on the page whose columns are `lines`, in a card padded by
    /// `inset`, where `gap` parts one filter from the next on one line.
    fn fitting(count: u16, lines: GridLines, inset: Pixels, gap: Pixels) -> Self {
        let width = lines.content_width() - inset * 2.;
        let others = f32::from(count.saturating_sub(1));
        let own = layout::FILTER_TEXT_WIDTH + (layout::FILTER_WIDTH + gap) * others;
        if own <= width {
            return Self::Own;
        }
        // As many to a line as divide the page's columns evenly and leave
        // each filter its least width.
        let columns = lines.columns();
        let per_line = (1..=columns.min(count))
            .rev()
            .filter(|per_line| columns.is_multiple_of(*per_line))
            .find(|per_line| lines.span_width(columns / per_line) - inset >= layout::FILTER_LEAST)
            .unwrap_or(1);
        Self::Columns(FilterColumns {
            per_line,
            span: lines.span_width(columns / per_line),
            inset,
            gutter: lines.gutter(),
        })
    }
}

/// A filter's width: its own, or its columns'.
fn sized<E: Styled>(filter: E, own: Pixels, line: FilterLine, index: usize) -> E {
    match line {
        FilterLine::Own => filter.w(own),
        FilterLine::Columns(columns) => filter.w(columns.width(index)).min_w_0(),
    }
}

fn row(document: &Document, task: &Task, today: Date) -> Row {
    Row {
        id: task.id(),
        title: task.title().to_owned().into(),
        status: task.status(),
        priority: task.priority(),
        due: labels::due_label(task, today),
        overdue: labels::is_overdue(task, today),
        project: document
            .project(task.project())
            .map(|project| project.name().to_owned())
            .unwrap_or_default()
            .into(),
        project_id: task.project(),
        assignee: task
            .assignee()
            .and_then(|id| document.person(id))
            .map(|person| {
                (
                    person.id(),
                    person.name().to_owned().into(),
                    person.initials().into(),
                )
            }),
    }
}

impl Render for Tasks {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let short = window.viewport_size().height < layout::window_minimum().height;
        let phone = short || SizeClass::of_region(window, cx) == SizeClass::Small;
        let width = self.list_width(window, cx);
        let theme = cx.fluent();
        // What the grid puts on each side of a cell's content, which decides
        // how many columns fit, less the trailing scrollbar gutter reserved on
        // the actions column.
        let inset = theme.spacing.horizontal.s;
        self.columns = self.columns(Columns::fitting(
            width - Step::M.pixels(),
            inset,
            self.scope != Scope::Completed,
            self.offers_assignee(cx),
        ));
        let cx = &*cx;
        let space = Space::of(cx);
        let store = self.store.clone();
        let store = store.read(cx);
        let document = store.document();
        let sort = self
            .columns
            .iter()
            .position(|column| column.sort_key() == Some(self.sort.key))
            .map(|column| {
                DataGridSort::new(
                    column,
                    match self.sort.direction {
                        planner_core::SortDirection::Ascending => DataGridSortDirection::Ascending,
                        planner_core::SortDirection::Descending => {
                            DataGridSortDirection::Descending
                        }
                    },
                )
            });
        // The row drawn selected is the task in the panel.
        let open = self
            .open
            .and_then(|task| self.rows.iter().position(|row| row.id == task));

        let grid = DataGrid::new(id::GRID, &self.grid)
            .accessibility_label(self.title(document))
            .columns(self.columns.iter().map(|column| column.model()))
            .row_count(self.rows.len())
            .row_id({
                let rows = self.rows.clone();
                move |row| row_part(id::ROW, rows[row].id)
            })
            .cell(cx.processor(|tasks: &mut Self, cell: DataGridCell, _, cx| {
                tasks.render_cell(cell, cx)
            }))
            // One row can be the selected one, with no column to select it
            // by: it is the open task's, and opening is what a row does.
            .with_selection_mode(DataGridSelectionMode::Single)
            .selection_column(false)
            // Fluent's brand-selected row is the page's black in high
            // contrast, with a line under it; its neutral one is filled with
            // the highlight, which is what tells the open task there.
            .with_selection_appearance(if theme.appearance.is_high_contrast() {
                DataGridSelectionAppearance::Neutral
            } else {
                DataGridSelectionAppearance::Brand
            })
            .selected_rows(open)
            .on_row_activate(
                cx.listener(|tasks, event: &DataGridRowActivation, window, cx| {
                    if let Some(task) = tasks.rows.get(event.row()).map(|row| row.id) {
                        tasks.open_task(task, window, cx);
                    }
                }),
            )
            .sort(sort)
            .on_sort_change(
                cx.listener(|tasks, sort: &DataGridSort, _, cx| tasks.sort_by(*sort, cx)),
            )
            .on_row_secondary_click(cx.listener(|tasks, press: &DataGridRowPress, _, cx| {
                let Some(row) = tasks.rows.get(press.row()) else {
                    return;
                };
                tasks.menu = Some(row.id);
                tasks.menu_at = Some(press.position());
                cx.notify();
            }));

        // Text, priority and tag are always available.
        let filters = 3
            + u16::from(self.scope != Scope::Completed)
            + u16::from(self.offers_assignee(cx))
            + u16::from(self.offers_due());
        let line = FilterLine::fitting(
            filters,
            GridLines::of_width(region_width(window, cx)),
            list_inset(cx).pixels(),
            space.close.pixels(),
        );
        let empty_unfiltered = self.rows.is_empty() && !self.has_filters();
        let list = surface::card(id::LIST, cx)
            .p(list_inset(cx))
            .gap(space.group)
            .when(!short, |card| card.flex_1().min_h_0())
            .when(
                !empty_unfiltered && (!phone || self.filters_expanded),
                |list| list.child(self.render_toolbar(document, line, cx)),
            );
        // In a short viewport the whole page can scroll. Keep a bounded
        // viewport for the virtual grid even with the filters expanded.
        let body = || {
            if short {
                div().h(layout::TASK_BODY_MIN_HEIGHT).flex_none()
            } else {
                div().flex_1().min_h_0()
            }
        };
        let list = if self.rows.is_empty() {
            // Keep Clear filters in reach on phones by dropping the unused header.
            list.when(!phone && !empty_unfiltered, |list| {
                list.child(grid.flex_none())
            })
            .child(body().child(self.render_empty(document, cx)))
        } else {
            // Shift+F10 / Menu key opens the focused task row's menu at the
            // row's action trigger, matching right-click parity.
            list.child(
                body()
                    .flex()
                    .flex_col()
                    .on_action(cx.listener(|tasks, _: &ShowContextMenu, _, cx| {
                        let Some(index) = tasks.grid.read(cx).active_row() else {
                            return;
                        };
                        let Some(row) = tasks.rows.get(index) else {
                            return;
                        };
                        tasks.menu = Some(row.id);
                        tasks.menu_at = None;
                        cx.notify();
                    }))
                    .child(grid.flex_1().min_h_0()),
            )
        };
        let archived = match self.scope {
            Scope::Project(id) => document
                .project(id)
                .is_some_and(|project| project.is_archived()),
            _ => false,
        };

        self.render_page(document, phone, cx)
            .when(!short, Page::fill)
            .child(
                stack(rhythm::GROUP)
                    .when(!short, |group| group.flex_1().min_h_0())
                    .children(archived.then(|| {
                        MessageBar::new(
                            id::ARCHIVED,
                            "Existing tasks are still available. Restore the project to add tasks.",
                        )
                        .title("This project is archived")
                    }))
                    .child(list),
            )
    }
}
