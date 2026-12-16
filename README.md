# Fluent UI for GPUI

> **We’re in alpha!** Please push our buttons. If one pushes back, [let us know](https://github.com/ignito-dev/gpui-fluent-ui/issues). APIs may change along the way.

Build native Rust apps for macOS, Windows and Linux with 74 [Fluent 2](https://fluent2.microsoft.design/) components. [GPUI Kit](https://github.com/longbridge/gpui-kit) handles focus, keyboard navigation and text editing. Choose light, dark or high contrast and customise the brand palette.

[Browse components](docs/components/README.md) · [Layout](docs/layout.md) · [Accessibility](docs/accessibility.md) · [Migrating from GPUI Component](docs/coming-from-gpui-component.md)

## Try the demos

Open either app in a desktop browser with WebGPU or WebGL 2. Your edits stay in the tab and disappear when you reload or close it.

| Markdown | Planner |
| --- | --- |
| [![Markdown preview of a weekend on the coast in dark mode](docs/captures/markdown/preview.png)](https://ignito-dev.github.io/gpui-fluent-ui/markdown/) | [![Planner in light mode showing project progress and team workload](docs/captures/planner/light-overview.png)](https://ignito-dev.github.io/gpui-fluent-ui/planner/) |
| **[Try Markdown](https://ignito-dev.github.io/gpui-fluent-ui/markdown/)** · [Editor guide](apps/markdown/README.md) · [Source](apps/markdown/) | **[Try Planner](https://ignito-dev.github.io/gpui-fluent-ui/planner/)** · [Planner guide](docs/planner-design.md) · [Source](apps/planner/) |

## Build the demo apps

For local files and saved workspaces, build the desktop apps from source. Install Rust 1.100 or newer and the [build prerequisites](CONTRIBUTING.md#build-and-run), then clone the repository.

```sh
git clone https://github.com/ignito-dev/gpui-fluent-ui.git
cd gpui-fluent-ui
```

Run either command to compile and launch an app.

```sh
# Markdown opens the sample document
cargo run --locked --release -p fluent-markdown -- apps/markdown/sample.md

# Planner starts with a sample team
cargo run --locked --release -p fluent-planner
```

To compile without launching, run `cargo build --locked --release -p fluent-markdown` or `cargo build --locked --release -p fluent-planner`. Look for `fluent-markdown` and `planner` in `target/release/` (with `.exe` on Windows). You can also [build the WebAssembly demos](docs/browser-demos.md).

## Use it in your app

Add [gpui-fluent-ui](https://crates.io/crates/gpui-fluent-ui) to your `Cargo.toml`.

```toml
[dependencies]
gpui-fluent-ui = "=0.1.0-alpha.1"
```

Run `cargo run --locked -p gpui-fluent-ui --example hello` from the repository root. [hello.rs](crates/gpui-fluent-ui/examples/hello.rs) opens a window with one button. The default UI font is Segoe UI Variable Text, then Segoe UI, then bundled Selawik.

[Crate guide](crates/gpui-fluent-ui/README.md) · [Choose components](docs/feature-matrix.md) · [Translate labels](docs/localization.md)

## Project

[Contributing](CONTRIBUTING.md) · [Security](SECURITY.md) · [Changelog](CHANGELOG.md) · [Apache 2.0](LICENSE) · [Third-party licences](docs/licences.md)

This independent project is unaffiliated with Microsoft.
