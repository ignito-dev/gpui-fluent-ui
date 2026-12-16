//! `approve`: pack a capture dump into a staging directory, never into the
//! approved one.
//!
//! The merge, the packing, the "nothing changed" check and the encoding are
//! what `FLUENT_APPROVE=1` does in `store.rs`, case for case and atlas for
//! atlas, so a staged approval is byte for byte what a local one would write.
//! Only the writing is elsewhere: `--stage-out`, with `changes.json` beside
//! it, for an operator to review and copy into the companion repository.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result, anyhow, bail, ensure};
use clap::ArgMatches;
use fluent_atlas::bundle::{ApprovalChanges, SCHEMA_VERSION, write_json};
use fluent_atlas::{Atlas, Entry, Files, pixel_hash};
use image::RgbaImage;
use rayon::prelude::*;

use crate::dump::{self, Dump};

/// What approving one component in one set comes to.
struct Packed {
    group: String,
    new: usize,
    changed: usize,
    unchanged: usize,
    removed: usize,
    files: Option<Files>,
}

pub fn run(args: &ArgMatches) -> u8 {
    let approved_dir = PathBuf::from(args.get_one::<String>("approved-dir").expect("required"));
    let dump_dir = PathBuf::from(args.get_one::<String>("capture-dir").expect("required"));
    let stage_out = PathBuf::from(args.get_one::<String>("stage-out").expect("required"));
    let expect = args
        .get_one::<String>("expect-platform")
        .map(String::as_str);
    let allow_mismatch = args.get_flag("allow-machine-mismatch");

    match approve(&approved_dir, &dump_dir, &stage_out, expect, allow_mismatch) {
        Ok(summary) => {
            println!("{summary}");
            0
        }
        Err(error) => {
            eprintln!("{error:#}");
            2
        }
    }
}

fn approve(
    approved_dir: &Path,
    dump_dir: &Path,
    stage_out: &Path,
    expect: Option<&str>,
    allow_mismatch: bool,
) -> Result<String> {
    let dump = Dump::load(dump_dir)?;
    let platform = dump.platform(expect)?.to_string();
    dump.check_complete()?;
    dump.check_captured()?;
    ensure!(
        dump.meta.manifest_digest.is_none(),
        "approving needs a whole-bundle capture: this dump was made in Hash-Delta mode, where only the cases that differed were kept"
    );
    for sub in ["matched", "diffs"] {
        ensure!(
            !dump.dir.join(sub).is_dir(),
            "approving needs a whole-bundle capture: the dump has {sub}/, which only a Hash-Delta run writes"
        );
    }
    ensure!(
        dump.meta.capture_failures.is_empty(),
        "the dump records {} cases that could not be pictured:\n{}",
        dump.meta.capture_failures.len(),
        dump.meta.capture_failures.join("\n")
    );
    prepare_stage(stage_out, approved_dir)?;

    let recorded = dump::recorded_environment(approved_dir, &platform);
    let here = dump::normalized(&dump.meta.environment_txt);
    let whole = dump.meta.whole_run || (dump.meta.in_parts && dump.dir.join("plan.json").is_file());
    if !whole
        && !allow_mismatch
        && let Some(recorded) = &recorded
        && *recorded != here
    {
        bail!(
            "the approved images for {platform} were made on another machine, or this one has \
             changed since:\n{}\nand this is:\n{}\nApproving some cases here would mix the two. \
             Approve every case instead, which rewrites only the images that differ:\n  {}",
            dump::indented(recorded),
            dump::indented(&here),
            dump::approve_command(&platform, "")
        );
    }

    let groups: Vec<(&String, &Vec<String>)> = dump.meta.expected_cases.iter().collect();
    let packed: Vec<Result<Packed>> = groups
        .par_iter()
        .map(|(group, cases)| {
            let captured = dump
                .meta
                .captured_cases
                .get(*group)
                .map(Vec::as_slice)
                .unwrap_or_default();
            pack_group(approved_dir, dump_dir, &platform, group, cases, captured)
        })
        .collect();
    let mut packed: Vec<Packed> = packed.into_iter().collect::<Result<_>>()?;
    packed.sort_by(|a, b| a.group.cmp(&b.group));

    let mut changes = ApprovalChanges {
        schema_version: SCHEMA_VERSION,
        platform: platform.clone(),
        ..ApprovalChanges::default()
    };
    for one in &packed {
        changes.new += one.new;
        changes.changed += one.changed;
        changes.unchanged += one.unchanged;
        changes.removed += one.removed;
        if let Some(files) = &one.files {
            let path = stage_out.join(&platform).join(format!("{}.png", one.group));
            files.write(&path)?;
            changes
                .written
                .push(format!("{}/{}.png", platform, one.group));
            changes
                .written
                .push(format!("{}/{}.txt", platform, one.group));
        }
    }

    if recorded.as_deref() != Some(here.as_str()) && (whole || recorded.is_none()) {
        let path = stage_out.join(&platform).join("environment.txt");
        std::fs::create_dir_all(path.parent().unwrap_or(stage_out))?;
        std::fs::write(&path, &here).with_context(|| format!("writing {}", path.display()))?;
        changes.environment_txt = true;
        changes.written.push(format!("{platform}/environment.txt"));
    }

    if whole {
        let known: BTreeSet<&str> = dump
            .meta
            .all_expected_groups
            .iter()
            .map(String::as_str)
            .collect();
        for (group, path) in dump::files_of_platform(approved_dir, &platform)? {
            if known.contains(group.as_str()) {
                continue;
            }
            if let Ok(Some(entries)) = fluent_atlas::read_index(&path) {
                changes.removed += entries.len();
            }
            changes
                .removed_files
                .push(format!("{platform}/{group}.png"));
            changes
                .removed_files
                .push(format!("{platform}/{group}.txt"));
        }
    }

    write_json(&stage_out.join("changes.json"), &changes)?;
    let mut summary = format!(
        "staged approval for {platform}: {} new, {} changed, {} unchanged, {} removed\n  in {}",
        changes.new,
        changes.changed,
        changes.unchanged,
        changes.removed,
        dump::shown(stage_out)
    );
    if changes.written.is_empty() {
        summary.push_str("\nno file changed: the approved images were these already");
    } else {
        for file in &changes.written {
            summary.push_str(&format!("\n  wrote {file}"));
        }
    }
    for file in &changes.removed_files {
        summary.push_str(&format!("\n  removed {file} (listed, not deleted)"));
    }
    Ok(summary)
}

