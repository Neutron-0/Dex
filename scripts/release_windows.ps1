# Build, sign, package and describe a Windows release.
#
# Produces:
#   src-tauri/target/release/bundle/nsis/Dex_<version>_x64-setup.exe
#   src-tauri/target/release/bundle/msi/Dex_<version>_x64_en-US.msi
#   src-tauri/target/release/bundle/nsis/<name>.exe.sig                (updater signature)
#   dist/releases/latest.json                                  (updater manifest)
#
# Authenticode signing runs after bundling (scripts\sign-windows.ps1) when
# DEX_SIGN_PFX / DEX_SIGN_THUMBPRINT is set; see docs/PRODUCTION.md.
# Updater payload signing uses TAURI_SIGNING_PRIVATE_KEY.
#
# Usage:
#   powershell -File scripts/release_windows.ps1 -Version 0.3.1
#   powershell -File scripts/release_windows.ps1 -Version 0.3.1 -SkipBuild

param(
    [Parameter(Mandatory = $true)]
    [string]$Version,
    [switch]$SkipBuild
)

$ErrorActionPreference = 'Stop'
$repoRoot = Split-Path -Parent $PSScriptRoot
Set-Location $repoRoot

$tag = "v$Version"
$releasesDir = Join-Path $repoRoot 'dist\releases'

if (-not $env:TAURI_SIGNING_PRIVATE_KEY) {
    $defaultKey = Join-Path $env:USERPROFILE '.tauri\dex-updater.key'
    if (Test-Path $defaultKey) {
        $env:TAURI_SIGNING_PRIVATE_KEY = $defaultKey
        Write-Host "[release] using updater key $defaultKey"
        $passFile = Join-Path $env:USERPROFILE '.tauri\dex-updater.pass'
        if (-not $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD -and (Test-Path $passFile)) {
            $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = (Get-Content $passFile -Raw).Trim()
            Write-Host '[release] using updater key password from dex-updater.pass'
        }
    } else {
        Write-Warning '[release] TAURI_SIGNING_PRIVATE_KEY is not set; updater artifacts cannot be signed.'
    }
}

if (-not $SkipBuild) {
    # Fail fast (before a 15-minute build) if updater artifacts are enabled
    # but no signing key is available: the bundler errors only at the very
    # end, after producing bundles, with a cryptic message.
    $confForCheck = Get-Content (Join-Path $repoRoot 'src-tauri\tauri.conf.json') -Raw | ConvertFrom-Json
    if ($confForCheck.bundle.createUpdaterArtifacts -eq $true -and -not $env:TAURI_SIGNING_PRIVATE_KEY) {
        throw "[release] bundle.createUpdaterArtifacts is enabled but TAURI_SIGNING_PRIVATE_KEY is not set (and no default key at ~/.tauri/dex-updater.key). Set the updater key env/secret, or set createUpdaterArtifacts=false for a build without updater artifacts."
    }

    # Keep memory bounded on 8-16 GB machines (clippy/rustc are memory hungry).
    if (-not $env:CARGO_BUILD_JOBS) { $env:CARGO_BUILD_JOBS = '2' }
    Write-Host "[release] building $tag"

    # Authenticode must happen inside the bundler: the app exe has to be
    # signed BEFORE NSIS/MSI package it, otherwise the installed exe is
    # unsigned even if the installer itself gets signed afterwards.
    # The bundler resolves relative signCommand paths against its cwd,
    # which for the NSIS uninstaller is a temp dir, so inject an absolute
    # path for the duration of the build and restore the config after.
    $confPath = Join-Path $repoRoot 'src-tauri\tauri.conf.json'
    $confBackup = [System.IO.File]::ReadAllBytes($confPath)
    $injected = $false
    try {
        if ($env:DEX_SIGN_PFX -or $env:DEX_SIGN_THUMBPRINT) {
            # The bundler tokenizes signCommand on whitespace, so the script
            # path must be a single token: use its 8.3 short path (no spaces,
            # no quoting needed) on any machine.
            $fso = New-Object -ComObject Scripting.FileSystemObject
            $signScriptAbs = $fso.GetFile((Join-Path $repoRoot 'src-tauri\sign-windows.ps1')).ShortPath
            $conf = Get-Content $confPath -Raw | ConvertFrom-Json
            $conf.bundle.windows | Add-Member -NotePropertyName signCommand -NotePropertyValue "powershell -NoProfile -ExecutionPolicy Bypass -File $signScriptAbs %1" -Force
            $confText = $conf | ConvertTo-Json -Depth 20
            [System.IO.File]::WriteAllText($confPath, $confText, (New-Object System.Text.UTF8Encoding($false)))
            $injected = $true
            Write-Host "[release] injected bundle.windows.signCommand for signed bundling"
        }
        npx tauri build --bundles nsis,msi
        $buildExit = $LASTEXITCODE
    } finally {
        if ($injected) {
            [System.IO.File]::WriteAllBytes($confPath, $confBackup)
            Write-Host '[release] restored tauri.conf.json'
        }
    }
    if ($buildExit -ne 0) { throw "tauri build failed with exit code $buildExit" }
}

$bundleRoot = Join-Path $repoRoot 'src-tauri\target\release\bundle'
New-Item -ItemType Directory -Force -Path $releasesDir | Out-Null
$nsis = Get-ChildItem -Path (Join-Path $bundleRoot 'nsis') -Filter '*setup.exe' -ErrorAction SilentlyContinue |
    Sort-Object LastWriteTime -Descending | Select-Object -First 1
