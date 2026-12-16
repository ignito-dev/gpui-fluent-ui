#!/usr/bin/env python3
"""Compares the body of the spike window between two screen captures.

usage: compare.py <a.png> <b.png> [diff.png]

Prints how many pixels differ, at several thresholds, over the region below
the title bar (which differs between platforms by design), and where the
strong differences are. With a third argument it writes both regions and
their difference, stacked. Needs Pillow and NumPy.
"""
import sys

import numpy as np
from PIL import Image

from anchor import find_rule

# From 30px above the first rule (the first heading) to the last row of
# controls, in logical pixels, and the rule's own length in them. A capture
# at a display scale of 2 has a rule twice as long, and the region scales
# with it.
TOP, HEIGHT, RULE = 30, 560, 952

if len(sys.argv) < 3:
    raise SystemExit(__doc__)


def load(path):
    return np.asarray(Image.open(path).convert("RGB")).astype(np.int16)


a, b = load(sys.argv[1]), load(sys.argv[2])
ax, ay, aw = find_rule(a)
bx, by, bw = find_rule(b)
width = min(aw, bw)
scale = max(1, round(width / RULE))
TOP, HEIGHT = TOP * scale, HEIGHT * scale
region_a = a[ay - TOP : ay - TOP + HEIGHT, ax : ax + width]
region_b = b[by - TOP : by - TOP + HEIGHT, bx : bx + width]
height = min(region_a.shape[0], region_b.shape[0])
region_a, region_b = region_a[:height], region_b[:height]
difference = np.abs(region_a - region_b).max(axis=2)

print(f"rule width {aw} and {bw}; compared {width}x{height}")
for threshold in (0, 8, 32, 96):
    count = int((difference > threshold).sum())
    print(f"  differing by more than {threshold:>2} of 255: {count:>7} px ({100 * count / difference.size:.2f}%)")
ys, xs = np.nonzero(difference > 96)
bands = {}
for y, x in zip(ys, xs):
    bands.setdefault(int(y) // 40, []).append(int(x))
for band, columns in sorted(bands.items()):
    print(f"  y {band * 40 - TOP:>4}..{band * 40 - TOP + 39:<4} {len(columns):>5} px, x {min(columns)}..{max(columns)}")

if len(sys.argv) > 3:
    shade = np.clip(255 - difference * 4, 0, 255).astype(np.uint8)
    stacked = np.concatenate(
        [region_a.astype(np.uint8), region_b.astype(np.uint8), np.stack([shade] * 3, axis=2)],
        axis=0,
    )
    Image.fromarray(stacked).save(sys.argv[3])
