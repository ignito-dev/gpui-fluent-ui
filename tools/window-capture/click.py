#!/usr/bin/env python3
"""Clicks the left button at a point of an X screen, through XTEST.

    click.py <display> <x> <y> [move]

`x` and `y` are device pixels of the X screen. With `move` the pointer goes
there and nothing is pressed. capture.sh calls this for
`CAPTURE_CLICK`; a nested Wayland compositor's output is an X window filling
the screen, so the same click reaches a Wayland client through its
compositor's seat.

Needs libX11 and libXtst, and nothing from Python beyond the standard
library.
"""

import ctypes
import ctypes.util
import sys
import time


def main() -> int:
    if len(sys.argv) not in (4, 5) or sys.argv[4:] not in ([], ["move"]):
        print(__doc__, file=sys.stderr)
        return 2
    display_name = sys.argv[1].encode()
    x, y = int(sys.argv[2]), int(sys.argv[3])

    x11 = ctypes.CDLL(ctypes.util.find_library("X11") or "libX11.so.6")
    xtst = ctypes.CDLL(ctypes.util.find_library("Xtst") or "libXtst.so.6")
    x11.XOpenDisplay.restype = ctypes.c_void_p
    x11.XOpenDisplay.argtypes = [ctypes.c_char_p]
    for function in (x11.XFlush, x11.XCloseDisplay):
        function.argtypes = [ctypes.c_void_p]
    xtst.XTestFakeMotionEvent.argtypes = [
        ctypes.c_void_p,
        ctypes.c_int,
        ctypes.c_int,
        ctypes.c_int,
        ctypes.c_ulong,
    ]
    xtst.XTestFakeButtonEvent.argtypes = [
        ctypes.c_void_p,
        ctypes.c_uint,
        ctypes.c_int,
        ctypes.c_ulong,
    ]

    display = x11.XOpenDisplay(display_name)
    if not display:
        print(f"click.py: cannot open display {sys.argv[1]}", file=sys.stderr)
        return 1
    # Move in two steps: a client that tracks hover wants to see the pointer
    # arrive before the button goes down.
    xtst.XTestFakeMotionEvent(display, 0, x - 1, y - 1, 0)
    x11.XFlush(display)
    time.sleep(0.2)
    xtst.XTestFakeMotionEvent(display, 0, x, y, 0)
    x11.XFlush(display)
    time.sleep(0.3)
    if len(sys.argv) == 4:
        xtst.XTestFakeButtonEvent(display, 1, 1, 0)
        x11.XFlush(display)
        time.sleep(0.1)
        xtst.XTestFakeButtonEvent(display, 1, 0, 0)
        x11.XFlush(display)
        time.sleep(0.1)
    x11.XCloseDisplay(display)
    return 0


if __name__ == "__main__":
    sys.exit(main())
