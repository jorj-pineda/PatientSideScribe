# Checks setup, and unlocking and deleting a recording, on a computer that has
# neither WebView2 nor web access.
# Removes WebView2 and blocks the web, so it runs only on a GitHub-hosted CI runner.
param([Parameter(Mandatory)][string]$Installer)
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_ENVIRONMENT -ne 'github-hosted') {
  throw 'Run this script only on a GitHub-hosted Actions runner.'
}

function Get-WebView2Version {
  $client = 'Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}'
  foreach ($root in 'HKLM:\SOFTWARE\WOW6432Node', 'HKCU:\Software') {
    $path = "$root\$client"
    if (-not (Test-Path -LiteralPath $path)) { continue }
    $version = (Get-ItemProperty -LiteralPath $path -ErrorAction Stop).pv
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
$runtimeDirs = @(
  (Join-Path ${env:ProgramFiles(x86)} 'Microsoft\EdgeWebView\Application'),
  (Join-Path $env:LOCALAPPDATA 'Microsoft\EdgeWebView\Application')
)
foreach ($runtime in $runtimeDirs) {
  if (-not (Test-Path -LiteralPath $runtime)) { continue }
  foreach ($remover in Get-ChildItem -Path "$runtime\*\Installer\setup.exe" -ErrorAction SilentlyContinue) {
    $uninstallArgs = if ($runtime.StartsWith($env:LOCALAPPDATA, [StringComparison]::OrdinalIgnoreCase)) {
      '--uninstall --msedgewebview --force-uninstall'
    } else {
      '--uninstall --msedgewebview --system-level --force-uninstall'
    }
    $removal = Start-Process $remover -ArgumentList $uninstallArgs -Wait -PassThru
    Write-Output "The WebView2 uninstaller exited with $($removal.ExitCode)."
  }
}
if (Get-WebView2Version) { throw 'WebView2 is still registered.' }
foreach ($runtime in $runtimeDirs) {
  if ((Test-Path -LiteralPath $runtime) -and (Get-ChildItem -Path $runtime -Filter 'msedgewebview2.exe' -Recurse -ErrorAction Stop)) {
    throw "WebView2 files are still installed under $runtime."
  }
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

function Assert-FirewallBlocked([string[]]$AllowedRuleNames) {
  $unblockedProfiles = @(
    Get-NetFirewallProfile -PolicyStore ActiveStore -ErrorAction Stop |
      Where-Object { "$($_.Enabled)" -ne 'True' -or "$($_.DefaultOutboundAction)" -ne 'Block' } |
      Select-Object -ExpandProperty Name
  )
  if ($unblockedProfiles.Count -gt 0) {
    throw "Active firewall profiles are not blocking outbound traffic: $($unblockedProfiles -join ', ')"
  }
  $activeAllow = @(
    Get-NetFirewallRule -PolicyStore ActiveStore -Direction Outbound -ErrorAction Stop |
      Where-Object { "$($_.Action)" -eq 'Allow' -and "$($_.Enabled)" -eq 'True' } |
      Select-Object -ExpandProperty Name
  )
  $unexpectedAllow = @($activeAllow | Where-Object { $_ -notin $AllowedRuleNames })
  if ($unexpectedAllow.Count -gt 0) {
    throw "Unexpected active outbound allow rules: $($unexpectedAllow -join ', ')"
  }
  if (Test-Web) { throw 'The web is reachable while the firewall block is active.' }
}

$rulePrefix = "PatientSideScribe-OfflineCheck-$PID"
$profiles = @(Get-NetFirewallProfile -ErrorAction Stop)
$disabledAllowRules = @(
  Get-NetFirewallRule -Direction Outbound -ErrorAction Stop |
    Where-Object { "$($_.Action)" -eq 'Allow' -and "$($_.Enabled)" -eq 'True' } |
    Select-Object -ExpandProperty Name
)
$createdRules = @()
$primaryFailure = $false
try {
  # Disable all existing outbound allow rules and block outbound traffic by
  # default, keeping only the GitHub Actions runner and DNS client allowed so
  # CI stays connected while the installer and app have no web access.
  $ruleIndex = 0
  foreach ($program in $runnerPrograms) {
    $ruleIndex += 1
    $name = "$rulePrefix-runner-$ruleIndex"
    New-NetFirewallRule -Name $name -DisplayName $name -Direction Outbound -Action Allow -Program $program -Protocol TCP -RemotePort 443 -ErrorAction Stop | Out-Null
    $createdRules += $name
  }
  $dnsRule = "$rulePrefix-dns"
  New-NetFirewallRule -Name $dnsRule -DisplayName $dnsRule -Direction Outbound -Action Allow -Service Dnscache -Protocol UDP -RemotePort 53 -ErrorAction Stop | Out-Null
  $createdRules += $dnsRule

  if ($disabledAllowRules.Count -gt 0) {
    Disable-NetFirewallRule -Name $disabledAllowRules -ErrorAction Stop
  }
  Set-NetFirewallProfile -All -Enabled True -DefaultOutboundAction Block -ErrorAction Stop

  Assert-FirewallBlocked $createdRules
  Write-Output "WebView2 is gone and the web is blocked (disabled $($disabledAllowRules.Count) existing outbound allow rules)."

  & "$PSScriptRoot/check-installer.ps1" $Installer

  Assert-FirewallBlocked $createdRules
  $version = Get-WebView2Version
  if (-not $version) { throw 'Setup did not install WebView2.' }
  Write-Output "Setup installed WebView2 $version without the web."
} catch {
  $primaryFailure = $true
  throw
} finally {
  $cleanupErrors = @()
  foreach ($fwProfile in $profiles) {
    try {
      Set-NetFirewallProfile -Name $fwProfile.Name -Enabled $fwProfile.Enabled -DefaultOutboundAction $fwProfile.DefaultOutboundAction -ErrorAction Stop
    } catch {
      $cleanupErrors += "Could not restore firewall profile $($fwProfile.Name): $_"
    }
  }
  if ($disabledAllowRules.Count -gt 0) {
    try {
      Enable-NetFirewallRule -Name $disabledAllowRules -ErrorAction Stop
    } catch {
      $cleanupErrors += "Could not re-enable outbound firewall rules: $_"
    }
  }
  if ($createdRules.Count -gt 0) {
    try {
      Remove-NetFirewallRule -Name $createdRules -ErrorAction Stop
    } catch {
      $cleanupErrors += "Could not remove temporary firewall rules: $_"
    }
  }
  if ($cleanupErrors.Count -gt 0) {
    if ($primaryFailure) {
      Write-Warning ($cleanupErrors -join "`n")
    } else {
      throw ($cleanupErrors -join "`n")
    }
  }
}
