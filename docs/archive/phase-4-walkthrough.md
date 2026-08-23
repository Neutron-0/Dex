# Rust-Desk-Pet — Phase 4 Completed ✅ (The Agent Loop)

**Status:** Brain wired into the UI. `cargo build --no-default-features` → clean `BUILD_EXIT=0`.
The app is **live on your desktop** (background task-267).

---

## What was delivered

### The async → sync bridge in `src/app.rs`
The egui thread is synchronous, so the agent loop decouples async AI work:

1. **Submit** — user types a prompt and hits Enter (or clicks **Send**).
   A `tokio` task is spawned via the runtime's `Handle`.
2. **Chat** — the task calls `brain.chat(&prompt).await` on a shared
   `Arc<dyn AiBrain>`.
3. **Tool dispatch** — if `parse_tool_call(&reply)` recognizes a structured JSON
   tool call, the task instead runs `brain.execute_tool(tool).await` and uses the
   OS narration as the answer.
4. **mpsc hand-back** — the final text is sent over a `std::sync::mpsc` channel.
5. **Drain + render** — every frame `drain_replies()` pulls completed results
   into the transcript, decrementing an explicit `in_flight` counter that gates
   the Send button (shows "…" while working).

### The floating pet + chat
- Pets remains **draggable** (custom borderless-window drag logic unchanged).
- Semi-transparent **chat panel** at the top with a scrollable transcript and a
  single-line input (`TextEdit`), wired to Enter + Send.
- User bubbles are gold (`▶`), assistant bubbles are pale blue (`▣`).
- Idle CPU stays low: repaint only on interaction, or a 100 ms poll while a
  request is in flight.

### Config
- Engine selection in `build_brain()`:
  - Default → `CloudApi::from_env()` (env `AI_API_URL` / `AI_API_KEY` / `AI_API_MODEL`).
  - With `--features local-llm` + `RDP_AI_ENGINE=local` → `LocalLlm::from_env()`.

## Verification
| Check | Result |
|---|---|
| `cargo check --no-default-features` | ✅ `CHECK_EXIT=0` |
| `cargo build --no-default-features` | ✅ `BUILD_EXIT=0` |
| App launch | ✅ `RUNNING` (task-267) |

## How to run
```powershell
cargo run --no-default-features          # UI-fast build
# or run the built exe directly:
.\target\debug\rust-desk-pet.exe
```

> **Note:** Chat replies require a reachable AI engine. Without `AI_API_KEY` set,
> the cloud engine returns a graceful "request failed" message in the bubble
> (never a crash). Set `AI_API_KEY` (e.g. a Groq key) to get real replies, or
> build with `--features local-llm` + a GGUF model for a fully offline pet.

## All 5 phases complete 🎉
Scaffolding → Floating UI → OS Tools → Brain (cloud+local) → Agent Loop.
The pet is compiled, wired, and running.
