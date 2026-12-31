# AGENTS.md

For people and coding agents changing this library. To build an application
with it, use [the skill](skills/gpui-fluent-ui/SKILL.md) instead.

Read [CONTRIBUTING.md](CONTRIBUTING.md) first. Before adding or changing a
component, read [Adding a component](docs/adding-a-component.md). This page
points to them and keeps only what is easy to miss.

## Layout

| Path | What it holds |
| --- | --- |
| `crates/gpui-fluent-ui` | The crate applications depend on: re-exports, `init`, examples |
| `crates/fluent-components` | The components, one file each, with their behaviour tests |
| `crates/fluent-theme`, `fluent-tokens` | The theme and Fluent's token values |
| `crates/fluent-assets`, `fluent-icons` | Bundled icons and fonts; every Fluent icon |
| `apps/gallery` | A page per component, the reference and picture suites, the accessibility audit |
| `apps/planner`, `apps/markdown` | Whole applications |
| `docs/components` | One guide per component |
| `reference` | The Fluent UI React reference the components are measured against |
| `skills` | The skill for applications |

Behaviour (focus, keys, dismissal, roles) comes from `gpui_kit::base`. This
library adds Fluent's presentation, and behaviour only where Base has none.
The `gpui-kit` and `gpui-base` versions are pinned exactly; see
[Releasing](docs/releasing.md).

## Adding a component

Four files and three registry lines, then its guide, picture and
accessibility notes: [Adding a component](docs/adding-a-component.md).

- A registry line is added, never edited or sorted.
- Every public item has a `///` line. Keep the API backwards compatible.
- A desktop control with no web counterpart follows
  [the desktop page guide](docs/approved-images.md#a-desktop-page).
- Add the guide as [Writing a page](docs/components/README.md#writing-a-page)
  says, and a row to the table in the skill. `scripts/check-skill.sh` fails
  until it is there. It checks that every guide is in the
  table, that file links and literal `features = [...]` lists are real, and
  the manifests. It doesn't check API names or which row a guide is in: put a
  name that matters in a compiled Rust block.
- After changing the skill, copy `skills/gpui-fluent-ui/` to
  `crates/gpui-fluent-ui/agents/`, which the published crate carries.
- A guide or skill that names something a change removes or renames changes
  with it.

## Checks

Run what covers your change; before a pull request, the full set in
[CONTRIBUTING.md](CONTRIBUTING.md#check-your-changes).

```sh
cargo test --locked -p fluent-components --test <id>
cargo clippy --locked --workspace --all-targets -- -D warnings
git ls-files -z '*.rs' | xargs -0 rustfmt --edition 2024 --check
cargo test --locked --doc -p gpui-fluent-ui --all-features
cargo test --locked -p gpui-fluent-ui --features test-support --test skill_testing
cargo test --locked -p gpui-fluent-ui --features test-support --example app_shell
scripts/check-component-features.sh
scripts/check-skill.sh
```

- Use `rustfmt`, not `cargo fmt --all`: it skips modules declared by the
  registry macro.
- A bug fix comes with a regression test.
- Doc tests compile the guides and the skill's examples.
- The testing page of the skill is a copy of `tests/skill_testing.rs`.

## Reference and approved images

- A component with a React counterpart matches `reference/` in light, dark and
  high contrast: `cargo test -p fluent-gallery --test reference -- /<id>/`.
  Fix the component; don't widen a tolerance. A real difference is recorded
  with its cause: [Known differences](docs/adding-a-component.md#known-differences).
- The approved-image tests compare pixels on each platform and skip without
  their image bundle: [Approved images](docs/approved-images.md). Approve new
  pictures only for a change that is meant to look different, and look at
  each one.
- The guides' pictures are generated:
  [Make its picture](docs/components/README.md#make-its-picture).

## Writing style

Code is simple. Documentation and comments use short, plain sentences: say
what a thing does and when to use it. Take every fact from the source and the
tests. Gallery pages carry a name and one sentence.
