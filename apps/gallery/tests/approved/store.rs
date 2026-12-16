//! Where the approved images are, what a failing case leaves to look at, and
//! the one way an approved image is replaced.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, OnceLock};

use fluent_gallery::pages::{self, Page};
use fluent_snapshot::approved::{
    Atlas, Entry, Files, pixel_hash, pixel_sha256, read_index, sha256_hex,
};
use fluent_snapshot::bundle::{
    BundleMeta, CaseManifest, PartMeta, SCHEMA_VERSION, read_json, write_json,
};
use fluent_snapshot::reference::theme_slug;
use fluent_snapshot::{compare, environment, output_dir, write_side_by_side};
use gpui_fluent_ui::theme::FluentAppearance;
use image::RgbaImage;

/// The variable that makes a run approve: see [`approving`].
pub const APPROVE: &str = "FLUENT_APPROVE";

/// The variable that overrides where the approved images live: see [`root`].
pub const DIR: &str = "FLUENT_APPROVED_IMAGES_DIR";

/// The variable that requires the approved-images directory to be present:
/// see [`required`].
pub const REQUIRE: &str = "FLUENT_REQUIRE_APPROVED_IMAGES";

/// The variable that says an approving run is one part of a run of every
/// case: see [`in_parts`].
pub const IN_PARTS: &str = "FLUENT_APPROVE_IN_PARTS";

/// The variable that turns a run into a capture dump: the directory the
/// packed atlases and their metadata are written to. See [`capture`].
pub const CAPTURE_OUT: &str = "FLUENT_CAPTURE_OUT";

/// The variable that chooses the dump's encoding: `fast-png` is the only
/// one, and the default.
pub const CAPTURE_FORMAT: &str = "FLUENT_CAPTURE_FORMAT";

/// The variable that tags a dump as one part of a run by parts.
pub const CAPTURE_PART: &str = "FLUENT_CAPTURE_PART";

/// The variable that matches a dump against a Hash-Delta manifest.
pub const CAPTURE_MANIFEST: &str = "FLUENT_CAPTURE_MANIFEST";

/// The variable that skips `approved_images_agree_with_their_indexes`, for a
/// host that runs `fluent-approved-tool verify-store` instead.
pub const SKIP_STORE_WHOLE: &str = "FLUENT_SKIP_STORE_WHOLE";

/// The platforms that each have an approved set.
pub const PLATFORMS: [&str; 3] = ["linux", "macos", "windows"];

/// The file in a platform's directory that says where its set was made.
const ENVIRONMENT: &str = "environment.txt";

/// How wide a row of an atlas is, in logical pixels.
const ROW_WIDTH: u32 = 1024;

/// One theme at one scale: a directory of a platform's approved set.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Set {
    pub theme: FluentAppearance,
    /// Device pixels per logical pixel.
    pub scale: u32,
}

/// The sets every platform has.
///
/// Every case is pictured at 1x in each theme, and at 2x in the light theme.
/// Scale changes how a glyph and a curve are rasterized, and theme changes
/// which colours they are drawn in, and the two do not combine into anything
/// either alone does not show: 2x in one theme covers the rasterization, at a
/// third of what 2x in all three would add to the repository.
pub const SETS: [Set; 4] = [
    Set {
        theme: FluentAppearance::Light,
        scale: 1,
    },
    Set {
        theme: FluentAppearance::Dark,
        scale: 1,
    },
    Set {
        theme: FluentAppearance::HighContrast,
        scale: 1,
    },
    Set {
        theme: FluentAppearance::Light,
        scale: 2,
    },
];

impl Set {
    /// The set's directory, and the first segment of its tests' names:
    /// `light`, `dark`, `high-contrast`, `light-2x`.
    pub fn slug(&self) -> String {
        match self.scale {
            1 => theme_slug(self.theme).to_string(),
            scale => format!("{}-{scale}x", theme_slug(self.theme)),
        }
    }
}

/// Whether this run was asked to approve: `FLUENT_APPROVE=1` in the
/// environment, and nothing else. A value that is not `1` is refused rather
/// than guessed at.
pub fn approving() -> Result<bool, String> {
    match std::env::var(APPROVE) {
        Err(_) => Ok(false),
        Ok(value) if value == "1" => Ok(true),
        Ok(value) if value.is_empty() || value == "0" => Ok(false),
        Ok(value) => Err(format!(
            "{APPROVE} is `{value}`: set it to 1 to approve, or leave it unset to compare"
        )),
    }
}

/// Whether this run requires the approved-images directory to exist:
/// `FLUENT_REQUIRE_APPROVED_IMAGES=1` in the environment. When unset, empty,
/// or `0`, a non-approving run skips pixel and atlas verification when the
/// companion golden-atlas directory is absent.
pub fn required() -> Result<bool, String> {
    match std::env::var(REQUIRE) {
        Err(_) => Ok(false),
        Ok(value) if value == "1" => Ok(true),
        Ok(value) if value.is_empty() || value == "0" => Ok(false),
        Ok(value) => Err(format!(
            "{REQUIRE} is `{value}`: set it to 1 to require the approved images directory, or \
             leave it unset"
        )),
    }
}

