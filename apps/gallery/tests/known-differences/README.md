# Known differences from the reference

The reference suite (`cargo test -p fluent-gallery --test reference`) compares
every case with the measured Fluent UI React v9 reference. A case passes when
its mismatches are exactly the ones listed here. It fails on a mismatch that is
not listed, and on a listed one that no longer occurs: fix the component and
remove the line, never the other way round.

One file per component, `<id>.txt`, holding only that component's cases. A
component with no known difference has no file. One difference per line:

```text
<theme> <case> <property> [os=<os>]  # why it is there
```

- `<theme>` is `light`, `dark` or `high-contrast`. A difference in all three
  is three lines.
- `<case>` is the case's name and `<property>` the property the suite reports
  the mismatch under, both exactly as `target/fluent-snapshot/report.md`
  prints them.
- The reason after `#` is required. It says what causes the difference, not
  that there is one: what GPUI or the platform does, where (a file and line of
  GPUI or GPUI Kit when that is the cause), and why the component cannot
  change it. A longer explanation goes in a comment block above the lines.
- `os=<os>` (`linux`, `macos` or `windows`) marks a difference that comes from
  the platform's text system or its renderer (each has its own shaders: wgpu
  on Linux, Metal on macOS, Direct3D on Windows) and has only been seen on
  that one. There the line is exact like any other; elsewhere it is allowed
  and not required. Two platforms that show it have a line each.
- For a CoreText difference seen on only one Mac architecture, use
  `os=macos-aarch64` for Apple Silicon or `os=macos-x86_64` for Intel.
  Use `os=macos` alone when the difference occurs on both.
- A line whose check reads a reference PNG is likewise not required where
  `reference/captures/` is absent.

A difference is listed only when the component cannot be made to match: the
cause is in GPUI, GPUI Kit or the platform. A check is never loosened to make
a case pass, and a tolerance is never widened for one case; the tolerances are
the named constants at the top of `apps/gallery/tests/reference/checks.rs`.

The one other case is High Contrast, where the reference's own colours are
unreadable or invisible on a system colour (for example, white on `Highlight`
or a focus ring in the same colour as the fill). There the component uses the
paired system colour instead, the difference is listed in the same file, and
its reason after `#` says that the component chose it and why.
