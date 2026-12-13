# Long-running soak test.
#
# Runs the installed/portable Dex for N hours while sampling memory, handles,
# threads, CPU and the webview footprint, and (optionally) submits a real goal
# through the authenticated local bridge on a fixed cadence. Use it before a
# release to catch leaks that a 10-second benchmark cannot see.
#
# Usage:
#   powershell -File scripts/soak.ps1                          # 24 h idle
#   powershell -File scripts/soak.ps1 -Hours 2 -IntervalSeconds 30
#   powershell -File scripts/soak.ps1 -ExecutionEveryMinutes 30
#
# Output: release-output/soak/soak-<timestamp>.csv plus a summary on exit.
# (release-output/, not dist/: Vite empties dist/ on every frontend build,
# which deleted soak samples mid-run in an earlier attempt.)
# Exit code 1 when the process dies, memory grows monotonically beyond the
# thresholds, or handles grow without bound.

param(
    [double]$Hours = 24,
    [int]$IntervalSeconds = 60,
    [int]$ExecutionEveryMinutes = 0,
    [string]$Exe = (Join-Path (Split-Path -Parent $PSScriptRoot) 'dex.exe'),
    [switch]$Attach
)

$ErrorActionPreference = 'Stop'

if (-not (Test-Path $Exe)) {
    throw "Dex executable not found at $Exe. Build it first (npm run release) or pass -Exe."
}

$outDir = Join-Path (Split-Path -Parent $PSScriptRoot) 'release-output\soak'
New-Item -ItemType Directory -Force -Path $outDir | Out-Null
$stamp = Get-Date -Format 'yyyyMMdd-HHmmss'
$csv = Join-Path $outDir "soak-$stamp.csv"

$deadline = (Get-Date).AddHours($Hours)
$started = Get-Date
$restarts = 0
$executionsSent = 0
$lastExecution = Get-Date

function Get-DexProcess {
    # Prefer the process running our target exe when several dex processes
    # coexist (e.g. a test build side-by-side); fall back to any dex.
    $all = @(Get-Process dex -ErrorAction SilentlyContinue)
    if ($all.Count -eq 0) { return $null }
    $mine = $all | Where-Object { $_.Path -eq $Exe } | Select-Object -First 1
    if ($mine) { return $mine }
    return $all | Select-Object -First 1
}

function Start-DexWithRetry([string]$Reason, [int]$Attempts = 5) {
    # A single transient exit (user closed the window, AV scan delay, slow
    # first paint) must not abort a multi-hour soak. Retry with a short
    # settle before giving up; caller decides whether to throw.
    for ($i = 1; $i -le $Attempts; $i++) {
        Write-Warning "[soak] $Reason (attempt $i/$Attempts); launching $Exe"
        Start-Process -FilePath $Exe -WorkingDirectory (Split-Path -Parent $Exe) | Out-Null
        Start-Sleep -Seconds 12
        $p = Get-DexProcess
        if ($p) { return $p }
    }
    return $null
}

function Get-WebviewFootprint {
    $procs = Get-CimInstance Win32_Process -Filter "Name='msedgewebview2.exe'" -ErrorAction SilentlyContinue
    if (-not $procs) { return @{ Count = 0; WorkingSet = 0 } }
    $total = 0
    $owned = 0
    foreach ($p in $procs) {
        $proc = Get-Process -Id $p.ProcessId -ErrorAction SilentlyContinue
        if ($proc) { $total += $proc.WorkingSet64; $owned++ }
    }
    return @{ Count = $owned; WorkingSet = [math]::Round($total / 1MB) }
}

if (-not $Attach) {
    Write-Host "[soak] launching $Exe"
    $null = Start-DexWithRetry 'Dex did not start' -Attempts 3
}

$proc = Get-DexProcess
if (-not $proc) { throw 'Dex did not start' }

"collected_at,elapsed_min,pid,working_set_mb,private_mb,handles,threads,cpu_percent,webview_procs,webview_ws_mb,executions" |
    Set-Content -Encoding utf8 $csv

Write-Host "[soak] sampling into $csv (until $($deadline.ToString('u')))"
$lastCpuSample = $null

