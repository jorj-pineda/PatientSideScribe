# Unlocks a recording in the running Windows app through UI Automation, the
# interface that screen readers use. Called by check-installed-data.mjs.
param(
  [Parameter(Mandatory)][int]$AppId,
  [Parameter(Mandatory)][string]$Choose,
  [Parameter(Mandatory)][string]$Field,
  [Parameter(Mandatory)][string]$Passphrase,
  [Parameter(Mandatory)][string]$Unlock,
  [Parameter(Mandatory)][string]$Unlocked
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
$element = [System.Windows.Automation.AutomationElement]
$types = [System.Windows.Automation.ControlType]
$descendants = [System.Windows.Automation.TreeScope]::Descendants

# The webview builds its tree only after something asks for it.
function Wait-Control($Type, [scriptblock]$Test) {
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
        if ($kind -eq $Type -and $enabled -and (& $Test $name)) { return $control }
      }
    }
    Start-Sleep -Milliseconds 500
  } until ((Get-Date) -gt $deadline)
  Write-Host ($seen -join "`n")
  throw "Did not find $($Type.ProgrammaticName) $Test."
}

function Invoke-Control($Control) {
  $Control.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
}

Invoke-Control (Wait-Control $types::Button { param($name) $name.StartsWith($Choose) })
$box = Wait-Control $types::Edit { param($name) $name -ceq $Field }
$box.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern).SetValue($Passphrase)
Invoke-Control (Wait-Control $types::Button { param($name) $name -ceq $Unlock })
[void](Wait-Control $types::Text { param($name) $name -ceq $Unlocked })
