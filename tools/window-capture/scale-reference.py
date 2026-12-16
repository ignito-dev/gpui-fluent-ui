#!/usr/bin/env python3
"""Compares controls in a capture of the spike with the Fluent UI React crops.

usage: scale-reference.py <captures-dir> <reference/captures> [sheet.png]

<captures-dir> is laid out as scale-report.py wants it; the light theme's X11
capture at each whole-number scale is compared with the reference crop at the
same device pixel ratio (the reference has 1x and 2x). For each control in
PAIRS it prints the stroke widths in device pixels, the corner radius each
image fits best, and how far apart the two top-left corners are pixel by
pixel. With a third argument it writes the corners, enlarged, side by side.

Only reference crops that sit on whole device pixels are used. The reference
page lays most buttons out at a fractional x, which blurs their vertical
edges in the crop; those would say nothing about the GPUI render.

Needs Pillow and NumPy.
"""
import os
import sys

import numpy as np
from PIL import Image, ImageDraw, ImageFont

from anchor import find_rule, rule_top

# name, the control's box in the spike at 1x (left, top, right, bottom), the
# reference case, and where the same box starts inside the reference crop.
PAIRS = [
    ("secondary button, small", (24, 103, 103, 127), "button__secondary__small__rest", (0, 0)),
    ("primary button, small", (24, 155, 88, 179), "button__primary__small__rest", (0, 0)),
    ("outline button, small", (24, 207, 88, 231), "button__outline__small__rest", (0, 0)),
    ("outline input, medium", (24, 458, 204, 490), "input__outline__medium__placeholder__rest", (0, 0)),
    ("checkbox, unchecked", (32, 561, 48, 577), "checkbox__unchecked__medium__label-after__rest", (8, 8)),
    ("checkbox, checked", (176, 561, 192, 577), "checkbox__checked__medium__label-after__rest", (8, 8)),
]
# The medium buttons' rest states sit at a fractional x on the reference
# page. Their top and bottom strokes are still whole pixels and are compared.
TOPS = [
    ("secondary button, medium", (115, 99, 214, 131), "button__secondary__medium__rest"),
    ("primary button, medium", (100, 151, 196, 183), "button__primary__medium__rest"),
]
# Logical pixels of the top-left corner to compare: this much, or a quarter
# of the box if that is less, which keeps a checkbox's glyph out of it.
CORNER = 8


def load(path):
    return np.asarray(Image.open(path).convert("RGB")).astype(np.int16)


def runs(line):
    change = np.flatnonzero(np.any(line[1:] != line[:-1], axis=1)) + 1
    starts = np.concatenate(([0], change))
    ends = np.concatenate((change, [len(line)]))
    return [(int(s), int(e - s), tuple(int(c) for c in line[s])) for s, e in zip(starts, ends)]


def stroke(line):
    """The runs a scan crosses, from outside a box to its inside colour."""
    found = runs(line)
    return [(n, "%02x%02x%02x" % c) for _, n, c in found[1:-1]], "%02x%02x%02x" % found[-1][2]


def describe(zone):
    return " ".join(f"{n}x{c}" for n, c in zone) or "none"


def ideal_corner(size, radius, width, background, line, fill, samples=8):
    """The top-left corner of a rounded, stroked box, box-filtered: size x size x 3."""
    at = (np.arange(size * samples) + 0.5) / samples
    x, y = np.meshgrid(at, at)

    def inside(inset, r):
        u, v = x - inset, y - inset
        return (u >= 0) & (v >= 0) & ((u >= r) | (v >= r) | ((u - r) ** 2 + (v - r) ** 2 <= r * r))

    outer = inside(0.0, radius)
    inner = inside(width, max(radius - width, 0.0))
    image = np.empty((size * samples, size * samples, 3))
    image[:] = background
    image[outer] = line
    image[inner] = fill
    return image.reshape(size, samples, size, samples, 3).mean(axis=(1, 3))


def radius(patch, width, background, line, fill):
    """The radius whose ideal corner is nearest the patch, and how near.

    Returns (radius in device pixels, root-mean-square distance from that
    ideal corner in levels of 255). The second says how the corner is
    anti-aliased: an exact box-filtered corner scores 0.
    """
    best = None
    for r in np.arange(0, patch.shape[0] + 0.001, 0.05):
        error = float(np.sqrt(((ideal_corner(patch.shape[0], r, width, background, line, fill) - patch) ** 2).mean()))
        if best is None or error < best[1]:
            best = (float(r), error)
    return best


def colour(text):
    return np.array([int(text[i : i + 2], 16) for i in (0, 2, 4)], dtype=float)


