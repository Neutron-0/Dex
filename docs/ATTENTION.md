# DEX — Attention Subsystem (Phase 5)

> **Module Location**: `src-tauri/src/attention/`
> **Authoritative Specification**: Revision 3.8

---

## 1. Attention Policy & User Modes

`AttentionPolicy` evaluates normalized activities against the active `AttentionMode` and category cooldowns to decide the appropriate level of interruption:

$$\text{ActivityItem} \longrightarrow \text{AttentionPolicy} \longrightarrow \text{AttentionDecision} + \text{DecisionExplanation}$$

### Attention Modes

| Mode | Allowed Interruption Level | Behavior |
|---|---|---|
| **Normal** | Adaptive Notifications + Cooldowns | Info $\rightarrow$ Timeline; Milestone $\rightarrow$ Pet reaction; Completed $\rightarrow$ Speech bubble; Failed $\rightarrow$ Notification; Approval $\rightarrow$ Modal + Banner. |
| **Focused** | High-Priority Milestones Only | Info/Progress $\rightarrow$ Timeline; Completed $\rightarrow$ Subtle pet reaction; Errors/Approvals $\rightarrow$ Notification. |
| **Silent** | Visual Projections Only | Suppresses audio and banners; Pet reacts to approval requests only. |
| **Do Not Disturb (DND)** | Critical Alarms Only | Complete ambient silence; Critical alarms only. |

---

## 2. Notification Cooldowns & Over-Notification Prevention

- **Per-Category Cooldown Window**: 5000 ms default.
- **Downgrade Path**: Repeated failure or completion events within the cooldown window are automatically downgraded:
  $$\text{Notification} \longrightarrow \text{Pet Reaction / Speech Bubble} \longrightarrow \text{Timeline Only}$$

---

## 3. Approval Security Override (Non-Bypassable)

> [!IMPORTANT]
> **Attention MUST NOT control security.**

- When an execution step requires user approval, the **Execution Engine pauses authoritatively**.
- `AttentionMode::Silent` or `DoNotDisturb` silences system notification sounds/banners, but **NEVER allows execution to bypass human authorization**.
- Approval resolution remains strictly authoritative on the `ExecutionRuntime` and `ApprovalController`.

---

## 4. Developer Diagnostics (`src-tauri/src/attention/diagnostics.rs`)

Developer telemetry tracking:
- `total_activities_processed`
- `total_notifications_suppressed`
- `recent_decisions` log with reason, timestamp, and mode applied.
- Secret redaction and privacy compliance enforced.
