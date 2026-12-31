# Dex — Design Study & Interface Specification

> Status: Authoritative redesign specification (replaces `docs/UX_REDESIGN.md`).
> Character: quiet, fast, native to Windows, precise. The content and current state are the interface.

---

## 1. Product Study (patterns borrowed, not branding)

Each product below was reviewed through its official documentation, product references, and open-source architecture. For each, we identify the problem a pattern solves and whether Dex has that problem.

| Product | Pattern studied | Problem it solves | Does Dex have it? | Decision |
|---|---|---|---|---|
| **Claude Desktop & Codex Desktop** | Session sidebar with collapsible groups and auto-archiving; composer pinned to bottom with environment/model controls; tool activity collapsed to one-line summaries with expand-on-demand; inline approval cards showing exact action & target. | Prevents chat threads from drowning in verbose tool output, keeps dangerous actions legible at the point of decision, and keeps input reachable immediately. | **Yes.** Dex executes multi-step computer/tool/coding actions and gates risky actions with approvals. | **Borrow:** pinned bottom composer (even on empty state), one-line collapsible tool steps, inline exact-target approval rows. **Reject:** IDE split-pane default, heavy project-tree chrome. |
| **Raycast** | Global summon bar (`Alt+Space` on Windows), immediate input focus, single vertical list navigated with `↑`/`↓` + `Enter`, contextual action panel (`Ctrl+K`) with right-aligned shortcut hints on every row, `Esc` steps back or dismisses. | Eliminates opening a full window for one-shot tasks and teaches keyboard shortcuts organically in place. | **Yes.** Dex is used many times a day for quick voice/text commands, dictation actions, and switching context. | **Borrow:** keyboard-first summon bar as Dex's primary surface, right-aligned shortcut hints, `Esc` dismissal. **Reject:** extension store chrome, pill badges on every row. |
| **Hex** (`github.com/anomalyco/hex`) | Compact recording strip/bar with minimal state change and no heavy shadow halo; 7-day searchable dictation history with Raw vs Cleaned view; `Paste Last` picker (`⌥⇧V` equivalent); hold-to-talk vs tap-lock modes; custom vocabulary & per-app output rules; experimental features tucked under Labs. | Gives immediate recording confirmation without stealing focus or cluttering the screen, makes recovery from mis-pasted dictation instant, and keeps niche features out of the default UI. | **Yes.** Dex has Parakeet local dictation, cleanup layers, snippets, per-app profiles, and 7-day history. | **Borrow:** quiet non-focus-stealing dictation strip, single History surface with Raw/Cleaned inspector, `Paste Last`, Labs/Developer group off by default. |
| **Wispr Flow** | Floating Flow Bar resting/listening/processing states docked clear of the Windows taskbar (respecting auto-hide); push-to-talk vs hands-free distinction; unobtrusive offline/error cue. | Keeps dictation feedback visible in peripheral vision without stealing focus or covering the active text field or taskbar. | **Yes.** Dex injects text directly into whatever Windows app has focus. | **Borrow:** taskbar-aware bottom/edge strip, distinct push-to-talk vs toggle label, compact non-blocking error + retry state. |
| **MiniCPM Desktop Assistant** | Small optional floating companion reflecting idle/listening/working/alert state; foreground/background decoupling so voice stays responsive while tools run; instant pause/mute toggle. | Signals ambient state without forcing a full window open. | **Partially.** Some users want a companion; most desktop utility sessions do not. | **Borrow:** decoupled background status. **Constrain:** Cyber Cat companion is optional, off by default, and never rendered inside working screens. |
| **Windows 11 Settings & PowerToys** | Left navigation rail with flat rows; two-column setting rows (label + concise hint left, control right); 4px/8px grid discipline; Segoe UI Variable; system light/dark parity; restrained steel-blue accent; high-contrast (`forced-colors`) focus outlines. | Looks and behaves like part of the OS, stays scannable at high density, scales cleanly at 100% and 150% DPI. | **Yes.** Dex is a Windows-native local utility, not a web SaaS app. | **Borrow:** Segoe UI Variable, steel-blue accent, flat two-column rows, native `forced-colors` focus, hairline separation. **Reject:** Mika/glass blur halos, card-wrapped every single setting. |

---

## 2. Three Directions (ASCII wireframes)

### Direction A — Split-Pane Command Center (rejected)
```text
+-------------------------------------------------------------------+
| [Dex]  [Status: Idle] [Mic] [Kill] [Ctrl+K]                       |
+-------------+------------------------------+----------------------+
| Chat        |  Good morning                | Execution Graph      |
| Voice       |  +---------+ +---------+     |  [Plan] -> [Tool]    |
| Capture     |  | Dictate | | Automate|     |                      |
| Meetings    |  +---------+ +---------+     | Context Inspector    |
| Skills      |                              |  window: Code.exe    |
| Memory      |  [Ask Dex anything...     ]  |                      |
| Agents      |                              | Attention: Normal    |
+-------------+------------------------------+----------------------+
```
**Why rejected:** Looks like a monitoring dashboard, repeats status in three places, keeps developer internals permanently visible, violates the 5-item sidebar limit, and slows down everyday single-command use.

