#!/usr/bin/env bash
# Writes the AT-SPI tree the gallery gives a screen reader on Linux.
#
#   tools/a11y-audit/linux.sh <binary> <page> <out.txt> [--click NAME[#N]] [VAR=value ...]
#
# Runs <binary> --page <page> under Xvfb (X11), in a D-Bus session of its own
# with the AT-SPI bus and registry running, tells the session a screen reader
# is there, and dumps the application's tree with atspi-dump.py once it has
# settled. With --click NAME it then does the action of the first object
# named NAME (what a screen reader does to press a button) and writes a second
# dump, <out>.clicked.txt.
#
# How GPUI decides to build the tree: AccessKit's Linux adapter watches the
# session bus's org.a11y.Status IsEnabled property and connects to the AT-SPI
# bus when it is true (accesskit_unix 0.24.2 src/context.rs:185 and :141);
# connecting calls GPUI's activation handler, which sets the window's flag
# and redraws (gpui-pre 0.3.16 src/window.rs:2000-2065). This script sets
# IsEnabled before the binary starts, which is what Orca does when it runs.
#
# Environment:
#   A11Y_DISPLAY  X display number (default 95)
#   A11Y_WAIT     seconds to wait for the tree to settle (default 25)
set -uo pipefail

here=$(cd "$(dirname "$0")" && pwd)

if [ "${1:-}" = "--inside-session" ]; then
  shift
  bin="$1" page="$2" out="$3" display="$4" click="$5"
  shift 5
  wait_s="${A11Y_WAIT:-25}"
  pids=()
  cleanup() {
    for pid in "${pids[@]}"; do kill "$pid" 2>/dev/null; done
    for pid in "${pids[@]}"; do wait "$pid" 2>/dev/null; done
  }
  trap cleanup EXIT
  /usr/libexec/at-spi-bus-launcher --launch-immediately >/dev/null 2>&1 &
  pids+=($!)
  for _ in $(seq 1 20); do
    gdbus call --session --dest org.a11y.Bus --object-path /org/a11y/bus \
      --method org.a11y.Bus.GetAddress >/dev/null 2>&1 && break
    sleep 0.5
  done
  gdbus call --session --dest org.a11y.Bus --object-path /org/a11y/bus \
    --method org.freedesktop.DBus.Properties.Set org.a11y.Status IsEnabled '<true>' >/dev/null
  env "$@" DISPLAY="$display" WAYLAND_DISPLAY= "$bin" --page "$page" >"${out%.txt}.log" 2>&1 &
  pids+=($!)
  python3 -I "$here/atspi-dump.py" --wait "$wait_s" >"$out"
  status=$?
  if [ -n "$click" ]; then
    python3 -I "$here/atspi-dump.py" --wait "$wait_s" --click "$click" >"${out%.txt}.clicked.txt"
    status=$((status | $?))
  fi
  exit $status
fi

bin="${1:?usage: linux.sh <binary> <page> <out.txt> [--click NAME] [VAR=value ...]}"
page="${2:?missing page}"
out="${3:?missing output path}"
shift 3
click=""
vars=()
while [ $# -gt 0 ]; do
  case "$1" in
    --click) click="${2:?--click needs a name}"; shift 2 ;;
    --click=*) click="${1#*=}"; shift ;;
    *) vars+=("$1"); shift ;;
  esac
done

display=":${A11Y_DISPLAY:-95}"
Xvfb "$display" -screen 0 1600x1000x24 >/dev/null 2>&1 &
xvfb=$!
trap 'kill $xvfb 2>/dev/null; wait $xvfb 2>/dev/null' EXIT
sleep 2
# D-Bus and the portals it starts are loud; their output goes to <out>.session.log.
dbus-run-session -- "$0" --inside-session "$(realpath "$bin")" "$page" "$out" "$display" "$click" "${vars[@]}" 2>"${out%.txt}.session.log"
