//! `app` suite: real standalone macOS Metal `.app` bundle measurements for
//! Gallery and Planner (built with `--release --features bench-hooks`):
//! - Process start to first presented frame (`FLUENT_BENCH_EXIT_AFTER_FIRST_FRAME`).
//! - Peak RSS (`/usr/bin/time -l`) of Gallery after visiting every page.
//! - Real Metal frame times while scrolling a 100,000-row `VirtualList`.

use std::path::Path;

use anyhow::{Context, Result};
use serde_json::json;

use crate::report::{
    MetricRecord, SuiteReport, TimingStats, fmt_bytes, fmt_us, write_suite_output,
};
use crate::util::{
    LockMode, collect_meta, create_app_bundle, parse_macos_time_l_rss, run_command_checked,
    workspace_root,
};

pub fn run(reps: usize, use_benchlock: bool) -> Result<()> {
    let root = workspace_root()?;
    let meta = collect_meta(&root);
    let reps = reps.max(5);
    let mut metrics = Vec::new();

    eprintln!(
        "[app] Building fluent-gallery and fluent-planner with --release --features bench-hooks..."
    );
    run_command_checked(
        &root,
        "cargo",
        &[
            "build",
            "--release",
            "-p",
            "fluent-gallery",
            "--bin",
            "fluent-gallery",
            "--features",
            "bench-hooks",
        ],
        &[],
        LockMode::Build,
        use_benchlock,
    )?;
    run_command_checked(
        &root,
        "cargo",
        &[
            "build",
            "--release",
            "-p",
            "fluent-planner",
            "--bin",
            "planner",
            "--features",
            "bench-hooks",
        ],
        &[],
        LockMode::Build,
        use_benchlock,
    )?;

    let gallery_bin = root.join("target/release/fluent-gallery");
    let planner_bin = root.join("target/release/planner");

    let gallery_exec = if cfg!(target_os = "macos") {
        create_app_bundle(
            &root.join("target/bench/apps/FluentGalleryBench.app"),
            "FluentGalleryBench",
            "dev.gpui-fluent.gallery.bench",
            "fluent-gallery",
            &gallery_bin,
        )?
    } else {
        gallery_bin
    };

    let planner_exec = if cfg!(target_os = "macos") {
        create_app_bundle(
            &root.join("target/bench/apps/FluentPlannerBench.app"),
            "FluentPlannerBench",
            "dev.gpui-fluent.planner.bench",
            "planner",
            &planner_bin,
        )?
    } else {
        planner_bin
    };

    // 1. Gallery startup to first presented frame.
    eprintln!("[app] Timing Gallery startup -> first presented frame ({reps} reps)...");
    let (gallery_start_ms, gallery_start_rss) = measure_startup(
        &root,
        &gallery_exec,
        &[],
        &[("FLUENT_BENCH_EXIT_AFTER_FIRST_FRAME", "1")],
        reps,
        use_benchlock,
    )?;
    let gallery_start_stats = TimingStats::from_samples(&gallery_start_ms);
    let gallery_start_rss_stats = TimingStats::from_samples(&gallery_start_rss);
    metrics.push(MetricRecord::timing(
        "app/gallery/first_frame_ms",
        "ms",
        &gallery_start_stats,
    ));
    if gallery_start_rss_stats.samples > 0 {
        metrics.push(MetricRecord::deterministic(
            "app/gallery/first_frame_peak_rss",
            "bytes",
            gallery_start_rss_stats.median.round(),
        ));
    }

    // 2. Planner startup to first presented frame (fresh workspace file each run).
    eprintln!("[app] Timing Planner startup -> first presented frame ({reps} reps)...");
    let tmp = tempfile::tempdir()?;
    let mut planner_start_ms = Vec::with_capacity(reps);
    let mut planner_start_rss = Vec::with_capacity(reps);
    for rep in 0..reps {
        let ws = tmp.path().join(format!("planner-{rep}.json"));
        let ws_str = ws.to_str().context("utf8 path")?;
        let (ms, rss) = run_timed_app(
            &root,
            &planner_exec,
            &[],
            &[
                ("FLUENT_BENCH_EXIT_AFTER_FIRST_FRAME", "1"),
                ("PLANNER_DATA_FILE", ws_str),
            ],
            use_benchlock,
        )?;
        eprintln!("  planner rep {}/{}: {:.1} ms", rep + 1, reps, ms);
        planner_start_ms.push(ms);
        if let Some(r) = rss {
            planner_start_rss.push(r as f64);
        }
    }
    let planner_start_stats = TimingStats::from_samples(&planner_start_ms);
    let planner_start_rss_stats = TimingStats::from_samples(&planner_start_rss);
    metrics.push(MetricRecord::timing(
        "app/planner/first_frame_ms",
        "ms",
        &planner_start_stats,
    ));
    if planner_start_rss_stats.samples > 0 {
        metrics.push(MetricRecord::deterministic(
            "app/planner/first_frame_peak_rss",
            "bytes",
            planner_start_rss_stats.median.round(),
        ));
    }

    // 3. Peak RSS of Gallery after visiting every page.
    eprintln!("[app] Measuring Gallery peak RSS across all pages ({reps} reps)...");
    let (visit_ms, visit_rss) = measure_startup(
        &root,
        &gallery_exec,
        &[],
        &[("FLUENT_BENCH_VISIT_ALL_PAGES", "1")],
        reps,
        use_benchlock,
    )?;
    let visit_time_stats = TimingStats::from_samples(&visit_ms);
    let visit_rss_stats = TimingStats::from_samples(&visit_rss);
    metrics.push(MetricRecord::timing(
        "app/gallery/visit_all_pages_ms",
        "ms",
        &visit_time_stats,
    ));
    if visit_rss_stats.samples > 0 {
        metrics.push(MetricRecord::deterministic(
            "app/gallery/visit_all_pages_peak_rss",
            "bytes",
            visit_rss_stats.median.round(),
        ));
    }

    // 4. Frame times while scrolling the 100,000-row VirtualList on Metal.
    eprintln!("[app] Measuring Metal frame times scrolling 100k-row VirtualList...");
    let mut scroll_frame_us = Vec::new();
    let mut scroll_rss = Vec::new();
    for rep in 0..reps.min(5) {
        let (stdout, stderr, _) = run_app_with_time_l(
            &root,
            &gallery_exec,
            &["--page", "virtual-list"],
            &[("FLUENT_BENCH_SCROLL_LIST", "60")],
            use_benchlock,
        )?;
        let mut count = 0usize;
        for line in stdout.lines() {
            if let Some(rest) = line.strip_prefix("BENCH_SCROLL_FRAME_US ")
                && let Ok(us) = rest.trim().parse::<f64>()
            {
                scroll_frame_us.push(us);
                count += 1;
            }
        }
        if let Some(r) = parse_macos_time_l_rss(&stderr) {
            scroll_rss.push(r as f64);
        }
        eprintln!("  scroll rep {}/{}: {} frames", rep + 1, reps.min(5), count);
    }
    let scroll_stats = TimingStats::from_samples(&scroll_frame_us);
    let scroll_rss_stats = TimingStats::from_samples(&scroll_rss);
    if scroll_stats.samples > 0 {
        metrics.push(MetricRecord::timing(
            "app/gallery/scroll_100k_frame_us",
            "us",
            &scroll_stats,
        ));
    }
    if scroll_rss_stats.samples > 0 {
        metrics.push(MetricRecord::deterministic(
            "app/gallery/scroll_100k_peak_rss",
            "bytes",
            scroll_rss_stats.median.round(),
        ));
    }

    let report = SuiteReport {
        suite: "app".into(),
        meta,
        metrics,
        details: json!({
            "reps": reps,
            "gallery_first_frame_ms": gallery_start_ms,
            "gallery_first_frame_stats": gallery_start_stats,
            "gallery_first_frame_peak_rss_bytes": gallery_start_rss,
            "planner_first_frame_ms": planner_start_ms,
            "planner_first_frame_stats": planner_start_stats,
            "planner_first_frame_peak_rss_bytes": planner_start_rss,
            "gallery_visit_all_pages_ms": visit_ms,
            "gallery_visit_all_pages_stats": visit_time_stats,
            "gallery_visit_all_pages_peak_rss_bytes": visit_rss,
            "gallery_scroll_100k_frame_stats_us": scroll_stats,
            "gallery_scroll_100k_peak_rss_bytes": scroll_rss,
        }),
    };

    let md = format_markdown(
        &gallery_start_stats,
        &gallery_start_rss_stats,
        &planner_start_stats,
        &planner_start_rss_stats,
        &visit_time_stats,
        &visit_rss_stats,
        &scroll_stats,
    );
    let (json_path, md_path) = write_suite_output(&root, &report, &md)?;
    println!("{md}");
    eprintln!(
        "[app] Wrote {} and {}",
        json_path.display(),
        md_path.display()
    );
    Ok(())
}

