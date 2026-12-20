//! The theme's contracts: which appearance gives which palette, what a brand
//! ramp changes and what it leaves alone, and what a runtime switch keeps.

#[cfg(feature = "bundled-fonts")]
use std::cell::RefCell;
use std::sync::Arc;

#[cfg(feature = "bundled-fonts")]
use fluent_assets::FontFamily;
use fluent_theme::{ActiveFluentTheme as _, FluentAppearance, FluentTheme};
use fluent_tokens::{BrandRamp, ColorTokens, FontWeightTokens, ShadowTokens, TypographyRamp};
use gpui_kit::{FontFeatures, FontWeight, Hsla, TestAppContext, hsla};

/// A ramp no published theme uses, so a role that still shows Microsoft's blue
/// did not follow the ramp.
fn sentinel_ramp() -> BrandRamp {
    let mut ramp = BrandRamp::web();
    for (step, slot) in [
        &mut ramp.slot_10,
        &mut ramp.slot_20,
        &mut ramp.slot_30,
        &mut ramp.slot_40,
        &mut ramp.slot_50,
        &mut ramp.slot_60,
        &mut ramp.slot_70,
        &mut ramp.slot_80,
        &mut ramp.slot_90,
        &mut ramp.slot_100,
        &mut ramp.slot_110,
        &mut ramp.slot_120,
        &mut ramp.slot_130,
        &mut ramp.slot_140,
        &mut ramp.slot_150,
        &mut ramp.slot_160,
    ]
    .into_iter()
    .enumerate()
    {
        *slot = hsla(0.33, 1., 0.05 + step as f32 * 0.05, 1.);
    }
    ramp
}

fn init(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::base::init(cx);
        fluent_theme::init(cx);
    });
}

#[test]
fn each_appearance_starts_from_its_published_palette() {
    assert_eq!(FluentTheme::light().colors, ColorTokens::web_light());
    assert_eq!(FluentTheme::dark().colors, ColorTokens::web_dark());
    assert_eq!(
        FluentTheme::high_contrast().colors,
        ColorTokens::teams_high_contrast()
    );
    assert_eq!(FluentTheme::default().appearance, FluentAppearance::Light);
}

#[test]
fn a_brand_ramp_moves_brand_roles_and_leaves_neutrals_alone() {
    let ramp = sentinel_ramp();
    for appearance in [FluentAppearance::Light, FluentAppearance::Dark] {
        let published = FluentTheme::new(appearance);
        let branded = FluentTheme::new(appearance).with_brand(ramp);

        assert_ne!(
            branded.colors.brand_background, published.colors.brand_background,
            "{appearance:?}: the brand background did not follow the ramp"
        );
        assert_ne!(
            branded.colors.compound_brand_stroke,
            published.colors.compound_brand_stroke
        );
        assert_eq!(
            branded.colors.neutral_background_1,
            published.colors.neutral_background_1
        );
        assert_eq!(
            branded.colors.neutral_foreground_1,
            published.colors.neutral_foreground_1
        );
        assert_eq!(
            branded.colors.neutral_stroke_accessible,
            published.colors.neutral_stroke_accessible
        );
        assert_eq!(branded.brand, ramp);
    }
}

#[test]
fn light_and_dark_read_different_slots_of_the_same_ramp() {
    let ramp = sentinel_ramp();
    let light = FluentTheme::light().with_brand(ramp);
    let dark = FluentTheme::dark().with_brand(ramp);

    assert_eq!(light.colors.brand_background, ramp.slot_80);
    assert_eq!(dark.colors.brand_background, ramp.slot_70);
}

#[test]
fn high_contrast_ignores_the_brand_ramp() {
    // Microsoft's high-contrast theme is built from system-like colours and
    // takes no ramp; a brand colour there would defeat its purpose.
    let branded = FluentTheme::high_contrast().with_brand(sentinel_ramp());
    assert_eq!(branded.colors, ColorTokens::teams_high_contrast());
}

