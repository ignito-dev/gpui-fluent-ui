#!/usr/bin/env bash
# Unpacks Debian's Orca, and what it needs that a desktop-less machine lacks,
# into a directory, without installing anything.
#
#   tools/a11y-audit/fetch-orca.sh <dir>
#
# Needs no root: `apt-get download` fetches the signed packages and
# `dpkg-deb -x` unpacks them, as tools/window-capture/fetch-weston.sh does.
# The list is what Debian 13 (trixie) lacked on the machine this was written
# on; at-spi2-core, python3-dbus, GTK 3 and GLib's typelibs are expected to be
# installed (the script checks). No speech synthesizer is fetched: orca-linux.sh
# reads what Orca would say from its debug log.
set -euo pipefail

dest="${1:?usage: fetch-orca.sh <dir>}"
mkdir -p "$dest/debs" "$dest/root"
(cd "$dest/debs" && apt-get download \
  orca python3-gi libgirepository-1.0-1 gir1.2-girepository-2.0 \
  gir1.2-wnck-3.0 libwnck-3-0 libstartup-notification0 libxres1 libxcb-util1 \
  gir1.2-gstreamer-1.0 python3-cairo python3-speechd python3-xdg libspeechd2 \
  python3-setproctitle python3-psutil python3-brlapi libbrlapi0.8 \
  python3-louis liblouis20 >/dev/null)
for deb in "$dest"/debs/*.deb; do
  dpkg-deb -x "$deb" "$dest/root"
done

root="$dest/root"
lib="$root/usr/lib/x86_64-linux-gnu"
missing=$(LD_LIBRARY_PATH="$lib" ldd "$lib"/libwnck-3.so.0 | grep "not found" || true)
if [ -n "$missing" ]; then
  echo "Orca is unpacked but these libraries are missing on this machine:" >&2
  echo "$missing" >&2
  exit 1
fi
PYTHONPATH="$root/usr/lib/python3/dist-packages" LD_LIBRARY_PATH="$lib" \
GI_TYPELIB_PATH="$lib/girepository-1.0:/usr/lib/x86_64-linux-gnu/girepository-1.0" \
  python3 -c '
import gi
for name, version in [("Atspi", "2.0"), ("Gtk", "3.0"), ("Wnck", "3.0"), ("Gst", "1.0")]:
    gi.require_version(name, version)
    __import__("gi.repository." + name)
import speechd, louis, brlapi, psutil, setproctitle
' || { echo "Orca is unpacked but its Python modules do not load" >&2; exit 1; }
echo "$root"
