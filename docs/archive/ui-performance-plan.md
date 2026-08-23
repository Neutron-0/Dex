# Dex Native UI — Performance & Rendering Fix Plan

## 1. Executive summary

The native pet (`native/`) feels slow/unresponsive, the pet window sometimes goes blank,
and the pet can appear frozen. Code audit found **three confirmed root causes** plus a
cluster of per-frame churn that explains the "slow" feeling:

| # | Symptom | Root cause (confirmed in code) | Fix |
|---|---------|-------------------------------|-----|
| 1 | **Pet window goes blank/black** | `os.rs:148 apply_window_opacity` calls `SetLayeredWindowAttributes(..., LWA_ALPHA)` on the pet window, which is created with `with_transparent(true)` → **per-pixel alpha**. MSDN: `SetLayeredWindowAttributes` does *not* work on per-pixel-alpha windows (it switches them to constant-alpha, killing transparency → blank square). Fires whenever opacity ≠ 1.0 is saved (`app.rs:542-546`). | Apply pet opacity **in the renderer** via egui 0.31 `Painter::set_opacity` (confirmed present, `egui-0.31.1/src/painter.rs:96`). Never touch the pet HWND. |
| 2 | **UI frozen at startup & on settings save** | `voice.warm()` → `vosk::Model::new()` loads a ~40 MB model **synchronously on the UI thread** at launch (`app.rs:81`) and on every settings save (`app.rs:471-474`). | Load the Vosk model on a **background thread**; hand the `Arc<Model>` back via a channel; app drains it in `update()`. |
| 3 | **UI "slow" / janky** | Constant 60 fps repaint + per-frame syscalls + per-frame clones: chat `request_repaint_after(16ms)` unconditionally (`chat.rs:236`); `find_window`+`apply_window_opacity` every frame in chat (`chat.rs:164-167`) & settings (`settings.rs:53-57`); full transcript `Vec`+`String` clone every frame (`message_list`); `persist()` sync JSON+disk write on UI thread per message (`chat.rs:275`). | Conditional repaint; cache HWND/opacity per window; `Arc`-based transcript snapshot; async/throttled persist. |

Secondary findings included for completeness: settings clones the whole `AppSettings`
draft + model list every frame (small, cheap to fix), pet repaint stays 60 fps (acceptable
but made adaptive), drag uses `ViewportCommand::StartDrag` (fine once rendering is fixed).

---

## 2. Root-cause details (with code references)

### 2.1 Blank pet window — `SetLayeredWindowAttributes` on a per-pixel-alpha window

- `main.rs:55` creates the pet window with `.with_transparent(true)` → winit/eframe makes
  it a **per-pixel-alpha layered window** (DWM).
- `os.rs:148-158`:
  ```rust
  pub fn apply_window_opacity(hwnd: isize, opacity: f32) {
      // adds WS_EX_LAYERED …
      let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), alpha, LWA_ALPHA);
  }
  ```
- Called for the pet at `app.rs:542-546` whenever `|last_opacity - opacity| > 0.005`.
  Default opacity is `1.0` and `last_opacity` starts at `1.0`, so the bug is dormant on a
  fresh install — **the moment the user moves the opacity slider and saves, the pet window
  loses per-pixel transparency and turns into a blank/black box**. "Sometimes goes blank"
  = exactly this path.

**Fix:** the pet's opacity must be drawn, not Win32-composited:
- In `app.rs`'s pet panel, clone the painter, call `painter.set_opacity(opacity)`
  (`egui 0.31.1` confirmed), and pass the clone to `draw_pet`. Alpha is multiplied
  per-pixel at draw time; the window stays genuinely transparent.
- Remove the pet-HWND opacity block (`app.rs:538-547`) and the now-unused `hwnd` field.
- Chat/settings windows are **opaque**, so `SetLayeredWindowAttributes` is correct there —
  keep it, but call it **only when the value changes** (cache last-applied per window).

### 2.2 Startup & settings-save freeze — synchronous Vosk model load

- `voice.rs:284-290` `warm()` → `load_model()` → `vosk::Model::new(path)` at
  `voice.rs:76`, called:
  - `app.rs:81` during `DexPetApp::new()` (before the first frame — window appears frozen).
  - `app.rs:471-474` on **every settings save** (hotkey re-register path).
- A ~40 MB Vosk model takes ~200–800 ms to load (unzip on first use + init) — the whole
  UI thread stalls for that long.

**Fix:** background load:
- Add `VoiceEngine::warm_async()` that spawns a `std::thread`, runs `load_model`, and
  sends `Arc<Model>` through a `std::sync::mpsc::Receiver` stored on the engine.
- `DexPetApp::update()` drains `voice.poll_model()` each frame → `self.voice.set_model(m)`.
- Replace both sync `warm()` call sites with the async path. `start()` still falls back to
  a sync load if the model isn't ready and the user actually presses the mic (rare, acceptable).

### 2.3 Constant repaint churn & per-frame work

