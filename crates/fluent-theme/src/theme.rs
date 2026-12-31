use fluent_tokens::{
    Appearance as TokenAppearance, BorderRadiusTokens, BrandRamp, ColorTokens, CurveTokens,
    DurationTokens, FontSizeTokens, FontWeightTokens, LineHeightTokens, ShadowTokens,
    SpacingTokens, StrokeWidthTokens, TypographyRamp,
};
use std::sync::{Arc, LazyLock};

#[cfg(any(feature = "bundled-fonts", doc))]
use fluent_assets::FontFamily;
#[cfg(any(feature = "bundled-mono-font", doc))]
use fluent_assets::MonoFontFamily;
use gpui_kit::{App, DefiniteLength, FontFeatures, FontWeight, Global, SharedString, relative};

use crate::FluentAppearance;

/// The call to `follow_system_appearance` a theme follows. A new theme has
/// none, and neither has a copy of one: a theme an application keeps and puts
/// back later is its choice.
#[derive(Debug, Default)]
pub(crate) struct Follower(pub(crate) Option<u64>);

impl Clone for Follower {
    fn clone(&self) -> Self {
        Self::default()
    }
}

/// The active Fluent 2 theme: one palette, one brand ramp, and the global
/// scales every Fluent control measures itself against.
///
/// Components read roles from here and never raw token values, which is what
/// lets one brand colour or one appearance switch restyle a whole application.
/// The theme is a GPUI global; read it with [`ActiveFluentTheme::fluent`] and
/// change it with [`FluentTheme::update`], which re-projects the Base theme and
/// refreshes every window.
///
/// Lengths are absolute pixels because the Fluent 2 specification is defined in
/// pixels and the project's first goal is matching it exactly. This is the
/// token layer, the one place the project's no-raw-`px()` rule does not apply;
/// components must take their lengths from here rather than writing their own.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct FluentTheme {
    /// The palette currently shown.
    pub appearance: FluentAppearance,
    pub(crate) contrast_palette: Option<crate::ContrastPalette>,
    pub(crate) text_scale: f32,
    /// Which call to `follow_system_appearance` may still change the theme.
    pub(crate) follower: Follower,
    /// The brand ramp the brand roles in `colors` were derived from.
    pub brand: BrandRamp,
    /// Every Fluent colour role, for the active appearance and brand ramp.
    pub colors: ColorTokens,
    /// Fluent's elevation set, which carries its own colours per appearance.
    ///
    /// To clear token-based elevation shadows, replace this field with
    /// [`ShadowTokens::none`] inside [`FluentTheme::update`]:
    /// `FluentTheme::update(|t| t.shadows = ShadowTokens::none(), cx)`.
    /// Switching appearance with [`FluentTheme::change`] rebuilds the theme's
    /// shadows, so reapply the update after an appearance change.
    pub shadows: ShadowTokens,
    /// The corner radii.
    pub radius: BorderRadiusTokens,
    /// The type sizes, by their step in Fluent's ramp.
    pub font_size: FontSizeTokens,
    /// The line height that goes with each type size.
    pub line_height: LineHeightTokens,
    /// Line height for multiline text areas and code editors. The default
    /// scales with the editor font, matching WinUI's 18.75 px at 16 px.
    pub editor_line_height: DefiniteLength,
    /// The Fluent weights, each resolved to one the font family has a face
    /// for. See [`FluentTheme::set_font_family`].
    pub font_weight: FontWeightTokens,
    /// The stroke widths.
    pub stroke: StrokeWidthTokens,
    /// The horizontal and vertical spacing steps.
    pub spacing: SpacingTokens,
    /// How long motion takes.
    pub duration: DurationTokens,
    /// The easing curves motion follows.
    pub curve: CurveTokens,
    /// The named type ramp: `body_1`, `caption_1`, `subtitle_1`, and the rest.
    ///
    /// Its weights are resolved for the font family the same way
    /// `font_weight` is.
    pub typography: TypographyRamp,
    /// The UI font family every Fluent control draws in.
    ///
    /// With `bundled-fonts`, a new theme requests Segoe UI Variable Text.
    /// On installation the theme picks the first available family from
    /// Segoe UI Variable Text, Segoe UI and bundled Selawik. Inter is
    /// available through [`FluentTheme::with_font_family`].
    /// Without bundled fonts the platform's system UI family is used.
    ///
    /// Change it with [`FluentTheme::set_font_family`] or
    /// [`FluentTheme::with_font_family`], which also settle the weights.
    pub font_family: SharedString,
    /// The OpenType features every Fluent control shapes its text with.
    ///
    /// The default asks for `kern` and nothing else. Kerning is on by default
    /// in every shaper, so naming it changes nothing on macOS or Linux, but
    /// GPUI's Windows text system replaces DirectWrite's default feature set
    /// with the three ligature features it lists itself plus whatever is named
    /// here, and that drops kerning. An unkerned label measures a fraction of
    /// a pixel differently, GPUI rounds text widths up, and a button comes out
    /// a pixel narrower or wider than the same button elsewhere.
    ///
    /// Add to the list rather than replacing it — tabular figures are
    /// `("tnum", 1)` — or keep `kern` in whatever replaces it.
    pub font_features: FontFeatures,
    /// The OpenType features monospace controls shape text with.
    ///
    /// Defaults to `[("calt", 0), ("liga", 0)]`, disabling coding ligatures
    /// (`!=`, `->`, `=>`) on user-chosen or system monospace fonts across both
    /// macOS CoreText and Windows DirectWrite while keeping `ccmp` and `locl`
    /// intact for combining marks and complex scripts. To opt in to coding
    /// ligatures, call [`FluentTheme::with_mono_font_features`] with
    /// [`FontFeatures::default`] or `[("calt", 1), ("liga", 1)]`.
    ///
    /// On macOS CoreText, ligatured code fonts with large `GSUB` tables (for
    /// example, standard JetBrains Mono with 460 `GSUB` lookups, 154 in
    /// `calt`) cost ~6.1 ms per 54 × 1 KB lines vs ~0.58 ms for Menlo on Apple
    /// M4 with `calt` on, and remain ~75% slower (~1.0 ms) even with all
    /// OpenType features disabled because CoreText pays for evaluating the
    /// large `GSUB` table regardless of requested features (Windows DirectWrite
    /// is unaffected). Setting `calt=0` and `liga=0` avoids the `calt` cliff on
    /// user-chosen or system monospace fonts, while the `bundled-mono-font`
    /// feature ships JetBrains Mono NL (which omits the `GSUB` table).
    pub mono_font_features: FontFeatures,
    /// The monospace family, for code and numeric alignment.
    ///
    /// Fluent 2's `fontFamilyMonospace` is a CSS stack (Consolas first), and
    /// GPUI resolves one family name rather than a stack. With the opt-in
    /// `bundled-mono-font` feature enabled, this defaults to the bundled
    /// JetBrains Mono NL typeface (`"JetBrains Mono NL"`) registered by
    /// `fluent-assets` so code and fixed-width text render with identical
    /// metrics on every platform. JetBrains Mono NL omits the `GSUB` ligature
    /// table: on macOS CoreText, ligatured code fonts with large `GSUB` tables
    /// (such as standard JetBrains Mono: 460 lookups, 154 in `calt`) cost
    /// ~6.1 ms per 54 × 1 KB lines vs ~0.58 ms for Menlo on Apple M4 with
    /// `calt` on, and remain ~75% slower (~1.0 ms) even with all OpenType
    /// features disabled because CoreText evaluates the `GSUB` table
    /// regardless of requested features (Windows DirectWrite is unaffected).
    /// For user-chosen or system monospace fonts, [`FluentTheme::mono_font_features`]
    /// defaults to `[("calt", 0), ("liga", 0)]` to disable `calt` and `liga`
    /// ligatures (or disable them on an individual text style with
    /// [`FontFeatures::disable_ligatures`]). With `bundled-mono-font` disabled
    /// (the default), it falls back to each platform's default monospace
    /// family (`Menlo` on macOS, `Consolas` on Windows, `DejaVu Sans Mono` on
    /// Linux).
    ///
    /// Change it with [`FluentTheme::with_mono_family`] or by assigning this
    /// field directly.
    pub mono_family: SharedString,
}