#[test]
fn applying_a_ramp_twice_is_the_same_as_applying_the_last_one() {
    let first = sentinel_ramp();
    let direct = FluentTheme::light().with_brand(BrandRamp::web());
    let via_sentinel = FluentTheme::light()
        .with_brand(first)
        .with_brand(BrandRamp::web());
    assert_eq!(via_sentinel.colors, direct.colors);
    assert_eq!(direct.colors, ColorTokens::web_light());
}

#[gpui_kit::test]
fn init_installs_the_light_theme_once(cx: &mut TestAppContext) {
    init(cx);
    cx.update(|cx| {
        assert_eq!(cx.fluent().appearance, FluentAppearance::Light);

        FluentTheme::dark().install(cx);
        // A second `init` must not replace a theme the application chose.
        fluent_theme::init(cx);
        assert_eq!(cx.fluent().appearance, FluentAppearance::Dark);
    });
}

/// GPUI's Windows text system kerns only when the font names `kern`, so a
/// theme that stopped naming it would move text-sized controls by a pixel on
/// that platform alone.
#[test]
fn every_appearance_asks_for_kerning() {
    for theme in [
        FluentTheme::light(),
        FluentTheme::dark(),
        FluentTheme::high_contrast(),
    ] {
        assert_eq!(
            theme.font_features.tag_value_list(),
            [("kern".to_owned(), 1)],
            "{:?}",
            theme.appearance
        );
    }
}

#[test]
fn every_appearance_disables_mono_coding_ligatures_by_default() {
    for theme in [
        FluentTheme::light(),
        FluentTheme::dark(),
        FluentTheme::high_contrast(),
    ] {
        assert_eq!(
            theme.mono_font_features.tag_value_list(),
            [("calt".to_owned(), 0), ("liga".to_owned(), 0)],
            "{:?}",
            theme.appearance
        );
        assert_eq!(
            theme.font_features.tag_value_list(),
            [("kern".to_owned(), 1)],
            "{:?}",
            theme.appearance
        );
    }
}

#[test]
fn with_mono_font_features_overrides_default_mono_font_features() {
    let default_features = FluentTheme::light().with_mono_font_features(FontFeatures::default());
    assert!(
        default_features
            .mono_font_features
            .tag_value_list()
            .is_empty()
    );

    let enabled = FontFeatures(Arc::new(vec![
        ("calt".to_owned(), 1),
        ("liga".to_owned(), 1),
    ]));
    let opted_in = FluentTheme::dark().with_mono_font_features(enabled.clone());
    assert_eq!(opted_in.mono_font_features, enabled);
    assert_eq!(
        opted_in.font_features.tag_value_list(),
        [("kern".to_owned(), 1)]
    );
}

#[gpui_kit::test]
fn changing_appearance_keeps_the_brand_and_the_font(cx: &mut TestAppContext) {
    init(cx);
    let ramp = sentinel_ramp();
    let tabular = FontFeatures(Arc::new(vec![
        ("kern".to_owned(), 1),
        ("tnum".to_owned(), 1),
    ]));
    cx.update(|cx| {
        FluentTheme::light()
            .with_brand(ramp)
            .with_font_family("Selawik")
            .with_font_features(tabular.clone())
            .install(cx);

        FluentTheme::change(FluentAppearance::Dark, cx);
        let theme = cx.fluent();
        assert_eq!(theme.appearance, FluentAppearance::Dark);
        assert_eq!(theme.brand, ramp);
        assert_eq!(theme.colors.brand_background, ramp.slot_70);
        assert_eq!(theme.font_family.as_ref(), "Selawik");
        assert_eq!(theme.font_features, tabular);
        assert_eq!(
            theme.colors.neutral_background_1,
            ColorTokens::web_dark().neutral_background_1
        );
    });
}

#[gpui_kit::test]
fn the_brand_survives_a_trip_through_high_contrast(cx: &mut TestAppContext) {
    init(cx);
    let ramp = sentinel_ramp();
    cx.update(|cx| {
        FluentTheme::change_brand(ramp, cx);
        FluentTheme::change(FluentAppearance::HighContrast, cx);
        assert_eq!(cx.fluent().colors, ColorTokens::teams_high_contrast());

        FluentTheme::change(FluentAppearance::Light, cx);
        assert_eq!(cx.fluent().colors.brand_background, ramp.slot_80);
    });
}

