#!/usr/bin/env python3
"""Measures captures of the spike at several display scales.

usage: scale-report.py <dir> [section ...]

<dir> holds one directory per scale, named by the scale, with capture.sh's
output in it under capture-all.sh's names:

    <dir>/1/x11-light.png  <dir>/1.5/sway-dark-dialog.png  <dir>/2/wayland-light.png ...

A scale of 1 has to be there; everything is measured against it. Sections, all
of them if none is named:

    window   the window's size and where the first rule sits, per capture
    edges    every edge of the controls in BOXES: device pixel, stroke width,
             and whether the stroke is one flat colour
    strokes  runs of device pixels across the strokes in PROFILES
    blur     straight runs in a colour 1x never draws: an edge that missed
             the pixel grid
    double   whole-number scales only: the capture against 1x enlarged, and
             against 1x after averaging back down, by region
    servers  one display server against another at the same scale
    text     how the first stem of some labels meets the pixel grid

Positions are device pixels from the window content's top-left corner. Needs
Pillow and NumPy.
"""
import os
import sys

import numpy as np
from PIL import Image

from anchor import WINDOW_H, WINDOW_W, find_rule, rule_top

# Control boxes at 1x, in logical pixels from the window's corner:
# left, top, right, bottom, the last two exclusive. The `edges` section checks
# these against the 1x capture before it uses them.
LIGHT_BOXES = {
    "secondary small": (24, 103, 103, 127),
    "secondary medium": (115, 99, 214, 131),
    "secondary large": (226, 95, 343, 135),
    "secondary disabled": (355, 99, 451, 131),
    "primary small": (24, 155, 88, 179),
    "primary medium": (100, 151, 196, 183),
    "primary large": (208, 147, 304, 187),
    "outline medium": (100, 203, 196, 235),
    "icon-only small": (24, 363, 48, 387),
    "icon-only medium": (60, 359, 92, 391),
    "icon-only large": (104, 355, 144, 395),
    "icon+label primary": (448, 359, 563, 391),
    "input outline": (24, 458, 204, 490),
    "input filled": (216, 458, 396, 490),
    "input disabled": (408, 458, 588, 490),
    "input invalid": (600, 458, 780, 490),
    "checkbox unchecked": (32, 561, 48, 577),
    "checkbox checked": (176, 561, 192, 577),
    "checkbox mixed": (303, 561, 319, 577),
    "open dialog": (24, 609, 132, 641),
    "focused": (144, 609, 240, 641),
    "dark": (252, 609, 348, 641),
    "light": (360, 609, 456, 641),
}
DIALOG_BOXES = {
    "dialog input": (225, 330, 775, 362),
    "dialog cancel": (575, 370, 671, 402),
    "dialog save": (679, 370, 775, 402),
}
BOXES = {"light": LIGHT_BOXES, "dark-dialog": DIALOG_BOXES}

# Scans across particular strokes: state, name, axis ("h" scans along x at a
# fixed y), the fixed coordinate, and the range scanned, all logical at 1x.
PROFILES = [
    ("light", "first section rule", "v", 500, 80, 93),
    ("light", "input section rule", "v", 500, 443, 456),
    ("light", "outline input, bottom edge", "v", 30, 483, 496),
    ("light", "outline input, left edge", "h", 463, 18, 31),
    ("light", "invalid input, bottom edge", "v", 606, 483, 496),
    ("light", "unchecked box, left edge", "h", 569, 26, 39),
    ("light", "unchecked box, top edge", "v", 40, 555, 568),
    ("light", "mixed box, across the middle", "h", 569, 299, 323),
    ("light", "mixed box, down the middle", "v", 311, 557, 581),
    ("light-focus-input", "focused input, bottom edge", "v", 30, 483, 496),
    ("light-focus-input", "focused input, left edge", "h", 463, 18, 31),
    ("light-focus-checkbox", "checkbox focus ring, left", "h", 569, 160, 174),
    ("light-focus-checkbox", "checkbox focus ring, top", "v", 172, 546, 560),
    ("light-focus-primary", "focused primary button, left edge", "h", 614, 18, 34),
    ("light-focus-primary", "focused primary button, top edge", "v", 30, 603, 619),
    ("high-contrast-focus-button", "focused button, high contrast, left edge", "h", 614, 137, 153),
    ("high-contrast-focus-button", "focused button, high contrast, top edge", "v", 150, 602, 618),
    ("high-contrast", "outline input, high contrast, bottom edge", "v", 30, 483, 496),
    ("high-contrast-dialog", "dialog border, high contrast, left edge", "h", 300, 190, 210),
    ("high-contrast-dialog", "dialog border, high contrast, bottom edge", "v", 500, 417, 437),
    ("dark-dialog", "dialog, left edge", "h", 300, 190, 210),
    ("dark-dialog", "dialog, top edge", "v", 500, 223, 243),
    ("dark-dialog", "dialog, bottom edge", "v", 500, 417, 437),
    ("dark-dialog", "dialog input, bottom edge", "v", 500, 355, 368),
]

