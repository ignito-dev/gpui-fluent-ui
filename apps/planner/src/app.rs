//! The shell: the window's title bar, navigation and search, and whichever
//! screen is showing.
//!
//! The shell owns what belongs to the whole window: where the window is
//! ([`Route`]), the workspace being loaded or failing to load, the two
//! dialogs, the toasts, and the keyboard commands. A screen asks for any of
//! them with a [`Request`].

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use gpui_fluent_ui::assets::IconName;
use gpui_fluent_ui::base::input::{InputEvent, InputState};
use gpui_fluent_ui::base::{
    DialogHandle, Scrollbar, ScrollbarMode, Sheet, TestSupportExt as _, h_flex, v_flex,
};
use gpui_fluent_ui::component::layout::{
    AppFrame, GridLines, NAVIGATION_WIDTH, NavigationToggle, Page, READING_WIDTH, Section,
    SizeClass, Space as LayoutSpace, is_navigation_folded, is_navigation_shown,
    part as layout_part, region_width, show_navigation, stack,
};
use gpui_fluent_ui::component::virtual_list::scrollbar_styles;
use gpui_fluent_ui::component::{
    Avatar, AvatarSize, Badge, BadgeAppearance, BadgeShape, BadgeSize, Button, ContextMenu, Dialog,
    Icon, Menu, MenuItem, MenuList, MessageBar, MessageBarIntent, Nav, NavAction, NavItem,
    NavSectionHeader, SearchBox, Sizable as _, Skeleton, SkeletonItem, SurfacePlacement, Text,
    TextAlignment, TextRole, TextTone, TitleBar, Toast, ToastIntent, Toaster, ToasterState,
    Tooltip, TooltipRelationship, control_size,
};
use gpui_fluent_ui::theme::ActiveFluentTheme as _;
use gpui_fluent_ui::{
    AnyElement, App, AppContext as _, Context, ElementId, Entity, FocusHandle, Focusable as _,
    InteractiveElement as _, IntoElement, ParentElement as _, Pixels, Point, Render, ScrollHandle,
    SharedString, StatefulInteractiveElement as _, Styled as _, Subscription, Task, Window, canvas,
    deferred, div, prelude::FluentBuilder as _,
};
use planner_core::{
    Command, Date, Document, FORMAT_VERSION, LoadOutcome, ModelError, ProjectId, SearchHit, Status,
    Storage, StorageError, TaskId, Workspace, WorkspaceMode,
};

use crate::form::EmptyState;
use crate::labels;
use crate::layout;
use crate::metrics::Space;
use crate::motion;
use crate::overview::Overview;
use crate::projects::NewProject;
use crate::route::{Request, Route, Scope};
use crate::settings::SettingsScreen;
use crate::shortcuts;
use crate::store::{Store, StoreEvent};
use crate::surface;
use crate::tasks::Tasks;

/// How long a toast stays. Fluent's default is three seconds; Planner's name
/// the thing that changed, which takes longer to read.
const TOAST_TIMEOUT: Duration = Duration::from_secs(5);

/// Deferred paint priority for the narrow-window overlay task panel, matching
/// Fluent's overlay `Drawer` so dialogs and popups paint above it.
const OVERLAY_PRIORITY: usize = 9;

/// Element ids a test finds the shell's parts by.
pub mod id {
    use gpui_fluent_ui::ElementId;

    use crate::route::Route;

    /// The navigation's row for `route`: `nav/<the route's value>`. Two of
    /// the destinations are named as their screens are, so a row's id is
    /// not its value.
    pub fn nav_row(route: Route) -> ElementId {
        ElementId::Name(format!("nav/{}", route.value()).into())
    }

    pub const WINDOW: &str = "planner";
    pub const NAVIGATION: &str = "navigation";
    /// The `Nav` inside the navigation region.
    pub const NAV: &str = "nav";
    pub const NAVIGATION_TOGGLE: &str = super::layout_part::NAVIGATION_TOGGLE;
    pub const SEARCH: &str = "global-search";
    pub const PROFILE_TITLE: &str = "profile-title";
    pub const PROFILE_AVATAR: &str = "profile-avatar";
    pub const MODE: &str = "workspace-mode";
    pub const ACCOUNT: &str = "account";
    pub const ACCOUNT_MENU: &str = "account-menu";
    pub const ACCOUNT_TIP: &str = "account-tip";
    pub const ACCOUNT_SWITCH: &str = "account-switch";
    pub const ACCOUNT_SETTINGS: &str = "account-settings";
    /// A person in the account menu: `account-person/<id>`.
    pub const ACCOUNT_PERSON: &str = "account-person";
    /// The navigation's row that starts a project.
    pub const NEW_PROJECT: &str = "new-project";
    pub const LOADING: &str = "loading";
    pub const LOAD_FAILED: &str = "load-failed";
    pub const LOAD_FAILED_DETAIL: &str = "load-failed-detail";
    pub const RETRY_LOAD: &str = "retry-load";
    pub const SAVE_FAILED: &str = "save-failed";
    pub const RETRY_SAVE: &str = "retry-save";
    pub const SEARCH_RESULTS: &str = "search-results";
    pub const NO_RESULTS: &str = "no-results";
    pub const CONFIRM: &str = "confirm-delete";
    pub const CONFIRM_DELETE: &str = "confirm-delete-button";
    pub const CONFIRM_CANCEL: &str = "confirm-cancel-button";
    /// The overlay host and backdrop used when the task panel floats over a
    /// narrow page instead of squeezing the task list.
    pub const PANEL_OVERLAY: &str = "task-panel-overlay";
    pub const PANEL_BACKDROP: &str = "task-panel-backdrop";
    /// The cards the two kinds of result are listed in.
    pub const RESULT_PROJECTS: &str = "result-projects";
    pub const RESULT_TASKS: &str = "result-tasks";
    /// A project in the search results: `("result-project", id)`.
    pub const RESULT_PROJECT: &str = "result-project";
    /// A project search result's context menu: `("result-project-menu", id)`.
    pub const RESULT_PROJECT_MENU: &str = "result-project-menu";
    /// A task in the search results: `("result-task", id)`.
    pub const RESULT_TASK: &str = "result-task";
    /// A task search result's context menu: `("result-task-menu", id)`.
    pub const RESULT_TASK_MENU: &str = "result-task-menu";
    /// The row of a result.
    pub const RESULT_ROW: &str = "result-row";
    /// Why a search result matched when the query was not in its title.
    pub const RESULT_MATCH: &str = "result-match";
    /// What a result is in, and its status: in the row of each result,
    /// from a column of the page on.
    pub const RESULT_DETAIL: &str = "result-detail";

    /// Items of a search result's context menu.
    pub mod result_menu {
        pub const OPEN: &str = "result-menu-open";
        pub const COMPLETE: &str = "result-menu-complete";
        pub const DUPLICATE: &str = "result-menu-duplicate";
        pub const ARCHIVE: &str = "result-menu-archive";
        pub const DELETE: &str = "result-menu-delete";
    }
}

/// What the shell is asking about before it deletes.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Doomed {
    Task(TaskId, SharedString),
    Project(ProjectId, SharedString, usize),
}

/// The workspace, once it is open, and the screens over it.
struct Open {
    store: Entity<Store>,
    route: Route,
    tasks: Entity<Tasks>,
    overview: Entity<Overview>,
    settings: Entity<SettingsScreen>,
    new_project: Entity<NewProject>,
    toaster: Entity<ToasterState>,
    confirm: DialogHandle,
    doomed: Option<Doomed>,
    navigation_scroll: ScrollHandle,
    results_scroll: ScrollHandle,
    /// Focus scope around the docked navigation region so `navigate` can keep
    /// focus on a docked navigation row while re-anchoring unmounted controls.
    nav_focus: FocusHandle,
    /// Modal focus trap root for the narrow-window overlay task panel.
    panel_trap: FocusHandle,
    _subscriptions: Vec<Subscription>,
}

/// A workspace load error separated into calm recovery copy and technical
/// detail so parser internals are not spliced into user-facing prose.
#[derive(Clone, Debug)]
struct LoadFailure {
    raw: SharedString,
    summary: SharedString,
    path: Option<SharedString>,
    detail: Option<SharedString>,
}

