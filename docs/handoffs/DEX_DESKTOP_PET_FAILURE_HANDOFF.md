# Dex Desktop Pet Failure — Engineering Handoff to OpenCode

**Date:** 2026-12-09  
**Repository:** `d:\Vault\Dex`  
**Branch:** `main` (synced with `origin/main`)  
**Latest Verified Commit:** `a815857` (`a815857ea3f915050906398c81a65de7777b95fb`)  
**Status:** **UNRESOLVED** — The desktop pet (`widget` window) is still reported by the user as not visibly appearing on their Windows desktop when launching `npm run dev:desktop`, even though backend startup logs report `visible=true` and `http://localhost:1420/` works in a browser.

---

## 1. Verified Repository & Environment State

- **Git State:** On `main`, clean working tree (`## main...origin/main`) at `a815857`.
- **Recent Desktop-Pet-Related Commits on `main`:**
  - `687469e` — `fix(desktop): restore native pet window positioning, lifecycle, and runtime sync`
  - `ad7dfae` — `test(desktop): add Windows pet positioning and mood sync regression tests`
  - `b61eb5c` — `chore(tauri): update generated capability schema`
  - `4646aff` — `fix(window): unminimize main window when restoring from desktop pet`
  - `a815857` — `fix(pet): bind Vite on IPv4+IPv6 and re-assert Win32 topmost visibility after startup`
- **Stack Versions (from `package.json` and `src-tauri/Cargo.lock`):**
  - Tauri `2.11.5`, `wry 0.55.1`, `tao 0.35.3`, `windows 0.58`
  - React `^19.0.0`, Vite `^6.2.0` (`6.4.3` installed), Tailwind CSS `^4.0.9`, Zustand `^5.0.3`
  - `@tauri-apps/api ^2.2.0`
- **Package Scripts (`package.json`):**
  - `npm run dev`: runs `vite` (browser-only frontend on port `1420`)
  - `npm run dev:desktop` / `npm run desktop`: runs `tauri dev` (launches Vite + `src-tauri/target/debug/dex.exe`)
  - `npm run verify`: runs `scripts/verify.ps1` (secrets, `tsc && vite build`, frontend tests, `clippy -- -D warnings`, Rust unit & integration tests)
- **Key Files:**
  - `vite.config.ts`
  - `src-tauri/tauri.conf.json` (`widget`, `main`, `overlay` window configs)
  - `src-tauri/capabilities/default.json` (`windows: ["main", "widget", "overlay"]`, `core:window:allow-start-dragging`, `allow-show`, `allow-hide`, `allow-minimize`)
  - `src-tauri/src/native/pet_window.rs`
  - `src-tauri/src/lib.rs`
  - `src-tauri/src/commands/system.rs`
  - `src-tauri/tests/pet_window_tests.rs`
  - `src/App.tsx`
  - `src/layout/AppLayout.tsx`
  - `src/features/widget/FloatingWidget.tsx`
  - `src/features/pet/PetCanvas.tsx`
  - `src/stores/petStore.ts`, `src/stores/executionStore.ts`, `src/stores/voiceStore.ts`

---

## 2. Complete Debugging History

### 2.1 Original Problems Identified
1. **`npm run dev` vs. native runtime:** `npm run dev` only started Vite; users opening `http://localhost:1420/` saw a browser tab rather than a native Tauri window.
2. **Browser fallback window identity:** Outside Tauri, `App.tsx` defaulted `windowLabel` to `'widget'` instead of `'main'` when no `?window=` query param was given.
3. **Missing native pet startup positioning & lifecycle:** `widget` lacked work-area positioning, multi-monitor clamping, off-screen recovery, and position persistence.
4. **Cross-WebView communication:** `FloatingWidget` (in `widget`) and `AppLayout` (in `main`) needed Tauri IPC `emitTo('main', 'dex:navigate-tab', tab)` instead of browser-only `CustomEvent`s.
5. **Drag vs. click interference:** Pointer down/up on the mascot collided with Tauri's `startDragging()`.
6. **Execution state synchronization:** `PetCanvas` / `FloatingWidget` did not reflect `useExecutionStore` states (`waiting_approval`, `recovering`, `verifying`, `executing`, `planning`, `failed`).

