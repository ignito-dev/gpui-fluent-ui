# Publishing Fluent UI for GPUI

Use the same version for all six library crates. Update the workspace version,
internal dependency requirements and [changelog](../CHANGELOG.md) together.
The examples below use `0.1.0-alpha.1`. Substitute the version you're releasing.

## 1. Verify the registry dependencies

Confirm the following registry pins in the root `Cargo.toml`.

```toml
gpui-kit = { version = "=1.1.0", default-features = false, features = ["gpui-pre", "x11"] }
gpui-base = { version = "=1.1.0", default-features = false }
```

GPUI Kit accepts any later 1.x `gpui-base`, so its own pin isn't enough: an
app has no copy of this workspace's `Cargo.lock`. Move both pins together.

In GPUI Kit 1.1.0, the `gpui-pre` feature selects standalone `gpui` 0.3.0.
The separate `gpui-pre-macros` 0.3.16 dependency is expected. The Windows
snapshot harness directly pins `gpui_renderer_d3d11` to `=0.3.0` and must
resolve the same renderer as GPUI.

```sh
cargo info gpui-kit@1.1.0 --registry crates-io
for target in x86_64-unknown-linux-gnu x86_64-pc-windows-msvc x86_64-apple-darwin aarch64-apple-darwin; do
    cargo tree --locked --workspace --all-features --target "$target" --prefix none \
        > "/tmp/gpui-fluent-release-tree-$target.txt"
    rg '^gpui(-kit|-base|-pre|_renderer_d3d11)? v' "/tmp/gpui-fluent-release-tree-$target.txt" | sort -u
    cargo tree --locked --workspace --all-features --target "$target" --duplicates
done
```

Check that `Cargo.lock` contains no Git sources. Each desktop tree should
resolve one `gpui-kit` 1.1.0, one `gpui-base` 1.1.0 and one `gpui` 0.3.0. Investigate any `gpui-pre`
runtime or second Windows renderer. The lockfile can also record dependencies
for mobile targets. Review duplicates of `image`, `jiff` and
`ashpd` in each target tree.

## 2. Verify the release candidate

From the workspace root, run the library checks with the declared minimum
Rust version. Use the same commands after any changes to the lockfile.

```bash
rustup toolchain install 1.100.0 --profile minimal
release_crates=(-p fluent-icons -p fluent-tokens -p fluent-assets -p fluent-theme -p fluent-components -p gpui-fluent-ui)

scripts/check-component-features.sh --each
cargo +1.100.0 check --locked --all-features "${release_crates[@]}"
cargo +1.100.0 check --locked --all-features -p gpui-fluent-ui --examples
RUSTDOCFLAGS='-D warnings' cargo +1.100.0 doc --locked --no-deps --all-features "${release_crates[@]}"
cargo +1.100.0 test --locked --doc -p gpui-fluent-ui
cargo +1.100.0 test --locked --doc --all-features "${release_crates[@]}"
cargo +1.100.0 check --locked --no-default-features -p gpui-fluent-ui
cargo +1.100.0 check --locked --no-default-features --features all-icons -p gpui-fluent-ui
cargo +1.100.0 check --locked --features bundled-mono-font -p gpui-fluent-ui
cargo +1.100.0 check --locked --no-default-features --features bundled-mono-font -p gpui-fluent-ui
cargo +1.100.0 test --locked --no-default-features -p fluent-assets -p fluent-theme
cargo +1.100.0 test --locked --features bundled-mono-font -p fluent-assets -p fluent-theme
```

If upstream raises the Rust floor, verify the new minimum and update
`rust-version` in the root manifest and the claim in the facade README.
Check the released GPUI Kit's documentation and use the local all-feature
rustdoc run to verify that charts, icons and the application test harness
are present where documented.

For Intel macOS, cross-build with `--target x86_64-apple-darwin` on the
Apple silicon Mac mini and run the resulting binary on an Intel guest.
Use the physical mini for Metal timing and macOS image comparisons.

Run the tests on Linux, macOS and Windows from the same release commit.
Use the [React reference captures](../reference/README.md) and the
[approved images bundle](approved-images.md). On Windows, use a signed-in
desktop session and the script below for the approved-image suite.

```sh
cargo test --locked --workspace --no-fail-fast
cargo test --locked -p fluent-components --features charts
A11Y_WALK=full cargo test --locked --profile audit -p fluent-gallery --test accessibility
cargo test --locked -p fluent-gallery --test gate
cargo test --locked -p fluent-gallery -p fluent-planner --test layout
cargo test --locked -p fluent-planner --test ui --test source
cargo test --locked -p fluent-gallery --test reference --test gate_pixels \
  --test upstream_pictures --test component_pictures --test hover_agreement \
  --test layers --test caret
# Linux and macOS only. Use the PowerShell command below on Windows.
FLUENT_APPROVED_IMAGES_DIR=/path/to/gpui-fluent-approved-images \
  FLUENT_REQUIRE_APPROVED_IMAGES=1 \
  cargo test --locked -p fluent-gallery --test approved
cargo test --locked -p fluent-planner --test pictures

cargo test --locked -p fluent-markdown
cargo test --locked -p fluent-markdown --no-default-features
cargo test --locked -p fluent-markdown --no-default-features --features png,jpeg

# Build separately to keep Markdown's all-icons feature out of Planner.
cargo build --locked --release -p fluent-markdown
cargo build --locked --release -p fluent-planner
```

