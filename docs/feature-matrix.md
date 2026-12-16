# Choosing component features

Use the defaults for the standard controls and bundled UI fonts. To keep the
controls with system fonts, disable defaults and enable `all-components`.
For a smaller build, name the components your application uses.

```toml
[dependencies]
gpui-fluent-ui = { version = "=0.1.0-alpha.1", default-features = false, features = ["button", "findbar", "virtual_list"] }
```

Feature names match the Rust modules in
[`gpui_fluent_ui::component`](../crates/fluent-components/src/registry.rs).
For example, use `title_bar` for `TitleBar` and `app_frame` for
`component::layout::AppFrame`. The [facade manifest](../crates/gpui-fluent-ui/Cargo.toml)
lists the features in `all-components`.

| Defaults | Features to request | Available API |
| --- | --- | --- |
| On | None | Standard controls with the default font stack and bundled Inter available |
| Off | None | GPUI, Base, assets, tokens, theme, initialization and shared primitives such as text, icons, layout and the window surface |
| Off | `button` | Core plus `Button` and its loading `Spinner` |
| Off | `field` | Field, InfoLabel, Label and Popover. Enable the control inside the field separately. |
| Off | `timepicker` | TimePicker and Input, without the dropdown or menu stack |
| Off | `editor` | Editor, Input, PoliteStatus and VirtualList. The announcement host works without Dropdown. |
| Off | `datepicker` | `DatePicker` and its dependencies, including `Calendar` |
| Off | `findbar`, `virtual_list` | Search and virtualized results |
| Off | `app_frame`, `title_bar` | Application frame and window title bar |
| Off | `all-components` | Full component catalogue using system UI fonts |
| Either | `charts` | Adds `component::chart` and GPUI Kit's styled chart dependency |

Cargo combines feature requests. A composite control enables the components
it depends on. Declare each component you import directly so a change to
another control's implementation cannot remove an API you use.

Add `bundled-fonts` to a subset for the default UI font stack. The theme
tries Segoe UI Variable Text, then Segoe UI, then bundled Selawik. See
[Choose a typeface](../crates/gpui-fluent-ui/README.md#choose-a-typeface)
to select Inter explicitly.
`bundled-mono-font`, `all-icons` and `test-support` remain separate choices.
Use `test-support` in development dependencies for UI tests.

## Checking a consumer build

Run these commands with Bash, Cargo and Python 3. The second run includes a
separate check for every component feature.

```sh
scripts/check-component-features.sh
scripts/check-component-features.sh --each
```

The script creates a temporary workspace whose only direct dependency is
the local facade. It seeds a private lockfile from the repository, shares
the repository's target directory unless `CARGO_TARGET_DIR` is set, and
removes the consumer on exit. This keeps gallery and test features out of
the consumer's dependency graph.

The checks import public APIs, inspect bundled font features, and require
Rust to reject specific disabled imports. For example, the core build
must reject `Button`, and both aggregate builds must reject `chart`.
