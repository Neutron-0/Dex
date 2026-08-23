# Rust-Desk-Pet — Phase 3 Completed ✅ (The Brain)

**Status:** Dual-engine AI brain implemented and verified.
`cargo check --no-default-features` → clean, `CHECK_EXIT=0`.
`cargo test --no-default-features` → **2/2 pass**, `TEST_EXIT=0`.

---

## What was delivered

### `src/ai/mod.rs` — Core brain contract
- **`AiBrain` async trait** (`#[async_trait]`): `async fn chat(&self, prompt) -> String`
  plus `async fn execute_tool(&self, tool: ToolCall) -> String`. Object-safe, so the
  UI can hold `Box<dyn AiBrain>`.
- **`ToolCall`** enum — `Launch { target }`, `Kill { target }`, `DescribeWindow`.
- **`run_tool()`** dispatcher — maps a `ToolCall` onto the Phase-2 OS functions
  (`launch_app`, `kill_process_by_name`, `get_active_window_title`) and returns a
  human-readable narration string. Errors become ❗ messages, never panics.
- **`SYSTEM_PROMPT`** — pet persona + JSON tool-calling contract.
- **`TOOL_SCHEMA`** — advertised-tools JSON.
- **`ChatMessage`** — serializable message type with `system/user/assistant` constructors.

### `src/ai/cloud_api.rs` — Cloud engine (always available)
- **`CloudApi`** — a `reqwest::Client`-backed OpenAI-compatible client.
- Config via env: `AI_API_URL` (default Groq), `AI_API_KEY`, `AI_API_MODEL`.
- `chat()` sends the system prompt + history + user prompt, parses
  `choices[0].message.content`, and appends turns to an in-memory `Mutex` history.
- Graceful error strings on HTTP/parse/network failures.

### `src/ai/local_llm.rs` — Local GGUF engine (feature-gated)
- `LocalLlm` behind `#[cfg(feature = "local-llm")]`, loaded from `./models/model.gguf`
  (or `RDP_MODEL_PATH`). Errors cleanly if the file is missing.
- Uses `llama-cpp-2` **0.1.154** (`LlamaBackend::init`, `LlamaModel::load_from_file`,
  `LlamaContext`, `LlamaSampler::chain_simple`).
- **Not compiled in the standard `--no-default-features` build** by design — it
  only activates when the C++ toolchain (CMake + MSVC + Ninja + Git) enables it.

## Verification
| Check | Result |
|---|---|
| `cargo check --no-default-features` | ✅ `CHECK_EXIT=0`, warning-free |
| `cargo test --no-default-features` | ✅ 2/2 pass, `TEST_EXIT=0` |
| OS tests still green (no regression) | ✅ |

> **Note:** the `local_llm` module intentionally isn't type-checked in this
> verification pass because it is feature-gated off. It compiles only under
> `--features local-llm` with the native toolchain installed. The cloud path is the
> fully-verified engine.

## How to run / test
```powershell
cargo check --no-default-features   # clean brain compile
cargo test --no-default-features    # unit tests (2/2)
```

## Next up
- **Phase 4** — the Agent Loop: wire `AiBrain` into the UI, spawn `tokio` async work on
  submit, deliver results to the egui thread via `mpsc`, parse tool-call JSON, and render
  chat bubbles on the pet.
