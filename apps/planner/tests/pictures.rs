//! Planner in pictures: every screen, drawn off screen in each theme.
//!
//! Each test opens the real [`Planner`] view on the sample workspace, in a
//! temporary workspace file, with "today" fixed so the same tasks are due,
//! overdue and done on every run. It reaches a screen the way a person does
//! (the navigation, the search field, a button), switches theme through
//! Settings' own store, and checks that the screen drew what it is for.
//!
//! This target is its own `main` (`harness = false`): the headless app has
//! to start on the main thread on macOS, so it runs under
//! `fluent_snapshot::runner`.
//!
//! ```text
//! cargo test -p fluent-planner --test pictures
//! ```
//!
//! # The committed images
//!
//! `docs/captures/planner/<theme>-<screen>.png` are written by these same
//! tests, and only when they are told where to put them. A normal
//! `cargo test` writes nothing:
//!
//! ```text
//! PLANNER_PICTURES=docs/captures/planner \
//!     cargo test -p fluent-planner --test pictures
//! ```

use std::cell::OnceCell;
use std::path::PathBuf;
use std::rc::Rc;

use anyhow::{Context as _, Result, ensure};
use fluent_planner::app::{self, Planner};
use fluent_planner::route::{Route, Scope};
use fluent_planner::{overview, panel, projects, settings, shortcuts, tasks};
use fluent_snapshot::{Harness, Session, Spec};
use gpui_fluent_ui::component::datepicker;
use gpui_fluent_ui::test::{TestEventExt as _, TestQueryExt as _, TestWindowExt as _};
use gpui_fluent_ui::theme::ActiveFluentTheme as _;
use gpui_fluent_ui::{
    AnyView, App, AppContext as _, ElementId, Entity, MouseButton, Point, Window,
};
use planner_core::{Command, Date, Storage, Theme};

/// The window the pictures are taken at: Planner's default size.
fn viewport() -> (f32, f32) {
    let size = fluent_planner::layout::window_default();
    (f32::from(size.width), f32::from(size.height))
}

/// The day every picture is taken on: a Wednesday, so "this week" has days
/// on both sides of it.
fn today() -> Date {
    Date::constant(2026, 5, 20)
}

const THEMES: [(Theme, &str); 3] = [
    (Theme::Light, "light"),
    (Theme::Dark, "dark"),
    (Theme::HighContrast, "high-contrast"),
];

/// Where the pictures go, if they were asked for.
fn pictures_dir() -> Option<PathBuf> {
    let dir = PathBuf::from(std::env::var_os("PLANNER_PICTURES")?);
    Some(if dir.is_absolute() {
        dir
    } else {
        // Cargo runs a test in its package's directory; the name is given
        // from the workspace's.
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(dir)
    })
}

/// A session over the app, and the app.
struct Stage<'a, 'b> {
    session: &'a mut Session<'b>,
    planner: Entity<Planner>,
}

impl Stage<'_, '_> {
    /// Clicks the control `id`, then parks the pointer so nothing is left
    /// hovered.
    fn click(&mut self, id: impl Into<ElementId> + 'static) -> Result<()> {
        self.session.drive(move |window, cx, _| {
            window.click(id, cx);
            window.pointer_move(Point::default(), None, cx);
        })
    }

    fn update(
        &mut self,
        update: impl FnOnce(&mut Planner, &mut Window, &mut gpui_fluent_ui::Context<Planner>) + 'static,
    ) -> Result<()> {
        let planner = self.planner.clone();
        self.session.drive(move |window, cx, _| {
            planner.update(cx, |planner, cx| update(planner, window, cx))
        })
    }

    /// Clicks the part `part` of the component `id`, then parks the pointer.
    fn click_in(&mut self, id: &'static str, part: &'static str) -> Result<()> {
        self.session.drive(move |window, cx, _| {
            window.within(id).click(part, cx);
            window.pointer_move(Point::default(), None, cx);
        })
    }

