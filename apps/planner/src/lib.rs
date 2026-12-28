//! Planner: a task and project planner built with `gpui-fluent-ui`.
//!
//! Use a single local file for the demo and personal documents on desktop.
//! Browser sessions keep both documents in memory. Route edits through the
//! store so autosave captures each change when a file is available.
//!
//! Compose screens from Fluent components and take visual values from the
//! active theme. See `docs/planner-design.md` for layout and accessibility.
//!
//! - `app` hosts navigation, search, dialogs and commands.
//! - `tasks` and `panel` present the task list and editor.
//! - `projects`, `overview` and `settings` provide the other views.
//! - `store` saves changes. `theme`, `metrics` and `shortcuts` apply preferences.
//! - `surface`, `motion` and `layout` centralise visual and sizing rules.

// GPUI's macros (`#[derive(IntoElement)]`, `actions!`) write paths into a
// crate named `gpui`, unless the manifest of the crate they expand in names
// `gpui-kit`. Planner depends on `gpui-fluent-ui` alone, which re-exports all of
// GPUI, so the name is pointed there. See "An application's own elements and
// actions" in the crate documentation of `gpui-fluent-ui`.
extern crate gpui_fluent_ui as gpui;

pub mod app;
pub mod form;
pub mod labels;
pub mod layout;
pub mod metrics;
pub mod motion;
pub mod overview;
pub mod panel;
mod photo;
pub mod projects;
pub mod route;
pub mod settings;
pub mod shortcuts;
pub mod store;
pub mod surface;
pub mod tasks;
pub mod theme;

use std::process::ExitCode;

use gpui_fluent_ui::component::TitleBar;
use gpui_fluent_ui::{
    AppContext as _, Application, Bounds, TitlebarOptions, WindowBounds, WindowOptions,
};
use planner_core::{Storage, StorageError};

use crate::app::Planner;

/// Opens Planner's window on the workspace file `planner-core` resolves:
/// `PLANNER_DATA_FILE` when it is set, the per-user data folder otherwise.
///
/// A debug build started with `PLANNER_GRID` set draws the layout grid over
/// the window.
pub fn run() -> ExitCode {
    run_with(
        gpui_fluent_ui::application(),
        Storage::resolve(None).map(Some),
    );
    ExitCode::SUCCESS
}

/// Start Planner with a workspace file or an in-memory demo (`Ok(None)`).
pub fn run_with(application: Application, storage: Result<Option<Storage>, StorageError>) {
    application
        .with_assets(gpui_fluent_ui::assets::Assets)
        .run(move |cx| {
            gpui_fluent_ui::init(cx).expect("the bundled font must load");
            // The layout rule drawn over the window, to look at the layout
            // against: a debug build started with `PLANNER_GRID` set.
            if cfg!(debug_assertions) && std::env::var_os("PLANNER_GRID").is_some() {
                gpui_fluent_ui::component::layout::show_grid_overlay(true, cx);
            }
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                    None,
                    layout::window_default(),
                    cx,
                ))),
                window_min_size: Some(layout::window_minimum()),
                // The bar shows the name as one of its children, so the
                // window is named here: for the taskbar, the window switcher
                // and a screen reader.
                titlebar: Some(TitlebarOptions {
                    title: Some("Planner".into()),
                    ..TitleBar::title_bar_options()
                }),
                ..TitleBar::window_options()
            };
            // A storage error is shown in the window, not on the terminal:
            // the shell is handed the error and draws it.
            let temporary = matches!(storage, Ok(None));
            let today = planner_core::today();
            let opening = gpui_fluent_ui::open_window(options, cx, move |window, cx| {
                let view = cx.new(|cx| Planner::with_storage(storage, today, window, cx));
                // On Linux the window drops before the app runs the store's
                // quit hook. Keep the store alive for its final write.
                let planner = view.clone();
                cx.on_window_closed(move |cx, _| {
                    let _keep_alive = &planner;
                    if cx.windows().is_empty() {
                        cx.quit();
                    }
                })
                .detach();
                view
            });
            cx.spawn(async move |_| {
                if let Err(error) = opening.await {
                    if temporary {
                        panic!("planner: could not open the demo: {error:#}");
                    }
                    eprintln!("planner: could not open the window: {error:#}");
                    std::process::exit(1);
                }
            })
            .detach();
        });
}
