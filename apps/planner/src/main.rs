//! Choose the platform and storage here. Both builds mount the same views.

#[cfg(not(target_family = "wasm"))]
fn main() -> std::process::ExitCode {
    fluent_planner::run()
}

#[cfg(target_family = "wasm")]
fn main() {
    gpui_fluent_ui::platform::web_init();
    fluent_planner::run_with(gpui_fluent_ui::platform::single_threaded_web(), Ok(None));
}
