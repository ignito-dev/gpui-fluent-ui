//! Approved images as atlases, and the bundle a capture dump is written in.
//!
//! This is the part of the screenshot tooling that needs no GPUI: reading,
//! packing, hashing and encoding approved-image atlases ([`approved`]),
//! comparing two pictures and drawing where they differ ([`mod@compare`]), and
//! the metadata a dump carries between machines ([`bundle`]).
//!
//! It is a crate of its own so that `fluent-approved-tool` can compare and
//! approve on a machine that never builds GPUI, and so that `fluent-snapshot`
//! re-exports it unchanged for the harness that does.

pub mod approved;
pub mod bundle;
pub mod compare;

use std::path::Path;

use anyhow::{Context as _, Result};
use image::RgbaImage;

pub use approved::{Atlas, Entry, Files, pixel_hash, pixel_sha256, read_index, sha256_hex};
pub use compare::{
    Diff, Probe, ProbeResult, compare, compare_band, compare_with_tolerance, ink_bounds,
    write_side_by_side,
};

/// Writes `image` as a PNG, creating the directory if it is missing.
pub fn write_png(image: &RgbaImage, path: &Path) -> Result<()> {
    if let Some(directory) = path.parent() {
        std::fs::create_dir_all(directory)
            .with_context(|| format!("creating {}", directory.display()))?;
    }
    image
        .save_with_format(path, image::ImageFormat::Png)
        .with_context(|| format!("writing {}", path.display()))
}
