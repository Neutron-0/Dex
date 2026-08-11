# install-git-hooks.ps1 - installs the secret-scan as a local pre-commit hook.
#
# Local-only: writes to .git/hooks/pre-commit (never committed), so every
# future `git commit` runs scripts/check-secrets.ps1 first and refuses to
# commit if any API key / private-key material is detected.
#
# Usage:
#   powershell -ExecutionPolicy Bypass -File scripts/install-git-hooks.ps1

$ErrorActionPreference = "Stop"

$Root = Split-Path -Parent $PSScriptRoot
$HooksDir = Join-Path $Root ".git\hooks"
$HookFile = Join-Path $HooksDir "pre-commit"

if (-not (Test-Path $HooksDir)) {
    Write-Host "[hooks] .git/hooks not found - is this a git repository?" -ForegroundColor Yellow
    exit 1
}

$scriptPath = (Join-Path $PSScriptRoot "check-secrets.ps1").Replace('\', '/')

# Git on Windows executes hooks via sh (git-bash), so the hook itself must be
# a POSIX sh script; it delegates to the .ps1 scan script via powershell -File
# (a bare extension-less path cannot be passed to -File directly).
$hook = @'
#!/bin/sh
# Installed by scripts/install-git-hooks.ps1 - secret guard for commits.
powershell -NoProfile -ExecutionPolicy Bypass -File "{0}"
exit $?
'@ -f $scriptPath

# Write without a UTF-8 BOM so the #!/bin/sh shebang is byte-identical.
[System.IO.File]::WriteAllText($HookFile, $hook, (New-Object System.Text.UTF8Encoding($false)))
Write-Host "[hooks] pre-commit hook installed: $HookFile" -ForegroundColor Green
Write-Host "[hooks] every future commit will scan for API keys/private keys." -ForegroundColor Green
