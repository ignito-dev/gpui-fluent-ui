# window-capture

Captures a real window of a built binary on X11 and on Wayland, on a machine
with no display. It is how the Linux half of the cross-platform comparison is
run, locally and in CI.

```sh
# Once, for Wayland, if Weston is not installed. Unpacks Debian's or Ubuntu's
# Weston into a directory; needs no root. With `weston` on PATH, skip this.
export WESTON_ROOT=$(tools/window-capture/fetch-weston.sh ~/.cache/fluent-weston)

cargo build -p gpui-fluent-ui --example spike

tools/window-capture/capture.sh x11     out/x11.png     target/debug/examples/spike
tools/window-capture/capture.sh wayland out/wayland.png target/debug/examples/spike \
    SPIKE_THEME=dark SPIKE_DIALOG=1
```

Anything after the binary is a `VAR=value` passed to it, or one of the
options below.

## Clicking before the capture

```sh
CAPTURE_CLICK="480,277 1297,328" CAPTURE_PARK="702,750" \
    tools/window-capture/capture.sh x11 out/planner.png target/debug/planner \
    PLANNER_DATA_FILE=/some/scratch/workspace.json
```

`CAPTURE_CLICK` is a list of `x,y` points of the screen in logical pixels.
After the first paint each is clicked in turn with the left button, with
`CAPTURE_SETTLE` seconds (4 by default) after each. `CAPTURE_PARK` then moves
the pointer somewhere nothing reacts to it, so that no control is drawn
hovered. The clicks go to the X screen through XTEST (`click.py`, which needs
libXtst and nothing else), so they reach an X client directly and a Wayland
client through its nested compositor's seat. A window sits at a different
place under each: on a 1400 by 900 screen a 1280 by 800 window's corner is at
62,50 on X11 and at 43,66 under Weston.

## Display scale

```sh
tools/window-capture/capture.sh x11     out/x11-2x.png   target/debug/examples/spike --scale 2
tools/window-capture/capture.sh x11     out/x11-125.png  target/debug/examples/spike --scale 1.25 --scale-via xft
tools/window-capture/capture.sh wayland out/weston-2x.png target/debug/examples/spike --scale 2

# Once, for the sway and labwc modes, if they are not installed.
export WLROOTS_ROOT=$(tools/window-capture/fetch-wlroots.sh ~/.cache/fluent-wlroots)
tools/window-capture/capture.sh sway    out/sway-15.png  target/debug/examples/spike --scale 1.5
```

`--scale N` makes the screen 1400N×900N device pixels, which is 1400×900
logical ones at that scale, and tells the display server or the application
about it:

| Mode | How the scale reaches GPUI | Fractional |
| --- | --- | --- |
| `x11` | `--scale-via env` (the default) sets `GPUI_X11_SCALE_FACTOR`. `--scale-via xft` sets the `Xft.dpi` resource to 96N instead, which is what a desktop session does. Both give the same pixels. | Yes |
| `wayland` | Weston's `--scale`, which becomes the output's scale. | No. Weston 14 takes whole numbers only (`--scale=1.5` is "unhandled option", and `scale=1.5` in `weston.ini` is read as 1) and does not have `wp_fractional_scale_manager_v1`. |
| `sway`, `labwc` | The output's scale, which the compositor sends through `wp_fractional_scale_v1`. | Yes |

GPUI's X11 client has a third source, the RandR monitor's physical size. It
cannot be driven here: Xvfb's RandR monitor reports 96 dots per inch whatever
`-dpi` it is started with.

`capture-all.sh <binary> <out-dir> --scale N` captures every state at that
scale; `CAPTURE_SERVERS="x11 sway"` picks the modes.

`scale-report.py <dir>` measures a directory of such captures, one
subdirectory per scale (`1/`, `1.25/`, `1.5/`, `2/`), against the 1x ones:
the device pixel of every control edge, stroke widths, edges that missed the
pixel grid, the 2x capture against 1x pixel by pixel, and one display server
against another. `scale-reference.py <dir> reference/captures` compares the
corners and strokes of a few controls with the Fluent UI React crops at the
same device pixel ratio.

