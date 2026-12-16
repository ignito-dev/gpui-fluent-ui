#!/usr/bin/env bash
# Captures the comparison states of a binary on whatever platform this is.
#
#   tools/window-capture/capture-all.sh <binary> <out-dir> [--scale N]
#
# On Linux each state is captured twice, under X11 and under Wayland. On macOS
# and Windows the binary opens on the real desktop session and the screen is
# grabbed. The states are the same everywhere, and so are the file names, so
# the output directories of three platforms line up.
#
# --scale N captures at display scale N, on Linux only: elsewhere the scale is
# the desktop session's and nothing here can change it. The file names do not
# carry the scale, so give each scale its own directory. CAPTURE_SERVERS names
# the capture.sh modes to run (default "x11 wayland"); a fractional scale
# needs "x11 sway", because Weston has none.
set -uo pipefail

bin="${1:?usage: capture-all.sh <binary> <out-dir> [--scale N]}"
out="${2:?missing output directory}"
here="$(cd "$(dirname "$0")" && pwd)"
scale_args=()
if [ "${3:-}" = "--scale" ]; then
  scale_args=(--scale "${4:?--scale needs a number}")
  if [ "$(uname -s)" != Linux ]; then
    echo "--scale works on Linux only: this desktop session has its own scale" >&2
    exit 2
  fi
fi
servers="${CAPTURE_SERVERS:-x11 wayland}"
mkdir -p "$out"

# name, then the environment that puts the binary in that state.
states=(
  "light"
  "dark SPIKE_THEME=dark"
  "high-contrast SPIKE_THEME=high-contrast"
  "light-dialog SPIKE_DIALOG=1"
  "dark-dialog SPIKE_THEME=dark SPIKE_DIALOG=1"
  "high-contrast-dialog SPIKE_THEME=high-contrast SPIKE_DIALOG=1"
  "light-focus-primary SPIKE_FOCUS=primary"
  "light-focus-input SPIKE_FOCUS=input"
  "light-focus-checkbox SPIKE_FOCUS=checkbox"
  "high-contrast-focus-button SPIKE_THEME=high-contrast SPIKE_FOCUS=button"
)

# Grabs the whole screen of a desktop session into $1.
grab_screen() {
  case "$(uname -s)" in
    Darwin)
      screencapture -x "$1"
      ;;
    MINGW* | MSYS* | CYGWIN*)
      powershell.exe -NoProfile -ExecutionPolicy Bypass \
        -File "$(cygpath -w "$here/grab-screen.ps1")" "$(cygpath -w "$1")"
      ;;
  esac
}

# Moves the pointer off the window. It starts in the middle of the screen on a
# CI runner, which is over one of the controls, and a hovered control is
# captured in its hover colours.
park_pointer() {
  case "$(uname -s)" in
    Darwin)
      # In the menu bar, away from the menus: nothing there reacts to hover.
      swift -e 'import CoreGraphics; CGWarpMouseCursorPosition(CGPoint(x: 600, y: 10))' \
        || echo "could not move the pointer; a control may be captured hovered" >&2
      ;;
    MINGW* | MSYS* | CYGWIN*)
      powershell.exe -NoProfile -ExecutionPolicy Bypass \
        -File "$(cygpath -w "$here/park-pointer.ps1")" \
        || echo "could not move the pointer; a control may be captured hovered" >&2
      ;;
  esac
}

park_pointer
failed=0
for state in "${states[@]}"; do
  read -r name vars <<<"$state"
  case "$(uname -s)" in
    Linux)
      for server in $servers; do
        # shellcheck disable=SC2086  # the variables are meant to split
        "$here/capture.sh" "$server" "$out/$server-$name.png" "$bin" \
          ${scale_args[@]+"${scale_args[@]}"} $vars || failed=1
      done
      ;;
    *)
      # shellcheck disable=SC2086
      env $vars "$bin" >"$out/$name.log" 2>&1 &
      pid=$!
      sleep "${CAPTURE_WAIT:-8}"
      if ! kill -0 "$pid" 2>/dev/null; then
        echo "$name: the binary exited before the capture:" >&2
        tail -5 "$out/$name.log" >&2
        failed=1
        continue
      fi
      grab_screen "$out/$name.png" || failed=1
      kill "$pid" 2>/dev/null
      wait "$pid" 2>/dev/null
      [ -s "$out/$name.png" ] || { echo "$name: no capture was written" >&2; failed=1; }
      ;;
  esac
done
exit $failed
