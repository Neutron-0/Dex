# check-secrets.ps1 — pre-commit/pre-push secret guard for the Dex repo.
#
# Scans tracked source files for API-key-shaped strings and exits non-zero if
# any real-looking credential is found, so keys can never be committed/pushed.
#
# Usage:
#   powershell -ExecutionPolicy Bypass -File scripts/check-secrets.ps1
#
# Wired into package.json as `npm run check:secrets` and into
# .git/hooks/pre-commit (local install via scripts/install-git-hooks.ps1).

$ErrorActionPreference = "Stop"

# Directories that are build output / vendored / not ours to police.
$ExcludedDirs = @(
    ".git",
    "node_modules",
    "dist",
    "target",
    "native\target",
    "src-tauri\target",
    ".freebuff"
)

# Known-fake test values that are allowed to appear (documented, not secrets).
$Allowlist = @(
    "sk-abcdefghijklmnopqrstuvwxyz",           # vendored reference test dummy
    "ghp_abcdefghijklmnopqrstuvwxyz123456",    # refrences/.../clawd-hook.test.js:479
    "ghp_abcdefghijklmnopqrstuvwxyzABCDEFGHIJ",# refrences/.../doctor-report.test.js:31
    "xoxb-123-secret",                          # refrences/.../doctor-report.test.js:30
    "AKIA1234567890ABCDEF"                      # refrences/.../doctor-report.test.js:33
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

# Walk files, skipping excluded dirs and binary blobs.
$files = Get-ChildItem -Path $Root -Recurse -File -ErrorAction SilentlyContinue |
    Where-Object {
        $rel = $_.FullName.Substring($Root.Length).TrimStart('\', '/')
        $parts = $rel -split '[\\/]'
        $skip = $false
        foreach ($ex in $ExcludedDirs) {
            if ($rel.StartsWith($ex, [System.StringComparison]::OrdinalIgnoreCase)) { $skip = $true; break }
            if ($parts -contains $ex) { $skip = $true; break }
        }
        -not $skip
    }

$violations = @()
foreach ($f in $files) {
    # Only scan text-ish files; skip large/binary files by size and extension.
    if ($f.Length -gt 2MB) { continue }
    $ext = $f.Extension.ToLowerInvariant()
    if ($ext -in @(".png", ".jpg", ".jpeg", ".gif", ".ico", ".icns", ".woff", ".woff2", ".ttf", ".exe", ".dll", ".bin", ".lock")) { continue }

    $content = Get-Content -LiteralPath $f.FullName -Raw -ErrorAction SilentlyContinue
    if (-not $content) { continue }

    foreach ($p in $Patterns) {
        if ($content -match $p) {
            foreach ($m in [regex]::Matches($content, $p)) {
                $value = $m.Value
                # Redact most of the value in output; keep enough to identify.
                $short = if ($value.Length -gt 12) { $value.Substring(0, 6) + ".." + $value.Substring($value.Length - 4) } else { $value }
                if ($Allowlist -contains $value) { continue }
                $violations += [PSCustomObject]@{
                    File  = $f.FullName.Substring($Root.Length).TrimStart('\', '/')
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
