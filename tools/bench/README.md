# `fluent-bench`

Workspace benchmark yardstick for `gpui-fluent-ui` (`publish = false`, never a
dependency of any published crate).

## Running Benchmarks

Build the release binary once, then run any suite individually. On a shared
benchmark machine, pass `--benchlock` (so builds take `LOCK_SH` and timed runs
take `LOCK_EX` on `~/.bench.lock`), or wrap `render` / `onscreen` in your host's
exclusive lock wrapper (e.g., `lockf -k ~/.bench.lock`). Do not combine an outer
lock wrapper with `--benchlock` (would deadlock).

```sh
# Build the bench binary
CARGO_BUILD_JOBS=4 cargo build --release -p fluent-bench

# 1. Size suite (deterministic byte/line counts; pass --skip-opt-z for a quick default-profile check)
CARGO_BUILD_JOBS=4 ./target/release/fluent-bench --benchlock size

# 2. Compile suite (prebuilds under LOCK_SH, timed runs under LOCK_EX via --benchlock)
CARGO_BUILD_JOBS=4 ./target/release/fluent-bench --benchlock compile --reps 5

# 3. Headless render suite (run under an exclusive lock on a shared host)
./target/release/fluent-bench render --reps 7

# 4. On-screen Metal suite (same scenarios as `render`; run under an exclusive lock)
./target/release/fluent-bench onscreen --reps 7

# 5. Standalone .app suite (builds under LOCK_SH, times under LOCK_EX via --benchlock)
CARGO_BUILD_JOBS=4 ./target/release/fluent-bench --benchlock app --reps 5
```

Reports go to `target/bench/<suite>.json` and `target/bench/<suite>.md`.
The host label defaults to the OS. Set `FLUENT_BENCH_HOST` to a public label
if you need to distinguish machines. Check reports for local paths and
machine details before sharing them.

## Comparing results

After the first run, move `target/bench` to `target/bench-before`. Repeat the
same suites on the same machine after the change, then compare the results.

```sh
# Compare two single suite JSON files
./target/release/fluent-bench compare target/bench-before/render.json target/bench/render.json

# Compare two benchmark directories (shows paired Headless vs On-Screen columns)
./target/release/fluent-bench compare target/bench-before target/bench

# Compare Headless vs On-Screen Metal for the same run
./target/release/fluent-bench compare --modes target/bench/render.json target/bench/onscreen.json
```

## Non-Default App Bench Hooks

`apps/gallery` and `apps/planner` define an opt-in `bench-hooks` feature (off by
default) used exclusively by the `app` suite:
- `FLUENT_BENCH_EXIT_AFTER_FIRST_FRAME`: quit immediately after the first frame is drawn and presented.
- `FLUENT_BENCH_VISIT_ALL_PAGES`: step Gallery through every destination page, then quit.
- `FLUENT_BENCH_SCROLL_LIST`: scroll Gallery's 100,000-row `VirtualList` and print per-frame intervals.