#[gpui_kit::test]
fn changing_the_brand_keeps_the_appearance(cx: &mut TestAppContext) {
    init(cx);
    cx.update(|cx| {
        FluentTheme::change(FluentAppearance::Dark, cx);
        FluentTheme::change_brand(sentinel_ramp(), cx);
        let theme = cx.fluent();
        assert_eq!(theme.appearance, FluentAppearance::Dark);
        assert_eq!(theme.colors.brand_background, sentinel_ramp().slot_70);
    });
}

#[gpui_kit::test]
fn base_surfaces_follow_the_fluent_theme(cx: &mut TestAppContext) {
    init(cx);
    cx.update(|cx| {
        // Base paints a few things itself — scrollbars, the caret, an input's
        // placeholder — from its own theme. The projection keeps those Fluent.
        let expect = |cx: &gpui_kit::App| {
            let fluent = cx.fluent().clone();
            let base = gpui_kit::base::Theme::global(cx);
            let colors = &base.tokens.colors;
            assert_eq!(colors.background, fluent.colors.neutral_background_1);
            assert_eq!(colors.foreground, fluent.colors.neutral_foreground_1);
            assert_eq!(colors.accent, fluent.colors.neutral_background_1_hover);
            assert_eq!(
                colors.accent_foreground,
                fluent.colors.neutral_foreground_1_hover
            );
            assert_eq!(colors.primary, fluent.colors.brand_background);
            assert_eq!(colors.muted_foreground, fluent.colors.neutral_foreground_4);
            assert_eq!(colors.ring, fluent.colors.stroke_focus_2);
            assert_eq!(
                colors.selection,
                Hsla {
                    a: 0.4,
                    ..fluent.colors.brand_background
                }
            );
            assert_eq!(base.tokens.radius.md, fluent.radius.medium);
            assert_eq!(base.tokens.typography.sans, fluent.font_family);
            assert_eq!(base.tokens.typography.mono, fluent.mono_family);
            assert_eq!(
                base.tokens.typography.sm.size,
                fluent.typography.body_1.size
            );
            assert_eq!(base.appearance, fluent.appearance.base());
        };

        expect(cx);
        FluentTheme::change(FluentAppearance::Dark, cx);
        expect(cx);
        FluentTheme::change(FluentAppearance::HighContrast, cx);
        expect(cx);
        FluentTheme::change_brand(sentinel_ramp(), cx);
        expect(cx);
    });
}

/// Every weight `theme` hands a component: the four scale steps and each step
/// of the type ramp.
#[cfg(feature = "bundled-fonts")]
fn weights_of(theme: &FluentTheme) -> Vec<FontWeight> {
    let seen = RefCell::new(Vec::new());
    let record = |weight| {
        seen.borrow_mut().push(weight);
        weight
    };
    let _ = theme.font_weight.map(record);
    let _ = theme.typography.map_weights(record);
    seen.into_inner()
}

#[cfg(feature = "bundled-fonts")]
#[test]
fn new_themes_request_segoe_ui_variable_text() {
    for theme in [
        FluentTheme::light(),
        FluentTheme::dark(),
        FluentTheme::high_contrast(),
    ] {
        assert_eq!(
            theme.font_family.as_ref(),
            "Segoe UI Variable Text",
            "{:?}",
            theme.appearance
        );
    }
}

#[cfg(not(feature = "bundled-fonts"))]
fn expected_system_ui_family() -> &'static str {
    if cfg!(target_os = "macos") {
        ".SystemUIFont"
    } else if cfg!(target_os = "windows") {
        "Segoe UI"
    } else {
        "DejaVu Sans"
    }
}

