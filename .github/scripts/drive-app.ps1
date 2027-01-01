# Uses the running Windows app through UI Automation, the interface that screen
# readers use. Called by check-installed-data.mjs, which puts the steps in
# APP_STEPS as a JSON list of ["press", name], ["fill", label, value], and
# ["see", text]. A trailing * in a name matches any ending.
param([Parameter(Mandatory)][int]$AppId)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
$element = [System.Windows.Automation.AutomationElement]
$types = [System.Windows.Automation.ControlType]
$descendants = [System.Windows.Automation.TreeScope]::Descendants

# The webview builds its tree only after something asks for it.
function Wait-Control($Type, [string]$Wanted) {
  $prefix = if ($Wanted.EndsWith('*')) { $Wanted.TrimEnd('*') }
  $deadline = (Get-Date).AddSeconds(60)
  do {
    $seen = @()
    $handle = (Get-Process -Id $AppId).MainWindowHandle
    if ($handle -ne 0) {
      foreach ($control in $element::FromHandle($handle).FindAll($descendants, [System.Windows.Automation.Condition]::TrueCondition)) {
        # A control can go away between two reads.
        try {
          $name, $kind, $enabled = $control.Current.Name, $control.Current.ControlType, $control.Current.IsEnabled
        } catch [System.Windows.Automation.ElementNotAvailableException] { continue }
        $seen += "$($kind.ProgrammaticName) '$name'"
        if ($kind -eq $Type -and $enabled -and ($name -ceq $Wanted -or ($prefix -and $name.StartsWith($prefix)))) { return $control }
      }
    }
    Start-Sleep -Milliseconds 500
  } until ((Get-Date) -gt $deadline)
  Write-Host ($seen -join "`n")
  throw "Did not find $($Type.ProgrammaticName) '$Wanted'."
}

$steps = ConvertFrom-Json $env:APP_STEPS
foreach ($step in $steps) {
  $action, $name, $value = $step
  switch ($action) {
    'press' {
      $button = Wait-Control $types::Button $name
      $button.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
    }
    'fill' {
      $box = Wait-Control $types::Edit $name
      $box.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern).SetValue($value)
    }
    'see' { [void](Wait-Control $types::Text $name) }
    default { throw "Unknown step: $action" }
  }
}