fn run_app_with_time_l(
    root: &Path,
    exec: &Path,
    app_args: &[&str],
    envs: &[(&str, &str)],
    use_benchlock: bool,
) -> Result<(String, String, std::time::Duration)> {
    let exec_str = exec.to_str().context("utf8 exec path")?;
    if cfg!(target_os = "macos") {
        let mut args = vec!["-l", exec_str];
        args.extend_from_slice(app_args);
        run_command_checked(
            root,
            "/usr/bin/time",
            &args,
            envs,
            LockMode::Time,
            use_benchlock,
        )
    } else {
        run_command_checked(
            root,
            exec_str,
            app_args,
            envs,
            LockMode::Time,
            use_benchlock,
        )
    }
}

fn run_timed_app(
    root: &Path,
    exec: &Path,
    app_args: &[&str],
    envs: &[(&str, &str)],
    use_benchlock: bool,
) -> Result<(f64, Option<u64>)> {
    let (_, stderr, elapsed) = run_app_with_time_l(root, exec, app_args, envs, use_benchlock)?;
    let ms = elapsed.as_secs_f64() * 1_000.0;
    let rss = parse_macos_time_l_rss(&stderr);
    Ok((ms, rss))
}

fn measure_startup(
    root: &Path,
    exec: &Path,
    app_args: &[&str],
    envs: &[(&str, &str)],
    reps: usize,
    use_benchlock: bool,
) -> Result<(Vec<f64>, Vec<f64>)> {
    let mut times = Vec::with_capacity(reps);
    let mut rsses = Vec::with_capacity(reps);
    for rep in 0..reps {
        let (ms, rss) = run_timed_app(root, exec, app_args, envs, use_benchlock)?;
        eprintln!(
            "  rep {}/{}: {:.1} ms (rss: {})",
            rep + 1,
            reps,
            ms,
            rss.map(fmt_bytes).unwrap_or_else(|| "n/a".into())
        );
        times.push(ms);
        if let Some(r) = rss {
            rsses.push(r as f64);
        }
    }
    Ok((times, rsses))
}

