//! Reading a capture dump, and the names of the platforms and sets.

use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result, bail, ensure};
use fluent_atlas::bundle::{
    BundleMeta, PartMeta, SCHEMA_VERSION, check_plan, merge_parts, read_json,
};

/// The platforms that each have an approved set.
pub const PLATFORMS: [&str; 3] = ["linux", "macos", "windows"];

/// A capture dump: a whole run's `meta.json`, or the merged `parts/*.meta.json`
/// of a run by parts, with the directory they are in.
pub struct Dump {
    pub dir: PathBuf,
    pub meta: BundleMeta,
    pub parts: Vec<PartMeta>,
}

impl Dump {
    /// Reads the dump at `dir`. An error is a dump that is missing, of
    /// another schema, or whose parts disagree.
    pub fn load(dir: &Path) -> Result<Self> {
        let meta_path = dir.join("meta.json");
        let parts_dir = dir.join("parts");
        let mut parts = Vec::new();
        if parts_dir.is_dir() {
            let mut paths: Vec<PathBuf> = std::fs::read_dir(&parts_dir)
                .with_context(|| format!("listing {}", parts_dir.display()))?
                .flatten()
                .map(|entry| entry.path())
                .filter(|path| {
                    path.extension()
                        .is_some_and(|extension| extension == "json")
                })
                .collect();
            paths.sort();
            for path in paths {
                parts.push(read_json::<PartMeta>(&path)?);
            }
        }
        let meta = if meta_path.is_file() {
            ensure!(
                parts.is_empty(),
                "{} and {} both exist: a dump is whole or by parts, not both",
                meta_path.display(),
                parts_dir.display()
            );
            read_json::<BundleMeta>(&meta_path)?
        } else {
            ensure!(
                !parts.is_empty(),
                "{} has no meta.json and no parts/*.meta.json",
                dir.display()
            );
            merge_parts(parts.clone())?
        };
        ensure!(
            meta.schema_version == SCHEMA_VERSION,
            "{} is schema {} and this tool is {SCHEMA_VERSION}",
            dir.display(),
            meta.schema_version
        );
        Ok(Self {
            dir: dir.to_path_buf(),
            meta,
            parts,
        })
    }

    /// Checks a dump made by parts against its plan: every part present, and
    /// as many cases as the plan says.
    pub fn check_complete(&self) -> Result<()> {
        check_plan(&self.dir, &self.parts, &self.meta)
    }

    /// Checks that the dump recorded cases at all, that what it captured is
    /// part of what it expected, and that every recorded failure belongs to a
    /// group it captured. A run whose filter matched nothing, whose captures
    /// were all skipped, or whose last case of a group panicked, used to read
    /// as an empty dump that passed.
    pub fn check_captured(&self) -> Result<()> {
        ensure!(
            !self.meta.expected_cases.is_empty(),
            "the dump holds no group"
        );
        ensure!(
            !self.meta.captured_cases.is_empty(),
            "the dump captured no case: the filter matched nothing, or every capture was skipped"
        );
        for (group, cases) in &self.meta.captured_cases {
            let expected = self.meta.expected_cases.get(group).with_context(|| {
                format!("the dump captured `{group}`, which it does not expect")
            })?;
            let expected: std::collections::BTreeSet<&str> =
                expected.iter().map(String::as_str).collect();
            for case in cases {
                ensure!(
                    expected.contains(case.as_str()),
                    "{group} captured `{case}`, which is not a case of it"
                );
            }
        }
        for failure in &self.meta.capture_failures {
            let name = failure
                .split_once(": ")
                .map(|(name, _)| name)
                .unwrap_or(failure);
            let group = group_of(name).unwrap_or_default();
            ensure!(
                self.meta.captured_cases.contains_key(&group),
                "the dump records a failure of `{name}`, which is in no captured group"
            );
        }
        Ok(())
    }

    /// The platform the pictures are for, checked against `--expect-platform`
    /// when it was given.
    pub fn platform(&self, expect: Option<&str>) -> Result<&str> {
        let platform = self.meta.platform.as_str();
        ensure!(
            PLATFORMS.contains(&platform),
            "the dump says its platform is `{platform}`, which is not one of {}",
            PLATFORMS.join(", ")
        );
        if let Some(expect) = expect {
            ensure!(
                expect == platform,
                "the dump is of {platform} and --expect-platform says {expect}"
            );
        }
        Ok(platform)
    }
}

/// Checks that `platform` names one of the three.
pub fn check_platform(platform: &str) -> Result<()> {
    if !PLATFORMS.contains(&platform) {
        bail!(
            "`{platform}` is not a platform: one of {}",
            PLATFORMS.join(", ")
        );
    }
    Ok(())
}

