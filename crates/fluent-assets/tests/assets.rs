//! What the asset source actually carries.
//!
//! These are the tests that catch drift between the generated [`IconName`],
//! the manifest it was generated from, and the files on disk: an icon added to
//! `icons.txt` without rerunning `subset_icons.py`, a font renamed upstream, or
//! an `include` pattern in `Assets` that stopped matching.

use fluent_assets::{Assets, FontFamily, IconName, MonoFontFamily};
use gpui_kit::{AssetSource as _, FontWeight, SharedString};
use std::collections::BTreeSet;

const FONT_FAMILIES: [FontFamily; 2] = [FontFamily::Inter, FontFamily::Selawik];
const MONO_FONT_FAMILIES: [MonoFontFamily; 1] = [MonoFontFamily::JetBrainsMonoNl];

/// Inter's four weights plus Selawik's three.
#[cfg(feature = "bundled-fonts")]
const BUNDLED_FACES: usize = 7;

/// JetBrains Mono NL's Regular and Bold faces.
#[cfg(feature = "bundled-mono-font")]
const BUNDLED_MONO_FACES: usize = 2;

/// Total font faces expected in `Assets` for the active feature combination.
#[cfg(any(feature = "bundled-fonts", feature = "bundled-mono-font"))]
const EXPECTED_FONT_FACES: usize = (if cfg!(feature = "bundled-fonts") {
    7
} else {
    0
}) + (if cfg!(feature = "bundled-mono-font") {
    2
} else {
    0
});

fn load(path: &str) -> std::borrow::Cow<'static, [u8]> {
    Assets
        .load(path)
        .unwrap_or_else(|error| panic!("loading \"{path}\": {error}"))
        .unwrap_or_else(|| panic!("loading \"{path}\": the source returned no bytes"))
}

#[test]
fn every_icon_name_resolves_to_bundled_bytes() {
    for icon in IconName::ALL {
        let path = icon.path();
        let bytes = load(&path);
        let svg = std::str::from_utf8(&bytes)
            .unwrap_or_else(|error| panic!("{icon:?} at \"{path}\": {error}"));
        assert!(
            svg.contains("<svg"),
            "{icon:?} at \"{path}\" is not an SVG document"
        );
    }
}

#[test]
fn the_icon_enum_and_the_bundled_files_cannot_drift() {
    let named: BTreeSet<SharedString> = IconName::ALL.iter().map(IconName::path).collect();
    let bundled: BTreeSet<SharedString> = Assets
        .list("icons/")
        .expect("listing icons")
        .into_iter()
        .collect();
    assert_eq!(
        named, bundled,
        "IconName and assets/icons disagree; rerun tools/icon-subset/subset_icons.py"
    );
    assert_eq!(named.len(), IconName::ALL.len(), "duplicate icon paths");
}

#[cfg(feature = "bundled-fonts")]
#[test]
fn every_bundled_font_face_is_present_and_non_empty() {
    let mut faces = 0;
    for family in FONT_FAMILIES {
        let paths = family.asset_paths();
        assert_eq!(
            paths.len(),
            family.bundled_weights().len(),
            "{family:?} lists {} faces for {} weights",
            paths.len(),
            family.bundled_weights().len()
        );
        for path in paths {
            let bytes = load(path);
            assert!(
                bytes.len() > 1024,
                "\"{path}\" is {} bytes, which is too small to be a font",
                bytes.len()
            );
            faces += 1;
        }
    }
    assert_eq!(faces, BUNDLED_FACES);

    // The source must carry the enabled faces and nothing else that looks like
    // one, so an extra weight cannot creep in without this test being updated.
    let listed: Vec<SharedString> = Assets
        .list("fonts/")
        .expect("listing fonts")
        .into_iter()
        .filter(|path| path.ends_with(".otf") || path.ends_with(".ttf"))
        .collect();
    assert_eq!(
        listed.len(),
        EXPECTED_FONT_FACES,
        "listed faces: {listed:?}"
    );
}

#[cfg(feature = "bundled-fonts")]
#[test]
fn every_font_family_bundles_its_licence() {
    for family in FONT_FAMILIES {
        let path = family.license_path();
        let bytes = load(path);
        let text = std::str::from_utf8(&bytes).expect("licence text is UTF-8");
        assert!(
            text.contains("SIL Open Font License, Version 1.1"),
            "\"{path}\" does not name the licence the fonts are under"
        );
    }
}

