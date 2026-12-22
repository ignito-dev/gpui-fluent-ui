//! The checked-in list of known differences, and the verdict it gives a case.
//!
//! `tests/known-differences/` has one file per component, `<id>.txt`, with
//! one difference per line:
//!
//! ```text
//! <theme> <case> <property> [os=<os>]  # why it is there
//! ```
//!
//! A component's file lists only that component's cases, so adding a
//! component never touches another's list.
//!
//! A case passes when its mismatches are exactly the listed ones. A mismatch
//! that is not listed fails it, and so does a listed one that no longer
//! occurs, so the list can only shrink by someone removing a line.
//!
//! Two kinds of line are allowed without being required:
//!
//! - One whose check reads a reference PNG, where the PNG is absent.
//!   `reference/captures/` is not checked in, and the list must not go stale
//!   in a checkout that has only the manifest.
//! - One marked `os=<os>`, on any other operating system. A difference that
//!   comes from how a platform's text system shapes or rasterizes text, or
//!   from what its renderer's shaders do, is only known to occur where it
//!   was seen. On macOS a marker can also specify the CPU architecture.

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::PathBuf;

use crate::checks::CaseResult;

/// The directory of the lists, from the workspace's root.
pub const DIRECTORY: &str = "apps/gallery/tests/known-differences";

/// CoreText can give different coverage on Apple Silicon and Intel Macs.
const SYSTEMS: [&str; 5] = ["linux", "macos", "windows", "macos-aarch64", "macos-x86_64"];

fn applies_to(system: &str, os: &str, arch: &str) -> bool {
    match system.split_once('-') {
        Some((family, cpu)) => family == os && cpu == arch,
        None => system == os,
    }
}

/// A family-wide entry and an architecture-specific one cover the same
/// target. Two entries for distinct architectures are independent.
pub fn overlap(left: Option<&str>, right: Option<&str>) -> bool {
    let (Some(left), Some(right)) = (left, right) else {
        return true;
    };
    left == right
        || left
            .split_once('-')
            .is_some_and(|(family, _)| family == right)
        || right
            .split_once('-')
            .is_some_and(|(family, _)| family == left)
}

/// One line of the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Known {
    /// The file the line is in, by name: `dialog.txt`.
    pub file: String,
    pub line: usize,
    pub theme: String,
    pub case: String,
    pub property: String,
    /// The operating system the difference was seen on, when it is specific
    /// to one.
    pub os: Option<String>,
    pub reason: String,
}

impl Known {
    /// Whether the difference must occur here for the list to be current.
    fn is_required_here(&self) -> bool {
        self.os
            .as_deref()
            .is_none_or(|system| applies_to(system, std::env::consts::OS, std::env::consts::ARCH))
    }
}

impl Known {
    /// Where the line is, for a message: `known-differences/dialog.txt:12`.
    pub fn place(&self) -> String {
        format!("{DIRECTORY}/{}:{}", self.file, self.line)
    }
}

/// Reads every list. An entry that cannot be read is an error naming its
/// file and line. The lists are read when the suite starts, not compiled in,
/// so editing one needs no rebuild.
pub fn load() -> Result<Vec<Known>, String> {
    // Prebuilt desktop tests run on a different machine from Cargo.
    let directory = std::env::var_os("FLUENT_KNOWN_DIFFERENCES_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/known-differences")
        });
    let listing = std::fs::read_dir(&directory)
        .map_err(|error| format!("{DIRECTORY} cannot be read: {error}"))?;
    let mut files: Vec<PathBuf> = listing
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| path.extension().is_some_and(|extension| extension == "txt"))
        .collect();
    files.sort();
    let mut entries = Vec::new();
    for path in files {
        let file = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default()
            .to_string();
        let list = std::fs::read_to_string(&path)
            .map_err(|error| format!("{DIRECTORY}/{file} cannot be read: {error}"))?;
        entries.extend(parse(&file, &list)?);
    }
    Ok(entries)
}

fn parse(file: &str, list: &str) -> Result<Vec<Known>, String> {
    let mut entries = Vec::new();
    for (index, line) in list.lines().enumerate() {
        let number = index + 1;
        let (entry, reason) = match line.split_once('#') {
            Some((entry, reason)) => (entry.trim(), reason.trim()),
            None => (line.trim(), ""),
        };
        if entry.is_empty() {
            continue;
        }
        let fields: Vec<&str> = entry.split_whitespace().collect();
        let (theme, case, property, os) = match fields[..] {
            [theme, case, property] => (theme, case, property, None),
            [theme, case, property, os] => match os.strip_prefix("os=") {
                Some(os) if SYSTEMS.contains(&os) => (theme, case, property, Some(os)),
                _ => {
                    return Err(format!(
                        "{DIRECTORY}/{file}:{number}: `{os}` is not `os=` and one of {}",
                        SYSTEMS.join(", ")
                    ));
                }
            },
            _ => {
                return Err(format!(
                    "{DIRECTORY}/{file}:{number}: expected `<theme> <case> <property> \
                     [os=<os>]  # reason`, found `{line}`"
                ));
            }
        };
        if reason.is_empty() {
            return Err(format!(
                "{DIRECTORY}/{file}:{number}: the difference has no reason after a `#`"
            ));
        }
        entries.push(Known {
            file: file.to_string(),
            line: number,
            theme: theme.to_string(),
            case: case.to_string(),
            property: property.to_string(),
            os: os.map(str::to_string),
            reason: reason.to_string(),
        });
    }
    Ok(entries)
}

