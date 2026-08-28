# DEX — External Coding Agent Awareness

> **Specification**: Revision 4.0 (Authoritative Release)  
> **Subsystem**: `src-tauri/src/agents/`  
> **Monitored Agents**: Cursor IDE & Claude Code CLI  

---

## 1. Non-Invasive Agent Observation Pipeline

```mermaid
flowchart TD
    subgraph FilesystemSignals ["1. Local Signal Discovery"]
        CursorLogs["Cursor Workspace Telemetry Logs"]
        ClaudeLogs["Claude Code CLI State Files (~/.claude/)"]
    end

    subgraph ObservationEngine ["2. Non-Invasive Tailer & Resolver"]
        Tailer["LogTailer (Incremental Byte-Offset Reader)"]
        Resolver["AgentStateResolver (Confidence Scoring Algorithm)"]
        SessionStore["AgentSession HashMap (Cursor / Claude Code)"]
    end

    subgraph ActivityBridge ["3. Ambient Activity Normalization"]
        Bus["ActivityBus (Normalized Milestone Distribution)"]
        PetReaction["Null Wisp Reaction (Expressive Empathy)"]
        TimelineUI["Activity Timeline Feed"]
    end

    CursorLogs --> Tailer
    ClaudeLogs --> Tailer
    Tailer --> Resolver --> SessionStore
    SessionStore --> Bus
    Bus --> PetReaction
    Bus --> TimelineUI
```
