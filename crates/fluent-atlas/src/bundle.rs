//! What a capture dump is: the metadata a generation host writes beside the
//! atlases it packed, and the manifest a Hash-Delta run is matched against.
//!
//! Nothing here draws: the dump is written by the `approved` test on the
//! machine that can capture (Windows, Linux or macOS) and read by
//! `fluent-approved-tool` on `mini`. The types are shared so that the two
//! agree on every field and on the JSON's spelling.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};

/// The version of the dump schema this crate reads and writes.
pub const SCHEMA_VERSION: u32 = 1;

/// The metadata of one capture dump: `meta.json` of a whole run, or the body
/// of one part's `parts/<id>.meta.json`.
///
/// `expected_cases` is the exact ordered list of cases `rows::cases` gives
/// for each `(set, component)` the dump holds, which is why the machine that
/// reads the dump never has to build `fluent-gallery` to know what belongs in
/// an atlas or in what order.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BundleMeta {
    pub schema_version: u32,
    /// `linux`, `macos` or `windows`: the platform the pictures were made on,
    /// and the approved directory they belong to.
    pub platform: String,
    /// `environment::description()` as the generation host wrote it.
    pub environment_txt: String,
    /// Whether the run took every case: nothing filtered out, nothing failed.
    pub whole_run: bool,
    /// Whether this dump was made by parts, each in its own process.
    pub in_parts: bool,
    /// How many tests a filter left out.
    pub filtered_out: usize,
    /// The cases that could not be pictured, as `<set>/<case>: why`.
    pub capture_failures: Vec<String>,
    /// `(set, component)` as `<set>/<component>` to its cases in the exact
    /// order an atlas packs them: every case of the group, whether this run
    /// took it or a filter left it out. An approval merges in this order.
    pub expected_cases: BTreeMap<String, Vec<String>>,
    /// `(set, component)` to the cases of `expected_cases` this run actually
    /// pictured, in the same order. A comparison reads only these; an
    /// approval keeps the rest from the approved atlas.
    #[serde(default)]
    pub captured_cases: BTreeMap<String, Vec<String>>,
    /// Every `(set, component)` the gallery has, whether this dump holds it
    /// or not: what a whole approval checks for stale atlases against.
    pub all_expected_groups: Vec<String>,
    /// In a Hash-Delta dump, the `approved_digest` of the manifest it was
    /// matched against.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manifest_digest: Option<String>,
}

impl BundleMeta {
    /// How many cases the dump captured, over every group it holds.
    pub fn expected_count(&self) -> usize {
        self.captured_cases.values().map(Vec::len).sum()
    }
}

/// One part's metadata, under `parts/<id>.meta.json`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PartMeta {
    /// The part's id, as `in-parts.ps1` names it: `part-01`.
    pub part: String,
    #[serde(flatten)]
    pub meta: BundleMeta,
}

/// What an `in-parts.ps1` run of every case promises to write:
/// `<dir>/plan.json`, written before the first part runs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PartPlan {
    pub schema_version: u32,
    /// The platform the parts run on.
    pub platform: String,
    /// The ids of every part, in the order they will run.
    pub parts: Vec<String>,
    /// How many cases the parts add up to.
    pub total_cases: usize,
}

/// The Hash-Delta manifest: what every approved case hashes to, on one
/// platform, and the digest of the approved set it was made from.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CaseManifest {
    pub schema_version: u32,
    pub platform: String,
    /// A digest of `<platform>/**/*.{png,txt}`: a dump matched against a
    /// manifest of another digest is stale and is refused.
    pub approved_digest: String,
    /// A digest of `<platform>/environment.txt`, if it exists.
    pub environment_sha256: String,
    /// `<set>/<case>` to the lowercase hex of `pixel_sha256` of its picture.
    pub cases: BTreeMap<String, String>,
}

/// What an approval staged, for the operator to read before committing:
/// `changes.json` beside the staged atlases.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApprovalChanges {
    pub schema_version: u32,
    pub platform: String,
    pub new: usize,
    pub changed: usize,
    pub unchanged: usize,
    pub removed: usize,
    /// The files written into the staging directory, relative to it.
    pub written: Vec<String>,
    /// The approved files that no longer have a case, relative to the
    /// approved directory. They are listed, never deleted.
    pub removed_files: Vec<String>,
    /// Whether `environment.txt` is among the staged files.
    pub environment_txt: bool,
}

