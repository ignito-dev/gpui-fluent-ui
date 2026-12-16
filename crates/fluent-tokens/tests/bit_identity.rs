//! Bit patterns captured from the original constructors at 7eb3e2e7.
//! Keep this independent of the generator. Each colour row holds the upstream
//! name and the h/s/l/a words for light, dark and high contrast, in that order.

use std::fmt::Write as _;

use fluent_tokens::*;
use gpui_kit::{Hsla, Pixels};

fn color(c: Hsla) -> String {
    let [h, s, l, a] = [c.h, c.s, c.l, c.a].map(f32::to_bits);
    format!("{h:08x}{s:08x}{l:08x}{a:08x}")
}

fn pixels(value: Pixels) -> u32 {
    f32::from(value).to_bits()
}

// Independent field order from the original roles(). Give even identical
// colours distinct values so swapping any two field reads fails the test.
fn fields(c: &mut ColorTokens) -> [&mut Hsla; 366] {
    [
        &mut c.neutral_foreground_1,
        &mut c.neutral_foreground_1_hover,
        &mut c.neutral_foreground_1_pressed,
        &mut c.neutral_foreground_1_selected,
        &mut c.neutral_foreground_2,
        &mut c.neutral_foreground_2_hover,
        &mut c.neutral_foreground_2_pressed,
        &mut c.neutral_foreground_2_selected,
        &mut c.neutral_foreground_2_brand_hover,
        &mut c.neutral_foreground_2_brand_pressed,
        &mut c.neutral_foreground_2_brand_selected,
        &mut c.neutral_foreground_3,
        &mut c.neutral_foreground_3_hover,
        &mut c.neutral_foreground_3_pressed,
        &mut c.neutral_foreground_3_selected,
        &mut c.neutral_foreground_3_brand_hover,
        &mut c.neutral_foreground_3_brand_pressed,
        &mut c.neutral_foreground_3_brand_selected,
        &mut c.neutral_foreground_4,
        &mut c.neutral_foreground_5,
        &mut c.neutral_foreground_5_hover,
        &mut c.neutral_foreground_5_pressed,
        &mut c.neutral_foreground_5_selected,
        &mut c.neutral_foreground_disabled,
        &mut c.neutral_foreground_inverted_disabled,
        &mut c.brand_foreground_link,
        &mut c.brand_foreground_link_hover,
        &mut c.brand_foreground_link_pressed,
        &mut c.brand_foreground_link_selected,
        &mut c.neutral_foreground_2_link,
        &mut c.neutral_foreground_2_link_hover,
        &mut c.neutral_foreground_2_link_pressed,
        &mut c.neutral_foreground_2_link_selected,
        &mut c.compound_brand_foreground_1,
        &mut c.compound_brand_foreground_1_hover,
        &mut c.compound_brand_foreground_1_pressed,
        &mut c.brand_foreground_1,
        &mut c.brand_foreground_2,
        &mut c.brand_foreground_2_hover,
        &mut c.brand_foreground_2_pressed,
        &mut c.neutral_foreground_1_static,
        &mut c.neutral_foreground_static_inverted,
        &mut c.neutral_foreground_inverted,
        &mut c.neutral_foreground_inverted_hover,
        &mut c.neutral_foreground_inverted_pressed,
        &mut c.neutral_foreground_inverted_selected,
        &mut c.neutral_foreground_inverted_2,
        &mut c.neutral_foreground_on_brand,
        &mut c.neutral_foreground_inverted_link,
        &mut c.neutral_foreground_inverted_link_hover,
        &mut c.neutral_foreground_inverted_link_pressed,
        &mut c.neutral_foreground_inverted_link_selected,
        &mut c.brand_foreground_inverted,
        &mut c.brand_foreground_inverted_hover,
        &mut c.brand_foreground_inverted_pressed,
        &mut c.brand_foreground_on_light,
        &mut c.brand_foreground_on_light_hover,
        &mut c.brand_foreground_on_light_pressed,
        &mut c.brand_foreground_on_light_selected,
        &mut c.neutral_background_1,
        &mut c.neutral_background_1_hover,
        &mut c.neutral_background_1_pressed,
        &mut c.neutral_background_1_selected,
        &mut c.neutral_background_2,
        &mut c.neutral_background_2_hover,
        &mut c.neutral_background_2_pressed,
        &mut c.neutral_background_2_selected,
        &mut c.neutral_background_3,
        &mut c.neutral_background_3_hover,
        &mut c.neutral_background_3_pressed,
        &mut c.neutral_background_3_selected,
        &mut c.neutral_background_4,
        &mut c.neutral_background_4_hover,
        &mut c.neutral_background_4_pressed,
        &mut c.neutral_background_4_selected,
        &mut c.neutral_background_5,
        &mut c.neutral_background_5_hover,
        &mut c.neutral_background_5_pressed,
        &mut c.neutral_background_5_selected,
        &mut c.neutral_background_6,
        &mut c.neutral_background_7,
        &mut c.neutral_background_7_hover,
        &mut c.neutral_background_7_pressed,
        &mut c.neutral_background_7_selected,
        &mut c.neutral_background_8,
        &mut c.neutral_background_inverted,
        &mut c.neutral_background_inverted_hover,
        &mut c.neutral_background_inverted_pressed,
        &mut c.neutral_background_inverted_selected,
        &mut c.neutral_background_static,
        &mut c.neutral_background_alpha,
        &mut c.neutral_background_alpha_2,
        &mut c.subtle_background,
        &mut c.subtle_background_hover,
        &mut c.subtle_background_pressed,
        &mut c.subtle_background_selected,
        &mut c.subtle_background_light_alpha_hover,
        &mut c.subtle_background_light_alpha_pressed,
        &mut c.subtle_background_light_alpha_selected,
        &mut c.subtle_background_inverted,
        &mut c.subtle_background_inverted_hover,
        &mut c.subtle_background_inverted_pressed,
        &mut c.subtle_background_inverted_selected,
        &mut c.transparent_background,
        &mut c.transparent_background_hover,
        &mut c.transparent_background_pressed,
        &mut c.transparent_background_selected,
        &mut c.neutral_background_disabled,
        &mut c.neutral_background_disabled_2,
        &mut c.neutral_background_inverted_disabled,
        &mut c.neutral_stencil_1,
        &mut c.neutral_stencil_2,
        &mut c.neutral_stencil_1_alpha,
        &mut c.neutral_stencil_2_alpha,
        &mut c.background_overlay,
        &mut c.scrollbar_overlay,
        &mut c.brand_background,
        &mut c.brand_background_hover,
        &mut c.brand_background_pressed,
        &mut c.brand_background_selected,
        &mut c.compound_brand_background,
        &mut c.compound_brand_background_hover,
        &mut c.compound_brand_background_pressed,
        &mut c.brand_background_static,
        &mut c.brand_background_2,
        &mut c.brand_background_2_hover,
        &mut c.brand_background_2_pressed,
        &mut c.brand_background_3_static,
        &mut c.brand_background_4_static,
        &mut c.brand_background_inverted,
        &mut c.brand_background_inverted_hover,
        &mut c.brand_background_inverted_pressed,
        &mut c.brand_background_inverted_selected,
        &mut c.neutral_card_background,
        &mut c.neutral_card_background_hover,
        &mut c.neutral_card_background_pressed,
        &mut c.neutral_card_background_selected,
        &mut c.neutral_card_background_disabled,
        &mut c.neutral_stroke_accessible,
        &mut c.neutral_stroke_accessible_hover,
        &mut c.neutral_stroke_accessible_pressed,
        &mut c.neutral_stroke_accessible_selected,
        &mut c.neutral_stroke_1,
        &mut c.neutral_stroke_1_hover,
        &mut c.neutral_stroke_1_pressed,
        &mut c.neutral_stroke_1_selected,
        &mut c.neutral_stroke_2,
        &mut c.neutral_stroke_3,
        &mut c.neutral_stroke_4,
        &mut c.neutral_stroke_4_hover,
        &mut c.neutral_stroke_4_pressed,
        &mut c.neutral_stroke_4_selected,
        &mut c.neutral_stroke_subtle,
        &mut c.neutral_stroke_on_brand,
        &mut c.neutral_stroke_on_brand_2,
        &mut c.neutral_stroke_on_brand_2_hover,
        &mut c.neutral_stroke_on_brand_2_pressed,
        &mut c.neutral_stroke_on_brand_2_selected,
        &mut c.brand_stroke_1,
        &mut c.brand_stroke_2,
        &mut c.brand_stroke_2_hover,
        &mut c.brand_stroke_2_pressed,
        &mut c.brand_stroke_2_contrast,
        &mut c.compound_brand_stroke,
        &mut c.compound_brand_stroke_hover,
        &mut c.compound_brand_stroke_pressed,
        &mut c.neutral_stroke_disabled,
        &mut c.neutral_stroke_disabled_2,
        &mut c.neutral_stroke_inverted_disabled,
        &mut c.transparent_stroke,
        &mut c.transparent_stroke_interactive,
        &mut c.transparent_stroke_disabled,
        &mut c.neutral_stroke_alpha,
        &mut c.neutral_stroke_alpha_2,
        &mut c.stroke_focus_1,
        &mut c.stroke_focus_2,
        &mut c.neutral_shadow_ambient,
        &mut c.neutral_shadow_key,
        &mut c.neutral_shadow_ambient_lighter,
        &mut c.neutral_shadow_key_lighter,
        &mut c.neutral_shadow_ambient_darker,
        &mut c.neutral_shadow_key_darker,
        &mut c.brand_shadow_ambient,
        &mut c.brand_shadow_key,
        &mut c.palette_red_background_1,
        &mut c.palette_red_background_2,
        &mut c.palette_red_background_3,
        &mut c.palette_red_foreground_1,
        &mut c.palette_red_foreground_2,
        &mut c.palette_red_foreground_3,
        &mut c.palette_red_border_active,
        &mut c.palette_red_border_1,
        &mut c.palette_red_border_2,
        &mut c.palette_green_background_1,
        &mut c.palette_green_background_2,
        &mut c.palette_green_background_3,
        &mut c.palette_green_foreground_1,
        &mut c.palette_green_foreground_2,
        &mut c.palette_green_foreground_3,
        &mut c.palette_green_border_active,
        &mut c.palette_green_border_1,
        &mut c.palette_green_border_2,
        &mut c.palette_dark_orange_background_1,
        &mut c.palette_dark_orange_background_2,
        &mut c.palette_dark_orange_background_3,
        &mut c.palette_dark_orange_foreground_1,
        &mut c.palette_dark_orange_foreground_2,
        &mut c.palette_dark_orange_foreground_3,
        &mut c.palette_dark_orange_border_active,
        &mut c.palette_dark_orange_border_1,
        &mut c.palette_dark_orange_border_2,
        &mut c.palette_yellow_background_1,
        &mut c.palette_yellow_background_2,
        &mut c.palette_yellow_background_3,
        &mut c.palette_yellow_foreground_1,
        &mut c.palette_yellow_foreground_2,
        &mut c.palette_yellow_foreground_3,
        &mut c.palette_yellow_border_active,
        &mut c.palette_yellow_border_1,
        &mut c.palette_yellow_border_2,
        &mut c.palette_berry_background_1,
        &mut c.palette_berry_background_2,
        &mut c.palette_berry_background_3,
        &mut c.palette_berry_foreground_1,
        &mut c.palette_berry_foreground_2,
        &mut c.palette_berry_foreground_3,
        &mut c.palette_berry_border_active,
        &mut c.palette_berry_border_1,
        &mut c.palette_berry_border_2,
        &mut c.palette_light_green_background_1,
        &mut c.palette_light_green_background_2,
        &mut c.palette_light_green_background_3,
        &mut c.palette_light_green_foreground_1,
        &mut c.palette_light_green_foreground_2,
        &mut c.palette_light_green_foreground_3,
        &mut c.palette_light_green_border_active,
        &mut c.palette_light_green_border_1,
        &mut c.palette_light_green_border_2,
        &mut c.palette_marigold_background_1,
        &mut c.palette_marigold_background_2,
        &mut c.palette_marigold_background_3,
        &mut c.palette_marigold_foreground_1,
        &mut c.palette_marigold_foreground_2,
        &mut c.palette_marigold_foreground_3,
        &mut c.palette_marigold_border_active,
        &mut c.palette_marigold_border_1,
        &mut c.palette_marigold_border_2,
        &mut c.palette_red_foreground_inverted,
        &mut c.palette_green_foreground_inverted,
        &mut c.palette_yellow_foreground_inverted,
        &mut c.palette_dark_red_background_2,
        &mut c.palette_dark_red_foreground_2,
        &mut c.palette_dark_red_border_active,
        &mut c.palette_cranberry_background_2,
        &mut c.palette_cranberry_foreground_2,
        &mut c.palette_cranberry_border_active,
        &mut c.palette_pumpkin_background_2,
        &mut c.palette_pumpkin_foreground_2,
        &mut c.palette_pumpkin_border_active,
        &mut c.palette_peach_background_2,
        &mut c.palette_peach_foreground_2,
        &mut c.palette_peach_border_active,
        &mut c.palette_gold_background_2,
        &mut c.palette_gold_foreground_2,
        &mut c.palette_gold_border_active,
        &mut c.palette_brass_background_2,
        &mut c.palette_brass_foreground_2,
        &mut c.palette_brass_border_active,
        &mut c.palette_brown_background_2,
        &mut c.palette_brown_foreground_2,
        &mut c.palette_brown_border_active,
        &mut c.palette_forest_background_2,
        &mut c.palette_forest_foreground_2,
        &mut c.palette_forest_border_active,
        &mut c.palette_seafoam_background_2,
        &mut c.palette_seafoam_foreground_2,
        &mut c.palette_seafoam_border_active,
        &mut c.palette_dark_green_background_2,
        &mut c.palette_dark_green_foreground_2,
        &mut c.palette_dark_green_border_active,
        &mut c.palette_light_teal_background_2,
        &mut c.palette_light_teal_foreground_2,
        &mut c.palette_light_teal_border_active,
        &mut c.palette_teal_background_2,
        &mut c.palette_teal_foreground_2,
        &mut c.palette_teal_border_active,
        &mut c.palette_steel_background_2,
        &mut c.palette_steel_foreground_2,
        &mut c.palette_steel_border_active,
        &mut c.palette_blue_background_2,
        &mut c.palette_blue_foreground_2,
        &mut c.palette_blue_border_active,
        &mut c.palette_royal_blue_background_2,
        &mut c.palette_royal_blue_foreground_2,
        &mut c.palette_royal_blue_border_active,
        &mut c.palette_cornflower_background_2,
        &mut c.palette_cornflower_foreground_2,
        &mut c.palette_cornflower_border_active,
        &mut c.palette_navy_background_2,
        &mut c.palette_navy_foreground_2,
        &mut c.palette_navy_border_active,
        &mut c.palette_lavender_background_2,
        &mut c.palette_lavender_foreground_2,
        &mut c.palette_lavender_border_active,
        &mut c.palette_purple_background_2,
        &mut c.palette_purple_foreground_2,
        &mut c.palette_purple_border_active,
        &mut c.palette_grape_background_2,
        &mut c.palette_grape_foreground_2,
        &mut c.palette_grape_border_active,
        &mut c.palette_lilac_background_2,
        &mut c.palette_lilac_foreground_2,
        &mut c.palette_lilac_border_active,
        &mut c.palette_pink_background_2,
        &mut c.palette_pink_foreground_2,
        &mut c.palette_pink_border_active,
        &mut c.palette_magenta_background_2,
        &mut c.palette_magenta_foreground_2,
        &mut c.palette_magenta_border_active,
        &mut c.palette_plum_background_2,
        &mut c.palette_plum_foreground_2,
        &mut c.palette_plum_border_active,
        &mut c.palette_beige_background_2,
        &mut c.palette_beige_foreground_2,
        &mut c.palette_beige_border_active,
        &mut c.palette_mink_background_2,
        &mut c.palette_mink_foreground_2,
        &mut c.palette_mink_border_active,
        &mut c.palette_platinum_background_2,
        &mut c.palette_platinum_foreground_2,
        &mut c.palette_platinum_border_active,
        &mut c.palette_anchor_background_2,
        &mut c.palette_anchor_foreground_2,
        &mut c.palette_anchor_border_active,
        &mut c.status_success_background_1,
        &mut c.status_success_background_2,
        &mut c.status_success_background_3,
        &mut c.status_success_foreground_1,
        &mut c.status_success_foreground_2,
        &mut c.status_success_foreground_3,
        &mut c.status_success_foreground_inverted,
        &mut c.status_success_border_active,
        &mut c.status_success_border_1,
        &mut c.status_success_border_2,
        &mut c.status_warning_background_1,
        &mut c.status_warning_background_2,
        &mut c.status_warning_background_3,
        &mut c.status_warning_foreground_1,
        &mut c.status_warning_foreground_2,
        &mut c.status_warning_foreground_3,
        &mut c.status_warning_foreground_inverted,
        &mut c.status_warning_border_active,
        &mut c.status_warning_border_1,
        &mut c.status_warning_border_2,
        &mut c.status_danger_background_1,
        &mut c.status_danger_background_2,
        &mut c.status_danger_background_3,
        &mut c.status_danger_foreground_1,
        &mut c.status_danger_foreground_2,
        &mut c.status_danger_foreground_3,
        &mut c.status_danger_foreground_inverted,
        &mut c.status_danger_border_active,
        &mut c.status_danger_border_1,
        &mut c.status_danger_border_2,
        &mut c.status_danger_background_3_hover,
        &mut c.status_danger_background_3_pressed,
    ]
}

