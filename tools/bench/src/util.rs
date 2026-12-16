//! Process execution, workspace discovery, metadata collection, macOS `.app`
//! bundle helper, and RSS measurement utilities.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};

use crate::report::RunMeta;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LockMode {
    None,
    Build,
    Time,
}

/// Finds the workspace root containing the root `Cargo.toml` with `[workspace]`.
pub fn workspace_root() -> Result<PathBuf> {
    let mut candidates = Vec::new();
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd);
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(parent) = exe.parent()
    {
        candidates.push(parent.to_path_buf());
    }
    candidates.push(PathBuf::from(env!("CARGO_MANIFEST_DIR")));

    for start in candidates {
        let mut cur = start.as_path();
        loop {
            let manifest = cur.join("Cargo.toml");
            if manifest.is_file()
                && let Ok(text) = fs::read_to_string(&manifest)
                && text.contains("[workspace]")
            {
                return Ok(cur.to_path_buf());
            }
            match cur.parent() {
                Some(parent) => cur = parent,
                None => break,
            }
        }
    }
    bail!("could not locate workspace root Cargo.toml")
}

/// Keep the file open until the timed command finishes. Use the native
/// file lock on each platform, outside the timer.
fn acquire_bench_lock(mode: LockMode) -> Result<Option<fs::File>> {
    if mode == LockMode::None {
        return Ok(None);
    }
    let Some(home) = std::env::home_dir() else {
        return Ok(None);
    };
    let path = home.join(".bench.lock");
    let file = fs::OpenOptions::new()
        .create(true)
        .read(true)
        .append(true)
        .open(&path)
        .with_context(|| format!("open {}", path.display()))?;
    match mode {
        LockMode::Build => file.lock_shared(),
        LockMode::Time => file.lock(),
        LockMode::None => unreachable!(),
    }
    .with_context(|| format!("lock {}", path.display()))?;
    Ok(Some(file))
}

/// Runs a command, acquiring `~/.bench.lock` (`LOCK_SH` for `Build`, `LOCK_EX`
/// for `Time`) *before* starting the timer when `use_benchlock` is true.
pub fn run_command(
    cwd: &Path,
    program: &str,
    args: &[&str],
    envs: &[(&str, &str)],
    lock_mode: LockMode,
    use_benchlock: bool,
) -> Result<(Output, Duration)> {
    let _guard = if use_benchlock {
        acquire_bench_lock(lock_mode)?
    } else {
        None
    };

    let mut cmd = Command::new(program);
    cmd.args(args);
    cmd.current_dir(cwd);
    for (k, v) in envs {
        cmd.env(k, v);
    }

    let start = Instant::now();
    let output = cmd
        .output()
        .with_context(|| format!("failed to run `{program} {}`", args.join(" ")))?;
    let elapsed = start.elapsed();
    Ok((output, elapsed))
}

pub fn run_command_checked(
    cwd: &Path,
    program: &str,
    args: &[&str],
    envs: &[(&str, &str)],
    lock_mode: LockMode,
    use_benchlock: bool,
) -> Result<(String, String, Duration)> {
    let (output, elapsed) = run_command(cwd, program, args, envs, lock_mode, use_benchlock)?;
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    if !output.status.success() {
        bail!(
            "`{program} {}` exited with {}\nstdout:\n{stdout}\nstderr:\n{stderr}",
            args.join(" "),
            output.status
        );
    }
    Ok((stdout, stderr, elapsed))
}

fn cmd_stdout(cwd: &Path, program: &str, args: &[&str]) -> String {
    Command::new(program)
        .args(args)
        .current_dir(cwd)
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default()
}

