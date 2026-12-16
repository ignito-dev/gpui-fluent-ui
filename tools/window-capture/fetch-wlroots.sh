#!/usr/bin/env bash
# Unpacks Debian's sway and labwc into a directory, without installing them.
#
#   tools/window-capture/fetch-wlroots.sh <dir>
#
# These are the two wlroots compositors capture.sh can run besides Weston:
# sway for fractional scales, which Weston 14 cannot do, and labwc for a
# compositor that draws a title bar of its own. Needs no root: `apt-get
# download` fetches the signed packages and `dpkg-deb -x` unpacks them. Their
# shared library (wlroots) is fetched with them, and so is whatever the three
# depend on that the machine does not have. Debian and Ubuntu only.
set -euo pipefail

dest="${1:?usage: fetch-wlroots.sh <dir>}"
mkdir -p "$dest/debs" "$dest/root"
depends() {
  apt-cache depends "$1" | awk '$1 == "Depends:" && $2 !~ /^</ {print $2}'
}
# wlroots is versioned in its package name (libwlroots-0.18), so it is read
# from sway's dependencies rather than written down here. wlr-randr is how
# labwc's output is given a scale.
wlroots=$(depends sway | grep -m1 '^libwlroots-')
packages=(sway labwc wlr-randr "${wlroots:?sway has no libwlroots dependency}")
for package in $( (depends sway; depends labwc; depends "$wlroots") | sort -u); do
  case "$package" in
    # The wallpaper program: capture.sh sets none.
    swaybg | "$wlroots") continue ;;
  esac
  dpkg-query -W -f='${Status}' "$package" 2>/dev/null | grep -q "install ok installed" \
    || packages+=("$package")
done
(cd "$dest/debs" && apt-get download "${packages[@]}" >/dev/null)
for deb in "$dest"/debs/*.deb; do
  dpkg-deb -x "$deb" "$dest/root"
done

lib="$dest/root/usr/lib/x86_64-linux-gnu"
missing=$(LD_LIBRARY_PATH="$lib" ldd "$dest/root/usr/bin/sway" "$dest/root/usr/bin/labwc" \
  "$dest/root/usr/bin/wlr-randr" "$lib"/libwlroots-*.so | grep "not found" || true)
if [ -n "$missing" ]; then
  echo "sway and labwc are unpacked but these libraries are missing on this machine:" >&2
  echo "$missing" >&2
  exit 1
fi
echo "$dest/root"