/// Reads a JSON file into `T`.
pub fn read_json<T: for<'de> Deserialize<'de>>(path: &Path) -> Result<T> {
    let text =
        std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    // Windows PowerShell 5.1 writes a UTF-8 BOM with some cmdlets, and a
    // JSON reader need not accept one.
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    serde_json::from_str(text).with_context(|| format!("in {}", path.display()))
}

/// Writes `value` as pretty JSON to `path`, creating its directory.
pub fn write_json<T: Serialize>(path: &Path, value: &T) -> Result<()> {
    if let Some(directory) = path.parent() {
        std::fs::create_dir_all(directory)
            .with_context(|| format!("creating {}", directory.display()))?;
    }
    let mut text = serde_json::to_string_pretty(value).context("serializing JSON")?;
    text.push('\n');
    std::fs::write(path, text).with_context(|| format!("writing {}", path.display()))
}

/// Every file under `root` with one of `extensions`, sorted by its path
/// relative to `root`, as `/`-separated text.
pub fn files_under(root: &Path, extensions: &[&str]) -> Result<Vec<(String, PathBuf)>> {
    let mut files = Vec::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(directory) = pending.pop() {
        let entries = match std::fs::read_dir(&directory) {
            Ok(entries) => entries,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => {
                return Err(error).with_context(|| format!("listing {}", directory.display()));
            }
        };
        for entry in entries {
            let path = entry
                .with_context(|| format!("listing {}", directory.display()))?
                .path();
            if path.is_dir() {
                pending.push(path);
            } else if path
                .extension()
                .is_some_and(|extension| extensions.contains(&extension.to_string_lossy().as_ref()))
            {
                let relative = path
                    .strip_prefix(root)
                    .unwrap_or(&path)
                    .to_string_lossy()
                    .replace('\\', "/");
                files.push((relative, path));
            }
        }
    }
    files.sort();
    Ok(files)
}

/// A digest of a platform's approved set: every `.png` and `.txt` under
/// `<approved_dir>/<platform>`, by relative path and contents, in sorted
/// order. A manifest embeds it so that a set that changed under it is
/// noticed instead of matching the wrong pictures.
pub fn approved_digest(approved_dir: &Path, platform: &str) -> Result<String> {
    let root = approved_dir.join(platform);
    let mut hasher = Sha256::new();
    for (relative, path) in files_under(&root, &["png", "txt"])? {
        let bytes = std::fs::read(&path).with_context(|| format!("reading {}", path.display()))?;
        hasher.update((relative.len() as u64).to_le_bytes());
        hasher.update(relative.as_bytes());
        hasher.update((bytes.len() as u64).to_le_bytes());
        hasher.update(&bytes);
    }
    Ok(hex(&hasher.finalize().into()))
}