#[cfg(not(feature = "bundled-fonts"))]
#[test]
fn default_font_family_falls_back_to_system_ui_without_bundled_fonts() {
    let expected = expected_system_ui_family();
    for theme in [
        FluentTheme::light(),
        FluentTheme::dark(),
        FluentTheme::high_contrast(),
    ] {
        assert_eq!(
            theme.font_family.as_ref(),
            expected,
            "{:?}",
            theme.appearance
        );
        assert_ne!(theme.font_family.as_ref(), "Inter");
        assert_eq!(theme.font_weight, FontWeightTokens::default());
        assert_eq!(theme.typography, TypographyRamp::default());
        assert_eq!(theme.weight(FontWeight::BLACK), FontWeight::BLACK);
    }
}

#[cfg(not(feature = "bundled-fonts"))]
#[gpui_kit::test]
fn base_theme_receives_system_ui_font_without_bundled_fonts(cx: &mut TestAppContext) {
    init(cx);
    cx.update(|cx| {
        let expected = expected_system_ui_family();
        assert_eq!(cx.fluent().font_family.as_ref(), expected);
        assert_eq!(
            gpui_kit::base::Theme::global(cx)
                .tokens
                .typography
                .sans
                .as_ref(),
            expected
        );
    });
}

#[cfg(feature = "bundled-mono-font")]
#[test]
fn the_default_mono_family_is_jetbrains_mono_nl_with_bundled_mono_font() {
    for theme in [
        FluentTheme::light(),
        FluentTheme::dark(),
        FluentTheme::high_contrast(),
    ] {
        assert_eq!(
            theme.mono_family.as_ref(),
            "JetBrains Mono NL",
            "{:?}",
            theme.appearance
        );
    }
}

#[cfg(feature = "bundled-mono-font")]
#[gpui_kit::test]
fn base_theme_receives_jetbrains_mono_nl_with_bundled_mono_font(cx: &mut TestAppContext) {
    init(cx);
    cx.update(|cx| {
        assert_eq!(cx.fluent().mono_family.as_ref(), "JetBrains Mono NL");
        assert_eq!(
            gpui_kit::base::Theme::global(cx)
                .tokens
                .typography
                .mono
                .as_ref(),
            "JetBrains Mono NL"
        );
    });
}

#[cfg(not(feature = "bundled-mono-font"))]
fn expected_platform_mono_family() -> &'static str {
    if cfg!(target_os = "macos") {
        "Menlo"
    } else if cfg!(target_os = "windows") {
        "Consolas"
    } else {
        "DejaVu Sans Mono"
    }
}

#[cfg(not(feature = "bundled-mono-font"))]
#[test]
fn default_mono_family_falls_back_to_platform_mono_without_bundled_mono_font() {
    let expected = expected_platform_mono_family();
    for theme in [
        FluentTheme::light(),
        FluentTheme::dark(),
        FluentTheme::high_contrast(),
    ] {
        assert_eq!(
            theme.mono_family.as_ref(),
            expected,
            "{:?}",
            theme.appearance
        );
        assert_ne!(theme.mono_family.as_ref(), "JetBrains Mono NL");
    }
}

#[cfg(not(feature = "bundled-mono-font"))]
#[gpui_kit::test]
fn base_theme_receives_platform_mono_without_bundled_mono_font(cx: &mut TestAppContext) {
    init(cx);
    cx.update(|cx| {
        let expected = expected_platform_mono_family();
        assert_eq!(cx.fluent().mono_family.as_ref(), expected);
        assert_eq!(
            gpui_kit::base::Theme::global(cx)
                .tokens
                .typography
                .mono
                .as_ref(),
            expected
        );
    });
}

#[gpui_kit::test]
fn custom_mono_family_is_kept_across_install_and_appearance_changes(cx: &mut TestAppContext) {
    init(cx);
    cx.update(|cx| {
        FluentTheme::light()
            .with_mono_family("Custom Mono")
            .install(cx);
        assert_eq!(cx.fluent().mono_family.as_ref(), "Custom Mono");
        assert_eq!(
            gpui_kit::base::Theme::global(cx)
                .tokens
                .typography
                .mono
                .as_ref(),
            "Custom Mono"
        );

        FluentTheme::change(FluentAppearance::Dark, cx);
        assert_eq!(cx.fluent().mono_family.as_ref(), "Custom Mono");
        assert_eq!(
            gpui_kit::base::Theme::global(cx)
                .tokens
                .typography
                .mono
                .as_ref(),
            "Custom Mono"
        );

        FluentTheme::update(|theme| theme.mono_family = "Another Mono".into(), cx);
        assert_eq!(cx.fluent().mono_family.as_ref(), "Another Mono");
        assert_eq!(
            gpui_kit::base::Theme::global(cx)
                .tokens
                .typography
                .mono
                .as_ref(),
            "Another Mono"
        );
    });
}

