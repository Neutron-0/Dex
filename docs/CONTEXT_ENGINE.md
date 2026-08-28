# DEX — Context Engine & Personalization Architecture

> **Specification**: Revision 4.0 (Authoritative Release)  
> **Subsystems**: `src-tauri/src/context/`, `src-tauri/src/personalization/`  

---

## 1. Context Collection & TTL Cache Lifecycle

```mermaid
sequenceDiagram
    autonumber
    participant Requestor as Execution Planner / Voice Engine
    participant Engine as ContextEngine
    participant Collector as Win32ContextCollector
    participant Win32 as Win32 (GetForegroundWindow / GetWindowText)
    participant Git as Git CLI / Repo Inspector

    Requestor->>Engine: get_snapshot()
    alt Snapshot in Cache (< 5000ms old)
        Engine-->>Requestor: Return Cached ContextSnapshot (Instant 0ms)
    else Cache Expired or Invalidated
        Engine->>Collector: collect_fresh()
        Collector->>Win32: Query Foreground Window Title & Process Name
        Win32-->>Collector: WindowInfo (Title: "runtime.rs - Dex - VS Code", Process: "Code.exe")
        Collector->>Git: Inspect Active Directory (.git / HEAD)
        Git-->>Collector: GitInfo (Branch: "main", Repo: "Dex")
        Collector-->>Engine: Fresh ContextSnapshot
        Engine->>Engine: Update Cache with 5000ms TTL
        Engine-->>Requestor: Return Fresh ContextSnapshot
    end
```
