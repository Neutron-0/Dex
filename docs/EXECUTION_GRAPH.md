# DEX — Visual Execution Graph Specification

> **Specification**: Revision 4.0 (Authoritative Release)  
> **Component**: `src/features/graph/ExecutionGraph.tsx`  
> **Framework**: @xyflow/react (React Flow v12) + Dagre Layout Engine  

---

## 1. Graph State Synchronization & Node Topology

```mermaid
flowchart TD
    subgraph RustEngine ["Rust Execution Engine"]
        PlanCreated["PlanCreated Event (Plan v1)"]
        StepStatusEvent["StepStarted / ToolCompleted / StepFailed"]
        PlanUpdated["PlanUpdated Event (Plan v2+)"]
    end

    subgraph GraphStore ["useGraphStore (src/stores/graphStore.ts)"]
        TransformNodes["Transform Steps -> React Flow Nodes"]
        TransformEdges["Transform Dependencies -> React Flow Edges"]
        ComputeDagre["Compute Dagre Top-to-Bottom Hierarchical Layout"]
        UpdateNodeData["Update Node Status Payload In-Place"]
    end

    subgraph VisualCanvas ["React Flow Canvas (@xyflow/react)"]
        NodePending["Pending Node (Slate / Gray Border)"]
        NodeActive["Executing Node (Blue Glow + Spinner)"]
        NodeSuccess["Success Node (Emerald Glow + Output Payload)"]
        NodeFailed["Failed Node (Rose Glow + Error Badge)"]
        NodeApproval["Waiting Approval Node (Amber Pulse + Gate Badge)"]
    end

    PlanCreated --> TransformNodes --> ComputeDagre --> VisualCanvas
    PlanUpdated --> TransformNodes --> ComputeDagre --> VisualCanvas
```
