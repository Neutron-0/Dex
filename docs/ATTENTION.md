# DEX — Attention Policy & Interruption Management

> **Specification**: Revision 4.0 (Authoritative Release)  
> **Subsystem**: `src-tauri/src/attention/`  
> **Modes**: `Normal`, `Focused`, `Silent`, `DoNotDisturb`  

---

## 1. Attention Policy State Machine & Interruption Rules

```mermaid
stateDiagram-v2
    [*] --> Normal

    Normal --> Focused : User Enters Deep Work / High Activity
    Focused --> DoNotDisturb : User Sets DND / Screen Sharing
    DoNotDisturb --> Silent : Timer / Cooldown Expired
    Silent --> Normal : Manual Reset / Idle State

    state Normal {
        [*] --> DeliverAllNotifications
        DeliverAllNotifications : Allow System, Agent, and Execution Alerts
    }

    state Focused {
        [*] --> FilterLowPriority
        FilterLowPriority : Suppress Info-level events; Allow Errors & Warnings
    }

    state DoNotDisturb {
        [*] --> SuppressAllExceptSecurity
        SuppressAllExceptSecurity : Block all alerts; Log to Timeline Only; Allow Security Approvals
    }

    state Silent {
        [*] --> VisualOnly
        VisualOnly : Update Speech Bubble & Timeline with Zero Audio Alerts
    }
```

---

## 2. Wire Format (`AttentionDecision`)

`AttentionDecision` is serialized **internally tagged** with `type` so the
Rust enum and the TypeScript union in `src/types/attention.ts` share exactly
one shape:

```json
{ "type": "PetReaction", "expression": "happy" }
{ "type": "SpeechBubble", "text": "Task completed" }
{ "type": "NoAction" }
```

| Variant | Payload fields |
|---------|----------------|
| `NoAction` / `ActivityOnly` | none |
| `PetReaction` | `expression` |
| `SpeechBubble` | `text` |
| `Notification` / `UrgentNotification` | `title`, `message` |
| `Sound` | `sound_id` |

> The previous externally tagged, snake_case encoding produced
> `{"pet_reaction": {...}}` and the bare string `"no_action"`, so
> `chosen_action.type` was always `undefined` in the diagnostics view.
> A Rust unit test (`attention::types::tests`) locks the shape in place.

`get_attention_diagnostics` returns a `DiagnosticSnapshot`:

```json
{
  "current_state": "idle",
  "current_mode": "normal",
  "total_activities_processed": 24,
  "total_notifications_suppressed": 6,
  "recent_decisions": [
    {
      "activity_id": "act_1",
      "chosen_action": { "type": "SpeechBubble", "text": "Task completed" },
      "reason": "Task completed; ambient speech bubble",
      "mode_applied": "normal",
      "cooldown_active": false,
      "timestamp_ms": 1765689600000
    }
  ]
}
```