impl LoadFailure {
    fn from_storage(error: &StorageError) -> Self {
        let raw: SharedString = error.to_string().into();
        let file_recovery = "Your workspace file could not be read and has not been changed. \
             Move it aside or repair it, then try again; Planner starts a new workspace when \
             the file is not there.";
        match error {
            StorageError::NoDataDirectory => Self {
                raw,
                summary: "Planner could not find your data folder. Set PLANNER_DATA_FILE to the \
                          file Planner should keep your workspace in, then start Planner again."
                    .into(),
                path: None,
                detail: None,
            },
            StorageError::Io {
                operation,
                path,
                source,
            } => Self {
                raw,
                summary: file_recovery.into(),
                path: Some(path.display().to_string().into()),
                detail: Some(format!("Could not {operation}: {source}").into()),
            },
            StorageError::Decode { path, source } => Self {
                raw,
                summary: file_recovery.into(),
                path: Some(path.display().to_string().into()),
                detail: Some(source.to_string().into()),
            },
            StorageError::UnsupportedVersion { path, version } => {
                let summary = if *version > FORMAT_VERSION {
                    "Your workspace file was saved by a newer version of Planner and has not been \
                     changed. Update Planner to open it, or move the file aside to start a new \
                     workspace."
                } else {
                    file_recovery
                };
                Self {
                    raw,
                    summary: summary.into(),
                    path: Some(path.display().to_string().into()),
                    detail: Some(
                        format!(
                            "Format version {version} (this build supports formats 1 to {FORMAT_VERSION})"
                        )
                        .into(),
                    ),
                }
            }
            StorageError::InvalidDocument { path, problem } => Self {
                raw,
                summary: file_recovery.into(),
                path: Some(path.display().to_string().into()),
                detail: Some(problem.clone().into()),
            },
            StorageError::Encode { path, source } => Self {
                raw,
                summary: file_recovery.into(),
                path: Some(path.display().to_string().into()),
                detail: Some(source.to_string().into()),
            },
        }
    }

    fn from_message(message: impl Into<SharedString>) -> Self {
        let raw = message.into();
        Self {
            summary: "Your workspace could not be opened. Try again.".into(),
            detail: (!raw.is_empty()).then(|| raw.clone()),
            path: None,
            raw,
        }
    }
}

enum Phase {
    /// The file is being read.
    Loading(#[allow(dead_code)] Task<()>),
    /// The file could not be read, or is not a workspace. It is as it was.
    Failed(LoadFailure),
    Open(Box<Open>),
}

pub struct Planner {
    focus: FocusHandle,
    storage: Result<Option<Storage>, LoadFailure>,
    today: Date,
    phase: Phase,
    search: Entity<InputState>,
    /// What had the focus when the search took it, to give it back, and
    /// whether that was in the task panel.
    search_return: Option<(FocusHandle, bool)>,
    /// The last focused handle outside the global search field, observed on
    /// render so pointer clicks and Tab into search record a return target.
    last_non_search_focus: Option<(FocusHandle, bool)>,
    /// Whether the global search field had keyboard focus on the previous
    /// render, so focus/blur transitions work identically in live windows and
    /// inactive test windows.
    search_was_focused: bool,
    /// The focused handle observed on the previous render, used to distinguish
    /// a newly focused handle that has not painted yet from one whose element
    /// unmounted and left keyboard shortcuts orphaned.
    prev_focused: Option<FocusHandle>,
    /// Where the title bar's content starts in the window, as the last
    /// frame laid it out: after the platform's own start padding and, on
    /// macOS, its traffic lights. `None` before the first frame measures it
    /// so the search box never flashes at an unmeasured offset.
    title_bar_start: Rc<Cell<Option<Pixels>>>,
    _subscriptions: Vec<Subscription>,
    #[cfg(feature = "bench-hooks")]
    bench_exit_armed: bool,
}

impl Planner {
    /// Opens the workspace kept in `storage`, or the sample workspace if the
    /// file is not there yet. `today` is the date "today" and "overdue" are
    /// measured from.
    pub fn new(
        storage: Result<Storage, StorageError>,
        today: Date,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        Self::with_storage(storage.map(Some), today, window, cx)
    }

    /// Without a file the sample workspace lives only until the window closes.
    pub fn with_storage(
        storage: Result<Option<Storage>, StorageError>,
        today: Date,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let search =
            cx.new(|cx| InputState::new(window, cx).placeholder("Search tasks and projects"));
        let subscriptions =
            vec![
                cx.subscribe_in(
                    &search,
                    window,
                    |planner, _, event: &InputEvent, _, cx| match event {
                        InputEvent::Change => {
                            if let Some(open) = planner.open() {
                                open.results_scroll.set_offset(Point::default());
                            }
                            cx.notify();
                        }
                        InputEvent::Focus => {
                            if planner.search_return.is_none() {
                                planner.search_return = planner.last_non_search_focus.clone();
                            }
                        }
                        InputEvent::Blur => {
                            planner.search_return = None;
                        }
                        _ => {}
                    },
                ),
            ];
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        let mut planner = Self {
            focus,
            storage: storage.map_err(|error| LoadFailure::from_storage(&error)),
            today,
            phase: Phase::Failed(LoadFailure::from_message(SharedString::default())),
            search,
            search_return: None,
            last_non_search_focus: None,
            search_was_focused: false,
            prev_focused: None,
            title_bar_start: Rc::default(),
            _subscriptions: subscriptions,
            #[cfg(feature = "bench-hooks")]
            bench_exit_armed: false,
        };
        planner.load(window, cx);
        planner
    }

    /// The store, once the workspace is open.
    pub fn store(&self) -> Option<&Entity<Store>> {
        self.open().map(|open| &open.store)
    }

    /// The task list, once the workspace is open.
    pub fn tasks(&self) -> Option<&Entity<Tasks>> {
        self.open().map(|open| &open.tasks)
    }

    /// The settings screen, once the workspace is open.
    pub fn settings(&self) -> Option<&Entity<SettingsScreen>> {
        self.open().map(|open| &open.settings)
    }

    /// The new-project dialog, once the workspace is open.
    pub fn new_project(&self) -> Option<&Entity<NewProject>> {
        self.open().map(|open| &open.new_project)
    }

    /// The toasts, once the workspace is open.
    pub fn toaster(&self) -> Option<&Entity<ToasterState>> {
        self.open().map(|open| &open.toaster)
    }

    /// The global search field.
    pub fn search(&self) -> &Entity<InputState> {
        &self.search
    }

    pub fn route(&self) -> Option<Route> {
        self.open().map(|open| open.route)
    }

    pub fn is_navigation_shown(&self, window: &Window, cx: &App) -> bool {
        self.open().is_some() && is_navigation_shown(window, cx)
    }

    /// What went wrong reading the file, while the window is showing that.
    pub fn load_error(&self) -> Option<&SharedString> {
        match &self.phase {
            Phase::Failed(failure) => Some(&failure.raw),
            _ => None,
        }
    }

    fn open(&self) -> Option<&Open> {
        match &self.phase {
            Phase::Open(open) => Some(open),
            _ => None,
        }
    }

    fn open_mut(&mut self) -> Option<&mut Open> {
        match &mut self.phase {
            Phase::Open(open) => Some(open),
            _ => None,
        }
    }

    /// Reads the file off the main thread and shows what it held.
    fn load(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Re-anchor focus to the window root when leaving a failed screen
        // (such as after clicking "Try again") so shortcuts remain active.
        self.focus.focus(window, cx);
        let storage = match &self.storage {
            Ok(storage) => storage.clone(),
            Err(error) => {
                self.phase = Phase::Failed(error.clone());
                return;
            }
        };
        let today = self.today;
        let read = cx.background_spawn({
            let storage = storage.clone();
            async move {
                match storage.as_ref().map(Storage::load).transpose() {
                    // Seed both first-run files and temporary demo sessions.
                    Ok(None | Some(LoadOutcome::Missing(_))) => Workspace::sample(today)
                        .map(|workspace| (workspace, storage.is_some()))
                        .map_err(|error| LoadFailure::from_message(error.to_string())),
                    Ok(Some(outcome)) => Ok((outcome.into_workspace(), false)),
                    Err(error) => Err(LoadFailure::from_storage(&error)),
                }
            }
        });
        self.phase = Phase::Loading(cx.spawn_in(window, async move |planner, cx| {
            let outcome = read.await;
            planner
                .update_in(cx, |planner, window, cx| {
                    match outcome {
                        Ok((workspace, unsaved)) => {
                            planner.show(workspace, storage, unsaved, window, cx);
                        }
                        Err(failure) => planner.phase = Phase::Failed(failure),
                    }
                    cx.notify();
                })
                .ok();
        }));
        cx.notify();
    }

    fn show(
        &mut self,
        workspace: Workspace,
        storage: Option<Storage>,
        unsaved: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let today = self.today;
        let store = cx.new(|cx| Store::new(workspace, storage, today, unsaved, cx));
        shortcuts::bind(&store.read(cx).settings().clone(), cx);
        self.mount_workspace(store, window, cx);
    }