$msi = Get-ChildItem -Path (Join-Path $bundleRoot 'msi') -Filter '*.msi' -ErrorAction SilentlyContinue |
    Sort-Object LastWriteTime -Descending | Select-Object -First 1

if (-not $nsis) { throw 'no NSIS installer produced' }

# Authenticode-sign the executable and both installers after bundling. Doing
# this here (instead of via bundle.windows.signCommand) is deliberate: the
# bundler invokes signing hooks from several working directories, including a
# temporary one for the NSIS uninstaller, where a repo-relative script cannot
# be resolved. Signing after the fact sees stable absolute paths.
if ($env:DEX_SIGN_PFX -or $env:DEX_SIGN_THUMBPRINT) {
    $signScript = Join-Path $repoRoot 'src-tauri\sign-windows.ps1'
    $targets = @((Join-Path $repoRoot 'src-tauri\target\release\dex.exe'), $nsis.FullName)
    if ($msi) { $targets += $msi.FullName }
    foreach ($target in $targets) {
        if (Test-Path $target) {
            & powershell -NoProfile -ExecutionPolicy Bypass -File $signScript $target
            if ($LASTEXITCODE -ne 0) { throw "signing failed for $target" }
        }
    }
} else {
    Write-Warning '[release] no Authenticode certificate configured; artifacts are unsigned.'
}

# Order matters: Authenticode changes the installer bytes, so the updater
# (minisign) signature from createUpdaterArtifacts is stale the moment we
# sign. Regenerate it over the final signed installer before reading it
# into latest.json, otherwise installed clients will reject the update.
if ($env:TAURI_SIGNING_PRIVATE_KEY -and $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD) {
    Write-Host "[release] re-signing updater payload: $($nsis.Name)"
    # Clear the build-time env vars for this invocation: tauri-cli 2.13's
    # signer auto-reads TAURI_SIGNING_PRIVATE_KEY as a --private-key source,
    # which conflicts with the explicit -f <path> ("cannot be used with").
    $savedKeyEnv = $env:TAURI_SIGNING_PRIVATE_KEY
    $savedPassEnv = $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD
    Remove-Item Env:TAURI_SIGNING_PRIVATE_KEY -ErrorAction SilentlyContinue
    Remove-Item Env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD -ErrorAction SilentlyContinue
    & npx tauri signer sign -f $savedKeyEnv -p $savedPassEnv $nsis.FullName *> $null
    $signExit = $LASTEXITCODE
    $env:TAURI_SIGNING_PRIVATE_KEY = $savedKeyEnv
    $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = $savedPassEnv
    if ($signExit -ne 0) { throw "updater re-sign failed with exit code $signExit" }
} else {
    Write-Warning '[release] updater key/password not set; keeping bundler .sig (valid only if unsigned).'
}

# Updater payload signature produced by createUpdaterArtifacts: the NSIS
# installer itself is the payload and the `.sig` file holds the minisign
# signature referenced by latest.json.
# Cast to [string]: a bare Get-Content result carries PSPath/PSDrive note
# properties that ConvertTo-Json would serialize instead of the text.
$sigFile = "$($nsis.FullName).sig"
$signature = if (Test-Path $sigFile) { ([string](Get-Content $sigFile -Raw)).Trim() } else { $null }

$notes = ''
$notesFile = Join-Path $repoRoot "docs\releases\$Version.md"
if (Test-Path $notesFile) { $notes = [string](Get-Content $notesFile -Raw) }

$baseUrl = "https://github.com/Neutron-0/Dex/releases/download/$tag"
$latest = [ordered]@{
    version   = $Version
    notes     = $notes
    pub_date  = (Get-Date).ToUniversalTime().ToString('yyyy-MM-ddTHH:mm:ssZ')
    platforms = [ordered]@{
        'windows-x86_64' = [ordered]@{
            signature = if ($signature) { $signature } else { '' }
            url       = "$baseUrl/$([uri]::EscapeDataString($nsis.Name))"
        }
    }
}

$latestPath = Join-Path $releasesDir 'latest.json'
# No BOM: the updater's JSON parser (serde_json) rejects UTF-8 BOMs, and
# PowerShell 5.1's `-Encoding utf8` writes one.
$jsonText = $latest | ConvertTo-Json -Depth 6
[System.IO.File]::WriteAllText($latestPath, $jsonText, (New-Object System.Text.UTF8Encoding($false)))

# Keep a copy of every artifact so a bad release can be rolled back locally.
$staging = Join-Path $releasesDir $Version
New-Item -ItemType Directory -Force -Path $staging | Out-Null
Copy-Item $nsis.FullName $staging -Force
if ($msi) { Copy-Item $msi.FullName $staging -Force }
if (Test-Path $sigFile) { Copy-Item $sigFile $staging -Force }
Copy-Item $latestPath $staging -Force

Write-Host ''
Write-Host "[release] installer : $($nsis.FullName) ($([math]::Round($nsis.Length / 1MB, 1)) MB)"
if ($msi) { Write-Host "[release] msi       : $($msi.FullName) ($([math]::Round($msi.Length / 1MB, 1)) MB)" }
Write-Host "[release] updater   : $(if ($signature) { "$sigFile (signed)" } else { 'missing signature (unsigned build?)' })"
Write-Host "[release] manifest  : $latestPath"
Write-Host ''
Write-Host 'Next: attach the installer, msi, its .sig and latest.json to the GitHub release.'
Write-Host "      gh release create $tag --title `"Dex $Version`" --notes-file docs/releases/$Version.md $staging/*"