while ((Get-Date) -lt $deadline) {
    $proc = Get-DexProcess
    if (-not $proc) {
        Write-Warning '[soak] Dex exited during the run'
        $restarts++
        $proc = Start-DexWithRetry 'Dex exited during the run'
        if (-not $proc) { throw 'Dex could not be restarted after 5 attempts' }
        # New pid: previous CPU sample belongs to the dead process and would
        # produce a bogus (even negative) delta. Force a fresh baseline.
        $lastCpuSample = $null
        $lastExecution = Get-Date
    }

    $proc.Refresh()
    $cpu = $null
    if ($lastCpuSample) {
        $deltaCpu = $proc.TotalProcessorTime.TotalSeconds - $lastCpuSample.Cpu
        $deltaWall = ((Get-Date) - $lastCpuSample.At).TotalSeconds
        if ($deltaWall -gt 0 -and $deltaCpu -ge 0) { $cpu = [math]::Round(($deltaCpu / $deltaWall) * 100, 2) }
        # deltaCpu < 0 means the pid changed under us (external restart):
        # leave $cpu $null for this sample instead of emitting garbage.
    }
    $lastCpuSample = @{ Cpu = $proc.TotalProcessorTime.TotalSeconds; At = Get-Date }

    if ($ExecutionEveryMinutes -gt 0 -and ((Get-Date) - $lastExecution).TotalMinutes -ge $ExecutionEveryMinutes) {
        try {
            $tokenPath = Join-Path $env:APPDATA 'Dex\bridge.token'
            if (Test-Path $tokenPath) {
                $token = (Get-Content $tokenPath -Raw).Trim()
                $body = @{ goal = 'Report system stats and current time' } | ConvertTo-Json
                Invoke-RestMethod -Uri 'http://127.0.0.1:32123/api/goal' -Method Post -Body $body `
                    -ContentType 'application/json' -Headers @{ 'X-Dex-Auth' = $token } -TimeoutSec 30 | Out-Null
                $executionsSent++
            }
        } catch {
            Write-Warning "[soak] execution request failed: $($_.Exception.Message)"
        }
        $lastExecution = Get-Date
    }

    $webview = Get-WebviewFootprint
    $elapsed = [math]::Round(((Get-Date) - $started).TotalMinutes, 1)
    [pscustomobject]@{
        collected_at   = (Get-Date).ToString('u')
        elapsed_min    = $elapsed
        pid            = $proc.Id
        working_set_mb = [math]::Round($proc.WorkingSet64 / 1MB)
        private_mb     = [math]::Round($proc.PrivateMemorySize64 / 1MB)
        handles        = $proc.HandleCount
        threads        = $proc.Threads.Count
        cpu_percent    = $cpu
        webview_procs  = $webview.Count
        webview_ws_mb  = $webview.WorkingSet
        executions     = $executionsSent
    } | Export-Csv -Path $csv -NoTypeInformation -Append -Encoding utf8

    Start-Sleep -Seconds $IntervalSeconds
}

$rows = Import-Csv $csv
$first = $rows | Select-Object -First 10
$last = $rows | Select-Object -Last 10
$avg = { param($list, $prop) ($list | Measure-Object -Property $prop -Average).Average }

$wsGrowth = [math]::Round((& $avg $last 'working_set_mb') - (& $avg $first 'working_set_mb'), 1)
$handleGrowth = [math]::Round((& $avg $last 'handles') - (& $avg $first 'handles'), 1)

Write-Host ''
Write-Host '=== soak summary ==='
Write-Host ("samples        : {0}" -f $rows.Count)
Write-Host ("duration       : {0:N1} h" -f (((Get-Date) - $started).TotalHours))
Write-Host ("restarts       : {0}" -f $restarts)
Write-Host ("executions     : {0}" -f $executionsSent)
Write-Host ("working set    : {0:N0} MB -> {1:N0} MB ({2:+0;-0} MB)" -f (& $avg $first 'working_set_mb'), (& $avg $last 'working_set_mb'), $wsGrowth)
Write-Host ("private commit : {0:N0} MB -> {1:N0} MB" -f (& $avg $first 'private_mb'), (& $avg $last 'private_mb'))
Write-Host ("handles        : {0:N0} -> {1:N0} ({2:+0;-0})" -f (& $avg $first 'handles'), (& $avg $last 'handles'), $handleGrowth)
Write-Host ("webview        : {0:N0} MB" -f (& $avg $last 'webview_ws_mb'))
Write-Host "csv            : $csv"

$failed = $false
if ($restarts -gt 0) { Write-Warning 'FAIL: process restarted during soak'; $failed = $true }
if ($wsGrowth -gt 150) { Write-Warning "FAIL: working set grew by more than 150 MB ($wsGrowth MB)"; $failed = $true }
if ($handleGrowth -gt 500) { Write-Warning "FAIL: handle count grew by more than 500 ($handleGrowth)"; $failed = $true }

exit ([int]$failed)