fn format_markdown(
    gallery_start: &TimingStats,
    gallery_rss: &TimingStats,
    planner_start: &TimingStats,
    planner_rss: &TimingStats,
    visit_time: &TimingStats,
    visit_rss: &TimingStats,
    scroll_stats: &TimingStats,
) -> String {
    let mut out = String::new();
    out.push_str("# App Suite (Real Metal Windows via `.app` Bundles)\n\n");
    out.push_str("| Metric | Samples | Median | p90 | Min | Max | Peak RSS (median) |\n");
    out.push_str("| --- | ---: | ---: | ---: | ---: | ---: | ---: |\n");
    out.push_str(&format!(
        "| Gallery startup -> 1st presented frame | {} | {:.1} ms | {:.1} ms | {:.1} ms | {:.1} ms | {} |\n",
        gallery_start.samples,
        gallery_start.median,
        gallery_start.p90,
        gallery_start.min,
        gallery_start.max,
        if gallery_rss.samples > 0 {
            fmt_bytes(gallery_rss.median.round() as u64)
        } else {
            "n/a".into()
        }
    ));
    out.push_str(&format!(
        "| Planner startup -> 1st presented frame | {} | {:.1} ms | {:.1} ms | {:.1} ms | {:.1} ms | {} |\n",
        planner_start.samples,
        planner_start.median,
        planner_start.p90,
        planner_start.min,
        planner_start.max,
        if planner_rss.samples > 0 {
            fmt_bytes(planner_rss.median.round() as u64)
        } else {
            "n/a".into()
        }
    ));
    out.push_str(&format!(
        "| Gallery visit all 82 pages | {} | {:.1} ms | {:.1} ms | {:.1} ms | {:.1} ms | {} |\n",
        visit_time.samples,
        visit_time.median,
        visit_time.p90,
        visit_time.min,
        visit_time.max,
        if visit_rss.samples > 0 {
            fmt_bytes(visit_rss.median.round() as u64)
        } else {
            "n/a".into()
        }
    ));
    if scroll_stats.samples > 0 {
        out.push_str(&format!(
            "| Gallery VirtualList 100k scroll frame interval | {} | {} | {} | {} | {} | — |\n",
            scroll_stats.samples,
            fmt_us(scroll_stats.median),
            fmt_us(scroll_stats.p90),
            fmt_us(scroll_stats.min),
            fmt_us(scroll_stats.max),
        ));
    }
    out
}