fn palette(out: &mut String) {
    let mut probe = ColorTokens::web_light();
    for (i, field) in fields(&mut probe).into_iter().enumerate() {
        field.h = i as f32 / 512.;
    }
    let light: Vec<_> = ColorTokens::web_light().roles().collect();
    let dark: Vec<_> = ColorTokens::web_dark().roles().collect();
    let hc: Vec<_> = ColorTokens::teams_high_contrast().roles().collect();
    assert_eq!(probe.roles().len(), 366);
    for (i, (name, value)) in probe.roles().enumerate() {
        assert_eq!(value.h.to_bits(), (i as f32 / 512.).to_bits(), "{name}");
        writeln!(
            out,
            "{name} {} {} {}",
            color(light[i].1),
            color(dark[i].1),
            color(hc[i].1)
        )
        .unwrap();
    }
}

fn brands(out: &mut String) {
    let web = BrandRamp::web();
    let slots = std::array::from_fn(|i| Hsla {
        h: i as f32 / 16.,
        s: 0.5,
        l: 0.25,
        a: 0.75,
    });
    let custom = BrandRamp::from_slots(slots);
    for (i, (original, rebuilt)) in web.slots().into_iter().zip(custom.slots()).enumerate() {
        writeln!(out, "slot_{} {}", (i + 1) * 10, color(original)).unwrap();
        assert_eq!(color(rebuilt), color(slots[i]));
    }
    for (mut palette, appearance) in [
        (ColorTokens::web_light(), Appearance::Light),
        (ColorTokens::web_dark(), Appearance::Dark),
        (ColorTokens::teams_high_contrast(), Appearance::HighContrast),
    ] {
        let original: Vec<_> = palette.roles().collect();
        palette.apply_brand(&web, appearance);
        for ((name, value), &(_, expected)) in palette.roles().zip(&original) {
            assert_eq!(color(value), color(expected), "{appearance:?} {name}");
        }
        palette.apply_brand(&custom, appearance);
        for ((name, value), &(_, expected)) in palette.roles().zip(&original) {
            if color(value) != color(expected) {
                writeln!(out, "{appearance:?} {name} {}", color(value)).unwrap();
            }
        }
    }
}

