//! `render` suite: headless GPUI `TestAppContext` frame timing (`request_layout`,
//! `prepaint`, `paint`, full `draw`) and deterministic per-frame allocations
//! across every Gallery page, data-heavy views, Planner, theme switching,
//! `init` / icon decode, and 40-row `Menu` / `ContextMenu` stepping.

use std::time::Instant;

use anyhow::Result;
use fluent_gallery::pages;
use gpui_fluent_ui::base::Root;
use gpui_fluent_ui::test::{TestEventExt as _, TestWindowExt as _};
use gpui_fluent_ui::theme::FluentAppearance;
use gpui_fluent_ui::{AnyView, AnyWindowHandle, AppContext as _, Entity, TestAppContext};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::alloc;
use crate::report::{
    MetricRecord, SuiteReport, TimingStats, fmt_bytes, fmt_us, write_suite_output,
};
use crate::scenarios::{
    self, DataGrid10kView, List10kView, MENU_ARROW_STEPS, MENU_HOVER_STEPS, MenuKind, MenuStepHost,
    Tree10kView, VIEWPORT, VirtualList10kView, bench_menu_item_id,
};
use crate::util::{collect_meta, peak_rss_bytes, workspace_root};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FrameSample {
    pub total_us: f64,
    pub request_layout_us: f64,
    pub prepaint_us: f64,
    pub paint_us: f64,
    pub allocs: u64,
    pub alloc_bytes: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ScenarioSummary {
    pub name: String,
    pub group: String,
    pub total: TimingStats,
    pub request_layout: TimingStats,
    pub prepaint: TimingStats,
    pub paint: TimingStats,
    pub allocs_median: u64,
    pub alloc_bytes_median: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub extra: Option<serde_json::Value>,
}

impl ScenarioSummary {
    pub fn from_frames(
        name: impl Into<String>,
        group: impl Into<String>,
        frames: &[FrameSample],
        extra: Option<serde_json::Value>,
    ) -> Self {
        let total =
            TimingStats::from_samples(&frames.iter().map(|f| f.total_us).collect::<Vec<_>>());
        let request_layout = TimingStats::from_samples(
            &frames
                .iter()
                .map(|f| f.request_layout_us)
                .collect::<Vec<_>>(),
        );
        let prepaint =
            TimingStats::from_samples(&frames.iter().map(|f| f.prepaint_us).collect::<Vec<_>>());
        let paint =
            TimingStats::from_samples(&frames.iter().map(|f| f.paint_us).collect::<Vec<_>>());
        let allocs_stats =
            TimingStats::from_samples(&frames.iter().map(|f| f.allocs as f64).collect::<Vec<_>>());
        let bytes_stats = TimingStats::from_samples(
            &frames
                .iter()
                .map(|f| f.alloc_bytes as f64)
                .collect::<Vec<_>>(),
        );
        Self {
            name: name.into(),
            group: group.into(),
            total,
            request_layout,
            prepaint,
            paint,
            allocs_median: allocs_stats.median.round() as u64,
            alloc_bytes_median: bytes_stats.median.round() as u64,
            extra,
        }
    }

    pub fn push_metrics(&self, prefix: &str, out: &mut Vec<MetricRecord>) {
        out.push(MetricRecord::timing(
            format!("{prefix}/{}/total_us", self.name),
            "us",
            &self.total,
        ));
        out.push(MetricRecord::timing(
            format!("{prefix}/{}/request_layout_us", self.name),
            "us",
            &self.request_layout,
        ));
        out.push(MetricRecord::timing(
            format!("{prefix}/{}/prepaint_us", self.name),
            "us",
            &self.prepaint,
        ));
        out.push(MetricRecord::timing(
            format!("{prefix}/{}/paint_us", self.name),
            "us",
            &self.paint,
        ));
        out.push(MetricRecord::deterministic(
            format!("{prefix}/{}/allocs", self.name),
            "allocs",
            self.allocs_median as f64,
        ));
        out.push(MetricRecord::deterministic(
            format!("{prefix}/{}/alloc_bytes", self.name),
            "bytes",
            self.alloc_bytes_median as f64,
        ));
    }
}

fn new_test_cx() -> TestAppContext {
    let cx = TestAppContext::single();
    cx.update(|cx| {
        gpui_fluent_ui::init(cx).expect("gpui_fluent_ui::init");
        cx.set_reduce_motion(true);
        scenarios::register_phase_timer(cx);
    });
    cx
}

fn measure_draw(cx: &mut TestAppContext, window: AnyWindowHandle, refresh: bool) -> FrameSample {
    scenarios::reset_phase_timing();
    let ((total_us, draw_end), alloc_delta) = alloc::measure(|| {
        let start = Instant::now();
        cx.update_window(window, |_, window, cx| {
            if refresh {
                window.refresh();
            }
            window.draw(cx).clear(cx);
        })
        .expect("window draw");
        let end = Instant::now();
        (end.duration_since(start).as_secs_f64() * 1_000_000.0, end)
    });
    let phase = scenarios::take_phase_timing();
    FrameSample {
        total_us,
        request_layout_us: phase.request_layout_us(),
        prepaint_us: phase.prepaint_us(Some(draw_end)),
        paint_us: phase.paint_us(Some(draw_end)),
        allocs: alloc_delta.allocs,
        alloc_bytes: alloc_delta.bytes,
    }
}

fn close_window(cx: &mut TestAppContext, window: AnyWindowHandle) {
    let _ = cx.update_window(window, |_, window, _| window.remove_window());
    cx.run_until_parked();
}

pub fn run(reps: usize, filter: Option<&str>) -> Result<()> {
    let root = workspace_root()?;
    let meta = collect_meta(&root);
    let reps = reps.max(5);
    let matches_filter = |name: &str| filter.is_none_or(|f| name.contains(f));

    let mut summaries: Vec<ScenarioSummary> = Vec::new();
    let mut metrics: Vec<MetricRecord> = Vec::new();

    // 1. init & icon lookup / decode
    if matches_filter("init/") {
        eprintln!("[render] Benchmarking gpui_fluent_ui::init ({reps} reps)...");
        let mut samples = Vec::with_capacity(reps);
        let mut allocs_list = Vec::with_capacity(reps);
        let mut bytes_list = Vec::with_capacity(reps);
        for _ in 0..reps {
            let cx = TestAppContext::single();
            let (elapsed, delta) = alloc::measure(|| {
                let start = Instant::now();
                cx.update(|cx| gpui_fluent_ui::init(cx).expect("init"));
                start.elapsed()
            });
            samples.push(elapsed.as_secs_f64() * 1_000_000.0);
            allocs_list.push(delta.allocs as f64);
            bytes_list.push(delta.bytes as f64);
            cx.quit();
        }
        let stats = TimingStats::from_samples(&samples);
        let allocs = TimingStats::from_samples(&allocs_list).median.round() as u64;
        let bytes = TimingStats::from_samples(&bytes_list).median.round() as u64;
        metrics.push(MetricRecord::timing(
            "render/init/gpui_fluent_ui_init_us",
            "us",
            &stats,
        ));
        metrics.push(MetricRecord::deterministic(
            "render/init/gpui_fluent_ui_init_allocs",
            "allocs",
            allocs as f64,
        ));
        summaries.push(ScenarioSummary {
            name: "init/gpui_fluent_ui_init".into(),
            group: "init".into(),
            total: stats,
            request_layout: TimingStats::default(),
            prepaint: TimingStats::default(),
            paint: TimingStats::default(),
            allocs_median: allocs,
            alloc_bytes_median: bytes,
            extra: None,
        });
    }

    if matches_filter("icon/") {
        eprintln!("[render] Benchmarking icon lookup & decode...");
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
            "render/icon/subset_lookup_us",
            "us",
            &subset_stats,
        ));
        metrics.push(MetricRecord::deterministic(
            "render/icon/subset_lookup_allocs",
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
            "render/icon/all_icons_cold_decode_us",
            "us",
            &cold_stats,
        ));
        metrics.push(MetricRecord::deterministic(
            "render/icon/all_icons_cold_decode_allocs",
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
            "render/icon/all_icons_warm_decode_us",
            "us",
            &warm_stats,
        ));
        metrics.push(MetricRecord::deterministic(
            "render/icon/all_icons_warm_decode_allocs",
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
            "[render] Benchmarking {} Gallery pages in Light theme (first frame + steady-state, {reps} reps)...",
            all_pages.len()
        );
        let mut first_medians = Vec::new();
        let mut steady_medians = Vec::new();
        let mut steady_allocs = Vec::new();
        let mut cx = new_test_cx();

        for page in all_pages {
            let key_first = format!("gallery/{}/first_frame", page.slug);
            let key_steady = format!("gallery/{}/steady_state", page.slug);
            if !matches_filter(&key_first) && !matches_filter(&key_steady) {
                continue;
            }

            let mut first_frames = Vec::with_capacity(reps);
            let mut steady_frames = Vec::with_capacity(reps);

            for rep in 0..reps {
                let window: AnyWindowHandle = cx
                    .open_window(VIEWPORT, move |window, cx| {
                        let view: AnyView = (page.open)(window, cx);
                        Root::new(view, window, cx)
                    })
                    .into();
                cx.run_until_parked();
                let first = measure_draw(&mut cx, window, false);
                first_frames.push(first);
                if rep == 0 {
                    // Warm up one extra frame, then collect `reps` steady-state redraws.
                    let _ = measure_draw(&mut cx, window, true);
                    for _ in 0..reps {
                        steady_frames.push(measure_draw(&mut cx, window, true));
                    }
                }
                close_window(&mut cx, window);
            }

            let s_first =
                ScenarioSummary::from_frames(&key_first, "gallery_first", &first_frames, None);
            let s_steady =
                ScenarioSummary::from_frames(&key_steady, "gallery_steady", &steady_frames, None);
            first_medians.push(s_first.total.median);
            steady_medians.push(s_steady.total.median);
            steady_allocs.push(s_steady.allocs_median as f64);
            s_first.push_metrics("render", &mut metrics);
            s_steady.push_metrics("render", &mut metrics);
            summaries.push(s_first);
            summaries.push(s_steady);
        }
        cx.quit();

        if !first_medians.is_empty() {
            let agg_first = TimingStats::from_samples(&first_medians);
            let agg_steady = TimingStats::from_samples(&steady_medians);
            let agg_allocs = TimingStats::from_samples(&steady_allocs);
            metrics.push(MetricRecord::timing(
                "render/gallery_summary/first_frame_across_pages_us",
                "us",
                &agg_first,
            ));
            metrics.push(MetricRecord::timing(
                "render/gallery_summary/steady_state_across_pages_us",
                "us",
                &agg_steady,
            ));
            metrics.push(MetricRecord::deterministic(
                "render/gallery_summary/steady_state_median_allocs",
                "allocs",
                agg_allocs.median.round(),
            ));
        }
    }

    // 3. Data-heavy views (10,000 items/rows/nodes, scrolled)
    if matches_filter("data/list_10k_scrolled") {
        eprintln!("[render] Benchmarking List 10,000 items (scrolled)...");
        let mut cx = new_test_cx();
        let mut holder: Option<Entity<List10kView>> = None;
        let window: AnyWindowHandle = cx
            .open_window(VIEWPORT, |window, cx| {
                let view = cx.new(List10kView::new);
                holder = Some(view.clone());
                Root::new(view, window, cx)
            })
            .into();
        let view = holder.expect("list view");
        cx.run_until_parked();
        let _ = measure_draw(&mut cx, window, false);
        let mut frames = Vec::with_capacity(reps);
        for step in 0..reps {
            cx.update(|cx| view.read(cx).scroll_to_step(step, cx));
            cx.run_until_parked();
            frames.push(measure_draw(&mut cx, window, true));
        }
        close_window(&mut cx, window);
        cx.quit();
        let s = ScenarioSummary::from_frames("data/list_10k_scrolled", "data", &frames, None);
        s.push_metrics("render", &mut metrics);
        summaries.push(s);
    }

    if matches_filter("data/virtual_list_10k_scrolled") {
        eprintln!("[render] Benchmarking VirtualList 10,000 items (scrolled)...");
        let mut cx = new_test_cx();
        let mut holder: Option<Entity<VirtualList10kView>> = None;
        let window: AnyWindowHandle = cx
            .open_window(VIEWPORT, |window, cx| {
                let view = cx.new(|_| VirtualList10kView::new());
                holder = Some(view.clone());
                Root::new(view, window, cx)
            })
            .into();
        let view = holder.expect("vlist view");
        cx.run_until_parked();
        let _ = measure_draw(&mut cx, window, false);
        let mut frames = Vec::with_capacity(reps);
        for step in 0..reps {
            cx.update(|cx| view.read(cx).scroll_to_step(step));
            cx.run_until_parked();
            frames.push(measure_draw(&mut cx, window, true));
        }
        close_window(&mut cx, window);
        cx.quit();
        let s =
            ScenarioSummary::from_frames("data/virtual_list_10k_scrolled", "data", &frames, None);
        s.push_metrics("render", &mut metrics);
        summaries.push(s);
    }

    if matches_filter("data/datagrid_10k_x10_scrolled") {
        eprintln!("[render] Benchmarking DataGrid 10,000 x 10 (scrolled)...");
        let mut cx = new_test_cx();
        let mut holder: Option<Entity<DataGrid10kView>> = None;
        let window: AnyWindowHandle = cx
            .open_window(VIEWPORT, |window, cx| {
                let view = cx.new(DataGrid10kView::new);
                holder = Some(view.clone());
                Root::new(view, window, cx)
            })
            .into();
        let view = holder.expect("datagrid view");
        cx.run_until_parked();
        let _ = measure_draw(&mut cx, window, false);
        let mut frames = Vec::with_capacity(reps);
        for step in 0..reps {
            cx.update(|cx| view.read(cx).scroll_to_step(step, cx));
            cx.run_until_parked();
            frames.push(measure_draw(&mut cx, window, true));
        }
        close_window(&mut cx, window);
        cx.quit();
        let s =
            ScenarioSummary::from_frames("data/datagrid_10k_x10_scrolled", "data", &frames, None);
        s.push_metrics("render", &mut metrics);
        summaries.push(s);
    }

    if matches_filter("data/tree_10k_expanded_scrolled") {
        eprintln!("[render] Benchmarking Tree 10,000 expanded nodes (scrolled)...");
        let mut cx = new_test_cx();
        let mut holder: Option<Entity<Tree10kView>> = None;
        let window: AnyWindowHandle = cx
            .open_window(VIEWPORT, |window, cx| {
                let view = cx.new(Tree10kView::new);
                holder = Some(view.clone());
                Root::new(view, window, cx)
            })
            .into();
        let view = holder.expect("tree view");
        cx.run_until_parked();
        let _ = measure_draw(&mut cx, window, false);
        let mut frames = Vec::with_capacity(reps);
        for step in 0..reps {
            cx.update(|cx| view.read(cx).scroll_to_step(step, cx));
            cx.run_until_parked();
            frames.push(measure_draw(&mut cx, window, true));
        }
        close_window(&mut cx, window);
        cx.quit();
        let s =
            ScenarioSummary::from_frames("data/tree_10k_expanded_scrolled", "data", &frames, None);
        s.push_metrics("render", &mut metrics);
        summaries.push(s);
    }

    // 4. Planner main view
    if matches_filter("planner/") {
        eprintln!("[render] Benchmarking Planner main view ({reps} reps)...");
        let tmp = tempfile::tempdir()?;
        let mut first_frames = Vec::with_capacity(reps);
        let mut steady_frames = Vec::with_capacity(reps);
        let mut cx = new_test_cx();
        for rep in 0..reps {
            let path = tmp.path().join(format!("ws-{rep}.json"));
            let window: AnyWindowHandle = cx
                .open_window(VIEWPORT, move |window, cx| {
                    let planner = scenarios::build_planner(path, window, cx);
                    Root::new(planner, window, cx)
                })
                .into();
            // Let async workspace load finish before measuring the first Open frame.
            cx.run_until_parked();
            let first = measure_draw(&mut cx, window, false);
            first_frames.push(first);
            if rep == 0 {
                let _ = measure_draw(&mut cx, window, true);
                for _ in 0..reps {
                    steady_frames.push(measure_draw(&mut cx, window, true));
                }
            }
            close_window(&mut cx, window);
        }
        cx.quit();
        let s_first = ScenarioSummary::from_frames(
            "planner/main_first_frame",
            "planner",
            &first_frames,
            None,
        );
        let s_steady = ScenarioSummary::from_frames(
            "planner/main_steady_state",
            "planner",
            &steady_frames,
            None,
        );
        s_first.push_metrics("render", &mut metrics);
        s_steady.push_metrics("render", &mut metrics);
        summaries.push(s_first);
        summaries.push(s_steady);
    }

    // 5. Theme switch: Light -> Dark -> High Contrast -> Light on Gallery shell
    if matches_filter("theme_switch/") {
        eprintln!(
            "[render] Benchmarking theme switch Light -> Dark -> HC -> Light ({reps} reps)..."
        );
        let mut cx = new_test_cx();
        let home = pages::home();
        let window: AnyWindowHandle = cx
            .open_window(VIEWPORT, move |window, cx| {
                let gallery = scenarios::build_gallery_shell(home, window, cx);
                Root::new(gallery, window, cx)
            })
            .into();
        cx.run_until_parked();
        let _ = measure_draw(&mut cx, window, false);

        let mut l2d = Vec::with_capacity(reps);
        let mut d2hc = Vec::with_capacity(reps);
        let mut hc2l = Vec::with_capacity(reps);
        for _ in 0..reps {
            cx.update(|cx| scenarios::set_appearance(FluentAppearance::Dark, cx));
            cx.run_until_parked();
            l2d.push(measure_draw(&mut cx, window, false));

            cx.update(|cx| scenarios::set_appearance(FluentAppearance::HighContrast, cx));
            cx.run_until_parked();
            d2hc.push(measure_draw(&mut cx, window, false));

            cx.update(|cx| scenarios::set_appearance(FluentAppearance::Light, cx));
            cx.run_until_parked();
            hc2l.push(measure_draw(&mut cx, window, false));
        }
        close_window(&mut cx, window);
        cx.quit();

        for (name, frames) in [
            ("theme_switch/light_to_dark", l2d),
            ("theme_switch/dark_to_hc", d2hc),
            ("theme_switch/hc_to_light", hc2l),
        ] {
            let s = ScenarioSummary::from_frames(name, "theme_switch", &frames, None);
            s.push_metrics("render", &mut metrics);
            summaries.push(s);
        }
    }

    // 6. Menu & ContextMenu 40-row stepping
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
        eprintln!("[render] Benchmarking {mode_name}...");
        let summary = bench_menu_stepping(kind, mode_name, use_hover)?;
        summary.push_metrics("render", &mut metrics);
        if let Some(extra) = &summary.extra
            && let Some(sib) = extra
                .get("sibling_renders_per_step")
                .and_then(|v| v.as_f64())
        {
            metrics.push(MetricRecord::deterministic(
                format!("render/{mode_name}/sibling_renders_per_step"),
                "count",
                sib,
            ));
        }
        summaries.push(summary);
    }

    let rss = peak_rss_bytes();
    metrics.push(MetricRecord::deterministic(
        "render/peak_rss",
        "bytes",
        rss as f64,
    ));

    let report = SuiteReport {
        suite: "render".into(),
        meta,
        metrics,
        details: json!({
            "reps": reps,
            "peak_rss_bytes": rss,
            "scenarios": summaries,
        }),
    };

    let md = format_markdown(&summaries, rss);
    let (json_path, md_path) = write_suite_output(&root, &report, &md)?;
    println!("{md}");
    eprintln!(
        "[render] Wrote {} and {}",
        json_path.display(),
        md_path.display()
    );
    Ok(())
}

