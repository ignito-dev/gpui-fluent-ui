//! Every Fluent System Icon: 22,143 SVGs in every size, style and variant
//! Microsoft publishes, packed into the binary and named by Rust constants.
//!
//! `fluent-assets` bundles the glyphs the components draw, and this crate is
//! the rest. `gpui-fluent-ui` exposes it behind its opt-in `all-icons` feature
//! (which turns on the feature of the same name in `fluent-assets`), off by
//! default. With it enabled (`features = ["all-icons"]`), the asset source
//! serves every icon here, which the library's `Icon` element and every
//! control that takes an icon accept.
//!
//! ```
//! use fluent_icons::{FluentIcon, IconSize, IconStyle};
//!
//! // Named after its upstream file, `people_team_20_regular.svg`. A constant
//! // exists only for an icon that does, so a typo does not compile.
//! let team = FluentIcon::PEOPLE_TEAM_20_REGULAR;
//! assert_eq!(team.name(), "people_team");
//! assert_eq!(team.size(), IconSize::Size20);
//! assert_eq!(team.style(), IconStyle::Regular);
//!
//! // The same glyph at another size or style, if Fluent draws it there.
//! assert_eq!(team.with_style(IconStyle::Filled), Some(FluentIcon::PEOPLE_TEAM_20_FILLED));
//! assert_eq!(team.with_size(IconSize::Size10), None);
//!
//! // By name at run time, for a name that comes from data.
//! assert_eq!(FluentIcon::find("people_team", IconSize::Size20, IconStyle::Regular), Some(team));
//! assert!(team.svg().starts_with(b"<svg"));
//! ```
//!
//! With `gpui-fluent-ui`:
//!
//! ```ignore
//! use gpui_fluent_ui::assets::FluentIcon;
//! use gpui_fluent_ui::component::{Button, Icon};
//!
//! Button::new("team").icon(FluentIcon::PEOPLE_TEAM_20_REGULAR).label("Team");
//! Icon::new(FluentIcon::ROCKET_24_FILLED);
//! ```
//!
//! # What is packed
//!
//! The SVGs are the files of the npm package `@fluentui/svg-icons`, version
//! [`UPSTREAM_VERSION`], unmodified. They are deflated in runs of about
//! 32 KiB, 13 MB of SVG in 2.6 MB, and a run is inflated when an icon in it
//! is first asked for: [`FluentIcon::svg`] costs tens of microseconds and
//! keeps the last few runs it inflated. Nothing is read from disk.
//!
//! The icons are MIT-licensed by Microsoft; `LICENSES.md` in this crate has
//! the notice, which an application that ships them has to carry.
//!
//! This crate has no GPUI dependency: it names and serves bytes, and
//! `fluent-assets` puts them behind GPUI's asset source.

#![warn(missing_docs)]

#[cfg(doctest)]
#[doc = include_str!("../README.md")]
#[allow(dead_code)]
struct CrateReadme;

use std::fmt;
use std::sync::{Arc, Mutex};

mod generated;

use generated::{CHUNK_ENDS, ICON_COUNT, NAMES};
pub use generated::{IconSize, IconStyle, IconVariant, UPSTREAM_VERSION};

/// What an icon is and where its bytes are, 12 bytes an icon, in the order
/// of [`FluentIcon`]'s index: name, size, style, variant, then position.
const ROWS: &[u8] = include_bytes!("../data/rows.bin");
/// The SVGs, deflated (raw DEFLATE, no header) in runs.
const CHUNKS: &[u8] = include_bytes!("../data/chunks.bin");
const ROW: usize = 12;

const _: () = assert!(ROWS.len() == ICON_COUNT * ROW);
const _: () = assert!(CHUNK_ENDS[CHUNK_ENDS.len() - 1] as usize == CHUNKS.len());