pub fn collect_meta(root: &Path) -> RunMeta {
    // Only include a machine label when the caller supplies one for sharing.
    let host = std::env::var("FLUENT_BENCH_HOST")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| std::env::consts::OS.to_string());
    let os = if cfg!(target_os = "macos") {
        let name = cmd_stdout(root, "sw_vers", &["-productName"]);
        let ver = cmd_stdout(root, "sw_vers", &["-productVersion"]);
        let build = cmd_stdout(root, "sw_vers", &["-buildVersion"]);
        format!("{name} {ver} ({build})")
    } else {
        cmd_stdout(root, "uname", &["-srm"])
    };
    let cpu = if cfg!(target_os = "macos") {
        let brand = cmd_stdout(root, "sysctl", &["-n", "machdep.cpu.brand_string"]);
        let ncpu = cmd_stdout(root, "sysctl", &["-n", "hw.ncpu"]);
        format!("{brand} ({ncpu} threads)")
    } else {
        cmd_stdout(root, "uname", &["-m"])
    };
    let ram_bytes = if cfg!(target_os = "macos") {
        cmd_stdout(root, "sysctl", &["-n", "hw.memsize"])
            .parse::<u64>()
            .unwrap_or(0)
    } else {
        0
    };
    let commit = cmd_stdout(root, "git", &["rev-parse", "--short", "HEAD"]);
    let dirty = !cmd_stdout(root, "git", &["status", "--porcelain"]).is_empty();
    let date_utc = cmd_stdout(root, "date", &["-u", "+%Y-%m-%dT%H:%M:%SZ"]);
    let rustc = cmd_stdout(root, "rustc", &["-V"]);
    let cargo = cmd_stdout(root, "cargo", &["-V"]);
    let cargo_build_jobs = std::env::var("CARGO_BUILD_JOBS").ok();
    let release_profile = read_release_profile(root);

    RunMeta {
        host,
        os,
        cpu,
        ram_bytes,
        commit,
        dirty,
        date_utc,
        rustc,
        cargo,
        cargo_build_jobs,
        release_profile,
    }
}

fn read_release_profile(root: &Path) -> String {
    let Ok(text) = fs::read_to_string(root.join("Cargo.toml")) else {
        return "unknown".into();
    };
    let mut in_release = false;
    let mut lines = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            in_release = trimmed == "[profile.release]";
            continue;
        }
        if in_release && !trimmed.is_empty() && !trimmed.starts_with('#') {
            lines.push(trimmed.to_string());
        }
    }
    if lines.is_empty() {
        "default (Cargo release defaults: opt-level=3, lto=false, codegen-units=16, strip=none, panic=unwind)".into()
    } else {
        lines.join(", ")
    }
}

/// Peak working set of the current process in bytes.
#[cfg(windows)]
pub fn peak_rss_bytes() -> u64 {
    use windows_sys::Win32::System::{
        ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS},
        Threading::GetCurrentProcess,
    };

    let size = size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
    let mut counters = PROCESS_MEMORY_COUNTERS {
        cb: size,
        ..Default::default()
    };
    // SAFETY: the process pseudo-handle is valid for this call and the
    // output buffer is writable for the entire size supplied.
    if unsafe { GetProcessMemoryInfo(GetCurrentProcess(), &mut counters, size) } == 0 {
        return 0;
    }
    counters.PeakWorkingSetSize as u64
}

/// Peak RSS of the current process in bytes.
#[cfg(unix)]
pub fn peak_rss_bytes() -> u64 {
    let mut usage: libc::rusage = unsafe { std::mem::zeroed() };
    let rc = unsafe { libc::getrusage(libc::RUSAGE_SELF, &mut usage) };
    if rc != 0 {
        return 0;
    }
    #[cfg(target_os = "macos")]
    {
        usage.ru_maxrss as u64
    }
    #[cfg(not(target_os = "macos"))]
    {
        (usage.ru_maxrss as u64) * 1024
    }
}

/// Parses `maximum resident set size` from macOS `/usr/bin/time -l` stderr.
pub fn parse_macos_time_l_rss(stderr: &str) -> Option<u64> {
    for line in stderr.lines() {
        let trimmed = line.trim();
        if trimmed.ends_with("maximum resident set size") {
            let num = trimmed.split_whitespace().next()?;
            return num.parse::<u64>().ok();
        }
    }
    None
}

/// Creates a minimal macOS `.app` bundle wrapping `target_bin` via a symlink.
pub fn create_app_bundle(
    bundle_dir: &Path,
    app_name: &str,
    bundle_id: &str,
    exec_name: &str,
    target_bin: &Path,
) -> Result<PathBuf> {
    let macos_dir = bundle_dir.join("Contents").join("MacOS");
    fs::create_dir_all(&macos_dir).with_context(|| format!("create {}", macos_dir.display()))?;

    let plist = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleExecutable</key><string>{exec_name}</string>
<key>CFBundleIdentifier</key><string>{bundle_id}</string>
<key>CFBundleName</key><string>{app_name}</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
"#
    );
    fs::write(bundle_dir.join("Contents").join("Info.plist"), plist)?;

    let exec_path = macos_dir.join(exec_name);
    if exec_path.exists() || exec_path.symlink_metadata().is_ok() {
        let _ = fs::remove_file(&exec_path);
    }
    #[cfg(unix)]
    std::os::unix::fs::symlink(target_bin, &exec_path).with_context(|| {
        format!(
            "symlink {} -> {}",
            exec_path.display(),
            target_bin.display()
        )
    })?;
    #[cfg(not(unix))]
    fs::copy(target_bin, &exec_path)?;

    Ok(exec_path)
}
