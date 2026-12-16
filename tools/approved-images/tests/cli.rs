//! The command line as the orchestrator uses it: a small approved store and a
//! small capture dump, and the exit code of each guard.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use fluent_atlas::bundle::{
    BundleMeta, PartMeta, PartPlan, SCHEMA_VERSION, approved_digest, write_json,
};
use fluent_atlas::{Atlas, pixel_sha256, sha256_hex};
use image::{Rgba, RgbaImage};

fn temporary(name: &str) -> PathBuf {
    let directory =
        std::env::temp_dir().join(format!("fluent-approved-cli-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).expect("a directory");
    directory
}

fn picture(seed: u8) -> RgbaImage {
    RgbaImage::from_fn(8, 6, |x, y| Rgba([seed, x as u8, y as u8, 255]))
}

fn atlas(cases: &[(&str, RgbaImage)]) -> Atlas {
    Atlas::pack(
        cases
            .iter()
            .map(|(name, image)| (name.to_string(), image.clone()))
            .collect(),
        1024,
    )
    .expect("an atlas")
}

/// Writes `<root>/<platform>/<set>/<component>.png` and its index.
fn approved_atlas(root: &Path, platform: &str, group: &str, cases: &[(&str, RgbaImage)]) {
    let path = root.join(platform).join(group).with_extension("png");
    atlas(cases)
        .files("")
        .expect("encoded")
        .write(&path)
        .expect("written");
}

/// Writes a dump's atlases and its `meta.json`.
fn dump(dir: &Path, meta: &BundleMeta, groups: &[(&str, &[(&str, RgbaImage)])]) {
    for (group, cases) in groups {
        let path = dir.join(group).with_extension("png");
        atlas(cases)
            .files_fast("")
            .expect("encoded")
            .write(&path)
            .expect("written");
    }
    write_json(&dir.join("meta.json"), meta).expect("written");
}

fn meta(
    platform: &str,
    environment: &str,
    whole_run: bool,
    cases: &[(&str, &[&str])],
) -> BundleMeta {
    BundleMeta {
        schema_version: SCHEMA_VERSION,
        platform: platform.to_string(),
        environment_txt: environment.to_string(),
        whole_run,
        in_parts: false,
        filtered_out: 0,
        capture_failures: Vec::new(),
        expected_cases: cases
            .iter()
            .map(|(group, names)| {
                (
                    group.to_string(),
                    names.iter().map(|name| name.to_string()).collect(),
                )
            })
            .collect::<BTreeMap<_, _>>(),
        captured_cases: cases
            .iter()
            .map(|(group, names)| {
                (
                    group.to_string(),
                    names.iter().map(|name| name.to_string()).collect(),
                )
            })
            .collect::<BTreeMap<_, _>>(),
        all_expected_groups: vec!["light/button".to_string()],
        manifest_digest: None,
    }
}

fn tool() -> Command {
    Command::new(env!("CARGO_BIN_EXE_fluent-approved-tool"))
}

fn code(output: &std::process::Output) -> i32 {
    output.status.code().expect("an exit code")
}

#[test]
fn a_dump_that_matches_passes_and_one_mutated_pixel_fails_with_its_images() {
    let directory = temporary("compare");
    let approved = directory.join("approved");
    let dump_dir = directory.join("dump");
    let snapshot = directory.join("snapshot");
    let cases: &[(&str, &[&str])] = &[(
        "light/button",
        &["button/primary/rest", "button/primary/hover"],
    )];
    approved_atlas(
        &approved,
        "windows",
        "light/button",
        &[
            ("button/primary/rest", picture(1)),
            ("button/primary/hover", picture(2)),
        ],
    );
    std::fs::create_dir_all(approved.join("windows")).expect("a directory");
    std::fs::write(approved.join("windows/environment.txt"), "system: Test\n").expect("written");
    dump(
        &dump_dir,
        &meta("windows", "system: Test\n", true, cases),
        &[(
            "light/button",
            &[
                ("button/primary/rest", picture(1)),
                ("button/primary/hover", picture(2)),
            ],
        )],
    );

    let output = tool()
        .args([
            "compare",
            "--approved-dir",
            approved.to_str().unwrap(),
            "--capture-dir",
            dump_dir.to_str().unwrap(),
            "--snapshot-out",
            snapshot.to_str().unwrap(),
        ])
        .output()
        .expect("ran");
    assert_eq!(
        code(&output),
        0,
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );

    // One pixel of one captured case, and nothing else.
    let mut changed = picture(2);
    changed.put_pixel(3, 3, Rgba([0, 0, 0, 255]));
    dump(
        &dump_dir,
        &meta("windows", "system: Test\n", true, cases),
        &[(
            "light/button",
            &[
                ("button/primary/rest", picture(1)),
                ("button/primary/hover", changed),
            ],
        )],
    );
    let output = tool()
        .args([
            "compare",
            "--approved-dir",
            approved.to_str().unwrap(),
            "--capture-dir",
            dump_dir.to_str().unwrap(),
            "--snapshot-out",
            snapshot.to_str().unwrap(),
        ])
        .output()
        .expect("ran");
    let text = String::from_utf8_lossy(&output.stdout);
    assert_eq!(code(&output), 101, "{text}");
    assert!(text.contains("light/button/primary/hover"), "{text}");
    assert!(text.contains("1 of 48 pixels differ"), "{text}");
    // The shell of the target platform, not of this one.
    assert!(text.contains("$env:FLUENT_APPROVE=1;"), "{text}");
    let new = snapshot.join("approved/windows/light/button__primary__hover.new.png");
    let side = snapshot.join("approved/windows/light/button__primary__hover.png");
    assert!(new.is_file(), "{}", new.display());
    assert!(side.is_file(), "{}", side.display());
    let mut expected_new = picture(2);
    expected_new.put_pixel(3, 3, Rgba([0, 0, 0, 255]));
    assert_eq!(image::open(&new).expect("a PNG").to_rgba8(), expected_new);
    let _ = std::fs::remove_dir_all(directory);
}

#[test]
fn a_wrong_machine_is_refused_for_a_partial_approval_and_written_for_a_whole_one() {
    let directory = temporary("machine");
    let approved = directory.join("approved");
    let dump_dir = directory.join("dump");
    let stage = directory.join("stage");
    approved_atlas(
        &approved,
        "windows",
        "light/button",
        &[("button/primary/rest", picture(1))],
    );
    std::fs::create_dir_all(approved.join("windows")).expect("a directory");
    std::fs::write(approved.join("windows/environment.txt"), "system: Other\n").expect("written");
    let cases: &[(&str, &[&str])] = &[("light/button", &["button/primary/rest"])];
    dump(
        &dump_dir,
        &meta("windows", "system: Test\n", false, cases),
        &[("light/button", &[("button/primary/rest", picture(1))])],
    );

    let output = tool()
        .args([
            "approve",
            "--approved-dir",
            approved.to_str().unwrap(),
            "--capture-dir",
            dump_dir.to_str().unwrap(),
            "--stage-out",
            stage.to_str().unwrap(),
        ])
        .output()
        .expect("ran");
    let text = String::from_utf8_lossy(&output.stderr);
    assert_eq!(code(&output), 2, "{text}");
    assert!(text.contains("another machine"), "{text}");

    // A whole run may replace the set, and writes the generator's environment.
    dump(
        &dump_dir,
        &meta("windows", "system: Test\n", true, cases),
        &[("light/button", &[("button/primary/rest", picture(1))])],
    );
    let output = tool()
        .args([
            "approve",
            "--approved-dir",
            approved.to_str().unwrap(),
            "--capture-dir",
            dump_dir.to_str().unwrap(),
            "--stage-out",
            stage.to_str().unwrap(),
        ])
        .output()
        .expect("ran");
    assert_eq!(
        code(&output),
        0,
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        std::fs::read_to_string(stage.join("windows/environment.txt")).expect("staged"),
        "system: Test\n"
    );
    // Nothing was written into the approved set.
    assert_eq!(
        std::fs::read_to_string(approved.join("windows/environment.txt")).expect("kept"),
        "system: Other\n"
    );
    let _ = std::fs::remove_dir_all(directory);
}

#[test]
fn a_dump_missing_a_planned_part_is_refused() {
    let directory = temporary("plan");
    let approved = directory.join("approved");
    let dump_dir = directory.join("dump");
    let snapshot = directory.join("snapshot");
    approved_atlas(
        &approved,
        "windows",
        "light/button",
        &[("button/primary/rest", picture(1))],
    );
    std::fs::create_dir_all(dump_dir.join("parts")).expect("a directory");
    let part = PartMeta {
        part: "part-01".to_string(),
        meta: meta(
            "windows",
            "system: Test\n",
            false,
            &[("light/button", &["button/primary/rest"])],
        ),
    };
    write_json(&dump_dir.join("parts/part-01.meta.json"), &part).expect("written");
    write_json(
        &dump_dir.join("plan.json"),
        &PartPlan {
            schema_version: SCHEMA_VERSION,
            platform: "windows".to_string(),
            parts: vec!["part-01".to_string(), "part-02".to_string()],
            total_cases: 2,
        },
    )
    .expect("written");

    let output = tool()
        .args([
            "compare",
            "--approved-dir",
            approved.to_str().unwrap(),
            "--capture-dir",
            dump_dir.to_str().unwrap(),
            "--snapshot-out",
            snapshot.to_str().unwrap(),
        ])
        .output()
        .expect("ran");
    let text = String::from_utf8_lossy(&output.stderr);
    assert_eq!(code(&output), 2, "{text}");
    assert!(text.contains("part-02"), "{text}");

    // The parts without their plan: a missing part would look like one that
    // never existed.
    std::fs::remove_file(dump_dir.join("plan.json")).expect("removed");
    let output = tool()
        .args([
            "compare",
            "--approved-dir",
            approved.to_str().unwrap(),
            "--capture-dir",
            dump_dir.to_str().unwrap(),
            "--snapshot-out",
            snapshot.to_str().unwrap(),
        ])
        .output()
        .expect("ran");
    let text = String::from_utf8_lossy(&output.stderr);
    assert_eq!(code(&output), 2, "{text}");
    assert!(text.contains("plan.json"), "{text}");
    let _ = std::fs::remove_dir_all(directory);
}

#[test]
fn verify_store_reports_an_index_with_no_picture() {
    let directory = temporary("orphan");
    let approved = directory.join("approved");
    approved_atlas(
        &approved,
        "windows",
        "light/button",
        &[("button/primary/rest", picture(1))],
    );
    std::fs::create_dir_all(approved.join("windows/light")).expect("a directory");
    std::fs::write(
        approved.join("windows/light/orphan.txt"),
        "# x y width height hash name\n",
    )
    .expect("written");
    let output = tool()
        .args([
            "verify-store",
            "--approved-dir",
            approved.to_str().unwrap(),
            "--platforms",
            "windows",
        ])
        .output()
        .expect("ran");
    let text = String::from_utf8_lossy(&output.stdout);
    assert_eq!(code(&output), 1, "{text}");
    assert!(text.contains("orphan"), "{text}");
    let _ = std::fs::remove_dir_all(directory);
}

#[test]
fn a_capture_with_no_case_is_refused() {
    let directory = temporary("empty");
    let approved = directory.join("approved");
    let dump_dir = directory.join("dump");
    let stage = directory.join("stage");
    std::fs::create_dir_all(&approved).expect("a directory");
    let mut empty = meta(
        "windows",
        "system: Test\n",
        true,
        &[("light/button", &["button/primary/rest"])],
    );
    // The filter matched nothing: the groups are known, nothing was captured.
    empty.captured_cases.clear();
    std::fs::create_dir_all(&dump_dir).expect("a directory");
    write_json(&dump_dir.join("meta.json"), &empty).expect("written");

    for arguments in [
        vec![
            "compare",
            "--approved-dir",
            approved.to_str().unwrap(),
            "--capture-dir",
            dump_dir.to_str().unwrap(),
            "--snapshot-out",
            stage.to_str().unwrap(),
        ],
        vec![
            "approve",
            "--approved-dir",
            approved.to_str().unwrap(),
            "--capture-dir",
            dump_dir.to_str().unwrap(),
            "--stage-out",
            stage.to_str().unwrap(),
        ],
    ] {
        let output = tool().args(&arguments).output().expect("ran");
        let text = String::from_utf8_lossy(&output.stderr);
        assert_eq!(code(&output), 2, "{text}");
        assert!(text.contains("captured no case"), "{text}");
    }
    let _ = std::fs::remove_dir_all(directory);
}

#[test]
fn a_stale_manifest_is_refused() {
    let directory = temporary("stale");
    let approved = directory.join("approved");
    let dump_dir = directory.join("dump");
    let snapshot = directory.join("snapshot");
    approved_atlas(
        &approved,
        "windows",
        "light/button",
        &[("button/primary/rest", picture(1))],
    );
    let mut stale = meta(
        "windows",
        "system: Test\n",
        true,
        &[("light/button", &["button/primary/rest"])],
    );
    stale.manifest_digest = Some("0".repeat(64));
    dump(&dump_dir, &stale, &[]);
    let current = approved_digest(&approved, "windows").expect("a digest");
    assert_ne!(stale.manifest_digest.as_deref(), Some(current.as_str()));

    let output = tool()
        .args([
            "compare",
            "--approved-dir",
            approved.to_str().unwrap(),
            "--capture-dir",
            dump_dir.to_str().unwrap(),
            "--snapshot-out",
            snapshot.to_str().unwrap(),
        ])
        .output()
        .expect("ran");
    let text = String::from_utf8_lossy(&output.stderr);
    assert_eq!(code(&output), 2, "{text}");
    assert!(text.contains("stale manifest"), "{text}");
    let _ = std::fs::remove_dir_all(directory);
}

#[test]
fn a_compare_of_one_platform_leaves_the_others_alone() {
    let directory = temporary("isolation");
    let approved = directory.join("approved");
    let dump_dir = directory.join("dump");
    let snapshot = directory.join("snapshot");
    for platform in ["linux", "macos", "windows"] {
        approved_atlas(
            &approved,
            platform,
            "light/button",
            &[("button/primary/rest", picture(1))],
        );
        std::fs::create_dir_all(approved.join(platform)).expect("a directory");
        std::fs::write(
            approved.join(platform).join("environment.txt"),
            "system: Test\n",
        )
        .expect("written");
    }
    dump(
        &dump_dir,
        &meta(
            "windows",
            "system: Test\n",
            true,
            &[("light/button", &["button/primary/rest"])],
        ),
        &[("light/button", &[("button/primary/rest", picture(1))])],
    );
    let before = |platform: &str| {
        let path = approved.join(platform).join("light/button.png");
        let digest = sha256_hex(&pixel_sha256(
            &image::open(&path).expect("a PNG").to_rgba8(),
        ));
        (
            digest,
            std::fs::metadata(&path).expect("a file").modified().ok(),
        )
    };
    let recorded: Vec<_> = ["linux", "macos", "windows"].map(before).to_vec();

    let output = tool()
        .args([
            "compare",
            "--approved-dir",
            approved.to_str().unwrap(),
            "--capture-dir",
            dump_dir.to_str().unwrap(),
            "--snapshot-out",
            snapshot.to_str().unwrap(),
        ])
        .output()
        .expect("ran");
    assert_eq!(code(&output), 0);
    let after: Vec<_> = ["linux", "macos", "windows"].map(before).to_vec();
    assert_eq!(recorded, after);
    let _ = std::fs::remove_dir_all(directory);
}