/// Whether this run is one part of a run that takes every case, a part at a
/// time: `FLUENT_APPROVE_IN_PARTS=1`, which only
/// `tools/approved-images/in-parts.ps1` sets. One process cannot hold the
/// whole set on Windows, so there "every case" is many filtered runs, and
/// each of them may replace a set made on another machine as a run of every
/// case may.
fn in_parts() -> bool {
    std::env::var(IN_PARTS).is_ok_and(|value| value == "1")
}

/// Where `platform`'s approved set says it was made, if it says.
fn recorded(platform: &str) -> Option<String> {
    let record = root().join(platform).join(ENVIRONMENT);
    // As it was written, whatever a checkout did to its line endings.
    std::fs::read_to_string(record)
        .ok()
        .map(|text| text.replace("\r\n", "\n"))
}

/// The workspace's root, as the file system names it.
fn workspace() -> PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    match root.canonicalize() {
        // Windows names a canonical path `\\?\C:\...`, which is the same
        // place as `C:\...` and reads worse.
        Ok(canonical) => match canonical
            .to_str()
            .and_then(|text| text.strip_prefix(r"\\?\"))
        {
            Some(plain) => PathBuf::from(plain),
            None => canonical,
        },
        Err(_) => root,
    }
}

/// The directory every platform's approved set is under:
/// `FLUENT_APPROVED_IMAGES_DIR` when set and non-empty, otherwise
/// `apps/gallery/tests/approved-images` in this workspace.
pub fn root() -> PathBuf {
    match std::env::var_os(DIR) {
        Some(directory) if !directory.is_empty() => {
            let path = PathBuf::from(directory);
            if path.is_absolute() {
                path
            } else {
                workspace().join(path)
            }
        }
        _ => workspace().join("apps/gallery/tests/approved-images"),
    }
}

/// Whether the resolved approved-images directory exists on disk.
pub fn is_present() -> bool {
    root().is_dir()
}

/// Diagnostic explaining how to supply the companion approved-images bundle.
pub fn missing_directory_reason() -> String {
    format!(
        "approved images directory not found at {}. Provide the companion golden-atlas bundle \
         via {DIR}=/path/to/gpui-fluent-approved-images or place it under \
         apps/gallery/tests/approved-images/ (set {REQUIRE}=1 to fail when absent)",
        shown(&root())
    )
}

/// The atlas of one component in one set on one platform.
pub fn atlas_path(platform: &str, set: Set, slug: &str) -> PathBuf {
    root()
        .join(platform)
        .join(set.slug())
        .join(format!("{slug}.png"))
}

/// A path as a person would type it: from the workspace's root where it is
/// under it.
pub fn shown(path: &Path) -> String {
    let relative = path.strip_prefix(workspace()).unwrap_or(path);
    relative.display().to_string().replace('\\', "/")
}

/// The command that approves what `filter` selects, as this platform's shell
/// takes it.
pub fn approve_command(filter: &str) -> String {
    let command = format!("cargo test -p fluent-gallery --test approved -- {filter}");
    let command = command.trim_end_matches([' ', '-']).to_string();
    if cfg!(target_os = "windows") {
        format!("$env:{APPROVE}=1; {command}; Remove-Item Env:{APPROVE}")
    } else {
        format!("{APPROVE}=1 {command}")
    }
}

/// An approved atlas as a run found it: the atlas, none, or why it could not
/// be read.
type Found = Result<Option<Atlas>, String>;

/// What a run holds of one component in one set, while cases of it are still
/// to finish.
#[derive(Default)]
struct Group {
    /// How many of its cases the run has yet to finish: see [`Unfinished`].
    unfinished: usize,
    /// Its approved atlas on this platform, read by the first case that is
    /// compared with it.
    approved: Arc<OnceLock<Found>>,
    /// The pictures an approving run has taken of it and not yet packed,
    /// each with its case's name.
    offered: Vec<(String, RgbaImage)>,
    /// The cases that ran, whether they were pictured or not, in no order:
    /// a capture dump lists them in `rows::cases` order.
    ran: BTreeSet<String>,
    /// In a Hash-Delta capture dump, the cases that matched the manifest,
    /// each with its SHA-256, and whose pixels were dropped.
    matched: Vec<(String, String)>,
}

/// The components and sets that have cases still to finish, or pictures
/// still to pack.
///
/// One platform's atlases are 2.6 GB decoded (Linux, 26,144 cases), and the
/// pictures they are packed from 3.5 GB, so neither is kept for the whole
/// run: a group is dropped with its last case.
static GROUPS: LazyLock<Mutex<HashMap<(Set, &'static str), Group>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

fn groups() -> MutexGuard<'static, HashMap<(Set, &'static str), Group>> {
    GROUPS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// One case of a component in a set that the run has yet to finish.
///
/// `main` makes one for each test before the run starts and gives it to the
/// test's body, so one exists for as long as its case is still to come: the
/// runner drops the tests a filter leaves out before it runs any, and each
/// of the others when it has run. Counting them is how the run knows a
/// component's last case in a set, whatever was filtered and on however
/// many threads. Until then the component's approved atlas is held, read
/// once; with the last case it is dropped, and an approving run packs the
/// pictures it took of the component.
pub struct Unfinished {
    set: Set,
    slug: &'static str,
}

impl Unfinished {
    /// Counts one case of the component `slug` in `set` as still to come.
    pub fn new(set: Set, slug: &'static str) -> Self {
        groups().entry((set, slug)).or_default().unfinished += 1;
        Self { set, slug }
    }

    /// The case has finished, whether it passed or failed.
    ///
    /// If it was the last of its component in its set, the pictures an
    /// approving run took of the component are packed here, on this thread,
    /// and only what [`approve`] will write is kept.
    pub fn finished(self) {
        let (set, slug) = (self.set, self.slug);
        drop(self);
        let group = {
            let mut groups = groups();
            // Other cases are still to come, or it held nothing and is
            // gone already.
            if groups
                .get(&(set, slug))
                .is_none_or(|group| group.unfinished > 0)
            {
                return;
            }
            groups.remove(&(set, slug))
        };
        let Some(group) = group else { return };
        // Outside the lock: the other threads go on taking pictures.
        if let Some(capture) = capture() {
            capture_group(capture, set, slug, group);
        } else {
            pack(set, slug, group.offered);
        }
    }
}

impl Drop for Unfinished {
    /// Counts the case as no longer to come, and with the last one drops the
    /// approved atlas. This is all that happens for a test that a filter
    /// left out or that panicked. Pictures are not packed here, where a
    /// panic may be unwinding: [`Unfinished::finished`] does that, or
    /// [`approve`] for a component whose last case panicked.
    fn drop(&mut self) {
        let mut groups = groups();
        let Some(group) = groups.get_mut(&(self.set, self.slug)) else {
            return;
        };
        group.unfinished = group.unfinished.saturating_sub(1);
        // A capture dump keeps what ran and matched until `finished` packs it,
        // even when no picture was offered.
        if group.unfinished == 0
            && group.offered.is_empty()
            && group.matched.is_empty()
            && group.ran.is_empty()
        {
            groups.remove(&(self.set, self.slug));
        }
    }
}

/// A capture dump: where its atlases and metadata are written, and what the
/// run has recorded so far.
struct Capture {
    out: PathBuf,
    /// The part of a run by parts, if this process is one.
    part: Option<String>,
    /// The Hash-Delta manifest, when the run is matched against one.
    manifest: Option<CaseManifest>,
    tally: Mutex<CaptureTally>,
}

/// What a capture run has recorded, guarded by [`Capture::tally`].
#[derive(Default)]
struct CaptureTally {
    /// `(set, component)` to every case of the group, in `rows::cases` order.
    groups: BTreeMap<String, Vec<String>>,
    /// `(set, component)` to the cases that ran, in the same order.
    captured: BTreeMap<String, Vec<String>>,
    /// The cases that could not be pictured, as `<set>/<case>: why`.
    failures: Vec<String>,
    /// Groups that could not be packed or written.
    errors: Vec<String>,
}

/// The capture dump this process writes, when `FLUENT_CAPTURE_OUT` asks for
/// one: read once, from the environment, and shared by every thread.
static CAPTURE: OnceLock<Option<Capture>> = OnceLock::new();

/// The capture dump of this run, if it is one.
fn capture() -> Option<&'static Capture> {
    CAPTURE
        .get_or_init(|| {
            let out = std::env::var_os(CAPTURE_OUT)
                .filter(|value| !value.is_empty())
                .map(PathBuf::from)?;
            let format = std::env::var(CAPTURE_FORMAT).unwrap_or_else(|_| "fast-png".to_string());
            if format != "fast-png" {
                eprintln!("{CAPTURE_FORMAT} is `{format}`: the only capture format is `fast-png`");
                std::process::exit(1);
            }
            let part = std::env::var(CAPTURE_PART)
                .ok()
                .filter(|value| !value.is_empty());
            let manifest = std::env::var_os(CAPTURE_MANIFEST)
                .filter(|value| !value.is_empty())
                .map(PathBuf::from)
                .map(|path| {
                    let manifest: CaseManifest = read_json(&path).unwrap_or_else(|error| {
                        eprintln!("{error:#}");
                        std::process::exit(1)
                    });
                    if manifest.schema_version != SCHEMA_VERSION {
                        eprintln!(
                            "{} is schema {} and this test is {SCHEMA_VERSION}",
                            path.display(),
                            manifest.schema_version
                        );
                        std::process::exit(1);
                    }
                    let platform = environment::platform();
                    if manifest.platform != platform {
                        eprintln!(
                            "{} is a manifest of {} and this run captures {platform}",
                            path.display(),
                            manifest.platform
                        );
                        std::process::exit(1);
                    }
                    manifest
                });
            Some(Capture {
                out,
                part,
                manifest,
                tally: Mutex::new(CaptureTally::default()),
            })
        })
        .as_ref()
}

/// Whether this run writes a capture dump instead of comparing or approving.
pub fn capturing() -> bool {
    capture().is_some()
}

/// Whether the run was asked to leave `approved_images_agree_with_their_indexes`
/// out, because another host verifies the store: `FLUENT_SKIP_STORE_WHOLE=1`.
pub fn skip_store_whole() -> bool {
    std::env::var(SKIP_STORE_WHOLE).is_ok_and(|value| value == "1")
}

/// Keeps one pictured case of a capture dump: its pixels if they differ from
/// the manifest (or there is none), and its hash if they match.
///
/// A matching case's picture is dropped here, which is the point of Hash-Delta
/// mode: the generator holds no golden atlas and sends no image bytes for a
/// case that did not change.
pub fn keep(case_of: &Unfinished, case: &str, picture: RgbaImage) {
    let (set, slug) = (case_of.set, case_of.slug);
    let matching = capture().and_then(|capture| {
        let manifest = capture.manifest.as_ref()?;
        let hash = sha256_hex(&pixel_sha256(&picture));
        let key = format!("{}/{case}", set.slug());
        (manifest.cases.get(&key) == Some(&hash)).then_some(hash)
    });
    let mut groups = groups();
    let group = groups.entry((set, slug)).or_default();
    group.ran.insert(case.to_string());
    match matching {
        Some(hash) => group.matched.push((case.to_string(), hash)),
        None => group.offered.push((case.to_string(), picture)),
    }
}

/// Records a case of a capture dump that could not be pictured.
pub fn capture_failed(case_of: &Unfinished, case: &str, why: &str) {
    let (set, slug) = (case_of.set, case_of.slug);
    let set_slug = set.slug();
    groups()
        .entry((set, slug))
        .or_default()
        .ran
        .insert(case.to_string());
    if let Some(capture) = capture() {
        capture
            .tally
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .failures
            .push(format!("{set_slug}/{case}: {why}"));
    }
}

/// Packs and writes one group of a capture dump, and records what it holds.
fn capture_group(capture: &Capture, set: Set, slug: &'static str, group: Group) {
    let set_slug = set.slug();
    let ordered: Vec<String> = pages::pictured()
        .find(|page| page.slug == slug)
        .map(|page| {
            crate::rows::cases(page, set)
                .into_iter()
                .map(|(case, _)| case.name().to_string())
                .collect()
        })
        .unwrap_or_default();
    let captured: Vec<String> = ordered
        .iter()
        .filter(|name| group.ran.contains(*name))
        .cloned()
        .collect();
    let mut outcome: Result<(), String> = Ok(());
    if !group.matched.is_empty() {
        let path = capture
            .out
            .join("matched")
            .join(format!("{set_slug}__{slug}.txt"));
        let text: String = group
            .matched
            .iter()
            .map(|(case, hash)| format!("{case} {hash}\n"))
            .collect();
        outcome = write_text(&path, &text);
    }
    if !group.offered.is_empty() {
        // In Hash-Delta mode only what differed is written, under `diffs/`.
        let directory = if capture.manifest.is_some() {
            capture.out.join("diffs")
        } else {
            capture.out.clone()
        };
        let path = directory.join(&set_slug).join(format!("{slug}.png"));
        outcome = outcome.and_then(|()| {
            let atlas = Atlas::pack(group.offered, ROW_WIDTH * set.scale)
                .map_err(|error| format!("{error:#}"))?;
            atlas
                .files_fast("")
                .map_err(|error| format!("{error:#}"))?
                .write(&path)
                .map_err(|error| format!("{error:#}"))
        });
    }
    let mut tally = capture
        .tally
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let group = format!("{set_slug}/{slug}");
    tally.groups.insert(group.clone(), ordered);
    tally.captured.insert(group, captured);
    if let Err(error) = outcome {
        tally.errors.push(format!("{set_slug}/{slug}: {error}"));
    }
}

fn write_text(path: &Path, text: &str) -> Result<(), String> {
    if let Some(directory) = path.parent() {
        std::fs::create_dir_all(directory).map_err(|error| error.to_string())?;
    }
    std::fs::write(path, text).map_err(|error| error.to_string())
}

/// Every `(set, component)` the gallery has: what a whole approval checks a
/// platform's directory for stale atlases against.
fn all_groups() -> Vec<String> {
    let mut groups = Vec::new();
    for set in SETS {
        for page in pages::pictured() {
            groups.push(format!("{}/{}", set.slug(), page.slug));
        }
    }
    groups
}

/// Writes the dump's metadata, after its atlases: `meta.json`, or
/// `parts/<id>.meta.json` for one part of a run by parts.
pub fn finish_capture(
    filtered_out: usize,
    failed: usize,
    ignored: usize,
) -> Result<String, String> {
    let capture = capture().ok_or("this run is not a capture dump")?;
    // A case that panicked never called `finished`, and the group it was of
    // is still held: write it here, so a dump is not quietly short a group.
    let left = std::mem::take(&mut *groups());
    for ((set, slug), group) in left {
        capture_group(capture, set, slug, group);
    }
    // Skipped captures (no renderer, or a filtered run) are not a dump: the
    // tool would compare fewer cases and could pass.
    if ignored > 0 {
        return Err(format!(
            "{ignored} cases were ignored (skipped): a capture run needs every case"
        ));
    }
    let tally = std::mem::take(
        &mut *capture
            .tally
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()),
    );
    if !tally.errors.is_empty() {
        return Err(format!(
            "{} groups could not be written:\n{}",
            tally.errors.len(),
            tally.errors.join("\n")
        ));
    }
    // Every failed case must be one the dump records: a panic fails a test
    // without a reason to write, and must not read as a pass.
    if failed > tally.failures.len() {
        return Err(format!(
            "{failed} cases failed and {} are recorded as not pictured: one failed without a reason, and the dump would look whole",
            tally.failures.len()
        ));
    }
    let groups = tally.groups.len();
    let meta = BundleMeta {
        schema_version: SCHEMA_VERSION,
        platform: environment::platform().to_string(),
        environment_txt: environment::description(),
        // Every case ran, and every one was pictured.
        whole_run: filtered_out == 0 && failed == 0 && ignored == 0,
        in_parts: capture.part.is_some(),
        filtered_out,
        capture_failures: tally.failures,
        expected_cases: tally.groups,
        captured_cases: tally.captured,
        all_expected_groups: all_groups(),
        manifest_digest: capture
            .manifest
            .as_ref()
            .map(|manifest| manifest.approved_digest.clone()),
    };
    let path = match &capture.part {
        Some(part) => capture.out.join("parts").join(format!("{part}.meta.json")),
        None => capture.out.join("meta.json"),
    };
    let written = match &capture.part {
        Some(part) => write_json(
            &path,
            &PartMeta {
                part: part.clone(),
                meta: meta.clone(),
            },
        ),
        None => write_json(&path, &meta),
    };
    written.map_err(|error| format!("{error:#}"))?;
    Ok(format!("captured {groups} groups into {}", shown(&path)))
}

