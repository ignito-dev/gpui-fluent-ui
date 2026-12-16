#!/usr/bin/env python3
"""Lays the same state from each platform's capture side by side.

usage: sheet.py <out.png> <label>=<capture.png>...

Each capture is cropped to the spike window, two to a row, under its label.
Needs Pillow and NumPy.
"""
import sys

import numpy as np
from PIL import Image, ImageDraw, ImageFont

from anchor import RULE_X, RULE_Y, WINDOW_H, WINDOW_W, find_rule

PAD, LABEL, COLUMNS = 16, 28, 2

if len(sys.argv) < 3:
    raise SystemExit(__doc__)
items = [arg.split("=", 1) for arg in sys.argv[2:]]
rows = (len(items) + COLUMNS - 1) // COLUMNS
sheet = Image.new(
    "RGB",
    (COLUMNS * (WINDOW_W + PAD) + PAD, rows * (WINDOW_H + LABEL + PAD) + PAD),
    (64, 64, 64),
)
draw = ImageDraw.Draw(sheet)
font = ImageFont.load_default(size=18)
for i, (label, path) in enumerate(items):
    capture = Image.open(path).convert("RGB")
    rule_x, rule_y, _ = find_rule(np.asarray(capture).astype(np.int16))
    left, top = rule_x - RULE_X, rule_y - RULE_Y
    window = capture.crop((left, top, left + WINDOW_W, top + WINDOW_H))
    x = PAD + (i % COLUMNS) * (WINDOW_W + PAD)
    y = PAD + (i // COLUMNS) * (WINDOW_H + LABEL + PAD)
    draw.text((x, y), label, fill=(255, 255, 255), font=font)
    sheet.paste(window, (x, y + LABEL))
sheet.save(sys.argv[1])
