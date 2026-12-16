#!/usr/bin/env python3
"""Pack every Fluent System Icon into the `fluent-icons` crate.

Usage:
    python3 -I tools/icon-subset/all_icons.py <new empty directory>
    python3 -I tools/icon-subset/all_icons.py --tarball <svg-icons-VERSION.tgz>

The first form downloads the pinned version of the npm package
`@fluentui/svg-icons` into the directory, which must be new or empty and
should be outside the repository, and checks it against the integrity hash
pinned below. The second form takes a tarball you downloaded yourself and
checks it the same way. Either way the SVGs are read straight out of the
tarball in memory: nothing from the package is extracted or executed.

It writes, in `crates/fluent-icons/`:

    data/rows.bin     one 12-byte row an icon: where its bytes are, and what
                      it is (name, size, style, variant)
    data/chunks.bin   the SVGs, unmodified, deflated in runs of ~32 KiB
    src/generated.rs  the names, the chunk table, the `IconSize`, `IconStyle`
                      and `IconVariant` enums, and one `FluentIcon` constant
                      an icon

and then runs `rustfmt` on `src/generated.rs` if it is on the PATH.

The package is untrusted input. Every member is checked before it is used:
only regular files under `package/icons/` whose path matches the upstream
naming are read, and each must be a UTF-8 SVG document with no scripting, no
external reference, no DTD and no reference other than to an element of its
own (`url(#id)`). The script writes nothing unless every SVG passes, and it
decompresses what it packed and compares it with the original before writing.

Python 3 standard library only.
"""

from __future__ import annotations

import base64
import hashlib
import io
import json
import re
import shutil
import struct
import subprocess
import sys
import tarfile
import urllib.request
import xml.etree.ElementTree as ElementTree
import zlib
from dataclasses import dataclass
from pathlib import Path

# The pinned package. To move to a newer one, change both, rerun, and update
# `crates/fluent-icons/LICENSES.md` and the version in its README.
VERSION = "1.1.348"
INTEGRITY = (
    "sha512-NbIPFqGAf8FhYumpsuuUw5/vEaFmZZ9mY9WcWw5/c/uOlzpHYObDhoHVibHBZ2ciF2fGOpnU5Sgp2soRLL5kTQ=="
)
TARBALL_URL = f"https://registry.npmjs.org/@fluentui/svg-icons/-/svg-icons-{VERSION}.tgz"

TOOL_DIR = Path(__file__).resolve().parent
REPO_ROOT = TOOL_DIR.parent.parent
CRATE = REPO_ROOT / "crates" / "fluent-icons"
ROWS_BIN = CRATE / "data" / "rows.bin"
CHUNKS_BIN = CRATE / "data" / "chunks.bin"
GENERATED_RS = CRATE / "src" / "generated.rs"

# A run of SVGs is deflated together once it reaches this many bytes. Larger
# runs pack smaller (32 KiB: 2.6 MB for the whole set; one deflate a file:
# 6.5 MB) and cost more to decode for one icon; a run is decoded in tens of
# microseconds.
CHUNK_TARGET = 32 * 1024

ICONS_PREFIX = "package/icons/"
# `<name>_<size>_<style>.svg`, optionally under a directional (`LTR`, `RTL`)
# or language (`bg`, `sr-cyrl`) directory.
ICON_PATH = re.compile(
    r"^(?:(?P<variant>LTR|RTL|[a-z]{2,3}(?:-[a-z]{2,4})?)/)?"
    r"(?P<name>[a-z][a-z0-9]*(?:_[a-z0-9]+)*?)_(?P<size>[0-9]{1,3})_(?P<style>[a-z]+)\.svg$"
)
# Nothing in a glyph needs any of these, and usvg fetches or runs none of
# them, but an SVG that asks to is not a glyph.
FORBIDDEN = ("<script", "<foreignobject", "href", "<image", "<!entity", "<!doctype", "<style")
SVG_TAG = "{http://www.w3.org/2000/svg}svg"
# The order styles are listed in, where the package has them.
STYLE_ORDER = ("regular", "filled", "light", "color")


class PackageError(Exception):
    """The package, or a file in it, cannot be used."""


@dataclass(frozen=True)
class IconFile:
    name: str
    size: int
    style: str
    variant: str | None
    data: bytes

    @property
    def upstream_path(self) -> str:
        file = f"{self.name}_{self.size}_{self.style}.svg"
        return f"{self.variant}/{file}" if self.variant else file

    @property
    def const_name(self) -> str:
        base = f"{self.name.upper()}_{self.size}_{self.style.upper()}"
        if self.variant:
            base += "_" + self.variant.upper().replace("-", "_")
        return base


