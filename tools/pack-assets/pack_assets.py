#!/usr/bin/env python3
"""Pack the bundled fonts and curated icons of `fluent-assets` with raw DEFLATE.

Usage:
    python3 -I tools/pack-assets/pack_assets.py
    python3 -I tools/pack-assets/pack_assets.py --check

Reads the unmodified source files under `crates/fluent-assets/assets/`:
  - `assets/fonts/inter/*.otf`
  - `assets/fonts/selawik/*.ttf`
  - `assets/fonts/jetbrains-mono/*.ttf`
  - `assets/icons/*.svg`

Writes:
  - `crates/fluent-assets/data/fonts/<family>/<file>.deflate`  (one per face)
  - `crates/fluent-assets/data/icons.bin`                      (all curated SVGs)
  - `crates/fluent-assets/src/packed.rs`                       (static lookup table)

The raw `.otf`/`.ttf` files stay in `crates/fluent-assets/assets/fonts/` for the
Vite reference harness (`reference/vite.config.mjs`), and the raw `.svg` files
stay in `crates/fluent-assets/assets/icons/` as generated output of
`tools/icon-subset/subset_icons.py`. `fluent-assets` embeds only the deflated
blobs and plain `LICENSE.txt` notices, and `Cargo.toml` packages only those.

Every compressed blob is inflated and compared bit-for-bit against its source
file before anything is written.

Python 3 standard library only.
"""

from __future__ import annotations

import sys
import zlib
from dataclasses import dataclass
from pathlib import Path

TOOL_DIR = Path(__file__).resolve().parent
REPO_ROOT = TOOL_DIR.parent.parent
CRATE = REPO_ROOT / "crates" / "fluent-assets"
ASSETS_DIR = CRATE / "assets"
DATA_DIR = CRATE / "data"
ICONS_BIN = DATA_DIR / "icons.bin"
PACKED_RS = CRATE / "src" / "packed.rs"

UI_FONT_GLOBS = (
    ("inter", "*.otf"),
    ("selawik", "*.ttf"),
)
MONO_FONT_GLOBS = (("jetbrains-mono", "*.ttf"),)


@dataclass(frozen=True)
class PackedFont:
    virtual_path: str
    data_rel_path: str
    raw_len: int
    deflated: bytes


@dataclass(frozen=True)
class PackedIcon:
    virtual_path: str
    offset: int
    length: int


def deflate_raw(data: bytes) -> bytes:
    """Compress `data` with raw DEFLATE (no zlib/gzip header), level 9."""
    compressor = zlib.compressobj(9, zlib.DEFLATED, -15, 9)
    return compressor.compress(data) + compressor.flush()


def pack_fonts(globs: tuple[tuple[str, str], ...]) -> list[PackedFont]:
    result: list[PackedFont] = []
    for subdir, pattern in globs:
        font_dir = ASSETS_DIR / "fonts" / subdir
        paths = sorted(font_dir.glob(pattern))
        if not paths:
            raise RuntimeError(f"no font files matching {font_dir / pattern}")
        for path in paths:
            raw = path.read_bytes()
            compressed = deflate_raw(raw)
            if zlib.decompress(compressed, -15) != raw:
                raise RuntimeError(f"{path}: round-trip inflate mismatch")
            virtual_path = f"fonts/{subdir}/{path.name}"
            data_rel_path = f"data/fonts/{subdir}/{path.name}.deflate"
            result.append(
                PackedFont(
                    virtual_path=virtual_path,
                    data_rel_path=data_rel_path,
                    raw_len=len(raw),
                    deflated=compressed,
                )
            )
    result.sort(key=lambda item: item.virtual_path)
    return result


