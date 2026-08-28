# check-secrets.ps1 — pre-commit/pre-push secret guard for the Dex repo.
#
# Scans tracked source files for API-key-shaped strings and exits non-zero if
# any real-looking credential is found, so keys can never be committed/pushed.

$ErrorActionPreference = "Stop"

# Known-fake test values that are allowed to appear (documented, not secrets).
$Allowlist = @(
    "sk-abcdefghijklmnopqrstuvwxyz",
    "ghp_abcdefghijklmnopqrstuvwxyz123456",
    "ghp_abcdefghijklmnopqrstuvwxyzABCDEFGHIJ",
    "ghp_123456789012345678901234567890123456",
    "sk-ant-api03-abcdef1234567890abcdef123456",
    "Bearer sk-1234567890abcdef1234567890abcdef123456",
    "xoxb-123-secret",
    "AKIA1234567890ABCDEF",
    "-----BEGIN PRIVATE KEY-----"
)

# High-signal credential patterns (regex, case-sensitive where it matters).
$Patterns = @(
    "gsk_[A-Za-z0-9]{20,}",                    # Groq
    "sk-or-v1-[A-Za-z0-9]{20,}",               # OpenRouter
    "sk-ant-[A-Za-z0-9]{20,}",                 # Anthropic
    "AIza[A-Za-z0-9_\-]{20,}",                 # Google
    "ghp_[A-Za-z0-9]{20,}",                    # GitHub PAT
    "gho_[A-Za-z0-9]{20,}",                    # GitHub OAuth
    "xox[baprs]-[A-Za-z0-9\-]{10,}",           # Slack
    "AKIA[0-9A-Z]{16}",                        # AWS access key
    "-----BEGIN (RSA |EC |OPENSSH |DSA )?PRIVATE KEY-----",  # private keys
    "Bearer [A-Za-z0-9._\-]{30,}"              # generic bearer tokens
)

$Root = Split-Path -Parent $PSScriptRoot

# Tracked and staged files from git
$tracked = git ls-files
$staged = git diff --name-only --cached

$allFiles = ($tracked + $staged) | Select-Object -Unique

$violations = @()
foreach ($rel in $allFiles) {
    if (-not $rel) { continue }
    # Clean possible arrow notation from renames
    if ($rel -match '->') {
        $rel = ($rel -split '->')[-1].Trim()
    }
    $fullPath = Join-Path $Root $rel
    if (-not (Test-Path -LiteralPath $fullPath -PathType Leaf)) { continue }

    $item = Get-Item -LiteralPath $fullPath
    if ($item.Length -gt 2MB) { continue }
    $ext = $item.Extension.ToLowerInvariant()
    if ($ext -in @(".png", ".jpg", ".jpeg", ".gif", ".ico", ".icns", ".woff", ".woff2", ".ttf", ".exe", ".dll", ".bin", ".lock")) { continue }

    $content = Get-Content -LiteralPath $fullPath -Raw -ErrorAction SilentlyContinue
    if (-not $content) { continue }

    foreach ($p in $Patterns) {
        if ($content -match $p) {
            foreach ($m in [regex]::Matches($content, $p)) {
                $value = $m.Value
                # Redact most of the value in output; keep enough to identify.
                $short = if ($value.Length -gt 12) { $value.Substring(0, 6) + ".." + $value.Substring($value.Length - 4) } else { $value }
                if ($Allowlist -contains $value) { continue }
                $violations += [PSCustomObject]@{
                    File  = $rel
                    Match = $short
                }
            }
        }
    }
}

if ($violations.Count -gt 0) {
    Write-Host "`n[check-secrets] BLOCKED: potential secrets found!" -ForegroundColor Red
    $violations | ForEach-Object { Write-Host ("  - {0}  ({1})" -f $_.File, $_.Match) -ForegroundColor Red }
    Write-Host "Remove them before committing. If this is a documented test dummy, add it to the Allowlist in scripts/check-secrets.ps1.`n"
    exit 1
}

Write-Host "[check-secrets] OK - no API keys or private-key material found." -ForegroundColor Green
exit 0