fn bench_menu_stepping(kind: MenuKind, name: &str, use_hover: bool) -> Result<ScenarioSummary> {
    let mut cx = new_test_cx();
    let mut holder: Option<Entity<MenuStepHost>> = None;
    let window: AnyWindowHandle = cx
        .open_window(VIEWPORT, |window, cx| {
            let host = cx.new(|cx| MenuStepHost::new(kind, cx));
            holder = Some(host.clone());
            Root::new(host, window, cx)
        })
        .into();
    let host = holder.expect("menu host");

    cx.update_window(window, |_, window, _| window.activate_window())
        .expect("activate");
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| window.render_frame(cx))
        .expect("initial render");

    // Open the 40-row menu or context menu.
    cx.update_window(window, |_, window, cx| match kind {
        MenuKind::Menu => window.click("bench-menu-trigger", cx),
        MenuKind::ContextMenu => window.right_click("bench-ctx-target", cx),
    })
    .expect("open menu");
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("settle open menu");

    let steps = if use_hover {
        MENU_HOVER_STEPS
    } else {
        MENU_ARROW_STEPS
    };
    let mut frames = Vec::with_capacity(steps);
    let mut total_sibling_renders = 0usize;

    for step in 0..steps {
        cx.update(|cx| host.read(cx).reset_sibling_renders());
        if use_hover {
            let target_id = bench_menu_item_id((step % MENU_HOVER_STEPS) + 1);
            let center = cx
                .update_window(window, |_, window, _| {
                    window
                        .try_find(target_id.clone())
                        .map(|el| el.bounds().center())
                })
                .expect("find menu item");
            if let Some(pt) = center {
                cx.update_window(window, |_, window, cx| {
                    window.pointer_move(pt, None, cx);
                })
                .expect("pointer move");
            }
        } else {
            cx.update_window(window, |_, window, cx| {
                window.press("down", cx);
            })
            .expect("press down");
        }
        cx.run_until_parked();
        // Important: refresh = false so we measure whether the step itself
        // invalidates the whole window.
        let sample = measure_draw(&mut cx, window, false);
        let sib = cx.read(|cx| host.read(cx).sibling_renders());
        total_sibling_renders += sib;
        frames.push(sample);
    }

    close_window(&mut cx, window);
    cx.quit();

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

