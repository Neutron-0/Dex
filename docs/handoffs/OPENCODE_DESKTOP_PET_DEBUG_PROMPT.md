# OpenCode Startup Prompt — Dex Desktop Pet Failure Investigation & Fix

Copy and paste everything below this line into a new OpenCode conversation in `d:\Vault\Dex`:

---

You are taking over debugging and fixing a persistent Windows desktop bug in **Dex** (`d:\Vault\Dex`), a Windows-native AI desktop assistant built with **Tauri 2 (`2.11.5`), Rust (`wry 0.55.1`, `tao 0.35.3`, `windows 0.58`), React 19, TypeScript, Vite 6, Tailwind CSS v4, and Zustand**.

## Context & Required Reading

First, read the complete engineering handoff document before making any code changes:
- `docs/handoffs/DEX_DESKTOP_PET_FAILURE_HANDOFF.md`

Also inspect the current implementation on `main` (latest commit at handoff: `a815857`):
- `src-tauri/tauri.conf.json`
- `src-tauri/capabilities/default.json`
- `src-tauri/src/native/pet_window.rs`
- `src-tauri/src/lib.rs`
- `src-tauri/src/commands/system.rs`
- `src/App.tsx`
- `src/layout/AppLayout.tsx`
- `src/features/widget/FloatingWidget.tsx`
- `src/features/pet/PetCanvas.tsx`
- `vite.config.ts`

## The Unresolved Problem

When launching the desktop app via `npm run dev:desktop` (`tauri dev`), the backend prints:
`[Dex] Desktop pet initialized: visible=true pos=(1571, 656) size=325x400`
and `http://localhost:1420/` works in a regular web browser, **but the small floating desktop pet window (`widget`) still does not visibly appear on the user's Windows desktop.**

Previous diagnostic instrumentation established only that an uncloaked HWND (`visible=true`, `iconic=false`, `cloaked=0`) was created, WebView2 finished loading `http://localhost:1420/`, and React mounted a `135x135` `<canvas>` in DOM. It did **not** establish that the WebView2 transparent window actually composites on Windows DWM, draws non-blank pixels on the canvas, receives mouse input, or appears visibly on the user's interactive desktop (`WinSta0\Default`).

## Expected Desktop Pet Behavior

1. Running `npm run dev:desktop` visibly displays the small floating desktop pet (`widget`, `260x320` logical) on the Windows desktop (no opaque frame/title bar, always-on-top, positioned within the primary monitor work area, restored across restarts).
2. Clicking the pet toggles voice interaction without triggering a drag; dragging moves the pet smoothly across the desktop and persists its position.
3. Clicking Settings/Dashboard on the pet opens/unminimizes/focuses `main` on the requested tab via Tauri cross-WebView IPC (`emitTo`).
4. Minimizing or closing `main` hides `main` without destroying `widget`; voice and execution states (`idle`, `listening`, `thinking`, `speaking`, `working`, `waiting_approval`, `recovering`, `error`, `happy`) stay synchronized.

## Strict Engineering Rules

- **Direct-to-main workflow:** Work directly on `main`. Do **not** create feature branches or open pull requests. Never force-push or run destructive git commands.
- **Preserve DEX 2.0 foundation:** Do not weaken `PrivacyGate`, tool approval gates, `UnifiedPerceptionEngine`, `ComputerUseEngine`, `AutonomyPolicy`, or voice continuity/interruption handling.
- **Root cause first:** Independently isolate whether the failure is in Windows DWM / WebView2 `transparent: true` composition, `tao`/`wry` window styles (`WS_CAPTION` / `WS_EX_APPWINDOW` / `skipTaskbar`), DPI/monitor coordinates, WebView2 JS console errors, or HTML5 canvas painting. Do not rely on `PrintWindow` or isolated-desktop checks as proof of desktop rendering.
- **Verify & test:** Add meaningful regression tests for any root cause fixed, run `npm run verify` (note: stop any running `dex.exe` first so Cargo can link `target\debug\dex.exe`), and verify the real Windows desktop behavior interactively (or clearly state any step requiring the user's physical desktop interaction).
- **Final deliverable:** Provide an evidence-based engineering report covering root cause, files changed, automated test results (`npm run verify`), actual Windows desktop verification results, and git commit status on `main`.
