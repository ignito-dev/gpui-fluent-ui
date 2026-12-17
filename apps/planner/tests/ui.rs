//! UI integration tests: the real Planner window, driven with native events
//! through `gpui_fluent_ui::test`, with a temporary workspace file or the
//! browser demo's in-memory workspace.
//!
//! Each test opens the app the way `main` does and
//! does what a person would: clicks what is on screen, types, presses keys.
//! What it then checks is what the person would see (the view's state and
//! what the last frame drew) and what is in the file.

// The test attribute writes paths into a crate named `gpui`. Planner depends
// on `gpui-fluent-ui` alone, with its `test-support` feature, so the name is
// pointed there, as `src/lib.rs` does for the derive macros.
extern crate gpui_fluent_ui as gpui;

use std::path::{Path, PathBuf};

use fluent_planner::app::{self, Planner};
use fluent_planner::metrics::ActiveDensity;
use fluent_planner::route::{Route, Scope};
use fluent_planner::{layout, overview, panel, projects, settings, shortcuts, tasks};
use gpui_fluent_ui::base::Root;
use gpui_fluent_ui::component::{
    FluentSize, avatar, avatargroup, control_size, datagrid, datepicker, drawer, radio,
    swatchpicker,
};
use gpui_fluent_ui::test::{TestEventExt as _, TestQueryExt as _, TestWindowExt as _};
use gpui_fluent_ui::theme::{ActiveFluentTheme as _, FluentAppearance, FluentTheme};
use gpui_fluent_ui::{
    AnyWindowHandle, App, AppContext as _, ElementId, Entity, Focusable as _, MouseButton,
    ScrollDelta, TestAppContext, Window, point, px,
};
use planner_core::{
    BrandColour, Command, Date, Density, Document, LoadOutcome, Priority, ProjectColour,
    ProjectField, ProjectStep, Status, Storage, TaskId, TaskSortKey, Theme, Workspace,
    WorkspaceMode,
};

/// The day every test runs on: the sample workspace is built around it.
fn today() -> Date {
    Date::constant(2026, 5, 20)
}

/// A workspace file's home for one test. Dropping it removes the directory.
struct Home {
    _directory: tempfile::TempDir,
    path: PathBuf,
}

fn home() -> Home {
    let directory = tempfile::tempdir().expect("a temporary directory");
    let path = directory.path().join("workspace.json");
    Home {
        _directory: directory,
        path,
    }
}

/// One open Planner window.
#[derive(Clone)]
struct Launched {
    window: AnyWindowHandle,
    planner: Entity<Planner>,
}

/// Starts the library once for the test's app.
fn start(cx: &mut TestAppContext) {
    cx.update(|cx| gpui_fluent_ui::init(cx).expect("the library starts"));
}

/// Opens a Planner window on the workspace file at `path` and waits for the
/// file to be read.
fn launch(cx: &mut TestAppContext, path: &Path) -> Launched {
    launch_at(cx, path, layout::window_default())
}

/// Opens a Planner window at `viewport` on the workspace file at `path` and
/// waits for the file to be read.
fn launch_at(
    cx: &mut TestAppContext,
    path: &Path,
    viewport: gpui_fluent_ui::Size<gpui_fluent_ui::Pixels>,
) -> Launched {
    launch_with(cx, Some(Storage::at(path)), viewport)
}

fn launch_with(
    cx: &mut TestAppContext,
    storage: Option<Storage>,
    viewport: gpui_fluent_ui::Size<gpui_fluent_ui::Pixels>,
) -> Launched {
    let planner: std::rc::Rc<std::cell::OnceCell<Entity<Planner>>> = Default::default();
    let window: AnyWindowHandle = cx
        .open_window(viewport, {
            let planner = planner.clone();
            move |window, cx| {
                let view = cx.new(|cx| Planner::with_storage(Ok(storage), today(), window, cx));
                planner.set(view.clone()).ok();
                Root::new(view, window, cx)
            }
        })
        .into();
    let launched = Launched {
        window,
        planner: planner.get().expect("the window was built").clone(),
    };
    settle(cx, &launched);
    launched
}

/// Lets everything that was started finish (the file being read or written
/// off the main thread, effects, notifications) and draws the frame after.
fn settle(cx: &mut TestAppContext, launched: &Launched) {
    for _ in 0..3 {
        cx.run_until_parked();
        on(cx, launched, |window, cx| window.render_frame(cx));
    }
}

/// Runs `f` against the window.
fn on<R>(
    cx: &mut TestAppContext,
    launched: &Launched,
    f: impl FnOnce(&mut Window, &mut App) -> R,
) -> R {
    cx.update_window(launched.window, |_, window, cx| f(window, cx))
        .expect("the window is open")
}

fn click(cx: &mut TestAppContext, launched: &Launched, id: impl Into<ElementId>) {
    let id = id.into();
    on(cx, launched, |window, cx| window.click(id, cx));
    settle(cx, launched);
}

/// Clicks the middle of the one control whose accessible name is `label`: a
/// text field, which has a name and no id of its own.
fn click_label(cx: &mut TestAppContext, launched: &Launched, label: &str) {
    on(cx, launched, |window, cx| {
        let at = window.find_by_label(label).bounds().center();
        window.pointer_move(at, None, cx);
        window.pointer_down(at, MouseButton::Left, cx);
        window.pointer_up(at, MouseButton::Left, cx);
    });
    settle(cx, launched);
}

/// Clicks into the text field of the `Field` `id`.
fn click_field(cx: &mut TestAppContext, launched: &Launched, id: &'static str) {
    on(cx, launched, |window, cx| {
        window
            .within(id)
            .click(gpui_fluent_ui::component::field::part::CONTROL, cx);
    });
    settle(cx, launched);
}

/// Types `date` into the date picker `id` the way a person with a pointer
/// does: a click in the field, which opens its calendar, and the date typed
/// over what is there, which closes it. The focus is still in the field
/// afterwards, and the picker has not taken the text: what the application
/// knows of the date, it knows from hearing it typed.
fn type_date(cx: &mut TestAppContext, launched: &Launched, id: &'static str, date: &str) {
    on(cx, launched, |window, cx| {
        window.within(id).click(datepicker::part::TRIGGER, cx);
    });
    settle(cx, launched);
    retype(cx, launched, date);
}

/// Presses the row of `task` in the list, on its title, which opens the
/// task in the panel.
fn open_task(cx: &mut TestAppContext, launched: &Launched, task: TaskId) {
    on(cx, launched, |window, cx| {
        window
            .within(tasks::row_part(tasks::id::ROW, task))
            .click(tasks::id::column::TITLE, cx);
    });
    settle(cx, launched);
}

/// Presses the heading of the list's column `column`, which sorts by it.
fn sort_by(cx: &mut TestAppContext, launched: &Launched, column: &'static str) {
    on(cx, launched, |window, cx| {
        window.within(datagrid::part::HEADER).click(column, cx);
    });
    settle(cx, launched);
}

/// Scrolls the region `id` down by `distance`.
fn scroll_down(cx: &mut TestAppContext, launched: &Launched, id: &'static str, distance: f32) {
    on(cx, launched, |window, cx| {
        window.scroll(id, ScrollDelta::Pixels(point(px(0.), px(-distance))), cx);
    });
    settle(cx, launched);
}

fn press(cx: &mut TestAppContext, launched: &Launched, key: &str) {
    on(cx, launched, |window, cx| window.press(key, cx));
    settle(cx, launched);
}

fn type_text(cx: &mut TestAppContext, launched: &Launched, text: &str) {
    on(cx, launched, |window, cx| window.input(text, cx));
    settle(cx, launched);
}

/// Replaces what the focused field holds with `text`.
fn retype(cx: &mut TestAppContext, launched: &Launched, text: &str) {
    press(cx, launched, &select_all());
    type_text(cx, launched, text);
}

/// The platform's select-all, which is what a person presses.
fn select_all() -> String {
    if cfg!(target_os = "macos") {
        "cmd-a".to_owned()
    } else {
        "ctrl-a".to_owned()
    }
}

/// The keystroke a command is on, on this platform.
fn shortcut(cx: &mut TestAppContext, launched: &Launched, command: Command) -> String {
    read(cx, launched, |planner, cx| {
        let store = planner.store().expect("the workspace is open").read(cx);
        shortcuts::keystroke(store.settings().shortcut(command))
    })
}

fn read<R>(cx: &mut TestAppContext, launched: &Launched, f: impl FnOnce(&Planner, &App) -> R) -> R {
    let planner = launched.planner.clone();
    on(cx, launched, |_, cx| f(planner.read(cx), cx))
}

/// Reads the document the window has open.
fn document<R>(cx: &mut TestAppContext, launched: &Launched, f: impl FnOnce(&Document) -> R) -> R {
    read(cx, launched, |planner, cx| {
        f(planner
            .store()
            .expect("the workspace is open")
            .read(cx)
            .document())
    })
}

/// Reads the workspace as the file holds it.
fn saved(path: &Path) -> Workspace {
    match Storage::at(path).load().expect("the file is a workspace") {
        LoadOutcome::Loaded(workspace) => workspace,
        LoadOutcome::Missing(_) => panic!("the workspace file was never written"),
    }
}

/// The tasks the list is showing, in order.
fn shown(cx: &mut TestAppContext, launched: &Launched) -> Vec<TaskId> {
    read(cx, launched, |planner, cx| {
        planner
            .tasks()
            .expect("the workspace is open")
            .read(cx)
            .shown()
    })
}

fn drawn(cx: &mut TestAppContext, launched: &Launched, id: impl Into<ElementId>) -> bool {
    let id = id.into();
    on(cx, launched, |window, _| window.try_find(id).is_some())
}

fn go(cx: &mut TestAppContext, launched: &Launched, route: Route) {
    click(cx, launched, app::id::nav_row(route));
    assert_eq!(
        read(cx, launched, |planner, _| planner.route()),
        Some(route)
    );
}

fn toasts(cx: &mut TestAppContext, launched: &Launched) -> Vec<String> {
    read(cx, launched, |planner, cx| {
        planner
            .toaster()
            .expect("the workspace is open")
            .read(cx)
            .titles()
            .iter()
            .map(|title| title.to_string())
            .collect()
    })
}

// -- First run and workspace switching ------------------------------------------

#[gpui::test]
fn a_first_run_shows_the_sample_workspace_and_writes_it(cx: &mut TestAppContext) {
    start(cx);
    let home = home();
    assert!(!home.path.exists());

    let launched = launch(cx, &home.path);

    assert_eq!(
        read(cx, &launched, |planner, _| planner.route()),
        Some(Route::Tasks(Scope::Mine))
    );
    assert!(drawn(cx, &launched, tasks::id::GRID));
    assert!(drawn(cx, &launched, app::id::NAVIGATION));
    let mine = shown(cx, &launched);
    assert!(!mine.is_empty(), "My tasks lists the sample's tasks");

    // Check the data that the next launch will load.
    let file = saved(&home.path);
    assert_eq!(file.mode(), WorkspaceMode::Demo);
    on(cx, &launched, |window, _| {
        assert_eq!(window.find(app::id::MODE).label(), Some("Multi-user demo"));
    });
    assert_eq!(file.document().projects().len(), 5);
    assert_eq!(file.document().tasks().len(), 70);
}

#[gpui::test]
fn the_browser_demo_accepts_edits_and_resets_on_reload(cx: &mut TestAppContext) {
    start(cx);
    let launched = launch_with(cx, None, layout::window_default());
    let sample = shown(cx, &launched);
    assert!(!sample.is_empty());

    go(cx, &launched, Route::Settings);
    click(cx, &launched, settings::id::MODE);
    click(cx, &launched, app::id::ACCOUNT_SETTINGS);
    assert!(drawn(cx, &launched, settings::id::MODE));
    assert!(!drawn(cx, &launched, settings::id::CHOOSE_PHOTO));

    click(cx, &launched, app::id::NEW_PROJECT);
    click_field(cx, &launched, projects::id::NAME);
    type_text(cx, &launched, "Weekend trip");
    click(cx, &launched, projects::id::NEXT);
    click(cx, &launched, projects::id::CREATE);
    read(cx, &launched, |planner, cx| {
        let store = planner.store().unwrap().read(cx);
        assert!(store.storage().is_none());
        assert!(!store.has_unsaved_changes());
        assert!(store.save_error().is_none());
        let project = store
            .document()
            .projects()
            .find(|p| p.name() == "Weekend trip")
            .unwrap();
        assert_eq!(
            planner.route(),
            Some(Route::Tasks(Scope::Project(project.id())))
        );
    });

    let reloaded = launch_with(cx, None, layout::window_default());
    assert_eq!(shown(cx, &reloaded), sample);
    read(cx, &reloaded, |planner, cx| {
        assert_eq!(
            planner.store().unwrap().read(cx).mode(),
            WorkspaceMode::Demo
        );
    });
}

#[gpui::test]
fn personal_tasks_survive_a_relaunch_and_a_visit_to_the_demo(cx: &mut TestAppContext) {
    start(cx);
    let home = home();
    let launched = launch(cx, &home.path);
    let demo = saved(&home.path);
    let switch = |cx: &mut TestAppContext, launched: &Launched| {
        go(cx, launched, Route::Settings);
        click(cx, launched, settings::id::MODE);
    };
    switch(cx, &launched);
    assert_eq!(saved(&home.path).mode(), WorkspaceMode::Personal);
    assert!(drawn(cx, &launched, tasks::id::EMPTY));
    for scope in [Scope::Mine, Scope::Unassigned] {
        assert!(!drawn(cx, &launched, app::id::nav_row(Route::Tasks(scope))));
    }

    let new_task = shortcut(cx, &launched, Command::NewTask);
    press(cx, &launched, &new_task);
    type_text(cx, &launched, "Reserve a campsite");
    assert!(!drawn(cx, &launched, panel::id::ASSIGNEE));
    click(cx, &launched, panel::id::COMPLETE);
    let personal = saved(&home.path);
    let document = personal.document();
    assert_eq!(document.tasks().len(), 1);
    let task = document.tasks().next().unwrap();
    assert_eq!(task.title(), "Reserve a campsite");
    assert_eq!(task.status(), Status::Done);
    assert_eq!(task.assignee(), None);
    assert_eq!(document.project(task.project()).unwrap().name(), "Inbox");

    on(cx, &launched, |window, _| window.remove_window());
    cx.run_until_parked();
    let reopened = launch(cx, &home.path);
    assert_eq!(
        read(cx, &reopened, |planner, _| planner.route()),
        Some(Route::Tasks(Scope::All))
    );
    assert!(!drawn(cx, &reopened, app::id::MODE));
    assert!(drawn(cx, &reopened, app::id::PROFILE_AVATAR));
    assert!(!drawn(cx, &reopened, app::id::ACCOUNT));
    assert!(!drawn(cx, &reopened, tasks::id::ASSIGNEE));
    go(cx, &reopened, Route::Tasks(Scope::Completed));
    assert_eq!(shown(cx, &reopened), [task.id()]);
    switch(cx, &reopened);
    let restored = saved(&home.path);
    assert_eq!(restored.mode(), WorkspaceMode::Demo);
    assert_eq!(restored.document(), demo.document());
    switch(cx, &reopened);
    assert_eq!(saved(&home.path), personal);
}