fn format_markdown(summaries: &[ScenarioSummary], peak_rss: u64) -> String {
    let mut out = String::new();
    out.push_str("# Render Suite (Headless `TestAppContext`)\n\n");
    out.push_str(&format!("- Process peak RSS: {}\n\n", fmt_bytes(peak_rss)));

    out.push_str("## Core Scenarios\n\n");
    out.push_str(
        "| Scenario | Median | p90 | Layout | Prepaint | Paint | Allocs/frame | Bytes/frame |\n",
    );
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

    // Menu stepping callout
    let menu_rows: Vec<&ScenarioSummary> = summaries
        .iter()
        .filter(|s| s.group == "menu_step")
        .collect();
    if !menu_rows.is_empty() {
        out.push_str("\n## Menu 40-Row Stepping (Whole-Window Redraw Check)\n\n");
        out.push_str("| Scenario | Median/step | p90/step | Allocs/step | Sibling renders/step | Whole-window redraw? |\n");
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

    // Top 20 slowest Gallery pages (steady state)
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
            "\n## Gallery Pages Summary ({count} pages in Light theme; median page steady-state: {}, p90 page: {})\n\n",
            fmt_us(med_all.median),
            fmt_us(med_all.p90)
        ));
        out.push_str("### Top 20 Slowest Gallery Pages (Steady-State Redraw)\n\n");
        out.push_str("| Page | Median | p90 | Layout | Prepaint | Paint | Allocs/frame |\n");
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
