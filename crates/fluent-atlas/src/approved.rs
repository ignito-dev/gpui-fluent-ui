//! Approved images, kept as atlases.
//!
//! A platform's approved images are what its captures are compared with, to
//! the pixel, so that a change in how something is drawn there fails a test:
//! a glyph's edge, a stroke, a shadow. They are checked in, and there are
//! thousands of them, so they are not one file each. An [`Atlas`] is every
//! image of one group (the gallery makes a group of one component in one
//! theme at one scale) packed into a single PNG, with a text index beside it
//! that says where each image is and what its pixels hash to:
//!
//! ```text
//! # x y width height hash name
//! 0 0 112 48 5a0c7f6e21d3b944 button/secondary/small/rest
//! 112 0 112 48 91b2f0c3a7e4d615 button/secondary/small/hover
//! ```
//!
//! Two images with the same pixels are stored once, and both lines of the
//! index name the same place: a control that looks the same in two states
//! costs the repository one picture.
//!
//! The PNG is the record and can be opened and looked at: it is the contact
//! sheet of its group. The index is what makes a change reviewable as text. A
//! commit that approves new images shows, line by line, which images' pixels
//! changed, which were added and which moved.
//!
//! Nothing here captures, and nothing here approves: [`Atlas::write`] and
//! [`Files::write`] are called by whoever was explicitly asked to.

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result, bail, ensure};
use image::codecs::png::{CompressionType, FilterType, PngEncoder};
use image::{ExtendedColorType, ImageEncoder as _, Rgba, RgbaImage};

/// What an atlas holds where no image is: the end of a row that a wider row
/// made room for. Mid grey, so that a light and a dark image both stand out
/// from it when the atlas is looked at.
const FILLER: Rgba<u8> = Rgba([128, 128, 128, 255]);

/// One image of an atlas: its name, where it is, and what its pixels hash to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    /// [`pixel_hash`] of the image.
    pub hash: u64,
}

/// A group of named images in one picture.
#[derive(Clone, Debug)]
pub struct Atlas {
    image: RgbaImage,
    entries: Vec<Entry>,
}

impl Atlas {
    /// Packs `images` in the order given, left to right in rows no wider
    /// than `row_width` pixels. An image wider than that has a row to itself,
    /// and an image with the same pixels as an earlier one takes no room: it
    /// is the earlier one, under another name.
    ///
    /// The layout depends on nothing but the images and their order, so the
    /// same images always make the same atlas.
    pub fn pack(images: Vec<(String, RgbaImage)>, row_width: u32) -> Result<Self> {
        let mut seen = HashSet::new();
        let mut entries: Vec<Entry> = Vec::with_capacity(images.len());
        // The first image of each hash, to find a later one's twin by.
        let mut first_with: HashMap<u64, Vec<usize>> = HashMap::new();
        let (mut x, mut y, mut row_height, mut width) = (0u32, 0u32, 0u32, 0u32);
        for (position, (name, image)) in images.iter().enumerate() {
            ensure!(
                is_name(name),
                "`{name}` cannot name an image: a name is one line with no space at either end"
            );
            ensure!(
                seen.insert(name.as_str()),
                "`{name}` names two images of one atlas"
            );
            ensure!(
                image.width() > 0 && image.height() > 0,
                "the image `{name}` has no pixels"
            );
            let hash = pixel_hash(image);
            // The same pixels, not only the same hash.
            let twin = first_with
                .get(&hash)
                .into_iter()
                .flatten()
                .copied()
                .find(|earlier| images[*earlier].1 == *image);
            if let Some(twin) = twin {
                let twin = entries[twin].clone();
                entries.push(Entry {
                    name: name.clone(),
                    ..twin
                });
                continue;
            }
            first_with.entry(hash).or_default().push(position);
            if x > 0 && x + image.width() > row_width {
                y += row_height;
                (x, row_height) = (0, 0);
            }
            entries.push(Entry {
                name: name.clone(),
                x,
                y,
                width: image.width(),
                height: image.height(),
                hash,
            });
            x += image.width();
            row_height = row_height.max(image.height());
            width = width.max(x);
        }
        let mut sheet = RgbaImage::from_pixel(width.max(1), (y + row_height).max(1), FILLER);
        // A row at a time: a twin is written again over itself, which
        // changes nothing.
        let stride = sheet.width() as usize * 4;
        let sheet_pixels: &mut [u8] = &mut sheet;
        for ((_, image), entry) in images.iter().zip(&entries) {
            let row = entry.width as usize * 4;
            for (line, pixels) in image.as_raw().chunks_exact(row).enumerate() {
                let start = (entry.y as usize + line) * stride + entry.x as usize * 4;
                sheet_pixels[start..start + row].copy_from_slice(pixels);
            }
        }
        Ok(Self {
            image: sheet,
            entries,
        })
    }