On Windows, run the approved-image tests in batches so Direct3D releases
memory between runs.

```powershell
$env:FLUENT_APPROVED_IMAGES_DIR = 'C:\path\to\gpui-fluent-approved-images'
$env:FLUENT_REQUIRE_APPROVED_IMAGES = '1'
powershell -NoProfile -ExecutionPolicy Bypass -File tools\approved-images\in-parts.ps1
```

Review any failures or skipped cases before publishing. Check that both apps
adapt without horizontal overflow and that their views have been reviewed
against the design language in all three themes. The gallery can also check
all its pages for overflow while drawing captures into a scratch directory.

```sh
GALLERY_WINDOW_PICTURES="$(mktemp -d)" GALLERY_WINDOW_OVERFLOW=1 \
  GALLERY_WINDOW_PAGES=all GALLERY_WINDOW_THEMES=light,dark,high-contrast \
  GALLERY_WINDOW_SIZES=640x400,1440x960 \
  cargo test --locked -p fluent-gallery --test window_pictures
```

Confirm that the repository and homepage URLs in the workspace manifest
match the public repository. Check the dependency examples in the README
files, date the changelog and commit the release candidate. Run the remaining
steps with a clean working tree.

## 3. Verify the archives

Package all six together so Cargo can verify the unpublished workspace
dependencies from their archives. The following uses the `release_crates`
array from the previous step in the same Bash shell.

```bash
cargo +1.100.0 package --locked --all-features "${release_crates[@]}"

for crate in fluent-icons fluent-tokens fluent-assets fluent-theme fluent-components gpui-fluent-ui; do
    cargo +1.100.0 package --locked -p "$crate" --list
    wc -c "target/package/$crate-0.1.0-alpha.1.crate"
done
```

Each file list should include `LICENSE` and `README.md`, along with the
crate's source and the licence notices for any assets it ships. Check that
the archives are below 10 MB and contain no reference captures, approvals,
showcase photographs or test fixtures. Check package name
availability or ownership on crates.io before uploading the first archive. If `CARGO_TARGET_DIR`
is set, look under its `package` directory for the archives.

## 4. Publish in dependency order

Publish each crate from the clean release commit. After each upload, wait
until a `cargo info` query from outside the workspace sees the exact `0.1.0-alpha.1`
release in the registry before publishing the next crate.

```sh
cargo publish -p fluent-icons --locked --registry crates-io
cargo publish -p fluent-tokens --locked --registry crates-io
cargo publish -p fluent-assets --locked --registry crates-io
cargo publish -p fluent-theme --locked --registry crates-io
cargo publish -p fluent-components --locked --registry crates-io
cargo publish -p gpui-fluent-ui --locked --registry crates-io
```

Run each command with `--dry-run` first, once its dependencies are on crates.io.
Run the commands one at a time. For each registry check, substitute the
crate just published for `fluent-icons` in the following command and retry
the query if the index has yet to update.

```sh
release_probe=$(mktemp -d)
(cd "$release_probe" && cargo info fluent-icons@0.1.0-alpha.1 --registry crates-io)
```

`fluent-assets` uses icons optionally and tokens in its font tests.
`fluent-theme` uses assets and tokens. `fluent-components` uses assets,
tokens and the theme. The facade re-exports those layers. `fluent-snapshot`,
`fluent-gallery`, `fluent-markdown`, `fluent-planner`, `planner-core` and `showcase-assets`
remain workspace-only crates.

## 5. Check the published release

Check the six crates.io pages and their `0.1.0-alpha.1` docs.rs builds. In a fresh
consumer, use `gpui-fluent-ui = "=0.1.0-alpha.1"` and run `cargo check` on the facade
README's first-window example. Check that the consumer also builds with
`features = ["all-icons"]`, with `features = ["bundled-mono-font"]`, and with
`default-features = false, features = ["button", "title_bar"]`. Compare the
versions of `gpui-kit`, `gpui-base` and `gpui` in the consumer's new `Cargo.lock`
with the workspace's: they must be the same. Tag the release commit as `v0.1.0-alpha.1` once the
registry packages are confirmed.

For this alpha, [deploy the browser demos](browser-demos.md#deploy-to-github-pages)
and check both screenshot links in the [README](../README.md#try-the-demos).
Desktop users [build the apps from source](../README.md#build-the-demo-apps).