/// Packs one group as `store::packed` does: the cases the dump took, the
/// approved images of the cases it did not, and nothing of a case that is
/// gone, in the exact order the generator's `rows::cases` gave.
fn pack_group(
    approved_dir: &Path,
    dump_dir: &Path,
    platform: &str,
    group: &str,
    cases: &[String],
    captured_cases: &[String],
) -> Result<Packed> {
    let set = group
        .split_once('/')
        .map(|(set, _)| set)
        .ok_or_else(|| anyhow!("`{group}` is not <set>/<component>"))?;
    let golden_path = dump::approved_atlas(approved_dir, platform, group)
        .ok_or_else(|| anyhow!("`{group}` is not <set>/<component>"))?;
    // An unreadable approved atlas is an error: a partial merge that kept
    // nothing of it would silently drop every case it did not capture.
    let existing = Atlas::read_unchecked(&golden_path)?;
    let captured_path = dump::dumped_atlas(dump_dir, group)
        .ok_or_else(|| anyhow!("`{group}` is not <set>/<component>"))?;
    // The dump is untrusted input: a picture and index that disagree, or an
    // entry outside the picture, is refused rather than packed.
    let captured = Atlas::read(&captured_path)?;

    let mut pictures: BTreeMap<String, RgbaImage> = BTreeMap::new();
    if let Some(captured) = &captured {
        for entry in captured.entries() {
            let image = captured.image(&entry.name).ok_or_else(|| {
                anyhow!(
                    "{} cannot cut `{}` out",
                    captured_path.display(),
                    entry.name
                )
            })?;
            pictures.insert(entry.name.clone(), image);
        }
    }
    for case in captured_cases {
        ensure!(
            pictures.contains_key(case),
            "{} has no picture of `{case}`, which the dump says it captured",
            captured_path.display()
        );
    }

    let (mut new, mut changed, mut unchanged, mut removed) = (0, 0, 0, 0);
    let mut images = Vec::new();
    for case in cases {
        let before = existing.as_ref().and_then(|atlas| atlas.entry(case));
        match pictures.remove(case) {
            Some(picture) => {
                match before {
                    None => new += 1,
                    Some(entry) if entry.hash == pixel_hash(&picture) => unchanged += 1,
                    Some(_) => changed += 1,
                }
                images.push((case.clone(), picture));
            }
            // Not taken in this run: what was approved before stands.
            None => {
                if let Some(kept) = existing.as_ref().and_then(|atlas| atlas.image(case)) {
                    images.push((case.clone(), kept));
                }
            }
        }
    }
    if let Some(extra) = pictures.keys().next() {
        bail!(
            "{} holds `{extra}`, which is not a case of {group}",
            captured_path.display()
        );
    }
    if let Some(existing) = &existing {
        let kept: BTreeSet<&str> = images.iter().map(|(name, _)| name.as_str()).collect();
        removed += existing
            .entries()
            .iter()
            .filter(|entry| !kept.contains(entry.name.as_str()))
            .count();
    }
    let existing_entries: Option<Vec<Entry>> = existing.map(|atlas| atlas.entries().to_vec());
    let (theme, scale) = dump::theme_and_scale(set);
    let heading = format!(
        "The approved images of `{group_component}` in the {theme} theme at {scale}x, on {platform}.\n\
         Written by `FLUENT_APPROVE=1 cargo test -p fluent-gallery --test approved`, and by \
         nothing else:\nsee docs/approved-images.md.",
        group_component = group
            .split_once('/')
            .map(|(_, component)| component)
            .unwrap_or(group),
    );
    let atlas = Atlas::pack(images, dump::row_width(set))
        .map_err(|error| anyhow!("packing {}: {error:#}", dump::shown(&golden_path)))?;
    let files = if existing_entries.as_deref() == Some(atlas.entries()) {
        None
    } else {
        Some(atlas.files(&heading)?)
    };
    Ok(Packed {
        group: group.to_string(),
        new,
        changed,
        unchanged,
        removed,
        files,
    })
}

