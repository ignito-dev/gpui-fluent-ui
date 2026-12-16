//! `fluent-bench`: the gpui-fluent-ui efficiency yardstick.
//!
//! Entry points:
//! - `fluent-bench size`
//! - `fluent-bench compile [--reps N]`
//! - `fluent-bench render [--reps N] [--filter SUBSTR]`
//! - `fluent-bench onscreen [--reps N] [--filter SUBSTR]`
//! - `fluent-bench app [--reps N]`
//! - `fluent-bench compare <old> <new> [--threshold PCT]`
//! - `fluent-bench compare --modes <render.json> <onscreen.json> [--threshold PCT]`

mod alloc;
mod app;
mod compare;
mod compile;
mod onscreen;
mod render;
mod report;
mod scenarios;
mod size;
mod util;

use std::path::PathBuf;
use std::process::ExitCode;

use anyhow::{Result, bail};

use crate::alloc::CountingAlloc;

#[global_allocator]
static GLOBAL_ALLOC: CountingAlloc = CountingAlloc;

const USAGE: &str = "\
fluent-bench — gpui-fluent-ui efficiency yardstick

USAGE:
    fluent-bench [--benchlock] <SUITE> [OPTIONS]

SUITES:
    size                                      Release binary sizes, library bloat, .crate sizes,
                                              embedded font audit, llvm-lines, spawns, tree dups
    compile [--reps N]                        Clean release build (deps prebuilt), incremental dev
                                              rebuild, and per-crate cargo --timings (default reps: 5)
    render [--reps N] [--filter SUBSTR]       Headless GPUI TestAppContext frame timings & allocs
    onscreen [--reps N] [--filter SUBSTR]     Real Metal window on desktop (same scenarios as render)
    app [--reps N]                            Real Metal .app startup, Gallery all-pages peak RSS,
                                              and 100k-row VirtualList scrolling frame times
    compare <old> <new> [--threshold PCT]     Compare two JSON reports or two benchmark directories
                                              (directories show paired Headless vs On-Screen columns)
    compare --modes <render.json> <onscreen.json> [--threshold PCT]
                                              Compare headless vs on-screen Metal for the same run

FLAGS:
    --benchlock    Acquire shared/exclusive flock on ~/.bench.lock around child build/time commands.
                   Do NOT pass --benchlock when an outer process already holds ~/.bench.lock (would deadlock).
    -h, --help     Show this help message
";

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("fluent-bench: {err:#}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<()> {
    let mut raw_args: Vec<String> = std::env::args().skip(1).collect();
    if raw_args.is_empty() || raw_args.iter().any(|a| a == "-h" || a == "--help") {
        print!("{USAGE}");
        return Ok(());
    }

    let mut use_benchlock = false;
    raw_args.retain(|a| {
        if a == "--benchlock" {
            use_benchlock = true;
            false
        } else {
            true
        }
    });

    if raw_args.is_empty() {
        print!("{USAGE}");
        return Ok(());
    }

    let suite = raw_args[0].as_str();
    let rest = &raw_args[1..];

    match suite {
        "size" => {
            let skip_opt_z = rest.iter().any(|a| a == "--skip-opt-z");
            size::run(use_benchlock, !skip_opt_z)
        }
        "compile" => {
            let reps = parse_usize_flag(rest, "--reps")?.unwrap_or(5);
            compile::run(reps, use_benchlock)
        }
        "render" => {
            let reps = parse_usize_flag(rest, "--reps")?.unwrap_or(7);
            let filter = parse_string_flag(rest, "--filter");
            render::run(reps, filter.as_deref())
        }
        "onscreen" => {
            let reps = parse_usize_flag(rest, "--reps")?.unwrap_or(7);
            let filter = parse_string_flag(rest, "--filter");
            let is_worker = rest.iter().any(|a| a == "--onscreen-worker");
            onscreen::run(reps, filter.as_deref(), use_benchlock, is_worker)
        }
        "app" => {
            let reps = parse_usize_flag(rest, "--reps")?.unwrap_or(5);
            app::run(reps, use_benchlock)
        }
        "compare" => {
            let modes = rest.iter().any(|a| a == "--modes");
            let threshold = parse_f64_flag(rest, "--threshold")?.unwrap_or(5.0);
            let positional = collect_positional(rest, &["--threshold"], &["--modes"]);
            if positional.len() != 2 {
                bail!("compare requires two paths: `fluent-bench compare [--modes] <old> <new>`");
            }
            compare::run(
                &PathBuf::from(&positional[0]),
                &PathBuf::from(&positional[1]),
                threshold,
                modes,
            )
        }
        other => bail!("unknown suite `{other}` (try --help)"),
    }
}

fn parse_usize_flag(args: &[String], flag: &str) -> Result<Option<usize>> {
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        if arg == flag {
            let val = iter
                .next()
                .ok_or_else(|| anyhow::anyhow!("missing value for {flag}"))?;
            return Ok(Some(val.parse::<usize>()?));
        }
    }
    Ok(None)
}

fn parse_f64_flag(args: &[String], flag: &str) -> Result<Option<f64>> {
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        if arg == flag {
            let val = iter
                .next()
                .ok_or_else(|| anyhow::anyhow!("missing value for {flag}"))?;
            return Ok(Some(val.parse::<f64>()?));
        }
    }
    Ok(None)
}

fn parse_string_flag(args: &[String], flag: &str) -> Option<String> {
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        if arg == flag {
            return iter.next().cloned();
        }
    }
    None
}

fn collect_positional(args: &[String], value_flags: &[&str], bool_flags: &[&str]) -> Vec<String> {
    let mut out = Vec::new();
    let mut skip_next = false;
    for arg in args {
        if skip_next {
            skip_next = false;
            continue;
        }
        if value_flags.contains(&arg.as_str()) {
            skip_next = true;
            continue;
        }
        if bool_flags.contains(&arg.as_str()) {
            continue;
        }
        out.push(arg.clone());
    }
    out
}