#[gpui::test]
fn the_personal_profile_persists_and_can_be_cleared(cx: &mut TestAppContext) {
    start(cx);
    let home = home();
    let launched = launch(cx, &home.path);
    go(cx, &launched, Route::Settings);
    assert!(!drawn(cx, &launched, settings::id::CHOOSE_PHOTO));
    click(cx, &launched, settings::id::MODE);
    let check_title = |cx: &mut TestAppContext, launched: &Launched, expected: &str| {
        on(cx, launched, |window, _| {
            assert_eq!(window.find(app::id::PROFILE_TITLE).value(), Some(expected));
        });
    };
    check_title(cx, &launched, "Planner");
    click(cx, &launched, app::id::ACCOUNT_SETTINGS);
    click_label(cx, &launched, "Your name");
    type_text(cx, &launched, "Alex");
    check_title(cx, &launched, "Alex’s Planner");

    let portrait = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../showcase-assets/photos/portraits-small/01.jpg");
    click(cx, &launched, settings::id::CHOOSE_PHOTO);
    cx.simulate_path_prompt_response(|options| {
        assert!(options.files && !options.directories && !options.multiple);
        Some(vec![portrait])
    });
    settle(cx, &launched);
    let file = saved(&home.path);
    assert_eq!(file.settings().profile_name(), "Alex");
    assert!(file.settings().profile_photo().is_some());

    on(cx, &launched, |window, _| window.remove_window());
    cx.run_until_parked();
    let reopened = launch(cx, &home.path);
    check_title(cx, &reopened, "Alex’s Planner");
    on(cx, &reopened, |window, _| {
        assert!(
            window
                .within(app::id::PROFILE_AVATAR)
                .try_find(avatar::part::IMAGE)
                .is_some()
        );
    });
    click(cx, &reopened, app::id::ACCOUNT_SETTINGS);
    // Cancelling a replacement keeps the photo already in use.
    click(cx, &reopened, settings::id::CHOOSE_PHOTO);
    cx.simulate_path_prompt_response(|_| None);
    settle(cx, &reopened);
    assert_eq!(
        saved(&home.path).settings().profile_photo(),
        file.settings().profile_photo()
    );

    click(cx, &reopened, settings::id::REMOVE_PHOTO);
    on(cx, &reopened, |window, _| {
        let avatar = window.within(app::id::PROFILE_AVATAR);
        assert!(avatar.try_find(avatar::part::IMAGE).is_none());
        assert!(avatar.try_find(avatar::part::INITIALS).is_some());
    });
    click_label(cx, &reopened, "Your name");
    press(cx, &reopened, &select_all());
    press(cx, &reopened, "backspace");
    check_title(cx, &reopened, "Planner");
    let cleared = saved(&home.path);
    assert_eq!(cleared.settings().profile_name(), "");
    assert_eq!(cleared.settings().profile_photo(), None);
}

#[gpui::test]
fn personal_projects_skip_members_and_workload(cx: &mut TestAppContext) {
    start(cx);
    let home = home();
    let launched = launch(cx, &home.path);
    go(cx, &launched, Route::Settings);
    click(cx, &launched, settings::id::MODE);
    click(cx, &launched, app::id::NEW_PROJECT);
    click_field(cx, &launched, projects::id::NAME);
    type_text(cx, &launched, "Weekend trip");
    click(cx, &launched, projects::id::NEXT);
    assert!(drawn(cx, &launched, projects::id::DUE));
    assert!(!drawn(cx, &launched, projects::id::NEXT));
    click(cx, &launched, projects::id::CREATE);
    let workspace = saved(&home.path);
    let trip = workspace
        .document()
        .projects()
        .find(|p| p.name() == "Weekend trip")
        .unwrap();
    assert!(trip.members().is_empty());
    go(cx, &launched, Route::Overview);
    assert!(!drawn(cx, &launched, overview::id::WORKLOAD));
    click(cx, &launched, overview::count_id(Scope::Completed));
    assert_eq!(
        read(cx, &launched, |planner, _| planner.route()),
        Some(Route::Tasks(Scope::Completed))
    );
}

// -- Overview -------------------------------------------------------------------

#[gpui::test]
fn the_overviews_counts_open_the_lists_they_count(cx: &mut TestAppContext) {
    start(cx);
    let home = home();
    let launched = launch(cx, &home.path);
    go(cx, &launched, Route::Overview);

    // At the default window the workload is beside the projects, under the
    // counts: not under the projects, across the whole page.
    let (summary, workload) = on(cx, &launched, |window, _| {
        (
            window.find(overview::id::SUMMARY).bounds(),
            window.find(overview::id::WORKLOAD).bounds(),
        )
    });
    assert!(workload.top() > summary.bottom());
    assert!(workload.left() > summary.center().x);
    assert_eq!(workload.right(), summary.right());

    // The counts are the sample's.
    let counts = on(cx, &launched, |window, _| {
        [Scope::All, Scope::Today, Scope::Overdue, Scope::Unassigned].map(|scope| {
            let count = window.find(overview::count_id(scope));
            count.label().map(str::to_owned).unwrap_or_default()
        })
    });
    assert_eq!(
        counts,
        [
            "Open tasks: 40. Show all tasks",
            "Due today: 3. Show the tasks due today",
            "Overdue: 7. Show the overdue tasks",
            "Unassigned: 6. Show the unassigned tasks",
        ]
    );

    // The projects are at different stages, and their cards say so: each
    // names its project, how far along it is and when it is due.
    let projects: Vec<_> = document(cx, &launched, |document| {
        document.projects().map(|project| project.id()).collect()
    });
    let cards: Vec<String> = on(cx, &launched, |window, _| {
        projects
            .iter()
            .map(|project| {
                let card = window.find(ElementId::NamedInteger(
                    overview::id::CARD.into(),
                    project.get(),
                ));
                card.label().map(str::to_owned).unwrap_or_default()
            })
            .collect()
    });
    assert_eq!(
        cards,
        [
            "Open Repair café pilot. 12 of 14 tasks done. Due 30 May 2026",
            "Open Station garden. 5 of 14 tasks done. Due 26 Jun 2026",
            "Open Tool library. 9 of 14 tasks done. Due 13 Jun 2026",
            "Open Open studio weekend. 3 of 14 tasks done. Due 8 Jun 2026",
            "Open Workshop fit-out. 1 of 14 tasks done. Due 29 Jul 2026",
        ]
    );

    // Each count is the way to the list it counts.
    for scope in [Scope::All, Scope::Today, Scope::Overdue, Scope::Unassigned] {
        go(cx, &launched, Route::Overview);
        click(cx, &launched, overview::count_id(scope));
        assert_eq!(
            read(cx, &launched, |planner, _| planner.route()),
            Some(Route::Tasks(scope))
        );
        assert!(drawn(cx, &launched, tasks::id::GRID));
    }
}

// -- New project ----------------------------------------------------------------

#[gpui::test]
fn a_project_is_created_through_the_dialog_after_a_problem_is_fixed(cx: &mut TestAppContext) {
    start(cx);
    let home = home();
    let launched = launch(cx, &home.path);
    let dialog = |cx: &mut TestAppContext, launched: &Launched| {
        read(cx, launched, |planner, _| {
            planner
                .new_project()
                .expect("the workspace is open")
                .clone()
        })
    };
    let new_project = dialog(cx, &launched);
    let state = |cx: &mut TestAppContext, launched: &Launched| {
        let new_project = new_project.clone();
        on(cx, launched, move |_, cx| {
            let dialog = new_project.read(cx);
            (
                dialog.is_open(),
                dialog.step(),
                dialog
                    .error(ProjectField::Name)
                    .map(|error| error.to_string()),
                dialog
                    .error(ProjectField::DueDate)
                    .map(|error| error.to_string()),
            )
        })
    };

    click(cx, &launched, app::id::NEW_PROJECT);
    assert_eq!(
        state(cx, &launched),
        (true, ProjectStep::Details, None, None)
    );
    assert!(drawn(cx, &launched, projects::id::NAME));

    // Details: leaving the step with no name is refused, on the name.
    click(cx, &launched, projects::id::NEXT);
    assert_eq!(
        state(cx, &launched),
        (
            true,
            ProjectStep::Details,
            Some("Enter a project name".to_owned()),
            None
        )
    );
    // The focus went to the field with the problem, so typing fixes it.
    type_text(cx, &launched, "Autumn fair");
    assert_eq!(state(cx, &launched).2, None);
    click(cx, &launched, projects::id::NEXT);
    assert_eq!(state(cx, &launched).1, ProjectStep::Schedule);

    // Schedule: text that is not a date stops the step being left, once,
    // with the focus back in its field to type it again.
    type_date(cx, &launched, projects::id::START, "soon");
    click(cx, &launched, projects::id::NEXT);
    assert_eq!(state(cx, &launched).1, ProjectStep::Schedule);
    retype(cx, &launched, "10/06/2026");

    // A due date before the start is refused, on the due date. The due date
    // is still being typed when "Next" is pressed.
    type_date(cx, &launched, projects::id::DUE, "01/06/2026");
    click(cx, &launched, projects::id::NEXT);
    let (_, step, _, due) = state(cx, &launched);
    assert_eq!(step, ProjectStep::Schedule);
    assert_eq!(
        due.as_deref(),
        Some("The due date is before the start date. Choose a due date on or after the start date")
    );
    // The focus went to the due date, and the form is checked as the date
    // is typed: the message goes with the date it was about.
    retype(cx, &launched, "20/06/2026");
    assert_eq!(state(cx, &launched).3, None);
    click(cx, &launched, projects::id::NEXT);
    assert_eq!(state(cx, &launched).1, ProjectStep::Members);

    // Members: two of the sample's people.
    let people: Vec<_> = document(cx, &launched, |document| {
        document
            .people()
            .take(2)
            .map(|person| person.id())
            .collect()
    });
    for person in &people {
        click(cx, &launched, (projects::id::MEMBER, person.get()));
    }
    click(cx, &launched, projects::id::CREATE);

    // The dialog closes once the project is in the file, and shows it.
    assert!(!state(cx, &launched).0);
    let created = document(cx, &launched, |document| {
        let project = document
            .projects()
            .find(|project| project.name() == "Autumn fair")
            .expect("the project was created");
        assert_eq!(project.start_date(), Some(Date::constant(2026, 6, 10)));
        assert_eq!(project.due_date(), Some(Date::constant(2026, 6, 20)));
        assert_eq!(project.members().len(), 2);
        project.id()
    });
    assert_eq!(
        read(cx, &launched, |planner, _| planner.route()),
        Some(Route::Tasks(Scope::Project(created)))
    );
    assert!(toasts(cx, &launched).contains(&"Created \u{201c}Autumn fair\u{201d}".to_owned()));
    // A project with no tasks says so.
    assert!(drawn(cx, &launched, tasks::id::EMPTY));
    assert!(
        saved(&home.path)
            .document()
            .projects()
            .any(|project| project.name() == "Autumn fair")
    );
}

// -- Task panel -----------------------------------------------------------------

#[gpui::test]
fn editing_a_task_in_the_panel_changes_the_list_and_the_file(cx: &mut TestAppContext) {
    start(cx);
    let home = home();
    let launched = launch(cx, &home.path);
    go(cx, &launched, Route::Tasks(Scope::All));
    let task = shown(cx, &launched)[0];

    open_task(cx, &launched, task);
    assert!(drawn(cx, &launched, panel::id::PANEL));
    assert_eq!(
        read(cx, &launched, |planner, cx| {
            planner.tasks().expect("open").read(cx).open_task_id()
        }),
        Some(task)
    );

    // The title, typed over.
    click_field(cx, &launched, panel::id::TITLE);
    retype(cx, &launched, "Book the hall for the first session");
    assert_eq!(
        document(cx, &launched, |document| document
            .task(task)
            .unwrap()
            .title()
            .to_owned()),
        "Book the hall for the first session"
    );
    // The row shows the new title: its checkbox is named by it, and it has
    // no control that opens the task, which a press on the row does.
    let row = on(cx, &launched, |window, _| {
        let row = window.within(tasks::row_part(tasks::id::ROW, task));
        assert!(row.try_find(datagrid::part::SELECT).is_none());
        row.find(tasks::row_part(tasks::id::DONE, task))
            .label()
            .map(str::to_owned)
    });
    assert_eq!(
        row.as_deref(),
        Some("Book the hall for the first session is done")
    );

    // The priority, from its dropdown.
    click(cx, &launched, panel::id::PRIORITY);
    click(cx, &launched, "Urgent");
    assert_eq!(
        document(cx, &launched, |document| document
            .task(task)
            .unwrap()
            .priority()),
        Priority::Urgent
    );

    // The due date, typed: saved as it is typed, as the title is.
    type_date(cx, &launched, panel::id::DUE, "01/07/2026");
    assert_eq!(
        document(cx, &launched, |document| document
            .task(task)
            .unwrap()
            .due_date()),
        Some(Date::constant(2026, 7, 1))
    );

    // Done, from the panel's footer.
    let was_done = document(cx, &launched, |document| {
        document.task(task).unwrap().status() == Status::Done
    });
    click(cx, &launched, panel::id::COMPLETE);
    let now_done = document(cx, &launched, |document| {
        document.task(task).unwrap().status() == Status::Done
    });
    assert_ne!(was_done, now_done);

    // All of it is in the file.
    let file = saved(&home.path);
    let stored = file.document().task(task).expect("the task is in the file");
    assert_eq!(stored.title(), "Book the hall for the first session");
    assert_eq!(stored.priority(), Priority::Urgent);
    assert_eq!(stored.due_date(), Some(Date::constant(2026, 7, 1)));
    assert_eq!(stored.status() == Status::Done, now_done);
}

