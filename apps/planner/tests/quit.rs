//! The test scheduler can run foreground tasks while waiting for quit
//! handlers. Only the native scheduler blocks the main thread here.

use fluent_planner::store::Store;
use gpui_fluent_ui::AppContext as _;
use planner_core::{LoadOutcome, Storage, Workspace};

fn main() {
    gpui_fluent_ui::application()
        .with_assets(gpui_fluent_ui::assets::Assets)
        .run(|cx| {
            gpui_fluent_ui::init(cx).unwrap();
            let home = tempfile::tempdir().unwrap();
            let storage = Storage::at(home.path().join("workspace.json"));
            let store = cx.new(|cx| {
                Store::new(
                    Workspace::new(),
                    Some(storage.clone()),
                    planner_core::today(),
                    false,
                    cx,
                )
            });
            store.update(cx, |store, cx| {
                for name in ["First", "Final"] {
                    store.edit_settings(cx, |settings| settings.set_profile_name(name));
                }
            });

            // A window close can take another turn of the event loop,
            // giving autosave time to finish before the quit hook runs.
            cx.shutdown();
            let LoadOutcome::Loaded(saved) = storage.load().unwrap() else {
                panic!("no workspace at shutdown");
            };
            assert_eq!(saved.settings().profile_name(), "Final");
            // Linux starts the event loop after this callback returns.
            cx.spawn(async |cx| cx.update(|cx| cx.quit())).detach();
        });
}
