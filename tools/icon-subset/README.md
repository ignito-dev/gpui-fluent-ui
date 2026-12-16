# icon-subset

Builds `crates/fluent-assets/assets/icons/` and
`crates/fluent-assets/src/icon_name.rs` from
[`icons.txt`](icons.txt).

Fluent System Icons ships 22,143 SVGs. A Fluent GPUI application needs a
few dozen, so this tool copies only the manifest's entries into the repository
and generates the `IconName` enum from the same manifest in the same run. The
enum and the files on disk therefore cannot drift:
`crates/fluent-assets/assets/icons/` is generated output, and an SVG there that
the manifest no longer lists is deleted. The icons live inside the crate so
that `cargo package` carries them.

## Adding an icon

1. **Find the upstream name.** Icons are named `<name>_<size>_<variant>.svg` in
   the npm package `@fluentui/svg-icons`, and `ic_fluent_<name>_<size>_<variant>.svg`
   in the [GitHub repository](https://github.com/microsoft/fluentui-system-icons).
   Browse either, or the [icon catalog](https://github.com/microsoft/fluentui-system-icons/blob/main/icons.md).
   Prefer the **20px** `regular` variant, and `filled` only where a control
   needs the solid counterpart of a glyph it already uses (as checkbox and
   radio do). Add another size only where Fluent UI React v9's own component
   imports the glyph at that size (`Checkmark12Filled`, `ChevronUp16Regular`):
   those are separate designs, and the 20px glyph scaled down does not match
   them. Everything else scales the 20px glyph.

   Look first: the glyphs the Core components import are already bundled,
   under "Core components" in `icons.txt`.

2. **Add a line to `icons.txt`:**

   ```
   people-team            people_team_20_regular.svg
   ```

   The local name is kebab-case and becomes both
   `crates/fluent-assets/assets/icons/people-team.svg` and
   `IconName::PeopleTeam`. Keep it in the section it belongs to.

3. **Get the package and run the tool.** Download and unpack the tarball into a
   directory of its own, then pass that package root:

   ```sh
   mkdir -p /tmp/fluent-icons && cd /tmp/fluent-icons
   curl -sSO https://registry.npmjs.org/@fluentui/svg-icons/-/svg-icons-1.1.347.tgz
   tar -xzf svg-icons-1.1.347.tgz          # extracts ./package/
   cd -
   python3 -I tools/icon-subset/subset_icons.py /tmp/fluent-icons/package
   ```

   The script writes nothing unless every manifest entry resolves, and it names
   the ones that did not. If the version moved on, bump it in the command and in
   `crates/fluent-assets/assets/LICENSES.md`.

4. **Check it in** together with the regenerated `icon_name.rs`, and run
   `cargo test -p fluent-assets`, which asserts that every `IconName` variant
   resolves to bytes the asset source actually returns.

The package is untrusted input: run the script with `python3 -I`, keep the
extracted tarball out of the repository, and never pass a directory that also
holds scripts. The tool reads only the file names the manifest asks for, and
rejects an SVG that is not a plain glyph document.

## The full set

`all_icons.py` packs every icon of the package, not a manifest's, into the
`fluent-icons` crate, which `fluent-assets` and `gpui-fluent-ui` re-export
behind their opt-in `all-icons` feature. It pins one version of `@fluentui/svg-icons` and its sha512, and
regenerates `crates/fluent-icons/data/rows.bin`, `data/chunks.bin` and
`src/generated.rs` in one command:

```sh
python3 -I tools/icon-subset/all_icons.py ~/.cache/fluent-svg-icons-1.1.348
```

The directory must be new or empty and outside the repository; the script
downloads the tarball into it, checks the hash, and reads the SVGs straight out
of the tarball in memory, extracting and executing nothing. With a tarball you
downloaded yourself, pass `--tarball <svg-icons-VERSION.tgz>` instead. It
checks every SVG as `subset_icons.py` does, writes nothing unless all of them
pass, and decompresses what it packed to compare with the original before it
writes. Then run `cargo test -p fluent-icons`, which inflates every icon.

To move to a newer package, change `VERSION` and `INTEGRITY` at the top of the
script (the integrity is the `dist.integrity` the registry publishes for that
version), rerun it, and update the version in
`crates/fluent-icons/LICENSES.md` and its README. The two sets are pinned
separately: the curated subset at 1.1.347, the full set at 1.1.348.

## Hand-authored glyphs

`hand-authored/` holds the four window caption glyphs
(`window-minimize`, `window-maximize`, `window-restore`, `window-close`) that
the project's custom title bar needs on Windows and Linux. **These are not from
Fluent System Icons.** That set has no caption glyphs: it carries
`maximize_20_regular` as a 20px solid-path application icon, but no minimize,
restore or close drawn in the caption idiom, and nothing at 10px. Rather than
mix in differently drawn upstream icons, these four are drawn to the Windows
caption convention — 10x10, 1px `currentColor` strokes, `fill="none"`: a line, a
square, two offset squares, and an X. They carry no third-party licence.

Treat them as source, not output: edit the file in `hand-authored/` and rerun
the script, not the copy in `crates/fluent-assets/assets/icons/`.
