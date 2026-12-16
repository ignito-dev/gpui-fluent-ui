//! `compare` subcommand:
//! - `fluent-bench compare <old.json> <new.json>`: per-metric deltas flagging
//!   changes beyond noise.
//! - `fluent-bench compare <old_dir> <new_dir>`: compares every suite in the
//!   two directories and prints a side-by-side **Headless vs On-Screen** delta
//!   table flagging any headless-only win that did not hold on screen.
//! - `fluent-bench compare --modes <render.json> <onscreen.json>`: compares
//!   headless vs on-screen Metal results for the same run (ratio, allocs,
//!   scenario rank changes, and discrepancies beyond noise).

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::Path;

use anyhow::{Context, Result, bail};

use crate::report::{MetricKind, MetricRecord, SuiteReport, fmt_bytes, fmt_us};

pub fn run(old_path: &Path, new_path: &Path, threshold_pct: f64, modes: bool) -> Result<()> {
    if modes {
        return compare_modes(old_path, new_path, threshold_pct);
    }

    if old_path.is_dir() && new_path.is_dir() {
        return compare_dirs(old_path, new_path, threshold_pct);
    }

    if old_path.is_file() && new_path.is_file() {
        let old = load_report(old_path)?;
        let new = load_report(new_path)?;
        println!("{}", format_single_compare(&old, &new, threshold_pct));
        return Ok(());
    }

    bail!(
        "compare expects either two JSON files or two directories (got {} and {})",
        old_path.display(),
        new_path.display()
    )
}

fn load_report(path: &Path) -> Result<SuiteReport> {
    let text = fs::read_to_string(path).with_context(|| format!("read {}", path.display()))?;
    serde_json::from_str(&text).with_context(|| format!("parse {}", path.display()))
}

fn fmt_metric_value(val: f64, unit: &str) -> String {
    match unit {
        "bytes" => fmt_bytes(val.max(0.0).round() as u64),
        "us" => fmt_us(val),
        "ms" => format!("{val:.2} ms"),
        "s" => format!("{val:.2} s"),
        "allocs" | "count" | "lines" => format!("{:.0}", val.round()),
        _ => format!("{val:.2} {unit}"),
    }
}

fn classify_change(m: &MetricRecord, pct: f64, abs_delta: f64, threshold_pct: f64) -> &'static str {
    match m.kind {
        MetricKind::Deterministic => {
            if abs_delta.abs() < 0.5 {
                "unchanged"
            } else if (m.lower_is_better && abs_delta < 0.0)
                || (!m.lower_is_better && abs_delta > 0.0)
            {
                "IMPROVED"
            } else {
                "REGRESSED"
            }
        }
        MetricKind::Timing => {
            if pct.abs() < threshold_pct {
                "noise"
            } else if (m.lower_is_better && pct < 0.0) || (!m.lower_is_better && pct > 0.0) {
                "IMPROVED"
            } else {
                "REGRESSED"
            }
        }
    }
}

fn format_single_compare(old: &SuiteReport, new: &SuiteReport, threshold_pct: f64) -> String {
    let old_map: HashMap<&str, &MetricRecord> =
        old.metrics.iter().map(|m| (m.name.as_str(), m)).collect();

    let mut out = String::new();
    out.push_str(&format!(
        "# Compare `{}` ({} -> {}, noise threshold: {:.1}%)\n\n",
        new.suite, old.meta.commit, new.meta.commit, threshold_pct
    ));
    out.push_str("| Metric | Old | New | Delta | % | Status |\n");
    out.push_str("| --- | ---: | ---: | ---: | ---: | --- |\n");

    let mut improved = 0usize;
    let mut regressed = 0usize;

    for m_new in &new.metrics {
        let Some(m_old) = old_map.get(m_new.name.as_str()) else {
            continue;
        };
        let delta = m_new.value - m_old.value;
        let pct = if m_old.value.abs() > f64::EPSILON {
            (delta / m_old.value) * 100.0
        } else if delta.abs() > f64::EPSILON {
            100.0
        } else {
            0.0
        };
        let status = classify_change(m_new, pct, delta, threshold_pct);
        if status == "IMPROVED" {
            improved += 1;
        } else if status == "REGRESSED" {
            regressed += 1;
        }
        let sign = if delta >= 0.0 { "+" } else { "-" };
        out.push_str(&format!(
            "| `{}` | {} | {} | {}{} | {:+.1}% | {} |\n",
            m_new.name,
            fmt_metric_value(m_old.value, &m_old.unit),
            fmt_metric_value(m_new.value, &m_new.unit),
            sign,
            fmt_metric_value(delta.abs(), &m_new.unit),
            pct,
            status
        ));
    }

    out.push_str(&format!(
        "\nSummary: **{} improved**, **{} regressed** beyond noise.\n",
        improved, regressed
    ));
    out
}