    /// Where the index of the atlas at `image_path` is: the same name, as
    /// `.txt`.
    pub fn index_path(image_path: &Path) -> PathBuf {
        image_path.with_extension("txt")
    }

    /// Reads the atlas whose PNG is at `image_path`, with its index beside
    /// it. `None` when neither file exists; an error when one is missing,
    /// unreadable, or the two disagree.
    pub fn read(image_path: &Path) -> Result<Option<Self>> {
        let index_path = Self::index_path(image_path);
        match (image_path.is_file(), index_path.is_file()) {
            (false, false) => return Ok(None),
            (true, true) => {}
            (true, false) => bail!(
                "{} has no index: {} is missing",
                image_path.display(),
                index_path.display()
            ),
            (false, true) => bail!(
                "{} is the index of an atlas that is missing: {}",
                index_path.display(),
                image_path.display()
            ),
        }
        let text = std::fs::read_to_string(&index_path)
            .with_context(|| format!("reading {}", index_path.display()))?;
        let entries = parse_index(&text).with_context(|| format!("in {}", index_path.display()))?;
        let image = image::open(image_path)
            .with_context(|| format!("reading {}", image_path.display()))?
            .to_rgba8();
        let atlas = Self { image, entries };
        atlas
            .verify()
            .with_context(|| format!("{} and its index disagree", image_path.display()))?;
        Ok(Some(atlas))
    }

    /// Reads the atlas whose PNG is at `image_path`, with its index beside
    /// it, without checking that the two agree: for a run that has checked
    /// the whole store already, with `fluent-approved-tool verify-store`.
    /// `None` when neither file exists; an error when one is missing or
    /// unreadable.
    pub fn read_unchecked(image_path: &Path) -> Result<Option<Self>> {
        let index_path = Self::index_path(image_path);
        match (image_path.is_file(), index_path.is_file()) {
            (false, false) => return Ok(None),
            (true, true) => {}
            (true, false) => bail!(
                "{} has no index: {} is missing",
                image_path.display(),
                index_path.display()
            ),
            (false, true) => bail!(
                "{} is the index of an atlas that is missing: {}",
                index_path.display(),
                image_path.display()
            ),
        }
        let text = std::fs::read_to_string(&index_path)
            .with_context(|| format!("reading {}", index_path.display()))?;
        let entries = parse_index(&text).with_context(|| format!("in {}", index_path.display()))?;
        let image = image::open(image_path)
            .with_context(|| format!("reading {}", image_path.display()))?
            .to_rgba8();
        // The index is not trusted: an entry outside the picture would panic
        // when it is cut later, instead of failing here with a reason.
        let (width, height) = image.dimensions();
        for entry in &entries {
            ensure!(
                entry.width > 0 && entry.height > 0,
                "`{}` has no pixels",
                entry.name
            );
            ensure!(
                entry
                    .x
                    .checked_add(entry.width)
                    .is_some_and(|right| right <= width)
                    && entry
                        .y
                        .checked_add(entry.height)
                        .is_some_and(|bottom| bottom <= height),
                "`{}` is {}x{} at {},{}, outside the {width}x{height} picture",
                entry.name,
                entry.width,
                entry.height,
                entry.x,
                entry.y
            );
        }
        Ok(Some(Self { image, entries }))
    }

    /// Writes the PNG to `image_path` and the index beside it, unless the
    /// atlas already there holds the same images in the same places. Returns
    /// whether anything was written.
    ///
    /// `heading` is put at the top of the index, a `#` before each line.
    pub fn write(&self, image_path: &Path, heading: &str) -> Result<bool> {
        // Compared as images, not as bytes: the same pixels are left alone
        // whatever encoder wrote them, so approving again changes no file.
        if let Ok(Some(existing)) = Self::read(image_path)
            && existing.entries == self.entries
        {
            return Ok(false);
        }
        self.files(heading)?.write(image_path)?;
        Ok(true)
    }

    /// The atlas as the two files [`Atlas::write`] writes, not yet written,
    /// for an atlas that is made now and written later: encoded, the
    /// gallery's are about a hundredth of what they are as pixels.
    ///
    /// `heading` is put at the top of the index, a `#` before each line.
    pub fn files(&self, heading: &str) -> Result<Files> {
        Ok(Files {
            picture: encode(&self.image)?,
            index: self.index(heading),
        })
    }