#[cfg(not(feature = "bundled-fonts"))]
#[test]
fn no_font_or_licence_file_is_served_without_bundled_fonts() {
    for prefix in ["fonts/inter/", "fonts/selawik/"] {
        assert!(
            Assets.list(prefix).expect("listing ui fonts").is_empty(),
            "no \"{prefix}\" path may be listed when bundled-fonts is off"
        );
    }
    let everything = Assets.list("").expect("listing everything");
    assert!(
        !everything
            .iter()
            .any(|path| path.starts_with("fonts/inter/") || path.starts_with("fonts/selawik/")),
        "a UI font asset leaked into Assets: {everything:?}"
    );
    #[cfg(not(feature = "bundled-mono-font"))]
    assert!(
        Assets.list("fonts/").expect("listing fonts").is_empty(),
        "no fonts/ path may be listed when both font features are off"
    );
    for family in FONT_FAMILIES {
        for path in family.asset_paths() {
            assert!(
                Assets.load(path).is_err(),
                "\"{path}\" must not be served when bundled-fonts is off"
            );
        }
        let license = family.license_path();
        assert!(
            Assets.load(license).is_err(),
            "\"{license}\" must not be served when bundled-fonts is off"
        );
    }
    // Component icons stay available without the bundled fonts.
    assert!(
        Assets
            .load(&IconName::Checkmark.path())
            .expect("loading bundled icon")
            .is_some()
    );
}

#[cfg(feature = "bundled-mono-font")]
#[test]
fn every_bundled_mono_font_face_is_present_and_non_empty() {
    let mut faces = 0;
    for family in MONO_FONT_FAMILIES {
        let paths = family.asset_paths();
        assert_eq!(
            paths.len(),
            family.bundled_weights().len(),
            "{family:?} lists {} faces for {} weights",
            paths.len(),
            family.bundled_weights().len()
        );
        for path in paths {
            let bytes = load(path);
            assert!(
                bytes.len() > 1024,
                "\"{path}\" is {} bytes, which is too small to be a font",
                bytes.len()
            );
            faces += 1;
        }
    }
    assert_eq!(faces, BUNDLED_MONO_FACES);

    let listed_mono: Vec<SharedString> = Assets
        .list("fonts/jetbrains-mono/")
        .expect("listing mono fonts")
        .into_iter()
        .filter(|path| path.ends_with(".otf") || path.ends_with(".ttf"))
        .collect();
    assert_eq!(
        listed_mono.len(),
        BUNDLED_MONO_FACES,
        "listed mono faces: {listed_mono:?}"
    );

    let listed_all: Vec<SharedString> = Assets
        .list("fonts/")
        .expect("listing fonts")
        .into_iter()
        .filter(|path| path.ends_with(".otf") || path.ends_with(".ttf"))
        .collect();
    assert_eq!(
        listed_all.len(),
        EXPECTED_FONT_FACES,
        "listed faces: {listed_all:?}"
    );
}

#[cfg(feature = "bundled-mono-font")]
#[test]
fn every_mono_font_family_bundles_its_licence() {
    for family in MONO_FONT_FAMILIES {
        let path = family.license_path();
        let bytes = load(path);
        let text = std::str::from_utf8(&bytes).expect("licence text is UTF-8");
        assert!(
            text.contains("SIL Open Font License, Version 1.1"),
            "\"{path}\" does not name the licence the mono font is under"
        );
        assert!(
            text.contains("The JetBrains Mono Project Authors"),
            "\"{path}\" does not retain the upstream copyright notice"
        );
    }
}

#[cfg(not(feature = "bundled-mono-font"))]
#[test]
fn no_mono_font_or_licence_file_is_served_without_bundled_mono_font() {
    assert!(
        Assets
            .list("fonts/jetbrains-mono/")
            .expect("listing mono fonts")
            .is_empty(),
        "no fonts/jetbrains-mono/ path may be listed when bundled-mono-font is off"
    );
    let everything = Assets.list("").expect("listing everything");
    assert!(
        !everything
            .iter()
            .any(|path| path.starts_with("fonts/jetbrains-mono/")),
        "a mono font asset leaked into Assets: {everything:?}"
    );
    for family in MONO_FONT_FAMILIES {
        for path in family.asset_paths() {
            assert!(
                Assets.load(path).is_err(),
                "\"{path}\" must not be served when bundled-mono-font is off"
            );
        }
        let license = family.license_path();
        assert!(
            Assets.load(license).is_err(),
            "\"{license}\" must not be served when bundled-mono-font is off"
        );
    }
}