impl Global for FluentTheme {}

impl Default for FluentTheme {
    fn default() -> Self {
        Self::light()
    }
}

impl FluentTheme {
    /// Fluent 2's web light theme with Microsoft's brand ramp.
    pub fn light() -> Self {
        Self::new(FluentAppearance::Light)
    }

    /// Fluent 2's web dark theme with Microsoft's brand ramp.
    pub fn dark() -> Self {
        Self::new(FluentAppearance::Dark)
    }

    /// Microsoft's high-contrast theme.
    pub fn high_contrast() -> Self {
        Self::new(FluentAppearance::HighContrast)
    }

    /// The published Fluent theme for `appearance`, with Microsoft's brand ramp.
    pub fn new(appearance: FluentAppearance) -> Self {
        let (colors, shadows) = match appearance {
            FluentAppearance::Light => (ColorTokens::web_light(), ShadowTokens::web_light()),
            FluentAppearance::Dark => (ColorTokens::web_dark(), ShadowTokens::web_dark()),
            FluentAppearance::HighContrast => (
                ColorTokens::teams_high_contrast(),
                ShadowTokens::teams_high_contrast(),
            ),
        };
        Self {
            appearance,
            contrast_palette: None,
            text_scale: 1.,
            follower: Follower::default(),
            brand: BrandRamp::web(),
            colors,
            shadows,
            radius: BorderRadiusTokens::default(),
            font_size: FontSizeTokens::default(),
            line_height: LineHeightTokens::default(),
            editor_line_height: relative(18.75 / 16.),
            font_weight: FontWeightTokens::default(),
            stroke: StrokeWidthTokens::default(),
            spacing: SpacingTokens::default(),
            duration: DurationTokens::default(),
            curve: CurveTokens::default(),
            typography: TypographyRamp::default(),
            font_family: default_font_family(),
            font_features: default_font_features(),
            mono_font_features: default_mono_font_features(),
            mono_family: default_mono_family(),
        }
    }