    /// Presses the row of `task` in the list, on its title, which opens the
    /// task in the panel; then parks the pointer.
    fn open_task(&mut self, task: planner_core::TaskId) -> Result<()> {
        self.session.drive(move |window, cx, _| {
            window
                .within(tasks::row_part(tasks::id::ROW, task))
                .click(tasks::id::column::TITLE, cx);
            window.pointer_move(Point::default(), None, cx);
        })
    }

    /// Whether the last frame drew an element under `id`.
    fn shows(&mut self, id: impl Into<ElementId> + 'static) -> Result<bool> {
        self.session.read(|window, _| window.try_find(id).is_some())
    }

    fn expect(&mut self, id: &'static str) -> Result<()> {
        if self.shows(id)? {
            return Ok(());
        }
        // Say what the frame did draw: the ids of everything it observed.
        let drawn = self.session.read(|window, _| {
            let mut ids: Vec<String> = window
                .elements()
                .iter()
                .filter_map(|element| element.path().last().map(|id| format!("{id:?}")))
                .collect();
            ids.sort();
            ids.dedup();
            ids.join(", ")
        })?;
        anyhow::bail!("the frame did not draw `{id}`. It drew: {drawn}")
    }

    /// Switches theme the way Settings does: through the store, live.
    fn theme(&mut self, theme: Theme) -> Result<()> {
        self.update(move |planner, _, cx| {
            let store = planner.store().expect("the workspace is open").clone();
            store.update(cx, |store, cx| {
                store.edit_settings(cx, |settings| settings.set_theme(theme));
            });
        })?;
        let applied = self.session.read(|_, cx| cx.fluent().appearance)?;
        ensure!(
            applied == fluent_planner::theme::appearance(theme),
            "the window did not change to {theme:?}"
        );
        Ok(())
    }