    /// Rebuild the views when switching documents. Task and project IDs are
    /// local to each document, so selections and pending actions cannot carry over.
    fn mount_workspace(
        &mut self,
        store: Entity<Store>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.end_search(window, cx);
        window.set_window_title(&store.read(cx).window_title());
        self.search_return = None;
        self.last_non_search_focus = None;
        let tasks = cx.new(|cx| Tasks::new(&store, window, cx));
        let overview = cx.new(|cx| Overview::new(&store, cx));
        let settings = cx.new(|cx| SettingsScreen::new(&store, window, cx));
        let new_project = cx.new(|cx| NewProject::new(&store, window, cx));
        let subscriptions = vec![
            cx.subscribe_in(&tasks, window, Self::handle_request),
            cx.subscribe_in(&overview, window, Self::handle_request),
            cx.subscribe_in(&settings, window, Self::handle_request),
            cx.subscribe_in(&new_project, window, Self::handle_request),
            cx.subscribe_in(
                &store,
                window,
                |planner, store, event: &StoreEvent, window, cx| {
                    if *event == StoreEvent::ModeChanged {
                        planner.mount_workspace(store.clone(), window, cx);
                        cx.notify();
                        return;
                    }
                    if *event == StoreEvent::SettingsChanged {
                        window.set_window_title(&store.read(cx).window_title());
                        let settings = store.read(cx).settings().clone();
                        shortcuts::bind(&settings, cx);
                    }
                    cx.notify();
                },
            ),
            cx.observe(&store, |_, _, cx| cx.notify()),
        ];
        self.phase = Phase::Open(Box::new(Open {
            store,
            route: Route::Tasks(tasks.read(cx).scope()),
            tasks,
            overview,
            settings,
            new_project,
            toaster: cx.new(|cx| ToasterState::new(cx).with_timeout(Some(TOAST_TIMEOUT))),
            confirm: DialogHandle::new(false),
            doomed: None,
            navigation_scroll: ScrollHandle::new(),
            results_scroll: ScrollHandle::new(),
            nav_focus: cx.focus_handle(),
            panel_trap: cx.focus_handle(),
            _subscriptions: subscriptions,
        }));
        self.focus.focus(window, cx);
    }

    /// Whether the global search field holds a non-whitespace query.
    fn has_search_query(&self, cx: &App) -> bool {
        !self.search.read(cx).value().trim().is_empty()
    }

    /// Re-anchors focus to the window root on the next frame if whatever had
    /// focus is no longer mounted inside the window.
    fn anchor_focus_if_unmounted(&self, window: &mut Window) {
        let root = self.focus.clone();
        window.on_next_frame(move |window, cx| {
            if !root.contains_focused(window, cx) {
                root.focus(window, cx);
            }
        });
    }

    fn report_error(&mut self, title: &str, error: ModelError, cx: &mut Context<Self>) {
        self.notify(
            Toast::new(title.to_owned())
                .body(error.to_string())
                .with_intent(ToastIntent::Error),
            cx,
        );
    }

    fn handle_request<T>(
        &mut self,
        _: &Entity<T>,
        request: &Request,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match request.clone() {
            Request::Navigate(route) => self.navigate(route, window, cx),
            Request::OpenTask(task) => self.open_task(task, window, cx),
            Request::NewProject => self.start_new_project(window, cx),
            Request::DeleteTask(task) => self.confirm_delete_task(task, window, cx),
            Request::DeleteProject(project) => self.confirm_delete_project(project, window, cx),
            Request::Notify(toast) => self.notify(*toast, cx),
        }
    }

    /// Shows a destination, and ends a search that was covering it.
    pub fn navigate(&mut self, route: Route, window: &mut Window, cx: &mut Context<Self>) {
        self.end_search(window, cx);
        if is_navigation_folded(window, cx) && is_navigation_shown(window, cx) {
            show_navigation(false, window, cx);
        }
        let Some(open) = self.open_mut() else { return };
        open.route = route;
        let tasks = open.tasks.clone();
        let nav_focus = open.nav_focus.clone();
        if let Route::Tasks(scope) = route {
            tasks.update(cx, |tasks, cx| tasks.set_scope(scope, cx));
        } else {
            tasks.update(cx, |tasks, cx| tasks.close_task(cx));
        }
        // Keep focus on a docked navigation row when the user navigated from
        // there; otherwise anchor focus to the window root so unmounting the
        // previous screen (Overview card, search result, Ctrl+,, folded nav)
        // never leaves keyboard focus on an unmounted handle.
        if !nav_focus.contains_focused(window, cx) {
            self.focus.focus(window, cx);
        }
        self.anchor_focus_if_unmounted(window);
        cx.notify();
    }

    /// Shows a task in the panel, in its project's list.
    pub fn open_task(&mut self, task: TaskId, window: &mut Window, cx: &mut Context<Self>) {
        let Some(open) = self.open() else { return };
        let Some(project) = open
            .store
            .read(cx)
            .document()
            .task(task)
            .map(|task| task.project())
        else {
            return;
        };
        let tasks = open.tasks.clone();
        // A task opened from the list it is in stays in that list.
        let listed =
            matches!(open.route, Route::Tasks(_)) && tasks.read(cx).shown().contains(&task);
        if !listed || self.has_search_query(cx) {
            let route = if listed {
                open.route
            } else {
                Route::Tasks(Scope::Project(project))
            };
            self.navigate(route, window, cx);
        }
        tasks.update(cx, |tasks, cx| tasks.open_task(task, window, cx));
    }

    fn start_new_project(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if is_navigation_folded(window, cx) && is_navigation_shown(window, cx) {
            show_navigation(false, window, cx);
        }
        if let Some(open) = self.open() {
            let dialog = open.new_project.clone();
            dialog.update(cx, |dialog, cx| dialog.open(window, cx));
        }
    }

    /// Shows a toast. One that names no intent reports something done, and
    /// every one can be dismissed.
    fn notify(&mut self, toast: Toast, cx: &mut Context<Self>) {
        let toast = match toast.intent() {
            Some(_) => toast,
            None => toast.with_intent(ToastIntent::Success),
        }
        .dismissible(true)
        .dismiss_label("Dismiss message");
        if let Some(open) = self.open() {
            let toaster = open.toaster.clone();
            toaster.update(cx, |toaster, cx| {
                toaster.dispatch(toast, cx);
            });
        }
    }

    fn confirm_delete_task(&mut self, task: TaskId, window: &mut Window, cx: &mut Context<Self>) {
        let Some(open) = self.open_mut() else { return };
        let Some(title) = open
            .store
            .read(cx)
            .document()
            .task(task)
            .map(|task| task.title().to_owned())
        else {
            return;
        };
        open.doomed = Some(Doomed::Task(task, title.into()));
        open.confirm.open(window, cx);
        cx.notify();
    }

    fn confirm_delete_project(
        &mut self,
        project: ProjectId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(open) = self.open_mut() else { return };
        let (name, tasks) = {
            let document = open.store.read(cx).document();
            let Some(name) = document
                .project(project)
                .map(|project| project.name().to_owned())
            else {
                return;
            };
            let tasks = document
                .tasks()
                .filter(|task| task.project() == project)
                .count();
            (name, tasks)
        };
        open.doomed = Some(Doomed::Project(project, name.into(), tasks));
        open.confirm.open(window, cx);
        cx.notify();
    }

    /// Deletes what the confirmation dialog named.
    fn delete_doomed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(open) = self.open_mut() else { return };
        let Some(doomed) = open.doomed.take() else {
            return;
        };
        open.confirm.close(window, cx);
        let store = open.store.clone();
        let tasks = open.tasks.clone();
        let route = open.route;
        let deleted = match &doomed {
            Doomed::Task(task, _) => {
                let task = *task;
                let result = store.update(cx, |store, cx| {
                    store.edit(cx, |document, _| document.delete_task(task))
                });
                if result.is_ok() {
                    tasks.update(cx, |tasks, cx| {
                        if tasks.open_task_id() == Some(task) {
                            tasks.close_task(cx);
                        }
                    });
                }
                result
            }
            Doomed::Project(project, _, _) => {
                let project = *project;
                let close_panel = tasks.read(cx).open_task_id().is_some_and(|task_id| {
                    store
                        .read(cx)
                        .document()
                        .task(task_id)
                        .is_some_and(|task| task.project() == project)
                });
                let result = store.update(cx, |store, cx| {
                    store.edit(cx, |document, _| {
                        let mut next = document.clone();
                        let doomed: Vec<TaskId> = next
                            .tasks()
                            .filter(|task| task.project() == project)
                            .map(|task| task.id())
                            .collect();
                        for task in doomed {
                            next.delete_task(task)?;
                        }
                        next.delete_project(project)?;
                        *document = next;
                        Ok(())
                    })
                });
                if result.is_ok() && close_panel {
                    tasks.update(cx, |tasks, cx| tasks.close_task(cx));
                }
                result
            }
        };
        let name = match &doomed {
            Doomed::Task(_, name) | Doomed::Project(_, name, _) => name.clone(),
        };
        match deleted {
            Ok(()) => {
                if let Doomed::Project(project, _, _) = doomed
                    && route == Route::Tasks(Scope::Project(project))
                {
                    self.navigate(Route::Tasks(Scope::All), window, cx);
                }
                self.notify(Toast::new(format!("Deleted \u{201c}{name}\u{201d}")), cx);
            }
            Err(error) => self.notify(
                Toast::new(format!("Could not delete \u{201c}{name}\u{201d}"))
                    .body(error.to_string())
                    .with_intent(ToastIntent::Error),
                cx,
            ),
        }
        // What had the focus may be gone with what was deleted.
        if !self.focus.contains_focused(window, cx) {
            self.focus.focus(window, cx);
        }
        self.anchor_focus_if_unmounted(window);
        cx.notify();
    }

    fn cancel_delete(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(open) = self.open_mut() {
            open.confirm.close(window, cx);
            cx.notify();
        }
    }

