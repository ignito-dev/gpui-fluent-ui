//! Values pinned against the Fluent 2 specification.
//!
//! These are regression anchors for regeneration: each one names a value that
//! appears in the published Fluent 2 documentation, so a parsing bug or a
//! renamed upstream token fails here rather than silently shifting the theme.

use gpui_kit::{FontWeight, px};

use crate::{
    Appearance, BorderRadiusTokens, BrandRamp, ColorTokens, CurveTokens, DurationTokens,
    FontSizeTokens, LineHeightTokens, ShadowTokens, SpacingTokens, StrokeWidthTokens,
    TypographyRamp,
};

#[test]
fn light_background_is_opaque_white_and_dark_is_not() {
    let light = ColorTokens::web_light();
    let dark = ColorTokens::web_dark();

    assert_eq!(light.neutral_background_1.l, 1.);
    assert_eq!(light.neutral_background_1.a, 1.);
    assert_ne!(dark.neutral_background_1, light.neutral_background_1);
    assert!(dark.neutral_background_1.l < 0.5);
    assert_eq!(ColorTokens::default(), light);
}

#[test]
fn translucent_roles_keep_their_alpha() {
    // `colorBackgroundOverlay` is `rgba(0, 0, 0, 0.4)` upstream; 0.4 quantised
    // to 8 bits is 102/255.
    let overlay = ColorTokens::web_light().background_overlay;
    assert_eq!(overlay.a, 102. / 255.);
    assert_eq!(ColorTokens::web_light().subtle_background.a, 0.);
}

#[test]
fn radius_scale_matches_the_specification() {
    let radius = BorderRadiusTokens::default();

    assert_eq!(radius.none, px(0.));
    assert_eq!(radius.medium, px(4.));
    assert_eq!(radius.xlarge, px(8.));
    assert_eq!(radius.xxlarge, px(12.));
    assert_eq!(radius.circular, px(10000.));
}

#[test]
fn type_scale_matches_the_specification() {
    assert_eq!(FontSizeTokens::default().base_300, px(14.));
    assert_eq!(LineHeightTokens::default().base_300, px(20.));
    assert_eq!(FontSizeTokens::default().hero_1000, px(68.));
    assert_eq!(LineHeightTokens::default().hero_1000, px(92.));
}

#[test]
fn typography_ramp_pairs_size_line_height_and_weight() {
    let ramp = TypographyRamp::default();

    assert_eq!(ramp.body_1.size, px(14.));
    assert_eq!(ramp.body_1.line_height, px(20.));
    assert_eq!(ramp.body_1.weight, FontWeight(400.));

    assert_eq!(ramp.subtitle_1.size, px(20.));
    assert_eq!(ramp.subtitle_1.line_height, px(28.));
    assert_eq!(ramp.subtitle_1.weight, FontWeight(600.));
}

#[test]
fn spacing_and_stroke_scales_match_the_specification() {
    let spacing = SpacingTokens::default();

    assert_eq!(spacing.horizontal.s, px(8.));
    assert_eq!(spacing.horizontal.s_nudge, px(6.));
    assert_eq!(spacing.vertical.xxxl, px(32.));
    assert_eq!(StrokeWidthTokens::default().thin, px(1.));
}

#[test]
fn motion_tokens_carry_durations_and_curves() {
    assert_eq!(DurationTokens::default().faster.as_millis(), 100);
    assert_eq!(DurationTokens::default().ultra_slow.as_millis(), 500);

    let easy_ease = CurveTokens::default().easy_ease;
    assert_eq!((easy_ease.x1, easy_ease.y1), (0.33, 0.));
    assert_eq!((easy_ease.x2, easy_ease.y2), (0.67, 1.));
}

#[test]
fn elevation_4_is_an_ambient_and_a_key_layer() {
    let shadow = ShadowTokens::web_light().shadow_4;

    assert_eq!(shadow.len(), 2);
    let key = &shadow[1];
    assert_eq!(key.offset.x, px(0.));
    assert_eq!(key.offset.y, px(2.));
    // Fluent's `0 2px 4px`: GPUI's blur radius is half a CSS blur.
    assert_eq!(key.blur_radius, px(2.));
    assert_eq!(key.spread_radius, px(0.));
    assert!(!key.inset);
}