    /// Draws the screen in each theme, checks `drew` each time, and writes
    /// the picture when pictures were asked for.
    fn each_theme(&mut self, screen: &str, drew: &[&'static str]) -> Result<()> {
        for (theme, slug) in THEMES {
            self.theme(theme)?;
            for id in drew {
                self.expect(id)
                    .with_context(|| format!("{screen} in {slug}"))?;
            }
            let capture = self.session.capture()?;
            if let Some(dir) = pictures_dir() {
                let path = dir.join(format!("{slug}-{screen}.png"));
                capture.save(&path)?;
                println!("pictures: wrote {}", path.display());
            }
        }
        self.theme(Theme::Light)
    }
}

/// Opens Planner on a workspace file that is not there yet, so it starts on
/// the sample workspace, and hands the open app to `run`.
fn with_planner(run: impl FnOnce(&mut Stage<'_, '_>) -> Result<()>) {
    with_planner_on(viewport(), |_| Ok(()), run);
}

/// [`with_planner`], with a chance to put something at the workspace file's
/// path first.
fn with_planner_on(
    viewport: (f32, f32),
    prepare: impl FnOnce(&std::path::Path) -> Result<()>,
    run: impl FnOnce(&mut Stage<'_, '_>) -> Result<()>,
) {
    let directory = tempfile::tempdir().expect("a temporary directory");
    with_planner_in(directory.path(), viewport, prepare, run);
}

/// [`with_planner_on`], with the workspace file in `directory`.
fn with_planner_in(
    directory: &std::path::Path,
    viewport: (f32, f32),
    prepare: impl FnOnce(&std::path::Path) -> Result<()>,
    run: impl FnOnce(&mut Stage<'_, '_>) -> Result<()>,
) {
    let path = directory.join("workspace.json");
    prepare(&path).expect("the workspace file is prepared");
    let mut harness = Harness::for_app().expect("the harness starts");
    let spec = Spec::new()
        .viewport(viewport.0, viewport.1)
        .fill_window(true);
    let view: OnceCell<AnyView> = OnceCell::new();
    let built: Rc<OnceCell<Entity<Planner>>> = Rc::default();
    let result = harness.session(
        spec,
        {
            let built = built.clone();
            move |window: &mut Window, cx: &mut App| {
                view.get_or_init(|| {
                    // The layout rule's columns and rows over the picture,
                    // for the layout guide.
                    if std::env::var_os("PLANNER_GRID").is_some() {
                        gpui_fluent_ui::component::layout::show_grid_overlay(true, cx);
                    }
                    let planner = cx
                        .new(|cx| Planner::new(Ok(Storage::at(path.clone())), today(), window, cx));
                    built.set(planner.clone()).ok();
                    planner.into()
                })
                .clone()
            }
        },
        |session| {
            let planner = built.get().context("the window was not built")?.clone();
            // The file is read off the main thread; let it arrive.
            session.drive(|_, _, _| {})?;
            run(&mut Stage { session, planner })
        },
    );
    result.expect("the screen draws");
}

fn the_task_list() {
    with_planner(|stage| {
        stage.click(app_nav(Route::Tasks(Scope::All)))?;
        stage.each_theme(
            "task-list",
            &[tasks::id::GRID, tasks::id::TOOLBAR, app::id::NAVIGATION],
        )
    });
}

fn the_task_detail() {
    with_planner(|stage| {
        stage.click(app_nav(Route::Tasks(Scope::Mine)))?;
        let first = stage.first_task()?;
        stage.open_task(first)?;
        stage.each_theme("task-detail", &[panel::id::PANEL, panel::id::CHECKLIST])
    });
}

/// A task's menu, opened and walked with the keyboard as far as the statuses.
fn the_task_menu() {
    with_planner(|stage| {
        stage.click(app_nav(Route::Tasks(Scope::All)))?;
        let first = stage.first_task()?;
        stage.click(tasks::row_part(tasks::id::MORE, first))?;
        for key in ["down", "down", "right"] {
            stage.session.key(key)?;
        }
        stage.each_theme(
            "task-menu",
            &[tasks::id::menu::DELETE, "menu-status/In progress"],
        )
    });
}

fn the_account_menu() {
    with_planner(|stage| {
        stage.click(app::id::ACCOUNT)?;
        stage.each_theme("account-menu", &[app::id::ACCOUNT_SETTINGS])
    });
}

/// The window at its smallest (640x600, Windows half-screen Snap): the
/// navigation folds into a drawer, the list gets the full width, and opening
/// a task overlays the panel over the list rather than crushing it.
fn the_smallest_window() {
    let smallest = fluent_planner::layout::window_minimum();
    with_planner_on(
        (f32::from(smallest.width), f32::from(smallest.height)),
        |_| Ok(()),
        |stage| {
            stage.click(app::id::NAVIGATION_TOGGLE)?;
            stage.click(app_nav(Route::Tasks(Scope::All)))?;
            let first = stage.first_task()?;
            stage.open_task(first)?;
            stage.each_theme("smallest-window", &[panel::id::PANEL, tasks::id::GRID])
        },
    );
}

/// A project with nothing in it, archived: two of the states a project page
/// has to say something in.
fn an_archived_project_with_no_tasks() {
    with_planner(|stage| {
        let project = stage.session.read({
            let planner = stage.planner.clone();
            move |_, cx| {
                let store = planner.read(cx).store().expect("the workspace is open");
                store
                    .read(cx)
                    .document()
                    .projects()
                    .next()
                    .map(|project| project.id())
            }
        })?;
        let project = project.context("the sample workspace has a project")?;
        stage.update(move |planner, window, cx| {
            let store = planner.store().expect("the workspace is open").clone();
            store.update(cx, |store, cx| {
                store
                    .edit(cx, |document, _| {
                        let tasks: Vec<_> = document
                            .tasks()
                            .filter(|task| task.project() == project)
                            .map(|task| task.id())
                            .collect();
                        for task in tasks {
                            document.delete_task(task)?;
                        }
                        document.set_project_archived(project, true)
                    })
                    .expect("the project is emptied and archived");
            });
            planner.navigate(Route::Tasks(Scope::Project(project)), window, cx);
        })?;
        stage.each_theme("archived-project", &[tasks::id::ARCHIVED, tasks::id::EMPTY])
    });
}

/// The focus ring, where the keyboard put it: Tab from the start of the
/// window, through the title bar, onto the second item of the navigation.
fn the_keyboard_focus() {
    with_planner(|stage| {
        for _ in 0..5 {
            stage.session.key("tab")?;
        }
        stage.each_theme("keyboard-focus", &[app::id::NAVIGATION, tasks::id::GRID])
    });
}

/// The task list and the panel at the compact density: Fluent's small
/// controls and one step less of the spacing ladder.
fn the_compact_density() {
    with_planner(|stage| {
        stage.click(app_nav(Route::Tasks(Scope::All)))?;
        let first = stage.first_task()?;
        stage.open_task(first)?;
        stage.update(|planner, _, cx| {
            let store = planner.store().expect("the workspace is open").clone();
            store.update(cx, |store, cx| {
                store.edit_settings(cx, |settings| {
                    settings.set_density(planner_core::Density::Compact)
                });
            });
        })?;
        let result = stage.each_theme("compact", &[panel::id::PANEL, tasks::id::GRID]);
        // The density is the app's, not the window's: put it back for the
        // tests that run after this one in the same process.
        stage.update(|planner, _, cx| {
            let store = planner.store().expect("the workspace is open").clone();
            store.update(cx, |store, cx| {
                store.edit_settings(cx, |settings| {
                    settings.set_density(planner_core::Density::Comfortable)
                });
            });
        })?;
        result
    });
}

fn the_new_project_dialog() {
    with_planner(|stage| {
        stage.click(app::id::NEW_PROJECT)?;
        // Leaving the first step with no name shows the message a person
        // sees: the picture is of the form doing its job.
        stage.click(projects::id::NEXT)?;
        // The tab list does not observe its own id; its tabs are found by
        // their values.
        stage.each_theme("new-project", &[projects::id::NAME, "details", "members"])
    });
}

/// The dialog's second step, with a start date typed and taken and the
/// due date's calendar open: the date picker as a person meets it.
fn the_new_project_schedule() {
    with_planner(|stage| {
        stage.click(app::id::NEW_PROJECT)?;
        // "Next" with no name puts the focus in the name, so it is typed
        // where a person would type it.
        stage.click(projects::id::NEXT)?;
        stage.session.text("Autumn fair")?;
        stage.click(projects::id::NEXT)?;
        // A click in a picker's field opens its calendar; typing closes it.
        stage.click_in(projects::id::START, datepicker::part::TRIGGER)?;
        stage.session.text("10/06/2026")?;
        // The dialog has the start date as it is typed; the field shows it
        // in the picker's format once the focus leaves for the due date.
        stage.click_in(projects::id::DUE, datepicker::part::TRIGGER)?;
        stage.each_theme(
            "new-project-schedule",
            &[projects::id::START, datepicker::part::CALENDAR],
        )
    });
}

fn the_overview() {
    with_planner(|stage| {
        stage.click(app_nav(Route::Overview))?;
        stage.each_theme("overview", &[overview::id::SCREEN, overview::id::WORKLOAD])
    });
}

fn the_settings() {
    with_planner(|stage| {
        stage.click(app_nav(Route::Settings))?;
        // A radio group does not observe its own id; the settings cards around
        // the controls do.
        stage.each_theme(
            "settings",
            &[settings::id::MODE, "theme-field", "brand-field"],
        )
    });
}

fn the_personal_planner() {
    with_planner(|stage| {
        stage.click(app_nav(Route::Settings))?;
        stage.click(settings::id::MODE)?;
        stage.each_theme(
            "personal-inbox",
            &[tasks::id::EMPTY, app::id::PROFILE_TITLE],
        )?;
        stage.click(app::id::ACCOUNT_SETTINGS)?;
        stage.session.drive(|window, cx, _| {
            let at = window.find_by_label("Your name").bounds().center();
            window.pointer_move(at, None, cx);
            window.pointer_down(at, MouseButton::Left, cx);
            window.pointer_up(at, MouseButton::Left, cx);
        })?;
        stage.session.text("Alex")?;
        stage.click(app_nav(Route::Settings))?;
        stage.session.read(|window, _| {
            assert_eq!(
                window.find(app::id::PROFILE_TITLE).value(),
                Some("Alex’s Planner")
            );
        })?;
        stage.each_theme(
            "personal-settings",
            &[settings::id::CHOOSE_PHOTO, app::id::PROFILE_AVATAR],
        )?;
        stage.click(app_nav(Route::Tasks(Scope::All)))?;

        let new_task = shortcuts::keystroke(Command::NewTask.default_chord()).leak();
        for (title, priority, status, due) in [
            ("Reserve a campsite", "High", "In progress", "20/05/2026"),
            (
                "Return library books",
                "Medium",
                "Not started",
                "20/05/2026",
            ),
            (
                "Plan Saturday’s bike route",
                "Low",
                "Not started",
                "22/05/2026",
            ),
            ("Collect hiking boots", "Medium", "Done", "19/05/2026"),
            ("Book train tickets", "High", "Not started", "21/05/2026"),
        ] {
            stage.session.key(new_task)?;
            stage.session.text(title)?;
            stage.click(panel::id::PRIORITY)?;
            stage.click(priority)?;
            stage.click(panel::id::STATUS)?;
            stage.click(status)?;
            stage.click_in(panel::id::DUE, datepicker::part::TRIGGER)?;
            stage.session.text(due)?;
            stage.session.key("escape")?;
        }
        stage.click(app_nav(Route::Tasks(Scope::All)))?;
        stage.each_theme(
            "personal",
            &[tasks::id::GRID, tasks::id::TOOLBAR, app::id::PROFILE_AVATAR],
        )?;
        let first = stage.first_task()?;
        stage.open_task(first)?;
        stage.each_theme("personal-detail", &[panel::id::PANEL, panel::id::CHECKLIST])
    });
}

fn the_project_view() {
    with_planner(|stage| {
        let project = stage.session.read({
            let planner = stage.planner.clone();
            move |_, cx| {
                planner
                    .read(cx)
                    .store()
                    .expect("the workspace is open")
                    .read(cx)
                    .document()
                    .projects()
                    .next()
                    .map(|project| project.id())
            }
        })?;
        let project = project.context("the sample workspace has a project")?;
        stage.click(app_nav(Route::Tasks(Scope::Project(project))))?;
        stage.each_theme("project", &[tasks::id::GRID, tasks::id::ARCHIVE])
    });
}

/// Render the phone layout in each theme and open a real task from the list.
fn phone_screens() {
    with_planner_on(
        (390., 844.),
        |_| Ok(()),
        |stage| {
            stage.each_theme("phone-tasks", &[tasks::id::GRID, tasks::id::FILTER_TOGGLE])?;
            let first = stage.first_task()?;
            stage.open_task(first)?;
            stage.each_theme("phone-details", &[panel::id::PANEL, panel::id::TITLE])
        },
    );
}

fn narrow_overview() {
    let smallest = fluent_planner::layout::window_minimum();
    with_planner_on(
        (f32::from(smallest.width), f32::from(smallest.height)),
        |_| Ok(()),
        |stage| {
            stage.update(|planner, window, cx| planner.navigate(Route::Overview, window, cx))?;
            stage.each_theme(
                "narrow-overview",
                &[overview::id::SCREEN, overview::id::SUMMARY],
            )
        },
    );
}

fn narrow_settings() {
    let smallest = fluent_planner::layout::window_minimum();
    with_planner_on(
        (f32::from(smallest.width), f32::from(smallest.height)),
        |_| Ok(()),
        |stage| {
            stage.update(|planner, window, cx| planner.navigate(Route::Settings, window, cx))?;
            stage.each_theme("narrow-settings", &["theme-field", "brand-field"])
        },
    );
}

fn narrow_search() {
    let smallest = fluent_planner::layout::window_minimum();
    with_planner_on(
        (f32::from(smallest.width), f32::from(smallest.height)),
        |_| Ok(()),
        |stage| {
            let search = shortcuts::keystroke(Command::Search.default_chord()).leak();
            stage.session.key(search)?;
            stage.session.text("budget")?;
            stage.each_theme("narrow-search", &[app::id::SEARCH_RESULTS])
        },
    );
}

fn the_shell_searching() {
    with_planner(|stage| {
        // Search is on the platform's primary modifier: Cmd on macOS, Ctrl
        // elsewhere. The app resolves it, so the test presses what it bound.
        // The harness keeps a keystroke for the life of the test.
        let search = shortcuts::keystroke(Command::Search.default_chord()).leak();
        stage.session.key(search)?;
        stage.session.text("budget")?;
        stage.each_theme("search", &[app::id::SEARCH_RESULTS, app::id::NAVIGATION])
    });
}

fn a_filter_that_matches_nothing() {
    with_planner(|stage| {
        stage.click(app_nav(Route::Tasks(Scope::All)))?;
        stage.update(|planner, window, cx| {
            let tasks = planner.tasks().expect("the workspace is open").clone();
            tasks.update(cx, |tasks, cx| tasks.filter_by_text("zzzz", window, cx));
        })?;
        stage.each_theme("no-match", &[tasks::id::EMPTY, tasks::id::CLEAR])
    });
}

fn a_workspace_file_that_is_not_one() {
    // The screen names the file, so the file is at a path that is the same
    // every run: a picture that differs only by a temporary directory's
    // name is a change to look at for nothing.
    let directory = std::env::temp_dir().join("planner-pictures-load-error");
    std::fs::create_dir_all(&directory).expect("the directory is made");
    with_planner_in(
        &directory,
        viewport(),
        |path| Ok(std::fs::write(path, "{ this is not a workspace")?),
        |stage| stage.each_theme_as_is("load-error", &[app::id::LOAD_FAILED, app::id::RETRY_LOAD]),
    );
    std::fs::remove_dir_all(&directory).ok();
}

/// The id of the navigation item for `route`.
fn app_nav(route: Route) -> ElementId {
    app::id::nav_row(route)
}

impl Stage<'_, '_> {
    /// The first task the list is showing.
    fn first_task(&mut self) -> Result<planner_core::TaskId> {
        let first = self.session.read({
            let planner = self.planner.clone();
            move |_, cx| {
                planner
                    .read(cx)
                    .tasks()
                    .and_then(|tasks| tasks.read(cx).shown().first().copied())
            }
        })?;
        first.context("the list shows a task")
    }

