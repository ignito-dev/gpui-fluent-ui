# Markdown

From the [repository root](../../README.md#build-the-demo-apps), build and open the sample document.

```sh
cargo run --locked --release -p fluent-markdown -- apps/markdown/sample.md
```

Select a few words and choose **Bold**, then switch to **Preview**. Choose **Edit** to return to the source.

The [browser demo](https://ignito-dev.github.io/gpui-fluent-ui/markdown/) keeps tabs in memory. Copy your work before reloading or closing the page. Images display their alt text. Use the desktop app to open and save files or insert local images.

## Desktop app

| Source | Preview |
| --- | --- |
| ![Markdown source on Linux](../../docs/captures/markdown/source.png) | ![Rendered Markdown on Linux](../../docs/captures/markdown/preview.png) |

Each tab keeps its own selection, undo history and preview mode. New tabs
take their title from the first line. A dot marks unsaved changes.

Select text and use the toolbar to apply a heading, list, bold, italic,
strikethrough, link or inline code. Headings and lists affect whole lines.
With no selection, inline formatting selects a placeholder you can type over.

| Action | Windows and Linux | macOS |
| --- | --- | --- |
| New tab, open, close tab | Ctrl+N, Ctrl+O, Ctrl+W | ⌘N, ⌘O, ⌘W |
| Save, save as | Ctrl+S, Ctrl+Shift+S | ⌘S, ⌘⇧S |
| Bold, italic, link | Ctrl+B, Ctrl+I, Ctrl+K | ⌘B, ⌘I, ⌘K |
| Insert image | Ctrl+Shift+I | ⌘⇧I |
| Toggle preview | Ctrl+Shift+V | ⌘⇧V |
| Zoom in, out, reset | Ctrl+=, Ctrl+−, Ctrl+0 | ⌘=, ⌘−, ⌘0 |
| Next, previous tab | Ctrl+Tab, Ctrl+Shift+Tab | Ctrl+Tab, Ctrl+Shift+Tab |

Files are UTF-8. Saving retains a byte-order mark if present and preserves LF
or CRLF line endings. Files containing both are saved with CRLF. The status bar
counts characters in the source, with one character per line break. Preview
uses native text and images. Links are inert and embedded HTML does not run.

## Images

Choose **Edit → Insert image** or the picture button. Select text first to
use it as the alt text. Otherwise the editor selects the filename stem so
you can type a description. The editor links to the file without copying it.
Save the document first and keep images beside it or in a subfolder for
portable relative paths. Other selections use an absolute path.

Preview shows local PNG, JPEG, GIF, WebP and SVG images on their own lines,
scaled to fit the column. Both `![Coast](photos/coast.png)` and reference
syntax such as `![Coast][photo]` with a separate `[photo]: photos/coast.png`
definition work. Missing files, unsupported formats and remote URLs show
alt text. Preview does not download remote images.

## Build and test

Run these commands from the workspace root on Windows, macOS or Linux.
Omit the sample path to start with an empty tab.

```sh
cargo run --locked -p fluent-markdown -- apps/markdown/sample.md
cargo test --locked -p fluent-markdown
```

All five formats are enabled by default. To accept only PNG and JPEG, run
`cargo run --locked -p fluent-markdown --no-default-features --features png,jpeg`.
The other feature names are `gif`, `webp` and `svg`. These switches control
the editor's accepted extensions. GPUI 0.3.0 still includes its decoders.

On Linux, regenerate the screenshots above at the default window size and
100% zoom. The app uses the Fluent UI font stack for controls and preview
text, and bundles JetBrains Mono ExtraLight for Markdown source and code.

```sh
MARKDOWN_PICTURES=docs/captures/markdown cargo test --locked -p fluent-markdown sample_pictures
```

## Compare with WinUI 3

On Windows, [build the C# app](../../reference/markdown-winui) or download
`markdown-winui-x64` from a Windows CI run and extract the complete folder.
Open the same sample in each app at 100% zoom and compare both the source and
preview at the default window size. Try formatting a selection, switching tabs,
then cancelling a close. Use **Save as** for separate copies if editing in both.

The GPUI preview uses `markdown` and the WinUI preview uses Markdig, so some
extended syntax and typography can differ. The WinUI reference still shows
image alt text and has no image picker.
