# Authenticode signing hook for Tauri's bundler.
#
# Tauri calls this once per produced binary/installer with the file path as the
# first argument (configured as `bundle.windows.signCommand`). When no
# certificate is configured the script exits successfully and the build stays
# unsigned, so local development and CI without secrets keep working.
#
# Configure one of:
#   $env:DEX_SIGN_PFX        path to a .pfx/.p12 code-signing certificate
#   $env:DEX_SIGN_PASSWORD   its password
#   $env:DEX_SIGN_THUMBPRINT SHA-1 thumbprint of a cert in CurrentUser\My
# Optional:
#   $env:DEX_SIGN_TIMESTAMP  RFC3161 timestamp URL (default: DigiCert)
#
# Verify with:  Get-AuthenticodeSignature <file> | Format-List

param(
    [Parameter(Mandatory = $true, Position = 0)]
    [string]$FilePath
)

$ErrorActionPreference = 'Stop'

if (-not (Test-Path -LiteralPath $FilePath)) {
    Write-Error "sign-windows: file not found: $FilePath"
    exit 1
}

$thumbprint = $env:DEX_SIGN_THUMBPRINT
$pfx = $env:DEX_SIGN_PFX
$password = $env:DEX_SIGN_PASSWORD
$timestamp = if ($env:DEX_SIGN_TIMESTAMP) { $env:DEX_SIGN_TIMESTAMP } else { 'http://timestamp.digicert.com' }

if (-not $thumbprint -and -not $pfx) {
    Write-Host "[sign-windows] no certificate configured (DEX_SIGN_PFX / DEX_SIGN_THUMBPRINT); leaving unsigned: $FilePath"
    exit 0
}

# Locate signtool.exe: PATH first, then the newest Windows SDK.
$signtool = (Get-Command signtool.exe -ErrorAction SilentlyContinue).Source
if (-not $signtool) {
    $sdkRoots = @(
        "${env:ProgramFiles(x86)}\Windows Kits\10\bin",
        "$env:ProgramFiles\Windows Kits\10\bin"
    ) | Where-Object { Test-Path $_ }
    foreach ($root in $sdkRoots) {
        $candidate = Get-ChildItem -Path $root -Recurse -Filter signtool.exe -ErrorAction SilentlyContinue |
            Where-Object { $_.FullName -match '\\x64\\signtool\.exe$' } |
            Sort-Object FullName -Descending |
            Select-Object -First 1
        if ($candidate) { $signtool = $candidate.FullName; break }
    }
}

if (-not $signtool) {
    Write-Error 'sign-windows: certificate configured but signtool.exe was not found. Install the Windows SDK signing tools.'
    exit 1
}

$signArgs = @('sign', '/fd', 'sha256', '/td', 'sha256', '/tr', $timestamp)

if ($thumbprint) {
    $signArgs += @('/sha1', $thumbprint)
} else {
    $signArgs += @('/f', $pfx)
    if ($password) { $signArgs += @('/p', $password) }
}

$signArgs += $FilePath

Write-Host "[sign-windows] signing $FilePath"
& $signtool @signArgs
if ($LASTEXITCODE -ne 0) {
    Write-Error "sign-windows: signtool failed with exit code $LASTEXITCODE"
    exit $LASTEXITCODE
}

$signature = Get-AuthenticodeSignature -LiteralPath $FilePath
if ($signature.Status -eq 'Valid') {
    Write-Host "[sign-windows] OK: $FilePath ($($signature.SignerCertificate.Subject))"
    exit 0
}

# Self-signed / private-CA certificates sign correctly but chain to an
# untrusted root, which PowerShell reports as UnknownError. Accept that
# only when the signer is exactly the configured certificate; a real CA
# certificate must reach Valid or the build fails.
$expectedThumb = $thumbprint
$signerThumb = $signature.SignerCertificate.Thumbprint
if ($signature.Status -eq 'UnknownError' -and $signerThumb -and (-not $expectedThumb -or $signerThumb -eq $expectedThumb)) {
    Write-Warning "[sign-windows] signed but chain untrusted (self-signed/private CA?): $FilePath ($($signature.SignerCertificate.Subject))"
    exit 0
}

Write-Error "sign-windows: signature status is '$($signature.Status)' for $FilePath ($($signature.StatusMessage))"
exit 1