/// Judges one case in one theme: `Err` with everything that is new or stale.
pub fn judge(theme: &str, result: &CaseResult, known: &[Known]) -> Result<(), String> {
    let entries: Vec<&Known> = known
        .iter()
        .filter(|entry| entry.theme == theme && entry.case == result.case)
        .collect();
    let listed: BTreeSet<&str> = entries
        .iter()
        .map(|entry| entry.property.as_str())
        .collect();
    let found: BTreeSet<&str> = result
        .mismatches()
        .map(|check| check.property.as_str())
        .collect();

    let mut message = String::new();
    for property in found.difference(&listed) {
        let check = result
            .mismatches()
            .find(|check| check.property == *property);
        let (expected, actual) = check.map_or(("", ""), |check| (&check.expected, &check.actual));
        let _ = writeln!(
            message,
            "new difference from the reference: `{property}` is {actual}, expected {expected}\n  \
             fix the component, or list it in {DIRECTORY}/{}.txt with its cause:\n  \
             {theme} {} {property}  # ...",
            result.case.split('/').next().unwrap_or_default(),
            result.case
        );
    }
    for entry in entries {
        let occurs = found.contains(entry.property.as_str());
        let skipped = result.skipped.contains(&entry.property);
        if !occurs && !skipped && entry.is_required_here() {
            let _ = writeln!(
                message,
                "listed difference no longer occurs: `{}`\n  remove {}",
                entry.property,
                entry.place()
            );
        }
    }
    if message.is_empty() {
        return Ok(());
    }
    if let Some(image) = &result.image {
        let path = fluent_snapshot::output_dir().join(image);
        let _ = writeln!(message, "image: {}", path.display());
    }
    Err(message.trim_end().to_string())
}

/// Checks the mechanics of the list against a made-up case. Returns what is
/// wrong, if anything is.
pub fn self_check() -> Result<(), String> {
    use crate::checks::Recorder;

    let arm = Some("macos-aarch64");
    let intel = Some("macos-x86_64");
    if !applies_to("macos", "macos", "aarch64")
        || !applies_to("macos-aarch64", "macos", "aarch64")
        || applies_to("macos-aarch64", "macos", "x86_64")
        || applies_to("macos-x86_64", "windows", "x86_64")
        || overlap(arm, intel)
        || !overlap(Some("macos"), intel)
        || !overlap(arm, Some("macos"))
    {
        return Err("platform-specific differences must match the intended targets".into());
    }
    let other_os = SYSTEMS
        .iter()
        .find(|os| **os != std::env::consts::OS)
        .unwrap_or(&"linux");
    let list = format!(
        "# a comment\n\
         light a/case width  # text decides it\n\
         light a/case label.ink  # from the PNG\n\
         light a/case height os={other_os}  # seen elsewhere\n\
         dark a/case width  # another theme\n"
    );
    let known = parse("a.txt", &list)?;
    let expect = |what: &str, verdict: Result<(), String>, pass: bool| {
        if verdict.is_ok() == pass {
            Ok(())
        } else {
            Err(format!(
                "{what}: expected {}, got {verdict:?}",
                if pass { "a pass" } else { "a failure" }
            ))
        }
    };
    let case = |mismatches: &[&str], skipped: &[&str]| {
        let mut rec = Recorder::new("a/case");
        rec.px("depth", 1., 1.);
        for property in mismatches {
            rec.px(property, 1., 2.);
        }
        for property in skipped {
            rec.png_skipped(property);
        }
        rec.finish()
    };

    expect(
        "exactly the listed differences",
        judge("light", &case(&["width", "label.ink"], &[]), &known),
        true,
    )?;
    expect(
        "a difference that is not listed",
        judge(
            "light",
            &case(&["width", "label.ink", "depth2"], &[]),
            &known,
        ),
        false,
    )?;
    expect(
        "a listed difference that no longer occurs",
        judge("light", &case(&["label.ink"], &[]), &known),
        false,
    )?;
    expect(
        "a listed PNG difference whose PNG is absent",
        judge("light", &case(&["width"], &["label.ink"]), &known),
        true,
    )?;
    expect(
        "a difference listed for another system, occurring here too",
        judge(
            "light",
            &case(&["width", "label.ink", "height"], &[]),
            &known,
        ),
        true,
    )?;
    expect(
        "a difference listed for another theme only",
        judge("high-contrast", &case(&["width"], &[]), &known),
        false,
    )?;
    expect(
        "a line with no reason",
        parse("a.txt", "light a/case width\n").map(|_| ()),
        false,
    )?;
    expect(
        "a line with a system that does not exist",
        parse("a.txt", "light a/case width os=beos  # no\n").map(|_| ()),
        false,
    )
}
