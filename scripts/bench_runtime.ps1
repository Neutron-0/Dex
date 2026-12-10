# Dex runtime footprint benchmark (repeatable)
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File scripts/bench_runtime.ps1
#
# Launches the portable root dex.exe, measures cold start, then samples idle
# CPU / memory for 10 s and prints a one-screen report. Exits the app again.
# Use it to compare builds (debug vs release, before/after a change) instead
# of relying on Task Manager anecdotes.

param(
  [string]$Exe = (Join-Path (Split-Path $PSScriptRoot -Parent) "dex.exe"),
  [int]$IdleSeconds = 10,
  [int]$SettleSeconds = 12
)

$ErrorActionPreference = 'Stop'
if (-not (Test-Path $Exe)) { throw "dex.exe not found: $Exe" }

Get-Process dex -ErrorAction SilentlyContinue | Stop-Process -Force
Start-Sleep -Seconds 2

$sw = [Diagnostics.Stopwatch]::StartNew()
$proc = Start-Process -FilePath $Exe -WorkingDirectory (Split-Path $Exe -Parent) -PassThru
while ($sw.Elapsed.TotalSeconds -lt 30) {
  $proc.Refresh()
  if ($proc.MainWindowHandle -ne 0) { break }
  Start-Sleep -Milliseconds 100
}
$startSeconds = [math]::Round($sw.Elapsed.TotalSeconds, 2)

Start-Sleep -Seconds $SettleSeconds
$proc.Refresh()
$cpu0 = $proc.TotalProcessorTime.TotalMilliseconds
Start-Sleep -Seconds $IdleSeconds
$proc.Refresh()
$cpu1 = $proc.TotalProcessorTime.TotalMilliseconds

$cpuPct = [math]::Round((($cpu1 - $cpu0) / 1000 / $IdleSeconds) / [Environment]::ProcessorCount * 100, 2)
$wsMB = [math]::Round($proc.WorkingSet64 / 1MB, 0)
$privMB = [math]::Round($proc.PrivateMemorySize64 / 1MB, 0)

# Only WebView2 processes owned by this app: walk the process tree from
# dex.exe (the browser process is a child; renderers/GPU are its children).
$owned = @()
try {
  $all = Get-CimInstance Win32_Process
  $byParent = @{}
  foreach ($p in $all) {
    if (-not $byParent.ContainsKey([int]$p.ParentProcessId)) { $byParent[[int]$p.ParentProcessId] = @() }
    $byParent[[int]$p.ParentProcessId] += $p
  }
  $queue = [System.Collections.Generic.Queue[int]]::new()
  $queue.Enqueue([int]$proc.Id)
  while ($queue.Count -gt 0) {
    $pid0 = $queue.Dequeue()
    foreach ($c in ($byParent[$pid0])) {
      if ($c.Name -eq 'msedgewebview2.exe') { $owned += $c }
      $queue.Enqueue([int]$c.ProcessId)
    }
  }
} catch { }
$wvWS = 0
if ($owned.Count -gt 0) {
  $ids = $owned.ProcessId
  $wvWS = [math]::Round((Get-Process -Id $ids -ErrorAction SilentlyContinue | Measure-Object WorkingSet64 -Sum).Sum / 1MB, 0)
}

"=== Dex runtime footprint ==="
"exe            : $Exe"
"cold start     : ${startSeconds}s (to first window)"
"idle CPU       : ${cpuPct}% of one core (${IdleSeconds}s sample)"
"dex working set: ${wsMB} MB"
"dex private    : ${privMB} MB (commit)"
"threads        : $($proc.Threads.Count)"
"handles        : $($proc.HandleCount)"
"webview procs  : $($owned.Count)  working set ${wvWS} MB"
"approx total WS: $($wsMB + $wvWS) MB"

Get-Process dex -ErrorAction SilentlyContinue | Stop-Process -Force
