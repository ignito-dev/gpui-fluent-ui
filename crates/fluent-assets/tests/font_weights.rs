//! Whether each Fluent weight reaches its own bundled face, and whether the
//! face is shaped with its kerning.
//!
//! This needs the platform's real text system: the one `#[gpui_kit::test]`
//! uses answers every descriptor with the same font. GPUI builds that text
//! system as part of its platform, which on macOS must be created on the main
//! thread, and the standard test harness runs every test on a thread of its
//! own. So this target has no harness (`harness = false`) and runs its checks
//! from `main`.
//!
//! On Linux and macOS the platform is built headless and needs no display. A
//! headless platform on Windows has no text system at all, so there the
//! windowed platform is built, which needs a graphics device but opens no
//! window. That is what lets the kerning check run on Windows, the one
//! platform where kerning has to be asked for.

fn main() {
    #[cfg(any(feature = "bundled-fonts", feature = "bundled-mono-font"))]
    weights::run();
}

#[cfg(any(feature = "bundled-fonts", feature = "bundled-mono-font"))]
mod weights {
    use fluent_assets::{FontFamily, load_fonts_for};
    #[cfg(feature = "bundled-mono-font")]
    use fluent_assets::{MonoFontFamily, load_fonts};
    #[cfg(feature = "bundled-fonts")]
    use fluent_tokens::{FontWeightTokens, TypographyRamp};
    #[cfg(feature = "bundled-fonts")]
    use std::cell::RefCell;
    #[cfg(any(feature = "bundled-fonts", feature = "bundled-mono-font"))]
    use std::sync::Arc;

    #[cfg(feature = "bundled-mono-font")]
    use gpui_kit::{DevicePixels, FontId, PlatformTextSystem, RenderGlyphParams, Size, point};
    use gpui_kit::{
        Font, FontFeatures, FontWeight, TestAppContext, TestDispatcher, TextRun, WindowTextSystem,
        platform::current_platform, px,
    };

    /// The four weights Fluent 2 assigns to text roles.
    #[cfg(feature = "bundled-fonts")]
    const FLUENT_WEIGHTS: [FontWeight; 4] = [
        FontWeight::NORMAL,
        FontWeight::MEDIUM,
        FontWeight::SEMIBOLD,
        FontWeight::BOLD,
    ];

    pub fn run() {
        let mut checks: Vec<(&str, fn())> = Vec::new();
        #[cfg(feature = "bundled-fonts")]
        checks.extend_from_slice(&[
            (
                "the_four_fluent_weights_resolve_to_four_inter_faces",
                the_four_fluent_weights_resolve_to_four_inter_faces,
            ),
            (
                "selawik_resolves_three_faces_and_reuses_one_for_the_missing_medium",
                selawik_resolves_three_faces_and_reuses_one_for_the_missing_medium,
            ),
            (
                "every_fluent_weight_is_drawn_in_a_bundled_face_once_resolved",
                every_fluent_weight_is_drawn_in_a_bundled_face_once_resolved,
            ),
            (
                "inter_is_kerned_and_naming_the_feature_changes_no_width",
                inter_is_kerned_and_naming_the_feature_changes_no_width,
            ),
        ]);
        #[cfg(feature = "bundled-mono-font")]
        checks.push((
            "jetbrains_mono_nl_registers_regular_and_bold_with_monospace_metrics",
            jetbrains_mono_nl_registers_regular_and_bold_with_monospace_metrics,
        ));
        for (name, check) in checks {
            // A failed check panics, which fails the target.
            check();
            println!("test {name} ... ok");
        }
    }

    #[cfg(feature = "bundled-fonts")]
    fn face(family: FontFamily, weight: FontWeight) -> Font {
        let mut font = gpui_kit::font(family.family_name());
        font.weight = weight;
        font
    }

    #[cfg(feature = "bundled-mono-font")]
    fn mono_face(family: MonoFontFamily, weight: FontWeight) -> Font {
        let mut font = gpui_kit::font(family.family_name());
        font.weight = weight;
        font
    }

    /// A context whose text system really shapes text, so font matching can be
    /// observed. No window is opened on any platform.
    #[cfg(feature = "bundled-fonts")]
    fn context_with_platform_fonts(name: &'static str) -> TestAppContext {
        // Windows gives a headless platform a text system that shapes nothing.
        let headless = !cfg!(target_os = "windows");
        TestAppContext::build_with_text_system(
            TestDispatcher::new(0),
            Some(name),
            current_platform(headless).text_system(),
        )
    }

