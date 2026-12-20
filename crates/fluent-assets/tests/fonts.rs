//! Font registration against a GPUI application.
//!
//! `#[gpui_kit::test]` builds its `TestAppContext` on GPUI's `NoopTextSystem`,
//! which accepts any font data and answers every descriptor with the same font
//! id. That proves registration is wired up on every platform. Whether weight
//! 500 reaches a different face from weight 400 needs the platform's own text
//! system, and is tested in `font_weights.rs`.

#[cfg(feature = "bundled-mono-font")]
use fluent_assets::MonoFontFamily;
use fluent_assets::{FontFamily, load_fonts, load_fonts_for};
use gpui_kit::TestAppContext;
#[cfg(any(feature = "bundled-fonts", feature = "bundled-mono-font"))]
use gpui_kit::{Font, FontWeight};

#[cfg(feature = "bundled-fonts")]
fn face(family: FontFamily, weight: FontWeight) -> Font {
    let mut font = gpui_kit::font(family.family_name());
    font.weight = weight;
    font
}

#[cfg(feature = "bundled-fonts")]
#[gpui_kit::test]
fn load_fonts_registers_both_ui_families(cx: &mut TestAppContext) {
    cx.update(|cx| {
        load_fonts(cx).expect("both bundled UI families register");
        // Every bundled descriptor resolves. `resolve_font` panics when neither
        // the font nor any fallback can be resolved at all.
        for &family in FontFamily::ALL {
            for &weight in family.bundled_weights() {
                cx.text_system().resolve_font(&face(family, weight));
            }
        }
    });
}

#[cfg(feature = "bundled-fonts")]
#[gpui_kit::test]
fn load_fonts_for_registers_selawik_when_it_is_selected(cx: &mut TestAppContext) {
    cx.update(|cx| {
        load_fonts_for(FontFamily::Selawik, cx).expect("the bundled Selawik faces register");
        for weight in FontFamily::Selawik.bundled_weights() {
            cx.text_system()
                .resolve_font(&face(FontFamily::Selawik, *weight));
        }
    });
}

#[cfg(feature = "bundled-mono-font")]
fn mono_face(family: MonoFontFamily, weight: FontWeight) -> Font {
    let mut font = gpui_kit::font(family.family_name());
    font.weight = weight;
    font
}

#[cfg(feature = "bundled-mono-font")]
#[gpui_kit::test]
fn load_fonts_registers_jetbrains_mono_nl(cx: &mut TestAppContext) {
    cx.update(|cx| {
        load_fonts(cx).expect("the bundled JetBrains Mono NL faces register");
        for &weight in MonoFontFamily::JetBrainsMonoNl.bundled_weights() {
            cx.text_system()
                .resolve_font(&mono_face(MonoFontFamily::JetBrainsMonoNl, weight));
        }
    });
}

#[cfg(feature = "bundled-mono-font")]
#[gpui_kit::test]
fn load_fonts_for_registers_jetbrains_mono_nl_alongside_selawik(cx: &mut TestAppContext) {
    cx.update(|cx| {
        load_fonts_for(FontFamily::Selawik, cx)
            .expect("load_fonts_for registers JetBrains Mono NL alongside Selawik");
        for &weight in MonoFontFamily::JetBrainsMonoNl.bundled_weights() {
            cx.text_system()
                .resolve_font(&mono_face(MonoFontFamily::JetBrainsMonoNl, weight));
        }
    });
}

#[cfg(not(any(feature = "bundled-fonts", feature = "bundled-mono-font")))]
#[gpui_kit::test]
fn load_fonts_is_a_no_op_without_bundled_fonts(cx: &mut TestAppContext) {
    cx.update(|cx| {
        load_fonts(cx).expect("load_fonts must succeed as a no-op without bundled fonts");
        for &family in FontFamily::ALL {
            load_fonts_for(family, cx)
                .expect("load_fonts_for must succeed as a no-op without bundled fonts");
        }
    });
}