    /// Puts the focus in the search, remembering where it was.
    fn focus_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.open().is_none() {
            return;
        }
        if is_navigation_folded(window, cx) && is_navigation_shown(window, cx) {
            show_navigation(false, window, cx);
        }
        let search_focus = self.search.focus_handle(cx);
        if !search_focus.is_focused(window) {
            let in_panel = self
                .open()
                .is_some_and(|open| open.tasks.read(cx).is_panel_focused(window, cx));
            self.search_return = window.focused(cx).map(|focus| (focus, in_panel));
        }
        self.search.update(cx, |search, cx| {
            search.focus(window, cx);
            search.select_all(window, cx);
        });
    }

    /// Empties the search, which shows the screen it was covering again.
    fn end_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(open) = self.open() {
            open.results_scroll.set_offset(Point::default());
        }
        if self.search.read(cx).value().is_empty() {
            return;
        }
        self.search
            .update(cx, |search, cx| search.set_value("", window, cx));
        cx.notify();
    }

    /// Escape: closes the topmost thing that is open. A dialog or an open
    /// list has taken the key already by the time it gets here.
    fn dismiss(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let searching =
            self.search.focus_handle(cx).is_focused(window) || self.has_search_query(cx);
        if searching {
            self.end_search(window, cx);
            match self.search_return.take() {
                // The results covered the panel, and a control of the
                // panel's drawer is not the same one when it is drawn again:
                // the focus goes back to the panel, not to the control.
                Some((_, true)) => {
                    if let Some(open) = self.open() {
                        let tasks = open.tasks.clone();
                        tasks.update(cx, |tasks, cx| tasks.focus_panel(window, cx));
                    }
                }
                Some((focus, false)) => {
                    focus.focus(window, cx);
                    self.anchor_focus_if_unmounted(window);
                }
                None => self.focus.focus(window, cx),
            }
            return;
        }
        if let Some(open) = self.open() {
            let tasks = open.tasks.clone();
            tasks.update(cx, |tasks, cx| tasks.close_task(cx));
        }
    }

    fn close_task(&mut self, cx: &mut Context<Self>) {
        if let Some(open) = self.open() {
            let tasks = open.tasks.clone();
            tasks.update(cx, |tasks, cx| tasks.close_task(cx));
        }
    }

    fn toggle_navigation(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.open().is_none() {
            return;
        }
        show_navigation(!is_navigation_shown(window, cx), window, cx);
    }

    fn new_task(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(open) = self.open() else { return };
        let tasks = open.tasks.clone();
        if !matches!(open.route, Route::Tasks(scope) if scope != Scope::Completed) {
            self.navigate(Route::Tasks(Scope::All), window, cx);
        } else {
            self.end_search(window, cx);
        }
        tasks.update(cx, |tasks, cx| tasks.new_task(window, cx));
    }

    fn complete_task(&mut self, cx: &mut Context<Self>) {
        if let Some(open) = self.open() {
            let tasks = open.tasks.clone();
            tasks.update(cx, |tasks, cx| tasks.toggle_open_task_done(cx));
        }
    }

    /// The title bar: tall, as Windows 11 makes one that holds a search box
    /// and a person's picture, with controls of the medium size at either
    /// density. The frame paints it in the window's base layer.
    ///
    /// The search box lies on the page's columns: the middle ones of the
    /// grid the page has with no task panel open, as many as come nearest
    /// the search's own width. It stays where it is when the panel opens,
    /// and moves with the page when the navigation is hidden.
    fn render_title_bar(&self, window: &Window, navigation: bool, cx: &Context<Self>) -> TitleBar {
        let open = self.open();
        // Title-bar chrome stays at Fluent's medium tier across densities so
        // its 32px controls sit on the 4px row grid inside the 48px bar.
        let toggle = if open.is_some() {
            NavigationToggle::new().medium().into_any_element()
        } else {
            // While no workspace is open there is no navigation to toggle; keep
            // the button in place, disabled, so the brand mark does not shift
            // when loading finishes.
            Tooltip::new("toggle-navigation-tip", "Show navigation")
                .with_relationship(TooltipRelationship::Label)
                .with_placement(SurfacePlacement::Below)
                .trigger(
                    Button::new(id::NAVIGATION_TOGGLE)
                        .subtle()
                        .medium()
                        .icon(IconName::Navigation)
                        .disabled(true),
                )
                .into_any_element()
        };
        let field = || {
            div().id(id::SEARCH).test_support().child(
                SearchBox::new(&self.search)
                    .medium()
                    .accessibility_label("Search tasks and projects")
                    .clear_label("Clear search")
                    // Escape restores the previous focus through Planner.
                    .clear_on_escape(false)
                    .w_full()
                    .min_w_0(),
            )
        };
        let account = open.map(|open| {
            div()
                .mr(LayoutSpace::S)
                .child(self.render_account(open, cx))
        });
        let bar = TitleBar::new().tall().child(toggle);
        // Embedded viewports can be narrower than a native window. Give
        // search the space between navigation and the account button.
        let viewport = window.viewport_size();
        let minimum = layout::window_minimum();
        if viewport.width < minimum.width || viewport.height < minimum.height {
            return bar
                .window_controls(false)
                .when(open.is_some(), |bar| bar.child(field().flex_1().min_w_0()))
                .children(account);
        }
        let theme = cx.fluent();
        let store = open.map(|open| open.store.read(cx));
        let personal_start = self
            .title_bar_start
            .get()
            .filter(|_| store.is_some_and(|store| store.mode() == WorkspaceMode::Personal));
        let bounds = TitleBar::content_bounds(window);
        let search = layout::search_box(bounds, navigation, personal_start);
        let mark = Icon::new(IconName::CheckmarkCircleFilled)
            .with_edge(theme.typography.caption_1.line_height)
            .with_color(theme.colors.compound_brand_foreground_1);
        // Preserve the mode indicator when the centred search field leaves
        // too little room for the wordmark and the full label.
        let available = self.title_bar_start.get().map(|start| search.left - start);
        let wide = available.is_none_or(|width| width >= layout::TITLE_MODE_CLEARANCE);
        let demo = store.is_some_and(|store| store.mode() == WorkspaceMode::Demo);
        let title = store
            .map(Store::window_title)
            .unwrap_or_else(|| "Planner".into());
        let title_width = available.map(|room| (room - layout::TITLE_CHROME).max(Pixels::ZERO));

        bar.child(
            h_flex()
                .gap(Space::of(cx).close)
                .when(!demo || wide, |brand| {
                    brand.child(
                        h_flex().gap(Space::of(cx).tight).child(mark).child(
                            Text::new(title)
                                .with_id(id::PROFILE_TITLE)
                                .with_role(TextRole::Caption1Strong)
                                .truncate()
                                .when_some(title_width, |text, width| text.max_w(width)),
                        ),
                    )
                })
                .when(demo, |brand| {
                    brand.child(
                        Badge::new(id::MODE)
                            .label(if wide { "Multi-user demo" } else { "Demo" })
                            .with_badge_size(BadgeSize::Large)
                            .accessibility_label("Multi-user demo")
                            .with_shape(BadgeShape::Rounded)
                            .with_appearance(BadgeAppearance::Tint),
                    )
                }),
        )
        .when_some(
            open.and_then(|_| self.title_bar_start.get()),
            |bar, start| {
                bar.child(
                    div()
                        .absolute()
                        .top_0()
                        .bottom_0()
                        .left(search.left - start)
                        .flex()
                        .items_center()
                        .child(field().w(search.width)),
                )
            },
        )
        .child(title_bar_probe(self.title_bar_start.clone()))
        .child(div().flex_1())
        .children(account)
    }

    /// The account menu: who Planner is being used as, and the way to
    /// Settings. Planner has no accounts to sign in to, so "account" is the
    /// person whose tasks "My tasks" lists.
    fn render_account(&self, open: &Open, cx: &Context<Self>) -> impl IntoElement + use<> {
        let space = Space::of(cx);
        let store = open.store.read(cx);
        if store.mode() == WorkspaceMode::Personal {
            return Tooltip::new(id::ACCOUNT_TIP, "Profile and settings")
                .with_relationship(TooltipRelationship::Label)
                .with_placement(SurfacePlacement::Below)
                .trigger(
                    Button::new(id::ACCOUNT_SETTINGS)
                        .transparent()
                        .medium()
                        .min_w_0()
                        .px(space.hairline)
                        .child(labels::profile_avatar(
                            id::PROFILE_AVATAR,
                            store,
                            AvatarSize::Size28,
                        ))
                        .on_click(cx.listener(|planner, _, window, cx| {
                            planner.navigate(Route::Settings, window, cx);
                        })),
                )
                .into_any_element();
        }
        let document = store.document();
        let active = document.active_person();
        let people = document.people().fold(MenuList::new(), |list, person| {
            let id = person.id();
            list.entry(
                MenuItem::new(
                    ElementId::Name(format!("{}/{}", id::ACCOUNT_PERSON, id).into()),
                    person.name().to_owned(),
                )
                .radio(active.is_some_and(|active| active.id() == id))
                .persist_on_click(false)
                .on_change(cx.listener(move |planner, _: &bool, _, cx| {
                    planner.use_as(id, cx);
                })),
            )
        });
        let settings = shortcuts::label(store.settings().shortcut(Command::OpenSettings));
        let trigger = Button::new(id::ACCOUNT)
            .transparent()
            .medium()
            .accessibility_label(match active {
                Some(person) => format!("Account: {}", person.name()),
                None => "Account".to_owned(),
            })
            // An avatar is the whole button: a labelled button's least width
            // and inset would leave it adrift in the title bar.
            .min_w_0()
            .px(space.hairline)
            .child(match active {
                Some(person) => Avatar::new("account-avatar")
                    .name(person.name().to_owned())
                    .initials(person.initials())
                    .with_avatar_size(AvatarSize::Size28)
                    .with_color(labels::avatar_color(person.id()))
                    .when_some(labels::portrait(person.name()), Avatar::image),
                None => Avatar::new("account-avatar").with_avatar_size(AvatarSize::Size28),
            });
        Menu::new(id::ACCOUNT_MENU)
            // The button is named for whose account it is; the tooltip says
            // the same to the eye.
            .trigger_with_tooltip(
                trigger,
                Tooltip::new(
                    id::ACCOUNT_TIP,
                    match active {
                        Some(person) => format!("Account: {}", person.name()),
                        None => "Account".to_owned(),
                    },
                )
                .with_relationship(TooltipRelationship::Inaccessible)
                .with_placement(SurfacePlacement::Below),
            )
            .header(match active {
                Some(person) => format!("Using Planner as {}", person.name()),
                None => "Using Planner as nobody".to_owned(),
            })
            .item(MenuItem::new(id::ACCOUNT_SWITCH, "Switch person").submenu(people))
            .divider()
            .item(
                MenuItem::new(id::ACCOUNT_SETTINGS, "Settings")
                    .shortcut(settings)
                    .on_click(cx.listener(|planner, _, window, cx| {
                        planner.navigate(Route::Settings, window, cx);
                    })),
            )
            .into_any_element()
    }

    /// Makes `person` the one "My tasks" lists.
    fn use_as(&mut self, person: planner_core::PersonId, cx: &mut Context<Self>) {
        let Some(open) = self.open() else { return };
        let result = open.store.update(cx, |store, cx| {
            store.edit(cx, |document, _| {
                document.set_active_person(Some(person))?;
                Ok(document
                    .person(person)
                    .map(|person| person.name().to_owned()))
            })
        });
        match result {
            Ok(Some(name)) => {
                self.notify(Toast::new(format!("Now using Planner as {name}")), cx);
            }
            Ok(None) => {}
            Err(error) => self.report_error("Could not switch person", error, cx),
        }
    }

    fn toggle_project_archived(&mut self, project: ProjectId, cx: &mut Context<Self>) {
        let Some(open) = self.open() else { return };
        let result = open.store.update(cx, |store, cx| {
            store.edit(cx, |document, _| {
                let archived = !document
                    .project(project)
                    .ok_or(ModelError::MissingProject(project))?
                    .is_archived();
                document.set_project_archived(project, archived)?;
                let name = document
                    .project(project)
                    .map(|project| project.name().to_owned());
                Ok((archived, name))
            })
        });
        match result {
            Ok((archived, Some(name))) => {
                let verb = if archived { "Archived" } else { "Restored" };
                self.notify(Toast::new(format!("{verb} \u{201c}{name}\u{201d}")), cx);
            }
            Ok((_, None)) => {}
            Err(error) => self.report_error("Could not update project", error, cx),
        }
    }

    fn toggle_task_done(&mut self, task: TaskId, cx: &mut Context<Self>) {
        let Some(open) = self.open() else { return };
        let result = open
            .store
            .update(cx, |store, cx| store.toggle_task_done(task, cx));
        if let Err(error) = result {
            self.report_error("Could not update task", error, cx);
        }
    }

    fn duplicate_task(&mut self, task: TaskId, cx: &mut Context<Self>) {
        let Some(open) = self.open() else { return };
        let result = open.store.update(cx, |store, cx| {
            store.edit(cx, |document, today| {
                let copy = document.duplicate_task(task, today)?;
                Ok(document.task(copy).map(|task| task.title().to_owned()))
            })
        });
        match result {
            Ok(Some(title)) => {
                self.notify(Toast::new(format!("Created \u{201c}{title}\u{201d}")), cx);
            }
            Ok(None) => {}
            Err(error) => self.report_error("Could not duplicate task", error, cx),
        }
    }

    fn render_navigation(
        &self,
        open: &Open,
        folded: bool,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let store = open.store.read(cx);
        let (document, today) = (store.document(), store.today());
        let counts = document.navigation_counts(today);
        let overview = document.overview(today);
        let item = |route: Route, label: SharedString, open_tasks: usize| {
            // A row is named by its label and its count; the count alone is
            // a number of nothing, so the name says what it counts.
            let name = match open_tasks {
                1 => format!("{label}, 1 open task"),
                count => format!("{label}, {count} open tasks"),
            };
            NavItem::new(route.value(), label)
                .with_id(id::nav_row(route))
                .count(open_tasks)
                .accessibility_label(name)
        };
        // A destination's glyph is regular at rest and filled while it is
        // the selected one, as Fluent's navigation is. High contrast keeps
        // the regular glyph: the library draws a selected one in the colour
        // Fluent means for a highlighted row, which there is the row's own
        // black, and the indicator and the label's weight still say which
        // row is selected.
        let filled = !cx.fluent().appearance.is_high_contrast();
        let glyphs = move |item: NavItem, regular: IconName, selected: IconName| {
            let item = item.icon(regular);
            if filled {
                item.selected_icon(selected)
            } else {
                item
            }
        };
        // A project is known by its tile, in the colour it was given, here
        // and wherever else it is named. One that is archived has the glyph
        // of the archive instead: its colour is for work that is under way.
        let project_item = |project: &planner_core::Project| {
            let open_tasks = overview
                .projects
                .get(&project.id())
                .map_or(0, |progress| progress.total() - progress.done());
            let row = item(
                Route::Tasks(Scope::Project(project.id())),
                project.name().to_owned().into(),
                open_tasks,
            );
            if project.is_archived() {
                glyphs(row, IconName::Archive, IconName::ArchiveFilled)
            } else {
                row.icon_element(labels::project_tile("tile", project, AvatarSize::Size20))
            }
        };
        let (active, archived): (Vec<_>, Vec<_>) = document
            .projects()
            .partition(|project| !project.is_archived());
        // While a search is covering the screen, no destination is showing.
        let searching = self.has_search_query(cx);

        let demo = store.mode() == WorkspaceMode::Demo;
        let mut nav = Nav::new(id::NAV)
            .accessibility_label("Main navigation")
            .entry(NavSectionHeader::new("Tasks"))
            .entries(demo.then(|| {
                glyphs(
                    item(
                        Route::Tasks(Scope::Mine),
                        "My tasks".into(),
                        counts.my_tasks,
                    ),
                    IconName::Person,
                    IconName::PersonFilled,
                )
            }))
            .entry(glyphs(
                item(
                    Route::Tasks(Scope::All),
                    "All tasks".into(),
                    counts.open_tasks,
                ),
                IconName::TaskListLtr,
                IconName::TaskListLtrFilled,
            ))
            .entry(glyphs(
                item(
                    Route::Tasks(Scope::Today),
                    "Due today".into(),
                    counts.due_today,
                ),
                IconName::CalendarLtr,
                IconName::CalendarLtrFilled,
            ))
            .entry(glyphs(
                item(
                    Route::Tasks(Scope::Overdue),
                    "Overdue".into(),
                    counts.overdue,
                ),
                IconName::Clock,
                IconName::ClockFilled,
            ))
            .entry(if demo {
                glyphs(
                    item(
                        Route::Tasks(Scope::Unassigned),
                        "Unassigned".into(),
                        counts.unassigned,
                    ),
                    IconName::PersonQuestionMark,
                    IconName::PersonQuestionMarkFilled,
                )
            } else {
                let route = Route::Tasks(Scope::Completed);
                let done = document.tasks().len() - counts.open_tasks;
                glyphs(
                    NavItem::new(route.value(), "Completed")
                        .with_id(id::nav_row(route))
                        .count(done)
                        .accessibility_label(if done == 1 {
                            "Completed, 1 task".to_owned()
                        } else {
                            format!("Completed, {done} tasks")
                        }),
                    IconName::CheckmarkCircle,
                    IconName::CheckmarkCircleFilled,
                )
            })
            .entry(NavSectionHeader::new("Projects"))
            .entries(active.into_iter().map(project_item))
            // A command among the destinations: a row like the ones it adds
            // to.
            .entry(
                NavAction::new(id::NEW_PROJECT, "New project")
                    .icon(IconName::Add)
                    .on_click(cx.listener(|planner, _, window, cx| {
                        planner.start_new_project(window, cx);
                    })),
            );
        if !archived.is_empty() {
            nav = nav
                .entry(NavSectionHeader::new("Archived"))
                .entries(archived.into_iter().map(project_item));
        }
        nav = nav.entry(NavSectionHeader::new("Workspace")).entries(
            [
                (
                    Route::Overview,
                    "Overview",
                    IconName::Board,
                    IconName::BoardFilled,
                ),
                (
                    Route::Settings,
                    "Settings",
                    IconName::Settings,
                    IconName::SettingsFilled,
                ),
            ]
            .map(|(route, label, icon, selected)| {
                glyphs(
                    NavItem::new(route.value(), label).with_id(id::nav_row(route)),
                    icon,
                    selected,
                )
            }),
        );
        if !searching {
            nav = nav.selected_value(open.route.value());
        }
        let nav = nav.on_select(cx.listener(|planner, value: &SharedString, window, cx| {
            let route = planner
                .open()
                .and_then(|open| Route::from_value(open.store.read(cx).document(), value));
            if let Some(route) = route {
                planner.navigate(route, window, cx);
            }
        }));

        if folded {
            // Inside `AppFrame`'s folded overlay `Drawer`, whose body
            // already scrolls and draws its own edge-aligned scrollbar, and
            // lays the navigation out as it is docked.
            return div()
                .id(id::NAVIGATION)
                .test_support()
                .child(nav)
                .into_any_element();
        }

        // Keep the scroll region in block layout so Nav retains its full
        // height. Share its handle with Nav to reveal keyboard focus.
        div()
            .id(id::NAVIGATION)
            .test_support()
            .track_focus(&open.nav_focus)
            .relative()
            .size_full()
            .child(
                div()
                    .id("navigation-scroll")
                    .test_support()
                    .size_full()
                    .overflow_y_scroll()
                    .track_scroll(&open.navigation_scroll)
                    .child(nav.reveal_focused(&open.navigation_scroll)),
            )
            .child(
                Scrollbar::new(&open.navigation_scroll)
                    .styles(scrollbar_styles(cx))
                    .mode(ScrollbarMode::Always),
            )
            .into_any_element()
    }

    fn render_results(
        &self,
        open: &Open,
        window: &Window,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let columns = ResultColumns::of(window, cx);
        let query = self.search.read(cx).value();
        let store = open.store.read(cx);
        let document = store.document();
        let hits = document.search(&query);
        let projects: Vec<_> = hits
            .iter()
            .filter_map(|hit| match hit {
                SearchHit::Project(project) => Some(*project),
                SearchHit::Task(_) => None,
            })
            .collect();
        let tasks: Vec<_> = hits
            .iter()
            .filter_map(|hit| match hit {
                SearchHit::Task(task) => Some(*task),
                SearchHit::Project(_) => None,
            })
            .collect();
        let plural = |count: usize, one: &str, many: &str| match count {
            1 => format!("1 {one}"),
            count => format!("{count} {many}"),
        };

        let trimmed = query.trim();
        let needle = trimmed.to_lowercase();
        let page = Page::new(id::SEARCH_RESULTS)
            .reading()
            .track_scroll(&open.results_scroll)
            .title(format!("Results for \u{201c}{trimmed}\u{201d}"))
            .description(
                // Say what was found, and nothing about what was not.
                match (projects.len(), tasks.len()) {
                    (0, 0) => "No projects or tasks".to_owned(),
                    (0, tasks) => plural(tasks, "task", "tasks"),
                    (projects, 0) => plural(projects, "project", "projects"),
                    (projects, tasks) => format!(
                        "{} and {}",
                        plural(projects, "project", "projects"),
                        plural(tasks, "task", "tasks")
                    ),
                },
            );
        if hits.is_empty() {
            return page.child(
                EmptyState::new(id::NO_RESULTS, format!("Nothing matches \u{201c}{trimmed}\u{201d}"))
                    .icon(IconName::Search)
                    .body("Search looks in task titles, notes and tags, and in project names and descriptions.")
                    .action(
                        Button::new("clear-search")
                            .label("Clear search")
                            .on_click(cx.listener(|planner, _, window, cx| planner.dismiss(window, cx))),
                    ),
            );
        }
        page.children((!projects.is_empty()).then(|| {
            Section::new("Projects").child(surface::card(id::RESULT_PROJECTS, cx).child(
                stack(Space::of(cx).tight).children(projects.iter().map(|project| {
                    let id = project.id();
                    let archived = project.is_archived();
                    let menu = MenuList::new()
                        .has_icons(true)
                        .entry(
                            MenuItem::new(id::result_menu::OPEN, "Open")
                                .icon(IconName::Open)
                                .on_click(cx.listener(move |planner, _, window, cx| {
                                    planner.navigate(Route::Tasks(Scope::Project(id)), window, cx);
                                })),
                        )
                        .entry(
                            MenuItem::new(
                                id::result_menu::ARCHIVE,
                                if archived {
                                    "Restore project"
                                } else {
                                    "Archive project"
                                },
                            )
                            .icon(IconName::Archive)
                            .on_click(cx.listener(
                                move |planner, _, _, cx| {
                                    planner.toggle_project_archived(id, cx);
                                },
                            )),
                        )
                        .divider()
                        .entry(
                            MenuItem::new(id::result_menu::DELETE, "Delete project\u{2026}")
                                .icon(IconName::Delete)
                                .on_click(cx.listener(move |planner, _, window, cx| {
                                    planner.confirm_delete_project(id, window, cx);
                                })),
                        );
                    result_row(
                        columns,
                        (id::RESULT_PROJECT_MENU, id.get()).into(),
                        menu,
                        Button::new((id::RESULT_PROJECT, id.get()))
                            .accessibility_label(format!("Open project {}", project.name()))
                            .on_click(cx.listener(move |planner, _, window, cx| {
                                planner.navigate(Route::Tasks(Scope::Project(id)), window, cx);
                            })),
                        project.name(),
                        project_match_hint(project, &needle),
                        Text::new(if archived {
                            "Archived project".to_owned()
                        } else {
                            project.description().to_owned()
                        })
                        .with_role(TextRole::Body1)
                        .secondary()
                        .truncate()
                        .into_any_element(),
                        None,
                        cx,
                    )
                })),
            ))
        }))
        .children((!tasks.is_empty()).then(|| {
            Section::new("Tasks").child(surface::card(id::RESULT_TASKS, cx).child(
                stack(Space::of(cx).tight).children(tasks.iter().map(|task| {
                    let id = task.id();
                    let done = task.status() == Status::Done;
                    let menu = MenuList::new()
                        .has_icons(true)
                        .entry(
                            MenuItem::new(id::result_menu::OPEN, "Open")
                                .icon(IconName::Open)
                                .on_click(cx.listener(move |planner, _, window, cx| {
                                    planner.open_task(id, window, cx);
                                })),
                        )
                        .entry(
                            MenuItem::new(
                                id::result_menu::COMPLETE,
                                if done { "Reopen" } else { "Mark as done" },
                            )
                            .icon(if done {
                                IconName::Circle
                            } else {
                                IconName::Checkmark
                            })
                            .on_click(cx.listener(
                                move |planner, _, _, cx| {
                                    planner.toggle_task_done(id, cx);
                                },
                            )),
                        )
                        .entry(
                            MenuItem::new(id::result_menu::DUPLICATE, "Duplicate")
                                .icon(IconName::Copy)
                                .on_click(cx.listener(move |planner, _, _, cx| {
                                    planner.duplicate_task(id, cx);
                                })),
                        )
                        .divider()
                        .entry(
                            MenuItem::new(id::result_menu::DELETE, "Delete\u{2026}")
                                .icon(IconName::Delete)
                                .on_click(cx.listener(move |planner, _, window, cx| {
                                    planner.confirm_delete_task(id, window, cx);
                                })),
                        );
                    result_row(
                        columns,
                        (id::RESULT_TASK_MENU, id.get()).into(),
                        menu,
                        Button::new((id::RESULT_TASK, id.get()))
                            .accessibility_label(format!("Open task {}", task.title()))
                            .on_click(cx.listener(move |planner, _, window, cx| {
                                planner.open_task(id, window, cx);
                            })),
                        task.title(),
                        task_match_hint(document, task, &needle),
                        Text::new(project_name(document, task.project()))
                            .with_role(TextRole::Body1)
                            .secondary()
                            .truncate()
                            .into_any_element(),
                        Some(labels::status_badge("status", task.status()).into_any_element()),
                        cx,
                    )
                })),
            ))
        }))
    }

    fn render_confirm(&self, open: &Open, cx: &Context<Self>) -> impl IntoElement + use<> {
        let (title, description): (SharedString, SharedString) = match &open.doomed {
            Some(Doomed::Task(_, title)) => (
                format!("Delete \u{201c}{title}\u{201d}?").into(),
                "The task, its notes and its checklist are removed. This cannot be undone.".into(),
            ),
            Some(Doomed::Project(_, name, 0)) => (
                format!("Delete \u{201c}{name}\u{201d}?").into(),
                "The project is removed. This cannot be undone.".into(),
            ),
            Some(Doomed::Project(_, name, tasks)) => (
                format!("Delete \u{201c}{name}\u{201d}?").into(),
                format!(
                    "The project and its {} are removed. This cannot be undone. \
                     To keep the tasks, archive the project instead.",
                    if *tasks == 1 {
                        "1 task".to_owned()
                    } else {
                        format!("{tasks} tasks")
                    }
                )
                .into(),
            ),
            None => (SharedString::default(), SharedString::default()),
        };
        Dialog::new(id::CONFIRM, &open.confirm)
            .title(title)
            .description(description)
            .action(
                Button::new(id::CONFIRM_CANCEL)
                    .medium()
                    .label("Cancel")
                    .on_click(cx.listener(|planner, _, window, cx| {
                        planner.cancel_delete(window, cx);
                    })),
            )
            .action(
                Button::new(id::CONFIRM_DELETE)
                    .medium()
                    .primary()
                    .label("Delete")
                    .on_click(cx.listener(|planner, _, window, cx| {
                        planner.delete_doomed(window, cx);
                    })),
            )
    }

    fn render_open(&self, open: &Open, window: &Window, cx: &mut Context<Self>) -> AppFrame {
        let searching = self.has_search_query(cx);
        let on_tasks = !searching && matches!(open.route, Route::Tasks(_));
        let screen = if searching {
            self.render_results(open, window, cx).into_any_element()
        } else {
            match open.route {
                Route::Tasks(_) => open.tasks.clone().into_any_element(),
                Route::Overview => open.overview.clone().into_any_element(),
                Route::Settings => open.settings.clone().into_any_element(),
            }
        };
        // What the page fades in as: another destination, or the results of
        // a search, is another page.
        let page = ElementId::Name(if searching {
            "page/search".into()
        } else {
            format!("page/{}", open.route.value()).into()
        });
        let save_error = open.store.read(cx).save_error().cloned();
        let store = open.store.clone();
        let tasks = open.tasks.read(cx);
        let content_bounds = TitleBar::content_bounds(window);
        let window_w = content_bounds.size.width;
        let folded = window_w < layout::INLINE_NAVIGATION_FROM.min_width();
        let navigation_beside =
            !folded && (is_navigation_folded(window, cx) || is_navigation_shown(window, cx));
        let nav_offset = if navigation_beside {
            NAVIGATION_WIDTH
        } else {
            Pixels::ZERO
        };
        let available_page = window_w - nav_offset;
        let task_open = on_tasks && tasks.open_task_id().is_some();
        let overlay_panel = task_open && available_page < layout::panel_inline_width();
        let panel = tasks.panel().clone();
        let page_content = div()
            .relative()
            .size_full()
            .child(screen)
            .children(motion::page_enter(page, cx));
        let overlay_sheet = overlay_panel.then(|| {
            let overlay_bg = cx.fluent().colors.background_overlay;
            let shadow = cx.fluent().shadows.shadow_64.clone();
            let host = Sheet::new(cx)
                .focus_handle(open.panel_trap.clone())
                .overlay_closable(true)
                .on_close(cx.listener(|planner, _, _, cx| planner.close_task(cx)))
                .overlay(
                    h_flex()
                        .absolute()
                        .inset_0()
                        .bg(overlay_bg)
                        .child(
                            div()
                                .id(id::PANEL_BACKDROP)
                                .test_support()
                                .flex_1()
                                .h_full(),
                        )
                        .child(
                            div()
                                .flex_none()
                                .w(layout::PANEL_WIDTH.min(available_page))
                                .h_full(),
                        ),
                )
                .surface(
                    div()
                        .id(id::PANEL_OVERLAY)
                        .test_support()
                        .absolute()
                        .top_0()
                        .bottom_0()
                        .right_0()
                        .flex()
                        .items_stretch()
                        .shadow(shadow)
                        .occlude()
                        .child(panel.clone()),
                )
                .left(content_bounds.origin.x + nav_offset)
                .top(content_bounds.origin.y)
                .w(available_page)
                .h(content_bounds.size.height);
            deferred(host).with_priority(OVERLAY_PRIORITY)
        });
        let mut frame = AppFrame::new()
            .title_bar(self.render_title_bar(window, navigation_beside, cx))
            .navigation(self.render_navigation(open, folded, cx))
            .fold_navigation_below(layout::INLINE_NAVIGATION_FROM)
            .page(page_content)
            .children(overlay_sheet)
            .child(open.new_project.clone())
            .child(self.render_confirm(open, cx))
            .child(Toaster::new(&open.toaster));
        if let Some(error) = save_error {
            // Over whichever screen is showing, inside the page's margins.
            frame = frame.banner(
                MessageBar::new(id::SAVE_FAILED, error)
                    .with_intent(MessageBarIntent::Error)
                    .title("Your changes are not saved")
                    .action(
                        Button::new(id::RETRY_SAVE)
                            .small()
                            .label("Save again")
                            .on_click(move |_, _, cx| {
                                store.update(cx, |store, cx| store.retry_save(cx));
                            }),
                    ),
            );
        }
        if on_tasks && !overlay_panel {
            // The task panel is the page's side panel when the page is wide
            // enough for both. Its drawer is drawn whether or not a task is
            // open, and takes its width from the page only while one is.
            frame = frame.side_panel(panel);
            if task_open {
                frame = frame.side_panel_width(layout::PANEL_WIDTH);
            }
        }
        frame
    }

    /// The window while the file is being read: the shape of what is
    /// coming, on the layers it will be drawn on.
    fn render_loading(&self, window: &Window, cx: &Context<Self>) -> AppFrame {
        let space = Space::of(cx);
        let theme = cx.fluent();
        let line = theme.typography.body_1.line_height;
        let title = theme.typography.title_3.line_height;
        let control = theme.typography.subtitle_1.line_height;
        let navigation = TitleBar::content_bounds(window).size.width
            >= layout::INLINE_NAVIGATION_FROM.min_width();
        AppFrame::new()
            .title_bar(self.render_title_bar(window, navigation, cx))
            .navigation(
                // The rows to come: shapes alone. The page's skeleton is the
                // one progress indicator, and says what is happening.
                stack(space.region).p(space.region).children(
                    (0..6usize).map(|row| SkeletonItem::new(("nav-row", row)).with_item_size(line)),
                ),
            )
            .fold_navigation_below(layout::INLINE_NAVIGATION_FROM)
            .page(
                Page::new("loading-page").fill().child(
                    Skeleton::new(id::LOADING)
                        .accessibility_label("Opening your workspace")
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_h_0()
                        .gap(space.region)
                        .child(
                            SkeletonItem::new("heading")
                                .with_item_size(title)
                                .w(layout::FILTER_TEXT_WIDTH),
                        )
                        .child(
                            SkeletonItem::new("filters")
                                .with_item_size(control)
                                .w(layout::PANEL_WIDTH)
                                .max_w_full(),
                        )
                        .child(
                            surface::card("loading-list", cx)
                                .gap(space.region)
                                .children((0..8usize).map(|row| {
                                    SkeletonItem::new(("task-row", row)).with_item_size(line)
                                })),
                        ),
                ),
            )
    }

    fn render_failed(
        &self,
        failure: &LoadFailure,
        window: &Window,
        cx: &Context<Self>,
    ) -> AppFrame {
        let can_retry = self.storage.is_ok();
        let space = Space::of(cx);
        let theme = cx.fluent();
        let edge = theme.typography.subtitle_1.line_height * 2.;
        let detail = (failure.path.is_some() || failure.detail.is_some()).then(|| {
            v_flex()
                .id(id::LOAD_FAILED_DETAIL)
                .test_support()
                .max_w(layout::MESSAGE_WIDTH)
                .w_full()
                .px(space.group)
                .py(space.close)
                .gap(space.tight)
                .rounded(theme.radius.medium)
                .bg(theme.colors.neutral_background_3)
                .border(theme.stroke.thin)
                .border_color(theme.colors.neutral_stroke_2)
                .children(failure.path.clone().map(|path| {
                    Text::new(path)
                        .with_id("path")
                        .with_role(TextRole::Caption1Strong)
                        .font_family(theme.mono_family.clone())
                        .font_features(theme.mono_font_features.clone())
                        .wrap(true)
                        .secondary()
                }))
                .children(failure.detail.clone().map(|detail| {
                    Text::new(detail)
                        .with_id("detail")
                        .with_role(TextRole::Caption1)
                        .font_family(theme.mono_family.clone())
                        .font_features(theme.mono_font_features.clone())
                        .wrap(true)
                        .secondary()
                }))
        });
        let state = v_flex()
            .id(id::LOAD_FAILED)
            .test_support()
            .size_full()
            .items_center()
            .justify_center()
            .p(space.page)
            .gap(space.close)
            .child(
                Icon::new(IconName::ErrorCircle)
                    .with_edge(edge)
                    .with_color(theme.colors.status_danger_foreground_1),
            )
            .child(
                Text::new("Planner could not open your workspace")
                    .with_id("title")
                    .with_role(TextRole::Subtitle2),
            )
            .child(
                div().max_w(layout::MESSAGE_WIDTH).child(
                    Text::new(failure.summary.clone())
                        .with_id("body")
                        .with_role(TextRole::Body1)
                        .with_alignment(TextAlignment::Center)
                        .wrap(true)
                        .secondary(),
                ),
            )
            .children(detail)
            .when(can_retry, |state| {
                state.child(
                    h_flex().pt(space.close).child(
                        Button::new(id::RETRY_LOAD)
                            .primary()
                            .label("Try again")
                            .on_click(
                                cx.listener(|planner, _, window, cx| planner.load(window, cx)),
                            ),
                    ),
                )
            });
        // No navigation: there is nowhere to go until the workspace opens.
        AppFrame::new()
            .title_bar(self.render_title_bar(window, false, cx))
            .page(Page::new("load-failed-page").fill().child(state))
    }
}

