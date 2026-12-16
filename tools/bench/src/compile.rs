//! `compile` suite: clean release build of `gpui-fluent-ui` (with prebuilt
//! dependencies), incremental dev rebuild after touching
//! `fluent-components/src/lib.rs`, and `cargo build --timings` per workspace
//! crate.

use std::fs::{self, OpenOptions};
use std::path::Path;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::report::{MetricRecord, SuiteReport, TimingStats, write_suite_output};
use crate::util::{LockMode, collect_meta, run_command_checked, workspace_root};

const WORKSPACE_LIB_TOUCHES: &[&str] = &[
    "crates/fluent-tokens/src/lib.rs",
    "crates/fluent-theme/src/lib.rs",
    "crates/fluent-assets/src/lib.rs",
    "crates/fluent-components/src/lib.rs",
    "crates/gpui-fluent-ui/src/lib.rs",
];

#[derive(Clone, Debug, Serialize, Deserialize)]
struct CrateTiming {
    name: String,
    version: String,
    mode: String,
    duration_s: f64,
    rmeta_time_s: Option<f64>,
}

pub fn run(reps: usize, use_benchlock: bool) -> Result<()> {
    let root = workspace_root()?;
    let meta = collect_meta(&root);
    let reps = reps.max(1);
    let mut metrics = Vec::new();

    // 1. Prebuild release dependencies (not timed).
    eprintln!("[compile] Prebuilding release dependencies for gpui-fluent-ui...");
    run_command_checked(
        &root,
        "cargo",
        &["build", "--release", "-p", "gpui-fluent-ui"],
        &[],
        LockMode::Build,
        use_benchlock,
    )?;

    // 2. Clean release build of workspace crates only (touching workspace lib.rs files).
    eprintln!("[compile] Timing clean release build of gpui-fluent-ui ({reps} reps)...");
    let mut release_samples = Vec::with_capacity(reps);
    for rep in 0..reps {
        for rel in WORKSPACE_LIB_TOUCHES {
            touch_file(&root.join(rel))?;
        }
        let (_, _, elapsed) = run_command_checked(
            &root,
            "cargo",
            &["build", "--release", "-p", "gpui-fluent-ui"],
            &[],
            LockMode::Time,
            use_benchlock,
        )?;
        let secs = elapsed.as_secs_f64();
        eprintln!("  rep {}/{}: {:.2}s", rep + 1, reps, secs);
        release_samples.push(secs);
    }
    let release_stats = TimingStats::from_samples(&release_samples);
    metrics.push(MetricRecord::timing(
        "compile/gpui_fluent_ui_release_clean_workspace",
        "s",
        &release_stats,
    ));

    // 3. Prebuild dev target (not timed).
    eprintln!("[compile] Prebuilding dev target for gpui-fluent-ui...");
    run_command_checked(
        &root,
        "cargo",
        &["build", "-p", "gpui-fluent-ui"],
        &[],
        LockMode::Build,
        use_benchlock,
    )?;

    // 4. Incremental dev rebuild after touching fluent-components/src/lib.rs.
    eprintln!("[compile] Timing incremental dev rebuild ({reps} reps)...");
    let mut dev_inc_samples = Vec::with_capacity(reps);
    let comp_lib = root.join("crates/fluent-components/src/lib.rs");
    for rep in 0..reps {
        touch_file(&comp_lib)?;
        let (_, _, elapsed) = run_command_checked(
            &root,
            "cargo",
            &["build", "-p", "gpui-fluent-ui"],
            &[],
            LockMode::Time,
            use_benchlock,
        )?;
        let secs = elapsed.as_secs_f64();
        eprintln!("  rep {}/{}: {:.2}s", rep + 1, reps, secs);
        dev_inc_samples.push(secs);
    }
    let dev_inc_stats = TimingStats::from_samples(&dev_inc_samples);
    metrics.push(MetricRecord::timing(
        "compile/fluent_components_dev_incremental",
        "s",
        &dev_inc_stats,
    ));

    // 5. `cargo build --release --timings` for the workspace library crates.
    eprintln!("[compile] Collecting cargo build --release --timings for workspace crates...");
    for rel in WORKSPACE_LIB_TOUCHES {
        touch_file(&root.join(rel))?;
    }
    let (_, _, timings_elapsed) = run_command_checked(
        &root,
        "cargo",
        &["build", "--release", "--timings", "-p", "gpui-fluent-ui"],
        &[],
        LockMode::Time,
        use_benchlock,
    )?;
    let timing_html = root.join("target/cargo-timings/cargo-timing.html");
    let crate_timings = parse_cargo_timings_html(&timing_html).unwrap_or_default();
    for ct in &crate_timings {
        metrics.push(MetricRecord::deterministic(
            format!("compile/timings/{}", ct.name),
            "s",
            ct.duration_s,
        ));
    }

    let report = SuiteReport {
        suite: "compile".into(),
        meta,
        metrics,
        details: json!({
            "release_clean_workspace_samples_s": release_samples,
            "release_clean_workspace_stats": release_stats,
            "dev_incremental_samples_s": dev_inc_samples,
            "dev_incremental_stats": dev_inc_stats,
            "timings_run_total_s": timings_elapsed.as_secs_f64(),
            "crate_timings": crate_timings,
        }),
    };

    let md = format_markdown(&report, &release_stats, &dev_inc_stats, &crate_timings);
    let (json_path, md_path) = write_suite_output(&root, &report, &md)?;
    println!("{md}");
    eprintln!(
        "[compile] Wrote {} and {}",
        json_path.display(),
        md_path.display()
    );
    Ok(())
}

