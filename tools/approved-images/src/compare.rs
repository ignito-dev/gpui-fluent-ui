//! `compare`: a capture dump against the approved atlases of its platform.
//!
//! The platform is the dump's, never the one this runs on: the failure text
//! and the approve command it prints are for the machine that drew the
//! pictures. In Hash-Delta mode the dump holds only what differed, matched
//! cases are recorded by hash, and the manifest's digest of the approved set
//! is checked first so that a stale one is refused rather than trusted.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::Instant;

use anyhow::{Context as _, Result, anyhow, bail, ensure};
use clap::ArgMatches;
use fluent_atlas::bundle::approved_digest;
use fluent_atlas::{Atlas, compare, sha256_hex, write_side_by_side};
use image::RgbaImage;
use rayon::prelude::*;

use crate::dump::{self, Dump};

/// One case that failed, in the words `store::check` uses.
struct Failure {
    name: String,
    reason: String,
    side: Option<PathBuf>,
    new: Option<PathBuf>,
}

struct Outcome {
    failures: Vec<Failure>,
    passed: usize,
    note: Option<String>,
    elapsed: std::time::Duration,
}

impl Outcome {
    fn code(&self) -> u8 {
        if self.failures.is_empty() { 0 } else { 101 }
    }
}

pub fn run(args: &ArgMatches) -> u8 {
    let approved_dir = PathBuf::from(args.get_one::<String>("approved-dir").expect("required"));
    let dump_dir = PathBuf::from(args.get_one::<String>("capture-dir").expect("required"));
    let snapshot_out = PathBuf::from(args.get_one::<String>("snapshot-out").expect("required"));
    let expect = args
        .get_one::<String>("expect-platform")
        .map(String::as_str);
    let json = args
        .get_one::<String>("format")
        .is_some_and(|format| format == "json");

    match run_inner(&approved_dir, &dump_dir, &snapshot_out, expect) {
        Ok(outcome) => {
            print(&outcome, json);
            outcome.code()
        }
        Err(error) => {
            eprintln!("{error:#}");
            2
        }
    }
}

fn run_inner(
    approved_dir: &Path,
    dump_dir: &Path,
    snapshot_out: &Path,
    expect: Option<&str>,
) -> Result<Outcome> {
    let started = Instant::now();
    let dump = Dump::load(dump_dir)?;
    let platform = dump.platform(expect)?.to_string();
    // A dump by parts is only trusted when every part the plan names is
    // there, and holds the cases the plan counts.
    dump.check_complete()?;
    dump.check_captured()?;

    let recorded = dump::recorded_environment(approved_dir, &platform);
    let here = dump::normalized(&dump.meta.environment_txt);
    let note = recorded.as_ref().filter(|recorded| **recorded != here).map(|recorded| {
        format!(
            "note: the approved images for {platform} were made on:\n{}\nand this machine is:\n{}\n\
             A different text rasterizer or renderer can draw the same thing a level apart. \
             See \"Another machine\" in docs/approved-images.md.",
            dump::indented(recorded),
            dump::indented(&here)
        )
    });

    let hashed = dump.meta.manifest_digest.is_some()
        || dump_dir.join("matched").is_dir()
        || dump_dir.join("diffs").is_dir();
    if hashed {
        let current = approved_digest(approved_dir, &platform)?;
        let recorded = dump.meta.manifest_digest.as_deref().unwrap_or("");
        ensure!(
            recorded == current,
            "stale manifest: the dump was matched against approved set {recorded}, and {platform} is now {current}. Re-run the manifest and the capture."
        );
    }

    let failures_in: BTreeMap<String, String> = dump
        .meta
        .capture_failures
        .iter()
        .map(|line| match line.split_once(": ") {
            Some((name, why)) => (name.to_string(), why.to_string()),
            None => (line.clone(), String::new()),
        })
        .collect();

    // Only what was captured: a filter may leave cases of a group out, and
    // those are neither compared nor missed.
    let groups: Vec<(&String, &Vec<String>)> = dump.meta.captured_cases.iter().collect();
    let results: Vec<Result<Vec<Failure>>> = groups
        .par_iter()
        .map(|(group, cases)| {
            if hashed {
                compare_hashed(
                    approved_dir,
                    dump_dir,
                    &platform,
                    snapshot_out,
                    group,
                    cases,
                    &failures_in,
                )
            } else {
                compare_full(
                    approved_dir,
                    dump_dir,
                    &platform,
                    snapshot_out,
                    group,
                    cases,
                    &failures_in,
                )
            }
        })
        .collect();
    let mut failures = Vec::new();
    for result in results {
        failures.extend(result?);
    }
    failures.sort_by(|a, b| a.name.cmp(&b.name));
    let total = dump.meta.expected_count();
    Ok(Outcome {
        passed: total.saturating_sub(failures.len()),
        failures,
        note,
        elapsed: started.elapsed(),
    })
}