### 2.2 First Round of Fixes (`687469e`, `ad7dfae`, `b61eb5c`, `4646aff`)
- Created `src-tauri/src/native/pet_window.rs` with `WorkArea`, `PetWindowInfo`, `compute_default_pet_position`, `clamp_position_to_monitors`, SQLite KV position persistence (`save_pet_position` / `load_pet_position`), `init_pet_window`, `show_pet_window`, `hide_pet_window`, `toggle_pet_window`, and `get_pet_window_info`.
- Updated `src-tauri/src/lib.rs` to call `init_pet_window` in `.setup(...)`, prevent `main` from quitting the app on `CloseRequested` (`api.prevent_close(); window.hide();`), and save `widget` position on `WindowEvent::Moved`.
- Added `npm run dev:desktop` (`tauri dev`) in `package.json` and `core:window:allow-start-dragging` in `src-tauri/capabilities/default.json`.
- Updated `src/App.tsx`, `src/layout/AppLayout.tsx`, `src/features/widget/FloatingWidget.tsx`, and `src/features/pet/PetCanvas.tsx` for browser `'main'` fallback, 5px click-vs-drag threshold, `emitTo('main', 'dex:navigate-tab', tab)`, and `useExecutionStore` mood/bubble sync.
- In `4646aff`, updated `src-tauri/src/commands/system.rs` (`show_main_window`, `toggle_main_window`) with `restore_and_focus` to call `win.unminimize()` before `win.show()` / `win.set_focus()`.

### 2.3 Second Round of Debugging (`a815857`)
When the user ran `npm run dev:desktop` directly in their own Windows session, `dex.exe` printed:
`[Dex] Desktop pet initialized: visible=true pos=(1571, 656) size=325x400`
yet the user still did **not** see a small pet window on their desktop.

The following findings and changes were made in `a815857`:
1. **Vite IPv6-only binding:** `vite.config.ts` had `host: host || false`. Probing `http://127.0.0.1:1420/` timed out while `http://localhost:1420/` returned `200` (Vite bound only to `[::1]:1420`). Changed to `host: host || true`.
2. **WebView2 startup timing:** `init_pet_window` only ran synchronously inside `.setup(...)` before the Win32 message loop and WebView2 controller finished initializing.
3. **Win32 visibility/topmost reassertion & unminimize:** Added `ensure_hwnd_visible_topmost` in `pet_window.rs` calling `ShowWindow(hwnd, SW_SHOWNOACTIVATE)` and `SetWindowPos(hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW)`, plus `win.is_minimized()` / `win.unminimize()` in `init_pet_window` and `show_pet_window`.
4. **Delayed post-setup reassertion:** Added a 450ms async delay in `lib.rs` `.setup(...)` calling `run_on_main_thread` -> `show_pet_window`.
5. **Diagnostic instrumentation (temporary DOM eval removed before commit; Win32 HWND log retained):**
   - `[Dex][pet_hwnd] hwnd=0x570a52 visible=true iconic=false cloaked=0 rect=(1571,656)..(1896,1056) style=0x14cb0000 ex_style=0x00040118`
   - `[Dex][page_load] label=widget event=Finished url=http://localhost:1420/`
   - `[Dex][widget_dom] {"href":"http://localhost:1420/","cls":"dark widget-window","w":260,"h":320,"rootLen":4164,"canvasRect":{"x":62.5,"y":99.9000015258789,"w":135,"h":135},"isTauri":true}`

> **IMPORTANT DISTINCTION:** These diagnostic observations only establish that inside that diagnostic run, Tauri created an uncloaked Win32 HWND (`style=0x14cb0000` includes `WS_VISIBLE | WS_CAPTION`, `ex_style=0x00040118` includes `WS_EX_TOPMOST | WS_EX_APPWINDOW`), WebView2 finished loading `http://localhost:1420/`, and React mounted a `135x135` `<canvas>`. **They do NOT establish that the pet was actually visibly rendered on the user's Windows desktop, properly composited by DWM, or interactive.** Note also that the user has not confirmed whether `a815857` itself renders visibly on their desktop, and `style=0x14cb0000` / `transparent: true` behavior on Windows remains unverified visually.

---

## 3. What Remains Unknown (Status Matrix)

