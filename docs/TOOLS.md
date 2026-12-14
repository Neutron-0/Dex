# DEX — Native Tool System & Developer Guide

> **Specification**: Revision 5.0 (Authoritative Hands-Free Zero-Touch Computing Release)  
> **Total Built-in Native Tools**: 49 registered (all listed in §2; README has the full ID mapping)
> **Tool Interface**: Asynchronous `Tool` Trait (`id`, `name`, `description`, `category`, `input_schema`, `requires_approval`, `execute`)  

---

## 1. Native Tool Execution & Human-in-the-Loop Approval Decision Tree

```mermaid
flowchart TD
    Start["Planner Emits Step with tool_name & tool_args"] --> CheckRegistry{"Is Tool Registered in ToolRegistry?"}
    
    CheckRegistry -->|No| ToolNotFound["Fail Step: Unknown Tool Error"]
    CheckRegistry -->|Yes| QueryApproval{"Does Tool Require Approval? (requires_approval(args))"}

    QueryApproval -->|Yes: Sensitive Action| GateApproval["Emit StepWaitingApproval -> Render Approval Modal in Chat"]
    QueryApproval -->|No: Read-Only / Safe| ExecuteDirect["Invoke Tool Asynchronously (tool.execute(args).await)"]

    GateApproval --> UserDecision{"User Approves via UI / Voice?"}
    UserDecision -->|Approved| ExecuteDirect
    UserDecision -->|Rejected / Cancelled| StepCancelled["Fail Step: Action Rejected by User"]

    ExecuteDirect --> ExecResult{"Execution Result?"}
    ExecResult -->|Ok(ToolOutput)| StepSuccess["Emit ToolCompleted -> Update Graph Node to Green"]
    ExecResult -->|Err(ToolError)| StepFailed["Emit ToolFailed -> Trigger ReAct Replanner"]
```

---

## 2. Native Tools Catalog (core automation set)