def main():
    if len(sys.argv) < 3:
        raise SystemExit(__doc__)
    root, reference = sys.argv[1], sys.argv[2]
    sheet_path = sys.argv[3] if len(sys.argv) > 3 else None
    tiles = []
    print("| control | scale | size, device px: GPUI / reference | top stroke: GPUI / reference | left stroke: GPUI / reference | radius, device px (and distance from an ideal corner of that radius): GPUI / reference | corner px that differ by more than 8 / 32 / 64, of all | largest |")
    print("| --- | --- | --- | --- | --- | --- | --- | --- |")
    for n in (1, 2):
        path = os.path.join(root, str(n), "x11-light.png")
        if not os.path.exists(path):
            continue
        screen = load(path)
        rx, ry, _ = find_rule(screen, n)
        ox, oy = rx - 24 * n, ry - rule_top(n)
        for name, (x0, y0, x1, y1), case, (ix, iy) in PAIRS:
            ours = screen[oy + (y0 - 5) * n : oy + y1 * n, ox + (x0 - 5) * n : ox + x1 * n]
            crop = load(os.path.join(reference, "light", f"{n}x", case + ".png"))
            # The reference crop has no margin, so it gets one of its page's white.
            theirs = np.full((crop.shape[0] + 5 * n, crop.shape[1] + 5 * n, 3), 255, dtype=np.int16)
            theirs[5 * n :, 5 * n :] = crop
            theirs = theirs[iy * n :, ix * n :]
            side = min(y1 - y0, x1 - x0)
            along = 5 * n + round(min(6, side * 0.3) * n)
            depth = (5 + min(5, side * 0.125)) * n
            depth = int(np.ceil(depth))
            cells = []
            for image in (ours, theirs):
                top = stroke(image[:depth, along])
                left = stroke(image[along, :depth])
                size = min(CORNER, side // 4) * n
                patch = image[5 * n : 5 * n + size, 5 * n : 5 * n + size]
                width = sum(length for length, _ in top[0])
                fill = colour(top[1])
                line = colour(top[0][0][1]) if top[0] else fill
                cells.append((top, left, radius(patch, width, image[0, 0].astype(float), line, fill), patch))
            delta = np.abs(cells[0][3] - cells[1][3]).max(axis=2)
            if name.startswith("checkbox"):
                their_size = f"{16 * n}x{16 * n}"
            else:
                their_size = f"{crop.shape[1]}x{crop.shape[0]}"
            print(
                f"| {name} | {n}x | {(x1 - x0) * n}x{(y1 - y0) * n} / {their_size} "
                f"| {describe(cells[0][0][0])} / {describe(cells[1][0][0])} "
                f"| {describe(cells[0][1][0])} / {describe(cells[1][1][0])} "
                f"| {cells[0][2][0]:.2f} ({cells[0][2][1]:.1f}) / {cells[1][2][0]:.2f} ({cells[1][2][1]:.1f}) "
                f"| {int((delta > 8).sum())} / {int((delta > 32).sum())} / {int((delta > 64).sum())}, of {delta.size} | {int(delta.max())} |"
            )
            if n == 2:
                tiles.append((name, cells[0][3], cells[1][3], delta))
        for name, (x0, y0, x1, y1), case in TOPS:
            ours = screen[oy + (y0 - 5) * n : oy + (y1 + 5) * n, ox + (x0 + 20) * n]
            crop = load(os.path.join(reference, "light", f"{n}x", case + ".png"))
            theirs = np.full((crop.shape[0] + 10 * n, 3), 255, dtype=np.int16)
            theirs[5 * n : 5 * n + crop.shape[0]] = crop[:, 20 * n]
            depth = 9 * n
            print(
                f"| {name}, top and bottom only | {n}x | height {(y1 - y0) * n} / {crop.shape[0]} "
                f"| {describe(stroke(ours[:depth])[0])} / {describe(stroke(theirs[:depth])[0])} "
                f"| bottom: {describe(stroke(ours[::-1][:depth])[0])} / {describe(stroke(theirs[::-1][:depth])[0])} | - | - | - |"
            )
    if sheet_path and tiles:
        pad, head = 12, 22
        size = 160
        sheet = Image.new("RGB", (pad + 3 * (size + pad), head + len(tiles) * (size + head + pad)), (245, 245, 245))
        draw = ImageDraw.Draw(sheet)
        font = ImageFont.load_default(size=13)
        for column, title in enumerate(("GPUI, 2x", "Fluent UI React, 2x", "difference")):
            draw.text((pad + column * (size + pad), 4), title, fill=(0, 0, 0), font=font)
        for row, (name, ours, theirs, delta) in enumerate(tiles):
            y = head + row * (size + head + pad)
            draw.text((pad, y), name, fill=(0, 0, 0), font=font)
            shade = np.clip(255 - delta * 4, 0, 255).astype(np.uint8)
            for column, patch in enumerate((ours.astype(np.uint8), theirs.astype(np.uint8), np.stack([shade] * 3, axis=2))):
                tile = Image.fromarray(patch).resize((size, size), Image.NEAREST)
                sheet.paste(tile, (pad + column * (size + pad), y + head))
        sheet.save(sheet_path, optimize=True)


main()