/// One Fluent System Icon: a glyph, at one size, in one style.
///
/// Name one by its constant, `FluentIcon::<NAME>_<SIZE>_<STYLE>`, which
/// exists only where Fluent draws that glyph at that size in that style;
/// a glyph drawn for one language or reading direction ends in the
/// variant, as `TEXT_BOLD_16_REGULAR_BG` does. [`FluentIcon::ALL`] lists
/// them all, and [`FluentIcon::find`] looks one up by name at run time.
///
/// A plain `Copy` value of two bytes; its readers decode it from a table.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FluentIcon(u16);

struct Row {
    name: u16,
    size: u8,
    style: u8,
    variant: u8,
    chunk: u16,
    offset: u16,
    len: u16,
}

fn u16_at(ix: usize) -> u16 {
    u16::from_le_bytes([ROWS[ix], ROWS[ix + 1]])
}

impl FluentIcon {
    /// Every icon: sorted by name, then variant (the glyph's own first),
    /// then size, then style.
    pub const ALL: &'static [Self] = &{
        let mut all = [Self(0); ICON_COUNT];
        let mut ix = 0;
        while ix < ICON_COUNT {
            all[ix] = Self(ix as u16);
            ix += 1;
        }
        all
    };

    fn row(self) -> Row {
        let at = usize::from(self.0) * ROW;
        Row {
            name: u16_at(at),
            size: ROWS[at + 2],
            style: ROWS[at + 3],
            variant: ROWS[at + 4],
            chunk: u16_at(at + 6),
            offset: u16_at(at + 8),
            len: u16_at(at + 10),
        }
    }

    /// The four fields rows are sorted by.
    fn key(self) -> (u16, u8, u8, u8) {
        let row = self.row();
        (row.name, row.variant, row.size, row.style)
    }

    fn by_key(key: (u16, u8, u8, u8)) -> Option<Self> {
        Self::ALL
            .binary_search_by_key(&key, |icon| icon.key())
            .ok()
            .map(|ix| Self::ALL[ix])
    }

    /// The glyph's name, in upstream's snake case: `people_team`.
    ///
    /// Every size, style and variant of a glyph shares it.
    pub fn name(self) -> &'static str {
        NAMES[usize::from(self.row().name)]
    }

    /// The size the glyph is drawn at.
    pub fn size(self) -> IconSize {
        IconSize::ALL[usize::from(self.row().size)]
    }

    /// How the glyph is drawn.
    pub fn style(self) -> IconStyle {
        IconStyle::ALL[usize::from(self.row().style)]
    }

    /// The language or reading direction this drawing is for, or `None` for
    /// the glyph's own.
    pub fn variant(self) -> Option<IconVariant> {
        match self.row().variant {
            0 => None,
            variant => Some(IconVariant::ALL[usize::from(variant) - 1]),
        }
    }

    /// The icon at `size` in `style`, of the glyph named `name` (its own
    /// drawing, not a variant), if Fluent draws one.
    ///
    /// For a name known when the code is written, the constant is better:
    /// it cannot name an icon that does not exist.
    pub fn find(name: &str, size: IconSize, style: IconStyle) -> Option<Self> {
        let name = NAMES.binary_search(&name).ok()?;
        Self::by_key((name as u16, 0, size as u8, style as u8))
    }

    /// This glyph at another size, if Fluent draws it there.
    pub fn with_size(self, size: IconSize) -> Option<Self> {
        let (name, variant, _, style) = self.key();
        Self::by_key((name, variant, size as u8, style))
    }

    /// This glyph in another style, if Fluent draws it so.
    pub fn with_style(self, style: IconStyle) -> Option<Self> {
        let (name, variant, size, _) = self.key();
        Self::by_key((name, variant, size, style as u8))
    }

    /// This glyph's drawing for `variant`, or its own for `None`, if Fluent
    /// draws one.
    pub fn with_variant(self, variant: Option<IconVariant>) -> Option<Self> {
        let (name, _, size, style) = self.key();
        let variant = variant.map_or(0, |variant| variant as u8 + 1);
        Self::by_key((name, variant, size, style))
    }

    /// The icon's file in the npm package, under its `icons/` directory:
    /// `people_team_20_regular.svg`, or `bg/text_bold_16_regular.svg` for a
    /// variant.
    pub fn upstream_path(self) -> String {
        let file = format!(
            "{}_{}_{}.svg",
            self.name(),
            self.size().edge(),
            self.style().as_str()
        );
        match self.variant() {
            Some(variant) => format!("{}/{file}", variant.as_str()),
            None => file,
        }
    }

    /// The icon whose [`upstream_path`](Self::upstream_path) is `path`.
    pub fn from_upstream_path(path: &str) -> Option<Self> {
        let (variant, file) = match path.split_once('/') {
            Some((directory, file)) => {
                let variant = IconVariant::ALL
                    .iter()
                    .copied()
                    .find(|variant| variant.as_str() == directory)?;
                (Some(variant), file)
            }
            None => (None, path),
        };
        let stem = file.strip_suffix(".svg")?;
        let (rest, style) = stem.rsplit_once('_')?;
        let (name, edge) = rest.rsplit_once('_')?;
        let style = IconStyle::ALL
            .iter()
            .copied()
            .find(|known| known.as_str() == style)?;
        let edge: u16 = edge.parse().ok()?;
        let size = IconSize::ALL
            .iter()
            .copied()
            .find(|size| size.edge() == edge)?;
        let name = NAMES.binary_search(&name).ok()?;
        let variant = variant.map_or(0, |variant| variant as u8 + 1);
        Self::by_key((name as u16, variant, size as u8, style as u8))
    }

    /// The name of this icon's constant: `PEOPLE_TEAM_20_REGULAR`.
    pub fn const_name(self) -> String {
        let mut name = format!(
            "{}_{}_{}",
            self.name().to_ascii_uppercase(),
            self.size().edge(),
            self.style().as_str().to_ascii_uppercase()
        );
        if let Some(variant) = self.variant() {
            name.push('_');
            name.push_str(&variant.as_str().to_ascii_uppercase().replace('-', "_"));
        }
        name
    }

    /// The icon's SVG document, as upstream publishes it.
    pub fn svg(self) -> Vec<u8> {
        let row = self.row();
        let chunk = inflated(row.chunk);
        let start = usize::from(row.offset);
        chunk[start..start + usize::from(row.len)].to_vec()
    }
}

