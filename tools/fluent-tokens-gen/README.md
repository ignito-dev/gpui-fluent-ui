# fluent-tokens-gen

Generates `crates/fluent-tokens/src/generated.rs` from Microsoft's published
Fluent 2 token package, [`@fluentui/tokens`][pkg] — the same package Fluent UI
React v9 reads its tokens from.

The values are vendored as JSON, so regenerating the Rust needs no network and
no Node:

| File | What it holds | Produced by |
| --- | --- | --- |
| `fluent-tokens.json` | The resolved `webLightTheme`, `webDarkTheme` and `teamsHighContrastTheme` objects, the `typographyStyles` ramp, and the CSS variable name map. | `dump-tokens.mjs` |
| `brand-slots.json` | Which colour roles derive from which brand ramp slot, per appearance, plus the shipped `brandWeb` ramp. | `dump-brand-slots.mjs` |

Current contents: **`@fluentui/tokens` 1.0.0-alpha.25**.

## Regenerate the Rust (the common case)

```sh
python3 -I tools/fluent-tokens-gen/generate.py
cargo fmt -p fluent-tokens
cargo test -p fluent-tokens
```

`generate.py` is Python 3 with the standard library only, reads the two JSON
files next to it, and writes one file. There is no `build.rs`: the generator
runs at development time and its output is committed, so building the crate
needs neither Python nor the upstream package.

## Refresh against a newer upstream version

The package tarball is deliberately not in the repository. Fetch it into a
*fresh, empty* directory, keep these scripts outside it, and pass the extracted
`lib` folder as an argument — never run anything from inside the extracted tree.

```sh
work="$(mktemp -d)"
curl -sS -o "$work/tokens.tgz" \
  https://registry.npmjs.org/@fluentui/tokens/-/tokens-<version>.tgz
mkdir "$work/extract" && tar -xzf "$work/tokens.tgz" -C "$work/extract"

cd tools/fluent-tokens-gen
node dump-tokens.mjs      "$work/extract/package/lib" fluent-tokens.json
node dump-brand-slots.mjs "$work/extract/package/lib" brand-slots.json
cd - && python3 -I tools/fluent-tokens-gen/generate.py
```

Then update `UPSTREAM_VERSION` in `generate.py`, the version in the crate's
module docs, and run `cargo fmt -p fluent-tokens && cargo test -p fluent-tokens`.
`generate.py` refuses to run if `brand-slots.json` was dumped from a version it
does not expect, and refuses to emit anything if the upstream token set for a
fixed scale (radii, type sizes, spacing, durations, curves, shadows) has gained
or lost a token, so a renamed token is a loud error rather than a missing field.

## How the brand ramp mapping is discovered

Fluent's `createLightTheme`/`createDarkTheme` take a 16 step brand ramp and bake
its colours into roles; the resolved theme object no longer records which role
came from which slot. `dump-brand-slots.mjs` recovers that by building each
theme twice: once with the real ramp and once with a **sentinel ramp** whose 16
slots are `#ff0001` … `#ff0010`. Any role whose value matches sentinel slot *N*
is derived from brand slot *N*, and the sentinel value's alpha records whether
the role applies transparency on top.

For 1.0.0-alpha.25 this finds 49 brand-derived roles in light, the same 49 in
dark (reading different slots), and **none** in high contrast —
`createHighContrastTheme` takes no ramp, because that palette comes from the
operating system. Every match is a plain slot substitution at alpha 1.0; the
script flags anything else as an anomaly, and `generate.py` additionally asserts
that re-deriving the shipped palette from the shipped ramp reproduces it exactly.

## Naming and value rules the generator applies

* **Colour fields**: drop the leading `color`, then insert `_` at three
  boundaries — lowercase-or-digit to uppercase, digit to letter, and letter to
  digit — and lowercase. `colorNeutralBackground1Hover` becomes
  `neutral_background_1_hover`. Collisions are a hard error; there are none in
  1.0.0-alpha.25's 366 colour tokens.
* **Fixed scales** (radii, type sizes, line heights, weights, strokes, spacing,
  durations, curves, shadows) have their field names and doc comments written
  out in `generate.py`, because Fluent spells those ladders in ways
  (`borderRadius2XLarge`, `spacingHorizontalSNudge`) that no single rule renders
  idiomatically. Each map is checked against the upstream token set.
* **Colours** normalise to `0xRRGGBBAA` and are emitted as
  `gpui_kit::rgba(0x…).into()`, so GPUI performs the RGB to HSL conversion.
  Alpha is quantised to 8 bits, so `rgba(0, 0, 0, 0.4)` becomes `0x66`.
  `ColorTokens::roles()` is emitted with them: a lazy exact-size iterator over
  every role's upstream token name and value in upstream order. The struct is
  `#[non_exhaustive]` and has no other way to be walked, and the gallery's
  Colour page walks it.
* **Lengths** become `gpui_kit::px(…)`, durations `Duration::from_millis(…)`,
  font weights `gpui_kit::FontWeight(…)`, and `cubic-bezier(…)` a `CubicBezier`.
* **Shadows** become `Vec<BoxShadow>`, one entry per CSS layer, outermost first.
  CSS states a blur as a Gaussian diameter while renderers differ in what they
  call a blur radius; the CSS blur maps straight onto `blur_radius`, with spread
  0 and `inset` false.
* Anything unparseable fails with the token name. The generator never guesses.

## Deliberate omissions

* `fontFamilyBase`, `fontFamilyMonospace` and `fontFamilyNumeric` are not
  emitted. They are CSS font stacks naming Segoe UI, and this project ships its
  own faces (`crates/fluent-assets/assets/fonts`), so font selection belongs to `fluent-assets` and
  `fluent-theme` rather than to a raw token value.
* The `colorPalette*`/`colorStatus*` shared colour ramps *are* emitted, as
  ordinary colour roles; they are part of the 366.

[pkg]: https://www.npmjs.com/package/@fluentui/tokens
