#!/bin/zsh
# macos.sh <fluent-gallery> <page> <out.txt> [--press NAME]
#
# Starts the gallery on one page on the signed-in desktop and writes the
# macOS Accessibility (AX) tree of its windows to <out.txt>: what VoiceOver is
# given. Run it on the Mac, over ssh or in Terminal.
#
# The gallery runs from a minimal .app bundle (made under $A11Y_APPS,
# default ${TMPDIR:-/tmp}/gpui-fluent-a11y) so it is a real app on the desktop, started
# with `open -n`. ax-dump.swift is compiled next to it and reads the tree.
#
# Reading another app's AX tree needs the reading process to be trusted for
# Accessibility. A process started over ssh is not, unless sshd-keygen-wrapper
# was allowed under System Settings > Privacy & Security > Accessibility; then
# <out.txt> says so and the script exits 2. It never changes those settings.
set -eu
bin=${1:?usage: macos.sh <fluent-gallery> <page> <out.txt> [--press NAME]}
page=${2:?page}
out=${3:?out.txt}
shift 3
press=()
if [ "${1:-}" = "--press" ]; then press=(--press "$2"); fi

here=${0:A:h}
tmp=${TMPDIR:-/tmp}
apps=${A11Y_APPS:-${tmp%/}/gpui-fluent-a11y}
bin=${bin:A}
mkdir -p "$apps" "${out:A:h}"

dumper=$apps/ax-dump
if [ ! -x "$dumper" ] || [ "$here/ax-dump.swift" -nt "$dumper" ]; then
  swiftc -O -o "$dumper" "$here/ax-dump.swift"
fi

app=$apps/Gallery-a11y.app
rm -rf "$app"
mkdir -p "$app/Contents/MacOS"
cat > "$app/Contents/Info.plist" <<P
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleExecutable</key><string>launch</string>
<key>CFBundleIdentifier</key><string>dev.gpui-fluent.gallery.a11y</string>
<key>CFBundleName</key><string>Gallery a11y</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
P
cat > "$app/Contents/MacOS/launch" <<L
#!/bin/sh
exec "$bin" --page "$page"
L
chmod +x "$app/Contents/MacOS/launch"

open -n "$app"
pid=""
for _ in $(seq 1 60); do
  pid=$(pgrep -n -f "^$bin --page $page\$" || true)
  [ -n "$pid" ] && break
  sleep 0.5
done
[ -n "$pid" ] || { echo "macos.sh: the gallery did not start" >&2; exit 1; }
trap 'kill $pid 2>/dev/null || true' EXIT
sleep 3

rc=0
"$dumper" --pid "$pid" --out "$out" --wait "${A11Y_WAIT:-25}" "${press[@]}" || rc=$?
echo "wrote $out (ax-dump exit $rc)"
exit $rc