/// Measures where the title bar's content starts, and draws the window
/// again when that moved: an element of no size, over the content.
fn title_bar_probe(start: Rc<Cell<Option<Pixels>>>) -> impl IntoElement {
    canvas(
        move |bounds, window, _| {
            if start.get() != Some(bounds.left()) {
                start.set(Some(bounds.left()));
                window.refresh();
            }
        },
        |_, (), _, _| {},
    )
    .absolute()
    .inset_0()
}

fn project_name(document: &Document, project: ProjectId) -> String {
    document
        .project(project)
        .map(|project| project.name().to_owned())
        .unwrap_or_default()
}

/// A result uses half the columns for its name. On a small page,
/// its project and status move to a second line under the name.
#[derive(Clone, Copy)]
struct ResultColumns {
    /// From the card's keyline to the end of the last column of the first
    /// half.
    name: Pixels,
    stacked: bool,
    /// The gutter: the detail starts on a column of the page.
    gap: Pixels,
}

impl ResultColumns {
    fn of(window: &Window, cx: &App) -> Self {
        // The results are a page that is read: its columns are those of the
        // reading width, or of the region where that is narrower.
        let region = region_width(window, cx);
        let class = SizeClass::of_width(region);
        let lines = GridLines::new(
            class,
            (READING_WIDTH + class.margin().pixels() * 2.).min(region),
        );
        Self {
            stacked: class == SizeClass::Small,
            name: lines.span_width(lines.columns() / 2) - surface::padding(cx).pixels(),
            gap: lines.gutter(),
        }
    }
}