#[gpui_kit::test]
fn custom_mono_font_features_are_kept_across_change_and_update(cx: &mut TestAppContext) {
    init(cx);
    let custom = FontFeatures(Arc::new(vec![
        ("calt".to_owned(), 1),
        ("liga".to_owned(), 1),
    ]));
    let updated = FontFeatures::default();
    cx.update(|cx| {
        FluentTheme::light()
            .with_mono_font_features(custom.clone())
            .install(cx);
        assert_eq!(cx.fluent().mono_font_features, custom);

        FluentTheme::change(FluentAppearance::Dark, cx);
        assert_eq!(cx.fluent().mono_font_features, custom);

        FluentTheme::change(FluentAppearance::HighContrast, cx);
        assert_eq!(cx.fluent().mono_font_features, custom);

        FluentTheme::update(|theme| theme.mono_font_features = updated.clone(), cx);
        assert_eq!(cx.fluent().mono_font_features, updated);

        FluentTheme::change(FluentAppearance::Light, cx);
        assert_eq!(cx.fluent().mono_font_features, updated);
    });
}

#[test]
fn an_uninstalled_theme_keeps_the_published_weights() {
    let theme = FluentTheme::light();
    assert_eq!(theme.font_weight, FontWeightTokens::default());
    assert_eq!(theme.typography, TypographyRamp::default());
    assert_eq!(
        FluentTheme::light().with_font_family("Inter").typography,
        TypographyRamp::default()
    );
}

#[cfg(feature = "bundled-fonts")]
#[test]
fn every_weight_resolves_to_a_face_its_family_bundles() {
    for &family in FontFamily::ALL {
        let theme = FluentTheme::light().with_font_family(family.family_name());
        let published = weights_of(&FluentTheme::light());
        let resolved = weights_of(&theme);
        assert_eq!(resolved.len(), published.len());
        for (published, resolved) in published.into_iter().zip(resolved) {
            assert!(
                family.bundled_weights().contains(&resolved),
                "{family:?} is asked for weight {resolved}, which it has no face for"
            );
            assert_eq!(resolved, family.nearest_weight(published), "{family:?}");
        }
    }
}

#[cfg(feature = "bundled-fonts")]
#[test]
fn selawik_draws_medium_roles_in_regular() {
    let published = FluentTheme::light();
    assert_eq!(published.font_weight.medium, FontWeight::MEDIUM);
    assert!(
        weights_of(&published).contains(&FontWeight::MEDIUM),
        "nothing in the published theme is Medium, so this test proves nothing"
    );

    let selawik = FluentTheme::light().with_font_family("Selawik");
    assert_eq!(selawik.font_weight.medium, FontWeight::NORMAL);
    assert_eq!(selawik.font_weight.regular, FontWeight::NORMAL);
    assert_eq!(selawik.font_weight.semibold, FontWeight::SEMIBOLD);
    assert_eq!(selawik.font_weight.bold, FontWeight::BOLD);
    assert!(!weights_of(&selawik).contains(&FontWeight::MEDIUM));
    // Only weights move: a size or a line height is the font's business.
    assert_eq!(
        selawik
            .typography
            .with_weights_of(&TypographyRamp::default()),
        TypographyRamp::default()
    );
}

#[cfg(feature = "bundled-fonts")]
#[test]
fn returning_to_a_family_with_more_weights_restores_them() {
    let mut theme = FluentTheme::light().with_font_family("Selawik");
    theme.set_font_family("Inter");
    assert_eq!(theme.font_weight, FontWeightTokens::default());
    assert_eq!(theme.typography, TypographyRamp::default());
}