#[gpui::test]
fn a_checklist_item_is_added_ticked_and_removed(cx: &mut TestAppContext) {
    start(cx);
    let home = home();
    let launched = launch(cx, &home.path);
    let task = shown(cx, &launched)[0];
    open_task(cx, &launched, task);
    let items = |cx: &mut TestAppContext, launched: &Launched| {
        document(cx, launched, |document| {
            document
                .task(task)
                .unwrap()
                .checklist()
                .iter()
                .map(|item| (item.id(), item.title().to_owned(), item.is_done()))
                .collect::<Vec<_>>()
        })
    };
    let before = items(cx, &launched).len();

    // The checklist is at the end of the panel, which scrolls.
    scroll_down(cx, &launched, drawer::part::BODY, 600.);

    // An empty item is refused, beside the field.
    click(cx, &launched, panel::id::ADD_ITEM);
    assert_eq!(items(cx, &launched).len(), before);
    assert!(drawn(cx, &launched, "checklist-error"));

    // Typed and entered, it is added.
    click_label(cx, &launched, "New checklist item");
    type_text(cx, &launched, "Ask about the key");
    press(cx, &launched, "enter");
    let after = items(cx, &launched);
    assert_eq!(after.len(), before + 1);
    let (item, title, done) = after.last().cloned().unwrap();
    assert_eq!((title.as_str(), done), ("Ask about the key", false));

    click(cx, &launched, panel::item_part(panel::id::ITEM, item));
    assert!(items(cx, &launched).last().unwrap().2);

    click(
        cx,
        &launched,
        panel::item_part(panel::id::REMOVE_ITEM, item),
    );
    assert_eq!(items(cx, &launched).len(), before);
    assert!(
        saved(&home.path)
            .document()
            .task(task)
            .unwrap()
            .checklist()
            .iter()
            .all(|stored| stored.id() != item)
    );
}

// -- Sorting and filtering --------------------------------------------------------

#[gpui::test]
fn the_list_sorts_by_a_column_and_back(cx: &mut TestAppContext) {
    start(cx);
    let home = home();
    let launched = launch(cx, &home.path);
    go(cx, &launched, Route::Tasks(Scope::All));
    let titles = |cx: &mut TestAppContext, launched: &Launched| {
        let ids = shown(cx, launched);
        document(cx, launched, |document| {
            ids.iter()
                .map(|id| document.task(*id).unwrap().title().to_lowercase())
                .collect::<Vec<_>>()
        })
    };
    let sort = |cx: &mut TestAppContext, launched: &Launched| {
        read(cx, launched, |planner, cx| {
            planner.tasks().expect("open").read(cx).sort()
        })
    };
    assert_eq!(sort(cx, &launched).key, TaskSortKey::DueDate);
    // In due-date order the list opens on what is still to do: every open
    // task, soonest first, and the finished ones after them.
    let (open, done) = {
        let ids = shown(cx, &launched);
        document(cx, &launched, |document| {
            let tasks: Vec<_> = ids.iter().map(|id| document.task(*id).unwrap()).collect();
            let open = tasks
                .iter()
                .take_while(|task| task.status().is_open())
                .count();
            assert!(
                tasks[open..]
                    .iter()
                    .all(|task| task.status() == Status::Done),
                "no open task comes after a done one"
            );
            let due: Vec<_> = tasks[..open].iter().map(|task| task.due_date()).collect();
            assert!(
                due.iter().flatten().is_sorted(),
                "the open tasks run from the soonest due"
            );
            (open, tasks.len() - open)
        })
    };
    assert_eq!((open, done), (40, 30));

    sort_by(cx, &launched, tasks::id::column::TITLE);
    assert_eq!(sort(cx, &launched).key, TaskSortKey::Title);
    let ascending = titles(cx, &launched);
    assert_eq!(ascending.len(), 70);
    assert!(ascending.is_sorted(), "titles run A to Z");

    sort_by(cx, &launched, tasks::id::column::TITLE);
    let descending = titles(cx, &launched);
    assert!(descending.iter().rev().is_sorted(), "titles run Z to A");
    assert_ne!(ascending, descending);

    // Another column starts ascending again.
    sort_by(cx, &launched, tasks::id::column::PRIORITY);
    assert_eq!(sort(cx, &launched).key, TaskSortKey::Priority);
    assert_eq!(
        sort(cx, &launched).direction,
        planner_core::SortDirection::Ascending
    );
}

#[gpui::test]
fn each_filter_narrows_the_list_and_clearing_restores_it(cx: &mut TestAppContext) {
    start(cx);
    let home = home();
    let launched = launch(cx, &home.path);
    go(cx, &launched, Route::Tasks(Scope::All));
    let all = shown(cx, &launched).len();
    assert_eq!(all, 70);
    let every = |cx: &mut TestAppContext,
                 launched: &Launched,
                 holds: &dyn Fn(&Document, &planner_core::Task) -> bool| {
        let ids = shown(cx, launched);
        assert!(!ids.is_empty(), "the filter leaves something to check");
        document(cx, launched, |document| {
            ids.iter()
                .all(|id| holds(document, document.task(*id).unwrap()))
        })
    };
    let clear = |cx: &mut TestAppContext, launched: &Launched| {
        click(cx, launched, tasks::id::CLEAR);
        assert_eq!(shown(cx, launched).len(), all);
        assert!(
            !drawn(cx, launched, tasks::id::CLEAR),
            "nothing is left to clear"
        );
    };

    // Status: a list that stays open while options are ticked.
    click(cx, &launched, tasks::id::STATUS);
    click(cx, &launched, "Blocked");
    press(cx, &launched, "escape");
    assert!(every(cx, &launched, &|_, task| task.status() == Status::Blocked));
    assert!(shown(cx, &launched).len() < all);
    clear(cx, &launched);

    // Priority.
    click(cx, &launched, tasks::id::PRIORITY);
    click(cx, &launched, "Urgent");
    press(cx, &launched, "escape");
    assert!(every(cx, &launched, &|_, task| task.priority()
        == Priority::Urgent));
    clear(cx, &launched);

    // Due.
    click(cx, &launched, tasks::id::DUE);
    click(cx, &launched, "Overdue");
    assert!(every(cx, &launched, &|_, task| {
        task.due_date().is_some_and(|due| due < today()) && task.status().is_open()
    }));
    clear(cx, &launched);

    // Assignee: nobody.
    click(cx, &launched, tasks::id::ASSIGNEE);
    click(cx, &launched, fluent_planner::labels::NOBODY);
    assert!(every(cx, &launched, &|_, task| task.assignee().is_none()));
    clear(cx, &launched);

    // Text, typed into the toolbar's field.
    click_label(cx, &launched, "Filter tasks by text");
    type_text(cx, &launched, "budget");
    let matching = shown(cx, &launched).len();
    assert!(matching > 0 && matching < all);

    // While the list has rows, the way to clear the filters is at the end
    // of them.
    on(cx, &launched, |window, _| {
        let toolbar = window.within(tasks::id::TOOLBAR);
        assert!(toolbar.try_find(tasks::id::CLEAR).is_some());
    });

    // Text that matches nothing: the list says so and offers the way out,
    // once, where the tasks would be, and not among the filters as well.
    type_text(cx, &launched, " zzzz");
    assert!(shown(cx, &launched).is_empty());
    assert!(drawn(cx, &launched, tasks::id::EMPTY));
    on(cx, &launched, |window, _| {
        let toolbar = window.within(tasks::id::TOOLBAR);
        assert!(toolbar.try_find(tasks::id::CLEAR).is_none());
        let empty = window.within(tasks::id::EMPTY);
        assert!(empty.try_find(tasks::id::CLEAR).is_some());
        assert_eq!(window.find_all(tasks::id::CLEAR).len(), 1);
    });
    clear(cx, &launched);
}

// -- Search -----------------------------------------------------------------------

#[gpui::test]
fn the_search_shortcut_finds_tasks_and_projects_and_opens_one(cx: &mut TestAppContext) {
    start(cx);
    let home = home();
    let launched = launch(cx, &home.path);
    let searching = |cx: &mut TestAppContext, launched: &Launched| {
        let planner = launched.planner.clone();
        on(cx, launched, move |window, cx| {
            planner
                .read(cx)
                .search()
                .focus_handle(cx)
                .is_focused(window)
        })
    };
    assert!(!searching(cx, &launched));

    let search = shortcut(cx, &launched, Command::Search);
    press(cx, &launched, &search);
    assert!(
        searching(cx, &launched),
        "the shortcut puts the focus in search"
    );

    type_text(cx, &launched, "budget");
    assert!(drawn(cx, &launched, app::id::SEARCH_RESULTS));
    let expected: Vec<TaskId> = document(cx, &launched, |document| {
        document
            .search("budget")
            .into_iter()
            .filter_map(|hit| match hit {
                planner_core::SearchHit::Task(task) => Some(task.id()),
                planner_core::SearchHit::Project(_) => None,
            })
            .collect()
    });
    assert!(!expected.is_empty());
    for task in &expected {
        assert!(drawn(cx, &launched, (app::id::RESULT_TASK, task.get())));
    }

    // A project is found by its name.
    retype(cx, &launched, "garden");
    let project = document(cx, &launched, |document| {
        document
            .projects()
            .find(|project| project.name() == "Station garden")
            .map(|project| project.id())
            .expect("the sample has the project")
    });
    assert!(drawn(
        cx,
        &launched,
        (app::id::RESULT_PROJECT, project.get())
    ));

    // Nothing found says what search looks in.
    retype(cx, &launched, "zzzz");
    assert!(drawn(cx, &launched, app::id::NO_RESULTS));

    // Opening a result ends the search and shows the task.
    retype(cx, &launched, "budget");
    click(cx, &launched, (app::id::RESULT_TASK, expected[0].get()));
    assert!(!drawn(cx, &launched, app::id::SEARCH_RESULTS));
    assert_eq!(
        read(cx, &launched, |planner, cx| {
            planner.tasks().expect("open").read(cx).open_task_id()
        }),
        Some(expected[0])
    );
    assert!(drawn(cx, &launched, panel::id::PANEL));
}

// -- A task's menu ------------------------------------------------------------------

#[gpui::test]
fn a_tasks_menu_completes_changes_moves_duplicates_and_deletes(cx: &mut TestAppContext) {
    start(cx);
    let home = home();
    let launched = launch(cx, &home.path);
    go(cx, &launched, Route::Tasks(Scope::All));
    // By title, so the row stays where it is while its status changes. An
    // open task near the top, so "Mark as done" is what the menu offers.
    sort_by(cx, &launched, tasks::id::column::TITLE);
    let task = {
        let ids = shown(cx, &launched);
        document(cx, &launched, |document| {
            ids.iter()
                .take(8)
                .copied()
                .find(|id| document.task(*id).unwrap().status() == Status::NotStarted)
                .expect("a task near the top is not started")
        })
    };
    let menu = |cx: &mut TestAppContext, launched: &Launched| {
        read(cx, launched, |planner, cx| {
            planner.tasks().expect("open").read(cx).menu_task()
        })
    };
    let status = |cx: &mut TestAppContext, launched: &Launched, task: TaskId| {
        document(cx, launched, |document| {
            document.task(task).unwrap().status()
        })
    };
    assert!(drawn(cx, &launched, tasks::row_part(tasks::id::ROW, task)));

    // A secondary click on the row opens its menu; choosing closes it.
    on(cx, &launched, |window, cx| {
        window.right_click(tasks::row_part(tasks::id::ROW, task), cx)
    });
    settle(cx, &launched);
    assert_eq!(menu(cx, &launched), Some(task));
    assert!(drawn(cx, &launched, tasks::id::menu::COMPLETE));
    // It opens where the pointer is: the middle of the row.
    let (row, surface) = on(cx, &launched, |window, _| {
        (
            window.find(tasks::row_part(tasks::id::ROW, task)).bounds(),
            window
                .find(gpui_fluent_ui::component::menu::part::SURFACE)
                .bounds(),
        )
    });
    // A row an odd number of pixels wide has its middle between two, and the
    // menu is drawn on whole ones.
    assert_eq!(surface.left(), row.center().x.floor());
    // It is still sliding the last of its 10px into place.
    let short = row.center().y - surface.top();
    assert!((0.0..=10.0).contains(&f32::from(short)), "{short:?}");
    click(cx, &launched, tasks::id::menu::COMPLETE);
    assert_eq!(status(cx, &launched, task), Status::Done);
    assert_eq!(menu(cx, &launched), None);
    // The panel did not open: the menu works on the list.
    assert!(!drawn(cx, &launched, panel::id::PANEL));

    // The button opens it too, and the keyboard walks it: down to Status,
    // right into its submenu, down to "In progress", Enter.
    click(cx, &launched, tasks::row_part(tasks::id::MORE, task));
    assert_eq!(menu(cx, &launched), Some(task));
    for key in ["down", "down", "right", "down", "enter"] {
        press(cx, &launched, key);
    }
    assert_eq!(status(cx, &launched, task), Status::InProgress);
    assert_eq!(menu(cx, &launched), None);

    // Priority, with the pointer.
    click(cx, &launched, tasks::row_part(tasks::id::MORE, task));
    click(cx, &launched, tasks::id::menu::PRIORITY);
    click(
        cx,
        &launched,
        tasks::menu_choice(tasks::id::menu::PRIORITY, "Urgent"),
    );
    assert_eq!(
        document(cx, &launched, |document| document
            .task(task)
            .unwrap()
            .priority()),
        Priority::Urgent
    );

    // Move to another project.
    let (from, to) = document(cx, &launched, |document| {
        let from = document.task(task).unwrap().project();
        let to = document
            .projects()
            .find(|project| project.id() != from)
            .map(|project| project.id())
            .unwrap();
        (from, to)
    });
    click(cx, &launched, tasks::row_part(tasks::id::MORE, task));
    click(cx, &launched, tasks::id::menu::MOVE);
    click(
        cx,
        &launched,
        tasks::menu_choice(
            tasks::id::menu::MOVE,
            &fluent_planner::labels::project_value(to),
        ),
    );
    assert_ne!(from, to);
    assert_eq!(
        document(cx, &launched, |document| document
            .task(task)
            .unwrap()
            .project()),
        to
    );

    // Duplicate adds a task and says so.
    let count = document(cx, &launched, |document| document.tasks().len());
    click(cx, &launched, tasks::row_part(tasks::id::MORE, task));
    click(cx, &launched, tasks::id::menu::DUPLICATE);
    assert_eq!(
        document(cx, &launched, |document| document.tasks().len()),
        count + 1
    );
    assert!(
        toasts(cx, &launched)
            .iter()
            .any(|title| title.starts_with("Created \""))
    );

    // Delete asks first, by name, and Cancel keeps the task.
    let title = document(cx, &launched, |document| {
        document.task(task).unwrap().title().to_owned()
    });
    click(cx, &launched, tasks::row_part(tasks::id::MORE, task));
    click(cx, &launched, tasks::id::menu::DELETE);
    assert!(drawn(cx, &launched, app::id::CONFIRM_DELETE));
    let question = format!("Delete \u{201c}{title}\u{201d}?");
    on(cx, &launched, |window, _| {
        assert!(
            window.try_find_by_label(&question).is_some(),
            "the dialog asks `{question}`"
        );
    });
    click(cx, &launched, app::id::CONFIRM_CANCEL);
    assert!(document(cx, &launched, |document| document
        .task(task)
        .is_some()));

    click(cx, &launched, tasks::row_part(tasks::id::MORE, task));
    click(cx, &launched, tasks::id::menu::DELETE);
    click(cx, &launched, app::id::CONFIRM_DELETE);
    assert!(document(cx, &launched, |document| document
        .task(task)
        .is_none()));
    assert!(saved(&home.path).document().task(task).is_none());
    assert_eq!(saved(&home.path).document().tasks().len(), count);
}