    /// Re-derives every brand colour role from `ramp`, leaving neutrals alone.
    ///
    /// This is the swappable brand ramp: an application ships its own 16-slot
    /// ramp and every brand-derived role follows, in all three appearances.
    #[must_use]
    pub fn with_brand(mut self, ramp: BrandRamp) -> Self {
        self.set_brand(ramp);
        self
    }

    /// Replaces the font family every control draws in, and settles the
    /// weights for it. See [`FluentTheme::set_font_family`].
    #[must_use]
    pub fn with_font_family(mut self, family: impl Into<SharedString>) -> Self {
        self.set_font_family(family);
        self
    }

    /// Replaces the font family every control draws in, and settles the
    /// weights for it.
    ///
    /// Fluent 2 uses four weights, and not every bundled family has a face for
    /// each: Selawik has no 500. Asking the text system for a missing weight
    /// gets a synthesized or substituted face that differs per platform, so
    /// the theme never asks. `font_weight` and the weights in `typography`
    /// start again from the published Fluent values and each becomes
    /// [`FontFamily::nearest_weight`] of itself, which for Selawik turns
    /// Medium into Regular. Components read their weights from those two
    /// fields and nowhere else, so every component follows.
    ///
    /// Inter and families supplied by the host keep the published weights.
    ///
    /// Because the weights start again from the published values, set the
    /// family before changing a weight by hand.
    pub fn set_font_family(&mut self, family: impl Into<SharedString>) {
        self.font_family = family.into();
        self.font_weight = FontWeightTokens::default();
        self.typography = self.typography.with_weights_of(&TypographyRamp::default());
        self.resolve_font_weights();
    }

    /// The weight to draw `weight` in: itself where the font family has a
    /// face for it, and otherwise the nearest lighter one it does have.
    ///
    /// The theme's own weights are already resolved. This is for a weight
    /// that comes from somewhere else, such as one an application passes to a
    /// component. When the `bundled-fonts` feature is disabled, no UI family
    /// is bundled by this library, so `weight` is returned unchanged.
    ///
    /// This resolves against the UI family only: the monospace family has its
    /// own bundled weights, see `fluent_assets::MonoFontFamily`.
    pub fn weight(&self, weight: FontWeight) -> FontWeight {
        #[cfg(feature = "bundled-fonts")]
        if let Some(family) = FontFamily::from_family_name(&self.font_family) {
            return family.nearest_weight(weight);
        }
        weight
    }

