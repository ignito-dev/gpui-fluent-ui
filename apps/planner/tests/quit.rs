//! GPUI's test scheduler can run foreground tasks during shutdown. Use the
//! native event loop and read the workspace after the process has exited.

use std::process::Command;

use fluent_planner::store::Store;
use gpui_fluent_ui::{AppContext as _, WindowOptions};
use planner_core::{LoadOutcome, Storage, Workspace};

fn main() {
    let mut args = std::env::args_os().skip(1);
    if args.next().is_some_and(|arg| arg == "--close-after-edits") {
        close_after_two_edits(Storage::at(args.next().unwrap()));
        return;
    }

    let home = tempfile::tempdir().unwrap();
    let path = home.path().join("workspace.json");
    let status = Command::new(std::env::current_exe().unwrap())
        .arg("--close-after-edits")
        .arg(&path)
        .status()
        .unwrap();
    assert!(status.success());
    let LoadOutcome::Loaded(workspace) = Storage::at(path).load().unwrap() else {
        panic!("no workspace on exit");
    };
    assert_eq!(workspace.settings().profile_name(), "Final");
}

fn close_after_two_edits(storage: Storage) {
    gpui_fluent_ui::application()
        .with_assets(gpui_fluent_ui::assets::Assets)
        .run(move |cx| {
            gpui_fluent_ui::init(cx).unwrap();
            let store = cx.new(|cx| {
                Store::new(
                    Workspace::new(),
                    Some(storage),
                    planner_core::today(),
                    false,
                    cx,
                )
            });
            let keep = store.clone();
            cx.on_window_closed(move |cx, _| {
                let _keep_alive = &keep;
                cx.quit();
            })
            .detach();
            let options = WindowOptions {
                show: false,
                ..Default::default()
            };
            let opening = cx.open_window(options, |_, cx| cx.new(|_| gpui_fluent_ui::Empty));
            cx.spawn(async move |cx| {
                let window = opening.await.unwrap();
                window
                    .update(cx, |_, window, cx| {
                        store.update(cx, |store, cx| {
                            for name in ["First", "Final"] {
                                store.edit_settings(cx, |settings| settings.set_profile_name(name));
                            }
                        });
                        window.remove_window();
                    })
                    .unwrap();
            })
            .detach();
        });
}
