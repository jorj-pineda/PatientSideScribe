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
  return $LASTEXITCODE -eq 0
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
$rule = 'Patient Side Scribe offline check'
try {
  Set-NetFirewallProfile -All -Enabled True
  New-NetFirewallRule -DisplayName $rule -Direction Outbound -Action Block -Protocol TCP -RemotePort 80, 443 | Out-Null
  New-NetFirewallRule -DisplayName $rule -Direction Outbound -Action Block -Protocol UDP -RemotePort 443 | Out-Null
  if (Test-Web) { throw 'The firewall did not block the web.' }
  Write-Output 'WebView2 is gone and the web is blocked.'

  & "$PSScriptRoot/check-installer.ps1" $Installer

  if (Test-Web) { throw 'The web became reachable during setup.' }
  $version = Get-WebView2Version
  if (-not $version) { throw 'Setup did not install WebView2.' }
  Write-Output "Setup installed WebView2 $version without the web."
} finally {
  Remove-NetFirewallRule -DisplayName $rule -ErrorAction SilentlyContinue
}