// -- Projects -----------------------------------------------------------------------

#[gpui::test]
fn a_project_is_archived_restored_and_deleted_by_name(cx: &mut TestAppContext) {
    start(cx);
    let home = home();
    let launched = launch(cx, &home.path);
    let (project, name, its_tasks) = document(cx, &launched, |document| {
        let project = document.projects().next().unwrap();
        let tasks = document
            .tasks()
            .filter(|task| task.project() == project.id())
            .count();
        (project.id(), project.name().to_owned(), tasks)
    });
    go(cx, &launched, Route::Tasks(Scope::Project(project)));
    let archived = |cx: &mut TestAppContext, launched: &Launched| {
        document(cx, launched, |document| {
            document.project(project).unwrap().is_archived()
        })
    };

    click(cx, &launched, tasks::id::ARCHIVE);
    assert!(archived(cx, &launched));
    assert!(
        drawn(cx, &launched, tasks::id::ARCHIVED),
        "the page says it is archived"
    );
    assert!(
        saved(&home.path)
            .document()
            .project(project)
            .unwrap()
            .is_archived()
    );

    click(cx, &launched, tasks::id::RESTORE);
    assert!(!archived(cx, &launched));
    assert!(!drawn(cx, &launched, tasks::id::ARCHIVED));

    // Deleting asks first, naming the project.
    let total = document(cx, &launched, |document| document.tasks().len());
    click(cx, &launched, tasks::id::DELETE_PROJECT);
    let question = format!("Delete \u{201c}{name}\u{201d}?");
    on(cx, &launched, |window, _| {
        assert!(
            window.try_find_by_label(&question).is_some(),
            "the dialog asks `{question}`"
        );
    });
    click(cx, &launched, app::id::CONFIRM_DELETE);
    assert!(document(cx, &launched, |document| document
        .project(project)
        .is_none()));
    assert_eq!(
        document(cx, &launched, |document| document.tasks().len()),
        total - its_tasks
    );
    // The page it was on is gone, so the shell shows another.
    assert_ne!(
        read(cx, &launched, |planner, _| planner.route()),
        Some(Route::Tasks(Scope::Project(project)))
    );
    assert!(saved(&home.path).document().project(project).is_none());
}

// -- Settings -----------------------------------------------------------------------

#[gpui::test]
fn theme_brand_and_density_change_live_and_survive_a_relaunch(cx: &mut TestAppContext) {
    start(cx);
    let home = home();
    let launched = launch(cx, &home.path);
    go(cx, &launched, Route::Settings);
    let look = |cx: &mut TestAppContext, launched: &Launched| {
        on(cx, launched, |_, cx| {
            (
                cx.fluent().appearance,
                cx.fluent().colors.brand_background,
                ActiveDensity::get(cx),
                control_size(cx),
            )
        })
    };
    let (appearance, blue, density, tier) = look(cx, &launched);
    assert_eq!(appearance, FluentAppearance::Light);
    assert_eq!(density, Density::Comfortable);
    assert_eq!(tier, FluentSize::Medium);

    // Theme: the window changes on the click, with no restart.
    click(cx, &launched, "Dark");
    assert_eq!(look(cx, &launched).0, FluentAppearance::Dark);
    let dark_blue = look(cx, &launched).1;
    click(cx, &launched, "High contrast");
    assert_eq!(look(cx, &launched).0, FluentAppearance::HighContrast);
    click(cx, &launched, "Dark");

    // Brand: the theme's brand colours are rebuilt from the new ramp.
    click_label(cx, &launched, "Teal");
    let teal = look(cx, &launched).1;
    assert_ne!(teal, dark_blue);
    assert_ne!(teal, blue);

    // Density: Planner's spacing and the library's application-wide control size.
    click(cx, &launched, settings::id::DENSITY);
    let (_, _, density, tier) = look(cx, &launched);
    assert_eq!(density, Density::Compact);
    assert_eq!(tier, FluentSize::Small);
    on(cx, &launched, |window, _| {
        assert_eq!(
            window.find("Dark").bounds().size.height,
            tier.control_height()
        );
    });

    let file = saved(&home.path);
    assert_eq!(file.settings().theme(), Theme::Dark);
    assert_eq!(file.settings().brand_colour(), BrandColour::PRESETS[1]);
    assert_eq!(file.settings().density(), Density::Compact);

    // A relaunch: the window is closed, the theme put back to the library's
    // default as a fresh process has it, and a new window opened on the file.
    on(cx, &launched, |window, _| window.remove_window());
    cx.run_until_parked();
    cx.update(|cx| {
        FluentTheme::change(FluentAppearance::Light, cx);
        ActiveDensity::set(Density::Comfortable, cx);
    });
    let relaunched = launch(cx, &home.path);
    let (appearance, brand, density, tier) = look(cx, &relaunched);
    assert_eq!(appearance, FluentAppearance::Dark);
    assert_eq!(brand, teal);
    assert_eq!(density, Density::Compact);
    assert_eq!(tier, FluentSize::Small);
}

#[gpui::test]
fn a_rebound_shortcut_works_and_a_taken_one_is_refused(cx: &mut TestAppContext) {
    start(cx);
    let home = home();
    let launched = launch(cx, &home.path);
    go(cx, &launched, Route::Settings);
    let screen = read(cx, &launched, |planner, _| {
        planner.settings().expect("the workspace is open").clone()
    });
    let tasks = |cx: &mut TestAppContext, launched: &Launched| {
        document(cx, launched, |document| document.tasks().len())
    };
    // Types `text` into the field of `command` and applies it with Enter.
    let rebind = |cx: &mut TestAppContext, launched: &Launched, command: Command, text: &str| {
        let screen = screen.clone();
        on(cx, launched, move |window, cx| {
            let field = screen
                .read(cx)
                .shortcut_field(command)
                .expect("every command has a field")
                .clone();
            field.update(cx, |field, cx| field.focus(window, cx));
        });
        settle(cx, launched);
        retype(cx, launched, text);
        press(cx, launched, "enter");
    };
    let error = |cx: &mut TestAppContext, launched: &Launched, command: Command| {
        let screen = screen.clone();
        on(cx, launched, move |_, cx| {
            screen
                .read(cx)
                .shortcut_error(command)
                .map(|error| error.to_string())
        })
    };

    // As shipped, the new-task shortcut makes a task.
    let before = tasks(cx, &launched);
    let original = shortcut(cx, &launched, Command::NewTask);
    press(cx, &launched, &original);
    assert_eq!(tasks(cx, &launched), before + 1);

    // Rebound via Input + Enter, the new key makes one and the old key no longer does.
    go(cx, &launched, Route::Settings);
    rebind(cx, &launched, Command::NewTask, "Primary+J");
    assert_eq!(error(cx, &launched, Command::NewTask), None);
    let rebound = shortcut(cx, &launched, Command::NewTask);
    assert_ne!(rebound, original);
    assert!(rebound.ends_with("-j"), "{rebound}");
    // Blur the field so the window's shortcut bindings receive keys again.
    click(cx, &launched, app::id::nav_row(Route::Settings));
    press(cx, &launched, &original);
    assert_eq!(tasks(cx, &launched), before + 1, "the old key is unbound");
    press(cx, &launched, &rebound);
    assert_eq!(tasks(cx, &launched), before + 2);
    assert_eq!(
        saved(&home.path)
            .settings()
            .shortcut(Command::NewTask)
            .to_string(),
        "Primary+J"
    );

    // Clicking Reset restores the command's default shortcut.
    go(cx, &launched, Route::Settings);
    click(
        cx,
        &launched,
        settings::shortcut_part(settings::id::RESET, Command::NewTask),
    );
    assert_eq!(
        saved(&home.path).settings().shortcut(Command::NewTask),
        Command::NewTask.default_chord()
    );

    // Typing a shortcut and clicking Apply rebinds the command as well.
    on(cx, &launched, {
        let screen = screen.clone();
        move |window, cx| {
            let field = screen
                .read(cx)
                .shortcut_field(Command::NewTask)
                .expect("every command has a field")
                .clone();
            field.update(cx, |field, cx| field.focus(window, cx));
        }
    });
    settle(cx, &launched);
    retype(cx, &launched, "Primary+J");
    click(
        cx,
        &launched,
        settings::shortcut_part(settings::id::APPLY, Command::NewTask),
    );
    assert_eq!(
        saved(&home.path)
            .settings()
            .shortcut(Command::NewTask)
            .to_string(),
        "Primary+J"
    );

    // A chord another command has is refused, with planner-core's message,
    // and nothing changes.
    let search = shortcut(cx, &launched, Command::Search);
    rebind(cx, &launched, Command::NewProject, "Primary+K");
    let message = error(cx, &launched, Command::NewProject).expect("the conflict is shown");
    assert!(message.contains("Search"), "{message}");
    assert_eq!(shortcut(cx, &launched, Command::Search), search);
    assert_eq!(
        saved(&home.path).settings().shortcut(Command::NewProject),
        Command::NewProject.default_chord()
    );

    // Text that is not a chord is refused too, and says how to write one.
    rebind(cx, &launched, Command::NewProject, "banana");
    let message = error(cx, &launched, Command::NewProject).expect("the problem is shown");
    assert!(message.contains("Primary+Shift+N"), "{message}");
}

#[gpui::test]
fn brand_colour_is_disabled_in_high_contrast_and_returns_in_other_themes(cx: &mut TestAppContext) {
    start(cx);
    let home = home();
    let launched = launch(cx, &home.path);
    go(cx, &launched, Route::Settings);

    // Choose a custom brand colour in Light mode: its hue, hex and preview
    // controls appear.
    click_label(cx, &launched, "Custom");
    let custom = saved(&home.path).settings().brand_colour();
    assert!(
        matches!(custom, BrandColour::Custom(_)),
        "expected a custom brand colour, got {custom:?}"
    );
    assert!(drawn(cx, &launched, "hue-field"));
    assert!(drawn(cx, &launched, settings::id::HEX));
    assert!(drawn(cx, &launched, settings::id::SWATCH));

    // High contrast takes its colours from the system: brand colour choices
    // are disabled, the custom controls are hidden, and clicking a colour
    // does nothing.
    click(cx, &launched, "High contrast");
    assert_eq!(saved(&home.path).settings().theme(), Theme::HighContrast);
    assert!(
        !drawn(cx, &launched, "hue-field"),
        "custom hue slider should be hidden in high contrast"
    );
    assert!(
        !drawn(cx, &launched, settings::id::HEX),
        "custom hex field should be hidden in high contrast"
    );
    assert!(
        !drawn(cx, &launched, settings::id::SWATCH),
        "custom swatch preview should be hidden in high contrast"
    );
    assert_eq!(
        on(cx, &launched, |window, _| {
            window.find_by_label("Teal").disabled()
        }),
        Some(true),
        "preset brand colours should be disabled in high contrast"
    );
    assert_eq!(
        on(cx, &launched, |window, _| {
            window.find_by_label("Custom").disabled()
        }),
        Some(true),
        "Custom brand colour should be disabled in high contrast"
    );
    click_label(cx, &launched, "Teal");
    assert_eq!(
        saved(&home.path).settings().brand_colour(),
        custom,
        "clicking a brand colour in high contrast must not change the saved choice"
    );

    // Leaving high contrast restores the saved custom colour and re-enables
    // picking another colour.
    click(cx, &launched, "Light");
    assert_eq!(saved(&home.path).settings().brand_colour(), custom);
    assert!(drawn(cx, &launched, "hue-field"));
    assert_ne!(
        on(cx, &launched, |window, _| {
            window.find_by_label("Teal").disabled()
        }),
        Some(true)
    );
    click_label(cx, &launched, "Teal");
    assert_eq!(
        saved(&home.path).settings().brand_colour(),
        BrandColour::Teal
    );
    assert!(!drawn(cx, &launched, "hue-field"));
}

#[gpui::test]
fn a_shortcut_can_be_rebound_with_ctrl_directly(cx: &mut TestAppContext) {
    start(cx);
    let home = home();
    let launched = launch(cx, &home.path);
    go(cx, &launched, Route::Settings);
    let screen = read(cx, &launched, |planner, _| {
        planner.settings().expect("the workspace is open").clone()
    });
    let rebind = |cx: &mut TestAppContext, launched: &Launched, command: Command, text: &str| {
        let screen = screen.clone();
        on(cx, launched, move |window, cx| {
            let field = screen
                .read(cx)
                .shortcut_field(command)
                .expect("every command has a field")
                .clone();
            field.update(cx, |field, cx| field.focus(window, cx));
        });
        settle(cx, launched);
        retype(cx, launched, text);
        press(cx, launched, "enter");
    };

    rebind(cx, &launched, Command::NewTask, "Ctrl+J");
    assert_eq!(
        on(cx, &launched, {
            let screen = screen.clone();
            move |_, cx| {
                screen
                    .read(cx)
                    .shortcut_error(Command::NewTask)
                    .map(|error| error.to_string())
            }
        }),
        None
    );
    assert_eq!(
        saved(&home.path)
            .settings()
            .shortcut(Command::NewTask)
            .to_string(),
        "Ctrl+J"
    );

    // An invalid chord gives a Ctrl+... example as well as Primary+....
    rebind(cx, &launched, Command::NewProject, "banana");
    let message = on(cx, &launched, {
        let screen = screen.clone();
        move |_, cx| {
            screen
                .read(cx)
                .shortcut_error(Command::NewProject)
                .map(|error| error.to_string())
        }
    })
    .expect("the problem is shown");
    assert!(
        message.contains("Ctrl+Shift+N"),
        "expected a Ctrl+Shift+N example, got: {message}"
    );
}

// -- Escape and focus ---------------------------------------------------------------

