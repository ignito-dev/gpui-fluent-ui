# uia-dump.ps1 -ArgsFile <args.json>
#
# Writes the UI Automation tree of one process's main window: what Narrator
# and NVDA are given on Windows. Runs in the signed-in desktop session (UI
# Automation cannot see another session's windows); windows.ps1 runs it
# directly on the desktop, or through an optional desktop launcher over SSH,
# and reads the files it writes.
#
# args.json holds:
#   ProcessId    optional: PID of the process started by windows.ps1
#   ProcessPath  the full path of the process whose window to read
#   ExcludePids  optional: pre-existing PIDs to ignore when matching ProcessPath
#   Out          the text file to write; Out.err on failure
#   Invoke       optional: the Name of an element to invoke, or Name#N for the
#                Nth so named (InvokePattern, or
#                ExpandCollapsePattern.Expand for a combo box) after the first
#                dump; the tree is then written again to Out with .clicked.txt
#                in place of .txt
#   Wait         seconds to wait for the window and for the tree to settle
#
# One element a line, indented by depth, in the format of the other dumps:
#   Button "Save" [enabled focusable toggle=Off]
# The raw view is walked, so nothing a client could reach is left out.
param([Parameter(Mandatory = $true)][string]$ArgsFile)
$ErrorActionPreference = 'Stop'
$cfg = Get-Content -Raw -Encoding UTF8 $ArgsFile | ConvertFrom-Json
$out = $cfg.Out
try {
  Add-Type -AssemblyName UIAutomationClient
  Add-Type -AssemblyName UIAutomationTypes
  $A = [System.Windows.Automation.AutomationElement]

  # PositionInSet, SizeOfSet and Level (UIA_PositionInSetPropertyId 30152,
  # UIA_SizeOfSetPropertyId 30153, UIA_LevelPropertyId 30154, with their GUIDs
  # from UIAutomationClient.h) came after the managed client, which does not
  # know them, so each is made through AutomationProperty's non-public
  # constructor; how that went is written at the top of the dump.
  $notes = New-Object System.Collections.ArrayList
  $readErrors = @{}
  $numbers = @{}
  function NewProperty([int]$id, [string]$guid, [string]$name) {
    $found = [System.Windows.Automation.AutomationProperty]::LookupById($id)
    if ($null -ne $found) { [void]$notes.Add("# $name ($id): known to the client"); return $found }
    $ctors = [System.Windows.Automation.AutomationProperty].GetConstructors(
      [System.Reflection.BindingFlags]'NonPublic,Public,Instance')
    foreach ($ctor in $ctors) {
      $arguments = @()
      foreach ($parameter in $ctor.GetParameters()) {
        switch ($parameter.ParameterType.Name) {
          'Int32' { $arguments += $id }
          'Guid' { $arguments += [Guid]$guid }
          'String' { $arguments += $name }
          default { $arguments = $null; break }
        }
        if ($null -eq $arguments) { break }
      }
      if ($null -eq $arguments) { continue }
      try {
        $made = $ctor.Invoke($arguments)
        $types = ($ctor.GetParameters() | ForEach-Object { $_.ParameterType.Name }) -join ', '
        [void]$notes.Add("# $name ($id): made with ($types)")
        return $made
      } catch { }
    }
    [void]$notes.Add("# $name ($id): not readable; no constructor of AutomationProperty took it")
    return $null
  }
  $extra = [ordered]@{
    position = NewProperty 30152 '33d1dc54-641e-4d76-a6b1-13f341c1f896' 'PositionInSet'
    setsize  = NewProperty 30153 '1600d33c-3b9f-4369-9431-aa293f344cf1' 'SizeOfSet'
    level    = NewProperty 30154 '242ac529-cd36-400f-aad9-7876ef3af627' 'Level'
  }

  function Q([string]$s) { '"' + ($s -replace '\\', '\\' -replace '"', '\"' -replace "`n", '\n') + '"' }

  function Describe($el) {
    $c = $el.Current
    $type = $c.ControlType.ProgrammaticName -replace '^ControlType\.', ''
    $line = $type
    if ($c.Name) { $line += ' ' + (Q $c.Name) }
    $facts = @()
    if ($c.HelpText) { $facts += 'description=' + (Q $c.HelpText) }
    if (-not $c.IsEnabled) { $facts += 'DISABLED' }
    if ($c.IsKeyboardFocusable) { $facts += 'focusable' }
    if ($c.HasKeyboardFocus) { $facts += 'FOCUSED' }
    if ($c.IsOffscreen) { $facts += 'offscreen' }
    if ($c.AutomationId) { $facts += 'id=' + (Q $c.AutomationId) }
    $o = $null
    if ($el.TryGetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern, [ref]$o)) {
      $facts += 'toggle=' + $o.Current.ToggleState
    }
    if ($el.TryGetCurrentPattern([System.Windows.Automation.SelectionItemPattern]::Pattern, [ref]$o)) {
      $facts += 'selected=' + $o.Current.IsSelected
    }
    if ($el.TryGetCurrentPattern([System.Windows.Automation.ExpandCollapsePattern]::Pattern, [ref]$o)) {
      $facts += 'expand=' + $o.Current.ExpandCollapseState
    }
    if ($el.TryGetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern, [ref]$o)) {
      $facts += 'value=' + (Q $o.Current.Value)
      if ($o.Current.IsReadOnly) { $facts += 'readonly' }
    }
    if ($el.TryGetCurrentPattern([System.Windows.Automation.RangeValuePattern]::Pattern, [ref]$o)) {
      $r = $o.Current
      $facts += "range=$($r.Value) min=$($r.Minimum) max=$($r.Maximum) step=$($r.SmallChange)"
    }
    if ($el.TryGetCurrentPattern([System.Windows.Automation.GridItemPattern]::Pattern, [ref]$o)) {
      $facts += "row=$($o.Current.Row) column=$($o.Current.Column)"
    }
    if ($el.TryGetCurrentPattern([System.Windows.Automation.GridPattern]::Pattern, [ref]$o)) {
      $facts += "rows=$($o.Current.RowCount) columns=$($o.Current.ColumnCount)"
    }
    if ($el.TryGetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern, [ref]$o)) {
      $facts += 'invoke'
    }
    foreach ($key in $extra.Keys) {
      $p = $extra[$key]
      if ($null -eq $p) { continue }
      try {
        $v = $el.GetCurrentPropertyValue($p, $true)
        if ($v -is [int]) { $numbers[$key] = $true }
        if ($v -is [int] -and $v -ne 0) { $facts += "$key=$v" }
      } catch {
        if (-not $readErrors.ContainsKey($key)) {
          $readErrors[$key] = $true
          [void]$notes.Add("# reading $key failed: $($_.Exception.Message)")
        }
      }
    }
    if ($facts.Count) { $line += ' [' + ($facts -join ' ') + ']' }
    return $line
  }

  $walker = [System.Windows.Automation.TreeWalker]::RawViewWalker
  function Walk($el, [int]$depth, $lines) {
    try { $text = Describe $el } catch { $text = "<unreadable: $($_.Exception.Message)>" }
    [void]$lines.Add(('  ' * $depth) + $text)
    $child = $walker.GetFirstChild($el)
    while ($null -ne $child) {
      Walk $child ($depth + 1) $lines
      $child = $walker.GetNextSibling($child)
    }
  }

  function Window {
    $deadline = (Get-Date).AddSeconds([int]$cfg.Wait)
    $exclude = @()
    if ($null -ne $cfg.ExcludePids) { $exclude = @($cfg.ExcludePids) }
    while ((Get-Date) -lt $deadline) {
      if ($null -ne $cfg.ProcessId -and [int]$cfg.ProcessId -gt 0) {
        $p = Get-Process -Id ([int]$cfg.ProcessId) -ErrorAction SilentlyContinue |
          Where-Object { $_.MainWindowHandle -ne 0 } |
          Select-Object -First 1
      } else {
        $p = Get-Process | Where-Object {
          $_.Path -eq $cfg.ProcessPath -and ($exclude -notcontains $_.Id) -and $_.MainWindowHandle -ne 0
        } | Select-Object -First 1
      }
      if ($p) { return $A::FromHandle($p.MainWindowHandle) }
      Start-Sleep -Milliseconds 500
    }
    throw "no window of $($cfg.ProcessPath) within $($cfg.Wait)s"
  }

  # The first request activates AccessKit's adapter, which makes GPUI build
  # the tree on its next frame; poll until two dumps agree.
  function Settled($root) {
    $previous = $null
    $deadline = (Get-Date).AddSeconds([int]$cfg.Wait)
    while ($true) {
      $lines = New-Object System.Collections.ArrayList
      Walk $root 0 $lines
      $text = $lines -join "`n"
      if (($text -eq $previous -and $lines.Count -gt 1) -or (Get-Date) -gt $deadline) { return $text }
      $previous = $text
      Start-Sleep -Milliseconds 1000
    }
  }

  # Every element, depth first, named $name.
  function FindAll($el, [string]$name, $found) {
    if ($el.Current.Name -eq $name) { [void]$found.Add($el) }
    $child = $walker.GetFirstChild($el)
    while ($null -ne $child) {
      FindAll $child $name $found
      $child = $walker.GetNextSibling($child)
    }
  }

  # NAME, or NAME#N for the Nth element so named (from 1).
  function Find($el, [string]$target) {
    $name = $target; $nth = 1
    if ($target -match '^(.*)#(\d+)$') { $name = $Matches[1]; $nth = [int]$Matches[2] }
    $found = New-Object System.Collections.ArrayList
    FindAll $el $name $found
    if ($found.Count -lt $nth) { return $null }
    return $found[$nth - 1]
  }

  $root = Window
  $text = Settled $root
  foreach ($key in $extra.Keys) {
    if ($null -ne $extra[$key] -and -not $numbers.ContainsKey($key)) {
      [void]$notes.Add("# $key was never returned as a number: the managed client answers NotSupported for a property it does not know, so this walker cannot read it")
    }
  }
  $header = ($notes -join "`n")
  [System.IO.File]::WriteAllText("$out.part", $header + "`n" + $text + "`n", [System.Text.UTF8Encoding]::new($false))
  if ($cfg.Invoke) {
    $target = Find $root $cfg.Invoke
    if ($null -eq $target) { throw "nothing named '$($cfg.Invoke)'" }
    $o = $null
    if ($target.TryGetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern, [ref]$o)) {
      $o.Invoke()
    } elseif ($target.TryGetCurrentPattern([System.Windows.Automation.ExpandCollapsePattern]::Pattern, [ref]$o)) {
      $o.Expand()
    } else {
      throw "'$($cfg.Invoke)' has neither Invoke nor ExpandCollapse"
    }
    Start-Sleep -Seconds 2
    $clicked = Settled $root
    $clickedOut = $out -replace '\.txt$', '.clicked.txt'
    [System.IO.File]::WriteAllText($clickedOut, $clicked + "`n", [System.Text.UTF8Encoding]::new($false))
  }
  Move-Item -Force "$out.part" $out
} catch {
  [System.IO.File]::WriteAllText("$out.err", "$($_.Exception.Message)`n$($_.ScriptStackTrace)")
}
