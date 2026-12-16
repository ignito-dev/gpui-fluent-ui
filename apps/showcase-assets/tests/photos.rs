//! Every name resolves to a photograph of the stated size, re-encoded and
//! with nothing of the original file's metadata left in it.

use std::collections::BTreeSet;
use std::sync::Arc;

use showcase_assets::{Portrait, Scene};

/// The width and height `bytes` decode to, with the decoder GPUI uses.
fn decoded_size(bytes: &[u8]) -> (u32, u32) {
    let image = image::load_from_memory_with_format(bytes, image::ImageFormat::Jpeg)
        .expect("the photograph decodes");
    (image.width(), image.height())
}

/// The markers of the JPEG's segments up to the first scan.
fn segments(bytes: &[u8]) -> Vec<u8> {
    assert_eq!(&bytes[..2], [0xFF, 0xD8], "a JPEG starts with SOI");
    let mut markers = Vec::new();
    let mut at = 2;
    while at + 4 <= bytes.len() {
        assert_eq!(bytes[at], 0xFF, "a segment starts with a marker");
        let marker = bytes[at + 1];
        markers.push(marker);
        if marker == 0xDA {
            break;
        }
        at += 2 + usize::from(u16::from_be_bytes([bytes[at + 2], bytes[at + 3]]));
    }
    markers
}

/// A re-encoded file has the JFIF header and nothing else an application
/// writes: no EXIF or XMP (APP1), no colour profile (APP2), no Photoshop
/// block (APP13), no comment. It is a baseline JPEG, not a progressive one.
fn assert_clean(name: &str, bytes: &[u8]) {
    let markers = segments(bytes);
    for marker in &markers {
        assert!(
            !matches!(marker, 0xE1..=0xEF | 0xFE),
            "{name} carries metadata: segment {marker:#04X}"
        );
    }
    assert!(markers.contains(&0xC0), "{name} is not a baseline JPEG");
}

#[test]
fn every_portrait_is_a_square_of_the_stated_edge() {
    for portrait in Portrait::ALL {
        assert_eq!(
            decoded_size(portrait.bytes()),
            (Portrait::EDGE, Portrait::EDGE),
            "{}",
            portrait.file_name()
        );
        assert_clean(portrait.file_name(), portrait.bytes());

        let small = portrait.small_file_name();
        assert_eq!(
            decoded_size(portrait.small_bytes()),
            (Portrait::SMALL_EDGE, Portrait::SMALL_EDGE),
            "{small}"
        );
        assert_clean(&small, portrait.small_bytes());
    }
}

#[test]
fn every_scene_is_the_stated_size() {
    for scene in Scene::ALL {
        assert_eq!(
            decoded_size(scene.bytes()),
            (Scene::WIDTH, Scene::HEIGHT),
            "{}",
            scene.file_name()
        );
        assert_clean(scene.file_name(), scene.bytes());
    }
}

#[test]
fn every_name_is_a_photograph_of_its_own() {
    let files: BTreeSet<&str> = Portrait::ALL
        .iter()
        .map(|portrait| portrait.file_name())
        .chain(Scene::ALL.iter().map(|scene| scene.file_name()))
        .collect();
    assert_eq!(files.len(), Portrait::ALL.len() + Scene::ALL.len());

    let ids: BTreeSet<u64> = Portrait::ALL
        .iter()
        .map(|portrait| portrait.image().id())
        .chain(Portrait::ALL.iter().map(|portrait| portrait.small().id()))
        .chain(Scene::ALL.iter().map(|scene| scene.image().id()))
        .collect();
    assert_eq!(ids.len(), 2 * Portrait::ALL.len() + Scene::ALL.len());
}

#[test]
fn a_name_gives_the_same_image_every_time() {
    assert!(Arc::ptr_eq(&Portrait::P03.image(), &Portrait::P03.image()));
    assert!(Arc::ptr_eq(
        &Scene::Glasshouse.image(),
        &Scene::Glasshouse.image()
    ));
    assert!(!Arc::ptr_eq(&Portrait::P03.image(), &Portrait::P04.image()));
    assert!(Arc::ptr_eq(&Portrait::P03.small(), &Portrait::P03.small()));
    assert!(!Arc::ptr_eq(&Portrait::P03.small(), &Portrait::P03.image()));
}

#[test]
fn every_photograph_is_listed_in_photos_md_and_nothing_else_is() {
    let listed = include_str!("../PHOTOS.md");
    for file in Portrait::ALL
        .iter()
        .map(|portrait| portrait.file_name())
        .chain(Scene::ALL.iter().map(|scene| scene.file_name()))
    {
        assert!(
            listed.contains(&format!("| `{file}` |")),
            "PHOTOS.md has no row for {file}"
        );
    }
    let rows = listed
        .lines()
        .filter(|line| line.starts_with("| `portraits/") || line.starts_with("| `scenes/"))
        .count();
    assert_eq!(rows, Portrait::ALL.len() + Scene::ALL.len());

    // And nothing is in the folders that has no name: a portrait is there
    // twice, the second time small.
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("photos");
    let count = |set: &str| {
        std::fs::read_dir(folder.join(set))
            .expect("the folder is there")
            .count()
    };
    assert_eq!(count("portraits"), Portrait::ALL.len());
    assert_eq!(count("portraits-small"), Portrait::ALL.len());
    assert_eq!(count("scenes"), Scene::ALL.len());
    assert_eq!(
        std::fs::read_dir(&folder)
            .expect("the folder is there")
            .count(),
        3
    );
    for portrait in Portrait::ALL {
        assert!(folder.join(portrait.small_file_name()).is_file());
    }
}