    /// Narrows every weight the theme holds to one its font family has a face
    /// for. Running it twice changes nothing more.
    fn resolve_font_weights(&mut self) {
        #[cfg(feature = "bundled-fonts")]
        {
            let Some(family) = FontFamily::from_family_name(&self.font_family) else {
                return;
            };
            let resolve = |weight| family.nearest_weight(weight);
            self.font_weight = self.font_weight.map(resolve);
            self.typography = self.typography.map_weights(resolve);
        }
    }

    /// Replaces the OpenType features every control shapes its text with.
    ///
    /// Keep `("kern", 1)` in the list; see [`FluentTheme::font_features`].
    #[must_use]
    pub fn with_font_features(mut self, features: FontFeatures) -> Self {
        self.font_features = features;
        self
    }

    /// Replaces the monospace font family used for code and numeric alignment.
    #[must_use]
    pub fn with_mono_family(mut self, family: impl Into<SharedString>) -> Self {
        self.mono_family = family.into();
        self
    }

    /// Replaces the OpenType features monospace controls shape text with.
    ///
    /// Defaults to `[("calt", 0), ("liga", 0)]`; pass
    /// [`FontFeatures::default`] or `[("calt", 1), ("liga", 1)]` to opt in to
    /// coding ligatures. See [`FluentTheme::mono_font_features`].
    #[must_use]
    pub fn with_mono_font_features(mut self, features: FontFeatures) -> Self {
        self.mono_font_features = features;
        self
    }

    fn set_brand(&mut self, ramp: BrandRamp) {
        self.colors.apply_brand(&ramp, self.token_appearance());
        self.brand = ramp;
    }

    fn token_appearance(&self) -> TokenAppearance {
        self.appearance.into()
    }

    /// The active theme.
    ///
    /// Prefer [`ActiveFluentTheme::fluent`], which reads the same global.
    pub fn global(cx: &App) -> &Self {
        cx.global::<Self>()
    }

    /// Installs this theme as the active one.
    ///
    /// Call it once during initialization, before opening windows. It also
    /// projects the Base theme (see [`FluentTheme::sync_base`]) so Base's own
    /// surfaces — scrollbars, resize handles, input placeholders and carets —
    /// are Fluent too.
    pub fn install(mut self, cx: &mut App) {
        self.follower = Follower::default();
        cx.set_global(self);
        Self::resolve_and_sync(cx);
    }

    /// Mutates the active theme, then re-projects Base and refreshes every
    /// window so a change is visible without a restart.
    ///
    /// This is the entry point for a theme or brand switch at runtime. An
    /// application that edits the global directly owns the projection and the
    /// refresh itself.
    ///
    /// Whatever `build` leaves in `font_weight` and `typography` is then
    /// narrowed to the weights the font family has a face for, so a weight or
    /// a family written straight to a field cannot ask for a missing face.
    /// Narrowing never restores a weight: to move to a family with more
    /// weights, call [`FluentTheme::set_font_family`] inside `build`.
    pub fn update(build: impl FnOnce(&mut Self), cx: &mut App) {
        if !cx.has_global::<Self>() {
            cx.set_global(Self::default());
        }
        let theme = cx.global_mut::<Self>();
        let (follower, appearance) = (theme.follower.0, theme.appearance);
        build(theme);
        // Another theme or appearance is the application's choice.
        if theme.follower.0 != follower || theme.appearance != appearance {
            theme.follower = Follower::default();
        }
        Self::apply(cx);
    }

    /// Shows a change made to the global theme.
    pub(crate) fn apply(cx: &mut App) {
        Self::resolve_and_sync(cx);
        cx.refresh_windows();
    }

    /// Switches to another appearance, keeping the active brand ramp,
    /// custom contrast palette and text scale.
    ///
    /// This rebuilds the appearance's colour and shadow tokens; any custom
    /// shadow override such as [`ShadowTokens::none`] must be applied again
    /// with [`FluentTheme::update`].
    ///
    /// This is a choice, so it ends
    /// [`follow_system_appearance`](Self::follow_system_appearance).
    pub fn change(appearance: FluentAppearance, cx: &mut App) {
        Self::update(
            |theme| {
                let mut next = Self::new(appearance).with_brand(theme.brand);
                next.set_font_family(theme.font_family.clone());
                next.font_features = theme.font_features.clone();
                next.mono_font_features = theme.mono_font_features.clone();
                next.mono_family = theme.mono_family.clone();
                next.editor_line_height = theme.editor_line_height;
                next.set_contrast_palette(theme.contrast_palette);
                next.set_text_scale(theme.text_scale);
                *theme = next;
            },
            cx,
        );
    }

