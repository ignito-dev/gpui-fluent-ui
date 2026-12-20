use crate::packed;
use gpui_kit::{AssetSource, Result, SharedString};
use std::borrow::Cow;
use std::sync::OnceLock;

/// The bundled fonts and icons, embedded in the binary.
///
/// Pass it to `with_assets` once while the application starts, then load an
/// icon by the path [`crate::IconName::path`] returns. With the default-on
/// `bundled-fonts` feature, the Inter and Selawik typefaces and their SIL OFL
/// 1.1 licence texts are embedded too, and registered by [`crate::load_fonts`],
/// which reads them from here. With the opt-in `bundled-mono-font` feature,
/// JetBrains Mono NL (Regular and Bold) and its SIL OFL 1.1 licence text are
/// embedded and registered alongside them. When a font feature is disabled,
/// none of its font files or licence notices are embedded.
///
/// Paths use forward slashes on every platform: `icons/checkmark.svg`, with
/// `bundled-fonts` enabled `fonts/inter/Inter-Regular.otf`, and with
/// `bundled-mono-font` enabled
/// `fonts/jetbrains-mono/JetBrainsMonoNL-Regular.ttf`.
/// Font faces and the curated icon subset are stored losslessly compressed with
/// raw DEFLATE and inflated transparently to their original bytes.
/// [`AssetSource::load`] distinguishes the two failures GPUI treats
/// differently: an empty path yields `Ok(None)`, while a path this source does
/// not carry is an error, so a missing icon surfaces as one instead of silently
/// rendering blank.
///
/// Embedding is unconditional for enabled assets, including in debug builds, so
/// a binary behaves the same wherever it runs and the asset bytes cannot drift
/// from the build.
///
/// With the `all-icons` feature it also serves every
/// `FluentIcon`, at the path its
/// [`IconAsset::path`](crate::IconAsset::path) names
/// (`fluent-icons/people_team_20_regular.svg`), inflating the icon from the
/// packed set when it is asked for.
#[derive(Clone, Copy, Debug, Default)]
pub struct Assets;

/// The inflated curated component icons (~71 KiB), decoded once on first icon
/// lookup so subsequent [`AssetSource::load`] calls return a borrowed static
/// slice with zero allocation and zero locking.
static INFLATED_ICONS: OnceLock<Box<[u8]>> = OnceLock::new();

fn inflated_icons() -> &'static [u8] {
    INFLATED_ICONS.get_or_init(|| {
        inflate_exact(packed::ICONS_DEFLATED, packed::ICONS_RAW_LEN).into_boxed_slice()
    })
}

fn inflate_exact(compressed: &[u8], expected_len: usize) -> Vec<u8> {
    use miniz_oxide::inflate::TINFLStatus;
    use miniz_oxide::inflate::core::{DecompressorOxide, decompress, inflate_flags};

    let mut out = vec![0u8; expected_len];
    let mut decomp = Box::<DecompressorOxide>::default();
    let (status, consumed, written) = decompress(
        &mut decomp,
        compressed,
        &mut out,
        0,
        inflate_flags::TINFL_FLAG_USING_NON_WRAPPING_OUTPUT_BUF,
    );
    assert!(
        status == TINFLStatus::Done && consumed == compressed.len() && written == expected_len,
        "bundled asset failed to inflate (status={status:?}, consumed={consumed}/{}, written={written}/{expected_len})",
        compressed.len()
    );
    out
}

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if path.is_empty() {
            return Ok(None);
        }
        #[cfg(feature = "all-icons")]
        if let Some(upstream) = path.strip_prefix(crate::icon_asset::FULL_SET_DIR) {
            return fluent_icons::FluentIcon::from_upstream_path(upstream)
                .map(|icon| Some(Cow::Owned(icon.svg())))
                .ok_or_else(|| anyhow::anyhow!("could not find asset at path \"{path}\""));
        }
        if path.starts_with("icons/")
            && let Ok(ix) = packed::ICONS.binary_search_by_key(&path, |&(name, _, _)| name)
        {
            let (_, offset, len) = packed::ICONS[ix];
            let start = offset as usize;
            let end = start + usize::from(len);
            return Ok(Some(Cow::Borrowed(&inflated_icons()[start..end])));
        }
        #[cfg(any(feature = "bundled-fonts", feature = "bundled-mono-font"))]
        if path.starts_with("fonts/") {
            #[cfg(feature = "bundled-fonts")]
            {
                if let Ok(ix) = packed::UI_FONTS.binary_search_by_key(&path, |font| font.path) {
                    let font = &packed::UI_FONTS[ix];
                    return Ok(Some(Cow::Owned(inflate_exact(font.deflated, font.raw_len))));
                }
                if let Ok(ix) = packed::UI_LICENSES.binary_search_by_key(&path, |&(name, _)| name) {
                    return Ok(Some(Cow::Borrowed(packed::UI_LICENSES[ix].1)));
                }
            }
            #[cfg(feature = "bundled-mono-font")]
            {
                if let Ok(ix) = packed::MONO_FONTS.binary_search_by_key(&path, |font| font.path) {
                    let font = &packed::MONO_FONTS[ix];
                    return Ok(Some(Cow::Owned(inflate_exact(font.deflated, font.raw_len))));
                }
                if let Ok(ix) = packed::MONO_LICENSES.binary_search_by_key(&path, |&(name, _)| name)
                {
                    return Ok(Some(Cow::Borrowed(packed::MONO_LICENSES[ix].1)));
                }
            }
        }
        Err(anyhow::anyhow!("could not find asset at path \"{path}\""))
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut listed = Vec::new();
        if "icons/".starts_with(path) || path.starts_with("icons/") {
            listed.extend(
                packed::ICONS
                    .iter()
                    .filter(|&&(name, _, _)| name.starts_with(path))
                    .map(|&(name, _, _)| SharedString::from(name)),
            );
        }
        #[cfg(any(feature = "bundled-fonts", feature = "bundled-mono-font"))]
        if "fonts/".starts_with(path) || path.starts_with("fonts/") {
            #[cfg(feature = "bundled-fonts")]
            {
                listed.extend(
                    packed::UI_FONTS
                        .iter()
                        .filter(|font| font.path.starts_with(path))
                        .map(|font| SharedString::from(font.path)),
                );
                listed.extend(
                    packed::UI_LICENSES
                        .iter()
                        .filter(|&&(name, _)| name.starts_with(path))
                        .map(|&(name, _)| SharedString::from(name)),
                );
            }
            #[cfg(feature = "bundled-mono-font")]
            {
                listed.extend(
                    packed::MONO_FONTS
                        .iter()
                        .filter(|font| font.path.starts_with(path))
                        .map(|font| SharedString::from(font.path)),
                );
                listed.extend(
                    packed::MONO_LICENSES
                        .iter()
                        .filter(|&&(name, _)| name.starts_with(path))
                        .map(|&(name, _)| SharedString::from(name)),
                );
            }
        }
        #[cfg(feature = "all-icons")]
        let listed = with_full_set(listed, path);
        Ok(listed)
    }
}

/// `listed`, and the path of every icon of the full set under `path`.
#[cfg(feature = "all-icons")]
fn with_full_set(mut listed: Vec<SharedString>, path: &str) -> Vec<SharedString> {
    use crate::IconAsset as _;
    let dir = crate::icon_asset::FULL_SET_DIR;
    if dir.starts_with(path) || path.starts_with(dir) {
        listed.extend(
            fluent_icons::FluentIcon::ALL
                .iter()
                .map(|icon| icon.path())
                .filter(|icon| icon.starts_with(path)),
        );
    }
    listed
}
