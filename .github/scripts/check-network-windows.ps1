# Installs the app with networking enabled, unlocks and deletes a synthetic
# recording in it, and checks Windows Filtering Platform connection audit logs
# (Event IDs 5156 and 5157) for any non-loopback outbound connections from the
# app or its WebView2 helpers. None of this opens the microphone.
param([Parameter(Mandatory)][string]$Installer)
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_ENVIRONMENT -ne 'github-hosted') {
  throw 'Run this script only on a GitHub-hosted Actions runner.'
}

$wfpSubcategory = '{0CCE9226-69AE-11D9-BED3-505054503030}'

function Get-WfpAuditSetting {
  $csv = & auditpol /get /subcategory:$wfpSubcategory /r
  if ($LASTEXITCODE -ne 0) { throw "auditpol /get failed with $LASTEXITCODE." }
  $row = $csv | ConvertFrom-Csv | Select-Object -First 1
  $setting = $row.'Inclusion Setting'
  if ($setting -notin @('No Auditing', 'Success', 'Failure', 'Success and Failure')) {
    throw "Unexpected WFP audit setting: '$setting'"
  }
  return $setting
}

function Set-WfpAuditSetting([string]$Setting) {
  $success = if ($Setting -like '*Success*') { 'enable' } else { 'disable' }
  $failure = if ($Setting -like '*Failure*') { 'enable' } else { 'disable' }
  & auditpol /set /subcategory:$wfpSubcategory /success:$success /failure:$failure | Out-Null
  if ($LASTEXITCODE -ne 0) { throw "auditpol /set failed with $LASTEXITCODE." }
}

function Test-LoopbackOrUnspecified([string]$Address) {
  if ([string]::IsNullOrWhiteSpace($Address)) { return $false }
  $ip = $null
  if (-not [System.Net.IPAddress]::TryParse($Address, [ref]$ip)) { return $false }
  if ($ip.IsIPv4MappedToIPv6) { $ip = $ip.MapToIPv4() }
  return [System.Net.IPAddress]::IsLoopback($ip) -or
    $ip.Equals([System.Net.IPAddress]::Any) -or
    $ip.Equals([System.Net.IPAddress]::IPv6Any)
}

function Get-OutboundWfpEvents([datetime]$Since) {
  $events = @()
  try {
    $events = @(Get-WinEvent -FilterHashtable @{
      LogName   = 'Security'
      Id        = 5156, 5157
      StartTime = $Since
    } -ErrorAction Stop)
  } catch {
    if ($_.FullyQualifiedErrorId -notlike 'NoMatchingEventsFound*') {
      throw
    }
  }

  $results = @()
  foreach ($ev in $events) {
    $xml = [xml]$ev.ToXml()
    $data = @{}
    foreach ($node in $xml.Event.EventData.Data) {
      $data[$node.Name] = $node.'#text'
    }
    if ($data['Direction'] -ne '%%14593') { continue }
    $dest = $data['DestAddress']
    if (Test-LoopbackOrUnspecified $dest) { continue }
    $results += [pscustomobject]@{
      TimeCreated = $ev.TimeCreated
      EventId     = $ev.Id
      ProcessId   = [int]$data['ProcessId']
      Application = $data['Application']
      Protocol    = $data['Protocol']
      DestAddress = $dest
      DestPort    = $data['DestPort']
    }
  }
  return $results
}

function Get-ProcessTreeIds([int]$RootPid) {
  $all = @(Get-CimInstance Win32_Process -Property ProcessId, ParentProcessId)
  $found = [System.Collections.Generic.HashSet[int]]::new()
  $queue = [System.Collections.Generic.Queue[int]]::new()
  [void]$found.Add($RootPid)
  $queue.Enqueue($RootPid)
  while ($queue.Count -gt 0) {
    $current = $queue.Dequeue()
    foreach ($proc in $all) {
      if ($proc.ParentProcessId -eq $current -and $found.Add([int]$proc.ProcessId)) {
        $queue.Enqueue([int]$proc.ProcessId)
      }
    }
  }
  return @($found)
}

$previousAudit = Get-WfpAuditSetting
$folder = Join-Path $env:LOCALAPPDATA 'Patient Side Scribe'
$exe = Join-Path $folder 'patient-side-scribe.exe'
$recording = Join-Path $PSScriptRoot 'recording.mjs'
$app = $null
$added = $false
$installed = $false
$primaryFailure = $false