/// The approved atlas of a group, or `None` when the platform has none.
fn golden(approved_dir: &Path, platform: &str, group: &str) -> Result<Option<Atlas>> {
    match dump::approved_atlas(approved_dir, platform, group) {
        Some(path) => Atlas::read_unchecked(&path),
        None => Ok(None),
    }
}

/// Compares the whole dump of a group, case by case, byte for byte.
fn compare_full(
    approved_dir: &Path,
    dump_dir: &Path,
    platform: &str,
    snapshot_out: &Path,
    group: &str,
    cases: &[String],
    capture_failures: &BTreeMap<String, String>,
) -> Result<Vec<Failure>> {
    let (set, _) = group
        .split_once('/')
        .context("a group is <set>/<component>")?;
    let golden = golden(approved_dir, platform, group)?;
    let captured_path = dump::dumped_atlas(dump_dir, group)
        .ok_or_else(|| anyhow!("`{group}` is not <set>/<component>"))?;
    let captured = Atlas::read(&captured_path)?;
    let expected: BTreeSet<&str> = cases.iter().map(String::as_str).collect();
    if let Some(captured) = &captured {
        for entry in captured.entries() {
            ensure!(
                expected.contains(entry.name.as_str()),
                "{} holds `{}`, which is not a case of {group}",
                captured_path.display(),
                entry.name
            );
        }
    }

    let mut failures = Vec::new();
    for case in cases {
        let name = format!("{set}/{case}");
        let picture = captured.as_ref().and_then(|atlas| atlas.image(case));
        let approved = golden.as_ref().and_then(|atlas| atlas.image(case));
        match (picture, approved) {
            (Some(picture), Some(approved)) => {
                if let Some(failure) =
                    difference(platform, set, &name, &picture, &approved, snapshot_out)
                {
                    failures.push(failure);
                }
            }
            (Some(picture), None) => failures.push(missing_approved(
                approved_dir,
                platform,
                group,
                set,
                &name,
                &picture,
                snapshot_out,
            )),
            (None, _) => match capture_failures.get(&name) {
                Some(why) => failures.push(Failure {
                    name,
                    reason: format!("the case could not be pictured: {why}"),
                    side: None,
                    new: None,
                }),
                None => bail!(
                    "{group} has no picture of `{case}` and the dump records no failure: the dump is incomplete"
                ),
            },
        }
    }
    Ok(failures)
}