### Direction B — Pure Floating Strip Only (rejected)
```text
             +-----------------------------------------------+
             | ● Ask Dex or hold F8 to dictate...    [F8][↗] |
             +-----------------------------------------------+
```
**Why rejected:** Fast for one-shot commands, but provides no comfortable surface for browsing 7-day history, inspecting long chat responses with code diffs, editing automations, or searching settings with inline validation.

### Direction C — Three-Surface Native Utility (CHOSEN)
```text
1. SUMMON BAR (global shortcut, always-on-top, Esc dismisses)
+-------------------------------------------------------------------+
| > Ask Dex or run an action...                         [F8] [Esc]  |
+-------------------------------------------------------------------+
| ● Working · Open Notepad and paste summary                 [Stop] |
+-------------------------------------------------------------------+
|   Chat: open full thread                                Enter     |
|   Dictate: start or stop (F8)                           F8        |
|   Paste last dictation                                  Ctrl+Sh+V |
|   Capture area                                          Ctrl+Sh+S |
+-------------------------------------------------------------------+

2. MAIN WINDOW (history, automations, settings — max 4+1 sidebar)
+----------------+--------------------------------------------------+
| Dex            |  [● Idle · ready]                        [Stop]  |
|                +--------------------------------------------------+
|  Chat          |                                                  |
|  Automations   |   User: Summarize the build error in cargo.log   |
|  History       |   Dex:  [▸ Read cargo.log · 12 ms]               |
|  Settings      |         Missing spirv-headers in vcpkg...        |
|                |                                                  |
|                |   [Approval] Delete temp/old.log     [Deny][Allow]|
|                |                                                  |
|                +--------------------------------------------------+
|                | [Message Dex...                        ] [F8][>] |
+----------------+--------------------------------------------------+

3. OVERLAY STRIP (non-focus-stealing, taskbar-clear)
+---------------------------------------------------+
| ● Listening · Dictation (toggle)  ▁▃▅▂   [Stop][×] |
+---------------------------------------------------+
```

**Why Direction C wins:**
1. **Matches real frequency of use.** 80% of Dex interactions are quick summons or dictations handled without leaving the current app (Summon Bar + Overlay).
2. **Respects native Windows density.** The Main Window has only **4 primary sidebar items** (`Chat`, `Automations`, `History`, `Settings`), keeping cognitive load flat.
3. **One signature element everywhere.** The **Activity Line** behaves and renders identically across the Summon Bar, Main Window header, and Overlay strip: state dot, single-line summary, current step/elapsed time, `Stop` button, and inline `Allow`/`Deny` when approval is required.
4. **Progressive disclosure without clutter.** Capture & Meetings launch from the Summon Bar and appear inside History. Developer tools (Execution Graph, Context Inspector, Agent Monitor, Attention Diagnostics, System Health, Bridge Tokens) live under one `Developer` group in Settings, off by default.

---

## 3. Visual System (binding tokens)

### Typography
- Sans: `'Segoe UI Variable Text', 'Segoe UI Variable', 'Segoe UI', system-ui, sans-serif`
- Mono (code, paths, shortcuts only): `'Cascadia Code', 'Consolas', ui-monospace, monospace`
- **Four sizes only:**
  - `--text-xs`: `12px` (labels, metadata, timestamps, hints, tool rows)
  - `--text-sm`: `14px` (body, controls, nav, chat prose, setting rows)
  - `--text-lg`: `18px` (section headers, dialog titles)
  - `--text-xl`: `24px` (rare primary page heading only)
- **Two weights only:** `--weight-regular: 400`, `--weight-semibold: 600`.

### Colour (neutral greys + one Windows steel-blue accent)
No indigo, no violet, no gradients, no glows, no hex colors in `.tsx` files.

