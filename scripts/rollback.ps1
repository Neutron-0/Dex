# Roll back Dex to a previous release.
#
# Updates are one-way at the installer level, so rollback means running an
# older installer. This script finds one locally (dist/releases/<version>) or
# downloads it from GitHub Releases, then installs it silently.
#
# Usage:
#   powershell -File scripts/rollback.ps1 -List
#   powershell -File scripts/rollback.ps1 -Version 0.2.0
#   powershell -File scripts/rollback.ps1 -Version 0.2.0 -DryRun

param(
    [string]$Version,
    [switch]$List,
    [switch]$DryRun
)

$ErrorActionPreference = 'Stop'
$repoRoot = Split-Path -Parent $PSScriptRoot
$localReleases = Join-Path $repoRoot 'dist\releases'

function Find-LocalInstaller([string]$ver) {
    $dir = Join-Path $localReleases $ver
    if (-not (Test-Path $dir)) { return $null }
    Get-ChildItem -Path $dir -Filter '*setup.exe' -ErrorAction SilentlyContinue |
        Sort-Object Length -Descending | Select-Object -First 1
}

if ($List) {
    Write-Host 'Local releases:'
    if (Test-Path $localReleases) {
        Get-ChildItem $localReleases -Directory |
            Sort-Object Name |
            ForEach-Object {
                $exe = Find-LocalInstaller $_.Name
                if ($exe) { Write-Host ("  {0,-10} {1} ({2:N1} MB)" -f $_.Name, $exe.Name, ($exe.Length / 1MB)) }
            }
    }
    Write-Host ''
    Write-Host 'Remote releases:  gh release list --repo Neutron-0/Dex'
    exit 0
}

if (-not $Version) { throw 'Provide -Version <x.y.z> (or -List).' }

$installer = Find-LocalInstaller $Version
if (-not $installer) {
    $url = "https://github.com/Neutron-0/Dex/releases/download/v$Version/Dex_${Version}_x64-setup.exe"
    $target = Join-Path $env:TEMP "Dex_${Version}_x64-setup.exe"
    Write-Host "[rollback] downloading $url"
    if (-not $DryRun) {
        Invoke-WebRequest -Uri $url -OutFile $target -UseBasicParsing
    }
    $installer = Get-Item $target
}

Write-Host "[rollback] would install $($installer.FullName)"
if ($DryRun) { Write-Host '[rollback] dry run; nothing installed'; exit 0 }

# NSIS silent install. The installer replaces the existing install in place.
$proc = Start-Process -FilePath $installer.FullName -ArgumentList '/S' -PassThru -Wait
if ($proc.ExitCode -ne 0) { throw "installer exited with code $($proc.ExitCode)" }

Write-Host "[rollback] Dex $Version reinstalled. Relaunch it from the Start Menu."
Write-Host '[rollback] user data (%APPDATA%\Dex) was intentionally left intact.'
