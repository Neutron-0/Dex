# MiniCPM-Desk-Pet → Dex: Complete Feature Replication Guide

> **Date:** 2025-08-11
> **Reference:** MiniCPM-Desk-Pet (clawd-on-desk fork) — 183 source files, ~200K lines JS
> **Target:** Dex — Tauri v2 + React/TypeScript + Rust backend
> **Status:** Comprehensive deep-dive based on full source audit

---

## Table of Contents

1. [Architecture Comparison](#1-architecture-comparison)
2. [Can We Replicate the Whole Pet?](#2-can-we-replicate-the-whole-pet)
3. [Feature-by-Feature Deep Analysis](#3-feature-by-feature-deep-analysis)
4. [State Machine Blueprint](#4-state-machine-blueprint)
5. [Animation System Blueprint](#5-animation-system-blueprint)
6. [Eye Tracking Blueprint](#6-eye-tracking-blueprint)
7. [Mini Mode Blueprint](#7-mini-mode-blueprint)
8. [Free Roam Blueprint](#8-free-roam-blueprint)
9. [Hit Geometry Blueprint](#9-hit-geometry-blueprint)
10. [Click & Drag Interaction Blueprint](#10-click--drag-interaction-blueprint)
11. [Feature Comparison Matrix](#11-feature-comparison-matrix)
12. [Implementation Roadmap](#12-implementation-roadmap)

---

## 1. Architecture Comparison

### MiniCPM-Desk-Pet (Electron)

```
Main Process (Node.js)
  state.js      (2190 lines)  — Session machine, priority, completion
  tick.js       (470 lines)   — Cursor poll, eye track, idle/sleep, spin detect
  focus.js      (1857 lines)  — Win32 P/Invoke, SetForegroundWindow, osascript
  mini.js       (601 lines)   — Edge snap, crabwalk, peek, window animations
  roam.js       (202 lines)   — Free wander when idle
  renderer.js   (4113 lines)  — SVG loading, eye position, CSS transform
  hit-geometry.js (225 lines) — ViewBox calc, hit rect, asset rect
  pet-interaction-ipc.js (206 lines) — IPC bridge for drag, click, menu
  menu.js       (550 lines)   — Context menu, theme picker, agent toggles

  IPC channels: 100+ distinct events
  Windows: pet, hit-window, bubble, settings, HUD, dashboard
  Dependencies: electron, htmlparser2, sqlite3
```

### Dex (Tauri v2)

```
Rust Backend
  brain.rs      — Cloud AI streaming
  commands.rs   — IPC commands (112 lines)
  config.rs     — Settings, confy persistence
  os_integration.rs — Window info, app launch

React Frontend
  App.tsx       — Main layout (4.3KB)
  PetSVG.tsx    — Cloud pet SVG (3.1KB)
  ChatBubble.tsx — Chat interface (3.6KB)
  SettingsModal.tsx — Settings (5.1KB)

  3 components, ~500 lines total
```

### Key Architectural Differences

| Aspect | MiniCPM (Electron) | Dex (Tauri) | Implication |
|--------|-------------------|-------------|-------------|
| IPC | 100+ ipcMain/ipcRenderer channels | ~10 invoke commands | Dex needs far less IPC plumbing |
| Windows | 5-6 BrowserWindows | 1 BrowserWindow | Simpler but less feature-rich |
| Rendering | Dual-window (invisible hit + visible pet) | Single window + setIgnoreMouseEvents | Can approximate but not identical |
| Animation | SVG file switching via DOM + CSS | Inline SVG + React state | Simpler, less powerful |
| State | Central ctx object (200+ properties) | React hooks + Rust AppState | Cleaner separation |
| Theme | JSON config + SVG assets per state | Hardcoded SVG in PetSVG.tsx | Needs theme system added |
| Persistence | electron-store / prefs.js (43KB) | confy (TOML) | Simpler, less flexible |
| Platform | Win + macOS + Linux (P/Invoke, osascript) | Tauri handles cross-platform | Tauri abstracts this |

---

## 2. Can We Replicate the Whole Pet?

### Short Answer: No — but we can replicate ~70% of the user-facing value with ~15% of the code.

### What We CAN Replicate (Core Pet Behavior)

| Feature | MiniCPM LOC | Dex Est. LOC | Difficulty |
|---------|------------|-------------|------------|
| State machine with priorities | 2190 | 200 | Medium |
| Eye tracking (cursor follow) | 470 | 80 | Easy |
| Idle/sleep sequence | 470 | 60 | Easy |
| Theme system (JSON + assets) | 2000 | 300 | Medium |
| Mini mode (edge snap) | 601 | 150 | Medium |
| Free roam | 202 | 60 | Easy |
| Hit geometry / clickable areas | 225 | 50 | Easy |
| Drag with screen clamping | 67 + 1998 | 40 | Easy |
| Context menu | 550 | 80 | Easy |
| Click reactions | 200 | 50 | Easy |
| Onboarding wizard | 514 | 100 | Easy |
| Settings UI (tabbed) | 5000+ | 400 | Medium |
| Task narration | 300 | 80 | Easy |
| Agent detection | 1500 | 200 | Medium |
| Blink animation | tick.js | 20 | Trivial |
| Breathe animation | renderer.js | 30 | Easy |
| Spin/dizzy detection | 470 | 50 | Easy |
| **Total replicable** | **~15,000** | **~1,950** | |

### What We CANNOT Replicate (Too Electron-Specific)

| Feature | Why Not | LOC |
|---------|---------|-----|
| Dual-window hit system | Tauri v2 lacks transparent click-through windows | ~3,000 |
| Focus system (Win32 P/Invoke) | Already in os_integration.rs, MiniCPM's is 1857 lines of deep platform code | ~7,000 |
| Hook system (15+ Node.js scripts) | Tauri cannot run arbitrary JS hooks | ~3,000 |
| Telegram integration | Niche feature, not core | ~10,000 |
| Remote SSH deployment | Niche feature | ~4,000 |
| Hardware buddy | Niche feature | ~3,000 |
| Dashboard window | Overkill for Tauri | ~1,000 |
| Session HUD | Complex multi-window | ~2,000 |
| MiniCPM local model | 131KB of model management | ~5,000 |
| Theme animation overrides | Complex settings UI (84KB!) | ~2,000 |
| **Total not replicable** | | **~40,000** |

### The Honest Assessment

MiniCPM-Desk-Pet is **200,000 lines of JS**. You will NOT replicate it line-for-line. What you CAN do:

1. **Copy the BEHAVIOR** — same states, same transitions, same visual feel
2. **Simplify the CODE** — Tauri + React achieves the same result in 10x less code
3. **Keep what MATTERS** — the pet looks alive, reacts to your coding agent, has personality
4. **Skip what DOES NOT MATTER** — Telegram, SSH, hooks, local models, multi-window IPC plumbing

**Target: 2,000-3,000 lines of Dex code replicating 70% of the user-facing experience.**

---

## 3. Feature-by-Feature Deep Analysis

### 3.1 State Machine (state.js — 2190 lines)

#### MiniCPM's State Machine

MiniCPM defines **14 distinct states** with a strict priority system:

```
Priority 8: error          — Agent error detected
Priority 7: notification   — Permission needed / user alert
Priority 6: sweeping       — Cleanup animation
Priority 5: attention      — Something demands attention
Priority 4: carrying/juggling — Special interaction states
Priority 3: working        — Agent is actively building
Priority 2: thinking       — Agent is processing
Priority 1: idle/roam      — Default, relaxed state
Priority 0: sleeping       — User away / no activity
```

**Critical insight**: The state machine is session-based. Multiple coding agent sessions can be active simultaneously, and the highest-priority session wins for display state. This is why state.js is 2190 lines — it manages a `Map<sessionId, SessionState>` with deduplication, stale cleanup, completion debouncing, and display hint resolution.

#### Dex's Simplified State Machine

Dex does not need session multiplexing (it monitors one agent at a time). The state machine becomes:

```rust
// src-tauri/src/state.rs (NEW FILE)

/// Pet display states — simplified from MiniCPM's 14 to 8.
/// Priority ordering: higher number = higher priority = wins display.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PetState {
    Idle,       // Priority 1 — default relaxed state
    Roam,       // Priority 1 — wandering around desk
    Thinking,   // Priority 2 — agent is processing
    Working,    // Priority 3 — agent is actively building
    Happy,      // Priority 4 — task completed successfully
    Error,      // Priority 5 — agent error detected
    Sleepy,     // Priority 0 — transitioning to sleep
    Sleeping,   // Priority 0 — user away, low power
}

impl PetState {
    pub fn priority(&self) -> u8 {
        match self {
            Self::Sleeping | Self::Sleepy => 0,
            Self::Idle | Self::Roam => 1,
            Self::Thinking => 2,
            Self::Working => 3,
            Self::Happy => 4,
            Self::Error => 5,
        }
    }

    pub fn auto_return_ms(&self) -> Option<u64> {
        match self {
            Self::Happy => Some(8_000),
            Self::Error => Some(15_000),
            Self::Sleepy => Some(5_000),
            _ => None,  // Stays until agent changes state
        }
    }
}
```

---

### 3.2 Eye Tracking System (tick.js lines 349-431)

MiniCPM calculates eye position relative to cursor:

```javascript
// From tick.js lines 349-386
const eyeScreenX = obj.x + obj.w * theme.eyeTracking.eyeRatioX;
const eyeScreenY = obj.y + obj.h * theme.eyeTracking.eyeRatioY;

const relX = cursor.x - eyeScreenX;
const relY = cursor.y - eyeScreenY;

const MAX_OFFSET = theme.eyeTracking.maxOffset;  // e.g. 4.5
const dist = Math.sqrt(relX * relX + relY * relY);
let eyeDx = 0, eyeDy = 0;
if (dist > 1) {
    const scale = Math.min(1, dist / 300);
    eyeDx = (relX / dist) * MAX_OFFSET * scale;
    eyeDy = (relY / dist) * MAX_OFFSET * scale;
}

// Quantize to half-pixel for smooth rendering
eyeDx = Math.round(eyeDx * 2) / 2;
eyeDy = Math.round(eyeDy * 2) / 2;

// Clamp: eyes don't go too far
eyeDx = Math.max(-xClamp, Math.min(xClamp, eyeDx));
eyeDy = Math.max(-yClamp, Math.min(yClamp, eyeDy));
```

Key theme parameters:
- `eyeTracking.eyeRatioX` / `eyeRatioY` — eye origin within pet bounds
- `eyeTracking.maxOffset` — max pixels eyes can move
- `eyeTracking.states` — which states have eye tracking active

#### Dex Implementation (Rust + React)

```rust
// Eye tracking calculation in Rust
pub fn calculate_eye_offset(
    cursor: (i32, i32),
    pet_bounds: (i32, i32, i32, i32),
    config: &EyeTrackingConfig,
) -> (f32, f32) {
    let (px, py, pw, ph) = pet_bounds;
    let eye_x = px as f32 + pw as f32 * config.origin_ratio_x;
    let eye_y = py as f32 + ph as f32 * config.origin_ratio_y;

    let rel_x = cursor.0 as f32 - eye_x;
    let rel_y = cursor.1 as f32 - eye_y;
    let dist = (rel_x * rel_x + rel_y * rel_y).sqrt();

    if dist <= config.dead_zone as f32 { return (0.0, 0.0); }

    let scale = (dist / 300.0).min(1.0);
    let mut dx = (rel_x / dist) * config.max_offset * scale;
    let mut dy = (rel_y / dist) * config.max_offset * scale;

    dx = (dx * 2.0).round() / 2.0;
    dy = (dy * 2.0).round() / 2.0;
    dx = dx.clamp(-config.max_offset * 0.85, config.max_offset * 0.85);
    dy = dy.clamp(-config.max_offset * 0.5, config.max_offset * 0.5);

    (dx, dy)
}
```

---

### 3.3 Mini Mode (mini.js — 601 lines)

MiniCPM's mini mode constants:

```javascript
const PEEK_OFFSET = 25;        // How far peek extends
const SNAP_TOLERANCE = 30;     // Pixels from edge to trigger snap
const JUMP_PEAK_HEIGHT = 40;   // Jump arc height
const JUMP_DURATION = 350;     // Jump animation ms
const CRABWALK_SPEED = 0.12;   // 120px/s
```

Behaviors:
- Edge snapping: pet snaps to left/right screen edge
- Crabwalk: pet walks along edge at 120px/s
- Peek: mouse hover makes pet peek out from edge
- Jump: double-click makes pet jump to other edge
- Transition animation: window smoothly animates X position

---

### 3.4 Free Roam (roam.js — 202 lines)

```javascript
const ROAM_IDLE_DELAY_MS = 8000;     // First roam after entering idle
const ROAM_BETWEEN_DELAY_MS = 4000;  // Between consecutive roams
const ROAM_SPEED_PX_PER_MS = 0.08;   // 80px/s
const ROAM_MIN_DIST = 100;           // Minimum distance to move
const ROAM_MARGIN_RATIO = 0.15;      // Stay 15% away from edges
const ROAM_FRAME_MS = 16;            // ~60fps animation
```

Key behaviors:
1. First roam waits 8s after entering idle
2. Subsequent roams wait 4s
3. Movement uses ease-out quadratic: `t * (2 - t)`
4. Per-frame cancellation: state changes stop roam immediately
5. On roam start, state changes to "roam" (falls back to idle SVG)

---

### 3.5 Hit Geometry (hit-geometry.js — 225 lines)

MiniCPM maps SVG viewBox coordinates to screen coordinates:

```
SVG viewBox: { x: 0, y: 0, width: 200, height: 200 }
Window bounds: { x: 100, y: 200, width: 400, height: 400 }
Scale factor: 400/200 = 2.0

Hit box in viewBox: { x: 60, y: 40, w: 80, h: 120 }
Hit box on screen: {
    left: 100 + 60 * 2 = 220,
    top: 200 + 40 * 2 = 280,
    right: 100 + (60+80) * 2 = 380,
    bottom: 200 + (40+120) * 2 = 520
}
```

---

### 3.6 Click & Drag (pet-interaction-ipc.js + drag-position.js)

MiniCPM uses a dual-window approach:
- **Hit window**: invisible, captures mouse events
- **Pet window**: visible, renders the pet

Drag states:
```
IDLE → mousedown → DRAGGING (locked) → mousemove → DRAG (moving)
                                                        ↓ mouseup
                                              CLICK (< 200ms) or END
```

---

## 4. State Machine Blueprint

### Complete State Transition Diagram

```
                    ┌──────────────┐
                    │   STARTUP    │
                    └──────┬───────┘
                           │
                    ┌──────▼───────┐
              ┌─────│     IDLE     │◄──────────────────────┐
              │     └──┬───┬───┬──┘                        │
              │        │   │   │                           │
    cursor    │        │   │   │  mouse idle 20s           │
    moves     │        │   │   │                           │
              │        │   │   └────────────────────┐      │
              │        │   │                        │      │
              │        │   │  agent working         │      │
              │        │   ▼                        ▼      │
              │        │ ┌──────────┐        ┌──────────┐  │
              │        │ │ THINKING │        │  SLEEPY  │  │
              │        │ └────┬─────┘        └────┬─────┘  │
              │        │      │                   │ 5s     │
              │        │      │ agent done        │        │
              │        │      ▼                   ▼        │
              │        │ ┌──────────┐        ┌──────────┐  │
              │        │ │  HAPPY   │        │ SLEEPING │  │
              │        │ └────┬─────┘        └────┬─────┘  │
              │        │      │ 8s                │ cursor │
              │        │      │                   │ moves  │
              │        │      └───────────────────┘        │
              │        │                                   │
              │        │  agent error                      │
              │        ▼                                   │
              │   ┌──────────┐                             │
              │   │  ERROR   │─────────── 15s ─────────────┘
              │   └──────────┘
              │
              │  click
              ▼
         ┌─────────┐
         │ CURIOSITY│ (one-shot, returns to idle)
         └─────────┘
```

---

## 5. Animation System Blueprint

### MiniCPM's Animation Architecture

MiniCPM uses external SVG files for each state (50+ files per theme). Each SVG contains embedded CSS/SMIL animations. The renderer swaps the entire SVG when state changes.

### Dex's Animation Architecture

Dex uses inline SVG with React state-driven CSS animations:

```css
/* Breathe — always active */
@keyframes breathe {
    0%, 100% { transform: translateY(0) scale(1); }
    50% { transform: translateY(-2px) scale(1.02); }
}
.pet-body { animation: breathe 3s ease-in-out infinite; }

/* Blink */
@keyframes blink {
    0%, 45%, 55%, 100% { transform: scaleY(1); }
    50% { transform: scaleY(0.1); }
}
.pet-eye { animation: blink 4s ease-in-out infinite; }

/* Happy bounce */
@keyframes happy-bounce {
    0%, 100% { transform: translateY(0); }
    25% { transform: translateY(-8px); }
    75% { transform: translateY(-4px); }
}
.pet-state-happy { animation: happy-bounce 0.6s ease-in-out 3; }

/* Error shake */
@keyframes error-shake {
    0%, 100% { transform: translateX(0); }
    20%, 60% { transform: translateX(-3px); }
    40%, 80% { transform: translateX(3px); }
}
.pet-state-error { animation: error-shake 0.4s ease-in-out 2; }

/* Sleepy nod */
@keyframes sleepy-nod {
    0%, 100% { transform: translateY(0) rotate(0); }
    50% { transform: translateY(4px) rotate(3deg); }
}
.pet-state-sleepy { animation: sleepy-nod 2s ease-in-out infinite; }

/* Zzz float */
@keyframes zzz-float {
    0% { opacity: 0; transform: translateY(0); }
    50% { opacity: 1; transform: translateY(-10px); }
    100% { opacity: 0; transform: translateY(-20px); }
}
.zzz { animation: zzz-float 2s ease-in-out infinite; }
```

### Tick Rate Strategy (from MiniCPM)

```
FAST_TICK_MS = 50      — During active interaction
BOOST_TICK_MS = 100     — Eye tracking active
IDLE_TICK_MS = 250      — Mouse idle, no eye tracking
LOW_POWER_IDLE = 1000   — Deep idle
REACTION_TICK = 500     — During reaction animations
BACKGROUND_TICK = 750   — Minimized/background
```

---

## 6. Theme JSON Schema (Dex Version)

```json
{
    "id": "dex-default",
    "name": "Dex Default",
    "author": "Dex Team",
    "version": "1.0.0",

    "pet": {
        "color": "#ff6e5a",
        "size": 120,
        "shape": "cloud"
    },

    "states": {
        "idle":     { "color": "#ff6e5a", "expression": "happy" },
        "thinking": { "color": "#63b3ed", "expression": "focused" },
        "working":  { "color": "#48bb78", "expression": "busy" },
        "happy":    { "color": "#f6e05e", "expression": "excited" },
        "error":    { "color": "#fc8181", "expression": "worried" },
        "sleepy":   { "color": "#b794f4", "expression": "drowsy" },
        "sleeping": { "color": "#9f7aea", "expression": "zzz" }
    },

    "eyeTracking": {
        "enabled": true,
        "originRatioX": 0.5,
        "originRatioY": 0.4,
        "maxOffset": 4.5,
        "deadZone": 1,
        "states": ["idle"]
    },

    "timings": {
        "mouseIdleTimeout": 20000,
        "mouseSleepTimeout": 60000,
        "blinkMin": 3000,
        "blinkMax": 6000,
        "breatheDuration": 3000
    },

    "autoReturn": {
        "happy": 8000,
        "error": 15000,
        "sleepy": 5000
    },

    "miniMode": {
        "supported": true,
        "size": 100,
        "snapTolerance": 30,
        "peekOffset": 25,
        "crabwalkSpeed": 120
    },

    "freeRoam": {
        "enabled": true,
        "idleDelayMs": 8000,
        "betweenDelayMs": 4000,
        "speed": 80,
        "marginRatio": 0.15
    }
}
```

---

## 7. Feature Comparison Matrix

| Feature | MiniCPM LOC | Dex Est. LOC | Reduction | Priority | Status |
|---------|------------|-------------|-----------|----------|--------|
| State Machine | 2,190 | 200 | 91% | P0 | Not started |
| Eye Tracking | 470 | 80 | 83% | P0 | Not started |
| Sleep Sequence | 470 | 60 | 87% | P0 | Not started |
| Mini Mode | 601 | 150 | 75% | P0 | Not started |
| Free Roam | 202 | 60 | 70% | P0 | Not started |
| Hit Geometry | 225 | 50 | 78% | P0 | Not started |
| Drag & Click | 206 | 80 | 61% | P0 | Not started |
| Theme System | 2,000 | 300 | 85% | P0 | Not started |
| Blink Animation | tick.js | 20 | — | P0 | Partial |
| Breathe Animation | renderer.js | 30 | — | P0 | Partial |
| Spin/Dizzy Detect | 470 | 50 | 89% | P1 | Not started |
| Context Menu | 550 | 80 | 85% | P1 | Not started |
| Onboarding | 514 | 100 | 81% | P1 | Not started |
| Settings UI | 5,000 | 400 | 92% | P1 | Basic exists |
| Agent Detection | 1,500 | 200 | 87% | P1 | Basic exists |
| Task Narration | 300 | 80 | 73% | P1 | Not started |
| Click Reactions | 200 | 50 | 75% | P1 | Not started |
| Bubble System | 42,000 | 200 | 99% | P2 | Basic exists |
| Dashboard | 10,500 | 0 | 100% | P2 | Skip |
| Session HUD | 27,500 | 0 | 100% | P2 | Skip |
| Hook System | 3,000 | 0 | 100% | P2 | Skip |
| Telegram | 10,000 | 0 | 100% | P2 | Skip |
| Remote SSH | 4,000 | 0 | 100% | P2 | Skip |
| Hardware Buddy | 3,000 | 0 | 100% | P2 | Skip |
| Dual Window | 11,000 | 0 | 100% | P2 | Skip |
| MiniCPM Local | 131,000 | 0 | 100% | P2 | Skip |
| **TOTAL** | **~200,000** | **~2,340** | **~99%** | | |

---

## 8. Implementation Roadmap

### Phase 1: Core Pet Behavior (Week 1-2) — P0

| Step | Task | Est. | Files |
|------|------|------|-------|
| 1.1 | State machine (PetState + StateMachine) | 4h | state.rs |
| 1.2 | Eye tracking calculation (Rust) | 3h | eye_tracking.rs |
| 1.3 | Eye tracking React hook | 2h | useEyeTracking.ts |
| 1.4 | Enhanced PetSVG with state expressions | 4h | PetSVG.tsx |
| 1.5 | Tick loop (Rust, 50-250ms) | 4h | tick.rs |
| 1.6 | CSS animations (breathe, blink, states) | 3h | pet-animations.css |
| 1.7 | Sleep sequence | 2h | state.rs |
| **Total** | | **22h** | |

### Phase 2: Interaction (Week 2-3) — P0

| Step | Task | Est. | Files |
|------|------|------|-------|
| 2.1 | Drag system (mousedown/move/up) | 4h | usePetDrag.ts |
| 2.2 | Hit geometry (clickable area calc) | 2h | hitGeometry.ts |
| 2.3 | Click reactions (curiosity animation) | 3h | useClickReaction.ts |
| 2.4 | Context menu (right-click) | 3h | useContextMenu.ts |
| 2.5 | Screen clamping | 2h | screenClamp.ts |
| **Total** | | **14h** | |

### Phase 3: Mini Mode + Free Roam (Week 3-4) — P0

| Step | Task | Est. | Files |
|------|------|------|-------|
| 3.1 | Mini mode (edge snap, resize) | 6h | useMiniMode.ts |
| 3.2 | Mini peek (hover to peek) | 3h | useMiniMode.ts |
| 3.3 | Free roam (wander when idle) | 4h | useFreeRoam.ts |
| 3.4 | Crabwalk (mini mode movement) | 2h | useMiniMode.ts |
| **Total** | | **15h** | |

### Phase 4: Theme System (Week 4-5) — P0

| Step | Task | Est. | Files |
|------|------|------|-------|
| 4.1 | Theme schema (TypeScript types) | 2h | theme.ts |
| 4.2 | Theme loader (Rust, reads JSON) | 3h | theme.rs |
| 4.3 | Theme store hook (React) | 2h | useTheme.ts |
| 4.4 | Default theme | 4h | themes/default/theme.json |
| 4.5 | Theme picker in settings | 3h | SettingsModal.tsx |
| **Total** | | **14h** | |

### Phase 5: Intelligence (Week 5-6) — P1

| Step | Task | Est. | Files |
|------|------|------|-------|
| 5.1 | Agent detection (expand os_integration) | 4h | os_integration.rs |
| 5.2 | Agent event to pet state mapping | 3h | state.rs |
| 5.3 | Task narration (Rust) | 3h | narration.rs |
| 5.4 | Chat bubble for narration | 2h | ChatBubble.tsx |
| 5.5 | Spin/dizzy detection | 2h | eye_tracking.rs |
| **Total** | | **14h** | |

### Phase 6: Polish (Week 6-7) — P1

| Step | Task | Est. | Files |
|------|------|------|-------|
| 6.1 | Onboarding wizard | 4h | Onboarding.tsx |
| 6.2 | Settings UI (tabbed, complete) | 6h | SettingsModal.tsx |
| 6.3 | Click behaviors (facts, jokes, tips) | 3h | clickBehaviors.json |
| 6.4 | Personality profiles | 2h | personality.ts |
| 6.5 | Sound effects (click, sleep, wake) | 2h | sounds.ts |
| **Total** | | **17h** | |

### Grand Total: ~96 hours (~3 weeks full-time)

---

## Appendix A: MiniCPM File Reference

### Core Behavior Files (Dex-relevant)

| File | Lines | What It Does | Dex Equivalent |
|------|-------|-------------|----------------|
| state.js | 2,190 | State machine, session management | state.rs (200 LOC) |
| tick.js | 470 | Main tick loop, eye tracking, idle/sleep | tick.rs + useEyeTracking.ts |
| renderer.js | 4,113 | SVG loading, eye position, CSS transform | PetSVG.tsx + CSS |
| mini.js | 601 | Mini mode, edge snap, crabwalk, peek | useMiniMode.ts |
| roam.js | 202 | Free roam, wander when idle | useFreeRoam.ts |
| hit-geometry.js | 225 | ViewBox to screen mapping | hitGeometry.ts |
| drag-position.js | 67 | Drag snapshot, anchored bounds | usePetDrag.ts |
| pet-interaction-ipc.js | 206 | IPC for drag, click, menu | usePetDrag.ts + useContextMenu.ts |
| animation-cycle.js | 564 | SVG/CSS animation parsing | animationCycle.ts |
| menu.js | 550 | Context menu | useContextMenu.ts |
| state-priority.js | 96 | Priority constants | state.rs (inline) |
| agent-gate.js | 54 | Agent enable/disable gates | state.rs (inline) |
| work-area.js | 161 | Display work area math | screenClamp.ts |

### Files to SKIP

| File | Lines | Why Skip |
|------|-------|----------|
| focus.js | 1,857 | Win32 P/Invoke — Tauri handles this |
| permission.js | 77,873 | Permission system for agent hooks |
| bubble-renderer.js | 42,065 | Complex bubble system |
| main.js | 162,216 | Electron app lifecycle |
| minicpm-chat.js | 131,478 | Local LLM chat |
| settings-*.js | 260,000+ | Settings UI |
| remote-ssh-*.js | 100,000+ | SSH deployment |
| telegram-*.js | 100,000+ | Telegram integration |
| updater.js | 49,482 | Auto-update |
| i18n.js | 41,485 | Internationalization |

---

*This document serves as the authoritative reference for replicating MiniCPM-Desk-Pet features in Dex. Update as implementation progresses.*