| Token | Light | Dark | Purpose |
|---|---|---|---|
| `--bg-app` | `#f5f5f5` | `#161616` | Main window canvas |
| `--bg-sidebar` | `#ededed` | `#1b1b1b` | Navigation rail |
| `--bg-surface` | `#ffffff` | `#202020` | Elevated panes, summon bar, overlay |
| `--bg-elevated` | `#f0f0f0` | `#262626` | Secondary button / active row tint |
| `--bg-hover` | `#e6e6e6` | `#2c2c2c` | Hover state |
| `--bg-input` | `#ffffff` | `#191919` | Inputs and composer |
| `--border-subtle` | `#e0e0e0` | `#2f2f2f` | Hairline separators |
| `--border-strong` | `#c7c7c7` | `#404040` | Input/focusable boundaries |
| `--text-primary` | `#1a1a1a` | `#f2f2f2` | Primary content (≥ 12:1) |
| `--text-secondary` | `#4f4f4f` | `#b8b8b8` | Supporting labels (≥ 6.5:1) |
| `--text-muted` | `#666666` | `#949494` | Metadata, hints (≥ 4.5:1) |
| `--accent` | `#0067c0` | `#60a8e6` | Primary action, active focus |
| `--accent-hover` | `#0057a3` | `#79b7eb` | Hover |
| `--accent-fg` | `#ffffff` | `#0e1720` | Text on accent |
| `--state-listening` | `#0067c0` | `#60a8e6` | Active mic / dictation |
| `--state-working` | `#0f7b6c` | `#4cb8a8` | Thinking / acting |
| `--state-approval` | `#9a5b00` | `#e5a93c` | Waiting for user approval |
| `--state-error` | `#b42318` | `#ef7d72` | Failed / blocked |
| `--state-ok` | `#1a7f37` | `#57c074` | Healthy / completed |

### Radii, Spacing, Depth, Motion
- Radii: `--radius-control: 4px`, `--radius-surface: 8px`, `--radius-dot: 9999px` (status dots only — no pill buttons).
- Spacing: strict `4px` grid (`--space-1: 4px` … `--space-8: 32px`). Dense desktop proportions.
- Depth: separate with space and background first, `1px` hairlines second. Shadows **only** on floating windows (Summon bar, Overlay, Dialogs).
- Motion: state-change or user-action only, `<= 160ms` (`--duration-fast: 100ms`, `--duration-normal: 160ms`). Honour `prefers-reduced-motion` and `[data-reduced-motion="true"]`.

### Banned Patterns (enforced in review & tests)
- No "Good morning" hero, centered greeting, or grid of suggestion cards.
- No sparkle or robot icons, gradients, glows, or glass blur (`backdrop-filter`).
- No cards inside cards, no card around every setting, no decorative badges.
- No unprompted suggestion banners.
- No repeated titles (header + body) or explanatory subtitles under every heading.
- No marketing adjectives: *seamless*, *powerful*, *intelligent*, *"Dex is ready to help"*.
- No raw hex colours in `.tsx` files.

---

## 4. Screen Contracts

| Screen | One Job | States required |
|---|---|---|
| **Activity Line & Overlay** | Show what Dex is doing right now and offer Stop or Allow/Deny. | Idle, listening (push-to-talk/toggle), thinking, acting, approval needed, error + retry, long step text (truncated safely). |
| **Summon Bar** | Run a command, search actions, or jump into Chat/Capture/Dictation via keyboard. | Loading, empty (action list with shortcut hints), typing/filtered, active execution (activity line), error, offline model. |
| **Chat** | Converse with Dex, inspect collapsed tool steps, approve exact actions. | Loading, empty (composer pinned at bottom, no hero), streaming, collapsed/expanded tool step, inline approval, error, offline model, very long code/logs. |
| **Dictation** | Capture speech and insert cleaned text into the focused app. | Idle, listening + level, transcribing/cleaning, live partial text, failure + recovery, paste-last picker. |
| **History** | Search and filter conversations, dictations (raw/cleaned), task runs, and meetings. | Loading, empty (one action), filtered-empty, error, offline model (for re-transcribe), long transcript. |
| **Automations** | Manage routines and scheduled tasks in one list. | Loading, empty (one action: New automation), active/paused rows, error, offline model warning, long names/schedules. |
| **Settings** | Configure Dex in flat two-column rows with search and inline validation. | Loading, search filter, validation error, offline model status + fix button, Developer group off by default (Graph, Context, Agents, Attention, Health, Bridge tokens). |
| **Setup** | Verify prerequisites and guide one fix action per step. | Checking, ready, missing model/mic/server with exact error and one fix button. |
| **Capture & Meetings** | Launched from Summon Bar / History (not top-level sidebar). | Disabled unfinished actions state clearly why. |
| **Skills & Memory** | Folded into Settings if useful; empty catalog copy removed. | Empty state with one action or hidden when unused. |
| **Companion Pet** | Optional floating character, off by default, never inside working screens. | Toggle in Settings > General/Developer. |

---

## 5. Copy Rules
- Sentence case everywhere. Plain verbs. Short labels.
- Errors state **what happened** and **what to do** (e.g., `"llama-server is stopped. Start it in Settings > Model."`).
- Empty states offer **one** clear action (e.g., `"No automations yet."` + `New automation`).
- Unexercised live behavior is labeled `CODE COMPLETE, NOT TESTED LIVE`.