macro_rules! fields_of {
    ($tokens:expr, $($field:ident),+ $(,)?) => {{
        let tokens = $tokens;
        [$( (stringify!($field), tokens.$field) ),+]
    }};
}

fn shadows(out: &mut String, theme: &str, shadows: ShadowTokens) {
    for (name, layers) in fields_of!(
        shadows,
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
    ) {
        write!(out, "{theme} {name}").unwrap();
        for layer in layers {
            let geometry = [
                layer.offset.x,
                layer.offset.y,
                layer.blur_radius,
                layer.spread_radius,
            ]
            .map(pixels);
            write!(
                out,
                " {} {geometry:08x?} {}",
                color(layer.color),
                layer.inset
            )
            .unwrap();
        }
        writeln!(out).unwrap();
    }
}

fn scales(out: &mut String) {
    let spacing = SpacingTokens::new();
    for (name, scale) in [
        ("horizontal", spacing.horizontal),
        ("vertical", spacing.vertical),
    ] {
        writeln!(out, "{name}").unwrap();
        for (field, value) in fields_of!(
            scale, none, xxs, xs, s_nudge, s, m_nudge, m, l, xl, xxl, xxxl
        ) {
            writeln!(out, "{field} {:08x}", pixels(value)).unwrap();
        }
    }
    for (name, value) in fields_of!(
        BorderRadiusTokens::new(),
        none,
        small,
        medium,
        large,
        xlarge,
        xxlarge,
        xxxlarge,
        x4large,
        x5large,
        x6large,
        circular,
    )
    .into_iter()
    .chain(fields_of!(
        StrokeWidthTokens::new(),
        thin,
        thick,
        thicker,
        thickest
    )) {
        writeln!(out, "{name} {:08x}", pixels(value)).unwrap();
    }
    for (name, curve) in fields_of!(
        CurveTokens::new(),
        accelerate_max,
        accelerate_mid,
        accelerate_min,
        decelerate_max,
        decelerate_mid,
        decelerate_min,
        easy_ease_max,
        easy_ease,
        linear,
    ) {
        let points = [curve.x1, curve.y1, curve.x2, curve.y2].map(f32::to_bits);
        writeln!(out, "{name} {points:08x?}").unwrap();
    }
    for (name, duration) in fields_of!(
        DurationTokens::new(),
        ultra_fast,
        faster,
        fast,
        normal,
        gentle,
        slow,
        slower,
        ultra_slow,
    ) {
        writeln!(out, "{name} {}", duration.as_nanos()).unwrap();
    }
}

