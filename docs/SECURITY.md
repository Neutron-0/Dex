# Dex — Security & Privacy Report

> **Audit date:** 2026-08-11 · **Scope:** full repository (native app + Tauri legacy app + frontend)
> **Result:** No exploitable vulnerabilities found on the supported platform (Windows).

This document is the written record of the "is anything living behind?" audit: what
was scanned, which tools were used, what was found, and what was changed.

---

## 1. Summary

| Area | Result |
|---|---|
| Dependency vulnerabilities (Rust, native) | Clean after documented ignores (see §3) |
| Dependency vulnerabilities (Rust, Tauri) | Warnings only (unmaintained Linux-only crates) |
| Dependency vulnerabilities (npm) | **0 vulnerabilities** |
| Static analysis (`clippy -D warnings`) | Clean — 23 issues fixed during audit |
| Secret scan (API keys / private keys) | Clean — nothing in tree or history |
| Hidden processes / background tasks | None (see §6) |
| Auto-start / persistence entries | Only the app's own `DexPet` entry (see §6) |
| Hidden network calls / telemetry | None — all URLs are provider APIs or model downloads |
| XSS surface (webview / chat rendering) | None — no `innerHTML`/`eval` anywhere in `src/` |
| TLS hygiene | No disabled certificate verification |
| Tauri IPC permission scope | Tightened during audit (see §7) |

---

## 2. Tools used