| Investigation Question | Status | Notes / Evidence |
|---|---|---|
| Does the `<canvas>` actually draw the pet's character (non-transparent pixels)? | **Unknown** | `<canvas width="135" height="135">` mounted in DOM, but actual painted pixel output inside WebView2 was never verified. |
| Are character assets loading successfully? | **Not applicable / Partially confirmed** | `PetCanvas.tsx` draws procedurally on HTML5 2D canvas (no external sprite/image assets), but `index.html` loads Google Fonts (`Inter`, `Fira Code`) externally and `vite` CSS classes (`bg-transparent`, Tailwind) were not visually inspected in live WebView2. |
| Is the canvas / WebView2 surface transparent or blank? | **Unknown** | Could not capture actual composited pixels from the user's desktop. |
| Is the `requestAnimationFrame` rendering animation running in `widget`? | **Not tested** | Not measured or sampled across frames in WebView2. |
| Is the canvas rendering at the correct physical pixel size / DPI? | **Partially confirmed** | DOM `getBoundingClientRect()` reported `135x135` logical CSS pixels inside `260x320` viewport (`outer_size` `325x400` physical at 125% DPI), but `devicePixelRatio` scaling and visual crispness were not checked. |
| Is the WebView2 surface correctly composited by Windows DWM? | **Unknown** | `DWMWA_CLOAKED=0`, but DWM composition of `transparent: true` + `decorations: false` + `shadow: false` on `wry 0.55.1` / `tao 0.35.3` was not visually verified. |
| Does the transparent Tauri window display its WebView2 content on the user's GPU/Windows setup? | **Unknown / Suspected Failure** | User reports no pet window appearing on desktop despite `visible=true` log. |
| Is another window covering `widget`? | **Not tested** | `WS_EX_TOPMOST` (`0x08`) was set in `ex_style`, but real desktop Z-order against user windows / taskbar was not verified. |
| Does the pet receive mouse input (hover / click / drag)? | **Not tested** | Hit-testing (`WM_NCHITTEST` / transparent pixel click-through vs WebView2 input) was never tested interactively on Windows. |
| Do pointer events (`onPointerDown` / `Move` / `Up`) reach React inside `widget`? | **Not tested** | Not verified in live Tauri `widget`. |
| Does the click-versus-drag logic work in native Tauri? | **Not tested** | Only inspected in code (`FloatingWidget.tsx`). |
| Does the pet communicate with `main` (`emitTo('main', 'dex:navigate-tab', tab)`)? | **Not tested** | Only verified by code inspection (`FloatingWidget.tsx` <-> `AppLayout.tsx`), not live multi-window runtime testing. |
| Does the pet connect to live `useVoiceStore` and `useExecutionStore` events across WebViews? | **Not tested** | `voiceStore.ts` subscribes to `voice:event`, `App.tsx` subscribes to `execution:event`, but live cross-WebView sync was not tested. |
| Are there runtime JS console exceptions or CSP/asset failures inside `widget` WebView2? | **Unknown** | `window.onerror` / `unhandledrejection` / DevTools console inside `widget` were never captured. |

---

## 4. Failed & Inconclusive Diagnostic Attempts

1. **Agent subshell `npm run dev:desktop` execution (`task-702`, `task-764`):** Commands executed by AntiGravity run in an isolated Windows desktop (`WinSta=WinSta0 Desktop=exebox-LDI27LYB5K77G2OTP3Y2SKN5OL`), NOT the user's interactive `WinSta0\Default` desktop. GUI windows spawned by the agent are invisible to the user.
2. **PowerShell `EnumWindows` / `FindWindow` from subshell:** Returned empty/0 for `WinSta0\Default` windows because of desktop isolation.
3. **`Get-Process -Name dex` inspection:** Showed `SessionId = 1` (same session as `explorer.exe`), `Responding = True`, `MainWindowHandle = 0` (expected when `main` is `visible: false` and `widget` has `skipTaskbar: true`, though note `[Dex][pet_hwnd]` showed `WS_EX_APPWINDOW` `0x00040000` still present in `ex_style`).
4. **`msedgewebview2` process count & `LocalBridgeServer` checks:** Confirmed 14 `msedgewebview2` processes (up from 6) and `http://127.0.0.1:32123/health` (`200 OK`) + `/api/status` (`200 OK`). Useful to prove `dex.exe` was alive, **not** proof of pet rendering.
5. **Headless Edge `--dump-dom http://localhost:1420/?window=widget`:** Confirmed `FloatingWidget` + `<canvas width="135" height="135">` renders in Edge when `isTauri()` is `false`, **not** proof of Tauri WebView2 rendering or `transparent: true` composition.
6. **Screen pixel sampling (`Graphics.CopyFromScreen(1571, 656, ...)`):** Failed with `Win32Exception: The handle is invalid` in the `exebox-...` isolated desktop.
7. **`PrintWindow(0x570a52, hdc, PW_RENDERFULLCONTENT=2)`:** Returned `ok=False`, `nonZero=0`. **Inconclusive** — `PrintWindow` failed cross-process/isolated-desktop and does NOT reliably capture hardware-accelerated transparent WebView2/DirectComposition surfaces; an empty/failed `PrintWindow` result must NOT be treated as proof that the screen rendering is blank.
8. **Repeated `npm run verify` runs (`task-742` failed due to `os error 5` locking `target\debug\dex.exe` while `dex.exe` was running; `task-863` cancelled during slow `-j 1` integration linking; `task-751` and `task-945` passed).**

