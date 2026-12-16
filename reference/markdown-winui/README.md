# Markdown for WinUI 3

A native Windows comparison for the [GPUI Markdown example](../../apps/markdown).
Both start in a dark 920 × 780 window with a blank tab. They share a
[short sample](../../apps/markdown/sample.md) for comparing the source and
preview at the same zoom.

## Build and run

Use Windows 11 x64, the .NET 10 SDK and the Visual Studio WinUI development
workload. Run these PowerShell commands from the repository root.

```powershell
dotnet publish reference/markdown-winui/MarkdownWinUI.csproj -p:Platform=x64 -c Release -r win-x64 --self-contained true -o dist/markdown-winui
.\dist\markdown-winui\MarkdownWinUI.exe apps\markdown\sample.md
```

Omit the file argument to start with an empty document. The app runs
unpackaged. Keep the executable together with the other files in its publish
folder. The Windows CI artifact includes a copy of the sample.

## Compare the apps

- Select a phrase and click **Bold** or press Ctrl+B. Repeat to remove the
  markers. The toolbar also applies headings, lists, italic (Ctrl+I),
  strikethrough, links (Ctrl+K) and inline code.
- Press Ctrl+Shift+V to switch between editing and previewing. Zoom with
  Ctrl+= or Ctrl+− and reset with Ctrl+0. The status bar counts the Markdown
  source in either mode.
- Open another tab with Ctrl+N or Ctrl+T. Ctrl+Tab and Ctrl+Shift+Tab switch
  tabs. Each keeps its own TextBox, selection, undo history and preview mode.
- Use Ctrl+O, Ctrl+S or Ctrl+Shift+S to open, save or save as. New files
  use UTF-8 and CRLF. Existing UTF-8 files keep their byte order mark and
  LF or CRLF line endings. Mixed endings become CRLF.
- Close a modified tab with Ctrl+W or close the window to check the
  Save, Discard and Cancel choices.

The preview uses Markdig and native WinUI text and layout controls. It
shows link labels and image descriptions without fetching external content.
The two apps have separate Markdown parsers and native text layout, so line
wrapping and less common syntax can differ.