`wl-globals.py` lists the globals a running compositor advertises, which is
how to find out what it can do without reading its source:

```sh
XDG_RUNTIME_DIR=... WAYLAND_DISPLAY=... tools/window-capture/wl-globals.py wp_fractional_scale_manager_v1
```

`capture-all.sh <binary> <out-dir>` captures the comparison states — each
theme, the dialog, each control with keyboard focus — on whatever platform it
is run on, under the same file names everywhere. On Linux it runs each state
under both display servers. On macOS and Windows it opens the binary on the
desktop session and grabs the screen (`screencapture`, and `grab-screen.ps1`),
which is what the CI workflow does. It parks the pointer off the window first.
Use a clean desktop and inspect the whole capture for private information
before sharing it.

## Comparing captures

`sheet.py` and `compare.py` need Python with Pillow and NumPy. Both find the
window in a capture by its first section rule, so the window may be anywhere
on the screen; they work on captures of the spike example, at a scale of 1.

```sh
# The same state from each platform, side by side.
tools/window-capture/sheet.py sheet.png "Linux (X11)=x11-light.png" "macOS=mac/light.png"

# How many pixels differ, and where; optionally both regions and their difference.
tools/window-capture/compare.py x11-light.png mac/light.png diff.png
```

CI uploads each platform's captures as the `captures-<os>` artifact:
`gh run download <run> --dir captures`.

## What each mode runs

| Mode | Display server | Window frame |
| --- | --- | --- |
| `x11` | Xvfb, no window manager | None. The window is its content and nothing else. |
| `wayland` | Weston nested in Xvfb through Weston's X11 backend | Client-side. Weston offers no server-side decorations, so the application draws its own shadow, corners and resize edges. |
| `sway` | sway nested in Xvfb through wlroots' X11 backend, every window floating | None. sway offers server-side decorations, GPUI asks for them unless the application says otherwise, and the script sets sway to draw none. |
| `labwc` | labwc nested in Xvfb the same way | Server-side: labwc's own title bar and border, as under KDE. |

Weston is nested rather than run with its headless backend because the
headless backend provides no seat, and GPUI will not start without one.

Every mode needs `Xvfb`, `ffmpeg` and a Vulkan driver (`mesa-vulkan-drivers`
gives the software one). Every mode grabs the whole screen, 1400×900 at a
scale of 1.

## Things that will mislead you

- **The pointer is there.** It sits in the middle of the screen and hovers
  whatever is under it; the capture only hides its image on X11, and Weston
  draws it. Keep the thing being compared away from the centre, or expect its
  hover state. With the dialog open the dialog's input is under it, and is
  captured hovered on X11 and Weston. Under sway and labwc the pointer does
  not enter the window until it moves, so nothing is hovered.
- **sway has no minimise.** It says so, and the title bar leaves the button
  out; every other pixel of the window is the same as on X11.
- **The two captures are offset.** The Wayland window carries a 20px shadow
  margin and Weston places it differently, so compare crops of the content,
  not whole screens.
- **Software rendering is slow to start.** `CAPTURE_WAIT` (default 8 seconds)
  is how long the script waits for the first paint. A blank capture usually
  means it was too short.
- **Wayland socket paths are limited to 108 bytes.** The script makes its
  runtime directory under `/run/user/<uid>` for that reason.

## Environment

| Variable | Meaning |
| --- | --- |
| `WESTON_ROOT` | The directory `fetch-weston.sh` printed. Wayland mode only. Unset, the `weston` on `PATH` is used. |
| `WLROOTS_ROOT` | The directory `fetch-wlroots.sh` printed. The sway and labwc modes. Unset, the `sway`, `labwc` and `wlr-randr` on `PATH` are used. |
| `CAPTURE_SERVERS` | `capture-all.sh` only: the modes to run on Linux. Default `x11 wayland`. |
| `CAPTURE_WAIT` | Seconds to wait before grabbing. Default 8. |
| `CAPTURE_DISPLAY` | X display number to use. Default 94. Change it to run two captures at once. |