/// The approved atlas of one component in one set on this platform, which
/// the cases of the component still to come keep.
fn approved(case_of: &Unfinished) -> Arc<OnceLock<Found>> {
    let (set, slug) = (case_of.set, case_of.slug);
    let approved = groups().entry((set, slug)).or_default().approved.clone();
    // Read outside the lock, by whichever case of the component comes
    // first; the others wait for that one and not for one another's.
    approved.get_or_init(|| {
        let path = atlas_path(environment::platform(), set, slug);
        Atlas::read(&path).map_err(|error| format!("{error:#}"))
    });
    approved
}

/// Where a failing case's images go.
fn failure_paths(set: Set, case: &str) -> (PathBuf, PathBuf) {
    let directory = output_dir()
        .join("approved")
        .join(environment::platform())
        .join(set.slug());
    let name = case.replace('/', "__");
    (
        directory.join(format!("{name}.png")),
        directory.join(format!("{name}.new.png")),
    )
}

/// Compares the picture of one case with its approved image, exactly.
///
/// A case that differs, or that has no approved image, fails, and leaves the
/// new picture under `target/fluent-snapshot/approved/` for a person to
/// look at, beside the approved one and a map of where they differ when
/// there is an approved one. Nothing here writes to the approved set.
pub fn check(case_of: &Unfinished, case: &str, picture: &RgbaImage) -> Result<(), String> {
    let (set, slug) = (case_of.set, case_of.slug);
    let platform = environment::platform();
    let (sheet, new) = failure_paths(set, case);
    // Only the cases that fail now have images there.
    let _ = std::fs::remove_file(&sheet);
    let _ = std::fs::remove_file(&new);

    let test = format!("{}/{case}", set.slug());
    let how_to_approve = format!(
        "  if the new image is right, approve it:\n  {}",
        approve_command(&format!("--exact {test}"))
    );
    let save_new = || match save(picture, &new) {
        Ok(()) => format!("  new image: {}", shown(&new)),
        Err(error) => format!("  the new image could not be written: {error}"),
    };

    let found = approved(case_of);
    let atlas = match found.get().expect("the atlas was just read") {
        Err(error) => {
            return Err(format!(
                "the approved images of `{slug}` for {platform} cannot be read: {error}"
            ));
        }
        Ok(None) => {
            return Err(format!(
                "no approved image for {platform}: there is no {}\n{}\n{how_to_approve}",
                shown(&atlas_path(platform, set, slug)),
                save_new()
            ));
        }
        Ok(Some(atlas)) => atlas,
    };
    let Some(expected) = atlas.image(case) else {
        return Err(format!(
            "no approved image for {platform}: {} does not have the case\n{}\n{how_to_approve}",
            shown(&atlas_path(platform, set, slug)),
            save_new()
        ));
    };

    // The same bytes are the same picture, which is nearly every case of
    // nearly every run: only one that differs is gone through pixel by pixel.
    if picture.dimensions() == expected.dimensions() && picture.as_raw() == expected.as_raw() {
        return Ok(());
    }
    let diff = compare(picture, &expected);
    if diff.is_match() {
        return Ok(());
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
    // Enlarged until a pixel can be seen, which at 2x it nearly can already.
    let zoom = if set.scale > 1 { 2 } else { 4 };
    let looked_at = match write_side_by_side(picture, &expected, zoom, &sheet) {
        Ok(()) => format!(
            "  new, approved and where they differ, side by side: {}",
            shown(&sheet)
        ),
        Err(error) => format!("  the comparison image could not be written: {error:#}"),
    };
    Err(format!(
        "{what}\n{looked_at}\n{}\n{how_to_approve}",
        save_new()
    ))
}

fn save(image: &RgbaImage, path: &Path) -> Result<(), String> {
    if let Some(directory) = path.parent() {
        std::fs::create_dir_all(directory).map_err(|error| error.to_string())?;
    }
    image.save(path).map_err(|error| error.to_string())
}

/// Keeps the picture of one case until the last case of its component in
/// its set has finished.
pub fn offer(case_of: &Unfinished, case: &str, picture: RgbaImage) {
    groups()
        .entry((case_of.set, case_of.slug))
        .or_default()
        .offered
        .push((case.to_string(), picture));
}

/// What approving one component in one set comes to: what [`approve`] counts
/// and writes, in place of the pictures.
struct Packed {
    new: usize,
    changed: usize,
    unchanged: usize,
    removed: usize,
    /// The atlas to write, unless the one there holds the same images in
    /// the same places already.
    files: Option<Files>,
}

/// What packing one component in one set came to, or why it could not be
/// packed.
type Outcome = Result<Packed, String>;

/// The components and sets an approving run has packed, each with its
/// outcome. Nothing is written before [`approve`].
static PACKED: Mutex<Vec<(Set, &'static str, Outcome)>> = Mutex::new(Vec::new());

/// Packs the pictures an approving run took of one component in one set,
/// and keeps the result for [`approve`]. Nothing to do when it took none.
fn pack(set: Set, slug: &'static str, pictures: Vec<(String, RgbaImage)>) {
    if pictures.is_empty() {
        return;
    }
    let packed = packed(set, slug, pictures);
    PACKED
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .push((set, slug, packed));
}

/// The atlas of one component in one set as an approval leaves it: the
/// pictures the run took, the approved images of the cases it did not take,
/// and nothing of a case that is gone.
fn packed(set: Set, slug: &'static str, pictures: Vec<(String, RgbaImage)>) -> Outcome {
    let platform = environment::platform();
    let mut pictures: HashMap<String, RgbaImage> = pictures.into_iter().collect();
    let page = pages::pictured()
        .find(|page| page.slug == slug)
        .ok_or_else(|| format!("`{slug}` is not a registered page"))?;
    let path = atlas_path(platform, set, slug);
    // An atlas that cannot be read is replaced by what was taken.
    let existing = Atlas::read(&path).ok().flatten();
    let (mut new, mut changed, mut unchanged, mut removed) = (0, 0, 0, 0);
    let mut images = Vec::new();
    for (case, _) in crate::rows::cases(page, set) {
        let name = case.name().to_string();
        let before = existing.as_ref().and_then(|atlas| atlas.entry(&name));
        match pictures.remove(&name) {
            Some(picture) => {
                match before {
                    None => new += 1,
                    Some(entry) if entry.hash == pixel_hash(&picture) => unchanged += 1,
                    Some(_) => changed += 1,
                }
                images.push((name, picture));
            }
            // Not taken in this run: what was approved before stands.
            None => {
                if let Some(kept) = existing.as_ref().and_then(|atlas| atlas.image(&name)) {
                    images.push((name, kept));
                }
            }
        }
    }
    if let Some(existing) = &existing {
        let kept: BTreeSet<&str> = images.iter().map(|(name, _)| name.as_str()).collect();
        removed += existing
            .entries()
            .iter()
            .filter(|entry| !kept.contains(entry.name.as_str()))
            .count();
    }
    // Only its index is needed from here, and its picture is as large as
    // the one about to be made.
    let existing: Option<Vec<Entry>> = existing.map(|atlas| atlas.entries().to_vec());
    let heading = format!(
        "The approved images of `{slug}` in the {} theme at {}x, on {platform}.\n\
         Written by `{APPROVE}=1 cargo test -p fluent-gallery --test approved`, and by \
         nothing else:\nsee docs/approved-images.md.",
        theme_slug(set.theme),
        set.scale
    );
    let atlas = Atlas::pack(images, ROW_WIDTH * set.scale)
        .map_err(|error| format!("packing {}: {error:#}", shown(&path)))?;
    // What `Atlas::write` decides by: the same images in the same places
    // are left alone, so approving again changes no file.
    let files = if existing.as_deref() == Some(atlas.entries()) {
        None
    } else {
        Some(
            atlas
                .files(&heading)
                .map_err(|error| format!("{error:#}"))?,
        )
    };
    Ok(Packed {
        new,
        changed,
        unchanged,
        removed,
        files,
    })
}

/// What an approval changed.
#[derive(Default)]
struct Tally {
    new: usize,
    changed: usize,
    unchanged: usize,
    removed: usize,
    files: Vec<String>,
}

/// Replaces this platform's approved images with the pictures the run took.
///
/// Only called when the run was asked to approve, and after it: every
/// component was packed when its last case finished, and here the atlases
/// are written. `whole` says the run took every case, with nothing filtered
/// out and nothing failing: then atlases that no longer belong to a
/// registered component or a set are removed too. A run that took only some
/// cases replaces those, keeps the other approved images of the same atlas,
/// and drops the ones whose case is gone.
pub fn approve(whole: bool) -> Result<String, String> {
    let platform = environment::platform();
    // A component whose last case panicked was not packed, and what a later
    // case of this run would compare with is no longer what is on disk.
    let left = std::mem::take(&mut *groups());
    for ((set, slug), group) in left {
        pack(set, slug, group.offered);
    }
    let packed = std::mem::take(
        &mut *PACKED
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()),
    );
    let in_parts = in_parts();
    if packed.is_empty() {
        // A part that holds only the tests that take no picture.
        if in_parts {
            return Ok("no picture was taken in this part".to_string());
        }
        return Err("no picture was taken, so nothing is approved".to_string());
    }

    // An approved set is one machine's. Adding to it from another would
    // leave a set no machine reproduces, and a record of only the last.
    let here = environment::description();
    let record = root().join(platform).join(ENVIRONMENT);
    if !whole
        && !in_parts
        && let Some(recorded) = recorded(platform)
        && recorded != here
    {
        return Err(format!(
            "the approved images for {platform} were made on another machine, or this one has \
             changed since:\n{}\nand this is:\n{}\nApproving some cases here would mix the two. \
             Approve every case instead, which rewrites only the images that differ:\n  {}",
            indented(&recorded),
            indented(&here),
            approve_command("")
        ));
    }

    // In the order of the sets and then of the components' names, whatever
    // order the run finished them in.
    let mut groups: BTreeMap<(usize, &'static str), Outcome> = BTreeMap::new();
    for (set, slug, packed) in packed {
        let position = SETS
            .iter()
            .position(|candidate| *candidate == set)
            .ok_or_else(|| format!("`{}` is not one of the sets", set.slug()))?;
        groups.insert((position, slug), packed);
    }

    let mut tally = Tally::default();
    for ((position, slug), packed) in groups {
        // A component that could not be packed stops the approval here,
        // with the ones before it written.
        let packed = packed?;
        tally.new += packed.new;
        tally.changed += packed.changed;
        tally.unchanged += packed.unchanged;
        tally.removed += packed.removed;
        if let Some(files) = packed.files {
            let path = atlas_path(platform, SETS[position], slug);
            files.write(&path).map_err(|error| format!("{error:#}"))?;
            tally.files.push(shown(&path));
        }
    }

    if whole {
        for stale in stale_atlases(platform, &pages::pictured().map(|page| page.slug).collect()) {
            if let Ok(Some(entries)) = read_index(&stale) {
                tally.removed += entries.len();
            }
            Atlas::remove(&stale).map_err(|error| format!("{error:#}"))?;
            tally.files.push(format!("{} (removed)", shown(&stale)));
        }
    }

    let recorded = recorded(platform);
    if recorded.as_deref() != Some(here.as_str()) && (whole || in_parts || recorded.is_none()) {
        std::fs::create_dir_all(root().join(platform)).map_err(|error| error.to_string())?;
        std::fs::write(&record, &here).map_err(|error| error.to_string())?;
        tally.files.push(shown(&record));
    }

    let mut summary = format!(
        "approved for {platform}: {} new, {} changed, {} unchanged, {} removed",
        tally.new, tally.changed, tally.unchanged, tally.removed
    );
    if tally.files.is_empty() {
        summary.push_str("\nno file changed: the approved images were these already");
    } else {
        for file in &tally.files {
            summary.push_str(&format!("\n  wrote {file}"));
        }
    }
    Ok(summary)
}

fn indented(text: &str) -> String {
    text.lines()
        .map(|line| format!("  {line}"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The atlases in a platform's directory that are of no set or of no
/// component in `slugs`.
pub fn stale_atlases(platform: &str, slugs: &BTreeSet<&'static str>) -> Vec<PathBuf> {
    let sets: BTreeSet<String> = SETS.iter().map(Set::slug).collect();
    let mut stale = Vec::new();
    let Ok(directories) = std::fs::read_dir(root().join(platform)) else {
        return stale;
    };
    for directory in directories.flatten() {
        let path = directory.path();
        if !path.is_dir() {
            continue;
        }
        let known_set = sets.contains(directory.file_name().to_string_lossy().as_ref());
        let Ok(files) = std::fs::read_dir(&path) else {
            continue;
        };
        for file in files.flatten() {
            let file = file.path();
            let stem = file
                .file_stem()
                .map(|stem| stem.to_string_lossy().to_string())
                .unwrap_or_default();
            let is_atlas_file = file
                .extension()
                .is_some_and(|extension| extension == "png" || extension == "txt");
            if is_atlas_file && !(known_set && slugs.contains(stem.as_str())) {
                // Named once, by its picture, whichever of the two files
                // was found.
                let picture = file.with_extension("png");
                if !stale.contains(&picture) {
                    stale.push(picture);
                }
            }
        }
    }
    stale.sort();
    stale
}

/// Every atlas of every platform is readable and agrees with its index.
///
/// The atlases are independent, so they are read on as many threads as the
/// machine has (up to eight): one platform's are 3.9 GiB of pixels and a
/// single-threaded read is most of a filtered run.
pub fn whole() -> Result<(), String> {
    if !is_present() {
        return Err(missing_directory_reason());
    }
    let mut paths = Vec::new();
    for platform in PLATFORMS {
        for set in SETS {
            for page in pages::pictured() {
                paths.push(atlas_path(platform, set, page.slug));
            }
        }
    }
    let next = std::sync::atomic::AtomicUsize::new(0);
    let problems = Mutex::new(Vec::new());
    let threads = std::thread::available_parallelism()
        .map(|count| count.get())
        .unwrap_or(1)
        .clamp(1, 8)
        .min(paths.len().max(1));
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                loop {
                    let position = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let Some(path) = paths.get(position) else {
                        break;
                    };
                    if let Err(error) = Atlas::read(path) {
                        problems
                            .lock()
                            .unwrap_or_else(|poisoned| poisoned.into_inner())
                            .push(format!("{error:#}"));
                    }
                }
            });
        }
    });
    let mut problems = problems
        .into_inner()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    problems.sort();
    finish(problems)
}

