#!/usr/bin/env bash
# Captures a real window of a built binary on X11 or on Wayland, headlessly.
#
#   tools/window-capture/capture.sh x11     <out.png> <binary> [option|VAR=value ...]
#   tools/window-capture/capture.sh wayland <out.png> <binary> [option|VAR=value ...]
#   tools/window-capture/capture.sh sway    <out.png> <binary> [option|VAR=value ...]
#   tools/window-capture/capture.sh labwc   <out.png> <binary> [option|VAR=value ...]
#
# x11 runs the binary under Xvfb. wayland runs it under Weston nested in Xvfb,
# which is a real Wayland compositor with a real seat, and one that offers no
# server-side decorations, so it exercises the client-side frame. sway and
# labwc run it under those compositors nested in Xvfb. Both scale
# fractionally and both decorate a window themselves when it asks them to:
# sway is set to draw nothing, so the window floats bare, and labwc draws its
# title bar and border, as KDE would. All grab the whole screen, 1400x900
# logical pixels; the pointer is hidden but it is there, in the middle of the
# screen, and it hovers whatever is under it.
#
# Options, anywhere after the binary:
#   --scale N        the display scale (default 1). The screen grows to
#                    1400N x 900N device pixels and so does the capture.
#                    x11, sway and labwc take any positive number. wayland
#                    takes a whole number: Weston 14 has no fractional
#                    scaling (see the README).
#   --scale-via HOW  x11 only: which of the things GPUI reads carries the
#                    scale. `env` (the default) sets GPUI_X11_SCALE_FACTOR;
#                    `xft` sets the Xft.dpi resource to 96N, which is what a
#                    desktop session does.
#
# Environment:
#   WESTON_ROOT   the directory fetch-weston.sh printed (wayland only); unset,
#                 the `weston` on PATH is used
#   WLROOTS_ROOT  the directory fetch-wlroots.sh printed (sway and labwc);
#                 unset, the `sway`, `labwc` and `wlr-randr` on PATH are used
#   CAPTURE_WAIT  seconds to wait for the first paint (default 8; a software
#                 Vulkan device is slow to start)
#   CAPTURE_DISPLAY  X display number to use (default 94)
#   CAPTURE_CLICK  "x,y" in logical pixels of the screen: after the first
#                 paint, click the left button there, then wait
#                 CAPTURE_SETTLE seconds (default 4) before the grab. A list
#                 "x,y x,y" clicks each in turn with the same wait between.
#   CAPTURE_PARK  "x,y" in logical pixels of the screen: after the clicks,
#                 move the pointer there, so that nothing is drawn hovered.
set -uo pipefail

mode="${1:?usage: capture.sh x11|wayland|sway|labwc <out.png> <binary> [--scale N] [--scale-via env|xft] [VAR=value ...]}"
out="${2:?missing output path}"
bin="${3:?missing binary}"
shift 3

scale=1
scale_via=env
vars=()
while [ $# -gt 0 ]; do
  case "$1" in
    --scale) scale="${2:?--scale needs a number}"; shift 2 ;;
    --scale=*) scale="${1#*=}"; shift ;;
    --scale-via) scale_via="${2:?--scale-via needs env or xft}"; shift 2 ;;
    --scale-via=*) scale_via="${1#*=}"; shift ;;
    --*) echo "unknown option \"$1\"" >&2; exit 2 ;;
    *) vars+=("$1"); shift ;;
  esac
done
if ! awk -v s="$scale" 'BEGIN { exit !(s ~ /^[0-9]+(\.[0-9]+)?$/ && s + 0 > 0) }'; then
  echo "--scale wants a positive number, not \"$scale\"" >&2
  exit 2
fi

wait_s="${CAPTURE_WAIT:-8}"
display=":${CAPTURE_DISPLAY:-94}"
# The screen in logical pixels, and in the device pixels Xvfb has to provide.
logical_w=1400
logical_h=900
device_w=$(awk -v n="$logical_w" -v s="$scale" 'BEGIN { v = n * s; printf "%d", (v == int(v)) ? v : int(v) + 1 }')
device_h=$(awk -v n="$logical_h" -v s="$scale" 'BEGIN { v = n * s; printf "%d", (v == int(v)) ? v : int(v) + 1 }')
size="${device_w}x${device_h}"
dpi=$(awk -v s="$scale" 'BEGIN { printf "%d", 96 * s + 0.5 }')
pids=()
cleanup() {
  for pid in "${pids[@]}"; do kill "$pid" 2>/dev/null; done
  for pid in "${pids[@]}"; do wait "$pid" 2>/dev/null; done
  [ -n "${runtime:-}" ] && rm -rf "$runtime"
  [ -n "${resources:-}" ] && rm -f "$resources"
}
trap cleanup EXIT