| Tool ID | Category | Requires Approval | Description |
|---|---|---|---|
| `get_system_stats` | System | No | Queries Win32 kernel metrics for CPU, RAM, and battery state. |
| `list_windows` | Windows | No | Enumerates all visible desktop top-level application windows. |
| `focus_window` | Windows | No | Brings an application window to the foreground by title or process ID, and binds synthetic keyboard input to it. |
| `wait_for_window` | Windows | No | Polls (read-only) until a window matching a title/process/alias appears, bounded by `timeout_ms`; use it between `launch_app` and focus/type instead of racing the launch. |
| `wait_for_screen_change` | Screen | No | Polls a coarse luminance fingerprint of the desktop (96x54 grid, no PNG encode) until it settles (`mode: settle`, default) or visibly changes (`mode: change`), bounded by `timeout_ms`. Replaces fixed sleeps after clicks/launches; a single caret/cursor cell is ignored. |
| `type_text` | System | Yes | Types simulated Unicode text into the active foreground window; optional `expected_app` guard refuses when that app/window is not foreground. |
| `get_active_context` | System | No | Returns the active foreground window, application name, and title (privacy-gated; no Git data). |
| `execute_terminal_command` | System | Yes | Runs single-shot shell commands and captures exit codes and stdout. |
| `snap_window` | Windows | No | Snaps the active (foreground) window to left, right, top, bottom, maximize, minimize, or restore. |
| `control_hardware_setting` | Windows | Yes | Adjusts system volume (up/down/mute) and media playback (play-pause/next/previous). |
| `terminal_create_session` | System | Yes | Spawns a persistent interactive ConPTY shell session (PowerShell, Cmd, Bash). |
| `terminal_send_input` | System | Yes | Sends interactive input and commands to a running terminal session. |
| `terminal_read_output` | System | Yes | Reads recent scrollback lines with ANSI stripping from terminal session. |
| `terminal_close_session` | System | Yes | Closes and cleans up an interactive ConPTY terminal session. |
| `take_screenshot` | Screen | No | Captures a high-resolution PNG screen buffer of the desktop. |
| `take_region_screenshot` | Screen | No | Captures one virtual-screen region (`x/y/width/height`, negative origins allowed, 64M-pixel cap). Privacy-gated like `take_screenshot`; prefer it when only one window matters. |
| `show_som_numbers` | Screen | No | Generates sequential Set-of-Mark numbered badges across all UI elements. |
| `click_som_number` | Screen | Yes | Clicks a specific Set-of-Mark numbered badge with DPI-normalized coordinates. A badge click is the same physical click as `computer` left_click, so it always needs approval. |
| `find_ui_element` | Screen | No | Searches Windows UI Automation accessibility tree by name or class name. |
| `ui_automation_actuator`| Screen | Yes | Directly triggers UIA patterns (Invoke, Toggle, Value, Selection). |
| `dump_window_accessibility_tree` | Screen | No | Dumps full hierarchical accessibility tree for the active window. |
| `vlm_visual_ground` | Screen | No | Locates visual UI targets via natural language using Dual-Path VLM perception. |
| `vlm_describe_screen` | Screen | No | Generates high-level visual description and action inventory of current screen. |
| `browser_dom_inspect` | Web | No | Inspects DOM tree and accessibility nodes of active browser tab via Native Messaging. |
| `browser_actuate` | Web | Only for scroll | Performs click, type, scroll, navigate, and JavaScript evaluation in browser. Click, type, navigate and arbitrary JS (`action_type: evaluate`) can submit or exfiltrate data, so they always need approval; scrolling stays autonomous. |
| `browser_tabs` | Web | Only for `close` | Lists open browser tabs, opens new tabs, switches tabs, or closes tabs. Closing can discard unsaved form state, so it is Tier 3. |
| `read_file` | Files | Outside workspace | Reads text contents of a file on the local filesystem. Autonomous inside the authorized workspace; reads anywhere else (SSH keys, browser profiles, other users' projects) need explicit approval because a prompt-injected goal could exfiltrate them. |
| `write_file` | Files | Yes | Safely writes text content to a destination file on disk. |
| `list_directory` | Files | Outside workspace | Lists files, directories, and sizes in a target path (2 000 entries returned, 50 000 scanned). Autonomous inside the authorized workspace; listing another project's tree needs approval because directory metadata is still an exfiltration channel. |
| `search_files` | Files | Outside workspace | Recursively searches directory trees for regex or glob patterns (20 000 directories visited, canonical root only — symlinks/junctions cannot escape it). Autonomous inside the authorized workspace; anything else needs approval. |
| `code_edit` | Files | Yes | Replaces exact code targets with unique-match collision guards. |
| `apply_patch` | Files | Yes | Appends, prepends, or replaces content blocks in files. |
| `git_status` | Files | Outside workspace | Inspects Git status, modified files, staged files, and branch name. Autonomous for the authorized workspace's repository; another repository needs approval. |
| `voice_text_edit` | Voice | No | Voice-driven text manipulation: delete lines, replace text, indent, transform case. |
| `web_search` | Web | No | Performs real-time web searches via DuckDuckGo API. |
| `fetch_url` | Web | No | Fetches remote web pages and converts HTML to clean Markdown. SSRF-hardened: WHATWG-normalized host checks (encoded IPs, userinfo tricks), DNS resolution must not land in private/link-local/CGNAT ranges, redirects are re-validated per hop (max 5), body capped at 2 MB. Loopback stays allowed for local dev servers. |
| `remember` | Memory | No | Stores a semantic key-value fact into SQLite memory store. |
| `recall` | Memory | No | Retrieves stored facts from semantic memory by key. |
| `list_memories` | Memory | No | Lists all semantic memories recorded across sessions. |
| `launch_app` | Windows | Only for shell/protocol targets | Launches a Windows application by alias or executable name. Friendly aliases are reversible (Tier 1); explicit paths, protocol handlers and shell/interpreter names are arbitrary code execution (Tier 3) and always need approval. |
| `send_hotkey` | System | Yes | Sends a keyboard shortcut combination (modifier + key). Tier 3: always needs approval. |
| `scroll_mouse` | System | No | Scrolls the mouse wheel by a signed number of lines (Tier 1). |
| `multi_app_orchestrator` | System | Yes | Coordinates multi-app workflows (switch app, copy/paste selection, browser tab handoff). Tier 3. |
| `computer_use` | Screen | Policy (Tier 3 primitives always) | Desktop Computer-Use alias. Observation primitives run autonomously; typing, hotkeys, arbitrary app launches and clicks on destructive targets are Tier 3 and always need approval. |
| `computer` | Screen | Only for observation actions | Direct desktop CUA: screenshot and wait are observation; clicks, typing, key presses, drags and scrolling require approval. |
| `coding_agent` | Files | Yes | Prepares Git worktrees, reports status, spawns a background coding worker and cleans worktrees. Spawning a worker or deleting a worktree always needs approval. |
| `deep_research` | Web | Yes | Runs a multi-source web research task (Tier 3). |
| `execute_skill` | Skills | Yes | Executes a registered native script skill (Tier 3). |
| `self_engineer_skill` | Skills | Yes | Synthesizes, test-runs and registers a new script skill (Tier 3). |

The table above is the complete catalog: all 49 registered tools, with the approval behavior each one enforces.

---

## 2b. Keyboard Focus Binding (focus-drift guard)

Keyboard primitives have no target argument on Win32: `type_text`, `send_hotkey`
and paste go to whatever the OS reports as the foreground window. Focus theft
(a toast notification, the user clicking away, Dex's own window) therefore used
to redirect input silently.

- `focus_window` / `switch_window` record the window that actually became
  foreground (`hwnd` + process name). `ComputerUseEngine` refuses subsequent
  keyboard primitives when the foreground window no longer matches, returning
  an error that names both windows so the agent re-focuses instead of typing
  into the wrong app.
- HWND reuse is covered: a recycled handle belonging to another process fails
  the process-name check.
- `open_app` clears the binding (launch-time foreground ownership is not
  deterministically observable), so a later `focus_window` re-establishes it.
- Tool-level opt-in: `type_text` and `send_hotkey` accept
  `expected_app` (app name, `.exe` optional, or window title substring) and
  fail closed on mismatch. An empty guard is rejected rather than treated as
  "match anything".

### Sensitive-path policy (file tools)

`read_file`, `write_file`, `code_edit` and `apply_patch` all refuse paths that
name credential material: `bridge.token`, `bridge.goal.token`,
`bridge.read.token`, `dex.db`, `id_rsa`/`id_ed25519`/`id_ecdsa`/`id_dsa`,
`*.pem`/`*.key`/`*.pfx`/`*.p12`/`*.keystore`, browser `Login Data`/`Cookies`/
`Credentials`, and the `.ssh`, `.aws`, `.gnupg`, `.azure` and
`.config\gcloud` directories. Reading a key is one leak; overwriting it (or
Dex's own database) is just as destructive, so the write and edit paths
enforce the same list.

The check is deliberately harder to bypass than a name comparison:

- Windows strips trailing dots and spaces from a file name, so
  `bridge.token.` and `bridge.token ` are refused too.
- NTFS alternate data streams (`bridge.token::$DATA`, `file.txt:stream`) are
  rejected outright — Windows opens the default stream through them.
- The path is canonicalized and re-checked, so symlinks, junctions and 8.3
  short names that resolve to a protected file are caught.
- Reads and writes use the resolved path, so the object the policy inspected
  is the object that is actually opened.

---

## 2c. Cooperative Cancellation (Stop/Esc mid-dispatch)

`cancel_execution` now trips a per-execution `CancellationToken` before the
status flip. The token is bound to the spawned run task (`crate::cancel::scope`),
so *nested tool code* can observe it without changing the `Tool::execute`
signature:

- `win32::type_text` and the `computer` tool's typing loop abort between
  keystrokes with `Typing cancelled by user after N/M units` (partial input is
  reported, not hidden).
- `ComputerUseEngine` aborts its retry loop and post-action verification polls,
  and `WaitForState` aborts its polling loop.
- Tokens are removed when the run task exits, so repeated runs cannot see a
  stale cancelled flag. Outside an execution task (local bridge, voice skill)
  `cancel::check()` is a no-op.

---

## 2d. Persisted Autonomy Ceiling

Settings → **Autonomy Ceiling** stores `max_autonomous_tier` (`tier0` |
`tier1` | `tier2`) in app settings. On load and on save,
`set_active_max_tier()` updates a process-wide ceiling; dispatch points build
`AutonomyPolicy::current()` instead of the hardcoded default, so a tightened
ceiling applies to the very next tool call — no restart.

- Configurable values stop at Tier 2: `set_active_max_tier` clamps Tier 3/4
  back to Tier 2, so approval/blocking behaviour cannot be configured away.
- Unknown or legacy values fall back to Tier 2 (the previous default).
- The UI states the effect per level: observations only → reversible UI →
  workspace operations.

---

## 2e. Plan-Approval Gate (opt-in)

Settings → **Plan approval gate** (`require_plan_approval`, default off)
makes planned-path runs (offline/no-LLM planner) park **before the first
step** with the full step list (intent + tool per step) in the approval
dialog, instead of executing and only prompting on Tier-3 steps.

- The dialog resolves through the existing approval plumbing with the
  sentinel step id `__plan__`; the decision is stored as
  `Execution.plan_approved: Option<bool>` and captured from settings at
  run start (`plan_gate_required`).
- **Approve** → the run proceeds (per-step Tier-3 approvals still apply).
- **Reject / 300s timeout** → the execution **fails before any step
  runs**; rejection never degrades into "skip the first step".
- Dry runs are exempt (the preview is the decision surface). The ReAct
  loop has no upfront plan, so there the gate instead forces approval on
  the **first tool call** of the run (via the normal per-step parking);
  subsequent calls use the regular autonomy tiers.

---

## 3. How to Create a New Native Tool (Step-by-Step)

```mermaid
sequenceDiagram
    autonumber
    participant Dev as Developer
    participant ToolFile as src-tauri/src/tools/custom.rs
    participant Registry as src-tauri/src/tools/mod.rs
    participant Planner as ReAct Planner

    Dev->>ToolFile: 1. Define Struct & Implement async Tool trait
    Dev->>ToolFile: 2. Implement id(), name(), description(), input_schema()
    Dev->>ToolFile: 3. Define requires_approval(args) logic
    Dev->>ToolFile: 4. Implement execute(args).await
    Dev->>Registry: 5. Register in create_default_tool_registry()
    Dev->>Planner: 6. Tool is automatically exposed to LLM & Planner
```