    /// A screen with no workspace open has no settings to switch theme
    /// through, so the theme is changed underneath it.
    fn each_theme_as_is(&mut self, screen: &str, drew: &[&'static str]) -> Result<()> {
        for (theme, slug) in THEMES {
            let appearance = fluent_planner::theme::appearance(theme);
            self.session.drive(move |_, cx, _| {
                gpui_fluent_ui::theme::FluentTheme::change(appearance, cx);
            })?;
            for id in drew {
                self.expect(id)
                    .with_context(|| format!("{screen} in {slug}"))?;
            }
            let capture = self.session.capture()?;
            if let Some(dir) = pictures_dir() {
                let path = dir.join(format!("{slug}-{screen}.png"));
                capture.save(&path)?;
                println!("pictures: wrote {}", path.display());
            }
        }
        Ok(())
    }
}

/// The tests capture, so they run on the main thread: see
/// [`fluent_snapshot::runner`].
fn main() -> std::process::ExitCode {
    fluent_snapshot::runner::main(fluent_snapshot::capture_tests![
        the_task_list,
        the_task_detail,
        the_task_menu,
        the_keyboard_focus,
        the_compact_density,
        the_account_menu,
        the_smallest_window,
        an_archived_project_with_no_tasks,
        the_new_project_dialog,
        the_new_project_schedule,
        the_overview,
        the_settings,
        the_personal_planner,
        the_project_view,
        phone_screens,
        narrow_overview,
        narrow_settings,
        narrow_search,
        the_shell_searching,
        a_filter_that_matches_nothing,
        a_workspace_file_that_is_not_one,
    ])
}