    /// Switches the brand ramp, keeping the active appearance.
    pub fn change_brand(ramp: BrandRamp, cx: &mut App) {
        Self::update(|theme| theme.set_brand(ramp), cx);
    }

    // Constructors have no App. Resolve the requested family before projecting
    // it into Base, including when an update installs a freshly built theme.
    fn resolve_and_sync(cx: &mut App) {
        #[cfg(feature = "bundled-fonts")]
        if Self::global(cx).font_family.as_ref() == VARIABLE_TEXT {
            let family = PreferredUiFont::get(cx);
            cx.global_mut::<Self>().font_family = family;
        }
        cx.global_mut::<Self>().resolve_font_weights();
        Self::sync_base(cx);
    }

    /// Projects the active Fluent theme onto the Base theme.
    ///
    /// Base owns behaviour, but a few of its surfaces paint themselves from
    /// [`gpui_kit::base::Theme`]: scrollbars, resize handles, and the parts of
    /// an input a styled frame cannot reach, such as the placeholder, the
    /// selection wash and the caret. Without this projection those would keep
    /// Base's shadcn-derived defaults and be the one un-Fluent thing on screen.
    pub fn sync_base(cx: &mut App) {
        let projection = Self::global(cx).base_tokens();
        let appearance = if Self::global(cx).is_dark() {
            gpui_kit::base::ThemeAppearance::Dark
        } else {
            gpui_kit::base::ThemeAppearance::Light
        };
        let base = gpui_kit::base::Theme::global_mut(cx);
        base.appearance = appearance;
        base.tokens = projection;
    }

    /// The Fluent palette expressed in Base's generic semantic roles.
    ///
    /// Base's roles come from the shadcn vocabulary, which is coarser than
    /// Fluent's; each mapping below is a deliberate choice of the nearest
    /// Fluent role, not a rename.
    fn base_tokens(&self) -> gpui_kit::base::SemanticThemeTokens {
        use gpui_kit::base::{
            RadiusTokens, SemanticThemeTokens, SpacingTokens as BaseSpacingTokens,
            TextStyleToken as BaseTextStyleToken, TypographyTokens as BaseTypographyTokens,
        };

        let c = &self.colors;
        let mut colors = gpui_kit::base::ColorTokens::light();
        colors.background = c.neutral_background_1;
        colors.foreground = c.neutral_foreground_1;
        colors.surface = c.neutral_background_1;
        colors.surface_foreground = c.neutral_foreground_1;
        colors.primary = c.brand_background;
        colors.primary_foreground = c.neutral_foreground_on_brand;
        colors.secondary = c.neutral_background_3;
        colors.secondary_foreground = c.neutral_foreground_1;
        colors.muted = c.neutral_background_3;
        // Base paints an input's placeholder in `muted_foreground`, and Fluent
        // puts the placeholder on `neutral_foreground_4`.
        colors.muted_foreground = c.neutral_foreground_4;
        colors.accent = c.neutral_background_1_hover;
        colors.accent_foreground = c.neutral_foreground_1_hover;
        colors.destructive = c.status_danger_background_3;
        colors.destructive_foreground = c.neutral_foreground_on_brand;
        colors.border = c.neutral_stroke_1;
        colors.input = c.neutral_stroke_1;
        colors.ring = c.stroke_focus_2;
        // Fluent 2 publishes no text-selection token: on the web the browser's
        // own selection colour applies. A desktop renderer has no such default,
        // so the project picks the brand background as a translucent wash,
        // which is what Base does with its accent.
        let mut selection = c.brand_background;
        selection.a = 0.4;
        colors.selection = selection;

        let mut radius = RadiusTokens::default();
        radius.none = self.radius.none;
        radius.sm = self.radius.small;
        radius.md = self.radius.medium;
        radius.lg = self.radius.large;
        radius.xl = self.radius.xlarge;
        radius.full = self.radius.circular;

        let s = &self.spacing.vertical;
        let mut spacing = BaseSpacingTokens::default();
        spacing.xxs = s.xxs;
        spacing.xs = s.xs;
        spacing.sm = s.s;
        spacing.md = s.m;
        spacing.lg = s.l;
        spacing.xl = s.xxl;
        spacing.xxl = s.xxxl;

        // Base's scale is five monotonic steps; Fluent's named ramp is not a
        // scale, so each step takes the Fluent style closest to its role.
        let text = |token: &fluent_tokens::TextStyleToken| {
            let mut style = BaseTextStyleToken::default();
            style.size = token.size;
            style.line_height = token.line_height;
            style.weight = token.weight;
            style
        };
        let mut typography = BaseTypographyTokens::default();
        typography.sans = self.font_family.clone();
        typography.mono = self.mono_family.clone();
        typography.xs = text(&self.typography.caption_1);
        typography.sm = text(&self.typography.body_1);
        typography.md = text(&self.typography.body_2);
        typography.lg = text(&self.typography.subtitle_1);
        typography.xl = text(&self.typography.title_3);
        typography.mono_md = text(&self.typography.body_1);

        let mut shadow = gpui_kit::base::ShadowTokens::default();
        shadow.sm = self.shadows.shadow_4.clone();
        shadow.md = self.shadows.shadow_8.clone();
        shadow.lg = self.shadows.shadow_16.clone();

        let mut tokens = SemanticThemeTokens::default();
        tokens.colors = colors;
        tokens.radius = radius;
        tokens.spacing = spacing;
        tokens.typography = typography;
        tokens.shadow = shadow;
        tokens
    }
}