#[test]
fn a_family_the_project_does_not_bundle_keeps_the_published_weights() {
    let theme = FluentTheme::light().with_font_family("Custom Sans");
    assert_eq!(theme.font_weight, FontWeightTokens::default());
    assert_eq!(theme.typography, TypographyRamp::default());
    assert_eq!(theme.weight(FontWeight(450.)), FontWeight(450.));
}

#[cfg(feature = "bundled-fonts")]
#[test]
fn a_weight_from_elsewhere_resolves_against_the_family() {
    let inter = FluentTheme::light().with_font_family("Inter");
    assert_eq!(inter.weight(FontWeight::MEDIUM), FontWeight::MEDIUM);
    assert_eq!(inter.weight(FontWeight::BLACK), FontWeight::BOLD);

    let selawik = FluentTheme::light().with_font_family("Selawik");
    assert_eq!(selawik.weight(FontWeight::MEDIUM), FontWeight::NORMAL);
    assert_eq!(selawik.weight(FontWeight::SEMIBOLD), FontWeight::SEMIBOLD);
}

#[cfg(feature = "bundled-fonts")]
#[gpui_kit::test]
fn changing_appearance_keeps_the_weights_resolved(cx: &mut TestAppContext) {
    init(cx);
    cx.update(|cx| {
        FluentTheme::light().with_font_family("Selawik").install(cx);
        let weights = weights_of(cx.fluent());
        FluentTheme::update(|theme| theme.set_text_scale(2.25), cx);
        assert_eq!(weights_of(cx.fluent()), weights);
        FluentTheme::change(FluentAppearance::Dark, cx);
        assert_eq!(weights_of(cx.fluent()), weights);
        assert_eq!(cx.fluent().font_weight.medium, FontWeight::NORMAL);
        assert!(!weights_of(cx.fluent()).contains(&FontWeight::MEDIUM));
    });
}

#[cfg(feature = "bundled-fonts")]
#[gpui_kit::test]
fn a_family_or_weight_written_to_a_field_is_resolved_on_update(cx: &mut TestAppContext) {
    init(cx);
    cx.update(|cx| {
        // The family alone: the weights it lacks follow.
        FluentTheme::update(|theme| theme.font_family = "Selawik".into(), cx);
        assert_eq!(cx.fluent().font_weight.medium, FontWeight::NORMAL);
        assert!(!weights_of(cx.fluent()).contains(&FontWeight::MEDIUM));
        let base = gpui_kit::base::Theme::global(cx);
        assert_eq!(
            base.tokens.typography.sm.weight,
            cx.fluent().typography.body_1.weight
        );

        // A weight alone: one the family lacks is narrowed.
        FluentTheme::update(
            |theme| {
                theme.font_weight.semibold = FontWeight::MEDIUM;
                theme.typography.body_1.weight = FontWeight::BLACK;
            },
            cx,
        );
        assert_eq!(cx.fluent().font_weight.semibold, FontWeight::NORMAL);
        assert_eq!(cx.fluent().typography.body_1.weight, FontWeight::BOLD);
    });
}

#[cfg(feature = "bundled-fonts")]
#[gpui_kit::test]
fn installing_resolves_a_theme_built_field_by_field(cx: &mut TestAppContext) {
    init(cx);
    cx.update(|cx| {
        let mut theme = FluentTheme::light();
        theme.font_family = "Selawik".into();
        theme.install(cx);
        assert_eq!(cx.fluent().font_weight.medium, FontWeight::NORMAL);
    });
}