/// Empties the staging directory, unless it is the approved one or one of the
/// two holds the other: nothing here may touch the approved set.
fn prepare_stage(stage_out: &Path, approved_dir: &Path) -> Result<()> {
    let absolute = |path: &Path| -> PathBuf {
        if path.is_absolute() {
            path.to_path_buf()
        } else {
            std::env::current_dir()
                .map(|cwd| cwd.join(path))
                .unwrap_or_else(|_| path.to_path_buf())
        }
    };
    let stage = normalize(&absolute(stage_out));
    let approved = normalize(&absolute(approved_dir));
    ensure!(
        stage != approved && !stage.starts_with(&approved) && !approved.starts_with(&stage),
        "--stage-out {} and --approved-dir {} must not be or hold one another",
        stage.display(),
        approved.display()
    );
    if stage.exists() {
        std::fs::remove_dir_all(&stage).with_context(|| format!("emptying {}", stage.display()))?;
    }
    std::fs::create_dir_all(&stage).with_context(|| format!("creating {}", stage.display()))?;
    Ok(())
}

/// A path with `.` and `..` resolved and symlinks followed, as far as it
/// exists: the existing prefix is canonicalized and the rest is resolved
/// lexically. Two paths that name the same place normalize alike, which the
/// `--stage-out` guard needs.
fn normalize(path: &Path) -> PathBuf {
    let mut existing = path.to_path_buf();
    let mut rest: Vec<std::ffi::OsString> = Vec::new();
    loop {
        if let Ok(canonical) = existing.canonicalize() {
            let mut normalized = canonical;
            for component in rest.iter().rev() {
                match component.to_str() {
                    Some(".") => {}
                    Some("..") => {
                        normalized.pop();
                    }
                    _ => normalized.push(component),
                }
            }
            return normalized;
        }
        match existing.components().next_back() {
            Some(std::path::Component::Normal(name)) => {
                rest.push(name.to_os_string());
                existing.pop();
            }
            Some(std::path::Component::CurDir) => {
                rest.push(".".into());
                existing.pop();
            }
            Some(std::path::Component::ParentDir) => {
                rest.push("..".into());
                existing.pop();
            }
            _ => return path.to_path_buf(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_normalizes_past_dots_and_to_its_existing_prefix() {
        let directory =
            std::env::temp_dir().join(format!("fluent-approve-normalize-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory).expect("a directory");
        // `a` does not exist: the `..` after it is resolved lexically, and
        // the existing prefix is still followed to where it really is.
        assert_eq!(
            normalize(&directory.join("a/../b")),
            normalize(&directory.join("b"))
        );
        assert_eq!(normalize(&directory.join(".")), normalize(&directory));
        let _ = std::fs::remove_dir_all(directory);
    }
}