#[test]
fn shadow_tokens_none_empties_every_elevation_and_leaves_themed_sets_unchanged() {
    // Exhaustive destructure with no `..` so adding a shadow field fails to
    // compile until `ShadowTokens::none()` and this test cover it.
    let ShadowTokens {
        shadow_2,
        shadow_4,
        shadow_8,
        shadow_16,
        shadow_28,
        shadow_64,
        shadow_2_brand,
        shadow_4_brand,
        shadow_8_brand,
        shadow_16_brand,
        shadow_28_brand,
        shadow_64_brand,
    } = ShadowTokens::none();

    for layers in [
        shadow_2,
        shadow_4,
        shadow_8,
        shadow_16,
        shadow_28,
        shadow_64,
        shadow_2_brand,
        shadow_4_brand,
        shadow_8_brand,
        shadow_16_brand,
        shadow_28_brand,
        shadow_64_brand,
    ] {
        assert!(layers.is_empty());
    }

    assert_eq!(ShadowTokens::default(), ShadowTokens::web_light());
    for themed in [
        ShadowTokens::web_light(),
        ShadowTokens::web_dark(),
        ShadowTokens::teams_high_contrast(),
    ] {
        assert!(!themed.shadow_4.is_empty());
        assert!(!themed.shadow_8.is_empty());
        assert!(!themed.shadow_16.is_empty());
        assert!(!themed.shadow_64.is_empty());
        assert!(!themed.shadow_16_brand.is_empty());
        assert_ne!(themed, ShadowTokens::none());
    }
}

#[test]
fn applying_the_shipped_ramp_is_a_round_trip() {
    for (mut colors, appearance) in [
        (ColorTokens::web_light(), Appearance::Light),
        (ColorTokens::web_dark(), Appearance::Dark),
        (ColorTokens::teams_high_contrast(), Appearance::HighContrast),
    ] {
        let original = colors;
        colors.apply_brand(&BrandRamp::web(), appearance);
        assert_eq!(colors, original);
    }
}

#[test]
fn a_new_ramp_moves_brand_roles_and_leaves_neutrals_alone() {
    let original = ColorTokens::web_light();
    let mut colors = original;
    let mut ramp = BrandRamp::web();
    ramp.slot_80 = gpui_kit::rgba(0xff00ffff).into();

    colors.apply_brand(&ramp, Appearance::Light);

    assert_eq!(colors.brand_background, ramp.slot_80);
    assert_ne!(colors.brand_background, original.brand_background);
    assert_eq!(colors.neutral_background_1, original.neutral_background_1);
    assert_eq!(colors.neutral_foreground_1, original.neutral_foreground_1);
}

#[test]
fn high_contrast_opaque_roles_use_only_the_five_palette_colours() {
    let mapped = ColorTokens::map_high_contrast(|value| {
        if value & 0xff == 0xff {
            assert!(
                matches!(
                    value,
                    0x000000ff | 0xffffffff | 0x1aebffff | 0xffff00ff | 0x3ff23fff
                ),
                "unexpected opaque Teams colour {value:#010x}"
            );
        }
        gpui_kit::rgba(value).into()
    });
    assert_eq!(mapped, ColorTokens::teams_high_contrast());
}

#[test]
fn high_contrast_has_no_brand_derived_roles() {
    let original = ColorTokens::teams_high_contrast();
    let mut colors = original;
    let mut ramp = BrandRamp::web();
    ramp.slot_80 = gpui_kit::rgba(0xff00ffff).into();

    colors.apply_brand(&ramp, Appearance::HighContrast);

    assert_eq!(colors, original);
}

#[test]
fn appearance_defaults_to_light() {
    assert_eq!(Appearance::default(), Appearance::Light);
}