/// Every platform's set holds an image of every case of every registered
/// page in every set, and of nothing else.
pub fn complete() -> Result<(), String> {
    if !is_present() {
        return Err(missing_directory_reason());
    }
    let slugs: BTreeSet<&'static str> = pages::pictured().map(|page| page.slug).collect();
    let mut problems = Vec::new();
    for platform in PLATFORMS {
        let mut missing = 0usize;
        for set in SETS {
            for page in pages::pictured() {
                missing += incomplete(platform, set, page, &mut problems);
            }
        }
        for stale in stale_atlases(platform, &slugs) {
            problems.push(format!(
                "{} is of no registered component or set",
                shown(&stale)
            ));
        }
        if missing > 0 {
            problems.push(format!(
                "{platform} lacks an approved image of {missing} cases. On {platform}:\n  {}",
                approve_command("")
            ));
        }
    }
    finish(problems)
}

/// Lists what one atlas's index lacks or has too much of, and returns how
/// many cases it lacks.
fn incomplete(platform: &str, set: Set, page: &Page, problems: &mut Vec<String>) -> usize {
    let path = atlas_path(platform, set, page.slug);
    let cases: Vec<String> = crate::rows::cases(page, set)
        .iter()
        .map(|(case, _)| case.name().to_string())
        .collect();
    let entries = match read_index(&path) {
        Ok(Some(entries)) => entries,
        Ok(None) => {
            problems.push(format!(
                "{} is missing: {platform} has no approved image of the {} cases of `{}` in `{}`",
                shown(&path),
                cases.len(),
                page.slug,
                set.slug()
            ));
            return cases.len();
        }
        Err(error) => {
            problems.push(format!("{error:#}"));
            return 0;
        }
    };
    let listed: BTreeSet<&str> = entries.iter().map(|entry| entry.name.as_str()).collect();
    let wanted: BTreeSet<&str> = cases.iter().map(String::as_str).collect();
    let lacking: Vec<&str> = wanted.difference(&listed).copied().collect();
    let extra: Vec<&str> = listed.difference(&wanted).copied().collect();
    if !lacking.is_empty() {
        problems.push(format!(
            "{} lacks {} cases, the first `{}`",
            shown(&path),
            lacking.len(),
            lacking[0]
        ));
    }
    if !extra.is_empty() {
        problems.push(format!(
            "{} has {} images of cases the gallery does not have, the first `{}`",
            shown(&path),
            extra.len(),
            extra[0]
        ));
    }
    lacking.len()
}

fn finish(problems: Vec<String>) -> Result<(), String> {
    if problems.is_empty() {
        Ok(())
    } else {
        Err(problems.join("\n"))
    }
}

/// What to say after a run in which cases failed, when this machine is not
/// the one the approved images were made on.
pub fn another_machine() -> Option<String> {
    let platform = environment::platform();
    let recorded = recorded(platform)?;
    let here = environment::description();
    (recorded != here).then(|| {
        format!(
            "note: the approved images for {platform} were made on:\n{}\nand this machine is:\n{}\n\
             A different text rasterizer or renderer can draw the same thing a level apart. \
             See \"Another machine\" in docs/approved-images.md.",
            indented(&recorded),
            indented(&here)
        )
    })
}
