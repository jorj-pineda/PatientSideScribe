# Installs the app for the current user, unlocks and deletes a synthetic recording
# in it, and uninstalls it. None of this opens the microphone. Runs only on a
# GitHub-hosted runner, because the app uses the real home folder.
param([Parameter(Mandatory)][string]$Installer)
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_ENVIRONMENT -ne 'github-hosted') {
  throw 'Run this script only on a GitHub-hosted Actions runner.'
}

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

$recording = Join-Path $PSScriptRoot 'recording.mjs'
& node $recording add
if ($LASTEXITCODE -ne 0) { throw "Could not add the recording (exit $LASTEXITCODE)." }

$app = Start-Process $exe -PassThru
$deadline = (Get-Date).AddSeconds(30)
do {
  Start-Sleep -Seconds 1
  $app.Refresh()
  if ($app.HasExited) { throw "The app exited with $($app.ExitCode)." }
  if ((Get-Date) -gt $deadline) { throw 'The app did not show its window.' }
} until ($app.MainWindowTitle -eq 'Patient Side Scribe')
& node $recording delete $app.Id
if ($LASTEXITCODE -ne 0) { throw "Unlocking and deleting the recording failed (exit $LASTEXITCODE)." }
Start-Sleep -Seconds 5
$app.Refresh()
if ($app.HasExited) { throw "The app exited with $($app.ExitCode)." }
if (-not (Get-CimInstance Win32_Process -Filter "Name = 'msedgewebview2.exe' AND ParentProcessId = $($app.Id)")) {
  throw 'The app did not start WebView2.'
}
Write-Output 'The app opened its window and stayed open.'
Stop-Process $app
$app.WaitForExit()

# The next checks add their own recording.
& node $recording remove
if ($LASTEXITCODE -ne 0) { throw "Could not remove the recording (exit $LASTEXITCODE)." }

$removal = Start-Process (Join-Path $folder 'uninstall.exe') -ArgumentList '/S' -Wait -PassThru
if ($removal.ExitCode -ne 0) { throw "The uninstaller exited with $($removal.ExitCode)." }