#[gpui_kit::test]
fn shadow_tokens_none_clears_base_projection_and_reapplies_after_change(cx: &mut TestAppContext) {
    init(cx);
    cx.update(|cx| {
        // Default themes keep their published shadows unchanged.
        for (appearance, expected) in [
            (FluentAppearance::Light, ShadowTokens::web_light()),
            (FluentAppearance::Dark, ShadowTokens::web_dark()),
            (
                FluentAppearance::HighContrast,
                ShadowTokens::teams_high_contrast(),
            ),
        ] {
            let theme = FluentTheme::new(appearance);
            assert_eq!(theme.shadows, expected, "{appearance:?}");
            assert!(!theme.shadows.shadow_4.is_empty(), "{appearance:?}");
        }

        assert!(
            !gpui_kit::base::Theme::global(cx)
                .tokens
                .shadow
                .sm
                .is_empty()
        );
        assert!(
            !gpui_kit::base::Theme::global(cx)
                .tokens
                .shadow
                .md
                .is_empty()
        );
        assert!(
            !gpui_kit::base::Theme::global(cx)
                .tokens
                .shadow
                .lg
                .is_empty()
        );

        FluentTheme::update(|theme| theme.shadows = ShadowTokens::none(), cx);
        assert_eq!(cx.fluent().shadows, ShadowTokens::none());
        let base_shadows = &gpui_kit::base::Theme::global(cx).tokens.shadow;
        assert!(base_shadows.sm.is_empty());
        assert!(base_shadows.md.is_empty());
        assert!(base_shadows.lg.is_empty());

        // Switching appearance rebuilds the palette and its shadows.
        FluentTheme::change(FluentAppearance::Dark, cx);
        assert_eq!(cx.fluent().shadows, ShadowTokens::web_dark());
        let base_shadows = &gpui_kit::base::Theme::global(cx).tokens.shadow;
        assert_eq!(base_shadows.sm, ShadowTokens::web_dark().shadow_4);
        assert_eq!(base_shadows.md, ShadowTokens::web_dark().shadow_8);
        assert_eq!(base_shadows.lg, ShadowTokens::web_dark().shadow_16);

        // Reapplying clears them again on the new appearance.
        FluentTheme::update(|theme| theme.shadows = ShadowTokens::none(), cx);
        assert_eq!(cx.fluent().shadows, ShadowTokens::none());
        let base_shadows = &gpui_kit::base::Theme::global(cx).tokens.shadow;
        assert!(base_shadows.sm.is_empty());
        assert!(base_shadows.md.is_empty());
        assert!(base_shadows.lg.is_empty());
    });
}

#[gpui_kit::test]
fn custom_contrast_survives_brand_and_appearance_changes(cx: &mut TestAppContext) {
    use fluent_theme::ContrastPalette;
    use gpui_kit::{
        base::{Theme, ThemeAppearance},
        rgb,
    };
    init(cx);
    cx.update(|cx| {
        for (canvas, text, highlight, link, disabled, appearance) in [
            (
                0xfffce8,
                0x171717,
                0x422080,
                0x002991,
                0x545454,
                ThemeAppearance::Light,
            ),
            (
                0x111827,
                0xffffff,
                0xffcc00,
                0x44eeff,
                0xb0b0b0,
                ThemeAppearance::Dark,
            ),
            (
                0x0000ff,
                0xffff00,
                0xffffff,
                0x00ffff,
                0xcccccc,
                ThemeAppearance::Dark,
            ),
        ] {
            let palette = ContrastPalette {
                canvas: rgb(canvas).into(),
                text: rgb(text).into(),
                highlight: rgb(highlight).into(),
                link: rgb(link).into(),
                disabled: rgb(disabled).into(),
            };
            FluentTheme::light()
                .with_contrast_palette(palette)
                .install(cx);
            assert_eq!(cx.fluent().colors, ColorTokens::web_light());
            assert_eq!(cx.fluent().contrast_palette(), Some(palette));
            FluentTheme::change(FluentAppearance::HighContrast, cx);
            FluentTheme::change_brand(sentinel_ramp(), cx);
            let c = &cx.fluent().colors;
            let allowed = [
                palette.canvas,
                palette.text,
                palette.highlight,
                palette.link,
                palette.disabled,
            ];
            for (role, value) in c.roles() {
                if value.a == 1. {
                    assert!(
                        allowed.contains(&value),
                        "{role} escaped the custom palette"
                    );
                }
            }
            assert_eq!(c.neutral_background_1, palette.canvas);
            assert_eq!(c.neutral_foreground_1, palette.text);
            assert_eq!(c.brand_background, palette.text);
            assert_eq!(c.neutral_foreground_on_brand, palette.canvas);
            assert_eq!(c.neutral_background_1_selected, palette.highlight);
            assert_eq!(c.neutral_foreground_1_selected, palette.canvas);
            assert_eq!(c.brand_foreground_link, palette.link);
            assert_eq!(c.neutral_foreground_disabled, palette.disabled);
            assert_eq!(c.stroke_focus_1, palette.canvas);
            assert_eq!(c.stroke_focus_2, palette.highlight);
            assert_eq!(
                c.background_overlay,
                ColorTokens::teams_high_contrast().background_overlay
            );
            let base = Theme::global(cx);
            assert_eq!(base.appearance, appearance);
            assert_eq!(base.tokens.colors.accent_foreground, palette.canvas);
            assert_eq!(base.tokens.colors.accent, palette.highlight);
            FluentTheme::update(|theme| theme.set_contrast_palette(None), cx);
            assert_eq!(cx.fluent().contrast_palette(), None);
            let colors = &Theme::global(cx).tokens.colors;
            assert_eq!(colors.accent_foreground, colors.background);
            assert_ne!(colors.accent_foreground, colors.accent);
            assert_eq!(cx.fluent().colors, ColorTokens::teams_high_contrast());
        }
    });
}

