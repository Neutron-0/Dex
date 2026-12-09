# Master Verification Script for Project Dex (Native Windows)
# Runs frontend build, secret guard, Rust Clippy, and all Rust unit & integration tests.

$ErrorActionPreference = "Stop"
$Root = Split-Path -Parent $PSScriptRoot

Push-Location $Root
try {
    Write-Host "`n[1/5] Running secret check..." -ForegroundColor Cyan
    powershell -NoProfile -ExecutionPolicy Bypass -File "scripts/check-secrets.ps1"
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

    Write-Host "`n[2/5] Running frontend TypeScript & Vite build..." -ForegroundColor Cyan
    npm run build
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

    Write-Host "`n[3/5] Running frontend unit tests..." -ForegroundColor Cyan
    npm test
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

    Write-Host "`n[4/5] Running Rust Clippy static analysis..." -ForegroundColor Cyan
    cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

    Write-Host "`n[5/5] Running Rust unit & integration test suites..." -ForegroundColor Cyan
    cargo test --manifest-path src-tauri/Cargo.toml --lib -j 2
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

    cargo test --manifest-path src-tauri/Cargo.toml --tests -j 1
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

    Write-Host "`n[OK] All Dex verification checks passed!" -ForegroundColor Green
    # Explicit success exit: browser-bridge integration tests leave a headless
    # Chrome grandchild holding the inherited stdout pipe, which can keep a
    # calling shell waiting after this script has finished. Exit code 0 here
    # is the authoritative result of this script itself.
    exit 0
} finally {
    Pop-Location
}