#[test]
fn mono_font_family_metadata_and_weight_resolution() {
    assert_eq!(MonoFontFamily::ALL, MONO_FONT_FAMILIES);
    assert_eq!(MonoFontFamily::default(), MonoFontFamily::JetBrainsMonoNl);
    assert_eq!(
        MonoFontFamily::JetBrainsMonoNl.family_name(),
        "JetBrains Mono NL"
    );
    assert_eq!(
        MonoFontFamily::from_family_name("JetBrains Mono NL"),
        Some(MonoFontFamily::JetBrainsMonoNl)
    );
    assert_eq!(MonoFontFamily::from_family_name("JetBrains Mono"), None);
    assert_eq!(MonoFontFamily::from_family_name("jetbrains mono nl"), None);
    assert_eq!(MonoFontFamily::from_family_name("Consolas"), None);

    let family = MonoFontFamily::JetBrainsMonoNl;
    assert_eq!(family.nearest_weight(FontWeight::THIN), FontWeight::NORMAL);
    assert_eq!(
        family.nearest_weight(FontWeight::NORMAL),
        FontWeight::NORMAL
    );
    assert_eq!(
        family.nearest_weight(FontWeight::MEDIUM),
        FontWeight::NORMAL
    );
    assert_eq!(
        family.nearest_weight(FontWeight::SEMIBOLD),
        FontWeight::NORMAL
    );
    assert_eq!(family.nearest_weight(FontWeight::BOLD), FontWeight::BOLD);
    assert_eq!(family.nearest_weight(FontWeight::BLACK), FontWeight::BOLD);
}

#[test]
fn selawik_resolves_a_fluent_medium_role_down_to_regular() {
    assert_eq!(
        FontFamily::Selawik.nearest_weight(FontWeight::MEDIUM),
        FontWeight::NORMAL,
        "Selawik publishes no weight 500"
    );
    assert_eq!(
        FontFamily::Inter.nearest_weight(FontWeight::MEDIUM),
        FontWeight::MEDIUM
    );
    for family in FONT_FAMILIES {
        for weight in family.bundled_weights() {
            assert_eq!(family.nearest_weight(*weight), *weight);
        }
        assert_eq!(
            family.nearest_weight(FontWeight::THIN),
            FontWeight::NORMAL,
            "{family:?} bundles nothing lighter than 400"
        );
        assert_eq!(
            family.nearest_weight(FontWeight::BLACK),
            FontWeight::BOLD,
            "{family:?} bundles nothing heavier than 700"
        );
    }
}

#[test]
fn a_bundled_family_is_found_by_the_name_its_files_declare() {
    assert_eq!(FontFamily::ALL, FONT_FAMILIES);
    for &family in FontFamily::ALL {
        assert_eq!(
            FontFamily::from_family_name(&family.family_name()),
            Some(family)
        );
    }
    // Names are matched exactly: a near miss is a font the application
    // registered itself, whose weights this crate knows nothing about.
    assert_eq!(FontFamily::from_family_name("inter"), None);
    assert_eq!(FontFamily::from_family_name("Inter Medium"), None);
    assert_eq!(FontFamily::from_family_name("Segoe UI"), None);
}

#[test]
fn the_default_bundled_family_is_selawik() {
    assert_eq!(FontFamily::default(), FontFamily::Selawik);
    assert_eq!(FontFamily::Inter.family_name(), "Inter");
    assert_eq!(FontFamily::Selawik.family_name(), "Selawik");
}

#[test]
fn an_unknown_path_is_an_error_and_an_empty_path_is_not() {
    assert!(
        Assets.load("icons/does-not-exist.svg").is_err(),
        "a missing icon must surface rather than render blank"
    );
    assert!(
        Assets
            .load("")
            .expect("an empty path is not an error")
            .is_none()
    );
    assert!(Assets.list("nothing/").expect("listing").is_empty());
}

#[test]
fn compressed_storage_paths_are_never_exposed() {
    let everything = Assets.list("").expect("listing everything");
    for path in &everything {
        assert!(
            !path.ends_with(".deflate") && !path.ends_with(".bin"),
            "internal compressed path leaked into Assets::list: {path}"
        );
    }
    for path in [
        "fonts/inter/Inter-Regular.otf.deflate",
        "data/fonts/inter/Inter-Regular.otf.deflate",
        "fonts/selawik/selawk.ttf.deflate",
        "fonts/jetbrains-mono/JetBrainsMonoNL-Regular.ttf.deflate",
        "data/icons.bin",
        "icons.bin",
    ] {
        assert!(
            Assets.load(path).is_err(),
            "internal compressed path \"{path}\" must not be served"
        );
    }
}