# Horizontal bands of the window, in logical pixels, for reporting by region.
REGIONS = [
    ("title bar", 0, 32),
    ("Button heading and rule", 32, 91),
    ("secondary row", 91, 141),
    ("primary row", 141, 193),
    ("outline row", 193, 245),
    ("subtle row", 245, 297),
    ("transparent row", 297, 349),
    ("icon row", 349, 401),
    ("Input heading and rule", 401, 454),
    ("inputs", 454, 496),
    ("Checkbox heading and rule", 496, 549),
    ("checkboxes", 549, 597),
    ("bottom row", 597, 660),
]

# Labels whose first glyph starts with a vertical stem: state and the box to
# look in, logical at 1x.
STEMS = [
    ("Button heading (B)", (24, 52, 34, 80)),
    ("Input heading (I)", (24, 415, 30, 443)),
    ("Focused button (F)", (150, 613, 172, 637)),
    ("Dark button (D)", (270, 613, 292, 637)),
    ("Light button (L)", (378, 613, 400, 637)),
    ("Unchecked label (U)", (56, 557, 72, 581)),
]


def load(path):
    return np.asarray(Image.open(path).convert("RGB")).astype(np.int16)


def hexes(colour):
    return "%02x%02x%02x" % tuple(int(c) for c in colour)


class Capture:
    """One capture, cropped to the window's content."""

    def __init__(self, path, scale):
        self.path, self.scale = path, scale
        screen = load(path)
        self.rule = find_rule(screen, scale)
        self.origin = (self.rule[0] - round(24 * scale), self.rule[1] - rule_top(scale))
        self.w, self.h = round(WINDOW_W * scale), round(WINDOW_H * scale)
        x, y = self.origin
        self.screen = screen
        self.px = screen[y : y + self.h, x : x + self.w]


def captures(root):
    """{scale: {server: {state: path}}}"""
    found = {}
    for name in os.listdir(root):
        try:
            scale = float(name)
        except ValueError:
            continue
        for file in sorted(os.listdir(os.path.join(root, name))):
            if not file.endswith(".png"):
                continue
            server, state = file[:-4].split("-", 1)
            found.setdefault(scale, {}).setdefault(server, {})[state] = os.path.join(root, name, file)
    return dict(sorted(found.items()))


_cache = {}


def capture(found, scale, server, state):
    path = found.get(scale, {}).get(server, {}).get(state)
    if path is None:
        return None
    if path not in _cache:
        _cache[path] = Capture(path, scale)
    return _cache[path]


def label(scale):
    return f"{scale:g}x"


def runs(line):
    """[(start, length, colour)] for a line of pixels."""
    change = np.flatnonzero(np.any(line[1:] != line[:-1], axis=1)) + 1
    starts = np.concatenate(([0], change))
    ends = np.concatenate((change, [len(line)]))
    return [(int(s), int(e - s), tuple(int(c) for c in line[s])) for s, e in zip(starts, ends)]


# --- window ---------------------------------------------------------------