fn typography(out: &mut String) {
    for (name, step) in fields_of!(
        TypographyRamp::new(),
        body_1,
        body_1_strong,
        body_1_stronger,
        body_2,
        caption_1,
        caption_1_strong,
        caption_1_stronger,
        caption_2,
        caption_2_strong,
        subtitle_1,
        subtitle_2,
        subtitle_2_stronger,
        title_1,
        title_2,
        title_3,
        large_title,
        display,
    ) {
        writeln!(
            out,
            "{name} {:08x} {:08x} {:08x}",
            pixels(step.size),
            pixels(step.line_height),
            step.weight.0.to_bits()
        )
        .unwrap();
    }
    for (name, weight) in fields_of!(FontWeightTokens::new(), regular, medium, semibold, bold) {
        writeln!(out, "{name} {:08x}", weight.0.to_bits()).unwrap();
    }
    for scale in [
        fields_of!(
            FontSizeTokens::new(),
            base_100,
            base_200,
            base_300,
            base_400,
            base_500,
            base_600,
            hero_700,
            hero_800,
            hero_900,
            hero_1000
        ),
        fields_of!(
            LineHeightTokens::new(),
            base_100,
            base_200,
            base_300,
            base_400,
            base_500,
            base_600,
            hero_700,
            hero_800,
            hero_900,
            hero_1000
        ),
    ] {
        for (name, value) in scale {
            writeln!(out, "{name} {:08x}", pixels(value)).unwrap();
        }
    }
}

#[test]
fn generated_token_bits() {
    let mut out = String::new();
    palette(&mut out);
    brands(&mut out);
    shadows(&mut out, "light", ShadowTokens::web_light());
    shadows(&mut out, "dark", ShadowTokens::web_dark());
    shadows(&mut out, "hc", ShadowTokens::teams_high_contrast());
    shadows(&mut out, "none", ShadowTokens::none());
    scales(&mut out);
    typography(&mut out);
    let expected = include_str!("token_bits.txt");
    for (index, (actual, expected)) in out.lines().zip(expected.lines()).enumerate() {
        assert_eq!(actual, expected, "snapshot line {}", index + 1);
    }
    assert_eq!(out.lines().count(), expected.lines().count());
}
