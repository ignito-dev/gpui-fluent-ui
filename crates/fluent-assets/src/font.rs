#[cfg(any(feature = "bundled-fonts", feature = "bundled-mono-font", doc))]
use crate::Assets;
#[cfg(any(feature = "bundled-fonts", feature = "bundled-mono-font"))]
use anyhow::Context as _;
#[cfg(any(feature = "bundled-fonts", feature = "bundled-mono-font"))]
use gpui_kit::AssetSource as _;
use gpui_kit::{App, FontWeight, SharedString};

/// Which bundled typeface an application renders Fluent text with.
///
/// Fluent 2 specifies Segoe UI, which cannot be redistributed, so two open
/// substitutes are bundled. Selawik is the default bundled fallback when
/// neither Segoe UI Variable Text nor Segoe UI is installed.
///
/// - [`FontFamily::Inter`] bundles all four weights Fluent 2
///   uses — 400, 500, 600 and 700 — so every text role has its own face.
///   The components are measured against the reference with it.
/// - [`FontFamily::Selawik`] is Microsoft's open, metrically Segoe UI
///   compatible font, so line lengths and control widths match what Fluent's
///   own specifications were measured against. It has **no weight 500**: only
///   400, 600 and 700 are published, so a Fluent Medium role falls back to 400
///   there. [`FontFamily::nearest_weight`] performs that mapping. The fallback
///   is downward because 600 reads as a heading, which would make body
///   emphasis shout.
///
/// Both are SIL OFL 1.1; see `assets/LICENSES.md`.
///
/// Non-exhaustive: a family may be added, so match with a wildcard arm, and
/// go through [`FontFamily::ALL`] rather than listing the variants.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Hash)]
#[non_exhaustive]
pub enum FontFamily {
    /// Inter 4.001, with weights 400, 500, 600 and 700.
    Inter,
    /// Selawik 1.01, with weights 400, 600 and 700. No weight 500.
    #[default]
    Selawik,
}

impl FontFamily {
    /// Every bundled UI family in alphabetical order.
    pub const ALL: &'static [Self] = &[Self::Inter, Self::Selawik];

    /// The bundled family that declares `name`, or `None` for a font this
    /// crate does not ship.
    ///
    /// A theme holds its family as a name, because an application may draw in
    /// a font of its own. This is how the theme finds out whether the name is
    /// one whose weights are known, so it can resolve a missing one with
    /// [`FontFamily::nearest_weight`].
    pub fn from_family_name(name: &str) -> Option<Self> {
        Self::ALL
            .iter()
            .copied()
            .find(|family| family.family_name().as_ref() == name)
    }

    /// The family name the bundled files declare, and the name to put in a
    /// `TextStyle`.
    ///
    /// This is the typographic family (`name` table ID 16) that every weight
    /// shares, not the per-face name: Inter's Medium and SemiBold files also
    /// declare the legacy families `Inter Medium` and `Inter SemiBold`, and
    /// asking for either of those would pin one weight and lose the rest.
    pub fn family_name(&self) -> SharedString {
        match self {
            Self::Inter => "Inter",
            Self::Selawik => "Selawik",
        }
        .into()
    }