fn touch_file(path: &Path) -> Result<()> {
    // Update mtime to now using std::fs::File::set_modified (stable since 1.75).
    let file = OpenOptions::new()
        .write(true)
        .open(path)
        .with_context(|| format!("open {} to touch", path.display()))?;
    file.set_modified(std::time::SystemTime::now())
        .with_context(|| format!("set_modified {}", path.display()))?;
    Ok(())
}

fn parse_cargo_timings_html(path: &Path) -> Result<Vec<CrateTiming>> {
    let html = fs::read_to_string(path)?;
    let marker = "const UNIT_DATA = ";
    let start = html
        .find(marker)
        .context("UNIT_DATA not found in cargo-timing.html")?
        + marker.len();
    let rest = &html[start..];
    let end = rest
        .find(";\n")
        .or_else(|| rest.find(';'))
        .context("end of UNIT_DATA not found")?;
    let json_str = rest[..end].trim();
    let units: Vec<serde_json::Value> = serde_json::from_str(json_str)?;

    let mut out = Vec::new();
    for u in units {
        let name = u
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string();
        if !name.starts_with("fluent-") && name != "gpui-fluent-ui" {
            continue;
        }
        let version = u
            .get("version")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string();
        let mode = u
            .get("mode")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string();
        let duration_s = u.get("duration").and_then(|v| v.as_f64()).unwrap_or(0.0);
        let rmeta_time_s = u.get("rmeta_time").and_then(|v| v.as_f64());
        out.push(CrateTiming {
            name,
            version,
            mode,
            duration_s,
            rmeta_time_s,
        });
    }
    out.sort_by(|a, b| b.duration_s.total_cmp(&a.duration_s));
    Ok(out)
}

fn format_markdown(
    report: &SuiteReport,
    release_stats: &TimingStats,
    dev_inc_stats: &TimingStats,
    crate_timings: &[CrateTiming],
) -> String {
    let mut out = String::new();
    out.push_str("# Compile Suite\n\n");
    out.push_str(&format!(
        "- `CARGO_BUILD_JOBS`: `{}`\n\n",
        report.meta.cargo_build_jobs.as_deref().unwrap_or("default")
    ));
    out.push_str("| Scenario | Samples | Median | p90 | Min | Max |\n");
    out.push_str("| --- | ---: | ---: | ---: | ---: | ---: |\n");
    out.push_str(&format!(
        "| Clean release (`gpui-fluent-ui`, deps prebuilt) | {} | {:.2} s | {:.2} s | {:.2} s | {:.2} s |\n",
        release_stats.samples,
        release_stats.median,
        release_stats.p90,
        release_stats.min,
        release_stats.max
    ));
    out.push_str(&format!(
        "| Incremental dev (`fluent-components/src/lib.rs`) | {} | {:.2} s | {:.2} s | {:.2} s | {:.2} s |\n",
        dev_inc_stats.samples,
        dev_inc_stats.median,
        dev_inc_stats.p90,
        dev_inc_stats.min,
        dev_inc_stats.max
    ));

    if !crate_timings.is_empty() {
        out.push_str("\n## Per-Crate Release Timings (`cargo build --release --timings`)\n\n");
        out.push_str("| Crate | Mode | Duration | rmeta |\n");
        out.push_str("| --- | --- | ---: | ---: |\n");
        for ct in crate_timings {
            let rmeta = ct
                .rmeta_time_s
                .map(|r| format!("{r:.2} s"))
                .unwrap_or_else(|| "—".into());
            out.push_str(&format!(
                "| `{}` | {} | {:.2} s | {} |\n",
                ct.name, ct.mode, ct.duration_s, rmeta
            ));
        }
    }
    out
}