/// Compares two benchmark directories (`old_dir` vs `new_dir`), printing a
/// paired **Headless vs On-Screen** column table for every shared scenario
/// whenever `render.json` and `onscreen.json` are present, plus individual
/// tables for `size`, `compile`, and `app`.
fn compare_dirs(old_dir: &Path, new_dir: &Path, threshold_pct: f64) -> Result<()> {
    let old_render = load_report(&old_dir.join("render.json")).ok();
    let new_render = load_report(&new_dir.join("render.json")).ok();
    let old_onscreen = load_report(&old_dir.join("onscreen.json")).ok();
    let new_onscreen = load_report(&new_dir.join("onscreen.json")).ok();

    if let (Some(or), Some(nr), Some(oo), Some(no)) =
        (&old_render, &new_render, &old_onscreen, &new_onscreen)
    {
        println!(
            "{}",
            format_paired_headless_onscreen_compare(or, nr, oo, no, threshold_pct)
        );
    } else if let (Some(or), Some(nr)) = (&old_render, &new_render) {
        println!("{}", format_single_compare(or, nr, threshold_pct));
    } else if let (Some(oo), Some(no)) = (&old_onscreen, &new_onscreen) {
        println!("{}", format_single_compare(oo, no, threshold_pct));
    }

    for suite in ["size", "compile", "app"] {
        let p_old = old_dir.join(format!("{suite}.json"));
        let p_new = new_dir.join(format!("{suite}.json"));
        if p_old.is_file() && p_new.is_file() {
            let old = load_report(&p_old)?;
            let new = load_report(&p_new)?;
            println!("{}", format_single_compare(&old, &new, threshold_pct));
        }
    }
    Ok(())
}

fn strip_suite_prefix<'a>(name: &'a str, prefix: &str) -> Option<&'a str> {
    name.strip_prefix(prefix)
}

fn map_by_key<'a>(rep: &'a SuiteReport, prefix: &str) -> BTreeMap<String, &'a MetricRecord> {
    rep.metrics
        .iter()
        .filter_map(|m| strip_suite_prefix(&m.name, prefix).map(|k| (k.to_string(), m)))
        .collect()
}

fn format_paired_headless_onscreen_compare(
    old_render: &SuiteReport,
    new_render: &SuiteReport,
    old_onscreen: &SuiteReport,
    new_onscreen: &SuiteReport,
    threshold_pct: f64,
) -> String {
    let or_map = map_by_key(old_render, "render/");
    let nr_map = map_by_key(new_render, "render/");
    let oo_map = map_by_key(old_onscreen, "onscreen/");
    let no_map = map_by_key(new_onscreen, "onscreen/");

    let mut out = String::new();
    out.push_str(&format!(
        "# Paired Headless vs On-Screen Compare ({} -> {}, noise: {:.1}%)\n\n",
        old_render.meta.commit, new_render.meta.commit, threshold_pct
    ));
    out.push_str(
        "| Metric | Headless Old -> New (% / status) | On-Screen Old -> New (% / status) | Verdict |\n",
    );
    out.push_str("| --- | --- | --- | --- |\n");

    let mut keys: Vec<String> = nr_map.keys().cloned().collect();
    keys.sort();

    for key in keys {
        if !key.ends_with("/total_us") && !key.ends_with("/allocs") && !key.ends_with("_us") {
            continue;
        }
        let h_cell = match (or_map.get(&key), nr_map.get(&key)) {
            (Some(o), Some(n)) => {
                let d = n.value - o.value;
                let pct = if o.value.abs() > f64::EPSILON {
                    (d / o.value) * 100.0
                } else {
                    0.0
                };
                let st = classify_change(n, pct, d, threshold_pct);
                (
                    format!(
                        "{} -> {} ({:+.1}%, {})",
                        fmt_metric_value(o.value, &o.unit),
                        fmt_metric_value(n.value, &n.unit),
                        pct,
                        st
                    ),
                    Some(st),
                )
            }
            _ => ("—".into(), None),
        };
        let os_cell = match (oo_map.get(&key), no_map.get(&key)) {
            (Some(o), Some(n)) => {
                let d = n.value - o.value;
                let pct = if o.value.abs() > f64::EPSILON {
                    (d / o.value) * 100.0
                } else {
                    0.0
                };
                let st = classify_change(n, pct, d, threshold_pct);
                (
                    format!(
                        "{} -> {} ({:+.1}%, {})",
                        fmt_metric_value(o.value, &o.unit),
                        fmt_metric_value(n.value, &n.unit),
                        pct,
                        st
                    ),
                    Some(st),
                )
            }
            _ => ("—".into(), None),
        };
        let verdict = match (h_cell.1, os_cell.1) {
            (Some("IMPROVED"), Some("IMPROVED")) => "WIN (held on screen)",
            (Some("IMPROVED"), Some("noise" | "unchanged")) => "HEADLESS-ONLY (unclaimed)",
            (Some("IMPROVED"), Some("REGRESSED")) => "DISAGREE (regressed on screen!)",
            (Some("REGRESSED"), Some("REGRESSED")) => "REGRESSION",
            (_, Some("REGRESSED")) => "ON-SCREEN REGRESSION",
            (_, Some("IMPROVED")) => "ON-SCREEN WIN",
            _ => "no change",
        };
        out.push_str(&format!(
            "| `{key}` | {} | {} | {verdict} |\n",
            h_cell.0, os_cell.0
        ));
    }

    out
}