    /// The bundled faces, as paths [`Assets`] serves, lightest first.
    pub fn asset_paths(&self) -> &'static [&'static str] {
        match self {
            Self::Inter => &[
                "fonts/inter/Inter-Regular.otf",
                "fonts/inter/Inter-Medium.otf",
                "fonts/inter/Inter-SemiBold.otf",
                "fonts/inter/Inter-Bold.otf",
            ],
            Self::Selawik => &[
                "fonts/selawik/selawk.ttf",
                "fonts/selawik/selawksb.ttf",
                "fonts/selawik/selawkb.ttf",
            ],
        }
    }

    /// The weights this family bundles a face for, lightest first.
    ///
    /// Parallel to [`FontFamily::asset_paths`]. Note that [`FontFamily::Selawik`]
    /// omits [`FontWeight::MEDIUM`].
    pub fn bundled_weights(&self) -> &'static [FontWeight] {
        match self {
            Self::Inter => &[
                FontWeight::NORMAL,
                FontWeight::MEDIUM,
                FontWeight::SEMIBOLD,
                FontWeight::BOLD,
            ],
            Self::Selawik => &[FontWeight::NORMAL, FontWeight::SEMIBOLD, FontWeight::BOLD],
        }
    }

    /// The heaviest bundled weight no heavier than `weight`, or
    /// [`FontWeight::NORMAL`] when `weight` is lighter than anything bundled.
    ///
    /// The theme calls this for every weight it hands a component, rather
    /// than guessing what a missing weight becomes: with
    /// [`FontFamily::Selawik`], [`FontWeight::MEDIUM`] resolves to
    /// [`FontWeight::NORMAL`]. The text system would synthesize or round a
    /// missing weight on its own, differently per platform, which is exactly
    /// the variation this crate exists to remove.
    pub fn nearest_weight(&self, weight: FontWeight) -> FontWeight {
        self.bundled_weights()
            .iter()
            .copied()
            .take_while(|bundled| *bundled <= weight)
            .last()
            .unwrap_or(FontWeight::NORMAL)
    }

    /// The path [`Assets`] serves this family's licence text at.
    ///
    /// Both families are under the SIL Open Font License 1.1, which requires
    /// the licence to travel with the font. It is embedded alongside the faces
    /// so a single-file binary can satisfy that from its own assets.
    pub fn license_path(&self) -> &'static str {
        match self {
            Self::Inter => "fonts/inter/LICENSE.txt",
            Self::Selawik => "fonts/selawik/LICENSE.txt",
        }
    }
}

/// Which bundled monospace typeface an application renders code and fixed-width
/// text with when the opt-in `bundled-mono-font` feature is enabled.
///
/// Fluent 2 specifies Consolas, which ships only on Windows. Without
/// `bundled-mono-font`, `fluent-theme` falls back per platform (Menlo on macOS,
/// Consolas on Windows, DejaVu Sans Mono on Linux), so code and fixed-width
/// text measure and wrap differently across platforms. Enabling
/// `bundled-mono-font` embeds [`MonoFontFamily::JetBrainsMonoNl`]
/// (JetBrains Mono NL 2.304, SIL OFL 1.1), registers it alongside the UI faces
/// in [`load_fonts`] / [`load_fonts_for`], and defaults
/// `FluentTheme::mono_family` to `"JetBrains Mono NL"`.
///
/// Why JetBrains Mono NL (no ligatures) is bundled: on macOS CoreText,
/// ligatured code fonts with large `GSUB` tables (such as standard JetBrains
/// Mono, with 460 `GSUB` lookups, 154 in `calt`) cost ~6.1 ms per 54 × 1 KB
/// lines vs ~0.58 ms for Menlo on Apple M4 with `calt` enabled, and remain
/// ~75% slower (~1.0 ms) even with all OpenType features disabled because
/// CoreText pays for the large `GSUB` table regardless of requested features
/// (Windows DirectWrite is unaffected). JetBrains Mono NL omits the `GSUB`
/// table entirely, avoiding coding ligatures (`!=`, `->`, `=>`) and that
/// CoreText shaping penalty. For user-chosen or system monospace fonts that
/// include ligatures, `FluentTheme::mono_font_features` defaults to disabling
/// `calt` and `liga`, or callers can disable them on a text style with
/// `FontFeatures::disable_ligatures()` (or `("calt", 0)`).
///
/// Non-exhaustive: a family may be added, so match with a wildcard arm, and go
/// through [`MonoFontFamily::ALL`] rather than listing the variants.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Hash)]
#[non_exhaustive]
pub enum MonoFontFamily {
    /// JetBrains Mono NL 2.304, with static weights 400 and 700.
    #[default]
    JetBrainsMonoNl,
}

impl MonoFontFamily {
    /// Every bundled monospace family, the default first.
    pub const ALL: &'static [Self] = &[Self::JetBrainsMonoNl];

    /// The bundled monospace family that declares `name`, or `None` for a font
    /// this crate does not ship.
    pub fn from_family_name(name: &str) -> Option<Self> {
        Self::ALL
            .iter()
            .copied()
            .find(|family| family.family_name().as_ref() == name)
    }

