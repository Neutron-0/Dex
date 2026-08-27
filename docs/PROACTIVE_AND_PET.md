# DEX — Proactive Assistance & Desktop Pet Presence (Phase 10)

> **Specification**: Revision 3.8  
> **Module Location**: `src-tauri/src/proactive/`, `src/features/pet/`, `src/features/proactive/`  
> **Status**: `IMPLEMENTED + VERIFIED`

---

## 1. Proactive Assistant Architecture & Principles

Dex balances ambient awareness and non-intrusive proactive assistance. The system **never** executes destructive or state-changing actions autonomously. Instead, it generates structured `ProactiveSuggestion` objects that require explicit user acceptance.

```
┌────────────────────────────────────────────────────────┐
│             Authoritative Activity Bus                 │
│        (Execution Events, Agent Sessions)              │
└──────────────────────────┬─────────────────────────────┘
                           │
                           ▼
┌────────────────────────────────────────────────────────┐
│                   ProactiveEngine                      │
│  - Timeline Milestone Pattern Matching                 │
│  - Enforced 60s Rule Cooldowns (No Notification Spam)  │
│  - Attention Mode Respect (Suppressed in DND/Silent)   │
│  - Bounded 20-Item Suggestion Queue with TTL Expiry    │
└──────────────────────────┬─────────────────────────────┘
                           │
             ┌─────────────┴─────────────┐
             ▼                           ▼
    [ Proactive Suggestions ]     [ Pet Presence Reaction ]
    (Review Diff, Retry Tool,     (Mood: celebrating, alert,
     Focus Coding Agent)           thinking; Speech Bubble)
             │                           │
             ▼                           ▼
   [ User Click "Accept" ]       [ Living Vector Wisp ]
             │                   (Sidebar / Floating HUD)
             ▼
[ Existing Execution Engine ]
```

---

## 2. Proactive Rules & Cooldown Model

| Rule Identifier | Trigger Milestone | Generated Suggestion | Pet Reaction Mood | Urgency |
|---|---|---|---|---|
| `rule_task_summary` | `ActivityStatus::Completed` | "Review Completed Task": Offers summary/diff of execution | `celebrating` ("Task complete!") | Low |
| `rule_task_error` | `ActivityStatus::Failed` | "Troubleshoot Step Failure": Offers failure diagnosis/retry | `thinking` ("Uh oh, let's fix this.") | Medium |
| `rule_approval_needed` | `ActivityStatus::WaitingApproval` | "Approval Required": Highlights pending approval modal | `alert` ("Action requires approval!") | High |
| `rule_agent_waiting` | Agent `waiting for user` | "Coding Agent Waiting": Prompt to switch to agent terminal | `alert` ("Agent is waiting for you!") | Medium |

- **Enforced Cooldown**: Each rule has a minimum $60$-second cooldown preventing repeated notifications for rapid identical milestones.
- **Attention Mode Respect**: Under `AttentionMode::DoNotDisturb` and `AttentionMode::Silent`, proactive suggestions are completely suppressed.

---

## 3. Desktop Pet Living Presence

- **Mood System**: The Pet Canvas renders reactive expressions:
  - `idle`: Gentle ambient bobbing and glowing halo.
  - `working`: Accelerated oscillation with vibrant violet glow.
  - `celebrating` / `happy`: Joyful arch eyes with warm magenta/pink halo.
  - `thinking`: Slow contemplative oscillation.
  - `alert`: Heightened awareness on approvals or agent stalls.
  - `sleeping`: Soft breathing oscillator with closed eyes.
- **Speech Bubbles**: Direct reactive dialog rendered above the pet avatar in the sidebar and HUD.

---

## 4. Tauri IPC Commands

- `get_proactive_suggestions`: Retrieves active, fresh proactive suggestions.
- `dismiss_suggestion`: Dismisses a suggestion.
- `accept_suggestion`: Accepts a suggestion, removes it from the queue, and returns the suggested goal to be dispatched to the existing Execution Engine.
- `get_pet_state`: Retrieves the current pet mood and speech bubble.
- `set_pet_mood` / `set_pet_speech_bubble`: Explicit manual or programmatic pet state updates.
