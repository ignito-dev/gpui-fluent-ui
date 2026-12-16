//! Shared JSON report schema, summary statistics, and Markdown output helpers.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RunMeta {
    pub host: String,
    pub os: String,
    pub cpu: String,
    pub ram_bytes: u64,
    pub commit: String,
    pub dirty: bool,
    pub date_utc: String,
    pub rustc: String,
    pub cargo: String,
    pub cargo_build_jobs: Option<String>,
    pub release_profile: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MetricKind {
    Timing,
    Deterministic,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MetricRecord {
    pub name: String,
    pub unit: String,
    pub kind: MetricKind,
    pub value: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub p90: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max: Option<f64>,
    pub samples: usize,
    pub lower_is_better: bool,
}

impl MetricRecord {
    pub fn deterministic(name: impl Into<String>, unit: impl Into<String>, value: f64) -> Self {
        Self {
            name: name.into(),
            unit: unit.into(),
            kind: MetricKind::Deterministic,
            value,
            p90: None,
            min: None,
            max: None,
            samples: 1,
            lower_is_better: true,
        }
    }

    pub fn timing(name: impl Into<String>, unit: impl Into<String>, stats: &TimingStats) -> Self {
        Self {
            name: name.into(),
            unit: unit.into(),
            kind: MetricKind::Timing,
            value: stats.median,
            p90: Some(stats.p90),
            min: Some(stats.min),
            max: Some(stats.max),
            samples: stats.samples,
            lower_is_better: true,
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct TimingStats {
    pub samples: usize,
    pub median: f64,
    pub p90: f64,
    pub min: f64,
    pub max: f64,
    pub mean: f64,
}

impl TimingStats {
    pub fn from_samples(raw: &[f64]) -> Self {
        if raw.is_empty() {
            return Self::default();
        }
        let mut sorted = raw.to_vec();
        sorted.sort_by(|a, b| a.total_cmp(b));
        let n = sorted.len();
        let median = if n % 2 == 1 {
            sorted[n / 2]
        } else {
            (sorted[n / 2 - 1] + sorted[n / 2]) / 2.0
        };
        let p90 = percentile(&sorted, 0.90);
        let min = sorted[0];
        let max = sorted[n - 1];
        let mean = sorted.iter().sum::<f64>() / n as f64;
        Self {
            samples: n,
            median,
            p90,
            min,
            max,
            mean,
        }
    }
}

fn percentile(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    if sorted.len() == 1 {
        return sorted[0];
    }
    let idx = (p * (sorted.len() - 1) as f64).clamp(0.0, (sorted.len() - 1) as f64);
    let lo = idx.floor() as usize;
    let hi = idx.ceil() as usize;
    let frac = idx - lo as f64;
    sorted[lo] * (1.0 - frac) + sorted[hi] * frac
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SuiteReport {
    pub suite: String,
    pub meta: RunMeta,
    pub metrics: Vec<MetricRecord>,
    pub details: serde_json::Value,
}

/// Writes `target/bench/<suite>.json` and `target/bench/<suite>.md` under
/// `workspace_root`, returning both paths.
pub fn write_suite_output(
    workspace_root: &Path,
    report: &SuiteReport,
    markdown: &str,
) -> Result<(PathBuf, PathBuf)> {
    let dir = workspace_root.join("target").join("bench");
    fs::create_dir_all(&dir).with_context(|| format!("create {}", dir.display()))?;
    let json_path = dir.join(format!("{}.json", report.suite));
    let md_path = dir.join(format!("{}.md", report.suite));
    let json = serde_json::to_string_pretty(report)?;
    fs::write(&json_path, json).with_context(|| format!("write {}", json_path.display()))?;
    fs::write(&md_path, markdown).with_context(|| format!("write {}", md_path.display()))?;
    Ok((json_path, md_path))
}

pub fn fmt_bytes(bytes: u64) -> String {
    const KIB: f64 = 1024.0;
    const MIB: f64 = 1024.0 * 1024.0;
    let b = bytes as f64;
    if b >= MIB {
        format!("{:.2} MiB", b / MIB)
    } else if b >= KIB {
        format!("{:.1} KiB", b / KIB)
    } else {
        format!("{bytes} B")
    }
}

pub fn fmt_us(us: f64) -> String {
    if us >= 1_000_000.0 {
        format!("{:.2} s", us / 1_000_000.0)
    } else if us >= 1_000.0 {
        format!("{:.2} ms", us / 1_000.0)
    } else {
        format!("{:.1} us", us)
    }
}
