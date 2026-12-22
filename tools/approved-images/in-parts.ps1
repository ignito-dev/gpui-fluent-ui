# Runs the approved-image test on Windows a part at a time, each part in a
# process of its own, and adds the parts up.
#
# One process cannot draw the whole set on Windows: the memory the machine
# has committed grows with every capture and is only given back when the
# process ends, so a memory-constrained Windows machine can run out before
# finishing the full set (docs/approved-images.md, "One process cannot
# hold the whole set"). So the cases are listed, kept together by set and
# component, and run a few components at a time.
#
#   powershell -NoProfile -ExecutionPolicy Bypass `
#       -File tools\approved-images\in-parts.ps1 [-Approve] [-Cases 1500]
#   powershell -NoProfile -ExecutionPolicy Bypass `
#       -File tools\approved-images\in-parts.ps1 -CaptureOut C:\dumps\button
#
# It must be started where Windows can draw: a signed-in desktop, not SSH or
# a service. on-desktop.ps1 starts it for a run begun from somewhere else.
#
# What it prints is what each part printed, then one line for the whole run:
#
#   total: 26147 passed; 0 failed; 0 ignored; 44 parts
#
# It exits with 0 when every case passed, 101 when a case failed, and 1 when
# a part ended without a result, any case was ignored/skipped, or the parts
# did not add up to the cases listed: none of those is a pass.
#
# -Cases is how many cases a process draws at 1x. A set at a higher scale
# gets fewer, by the area of its pictures: a quarter as many at 2x.
# -Approve replaces the approved images for Windows with what this run
# draws: see docs/approved-images.md before using it. A component's cases in
# one set are never split between parts, so each part writes whole files.
# -CaptureOut writes a capture dump there instead of comparing or approving:
# the packed atlases and their metadata, for `fluent-approved-tool` on
# another machine. It writes plan.json up front and one parts\part-NN.meta.json
# per part, and leaves the meta tests out.
param(
    [string]$Prebuilt = "",
    [int]$Cases = 1500,
    [switch]$Approve,
    [string]$CaptureOut = ""
)

