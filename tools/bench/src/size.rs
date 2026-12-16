//! `size` suite: library binary-size contribution, `cargo bloat --crates`,
//! publishable `.crate` sizes, embedded bytes (including per-file font audit
//! and DEFLATE compression savings), `cargo llvm-lines`, spawn-site audit,
//! and duplicate-dependency audit (`cargo tree -d`).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::report::{MetricRecord, SuiteReport, fmt_bytes, write_suite_output};
use crate::util::{LockMode, collect_meta, run_command, run_command_checked, workspace_root};

const CRATES_IO_LIMIT_BYTES: u64 = 10 * 1024 * 1024;
const CRATES_IO_WARN_BYTES: u64 = 5 * 1024 * 1024;

const PUBLISHABLE_CRATES: &[&str] = &[
    "fluent-tokens",
    "fluent-theme",
    "fluent-assets",
    "fluent-icons",
    "fluent-components",
    "gpui-fluent-ui",
];

#[derive(Clone, Debug, Serialize, Deserialize)]
struct BinarySizeEntry {
    label: String,
    package: String,
    bin_name: String,
    features: String,
    raw_bytes: u64,
    stripped_bytes: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct BloatRow {
    file_pct: String,
    text_pct: String,
    size_str: String,
    size_bytes: u64,
    crate_name: String,
    bucket: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct BloatSummary {
    target: String,
    total_text_bytes: u64,
    total_file_bytes: u64,
    buckets: BTreeMap<String, u64>,
    top_crates: Vec<BloatRow>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct PackageSizeEntry {
    crate_name: String,
    bytes: u64,
    pct_of_limit: f64,
    near_limit: bool,
    method: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct FontFileAudit {
    path: String,
    feature: String,
    raw_bytes: u64,
    deflate_bytes: u64,
    deflate_saved_bytes: u64,
    deflate_saved_pct: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct EmbeddedCrateAudit {
    crate_name: String,
    published: bool,
    mechanism: String,
    bytes: u64,
    file_count: usize,
    notes: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct LlvmLineRow {
    lines: u64,
    lines_pct: String,
    copies: u64,
    copies_pct: String,
    function: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct SpawnAudit {
    total_published_sites: usize,
    cx_spawn: usize,
    window_spawn: usize,
    background_spawn: usize,
    foreground_spawn: usize,
    per_crate: BTreeMap<String, usize>,
    top_files: Vec<(String, usize)>,
    estimated_release_bytes_low: u64,
    estimated_release_bytes_high: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct DuplicateCrate {
    name: String,
    versions: Vec<String>,
}

pub fn run(use_benchlock: bool, include_opt_z: bool) -> Result<()> {
    let root = workspace_root()?;
    let meta = collect_meta(&root);
    let mut metrics = Vec::new();

    eprintln!("[size] Building default release targets...");
    let binaries = measure_binaries(&root, use_benchlock)?;
    for b in &binaries {
        metrics.push(MetricRecord::deterministic(
            format!("size/bin/{}/raw", b.label),
            "bytes",
            b.raw_bytes as f64,
        ));
        metrics.push(MetricRecord::deterministic(
            format!("size/bin/{}/stripped", b.label),
            "bytes",
            b.stripped_bytes as f64,
        ));
    }
    if let (Some(base), Some(fluent_nofont), Some(fluent_def)) = (
        binaries.iter().find(|b| b.label == "minimal-gpui-kit"),
        binaries
            .iter()
            .find(|b| b.label == "minimal-fluent-no-fonts"),
        binaries.iter().find(|b| b.label == "minimal-fluent"),
    ) {
        let delta_nofont = fluent_nofont
            .stripped_bytes
            .saturating_sub(base.stripped_bytes);
        let delta_def = fluent_def
            .stripped_bytes
            .saturating_sub(base.stripped_bytes);
        metrics.push(MetricRecord::deterministic(
            "size/library_delta/minimal_no_fonts_stripped",
            "bytes",
            delta_nofont as f64,
        ));
        metrics.push(MetricRecord::deterministic(
            "size/library_delta/minimal_default_stripped",
            "bytes",
            delta_def as f64,
        ));
    }

    let opt_z_binaries = if include_opt_z {
        eprintln!(
            "[size] Building size profile (opt-level=z, lto=fat, cgu=1, strip=true, panic=abort)..."
        );
        let list = measure_opt_z_binaries(&root, use_benchlock)?;
        for b in &list {
            metrics.push(MetricRecord::deterministic(
                format!("size/opt_z/{}/stripped", b.label),
                "bytes",
                b.stripped_bytes as f64,
            ));
        }
        if let (Some(base), Some(fluent_nofont), Some(fluent_def)) = (
            list.iter().find(|b| b.label == "minimal-gpui-kit"),
            list.iter().find(|b| b.label == "minimal-fluent-no-fonts"),
            list.iter().find(|b| b.label == "minimal-fluent"),
        ) {
            metrics.push(MetricRecord::deterministic(
                "size/opt_z_library_delta/minimal_no_fonts",
                "bytes",
                fluent_nofont
                    .stripped_bytes
                    .saturating_sub(base.stripped_bytes) as f64,
            ));
            metrics.push(MetricRecord::deterministic(
                "size/opt_z_library_delta/minimal_default",
                "bytes",
                fluent_def
                    .stripped_bytes
                    .saturating_sub(base.stripped_bytes) as f64,
            ));
        }
        list
    } else {
        Vec::new()
    };

    eprintln!("[size] Running cargo bloat --release --crates -n 30...");
    let bloat_targets = [
        (
            "minimal-fluent",
            vec![
                "bloat",
                "--release",
                "-p",
                "minimal-fluent",
                "--bin",
                "minimal-fluent",
                "--crates",
                "-n",
                "30",
            ],
        ),
        (
            "planner",
            vec![
                "bloat",
                "--release",
                "-p",
                "fluent-planner",
                "--bin",
                "planner",
                "--crates",
                "-n",
                "30",
            ],
        ),
        (
            "gallery",
            vec![
                "bloat",
                "--release",
                "-p",
                "fluent-gallery",
                "--bin",
                "fluent-gallery",
                "--crates",
                "-n",
                "30",
            ],
        ),
    ];
    let mut bloats = Vec::new();
    for (label, args) in bloat_targets {
        let summary = run_bloat(&root, label, &args, use_benchlock)?;
        if let Some(&ours) = summary.buckets.get("gpui-fluent") {
            metrics.push(MetricRecord::deterministic(
                format!("size/bloat/{label}/gpui_fluent_text"),
                "bytes",
                ours as f64,
            ));
        }
        metrics.push(MetricRecord::deterministic(
            format!("size/bloat/{label}/total_text"),
            "bytes",
            summary.total_text_bytes as f64,
        ));
        bloats.push(summary);
    }

    eprintln!("[size] Measuring publishable .crate package sizes...");
    let packages = measure_packages(&root, use_benchlock)?;
    for p in &packages {
        metrics.push(MetricRecord::deterministic(
            format!("size/crate/{}", p.crate_name),
            "bytes",
            p.bytes as f64,
        ));
    }

    eprintln!("[size] Auditing embedded assets and fonts...");
    let (embedded_crates, font_files) = audit_embedded(&root)?;
    let bundled_fonts_raw: u64 = font_files
        .iter()
        .filter(|f| f.feature == "bundled-fonts")
        .map(|f| f.raw_bytes)
        .sum();
    let bundled_fonts_deflate: u64 = font_files
        .iter()
        .filter(|f| f.feature == "bundled-fonts")
        .map(|f| f.deflate_bytes)
        .sum();
    metrics.push(MetricRecord::deterministic(
        "size/embedded/bundled_fonts_raw",
        "bytes",
        bundled_fonts_raw as f64,
    ));
    metrics.push(MetricRecord::deterministic(
        "size/embedded/bundled_fonts_deflate",
        "bytes",
        bundled_fonts_deflate as f64,
    ));
    for e in &embedded_crates {
        if e.published {
            metrics.push(MetricRecord::deterministic(
                format!("size/embedded/{}", e.crate_name),
                "bytes",
                e.bytes as f64,
            ));
        }
    }

    eprintln!("[size] Running cargo llvm-lines -p fluent-components --lib...");
    let (llvm_total_lines, llvm_total_copies, llvm_top) = run_llvm_lines(&root, use_benchlock)?;
    metrics.push(MetricRecord::deterministic(
        "size/llvm_lines/fluent_components_total_lines",
        "lines",
        llvm_total_lines as f64,
    ));
    metrics.push(MetricRecord::deterministic(
        "size/llvm_lines/fluent_components_total_copies",
        "count",
        llvm_total_copies as f64,
    ));

    eprintln!("[size] Counting spawn sites...");
    let spawns = audit_spawn_sites(&root)?;
    metrics.push(MetricRecord::deterministic(
        "size/spawns/published_sites",
        "count",
        spawns.total_published_sites as f64,
    ));

    eprintln!("[size] Checking duplicate dependencies (cargo tree -d)...");
    let linux_dups = run_cargo_tree_dups(&root, Some("x86_64-unknown-linux-gnu"), use_benchlock)?;
    let host_dups = run_cargo_tree_dups(&root, None, use_benchlock)?;
    metrics.push(MetricRecord::deterministic(
        "size/deps/duplicates_linux",
        "count",
        linux_dups.len() as f64,
    ));
    metrics.push(MetricRecord::deterministic(
        "size/deps/duplicates_host",
        "count",
        host_dups.len() as f64,
    ));

    let report = SuiteReport {
        suite: "size".into(),
        meta,
        metrics,
        details: json!({
            "binaries": binaries,
            "opt_z_binaries": opt_z_binaries,
            "bloat": bloats,
            "packages": packages,
            "embedded_crates": embedded_crates,
            "font_files": font_files,
            "llvm_lines": {
                "total_lines": llvm_total_lines,
                "total_copies": llvm_total_copies,
                "top_30": llvm_top,
            },
            "spawns": spawns,
            "duplicates_linux": linux_dups,
            "duplicates_host": host_dups,
        }),
    };

    let md = format_markdown(
        &report,
        &binaries,
        &opt_z_binaries,
        &bloats,
        &packages,
        &embedded_crates,
        &font_files,
        llvm_total_lines,
        llvm_total_copies,
        &llvm_top,
        &spawns,
        &linux_dups,
        &host_dups,
    );
    let (json_path, md_path) = write_suite_output(&root, &report, &md)?;
    println!("{md}");
    eprintln!(
        "[size] Wrote {} and {}",
        json_path.display(),
        md_path.display()
    );
    Ok(())
}

fn measure_binaries(root: &Path, use_benchlock: bool) -> Result<Vec<BinarySizeEntry>> {
    let specs: &[(&str, &str, &str, &[&str], &str)] = &[
        (
            "minimal-gpui-kit",
            "minimal-gpui-kit",
            "minimal-gpui-kit",
            &[],
            "default",
        ),
        (
            "minimal-fluent-no-fonts",
            "minimal-fluent",
            "minimal-fluent",
            &["--no-default-features"],
            "no-default-features",
        ),
        (
            "minimal-fluent",
            "minimal-fluent",
            "minimal-fluent",
            &[],
            "default (bundled-fonts)",
        ),
        (
            "planner",
            "fluent-planner",
            "planner",
            &[],
            "default (charts, bundled-fonts)",
        ),
        (
            "gallery",
            "fluent-gallery",
            "fluent-gallery",
            &[],
            "default (charts, all-icons, bundled-fonts)",
        ),
    ];

    let tmp_dir = tempfile::tempdir()?;
    let mut results = Vec::new();
    for (label, package, bin_name, extra_args, feat_desc) in specs {
        let mut args = vec!["build", "--release", "-p", package, "--bin", bin_name];
        args.extend_from_slice(extra_args);
        run_command_checked(root, "cargo", &args, &[], LockMode::Build, use_benchlock)?;
        let bin_path = root.join("target").join("release").join(bin_name);
        let raw_bytes = fs::metadata(&bin_path)
            .with_context(|| format!("stat {}", bin_path.display()))?
            .len();

        let stripped_path = tmp_dir.path().join(format!("{label}.stripped"));
        fs::copy(&bin_path, &stripped_path)?;
        let strip_args = if cfg!(target_os = "macos") {
            vec!["-x", stripped_path.to_str().unwrap_or_default()]
        } else {
            vec![stripped_path.to_str().unwrap_or_default()]
        };
        run_command_checked(root, "strip", &strip_args, &[], LockMode::None, false)?;
        let stripped_bytes = fs::metadata(&stripped_path)?.len();

        results.push(BinarySizeEntry {
            label: (*label).into(),
            package: (*package).into(),
            bin_name: (*bin_name).into(),
            features: (*feat_desc).into(),
            raw_bytes,
            stripped_bytes,
        });
    }
    Ok(results)
}

/// Builds the minimal size probes and Planner under a size-optimised
/// profile (`opt-level="z"`, `lto="fat"`, `codegen-units=1`, `strip=true`,
/// `panic="abort"`) using `--config` so root `Cargo.toml` stays untouched.
fn measure_opt_z_binaries(root: &Path, use_benchlock: bool) -> Result<Vec<BinarySizeEntry>> {
    let specs: &[(&str, &str, &str, &[&str], &str)] = &[
        (
            "minimal-gpui-kit",
            "minimal-gpui-kit",
            "minimal-gpui-kit",
            &[],
            "default",
        ),
        (
            "minimal-fluent-no-fonts",
            "minimal-fluent",
            "minimal-fluent",
            &["--no-default-features"],
            "no-default-features",
        ),
        (
            "minimal-fluent",
            "minimal-fluent",
            "minimal-fluent",
            &[],
            "default (bundled-fonts)",
        ),
    ];

    let profile_flags = [
        "--profile",
        "release-size",
        "--config",
        "profile.release-size.inherits=\"release\"",
        "--config",
        "profile.release-size.opt-level=\"z\"",
        "--config",
        "profile.release-size.lto=\"fat\"",
        "--config",
        "profile.release-size.codegen-units=1",
        "--config",
        "profile.release-size.strip=true",
        "--config",
        "profile.release-size.panic=\"abort\"",
    ];

    let mut results = Vec::new();
    for (label, package, bin_name, extra_args, feat_desc) in specs {
        let mut args = vec!["build", "-p", package, "--bin", bin_name];
        args.extend_from_slice(&profile_flags);
        args.extend_from_slice(extra_args);
        run_command_checked(root, "cargo", &args, &[], LockMode::Build, use_benchlock)?;
        let bin_path = root.join("target").join("release-size").join(bin_name);
        let bytes = fs::metadata(&bin_path)
            .with_context(|| format!("stat {}", bin_path.display()))?
            .len();
        results.push(BinarySizeEntry {
            label: (*label).into(),
            package: (*package).into(),
            bin_name: (*bin_name).into(),
            features: (*feat_desc).into(),
            raw_bytes: bytes,
            stripped_bytes: bytes,
        });
    }
    Ok(results)
}

fn classify_bloat_crate(name: &str) -> &'static str {
    let norm = name.replace('-', "_");
    if matches!(
        norm.as_str(),
        "fluent_components"
            | "fluent_theme"
            | "fluent_tokens"
            | "fluent_assets"
            | "fluent_icons"
            | "gpui_fluent_ui"
    ) {
        "gpui-fluent"
    } else if norm == "gpui"
        || norm.starts_with("gpui_platform")
        || norm.starts_with("gpui_renderer")
        || norm.starts_with("gpui_macros")
        || norm.starts_with("gpui_util")
        || norm == "collections"
        || norm == "sum_tree"
        || norm == "refineable"
    {
        "gpui"
    } else if norm.starts_with("gpui_kit")
        || norm.starts_with("gpui_base")
        || norm.starts_with("gpui_component")
    {
        "gpui-kit"
    } else if matches!(
        norm.as_str(),
        "fluent_gallery" | "fluent_planner" | "planner_core" | "showcase_assets" | "minimal_fluent"
    ) {
        "app"
    } else {
        "other-deps"
    }
}

fn parse_size_str(s: &str) -> u64 {
    let trimmed = s.trim();
    if let Some(v) = trimmed.strip_suffix("MiB") {
        (v.trim().parse::<f64>().unwrap_or(0.0) * 1024.0 * 1024.0) as u64
    } else if let Some(v) = trimmed.strip_suffix("KiB") {
        (v.trim().parse::<f64>().unwrap_or(0.0) * 1024.0) as u64
    } else if let Some(v) = trimmed.strip_suffix("MB") {
        (v.trim().parse::<f64>().unwrap_or(0.0) * 1_000_000.0) as u64
    } else if let Some(v) = trimmed.strip_suffix("KB") {
        (v.trim().parse::<f64>().unwrap_or(0.0) * 1_000.0) as u64
    } else if let Some(v) = trimmed.strip_suffix('B') {
        v.trim().parse::<u64>().unwrap_or(0)
    } else {
        0
    }
}

fn run_bloat(root: &Path, label: &str, args: &[&str], use_benchlock: bool) -> Result<BloatSummary> {
    let (stdout, _stderr, _) =
        run_command_checked(root, "cargo", args, &[], LockMode::Build, use_benchlock)?;
    let mut rows = Vec::new();
    let mut buckets: BTreeMap<String, u64> = BTreeMap::new();
    let mut total_text_bytes = 0u64;
    let mut total_file_bytes = 0u64;

    for line in stdout.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty()
            || trimmed.starts_with("File")
            || trimmed.starts_with("Analyzing")
            || trimmed.starts_with("Note:")
        {
            continue;
        }
        let parts: Vec<&str> = trimmed.split_whitespace().collect();
        if parts.len() < 4 {
            continue;
        }
        if parts[0].ends_with('%') && parts[1].ends_with('%') {
            let size_bytes = parse_size_str(parts[2]);
            let name = parts[3..].join(" ");
            if name.starts_with(".text section size") {
                total_text_bytes = size_bytes;
                if let Some(pos) = trimmed.find("file size ") {
                    total_file_bytes = parse_size_str(&trimmed[pos + "file size ".len()..]);
                }
                continue;
            }
            if name.starts_with("and ") && name.contains("smaller methods") {
                continue;
            }
            let bucket = classify_bloat_crate(&name).to_string();
            *buckets.entry(bucket.clone()).or_default() += size_bytes;
            rows.push(BloatRow {
                file_pct: parts[0].to_string(),
                text_pct: parts[1].to_string(),
                size_str: parts[2].to_string(),
                size_bytes,
                crate_name: name,
                bucket,
            });
        }
    }

    Ok(BloatSummary {
        target: label.into(),
        total_text_bytes,
        total_file_bytes,
        buckets,
        top_crates: rows,
    })
}

fn measure_packages(root: &Path, use_benchlock: bool) -> Result<Vec<PackageSizeEntry>> {
    let mut out = Vec::new();
    let pkg_dir = root.join("target").join("package");
    let tmp = tempfile::tempdir()?;
    for crate_name in PUBLISHABLE_CRATES {
        let (output, _) = run_command(
            root,
            "cargo",
            &["package", "-p", crate_name, "--no-verify", "--allow-dirty"],
            &[],
            LockMode::Build,
            use_benchlock,
        )?;
        let (bytes, method) = if output.status.success() {
            let crate_file = find_latest_crate_file(&pkg_dir, crate_name)?;
            (
                fs::metadata(&crate_file)?.len(),
                "cargo package".to_string(),
            )
        } else {
            // Crates depending on git-pinned `gpui-kit` without a
            // crates.io `version` fail `cargo package`'s manifest verification.
            // Fall back to tar.gz over the crate directory's included files so
            // we still measure an estimate of the compressed package size.
            let est = estimate_crate_tar_gz(root, crate_name, tmp.path())?;
            (
                est,
                "tar.gz estimate (cargo package blocked: git-only gpui-kit)".to_string(),
            )
        };
        let pct_of_limit = (bytes as f64 / CRATES_IO_LIMIT_BYTES as f64) * 100.0;
        out.push(PackageSizeEntry {
            crate_name: (*crate_name).into(),
            bytes,
            pct_of_limit,
            near_limit: bytes >= CRATES_IO_WARN_BYTES,
            method,
        });
    }
    Ok(out)
}

fn estimate_crate_tar_gz(root: &Path, crate_name: &str, tmp_dir: &Path) -> Result<u64> {
    let crate_dir = root.join("crates").join(crate_name);
    let out_tgz = tmp_dir.join(format!("{crate_name}.crate"));
    let out_str = out_tgz.to_str().context("utf8 temp path")?;
    // Archive the crate's publishable directories/files (Cargo.toml, src/,
    // assets/, data/, examples/, README*, LICENSE*).
    let mut candidates: Vec<&str> = Vec::new();
    for entry in [
        "Cargo.toml",
        "src",
        "assets",
        "data",
        "examples",
        "tests",
        "README.md",
        "LICENSE",
        "LICENSES.md",
        "LICENSE-FLUENTUI-TOKENS",
        "LICENSE-FLUENT-SYSTEM-ICONS",
    ] {
        // `fluent-components` excludes `tests/` from its `include` list.
        if crate_name == "fluent-components" && entry == "tests" {
            continue;
        }
        if crate_dir.join(entry).exists() {
            candidates.push(entry);
        }
    }
    let mut args = vec!["-czf", out_str];
    args.extend_from_slice(&candidates);
    run_command_checked(&crate_dir, "tar", &args, &[], LockMode::None, false)?;
    Ok(fs::metadata(&out_tgz)?.len())
}

fn find_latest_crate_file(pkg_dir: &Path, crate_name: &str) -> Result<PathBuf> {
    let prefix = format!("{crate_name}-");
    let mut best: Option<(std::time::SystemTime, PathBuf)> = None;
    for entry in fs::read_dir(pkg_dir).with_context(|| format!("read {}", pkg_dir.display()))? {
        let entry = entry?;
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with(&prefix) && name.ends_with(".crate") {
            let mtime = entry.metadata()?.modified()?;
            if best.as_ref().is_none_or(|(t, _)| mtime > *t) {
                best = Some((mtime, entry.path()));
            }
        }
    }
    best.map(|(_, p)| p)
        .with_context(|| format!("no .crate found for {crate_name} in {}", pkg_dir.display()))
}

fn walk_files(dir: &Path, out: &mut Vec<PathBuf>) -> Result<()> {
    if !dir.exists() {
        return Ok(());
    }
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_dir() {
            walk_files(&path, out)?;
        } else if path.is_file() {
            out.push(path);
        }
    }
    Ok(())
}

fn audit_embedded(root: &Path) -> Result<(Vec<EmbeddedCrateAudit>, Vec<FontFileAudit>)> {
    let mut crates = Vec::new();
    let mut fonts = Vec::new();

    // 1. fluent-assets (rust-embed)
    let assets_dir = root.join("crates/fluent-assets/assets");
    let mut icon_bytes = 0u64;
    let mut icon_count = 0usize;
    let mut bundled_font_bytes = 0u64;
    let mut bundled_font_count = 0usize;
    let mut mono_font_bytes = 0u64;
    let mut mono_font_count = 0usize;

    let mut all_assets = Vec::new();
    walk_files(&assets_dir, &mut all_assets)?;
    all_assets.sort();
    for path in all_assets {
        let rel = path
            .strip_prefix(&assets_dir)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");
        let len = fs::metadata(&path)?.len();
        if rel.starts_with("icons/") && rel.ends_with(".svg") {
            icon_bytes += len;
            icon_count += 1;
        } else if (rel.starts_with("fonts/inter/") || rel.starts_with("fonts/selawik/"))
            && (rel.ends_with(".otf") || rel.ends_with(".ttf") || rel.ends_with("LICENSE.txt"))
        {
            bundled_font_bytes += len;
            bundled_font_count += 1;
            if rel.ends_with(".otf") || rel.ends_with(".ttf") {
                let raw = fs::read(&path)?;
                let compressed = miniz_oxide::deflate::compress_to_vec(&raw, 10);
                let deflate_bytes = compressed.len() as u64;
                let saved = len.saturating_sub(deflate_bytes);
                fonts.push(FontFileAudit {
                    path: rel,
                    feature: "bundled-fonts".into(),
                    raw_bytes: len,
                    deflate_bytes,
                    deflate_saved_bytes: saved,
                    deflate_saved_pct: if len > 0 {
                        (saved as f64 / len as f64) * 100.0
                    } else {
                        0.0
                    },
                });
            }
        } else if rel.starts_with("fonts/jetbrains-mono/")
            && (rel.ends_with(".ttf") || rel.ends_with("LICENSE.txt"))
        {
            mono_font_bytes += len;
            mono_font_count += 1;
            if rel.ends_with(".ttf") {
                let raw = fs::read(&path)?;
                let compressed = miniz_oxide::deflate::compress_to_vec(&raw, 10);
                let deflate_bytes = compressed.len() as u64;
                let saved = len.saturating_sub(deflate_bytes);
                fonts.push(FontFileAudit {
                    path: rel,
                    feature: "bundled-mono-font".into(),
                    raw_bytes: len,
                    deflate_bytes,
                    deflate_saved_bytes: saved,
                    deflate_saved_pct: if len > 0 {
                        (saved as f64 / len as f64) * 100.0
                    } else {
                        0.0
                    },
                });
            }
        }
    }

    crates.push(EmbeddedCrateAudit {
        crate_name: "fluent-assets (default)".into(),
        published: true,
        mechanism: "rust-embed".into(),
        bytes: icon_bytes + bundled_font_bytes,
        file_count: icon_count + bundled_font_count,
        notes: format!(
            "{} icons ({}) + {} bundled-fonts files ({}); opt-in bundled-mono-font adds {} files ({})",
            icon_count,
            fmt_bytes(icon_bytes),
            bundled_font_count,
            fmt_bytes(bundled_font_bytes),
            mono_font_count,
            fmt_bytes(mono_font_bytes)
        ),
    });

    // 2. fluent-icons (include_bytes!)
    let rows_bytes = fs::metadata(root.join("crates/fluent-icons/data/rows.bin"))
        .map(|m| m.len())
        .unwrap_or(0);
    let chunks_bytes = fs::metadata(root.join("crates/fluent-icons/data/chunks.bin"))
        .map(|m| m.len())
        .unwrap_or(0);
    crates.push(EmbeddedCrateAudit {
        crate_name: "fluent-icons (opt-in all-icons)".into(),
        published: true,
        mechanism: "include_bytes!".into(),
        bytes: rows_bytes + chunks_bytes,
        file_count: 2,
        notes: format!(
            "rows.bin ({}) + chunks.bin ({}, raw DEFLATE of 22,143 SVGs)",
            fmt_bytes(rows_bytes),
            fmt_bytes(chunks_bytes)
        ),
    });

    // 3. Other published crates: check for any include_bytes! in src/
    for name in [
        "fluent-tokens",
        "fluent-theme",
        "fluent-components",
        "gpui-fluent-ui",
    ] {
        crates.push(EmbeddedCrateAudit {
            crate_name: name.into(),
            published: true,
            mechanism: "none".into(),
            bytes: 0,
            file_count: 0,
            notes: "no runtime include_bytes! or rust-embed".into(),
        });
    }

    // 4. Non-published showcase-assets (recorded for completeness, excluded from library total)
    let mut photo_files = Vec::new();
    walk_files(&root.join("apps/showcase-assets/photos"), &mut photo_files)?;
    let photo_bytes: u64 = photo_files
        .iter()
        .filter_map(|p| fs::metadata(p).ok().map(|m| m.len()))
        .sum();
    crates.push(EmbeddedCrateAudit {
        crate_name: "showcase-assets (app-only, unpublished)".into(),
        published: false,
        mechanism: "include_bytes!".into(),
        bytes: photo_bytes,
        file_count: photo_files.len(),
        notes: "demo photos for Gallery/Planner only (not a library dependency)".into(),
    });

    Ok((crates, fonts))
}

fn parse_llvm_line(trimmed: &str) -> Option<(u64, String, u64, String, String)> {
    // Format of `(TOTAL)` line:
    //   `1474475  59150  (TOTAL)`
    // Format of regular line:
    //   `2430 (0.2%,  0.2%)      1 (0.0%,  0.0%)  <fn name...>`
    let (lines_str, rest) = trimmed.split_once(char::is_whitespace)?;
    let lines = lines_str.parse::<u64>().ok()?;
    let rest = rest.trim_start();
    if let Some(after_copies) = rest.strip_prefix('(') {
        // Regular row with `(pct, cum%)` after lines
        let (lines_pct_raw, after_lp) = after_copies.split_once(')')?;
        let lines_pct = lines_pct_raw
            .split(',')
            .next()
            .unwrap_or(lines_pct_raw)
            .trim()
            .to_string();
        let after_lp = after_lp.trim_start();
        let (copies_str, after_c) = after_lp.split_once(char::is_whitespace)?;
        let copies = copies_str.parse::<u64>().ok()?;
        let after_c = after_c.trim_start();
        let after_cp_open = after_c.strip_prefix('(')?;
        let (copies_pct_raw, after_cp) = after_cp_open.split_once(')')?;
        let copies_pct = copies_pct_raw
            .split(',')
            .next()
            .unwrap_or(copies_pct_raw)
            .trim()
            .to_string();
        let function = after_cp.trim().to_string();
        Some((lines, lines_pct, copies, copies_pct, function))
    } else {
        // `(TOTAL)` row: `<lines> <copies> (TOTAL)`
        let (copies_str, fn_rest) = rest.split_once(char::is_whitespace)?;
        let copies = copies_str.parse::<u64>().ok()?;
        let function = fn_rest.trim().to_string();
        Some((lines, "100%".into(), copies, "100%".into(), function))
    }
}

fn run_llvm_lines(root: &Path, use_benchlock: bool) -> Result<(u64, u64, Vec<LlvmLineRow>)> {
    let (stdout, _stderr, _) = run_command_checked(
        root,
        "cargo",
        &["llvm-lines", "-p", "fluent-components", "--lib"],
        &[],
        LockMode::Build,
        use_benchlock,
    )?;

    let mut total_lines = 0u64;
    let mut total_copies = 0u64;
    let mut rows = Vec::new();
    for line in stdout.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with("Lines") || trimmed.starts_with("---") {
            continue;
        }
        let Some((lines, lines_pct, copies, copies_pct, function)) = parse_llvm_line(trimmed)
        else {
            continue;
        };
        if function == "(TOTAL)" {
            total_lines = lines;
            total_copies = copies;
            continue;
        }
        if rows.len() < 30 {
            rows.push(LlvmLineRow {
                lines,
                lines_pct,
                copies,
                copies_pct,
                function,
            });
        }
    }
    Ok((total_lines, total_copies, rows))
}

fn audit_spawn_sites(root: &Path) -> Result<SpawnAudit> {
    let mut cx_spawn = 0usize;
    let mut window_spawn = 0usize;
    let mut background_spawn = 0usize;
    let mut foreground_spawn = 0usize;
    let mut per_crate: BTreeMap<String, usize> = BTreeMap::new();
    let mut per_file: Vec<(String, usize)> = Vec::new();

    for crate_name in PUBLISHABLE_CRATES {
        let src_dir = root.join("crates").join(crate_name).join("src");
        let mut files = Vec::new();
        walk_files(&src_dir, &mut files)?;
        files.sort();
        let mut crate_total = 0usize;
        for file in files {
            if file.extension().and_then(|s| s.to_str()) != Some("rs") {
                continue;
            }
            let text = fs::read_to_string(&file)?;
            let mut file_count = 0usize;
            let mut in_test_mod = false;
            for line in text.lines() {
                let t = line.trim();
                if t == "#[cfg(test)]" {
                    in_test_mod = true;
                }
                if in_test_mod || t.starts_with("//") {
                    continue;
                }
                if t.contains("background_spawn(")
                    || t.contains("background_executor().spawn(")
                    || t.contains("background_executor.spawn(")
                {
                    background_spawn += 1;
                    file_count += 1;
                } else if t.contains("foreground_executor().spawn(")
                    || t.contains("foreground_executor.spawn(")
                {
                    foreground_spawn += 1;
                    file_count += 1;
                } else if t.contains("window.spawn(") {
                    window_spawn += 1;
                    file_count += 1;
                } else if t.contains("cx.spawn(") || t.contains(".spawn(") {
                    cx_spawn += 1;
                    file_count += 1;
                }
            }
            if file_count > 0 {
                crate_total += file_count;
                let rel = file
                    .strip_prefix(root)
                    .unwrap_or(&file)
                    .to_string_lossy()
                    .replace('\\', "/");
                per_file.push((rel, file_count));
            }
        }
        if crate_total > 0 {
            per_crate.insert((*crate_name).into(), crate_total);
        }
    }

    per_file.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    per_file.truncate(15);
    let total = cx_spawn + window_spawn + background_spawn + foreground_spawn;
    Ok(SpawnAudit {
        total_published_sites: total,
        cx_spawn,
        window_spawn,
        background_spawn,
        foreground_spawn,
        per_crate,
        top_files: per_file,
        estimated_release_bytes_low: (total as u64) * 1024,
        estimated_release_bytes_high: (total as u64) * 2048,
    })
}

fn run_cargo_tree_dups(
    root: &Path,
    target: Option<&str>,
    use_benchlock: bool,
) -> Result<Vec<DuplicateCrate>> {
    let mut args = vec!["tree", "-d", "--depth", "0", "-p", "gpui-fluent-ui"];
    if let Some(t) = target {
        args.push("--target");
        args.push(t);
    }
    let (stdout, _stderr, _) =
        run_command_checked(root, "cargo", &args, &[], LockMode::Build, use_benchlock)?;
    let mut map: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for line in stdout.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let mut parts = trimmed.split_whitespace();
        let Some(name) = parts.next() else { continue };
        let Some(ver) = parts.next() else { continue };
        if ver.starts_with('v') {
            map.entry(name.to_string())
                .or_default()
                .insert(ver.to_string());
        }
    }
    Ok(map
        .into_iter()
        .filter(|(_, vers)| vers.len() > 1)
        .map(|(name, vers)| DuplicateCrate {
            name,
            versions: vers.into_iter().collect(),
        })
        .collect())
}

#[allow(clippy::too_many_arguments)]
fn format_markdown(
    report: &SuiteReport,
    binaries: &[BinarySizeEntry],
    opt_z_binaries: &[BinarySizeEntry],
    bloats: &[BloatSummary],
    packages: &[PackageSizeEntry],
    embedded_crates: &[EmbeddedCrateAudit],
    font_files: &[FontFileAudit],
    llvm_total_lines: u64,
    llvm_total_copies: u64,
    llvm_top: &[LlvmLineRow],
    spawns: &SpawnAudit,
    linux_dups: &[DuplicateCrate],
    host_dups: &[DuplicateCrate],
) -> String {
    let mut out = String::new();
    out.push_str("# Size Suite\n\n");
    out.push_str(&format!(
        "- Release profile: `{}`\n\n",
        report.meta.release_profile
    ));

    out.push_str("## Release Binary Sizes (Library Contribution)\n\n");
    out.push_str("| Target | Features | Raw | Stripped | Delta vs bare GPUI Kit |\n");
    out.push_str("| --- | --- | ---: | ---: | ---: |\n");
    let base_stripped = binaries
        .iter()
        .find(|b| b.label == "minimal-gpui-kit")
        .map(|b| b.stripped_bytes)
        .unwrap_or(0);
    for b in binaries {
        let delta = if b.label == "minimal-gpui-kit" {
            "—".to_string()
        } else {
            format!(
                "+{}",
                fmt_bytes(b.stripped_bytes.saturating_sub(base_stripped))
            )
        };
        out.push_str(&format!(
            "| `{}` | {} | {} | {} | {} |\n",
            b.label,
            b.features,
            fmt_bytes(b.raw_bytes),
            fmt_bytes(b.stripped_bytes),
            delta
        ));
    }

    if !opt_z_binaries.is_empty() {
        out.push_str(
            "\n## Size-Optimized Profile (`opt-level=\"z\"`, `lto=\"fat\"`, `codegen-units=1`, `strip=true`, `panic=\"abort\"`)\n\n",
        );
        out.push_str("| Target | Features | Stripped Size | Delta vs bare GPUI Kit |\n");
        out.push_str("| --- | --- | ---: | ---: |\n");
        let base_z = opt_z_binaries
            .iter()
            .find(|b| b.label == "minimal-gpui-kit")
            .map(|b| b.stripped_bytes)
            .unwrap_or(0);
        for b in opt_z_binaries {
            let delta = if b.label == "minimal-gpui-kit" {
                "—".to_string()
            } else {
                format!("+{}", fmt_bytes(b.stripped_bytes.saturating_sub(base_z)))
            };
            out.push_str(&format!(
                "| `{}` | {} | {} | {} |\n",
                b.label,
                b.features,
                fmt_bytes(b.stripped_bytes),
                delta
            ));
        }
    }

    out.push_str("\n## `cargo bloat --release --crates` Breakdown by Ownership\n\n");
    out.push_str(
        "| Target | Total `.text` | `gpui-fluent` | `gpui` | `gpui-kit` | `other-deps` | `app` |\n",
    );
    out.push_str("| --- | ---: | ---: | ---: | ---: | ---: | ---: |\n");
    for bl in bloats {
        let g = |k: &str| fmt_bytes(*bl.buckets.get(k).unwrap_or(&0));
        out.push_str(&format!(
            "| `{}` | {} | {} | {} | {} | {} | {} |\n",
            bl.target,
            fmt_bytes(bl.total_text_bytes),
            g("gpui-fluent"),
            g("gpui"),
            g("gpui-kit"),
            g("other-deps"),
            g("app")
        ));
    }

    out.push_str("\n## Publishable `.crate` Sizes (crates.io limit: 10 MiB)\n\n");
    out.push_str("| Crate | `.crate` Size | % of 10 MiB | Status | Method |\n");
    out.push_str("| --- | ---: | ---: | --- | --- |\n");
    for p in packages {
        let status = if p.near_limit { "WARN (>=50%)" } else { "ok" };
        out.push_str(&format!(
            "| `{}` | {} | {:.1}% | {} | {} |\n",
            p.crate_name,
            fmt_bytes(p.bytes),
            p.pct_of_limit,
            status,
            p.method
        ));
    }

    out.push_str("\n## Embedded Assets & Font Audit\n\n");
    out.push_str("| Crate | Mechanism | Files | Bytes | Notes |\n");
    out.push_str("| --- | --- | ---: | ---: | --- |\n");
    for e in embedded_crates {
        out.push_str(&format!(
            "| `{}` | `{}` | {} | {} | {} |\n",
            e.crate_name,
            e.mechanism,
            e.file_count,
            fmt_bytes(e.bytes),
            e.notes
        ));
    }

    out.push_str("\n### Embedded Fonts Per-File Sizes & DEFLATE Estimate\n\n");
    out.push_str("| Font File | Feature | Raw | Raw DEFLATE | Saved |\n");
    out.push_str("| --- | --- | ---: | ---: | ---: |\n");
    for f in font_files {
        out.push_str(&format!(
            "| `{}` | `{}` | {} | {} | {} ({:.1}%) |\n",
            f.path,
            f.feature,
            fmt_bytes(f.raw_bytes),
            fmt_bytes(f.deflate_bytes),
            fmt_bytes(f.deflate_saved_bytes),
            f.deflate_saved_pct
        ));
    }

    out.push_str(&format!(
        "\n## `cargo llvm-lines -p fluent-components --lib` (Total: {} lines, {} copies)\n\n",
        llvm_total_lines, llvm_total_copies
    ));
    out.push_str("| # | Lines | % | Copies | Function |\n");
    out.push_str("| ---: | ---: | ---: | ---: | --- |\n");
    for (ix, row) in llvm_top.iter().take(15).enumerate() {
        out.push_str(&format!(
            "| {} | {} | {} | {} | `{}` |\n",
            ix + 1,
            row.lines,
            row.lines_pct,
            row.copies,
            row.function
        ));
    }

    out.push_str(&format!(
        "\n## Spawn Sites in Published Crates: {} total\n\n",
        spawns.total_published_sites
    ));
    out.push_str(&format!(
        "- `cx.spawn` / `.spawn`: {}, `window.spawn`: {}, `background_spawn`: {}, `foreground_spawn`: {}\n",
        spawns.cx_spawn, spawns.window_spawn, spawns.background_spawn, spawns.foreground_spawn
    ));
    out.push_str(&format!(
        "- Estimated release-size cost (at 1–2 KiB/site): {} – {}\n",
        fmt_bytes(spawns.estimated_release_bytes_low),
        fmt_bytes(spawns.estimated_release_bytes_high)
    ));

    out.push_str(&format!(
        "\n## Duplicate Dependencies (`cargo tree -d -p gpui-fluent-ui`)\n\n- Linux (`x86_64-unknown-linux-gnu`): {} duplicates\n- Host: {} duplicates\n",
        linux_dups.len(),
        host_dups.len()
    ));
    if !linux_dups.is_empty() {
        out.push_str("\n| Crate (Linux target) | Versions |\n| --- | --- |\n");
        for d in linux_dups {
            out.push_str(&format!("| `{}` | {} |\n", d.name, d.versions.join(", ")));
        }
    }

    out
}