#[gpui::test]
fn escape_closes_the_topmost_thing_and_gives_the_focus_back(cx: &mut TestAppContext) {
    start(cx);
    let home = home();
    let launched = launch(cx, &home.path);
    let task = shown(cx, &launched)[0];
    let open_task = |cx: &mut TestAppContext, launched: &Launched| {
        read(cx, launched, |planner, cx| {
            planner.tasks().expect("open").read(cx).open_task_id()
        })
    };
    let focused = |cx: &mut TestAppContext, launched: &Launched| {
        on(cx, launched, |window, cx| window.focused(cx))
    };

    // The panel: opened by a press on a row, Escape closes it and the list
    // has the keyboard again, on that row, which Enter proves by opening it
    // again.
    self::open_task(cx, &launched, task);
    assert_eq!(open_task(cx, &launched), Some(task));
    press(cx, &launched, "escape");
    assert_eq!(open_task(cx, &launched), None);
    let opener = focused(cx, &launched).expect("the focus is somewhere");
    press(cx, &launched, "enter");
    assert_eq!(open_task(cx, &launched), Some(task));
    assert_ne!(
        focused(cx, &launched),
        Some(opener.clone()),
        "the focus moved into the panel"
    );

    // Search over an open panel: Escape ends the search first and returns
    // the focus to the panel, then closes the panel. The focus is on the
    // drawer's close button, which is not the same control once the results
    // have covered it and gone: it is found by what it is.
    let in_panel = focus_id(cx, &launched);
    assert_eq!(in_panel.as_deref(), Some(drawer::part::CLOSE));
    let search = shortcut(cx, &launched, Command::Search);
    press(cx, &launched, &search);
    type_text(cx, &launched, "hall");
    assert!(drawn(cx, &launched, app::id::SEARCH_RESULTS));
    press(cx, &launched, "escape");
    assert!(!drawn(cx, &launched, app::id::SEARCH_RESULTS));
    assert_eq!(
        open_task(cx, &launched),
        Some(task),
        "the panel is still open"
    );
    assert_eq!(focus_id(cx, &launched), in_panel);
    press(cx, &launched, "escape");
    assert_eq!(open_task(cx, &launched), None);
    assert_eq!(focused(cx, &launched), Some(opener));

    // The dialog: Escape closes it and the button that opened it has the
    // focus again, which Enter proves by opening it again.
    let dialog = read(cx, &launched, |planner, _| {
        planner.new_project().expect("open").clone()
    });
    let is_open = |cx: &mut TestAppContext, launched: &Launched| {
        let dialog = dialog.clone();
        on(cx, launched, move |_, cx| dialog.read(cx).is_open())
    };
    click(cx, &launched, app::id::NEW_PROJECT);
    assert!(is_open(cx, &launched));
    press(cx, &launched, "escape");
    assert!(!is_open(cx, &launched));
    press(cx, &launched, "enter");
    assert!(is_open(cx, &launched), "the focus came back to New project");
    press(cx, &launched, "escape");

    // A task's menu: Escape closes it and leaves the panel shut.
    click(cx, &launched, tasks::row_part(tasks::id::MORE, task));
    assert!(drawn(cx, &launched, tasks::id::menu::DELETE));
    press(cx, &launched, "escape");
    assert!(!drawn(cx, &launched, tasks::id::menu::DELETE));
    assert_eq!(open_task(cx, &launched), None);
    // And the focus is back on the menu's button: Enter opens it again.
    press(cx, &launched, "enter");
    assert!(drawn(cx, &launched, tasks::id::menu::DELETE));
}

#[gpui::test]
fn the_shell_commands_work_from_the_keyboard(cx: &mut TestAppContext) {
    start(cx);
    let home = home();
    let launched = launch(cx, &home.path);

    // The navigation hides and shows.
    let toggle = shortcut(cx, &launched, Command::ToggleSidebar);
    assert!(drawn(cx, &launched, app::id::NAVIGATION));
    press(cx, &launched, &toggle);
    assert!(!drawn(cx, &launched, app::id::NAVIGATION));
    press(cx, &launched, &toggle);
    assert!(drawn(cx, &launched, app::id::NAVIGATION));

    // Settings opens.
    let open_settings = shortcut(cx, &launched, Command::OpenSettings);
    press(cx, &launched, &open_settings);
    assert_eq!(
        read(cx, &launched, |planner, _| planner.route()),
        Some(Route::Settings)
    );

    // The new-project dialog opens.
    let new_project = shortcut(cx, &launched, Command::NewProject);
    press(cx, &launched, &new_project);
    assert!(drawn(cx, &launched, projects::id::NAME));
    press(cx, &launched, "escape");

    // A new task opens in the panel with its title ready to type over, and
    // the complete shortcut marks it done.
    let new_task = shortcut(cx, &launched, Command::NewTask);
    press(cx, &launched, &new_task);
    let task = read(cx, &launched, |planner, cx| {
        planner.tasks().expect("open").read(cx).open_task_id()
    })
    .expect("the new task is open");
    type_text(cx, &launched, "Order more tea");
    assert_eq!(
        document(cx, &launched, |document| document
            .task(task)
            .unwrap()
            .title()
            .to_owned()),
        "Order more tea"
    );
    let complete = shortcut(cx, &launched, Command::CompleteTask);
    press(cx, &launched, &complete);
    assert_eq!(
        document(cx, &launched, |document| document
            .task(task)
            .unwrap()
            .status()),
        Status::Done
    );
}

#[gpui::test]
fn the_account_menu_switches_person_and_opens_settings(cx: &mut TestAppContext) {
    start(cx);
    let home = home();
    let launched = launch(cx, &home.path);
    let (current, other) = document(cx, &launched, |document| {
        let current = document.active_person().map(|person| person.id());
        let other = document
            .people()
            .find(|person| Some(person.id()) != current)
            .map(|person| person.id())
            .unwrap();
        (current, other)
    });

    click(cx, &launched, app::id::ACCOUNT);
    click(cx, &launched, app::id::ACCOUNT_SWITCH);
    click(
        cx,
        &launched,
        ElementId::Name(format!("{}/{}", app::id::ACCOUNT_PERSON, other).into()),
    );
    let active = document(cx, &launched, |document| {
        document.active_person().map(|person| person.id())
    });
    assert_eq!(active, Some(other));
    assert_ne!(active, current);
    // "My tasks" is now the other person's.
    let mine = shown(cx, &launched);
    assert!(document(cx, &launched, |document| {
        mine.iter()
            .all(|task| document.task(*task).unwrap().assignee() == Some(other))
    }));

    click(cx, &launched, app::id::ACCOUNT);
    click(cx, &launched, app::id::ACCOUNT_SETTINGS);
    assert_eq!(
        read(cx, &launched, |planner, _| planner.route()),
        Some(Route::Settings)
    );
}

// -- Storage ------------------------------------------------------------------------

#[gpui::test]
fn a_file_that_is_not_a_workspace_is_reported_and_left_alone(cx: &mut TestAppContext) {
    start(cx);
    let home = home();
    let damaged = "{ \"this is\": not a workspace";
    std::fs::write(&home.path, damaged).unwrap();

    let launched = launch(cx, &home.path);

    let message = read(cx, &launched, |planner, _| {
        planner.load_error().map(|error| error.to_string())
    })
    .expect("the window says the file could not be read");
    assert!(message.contains("workspace.json"), "{message}");
    assert!(drawn(cx, &launched, app::id::LOAD_FAILED));
    assert!(drawn(cx, &launched, app::id::RETRY_LOAD));
    assert!(
        !drawn(cx, &launched, app::id::NAVIGATION),
        "no workspace is shown"
    );
    assert_eq!(std::fs::read_to_string(&home.path).unwrap(), damaged);

    // Trying again reads the same file and changes nothing.
    click(cx, &launched, app::id::RETRY_LOAD);
    assert!(drawn(cx, &launched, app::id::LOAD_FAILED));
    assert_eq!(std::fs::read_to_string(&home.path).unwrap(), damaged);

    // With the file moved aside, as the message says, trying again starts a
    // new workspace.
    std::fs::rename(&home.path, home.path.with_extension("damaged")).unwrap();
    click(cx, &launched, app::id::RETRY_LOAD);
    assert!(read(cx, &launched, |planner, _| planner
        .load_error()
        .is_none()));
    assert!(drawn(cx, &launched, app::id::NAVIGATION));
    assert_eq!(
        std::fs::read_to_string(home.path.with_extension("damaged")).unwrap(),
        damaged
    );
}

// -- Keyboard -----------------------------------------------------------------------

/// The observed element that has the keyboard focus: the last id of the
/// deepest one that says it is focused.
fn focus_id(cx: &mut TestAppContext, launched: &Launched) -> Option<String> {
    on(cx, launched, |window, _| {
        window
            .elements()
            .iter()
            .filter(|element| element.focused() == Some(true))
            .max_by_key(|element| element.path().len())
            .and_then(|element| element.path().last().map(|id| id.to_string()))
    })
}

#[gpui::test]
fn tab_walks_the_window_in_reading_order(cx: &mut TestAppContext) {
    start(cx);
    let home = home();
    let launched = launch(cx, &home.path);
    let rows = shown(cx, &launched);
    assert_eq!(
        rows.len(),
        4,
        "My tasks, where the walk is short enough to finish"
    );
    let projects: Vec<String> = document(cx, &launched, |document| {
        document
            .projects()
            .map(|project| format!("nav/{}", Route::Tasks(Scope::Project(project.id())).value()))
            .collect()
    });

    // A text field is observed as its editor, which has no name of its own.
    const TEXT: &str = "input-state";
    let mut expected: Vec<String> = Vec::new();
    // The title bar, start to end.
    expected.extend([app::id::NAVIGATION_TOGGLE, TEXT, "account"].map(str::to_owned));
    // The navigation, top to bottom.
    expected.extend(
        [
            "nav/my-tasks",
            "nav/all-tasks",
            "nav/today",
            "nav/overdue",
            "nav/unassigned",
        ]
        .map(str::to_owned),
    );
    expected.extend(projects);
    expected.extend(["new-project", "nav/overview", "nav/settings"].map(str::to_owned));
    // The page: its command, its filters, its list.
    expected.extend(
        [
            "new-task",
            TEXT,
            "filter-status",
            "filter-priority",
            TEXT,
            "filter-due",
        ]
        .map(str::to_owned),
    );
    // The list is one stop: the arrow keys move over its headings and its
    // rows from there, and Enter on the cell of a row's checkbox or of its
    // menu button moves into it.
    expected.push(tasks::id::GRID.to_owned());
    // And round to the start again.
    expected.push(app::id::NAVIGATION_TOGGLE.to_owned());

    let mut walked = Vec::new();
    for _ in 0..expected.len() {
        press(cx, &launched, "tab");
        walked.push(focus_id(cx, &launched).unwrap_or_else(|| "nothing".to_owned()));
    }
    assert_eq!(walked, expected);

    // Shift+Tab goes back the way it came.
    press(cx, &launched, "shift-tab");
    assert_eq!(
        focus_id(cx, &launched),
        expected.iter().rev().nth(1).cloned()
    );
}

// -- Responsive folding, overlay panel, search rows, load error & nav scroll --------

#[gpui::test]
fn narrow_windows_fold_navigation_and_overlay_the_task_panel(cx: &mut TestAppContext) {
    start(cx);
    // The docked navigation's width, and how far its Tasks row is from the
    // top of its region.
    let docked = {
        let home = home();
        let launched = launch(cx, &home.path);
        on(cx, &launched, |window, _| {
            let region = window
                .find(gpui_fluent_ui::component::layout::part::NAVIGATION)
                .bounds();
            let row = window
                .find(app::id::nav_row(Route::Tasks(Scope::All)))
                .bounds();
            (region.size.width, row.top() - region.top())
        })
    };
    assert_eq!(
        docked.0,
        gpui_fluent_ui::component::layout::NAVIGATION_WIDTH
    );
    for width in [320., 390., 480., 640., 683., 768.] {
        let home = home();
        let viewport = gpui_fluent_ui::size(px(width), px(600.));
        let launched = launch_at(cx, &home.path, viewport);

        // Navigation folds into a drawer below XLarge so the page gets the full width.
        assert!(
            on(cx, &launched, |window, cx| {
                gpui_fluent_ui::component::layout::is_navigation_folded(window, cx)
            }),
            "navigation should fold at {width}px"
        );
        assert!(
            !drawn(cx, &launched, app::id::NAVIGATION),
            "folded navigation drawer starts closed at {width}px"
        );
        let content_before = on(cx, &launched, |window, _| {
            window
                .find(gpui_fluent_ui::component::layout::part::CONTENT)
                .bounds()
                .size
                .width
        });
        assert_eq!(content_before, px(width));

        // Clicking the toggle opens the folded drawer; let its entrance
        // animation finish, then choosing a route closes it.
        click(cx, &launched, app::id::NAVIGATION_TOGGLE);
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(400));
        settle(cx, &launched);
        assert!(drawn(cx, &launched, app::id::NAVIGATION));
        // The folded navigation is laid out as the docked one: as wide, and
        // its rows as far from its top.
        let folded = on(cx, &launched, |window, _| {
            let surface = window.find(drawer::part::SURFACE).bounds();
            let navigation = window.find(app::id::NAVIGATION).bounds();
            let row = window
                .find(app::id::nav_row(Route::Tasks(Scope::All)))
                .bounds();
            (navigation.size.width, row.top() - surface.top())
        });
        assert_eq!(folded, docked, "folded navigation at {width}px");
        click(cx, &launched, app::id::nav_row(Route::Tasks(Scope::All)));
        assert_eq!(
            read(cx, &launched, |planner, _| planner.route()),
            Some(Route::Tasks(Scope::All))
        );
        assert!(
            !drawn(cx, &launched, app::id::NAVIGATION),
            "choosing a destination closes the folded drawer"
        );

        // The sidebar shortcut toggles the folded drawer too.
        let toggle = shortcut(cx, &launched, Command::ToggleSidebar);
        press(cx, &launched, &toggle);
        assert!(drawn(cx, &launched, app::id::NAVIGATION));
        press(cx, &launched, &toggle);
        assert!(!drawn(cx, &launched, app::id::NAVIGATION));

        // Opening a task overlays the panel instead of crushing the list.
        let task = shown(cx, &launched)[0];
        open_task(cx, &launched, task);
        assert!(drawn(cx, &launched, panel::id::PANEL));
        let (content_with_panel, panel_bounds) = on(cx, &launched, |window, _| {
            (
                window
                    .find(gpui_fluent_ui::component::layout::part::CONTENT)
                    .bounds(),
                window.find(panel::id::PANEL).bounds(),
            )
        });
        assert_eq!(
            content_with_panel.size.width,
            px(width),
            "task panel should overlay rather than shrink the page at {width}px"
        );
        assert_eq!(panel_bounds.right(), content_with_panel.right());
        assert_eq!(panel_bounds.size.width, layout::PANEL_WIDTH.min(px(width)));

        // A full-width panel leaves no backdrop to tap. Check the
        // close button and footer without relying on the keyboard.
        if panel_bounds.left() == content_with_panel.left() {
            on(cx, &launched, |window, cx| {
                for id in [
                    drawer::part::CLOSE,
                    panel::id::COMPLETE,
                    panel::id::DUPLICATE,
                    panel::id::DELETE,
                ] {
                    let control = window.find(id).bounds();
                    assert!(
                        control.is_contained_within(&panel_bounds),
                        "{id} at {width}px: {control:?}"
                    );
                }
                window.click(drawer::part::CLOSE, cx);
            });
            settle(cx, &launched);
            assert!(!drawn(cx, &launched, panel::id::PANEL));
        } else {
            // Escape closes the overlaid panel cleanly.
            press(cx, &launched, "escape");
            assert!(!drawn(cx, &launched, panel::id::PANEL));

            // Clicking the backdrop closes the overlaid panel too.
            open_task(cx, &launched, task);
            assert!(drawn(cx, &launched, app::id::PANEL_BACKDROP));
            click(cx, &launched, app::id::PANEL_BACKDROP);
            assert!(!drawn(cx, &launched, panel::id::PANEL));
        }
        on(cx, &launched, |window, _| window.remove_window());
        cx.run_until_parked();
    }
}