---

## 5. Current Test & Verification Results (`a815857`)

Last full verification run (`npm run verify`, `task-945`, exit code `0` on `a815857`):
- **Secret scan (`scripts/check-secrets.ps1`):** Passed (`OK - no API keys or private-key material found`).
- **Frontend build (`tsc && vite build`):** Passed in `11.57s`.
- **Frontend unit tests (`node scripts/run-frontend-tests.mjs`):** `5` passed, `0` failed (`PROVIDER_PRESETS`, `tauriBridge` browser mock, `usePrivacyStore`, `useExecutionStore`, `usePetStore`). *Note: tests run against Node/mocked IPC, not a live WebView2.*
- **Rust Clippy (`cargo clippy -- -D warnings`):** Passed with 0 warnings.
- **Rust unit tests (`cargo test --lib -j 2`):** `22` passed, `0` failed.
- **Rust integration tests (`cargo test --tests -j 1`):** All 24 integration test suites passed, including `pet_window_tests` (`2` passed: `test_default_pet_position_bottom_right_within_work_area`, `test_multi_monitor_clamping_and_offscreen_recovery`).

> **Automated vs. Visual Desktop Gap:** `pet_window_tests.rs` only tests pure geometry math (`compute_default_pet_position`, `clamp_position_to_monitors`). **No automated test verifies actual WebView2 rendering, DWM transparency composition, HWND visibility/Z-order on `WinSta0\Default`, pointer hit-testing, or cross-WebView IPC.**

---

## 6. Prioritized Debugging Plan for OpenCode

OpenCode must investigate in the user's real desktop environment (`WinSta0\Default`) rather than assuming `a815857` fixed the issue:

1. **A. Tauri Transparent-Window & DWM Composition (Highest Priority):**
   - Check whether `"transparent": true` + `"decorations": false` + `"shadow": false` in `src-tauri/tauri.conf.json` renders invisible on the user's Windows 11 GPU/WebView2 setup.
   - Test toggling `"transparent": false` (or giving `FloatingWidget` a visible test background/border) in `widget` to isolate whether the HWND/WebView2 is failing to composite transparency vs. failing to paint.
   - Inspect `style=0x14cb0000` (`WS_CAPTION` present) and `ex_style=0x00040118` (`WS_EX_APPWINDOW` present despite `skipTaskbar: true`) in `tao 0.35.3` / `wry 0.55.1`.
2. **B. Native HWND Positioning, Z-Order, Visibility & Hit Testing:**
   - Verify on the user's real desktop (`WinSta0\Default`) where `(1571, 656)..(1896, 1056)` actually lands relative to monitor scaling/DPI and taskbar.
   - Check whether `widget` actually receives `WM_NCHITTEST` / mouse clicks or if transparent regions pass clicks through.
3. **C. WebView2 Console, JS Execution & Canvas Rendering:**
   - Capture `console.error`, `window.onerror`, and `unhandledrejection` inside the `widget` WebView2 (or open WebView2 DevTools in `widget` during `tauri dev`).
   - Verify `PetCanvas` `requestAnimationFrame` loop runs and `ctx.getImageData(...)` contains non-zero alpha pixels.
4. **D. Display Scaling & Canvas Dimensions:**
   - Check `window.devicePixelRatio` vs `<canvas width={135} height={135}>` and `outer_size` (`325x400` at 125% DPI).
5. **E. Mouse Input, Click/Drag, Cross-WebView IPC & Lifecycle:**
   - Verify click-vs-drag (`startDragging()`), `emitTo('main', 'dex:navigate-tab', tab)`, `show_main_window` restore from minimized/hidden, `CloseRequested` hide, and voice/execution store sync across `widget` and `main`.
6. **F. Actual Desktop Startup & Production-like Verification:**
   - Verify `npm run dev:desktop` end-to-end on the user's visible desktop before declaring success.