| Tool | Version | Target |
|---|---|---|
| [`cargo-audit`](https://github.com/rustsec/rustsec) | 0.22.2 | `native/` + `src-tauri/` (Rust advisories) |
| [`npm audit`](https://docs.npmjs.com/cli/v10/commands/npm-audit) | 11.0.0 | Frontend dependencies |
| [`cargo clippy`](https://github.com/rust-lang/rust-clippy) | rustc 1.97.1 | Both Rust crates (`-D warnings`) |
| `scripts/check-secrets.ps1` | local | Secret scan (repo + git history) |
| Manual source review | — | Network endpoints, XSS patterns, TLS config, capabilities |

---

## 3. Dependency vulnerabilities (Rust)

### `quick-xml` RUSTSEC-2026-0194 / 0195 — **ignored with justification**

Two **high-severity** advisories (7.5) hit `quick-xml 0.30.0`:
- RUSTSEC-2026-0194 — quadratic run time on duplicate XML attribute names
- RUSTSEC-2026-0195 — unbounded namespace-declaration allocation (memory-exhaustion DoS)

**Why they are not exploitable here:** this crate is pulled in *only* by the **Linux
accessibility stack** that eframe/egui carries for cross-platform compilation:

```
quick-xml 0.30.0 ─ zbus_xml ─ zbus-lockstep ─ atspi-common ─
  accesskit_atspi_common ─ accesskit_unix ─ accesskit_winit ─ egui-winit ─ eframe
```

Dex is a **Windows-only** app (Win32, SAPI, WMI APIs). `cargo tree -i quick-xml@0.30.0`
against the Windows target prints *"nothing to print"* — the crate is **not compiled**.
No newer version is available (`cargo update -p zbus_xml` locks 0 packages); the fix
arrives when eframe/egui bump their accessibility stack.

The ignore is documented in [`native/.cargo/audit.toml`](../native/.cargo/audit.toml)
with a warning to re-evaluate if Linux support is ever added.

### Allowed warnings (non-issues)

Both crates report *allowed warnings* for **unmaintained** crates — every one is in the
same Linux-only chain (`atk`, `gdk`, `gtk`, `glib`, `ttf-parser`, `unic-ucd-*`,
`proc-macro-error`) or already superseded. None are compiled on Windows.

---

## 4. Static analysis (`clippy -D warnings`)

**23 clippy diagnostics were fixed during this audit** (native crate):

- `type_complexity` — factored `request_setup` return type into a `RequestSetup` alias
- `concat_with_empties` — two single-argument `concat!()` calls in tests → string literals
- `needless_if_let` ×3 — `if let Ok(...)` inside iterator loops → `filter_map(Result::ok)`
- `clone_on_copy` ×2 — redundant `.clone()` on `HotKey` (implements `Copy`)
- `match_some_ok` — `.ok()` + `Some` match → direct `Ok` match in `log.rs`
- `unnecessary_map_or` ×2 — `map_or(false/true, …)` → `is_some_and` / `is_none_or`
- `derivable_impls` — manual `Default` → `#[derive(Default)]` for `ChatState`
- `manual_is_multiple_of` — `% 2 == 0` → `.is_multiple_of(2)`
- `suspicious_open_options` — explicit `.truncate(false)` (resume-aware) in `voice.rs`

**After fixes:** `cargo clippy --all-targets -- -D warnings` passes with **zero
diagnostics** in both `native/` and `src-tauri/`. All **55 tests** pass.

---

## 5. Secrets

- `scripts/check-secrets.ps1` scans for Groq `gsk_`, OpenRouter `sk-or-v1`, Anthropic
  `sk-ant`, Google `AIza`, GitHub `ghp_`, Slack `xox`, AWS `AKIA`, `BEGIN PRIVATE KEY`,
  and long bearer tokens — in the working tree **and** git history.
- **Result: clean.** The only keys ever present were clearly-marked test dummies in the
  locally-kept `refrences/` fixtures (allowlisted by the script). `refrences/` is excluded
  from the repository via `.gitignore`.
- API keys live only in runtime config under `%APPDATA%` (outside the repository).
- The pre-commit hook refuses commits containing real-looking credentials.

---

## 6. "Anything living behind?" — processes, persistence, network

### Processes & background tasks

- No agent/background tasks are running.
- No orphaned `dex-pet` / `rust-desk-pet` processes at audit time.

### Auto-start / persistence (registry)

Only **one** persistence entry belongs to this project:

```
HKCU\...\Run  DexPet = "D:\Vault\Dex\native\target\debug\dex-pet.exe"
```

That is the app's own **auto-start-on-boot** setting (toggleable in Settings) — expected.

**One third-party finding:** a `Pawns.app --hidden` Run entry existed (a bandwidth-sharing
app unrelated to Dex). **Per user instruction it was removed** during this audit
(Run key deleted; no process was running; install dir already absent).

### Network calls

Every URL in the codebase was reviewed:

- **10 AI provider base URLs** — OpenAI, OpenRouter, Gemini, Anthropic, Groq, Ollama
  (localhost), Mistral, xAI, DeepSeek, Together + custom OpenAI-compatible endpoints
  (see `native/src/providers.rs`).
- **2 Vosk model download URLs** — `alphacephei.com` (primary) + HuggingFace mirror
  (`voice.rs`).

**No telemetry, analytics, tracking, or exfiltration endpoints exist.** No
`danger_accept_invalid_certs` or disabled TLS anywhere. The app only talks to
providers you configure and the two model hosts for offline speech recognition.

---

## 7. Tauri IPC hardening (legacy app)

The webview capability file was **tightened**:

| Before | After | Why |
|---|---|---|
| `core:event:default` (grants emit+listen) | `core:event:allow-listen`, `core:event:allow-unlisten` | The frontend **only listens** for backend events (`chat-token`, `shortcut-*`); it never emits. Emit capability removed. |

`core:webview:allow-create-webview-window` was reviewed and **kept** — the frontend
does create pet/chat/settings windows (`App.tsx` uses `new WebviewWindow`). The Tauri
crate still compiles (`cargo check` ✅) with the tightened set.

---

## 8. Data handling & privacy

- **What the app collects:** nothing. Chat history persists **locally** in
  `%APPDATA%\dex-pet\` (JSON transcript); settings/config in
  `%APPDATA%\dex-pet\config\default-config.toml`.
- **What leaves your machine:** only your chat messages, sent to the AI provider
  **you** select, with **your** key. Voice is processed **offline** (Vosk local STT,
  local SAPI TTS) — audio never leaves the machine.
- **Screenshots** (system-control feature) are saved locally and only when you ask.

---

## 9. Open items / recommendations

1. **API key storage** — keys are plaintext in the local TOML config (a known,
   accepted trade-off; the machine is trusted). Optional future work: Windows
   Credential Manager integration.
2. **Linux quick-xml** — re-run `cargo audit` after any eframe/egui bump; remove the
   ignores in `native/.cargo/audit.toml` once upstream bumps `quick-xml >= 0.41`.
3. **Local design reference** — `refrences/MiniCPM-Desk-Pet` is AGPL-3.0 and kept locally as a
   *design reference only*; no code is copied into Dex. It is **excluded from the repository**
   via `.gitignore` and must stay out of any binary distribution.
4. **No license file yet** — intentionally omitted (will be added later); both
   Cargo.tomls currently declare `license = "MIT"` as a placeholder.
