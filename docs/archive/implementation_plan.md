# Dex — Full Analysis & Implementation Plan

## 1. Executive summary

The repo contains **two parallel apps**:

| App | Path | Status |
|---|---|---|
| **dex-pet** (native, egui/eframe) | `native/` | ✅ **The app you actually run** — `native/target/release/` exists; the OpenRouter error came from `native/src/ai.rs:55`. Complete: pet, chat, settings, tray, hotkeys, **voice**, system control, 10 AI providers. |
| **Rust Desk Pet** (Tauri v2 + React) | `src-tauri/` + `src/` | ⚠️ Incomplete rewrite. Never built (`src-tauri/target/release/` missing). `chat-main.tsx`/`settings-main.tsx` return **hardcoded results**; `brain.rs` streaming is a stub; SettingsModal edits only 6 of 15 settings; no voice, no system control, no tray. |

**Recommendation: treat `native/` as the product.** The Tauri app is a half-finished rewrite with no working voice; every voice/chat fix should go into the native app. (Open question Q5 below — keep or archive the Tauri app.)

---

## 2. The error you saw (root cause + immediate fix)

```
⚠️ OpenRouter request failed: HTTP 403 Forbidden: {"error":{"message":"Key limit exceeded (total limit). Manage it using https://openrouter.ai/workspaces/default/keys/…","code":403}}
```

### What it means
OpenRouter returns **HTTP 403 "Key limit exceeded (total limit)"** when your API key has reached a **credit/usage cap you set on that key**, or your account balance is exhausted:

