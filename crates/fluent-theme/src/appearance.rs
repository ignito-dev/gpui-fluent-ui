use gpui_kit::base::ThemeAppearance;

/// Which Fluent 2 theme an application is showing.
///
/// Fluent 2 publishes three themes the project supports: the web light and
/// dark themes, and the Teams high-contrast theme, which is the one Microsoft
/// ships for forced-colours accessibility. They are separate palettes rather
/// than one palette with a flag, so the appearance selects a whole
/// [`fluent_tokens::ColorTokens`] set, not an inversion of one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum FluentAppearance {
    /// The web light theme. The default.
    #[default]
    Light,
    /// The web dark theme.
    Dark,
    /// The Teams palette by default, or the application's saved
    /// [contrast palette](crate::ContrastPalette). Teams neutrals collapse to black and
    /// white and its accents are pure cyan and green, so a control that
    /// expresses a state only through a subtle background change becomes
    /// indistinguishable here and must express it through a stroke instead.
    /// Interactive neutral/subtle hover, pressed and selected fills turn cyan
    /// (`#1aebff`), as do brand's hover, pressed and selected fills, while
    /// filled status and badge backgrounds turn white (`#ffffff`), so text and
    /// icons over them must switch to matching
    /// foreground tokens (`neutral_foreground_on_brand` or the
    /// `_hover`/`_pressed`/`_selected` foregrounds; see `docs/accessibility.md`).
    HighContrast,
}

impl FluentAppearance {
    /// Whether this appearance paints light text on dark surfaces.
    ///
    /// High contrast counts as dark: the Teams high-contrast palette is built
    /// on a black canvas. For a custom palette, use [`crate::FluentTheme::is_dark`].
    pub fn is_dark(self) -> bool {
        matches!(self, Self::Dark | Self::HighContrast)
    }

    /// Whether this appearance is the high-contrast palette.
    pub fn is_high_contrast(self) -> bool {
        matches!(self, Self::HighContrast)
    }

    /// The matching Base appearance.
    ///
    /// High contrast reports dark for the default Teams canvas. When installing
    /// a custom palette, Base follows [`crate::FluentTheme::is_dark`] instead.
    pub fn base(self) -> ThemeAppearance {
        if self.is_dark() {
            ThemeAppearance::Dark
        } else {
            ThemeAppearance::Light
        }
    }
}

/// The token layer's name for the same three palettes: which derivation
/// rules [`fluent_tokens::ColorTokens::apply_brand`] follows.
impl From<FluentAppearance> for fluent_tokens::Appearance {
    fn from(appearance: FluentAppearance) -> Self {
        match appearance {
            FluentAppearance::Light => Self::Light,
            FluentAppearance::Dark => Self::Dark,
            FluentAppearance::HighContrast => Self::HighContrast,
        }
    }
}
