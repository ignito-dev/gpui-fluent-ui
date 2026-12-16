# a11y-audit: what each platform's accessibility API is given

The gallery's audit test (`apps/gallery/tests/accessibility/`) checks the
AccessKit tree GPUI builds. These scripts read what reaches the platform's
own accessibility API, through AccessKit's adapter, from a running gallery:
the tree a screen reader would walk. Each takes the gallery binary and a page
and writes the tree as text, one object a line, indented by depth.

None of them runs a screen reader or says what one would speak.

| platform | script | API | reads |
| --- | --- | --- | --- |
| Linux | `linux.sh` (+ `atspi-dump.py`) | AT-SPI over D-Bus | yes, under Xvfb |
| Windows | `windows.ps1` (+ `uia-dump.ps1`) | UI Automation | yes, on the signed-in desktop |
| macOS | `macos.sh` (+ `ax-dump.swift`) | AX (`AXUIElement`) | only where the reader is trusted for Accessibility (not trusted in headless SSH sessions) |

Build the gallery first: `cargo build -p fluent-gallery`.

## Linux

```sh
tools/a11y-audit/linux.sh target/debug/fluent-gallery button out/button.txt
tools/a11y-audit/linux.sh target/debug/fluent-gallery menu out/menu.txt --click 'Menu#2'
```

Needs `Xvfb`, `dbus-run-session`, `gdbus`, `/usr/libexec/at-spi-bus-launcher`
(at-spi2-core) and `python3-dbus`; no pyatspi, no root. The script starts
Xvfb, a D-Bus session of its own, the AT-SPI bus and registry; sets the
session's `org.a11y.Status IsEnabled` to true, as Orca does; starts the
gallery; and dumps once the tree stops changing (`A11Y_WAIT`, default 25 s).

AccessKit's Linux adapter watches `IsEnabled` and connects to the AT-SPI
bus when it is true. GPUI then activates accessibility and redraws the
window. An empty window in the dump can indicate that the adapter has yet
to connect.

`--click NAME` does the first action of the object named NAME (what a screen
reader's "activate" does) and writes `<out>.clicked.txt`; `NAME#N` picks the
Nth such object. The gallery's output is in `<out>.log`, D-Bus's in
`<out>.session.log`.

AccessKit's AT-SPI server answers `GetRole` but not `GetRoleName`, and its
`GetLocalizedRoleName` is the role description, mostly empty; the dumper maps
the role number with AT-SPI's table. AT-SPI carries no level, row or column
index; places and sizes appear as the `posinset` and `setsize` attributes.
No node ever shows `expandable` or `expanded`: AccessKit's adapter does not
set them (`accesskit_atspi_common-0.21.2/src/node.rs:300-388`), so their
absence in a dump is the adapter's, not the component's.

## Windows

Check that the menu, accordion, tree, navigation and popover triggers open
and close through UI Automation with `tools\a11y-audit\expand-collapse.ps1`.
It launches the debug gallery for each page on the signed-in desktop.
Pass `-Binary` to use a different gallery build.

In a signed-in Windows desktop session:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File tools\a11y-audit\windows.ps1 `
  -Binary target\debug\fluent-gallery.exe -Page button -Out target\a11y\button.txt
... -Page dialog -Out target\a11y\dialog.txt -Invoke 'Open dialog…'
```

By default `windows.ps1` starts the gallery and the walker (`uia-dump.ps1`)
directly in the current signed-in desktop session, waits for the output file,
and stops only the gallery process it launched. An SSH session runs in session 0
and has no desktop (UI Automation sees only its own session's windows); to run
remotely over SSH, pass `-Launcher <path>` or set `A11Y_DESKTOP_LAUNCHER` to a
helper that starts commands in the interactive desktop session. The raw view is
walked. `-Invoke NAME` invokes the first element so named (or expands it, for
a combo box) and writes `<out>.clicked.txt`; `NAME#N` picks the Nth.

UIA's `PositionInSet`, `SizeOfSet` and `Level` came after the managed
`System.Windows.Automation` client, which does not know them. The walker makes
the properties by id through a non-public constructor, but the client answers
NotSupported for them, so they are not read; the top of each dump says so.
Reading them would need the COM `IUIAutomation` interface, which PowerShell
cannot call without a compiled interop.

## macOS

On macOS:

```sh
tools/a11y-audit/macos.sh target/debug/fluent-gallery button target/a11y/button.txt
```

The gallery runs from a minimal `.app` made under `$A11Y_APPS` (default
`${TMPDIR:-/tmp}/gpui-fluent-a11y`); `ax-dump.swift` is compiled there and walks
the application's `AXUIElement`. Reading another app's tree needs the reading
process to be trusted for Accessibility. When it is not, the output says so,
with `AXIsProcessTrusted()` and the error of the first read, and the script
exits 2. It never asks for the permission or changes privacy settings.

If the dump reports `AXError -25211`, check Accessibility permissions for
the terminal or SSH launcher running the script.