def pack_icons() -> tuple[bytes, int, list[PackedIcon]]:
    icons_dir = ASSETS_DIR / "icons"
    paths = sorted(icons_dir.glob("*.svg"))
    if not paths:
        raise RuntimeError(f"no SVG files found in {icons_dir}")

    raw_buf = bytearray()
    entries: list[PackedIcon] = []
    raw_by_path: list[tuple[str, bytes]] = []
    for path in paths:
        raw = path.read_bytes()
        offset = len(raw_buf)
        length = len(raw)
        if offset > 0xFFFFFFFF:
            raise RuntimeError("packed icons offset outgrew u32")
        if length > 0xFFFF:
            raise RuntimeError(f"{path}: {length} bytes outgrew u16")
        raw_buf.extend(raw)
        virtual_path = f"icons/{path.name}"
        entries.append(PackedIcon(virtual_path=virtual_path, offset=offset, length=length))
        raw_by_path.append((virtual_path, raw))

    raw_bytes = bytes(raw_buf)
    compressed = deflate_raw(raw_bytes)
    inflated = zlib.decompress(compressed, -15)
    if inflated != raw_bytes:
        raise RuntimeError("packed icons round-trip inflate mismatch")
    assert len(entries) == len(raw_by_path)
    for entry, (virtual_path, expected) in zip(entries, raw_by_path):
        if inflated[entry.offset : entry.offset + entry.length] != expected:
            raise RuntimeError(f"{virtual_path}: unpacked slice mismatch")

    return compressed, len(raw_bytes), entries


def format_usize(n: int) -> str:
    return f"{n:_}"


def render_font_entry(font: PackedFont) -> list[str]:
    deflated_line = f'        deflated: include_bytes!("../{font.data_rel_path}"),'
    if len(deflated_line) > 100:
        deflated_lines = [
            "        deflated: include_bytes!(",
            f'            "../{font.data_rel_path}"',
            "        ),",
        ]
    else:
        deflated_lines = [deflated_line]
    return [
        "    PackedFont {",
        f'        path: "{font.virtual_path}",',
        f"        raw_len: {format_usize(font.raw_len)},",
        *deflated_lines,
        "    },",
    ]


def render_rust(
    ui_fonts: list[PackedFont],
    mono_fonts: list[PackedFont],
    icons_raw_len: int,
    icons: list[PackedIcon],
) -> str:
    lines = [
        "// @generated by tools/pack-assets/pack_assets.py from crates/fluent-assets/assets/.",
        "// Rerun the script; do not edit this file.",
        "",
        "/// One raw-DEFLATE compressed font face embedded in the binary.",
        "#[cfg(any(feature = \"bundled-fonts\", feature = \"bundled-mono-font\"))]",
        "pub(crate) struct PackedFont {",
        "    pub path: &'static str,",
        "    pub raw_len: usize,",
        "    pub deflated: &'static [u8],",
        "}",
        "",
        "/// Bundled Inter and Selawik faces, sorted by virtual asset path.",
        "#[cfg(feature = \"bundled-fonts\")]",
        "pub(crate) const UI_FONTS: &[PackedFont] = &[",
    ]
    for font in ui_fonts:
        lines += render_font_entry(font)
    lines += [
        "];",
        "",
        "/// SIL OFL 1.1 licence texts for the bundled UI typefaces, sorted by virtual path.",
        "#[cfg(feature = \"bundled-fonts\")]",
        "pub(crate) const UI_LICENSES: &[(&str, &[u8])] = &[",
        "    (",
        '        "fonts/inter/LICENSE.txt",',
        '        include_bytes!("../assets/fonts/inter/LICENSE.txt"),',
        "    ),",
        "    (",
        '        "fonts/selawik/LICENSE.txt",',
        '        include_bytes!("../assets/fonts/selawik/LICENSE.txt"),',
        "    ),",
        "];",
        "",
        "/// Bundled JetBrains Mono NL faces, sorted by virtual asset path.",
        "#[cfg(feature = \"bundled-mono-font\")]",
        "pub(crate) const MONO_FONTS: &[PackedFont] = &[",
    ]
    for font in mono_fonts:
        lines += render_font_entry(font)
    lines += [
        "];",
        "",
        "/// SIL OFL 1.1 licence text for the bundled monospace typeface.",
        "#[cfg(feature = \"bundled-mono-font\")]",
        "pub(crate) const MONO_LICENSES: &[(&str, &[u8])] = &[(",
        '    "fonts/jetbrains-mono/LICENSE.txt",',
        '    include_bytes!("../assets/fonts/jetbrains-mono/LICENSE.txt"),',
        ")];",
        "",
        "/// Total uncompressed byte length of the packed curated icons blob.",
        f"pub(crate) const ICONS_RAW_LEN: usize = {format_usize(icons_raw_len)};",
        "",
        "/// All curated component icons, concatenated in [`ICONS`] order and compressed",
        "/// with raw DEFLATE.",
        'pub(crate) const ICONS_DEFLATED: &[u8] = include_bytes!("../data/icons.bin");',
        "",
        "/// Virtual path, byte offset, and byte length of every curated icon inside",
        "/// the inflated [`ICONS_DEFLATED`] buffer, sorted by virtual path.",
        "pub(crate) const ICONS: &[(&str, u32, u16)] = &[",
    ]
    for icon in icons:
        lines.append(f'    ("{icon.virtual_path}", {icon.offset}, {icon.length}),')
    lines += ["];", ""]
    return "\n".join(lines)


