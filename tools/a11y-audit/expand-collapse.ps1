# Run on a signed-in Windows desktop. Check the state reported by UIA
# after each request, since returning from Expand or Collapse alone does
# not mean the application handled the action.
param([string]$Binary = 'target\debug\fluent-gallery.exe')
$ErrorActionPreference = 'Stop'
$Binary = (Resolve-Path $Binary).Path
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
$pattern = [System.Windows.Automation.ExpandCollapsePattern]::Pattern

function Wait-Trigger($app, $name, $state) {
  $condition = [System.Windows.Automation.PropertyCondition]::new(
    [System.Windows.Automation.AutomationElement]::NameProperty, $name)
  $deadline = (Get-Date).AddSeconds(30)
  while ((Get-Date) -lt $deadline) {
    Start-Sleep -Milliseconds 200
    $app.Refresh()
    if ($app.HasExited) { throw 'Gallery exited' }
    if ($app.MainWindowHandle -eq [IntPtr]::Zero) { continue }
    try {
      $root = [System.Windows.Automation.AutomationElement]::FromHandle($app.MainWindowHandle)
      $nodes = $root.FindAll([System.Windows.Automation.TreeScope]::Descendants, $condition)
      foreach ($node in $nodes) {
        $provider = $null
        if ($node.TryGetCurrentPattern($pattern, [ref]$provider)) {
          if (!$state -or $provider.Current.ExpandCollapseState.ToString() -eq $state) {
            return $provider
          }
          # Several examples can have the same name. Stay on the first.
          break
        }
      }
    } catch [System.Windows.Automation.ElementNotAvailableException] {
      # A redraw may replace the node. Ask for it again.
    }
  }
  throw "Timed out waiting for $name $state"
}

$cases = [ordered]@{
  menu = 'Report'
  accordion = 'Payment'
  tree = 'Orders'
  nav = 'Boards'
  popover = 'Playback settings'
  teachingpopover = 'Board view'
  infolabel = 'Membership number information'
  avatargroup = 'View more people.'
}
$failed = 0
foreach ($page in $cases.Keys) {
  $name = $cases[$page]
  $app = Start-Process -FilePath $Binary -ArgumentList @('--page', $page) -PassThru
  try {
    $p = Wait-Trigger $app $name ''
    if ($p.Current.ExpandCollapseState.ToString() -eq 'Expanded') {
      $p.Collapse()
      $p = Wait-Trigger $app $name 'Collapsed'
    }
    $p.Expand()
    $p = Wait-Trigger $app $name 'Expanded'
    $p.Collapse()
    $null = Wait-Trigger $app $name 'Collapsed'
    Write-Output "PASS $page $name Collapsed -> Expanded -> Collapsed"
  } catch {
    $failed++
    Write-Output "FAIL $page $name $_"
  } finally {
    if (!$app.HasExited) { Stop-Process -Id $app.Id }
  }
}
exit $failed