if ($Prebuilt) { $Prebuilt = (Resolve-Path -LiteralPath $Prebuilt -ErrorAction Stop).Path }
$root = (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path
Set-Location $root

$capturing = $CaptureOut -ne ""
if ($capturing -and $Approve) {
    "in-parts: -Approve and -CaptureOut are different runs; give one"
    exit 1
}

# Set for this process and the tests it starts, and for nothing after it.
# FLUENT_APPROVE_IN_PARTS tells each part that it is one of a run of every
# case, so a set made on another machine, or on this one before it changed,
# is replaced a part at a time instead of each part being refused.
if ($Approve) {
    $env:FLUENT_APPROVE = "1"
    $env:FLUENT_APPROVE_IN_PARTS = "1"
} else {
    $env:FLUENT_APPROVE = ""
    $env:FLUENT_APPROVE_IN_PARTS = ""
}
if ($capturing) {
    New-Item -ItemType Directory -Force $CaptureOut | Out-Null
    $env:FLUENT_CAPTURE_OUT = (Resolve-Path $CaptureOut).Path
} else {
    $env:FLUENT_CAPTURE_OUT = ""
}
$env:FLUENT_CAPTURE_PART = ""

# Building once, with the build's output kept apart from the names: every
# part used to be a `cargo test` of its own, which spends a second or two of
# Cargo on every one. The executable is run directly instead.
$notes = Join-Path $env:TEMP "approved-in-parts-build.txt"
$exe = $Prebuilt
if (!$exe) {
    $build = cmd /c "cargo test -p fluent-gallery --test approved --no-run --message-format=json 2> `"$notes`""
    if ($LASTEXITCODE -ne 0) {
        Get-Content $notes
        "in-parts: the test could not be built"
        exit 1
    }
    $exe = $null
    foreach ($line in $build) {
        if (-not $line) { continue }
        try { $message = $line | ConvertFrom-Json } catch { continue }
        if ($message.executable -and $message.target.name -eq "approved") {
            $exe = $message.executable
        }
    }
    if (-not $exe) {
        "in-parts: the build named no executable for the approved test"
        exit 1
    }
}

# Listing, with the build's output kept apart from the names.
$listed = & $exe --list 2> $notes
if ($LASTEXITCODE -ne 0) {
    Get-Content $notes
    "in-parts: the test could not be listed"
    exit 1
}
$names = @($listed | Where-Object { $_ -match ': test$' } | ForEach-Object { $_ -replace ': test$', '' })
if ($names.Count -eq 0) {
    "in-parts: the test listed no cases"
    exit 1
}

# A case is <set>/<component>/...; whatever is not belongs to no set and
# runs last, by its whole name: the tests that read the files a run of
# -Approve has just written.
$groups = [ordered]@{}
$others = @()
foreach ($name in $names) {
    $segments = $name.Split('/')
    if ($segments.Count -lt 3) { $others += $name; continue }
    $key = "$($segments[0])/$($segments[1])/"
    if (-not $groups.Contains($key)) { $groups[$key] = 0 }
    $groups[$key] += 1
}

# Consecutive components of one set, up to the set's share of -Cases. A
# component with more than that is a part by itself.
$parts = @()
$filters = @()
$count = 0
$limit = 0
$current = ""
foreach ($key in $groups.Keys) {
    $set = $key.Split('/')[0]
    $scale = 1
    if ($set -match '-(\d+)x$') { $scale = [int]$Matches[1] }
    $allowed = [Math]::Max(1, [int]($Cases / ($scale * $scale)))
    if ($filters.Count -gt 0 -and ($set -ne $current -or $count + $groups[$key] -gt $limit)) {
        $parts += , @{ Filters = $filters; Count = $count; Exact = $false }
        $filters = @()
        $count = 0
    }
    $current = $set
    $limit = $allowed
    $filters += $key
    $count += $groups[$key]
}
if ($filters.Count -gt 0) { $parts += , @{ Filters = $filters; Count = $count; Exact = $false } }
# The meta tests read what an approval wrote; a capture writes no approval
# to read, and its dump is judged by the tool on the other machine.
if ($others.Count -gt 0 -and -not $capturing) {
    $parts += , @{ Filters = $others; Count = $others.Count; Exact = $true }
}

# A filter matches any name that contains it, so a part's filters could
# take in a case of another part. That would be drawn twice: refuse to run.
foreach ($part in $parts) {
    if ($part.Exact) { continue }
    $matched = 0
    foreach ($name in $names) {
        foreach ($filter in $part.Filters) {
            if ($name.Contains($filter)) { $matched += 1; break }
        }
    }
    if ($matched -ne $part.Count) {
        "in-parts: the filters $($part.Filters -join ' ') match $matched cases, not their own $($part.Count)"
        exit 1
    }
}

# What a capture dump promises before it starts: every part, and how many
# cases they add up to. The tool refuses a dump that does not keep it.
if ($capturing) {
    $planned = @()
    for ($index = 1; $index -le $parts.Count; $index++) {
        $planned += ("part-{0:D2}" -f $index)
    }
    $total = 0
    foreach ($part in $parts) { $total += $part.Count }
    $plan = [ordered]@{
        schema_version = 1
        platform = "windows"
        parts = $planned
        total_cases = [int]$total
    }
    $planText = ($plan | ConvertTo-Json) + "`n"
    # BOM-less UTF-8: Windows PowerShell 5.1's -Encoding UTF8 writes a BOM,
    # which a JSON reader need not accept.
    [System.IO.File]::WriteAllText(
        (Join-Path $env:FLUENT_CAPTURE_OUT "plan.json"),
        $planText,
        (New-Object System.Text.UTF8Encoding $false))
}

$passed = 0
$failed = 0
$ignored = 0
$unfinished = 0
$number = 0
foreach ($part in $parts) {
    $number += 1
    $arguments = @($part.Filters)
    if ($part.Exact) { $arguments = @("--exact") + $arguments }
    if ($capturing) { $env:FLUENT_CAPTURE_PART = ("part-{0:D2}" -f $number) }
    "== part $number of $($parts.Count): $($part.Count) cases: $($arguments -join ' ')"
    $result = $false
    & $exe @arguments 2>&1 | ForEach-Object {
        "$_"
        if ("$_" -match '^test result: \S+ (\d+) passed; (\d+) failed; (\d+) ignored') {
            $passed += [int]$Matches[1]
            $failed += [int]$Matches[2]
            $ignored += [int]$Matches[3]
            $result = $true
        }
    }
    $partExit = $LASTEXITCODE
    # A result line with a crash after it is not a finished part; 101 is the
    # test failures the line already counted.
    if (-not $result -or ($partExit -ne 0 -and $partExit -ne 101)) {
        $unfinished += 1
        "in-parts: part $number ended without a clean result (exit $partExit)"
    }
}

"total: $passed passed; $failed failed; $ignored ignored; $($parts.Count) parts"
if ($unfinished -gt 0) {
    "in-parts: $unfinished of $($parts.Count) parts ended without a result"
    exit 1
}
if (-not $capturing -and $passed + $failed + $ignored -ne $names.Count) {
    "in-parts: the parts ran $($passed + $failed + $ignored) cases and the test lists $($names.Count)"
    exit 1
}
if ($capturing -and $passed + $failed + $ignored -ne ($names.Count - $others.Count)) {
    "in-parts: the parts ran $($passed + $failed + $ignored) cases and the test lists $($names.Count - $others.Count)"
    exit 1
}
if ($failed -gt 0) { exit 101 }
if ($ignored -gt 0) {
    "in-parts: $ignored cases were ignored (skipped); not counting skipped cases as a pass"
    exit 1
}
exit 0