fn task_match_hint(document: &Document, task: &planner_core::Task, needle: &str) -> Option<String> {
    if needle.is_empty() || task.title().to_lowercase().contains(needle) {
        return None;
    }
    let tag = task
        .tags()
        .iter()
        .filter_map(|id| document.tag(*id))
        .find(|tag| tag.name().to_lowercase().contains(needle))
        .map(|tag| tag.name());
    let in_notes = task.notes().to_lowercase().contains(needle);
    match (tag, in_notes) {
        (Some(tag), true) => Some(format!("Tagged \u{201c}{tag}\u{201d} · Matched in notes")),
        (Some(tag), false) => Some(format!("Tagged \u{201c}{tag}\u{201d}")),
        (None, true) => Some("Matched in notes".to_owned()),
        (None, false) => None,
    }
}

fn project_match_hint(project: &planner_core::Project, needle: &str) -> Option<String> {
    if !needle.is_empty()
        && project.is_archived()
        && !project.name().to_lowercase().contains(needle)
        && project.description().to_lowercase().contains(needle)
    {
        Some("Matched in description".to_owned())
    } else {
        None
    }
}

#[allow(clippy::too_many_arguments)]
fn result_row(
    columns: ResultColumns,
    menu_id: ElementId,
    menu: MenuList,
    open: Button,
    title: &str,
    match_hint: Option<String>,
    detail: AnyElement,
    badge: Option<AnyElement>,
    cx: &Context<Planner>,
) -> impl IntoElement + use<> {
    let space = Space::of(cx);
    let theme = cx.fluent();
    let inset = space.close.pixels();
    let mut row_height = if match_hint.is_some() {
        theme.typography.body_1.line_height
            + theme.typography.caption_1.line_height
            + surface::padding(cx).pixels()
    } else {
        control_size(cx).control_height()
    };
    if columns.stacked {
        row_height += theme.typography.body_1.line_height;
    }
    let title_column = v_flex()
        .flex_none()
        .map(|column| {
            if columns.stacked {
                column.w_full()
            } else {
                column.w(columns.name)
            }
        })
        .min_w_0()
        .child(result_title(title))
        .children(match_hint.clone().map(|hint| {
            Text::new(hint)
                .with_id(id::RESULT_MATCH)
                .with_role(TextRole::Caption1)
                .secondary()
                .truncate()
        }));
    let content = h_flex()
        .when(columns.stacked, |row| row.flex_col())
        .w_full()
        .min_w_0()
        .items_center()
        .child(title_column)
        .child(
            h_flex()
                .id(id::RESULT_DETAIL)
                .test_support()
                .map(|column| {
                    if columns.stacked {
                        column.w_full()
                    } else {
                        column.flex_1().ml(columns.gap)
                    }
                })
                .min_w_0()
                .gap(space.group)
                .items_center()
                .child(div().flex_1().min_w_0().child(detail))
                .children(badge.map(|badge| div().flex_none().child(badge))),
        );
    // Outset the button horizontally by `inset` and pad its content back in
    // (accounting for the button's 1px border) so the title stays on the
    // card's leading keyline and the detail starts on the page's column while
    // hover and focus highlight the whole row cleanly.
    div().id(id::RESULT_ROW).test_support().w_full().child(
        div().mx(-inset).child(
            ContextMenu::new(menu_id).w_full().list(menu).target(
                open.subtle()
                    .when_some(match_hint, Button::accessibility_description)
                    .w_full()
                    .min_w_0()
                    .h(row_height)
                    .px(inset - theme.stroke.thin)
                    .justify_start()
                    .child(content),
            ),
        ),
    )
}

