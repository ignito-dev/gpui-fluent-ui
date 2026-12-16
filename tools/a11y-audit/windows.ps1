# windows.ps1 -Binary <fluent-gallery.exe> -Page <slug> -Out <out.txt> [-Invoke <name>] [-Wait <s>] [-Launcher <cmd>]
#
# Starts the gallery on one page on the signed-in desktop and writes the UI
# Automation tree of its window to <out.txt>: what Narrator and NVDA are given.
# With -Invoke, also invokes the element of that name and writes the tree
# again to <out>.clicked.txt.
#
# By default, runs directly in the current signed-in Windows desktop session.
# When invoked from a headless/SSH session (session 0, where UI Automation
# cannot see desktop windows), pass -Launcher <path> or set
# $env:A11Y_DESKTOP_LAUNCHER to a helper executable/script that launches a
# command inside the interactive desktop session. Only the Gallery process
# started by this script is stopped at the end.
param(
  [Parameter(Mandatory = $true)][string]$Binary,
  [Parameter(Mandatory = $true)][string]$Page,
  [Parameter(Mandatory = $true)][string]$Out,
  [string]$Invoke = '',
  [int]$Wait = 40,
  [string]$Launcher = $env:A11Y_DESKTOP_LAUNCHER
)
$ErrorActionPreference = 'Stop'
$Binary = (Resolve-Path $Binary).Path
$Out = [System.IO.Path]::GetFullPath($Out)
$dir = Split-Path $Out
New-Item -ItemType Directory -Force $dir | Out-Null
$clicked = $Out -replace '\.txt$', '.clicked.txt'
Remove-Item $Out, "$Out.err", "$Out.part", $clicked -ErrorAction SilentlyContinue

$argsFile = Join-Path $dir "uia-args-$Page.json"
$walker = Join-Path $PSScriptRoot 'uia-dump.ps1'

$existingPids = @(Get-Process | Where-Object { $_.Path -eq $Binary } | Select-Object -ExpandProperty Id)
$startedPid = $null

function Stop-StartedGallery {
  if ($null -ne $startedPid) {
    Stop-Process -Id $startedPid -Force -ErrorAction SilentlyContinue
    return
  }
  $newProcs = @(Get-Process | Where-Object { $_.Path -eq $Binary -and ($existingPids -notcontains $_.Id) })
  foreach ($proc in $newProcs) {
    Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
  }
}

try {
  if ([string]::IsNullOrWhiteSpace($Launcher)) {
    $gallery = Start-Process -FilePath $Binary -ArgumentList @('--page', $Page) -PassThru
    $startedPid = $gallery.Id
    [ordered]@{
      ProcessId = $startedPid
      ProcessPath = $Binary
      ExcludePids = $existingPids
      Out = $Out
      Invoke = $Invoke
      Wait = $Wait
    } | ConvertTo-Json | Set-Content -Encoding UTF8 $argsFile
    & powershell.exe -NoProfile -ExecutionPolicy Bypass -File $walker -ArgsFile $argsFile
  } else {
    & $Launcher $Binary --page $Page | Out-Null
    if ($LASTEXITCODE -ne 0) { throw "desktop launcher '$Launcher' could not start $Binary" }
    $startDeadline = (Get-Date).AddSeconds(10)
    while ((Get-Date) -lt $startDeadline) {
      $newProc = Get-Process | Where-Object {
        $_.Path -eq $Binary -and ($existingPids -notcontains $_.Id)
      } | Select-Object -First 1
      if ($newProc) {
        $startedPid = $newProc.Id
        break
      }
      Start-Sleep -Milliseconds 250
    }
    # The walker reads its arguments from a file so names with Unicode or
    # spaces survive launcher invocation intact.
    [ordered]@{
      ProcessId = $startedPid
      ProcessPath = $Binary
      ExcludePids = $existingPids
      Out = $Out
      Invoke = $Invoke
      Wait = $Wait
    } | ConvertTo-Json | Set-Content -Encoding UTF8 $argsFile
    & $Launcher powershell.exe -NoProfile -WindowStyle Hidden -ExecutionPolicy Bypass -File $walker -ArgsFile $argsFile | Out-Null
    if ($LASTEXITCODE -ne 0) { throw "desktop launcher '$Launcher' could not start $walker" }
  }

  $deadline = (Get-Date).AddSeconds(4 * $Wait + 30)
  while ((Get-Date) -lt $deadline) {
    if (Test-Path $Out) { break }
    if (Test-Path "$Out.err") { throw "uia-dump.ps1: $(Get-Content -Raw "$Out.err")" }
    Start-Sleep -Milliseconds 500
  }
  if (-not (Test-Path $Out)) { throw "no tree within $(4 * $Wait + 30)s" }
  Write-Output "wrote $Out"
  if ($Invoke -and (Test-Path $clicked)) { Write-Output "wrote $clicked" }
} finally {
  Stop-StartedGallery
  Remove-Item $argsFile -ErrorAction SilentlyContinue
}
