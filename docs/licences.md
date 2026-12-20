# Third-party asset licences

This inventory covers material bundled by the Rust crates, Markdown, Planner and Gallery,
including assets those apps load from elsewhere in the repository. It also
records the source data used to generate the published tokens.

## Fonts

| Bundled paths | Upstream and version | Licence | Notice in repository and Cargo package | Redistribution obligations |
| --- | --- | --- | --- | --- |
| `crates/fluent-assets/assets/fonts/inter/Inter-{Regular,Medium,SemiBold,Bold}.otf` | [Inter 4.001, revision `9221beed3`](https://github.com/rsms/inter/blob/9221beed3/LICENSE.txt), as recorded in the font metadata | SIL OFL 1.1 | [Inter notice](../crates/fluent-assets/assets/fonts/inter/LICENSE.txt), included in `fluent-assets` and embedded alongside the fonts | Retain the copyright and OFL text with the fonts. The OFL restricts selling the font by itself. The bundled notice declares no Reserved Font Name. |
| `crates/fluent-assets/assets/fonts/selawik/{selawk,selawksb,selawkb}.ttf` | [Microsoft Selawik 1.01](https://github.com/microsoft/Selawik), as recorded in the font metadata. The notice is from [revision `89362e8`](https://github.com/microsoft/Selawik/blob/89362e84731d1f5777fa078fd4d5ebbd339e4378/LICENSE.txt). | SIL OFL 1.1 | [Selawik notice](../crates/fluent-assets/assets/fonts/selawik/LICENSE.txt), included in `fluent-assets` and embedded alongside the fonts | Retain the copyright and OFL text with the fonts. The OFL restricts selling the font by itself and use of the reserved name Selawik in modified versions without permission. |
| `crates/fluent-assets/assets/fonts/jetbrains-mono/JetBrainsMonoNL-{Regular,Bold}.ttf` | [JetBrains Mono 2.304 (`v2.304`)](https://github.com/JetBrains/JetBrainsMono/releases/tag/v2.304), static no-ligature TTFs from `fonts/ttf/`. The notice is [`OFL.txt` from `v2.304`](https://github.com/JetBrains/JetBrainsMono/blob/v2.304/OFL.txt). | SIL OFL 1.1 | [JetBrains Mono notice](../crates/fluent-assets/assets/fonts/jetbrains-mono/LICENSE.txt), included in `fluent-assets` and embedded alongside the fonts when `bundled-mono-font` is enabled | Retain the copyright (`Copyright 2020 The JetBrains Mono Project Authors`) and OFL text with the fonts. The OFL restricts selling the font by itself. The bundled notice declares no Reserved Font Name. |

All three vendored notices match their linked upstream text (Inter and Selawik
after normalizing line endings; JetBrains Mono byte for byte). Embedding of
Inter, Selawik and their `LICENSE.txt` notices in `Assets` is controlled by the
default-on `bundled-fonts` feature; disabling it (`default-features = false`)
omits them from the compiled binary. The opt-in `bundled-mono-font` feature
embeds JetBrains Mono NL Regular and Bold and their `LICENSE.txt` notice in
`Assets` (~203 KB compressed).

The default Fluent theme checks the host for Segoe UI Variable Text and
Segoe UI. Neither is distributed with the project. Selawik is the bundled
fallback, and applications can choose Inter explicitly.

The Markdown editor separately embeds `apps/markdown/assets/JetBrainsMono-ExtraLight.ttf`
from the same [JetBrains Mono 2.304 release](https://github.com/JetBrains/JetBrainsMono/releases/tag/v2.304).
The unmodified ExtraLight face has SHA-256 `8391e7ec13e8ba758c1838f56bccd973228ccf4dc74aa5bffe9525b9147b12f8`.
The editor uses this face for source text and code in previews independently
of the library's `bundled-mono-font` feature. If you distribute the editor, include
the [JetBrains Mono notice](../crates/fluent-assets/assets/fonts/jetbrains-mono/LICENSE.txt)
as `LICENSE-JETBRAINS-MONO.txt`.

## Icons

| Bundled paths | Upstream and version | Licence | Notice in repository and Cargo package | Redistribution obligations |
| --- | --- | --- | --- | --- |
| `crates/fluent-assets/assets/icons/*.svg`, 210 upstream files mapped in [icons.txt](../tools/icon-subset/icons.txt) | [Fluent System Icons via `@fluentui/svg-icons` 1.1.347](https://www.npmjs.com/package/@fluentui/svg-icons/v/1.1.347) | MIT | [Subset notice](../crates/fluent-assets/assets/LICENSES.md), included in `fluent-assets` | Include Microsoft's copyright and MIT permission notice with copies or substantial portions, including applications redistributing the embedded icons. |
| `crates/fluent-icons/data/{chunks,rows}.bin` and `crates/fluent-icons/src/generated.rs`, 22,143 SVGs and their index | [Fluent System Icons via `@fluentui/svg-icons` 1.1.348](https://www.npmjs.com/package/@fluentui/svg-icons/v/1.1.348) | MIT | [Full set notice](../crates/fluent-icons/LICENSE-FLUENT-SYSTEM-ICONS) and [provenance](../crates/fluent-icons/LICENSES.md), both included in `fluent-icons` | Include Microsoft's copyright and MIT permission notice with copies or substantial portions, including applications redistributing the embedded icons. |

Both npm tarballs matched the recorded digests. All 210 mapped SVGs matched
the 1.1.347 files byte for byte. Repacking 1.1.348 in a temporary directory
reproduced both binary files and the generated Rust index byte for byte.
The notices match the [Microsoft upstream licence](https://github.com/microsoft/fluentui-system-icons/blob/main/LICENSE).
The four caption glyphs (minimize, maximize, restore and close) come from
[the project's hand-authored originals](../tools/icon-subset/hand-authored)
and are covered by the repository's Apache-2.0 licence.

## Token data

| Paths | Upstream and version | Licence | Notice in repository and Cargo package | Redistribution obligations |
| --- | --- | --- | --- | --- |
| `crates/fluent-tokens/src/generated.rs` | [Microsoft `@fluentui/tokens` 1.0.0-alpha.25](https://www.npmjs.com/package/@fluentui/tokens/v/1.0.0-alpha.25), via the vendored JSON below | MIT for the upstream data | [Upstream package notice](../crates/fluent-tokens/LICENSE-FLUENTUI-TOKENS), included in `fluent-tokens` | Retain the Microsoft copyright and MIT permission notice with copies or substantial portions. |
| `tools/fluent-tokens-gen/{fluent-tokens,brand-slots}.json` | Same npm package, with the transformation documented in the [generator README](../tools/fluent-tokens-gen/README.md) | MIT for the upstream data | [Upstream package notice](../tools/fluent-tokens-gen/LICENSE-FLUENTUI-TOKENS) alongside the dumps. The generator and dumps are outside the Cargo package. | Same as above. |

The npm tarball declares MIT in `package.json` and carries the exact notice
included in both locations.

## Showcase photographs

| Bundled paths, relative to `apps/showcase-assets/photos/` | Source and photographer | Licence | Repository notice and Cargo distribution |
| --- | --- | --- | --- |
| `portraits/01.jpg`–`12.jpg` and corresponding `portraits-small/` files | [12 individual StockSnap source pages and credits](../apps/showcase-assets/PHOTOS.md#portraits) | CC0 1.0 Universal | `PHOTOS.md` links the legal text and credits the photographers. `showcase-assets` is private to the workspace and is used by Gallery and Planner. |
| The eight `scenes/*.jpg` files | [8 individual StockSnap source pages and credits](../apps/showcase-assets/PHOTOS.md#scenes) | CC0 1.0 Universal | Same as above. |

All 32 JPEGs map to the 20 entries, and all entries resolve to local files.
[StockSnap's policy](https://stocksnap.io/license) applies CC0 to its images.
[CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/legalcode) requires
no attribution and leaves third-party likeness rights outside the dedication.
Use the source links in [PHOTOS.md](../apps/showcase-assets/PHOTOS.md)
to review the individual listings.

## Other image files

| Paths | Origin and use | Distribution |
| --- | --- | --- |
| Companion `approved-images` bundle (`FLUENT_APPROVED_IMAGES_DIR` or local `apps/gallery/tests/approved-images/`) | Local Gallery test renders packed into per-component PNG atlases for pixel comparisons across Linux, macOS, and Windows. Any rendered fonts, icons or showcase photographs trace to the sources above. | Optional companion golden-atlas bundle outside the main repository (git-ignored if placed locally). Gallery is a workspace-only app. |
| `reference/src/assets/test-picture.png` | [Shared geometric test graphic](../reference/src/assets/README.md), original project work (flat geometric shapes, 4.6 KB), covered by the workspace Apache-2.0 licence. Gallery embeds it in component specimen pages. | Repository and Gallery (workspace-only). |
| `docs/captures/`, `docs/components/images/` and `docs/images/` | Documentation screenshots and renders. Showcase photos appearing within a screenshot use the same sources as the apps. | Repository documentation. |

## Cargo package checks

Run `cargo package --list -p <crate>` before publishing. Check that the
archive includes the relevant notices below.

| Package | Manifest licence | Files listed |
| --- | --- | --- |
| `fluent-assets` | Apache-2.0 AND OFL-1.1 AND MIT | `LICENSE`, `assets/LICENSES.md`, and all three font `LICENSE.txt` files |
| `fluent-icons` | Apache-2.0 AND MIT | `LICENSE`, `LICENSE-FLUENT-SYSTEM-ICONS` and `LICENSES.md`, all covered by the manifest's explicit `include` |
| `fluent-tokens` | Apache-2.0 AND MIT | `LICENSE` and `LICENSE-FLUENTUI-TOKENS` |
| `fluent-components` | Apache-2.0 (workspace) | `LICENSE` is included. The manifest excludes `/tests`. |
| `fluent-theme`, `gpui-fluent-ui` | Apache-2.0 (workspace) | Each includes its own `LICENSE`. |