def camel(word: str) -> str:
    """`sr-cyrl` -> `SrCyrl`, `LTR` -> `Ltr`, `regular` -> `Regular`."""
    return "".join(part.capitalize() for part in re.split(r"[-_]", word.lower()))


def download(directory: Path) -> Path:
    if directory.exists() and any(directory.iterdir()):
        raise PackageError(f"{directory} is not empty; pass a new or empty directory")
    directory.mkdir(parents=True, exist_ok=True)
    target = directory / f"svg-icons-{VERSION}.tgz"
    print(f"downloading {TARBALL_URL}")
    request = urllib.request.Request(TARBALL_URL, headers={"User-Agent": "icon-pack"})
    with urllib.request.urlopen(request) as response, open(target, "wb") as out:
        shutil.copyfileobj(response, out)
    return target


def verified_bytes(tarball: Path) -> bytes:
    data = tarball.read_bytes()
    algorithm, _, expected = INTEGRITY.partition("-")
    digest = base64.b64encode(hashlib.new(algorithm, data).digest()).decode("ascii")
    if digest != expected:
        raise PackageError(
            f"{tarball}: {algorithm} is {digest}, not the pinned {expected}; "
            f"is it @fluentui/svg-icons {VERSION}?"
        )
    return data


def check_svg(path: str, data: bytes) -> None:
    try:
        text = data.decode("utf-8")
    except UnicodeDecodeError as error:
        raise PackageError(f"{path}: not UTF-8: {error}") from None
    lowered = text.lower()
    for pattern in FORBIDDEN:
        if pattern in lowered:
            raise PackageError(f"{path}: contains `{pattern}`")
    for reference in re.finditer(r"url\(([^)]*)\)", text):
        if not re.fullmatch(r"#[A-Za-z0-9_-]+", reference.group(1)):
            raise PackageError(f"{path}: refers to `{reference.group(0)}`")
    try:
        root = ElementTree.fromstring(text)
    except ElementTree.ParseError as error:
        raise PackageError(f"{path}: {error}") from None
    if root.tag != SVG_TAG:
        raise PackageError(f"{path}: the root element is `{root.tag}`, not an SVG")


def read_package(data: bytes) -> list[IconFile]:
    icons: list[IconFile] = []
    manifest = None
    problems: list[str] = []
    with tarfile.open(fileobj=io.BytesIO(data), mode="r:gz") as archive:
        for member in archive:
            if member.name == "package/package.json" and member.isreg():
                manifest = json.loads(archive.extractfile(member).read())
                continue
            if not member.name.startswith(ICONS_PREFIX) or member.isdir():
                continue
            relative = member.name[len(ICONS_PREFIX) :]
            match = ICON_PATH.match(relative)
            if not member.isreg() or not match:
                problems.append(f"{member.name}: not an icon file this tool knows")
                continue
            if member.size > 1 << 20:
                problems.append(f"{member.name}: {member.size} bytes is too large for a glyph")
                continue
            svg = archive.extractfile(member).read()
            try:
                check_svg(member.name, svg)
            except PackageError as error:
                problems.append(str(error))
                continue
            icons.append(
                IconFile(
                    name=match["name"],
                    size=int(match["size"]),
                    style=match["style"],
                    variant=match["variant"],
                    data=svg,
                )
            )
    if manifest is None:
        problems.append("no package/package.json")
    else:
        if manifest.get("name") != "@fluentui/svg-icons" or manifest.get("version") != VERSION:
            problems.append(
                f"package.json names {manifest.get('name')} {manifest.get('version')}, "
                f"not @fluentui/svg-icons {VERSION}"
            )
        if manifest.get("license") != "MIT":
            problems.append(f"package.json says the licence is {manifest.get('license')}, not MIT")
    if problems:
        for problem in problems:
            print(f"rejected {problem}", file=sys.stderr)
        raise PackageError(f"{len(problems)} problems; nothing written")
    return icons


def sort_key(styles: list[str], variants: list[str]):
    def key(icon: IconFile):
        variant = -1 if icon.variant is None else variants.index(icon.variant)
        return (icon.name, variant, icon.size, styles.index(icon.style))

    return key


def deflate(data: bytes) -> bytes:
    compressor = zlib.compressobj(9, zlib.DEFLATED, -15, 9)
    return compressor.compress(data) + compressor.flush()