    /// The atlas as the two files [`Atlas::write`] writes, encoded for speed
    /// rather than size: `CompressionType::Fast` with `FilterType::Sub`.
    /// This is what a capture dump is written with, since the comparison
    /// that reads it back is on another machine and the dump is temporary.
    pub fn files_fast(&self, heading: &str) -> Result<Files> {
        Ok(Files {
            picture: self.encode_fast()?,
            index: self.index(heading),
        })
    }

    /// The PNG of the atlas, encoded with `CompressionType::Fast` and
    /// `FilterType::Sub`, and with the same opaque `Rgb8` stripping as
    /// [`Atlas::files`].
    pub fn encode_fast(&self) -> Result<Vec<u8>> {
        encode_with(&self.image, CompressionType::Fast, FilterType::Sub)
    }

    /// Removes the atlas at `image_path` and its index. Returns whether there
    /// was anything to remove.
    pub fn remove(image_path: &Path) -> Result<bool> {
        let mut removed = false;
        for path in [image_path.to_path_buf(), Self::index_path(image_path)] {
            if path.is_file() {
                std::fs::remove_file(&path)
                    .with_context(|| format!("removing {}", path.display()))?;
                removed = true;
            }
        }
        Ok(removed)
    }

    /// The images of the atlas, in its order.
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// The entry named `name`.
    pub fn entry(&self, name: &str) -> Option<&Entry> {
        self.entries.iter().find(|entry| entry.name == name)
    }

    /// The image named `name`, cut out of the atlas.
    pub fn image(&self, name: &str) -> Option<RgbaImage> {
        self.entry(name).map(|entry| self.cut(entry))
    }

    /// The whole picture.
    pub fn sheet(&self) -> &RgbaImage {
        &self.image
    }

    /// The size of the picture, in pixels.
    pub fn size(&self) -> (u32, u32) {
        self.image.dimensions()
    }

    /// The pixels of an entry that [`Atlas::verify`] found inside the
    /// picture, a row at a time.
    fn cut(&self, entry: &Entry) -> RgbaImage {
        let stride = self.image.width() as usize * 4;
        let row = entry.width as usize * 4;
        let mut pixels = Vec::with_capacity(row * entry.height as usize);
        for line in 0..entry.height as usize {
            let start = (entry.y as usize + line) * stride + entry.x as usize * 4;
            pixels.extend_from_slice(&self.image.as_raw()[start..start + row]);
        }
        RgbaImage::from_raw(entry.width, entry.height, pixels)
            .expect("as many bytes as the entry has pixels")
    }

    /// Checks that every entry lies inside the picture, that no two share a
    /// name or overlap unless they are the same place, and that each one's
    /// pixels hash to what the index says. An index edited by hand, or a PNG
    /// from another commit than its index, fails here.
    pub fn verify(&self) -> Result<()> {
        let (width, height) = self.image.dimensions();
        let mut seen = HashSet::new();
        for (position, entry) in self.entries.iter().enumerate() {
            ensure!(
                seen.insert(entry.name.as_str()),
                "`{}` is listed twice",
                entry.name
            );
            ensure!(
                entry.width > 0
                    && entry.height > 0
                    && entry
                        .x
                        .checked_add(entry.width)
                        .is_some_and(|right| right <= width)
                    && entry
                        .y
                        .checked_add(entry.height)
                        .is_some_and(|bottom| bottom <= height),
                "`{}` is {}x{} at {},{}, outside the {width}x{height} picture",
                entry.name,
                entry.width,
                entry.height,
                entry.x,
                entry.y
            );
            for other in &self.entries[..position] {
                let same_place = (entry.x, entry.y, entry.width, entry.height)
                    == (other.x, other.y, other.width, other.height);
                let apart = same_place
                    || entry.x >= other.x + other.width
                    || other.x >= entry.x + entry.width
                    || entry.y >= other.y + other.height
                    || other.y >= entry.y + entry.height;
                ensure!(apart, "`{}` overlaps `{}`", entry.name, other.name);
            }
            let hash = self.entry_hash(entry);
            ensure!(
                hash == entry.hash,
                "the pixels of `{}` hash to {hash:016x}, and the index says {:016x}",
                entry.name,
                entry.hash
            );
        }
        Ok(())
    }