    /// Like [`context_with_platform_fonts`], also returning the underlying
    /// [`PlatformTextSystem`] so glyph raster bounds and bitmaps can be read.
    #[cfg(feature = "bundled-mono-font")]
    fn context_and_platform_text_system(
        name: &'static str,
    ) -> (TestAppContext, Arc<dyn PlatformTextSystem>) {
        // Windows gives a headless platform a text system that shapes nothing.
        let headless = !cfg!(target_os = "windows");
        let platform_text = current_platform(headless).text_system();
        let cx = TestAppContext::build_with_text_system(
            TestDispatcher::new(0),
            Some(name),
            platform_text.clone(),
        );
        (cx, platform_text)
    }

    /// Rasterizes `ch` at 100px in `font_id` as an 8-bit greyscale alpha bitmap
    /// and returns `(raster_bounds_size, total_alpha_coverage)`.
    ///
    /// Unlike `TextSystem::typographic_bounds` — which returns the advance cell
    /// on Linux (`cosmic-text`), identical across weights of a monospace face —
    /// `glyph_raster_bounds` and `rasterize_glyph` measure the actual painted
    /// glyph outline on all three platforms (CoreGraphics on macOS, `swash` on
    /// Linux, and DirectWrite grayscale alpha textures on Windows).
    #[cfg(feature = "bundled-mono-font")]
    fn rasterize_glyph_ink(
        platform_text: &dyn PlatformTextSystem,
        font_id: FontId,
        ch: char,
    ) -> (Size<DevicePixels>, u64) {
        let glyph_id = platform_text
            .glyph_for_char(font_id, ch)
            .unwrap_or_else(|| panic!("no glyph for '{ch}' in {font_id:?}"));
        let params = RenderGlyphParams {
            font_id,
            glyph_id,
            font_size: px(100.),
            subpixel_variant: point(0, 0),
            scale_factor: 1.0,
            is_emoji: false,
            subpixel_rendering: false,
            dilation: 0,
        };
        let bounds = platform_text
            .glyph_raster_bounds(&params)
            .unwrap_or_else(|error| panic!("raster bounds for '{ch}': {error:#}"));
        let (bitmap_size, bitmap) = platform_text
            .rasterize_glyph(&params, bounds)
            .unwrap_or_else(|error| panic!("rasterize '{ch}': {error:#}"));
        assert_eq!(
            bitmap.len(),
            bitmap_size.width.0 as usize * bitmap_size.height.0 as usize,
            "expected 1-byte greyscale alpha bitmap for '{ch}', got {} bytes for {bitmap_size:?}",
            bitmap.len()
        );
        let ink_coverage = bitmap.iter().map(|&alpha| u64::from(alpha)).sum();
        (bounds.size, ink_coverage)
    }

    /// Text every face of a family sets to a different width.
    #[cfg(feature = "bundled-fonts")]
    const FACE_SAMPLE: &str = "Hamburgefonstiv 0123456789";

    /// What tells one face from another: the width it sets [`FACE_SAMPLE`] to
    /// at 100px, in hundredths of a pixel.
    ///
    /// A font id would be the obvious thing to compare, and on Linux and macOS
    /// one face has one id. GPUI's Windows text system issues an id for each
    /// descriptor it is asked for, so two weights that land on the same face
    /// still get two ids there. The shaped text is the same question asked of
    /// what is actually drawn, and it means the same on every platform.
    #[cfg(feature = "bundled-fonts")]
    type Face = i64;

    /// Shapes [`FACE_SAMPLE`] in each of `weights`, in one context.
    #[cfg(feature = "bundled-fonts")]
    fn resolved_weights(family: FontFamily, weights: &[FontWeight]) -> Vec<(FontWeight, Face)> {
        let cx = context_with_platform_fonts("resolved_weights");
        cx.update(|cx| {
            load_fonts_for(family, cx)
                .unwrap_or_else(|error| panic!("registering {family:?}: {error:#}"));
            assert!(
                cx.text_system()
                    .all_font_names()
                    .iter()
                    .any(|name| name == &*family.family_name()),
                "{family:?} is not registered under \"{}\"; the bundled files may declare \
                 a different family name",
                family.family_name()
            );
            weights
                .iter()
                .map(|weight| {
                    let width = shaped_width(cx, face(family, *weight), FACE_SAMPLE, 100.);
                    println!("    {family:?} {weight}: {width}");
                    (*weight, (width * 100.).round() as Face)
                })
                .collect()
        })
    }

