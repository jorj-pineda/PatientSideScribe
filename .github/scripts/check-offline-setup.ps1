# Checks setup on a computer that has neither WebView2 nor web access.
# Removes WebView2 and blocks the web, so it runs only on a CI runner.
param([Parameter(Mandatory)][string]$Installer)
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true') { throw 'Run this script only on a GitHub Actions runner.' }

function Get-WebView2Version {
  $client = 'Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}'
  foreach ($root in 'HKLM:\SOFTWARE\WOW6432Node', 'HKCU:\Software') {
    $version = (Get-ItemProperty -LiteralPath "$root\$client" -ErrorAction SilentlyContinue).pv
    if ($version -and $version -ne '0.0.0.0') { return $version }
  }
}

function Test-Web {
  & curl.exe --silent --output NUL --max-time 15 https://go.microsoft.com
  $reachable = $LASTEXITCODE -eq 0
  $global:LASTEXITCODE = 0
  return $reachable
}

Write-Output "System: $((Get-CimInstance Win32_OperatingSystem).Caption) $([Environment]::OSVersion.Version)"
Write-Output "WebView2 on the runner: $(Get-WebView2Version)"
$runtime = Join-Path ${env:ProgramFiles(x86)} 'Microsoft\EdgeWebView\Application'
foreach ($remover in Get-ChildItem "$runtime\*\Installer\setup.exe" -ErrorAction SilentlyContinue) {
  $removal = Start-Process $remover -ArgumentList '--uninstall --msedgewebview --system-level --force-uninstall' -Wait -PassThru
  Write-Output "The WebView2 uninstaller exited with $($removal.ExitCode)."
}
if (Get-WebView2Version) { throw 'WebView2 is still registered.' }
if (Get-ChildItem "$runtime\*\msedgewebview2.exe" -ErrorAction SilentlyContinue) {
  throw 'WebView2 files are still installed.'
}

if (-not (Test-Web)) { throw 'The web was unreachable before the block, so the block would prove nothing.' }
$runnerPrograms = @(
  Get-Process -Name 'Runner.Listener', 'Runner.Worker' -ErrorAction SilentlyContinue |
    Where-Object { $_.Path } |
    Select-Object -ExpandProperty Path -Unique
)
if ($runnerPrograms.Count -eq 0) {
  throw 'Could not find the GitHub Actions runner processes to keep connected.'
}

$rule = 'Patient Side Scribe offline check'
$profiles = Get-NetFirewallProfile
try {
  # Block all outbound traffic by default while keeping only the GitHub Actions
  # runner connected so CI does not cancel the job during offline setup.
  foreach ($program in $runnerPrograms) {
    New-NetFirewallRule -DisplayName $rule -Direction Outbound -Action Allow -Program $program -Protocol TCP -RemotePort 443 | Out-Null
  }
  New-NetFirewallRule -DisplayName $rule -Direction Outbound -Action Allow -Service Dnscache -Protocol UDP -RemotePort 53 | Out-Null
  Set-NetFirewallProfile -All -Enabled True -DefaultOutboundAction Block
  if (Test-Web) { throw 'The firewall did not block the web.' }
  Write-Output 'WebView2 is gone and the web is blocked.'

  & "$PSScriptRoot/check-installer.ps1" $Installer

  if (Test-Web) { throw 'The web became reachable during setup.' }
  $version = Get-WebView2Version
  if (-not $version) { throw 'Setup did not install WebView2.' }
  Write-Output "Setup installed WebView2 $version without the web."
} finally {
  foreach ($fwProfile in $profiles) {
    Set-NetFirewallProfile -Name $fwProfile.Name -Enabled $fwProfile.Enabled -DefaultOutboundAction $fwProfile.DefaultOutboundAction -ErrorAction SilentlyContinue
  }
  Remove-NetFirewallRule -DisplayName $rule -ErrorAction SilentlyContinue
}
