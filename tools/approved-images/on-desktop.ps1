# Runs the approved-image test and keeps what it printed, for a run that is
# started on a Windows desktop from somewhere that cannot see it.
#
# Windows gives a process started over SSH or by a service no way to draw, on
# screen or off it, so the test skips every capture there. Start this in the
# signed-in session instead (a scheduled task that runs "only when the user is
# logged on", or whatever the machine has for it), hidden:
#
#   powershell -NoProfile -WindowStyle Hidden -ExecutionPolicy Bypass `
#       -File tools\approved-images\on-desktop.ps1 [-Filter /button/] [-Approve]
#   powershell -NoProfile -WindowStyle Hidden -ExecutionPolicy Bypass `
#       -File tools\approved-images\on-desktop.ps1 -CaptureOut C:\dumps\button
#
# It writes the test's output to target\approved-images.log and, when the run
# is over, its exit status to target\approved-images.done. Wait for the second
# file, then read the first.
#
# Without -Filter the whole set is run a part at a time by in-parts.ps1,
# because one process cannot hold it: the log then ends with a "total:" line
# for the whole run. With -Filter the cases it names run in one process.
#
# -Approve replaces the approved images for Windows with what this run draws:
# see docs/approved-images.md before using it. -CaptureOut writes a capture
# dump instead, for `fluent-approved-tool` to compare or approve elsewhere.
param(
    [string[]]$Filter = @(),
    [switch]$Approve,
    [string]$CaptureOut = "",
    [string]$Manifest = ""
)

$root = (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path
Set-Location $root
New-Item -ItemType Directory -Force (Join-Path $root "target") | Out-Null
$log = Join-Path $root "target\approved-images.log"
$done = Join-Path $root "target\approved-images.done"
Remove-Item $log, $done -ErrorAction SilentlyContinue

$capturing = $CaptureOut -ne ""
if ($capturing -and $Approve) {
    "on-desktop: -Approve and -CaptureOut are different runs; give one" | Set-Content -Path $log -Encoding UTF8
    "exit 1" | Out-File -Encoding ascii $done
    exit 1
}

# Set for this process and the test it starts, and for nothing after it.
if ($Approve) { $env:FLUENT_APPROVE = "1" } else { $env:FLUENT_APPROVE = "" }
if ($capturing) {
    New-Item -ItemType Directory -Force $CaptureOut | Out-Null
    $env:FLUENT_CAPTURE_OUT = (Resolve-Path $CaptureOut).Path
} else {
    $env:FLUENT_CAPTURE_OUT = ""
}
if ($capturing -and $Manifest -ne "") {
    $env:FLUENT_CAPTURE_MANIFEST = (Resolve-Path $Manifest).Path
} else {
    $env:FLUENT_CAPTURE_MANIFEST = ""
}

$filters = @($Filter | Where-Object { $_ -ne "" })
if ($filters.Count -gt 0) {
    $exe = "cargo"
    $exeArgs = @("test", "-p", "fluent-gallery", "--test", "approved", "--") + $filters
} else {
    $parts = Join-Path $PSScriptRoot "in-parts.ps1"
    $exe = "powershell"
    $exeArgs = @("-NoProfile", "-ExecutionPolicy", "Bypass", "-File", $parts)
    if ($Approve) { $exeArgs += "-Approve" }
    if ($capturing) { $exeArgs += @("-CaptureOut", $env:FLUENT_CAPTURE_OUT) }
}
# Invoke directly without cmd /c so filter arguments are never shell-parsed.
& $exe @exeArgs 2>&1 | ForEach-Object { "$_" } | Set-Content -Path $log -Encoding UTF8
"exit $LASTEXITCODE" | Out-File -Encoding ascii $done