    /// The family name the bundled files declare, and the name to put in a
    /// `TextStyle` or `FluentTheme::mono_family`.
    pub fn family_name(&self) -> SharedString {
        match self {
            Self::JetBrainsMonoNl => "JetBrains Mono NL",
        }
        .into()
    }

    /// The bundled faces, as paths [`Assets`] serves when `bundled-mono-font`
    /// is enabled, lightest first.
    pub fn asset_paths(&self) -> &'static [&'static str] {
        match self {
            Self::JetBrainsMonoNl => &[
                "fonts/jetbrains-mono/JetBrainsMonoNL-Regular.ttf",
                "fonts/jetbrains-mono/JetBrainsMonoNL-Bold.ttf",
            ],
        }
    }

    /// The weights this family bundles a face for, lightest first.
    ///
    /// Parallel to [`MonoFontFamily::asset_paths`].
    pub fn bundled_weights(&self) -> &'static [FontWeight] {
        match self {
            Self::JetBrainsMonoNl => &[FontWeight::NORMAL, FontWeight::BOLD],
        }
    }

    /// The heaviest bundled weight no heavier than `weight`, or
    /// [`FontWeight::NORMAL`] when `weight` is lighter than anything bundled.
    pub fn nearest_weight(&self, weight: FontWeight) -> FontWeight {
        self.bundled_weights()
            .iter()
            .copied()
            .take_while(|bundled| *bundled <= weight)
            .last()
            .unwrap_or(FontWeight::NORMAL)
    }

    /// The path [`Assets`] serves this family's licence text at when
    /// `bundled-mono-font` is enabled.
    ///
    /// JetBrains Mono NL is under the SIL Open Font License 1.1, which requires
    /// the licence to travel with the font. It is embedded alongside the faces
    /// so a single-file binary can satisfy that from its own assets.
    pub fn license_path(&self) -> &'static str {
        match self {
            Self::JetBrainsMonoNl => "fonts/jetbrains-mono/LICENSE.txt",
        }
    }
}

/// Registers all bundled UI families in one batch,
/// and — when the opt-in `bundled-mono-font` feature is enabled — the bundled
/// monospace family, [`MonoFontFamily::JetBrainsMonoNl`].
///
/// Call it once from the `run` closure, before opening a window. Registering
/// the same faces again is harmless but clears the text system's layout cache.
///
/// When both `bundled-fonts` and `bundled-mono-font` are disabled, no font
/// files are embedded and this function does nothing and returns `Ok(())`.
pub fn load_fonts(cx: &mut App) -> anyhow::Result<()> {
    register_fonts(FontFamily::ALL, cx)
}

/// Registers every bundled weight of `family` (when the default-on
/// `bundled-fonts` feature is enabled) and [`MonoFontFamily::default`] (when
/// the opt-in `bundled-mono-font` feature is enabled) with the text system.
///
/// Use this instead of [`load_fonts`] to register only one UI family.
///
/// When both `bundled-fonts` and `bundled-mono-font` are disabled, no font
/// files are embedded and this function does nothing and returns `Ok(())`.
pub fn load_fonts_for(family: FontFamily, cx: &mut App) -> anyhow::Result<()> {
    register_fonts(&[family], cx)
}

fn register_fonts(families: &[FontFamily], cx: &mut App) -> anyhow::Result<()> {
    #[cfg(any(feature = "bundled-fonts", feature = "bundled-mono-font"))]
    {
        let mut faces = Vec::new();
        #[cfg(feature = "bundled-fonts")]
        {
            for path in families.iter().flat_map(FontFamily::asset_paths) {
                faces.push(
                    Assets
                        .load(path)?
                        .with_context(|| format!("bundled font \"{path}\" is missing"))?,
                );
            }
        }
        #[cfg(not(feature = "bundled-fonts"))]
        let _ = families;

        #[cfg(feature = "bundled-mono-font")]
        {
            for path in MonoFontFamily::default().asset_paths() {
                faces.push(
                    Assets
                        .load(path)?
                        .with_context(|| format!("bundled mono font \"{path}\" is missing"))?,
                );
            }
        }

        cx.text_system()
            .add_fonts(faces)
            .context("registering bundled fonts")
    }
    #[cfg(not(any(feature = "bundled-fonts", feature = "bundled-mono-font")))]
    {
        let _ = (families, cx);
        Ok(())
    }
}