impl Render for Planner {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Re-anchor focus to the window root if focus was cleared (`None`) or
        // stayed on an unmounted handle across a frame (e.g. Archive -> Restore,
        // ContextMenu blur, deleted row, or closed screen) so shortcuts stay live.
        let current_focused = window.focused(cx);
        if !self.focus.contains_focused(window, cx)
            && (current_focused.is_none() || current_focused == self.prev_focused)
        {
            self.focus.focus(window, cx);
        }
        self.prev_focused = window.focused(cx);

        // Track search focus transitions across frames so pointer clicks, Tab,
        // and keyboard shortcuts all record `search_return`, and blur without
        // restore clears it — including in headless/inactive windows where
        // `on_focus`/`on_blur` listeners do not fire.
        let search_focused = self.search.focus_handle(cx).is_focused(window);
        if search_focused && !self.search_was_focused {
            if self.search_return.is_none() {
                self.search_return = self.last_non_search_focus.clone();
            }
        } else if !search_focused && self.search_was_focused {
            self.search_return = None;
        }
        self.search_was_focused = search_focused;
        if !search_focused
            && self.focus.contains_focused(window, cx)
            && let Some(focused) = window.focused(cx)
        {
            let in_panel = self
                .open()
                .is_some_and(|open| open.tasks.read(cx).is_panel_focused(window, cx));
            self.last_non_search_focus = Some((focused, in_panel));
        }
        let window = &*window;
        // The frame is the window: the title bar and the navigation on the
        // base layer, the page beside them. What is around it here is what
        // the window listens for.
        let frame = match &self.phase {
            Phase::Loading(_) => self.render_loading(window, cx),
            Phase::Failed(failure) => self.render_failed(&failure.clone(), window, cx),
            Phase::Open(open) => {
                #[cfg(feature = "bench-hooks")]
                if !self.bench_exit_armed
                    && std::env::var_os("FLUENT_BENCH_EXIT_AFTER_FIRST_FRAME").is_some()
                {
                    self.bench_exit_armed = true;
                    cx.spawn(async move |_, cx| {
                        cx.update(|cx| cx.quit());
                    })
                    .detach();
                }
                self.render_open(open, window, cx)
            }
        };
        div()
            .id(id::WINDOW)
            .test_support()
            .key_context(shortcuts::CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(|planner, _: &shortcuts::Search, window, cx| {
                planner.focus_search(window, cx);
            }))
            .on_action(cx.listener(|planner, _: &shortcuts::NewTask, window, cx| {
                planner.new_task(window, cx);
            }))
            .on_action(
                cx.listener(|planner, _: &shortcuts::NewProject, window, cx| {
                    planner.start_new_project(window, cx);
                }),
            )
            .on_action(cx.listener(|planner, _: &shortcuts::CompleteTask, _, cx| {
                planner.complete_task(cx);
            }))
            .on_action(
                cx.listener(|planner, _: &shortcuts::OpenSettings, window, cx| {
                    planner.navigate(Route::Settings, window, cx);
                }),
            )
            .on_action(
                cx.listener(|planner, _: &shortcuts::ToggleSidebar, window, cx| {
                    planner.toggle_navigation(window, cx);
                }),
            )
            .on_action(
                cx.listener(|planner, _: &shortcuts::ClosePanel, window, cx| {
                    planner.dismiss(window, cx);
                }),
            )
            .size_full()
            .child(frame)
    }
}

/// A search result's title: the text of the button that opens it, at the
/// body weight and in the primary colour, which a button's own label is not.
fn result_title(title: &str) -> Text {
    Text::new(title.to_owned())
        .with_role(TextRole::Body1Strong)
        .with_tone(TextTone::Primary)
        .truncate()
}
