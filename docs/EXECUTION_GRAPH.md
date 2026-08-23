# DEX — Visual Execution Graph

## Overview

The **Visual Execution Graph** is a real-time, interactive representation of Dex's internal execution state powered by `@xyflow/react` (React Flow) and `dagre`.

The graph is **not an arbitrary node editor** or a decorative illustration. It is a strict semantic projection of the authoritative Rust Execution Engine.

---

## 1. Graph Semantics vs. Graph Presentation

Dex strictly separates semantic topology from visual presentation:

| Layer | Owner | Responsibilities |
| :--- | :--- | :--- |
| **Semantic Topology** | **Rust Domain / Engine** | Node existence, Step IDs, dependencies, tool names, observations, error states, and plan versions. |
| **Presentation State** | **React / Frontend** | Node $(x, y)$ coordinates, zoom level, viewport panning, selected node highlight, inspector drawer, animations. |

Changing the status of a step from `pending` to `executing` to `success` **never rebuilds the graph model**. It updates only the specific node's data in place.

---

## 2. Node Taxonomy

Dex uses a focused, high-density node vocabulary:

```text
┌─────────────────────────────────────────────────────────────┐
│ [Icon] TOOL_NAME / KIND                           [Status]  │
├─────────────────────────────────────────────────────────────┤
│ Step Intent / Goal description                              │
├─────────────────────────────────────────────────────────────┤
│ Duration: 142ms                                             │
└─────────────────────────────────────────────────────────────┘
```

1. **Input Node (`kind: 'input'`)**: The original user prompt or voice utterance that triggered execution.
2. **Plan Node (`kind: 'plan'`)**: High-level reasoning or intent decomposition step.
3. **Tool Node (`kind: 'tool'`)**: Concrete system capability invoked (e.g. `get_system_stats`, `take_screenshot`, `read_file`).
4. **Observation Node (`kind: 'observation'`)**: Structured data or summary returned by a tool.
5. **Result Node (`kind: 'result'`)**: Final synthesized answer or artifact produced by Dex.
6. **Error Node (`kind: 'error'`)**: Execution failure or diagnostic warning.

---

## 3. Topologies Supported

### Sequential Flow
```text
[Input] ──► [Search Files] ──► [Read File] ──► [Result]
```

### Branching & Parallel Execution
```text
           ┌──► [Tool: Battery Info] ──┐
[Input] ───┤                           ├──► [Synthesize Result]
           └──► [Tool: Memory Stats] ──┘
```

### Dynamic Replanning ($v_1 \rightarrow v_2$)
```text
[Plan v1: Step 1 (Read File)] ──► (File Not Found Error)
                                         │
                                         ▼
                            [Replan Trigger ($v_2$)]
                                         │
                                         ▼
                            [Plan v2: Step 2 (Search Disk)] ──► [Step 3 (Read)]
```

---

## 4. Deterministic Dagre Layout

To prevent chaotic node placement and crossing edge spaghetti, Dex applies a deterministic Dagre layout algorithm (`src/stores/graphStore.ts`):

* **Rank Direction**: Top-to-Bottom (`TB`)
* **Node Separation**: 35px
* **Rank Separation**: 50px
* **Edge Routing**: SmoothStep curved bezels with animated dashed lines for active steps.

---

## 5. Step Inspector Drawer

Clicking on any node opens the slide-out **Inspector Drawer** (`src/features/graph/InspectorDrawer.tsx`), displaying:
* Step status & execution latency
* Exact agent thought process
* Tool arguments in formatted JSON
* Raw observation output and payload references