#[test]
fn inflated_assets_match_raw_repo_files_bit_for_bit() {
    let assets_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");

    for icon in IconName::ALL {
        let path = icon.path();
        let raw_path = assets_dir.join(path.as_ref());
        if raw_path.is_file() {
            let expected = std::fs::read(&raw_path)
                .unwrap_or_else(|error| panic!("reading {}: {error}", raw_path.display()));
            assert_eq!(
                *load(&path),
                expected,
                "inflated \"{path}\" diverged from {}",
                raw_path.display()
            );
        }
    }

    #[cfg(feature = "bundled-fonts")]
    for family in FONT_FAMILIES {
        for &path in family.asset_paths() {
            let loaded = load(path);
            let expected_magic: &[u8] = if path.ends_with(".otf") {
                b"OTTO"
            } else {
                b"\x00\x01\x00\x00"
            };
            assert!(
                loaded.starts_with(expected_magic),
                "\"{path}\" does not start with expected font header {expected_magic:?}"
            );
            let raw_path = assets_dir.join(path);
            if raw_path.is_file() {
                let expected = std::fs::read(&raw_path)
                    .unwrap_or_else(|error| panic!("reading {}: {error}", raw_path.display()));
                assert_eq!(
                    *loaded,
                    expected,
                    "inflated \"{path}\" diverged from {}",
                    raw_path.display()
                );
            }
        }
        let license = family.license_path();
        let raw_license = assets_dir.join(license);
        if raw_license.is_file() {
            let expected = std::fs::read(&raw_license)
                .unwrap_or_else(|error| panic!("reading {}: {error}", raw_license.display()));
            assert_eq!(*load(license), expected, "\"{license}\" diverged from disk");
        }
    }

    #[cfg(feature = "bundled-mono-font")]
    for family in MONO_FONT_FAMILIES {
        for &path in family.asset_paths() {
            let loaded = load(path);
            assert!(
                loaded.starts_with(b"\x00\x01\x00\x00"),
                "\"{path}\" does not start with expected TrueType header"
            );
            let raw_path = assets_dir.join(path);
            if raw_path.is_file() {
                let expected = std::fs::read(&raw_path)
                    .unwrap_or_else(|error| panic!("reading {}: {error}", raw_path.display()));
                assert_eq!(
                    *loaded,
                    expected,
                    "inflated \"{path}\" diverged from {}",
                    raw_path.display()
                );
            }
        }
        let license = family.license_path();
        let raw_license = assets_dir.join(license);
        if raw_license.is_file() {
            let expected = std::fs::read(&raw_license)
                .unwrap_or_else(|error| panic!("reading {}: {error}", raw_license.display()));
            assert_eq!(*load(license), expected, "\"{license}\" diverged from disk");
        }
    }
}

/// With `all-icons`, the source serves every icon of the full set at the
/// path its `IconAsset` gives, lists them all, and still serves the bundled
/// ones beside them.
#[cfg(feature = "all-icons")]
mod full_set {
    use super::load;
    use fluent_assets::{Assets, FluentIcon, IconAsset as _, IconName};
    use gpui_kit::{AssetSource as _, SharedString};
    use std::collections::BTreeSet;

    #[test]
    fn every_icon_of_the_full_set_is_served_at_its_path() {
        for icon in FluentIcon::ALL {
            let path = icon.path();
            assert_eq!(*load(&path), *icon.svg(), "{icon:?} at \"{path}\"");
        }
    }

    #[test]
    fn the_full_set_is_listed_beside_the_bundled_icons() {
        let listed: BTreeSet<SharedString> = Assets
            .list("fluent-icons/")
            .expect("listing the full set")
            .into_iter()
            .collect();
        let named: BTreeSet<SharedString> = FluentIcon::ALL.iter().map(|i| i.path()).collect();
        assert_eq!(listed, named);
        assert_eq!(listed.len(), FluentIcon::ALL.len());

        let everything = Assets.list("").expect("listing everything");
        for icon in [IconName::Search.path(), FluentIcon::ROCKET_24_FILLED.path()] {
            assert!(everything.contains(&icon), "{icon} is not listed");
        }
        assert!(Assets.list("fluent-icons/zzz").expect("listing").is_empty());
    }

    #[test]
    fn a_path_outside_the_full_set_is_an_error() {
        for path in [
            "fluent-icons/does_not_exist_20_regular.svg",
            "fluent-icons/rocket_24_filled",
            "fluent-icons/",
            "fluent-icons/../icons/search.svg",
        ] {
            assert!(Assets.load(path).is_err(), "\"{path}\" loaded");
        }
    }
}