def pack(icons, names, sizes, styles, variants):
    """Returns (rows, chunks, chunk ends) for icons already in row order."""
    rows = bytearray()
    chunks = bytearray()
    ends: list[int] = []
    run = bytearray()
    runs: list[bytes] = []

    def close_run():
        if run:
            runs.append(bytes(run))
            chunks.extend(deflate(bytes(run)))
            ends.append(len(chunks))
            run.clear()

    name_ix = {name: ix for ix, name in enumerate(names)}
    for icon in icons:
        if len(run) >= CHUNK_TARGET:
            close_run()
        offset = len(run)
        run.extend(icon.data)
        variant = 0 if icon.variant is None else variants.index(icon.variant) + 1
        rows.extend(
            struct.pack(
                "<HBBBBHHH",
                name_ix[icon.name],
                sizes.index(icon.size),
                styles.index(icon.style),
                variant,
                0,
                len(ends),
                offset,
                len(icon.data),
            )
        )
        if offset + len(icon.data) > 0xFFFF:
            raise PackageError("a run outgrew a 16-bit offset; lower CHUNK_TARGET")
    close_run()

    # Unpack what was packed, and compare it with the package.
    start = 0
    for ix, end in enumerate(ends):
        if zlib.decompress(bytes(chunks[start:end]), -15) != runs[ix]:
            raise PackageError(f"chunk {ix} does not decompress to what was packed")
        start = end
    for ix, icon in enumerate(icons):
        _, _, _, _, _, chunk, offset, length = struct.unpack_from("<HBBBBHHH", rows, ix * 12)
        if runs[chunk][offset : offset + length] != icon.data:
            raise PackageError(f"{icon.upstream_path}: the row does not find its bytes")
    return bytes(rows), bytes(chunks), ends


def rust_string_list(items: list[str]) -> list[str]:
    return [f'    "{item}",' for item in items]


def render_rust(icons, names, sizes, styles, variants, ends) -> str:
    lines = [
        f"// @generated by tools/icon-subset/all_icons.py from @fluentui/svg-icons {VERSION}.",
        "// Rerun the script; do not edit this file.",
        "",
        "use crate::FluentIcon;",
        "",
        "/// The version of the npm package `@fluentui/svg-icons` the set was packed from.",
        f'pub const UPSTREAM_VERSION: &str = "{VERSION}";',
        "",
        f"pub(crate) const ICON_COUNT: usize = {len(icons)};",
        "",
        "/// Every glyph name, sorted; a row's first field is an index into it.",
        f"pub(crate) static NAMES: [&str; {len(names)}] = [",
        *rust_string_list(names),
        "];",
        "",
        "/// Where each deflated run of SVGs ends in `chunks.bin`.",
        f"pub(crate) static CHUNK_ENDS: [u32; {len(ends)}] = [",
        *[f"    {end}," for end in ends],
        "];",
        "",
        "/// The grid a glyph is drawn on, in pixels at 1x: one of the sizes Fluent",
        "/// System Icons are designed at.",
        "///",
        "/// A glyph is drawn again for each size, not scaled, so a 16px glyph has",
        "/// fewer and heavier strokes than the 20px one scaled down would.",
        "/// Not every glyph has every size.",
        "#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]",
        "#[non_exhaustive]",
        "pub enum IconSize {",
    ]
    for size in sizes:
        lines += [f"    /// {size} by {size}.", f"    Size{size},"]
    lines += [
        "}",
        "",
        "impl IconSize {",
        "    /// Every size, smallest first.",
        "    pub const ALL: &'static [Self] = &[",
        *[f"        Self::Size{size}," for size in sizes],
        "    ];",
        "",
        "    /// The length of the grid's edge, in pixels at 1x.",
        "    pub const fn edge(self) -> u16 {",
        "        match self {",
        *[f"            Self::Size{size} => {size}," for size in sizes],
        "        }",
        "    }",
        "}",
        "",
        "/// How a glyph is drawn.",
        "#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd, Hash)]",
        "#[non_exhaustive]",
        "pub enum IconStyle {",
    ]
    style_docs = {
        "regular": "Outlined: the default, for commands and navigation.",
        "filled": "Solid: for a selected or active state of the regular glyph.",
        "light": "Thin strokes, at the large sizes only.",
        "color": (
            "In its own colours, with gradients. The colours are in the file, so\n"
            "    /// draw it as an image: a glyph element paints one colour, and draws a\n"
            "    /// colour icon as its silhouette."
        ),
    }
    for style in styles:
        doc = style_docs.get(style, f"The upstream `{style}` style.")
        lines.append(f"    /// {doc}")
        if style == "regular":
            lines.append("    #[default]")
        lines.append(f"    {camel(style)},")
    lines += [
        "}",
        "",
        "impl IconStyle {",
        "    /// Every style.",
        "    pub const ALL: &'static [Self] = &[",
        *[f"        Self::{camel(style)}," for style in styles],
        "    ];",
        "",
        "    /// The style's word in upstream file names: `regular`, `filled`.",
        "    pub const fn as_str(self) -> &'static str {",
        "        match self {",
        *[f'            Self::{camel(style)} => "{style}",' for style in styles],
        "        }",
        "    }",
        "}",
        "",
        "/// A drawing of a glyph for one reading direction or one language, beside",
        "/// the glyph's own.",
        "///",
        "/// `Ltr` and `Rtl` are drawings for a direction of text; the others are",
        "/// for a language whose letters the glyph shows, as `text_bold` shows a",
        "/// \"B\" in English and a \"Ж\" in Bulgarian. Few glyphs have any.",
        "#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]",
        "#[non_exhaustive]",
        "pub enum IconVariant {",
    ]
    for variant in variants:
        lines += [f"    /// `{variant}`", f"    {camel(variant)},"]
    lines += [
        "}",
        "",
        "impl IconVariant {",
        "    /// Every variant.",
        "    pub const ALL: &'static [Self] = &[",
        *[f"        Self::{camel(variant)}," for variant in variants],
        "    ];",
        "",
        "    /// The directory upstream keeps this variant's files in: `RTL`, `bg`.",
        "    pub const fn as_str(self) -> &'static str {",
        "        match self {",
        *[f'            Self::{camel(variant)} => "{variant}",' for variant in variants],
        "        }",
        "    }",
        "}",
        "",
        "/// One constant an icon, named `<NAME>_<SIZE>_<STYLE>` after its upstream",
        "/// file, with the variant's directory last where it has one.",
        "#[allow(missing_docs)]",
        "impl FluentIcon {",
    ]
    for ix, icon in enumerate(icons):
        lines += [
            f"    /// `{icon.upstream_path}`",
            f"    pub const {icon.const_name}: Self = Self({ix});",
        ]
    lines += ["}", ""]
    return "\n".join(lines)


