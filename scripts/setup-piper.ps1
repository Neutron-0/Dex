# Dex local neural TTS setup: installs Piper (offline, free) + voice models
# into models/tts/. Safe to re-run; skips files that already exist.
# Piper is MIT-licensed; voice models are from rhasspy/piper-voices (MIT).
$ErrorActionPreference = "Stop"
$Root = Split-Path -Parent $PSScriptRoot
$PiperDir = Join-Path $Root "models/tts/piper"
$VoiceDir = Join-Path $Root "models/tts/voices"
New-Item -ItemType Directory -Force $PiperDir, $VoiceDir | Out-Null

function Get-FileFast([string]$Url, [string]$Out) {
    if (Test-Path $Out) { Write-Host "exists: $Out"; return }
    Write-Host "downloading $Url"
    & curl.exe -L --retry 3 --fail -o $Out $Url
    if ($LASTEXITCODE -ne 0) { throw "download failed: $Url" }
}

$zip = Join-Path $env:TEMP "dex_piper_windows_amd64.zip"
Get-FileFast "https://github.com/rhasspy/piper/releases/download/2023.11.14-2/piper_windows_amd64.zip" $zip
Expand-Archive $zip -DestinationPath $PiperDir -Force

# <voice id> maps to en/<lang>/<speaker>/<quality>/<id>
$voices = @(
    "en/en_US/lessac/medium/en_US-lessac-medium",
    "en/en_US/amy/medium/en_US-amy-medium",
    "en/en_GB/alan/medium/en_GB-alan-medium"
)
foreach ($v in $voices) {
    Get-FileFast "https://huggingface.co/rhasspy/piper-voices/resolve/main/$v.onnx" (Join-Path $VoiceDir ([IO.Path]::GetFileName($v) + ".onnx"))
    Get-FileFast "https://huggingface.co/rhasspy/piper-voices/resolve/main/$v.onnx.json" (Join-Path $VoiceDir ([IO.Path]::GetFileName($v) + ".onnx.json"))
}

Write-Host "Piper installed under models/tts/. In Dex: Settings -> Voice -> engine 'Piper local' (or Auto)."
