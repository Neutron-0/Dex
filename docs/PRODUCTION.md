# Shipping Dex to Strangers

This is the release-operations guide: signing, installers, updates, rollback,
logs, preflight and soak testing. It answers "what is still missing before a
public release" and gives the exact command for each step.

Everything here is implemented in the repository. Items that require an
external secret or a separate machine are marked **operator step** with what to
provide.

## Release pipeline at a glance

```
npm run verify                  # gates: secrets, tsc, tests, clippy, Rust suites
npm run release:installer -- -Version 0.3.1
                                # build + sign + bundle + updater manifest
gh release create v0.3.1 ...    # publish installer, msig, latest.json
```

The updater then offers `0.3.1` to every installation through
`https://github.com/Neutron-0/Dex/releases/latest/download/latest.json`.

## 1. Code signing (Authenticode)

Unsigned installers trigger SmartScreen on every machine. Dex signs itself when
a certificate is provided; without one the build still succeeds and stays
unsigned (local development).

Signing happens **inside** the bundler via `bundle.windows.signCommand`
(`src-tauri/sign-windows.ps1`, signtool): the app exe must be signed before
NSIS/MSI package it, or the installed exe ships unsigned. The bundler
tokenizes `signCommand` on whitespace and resolves relative paths against
its cwd (a temp dir for the NSIS uninstaller), so the release script
temporarily injects an absolute 8.3-short-path `signCommand` into
`tauri.conf.json` for the build and restores the file afterwards. After
bundling it re-signs as a belt-and-braces pass and regenerates the updater
(minisign) signature over the final installer bytes.

A self-signed/private-CA cert signs correctly but PowerShell reports
`UnknownError` (untrusted root); the script accepts that only when the
signer thumbprint matches the configured certificate. A CA-issued cert
must reach `Valid`.

Current local test certificate: self-signed `CN=Dex (self-signed test)`
(thumbprint in `%USERPROFILE%\.tauri\dex-codesign.thumb`, PFX/password
backed up under `Documents\Dex-Release-Backup`). This proves the pipeline
end-to-end but does **not** silence SmartScreen.

Public-trust signing routes, in preference order for this project:

1. **SignPath Foundation** (signpath.org) — free CA-issued signing for
   eligible open-source projects, applied in CI. Requires a public repo
   and maintainer approval of the application (account creation cannot be
   automated). This is the target route: zero certificate cost.
2. **Azure Artifact Signing** — Microsoft-managed public-trust signing
   (HSM-held keys, no hardware token to buy/ship/lose). Implemented in
   `sign-windows.ps1` via `DEX_SIGN_AZURE_METADATA` (+ optional
   `DEX_SIGN_AZURE_DLIB`). Needs an Azure subscription and one-time
   identity validation; pricing is quota-based (see Azure pricing page).
3. **Purchased OV/EV certificate** (PFX/thumbprint as below) — works
   today with the existing script paths; EV tokens add shipping/loss risk
   that managed signing avoids, so it is no longer the first choice.

Until route 1 or 2 is active, releases ship with the self-signed test
signature (pipeline-correct, SmartScreen may warn) — disclosed in the
release notes. The updater's minisign verification is independent of
Authenticode trust and works regardless.

**SignPath application checklist (manual, ~15 minutes):**

