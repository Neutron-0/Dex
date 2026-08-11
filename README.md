# Dex

A self-contained Windows desktop pet companion. An animated vector wisp — the
"Null Wisp" — lives on your screen, chats with you through ten AI providers,
takes offline voice commands, reads replies aloud, and can act on your system.

The shipped product is the native Rust application in [`native/`](native/).
The `src-tauri/` and `src/` directories are a legacy, unfinished Tauri/React
rewrite kept for reference only.

## Features

- **Animated desktop pet** — a frameless, transparent, always-on-top window
  containing a purple shadow wisp with a soft flame silhouette. State-driven
  expressions (idle, thinking, listening, happy, error, sleeping), a glowing
  eye animation, a flame flicker, and a pulsing under-glow. Drag to move;
  right-click for the context menu.
- **AI chat** — a persistent transcript (restored on launch), a customizable
  persona, streaming replies, context trimming, and one automatic retry on
  rate limits.
- **Voice input** — push-to-talk global hotkey (default `Ctrl+Alt+V`),
  offline Vosk speech recognition (English and Simplified Chinese), a live
  mic-level meter, an optional hold-to-talk mode, and silence auto-stop.
- **Text-to-speech** — replies are read aloud with a selectable Windows SAPI
  voice (including Chinese voices).
- **System control** — typed or spoken commands to launch applications, open
  URLs, close windows, control volume and media, and take screenshots.
- **Ten AI providers** — OpenAI, OpenRouter, Gemini, Anthropic, Groq, Ollama
  (local), Mistral, xAI, DeepSeek, Together, plus custom OpenAI-compatible
  endpoints.
- **Desktop integration** — minimize to tray, global hotkeys, auto-start on
  boot, a single-instance guard, and file logging.

## Build and run

```powershell
cd native
cargo build --release
.\target\release\dex-pet.exe
```

Requirements: the MSVC Rust toolchain on Windows. The first voice use
downloads a ~40 MB Vosk model (English or Simplified Chinese) into the
app-data directory.

## Settings

Right-click the pet and choose **Settings** (or use the tray menu). API keys
are stored in a plaintext TOML config at
`%APPDATA%\dex-pet\config\default-config.toml` — keep your machine trusted,
or use a dedicated key with a low limit.

## Security

- API keys never belong in this repository. They live only in runtime config
  files under `%APPDATA%`, outside the repository.
- A pre-commit secret-guard hook (`scripts/check-secrets.ps1`) scans the tree
  for API-key and private-key patterns and refuses commits that contain
  real-looking credentials. Install it once with `npm run hooks:install`, or
  run the scan manually with `npm run check:secrets`.
- The full audit report is in [`docs/SECURITY.md`](docs/SECURITY.md).

## Repository layout

- `native/` — the shipped native Rust application (eframe/egui).
- `src-tauri/`, `src/` — the legacy Tauri/React rewrite, kept for reference.
- `scripts/` — security and git-hook tooling.
- `docs/` — security report and design notes.
- `refrences/` — local-only design reference material (third-party,
  AGPL-licensed), **excluded from this repository** via `.gitignore`.

## Troubleshooting

- **AI replies fail with an HTTP error** — the app explains the status
  (401 bad key, 402–403 key limit or empty credits, 429 rate limit, 5xx
  provider down). Fix the underlying cause and retry.
- **No mic input / level meter stuck at zero** — check that Windows
  *Privacy → Microphone* is enabled for this app and that the mic is not
  muted.
- **Voice model will not download** — Dex tries a mirror URL and resumes
  partial downloads. If both hosts are blocked, remove any `*.part` files
  under `%APPDATA%\dex-pet\models\` and retry.
- **Two pet windows after upgrading** — the single-instance guard prevents
  duplicates; fully exit the old process from the tray first.
- **Hotkey conflicts** — change the global hotkey in Settings if
  `Ctrl+Alt+V` clashes with another application.

## License

MIT (declared in `native/Cargo.toml`). A formal `LICENSE` file will be added
in a future release.