    /// [`pixel_hash`] of an entry, read where it lies in the sheet: the same
    /// bytes as hashing the image Atlas::cut would make, without copying
    /// them out. [`Atlas::verify`] hashes every entry of every atlas, and the
    /// copy was as much memory traffic as the hash.
    fn entry_hash(&self, entry: &Entry) -> u64 {
        let mut hash = Fnv::new();
        hash.feed(&entry.width.to_le_bytes());
        hash.feed(&entry.height.to_le_bytes());
        self.feed_entry(entry, |bytes| hash.feed(bytes));
        hash.finish()
    }

    /// [`pixel_sha256`] of an entry, read where it lies in the sheet: the
    /// same digest as hashing the image Atlas::cut would make, without
    /// copying it out. A Hash-Delta manifest is one of these for every case.
    pub fn entry_sha256(&self, entry: &Entry) -> [u8; 32] {
        use sha2::{Digest as _, Sha256};
        let mut hasher = Sha256::new();
        hasher.update(entry.width.to_le_bytes());
        hasher.update(entry.height.to_le_bytes());
        self.feed_entry(entry, |bytes| hasher.update(bytes));
        hasher.finalize().into()
    }

    /// Calls `feed` with the pixels of `entry`, a row at a time, as
    /// Atlas::cut would copy them out.
    fn feed_entry(&self, entry: &Entry, mut feed: impl FnMut(&[u8])) {
        let stride = self.image.width() as usize * 4;
        let row = entry.width as usize * 4;
        for line in 0..entry.height as usize {
            let start = (entry.y as usize + line) * stride + entry.x as usize * 4;
            feed(&self.image.as_raw()[start..start + row]);
        }
    }

    /// The index as text.
    fn index(&self, heading: &str) -> String {
        let mut text = String::new();
        for line in heading.lines() {
            let _ = writeln!(text, "# {line}");
        }
        let _ = writeln!(text, "# x y width height hash name");
        for entry in &self.entries {
            let _ = writeln!(
                text,
                "{} {} {} {} {:016x} {}",
                entry.x, entry.y, entry.width, entry.height, entry.hash, entry.name
            );
        }
        text
    }
}

/// An atlas as its two files: the PNG, encoded, and the text of its index.
#[derive(Clone, Debug)]
pub struct Files {
    picture: Vec<u8>,
    index: String,
}

impl Files {
    /// Writes the PNG to `image_path` and the index beside it, whatever is
    /// there.
    pub fn write(&self, image_path: &Path) -> Result<()> {
        if let Some(directory) = image_path.parent() {
            std::fs::create_dir_all(directory)
                .with_context(|| format!("creating {}", directory.display()))?;
        }
        std::fs::write(image_path, &self.picture)
            .with_context(|| format!("writing {}", image_path.display()))?;
        let index_path = Atlas::index_path(image_path);
        std::fs::write(&index_path, &self.index)
            .with_context(|| format!("writing {}", index_path.display()))
    }
}

/// Reads the index beside the atlas at `image_path` without decoding the
/// PNG: which images the atlas holds, and what each hashes to. `None` when
/// there is no index.
pub fn read_index(image_path: &Path) -> Result<Option<Vec<Entry>>> {
    let index_path = Atlas::index_path(image_path);
    if !index_path.is_file() {
        return Ok(None);
    }
    let text = std::fs::read_to_string(&index_path)
        .with_context(|| format!("reading {}", index_path.display()))?;
    parse_index(&text)
        .with_context(|| format!("in {}", index_path.display()))
        .map(Some)
}

/// Whether `name` can be an index line's last field.
fn is_name(name: &str) -> bool {
    !name.is_empty()
        && name.trim() == name
        && !name.contains(['\n', '\r'])
        && !name.starts_with('#')
}

fn parse_index(text: &str) -> Result<Vec<Entry>> {
    let mut entries = Vec::new();
    for (number, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let entry = parse_line(line).with_context(|| format!("line {}: `{line}`", number + 1))?;
        entries.push(entry);
    }
    Ok(entries)
}

fn parse_line(line: &str) -> Result<Entry> {
    let mut fields = line.splitn(6, ' ');
    let mut number = |what: &str| -> Result<u32> {
        fields
            .next()
            .with_context(|| format!("no {what}"))?
            .parse()
            .with_context(|| format!("the {what} is not a number"))
    };
    let (x, y, width, height) = (
        number("x")?,
        number("y")?,
        number("width")?,
        number("height")?,
    );
    let hash = fields.next().context("no hash")?;
    let hash = u64::from_str_radix(hash, 16).context("the hash is not hexadecimal")?;
    let name = fields.next().context("no name")?;
    ensure!(is_name(name), "`{name}` is not a name");
    Ok(Entry {
        name: name.to_string(),
        x,
        y,
        width,
        height,
        hash,
    })
}