#[gpui::test]
fn phone_filters_search_and_project_creation_work_by_pointer(cx: &mut TestAppContext) {
    start(cx);
    let launched = launch_with(cx, None, gpui_fluent_ui::size(px(320.), px(568.)));

    assert!(!drawn(cx, &launched, tasks::id::TOOLBAR));
    click(cx, &launched, tasks::id::FILTER_TOGGLE);
    click(cx, &launched, tasks::id::TEXT_FILTER);
    type_text(cx, &launched, "zzzz");
    assert!(shown(cx, &launched).is_empty());
    on(cx, &launched, |window, _| {
        assert!(window.find(tasks::id::CLEAR).bounds().bottom() <= window.viewport_size().height);
    });
    click(cx, &launched, tasks::id::CLEAR);
    assert!(!shown(cx, &launched).is_empty());
    click(cx, &launched, tasks::id::FILTER_TOGGLE);
    assert!(!drawn(cx, &launched, tasks::id::TOOLBAR));

    click(cx, &launched, app::id::SEARCH);
    type_text(cx, &launched, "garden");
    let project = document(cx, &launched, |document| {
        document
            .projects()
            .find(|project| project.name() == "Station garden")
            .unwrap()
            .id()
    });
    click(cx, &launched, (app::id::RESULT_PROJECT, project.get()));
    assert_eq!(
        read(cx, &launched, |planner, _| planner.route()),
        Some(Route::Tasks(Scope::Project(project)))
    );
    click(cx, &launched, tasks::id::PROJECT_MORE);
    assert!(drawn(cx, &launched, tasks::id::DELETE_PROJECT));
    click(cx, &launched, tasks::id::ARCHIVE);
    assert!(document(cx, &launched, |document| document
        .project(project)
        .unwrap()
        .is_archived()));

    click(cx, &launched, app::id::NAVIGATION_TOGGLE);
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(400));
    settle(cx, &launched);
    scroll_down(cx, &launched, drawer::part::BODY, 400.);
    click(cx, &launched, app::id::NEW_PROJECT);
    click_field(cx, &launched, projects::id::NAME);
    type_text(cx, &launched, "Phone project");
    click(cx, &launched, projects::id::NEXT);
    click(cx, &launched, projects::id::NEXT);
    on(cx, &launched, |window, _| {
        let dialog = window.find(projects::id::DIALOG).bounds();
        for id in [
            projects::id::CANCEL,
            projects::id::BACK,
            projects::id::CREATE,
        ] {
            let button = window.find(id).bounds();
            assert!(
                button.is_contained_within(&dialog),
                "{id}: {button:?} in {dialog:?}"
            );
        }
    });
    click(cx, &launched, projects::id::CREATE);
    assert!(document(cx, &launched, |document| document
        .projects()
        .any(|project| project.name() == "Phone project")));
}

#[gpui::test]
fn load_error_hides_global_search_and_separates_technical_detail(cx: &mut TestAppContext) {
    start(cx);
    let home = home();
    std::fs::write(&home.path, "{ \"this is\": not a workspace").unwrap();
    let launched = launch(cx, &home.path);

    assert!(drawn(cx, &launched, app::id::LOAD_FAILED));
    assert!(
        !drawn(cx, &launched, app::id::SEARCH),
        "global search must not show when no workspace is loaded"
    );

    // The search shortcut must not focus the hidden search field either.
    let search = shortcuts::keystroke(Command::Search.default_chord());
    press(cx, &launched, &search);
    let focused = on(cx, &launched, |window, cx| {
        launched
            .planner
            .read(cx)
            .search()
            .focus_handle(cx)
            .is_focused(window)
    });
    assert!(
        !focused,
        "search shortcut must not focus search on load error"
    );

    // Calm recovery guidance is separated from the technical parser error.
    let body = on(cx, &launched, |window, _| {
        window
            .within(app::id::LOAD_FAILED)
            .find("body")
            .value()
            .map(str::to_owned)
    });
    assert!(
        body.as_deref()
            .is_some_and(|text| !text.contains("expected ident") && !text.contains("line 1")),
        "parser internals should not be spliced into the main recovery paragraph: {body:?}"
    );
    assert!(
        drawn(cx, &launched, app::id::LOAD_FAILED_DETAIL),
        "technical detail block should be shown separately on load error"
    );
    let (path_text, detail_text) = on(cx, &launched, |window, _| {
        let box_el = window.within(app::id::LOAD_FAILED_DETAIL);
        (
            box_el.find("path").value().map(str::to_owned),
            box_el.find("detail").value().map(str::to_owned),
        )
    });
    assert!(
        path_text
            .as_deref()
            .is_some_and(|text| text.contains("workspace.json")),
        "detail block should show the file path: {path_text:?}"
    );
    assert!(
        detail_text
            .as_deref()
            .is_some_and(|text| text.contains("line 1")),
        "detail block should show the parser detail: {detail_text:?}"
    );
}

#[gpui::test]
fn navigation_scrolls_to_workspace_items_at_minimum_height(cx: &mut TestAppContext) {
    start(cx);
    let home = home();
    let viewport = gpui_fluent_ui::size(
        layout::window_default().width,
        layout::window_minimum().height,
    );
    let launched = launch_at(cx, &home.path, viewport);

    let settings_bottom = |cx: &mut TestAppContext| {
        on(cx, &launched, |window, _| {
            let nav = window.find(app::id::NAVIGATION).bounds();
            let settings = window.find(app::id::nav_row(Route::Settings)).bounds();
            (nav.bottom(), settings.bottom())
        })
    };
    let (nav_bottom, before) = settings_bottom(cx);
    assert!(
        before > nav_bottom,
        "at 600px height Settings starts below the navigation viewport ({before:?} vs {nav_bottom:?})"
    );

    scroll_down(cx, &launched, "navigation-scroll", 400.);
    let (nav_bottom, after) = settings_bottom(cx);
    assert!(
        after <= nav_bottom,
        "scrolling navigation must bring Settings into view ({after:?} vs {nav_bottom:?})"
    );
}

#[gpui::test]
fn search_result_row_is_clickable_across_its_full_width_and_explains_non_title_matches(
    cx: &mut TestAppContext,
) {
    start(cx);
    let home = home();
    let launched = launch(cx, &home.path);

    let search = shortcut(cx, &launched, Command::Search);
    press(cx, &launched, &search);
    type_text(cx, &launched, "budget");

    // Curly quotes in the results heading.
    let title = on(cx, &launched, |window, _| {
        window
            .find(gpui_fluent_ui::component::layout::part::PAGE_TITLE)
            .label()
            .map(str::to_owned)
    });
    assert_eq!(title.as_deref(), Some("Results for \u{201c}budget\u{201d}"));

    // Find a task that matched via the Budget tag rather than its title.
    let tagged_task = document(cx, &launched, |document| {
        document
            .search("budget")
            .into_iter()
            .find_map(|hit| match hit {
                planner_core::SearchHit::Task(task)
                    if !task.title().to_ascii_lowercase().contains("budget") =>
                {
                    Some(task.id())
                }
                _ => None,
            })
            .expect("sample workspace has tasks tagged Budget without 'budget' in title")
    });

    // The non-title match explains why it appeared, visually and to screen readers.
    let (has_match_element, match_hint) = on(cx, &launched, |window, _| {
        let button = window.find((app::id::RESULT_TASK, tagged_task.get()));
        let description = button.description().map(str::to_owned);
        let has_el = window
            .within((app::id::RESULT_TASK, tagged_task.get()))
            .try_find(app::id::RESULT_MATCH)
            .is_some();
        (has_el, description)
    });
    assert!(
        has_match_element,
        "non-title match should render a match hint"
    );
    assert_eq!(match_hint.as_deref(), Some("Tagged \u{201c}Budget\u{201d}"));

    // Clicking on the trailing half of the row (over the project/status detail)
    // must open the task too, not only clicking the title on the left.
    let detail_center = on(cx, &launched, |window, _| {
        let button = window
            .find((app::id::RESULT_TASK, tagged_task.get()))
            .bounds();
        let detail = window
            .within((app::id::RESULT_TASK, tagged_task.get()))
            .find(app::id::RESULT_DETAIL)
            .bounds();
        // The clickable button must span the full row width, covering the detail column.
        assert!(
            button.right() >= detail.right(),
            "result button should cover full row width ({:?} vs {:?})",
            button,
            detail
        );
        detail.center()
    });
    on(cx, &launched, |window, cx| {
        window.pointer_move(detail_center, None, cx);
        window.pointer_down(detail_center, MouseButton::Left, cx);
        window.pointer_up(detail_center, MouseButton::Left, cx);
    });
    settle(cx, &launched);
    assert_eq!(
        read(cx, &launched, |planner, cx| {
            planner.tasks().expect("open").read(cx).open_task_id()
        }),
        Some(tagged_task),
        "clicking the trailing half of a search result row must open the task"
    );
}

// -- Task list controls and empty states --------------------------------------------

#[gpui::test]
fn task_list_clears_scrollbar_hides_redundant_assignee_and_uses_short_filter_copy(
    cx: &mut TestAppContext,
) {
    start(cx);
    let home = home();
    let launched = launch(cx, &home.path);

    // "My tasks" opens first: open-only subtitle avoids "4 tasks, 4 open",
    // the redundant Assignee column is omitted, and the text filter uses a
    // short placeholder that does not truncate beside the task panel.
    on(cx, &launched, |window, _| {
        let description = window
            .find(gpui_fluent_ui::component::layout::part::PAGE_DESCRIPTION)
            .value()
            .map(str::to_owned);
        assert_eq!(description.as_deref(), Some("4 open tasks"));

        let header = window.within(datagrid::part::HEADER);
        assert!(
            header.try_find(tasks::id::column::ASSIGNEE).is_none(),
            "My tasks should not repeat the same Assignee column on every row"
        );

        let placeholder = window
            .find_by_label("Filter tasks by text")
            .placeholder()
            .map(str::to_owned);
        assert_eq!(placeholder.as_deref(), Some("Filter"));
    });

    // "Unassigned" also omits the redundant Assignee column and uses the
    // concise open-only subtitle.
    go(cx, &launched, Route::Tasks(Scope::Unassigned));
    on(cx, &launched, |window, _| {
        let description = window
            .find(gpui_fluent_ui::component::layout::part::PAGE_DESCRIPTION)
            .value()
            .map(str::to_owned);
        assert_eq!(description.as_deref(), Some("6 open tasks"));

        let header = window.within(datagrid::part::HEADER);
        assert!(
            header.try_find(tasks::id::column::ASSIGNEE).is_none(),
            "Unassigned should not show an Assignee column"
        );
    });

    // "All tasks" keeps the Assignee column and "total tasks, open open" copy,
    // and leaves a full 16px scrollbar gutter to the right of the `…` button.
    go(cx, &launched, Route::Tasks(Scope::All));
    let first = shown(cx, &launched)[0];
    on(cx, &launched, |window, _| {
        let description = window
            .find(gpui_fluent_ui::component::layout::part::PAGE_DESCRIPTION)
            .value()
            .map(str::to_owned);
        assert_eq!(description.as_deref(), Some("70 tasks, 40 open"));

        let header = window.within(datagrid::part::HEADER);
        assert!(
            header.try_find(tasks::id::column::ASSIGNEE).is_some(),
            "All tasks should keep the Assignee column"
        );

        let row = window.find(tasks::row_part(tasks::id::ROW, first)).bounds();
        let more = window
            .find(tasks::row_part(tasks::id::MORE, first))
            .bounds();
        let trailing = row.right() - more.right();
        assert!(
            trailing >= px(16.),
            "the `…` button must sit clear of the 16px vertical scrollbar track, got {trailing:?}"
        );
    });
}

#[gpui::test]
fn row_menu_separates_delete_with_ellipsis_and_divider(cx: &mut TestAppContext) {
    start(cx);
    let home = home();
    let launched = launch(cx, &home.path);
    go(cx, &launched, Route::Tasks(Scope::All));
    let first = shown(cx, &launched)[0];

    click(cx, &launched, tasks::row_part(tasks::id::MORE, first));
    on(cx, &launched, |window, _| {
        let duplicate = window.find(tasks::id::menu::DUPLICATE);
        let delete = window.find(tasks::id::menu::DELETE);
        assert_eq!(delete.label(), Some("Delete\u{2026}"));
        assert!(
            delete.bounds().top() > duplicate.bounds().bottom(),
            "a divider must separate Duplicate ({:?}) from Delete… ({:?})",
            duplicate.bounds(),
            delete.bounds()
        );
    });
}