1. Go to [signpath.org](https://signpath.org) and sign in with GitHub.
2. Create a project for `Neutron-0/Dex` (public repo + MIT `LICENSE` in
   place — both done).
3. Submit for approval: repository URL, license, build system (GitHub
   Actions, `.github/workflows/release.yml`), artifact types (EXE/MSI).
4. On approval, add repository secrets `SIGNPATH_API_TOKEN` and variables
   `SIGNPATH_ORGANIZATION_ID`, `SIGNPATH_PROJECT_SLUG`,
   `SIGNPATH_SIGNING_POLICY_SLUG`. The release workflow
   (`.github/workflows/release.yml`) already wires the
   `SignPath/github-action-submit-signing-request` step conditionally on
   the token secret: it signs the staged artifacts, copies them back, and
   regenerates `latest.json` (minisign over the finally-signed installer)
   via `release_windows.ps1 -SkipBuild`.

Configure one of these before `npm run release:installer`:

```powershell
# A. PFX file (CI secret)
$env:DEX_SIGN_PFX = 'C:\secrets\dex-codesign.pfx'
$env:DEX_SIGN_PASSWORD = '<password>'

# B. Certificate already in CurrentUser\My (recommended on a build workstation)
$env:DEX_SIGN_THUMBPRINT = '<sha1 thumbprint>'

# C. Azure Artifact Signing (managed public trust)
$env:DEX_SIGN_AZURE_METADATA = 'C:\secrets\azure-metadata.json'
# optional: $env:DEX_SIGN_AZURE_DLIB = '...\azure-code-signing-dylib.dll'
```

Optional: `$env:DEX_SIGN_TIMESTAMP` (defaults to DigiCert's RFC3161 URL).

Verify any artifact:

```powershell
Get-AuthenticodeSignature .\Dex_0.3.1_x64-setup.exe | Format-List Status,SignerCertificate
# Status: Valid
```

The script fails the build if signing was requested but `signtool.exe` is
missing, or if the resulting signature is not `Valid` — a broken certificate
cannot ship silently.

**Operator step:** buy/obtain a code-signing certificate (OV or EV). Store the
PFX and password only in CI secrets. Never commit them; `.gitignore` already
blocks `*.pfx`, `*.p12`, `*.pem`, `*.key`.

## 2. Installers

`tauri.conf.json` builds both formats:

| Target | Path | Use |
|---|---|---|
| NSIS | `src-tauri/target/release/bundle/nsis/Dex_<v>_x64-setup.exe` | Recommended download; per-user install, no admin prompt |
| MSI | `src-tauri/target/release/bundle/msi/Dex_<v>_x64_en-US.msi` | Enterprise/GPO deployment (per-machine; silent installs need elevation — verified: unelevated `/qn` exits 1603 with “no credential elevation is possible”, while `MSIINSTALLPERUSER=1 ALLUSERS=2` installs per-user cleanly) |

NSIS is configured as `currentUser` with English only, so it installs into
`%LOCALAPPDATA%\Dex` without elevation. WebView2 uses the default
`downloadBootstrapper` mode: Windows 11 already ships the runtime; Windows 10
fetches it during setup.

Build both plus the updater payload:

```powershell
npm run release:installer -- -Version 0.3.1
# artifacts + dist/releases/latest.json + dist/releases/0.3.1/
```

The release script also copies each artifact into `dist/releases/<version>/`,
which is what rollback uses later.

### Clean-VM acceptance matrix (operator step)

Run once per release on a fresh Windows VM (no dev tools installed):

1. Windows 11 23H2, no WebView2 preinstalled scenario is not possible; use a
   Windows 10 22H2 VM for the WebView2 bootstrap path.
2. Double-click the NSIS installer → completes without admin, no SmartScreen
   "unknown publisher" (signed) and no error dialog.
3. First launch shows onboarding, preflight reports `Ready`, provider key
   saves, and the pet appears above the taskbar.
4. Trigger F8 dictation and F9 assistant; grant microphone permission on
   first use.
5. Reboot → Dex starts only if "Start with Windows" was enabled; exactly one
   `dex.exe` remains when launched twice.
6. Uninstall from Settings → Apps → Dex; `%LOCALAPPDATA%\Dex` is removed,
   `%APPDATA%\Dex` (user data) is preserved unless "delete data" was chosen.
7. Install the previous version, then run the new installer over it: settings,
   history and the pet position survive.
8. Install `0.3.1`, then `npm run rollback -- -Version 0.3.0` equivalent
   (`scripts/rollback.ps1`) restores the old build.

Record the result in the release notes. Do not publish a version that fails
step 2, 5 or 7.

## 3. Auto-update and rollback

Updates use `tauri-plugin-updater` with minisign verification:

- Public key: `plugins.updater.pubkey` in `tauri.conf.json`.
- Private key: `%USERPROFILE%\.tauri\dex-updater.key` (never committed;
  `*.key` is ignored). CI passes it as `TAURI_SIGNING_PRIVATE_KEY`.
- Password: `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`. Locally the release script
  reads `%USERPROFILE%\.tauri\dex-updater.pass` if the variable is unset.
- Endpoint: GitHub `releases/latest/download/latest.json`.
- Install mode: `passive` (progress UI, no wizard).

The UI lives in **Settings → System Health & Updates → Check**. It shows the
version, download progress, then installs and relaunches. The updater never
runs on its own; the user initiates every check.

Generating the updater manifest is part of `scripts/release_windows.ps1`: it
reads the bundler's `setup.exe.sig`, writes `latest.json`, and keeps a copy.
If the signature is missing (unsigned build), the manifest is produced with an
empty signature and the updater will refuse it — intentional.

### Rollback

An update replaces the installed files, so rollback is "install the previous
version again". Dex keeps every built installer under `dist/releases/<v>/`:

```powershell
powershell -File scripts/rollback.ps1 -List
powershell -File scripts/rollback.ps1 -Version 0.3.0 -DryRun
powershell -File scripts/rollback.ps1 -Version 0.3.0
```

If the older installer is not local, the script downloads it from GitHub
Releases. User data in `%APPDATA%\Dex` is deliberately preserved. For a bad
release that corrupts data, instruct users to rename `%APPDATA%\Dex` before
rollback (the database schema migrates forward only).

**Key custody:** losing the updater private key means no future installation
can receive updates. Back it up in a password manager and store the CI copy as
an encrypted secret.

## 4. Logs and crash reports

`src-tauri/src/logging.rs` installs:

- `%APPDATA%\Dex\logs\dex.log` — timestamped, levelled, target-tagged lines.
- Rotation at 5 MB, keeping `dex.log.1` … `dex.log.4` (25 MB ceiling).
- `crash-<timestamp>.log` written by the panic hook, including version, OS,
  panic location, message and a captured backtrace. The normal panic output is
  still printed, so debug builds behave as before.
- Startup, single-instance, lazy-window, pet positioning, Vosk load and
  display-topology events are logged at `info`/`warn`/`error`.

Settings → System Health shows the directory and an **Open folder** button
(`open_log_directory`), so a user can attach logs to a bug report without
knowing the path.

Privacy: logs never include API keys, prompts, transcripts or file contents.
Only identifiers, versions and event names are recorded. The secret checker
(`scripts/check-secrets.ps1`) runs in `npm run verify`.

## 5. First-run hardware preflight

`EnvironmentInspector::preflight()` checks, with `ok` / `warn` / `fail`:

| Check | Fail condition | Advice shown |
|---|---|---|
| OS | not Windows | Windows 10/11 required |
| RAM | < 4 GB (warn < 8 GB) | close apps / add RAM |
| Disk | < 1 GB free on the data drive | free space for models/updates |
| WebView2 | runtime not found | install Evergreen Runtime |
| Microphone | no input device (warn) | voice input unavailable |
| Displays | none detected (warn), or >1 (advisory) | verify per-monitor edge snapping |
| Log directory | not writable (warn) | crash reports will be lost |

It is surfaced twice: the last onboarding step, and Settings → System Health
with a **Re-check** button (`run_preflight` command). This replaces "it doesn't
work" support tickets with a concrete diagnosis.

## 6. Multi-monitor and DPI

Implemented behavior:

- Pet placement is clamped to the union of all monitor work areas, not just the
  primary one (`clamp_position_to_monitors`, unit-tested with mixed layouts).
- Moving between displays with different scaling raises `ScaleFactorChanged`;
  the pet is re-clamped into the new work area.
- A 5-second topology watchdog detects docking/undocking, projection mode,
  resolution changes and hot-plug, then re-clamps and persists the position.
- Edge physics read the *current* monitor's work area through Win32
  `GetMonitorInfoW`, so the taskbar height is correct on every display.
- Off-screen saved positions (monitor removed) fall back to bottom-right of
  the primary display instead of stranding the pet.

Manual matrix to run on real hardware (automatable parts are unit-tested):

| Scenario | Expected |
|---|---|
| 100 % single monitor, taskbar bottom | pet rests on taskbar, no clipping |
| 125 % (reference machine) | same, text crisp |
| 150 % primary + 100 % secondary | drag across both; pet stays inside each work area |
| Secondary to the left / above primary | negative coordinates work, no jump to primary |
| Unplug secondary while pet is on it | pet reappears on the remaining display within 5 s |
| Change resolution while running | pet re-clamped within 5 s |
| Rotate display / change primary | pet remains reachable |
| Lock + unlock, sleep + resume | pet topmost, draggable, position preserved |

## 7. Soak testing

`scripts/soak.ps1` runs the built exe for N hours, sampling every interval and
optionally submitting real goals through the authenticated bridge.

```powershell
# 24 h idle baseline (release gate)
powershell -File scripts/soak.ps1

# 2 h with an execution every 15 minutes
powershell -File scripts/soak.ps1 -Hours 2 -IntervalSeconds 30 -ExecutionEveryMinutes 15

# attach to an already running instance
powershell -File scripts/soak.ps1 -Attach -Hours 8
```

Survival notes (learned the hard way): samples are written to
`release-output/soak/` (not `dist/`, which Vite empties on every build).
A shell-attached background soak dies when the hosting agent/server
restarts; launch it detached so it survives — via WMI
(`Win32_Process.Create`) or, most robustly, Task Scheduler:

```powershell
schtasks /Create /TN DexSoak12h /TR "powershell -NoProfile -ExecutionPolicy Bypass -File D:\path\to\Dex\release-output\soak_launcher.ps1" /SC ONCE /ST 23:59 /F
schtasks /Run /TN DexSoak12h
```

Observed results so far: clean 30-min and 1-h completions (exit 0); two
longer attempts interrupted externally by server restarts at 100 and
146 min (app pid constant throughout, handles flat after warmup);
~13 h continuous uptime of one pid with handles 735 → ~745 and working
set ~51 → ~60 MB across an overnight sleep/wake cycle. A formal 12-h
scheduled run is in progress.

CSV columns: elapsed minutes, working set, private commit, handles, threads,
CPU %, webview process count/footprint, executions sent. The script exits `1`
when the process restarts, working set grows more than 150 MB, or handles grow
more than 500 between the first and last ten samples.

Expected baseline (reference machine): ~51 MB `dex.exe` working set, ~21 MB
private, ~480 MB app-owned WebView2, <0.5 % idle CPU, zero handle growth.

**Operator step:** the full 24-hour soak on the release build is the
remaining gate (run via Task Scheduler detached, above). The previous 12-h
scheduled run aborted at 88 min after two silent dex exits defeated the
sampler's single-shot restart; `scripts/soak.ps1` now retries restarts 5×,
resets its CPU baseline on pid change, and prefers the process running the
target exe when several dex processes coexist. Re-run the 12-h schedule and
attach the CSV to the release notes when it completes.

## 8. Data export and deletion

Settings → System Health → **Your data** exposes the privacy surface:

- **Export data** writes a readable folder (`Documents\Dex-export-<stamp>`)
  with `settings.json` (API keys replaced by `<redacted>`), `history.json`
  (executions, memories, remaining state), copies of the loose
  dictionary/privacy/timeline files, the learned-skill catalog
  (`skills.json`) with its scripts (`skills/`), plus `README.txt`.
- **Delete history** clears executions, semantic memory, dictionary and
  timeline while keeping provider settings.
- **Delete everything** additionally clears the whole key-value store,
  including the DPAPI-encrypted provider key, privacy preferences and every
  user-learned skill (the learned scripts are deleted from disk too, so they
  cannot come back on the next start). Two confirmations are required.

The UI tells the user to restart so in-memory managers reload from the now
empty database.

## 9. Distribution checklist

| Item | Status |
|---|---|
| Signed executable and installer | Implemented, needs certificate (operator) |
| NSIS + MSI installers | Implemented |
| Clean-VM acceptance run | Scripted checklist, needs VM (operator) |
| Auto-update with minisign | Implemented (key generated locally) |
| Rollback | Implemented (`scripts/rollback.ps1`) |
| Rotating logs | Implemented |
| Crash report with backtrace | Implemented |
| Hardware preflight | Implemented (onboarding + settings) |
| Multi-monitor/DPI resilience | Implemented + unit tests |
| Soak test harness | Implemented; 30-min + 1-h clean runs done, 12-h scheduled run in progress |
| Secret hygiene | Enforced by `npm run verify` |

Remaining product (not distribution) gaps, unchanged: response streaming,
vision-model assignment, and a Linux/macOS port.

## 10. Key files

| File | Purpose |
|---|---|
| `src-tauri/src/logging.rs` | rotating logger + panic hook |
| `src-tauri/src/onboarding/diagnostics.rs` | preflight checks |
| `src-tauri/src/native/pet_window.rs` | monitor clamping + topology watchdog |
| `src-tauri/sign-windows.ps1` | Authenticode signing used by the release script |
| `scripts/release_windows.ps1` | build, sign, bundle, updater manifest |
| `scripts/rollback.ps1` | reinstall a previous release |
| `scripts/soak.ps1` | long-running stability test |
| `src/features/settings/SystemHealthSection.tsx` | preflight, logs, updates UI |