/// Reads the active Fluent theme from an application context.
///
/// ```ignore
/// let colors = cx.fluent().colors;
/// ```
pub trait ActiveFluentTheme {
    /// The active Fluent theme.
    fn fluent(&self) -> &FluentTheme;
}

impl ActiveFluentTheme for App {
    #[inline(always)]
    fn fluent(&self) -> &FluentTheme {
        FluentTheme::global(self)
    }
}

/// Kerning, named so that Windows applies it; see [`FluentTheme::font_features`].
///
/// One list is shared: a theme is rebuilt on every appearance switch, and the
/// features are part of the key GPUI caches a resolved font under.
fn default_font_features() -> FontFeatures {
    static KERNED: LazyLock<Arc<Vec<(String, u32)>>> =
        LazyLock::new(|| Arc::new(vec![("kern".to_owned(), 1)]));
    FontFeatures(KERNED.clone())
}

/// Disables coding ligatures on monospace fonts across shapers while keeping
/// `ccmp` and `locl` intact; see [`FluentTheme::mono_font_features`].
///
/// One list is shared: a theme is rebuilt on every appearance switch, and the
/// features are part of the key GPUI caches a resolved font under.
fn default_mono_font_features() -> FontFeatures {
    static NO_LIGATURES: LazyLock<Arc<Vec<(String, u32)>>> =
        LazyLock::new(|| Arc::new(vec![("calt".to_owned(), 0), ("liga".to_owned(), 0)]));
    FontFeatures(NO_LIGATURES.clone())
}

#[cfg(feature = "bundled-fonts")]
const VARIABLE_TEXT: &str = "Segoe UI Variable Text";

/// The families preferred over the bundled one, best first.
#[cfg(feature = "bundled-fonts")]
const PREFERRED_FAMILIES: [&str; 2] = [VARIABLE_TEXT, "Segoe UI"];

#[cfg(feature = "bundled-fonts")]
struct PreferredUiFont(SharedString);

#[cfg(feature = "bundled-fonts")]
impl Global for PreferredUiFont {}

#[cfg(feature = "bundled-fonts")]
impl PreferredUiFont {
    fn get(cx: &mut App) -> SharedString {
        // Cache per app so changing appearance never enumerates system fonts.
        if let Some(cached) = cx.try_global::<Self>() {
            return cached.0.clone();
        }
        let family = Self::select(&Self::installed(cx));
        cx.set_global(Self(family.clone()));
        family
    }

