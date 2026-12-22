# Run in a signed-in session. Pass -Prebuilt with a packaged test executable
# to run without Cargo. The foreground exit code includes skipped or missing
# cases. A full run uses in-parts.ps1 to bound GPU memory use.
# Use -Approve to replace images or -CaptureOut to write a dump.
param(
    [string]$Prebuilt = "",
    [string[]]$Filter = @(),
    [switch]$Approve,
    [string]$CaptureOut = "",
    [string]$Manifest = ""
)

if ($Prebuilt) { $Prebuilt = (Resolve-Path -LiteralPath $Prebuilt -ErrorAction Stop).Path }
$root = (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path
Set-Location $root
$capturing = $CaptureOut -ne ""
if ($capturing -and $Approve) {
    throw "Specify only one of -Approve and -CaptureOut"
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
if (!$filters.Count) {
    & (Join-Path $PSScriptRoot "in-parts.ps1") -Prebuilt $Prebuilt -Approve:$Approve -CaptureOut $CaptureOut
    exit $LASTEXITCODE
}
if ($Prebuilt) {
    $exe = $Prebuilt
    $exeArgs = $filters
} else {
    $exe = "cargo"
    $exeArgs = @("test", "--locked", "-p", "fluent-gallery", "--test", "approved", "--") + $filters
}
$complete = $false
& $exe @exeArgs 2>&1 | ForEach-Object {
    "$_"
    if ("$_" -match '^test result: ok[.] [1-9][0-9]* passed; 0 failed; 0 ignored;') { $complete = $true }
}
if ($LASTEXITCODE) { exit $LASTEXITCODE }
if (!$complete) { throw "No complete, nonempty test result without skips" }
exit 0
