//! `onscreen` suite: runs the exact same scenarios as `render` in a real
//! macOS Metal window on the desktop, measuring input-to-present frame time,
//! per-phase CPU time (`request_layout`, `prepaint`, `paint`), time to first
//! frame, peak RSS, and per-frame allocations with the same counting allocator.

use std::cell::RefCell;
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use std::task::{Context as TaskContext, Poll, Waker};
use std::time::Instant;

use anyhow::{Context, Result, bail};
use fluent_gallery::pages;
use gpui_fluent_ui::assets::Assets;
use gpui_fluent_ui::component::TitleBar;
use gpui_fluent_ui::test::{TestEventExt as _, TestWindowExt as _};
use gpui_fluent_ui::theme::FluentAppearance;
use gpui_fluent_ui::{
    AnyView, AnyWindowHandle, App, AppContext as _, AsyncApp, Bounds, Entity, Window, WindowBounds,
    WindowOptions,
};
use serde_json::json;

use crate::alloc::{self, AllocSnapshot};
use crate::render::{FrameSample, ScenarioSummary};
use crate::report::{
    MetricRecord, SuiteReport, TimingStats, fmt_bytes, fmt_us, write_suite_output,
};
use crate::scenarios::{
    self, DataGrid10kView, List10kView, MENU_ARROW_STEPS, MENU_HOVER_STEPS, MenuKind, MenuStepHost,
    StageView, Tree10kView, VIEWPORT, VirtualList10kView, bench_menu_item_id,
};
use crate::util::{
    LockMode, collect_meta, create_app_bundle, parse_macos_time_l_rss, peak_rss_bytes, run_command,
    workspace_root,
};

struct FrameSignalState {
    done: bool,
    waker: Option<Waker>,
    present_done: Option<Instant>,
    alloc_after: AllocSnapshot,
}

#[derive(Clone)]
struct FrameSignal(Rc<RefCell<FrameSignalState>>);

impl FrameSignal {
    fn new() -> Self {
        Self(Rc::new(RefCell::new(FrameSignalState {
            done: false,
            waker: None,
            present_done: None,
            alloc_after: AllocSnapshot::default(),
        })))
    }

    fn complete(&self) {
        let now = Instant::now();
        let alloc_after = alloc::snapshot();
        alloc::set_enabled(false);
        let mut st = self.0.borrow_mut();
        st.done = true;
        st.present_done = Some(now);
        st.alloc_after = alloc_after;
        if let Some(waker) = st.waker.take() {
            waker.wake();
        }
    }
}

impl Future for FrameSignal {
    type Output = (Instant, AllocSnapshot);

    fn poll(self: Pin<&mut Self>, cx: &mut TaskContext<'_>) -> Poll<Self::Output> {
        let mut st = self.0.borrow_mut();
        if st.done {
            Poll::Ready((st.present_done.unwrap_or_else(Instant::now), st.alloc_after))
        } else {
            st.waker = Some(cx.waker().clone());
            Poll::Pending
        }
    }
}

/// Triggers `action` on the real Metal window and awaits completion of the
/// very next frame's `window.draw` + `window.present`, returning both
/// `input_to_present_us` (in `total_us`) and the inner draw phase timings +
/// counting-allocator stats.
async fn trigger_and_await_present(
    window: AnyWindowHandle,
    cx: &mut AsyncApp,
    action: impl FnOnce(&mut Window, &mut App) + 'static,
) -> Result<FrameSample> {
    let signal = FrameSignal::new();
    let signal_for_cb = signal.clone();

    let (t_input, alloc_before) = window.update(cx, |_, window, cx| {
        scenarios::reset_phase_timing();
        alloc::set_enabled(true);
        let alloc_before = alloc::snapshot();
        let t_input = Instant::now();
        action(window, cx);
        // `on_next_frame` runs at the start of the display-link tick right
        // before `window.draw` + `window.present`. Spawning a foreground task
        // from inside it ensures completion runs immediately after
        // `window.present()` returns to the main runloop.
        window.on_next_frame(move |_, cx| {
            let sig = signal_for_cb.clone();
            cx.foreground_executor()
                .spawn(async move {
                    sig.complete();
                })
                .detach();
        });
        (t_input, alloc_before)
    })?;

    let (present_done, alloc_after) = signal.await;
    let phase = scenarios::take_phase_timing();
    let total_us = present_done.duration_since(t_input).as_secs_f64() * 1_000_000.0;
    let delta = alloc_after.delta_since(alloc_before);
    let draw_end = phase.pt_end.or(Some(present_done));
    Ok(FrameSample {
        total_us,
        request_layout_us: phase.request_layout_us(),
        prepaint_us: phase.prepaint_us(draw_end),
        paint_us: phase.paint_us(draw_end),
        allocs: delta.allocs,
        alloc_bytes: delta.bytes,
    })
}