def main(argv: list[str]) -> int:
    if len(argv) == 3 and argv[1] == "--tarball":
        tarball = Path(argv[2])
    elif len(argv) == 2 and not argv[1].startswith("-"):
        try:
            tarball = download(Path(argv[1]))
        except PackageError as error:
            print(error, file=sys.stderr)
            return 2
    else:
        print(__doc__, file=sys.stderr)
        return 2

    try:
        icons = read_package(verified_bytes(tarball))
        names = sorted({icon.name for icon in icons})
        sizes = sorted({icon.size for icon in icons})
        present = {icon.style for icon in icons}
        styles = [style for style in STYLE_ORDER if style in present]
        styles += sorted(present - set(STYLE_ORDER))
        found = {icon.variant for icon in icons if icon.variant}
        variants = sorted(v for v in found if v.isupper()) + sorted(
            v for v in found if not v.isupper()
        )
        icons.sort(key=sort_key(styles, variants))
        if len(icons) > 0xFFFF or len(names) > 0xFFFF:
            raise PackageError("the set outgrew 16-bit indices")
        if max(sizes) > 0xFFFF:
            raise PackageError("a size outgrew a u16")
        seen: dict[str, str] = {}
        for icon in icons:
            if icon.const_name in seen:
                raise PackageError(
                    f"{icon.upstream_path} and {seen[icon.const_name]} "
                    f"both become {icon.const_name}"
                )
            seen[icon.const_name] = icon.upstream_path
        rows, chunks, ends = pack(icons, names, sizes, styles, variants)
    except PackageError as error:
        print(error, file=sys.stderr)
        return 1

    ROWS_BIN.parent.mkdir(parents=True, exist_ok=True)
    ROWS_BIN.write_bytes(rows)
    CHUNKS_BIN.write_bytes(chunks)
    GENERATED_RS.write_text(
        render_rust(icons, names, sizes, styles, variants, ends), encoding="utf-8"
    )
    rustfmt = shutil.which("rustfmt")
    if rustfmt:
        subprocess.run([rustfmt, "--edition", "2024", str(GENERATED_RS)], check=True)
    else:
        print("rustfmt is not on the PATH: run it on src/generated.rs", file=sys.stderr)

    raw = sum(len(icon.data) for icon in icons)
    print(
        f"{len(icons)} icons, {len(names)} names, sizes {sizes}, styles {styles}, "
        f"{len(variants)} variants"
    )
    print(f"{raw} bytes of SVG packed into {len(chunks)} in {len(ends)} chunks")
    for path in (ROWS_BIN, CHUNKS_BIN, GENERATED_RS):
        print(f"wrote {path.relative_to(REPO_ROOT)}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
