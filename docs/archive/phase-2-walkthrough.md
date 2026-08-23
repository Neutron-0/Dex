# Rust-Desk-Pet — Phase 2 Completed ✅

**Status:** OS Tooling ("the hands") implemented and verified.
`cargo check --no-default-features` → clean, warning-free (`EXIT_CODE=0`).
Unit tests pass: **2 passed, 0 failed**.

---

## What was delivered

### `src/os/process.rs` — Process management (sysinfo 0.30)
| Function | Behavior |
|---|---|
| `kill_process_by_name(name: &str) -> Result<(), String>` | Terminates every process whose name matches (case-insensitive, `.exe`-agnostic). Graceful `Err` if none found or killed-all blocked by permissions. |
| `launch_app(path_or_cmd: &str) -> Result<u32, String>` | Spawns a program/path and returns its **PID**. Arg tokenization from the command line. |
| `get_process_pid(name: &str) -> Option<u32>` | Returns the PID of the first matching process (helper for future use). |

Key detail: name normalization strips `.exe` and lowercases, so "chrome", "chrome.exe", "Chrome.EXE", "VSCode.exe" all match the same process.

### 2. src/os/win32.rs — Active window context (windows 0.54)
| Function | Behavior |
|---|---|
| `get_active_window_title() -> String` | Returns the title of the foreground window via `GetForegroundWindow` + `GetWindowTextW`. Empty string on "no window"/no title/any failure — **never panics**. |

- `#![cfg(windows)]` keeps it inert on non-Windows; module-level `#![allow(dead_code)]`
  silences warnings until Phase 4 wires it into the agent loop.

## API pitfalls avoided (learned from real crate versions)
- **sysinfo 0.30** changed to a 0-arg `refresh_processes()`, unlike older `(ProcessesToUpdate, bool)`.
  `Process::name()` returns `&str` (not `&OsStr`), so it feeds `normalize_name` directly.
- **windows 0.54** removed `HWND::is_invalid()`/`.0` field; the null check is `hwnd == HWND::default()`.

## Verification
| Check | Result |
|---|---|
| `cargo check --no-default-features` | ✅ warning-free, `EXIT_CODE=0` |
| `cargo test --no-default-features` | ✅ 2/2 tests pass |
| `normalization_strips_exe_and_lowercases` | ✅ |
| `returns_something_on_windows` (active title reader) | ✅ |

## How to run
```powershell
cargo test --no-default-features   # run the Phase 2 unit tests
cargo check --no-default-features # confirm clean compile
```

## Next up
- **Phase 3** — `AiBrain` async trait + dual engines (`cloud_api.rs` reqwest client,
  feature-gated `llama_cpp_2` GGUF loader).
- **Phase 4** — wire `kill_process_by_name` / `launch_app` / `get_active_window_title`
  into the agent loop via tokio → mpsc → egui chat bubble.