    #[cfg(feature = "bundled-fonts")]
    fn assert_all_distinct(resolved: &[(FontWeight, Face)]) {
        for (ix, (left_weight, left_face)) in resolved.iter().enumerate() {
            for (right_weight, right_face) in &resolved[ix + 1..] {
                assert_ne!(
                    left_face, right_face,
                    "weights {left_weight} and {right_weight} resolved to the same face"
                );
            }
        }
    }

    #[cfg(feature = "bundled-fonts")]
    fn the_four_fluent_weights_resolve_to_four_inter_faces() {
        let resolved = resolved_weights(FontFamily::Inter, &FLUENT_WEIGHTS);
        assert_eq!(resolved.len(), FLUENT_WEIGHTS.len());
        assert_all_distinct(&resolved);
    }

    #[cfg(feature = "bundled-fonts")]
    fn selawik_resolves_three_faces_and_reuses_one_for_the_missing_medium() {
        let bundled = FontFamily::Selawik.bundled_weights();
        let mut asked = bundled.to_vec();
        asked.push(FontWeight::MEDIUM);
        let resolved = resolved_weights(FontFamily::Selawik, &asked);
        let (faces, medium) = resolved.split_at(bundled.len());
        assert_eq!(faces.len(), 3, "Selawik bundles 400, 600 and 700");
        assert_all_distinct(faces);

        // Weight 500 has no face of its own. Which bundled face the platform's
        // matcher substitutes is its business — `FontFamily::nearest_weight` is
        // what the project relies on, and `tests/assets.rs` pins that to 400 — but
        // it must be one of the registered faces and not a system font.
        let (_, medium) = medium[0];
        assert!(
            faces.iter().any(|(_, face)| *face == medium),
            "Selawik at weight 500 resolved outside the bundled faces"
        );
    }

    /// Every weight Fluent's tokens name: the four scale steps, then each step
    /// of the type ramp.
    #[cfg(feature = "bundled-fonts")]
    fn token_weights() -> Vec<FontWeight> {
        let seen = RefCell::new(Vec::new());
        let record = |weight| {
            seen.borrow_mut().push(weight);
            weight
        };
        let _ = FontWeightTokens::default().map(record);
        let _ = TypographyRamp::default().map_weights(record);
        let mut weights = seen.into_inner();
        weights.sort_by(|left, right| left.0.total_cmp(&right.0));
        weights.dedup();
        weights
    }

    /// The theme resolves each weight with `FontFamily::nearest_weight` before
    /// a component sees it (`fluent-theme` pins that). This pins what the
    /// resolution buys: asked for the resolved weight, the platform's matcher
    /// draws the bundled face of exactly that weight, in both families, so no
    /// Fluent role is left to a face the platform picks or synthesizes.
    #[cfg(feature = "bundled-fonts")]
    fn every_fluent_weight_is_drawn_in_a_bundled_face_once_resolved() {
        let named = token_weights();
        assert_eq!(
            named, FLUENT_WEIGHTS,
            "the tokens name a weight this file does not know about"
        );
        for &family in FontFamily::ALL {
            let bundled = resolved_weights(family, family.bundled_weights());
            assert_all_distinct(&bundled);
            let resolved: Vec<FontWeight> = named
                .iter()
                .map(|weight| family.nearest_weight(*weight))
                .collect();
            let drawn = resolved_weights(family, &resolved);
            for (named, (resolved, face)) in named.iter().zip(drawn) {
                let (_, expected) = bundled
                    .iter()
                    .find(|(weight, _)| *weight == resolved)
                    .unwrap_or_else(|| {
                        panic!(
                            "{family:?}: weight {named} resolves to {resolved}, which has no \
                             bundled face"
                        )
                    });
                assert_eq!(
                    face, *expected,
                    "{family:?}: weight {named}, resolved to {resolved}, is not drawn in the \
                     bundled {resolved} face"
                );
            }
        }
        // The default family has a face for each, so nothing is substituted.
        for weight in &named {
            assert_eq!(FontFamily::Inter.nearest_weight(*weight), *weight);
        }
        assert_eq!(
            FontFamily::Selawik.nearest_weight(FontWeight::MEDIUM),
            FontWeight::NORMAL
        );
    }

    /// Labels whose kerned and unkerned widths in Inter fall either side of a
    /// whole pixel, with both widths as HarfBuzz shapes them from the bundled
    /// files: `(text, weight, size, kerned, unkerned)`.
    ///
    /// GPUI rounds a text's width up, so these are the labels that come out a
    /// pixel different when a platform drops kerning. The first two get
    /// narrower without it and the last two wider.
    #[cfg(feature = "bundled-fonts")]
    const KERNING_SAMPLES: [(&str, FontWeight, f32, f32, f32); 4] = [
        ("secondary", FontWeight::NORMAL, 12., 60.0059, 59.8184),
        ("secondary", FontWeight::SEMIBOLD, 14., 72.0029, 71.7842),
        ("transparent", FontWeight::SEMIBOLD, 16., 89.8438, 90.1875),
        ("Checked", FontWeight::SEMIBOLD, 14., 59.9922, 60.3066),
    ];