/// The digest of `environment.txt` of a platform, or the empty string when
/// there is none.
pub fn environment_digest(approved_dir: &Path, platform: &str) -> Result<String> {
    let path = approved_dir.join(platform).join("environment.txt");
    match std::fs::read(&path) {
        Ok(bytes) => {
            let mut hasher = Sha256::new();
            hasher.update(&bytes);
            Ok(hex(&hasher.finalize().into()))
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        Err(error) => Err(error).with_context(|| format!("reading {}", path.display())),
    }
}

fn hex(digest: &[u8; 32]) -> String {
    let mut text = String::with_capacity(64);
    for byte in digest {
        use std::fmt::Write as _;
        let _ = write!(text, "{byte:02x}");
    }
    text
}

/// Merges the metadata of every part of a dump into one, checking that the
/// parts agree about the machine and the manifest and that no group is in
/// two parts.
pub fn merge_parts(parts: Vec<PartMeta>) -> Result<BundleMeta> {
    let mut parts = parts;
    parts.sort_by(|a, b| a.part.cmp(&b.part));
    ensure!(!parts.is_empty(), "the dump has no parts");
    let first = &parts[0].meta;
    let mut merged = BundleMeta {
        schema_version: first.schema_version,
        platform: first.platform.clone(),
        environment_txt: first.environment_txt.clone(),
        whole_run: true,
        in_parts: true,
        filtered_out: 0,
        capture_failures: Vec::new(),
        expected_cases: BTreeMap::new(),
        captured_cases: BTreeMap::new(),
        all_expected_groups: first.all_expected_groups.clone(),
        manifest_digest: first.manifest_digest.clone(),
    };
    for part in &parts {
        let meta = &part.meta;
        ensure!(
            meta.platform == merged.platform,
            "{} was made on {} and another part on {}",
            part.part,
            meta.platform,
            merged.platform
        );
        ensure!(
            meta.environment_txt == merged.environment_txt,
            "{} was made on another machine than another part",
            part.part
        );
        ensure!(
            meta.manifest_digest == merged.manifest_digest,
            "{} was matched against another manifest than another part",
            part.part
        );
        ensure!(
            meta.all_expected_groups == merged.all_expected_groups,
            "{} knows other groups than another part",
            part.part
        );
        merged.whole_run &= meta.whole_run;
        merged
            .capture_failures
            .extend(meta.capture_failures.iter().cloned());
        for (group, cases) in &meta.expected_cases {
            if let Some(earlier) = merged.expected_cases.insert(group.clone(), cases.clone()) {
                bail!(
                    "{} is in two parts ({} cases here, {} there)",
                    group,
                    cases.len(),
                    earlier.len()
                );
            }
        }
        for (group, cases) in &meta.captured_cases {
            if let Some(earlier) = merged.captured_cases.insert(group.clone(), cases.clone()) {
                bail!(
                    "{} was captured in two parts ({} cases here, {} there)",
                    group,
                    cases.len(),
                    earlier.len()
                );
            }
        }
    }
    Ok(merged)
}

/// Checks a dump made by parts against its plan: every planned part is
/// there, no unplanned one is, and the parts hold as many cases as the plan
/// says. A dump without a plan is a whole-run dump and has nothing to check.
pub fn check_plan(dump_dir: &Path, parts: &[PartMeta], merged: &BundleMeta) -> Result<()> {
    let plan_path = dump_dir.join("plan.json");
    if !plan_path.is_file() {
        // A whole run has no parts. Parts without a plan cannot be told
        // complete from incomplete, and a missing part would look like one
        // that never existed.
        ensure!(
            parts.is_empty(),
            "{} is missing: a dump of {} parts cannot be told complete without it",
            plan_path.display(),
            parts.len()
        );
        return Ok(());
    }
    let plan: PartPlan = read_json(&plan_path)?;
    ensure!(
        plan.schema_version == SCHEMA_VERSION,
        "{} is schema {} and this tool is {SCHEMA_VERSION}",
        plan_path.display(),
        plan.schema_version
    );
    ensure!(
        plan.platform == merged.platform,
        "{} is of {} and the dump of {}",
        plan_path.display(),
        plan.platform,
        merged.platform
    );
    let there: std::collections::BTreeSet<&str> =
        parts.iter().map(|part| part.part.as_str()).collect();
    for planned in &plan.parts {
        ensure!(
            there.contains(planned.as_str()),
            "{} is missing: the plan has {} parts and the dump {}",
            planned,
            plan.parts.len(),
            there.len()
        );
    }
    for part in &there {
        ensure!(
            plan.parts.iter().any(|planned| planned == part),
            "{part} is not in the plan"
        );
    }
    ensure!(
        merged.expected_count() == plan.total_cases,
        "the parts hold {} cases and the plan {}",
        merged.expected_count(),
        plan.total_cases
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn meta(platform: &str, group: &str, cases: &[&str]) -> BundleMeta {
        BundleMeta {
            schema_version: SCHEMA_VERSION,
            platform: platform.to_string(),
            environment_txt: "system: Test\n".to_string(),
            whole_run: false,
            in_parts: true,
            filtered_out: 0,
            capture_failures: Vec::new(),
            expected_cases: BTreeMap::from([(
                group.to_string(),
                cases.iter().map(|case| case.to_string()).collect(),
            )]),
            captured_cases: BTreeMap::from([(
                group.to_string(),
                cases.iter().map(|case| case.to_string()).collect(),
            )]),
            all_expected_groups: vec!["light/button".to_string(), "dark/button".to_string()],
            manifest_digest: None,
        }
    }

    #[test]
    fn a_meta_is_json_with_the_fields_the_other_side_reads() {
        let text =
            serde_json::to_string(&meta("macos", "light/button", &["a", "b"])).expect("JSON");
        for field in [
            "\"schema_version\"",
            "\"platform\"",
            "\"environment_txt\"",
            "\"whole_run\"",
            "\"in_parts\"",
            "\"filtered_out\"",
            "\"capture_failures\"",
            "\"expected_cases\"",
            "\"captured_cases\"",
            "\"all_expected_groups\"",
        ] {
            assert!(text.contains(field), "{field} in {text}");
        }
        assert!(!text.contains("manifest_digest"), "{text}");
        let read: BundleMeta = serde_json::from_str(&text).expect("read back");
        assert_eq!(read, meta("macos", "light/button", &["a", "b"]));
        assert_eq!(read.expected_count(), 2);
    }

    #[test]
    fn parts_merge_and_a_group_in_two_parts_is_refused() {
        let one = PartMeta {
            part: "part-01".to_string(),
            meta: meta("windows", "light/button", &["a", "b"]),
        };
        let two = PartMeta {
            part: "part-02".to_string(),
            meta: meta("windows", "dark/button", &["c"]),
        };
        let merged = merge_parts(vec![two.clone(), one.clone()]).expect("merged");
        assert_eq!(merged.expected_count(), 3);
        assert!(merged.in_parts);
        assert!(!merged.whole_run, "no part took every case");

        let clash = PartMeta {
            part: "part-03".to_string(),
            meta: meta("windows", "light/button", &["a"]),
        };
        let error = merge_parts(vec![one, clash]).expect_err("a group twice");
        assert!(format!("{error:#}").contains("two parts"), "{error:#}");

        let elsewhere = PartMeta {
            part: "part-02".to_string(),
            meta: meta("linux", "dark/button", &["c"]),
        };
        let error = merge_parts(vec![two, elsewhere]).expect_err("two platforms");
        assert!(format!("{error:#}").contains("another part"), "{error:#}");
    }

    #[test]
    fn a_dump_is_checked_against_its_plan() {
        let directory =
            std::env::temp_dir().join(format!("fluent-atlas-plan-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory).expect("a directory");
        let plan = PartPlan {
            schema_version: SCHEMA_VERSION,
            platform: "windows".to_string(),
            parts: vec!["part-01".to_string(), "part-02".to_string()],
            total_cases: 3,
        };
        write_json(&directory.join("plan.json"), &plan).expect("written");
        let one = PartMeta {
            part: "part-01".to_string(),
            meta: meta("windows", "light/button", &["a", "b"]),
        };
        let two = PartMeta {
            part: "part-02".to_string(),
            meta: meta("windows", "dark/button", &["c"]),
        };
        let merged = merge_parts(vec![one.clone(), two.clone()]).expect("merged");
        check_plan(&directory, &[one.clone(), two], &merged).expect("complete");

        let merged = merge_parts(vec![one.clone()]).expect("one part");
        let error = check_plan(&directory, std::slice::from_ref(&one), &merged)
            .expect_err("part-02 is missing");
        assert!(format!("{error:#}").contains("part-02"), "{error:#}");

        // Parts with no plan at all are refused: a missing part would look
        // like one that never existed.
        std::fs::remove_file(directory.join("plan.json")).expect("removed");
        let merged = merge_parts(vec![one.clone()]).expect("one part");
        let error = check_plan(&directory, &[one], &merged).expect_err("no plan, but a part");
        assert!(format!("{error:#}").contains("plan.json"), "{error:#}");
        let _ = std::fs::remove_dir_all(directory);
    }

    #[test]
    fn a_json_file_with_a_byte_order_mark_is_read() {
        let directory =
            std::env::temp_dir().join(format!("fluent-atlas-bom-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory).expect("a directory");
        let path = directory.join("meta.json");
        let text = serde_json::to_string(&meta("windows", "light/button", &["a"])).expect("JSON");
        std::fs::write(&path, format!("\u{feff}{text}")).expect("written");
        let read: BundleMeta = read_json(&path).expect("read");
        assert_eq!(read.platform, "windows");
        let _ = std::fs::remove_dir_all(directory);
    }
}
