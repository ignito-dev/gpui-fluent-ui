#!/usr/bin/env bash
# Unpacks Debian's Weston into a directory, without installing it.
#
#   tools/window-capture/fetch-weston.sh <dir>
#
# Needs no root: `apt-get download` fetches the signed packages and
# `dpkg-deb -x` unpacks them. Everything Weston links against besides its own
# libraries is expected to be on the machine already (the script says so if
# not). Debian and Ubuntu only.
set -euo pipefail

dest="${1:?usage: fetch-weston.sh <dir>}"
mkdir -p "$dest/debs" "$dest/root"
# Weston's own library is versioned in its package name (libweston-14-0), so
# it is read from Weston's dependencies rather than written down here.
libweston=$(apt-cache depends weston | awk '/Depends: libweston-[0-9]/ {print $2; exit}')
(cd "$dest/debs" && apt-get download weston "${libweston:?weston has no libweston dependency}" >/dev/null)
for deb in "$dest"/debs/*.deb; do
  dpkg-deb -x "$deb" "$dest/root"
done

lib="$dest/root/usr/lib/x86_64-linux-gnu"
missing=$(LD_LIBRARY_PATH="$lib:$lib/weston" ldd "$dest/root/usr/bin/weston" \
  "$lib"/libweston-*/x11-backend.so "$lib"/weston/desktop-shell.so | grep "not found" || true)
if [ -n "$missing" ]; then
  echo "Weston is unpacked but these libraries are missing on this machine:" >&2
  echo "$missing" >&2
  exit 1
fi
echo "$dest/root"