/// A cryptographic hash of an image's size and pixels: SHA-256 over the
/// width and height as little-endian bytes, then the RGBA bytes.
///
/// Size is hashed with the pixels, so the same bytes in another shape are
/// another hash. A Hash-Delta manifest records one per case; a capture that
/// hashes to the manifest's is the approved picture, and need not be sent.
pub fn pixel_sha256(image: &RgbaImage) -> [u8; 32] {
    use sha2::{Digest as _, Sha256};
    let mut hasher = Sha256::new();
    hasher.update(image.width().to_le_bytes());
    hasher.update(image.height().to_le_bytes());
    hasher.update(image.as_raw());
    hasher.finalize().into()
}

/// [`pixel_sha256`] as the lowercase hexadecimal a manifest records.
pub fn sha256_hex(digest: &[u8; 32]) -> String {
    let mut text = String::with_capacity(64);
    for byte in digest {
        use std::fmt::Write as _;
        let _ = write!(text, "{byte:02x}");
    }
    text
}

/// A hash of an image's size and pixels: 64-bit FNV-1a.
///
/// It is what an index records for each image, so that a change to an
/// image's pixels is a changed line of text. It is not what a capture is
/// compared by: that is the pixels themselves.
pub fn pixel_hash(image: &RgbaImage) -> u64 {
    let mut hash = Fnv::new();
    hash.feed(&image.width().to_le_bytes());
    hash.feed(&image.height().to_le_bytes());
    hash.feed(image.as_raw());
    hash.finish()
}

/// 64-bit FNV-1a, fed a piece at a time.
struct Fnv(u64);

impl Fnv {
    fn new() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }

    fn feed(&mut self, bytes: &[u8]) {
        const PRIME: u64 = 0x0000_0100_0000_01b3;
        for byte in bytes {
            self.0 ^= *byte as u64;
            self.0 = self.0.wrapping_mul(PRIME);
        }
    }

    fn finish(self) -> u64 {
        self.0
    }
}

/// Encodes a picture as a PNG, as small as the encoder makes it: three
/// channels when every pixel is opaque, which a capture's always are.
fn encode(image: &RgbaImage) -> Result<Vec<u8>> {
    encode_with(image, CompressionType::Best, FilterType::Adaptive)
}