scale_env=()
case "$mode" in
  x11)
    # GPUI's X11 client (get_scale_factor in gpui_linux's x11/client.rs) takes
    # the first of: GPUI_X11_SCALE_FACTOR, a number or `randr`; the Xft.dpi
    # resource over 96; the RandR monitor's pixels per millimetre, in twelfths.
    # It reads them once, when the application starts. An empty variable
    # counts as unset, which keeps one from the caller's environment out.
    # The RandR route cannot be driven here: Xvfb's monitor reports 96 dots
    # per inch whatever `-dpi` it was started with.
    case "$scale_via" in
      env)
        scale_env=("GPUI_X11_SCALE_FACTOR=$scale")
        ;;
      xft)
        # No xrdb is needed: with no RESOURCE_MANAGER property on the root
        # window the resource database is read from the file XENVIRONMENT
        # names (and from ~/.Xresources, which is the caller's to mind).
        resources=$(mktemp)
        echo "Xft.dpi: $dpi" >"$resources"
        scale_env=("GPUI_X11_SCALE_FACTOR=" "XENVIRONMENT=$resources")
        ;;
      *)
        echo "unknown --scale-via \"$scale_via\": use env or xft" >&2
        exit 2
        ;;
    esac
    ;;
  wayland)
    case "$scale" in
      *.*)
        echo "wayland: Weston takes a whole-number scale, not $scale," \
          "and has no fractional-scale protocol. Use the sway or labwc mode." >&2
        exit 2
        ;;
    esac
    ;;
  sway | labwc) ;;
  *)
    echo "unknown mode \"$mode\": use x11, wayland, sway or labwc" >&2
    exit 2
    ;;
esac

# A Unix socket path is limited to 108 bytes, so a compositor's runtime
# directory has to be short. The user's own runtime directory is; a machine
# with no login session (a CI runner) has none, and /tmp is short too.
make_runtime() {
  local parent="${XDG_RUNTIME_DIR:-/run/user/$(id -u)}"
  [ -d "$parent" ] && [ -w "$parent" ] || parent=/tmp
  runtime=$(mktemp -d -p "$parent" fluent-wl.XXXX)
  chmod 700 "$runtime"
}

Xvfb "$display" -screen 0 "${size}x24" >/dev/null 2>&1 &
pids+=($!)
sleep 2

case "$mode" in
  x11)
    env "${vars[@]}" "${scale_env[@]}" DISPLAY="$display" WAYLAND_DISPLAY= "$bin" >"${out%.png}.log" 2>&1 &
    pids+=($!)
    ;;
  wayland)
    make_runtime
    config="$runtime/weston.ini"
    weston_env=()
    if [ -n "${WESTON_ROOT:-}" ]; then
      # A Weston unpacked by fetch-weston.sh: it has to be told where its own
      # libraries, modules and shell client are.
      root="$WESTON_ROOT"
      lib="$root/usr/lib/x86_64-linux-gnu"
      modules=$(echo "$lib"/libweston-*/x11-backend.so)
      weston="$root/usr/bin/weston"
      shell_client="client=$root/usr/libexec/weston-desktop-shell"
      weston_env=(
        "LD_LIBRARY_PATH=$lib:$lib/weston"
        "WESTON_MODULE_MAP=x11-backend.so=$modules;desktop-shell.so=$lib/weston/desktop-shell.so"
      )
    elif weston=$(command -v weston); then
      shell_client=""
    else
      echo "no Weston: install it, or set WESTON_ROOT to the directory fetch-weston.sh printed" >&2
      exit 1
    fi
    cat >"$config" <<INI
[core]
idle-time=0
[shell]
$shell_client
locking=false
panel-position=none
background-color=0xff808080
INI
    env "${weston_env[@]}" XDG_RUNTIME_DIR="$runtime" DISPLAY="$display" \
      "$weston" --backend=x11 --renderer=pixman --socket=wl-fluent \
      --width="$logical_w" --height="$logical_h" --scale="$scale" --config="$config" \
      --log="$runtime/weston.log" >/dev/null 2>&1 &
    pids+=($!)
    sleep 3
    if [ ! -S "$runtime/wl-fluent" ]; then
      echo "Weston did not start:" >&2
      tail -5 "$runtime/weston.log" >&2
      exit 1
    fi
    env -u DISPLAY "${vars[@]}" XDG_RUNTIME_DIR="$runtime" WAYLAND_DISPLAY=wl-fluent \
      "$bin" >"${out%.png}.log" 2>&1 &
    pids+=($!)
    ;;
  sway | labwc)
    make_runtime
    # wlroots draws into an X window like Weston does, with the software
    # renderer. It will not start without an Xwayland to launch later, which
    # it never does here: nothing connects to it.
    wlroots_env=("WLR_BACKENDS=x11" "WLR_RENDERER=pixman" "WLR_X11_OUTPUTS=1")
    if [ -n "${WLROOTS_ROOT:-}" ]; then
      wlroots_bin="$WLROOTS_ROOT/usr/bin"
      wlroots_env+=(
        "LD_LIBRARY_PATH=$WLROOTS_ROOT/usr/lib/x86_64-linux-gnu"
        "WLR_XWAYLAND=$wlroots_bin/Xwayland"
      )
    elif command -v "$mode" >/dev/null; then
      wlroots_bin=$(dirname "$(command -v "$mode")")
    else
      echo "no $mode: install it, or set WLROOTS_ROOT to the directory fetch-wlroots.sh printed" >&2
      exit 1
    fi
    if [ "$mode" = sway ]; then
      # sway tiles, and a tiled window is the size of the screen: every
      # window floats instead, at the size it asked for, with no border or
      # title of sway's. The output is the whole Xvfb screen in device pixels.
      cat >"$runtime/config" <<CONFIG