#[gpui::test]
fn empty_unfiltered_and_archived_project_hide_dead_chrome_and_promote_restore(
    cx: &mut TestAppContext,
) {
    start(cx);
    let home = home();
    let launched = launch(cx, &home.path);
    let project = document(cx, &launched, |document| {
        document
            .projects()
            .next()
            .expect("the sample workspace has a project")
            .id()
    });
    go(cx, &launched, Route::Tasks(Scope::Project(project)));

    // Active project separates prose description and task counts with a middle dot,
    // and Delete project carries an ellipsis because it opens a confirmation dialog.
    on(cx, &launched, |window, _| {
        let description = window
            .find(gpui_fluent_ui::component::layout::part::PAGE_DESCRIPTION)
            .value()
            .map(str::to_owned)
            .unwrap_or_default();
        assert!(
            description.contains(" \u{00b7} "),
            "project description should separate prose and counts with a middle dot: {description:?}"
        );
        assert!(
            !description.contains(". \u{00b7}"),
            "project description should not double punctuation before the middle dot: {description:?}"
        );
        assert_eq!(
            window.find(tasks::id::DELETE_PROJECT).label(),
            Some("Delete project\u{2026}")
        );
    });

    // Empty all tasks in the project: an empty unfiltered list hides dead filters
    // and empty grid headers.
    let store = read(cx, &launched, |planner, _| {
        planner.store().expect("the workspace is open").clone()
    });
    on(cx, &launched, |_, cx| {
        store.update(cx, |store, cx| {
            store
                .edit(cx, |document, _| {
                    let ids: Vec<_> = document
                        .tasks()
                        .filter(|task| task.project() == project)
                        .map(|task| task.id())
                        .collect();
                    for id in ids {
                        document.delete_task(id)?;
                    }
                    Ok(())
                })
                .expect("project tasks deleted");
        });
    });
    settle(cx, &launched);
    assert!(drawn(cx, &launched, tasks::id::EMPTY));
    assert!(
        !drawn(cx, &launched, tasks::id::TOOLBAR),
        "empty unfiltered list should hide filter toolbar"
    );
    assert!(
        !drawn(cx, &launched, tasks::id::GRID),
        "empty unfiltered list should hide empty DataGrid header"
    );

    // Archiving the empty project omits disabled New task, keeps Delete project…
    // before primary Restore project, and separates description from "No tasks".
    click(cx, &launched, tasks::id::ARCHIVE);
    assert!(drawn(cx, &launched, tasks::id::ARCHIVED));
    assert!(drawn(cx, &launched, tasks::id::EMPTY));
    assert!(!drawn(cx, &launched, tasks::id::TOOLBAR));
    assert!(!drawn(cx, &launched, tasks::id::GRID));
    assert!(
        !drawn(cx, &launched, tasks::id::NEW_TASK),
        "archived project should omit the disabled New task button"
    );
    on(cx, &launched, |window, _| {
        let delete = window.find(tasks::id::DELETE_PROJECT);
        let restore = window.find(tasks::id::RESTORE);
        assert_eq!(delete.label(), Some("Delete project\u{2026}"));
        assert!(
            restore.bounds().left() > delete.bounds().right(),
            "Restore project should sit at the trailing primary position after Delete project…"
        );
        let description = window
            .find(gpui_fluent_ui::component::layout::part::PAGE_DESCRIPTION)
            .value()
            .map(str::to_owned)
            .unwrap_or_default();
        assert!(
            description.ends_with(" \u{00b7} No tasks"),
            "archived empty project description should end with ` · No tasks`, got {description:?}"
        );
    });

    // A filtered list that matches nothing STILL keeps the toolbar and grid header
    // so the user can see and edit their active filters.
    go(cx, &launched, Route::Tasks(Scope::All));
    click_label(cx, &launched, "Filter tasks by text");
    type_text(cx, &launched, "zzzz");
    assert!(drawn(cx, &launched, tasks::id::EMPTY));
    assert!(drawn(cx, &launched, tasks::id::TOOLBAR));
    assert!(drawn(cx, &launched, tasks::id::GRID));
}

// -- Task panel, Overview and New project dialog ------------------------------------

#[gpui::test]
fn overview_offers_new_project_and_avatar_group_overflow(cx: &mut TestAppContext) {
    start(cx);
    let home = home();
    let launched = launch(cx, &home.path);
    go(cx, &launched, Route::Overview);

    // Overview's header offers "New project" when projects exist.
    assert!(
        drawn(cx, &launched, overview::id::NEW_PROJECT),
        "Overview shows a New project button in its header"
    );
    click(cx, &launched, overview::id::NEW_PROJECT);
    let dialog = read(cx, &launched, |planner, _| {
        planner.new_project().expect("open").clone()
    });
    assert!(
        on(cx, &launched, move |_, cx| dialog.read(cx).is_open()),
        "Overview's New project button opens the dialog"
    );
    press(cx, &launched, "escape");

    // Project cards use AvatarGroup with overflow: Tool library has 5 members,
    // so capping inline items at 4 shows an overflow button whose popover opens
    // without navigating away from Overview.
    let tool_library = document(cx, &launched, |document| {
        document
            .projects()
            .find(|project| project.name() == "Tool library")
            .expect("the sample has Tool library")
            .id()
    });
    let card = ElementId::NamedInteger(overview::id::CARD.into(), tool_library.get());
    on(cx, &launched, |window, cx| {
        window
            .within(card.clone())
            .click(avatargroup::part::OVERFLOW, cx);
    });
    settle(cx, &launched);
    assert_eq!(
        read(cx, &launched, |planner, _| planner.route()),
        Some(Route::Overview),
        "opening the member overflow popover stays on Overview"
    );
    assert!(
        drawn(cx, &launched, avatargroup::part::CONTENT),
        "the overflow popover lists the remaining members"
    );
}

#[gpui::test]
fn new_project_picks_colour_with_swatch_picker_and_curly_quotes(cx: &mut TestAppContext) {
    start(cx);
    let home = home();
    let launched = launch(cx, &home.path);
    click(cx, &launched, app::id::NEW_PROJECT);

    // SwatchPicker replaces plain radios: the second swatch is Teal.
    on(cx, &launched, |window, cx| {
        window
            .within(projects::id::COLOUR)
            .click(swatchpicker::part::swatch(2), cx);
    });
    settle(cx, &launched);
    assert!(
        drawn(cx, &launched, "colour-preview"),
        "a live project tile preview accompanies the swatches"
    );

    click_field(cx, &launched, projects::id::NAME);
    type_text(cx, &launched, "River walk");
    click(cx, &launched, projects::id::NEXT);
    click(cx, &launched, projects::id::NEXT);
    click(cx, &launched, projects::id::CREATE);

    let colour = document(cx, &launched, |document| {
        document
            .projects()
            .find(|project| project.name() == "River walk")
            .expect("the project was created")
            .colour()
    });
    assert_eq!(colour, ProjectColour::Teal);
    assert!(
        toasts(cx, &launched).contains(&"Created \u{201c}River walk\u{201d}".to_owned()),
        "toast uses curly quotes: {:?}",
        toasts(cx, &launched)
    );
}

// The panel's drawer keeps Fluent's 24px around its header, fields and
// footer, and 16px in the compact density, as the rest of the window
// tightens.
#[gpui::test]
fn the_task_panel_tightens_with_the_compact_density(cx: &mut TestAppContext) {
    start(cx);
    let home = home();
    let launched = launch(cx, &home.path);
    let task = shown(cx, &launched)[0];
    open_task(cx, &launched, task);
    let measure = |cx: &mut TestAppContext, launched: &Launched| {
        on(cx, launched, |window, cx| {
            let header = window.find(drawer::part::HEADER).bounds();
            let title = window.find(drawer::part::TITLE).bounds();
            (
                control_size(cx),
                (title.left() - header.left(), title.top() - header.top()),
                window.find(tasks::id::NEW_TASK).bounds().size.height,
                window.find(panel::id::COMPLETE).bounds().size.height,
                window.find(app::id::NAVIGATION_TOGGLE).bounds().size.height,
                window.find(app::id::SEARCH).bounds().size.height,
                window.find(app::id::ACCOUNT).bounds().size.height,
                window
                    .find(tasks::row_part(tasks::id::MORE, task))
                    .bounds()
                    .size
                    .height,
            )
        })
    };
    assert_eq!(
        measure(cx, &launched),
        (
            FluentSize::Medium,
            (px(24.), px(24.)),
            px(32.),
            px(32.),
            px(32.),
            px(32.),
            px(32.),
            px(24.),
        )
    );

    cx.update(|cx| ActiveDensity::set(Density::Compact, cx));
    settle(cx, &launched);
    on(cx, &launched, |window, _| {
        // The tags field, assignee picker and task checkbox share the row height.
        let height = FluentSize::Small.control_height();
        assert_eq!(
            window
                .within("tags-field")
                .find(gpui::component::tagpicker::part::TRIGGER)
                .bounds()
                .size
                .height,
            height
        );
        assert_eq!(
            window.find(panel::id::ASSIGNEE).bounds().size.height,
            height
        );
        assert_eq!(
            window
                .find(tasks::row_part(tasks::id::DONE, task))
                .bounds()
                .size
                .height,
            height
        );
    });
    assert_eq!(
        measure(cx, &launched),
        (
            FluentSize::Small,
            (px(16.), px(16.)),
            px(24.),
            px(24.),
            px(32.),
            px(32.),
            px(32.),
            px(24.),
        )
    );
    cx.update(|cx| ActiveDensity::set(Density::Comfortable, cx));
    settle(cx, &launched);
    assert_eq!(
        measure(cx, &launched),
        (
            FluentSize::Medium,
            (px(24.), px(24.)),
            px(32.),
            px(32.),
            px(32.),
            px(32.),
            px(32.),
            px(24.),
        )
    );
}

// The dialogs and the density switch are pinned to the medium size: they keep
// it when the rest of the window follows the compact density.
#[gpui::test]
fn dialogs_and_the_density_switch_keep_their_size_in_the_compact_density(cx: &mut TestAppContext) {
    start(cx);
    let home = home();
    let launched = launch(cx, &home.path);
    let task = shown(cx, &launched)[0];
    let size = |cx: &mut TestAppContext, launched: &Launched, id: &'static str| {
        on(cx, launched, |window, _| window.find(id).bounds().size)
    };
    let measure = |cx: &mut TestAppContext, launched: &Launched| {
        go(cx, launched, Route::Settings);
        let switch = size(cx, launched, settings::id::DENSITY);

        click(cx, launched, app::id::NEW_PROJECT);
        let new_project = [projects::id::NAME, projects::id::CANCEL, projects::id::NEXT]
            .map(|id| size(cx, launched, id).height);
        click(cx, launched, projects::id::CANCEL);

        go(cx, launched, Route::Tasks(Scope::Mine));
        click(cx, launched, tasks::row_part(tasks::id::MORE, task));
        click(cx, launched, tasks::id::menu::DELETE);
        let confirm = [app::id::CONFIRM_CANCEL, app::id::CONFIRM_DELETE]
            .map(|id| size(cx, launched, id).height);
        click(cx, launched, app::id::CONFIRM_CANCEL);

        let tier = on(cx, launched, |_, cx| control_size(cx));
        (tier, switch, new_project, confirm)
    };

    let (tier, switch, new_project, confirm) = measure(cx, &launched);
    assert_eq!(tier, FluentSize::Medium);
    assert_eq!(new_project[1..], [px(32.), px(32.)]);
    assert_eq!(confirm, [px(32.), px(32.)]);

    cx.update(|cx| ActiveDensity::set(Density::Compact, cx));
    settle(cx, &launched);
    assert_eq!(
        measure(cx, &launched),
        (FluentSize::Small, switch, new_project, confirm),
        "the density switch and the dialogs' controls do not shrink"
    );
}

#[gpui::test]
fn new_project_picks_a_visible_colour_in_high_contrast(cx: &mut TestAppContext) {
    start(cx);
    let home = home();
    let launched = launch(cx, &home.path);
    go(cx, &launched, Route::Settings);
    click(cx, &launched, "High contrast");
    assert_eq!(saved(&home.path).settings().theme(), Theme::HighContrast);
    click(cx, &launched, app::id::NEW_PROJECT);

    on(cx, &launched, |window, _| {
        for label in ["Blue", "Teal", "Green", "Amber", "Purple", "Rose"] {
            assert_eq!(window.find(label).label(), Some(label));
            window.within(label).find(radio::part::LABEL);
        }
        assert_eq!(window.find("Blue").checked(), Some(true));
    });

    click(cx, &launched, "Teal");
    on(cx, &launched, |window, _| {
        assert_eq!(window.find("Teal").checked(), Some(true));
        assert_eq!(window.find("Blue").checked(), Some(false));
    });

    click_field(cx, &launched, projects::id::NAME);
    type_text(cx, &launched, "River walk");
    click(cx, &launched, projects::id::NEXT);
    click(cx, &launched, projects::id::NEXT);
    click(cx, &launched, projects::id::CREATE);

    let created = saved(&home.path);
    let project = created
        .document()
        .projects()
        .find(|project| project.name() == "River walk")
        .expect("the project was saved");
    assert_eq!(project.colour(), ProjectColour::Teal);
}

#[gpui::test]
fn task_panel_uses_details_title_omits_duplicate_persona_and_separates_delete(
    cx: &mut TestAppContext,
) {
    start(cx);
    let home = home();
    let launched = launch(cx, &home.path);
    let task = shown(cx, &launched)[0];
    open_task(cx, &launched, task);

    // No redundant Persona card under the Assignee Combobox.
    assert!(
        !drawn(cx, &launched, "assignee-persona"),
        "the duplicate assignee Persona below the Combobox is gone"
    );

    // The drawer is titled "Task details", not generic "Task".
    let surface_label = on(cx, &launched, |window, _| {
        window
            .find(drawer::part::SURFACE)
            .label()
            .map(str::to_owned)
    });
    assert_eq!(surface_label.as_deref(), Some("Task details"));

    // Footer Delete action is a subtle trailing button with ellipsis tooltip
    // and clear physical separation from "Duplicate".
    let (duplicate, delete, footer, delete_label) = on(cx, &launched, |window, _| {
        let dup = window.find(panel::id::DUPLICATE).bounds();
        let del = window.find(panel::id::DELETE);
        let footer = window.find(drawer::part::FOOTER).bounds();
        (dup, del.bounds(), footer, del.label().map(str::to_owned))
    });
    assert_eq!(delete_label.as_deref(), Some("Delete task\u{2026}"));
    assert!(
        delete.left() > duplicate.right() + px(24.),
        "Delete ({:?}) is clearly separated from Duplicate ({:?})",
        delete,
        duplicate
    );
    assert!(
        footer.right() - delete.right() <= px(24.),
        "Delete ({:?}) sits on the footer's trailing edge ({:?})",
        delete,
        footer
    );

    // Duplicating emits a curly-quoted toast, and Delete… opens confirmation.
    click(cx, &launched, panel::id::DUPLICATE);
    assert!(
        toasts(cx, &launched)
            .iter()
            .any(|title| title.starts_with("Created \u{201c}") && title.ends_with('\u{201d}')),
        "duplicate toast uses curly quotes: {:?}",
        toasts(cx, &launched)
    );
    click(cx, &launched, panel::id::DELETE);
    assert!(drawn(cx, &launched, app::id::CONFIRM_DELETE));
}

// -- Saving, focus and keyboard interaction --------------------------------------

#[gpui::test]
fn quit_flush_awaits_in_flight_save_and_writes_latest_workspace(cx: &mut TestAppContext) {
    start(cx);
    let home = home();
    let launched = launch(cx, &home.path);
    let store = read(cx, &launched, |planner, _| {
        planner.store().expect("the workspace is open").clone()
    });
    let task = shown(cx, &launched)[0];

    // Queue two back-to-back edits without waiting for the first background
    // save to finish, then quit immediately: on_app_quit must await the
    // in-flight write and flush the newest revision rather than letting an
    // older snapshot overwrite it.
    on(cx, &launched, |_, cx| {
        store.update(cx, |store, cx| {
            store
                .edit(cx, |document, today| {
                    let mut draft = document.task(task).unwrap().to_draft();
                    draft.title = "First stale title".to_owned();
                    document.update_task(task, draft, today)
                })
                .unwrap();
            store
                .edit(cx, |document, today| {
                    let mut draft = document.task(task).unwrap().to_draft();
                    draft.title = "Final quit title".to_owned();
                    document.update_task(task, draft, today)
                })
                .unwrap();
        });
    });

    cx.update(|cx| cx.quit());
    cx.run_until_parked();

    let on_disk = saved(&home.path);
    assert_eq!(
        on_disk.document().task(task).unwrap().title(),
        "Final quit title"
    );
}

