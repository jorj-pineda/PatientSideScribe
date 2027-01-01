# Installs the app for the current user, waits for its window, and uninstalls it.
# Opening the app does not open the microphone.
param([Parameter(Mandatory)][string]$Installer)
$ErrorActionPreference = 'Stop'

$setup = Start-Process $Installer -ArgumentList '/S' -Wait -PassThru
if ($setup.ExitCode -ne 0) { throw "The installer exited with $($setup.ExitCode)." }

$folder = Join-Path $env:LOCALAPPDATA 'Patient Side Scribe'
$exe = Join-Path $folder 'patient-side-scribe.exe'
# Visual Studio on the hosted runner can hide missing runtime DLLs.
$imports = & llvm-readobj --coff-imports $exe
if ($LASTEXITCODE -ne 0 -or -not ($imports -match '^\s*Name: .+\.dll\s*$')) {
  throw 'Could not inspect the installed executable imports.'
}
foreach ($line in $imports) {
  if ($line -match '^\s*Name: ((?:msvcp|vcruntime|concrt|vcomp)14\w*\.dll)\s*$') {
    $dll = $Matches[1]
    Write-Output "Runtime dependency: $dll"
    if (-not (Test-Path -LiteralPath (Join-Path $folder $dll) -PathType Leaf)) {
      throw "The installer did not include $dll."
    }
  }
}

$app = Start-Process $exe -PassThru
$deadline = (Get-Date).AddSeconds(30)
do {
  Start-Sleep -Seconds 1
  $app.Refresh()
  if ($app.HasExited) { throw "The app exited with $($app.ExitCode)." }
  if ((Get-Date) -gt $deadline) { throw 'The app did not show its window.' }
} until ($app.MainWindowTitle -eq 'Patient Side Scribe')
Start-Sleep -Seconds 5
$app.Refresh()
if ($app.HasExited) { throw "The app exited with $($app.ExitCode)." }
if (-not (Get-CimInstance Win32_Process -Filter "Name = 'msedgewebview2.exe' AND ParentProcessId = $($app.Id)")) {
  throw 'The app did not start WebView2.'
}
Write-Output 'The app opened its window and stayed open.'
Stop-Process $app
$app.WaitForExit()

$removal = Start-Process (Join-Path $folder 'uninstall.exe') -ArgumentList '/S' -Wait -PassThru
if ($removal.ExitCode -ne 0) { throw "The uninstaller exited with $($removal.ExitCode)." }
