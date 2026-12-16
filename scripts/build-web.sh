#!/usr/bin/env bash
# Assemble a GitHub Pages site from the two GPUI binaries.
set -euo pipefail
cd "$(dirname "$0")/.."
target=wasm32-unknown-unknown
out=${CARGO_TARGET_DIR:-target}
site="$out/pages"
version=$(awk '/^name = "wasm-bindgen"$/ {getline; print $3; exit}' Cargo.lock | tr -d '"')
if [[ $(wasm-bindgen --version) != "wasm-bindgen $version" ]]; then
    echo "Install wasm-bindgen-cli $version to match Cargo.lock" >&2
    exit 1
fi
# Keep absolute checkout paths and build-machine usernames out of panic messages.
export RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo --remap-path-prefix=$PWD=/src"
export CARGO_PROFILE_RELEASE_OPT_LEVEL=s
for app in markdown planner; do
    bin=$app
    name=Planner
    if [[ $app == markdown ]]; then
        bin=fluent-markdown
        name=Markdown
    fi
    cargo build --release --locked --target "$target" -p "fluent-$app"
    mkdir -p "$site/$app"
    wasm-bindgen --target web --no-typescript --out-dir "$site/$app" --out-name app \
        "$out/$target/release/$bin.wasm"
    sed "s/APP_NAME/$name/g" web/demo.html > "$site/$app/index.html"
done
cp web/index.html "$site/"
cp docs/captures/markdown/preview.png "$site/markdown.png"
cp docs/captures/planner/light-overview.png "$site/planner.png"
for notice in LICENSE apps/showcase-assets/PHOTOS.md crates/fluent-assets/assets/LICENSES.md \
    crates/fluent-assets/assets/fonts/{inter,selawik,jetbrains-mono}/LICENSE.txt \
    crates/fluent-icons/LICENSE-FLUENT-SYSTEM-ICONS crates/fluent-tokens/LICENSE-FLUENTUI-TOKENS; do
    printf '\n%s\n\n' "$notice"
    cat "$notice"
done > "$site/notices.txt"
echo "Built $site"
