"""Finds the spike window in a screen capture.

The window can sit anywhere on the screen and each platform puts it somewhere
else, so the captures are lined up on something inside it: the first section
rule, a one-pixel line that starts 24px in and 86px down from the window's
corner.

At a display scale other than 1 the rule is longer and may be thicker, and it
is still where the window is found. Its distance from the window's left edge
is 24px times the scale at every scale. Its distance from the top is not
quite 86px times the scale at a fractional one, because every length above it
is rounded to device pixels separately; `rule_top` has the measured values.
"""
import numpy as np

# The rule's offset from the window's top-left corner, and the window's size,
# in logical pixels.
RULE_X, RULE_Y = 24, 86
WINDOW_W, WINDOW_H = 1000, 660

# Device pixels from the window's top edge to the rule's first row, measured
# on X11 captures of the light theme, where the window's edge can be seen
# against the black root window. scale-report.py prints the same figure.
_RULE_TOP = {1.25: 107, 1.5: 129}


def rule_top(scale):
    """Device pixels from the window's top edge to the first section rule."""
    if float(scale).is_integer():
        return RULE_Y * int(scale)
    try:
        return _RULE_TOP[float(scale)]
    except KeyError:
        raise SystemExit(f"no rule offset is recorded for scale {scale}: measure it and add it to anchor.py")


def window_origin(pixels, scale=1):
    """Returns (x, y) of the window content's top-left corner, in device pixels."""
    rule_x, rule_y, _ = find_rule(pixels, scale)
    return rule_x - round(RULE_X * scale), rule_y - rule_top(scale)


def find_rule(pixels, scale=1):
    """Returns (x, y, width) of the first section rule in an int16 RGB array.

    `y` is the rule's first row; at a scale of 2 or more it has others.
    """
    height, width, _ = pixels.shape
    shortest = int(600 * scale)
    # Far enough to clear the rule's own thickness.
    reach = int(np.ceil(3 * scale))
    for y in range(reach, height - reach):
        row = pixels[y]
        change = np.any(row[1:] != row[:-1], axis=1)
        idx = np.flatnonzero(change)
        starts = np.concatenate(([0], idx + 1))
        ends = np.concatenate((idx + 1, [width]))
        lengths = ends - starts
        k = int(np.argmax(lengths))
        if shortest <= lengths[k] < width - 10:
            mid = starts[k] + lengths[k] // 2
            above, below = pixels[y - reach, mid], pixels[y + reach, mid]
            # A rule is a line inside one background; a window edge is not.
            if np.any(np.abs(row[mid] - above) > 6) and np.all(np.abs(above - below) <= 2):
                return int(starts[k]), y, int(lengths[k])
    raise SystemExit("no section rule found: is this a capture of the spike?")