/// Compares what a Hash-Delta dump holds: the matched cases by their hashes,
/// and the differing ones in `diffs/` by their pixels.
fn compare_hashed(
    approved_dir: &Path,
    dump_dir: &Path,
    platform: &str,
    snapshot_out: &Path,
    group: &str,
    cases: &[String],
    capture_failures: &BTreeMap<String, String>,
) -> Result<Vec<Failure>> {
    let (set, component) = group
        .split_once('/')
        .context("a group is <set>/<component>")?;
    let golden = golden(approved_dir, platform, group)?;
    let golden_path = dump::approved_atlas(approved_dir, platform, group)
        .unwrap_or_else(|| PathBuf::from(format!("<approved>/{platform}/{group}.png")));

    let matched_path = dump_dir
        .join("matched")
        .join(format!("{set}__{component}.txt"));
    let matched = read_matched(&matched_path)?;
    let diffs_path = dump_dir
        .join("diffs")
        .join(set)
        .join(format!("{component}.png"));
    let diffs = Atlas::read(&diffs_path)?;

    let expected: BTreeSet<&str> = cases.iter().map(String::as_str).collect();
    let mut covered: BTreeSet<String> = BTreeSet::new();
    let mut failures = Vec::new();

    // Every matched case is checked against the approved pixels it claims
    // to be, not only against the manifest that said so.
    for (case, recorded) in &matched {
        ensure!(
            expected.contains(case.as_str()),
            "{} records `{case}`, which is not a case of {group}",
            matched_path.display()
        );
        covered.insert(case.clone());
        let atlas = golden.as_ref().ok_or_else(|| {
            anyhow!("the dump matched cases of {group}, and {platform} has no atlas of it")
        })?;
        let entry = atlas.entry(case).ok_or_else(|| {
            anyhow!(
                "{} has no `{case}`, which the dump matched",
                golden_path.display()
            )
        })?;
        // Hashed where it lies: the matched case's pixels are already in the
        // approved atlas, and cutting them out is a copy as large as them.
        let actual = sha256_hex(&atlas.entry_sha256(entry));
        ensure!(
            &actual == recorded,
            "the dump says `{case}` matched {recorded} and the approved image hashes to {actual}: the manifest is stale"
        );
    }

    if let Some(diffs) = &diffs {
        for entry in diffs.entries() {
            ensure!(
                expected.contains(entry.name.as_str()),
                "{} holds `{}`, which is not a case of {group}",
                diffs_path.display(),
                entry.name
            );
            ensure!(
                !matched.iter().any(|(case, _)| case == &entry.name),
                "`{}` is recorded as matched and as differing",
                entry.name
            );
            covered.insert(entry.name.clone());
            let picture = diffs.image(&entry.name).ok_or_else(|| {
                anyhow!("{} cannot cut `{}` out", diffs_path.display(), entry.name)
            })?;
            let name = format!("{set}/{}", entry.name);
            match golden.as_ref().and_then(|atlas| atlas.image(&entry.name)) {
                Some(approved) => {
                    if let Some(failure) =
                        difference(platform, set, &name, &picture, &approved, snapshot_out)
                    {
                        failures.push(failure);
                    }
                }
                None => failures.push(missing_approved(
                    approved_dir,
                    platform,
                    group,
                    set,
                    &name,
                    &picture,
                    snapshot_out,
                )),
            }
        }
    }

    for case in cases {
        let name = format!("{set}/{case}");
        if covered.contains(case) {
            continue;
        }
        match capture_failures.get(&name) {
            Some(why) => failures.push(Failure {
                name,
                reason: format!("the case could not be pictured: {why}"),
                side: None,
                new: None,
            }),
            None => bail!(
                "{group} has neither a match nor a difference for `{case}`: the dump is incomplete"
            ),
        }
    }
    Ok(failures)
}

/// `case sha256` lines of a matched file, as the capture host wrote them.
fn read_matched(path: &Path) -> Result<Vec<(String, String)>> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error).with_context(|| format!("reading {}", path.display())),
    };
    let mut matched = Vec::new();
    for (number, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let (case, hash) = line
            .split_once(' ')
            .with_context(|| format!("{} line {}: `{line}`", path.display(), number + 1))?;
        ensure!(
            hash.len() == 64 && hash.chars().all(|c| c.is_ascii_hexdigit()),
            "{} line {}: `{hash}` is not a SHA-256",
            path.display(),
            number + 1
        );
        matched.push((case.to_string(), hash.to_string()));
    }
    Ok(matched)
}