    /// The installed families, of which only the preferred ones matter.
    #[cfg(not(target_os = "macos"))]
    fn installed(cx: &App) -> Vec<String> {
        cx.text_system().all_font_names()
    }

    /// The preferred families that are installed.
    ///
    /// GPUI can only list every family, and on macOS that alone takes longer
    /// than the rest of starting the library. So Core Text is asked for these
    /// by name.
    #[cfg(target_os = "macos")]
    fn installed(_: &App) -> Vec<String> {
        PREFERRED_FAMILIES
            .into_iter()
            .filter(|family| is_installed(family))
            .map(str::to_owned)
            .collect()
    }

    fn select(names: &[String]) -> SharedString {
        PREFERRED_FAMILIES
            .into_iter()
            .find_map(|family| names.iter().find(|name| name.eq_ignore_ascii_case(family)))
            .map(|name| name.clone().into())
            .unwrap_or_else(|| FontFamily::default().family_name())
    }
}

/// Whether the system has a font family of this name.
#[cfg(all(feature = "bundled-fonts", target_os = "macos"))]
fn is_installed(family: &str) -> bool {
    core_text::font_collection::create_for_family(family).is_some()
}

fn default_font_family() -> SharedString {
    #[cfg(feature = "bundled-fonts")]
    {
        VARIABLE_TEXT.into()
    }
    #[cfg(not(feature = "bundled-fonts"))]
    {
        if cfg!(target_os = "macos") {
            ".SystemUIFont".into()
        } else if cfg!(target_os = "windows") {
            "Segoe UI".into()
        } else {
            "DejaVu Sans".into()
        }
    }
}

/// The default monospace font family, for code and numeric alignment.
///
/// With the opt-in `bundled-mono-font` feature enabled, this is the bundled
/// JetBrains Mono NL typeface so monospace text renders with identical metrics
/// across macOS, Windows and Linux without the `GSUB` ligature shaping cost on
/// CoreText. With `bundled-mono-font` disabled (the default), this falls back
/// to each platform's monospace family (`Menlo` on macOS, `Consolas` on
/// Windows, `DejaVu Sans Mono` on Linux), matching the Base layer's choice.
fn default_mono_family() -> SharedString {
    #[cfg(feature = "bundled-mono-font")]
    {
        MonoFontFamily::default().family_name()
    }
    #[cfg(not(feature = "bundled-mono-font"))]
    {
        if cfg!(target_os = "macos") {
            "Menlo".into()
        } else if cfg!(target_os = "windows") {
            "Consolas".into()
        } else {
            "DejaVu Sans Mono".into()
        }
    }
}

#[cfg(all(test, feature = "bundled-fonts"))]
mod tests {
    use super::*;

    #[test]
    fn ui_font_preference_is_independent_of_enumeration_order() {
        let select = |names: &[&str]| {
            PreferredUiFont::select(
                &names
                    .iter()
                    .map(|name| name.to_string())
                    .collect::<Vec<_>>(),
            )
        };
        assert_eq!(select(&["Segoe UI", "Inter", VARIABLE_TEXT]), VARIABLE_TEXT);
        assert_eq!(
            select(&["Segoe UI Variable Display", "Segoe UI"]),
            "Segoe UI"
        );
        assert_eq!(select(&["Inter", "Segoe UI Emoji"]), "Selawik");
        assert_eq!(select(&[]), "Selawik");
    }

    // Asking for a family by name gives the answer the list of all of them
    // gives, for a family that is there and for one that is not.
    #[cfg(target_os = "macos")]
    #[test]
    fn a_family_asked_for_by_name_is_installed_when_the_list_has_it() {
        let listed: Vec<String> = core_text::font_manager::copy_available_font_family_names()
            .iter()
            .map(|name| name.to_string())
            .collect();
        for family in ["Helvetica", "Menlo", "Arial"] {
            assert!(listed.iter().any(|name| name == family), "{family}");
        }
        for family in listed.iter().map(String::as_str).chain(PREFERRED_FAMILIES) {
            assert_eq!(
                is_installed(family),
                listed.iter().any(|name| name == family),
                "{family}"
            );
        }
        for family in ["", "Helvetic", "Helvetica Nothing", "No Such Family"] {
            assert!(!is_installed(family), "{family:?}");
        }
    }
}