impl fmt::Debug for FluentIcon {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "FluentIcon::{}", self.const_name())
    }
}

/// The runs inflated most recently, newest first. An icon browser or a
/// toolbar asks for neighbouring icons together, and they share a run.
static RECENT: Mutex<Vec<(u16, Arc<[u8]>)>> = Mutex::new(Vec::new());
const RECENT_RUNS: usize = 8;
/// No run is near this; it bounds what a corrupt table could make inflate.
const RUN_LIMIT: usize = 1 << 16;

fn inflated(chunk: u16) -> Arc<[u8]> {
    let mut recent = RECENT
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(ix) = recent.iter().position(|(held, _)| *held == chunk) {
        let entry = recent.remove(ix);
        let bytes = entry.1.clone();
        recent.insert(0, entry);
        return bytes;
    }
    let ix = usize::from(chunk);
    let start = if ix == 0 {
        0
    } else {
        CHUNK_ENDS[ix - 1] as usize
    };
    let end = CHUNK_ENDS[ix] as usize;
    let bytes: Arc<[u8]> =
        miniz_oxide::inflate::decompress_to_vec_with_limit(&CHUNKS[start..end], RUN_LIMIT)
            .expect("the packed icons inflate; tests/icons.rs inflates every one")
            .into();
    recent.insert(0, (chunk, bytes.clone()));
    recent.truncate(RECENT_RUNS);
    bytes
}