def main(argv: list[str]) -> int:
    check_only = False
    if len(argv) == 2 and argv[1] == "--check":
        check_only = True
    elif len(argv) != 1:
        print(__doc__, file=sys.stderr)
        return 2

    ui_fonts = pack_fonts(UI_FONT_GLOBS)
    mono_fonts = pack_fonts(MONO_FONT_GLOBS)
    icons_compressed, icons_raw_len, icons = pack_icons()
    rust_source = render_rust(ui_fonts, mono_fonts, icons_raw_len, icons)

    expected_blobs: dict[Path, bytes] = {ICONS_BIN: icons_compressed}
    for font in (*ui_fonts, *mono_fonts):
        expected_blobs[CRATE / font.data_rel_path] = font.deflated

    if check_only:
        stale: list[str] = []
        for path, data in sorted(expected_blobs.items()):
            if not path.is_file() or path.read_bytes() != data:
                stale.append(str(path.relative_to(REPO_ROOT)))
        if not PACKED_RS.is_file() or PACKED_RS.read_text(encoding="utf-8") != rust_source:
            stale.append(str(PACKED_RS.relative_to(REPO_ROOT)))
        if DATA_DIR.is_dir():
            for existing in sorted(DATA_DIR.rglob("*")):
                if existing.is_file() and existing not in expected_blobs:
                    stale.append(f"unexpected {existing.relative_to(REPO_ROOT)}")
        if stale:
            print("packed assets are out of date; rerun tools/pack-assets/pack_assets.py:", file=sys.stderr)
            for item in stale:
                print(f"  {item}", file=sys.stderr)
            return 1
        print("packed assets are up to date")
        return 0

    for path, data in sorted(expected_blobs.items()):
        path.parent.mkdir(parents=True, exist_ok=True)
        if not path.is_file() or path.read_bytes() != data:
            path.write_bytes(data)

    # Remove any stale files under crates/fluent-assets/data/.
    if DATA_DIR.is_dir():
        for existing in sorted(DATA_DIR.rglob("*")):
            if existing.is_file() and existing not in expected_blobs:
                existing.unlink()

    if not PACKED_RS.is_file() or PACKED_RS.read_text(encoding="utf-8") != rust_source:
        PACKED_RS.write_text(rust_source, encoding="utf-8")

    ui_raw = sum(f.raw_len for f in ui_fonts)
    ui_comp = sum(len(f.deflated) for f in ui_fonts)
    mono_raw = sum(f.raw_len for f in mono_fonts)
    mono_comp = sum(len(f.deflated) for f in mono_fonts)
    print(f"UI fonts   ({len(ui_fonts)} faces): {ui_raw:,} B -> {ui_comp:,} B (-{ui_raw - ui_comp:,} B, {100 * (1 - ui_comp / ui_raw):.1f}%)")
    print(f"Mono fonts ({len(mono_fonts)} faces): {mono_raw:,} B -> {mono_comp:,} B (-{mono_raw - mono_comp:,} B, {100 * (1 - mono_comp / mono_raw):.1f}%)")
    print(f"Icons      ({len(icons)} SVGs):  {icons_raw_len:,} B -> {len(icons_compressed):,} B (-{icons_raw_len - len(icons_compressed):,} B, {100 * (1 - len(icons_compressed) / icons_raw_len):.1f}%)")
    print(f"wrote {PACKED_RS.relative_to(REPO_ROOT)} and {len(expected_blobs)} compressed blobs under {DATA_DIR.relative_to(REPO_ROOT)}/")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
