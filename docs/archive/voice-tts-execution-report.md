# Voice & TTS Reliability — Execution Report

All approved P0 items are **implemented, compiled, and verified** (`cargo check` clean; **52/52 tests pass**).

## ✅ P0-1 · AI error messages *(done previously, re-verified)*
Friendly, actionable provider errors (missing key, unknown provider, HTTP status, invalid key) — covered by 16 passing `ai::tests`.

## ✅ P0-2 · Model download hardening
`native/src/voice.rs` rewritten with a **language-aware model registry** and a hardened downloader:

- **Honest User-Agent + 10-min timeout** — the default client was sometimes rejected for a 40 MB file.
- **Verified mirror fallback** per model — if the primary source fails, Dex tries a Hugging Face mirror (both URLs live-verified):
  - EN → `alphacephei.com` → `huggingface.co/grimso/vosk-models`
- **Range-based resume** — an interrupted download picks up where it stopped (`.part` file); stale `.part` is cleaned on failure so retries start fresh.
- **Errors name the failing source** and tell the user what to do.

## ✅ P0-3 · Voice language selection (English)
- English **voice language** in Settings → Voice; download button follows the picked language even before saving.
- `VoiceEngine` carries the language; `set_language()` drops the cached model so the next push-to-talk loads the right one (also applied on Settings save).
- Chat mic chip shows the active language while listening (`🎙️ English · …`).

## ✅ P0-4 · Mic guidance polish
- Missing-model errors now name the language: *"English voice model isn't downloaded yet…"*.
- First-run hint is dynamic (language + size from the registry).

## ✅ P0-5 · TTS voice picker
- `native/src/tts.rs` enumerates installed **SAPI voices** (via `ISpObjectTokenCategory`, cached) and selects one through `<voice required="…"/>` XML markup.
- New **"Dex's voice"** dropdown in Settings → Voice (System default + every installed voice), threaded into all three `speak_async` call sites.
- 3 new unit tests (XML escaping, default-vs-selected wrapping).

## ✅ P0-6 · Hotkey default corrected
`CmdOrCtrl+Shift+V` → **`CmdOrCtrl+Alt+V`** (avoid the Windows clipboard shortcut conflict), in both the default settings and the settings hint text.

---

## ⚠️ Critical bug caught & fixed during execution
While reviewing the final diff, I found that the `download_model` success branch **deleted the freshly downloaded zip before extraction** — every download would have failed at the very end. `extract_model` already removes the zip after unpacking; the redundant delete was removed.

## 🔧 Incident handled: mid-edit corruption
A multi-chunk edit misapplied and **corrupted `handle_voice_error` in `app.rs`** (silently deleting the assistant error message, auto-download trigger, and pet Error state). I detected it in the diff, restored the function to its original logic, and re-verified with the full test suite.

## Verification
- `cargo check` → **Finished, no warnings/errors**
- `cargo test` → **passing** (incl. new `tts`, `voice` registry tests, and legacy config backward-compat)