output * mode --custom ${device_w}x${device_h}
output * scale $scale
default_border none
default_floating_border none
for_window [app_id=".*"] floating enable
focus_follows_mouse no
CONFIG
      env "${wlroots_env[@]}" XDG_RUNTIME_DIR="$runtime" DISPLAY="$display" \
        "$wlroots_bin/sway" --config "$runtime/config" >"$runtime/compositor.log" 2>&1 &
    else
      mkdir "$runtime/labwc"
      cat >"$runtime/labwc/rc.xml" <<CONFIG
<?xml version="1.0"?>
<labwc_config>
  <core><gap>0</gap></core>
  <placement><policy>center</policy></placement>
</labwc_config>
CONFIG
      env "${wlroots_env[@]}" XDG_RUNTIME_DIR="$runtime" DISPLAY="$display" \
        "$wlroots_bin/labwc" -C "$runtime/labwc" >"$runtime/compositor.log" 2>&1 &
    fi
    pids+=($!)
    sleep 3
    socket=$(cd "$runtime" && ls | grep -E '^wayland-[0-9]+$' | head -1)
    if [ -z "$socket" ]; then
      echo "$mode did not start:" >&2
      tail -5 "$runtime/compositor.log" >&2
      exit 1
    fi
    if [ "$mode" = labwc ]; then
      # labwc has no setting for an output's scale; it is set from outside.
      env "${wlroots_env[@]}" XDG_RUNTIME_DIR="$runtime" WAYLAND_DISPLAY="$socket" \
        "$wlroots_bin/wlr-randr" --output X11-1 --custom-mode "${device_w}x${device_h}" \
        --scale "$scale" >&2 || exit 1
      sleep 1
    fi
    env -u DISPLAY "${vars[@]}" XDG_RUNTIME_DIR="$runtime" WAYLAND_DISPLAY="$socket" \
      "$bin" >"${out%.png}.log" 2>&1 &
    pids+=($!)
    ;;
  *)
    echo "unknown mode \"$mode\": use x11, wayland, sway or labwc" >&2
    exit 2
    ;;
esac

sleep "$wait_s"
# Clicks are sent to the X screen, so they reach an X client directly and a
# Wayland client through its compositor, whose output is an X window.
for at in ${CAPTURE_CLICK:-}; do
  click_x=$(awk -v n="${at%,*}" -v s="$scale" 'BEGIN { printf "%d", n * s }')
  click_y=$(awk -v n="${at#*,}" -v s="$scale" 'BEGIN { printf "%d", n * s }')
  python3 -I "$(dirname "$0")/click.py" "$display" "$click_x" "$click_y" || exit 1
  sleep "${CAPTURE_SETTLE:-4}"
done
if [ -n "${CAPTURE_PARK:-}" ]; then
  park_x=$(awk -v n="${CAPTURE_PARK%,*}" -v s="$scale" 'BEGIN { printf "%d", n * s }')
  park_y=$(awk -v n="${CAPTURE_PARK#*,}" -v s="$scale" 'BEGIN { printf "%d", n * s }')
  python3 -I "$(dirname "$0")/click.py" "$display" "$park_x" "$park_y" move || exit 1
  sleep 2
fi
# A nested compositor's output is an X window filling the Xvfb screen, so one
# grab of the X screen serves every mode.
ffmpeg -loglevel error -f x11grab -draw_mouse 0 -video_size "$size" -i "$display" \
  -frames:v 1 -y "$out" </dev/null
status=$?
if [ $status -ne 0 ] || [ ! -s "$out" ]; then
  echo "capture failed; the binary's output:" >&2
  tail -5 "${out%.png}.log" >&2
  exit 1
fi
echo "$out"