    /// The feature list `fluent-theme` shapes every control with.
    #[cfg(feature = "bundled-fonts")]
    fn kerned() -> FontFeatures {
        FontFeatures(Arc::new(vec![("kern".to_owned(), 1)]))
    }

    fn shaped_width(cx: &gpui_kit::App, font: Font, text: &'static str, size: f32) -> f32 {
        let run = TextRun {
            len: text.len(),
            font,
            color: gpui_kit::black(),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        WindowTextSystem::new(cx.text_system().clone())
            .shape_line(text.into(), px(size), &[run], None)
            .width
            .as_f32()
    }

    /// The theme names `kern` because GPUI's Windows text system drops kerning
    /// unless a font asks for it. This pins both halves: with the feature
    /// named, every platform shapes the kerned width; and off Windows, naming
    /// it is a no-op, because kerning was already applied.
    #[cfg(feature = "bundled-fonts")]
    fn inter_is_kerned_and_naming_the_feature_changes_no_width() {
        let cx = context_with_platform_fonts("kerning");
        cx.update(|cx| {
            load_fonts_for(FontFamily::Inter, cx)
                .unwrap_or_else(|error| panic!("registering Inter: {error:#}"));
            for (text, weight, size, kerned_width, unkerned_width) in KERNING_SAMPLES {
                let plain = face(FontFamily::Inter, weight);
                let mut named = plain.clone();
                named.features = kerned();

                let plain_width = shaped_width(cx, plain, text, size);
                let named_width = shaped_width(cx, named, text, size);
                println!(
                    "    \"{text}\" {size}px {weight}: {plain_width} by default, \
                     {named_width} with `kern` named"
                );
                // Windows is the platform the feature is named for: there the
                // default is the unkerned width, and the two differ.
                if !cfg!(target_os = "windows") {
                    assert!(
                        (plain_width - named_width).abs() < 0.01,
                        "\"{text}\" at {size}px, weight {weight}: {plain_width} by default \
                         but {named_width} with `kern` named; naming it must change nothing"
                    );
                }
                assert!(
                    (named_width - kerned_width).abs() < (named_width - unkerned_width).abs(),
                    "\"{text}\" at {size}px, weight {weight}: shaped to {named_width}, nearer \
                     the unkerned {unkerned_width} than the kerned {kerned_width}"
                );
                assert_eq!(
                    named_width.ceil(),
                    kerned_width.ceil(),
                    "\"{text}\" at {size}px, weight {weight}: {named_width} rounds up to a \
                     different pixel than the kerned {kerned_width}"
                );
            }
        });
    }

    /// JetBrains Mono NL is monospace and has no ligatures, so Regular and
    /// Bold share the same advance width; we check direct family registration,
    /// equal advance widths across narrow (`iiii`) and wide (`WWWW`) glyphs in
    /// both weights, distinct rasterized glyph width and ink coverage between
    /// Regular and Bold, and that `"!= -> =>"` shapes identically as 8
    /// non-ligated glyphs with default `FontFeatures` and
    /// `FontFeatures::disable_ligatures()`.
    #[cfg(feature = "bundled-mono-font")]
    fn jetbrains_mono_nl_registers_regular_and_bold_with_monospace_metrics() {
        let family = MonoFontFamily::JetBrainsMonoNl;
        for (label, loader) in [
            (
                "load_fonts",
                load_fonts as fn(&mut gpui_kit::App) -> anyhow::Result<()>,
            ),
            ("load_fonts_for(Selawik)", |cx| {
                load_fonts_for(FontFamily::Selawik, cx)
            }),
        ] {
            let (cx, platform_text) = context_and_platform_text_system(label);
            cx.update(|cx| {
                loader(cx).unwrap_or_else(|error| panic!("{label}: {error:#}"));
                assert!(
                    cx.text_system()
                        .all_font_names()
                        .iter()
                        .any(|name| name == &*family.family_name()),
                    "{label}: {family:?} is not registered under \"{}\"",
                    family.family_name()
                );

                let regular = mono_face(family, FontWeight::NORMAL);
                let bold = mono_face(family, FontWeight::BOLD);
                let regular_id = cx.text_system().resolve_font(&regular);
                let bold_id = cx.text_system().resolve_font(&bold);

                for (weight, id) in [
                    (FontWeight::NORMAL, regular_id),
                    (FontWeight::BOLD, bold_id),
                ] {
                    let resolved = cx.text_system().get_font_for_id(id);
                    assert!(
                        resolved
                            .as_ref()
                            .is_some_and(|font| font.family == family.family_name()),
                        "{label}: JetBrains Mono NL at {weight} resolved to {resolved:?} instead \
                         of the bundled family"
                    );
                }

                // Monospace advance: narrow and wide glyphs share the same width in both weights.
                let reg_i = shaped_width(cx, regular.clone(), "iiii", 100.);
                let reg_w = shaped_width(cx, regular.clone(), "WWWW", 100.);
                let bold_i = shaped_width(cx, bold.clone(), "iiii", 100.);
                let bold_w = shaped_width(cx, bold, "WWWW", 100.);
                println!(
                    "    {label} JetBrains Mono NL: reg i={reg_i}, reg W={reg_w}, \
                     bold i={bold_i}, bold W={bold_w}"
                );
                assert!(
                    (reg_i - reg_w).abs() < 0.01,
                    "{label}: Regular is not monospace: iiii={reg_i}, WWWW={reg_w}"
                );
                assert!(
                    (bold_i - bold_w).abs() < 0.01,
                    "{label}: Bold is not monospace: iiii={bold_i}, WWWW={bold_w}"
                );
                assert!(
                    (reg_w - bold_w).abs() < 0.01,
                    "{label}: Regular and Bold advances differ: {reg_w} vs {bold_w}"
                );

                // Distinct faces: Bold's rasterized stem (`|`) is wider and carries
                // more ink coverage than Regular's on every platform.
                let (reg_size, reg_ink) =
                    rasterize_glyph_ink(platform_text.as_ref(), regular_id, '|');
                let (bold_size, bold_ink) =
                    rasterize_glyph_ink(platform_text.as_ref(), bold_id, '|');
                println!(
                    "    {label} JetBrains Mono NL '|' raster: reg={reg_size:?} (ink={reg_ink}), \
                     bold={bold_size:?} (ink={bold_ink})"
                );
                assert!(
                    reg_ink > 0,
                    "{label}: Regular '|' rasterized with zero ink ({reg_size:?})"
                );
                assert!(
                    bold_size.width > reg_size.width && bold_ink > reg_ink,
                    "{label}: Bold and Regular did not resolve to distinct faces \
                     (reg={reg_size:?} ink={reg_ink}, bold={bold_size:?} ink={bold_ink})"
                );

                // No ligatures: JetBrains Mono NL omits the GSUB table, so `!= -> =>`
                // shapes identically as 8 non-ligated glyphs under default features
                // and `FontFeatures::disable_ligatures()`.
                let text = "!= -> =>";
                let shape_glyph_ids = |font: Font| -> Vec<u32> {
                    let run = TextRun {
                        len: text.len(),
                        font,
                        color: gpui_kit::black(),
                        background_color: None,
                        underline: None,
                        strikethrough: None,
                    };
                    WindowTextSystem::new(cx.text_system().clone())
                        .shape_line(text.into(), px(16.), &[run], None)
                        .runs
                        .iter()
                        .flat_map(|r| r.glyphs.iter().map(|g| g.id.0))
                        .collect()
                };
                let default_glyphs = shape_glyph_ids(regular.clone());
                let mut no_lig = regular;
                no_lig.features = FontFeatures::disable_ligatures();
                let disabled_glyphs = shape_glyph_ids(no_lig);
                let expected_glyphs: Vec<u32> = text
                    .chars()
                    .map(|ch| {
                        platform_text
                            .glyph_for_char(regular_id, ch)
                            .unwrap_or_else(|| panic!("no glyph for '{ch}' in {regular_id:?}"))
                            .0
                    })
                    .collect();
                println!(
                    "    {label} JetBrains Mono NL '!= -> =>' glyphs: default={default_glyphs:?}, \
                     disable_ligatures={disabled_glyphs:?}, expected={expected_glyphs:?}"
                );
                assert_eq!(
                    default_glyphs, disabled_glyphs,
                    "{label}: expected JetBrains Mono NL to shape '!= -> =>' identically with \
                     default FontFeatures and disable_ligatures"
                );
                assert_eq!(
                    default_glyphs.len(),
                    8,
                    "{label}: expected 8 non-ligated glyphs for '!= -> =>'"
                );
                assert_eq!(
                    default_glyphs, expected_glyphs,
                    "{label}: expected '!= -> =>' glyphs to match unligated glyph_for_char"
                );
            });
        }
    }
}