#[test]
fn roles_name_every_role_once_with_its_upstream_token() {
    let light = ColorTokens::web_light();
    let roles = light.roles();

    assert_eq!(roles.len(), 366);
    let roles: Vec<_> = roles.collect();
    assert_eq!(roles.len(), 366);
    let names: std::collections::HashSet<&str> = roles.iter().map(|(name, _)| *name).collect();
    assert_eq!(names.len(), roles.len(), "a token is listed twice");
    assert!(roles.iter().all(|(name, _)| name.starts_with("color")));
}

#[test]
fn roles_iterator_is_exact_size_double_ended_and_fused() {
    fn assert_fused<I: std::iter::FusedIterator>(_: &I) {}

    let light = ColorTokens::web_light();
    let forward: Vec<_> = light.roles().collect();
    let mut reversed: Vec<_> = light.roles().rev().collect();
    reversed.reverse();
    assert_eq!(reversed, forward);

    let mut iter = light.roles();
    assert_fused(&iter);
    assert_eq!(iter.len(), forward.len());
    assert_eq!(iter.next(), Some(forward[0]));
    assert_eq!(iter.len(), forward.len() - 1);
    assert_eq!(iter.next_back(), Some(*forward.last().unwrap()));
    assert_eq!(iter.len(), forward.len() - 2);

    let mut remaining = iter.len();
    while iter.next().is_some() {
        remaining -= 1;
        assert_eq!(iter.len(), remaining);
    }
    assert_eq!(iter.len(), 0);
    assert_eq!(iter.next(), None);
    assert_eq!(iter.next(), None);
    assert_eq!(iter.next_back(), None);
    assert_eq!(iter.len(), 0);
}

#[test]
fn roles_read_the_palette_they_are_called_on() {
    let value = |colors: &ColorTokens, name: &str| {
        let (_, value) = colors
            .roles()
            .find(|(role, _)| *role == name)
            .unwrap_or_else(|| panic!("no role named {name}"));
        value
    };
    let light = ColorTokens::web_light();
    let dark = ColorTokens::web_dark();

    assert_eq!(
        value(&light, "colorNeutralBackground1"),
        light.neutral_background_1
    );
    assert_eq!(
        value(&dark, "colorNeutralBackground1"),
        dark.neutral_background_1
    );
    assert_eq!(
        value(&light, "colorBrandBackground2Hover"),
        light.brand_background_2_hover
    );
    assert_eq!(
        value(&light, "colorBackgroundOverlay"),
        light.background_overlay
    );
}

#[test]
fn roles_cover_every_field_a_brand_ramp_reaches() {
    // Every slot gets a colour no palette holds, so a brand-derived field that
    // `roles` left out would go unnoticed here: the count would fall short of
    // the 49 roles the upstream themes derive from the ramp.
    let mut ramp = BrandRamp::web();
    for slot in [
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
    ] {
        *slot = gpui_kit::rgba(0xff00ffff).into();
    }
    for (original, appearance, derived) in [
        (ColorTokens::web_light(), Appearance::Light, 49),
        (ColorTokens::web_dark(), Appearance::Dark, 49),
        (
            ColorTokens::teams_high_contrast(),
            Appearance::HighContrast,
            0,
        ),
    ] {
        let mut colors = original;
        colors.apply_brand(&ramp, appearance);

        let moved = original
            .roles()
            .zip(colors.roles())
            .filter(|(before, after)| before.1 != after.1)
            .count();
        assert_eq!(moved, derived, "{appearance:?}");
    }
}

#[test]
fn a_brand_ramp_is_its_sixteen_slots_in_order() {
    let web = BrandRamp::web();
    let slots = web.slots();
    assert_eq!(slots.len(), BrandRamp::LEN);
    assert_eq!(slots[0], web.slot_10);
    assert_eq!(slots[7], web.slot_80);
    assert_eq!(slots[15], web.slot_160);
    assert_eq!(BrandRamp::from_slots(slots), web);

    // A ramp built from other steps holds them where they were given.
    let mut reversed = slots;
    reversed.reverse();
    let ramp = BrandRamp::from_slots(reversed);
    assert_eq!(ramp.slot_10, web.slot_160);
    assert_eq!(ramp.slot_160, web.slot_10);
}