/// The theme and scale of a set directory: `light-2x` is the light theme at
/// 2x, and `light`, `dark` and `high-contrast` are at 1x.
pub fn theme_and_scale(set: &str) -> (&str, u32) {
    match set.strip_suffix("-2x") {
        Some(theme) => (theme, 2),
        None => (set, 1),
    }
}

/// How wide a row of an atlas of `set` is, as `store.rs` packs it.
pub fn row_width(set: &str) -> u32 {
    1024 * theme_and_scale(set).1
}

/// How much a failure of `set` is enlarged: twice at 2x, four times at 1x.
pub fn zoom(set: &str) -> u32 {
    if theme_and_scale(set).1 > 1 { 2 } else { 4 }
}

/// The atlas of `group` (`<set>/<component>`) in an approved directory.
pub fn approved_atlas(approved_dir: &Path, platform: &str, group: &str) -> Option<PathBuf> {
    let (set, component) = group.split_once('/')?;
    Some(
        approved_dir
            .join(platform)
            .join(set)
            .join(format!("{component}.png")),
    )
}

/// The atlas of `group` in a capture dump.
pub fn dumped_atlas(dump_dir: &Path, group: &str) -> Option<PathBuf> {
    let (set, component) = group.split_once('/')?;
    Some(dump_dir.join(set).join(format!("{component}.png")))
}

/// Every atlas of one platform in an approved directory, as
/// `(<set>/<component>, path)`, sorted.
pub fn files_of_platform(approved_dir: &Path, platform: &str) -> Result<Vec<(String, PathBuf)>> {
    let root = approved_dir.join(platform);
    let mut atlases = Vec::new();
    for (relative, path) in fluent_atlas::bundle::files_under(&root, &["png"])? {
        let group = relative.trim_end_matches(".png").to_string();
        atlases.push((group, path));
    }
    atlases.sort();
    Ok(atlases)
}

/// `text` as the approved set records it: whatever a checkout did to its
/// line endings.
pub fn normalized(text: &str) -> String {
    text.replace("\r\n", "\n")
}

/// The `environment.txt` of a platform, normalized, if there is one.
pub fn recorded_environment(approved_dir: &Path, platform: &str) -> Option<String> {
    std::fs::read_to_string(approved_dir.join(platform).join("environment.txt"))
        .ok()
        .map(|text| normalized(&text))
}

/// The `(set, component)` a case name belongs to: `light/button/rest` is
/// `light/button`.
pub fn group_of(name: &str) -> Option<String> {
    let mut segments = name.split('/');
    Some(format!("{}/{}", segments.next()?, segments.next()?))
}

/// The command that approves one case, as the shell of `platform` takes it.
/// An empty `case` approves whatever a run selects, as `store.rs` suggests.
pub fn approve_command(platform: &str, case: &str) -> String {
    let base = "cargo test -p fluent-gallery --test approved";
    let command = if case.is_empty() {
        base.to_string()
    } else {
        format!("{base} -- --exact {case}")
    };
    if platform == "windows" {
        format!("$env:FLUENT_APPROVE=1; {command}; Remove-Item Env:FLUENT_APPROVE")
    } else {
        format!("FLUENT_APPROVE=1 {command}")
    }
}

/// A path as a person would type it: relative to the current directory
/// where it is under it.
pub fn shown(path: &Path) -> String {
    let relative = std::env::current_dir()
        .ok()
        .and_then(|cwd| path.strip_prefix(cwd).ok().map(Path::to_path_buf))
        .unwrap_or_else(|| path.to_path_buf());
    relative.display().to_string().replace('\\', "/")
}

/// `text`, each line two spaces in.
pub fn indented(text: &str) -> String {
    text.lines()
        .map(|line| format!("  {line}"))
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_approve_command_is_the_shells_and_has_no_exact_without_a_case() {
        assert_eq!(
            approve_command("linux", ""),
            "FLUENT_APPROVE=1 cargo test -p fluent-gallery --test approved"
        );
        assert_eq!(
            approve_command("windows", ""),
            "$env:FLUENT_APPROVE=1; cargo test -p fluent-gallery --test approved; Remove-Item Env:FLUENT_APPROVE"
        );
        assert!(
            approve_command("macos", "light/button/rest").contains("-- --exact light/button/rest")
        );
    }

    #[test]
    fn a_case_belongs_to_its_first_two_segments() {
        assert_eq!(
            group_of("light/button/primary/rest").as_deref(),
            Some("light/button")
        );
        assert_eq!(group_of("light"), None);
    }
}