1. **Per-key credit limit** — you set a hard cap on the key at [openrouter.ai/settings/keys](https://openrouter.ai/settings/keys). The key stops working when it hits the cap even if the account still has balance.
2. **Empty account balance** — all credits spent; paid models stop working.
3. **Free-model limits** — if a model slug ends in `:free`, OpenRouter rate-limits heavily (daily request caps).

### Fix (you, one minute, no code)
- Go to **openrouter.ai/settings/keys** → find the key → **raise the credit limit** (or set unlimited) → save.
- If balance is 0 → **add credits**.
- Or switch Dex to a provider/model that doesn't need paid credits: **Groq** (free tier, fast), **Gemini 2.5 flash** (free tier), or **Ollama** (fully local).

### Fix (code, part of this plan)
The app currently **dumps the raw JSON body** and only special-cases HTTP 401. It should parse the provider's `error.message` and map status codes to **actionable guidance**:
- `401` → "API key invalid — paste a new one in Settings"
- `402`/`403` + "Key limit exceeded"/"insufficient credits" → "Key hit its credit limit — add credits or raise the key limit at openrouter.ai/settings/keys"
- `429` → "Rate limited — wait a moment and retry"
- `5xx` → "Provider is having issues — try again in a minute"

---

## 3. Voice access — analysis & fixes (your main ask)

**Good news:** the native app already has a real voice pipeline — Vosk (offline STT) + cpal (mic) + Windows SAPI (TTS), push-to-talk hotkey, spoken-command routing, error surfacing into chat/status/TTS. What's missing or fragile:

### V1 — Model download is fragile (likely why "voice access" feels broken)
- `native/src/voice.rs:20` hardcodes **one URL** (`alphacephei.com/vosk/models/vosk-model-small-en-us-0.15.zip`, ≈40 MB), uses bare `reqwest::get` (no `User-Agent`, no timeout override, **no resume**).
- If alphacephei.com is slow/blocked (common outside US/EU), download fails → voice is permanently dead with a cryptic "download failed: …" message.
- **Fix:** mirror/fallback URLs, `User-Agent` header, generous timeout, **resume support** (`.part` + `Range`), delete-stale-`.part` on failure, and a clear error that says where the model is downloaded from.

### V2 — English-only STT
- Only `vosk-model-small-en-us-0.15` is supported. If you speak Chinese (or anything else), recognition is garbage.
- **Fix:** language selection in Settings (English default, **中文 `vosk-model-small-cn-0.22`**, more later), download the matching model, show active language on the mic chip.

### V3 — Mic permission & feedback
- Windows privacy can silently block the mic; the app shows an error but no guidance.
- **Fix:** on capture failure, show "Windows may be blocking mic access → Settings → Privacy & security → Microphone", and add a **live mic-level meter** on the listening chip so the user can see the mic is actually hearing them.

### V4 — TTS has no voice choice
- `tts.rs` always uses the default SAPI voice.
- **Fix:** enumerate SAPI voices (`SpObjectTokenCategory`), let the user pick voice (incl. Chinese voices if installed), persist the choice. Optional rate setting.

### V5 — Hotkey conflicts
- Default voice hotkey is **Ctrl+Shift+V**, which is "paste plain text" in Chrome/Word — a global hotkey will hijack it.
- **Fix:** default to a less colliding combo (e.g. `Ctrl+Alt+V` / `Ctrl+Shift+Space`), keep it configurable, and warn in Settings when registration fails.

### V6 — Push-to-talk UX
- Current: press hotkey → listen until pressed again (no auto-stop). Acceptable, but a **hold-to-talk** (key-down listen / key-up stop) plus a short **silence auto-stop** would feel much better.
- **Fix:** add hold-to-talk mode option.

---

## 4. Full flaw / gap / issue catalog

### A. Chat & AI (native)
| # | Issue | Severity |
|---|---|---|
| A1 | **Raw JSON errors shown to user** (the 403 you saw) — no status-code → guidance mapping | High |
| A2 | **No streaming** — `stream: false` hardcoded; replies appear all at once, slow for long answers | Med |
| A3 | **No chat history persistence** — restart loses everything (in-memory only) | Med |
| A4 | **No system prompt / persona** — the LLM has no idea it's "Dex the desktop pet"; no persona config like the reference project had | Med |
| A5 | **No context trimming** — full transcript sent every turn; long chats → token bloat, cost, slow | Med |
| A6 | **No retry/backoff** — transient 429/5xx/timeouts kill the turn | Med |
| A7 | **Static model lists** — OpenAI list is stale (no gpt-4o/4.1/o3), OpenRouter list has 4 entries; the Settings UI *does* fetch `/models` live when the key works, so the static list is just the fallback | Low |
| A8 | **API key in plaintext TOML** (confy) — no OS keychain | Med |
| A9 | No markdown rendering in chat bubbles — replies show raw `**bold**`/code fences | Low |
| A10 | 60 s client timeout is fine, but per-request timeout (not just connect) could be tighter | Low |

### B. Voice & TTS (native) — see section 3

### C. App hardening (native)
| # | Issue | Severity |
|---|---|---|
| C1 | **No single-instance guard** — auto-start + manual launch = two pets, two trays | Med |
| C2 | **No file logging** — `stdout.log`/`stderr.log` are 0 bytes; `windows_subsystem="windows"` hides console → hard to debug on user machines | Med |
| C3 | **Auto-start default `true`** — writes the Run key on first launch; opinionated default | Low |
| C4 | **System control default `true`** — "close notepad" can kill unsaved work; no confirmation path | Low |
| C5 | `run_command` in system.rs appears unused (dead code or unfinished "run anything" feature) | Low |
| C6 | No update mechanism — manual rebuild/replace | Low |

### D. Repo hygiene
| # | Issue | Severity |
|---|---|---|
| D1 | **Git repo has ZERO commits** — everything untracked; no history, no safety net | High |
| D2 | `.gitignore` only has `/target` — `node_modules/`, `dist/`, `.freebuff/` (13 MB orphaned SQLite) not ignored | Med |
| D3 | Stray root files: `chat.html`, `settings.html`, `index.html`, `dist/`, `screen_capture.png` (dev leftovers) | Low |
| D4 | `refrences/MiniCPM-Desk-Pet` vendored AGPL-3.0 project — fine as reference, but be careful not to copy its code into this MIT-licensed app | Med (legal) |
| D5 | No README/architecture doc; `docs/phase-*.md` are walkthroughs of the egui build history (useful!) | Low |

### E. Tauri app (`src-tauri/` + `src/`) — only if we keep it
| # | Issue | Severity |
|---|---|---|
| E1 | `chat-main.tsx` / `settings-main.tsx` return **hardcoded results** — the React UI is fake | High |
| E2 | `brain.rs` SSE streaming never wired to commands | High |
| E3 | `SettingsModal.tsx` edits only 6 of 15 settings fields; `toggle-pet-visibility` TODO | High |
| E4 | `capabilities/default.json` missing permissions (dialog/open etc.) | Med |
| E5 | `config.rs` `api_key` has no `serde(default)` → deserialize error if field missing | Med |
| E6 | `send_chat` returns `Ok` even on errors; `get_settings` swallows load failures | Med |
| E7 | No voice, no system control, no tray, no hotkeys at all | High (feature gap) |

---

## 5. Proposed implementation phases

> Phases are ordered by value/cost. **P0 is the must-do** (your two asks); P1/P2 optional per your call.

### P0 — Voice works, errors make sense (the ask)
1. **P0-1 Provider error parsing** (`ai.rs`): parse `error.message` from error bodies; map 401/402/403/429/5xx → actionable text incl. the OpenRouter "key limit" guidance. *(fixes your 403 symptom)*
2. **P0-2 Model download hardening** (`voice.rs`): mirror URLs, `User-Agent`, resume via `Range`, stale-`.part` cleanup, clear failure text.
3. **P0-3 Language selection** (`voice.rs` + `settings.rs`): add `voice_language` setting; English + 中文 (`vosk-model-small-cn-0.22`); download/load the selected model; show on mic chip.
4. **P0-4 Mic guidance + level meter**: surface Windows mic-privacy hint on capture failure; live level meter on the listening chip.
5. **P0-5 TTS voice picker**: enumerate SAPI voices, persist selection (English + Chinese voices if installed).
6. **P0-6 Hotkey default** → `Ctrl+Alt+V` (keep configurable; warn on register failure).
7. **P0-7 Hold-to-talk** option (key-down = listen, key-up = stop) + silence auto-stop.

### P1 — Chat quality
8. **P1-1 System prompt / persona**: built-in "Dex the desktop pet" system message + optional custom persona in Settings; keep it small to save tokens.
9. **P1-2 Context trimming**: cap history to last N messages / token budget.
10. **P1-3 Chat persistence**: save transcript (JSON in app-data dir); restore on launch; "Clear chat" button.
11. **P1-4 Retry with backoff** on 429/5xx (1 retry, short delay).
12. **P1-5 Streaming replies** (SSE) — bigger change; only if you want it.

### P2 — Hardening & hygiene
13. **P2-1 Single-instance guard** (named mutex).
14. **P2-2 File logging** (simple log-to-file; keep `eprintln` too).
15. **P2-3 Git**: `.gitignore` fixes, initial commit, remove stray root files / `.freebuff` (keep `refrences/` reference copy), add README.
16. **P2-4 (optional) API key via Windows Credential Manager** instead of plaintext TOML.
17. **P2-5 (optional) Tauri app**: archive or delete; don't maintain two apps.

---

## 6. Open questions (please answer)

- **Q1 — Scope:** P0 only, or P0 + P1, or everything through P2? (I recommend P0 + P1.)
- **Q2 — Language:** do you need **Chinese voice input** (adds the 中文 Vosk model) or is English fine for now?
- **Q3 — Streaming:** want streaming replies (P1-5, more work, nicer feel) or is all-at-once OK?
- **Q4 — Hotkey:** OK to change the default push-to-talk from `Ctrl+Shift+V` to `Ctrl+Alt+V`?
- **Q5 — Tauri app:** archive it (recommended), keep fixing it, or delete it?
- **Q6 — Key security:** migrate the API key to Windows Credential Manager (P2-4) or keep plaintext config for now?

---

## 7. Verification plan

- `cargo test` in `native/` after each phase (existing suite covers settings/ai/voice parsing).
- Manual smoke: launch `native/target/release/dex-pet.exe`, toggle chat hotkey, send a message, toggle voice, check mic meter + transcript + TTS.
- Provider error path: temporarily set a bad key → confirm friendly guidance text; set an OpenRouter key with low limit → confirm the "key limit" message.
- `cargo build --release` must succeed clean before the session ends.
