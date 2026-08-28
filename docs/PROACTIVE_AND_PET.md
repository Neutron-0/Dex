# DEX — Proactive Assistance & Pet Presence Architecture

> **Specification**: Revision 4.0 (Authoritative Release)  
> **Subsystem**: `src-tauri/src/proactive/`, `src/features/pet/`  

---

## 1. Proactive Suggestion & Pet Mood State Machine

```mermaid
stateDiagram-v2
    [*] --> Idle

    state "Living Null Wisp Mood States" as PetMoods {
        Idle --> Thinking : Goal Received / Planning
        Thinking --> Working : Step Executing / Tools Active
        Working --> Happy : Execution Completed Successfully
        Working --> ErrorMood : Step Failed / Unrecoverable Error
        Working --> WaitingApproval : Sensitive Step Blocked
        ErrorMood --> Idle : 5s Timeout
        Happy --> Idle : 5s Timeout
        WaitingApproval --> Working : User Approved
    }

    state "Proactive Suggestion Engine" as Suggestions {
        ActivityEventReceived --> CheckCooldown : Evaluate 60s Rule Cooldown
        CheckCooldown --> GenerateSuggestion : Cooldown Elapsed
        CheckCooldown --> SuppressSuggestion : Within Cooldown Window
        GenerateSuggestion --> PublishFeed : Emit proactive:suggestions
        PublishFeed --> UserAccept : User Accepts Suggestion
        UserAccept --> TriggerExecution : Dispatch Goal to Engine
    }
```
