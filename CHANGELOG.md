# Changelog

All notable changes to Dex are recorded here. The project is pre-1.0; the version
below reflects the state being published. (A formal `LICENSE` will be added later.)

## [0.1.3] — 2026-08-11

### Changed — Repository publish
- Published the project to GitHub as a private repository (Neutron-0/Dex).
- `refrences/` (vendored third-party design reference material) is now
  **excluded from the repository** via `.gitignore` — it remains local-only.
- Documentation reworked for a professional, public-facing presentation.

## [0.1.2] — 2026-08-11

### Changed — Null Wisp pet + purple theme
- The pet is now an **original purple shadow wisp** (the "Null Wisp") — a small
  violet flame/teardrop silhouette with a dark shadow core, glowing
  lavender-white eyes, flame-flicker + pulsing under-glow animation. Design
  referenced from the official OpenPets `null-wisp` pet package (obtained via
  `npx -y install-pet null-wisp`), **recreated entirely as an original vector
  character** — no WebP decoding, no `pet.json` parsing, no image assets, no
  new dependencies, nothing copied into the repo.
- All state expressions carried over: idle/thinking/listening/happy/error/
  sleeping eyes, speaking mouth, body tint/glow per state, blush, listening
  ember pulse dots.
- **Whole UI re-themed to dark purple**: global theme (`theme.rs`), chat window
  (incl. user bubble now violet), settings window, pet context menu — deep
  violet surfaces with a violet `#8b5cf6` accent (was navy/coral).
- `renderer.rs` API (`PetPalette`, `PetRenderView`, `draw_pet`) unchanged — no
  changes needed in the app shell, state machine, animation engine, or settings.

## [0.1.1] — 2026-08-11

### Changed — Pet redesign
- The pet is now an **original coral-and-white kawaii cat** (replacing the
  cloud-ball design): round head, triangle ears with inner-ear tint, whiskers,
  white muzzle/chest/paws, warm-pink nose, cat "ω" mouth, and a gently wagging
  tail. Fully vector (egui shapes), no image assets, nothing copied from the
  vendored `refrences/` material.
- All state expressions carried over: idle/thinking/listening/happy/error/
  sleeping eyes, speaking mouth, body tint, blush, and the listening pulse dots.
- `renderer.rs` API (`PetPalette`, `PetRenderView`, `draw_pet`) unchanged — no
  changes needed in the app shell, state machine, animation engine, or settings.

## [0.1.0] — 2026-08-11

### Added — Pet & interaction
- Frameless, transparent, always-on-top **cloud-ball desktop pet** (MiniCPM style)
  with idle / thinking / speaking animations.
- Drag-to-move, right-click context menu, tray icon with menu.
- Animated **state machine** (idle, listening, thinking, speaking, sleeping) with
  priority queue + TTL-based transitions.
- **Auto-start on boot** (toggleable), single-instance guard, file logging.

### Added — Chat & AI
- Persistent chat transcript (restored on launch; Clear-chat action).
- **SSE streaming replies** — tokens render live in the assistant bubble with a
  blinking cursor.
- **10 AI providers**: OpenAI, OpenRouter, Gemini, Anthropic, Groq, Ollama (local),
  Mistral, xAI, DeepSeek, Together, plus custom OpenAI-compatible base URL.
- Live `/models` fetch per provider; OpenAI-compatible, Gemini, and Anthropic
  transports; retry-once with backoff on 429/5xx; context trimming.
- Dex **persona** (customizable); provider-specific error mapping with actionable
  guidance (401 bad key / 402–403 key limit & credits / 429 rate limit / 5xx).

### Added — Voice & TTS
- **Offline voice input**: push-to-talk hotkey (`Ctrl+Alt+V` default, configurable),
  Vosk speech-to-text (English + 中文), live mic-level meter.
- **Hold-to-talk** option + silence auto-stop.
- Robust **model download**: primary + mirror URL, `Range` resume, `.part` cleanup,
  progress reporting.
- Windows **SAPI TTS** with selectable voice (incl. Chinese voices); XML-escaped
  speech.

### Added — System control
- Typed or spoken commands: launch apps, open URLs, close windows, volume/media
  control, screenshots (toggleable in Settings).

### Security & hygiene
- Pre-commit **secret-guard hook** (`scripts/check-secrets.ps1`) + `npm run
  check:secrets`; scans tree and history for credentials.
- `.gitignore` covering targets, node_modules, dist, runtime configs, `.env`,
  key material.
- Tauri (legacy) webview capabilities **hardened**: emit permission removed
  (frontend only listens); `cargo audit` ignores documented for the Linux-only
  `quick-xml` chain.
- Full security audit performed 2026-08-11 — see [`docs/SECURITY.md`](docs/SECURITY.md).

### Fixed (this release pass)
- `clippy -D warnings` clean in both crates (23 diagnostics fixed).
- 55/55 tests passing; `npm audit` 0 vulnerabilities; `cargo audit` clean on the
  supported platform after documented ignores.

### Notes
- `refrences/MiniCPM-Desk-Pet` is a vendored **AGPL-3.0** design reference — no code
  from it is used in this app.
- `src-tauri/` + `src/` are a legacy Tauri/React rewrite kept for reference; the
  **native app (`native/`) is the shipped product**.