#[gpui_kit::test]
fn text_scale_is_absolute_and_opt_in(cx: &mut TestAppContext) {
    init(cx);
    cx.update(|cx| {
        let original = cx.fluent().clone();
        assert_eq!(original.text_scale(), 1.);
        let subscription = FluentTheme::follow_text_scale(1.5, cx);
        assert_eq!(cx.fluent().text_scale(), 1.5);
        drop(subscription);
        for (factor, scale) in [
            (2.25, 2.25),
            (1.25, 1.25),
            (3., 2.25),
            (0., 1.),
            (f32::NAN, 1.),
        ] {
            FluentTheme::update(|t| t.set_text_scale(factor), cx);
            FluentTheme::change(FluentAppearance::Dark, cx);
            let theme = cx.fluent();
            assert_eq!(theme.text_scale(), scale);
            assert_eq!(
                theme.font_size.base_300,
                original.font_size.base_300 * scale
            );
            assert_eq!(
                theme.line_height.hero_1000,
                original.line_height.hero_1000 * scale
            );
            assert_eq!(
                theme.typography.display.line_height,
                theme.line_height.hero_1000
            );
            assert_eq!(theme.typography.body_1.size, theme.font_size.base_300);
            assert_eq!(theme.spacing, original.spacing);
            assert_eq!(theme.stroke, original.stroke);
            assert_eq!(theme.radius, original.radius);
            assert_eq!(
                gpui_kit::base::Theme::global(cx).tokens.typography.sm.size,
                theme.font_size.base_300
            );
        }
    });
}

#[cfg(feature = "bundled-fonts")]
#[gpui_kit::test]
fn installed_themes_fall_back_to_selawik_and_respect_overrides(cx: &mut TestAppContext) {
    // The test text system reports no installed fonts.
    init(cx);
    cx.update(|cx| {
        for appearance in [
            FluentAppearance::Light,
            FluentAppearance::Dark,
            FluentAppearance::HighContrast,
        ] {
            FluentTheme::change(appearance, cx);
            assert_eq!(cx.fluent().font_family.as_ref(), "Selawik");
            assert_eq!(cx.fluent().font_weight.medium, FontWeight::NORMAL);
            assert_eq!(
                gpui_kit::base::Theme::global(cx)
                    .tokens
                    .typography
                    .sans
                    .as_ref(),
                "Selawik"
            );
        }
        FluentTheme::dark().with_font_family("Inter").install(cx);
        FluentTheme::change(FluentAppearance::Light, cx);
        assert_eq!(cx.fluent().font_family.as_ref(), "Inter");
        assert_eq!(cx.fluent().font_weight.medium, FontWeight::MEDIUM);
        FluentTheme::update(|theme| *theme = FluentTheme::dark(), cx);
        assert_eq!(cx.fluent().font_family.as_ref(), "Selawik");
    });
}
