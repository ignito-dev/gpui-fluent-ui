//! Bundled fonts and icons.
//!
//! [`Assets`] serves the bundled fonts and Fluent System Icons through
//! [`gpui_kit::AssetSource`]. The default Fluent theme uses the host's Segoe UI
//! Variable Text or Segoe UI when available. This crate supplies Selawik as
//! the fallback and Inter as an alternative.
//!
//! ```no_run
//! gpui_kit::application()
//!     .with_assets(fluent_assets::Assets)
//!     .run(|cx| {
//!         fluent_assets::load_fonts(cx).expect("the bundled fonts register");
//!         // ... open windows
//!     });
//! ```
//!
//! [`Assets`] serves bytes; it does not style anything. Icons are named by
//! [`IconName`] and resolved to an asset path, and building an `Icon` element
//! around one belongs to the component crate.
//!
//! # Every icon
//!
//! [`IconName`] is the glyphs the components draw. The `all-icons`
//! feature adds the rest of Fluent System Icons, all 22,143 files in every
//! size and style, from the `fluent-icons` crate: [`Assets`] then serves
//! them too, and `FluentIcon` names each one by a constant. An icon
//! element takes either, through [`IconAsset`]. The feature is opt-in (off by
//! default) in both this crate and `gpui-fluent-ui` (`features = ["all-icons"]`).
//! It adds about 3 MB to a binary; without it nothing of the full set is
//! downloaded or built.
//!
//! ```
//! # #[cfg(feature = "all-icons")] {
//! use fluent_assets::{Assets, FluentIcon, IconAsset as _};
//! use gpui_kit::AssetSource as _;
//!
//! let team = FluentIcon::PEOPLE_TEAM_20_REGULAR;
//! assert_eq!(team.path(), "fluent-icons/people_team_20_regular.svg");
//! assert!(Assets.load(&team.path()).unwrap().is_some());
//! # }
//! ```
//!
//! # Bundled fonts
//!
//! The default `bundled-fonts` feature includes Selawik as the fallback
//! for the Segoe families and Inter as an explicit choice. See [`FontFamily`].
//! Together with their SIL OFL 1.1 licence texts they add
//! about 1.1 MB to a binary (stored losslessly compressed with raw DEFLATE and
//! inflated on demand). Disable the feature (`default-features = false`)
//! to omit those font and licence files from [`Assets`]; `fluent-theme` then
//! falls back to each platform's system UI font.
//!
//! An opt-in `bundled-mono-font` feature (off by default) embeds JetBrains Mono
//! (Regular and Bold, about 265 KB compressed) and its SIL OFL 1.1 licence text in
//! [`Assets`]; see [`MonoFontFamily`]. When enabled, [`load_fonts`] and
//! [`load_fonts_for`] register it alongside the UI faces (or on its own when
//! `bundled-fonts` is disabled), and `fluent-theme` defaults
//! `FluentTheme::mono_family` to `"JetBrains Mono"`. GPUI draws its coding
//! ligatures (`!=`, `->`, `=>`) by default via OpenType `calt`; disable them
//! on a text style with `FontFeatures::disable_ligatures()`. When both
//! `bundled-fonts` and `bundled-mono-font` are disabled, [`load_fonts`] and
//! [`load_fonts_for`] are no-ops.
//!
//! The licence of each bundled typeface and icon is recorded in
//! `assets/LICENSES.md`: the code is Apache-2.0, the typefaces SIL OFL 1.1,
//! and the icons MIT.

#![warn(missing_docs)]

mod font;
mod icon_asset;
mod icon_name;
mod packed;
mod source;

#[cfg(feature = "all-icons")]
pub use fluent_icons::{FluentIcon, IconSize, IconStyle, IconVariant};
pub use font::{FontFamily, MonoFontFamily, load_fonts, load_fonts_for};
pub use icon_asset::IconAsset;
pub use icon_name::IconName;
pub use source::Assets;
