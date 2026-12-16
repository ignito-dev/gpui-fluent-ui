#!/usr/bin/env bash
# What Orca would say about the gallery, from Orca's own debug log.
#
#   tools/a11y-audit/orca-linux.sh <orca-root> <binary> <page> <out-dir> \
#     [--tabs N] [--click NAME[#N]] [--tabs-after N] [--keys 'KEYSYM[:N] ...']
#
# <orca-root> is what fetch-orca.sh printed. Runs, under Xvfb and in a D-Bus
# session of its own: the AT-SPI bus, Orca (with a private HOME and
# preferences), and the gallery on <page>. Then gives the gallery's window
# the X input focus (there is no window manager to do it, and Orca ignores an
# application whose window is not active), presses Tab N times (default 6),
# and with --click does the action of the object named NAME through AT-SPI,
# presses Tab --tabs-after times (default 3) and Escape. --keys presses each
# key it names, N times, by its X keysym name, after the Tabs and before
# Escape: `--keys 'Down:3 KP_Add'` is three Down arrows and then Orca's Say
# All in its desktop layout.
#
# No speech server runs. Orca writes every utterance it generates to its debug
# log as `SPEECH OUTPUT: '...'` whether or not it can be spoken; those lines,
# in order, go to <out-dir>/spoken.txt, and the keys sent, with times, to
# steps.txt. Nothing is played and nobody listens: this is the text Orca
# generated, not a recording of speech.
set -uo pipefail

here=$(cd "$(dirname "$0")" && pwd)

if [ "${1:-}" = "--inside-session" ]; then
  shift
  root="$1" bin="$2" page="$3" out="$4" tabs="$5" click="$6" after="$7" keys="$8"
  press_keys() {
    for key in $keys; do
      name="${key%%:*}" count=1
      case "$key" in *:*) count="${key##*:}" ;; esac
      step "$name x$count"; python3 -I "$here/xkeys.py" key "$name" "$count" 3 >>"$out/steps.txt" 2>&1
    done
  }
  lib="$root/usr/lib/x86_64-linux-gnu"
  export HOME="$out/home" XDG_CONFIG_HOME="$out/config" XDG_DATA_HOME="$out/data"
  export XDG_RUNTIME_DIR="$out/run"
  pids=()
  trap 'for p in "${pids[@]}"; do kill "$p" 2>/dev/null; done' EXIT
  step() { printf '%s %s\n' "$(date +%T.%N)" "$*" >>"$out/steps.txt"; }
  /usr/libexec/at-spi-bus-launcher --launch-immediately >/dev/null 2>&1 &
  pids+=($!)
  for _ in $(seq 1 20); do
    gdbus call --session --dest org.a11y.Bus --object-path /org/a11y/bus \
      --method org.a11y.Bus.GetAddress >/dev/null 2>&1 && break
    sleep 0.5
  done
  for property in IsEnabled ScreenReaderEnabled; do
    gdbus call --session --dest org.a11y.Bus --object-path /org/a11y/bus \
      --method org.freedesktop.DBus.Properties.Set org.a11y.Status "$property" '<true>' >/dev/null
  done
  PYTHONPATH="$root/usr/lib/python3/dist-packages" LD_LIBRARY_PATH="$lib" \
  GI_TYPELIB_PATH="$lib/girepository-1.0:/usr/lib/x86_64-linux-gnu/girepository-1.0" \
    python3 "$root/usr/bin/orca" -u "$out/prefs" --debug-file="$out/orca-debug.txt" \
    >"$out/orca.out" 2>&1 &
  pids+=($!)
  sleep 8
  "$bin" --page "$page" >"$out/gallery.log" 2>&1 &
  pids+=($!)
  # Wait for the gallery's tree, as linux.sh does.
  python3 -I "$here/atspi-dump.py" --wait "${A11Y_WAIT:-60}" >"$out/tree.txt" 2>>"$out/dump.err"
  step focus; python3 -I "$here/xkeys.py" focus >>"$out/steps.txt" 2>&1
  sleep 5
  step "Tab x$tabs"; python3 -I "$here/xkeys.py" key Tab "$tabs" 2 >>"$out/steps.txt" 2>&1
  if [ -n "$click" ]; then
    step "click $click"
    python3 -I "$here/atspi-dump.py" --wait 10 --click "$click" >"$out/clicked.txt" 2>>"$out/dump.err"
    sleep 5
    step "Tab x$after"; python3 -I "$here/xkeys.py" key Tab "$after" 2 >>"$out/steps.txt" 2>&1
    press_keys
    step Escape; python3 -I "$here/xkeys.py" key Escape 1 3 >>"$out/steps.txt" 2>&1
  else
    press_keys
  fi
  sleep 5
  exit 0
fi

root=$(realpath "${1:?usage: orca-linux.sh <orca-root> <binary> <page> <out-dir> [--tabs N] [--click NAME] [--tabs-after N] [--keys KEYS]}")
bin=$(realpath "${2:?binary}")
page="${3:?page}"
out=$(realpath -m "${4:?out-dir}")
shift 4
tabs=6 click="" after=3 keys=""
while [ $# -gt 0 ]; do
  case "$1" in
    --tabs) tabs="$2"; shift 2 ;;
    --click) click="$2"; shift 2 ;;
    --tabs-after) after="$2"; shift 2 ;;
    --keys) keys="$2"; shift 2 ;;
    *) echo "unknown argument $1" >&2; exit 2 ;;
  esac
done
rm -rf "$out"
mkdir -p "$out"/{home,config,data,run,prefs}
chmod 700 "$out/run"

display=":${A11Y_DISPLAY:-97}"
Xvfb "$display" -screen 0 1600x1000x24 >/dev/null 2>&1 &
xvfb=$!
trap 'kill $xvfb 2>/dev/null; wait $xvfb 2>/dev/null' EXIT
sleep 2
DISPLAY="$display" WAYLAND_DISPLAY='' dbus-run-session -- "$0" --inside-session \
  "$root" "$bin" "$page" "$out" "$tabs" "$click" "$after" "$keys" 2>"$out/session.log"
grep -o "SPEECH OUTPUT: .*" "$out/orca-debug.txt" >"$out/spoken.txt" || true
echo "wrote $out/spoken.txt ($(wc -l <"$out/spoken.txt") utterances)"
