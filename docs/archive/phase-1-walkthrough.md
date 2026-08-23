# Rust-Desk-Pet — Phase 0 & 1 Completed ✅

**Status:** Scaffolding + Floating UI done. Builds clean (`EXIT_CODE=0`) and the app is **live on your desktop** as a draggable, transparent, always-on-top pet.

---

## What was delivered

### Phase 0 — Scaffolding
- `cargo init --name rust-desk-pet` produced the binary package.
- **`Cargo.toml`** configured with all pinned deps, resolved against real crates.io versions:
  - `eframe` 0.27.2 / `egui` 0.27.2 (note: dropped the non-existent `tokio` feature on `eframe`)
  - `tokio` 1.53, `reqwest` 0.12.28, `sysinfo` 0.30.13, `windows` 0.54, `global-hotkey` 0.3
  - `serde` / `serde_json` / `async-trait`
- **`llama_cpp_2`** gated behind the optional `local-llm` feature — `default = ["local-llm"]`,
  so UI dev uses `cargo run --no-default-features` for instant builds without the C++ toolchain.
  *(Fixed: crates.io registers it as `llama-cpp-2`, renamed via `package = "llama-cpp-2"`.)*
- Module tree created exactly as specced.

### Phase 1 — The Floating UI
- **`main.rs`** — `ViewportBuilder` with `.with_transparent(true)`, `.with_decorations(false)`,
  `.with_always_on_top()`, inner size 260×260. **No mouse passthrough** (pet stays interactive).
- **`app.rs`** — `clear_color` returns transparent; CentralPanel uses `Color32::TRANSPARENT`;
  repaints requested **only on interaction** to keep idle CPU < 1%.
- **`ui/components.rs`** — pet rendered as vector graphics (round orange body + eyes + mouth),
  so the transparent window edges are visibly alpha.
- **`ui/window.rs`** — custom drag logic using `ViewportCommand::OuterPosition`, moving the
  borderless window to follow the pointer.
- **Module stubs** for `ai/` and `os/` (Phases 2–3) so the tree compiles.

## Verification
| Check | Result |
|---|---|
| `cargo check --no-default-features` | ✅ warning-free, `EXIT_CODE=0` |
| `cargo build --no-default-features` | ✅ full binary linked in 1m 10s |
| App launch (daemon task-106) | ✅ `Status: RUNNING` — window live |

## How to run it yourself
```powershell
cargo run --no-default-features          # UI-fast build (no C++ toolchain)
# or simply run the built exe:
.\target\debug\rust-desk-pet.exe
```

## Next up (Phases 2–4)
- **Phase 2** — OS tooling via `sysinfo` (kill/launch) + `windows` active-window title reader.
- **Phase 3** — Dual-engine `AiBrain`: `reqwest` cloud API + feature-gated `llama_cpp_2` GGUF.
- **Phase 4** — Agent loop wiring `tokio::spawn` tasks back into the egui thread via mpsc.

> **Note:** The app is currently running (task-106). You can drag the pet around now.
> Use the task manager to stop it when done, or I can terminate it on request.
