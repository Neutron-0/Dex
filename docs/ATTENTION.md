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
