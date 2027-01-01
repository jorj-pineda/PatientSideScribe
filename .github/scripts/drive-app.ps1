# Uses the running Windows app through UI Automation, the interface that screen
# readers use. Called by drive-app.mjs, which puts the steps in
# APP_STEPS as a JSON list of ["press", name], ["fill", label, value],
# ["see", text], ["readCode"], and ["typeCode", label]. The last two read the
# recovery code from the screen and type it. A trailing * in a name matches any
# ending.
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

function Set-Field([string]$Label, [string]$Value) {
  $box = Wait-Control $types::Edit $Label
  $box.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern).SetValue($Value)
}

# The code is on screen in separate pieces.
function Read-Code {
  [void](Wait-Control $types::Button 'I wrote it down')
  $condition = New-Object System.Windows.Automation.PropertyCondition($element::ControlTypeProperty, $types::Text)
  $window = $element::FromHandle((Get-Process -Id $AppId).MainWindowHandle)
  $pieces = foreach ($control in $window.FindAll($descendants, $condition)) { $control.Current.Name }
  if (($pieces -join '') -cnotmatch '(?:[0-9A-Z]{4}-){6}[0-9A-Z]{4}') { throw 'Did not find the recovery code.' }
  return $Matches[0]
}

$code = $null
$steps = ConvertFrom-Json $env:APP_STEPS
foreach ($step in $steps) {
  $action, $name, $value = $step
  switch ($action) {
    'press' {
      $button = Wait-Control $types::Button $name
      $button.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
    }
    'fill' { Set-Field $name $value }
    'readCode' { $code = Read-Code }
    'typeCode' { Set-Field $name $code }
    'see' { [void](Wait-Control $types::Text $name) }
    default { throw "Unknown step: $action" }
  }
}