/// Compares headless `render.json` vs on-screen `onscreen.json` for the same
/// commit, printing ratios, allocation deltas, scenario rank shifts, and
/// flagging every discrepancy beyond `threshold_pct`.
fn compare_modes(render_path: &Path, onscreen_path: &Path, threshold_pct: f64) -> Result<()> {
    let render = load_report(render_path)?;
    let onscreen = load_report(onscreen_path)?;

    let r_totals: BTreeMap<String, f64> = render
        .metrics
        .iter()
        .filter_map(|m| {
            m.name
                .strip_prefix("render/")
                .and_then(|s| s.strip_suffix("/total_us"))
                .map(|k| (k.to_string(), m.value))
        })
        .collect();
    let o_totals: BTreeMap<String, f64> = onscreen
        .metrics
        .iter()
        .filter_map(|m| {
            m.name
                .strip_prefix("onscreen/")
                .and_then(|s| s.strip_suffix("/total_us"))
                .map(|k| (k.to_string(), m.value))
        })
        .collect();
    let r_allocs: BTreeMap<String, f64> = render
        .metrics
        .iter()
        .filter_map(|m| {
            m.name
                .strip_prefix("render/")
                .and_then(|s| s.strip_suffix("/allocs"))
                .map(|k| (k.to_string(), m.value))
        })
        .collect();
    let o_allocs: BTreeMap<String, f64> = onscreen
        .metrics
        .iter()
        .filter_map(|m| {
            m.name
                .strip_prefix("onscreen/")
                .and_then(|s| s.strip_suffix("/allocs"))
                .map(|k| (k.to_string(), m.value))
        })
        .collect();

    // Compute slowest-first ranks among shared scenarios (excluding gallery_first
    // to keep steady-state + core comparisons clear).
    let shared: Vec<String> = r_totals
        .keys()
        .filter(|k| o_totals.contains_key(*k) && !k.ends_with("/first_frame"))
        .cloned()
        .collect();

    let mut r_ranked = shared.clone();
    r_ranked.sort_by(|a, b| r_totals[b].total_cmp(&r_totals[a]));
    let r_rank: HashMap<&str, usize> = r_ranked
        .iter()
        .enumerate()
        .map(|(i, k)| (k.as_str(), i + 1))
        .collect();

    let mut o_ranked = shared.clone();
    o_ranked.sort_by(|a, b| o_totals[b].total_cmp(&o_totals[a]));
    let o_rank: HashMap<&str, usize> = o_ranked
        .iter()
        .enumerate()
        .map(|(i, k)| (k.as_str(), i + 1))
        .collect();

    let mut out = String::new();
    out.push_str(&format!(
        "# Headless vs On-Screen Metal Comparison (commit `{}`, threshold: {:.1}%)\n\n",
        render.meta.commit, threshold_pct
    ));
    out.push_str("| Scenario | Headless | On-Screen | Ratio (OS/HL) | HL Allocs | OS Allocs | Rank HL -> OS | Flag |\n");
    out.push_str("| --- | ---: | ---: | ---: | ---: | ---: | --- | --- |\n");

    for k in &o_ranked {
        let h = r_totals[k];
        let o = o_totals[k];
        let ratio = if h > 0.0 { o / h } else { 0.0 };
        let ha = r_allocs.get(k).copied().unwrap_or(0.0);
        let oa = o_allocs.get(k).copied().unwrap_or(0.0);
        let rh = r_rank[k.as_str()];
        let ro = o_rank[k.as_str()];
        let rank_shift = (ro as isize - rh as isize).abs();
        let time_pct_diff = if h > 0.0 {
            ((o - h) / h).abs() * 100.0
        } else {
            0.0
        };
        let alloc_pct_diff = if ha > 0.0 {
            ((oa - ha) / ha).abs() * 100.0
        } else {
            0.0
        };
        let mut flags = Vec::new();
        if time_pct_diff > threshold_pct {
            flags.push(format!("time {:.1}x", ratio));
        }
        if alloc_pct_diff > threshold_pct {
            flags.push(format!("allocs {:+.0}%", ((oa - ha) / ha.max(1.0)) * 100.0));
        }
        if rank_shift >= 5 {
            flags.push(format!("rank {rh}->{ro}"));
        }
        let flag_str = if flags.is_empty() {
            "agree".to_string()
        } else {
            flags.join(", ")
        };
        out.push_str(&format!(
            "| `{k}` | {} | {} | {:.2}x | {:.0} | {:.0} | #{rh} -> #{ro} | {flag_str} |\n",
            fmt_us(h),
            fmt_us(o),
            ratio,
            ha,
            oa
        ));
    }

    println!("{out}");
    Ok(())
}