/// Parent entrypoint: wraps the current `fluent-bench` binary in a minimal
/// macOS `.app` bundle under `target/bench/apps/FluentBench.app` and executes
/// the `--onscreen-worker` inside `/usr/bin/time -l` so it gets a real Metal
/// Retina window and exact OS peak RSS.
pub fn run(reps: usize, filter: Option<&str>, use_benchlock: bool, is_worker: bool) -> Result<()> {
    if is_worker {
        return run_worker(reps, filter);
    }

    let root = workspace_root()?;
    let exe = std::env::current_exe().context("resolve current_exe")?;
    let reps_str = reps.max(5).to_string();

    if cfg!(target_os = "macos") {
        let bundle_dir = root.join("target/bench/apps/FluentBench.app");
        let bundled_exe = create_app_bundle(
            &bundle_dir,
            "FluentBench",
            "dev.gpui-fluent.bench",
            "fluent-bench",
            &exe,
        )?;
        let bundled_str = bundled_exe
            .to_str()
            .context("non-utf8 bundle executable path")?;
        let mut args: Vec<&str> = vec![
            "-l",
            bundled_str,
            "onscreen",
            "--onscreen-worker",
            "--reps",
            &reps_str,
        ];
        if let Some(f) = filter {
            args.push("--filter");
            args.push(f);
        }
        eprintln!(
            "[onscreen] Launching real Metal window via {} ...",
            bundle_dir.display()
        );
        let (output, _) = run_command(
            &root,
            "/usr/bin/time",
            &args,
            &[],
            LockMode::Time,
            use_benchlock,
        )?;
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        if !output.status.success() {
            bail!(
                "onscreen worker exited with {}\nstdout:\n{stdout}\nstderr:\n{stderr}",
                output.status
            );
        }
        // Print worker markdown output.
        print!("{stdout}");
        if let Some(rss) = parse_macos_time_l_rss(&stderr) {
            eprintln!("[onscreen] /usr/bin/time -l peak RSS: {}", fmt_bytes(rss));
        }
        Ok(())
    } else {
        run_worker(reps, filter)
    }
}

