# Contributing to Dex

Thanks for your interest. Dex is a local-first Windows desktop agent
(Tauri 2 + Rust + React/TypeScript). This guide gets you from clone to a
verified build.

## Prerequisites

- Windows 10/11 x64 with the Microsoft Edge WebView2 runtime
- Node.js 22+, Rust stable (pinned in CI to 1.97.1 — `rust-toolchain.toml`
  is not used; CI and local should match, see `.github/workflows/windows-ci.yml`)
- Visual Studio Build Tools (MSVC) for Rust linking

## Setup

```powershell
npm ci
npm run dev:desktop   # tauri dev with Vite on http://localhost:1420
```

Release (self-contained) build:

```powershell
npm run release       # portable exe at src-tauri/target/release/dex.exe
npm run release:installer -- -Version 0.3.0   # signed NSIS/MSI + updater manifest (see docs/PRODUCTION.md)
```

## Verify before pushing

```powershell
npm run verify        # secrets scan, tsc+build, frontend tests, clippy (-D warnings), all Rust suites
npm run bench         # cold start / idle CPU / memory footprint
```

CI (`.github/workflows/windows-ci.yml`) runs the same `npm run verify` on
every push to `main`. Keep it green: clippy warnings are denied, so run
clippy locally before pushing (`cargo clippy --all-targets -- -D warnings`
with `CARGO_BUILD_JOBS=2` on memory-tight machines).

## Guidelines

- Keep changes consistent with surrounding style/naming; prefer fixing root
  causes over suppressing warnings.
- New IPC commands need: Rust command + registration in `lib.rs`, a typed
  wrapper in `src/services/tauri.ts`, and a browser-mock case in
  `tauriBridge.ts` (default mock behavior now throws — add the case).
- Security-sensitive paths (approval gates, privacy policy, bridge auth,
  key storage) — see `SECURITY.md` for the trust boundaries; do not weaken
  them without discussion.
- Commits: logical, scoped subjects (`fix(bridge): ...`, `feat(voice): ...`).
- Never commit secrets, API keys, tokens, or the `refrences/` folder
  (third-party reference material, gitignored).

## Reporting bugs

Open an issue with: version, Windows build, steps to reproduce, expected vs
actual, and relevant lines from `%APPDATA%\Dex\logs\dex.log` (redact secrets).
For security issues see `SECURITY.md` (private reporting, please).