#[gpui::test]
fn navigate_closes_task_panel_off_tasks_and_reanchors_keyboard_focus(cx: &mut TestAppContext) {
    start(cx);
    let home = home();
    let launched = launch(cx, &home.path);

    // Opening a task then navigating to Overview closes the task panel.
    let task = shown(cx, &launched)[0];
    open_task(cx, &launched, task);
    assert_eq!(
        read(cx, &launched, |planner, cx| {
            planner.tasks().expect("open").read(cx).open_task_id()
        }),
        Some(task)
    );
    go(cx, &launched, Route::Overview);
    assert_eq!(
        read(cx, &launched, |planner, cx| {
            planner.tasks().expect("open").read(cx).open_task_id()
        }),
        None,
        "leaving task routes must close the task panel"
    );

    // Clicking an Overview count card unmounts the card; focus must re-anchor
    // so shell shortcuts still fire immediately.
    click(cx, &launched, overview::count_id(Scope::All));
    assert_eq!(
        read(cx, &launched, |planner, _| planner.route()),
        Some(Route::Tasks(Scope::All))
    );
    let open_settings = shortcut(cx, &launched, Command::OpenSettings);
    press(cx, &launched, &open_settings);
    assert_eq!(
        read(cx, &launched, |planner, _| planner.route()),
        Some(Route::Settings),
        "Ctrl+, must still work after Overview card activation unmounted the card"
    );

    // Activating a project search result unmounts search results; shortcuts stay live.
    let search = shortcut(cx, &launched, Command::Search);
    press(cx, &launched, &search);
    type_text(cx, &launched, "garden");
    let project = document(cx, &launched, |document| {
        document
            .projects()
            .find(|project| project.name() == "Station garden")
            .unwrap()
            .id()
    });
    click(cx, &launched, (app::id::RESULT_PROJECT, project.get()));
    assert_eq!(
        read(cx, &launched, |planner, _| planner.route()),
        Some(Route::Tasks(Scope::Project(project)))
    );
    press(cx, &launched, &open_settings);
    assert_eq!(
        read(cx, &launched, |planner, _| planner.route()),
        Some(Route::Settings),
        "Ctrl+, must still work after search result activation"
    );

    // Main navigation announces "Main navigation" rather than repeating "Planner".
    let nav_label = on(cx, &launched, |window, _| {
        window.find(app::id::NAV).label().map(str::to_owned)
    });
    assert_eq!(nav_label.as_deref(), Some("Main navigation"));
}

#[gpui::test]
fn escape_returns_focus_after_pointer_focused_search_and_blur_clears_return(
    cx: &mut TestAppContext,
) {
    start(cx);
    let home = home();
    let launched = launch(cx, &home.path);

    // Focus a known control, then pointer-click into search (no Ctrl+K).
    let target = app::id::nav_row(Route::Tasks(Scope::All));
    click(cx, &launched, target.clone());
    assert_eq!(focus_id(cx, &launched).as_deref(), Some("nav/all-tasks"));

    click(cx, &launched, app::id::SEARCH);
    type_text(cx, &launched, "budget");
    assert!(drawn(cx, &launched, app::id::SEARCH_RESULTS));

    // Escape closes search and returns focus to the prior nav row.
    press(cx, &launched, "escape");
    assert!(!drawn(cx, &launched, app::id::SEARCH_RESULTS));
    assert_eq!(focus_id(cx, &launched).as_deref(), Some("nav/all-tasks"));

    // Pointer-clicking search then blurring onto another control clears the
    // return target instead of restoring a stale focus handle later.
    click(cx, &launched, app::id::SEARCH);
    click(cx, &launched, app::id::nav_row(Route::Overview));
    assert_eq!(focus_id(cx, &launched).as_deref(), Some("nav/overview"));
    press(cx, &launched, "escape");
    assert_eq!(focus_id(cx, &launched).as_deref(), Some("nav/overview"));
}

#[gpui::test]
fn narrow_overlay_task_panel_traps_tab_and_shift_tab(cx: &mut TestAppContext) {
    start(cx);
    let home = home();
    let launched = launch_at(cx, &home.path, layout::window_minimum());
    let task = shown(cx, &launched)[0];
    open_task(cx, &launched, task);
    assert!(drawn(cx, &launched, app::id::PANEL_OVERLAY));

    let in_panel = |cx: &mut TestAppContext, launched: &Launched| {
        on(cx, launched, |window, cx| {
            launched
                .planner
                .read(cx)
                .tasks()
                .expect("open")
                .read(cx)
                .is_panel_focused(window, cx)
        })
    };
    assert!(in_panel(cx, &launched), "panel takes focus on open");

    for step in 0..20 {
        press(cx, &launched, "tab");
        assert!(
            in_panel(cx, &launched),
            "Tab step {step} escaped the overlay task panel (focused: {:?})",
            focus_id(cx, &launched)
        );
    }
    for step in 0..20 {
        press(cx, &launched, "shift-tab");
        assert!(
            in_panel(cx, &launched),
            "Shift+Tab step {step} escaped the overlay task panel (focused: {:?})",
            focus_id(cx, &launched)
        );
    }
}

#[gpui::test]
fn new_task_shortcut_is_blocked_on_archived_project_with_toast(cx: &mut TestAppContext) {
    start(cx);
    let home = home();
    let launched = launch(cx, &home.path);
    let project = document(cx, &launched, |document| {
        document.projects().next().unwrap().id()
    });
    go(cx, &launched, Route::Tasks(Scope::Project(project)));
    click(cx, &launched, tasks::id::ARCHIVE);

    let before = document(cx, &launched, |document| document.tasks().len());
    let new_task = shortcut(cx, &launched, Command::NewTask);
    press(cx, &launched, &new_task);

    assert_eq!(
        document(cx, &launched, |document| document.tasks().len()),
        before,
        "Ctrl/Cmd+N must not create tasks inside an archived project"
    );
    assert!(
        toasts(cx, &launched).contains(&"Restore the project to add tasks".to_owned()),
        "expected archived toast, got: {:?}",
        toasts(cx, &launched)
    );
}

#[gpui::test]
fn focused_shortcut_field_is_not_overwritten_by_unrelated_settings_changes(
    cx: &mut TestAppContext,
) {
    start(cx);
    let home = home();
    let launched = launch(cx, &home.path);
    go(cx, &launched, Route::Settings);
    let screen = read(cx, &launched, |planner, _| {
        planner.settings().expect("open").clone()
    });
    let store = read(cx, &launched, |planner, _| {
        planner.store().expect("open").clone()
    });

    // Focus the NewProject shortcut field and type an unapplied draft.
    on(cx, &launched, {
        let screen = screen.clone();
        move |window, cx| {
            let field = screen
                .read(cx)
                .shortcut_field(Command::NewProject)
                .expect("field exists")
                .clone();
            field.update(cx, |field, cx| field.focus(window, cx));
        }
    });
    settle(cx, &launched);
    retype(cx, &launched, "Ctrl+Alt+P");

    // Trigger an unrelated SettingsChanged event (theme change).
    on(cx, &launched, move |_, cx| {
        store.update(cx, |store, cx| {
            store.edit_settings(cx, |settings| settings.set_theme(Theme::Dark));
        });
    });
    settle(cx, &launched);

    // The focused field keeps its in-progress draft.
    let value = on(cx, &launched, move |_, cx| {
        screen
            .read(cx)
            .shortcut_field(Command::NewProject)
            .expect("field exists")
            .read(cx)
            .value()
            .to_string()
    });
    assert_eq!(
        value, "Ctrl+Alt+P",
        "unrelated SettingsChanged must not overwrite a focused shortcut field"
    );
}

#[gpui::test]
fn row_menu_clears_when_row_is_filtered_out_or_open_task_changes(cx: &mut TestAppContext) {
    start(cx);
    let home = home();
    let launched = launch(cx, &home.path);
    go(cx, &launched, Route::Tasks(Scope::All));
    let first = shown(cx, &launched)[0];
    let menu_task = |cx: &mut TestAppContext, launched: &Launched| {
        read(cx, launched, |planner, cx| {
            planner.tasks().expect("open").read(cx).menu_task()
        })
    };

    // Filtering out the row clears the open row menu.
    click(cx, &launched, tasks::row_part(tasks::id::MORE, first));
    assert_eq!(menu_task(cx, &launched), Some(first));
    let tasks_entity = read(cx, &launched, |planner, _| {
        planner.tasks().expect("open").clone()
    });
    on(cx, &launched, {
        let tasks_entity = tasks_entity.clone();
        move |window, cx| {
            tasks_entity.update(cx, |tasks, cx| tasks.filter_by_text("zzzz", window, cx));
        }
    });
    settle(cx, &launched);
    assert_eq!(menu_task(cx, &launched), None);
    on(cx, &launched, {
        let tasks_entity = tasks_entity.clone();
        move |window, cx| {
            tasks_entity.update(cx, |tasks, cx| tasks.clear_filters(window, cx));
        }
    });
    settle(cx, &launched);

    // Opening a task clears any open row menu.
    let first = shown(cx, &launched)[0];
    click(cx, &launched, tasks::row_part(tasks::id::MORE, first));
    assert_eq!(menu_task(cx, &launched), Some(first));
    on(cx, &launched, move |window, cx| {
        tasks_entity.update(cx, |tasks, cx| tasks.open_task(first, window, cx));
    });
    settle(cx, &launched);
    assert_eq!(menu_task(cx, &launched), None);
}

#[gpui::test]
fn context_menus_work_on_overview_cards_search_results_and_keyboard_task_rows(
    cx: &mut TestAppContext,
) {
    start(cx);
    let home = home();
    let launched = launch(cx, &home.path);

    // 1. Shift+F10 on a focused task row opens its actions menu.
    go(cx, &launched, Route::Tasks(Scope::All));
    let first = shown(cx, &launched)[0];
    on(cx, &launched, |window, cx| {
        window
            .within(tasks::row_part(tasks::id::ROW, first))
            .click(tasks::id::column::TITLE, cx);
    });
    settle(cx, &launched);
    press(cx, &launched, "escape");
    press(cx, &launched, "shift-f10");
    assert_eq!(
        read(cx, &launched, |planner, cx| {
            planner.tasks().expect("open").read(cx).menu_task()
        }),
        Some(first)
    );
    assert!(drawn(cx, &launched, tasks::id::menu::OPEN));
    press(cx, &launched, "escape");
    assert_eq!(
        read(cx, &launched, |planner, cx| {
            planner.tasks().expect("open").read(cx).menu_task()
        }),
        None
    );

    // 2. Right-clicking an Overview project card opens its ContextMenu.
    go(cx, &launched, Route::Overview);
    let project = document(cx, &launched, |document| {
        document.projects().next().unwrap().id()
    });
    let card_id = ElementId::NamedInteger(overview::id::CARD.into(), project.get());
    on(cx, &launched, |window, cx| window.right_click(card_id, cx));
    settle(cx, &launched);
    assert!(drawn(cx, &launched, overview::id::menu::ARCHIVE));
    click(cx, &launched, overview::id::menu::ARCHIVE);
    assert!(document(cx, &launched, |document| {
        document.project(project).unwrap().is_archived()
    }));

    // 3. Right-clicking a search-result task row opens its ContextMenu.
    let search = shortcut(cx, &launched, Command::Search);
    press(cx, &launched, &search);
    type_text(cx, &launched, "budget");
    let result_task = document(cx, &launched, |document| {
        document
            .search("budget")
            .into_iter()
            .find_map(|hit| match hit {
                planner_core::SearchHit::Task(task) => Some(task.id()),
                planner_core::SearchHit::Project(_) => None,
            })
            .unwrap()
    });
    let was_done = document(cx, &launched, |document| {
        document.task(result_task).unwrap().status() == Status::Done
    });
    on(cx, &launched, |window, cx| {
        window.right_click((app::id::RESULT_TASK, result_task.get()), cx);
    });
    settle(cx, &launched);
    assert!(drawn(cx, &launched, app::id::result_menu::COMPLETE));
    click(cx, &launched, app::id::result_menu::COMPLETE);
    let now_done = document(cx, &launched, |document| {
        document.task(result_task).unwrap().status() == Status::Done
    });
    assert_ne!(was_done, now_done);
}

#[gpui::test]
fn settings_expanders_toggle_and_reopen_restores_prior_status_and_unrelated_project_delete_keeps_panel(
    cx: &mut TestAppContext,
) {
    start(cx);
    let home = home();
    let launched = launch(cx, &home.path);

    // Reopening a task should restore its previous status.
    go(cx, &launched, Route::Tasks(Scope::All));
    let in_progress = document(cx, &launched, |document| {
        document
            .tasks()
            .find(|task| task.status() == Status::InProgress)
            .unwrap()
            .id()
    });
    open_task(cx, &launched, in_progress);
    click(cx, &launched, panel::id::COMPLETE);
    assert_eq!(
        document(cx, &launched, |document| document
            .task(in_progress)
            .unwrap()
            .status()),
        Status::Done
    );
    click(cx, &launched, panel::id::COMPLETE);
    assert_eq!(
        document(cx, &launched, |document| document
            .task(in_progress)
            .unwrap()
            .status()),
        Status::InProgress
    );

    // Keep the panel open when deleting an unrelated project.
    let task_project = document(cx, &launched, |document| {
        document.task(in_progress).unwrap().project()
    });
    let other_project = document(cx, &launched, |document| {
        document
            .projects()
            .find(|project| project.id() != task_project)
            .unwrap()
            .id()
    });
    let planner = launched.planner.clone();
    on(cx, &launched, move |window, cx| {
        planner.update(cx, |planner, cx| {
            planner.tasks().expect("open").update(cx, |_, cx| {
                cx.emit(fluent_planner::route::Request::DeleteProject(other_project));
            });
            let _ = window;
        });
    });
    settle(cx, &launched);
    click(cx, &launched, app::id::CONFIRM_DELETE);
    assert_eq!(
        read(cx, &launched, |planner, cx| {
            planner.tasks().expect("open").read(cx).open_task_id()
        }),
        Some(in_progress),
        "deleting an unrelated project must keep the open task panel open"
    );

    // SettingsExpander sections collapse and expand via app-owned state.
    go(cx, &launched, Route::Settings);
    assert!(drawn(cx, &launched, "theme-field"));
    on(cx, &launched, |window, cx| {
        window
            .within(settings::id::SECTION_APPEARANCE)
            .click(gpui_fluent_ui::component::settingscard::part::HEADER, cx);
    });
    settle(cx, &launched);
    assert!(!drawn(cx, &launched, "theme-field"));
    on(cx, &launched, |window, cx| {
        window
            .within(settings::id::SECTION_APPEARANCE)
            .click(gpui_fluent_ui::component::settingscard::part::HEADER, cx);
    });
    settle(cx, &launched);
    assert!(drawn(cx, &launched, "theme-field"));
}
