# Bundled asset licences

Everything under this directory (`crates/fluent-assets/assets/`) is third-party
work, except the four hand-authored window caption glyphs noted below. `fluent-assets` embeds these files in the
binary, so an application built on this project redistributes them and inherits
the obligations here. All of them are permissive; none requires the application
to be open source.

All three typefaces are under the SIL Open Font License 1.1, which requires the
licence text to travel with the font. Inter and Selawik are embedded behind the
default-on `bundled-fonts` feature, and JetBrains Mono NL behind the opt-in
`bundled-mono-font` feature (off by default); the `LICENSE.txt` files are
embedded alongside the faces for that reason, and `FontFamily::license_path` /
`MonoFontFamily::license_path` return the asset paths so an application can
show the text from its own assets. When a font feature is disabled, neither its
font files nor its `LICENSE.txt` notices are embedded in the binary.

## Fonts

| File(s) | Upstream project | Version | Licence | URL |
| --- | --- | --- | --- | --- |
| `fonts/inter/Inter-Regular.otf`, `Inter-Medium.otf`, `Inter-SemiBold.otf`, `Inter-Bold.otf` | Inter (Rasmus Andersson) | 4.001 (`git-9221beed3`, from the font's own version string) | SIL OFL 1.1 | https://github.com/rsms/inter |
| `fonts/inter/LICENSE.txt` | Inter | 4.001 | SIL OFL 1.1 (the licence text itself) | https://github.com/rsms/inter/blob/master/LICENSE.txt |
| `fonts/selawik/selawk.ttf`, `selawksb.ttf`, `selawkb.ttf` | Microsoft Selawik | 1.01 (from the font's own version string) | SIL OFL 1.1 | https://github.com/microsoft/Selawik |
| `fonts/selawik/LICENSE.txt` | Microsoft Selawik, commit `89362e84731d1f5777fa078fd4d5ebbd339e4378` | — | SIL OFL 1.1 (the licence text itself) | https://github.com/microsoft/Selawik/blob/master/LICENSE.txt |
| `fonts/jetbrains-mono/JetBrainsMonoNL-Regular.ttf`, `JetBrainsMonoNL-Bold.ttf` | JetBrains Mono NL (JetBrains s.r.o.) | 2.304 (from release tag `v2.304` and the font's own version string) | SIL OFL 1.1 | https://github.com/JetBrains/JetBrainsMono/releases/tag/v2.304 |
| `fonts/jetbrains-mono/LICENSE.txt` | JetBrains Mono (`OFL.txt` from `v2.304`, unmodified) | 2.304 | SIL OFL 1.1 (the licence text itself) | https://github.com/JetBrains/JetBrainsMono/blob/v2.304/OFL.txt |

The JetBrains Mono NL files come from `JetBrainsMono-2.304.zip` (release
[`v2.304`](https://github.com/JetBrains/JetBrainsMono/releases/tag/v2.304),
https://github.com/JetBrains/JetBrainsMono/releases/download/v2.304/JetBrainsMono-2.304.zip),
unpacked unchanged. Their SHA-256 sums, to check a future update against:

| File | SHA-256 |
| --- | --- |
| `JetBrainsMonoNL-Regular.ttf` | `fb3b2575d7b0657359707993288f12a7360344d39387bb26050e276d61f6bd2a` |
| `JetBrainsMonoNL-Bold.ttf` | `0198e841824025f8876e5c297f0b9b497ee8d6eb9969710a3328e1303f996ec3` |
| `LICENSE.txt` | `30f0c136e3c88e422d0791acd97238870f9054a9729bc34cf2ff0d4ed8cac4ad` |

The default theme tries Segoe UI Variable Text and Segoe UI on the host,
then falls back to bundled Selawik. Selawik carries weights 400, 600 and 700
and uses 400 for the Medium role. Inter carries all four Fluent weights
(400, 500, 600 and 700) and is used for comparisons with the React reference.
The optional `bundled-mono-font` feature embeds JetBrains Mono NL Regular and
Bold (400 and 700, about 203 KB compressed / ~410 KB raw).

The Selawik licence states: *"Copyright 2015, Microsoft Corporation
(www.microsoft.com), with Reserved Font Name Selawik. [...] This Font Software
is licensed under the SIL Open Font License, Version 1.1."* The Reserved Font
Name means a **modified** version of these files may not be called Selawik; the
unmodified files bundled here may.

## Icons

| File(s) | Upstream project | Version | Licence | URL |
| --- | --- | --- | --- | --- |
| `icons/*.svg`, except the four `window-*.svg` below | Fluent System Icons, via the npm package `@fluentui/svg-icons` (sha1 `5078a0edab98a13f78d453ab2c46509b64c29a42`) | 1.1.347 | MIT | https://github.com/microsoft/fluentui-system-icons |

210 of the 22,143 upstream SVGs are bundled (plus the four hand-authored caption glyphs below, 214 files total). Most are the 20px design,
the size Fluent UI React v9 uses for controls. The rest are glyphs Fluent
draws from a smaller design, which is not the 20px one scaled down: the
checkbox indicators, a SpinButton's chevrons, a Field's validation icons and
the presence badges. `tools/icon-subset/icons.txt` records which
upstream file each one came from, and `tools/icon-subset/subset_icons.py`
reproduces the selection. The files are unmodified copies.

The whole set, which `gpui-fluent-ui` exposes behind its opt-in `all-icons`
feature through the `fluent-icons` crate, is recorded with its own version and licence text in
`crates/fluent-icons/LICENSES.md`.

MIT requires the copyright notice and permission text to accompany the
redistributed files. Fluent System Icons' notice is:

> Copyright (c) 2020 Microsoft Corporation
>
> Permission is hereby granted, free of charge, to any person obtaining a copy
> of this software and associated documentation files (the "Software"), to deal
> in the Software without restriction, including without limitation the rights
> to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
> copies of the Software, and to permit persons to whom the Software is
> furnished to do so, subject to the following conditions:
>
> The above copyright notice and this permission notice shall be included in
> all copies or substantial portions of the Software.
>
> THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
> IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
> FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
> AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
> LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
> OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
> SOFTWARE.

## Not third-party

| File(s) | Origin | Licence |
| --- | --- | --- |
| `icons/window-minimize.svg`, `window-maximize.svg`, `window-restore.svg`, `window-close.svg` | **Hand-authored for this project** in `tools/icon-subset/hand-authored/`. Fluent System Icons carries no caption glyphs in this idiom and nothing at 10px, so these were drawn to the Windows caption convention rather than substituting differently drawn upstream icons. | This project's licence (Apache-2.0) |
