# Contributing to Fluent UI for GPUI

Start with the [component guides](docs/components/README.md). If you're adding
a control, follow the [component development guide](docs/adding-a-component.md)
for file layout, behaviour and reference measurements.

## Build and run

Install [Rust](https://rustup.rs/) 1.100 or newer and Git. For development,
include `rustfmt` and `clippy`.

- **macOS** — Install the Xcode Command Line Tools with `xcode-select --install`.
- **Windows** — Install Visual Studio Build Tools with the **Desktop development with C++** workload and Windows SDK. Use the MSVC Rust toolchain.
- **Linux** — Install a C/C++ toolchain, X11, Wayland, xkbcommon, fontconfig and a Vulkan driver. On Ubuntu, run

```sh
sudo apt-get install build-essential pkg-config libxkbcommon-dev libxkbcommon-x11-dev libxcb1-dev \
  libxcb-xkb-dev libwayland-dev libfontconfig-dev libvulkan1 mesa-vulkan-drivers
```

Run these commands from the workspace root.

```sh
cargo run --locked -p gpui-fluent-ui --example hello
cargo run --locked -p fluent-markdown -- apps/markdown/sample.md
cargo run --locked -p fluent-planner
```

For component development and visual tests, run the Gallery with
`cargo run --locked -p fluent-gallery`. See [Browser demos](docs/browser-demos.md) to build both for WebAssembly.

## Check your changes

Keep pull requests focused and include a regression test for a bug fix.
Run the relevant tests while developing. For example, to check a button change,
run the component tests and compare the light theme with the React reference.

```sh
cargo test --locked -p fluent-components --test button
cargo test --locked -p fluent-gallery --test reference -- light/button/
```

Before submitting, run the full checks. Use `rustfmt` directly because
`cargo fmt --all` skips component modules declared through the registry macro.

```sh
git ls-files -z '*.rs' | xargs -0 rustfmt --edition 2024 --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace --no-fail-fast
```

For visual changes, use the [React reference](reference/README.md) and
[approved images guide](docs/approved-images.md) to inspect the differences.
The approved-image tests skip pixel checks when the optional companion bundle
is missing. Require those checks for a local run with

```sh
FLUENT_APPROVED_IMAGES_DIR=/path/to/gpui-fluent-approved-images \
  FLUENT_REQUIRE_APPROVED_IMAGES=1 \
  cargo test --locked -p fluent-gallery --test approved -- /button/
```

## Before you open a pull request

- Explain the user-visible change and list the tests you ran. Check screenshots
  and logs for private information before attaching them.
- Follow the [security policy](SECURITY.md) for confidential reports.
- Keep the [third-party notices](docs/licences.md) with any assets you update.

Contributions are licensed under the [Apache License 2.0](LICENSE).