fn run_worker(reps: usize, filter: Option<&str>) -> Result<()> {
    let root = workspace_root()?;
    let meta = collect_meta(&root);
    let reps = reps.max(5);
    let filter_owned = filter.map(str::to_string);
    let worker_error: Rc<RefCell<Option<anyhow::Error>>> = Rc::new(RefCell::new(None));
    let worker_error_inner = worker_error.clone();

    gpui_fluent_ui::application()
        .with_assets(Assets)
        .run(move |cx| {
            // Measure real on-screen `gpui_fluent_ui::init`.
            let ((init_elapsed, init_res), init_alloc) = alloc::measure(|| {
                let start = Instant::now();
                let res = gpui_fluent_ui::init(cx);
                (start.elapsed(), res)
            });
            if let Err(err) = init_res {
                *worker_error_inner.borrow_mut() = Some(err);
                cx.quit();
                return;
            }
            cx.set_reduce_motion(true);
            scenarios::register_phase_timer(cx);
            cx.activate(true);

            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, VIEWPORT, cx))),
                ..TitleBar::window_options()
            };

            let stage_holder: Rc<RefCell<Option<Entity<StageView>>>> = Rc::new(RefCell::new(None));
            let stage_holder_init = stage_holder.clone();
            let window_open_start = Instant::now();
            let opening = gpui_fluent_ui::open_window(options, cx, move |window, cx| {
                let initial: AnyView = (pages::home().open)(window, cx);
                let stage = cx.new(|_| StageView::new(initial));
                *stage_holder_init.borrow_mut() = Some(stage.clone());
                stage
            });

            let root_clone = root.clone();
            let meta_clone = meta.clone();
            let filter_clone = filter_owned.clone();
            let err_slot = worker_error_inner.clone();

            cx.spawn(async move |cx| {
                let res = run_onscreen_scenarios(
                    opening,
                    stage_holder,
                    window_open_start,
                    init_elapsed.as_secs_f64() * 1_000_000.0,
                    init_alloc.allocs,
                    init_alloc.bytes,
                    reps,
                    filter_clone.as_deref(),
                    &root_clone,
                    meta_clone,
                    cx,
                )
                .await;
                if let Err(err) = res {
                    *err_slot.borrow_mut() = Some(err);
                }
                cx.update(|cx| cx.quit());
            })
            .detach();
        });

    if let Some(err) = worker_error.borrow_mut().take() {
        return Err(err);
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
async fn run_onscreen_scenarios(
    opening: gpui_fluent_ui::Task<Result<(AnyWindowHandle, Entity<StageView>)>>,
    _stage_holder: Rc<RefCell<Option<Entity<StageView>>>>,
    window_open_start: Instant,
    init_us: f64,
    init_allocs: u64,
    init_alloc_bytes: u64,
    reps: usize,
    filter: Option<&str>,
    root: &std::path::Path,
    meta: crate::report::RunMeta,
    cx: &mut AsyncApp,
) -> Result<()> {
    let matches_filter = |name: &str| filter.is_none_or(|f| name.contains(f));
    let (window, stage) = opening.await?;

    // Wait for the very first Metal frame to present (measures time-to-first-frame).
    let first_present = trigger_and_await_present(window, cx, |window, _| {
        window.activate_window();
        window.refresh();
    })
    .await?;
    let window_ttff_us = window_open_start.elapsed().as_secs_f64() * 1_000_000.0;
    let _ = first_present;

    let mut summaries: Vec<ScenarioSummary> = Vec::new();
    let mut metrics: Vec<MetricRecord> = Vec::new();

    metrics.push(MetricRecord::deterministic(
        "onscreen/window_time_to_first_frame_us",
        "us",
        window_ttff_us,
    ));

    // 1. init & icon lookup / decode (same process, real Metal platform)
    if matches_filter("init/") {
        let stats = TimingStats::from_samples(&[init_us]);
        metrics.push(MetricRecord::timing(
            "onscreen/init/gpui_fluent_ui_init_us",
            "us",
            &stats,
        ));
        metrics.push(MetricRecord::deterministic(
            "onscreen/init/gpui_fluent_ui_init_allocs",
            "allocs",
            init_allocs as f64,
        ));
        summaries.push(ScenarioSummary {
            name: "init/gpui_fluent_ui_init".into(),
            group: "init".into(),
            total: stats,
            request_layout: TimingStats::default(),
            prepaint: TimingStats::default(),
            paint: TimingStats::default(),
            allocs_median: init_allocs,
            alloc_bytes_median: init_alloc_bytes,
            extra: None,
        });
    }

    if matches_filter("icon/") {
        let mut subset_samples = Vec::with_capacity(reps);
        let mut subset_allocs = 0u64;
        let mut subset_bytes = 0u64;
        for _ in 0..reps {
            let (us, a, b) = scenarios::bench_icon_subset_lookup(200);
            subset_samples.push(us);
            subset_allocs = a;
            subset_bytes = b;
        }
        let subset_stats = TimingStats::from_samples(&subset_samples);
        metrics.push(MetricRecord::timing(
            "onscreen/icon/subset_lookup_us",
            "us",
            &subset_stats,
        ));
        metrics.push(MetricRecord::deterministic(
            "onscreen/icon/subset_lookup_allocs",
            "allocs",
            subset_allocs as f64,
        ));
        summaries.push(ScenarioSummary {
            name: "icon/subset_lookup".into(),
            group: "icon".into(),
            total: subset_stats,
            request_layout: TimingStats::default(),
            prepaint: TimingStats::default(),
            paint: TimingStats::default(),
            allocs_median: subset_allocs,
            alloc_bytes_median: subset_bytes,
            extra: None,
        });

        let (cold_samples, cold_allocs, cold_bytes) =
            scenarios::bench_all_icons_cold_decode(reps.max(12));
        let cold_stats = TimingStats::from_samples(&cold_samples);
        metrics.push(MetricRecord::timing(
            "onscreen/icon/all_icons_cold_decode_us",
            "us",
            &cold_stats,
        ));
        metrics.push(MetricRecord::deterministic(
            "onscreen/icon/all_icons_cold_decode_allocs",
            "allocs",
            cold_allocs as f64,
        ));
        summaries.push(ScenarioSummary {
            name: "icon/all_icons_cold_decode".into(),
            group: "icon".into(),
            total: cold_stats,
            request_layout: TimingStats::default(),
            prepaint: TimingStats::default(),
            paint: TimingStats::default(),
            allocs_median: cold_allocs,
            alloc_bytes_median: cold_bytes,
            extra: None,
        });

        let (warm_samples, warm_allocs, warm_bytes) =
            scenarios::bench_all_icons_warm_decode(reps.max(12));
        let warm_stats = TimingStats::from_samples(&warm_samples);
        metrics.push(MetricRecord::timing(
            "onscreen/icon/all_icons_warm_decode_us",
            "us",
            &warm_stats,
        ));
        metrics.push(MetricRecord::deterministic(
            "onscreen/icon/all_icons_warm_decode_allocs",
            "allocs",
            warm_allocs as f64,
        ));
        summaries.push(ScenarioSummary {
            name: "icon/all_icons_warm_decode".into(),
            group: "icon".into(),
            total: warm_stats,
            request_layout: TimingStats::default(),
            prepaint: TimingStats::default(),
            paint: TimingStats::default(),
            allocs_median: warm_allocs,
            alloc_bytes_median: warm_bytes,
            extra: None,
        });
    }

    // 2. Every Gallery page in Light theme (first frame + steady-state redraws)
    if filter.is_none() || filter.is_some_and(|f| f.contains("gallery") || pages::page(f).is_some())
    {
        let all_pages = scenarios::all_gallery_pages();
        eprintln!(
            "[onscreen] Benchmarking {} Gallery pages on Metal (first frame + {reps} steady redraws)...",
            all_pages.len()
        );
        let mut first_medians = Vec::new();
        let mut steady_medians = Vec::new();
        let mut steady_allocs = Vec::new();

        for page in all_pages {
            let key_first = format!("gallery/{}/first_frame", page.slug);
            let key_steady = format!("gallery/{}/steady_state", page.slug);
            if !matches_filter(&key_first) && !matches_filter(&key_steady) {
                continue;
            }

            let stage_c = stage.clone();
            let first = trigger_and_await_present(window, cx, move |window, cx| {
                let view = (page.open)(window, cx);
                stage_c.update(cx, |s, cx| s.set_content(view, cx));
                window.refresh();
            })
            .await?;

            // Warm one frame, then measure `reps` steady-state Metal frames.
            let _ = trigger_and_await_present(window, cx, |window, _| {
                window.refresh();
            })
            .await?;
            let mut steady = Vec::with_capacity(reps);
            for _ in 0..reps {
                steady.push(
                    trigger_and_await_present(window, cx, |window, _| {
                        window.refresh();
                    })
                    .await?,
                );
            }

            let s_first = ScenarioSummary::from_frames(&key_first, "gallery_first", &[first], None);
            let s_steady =
                ScenarioSummary::from_frames(&key_steady, "gallery_steady", &steady, None);
            first_medians.push(s_first.total.median);
            steady_medians.push(s_steady.total.median);
            steady_allocs.push(s_steady.allocs_median as f64);
            s_first.push_metrics("onscreen", &mut metrics);
            s_steady.push_metrics("onscreen", &mut metrics);
            summaries.push(s_first);
            summaries.push(s_steady);
        }

        if !first_medians.is_empty() {
            let agg_first = TimingStats::from_samples(&first_medians);
            let agg_steady = TimingStats::from_samples(&steady_medians);
            let agg_allocs = TimingStats::from_samples(&steady_allocs);
            metrics.push(MetricRecord::timing(
                "onscreen/gallery_summary/first_frame_across_pages_us",
                "us",
                &agg_first,
            ));
            metrics.push(MetricRecord::timing(
                "onscreen/gallery_summary/steady_state_across_pages_us",
                "us",
                &agg_steady,
            ));
            metrics.push(MetricRecord::deterministic(
                "onscreen/gallery_summary/steady_state_median_allocs",
                "allocs",
                agg_allocs.median.round(),
            ));
        }
    }

    // 3. Data-heavy views on Metal
    if matches_filter("data/list_10k_scrolled") {
        eprintln!("[onscreen] Benchmarking List 10,000 items (scrolled) on Metal...");
        let view_slot: Rc<RefCell<Option<Entity<List10kView>>>> = Rc::new(RefCell::new(None));
        let vs = view_slot.clone();
        let st = stage.clone();
        let _ = trigger_and_await_present(window, cx, move |window, cx| {
            let v = cx.new(List10kView::new);
            *vs.borrow_mut() = Some(v.clone());
            st.update(cx, |s, cx| s.set_content(v.into(), cx));
            window.refresh();
        })
        .await?;
        let view = view_slot.borrow().clone().context("list view")?;
        let mut frames = Vec::with_capacity(reps);
        for step in 0..reps {
            let v = view.clone();
            frames.push(
                trigger_and_await_present(window, cx, move |window, cx| {
                    v.read(cx).scroll_to_step(step, cx);
                    window.refresh();
                })
                .await?,
            );
        }
        let s = ScenarioSummary::from_frames("data/list_10k_scrolled", "data", &frames, None);
        s.push_metrics("onscreen", &mut metrics);
        summaries.push(s);
    }

    if matches_filter("data/virtual_list_10k_scrolled") {
        eprintln!("[onscreen] Benchmarking VirtualList 10,000 items (scrolled) on Metal...");
        let view_slot: Rc<RefCell<Option<Entity<VirtualList10kView>>>> =
            Rc::new(RefCell::new(None));
        let vs = view_slot.clone();
        let st = stage.clone();
        let _ = trigger_and_await_present(window, cx, move |window, cx| {
            let v = cx.new(|_| VirtualList10kView::new());
            *vs.borrow_mut() = Some(v.clone());
            st.update(cx, |s, cx| s.set_content(v.into(), cx));
            window.refresh();
        })
        .await?;
        let view = view_slot.borrow().clone().context("vlist view")?;
        let mut frames = Vec::with_capacity(reps);
        for step in 0..reps {
            let v = view.clone();
            frames.push(
                trigger_and_await_present(window, cx, move |window, cx| {
                    v.read(cx).scroll_to_step(step);
                    window.refresh();
                })
                .await?,
            );
        }
        let s =
            ScenarioSummary::from_frames("data/virtual_list_10k_scrolled", "data", &frames, None);
        s.push_metrics("onscreen", &mut metrics);
        summaries.push(s);
    }

    if matches_filter("data/datagrid_10k_x10_scrolled") {
        eprintln!("[onscreen] Benchmarking DataGrid 10,000 x 10 (scrolled) on Metal...");
        let view_slot: Rc<RefCell<Option<Entity<DataGrid10kView>>>> = Rc::new(RefCell::new(None));
        let vs = view_slot.clone();
        let st = stage.clone();
        let _ = trigger_and_await_present(window, cx, move |window, cx| {
            let v = cx.new(DataGrid10kView::new);
            *vs.borrow_mut() = Some(v.clone());
            st.update(cx, |s, cx| s.set_content(v.into(), cx));
            window.refresh();
        })
        .await?;
        let view = view_slot.borrow().clone().context("datagrid view")?;
        let mut frames = Vec::with_capacity(reps);
        for step in 0..reps {
            let v = view.clone();
            frames.push(
                trigger_and_await_present(window, cx, move |window, cx| {
                    v.read(cx).scroll_to_step(step, cx);
                    window.refresh();
                })
                .await?,
            );
        }
        let s =
            ScenarioSummary::from_frames("data/datagrid_10k_x10_scrolled", "data", &frames, None);
        s.push_metrics("onscreen", &mut metrics);
        summaries.push(s);
    }

    if matches_filter("data/tree_10k_expanded_scrolled") {
        eprintln!("[onscreen] Benchmarking Tree 10,000 expanded nodes (scrolled) on Metal...");
        let view_slot: Rc<RefCell<Option<Entity<Tree10kView>>>> = Rc::new(RefCell::new(None));
        let vs = view_slot.clone();
        let st = stage.clone();
        let _ = trigger_and_await_present(window, cx, move |window, cx| {
            let v = cx.new(Tree10kView::new);
            *vs.borrow_mut() = Some(v.clone());
            st.update(cx, |s, cx| s.set_content(v.into(), cx));
            window.refresh();
        })
        .await?;
        let view = view_slot.borrow().clone().context("tree view")?;
        let mut frames = Vec::with_capacity(reps);
        for step in 0..reps {
            let v = view.clone();
            frames.push(
                trigger_and_await_present(window, cx, move |window, cx| {
                    v.read(cx).scroll_to_step(step, cx);
                    window.refresh();
                })
                .await?,
            );
        }
        let s =
            ScenarioSummary::from_frames("data/tree_10k_expanded_scrolled", "data", &frames, None);
        s.push_metrics("onscreen", &mut metrics);
        summaries.push(s);
    }

    // 4. Planner main view on Metal
    if matches_filter("planner/") {
        eprintln!("[onscreen] Benchmarking Planner main view on Metal...");
        let tmp = tempfile::tempdir()?;
        let path = tmp.path().join("ws-onscreen.json");
        let st = stage.clone();
        let first = trigger_and_await_present(window, cx, move |window, cx| {
            let planner = scenarios::build_planner(path, window, cx);
            st.update(cx, |s, cx| s.set_content(planner.into(), cx));
            window.refresh();
        })
        .await?;
        // Wait 2 extra frames so async workspace load finishes and settles into Open.
        for _ in 0..2 {
            let _ = trigger_and_await_present(window, cx, |window, _| window.refresh()).await?;
        }
        let mut steady = Vec::with_capacity(reps);
        for _ in 0..reps {
            steady.push(trigger_and_await_present(window, cx, |window, _| window.refresh()).await?);
        }
        let s_first =
            ScenarioSummary::from_frames("planner/main_first_frame", "planner", &[first], None);
        let s_steady =
            ScenarioSummary::from_frames("planner/main_steady_state", "planner", &steady, None);
        s_first.push_metrics("onscreen", &mut metrics);
        s_steady.push_metrics("onscreen", &mut metrics);
        summaries.push(s_first);
        summaries.push(s_steady);
    }

    // 5. Theme switch Light -> Dark -> HC -> Light on Gallery shell
    if matches_filter("theme_switch/") {
        eprintln!("[onscreen] Benchmarking theme switch Light -> Dark -> HC -> Light on Metal...");
        let st = stage.clone();
        let _ = trigger_and_await_present(window, cx, move |window, cx| {
            let gallery = scenarios::build_gallery_shell(pages::home(), window, cx);
            st.update(cx, |s, cx| s.set_content(gallery.into(), cx));
            window.refresh();
        })
        .await?;
        let mut l2d = Vec::with_capacity(reps);
        let mut d2hc = Vec::with_capacity(reps);
        let mut hc2l = Vec::with_capacity(reps);
        for _ in 0..reps {
            l2d.push(
                trigger_and_await_present(window, cx, |_, cx| {
                    scenarios::set_appearance(FluentAppearance::Dark, cx);
                })
                .await?,
            );
            d2hc.push(
                trigger_and_await_present(window, cx, |_, cx| {
                    scenarios::set_appearance(FluentAppearance::HighContrast, cx);
                })
                .await?,
            );
            hc2l.push(
                trigger_and_await_present(window, cx, |_, cx| {
                    scenarios::set_appearance(FluentAppearance::Light, cx);
                })
                .await?,
            );
        }
        for (name, frames) in [
            ("theme_switch/light_to_dark", l2d),
            ("theme_switch/dark_to_hc", d2hc),
            ("theme_switch/hc_to_light", hc2l),
        ] {
            let s = ScenarioSummary::from_frames(name, "theme_switch", &frames, None);
            s.push_metrics("onscreen", &mut metrics);
            summaries.push(s);
        }
    }

    // 6. Menu & ContextMenu 40-row stepping on Metal
    for (kind, mode_name, use_hover) in [
        (MenuKind::Menu, "menu_step/menu_40_arrow", false),
        (MenuKind::Menu, "menu_step/menu_40_hover", true),
        (
            MenuKind::ContextMenu,
            "menu_step/context_menu_40_arrow",
            false,
        ),
        (
            MenuKind::ContextMenu,
            "menu_step/context_menu_40_hover",
            true,
        ),
    ] {
        if !matches_filter(mode_name) {
            continue;
        }
        eprintln!("[onscreen] Benchmarking {mode_name} on Metal...");
        let summary =
            bench_menu_stepping_onscreen(window, &stage, cx, kind, mode_name, use_hover).await?;
        summary.push_metrics("onscreen", &mut metrics);
        if let Some(extra) = &summary.extra
            && let Some(sib) = extra
                .get("sibling_renders_per_step")
                .and_then(|v| v.as_f64())
        {
            metrics.push(MetricRecord::deterministic(
                format!("onscreen/{mode_name}/sibling_renders_per_step"),
                "count",
                sib,
            ));
        }
        summaries.push(summary);
    }

    // Close the window cleanly so zero windows remain on the desktop.
    let _ = window.update(cx, |_, window, _| window.remove_window());

    let rss = peak_rss_bytes();
    metrics.push(MetricRecord::deterministic(
        "onscreen/peak_rss",
        "bytes",
        rss as f64,
    ));

    let report = SuiteReport {
        suite: "onscreen".into(),
        meta,
        metrics,
        details: json!({
            "reps": reps,
            "window_time_to_first_frame_us": window_ttff_us,
            "peak_rss_bytes": rss,
            "scenarios": summaries,
        }),
    };

    let md = format_markdown(&summaries, window_ttff_us, rss);
    let (json_path, md_path) = write_suite_output(root, &report, &md)?;
    println!("{md}");
    eprintln!(
        "[onscreen] Wrote {} and {}",
        json_path.display(),
        md_path.display()
    );
    Ok(())
}

async fn bench_menu_stepping_onscreen(
    window: AnyWindowHandle,
    stage: &Entity<StageView>,
    cx: &mut AsyncApp,
    kind: MenuKind,
    name: &str,
    use_hover: bool,
) -> Result<ScenarioSummary> {
    let host_slot: Rc<RefCell<Option<Entity<MenuStepHost>>>> = Rc::new(RefCell::new(None));
    let hs = host_slot.clone();
    let st = stage.clone();
    let _ = trigger_and_await_present(window, cx, move |window, cx| {
        let host = cx.new(|cx| MenuStepHost::new(kind, cx));
        *hs.borrow_mut() = Some(host.clone());
        st.update(cx, |s, cx| s.set_content(host.into(), cx));
        window.refresh();
    })
    .await?;
    let host = host_slot.borrow().clone().context("menu host")?;

    // Open the 40-row menu / context menu and let it settle for 2 frames.
    let _ = trigger_and_await_present(window, cx, move |window, cx| match kind {
        MenuKind::Menu => window.click("bench-menu-trigger", cx),
        MenuKind::ContextMenu => window.right_click("bench-ctx-target", cx),
    })
    .await?;
    let _ = trigger_and_await_present(window, cx, |window, _| window.refresh()).await?;

    let steps = if use_hover {
        MENU_HOVER_STEPS
    } else {
        MENU_ARROW_STEPS
    };
    let mut frames = Vec::with_capacity(steps);
    let mut total_sibling_renders = 0usize;

    for step in 0..steps {
        cx.update(|cx| host.read(cx).reset_sibling_renders());
        let sample = if use_hover {
            let target_id = bench_menu_item_id((step % MENU_HOVER_STEPS) + 1);
            trigger_and_await_present(window, cx, move |window, cx| {
                if let Some(el) = window.try_find(target_id) {
                    window.pointer_move(el.bounds().center(), None, cx);
                }
            })
            .await?
        } else {
            trigger_and_await_present(window, cx, |window, cx| {
                window.press("down", cx);
            })
            .await?
        };
        let sib = cx.update(|cx| host.read(cx).sibling_renders());
        total_sibling_renders += sib;
        frames.push(sample);
    }

    // Dismiss the open menu before moving to the next scenario.
    let _ = trigger_and_await_present(window, cx, |window, cx| {
        window.press("escape", cx);
    })
    .await?;

    let sib_per_step = total_sibling_renders as f64 / steps.max(1) as f64;
    Ok(ScenarioSummary::from_frames(
        name,
        "menu_step",
        &frames,
        Some(json!({
            "steps": steps,
            "frames_per_step": 1,
            "total_sibling_renders": total_sibling_renders,
            "sibling_renders_per_step": sib_per_step,
            "whole_window_redrew": total_sibling_renders > 0,
        })),
    ))
}

fn format_markdown(summaries: &[ScenarioSummary], ttff_us: f64, peak_rss: u64) -> String {
    let mut out = String::new();
    out.push_str("# On-Screen Suite (Real Metal Window)\n\n");
    out.push_str(&format!(
        "- Window time to first frame: {}\n",
        fmt_us(ttff_us)
    ));
    out.push_str(&format!("- Process peak RSS: {}\n\n", fmt_bytes(peak_rss)));

    out.push_str("## Core Scenarios (Input-to-Present & Draw Phases)\n\n");
    out.push_str("| Scenario | Input->Present Median | p90 | Layout | Prepaint | Paint | Allocs/frame | Bytes/frame |\n");
    out.push_str("| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |\n");
    for s in summaries {
        if s.group == "gallery_first" || s.group == "gallery_steady" {
            continue;
        }
        out.push_str(&format!(
            "| `{}` | {} | {} | {} | {} | {} | {} | {} |\n",
            s.name,
            fmt_us(s.total.median),
            fmt_us(s.total.p90),
            fmt_us(s.request_layout.median),
            fmt_us(s.prepaint.median),
            fmt_us(s.paint.median),
            s.allocs_median,
            fmt_bytes(s.alloc_bytes_median),
        ));
    }

    let menu_rows: Vec<&ScenarioSummary> = summaries
        .iter()
        .filter(|s| s.group == "menu_step")
        .collect();
    if !menu_rows.is_empty() {
        out.push_str("\n## Menu 40-Row Stepping on Metal\n\n");
        out.push_str("| Scenario | Input->Present Median | p90 | Allocs/step | Sibling renders/step | Whole-window redraw? |\n");
        out.push_str("| --- | ---: | ---: | ---: | ---: | --- |\n");
        for s in menu_rows {
            let sib = s
                .extra
                .as_ref()
                .and_then(|e| e.get("sibling_renders_per_step"))
                .and_then(|v| v.as_f64())
                .unwrap_or(0.0);
            let whole = s
                .extra
                .as_ref()
                .and_then(|e| e.get("whole_window_redrew"))
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            out.push_str(&format!(
                "| `{}` | {} | {} | {} | {:.2} | {} |\n",
                s.name,
                fmt_us(s.total.median),
                fmt_us(s.total.p90),
                s.allocs_median,
                sib,
                if whole { "YES" } else { "no" }
            ));
        }
    }

    let mut gallery_steady: Vec<&ScenarioSummary> = summaries
        .iter()
        .filter(|s| s.group == "gallery_steady")
        .collect();
    if !gallery_steady.is_empty() {
        let count = gallery_steady.len();
        let med_all = TimingStats::from_samples(
            &gallery_steady
                .iter()
                .map(|s| s.total.median)
                .collect::<Vec<_>>(),
        );
        gallery_steady.sort_by(|a, b| b.total.median.total_cmp(&a.total.median));
        out.push_str(&format!(
            "\n## Gallery Pages on Metal ({count} pages; median steady-state: {}, p90 page: {})\n\n",
            fmt_us(med_all.median),
            fmt_us(med_all.p90)
        ));
        out.push_str("### Top 20 Slowest Gallery Pages on Metal (Steady-State)\n\n");
        out.push_str(
            "| Page | Input->Present | p90 | Layout | Prepaint | Paint | Allocs/frame |\n",
        );
        out.push_str("| --- | ---: | ---: | ---: | ---: | ---: | ---: |\n");
        for s in gallery_steady.iter().take(20) {
            out.push_str(&format!(
                "| `{}` | {} | {} | {} | {} | {} | {} |\n",
                s.name,
                fmt_us(s.total.median),
                fmt_us(s.total.p90),
                fmt_us(s.request_layout.median),
                fmt_us(s.prepaint.median),
                fmt_us(s.paint.median),
                s.allocs_median,
            ));
        }
    }

    out
}