/// The failure of two pictures that differ, with the side-by-side and the new
/// picture written for a person to look at. `None` when they are the same.
fn difference(
    platform: &str,
    set: &str,
    name: &str,
    picture: &RgbaImage,
    approved: &RgbaImage,
    snapshot_out: &Path,
) -> Option<Failure> {
    if picture.dimensions() == approved.dimensions() && picture.as_raw() == approved.as_raw() {
        return None;
    }
    let diff = compare(picture, approved);
    if diff.is_match() {
        return None;
    }
    let what = if diff.same_size() {
        format!(
            "{} of {} pixels differ from the approved image for {platform}, by up to {} of 255",
            diff.differing, diff.pixels, diff.max_channel_error
        )
    } else {
        format!(
            "the image is {}x{} and the approved image for {platform} is {}x{}",
            diff.actual_size.0, diff.actual_size.1, diff.expected_size.0, diff.expected_size.1
        )
    };
    let (side, new) = artifact_paths(snapshot_out, platform, set, name);
    let mut reason = what;
    match write_side_by_side(picture, approved, dump::zoom(set), &side) {
        Ok(()) => reason.push_str(&format!(
            "\n  new, approved and where they differ, side by side: {}",
            dump::shown(&side)
        )),
        Err(error) => reason.push_str(&format!(
            "\n  the comparison image could not be written: {error:#}"
        )),
    }
    match save(picture, &new) {
        Ok(()) => reason.push_str(&format!("\n  new image: {}", dump::shown(&new))),
        Err(error) => reason.push_str(&format!(
            "\n  the new image could not be written: {error:#}"
        )),
    }
    reason.push_str(&format!(
        "\n  if the new image is right, approve it:\n  {}",
        dump::approve_command(platform, name)
    ));
    Some(Failure {
        name: name.to_string(),
        reason,
        side: Some(side),
        new: Some(new),
    })
}

/// The failure of a case with no approved image: the picture is written, and
/// that is all there is to look at.
fn missing_approved(
    approved_dir: &Path,
    platform: &str,
    group: &str,
    set: &str,
    name: &str,
    picture: &RgbaImage,
    snapshot_out: &Path,
) -> Failure {
    let path = dump::approved_atlas(approved_dir, platform, group)
        .map(|path| dump::shown(&path))
        .unwrap_or_else(|| format!("<approved>/{platform}/{group}.png"));
    let (_, new) = artifact_paths(snapshot_out, platform, set, name);
    let saved = match save(picture, &new) {
        Ok(()) => format!("  new image: {}", dump::shown(&new)),
        Err(error) => format!("  the new image could not be written: {error:#}"),
    };
    Failure {
        name: name.to_string(),
        reason: format!(
            "no approved image for {platform}: there is no {path}\n{saved}\n  if the new image is right, approve it:\n  {}",
            dump::approve_command(platform, name)
        ),
        side: None,
        new: Some(new),
    }
}

fn artifact_paths(
    snapshot_out: &Path,
    platform: &str,
    set: &str,
    name: &str,
) -> (PathBuf, PathBuf) {
    let case = name.split_once('/').map(|(_, case)| case).unwrap_or(name);
    let directory = snapshot_out.join("approved").join(platform).join(set);
    let stem = case.replace('/', "__");
    (
        directory.join(format!("{stem}.png")),
        directory.join(format!("{stem}.new.png")),
    )
}

fn save(image: &RgbaImage, path: &Path) -> Result<()> {
    if let Some(directory) = path.parent() {
        std::fs::create_dir_all(directory)
            .with_context(|| format!("creating {}", directory.display()))?;
    }
    image
        .save(path)
        .with_context(|| format!("writing {}", path.display()))
}

fn print(outcome: &Outcome, json: bool) {
    if json {
        let failures: Vec<serde_json::Value> = outcome
            .failures
            .iter()
            .map(|failure| {
                serde_json::json!({
                    "case": failure.name,
                    "reason": failure.reason,
                    "side_by_side": failure.side,
                    "new": failure.new,
                })
            })
            .collect();
        let value = serde_json::json!({
            "passed": outcome.passed,
            "failed": outcome.failures.len(),
            "failures": failures,
            "exit": outcome.code(),
        });
        println!(
            "{}",
            serde_json::to_string_pretty(&value).unwrap_or_default()
        );
        return;
    }
    for failure in &outcome.failures {
        println!("---- {} ----", failure.name);
        for line in failure.reason.lines() {
            println!("{line}");
        }
        println!();
    }
    if let Some(note) = &outcome.note
        && !outcome.failures.is_empty()
    {
        println!("{note}\n");
    }
    if outcome.failures.is_empty() {
        println!(
            "test result: ok. {} passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in {:.2?}",
            outcome.passed, outcome.elapsed
        );
    } else {
        println!(
            "test result: FAILED. {} passed; {} failed; 0 ignored; 0 measured; 0 filtered out; finished in {:.2?}",
            outcome.passed,
            outcome.failures.len(),
            outcome.elapsed
        );
    }
}
