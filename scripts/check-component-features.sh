#!/usr/bin/env bash
# Exercise only the public facade. The gallery would enable every component.
set -euo pipefail

case "$*" in
    ""|--each) ;;
    *) echo "Usage: $0 [--each]" >&2; exit 2 ;;
esac

root=$(cd "$(dirname "$0")/.." && pwd)
export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-"$root/target"}
scratch=$(mktemp -d "${TMPDIR:-/tmp}/fluent-consumer.XXXXXXXX")
trap 'rm -rf "$scratch"' EXIT
manifest=$scratch/Cargo.toml
mkdir "$scratch/src"
python=python3
if ! "$python" -c 'import sys; sys.exit(sys.version_info.major != 3)' 2>/dev/null; then
    python=python
fi

# Use Cargo's native paths, including on Windows under Git Bash.
cargo metadata --no-deps --format-version 1 --manifest-path "$root/Cargo.toml" |
    "$python" -c '
import json, sys
facade = next(p for p in json.load(sys.stdin)["packages"] if p["name"] == "gpui-fluent-ui")
print(json.dumps(facade["manifest_path"].replace("\\", "/").rsplit("/", 1)[0]))
modules = [n for n in facade["features"]["all-components"] if "/" not in n]
if not modules or "charts" in modules:
    sys.exit("all-components must list the component features and exclude charts")
print(*modules, sep="\n")
' | tr -d '\r' > "$scratch/features"
facade=$(head -n 1 "$scratch/features")
tail -n +2 "$scratch/features" > "$scratch/modules"

# A separate workspace prevents dev-dependencies and feature requests from
# other workspace members from changing the public API seen by this crate.
check_consumer() {
    local features=$1 exports=$2 defaults=false
    echo "Checking $features"
    case "$features" in
        default) defaults=true; features="" ;;
        core) features="" ;;
        *) features="\"${features//,/\",\"}\"" ;;
    esac
    cat > "$manifest" <<TOML
[workspace]
[package]
name = "fluent-feature-consumer"
version = "0.0.0"
edition = "2024"
publish = false
[dependencies]
gpui-fluent-ui = { path = $facade, default-features = $defaults, features = [$features] }
TOML
    cat > "$scratch/src/lib.rs" <<RS
pub use gpui_fluent_ui::{base::Root, init};
pub use gpui_fluent_ui::component::{Icon, Text, layout::Space, root, $exports};
RS
    # Cargo prunes unused optional packages from each consumer lockfile.
    cp "$root/Cargo.lock" "$scratch/Cargo.lock"
    cargo check --quiet --manifest-path "$manifest"
}

expect_missing() {
    local path="gpui_fluent_ui::component::$1"
    echo "pub use $path;" >> "$scratch/src/lib.rs"
    if cargo check --color never --locked --manifest-path "$manifest" > "$scratch/log" 2>&1; then
        echo "Unexpectedly exported $path" >&2
        exit 1
    fi
    grep -Fq "error[E0432]: unresolved import \`$path\`" "$scratch/log" || {
        cat "$scratch/log" >&2
        exit 1
    }
}

check_fonts() {
    cargo tree --locked --manifest-path "$manifest" --prefix none --format '{p} [{f}]' > "$scratch/tree"
    local package actual
    for package in fluent-assets fluent-theme fluent-components; do
        actual=off
        if grep -Eq "^$package .*\[.*bundled-fonts" "$scratch/tree"; then actual=on; fi
        if [[ $actual != "$1" ]]; then
            echo "$package: bundled-fonts is $actual, expected $1" >&2
            exit 1
        fi
    done
}

check_consumer core ""
check_fonts off
expect_missing Button
check_consumer button "button, Button"
expect_missing DatePicker
expect_missing Menu
check_consumer field "Field, InfoLabel"
expect_missing Dialog
expect_missing Input
check_consumer timepicker "TimePicker, TimePickerState"
expect_missing Dropdown
check_consumer editor "Editor, PoliteStatus"
expect_missing Dropdown
check_consumer datepicker "DatePicker, DatePickerState, Calendar"
check_consumer findbar,virtual_list "FindBar, FindState, VirtualList"
check_consumer app_frame,title_bar "layout::AppFrame, TitleBar"
check_consumer charts "chart::Sparkline"

# Import every advertised module under both aggregate configurations.
exports=$(sed 's/^app_frame$/layout::AppFrame/' "$scratch/modules" | paste -sd, -)
check_consumer all-components "$exports"
check_fonts off
expect_missing chart
check_consumer default "$exports"
check_fonts on
expect_missing chart

if [[ ${1:-} == --each ]]; then
    while read -r module; do
        check_consumer "$module" "${module/app_frame/layout::AppFrame}"
    done < "$scratch/modules"
fi