/// Encodes a picture as a PNG with the given compression and filter, three
/// channels when every pixel is opaque. [`Atlas::encode_fast`] is the fast
/// pair a capture dump is written with; [`encode`] the small one an approval
/// is.
fn encode_with(
    image: &RgbaImage,
    compression: CompressionType,
    filter: FilterType,
) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    let encoder = PngEncoder::new_with_quality(&mut bytes, compression, filter);
    let (width, height) = image.dimensions();
    if image.pixels().all(|pixel| pixel[3] == 255) {
        let opaque: Vec<u8> = image
            .pixels()
            .flat_map(|pixel| [pixel[0], pixel[1], pixel[2]])
            .collect();
        encoder.write_image(&opaque, width, height, ExtendedColorType::Rgb8)
    } else {
        encoder.write_image(image.as_raw(), width, height, ExtendedColorType::Rgba8)
    }
    .context("encoding the atlas")?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(width: u32, height: u32, shade: u8) -> RgbaImage {
        RgbaImage::from_fn(width, height, |x, y| {
            Rgba([shade, (x * 7) as u8, (y * 13) as u8, 255])
        })
    }

    fn directory(name: &str) -> PathBuf {
        // Under the system's temporary directory, so that nothing of a test
        // is left in a checkout.
        let directory = std::env::temp_dir()
            .join("fluent-atlas-tests")
            .join(format!("{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory).expect("a temporary directory");
        directory
    }

    fn three() -> Vec<(String, RgbaImage)> {
        vec![
            ("a/rest".to_string(), block(40, 20, 10)),
            ("a/hover".to_string(), block(50, 24, 20)),
            ("a/focus".to_string(), block(30, 10, 30)),
        ]
    }

    #[test]
    fn images_are_packed_in_rows_in_the_order_given() {
        let atlas = Atlas::pack(three(), 100).expect("an atlas");
        let places: Vec<(u32, u32)> = atlas.entries().iter().map(|e| (e.x, e.y)).collect();
        // 40 and 50 fit a row of 100; the third starts the next, under the
        // taller of the two.
        assert_eq!(places, [(0, 0), (40, 0), (0, 24)]);
        assert_eq!(atlas.size(), (90, 34));
        for (name, image) in three() {
            assert_eq!(atlas.image(&name), Some(image), "{name}");
        }
        assert_eq!(atlas.image("a/pressed"), None);
        atlas.verify().expect("a packed atlas agrees with itself");
    }

    #[test]
    fn an_image_wider_than_a_row_has_a_row_to_itself() {
        let images = vec![
            ("narrow".to_string(), block(10, 10, 1)),
            ("wide".to_string(), block(300, 10, 2)),
            ("after".to_string(), block(10, 10, 3)),
        ];
        let atlas = Atlas::pack(images, 100).expect("an atlas");
        let places: Vec<(u32, u32)> = atlas.entries().iter().map(|e| (e.x, e.y)).collect();
        assert_eq!(places, [(0, 0), (0, 10), (0, 20)]);
        assert_eq!(atlas.size(), (300, 30));
    }

    #[test]
    fn images_with_the_same_pixels_are_stored_once() {
        let images = vec![
            ("rest".to_string(), block(40, 20, 10)),
            ("hover".to_string(), block(40, 20, 20)),
            ("disabled".to_string(), block(40, 20, 10)),
            ("focus".to_string(), block(40, 20, 30)),
        ];
        let atlas = Atlas::pack(images.clone(), 1000).expect("an atlas");
        // Three pictures for four names: `disabled` is `rest`.
        assert_eq!(atlas.size(), (120, 20));
        let place = |name: &str| atlas.entry(name).map(|e| (e.x, e.y));
        assert_eq!(place("disabled"), place("rest"));
        assert_eq!(place("focus"), Some((80, 0)));
        for (name, image) in images {
            assert_eq!(atlas.image(&name), Some(image), "{name}");
        }
        atlas
            .verify()
            .expect("two names for one place is not an overlap");

        // Read back, it is the same atlas, and written again, nothing changes.
        let directory = directory("twins");
        let path = directory.join("a.png");
        assert!(atlas.write(&path, "").expect("written"));
        let read = Atlas::read(&path).expect("readable").expect("an atlas");
        assert_eq!(read.entries(), atlas.entries());
        assert!(!atlas.write(&path, "").expect("compared"));
        let _ = std::fs::remove_dir_all(directory);
    }

    #[test]
    fn entries_that_overlap_without_being_the_same_place_are_refused() {
        let mut atlas = Atlas::pack(three(), 100).expect("an atlas");
        // The second image moved half over the first.
        atlas.entries[1].x = 20;
        atlas.entries[1].hash = pixel_hash(&atlas.cut(&atlas.entries[1]));
        let error = atlas.verify().expect_err("an overlap");
        assert!(format!("{error:#}").contains("overlaps"), "{error:#}");
    }

    #[test]
    fn a_name_is_used_once_and_an_image_has_pixels() {
        let twice = vec![
            ("same".to_string(), block(4, 4, 1)),
            ("same".to_string(), block(4, 4, 2)),
        ];
        assert!(Atlas::pack(twice, 100).is_err());
        let empty = vec![("empty".to_string(), RgbaImage::new(0, 4))];
        assert!(Atlas::pack(empty, 100).is_err());
        let spaced = vec![(" padded".to_string(), block(4, 4, 1))];
        assert!(Atlas::pack(spaced, 100).is_err());
    }

    #[test]
    fn an_atlas_is_read_back_as_it_was_written_and_not_written_twice() {
        let directory = directory("round-trip");
        let path = directory.join("light").join("a.png");
        assert!(
            Atlas::read(&path)
                .expect("no atlas is not an error")
                .is_none()
        );

        let atlas = Atlas::pack(three(), 100).expect("an atlas");
        assert!(atlas.write(&path, "three images\nof a").expect("written"));
        let read = Atlas::read(&path).expect("readable").expect("an atlas");
        assert_eq!(read.entries(), atlas.entries());
        assert_eq!(read.sheet(), atlas.sheet());
        let index = std::fs::read_to_string(Atlas::index_path(&path)).expect("an index");
        assert!(index.starts_with("# three images\n# of a\n# x y width height hash name\n"));
        assert_eq!(
            read_index(&path).expect("readable").as_deref(),
            Some(atlas.entries())
        );

        // The same images again: nothing is written, so nothing changes in
        // the repository.
        let before = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
        assert!(!atlas.write(&path, "another heading").expect("compared"));
        assert_eq!(
            std::fs::metadata(&path).and_then(|m| m.modified()).ok(),
            before
        );

        // One pixel of one image: written.
        let mut changed = three();
        changed[1].1.put_pixel(3, 3, Rgba([0, 0, 0, 255]));
        let changed = Atlas::pack(changed, 100).expect("an atlas");
        assert!(changed.write(&path, "three images").expect("written"));
        let read = Atlas::read(&path).expect("readable").expect("an atlas");
        assert_ne!(read.entry("a/hover"), atlas.entry("a/hover"));
        assert_eq!(read.entry("a/rest"), atlas.entry("a/rest"));

        assert!(Atlas::remove(&path).expect("removed"));
        assert!(!Atlas::remove(&path).expect("nothing left"));
        assert!(Atlas::read(&path).expect("gone").is_none());
        let _ = std::fs::remove_dir_all(directory);
    }

    #[test]
    fn the_files_of_an_atlas_are_what_writing_it_writes() {
        let directory = directory("files");
        let (written, later) = (directory.join("a.png"), directory.join("b").join("a.png"));
        let atlas = Atlas::pack(three(), 100).expect("an atlas");
        assert!(atlas.write(&written, "three images").expect("written"));

        // Made now and written later, into a directory that is not there yet.
        let files = atlas.files("three images").expect("encoded");
        drop(atlas);
        files.write(&later).expect("written");
        let bytes = |path: &Path| std::fs::read(path).expect("a file");
        assert_eq!(bytes(&later), bytes(&written));
        assert_eq!(
            bytes(&Atlas::index_path(&later)),
            bytes(&Atlas::index_path(&written))
        );
        let _ = std::fs::remove_dir_all(directory);
    }

    #[test]
    fn a_picture_and_an_index_that_disagree_are_refused() {
        let directory = directory("disagree");
        let path = directory.join("a.png");
        let atlas = Atlas::pack(three(), 100).expect("an atlas");
        atlas.write(&path, "").expect("written");

        // The index of other pixels.
        let index_path = Atlas::index_path(&path);
        let index = std::fs::read_to_string(&index_path).expect("an index");
        let hash = format!("{:016x}", atlas.entries()[0].hash);
        std::fs::write(&index_path, index.replace(&hash, "0000000000000000")).expect("edited");
        let error = Atlas::read(&path).expect_err("a wrong hash is refused");
        assert!(format!("{error:#}").contains("a/rest"), "{error:#}");

        // A picture with no index, and an index with no picture.
        std::fs::remove_file(&index_path).expect("removed");
        assert!(Atlas::read(&path).is_err());
        std::fs::write(&index_path, index).expect("restored");
        std::fs::remove_file(&path).expect("removed");
        assert!(Atlas::read(&path).is_err());
        let _ = std::fs::remove_dir_all(directory);
    }

    #[test]
    fn an_index_line_that_is_not_one_is_an_error_with_its_line() {
        assert!(
            parse_index("# only a comment\n\n")
                .expect("empty")
                .is_empty()
        );
        let error = parse_index("0 0 4 4 00000000000000ff ok\n0 0 four 4 ff bad\n")
            .expect_err("a width that is not a number");
        assert!(format!("{error:#}").contains("line 2"), "{error:#}");
        assert!(parse_index("0 0 4 4 ff\n").is_err());
        // A name keeps its spaces.
        let entries = parse_index("1 2 3 4 ff a name with spaces\n").expect("one entry");
        assert_eq!(entries[0].name, "a name with spaces");
        assert_eq!((entries[0].x, entries[0].y, entries[0].hash), (1, 2, 255));
    }

    #[test]
    fn reading_unchecked_refuses_an_entry_outside_the_picture() {
        let directory = directory("unchecked-bounds");
        let path = directory.join("a.png");
        let atlas = Atlas::pack(three(), 100).expect("an atlas");
        atlas.write(&path, "").expect("written");
        let index_path = Atlas::index_path(&path);
        // A valid picture, and an index that names pixels it does not have.
        std::fs::write(
            &index_path,
            "# x y width height hash name\n1000000 0 40 20 0000000000000000 a/rest\n",
        )
        .expect("edited");
        let error = Atlas::read_unchecked(&path).expect_err("outside the picture");
        assert!(format!("{error:#}").contains("outside"), "{error:#}");
        let _ = std::fs::remove_dir_all(directory);
    }

    #[test]
    fn the_hash_of_an_entry_is_the_hash_of_its_cut() {
        let atlas = Atlas::pack(three(), 100).expect("an atlas");
        for entry in atlas.entries() {
            assert_eq!(atlas.entry_hash(entry), pixel_hash(&atlas.cut(entry)));
            assert_eq!(atlas.entry_sha256(entry), pixel_sha256(&atlas.cut(entry)));
        }
    }

    #[test]
    fn the_hash_tells_pixels_and_sizes_apart() {
        let image = block(6, 4, 9);
        assert_eq!(pixel_hash(&image), pixel_hash(&image.clone()));
        let mut other = image.clone();
        other.put_pixel(5, 3, Rgba([1, 2, 3, 255]));
        assert_ne!(pixel_hash(&image), pixel_hash(&other));
        // The same bytes in another shape.
        let flat = RgbaImage::from_pixel(6, 4, Rgba([7, 7, 7, 255]));
        let tall = RgbaImage::from_pixel(4, 6, Rgba([7, 7, 7, 255]));
        assert_ne!(pixel_hash(&flat), pixel_hash(&tall));
    }

    #[test]
    fn an_opaque_picture_is_stored_without_an_alpha_channel() {
        let opaque = encode(&block(16, 16, 5)).expect("encoded");
        let decoded = image::load_from_memory(&opaque).expect("a PNG");
        assert_eq!(decoded.color(), image::ColorType::Rgb8);
        assert_eq!(decoded.to_rgba8(), block(16, 16, 5));

        let mut clear = block(16, 16, 5);
        clear.put_pixel(0, 0, Rgba([1, 2, 3, 100]));
        let decoded = image::load_from_memory(&encode(&clear).expect("encoded")).expect("a PNG");
        assert_eq!(decoded.color(), image::ColorType::Rgba8);
        assert_eq!(decoded.to_rgba8(), clear);
    }

    #[test]
    fn the_fast_encoding_round_trips_opaque_and_translucent_pictures() {
        // Opaque: stripped to three channels, and every pixel comes back.
        let opaque = block(37, 19, 5);
        let fast = encode_with(&opaque, CompressionType::Fast, FilterType::Sub).expect("encoded");
        let decoded = image::load_from_memory(&fast).expect("a PNG");
        assert_eq!(decoded.color(), image::ColorType::Rgb8);
        assert_eq!(decoded.to_rgba8(), opaque);

        // Translucent: kept at four, and every pixel including alpha.
        let mut clear = block(23, 11, 9);
        clear.put_pixel(0, 0, Rgba([1, 2, 3, 100]));
        clear.put_pixel(22, 10, Rgba([250, 0, 128, 0]));
        let fast = encode_with(&clear, CompressionType::Fast, FilterType::Sub).expect("encoded");
        let decoded = image::load_from_memory(&fast).expect("a PNG");
        assert_eq!(decoded.color(), image::ColorType::Rgba8);
        assert_eq!(decoded.to_rgba8(), clear);
    }

    #[test]
    fn the_sha256_tells_a_bit_flip_and_a_dimension_swap_apart() {
        let image = block(6, 4, 9);
        assert_eq!(pixel_sha256(&image), pixel_sha256(&image.clone()));
        let mut flipped = image.clone();
        let pixel = flipped.get_pixel_mut(5, 3);
        pixel[0] ^= 1;
        assert_ne!(pixel_sha256(&image), pixel_sha256(&flipped));
        // The same bytes in another shape, which a hash of the bytes alone
        // would not tell apart.
        let flat = RgbaImage::from_pixel(6, 4, Rgba([7, 7, 7, 255]));
        let tall = RgbaImage::from_pixel(4, 6, Rgba([7, 7, 7, 255]));
        assert_eq!(flat.as_raw(), tall.as_raw());
        assert_ne!(pixel_sha256(&flat), pixel_sha256(&tall));
        assert_eq!(sha256_hex(&pixel_sha256(&image)).len(), 64);
    }

    #[test]
    fn reading_unchecked_reads_what_reading_refuses_to_trust() {
        let directory = directory("unchecked");
        let path = directory.join("a.png");
        let atlas = Atlas::pack(three(), 100).expect("an atlas");
        atlas.write(&path, "").expect("written");
        let index_path = Atlas::index_path(&path);
        let index = std::fs::read_to_string(&index_path).expect("an index");
        let hash = format!("{:016x}", atlas.entries()[0].hash);
        std::fs::write(&index_path, index.replace(&hash, "0000000000000000")).expect("edited");
        assert!(Atlas::read(&path).is_err());
        let unchecked = Atlas::read_unchecked(&path)
            .expect("readable")
            .expect("an atlas");
        assert_eq!(unchecked.entries().len(), atlas.entries().len());
        assert!(
            Atlas::read_unchecked(&directory.join("none.png"))
                .expect("nothing is not an error")
                .is_none()
        );
        let _ = std::fs::remove_dir_all(directory);
    }
}