try {
  & auditpol /set /subcategory:$wfpSubcategory /success:enable /failure:enable | Out-Null
  if ($LASTEXITCODE -ne 0) { throw "Could not enable WFP connection auditing (exit $LASTEXITCODE)." }

  # Prove WFP connection auditing is actually recording outbound connections.
  $canaryStart = (Get-Date).AddSeconds(-1)
  & curl.exe --silent --output NUL --max-time 15 https://go.microsoft.com
  if ($LASTEXITCODE -ne 0) { throw "Network canary failed with $LASTEXITCODE." }
  Start-Sleep -Seconds 2
  $canaryEvents = @(Get-OutboundWfpEvents $canaryStart | Where-Object { $_.Application -like '*\curl.exe' })
  if ($canaryEvents.Count -eq 0) {
    throw 'WFP connection auditing did not record the curl.exe canary connection.'
  }
  Write-Output "WFP connection auditing verified ($($canaryEvents.Count) canary event(s) for curl.exe)."

  $setup = Start-Process $Installer -ArgumentList '/S' -Wait -PassThru
  if ($setup.ExitCode -ne 0) { throw "The installer exited with $($setup.ExitCode)." }
  $installed = $true

  & node $recording add
  if ($LASTEXITCODE -ne 0) { throw "Could not add the recording (exit $LASTEXITCODE)." }
  $added = $true

  $watchStart = Get-Date
  $watchedPids = [System.Collections.Generic.HashSet[int]]::new()
  $app = Start-Process $exe -PassThru
  [void]$watchedPids.Add($app.Id)

  $deadline = (Get-Date).AddSeconds(30)
  do {
    Start-Sleep -Seconds 1
    foreach ($p in Get-ProcessTreeIds $app.Id) { [void]$watchedPids.Add($p) }
    $app.Refresh()
    if ($app.HasExited) { throw "The app exited with $($app.ExitCode)." }
    if ((Get-Date) -gt $deadline) { throw 'The app did not show its window.' }
  } until ($app.MainWindowTitle -eq 'Patient Side Scribe')

  $driver = Start-Process node -ArgumentList "`"$recording`"", 'delete', $app.Id -NoNewWindow -PassThru
  # Without this, PowerShell can lose the exit code.
  [void]$driver.Handle

  # Watches until the recording is deleted, then for 15 more seconds.
  $idle = 0
  while ($idle -lt 15) {
    if ($driver.HasExited) { $idle++ }
    Start-Sleep -Seconds 1
    foreach ($p in Get-ProcessTreeIds $app.Id) { [void]$watchedPids.Add($p) }
    $app.Refresh()
    if ($app.HasExited) { throw "The app exited with $($app.ExitCode)." }
  }
  if ($driver.ExitCode -ne 0) { throw "Unlocking and deleting the recording failed (exit $($driver.ExitCode))." }

  if (-not (Get-CimInstance Win32_Process -Filter "Name = 'msedgewebview2.exe' AND ParentProcessId = $($app.Id)")) {
    throw 'The app did not start WebView2.'
  }

  Stop-Process $app
  $app.WaitForExit()
  $app = $null
  Start-Sleep -Seconds 2

  $outbound = @(Get-OutboundWfpEvents $watchStart | Where-Object {
    $watchedPids.Contains($_.ProcessId) -or
      $_.Application -like '*\patient-side-scribe.exe' -or
      $_.Application -like '*\msedgewebview2.exe'
  })

  if ($outbound.Count -gt 0) {
    Write-Output 'Observed non-loopback outbound connections:'
    foreach ($hit in $outbound) {
      Write-Output "  Event=$($hit.EventId) PID=$($hit.ProcessId) Proto=$($hit.Protocol) Dest=$($hit.DestAddress):$($hit.DestPort) App=$($hit.Application)"
    }
    throw "Observed $($outbound.Count) non-loopback outbound connection(s) from the app or WebView2."
  }

  Write-Output "No non-loopback outbound connections observed from patient-side-scribe or WebView2 while it unlocked and deleted a recording (watched $($watchedPids.Count) PIDs)."
} catch {
  $primaryFailure = $true
  throw
} finally {
  $cleanupErrors = @()
  if ($app -and -not $app.HasExited) {
    try {
      Stop-Process $app -Force -ErrorAction Stop
      $app.WaitForExit()
    } catch {
      $cleanupErrors += "Could not stop app: $_"
    }
  }
  if ($installed) {
    $uninstaller = Join-Path $folder 'uninstall.exe'
    if (Test-Path -LiteralPath $uninstaller) {
      try {
        $removal = Start-Process $uninstaller -ArgumentList '/S' -Wait -PassThru
        if ($removal.ExitCode -ne 0) {
          $cleanupErrors += "Uninstaller exited with $($removal.ExitCode)."
        }
      } catch {
        $cleanupErrors += "Could not uninstall app: $_"
      }
    }
  }
  if ($added) {
    & node $recording remove
    if ($LASTEXITCODE -ne 0) { $cleanupErrors += "Could not remove the recording (exit $LASTEXITCODE)." }
  }
  try {
    Set-WfpAuditSetting $previousAudit
  } catch {
    $cleanupErrors += "Could not restore WFP audit setting: $_"
  }
  if ($cleanupErrors.Count -gt 0) {
    if ($primaryFailure) {
      Write-Warning ($cleanupErrors -join "`n")
    } else {
      throw ($cleanupErrors -join "`n")
    }
  }
}
