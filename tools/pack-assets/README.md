# pack-assets

Pre-compresses the bundled typefaces and curated component icons in
`crates/fluent-assets/` using raw DEFLATE (level 9, no header) and generates
`crates/fluent-assets/src/packed.rs`.

## Usage

```sh
python3 -I tools/pack-assets/pack_assets.py
python3 -I tools/pack-assets/pack_assets.py --check
```

Python 3 standard library only. Every compressed blob is decompressed and
compared bit-for-bit against its source file before anything is written.

`tools/icon-subset/subset_icons.py` runs this script automatically after
updating `crates/fluent-assets/assets/icons/`.

## Why the raw files stay in git

- `crates/fluent-assets/assets/fonts/` is served directly by the Vite reference
  harness (`reference/vite.config.mjs`).
- `crates/fluent-assets/assets/icons/` is the reviewable output of
  `tools/icon-subset/subset_icons.py`.
- `crates/fluent-assets/Cargo.toml` packages only the compressed blobs under
  `data/` and the plain `LICENSE.txt` / `LICENSES.md` notices, so `.crate`
  downloads and consumer binaries carry only the compressed assets.
