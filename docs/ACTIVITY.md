# DEX — Milestone Activity Timeline & Event Normalization

> **Specification**: Revision 4.0 (Authoritative Release)  
> **Subsystem**: `src-tauri/src/activity/`  
> **Storage**: In-Memory Bounded Timeline (500 items)  

---

## 1. Normalized Activity Bus Topology

```mermaid
flowchart TD
    subgraph SignalSources ["Milestone Signal Sources"]
        ExecEvents["Execution Engine Events (Start, Step, Complete)"]
        AgentLogs["External Agent Signals (Cursor / Claude Code)"]
        VoiceEvents["Voice Assistant & Dictation Milestones"]
        SystemSignals["System & Hardware Telemetry Warnings"]
    end

    subgraph NormalizationPipeline ["Activity Pipeline"]
        Normalizer["ActivityNormalizer (Standardized Milestone Struct)"]
        Deduplicator["ActivityDeduplicator (3000ms Rapid Suppression)"]
        Timeline["Bounded Timeline Store (Capacity: 500)"]
    end

    subgraph Consumers ["Event Consumers"]
        AttentionEngine["Attention Policy Engine (Evaluate Interruption)"]
        ProactiveEngine["Proactive Assistance Engine"]
        TimelineUI["ActivityTimeline.tsx (Reactive User Feed)"]
    end

    ExecEvents --> Normalizer
    AgentLogs --> Normalizer
    VoiceEvents --> Normalizer
    SystemSignals --> Normalizer

    Normalizer --> Deduplicator --> Timeline
    Timeline --> AttentionEngine
    Timeline --> ProactiveEngine
    Timeline --> TimelineUI
```