def section_window(found):
    print("## window\n")
    print("The white of the light theme's window, measured along a row under the title bar and")
    print("a column in the left padding. A client-side frame's hairline is not white, so it")
    print("takes its own width off each side.\n")
    print("| scale | server | screen | white starts at | white is | rule from there | rule |")
    print("| --- | --- | --- | --- | --- | --- | --- |")
    for scale, servers in found.items():
        for server, states in servers.items():
            cap = capture(found, scale, server, "light")
            if cap is None:
                continue
            screen = cap.screen
            # Where the window's white ends, along a row and a column that
            # cross nothing and are clear of a client-side frame's rounded
            # corners: under the title bar, and in the left padding.
            x, y = cap.origin
            cx, cy = x + round(10 * scale), y + round(40 * scale)
            column, row = screen[:, cx], screen[cy]
            white = np.array([255, 255, 255])
            top = bottom = cy
            while top > 0 and np.all(column[top - 1] == white):
                top -= 1
            while bottom < len(column) and np.all(column[bottom] == white):
                bottom += 1
            left = right = cx
            while left > 0 and np.all(row[left - 1] == white):
                left -= 1
            while right < len(row) and np.all(row[right] == white):
                right += 1
            rx, ry, rw = cap.rule
            thickness = 0
            while np.all(screen[ry + thickness, rx + rw // 2] == screen[ry, rx + rw // 2]):
                thickness += 1
            print(
                f"| {label(scale)} | {server} | {screen.shape[1]}x{screen.shape[0]} | {left},{top} "
                f"| {right - left}x{bottom - top} | {rx - left},{ry - top} | {rw}x{thickness} |"
            )
    print()


# --- edges ----------------------------------------------------------------


def edge(cap, box, side):
    """Where one side of a control's box is, and what is painted across it.

    Returns (position, [(length, colour)], outside, inside): the device
    coordinate of the box's edge, the runs between the outside colour and the
    inside colour (a stroke is one run; a blurred edge is more), and those
    two colours. None if the scan does not start and end in a flat colour.
    """
    s = cap.scale
    x0, y0, x1, y1 = box
    smaller = min(x1 - x0, y1 - y0)
    # Far enough along the side to be past its rounded corner, and no further
    # into the box than its padding, where the label or the glyph starts.
    inset = min(5.0, smaller * 0.2)
    outside, inside = 5, min(5.0, smaller * 0.125)
    near = side in ("left", "top")
    at = {"left": x0, "top": y0, "right": x1, "bottom": y1}[side]
    # The scan reaches a little further in than it reads, because at a
    # fractional scale the edge is not exactly where 1x times the scale says.
    slack = 3
    lo, hi = (at - outside, at + inside + slack) if near else (at - inside - slack, at + outside)
    a, b = int(lo * s), int(np.ceil(hi * s))
    if side in ("left", "right"):
        line = cap.px[round((y0 + inset) * s), a:b]
    else:
        line = cap.px[a:b, round((x0 + inset + 1) * s)]
    if not near:
        line = line[::-1]
    found = runs(line)
    if len(found) < 2 or found[0][1] < 2:
        return None
    # From the first pixel that is not the outside colour, as far into the
    # box as is clear of its content: the last run there is the inside
    # colour, and whatever comes before it is the stroke.
    first = found[1][0]
    depth = int(np.ceil(inside * s))
    within = runs(line[first : first + depth])
    position = a + first if near else b - first
    return position, [(n, c) for _, n, c in within[:-1]], found[0][2], within[-1][2]


def section_edges(found):
    print("## edges\n")
    print("Each cell: left,top widthxheight in device pixels; then the stroke on each side")
    print("(left/top/right/bottom) in device pixels, `-` for a side with no stroke.")
    print("`!` marks a side whose stroke is more than one flat colour, or not the colour it is at 1x.\n")
    sides = ("left", "top", "right", "bottom")
    for state, boxes in BOXES.items():
        reference = capture(found, 1.0, "x11", state)
        if reference is None:
            continue
        # The table has to describe the 1x capture, or nothing below means anything.
        for name, box in boxes.items():
            measured = [edge(reference, box, side) for side in sides]
            got = tuple(m[0] if m else None for m in measured)
            if got != box:
                print(f"BOXES is wrong for \"{name}\": the 1x capture has {got}, the table {box}")
        for server in sorted({sv for servers in found.values() for sv in servers}):
            scales = [sc for sc in found if capture(found, sc, server, state) is not None]
            if not scales:
                continue
            print(f"### {server}, {state}\n")
            print("| control | " + " | ".join(label(sc) for sc in scales) + " |")
            print("| --- |" + " --- |" * len(scales))
            notes = []
            for name, box in boxes.items():
                cells = []
                # The same server's 1x says what colour a stroke should be: the
                # pointer hovers different things under different servers.
                base = {side: edge(capture(found, 1.0, server, state) or reference, box, side) for side in sides}
                for sc in scales:
                    cap = capture(found, sc, server, state)
                    measured = {side: edge(cap, box, side) for side in sides}
                    if any(v is None for v in measured.values()):
                        cells.append("not measurable")
                        continue
                    pos = {k: v[0] for k, v in measured.items()}
                    strokes = []
                    for side in sides:
                        zone = measured[side][1]
                        width = sum(n for n, _ in zone)
                        flag = ""
                        expected = [c for _, c in base[side][1]] if base[side] else []
                        if len(zone) > 1 or [c for _, c in zone] != expected:
                            flag = "!"
                            notes.append(
                                f"- {name}, {side}, {label(sc)}: "
                                + (" ".join(f"{n}x{hexes(c)}" for n, c in zone) or "no stroke")
                                + f" between {hexes(measured[side][2])} and {hexes(measured[side][3])}"
                                + f" (1x: {' '.join(f'{n}x{hexes(c)}' for n, c in base[side][1]) or 'no stroke'})"
                            )
                        strokes.append((str(width) if width else "-") + flag)
                    cells.append(
                        f"{pos['left']},{pos['top']} {pos['right'] - pos['left']}x{pos['bottom'] - pos['top']}"
                        f" ({'/'.join(strokes)})"
                    )
                print(f"| {name} | " + " | ".join(cells) + " |")
            print()
            if notes:
                print("Flagged:\n")
                print("\n".join(notes))
                print()
            # At a whole-number scale every edge should be the 1x edge times the scale.
            for sc in scales:
                if sc == 1.0:
                    continue
                cap = capture(found, sc, server, state)
                off, total, worst = [], 0, 0.0
                for name, box in boxes.items():
                    for side, at in zip(sides, box):
                        measured = edge(cap, box, side)
                        if measured is None:
                            continue
                        total += 1
                        delta = measured[0] - at * sc
                        worst = max(worst, abs(delta))
                        if abs(delta) > 1e-6:
                            off.append((name, side, measured[0], at * sc))
                print(
                    f"{server} {label(sc)}: {total - len(off)} of {total} edges at exactly {sc:g} times "
                    f"their 1x position; the furthest is {worst:g} device px off."
                )
                if sc.is_integer():
                    for name, side, got, want in off:
                        print(f"  {name} {side}: {got}, expected {want:g}")
            print()


# --- strokes --------------------------------------------------------------


def profile(cap, axis, fixed, start, end):
    s = cap.scale
    a, b = int(start * s), int(np.ceil(end * s))
    f = round(fixed * s)
    line = cap.px[f, a:b] if axis == "h" else cap.px[a:b, f]
    found = runs(line)
    return a, found


def section_strokes(found):
    print("## strokes\n")
    print("Runs of device pixels along a scan across the stroke, between the flat colours")
    print("at each end: `position: length x colour`.\n")
    for state, name, axis, fixed, start, end in PROFILES:
        printed = False
        for scale, servers in found.items():
            for server in servers:
                cap = capture(found, scale, server, state)
                if cap is None:
                    continue
                if not printed:
                    along = "x" if axis == "h" else "y"
                    other = "y" if axis == "h" else "x"
                    print(f"**{name}** ({state}; {along} {start}..{end} at {other} {fixed}, logical)\n")
                    printed = True
                a, found_runs = profile(cap, axis, fixed, start, end)
                inner = found_runs[1:-1]
                text = ", ".join(f"{a + st}: {n}x{hexes(c)}" for st, n, c in inner) or "nothing"
                ends = f"[{hexes(found_runs[0][2])} .. {hexes(found_runs[-1][2])}]"
                print(f"- {label(scale)} {server}: {text} {ends}")
        if printed:
            print()


# --- blur -----------------------------------------------------------------


def straight_colours(px, shortest):
    """Colours that fill a straight run of at least `shortest` pixels."""
    colours = set()
    for image in (px, px.transpose(1, 0, 2)):
        same = np.all(image[:, 1:] == image[:, :-1], axis=2)
        for y in range(image.shape[0]):
            row = same[y]
            if not row.any():
                continue
            edges = np.flatnonzero(np.diff(np.concatenate(([0], row.view(np.int8), [0]))))
            for st, en in zip(edges[::2], edges[1::2]):
                if en - st + 1 >= shortest:
                    colours.add(tuple(int(c) for c in image[y, st]))
    return colours


def off_palette_runs(px, palette, shortest_h, shortest_v):
    """Straight runs of one colour, not in `palette`: (axis, fixed, start, length, colour)."""
    out = []
    for axis, image, shortest in (("h", px, shortest_h), ("v", px.transpose(1, 0, 2), shortest_v)):
        same = np.all(image[:, 1:] == image[:, :-1], axis=2)
        for y in range(image.shape[0]):
            row = same[y]
            if not row.any():
                continue
            edges = np.flatnonzero(np.diff(np.concatenate(([0], row.view(np.int8), [0]))))
            for st, en in zip(edges[::2], edges[1::2]):
                if en - st + 1 >= shortest:
                    colour = tuple(int(c) for c in image[y, st])
                    if colour not in palette:
                        out.append((axis, y, int(st), int(en - st + 1), colour))
    return out


def region_of(y, scale):
    for name, top, bottom in REGIONS:
        if top * scale <= y < bottom * scale:
            return name
    return "below"


def section_blur(found):
    print("## blur\n")
    print("Straight runs of a colour that the 1x capture of the same state never holds for 6")
    print("pixels in a line: at least 10 logical pixels long along x (`h`), 14 along y (`v`).")
    print("A stroke or an edge that lands between device pixels shows up as one. The stems of")
    print("letters do too, at any scale, which is why the vertical limit is above the tallest")
    print("letter on the page (12.1px); so a blurred vertical edge shorter than 14px is not")
    print("found here, and the checkbox's box is measured in `edges` instead.\n")
    for scale, servers in found.items():
        if scale == 1.0:
            continue
        for server, states in servers.items():
            for state in states:
                cap = capture(found, scale, server, state)
                base = capture(found, 1.0, server, state) or capture(found, 1.0, "x11", state)
                if base is None:
                    continue
                palette = straight_colours(base.px, 6)
                found_runs = off_palette_runs(cap.px, palette, int(10 * scale), int(14 * scale))
                print(f"**{label(scale)} {server} {state}**: {len(found_runs)} runs")
                # Neighbouring rows of the same thing print as one line.
                merged = []
                for axis, fixed, start, length, colour in sorted(found_runs, key=lambda r: (r[0], r[2], r[3], r[1])):
                    last = merged[-1] if merged else None
                    if last and last[0] == axis and last[2] == start and last[3] == length and fixed == last[1][-1] + 1:
                        last[1].append(fixed)
                        last[4].append(colour)
                    else:
                        merged.append([axis, [fixed], start, length, [colour]])
                for axis, fixeds, start, length, colours in merged[:40]:
                    where = f"{fixeds[0]}" if len(fixeds) == 1 else f"{fixeds[0]}..{fixeds[-1]}"
                    row = fixeds[0] if axis == "h" else start
                    shown = " ".join(hexes(c) for c in colours[:4]) + (" ..." if len(colours) > 4 else "")
                    print(
                        f"- {axis} at {where}, from {start}, {length} long, {shown}"
                        f" ({fixeds[0] / scale:.2f}, {start / scale:.2f} logical; {region_of(row, scale)})"
                    )
                if len(merged) > 40:
                    print(f"- and {len(merged) - 40} more")
                print()


# --- double ---------------------------------------------------------------


def long_runs(mask, shortest):
    """Straight runs of set pixels in a mask: (axis, fixed, start, length)."""
    out = []
    for axis, image in (("h", mask), ("v", mask.T)):
        for y in range(image.shape[0]):
            row = image[y]
            if not row.any():
                continue
            edges = np.flatnonzero(np.diff(np.concatenate(([0], row.view(np.int8), [0]))))
            for st, en in zip(edges[::2], edges[1::2]):
                if en - st >= shortest:
                    out.append((axis, y, int(st), int(en - st)))
    return out


def in_straight_run(px, shortest):
    """A mask of the pixels that lie in a straight run of `shortest` or more of one colour."""
    mask = np.zeros(px.shape[:2], dtype=bool)
    for image, out in ((px, mask), (px.transpose(1, 0, 2), mask.T)):
        same = np.all(image[:, 1:] == image[:, :-1], axis=2)
        for y in range(image.shape[0]):
            row = same[y]
            edges = np.flatnonzero(np.diff(np.concatenate(([0], row.view(np.int8), [0]))))
            for st, en in zip(edges[::2], edges[1::2]):
                if en - st + 1 >= shortest:
                    out[y, st : en + 1] = True
    return mask


def section_double(found):
    print("## double\n")
    for scale, servers in found.items():
        if scale == 1.0 or not scale.is_integer():
            continue
        n = int(scale)
        for server, states in servers.items():
            for state in states:
                cap = capture(found, scale, server, state)
                base = capture(found, 1.0, server, state)
                if base is None:
                    continue
                enlarged = base.px.repeat(n, axis=0).repeat(n, axis=1)
                up = np.abs(cap.px - enlarged).max(axis=2)
                averaged = cap.px.reshape(base.h, n, base.w, n, 3).mean(axis=(1, 3))
                down = np.abs(averaged - base.px).max(axis=2)
                print(f"**{label(scale)} {server} {state}** against its own 1x\n")
                print(f"| region | {label(scale)} px that differ from 1x enlarged | by more than 32 | 1x px that differ from {label(scale)} averaged down by more than 8 | by more than 32 | largest |")
                print("| --- | --- | --- | --- | --- | --- |")
                for name, top, bottom in REGIONS:
                    u = up[top * n : bottom * n]
                    d = down[top:bottom]
                    print(
                        f"| {name} | {int((u > 0).sum())} ({100 * (u > 0).mean():.2f}%) | {int((u > 32).sum())} "
                        f"| {int((d > 8).sum())} ({100 * (d > 8).mean():.2f}%) | {int((d > 32).sum())} | {d.max():.0f} |"
                    )
                u, d = up, down
                print(
                    f"| whole window | {int((u > 0).sum())} ({100 * (u > 0).mean():.2f}%) | {int((u > 32).sum())} "
                    f"| {int((d > 8).sum())} ({100 * (d > 8).mean():.2f}%) | {int((d > 32).sum())} | {d.max():.0f} |"
                )
                # Fills and strokes, as opposed to glyphs, icons and corners:
                # the 1x pixels in a straight run of one colour longer than
                # any letter's stem. Each should be one flat block at this scale.
                structure = in_straight_run(base.px, 14)
                worst = up.reshape(base.h, n, base.w, n).max(axis=(1, 3))
                broken = structure & (worst > 8)
                print(
                    f"\nOf the {int(structure.sum())} 1x pixels in a straight run of 14 or more of one colour"
                    f" ({100 * structure.mean():.1f}% of the window), {int(broken.sum())} are not a flat"
                    f" {n}x{n} block of that colour at {label(scale)}."
                )
                ys, xs = np.nonzero(broken)
                groups = {}
                for y, x in zip(ys, xs):
                    groups.setdefault((region_of(y, 1), int(x) // 20 * 20), []).append((int(x), int(y)))
                for (region, _), points in sorted(groups.items(), key=lambda g: -len(g[1]))[:12]:
                    xs_, ys_ = [p[0] for p in points], [p[1] for p in points]
                    print(f"- {region}: {len(points)} px, x {min(xs_)}..{max(xs_)}, y {min(ys_)}..{max(ys_)} (logical)")
                # A displaced edge or a stroke of the wrong width differs from
                # the enlarged 1x along its whole length; glyphs and corners
                # differ in short pieces.
                straight = long_runs(up > 32, 14 * n)
                print(f"\nStraight runs of at least {14 * n} pixels that differ from 1x enlarged by more than 32: {len(straight)}")
                for axis, fixed, start, length in straight[:30]:
                    row = fixed if axis == "h" else start
                    print(
                        f"- {axis} at {fixed}, from {start}, {length} long"
                        f" ({fixed / n:g}, {start / n:g} logical; {region_of(row, scale)})"
                    )
                print()


# --- servers --------------------------------------------------------------


def section_servers(found):
    print("## servers\n")
    print("| scale | state | servers | px that differ | by more than 8 | by more than 32 | by more than 96 | where the >32 are |")
    print("| --- | --- | --- | --- | --- | --- | --- | --- |")
    for scale, servers in found.items():
        names = sorted(servers)
        for i, a in enumerate(names):
            for b in names[i + 1 :]:
                for state in servers[a]:
                    ca, cb = capture(found, scale, a, state), capture(found, scale, b, state)
                    if cb is None:
                        continue
                    diff = np.abs(ca.px - cb.px).max(axis=2)
                    where = []
                    for name, top, bottom in REGIONS:
                        count = int((diff[int(top * scale) : int(bottom * scale)] > 32).sum())
                        if count:
                            where.append(f"{name} {count}")
                    print(
                        f"| {label(scale)} | {state} | {a} / {b} | {int((diff > 0).sum())} ({100 * (diff > 0).mean():.2f}%) "
                        f"| {int((diff > 8).sum())} | {int((diff > 32).sum())} | {int((diff > 96).sum())} | {', '.join(where) or '-'} |"
                    )
    print()


# --- text -----------------------------------------------------------------


def stem(cap, box):
    """The coverage of a label's first vertical stem, top to bottom.

    Returns (column, first row, [coverage]) where coverage is each pixel's
    share of the darkest pixel in that column.
    """
    s = cap.scale
    x0, y0, x1, y1 = box
    a, b = int(x0 * s), int(np.ceil(x1 * s))
    top, bottom = int(y0 * s), int(np.ceil(y1 * s))
    area = cap.px[top:bottom, a:b]
    background = area[0, 0]
    ink = np.abs(area - background).max(axis=2).astype(float)
    sums = ink.sum(axis=0)
    if sums.max() == 0:
        return None
    # The first column that is mostly ink is in the first stem; its darkest
    # neighbour is the stem's solid column.
    first = int(np.argmax(sums > 0.6 * sums.max()))
    column = first + int(np.argmax(sums[first : first + max(2, int(2 * s))]))
    values = ink[:, column] / ink[:, column].max()
    rows = np.flatnonzero(values > 0.02)
    return a + column, top + int(rows[0]), [float(v) for v in values[rows[0] : rows[-1] + 1]]


def section_text(found):
    print("## text\n")
    print("The first vertical stem of a label, down its darkest column: the row it starts")
    print("on, how many rows it covers, and how much of the first and last row is inked")
    print("(1.00 is a whole pixel: the stem ends on a device-pixel boundary).\n")
    print("| label | scale | server | column | first row | rows | first row inked | last row inked |")
    print("| --- | --- | --- | --- | --- | --- | --- | --- |")
    for name, box in STEMS:
        for scale, servers in found.items():
            for server in servers:
                cap = capture(found, scale, server, "light")
                if cap is None:
                    continue
                measured = stem(cap, box)
                if measured is None:
                    continue
                column, row, values = measured
                print(
                    f"| {name} | {label(scale)} | {server} | {column} ({column / scale:.2f}) | {row} ({row / scale:.2f}) "
                    f"| {len(values)} | {values[0]:.2f} | {values[-1]:.2f} |"
                )
    print()


SECTIONS = {
    "window": section_window,
    "edges": section_edges,
    "strokes": section_strokes,
    "blur": section_blur,
    "double": section_double,
    "servers": section_servers,
    "text": section_text,
}

if __name__ == "__main__":
    if len(sys.argv) < 2:
        raise SystemExit(__doc__)
    found = captures(sys.argv[1])
    if 1.0 not in found:
        raise SystemExit(f"{sys.argv[1]} has no directory named 1: there is nothing to measure against")
    for name in sys.argv[2:] or SECTIONS:
        if name not in SECTIONS:
            raise SystemExit(f"unknown section \"{name}\": use {', '.join(SECTIONS)}")
        SECTIONS[name](found)
