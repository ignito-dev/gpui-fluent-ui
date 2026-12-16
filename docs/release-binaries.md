# Package Markdown and Planner

For this alpha, [try the browser demos](../README.md#try-the-demos) or
[build the desktop apps from source](../README.md#build-the-demo-apps).
The desktop packaging workflow is disabled on the public repository.
These instructions cover testing archives in a fork with the workflow enabled.

- Open **Markdown** (`fluent-markdown`) and choose **File → Open** to load
  [sample.md](../apps/markdown/sample.md). Try **Preview** and **Edit**.
- Open **Planner** (`planner`) to explore the team demo. In **Settings**,
  turn on **Single-user mode** to start with an empty Inbox. The app stores
  the two workspaces separately on your device.

## Pick an archive

Download the archive for your system and `SHA256SUMS.txt` from the same
workflow run. Archive names start with `gpui-fluent-apps-<tag>-`.

| Platform | Filename ending | Build runner |
| --- | --- | --- |
| Linux (x86_64) | `x86_64-unknown-linux-gnu.tar.gz` | `ubuntu-24.04` |
| macOS (Apple Silicon) | `aarch64-apple-darwin.tar.gz` | `macos-15` |
| Windows (x86_64) | `x86_64-pc-windows-msvc.zip` | `windows-2025` |

These binaries are **unsigned**. macOS Gatekeeper and Windows SmartScreen
may warn when you launch them. Platform requirements follow GPUI Kit 1.0
and GPUI 0.3.0. Linux needs a Vulkan driver.

## Check the download

Run the command for your system in the folder with the archive and
`SHA256SUMS.txt`. On Windows, substitute your release tag and compare the
reported hash with the ZIP entry in `SHA256SUMS.txt`.

```sh
# Linux
sha256sum -c --ignore-missing SHA256SUMS.txt

# macOS
grep 'aarch64-apple-darwin' SHA256SUMS.txt | shasum -a 256 -c -
```

```powershell
# Windows
Get-FileHash .\gpui-fluent-apps-v0.1.0-alpha.1-x86_64-pc-windows-msvc.zip -Algorithm SHA256
```

Extract the archive into its own folder. On Windows, both executables have
an `.exe` extension. Alongside the apps you'll find `sample.md`, a quick-start
`README.md`, the project `LICENSE`, [photo credits](../apps/showcase-assets/PHOTOS.md)
and [third-party notices](licences.md) covering the fonts, icons and tokens.
Markdown includes JetBrains Mono ExtraLight for source and code.

## Test the packaging workflow

The [release workflow](../.github/workflows/release.yml) builds each app
separately with `cargo build --locked --release`. This keeps Markdown's
`all-icons` feature out of Planner. To test all three platforms and leave
GitHub Releases unchanged, choose **Actions → Release Binaries → Run workflow**
with **publish_release** unchecked, or run

```sh
gh workflow run release.yml -f tag=v0.1.0-alpha.1 -f publish_release=false
```

The workflow builds the selected ref. In a manual run, the tag input names
the archives. On a branch, it defaults to `dev-<short-sha>` for a dry run.
Each platform verifies its archive and uploads it with a checksum file.
Download the workflow artifacts using the run ID shown in Actions.

```sh
gh run download <run-id> --dir /tmp/gpui-fluent-dry-run
```

Check each checksum inside the corresponding `gpui-fluent-apps-<target>`
folder. Open both apps on each platform and try the steps above.

## Prepare a draft GitHub release

To include binaries in a future draft, select the release commit and
supply a tag for that commit. Pushing a tag alone does not build binaries.

```sh
gh workflow run release.yml -f tag=v0.1.0-alpha.1 -f publish_release=true
```

After all three builds succeed, the workflow verifies the combined
`SHA256SUMS.txt` and attaches it and the three archives to the draft.
Tags with a prerelease suffix such as `v0.1.0-alpha.1` are marked as
prereleases. A rerun replaces the draft's files and notes. The workflow
stops if the release is already public. Review the draft and publish
manually when ready.