| Site | Code | Cost | Fix |
|---|---|---|---|
| Chat repaint | `chat.rs:236` unconditional `request_repaint_after(16ms)` | 60 fps re-layout + redraw of the whole transcript even when idle | Repaint at 16 ms **only while** `loading || voice_listening || !stream_text.is_empty()` (or pointer dragging). Idle chat repaints on input events only. |
| Chat Win32/frame | `chat.rs:164-167` `find_window` + `apply_window_opacity` every frame | 2 Win32 syscalls × 60 fps | Resolve HWND **once per open** (store `chat_hwnd` in `UiShared`, clear on close); apply opacity only on change (cache `chat_opacity_applied`). |
| Settings Win32/frame | `settings.rs:53-57` same pattern | same | Same treatment (`settings_hwnd`, `settings_opacity_applied`). |
| Transcript clone | `message_list` clones `s.chat.messages.clone()` + `stream_text.clone()` every frame | O(n) string copies × 60 fps — the main "long chat = lag" cause | Store `messages: Arc<Vec<ChatMessage>>` + `stream_text: Arc<String>` in `ChatShared`; mutate via `Arc::make_mut` under the lock; UI clones the `Arc` (refcount bump only). |
| Sync persist | `chat.rs:275` `persist()` serializes + `fs::write` on UI thread per message | Disk I/O + JSON per message on the UI thread | Serialize under lock, then `std::thread::spawn` the `fs::write`. (Content snapshot is cloned cheaply.) |
| Settings draft clone | `settings.rs:86-89` clones entire `AppSettings` every frame | ~15 small strings/frame — minor | Gate on a `draft_version` bump (clone only after Save/Cancel/Open). |
| Settings model list clone | `settings.rs` clones `models_cache` every frame | dozens of strings/frame | Clone only when `models_attempted`/`models_status` changed. |
| Pet repaint | `app.rs:441` unconditional 16 ms | 60 fps forever on a layered transparent window | Adaptive: 16 ms while engaged (Speaking/Listening/Thinking/Happy) else ~33 ms (30 fps idle is visually identical for the slow bob). |

---

## 3. Implementation steps (ordered, each independently verifiable)

> All paths relative to `d:\Vault\Dex\native`.

### Step 1 — Fix the blank pet window (highest value)
1. `src/app.rs`: delete the pet-opacity Win32 block (lines ~535–547) and the `hwnd` field.
2. In the pet `CentralPanel`, before `draw_pet`:
   ```rust
   let mut painter = ui.painter().clone();
   painter.set_opacity(opacity); // opacity from shared settings (clamped 0.3..=1.0)
   draw_pet(&painter, view, &anim, &palette);
   ```
   `egui::Painter::set_opacity(&mut self, f32)` — confirmed in egui 0.31.1.
3. Keep chat/settings using `apply_window_opacity` (opaque windows — LWA is correct there).

### Step 2 — Background Vosk model load (kills startup/save freeze)
1. `src/voice.rs`: add `warm_async()` + `poll_model()` + `set_model(Arc<Model>)`;
   keep sync `warm()` as the `start()` fallback.
2. `src/app.rs:81` → `voice.warm_async()`; `src/app.rs:471-474` → `voice.warm_async()`.
3. Drain `poll_model()` in `update()` before the voice toggle block.

### Step 3 — Chat: conditional repaint + cached HWND/opacity + Arc snapshot + async persist
1. Replace unconditional `request_repaint_after(16ms)` with a conditional
   (loading / listening / streaming / dragging).
2. Cache `chat_hwnd` + `chat_opacity_applied` in `UiShared` (resolve once per open).
3. `ChatShared.messages` → `Arc<Vec<ChatMessage>>`, `stream_text` → `Arc<String>`;
   update all mutation sites (`submit`, `drain_result`, `handle_voice_error`, Clear,
   `load_history`) to `Arc::make_mut`.
4. `persist()` → serialize under lock, `thread::spawn` the file write.

### Step 4 — Settings: cached HWND/opacity + gated clones
1. Cache `settings_hwnd` + `settings_opacity_applied` (resolve once per open).
2. Clone draft only when `draft_version` changed; clone `models_cache` only when
   `models_attempted`/`models_status` changed.

### Step 5 — Pet repaint adaptive + verification build
1. `app.rs:441`: engaged-state 16 ms / idle 33 ms.
2. `cargo build --release` clean; `cargo test` green.
3. Manual smoke (see §5).

---

## 4. Open questions

- **Q1 — Pet opacity behavior:** with the fix, opacity dims the whole pet (body + glow)
  uniformly via per-pixel alpha. That's the same visual as before the bug — OK? (No real
  alternative; constant-alpha Win32 mode is the bug.)
- **Q2 — Idle frame rate:** OK to drop the idle pet to ~30 fps (33 ms) and keep 60 fps only
  while engaged? Visually identical for the slow bob; saves GPU/battery.
- **Q3 — Transcript growth:** should I also cap stored transcript length (e.g., keep last
  200 messages, with "Clear chat" already available)? The Arc fix removes the per-frame
  clone cost, but memory grows unboundedly today.
- **Q4 — Scope confirmation:** implement Steps 1–5 (all UI-perf/rendering fixes) in this
  session, or only Step 1 (blank window) + Step 2 (freeze)?

## 5. Verification plan

- `cargo build --release` + `cargo test` after each step (existing suite covers
  settings/ai/voice parsing).
- Manual smoke (launch `native/target/release/dex-pet.exe`):
  1. Pet visible, animating, draggable; **set opacity to 0.6 in Settings → Save → pet must
     remain visible (was blank before this fix)**; restore 1.0.
  2. Watch Task Manager: idle CPU/GPU usage drops vs. before (no more unconditional 60 fps).
  3. Long chat (100+ messages) — scrolling/typing stays smooth (Arc snapshot).
  4. Startup: app appears immediately, no freeze while model loads in background.
  5. Settings save: instant, no UI stall.
- Optional: temporary `log.rs` frame-time print while validating.

## 6. Out of scope (noted, not fixing now)

- Chat transcript virtualization (`ScrollArea::show_rows`) — only needed at 1,000+ msgs;
  the Arc fix removes the current O(n)/frame clone. Add later if needed.
- Manual-drag fallback for `ViewportCommand::StartDrag` — dragging works on this platform;
  the "doesn't move" report was the blank window, fixed in Step 1.
- eframe's occlusion-based repaint pausing (pet frozen while fully covered by a maximized
  window) — platform behavior; harmless.
