# DEX — Frontend Architecture & State Projections

> **Framework**: React 19, TypeScript 5.7, Vite 6  
> **State Management**: Zustand 5  
> **Graph Visualization**: @xyflow/react (React Flow v12) + Dagre Layout  
> **Styling**: Tailwind CSS v4 (Obsidian Glassmorphism)  

---

## 1. Store Topology & Central Event Demuxing

The frontend maintains high-performance $60	ext{ fps}$ interactivity by using an **event demuxing architecture**. The authoritative event stream (`execution:event`) is consumed by root listeners in `App.tsx` and partitioned into four decoupled Zustand stores.

```mermaid
flowchart TD
    subgraph TauriIPC ["Tauri v2 Native Event Ingestion"]
        ExecStream["execution:event (Discriminated Union)"]
        VoiceStream["voice:event (Waveform & Transcripts)"]
        ActivityStream["activity:event (Milestones)"]
        SuggestStream["proactive:suggestions (Suggestions)"]
        PetStream["pet:state (Mood & Bubble)"]
    end

    subgraph AppRootDemux ["App.tsx Root Demuxer"]
        Demux["Demuxer Function"]
    end

    subgraph ZustandStores ["Decoupled Reactive Stores (src/stores/)"]
        ExecStore["useExecutionStore
- activeExecution
- executionHistory
- approvalModals"]
        ChatStore["useChatStore
- transcriptMessages
- stepCards
- thinkingDeltas"]
        GraphStore["useGraphStore
- nodes & edges
- dagrePositions
- inspectorDrawer"]
        PetStore["usePetStore
- mood ('idle'|'happy'|'working'|'error')
- speechBubble
- animationScale"]
        VoiceStore["useVoiceStore
- sessionState
- liveWaveform
- dictationHUD"]
        ProactiveStore["useProactiveStore
- suggestions
- dismissHandler"]
    end

    subgraph ReactViews ["React 19 View Components (src/features/)"]
        ChatView["ChatView (Step Accordions)"]
        GraphView["ExecutionGraph (Interactive Canvas)"]
        PetCanvas["PetCanvas (HTML5 Vector Wisp)"]
        DictationHUD["DictationHUD (Always-Visible HUD)"]
        TimelineView["ActivityTimeline (Milestone Feed)"]
    end

    ExecStream --> Demux
    VoiceStream --> VoiceStore
    ActivityStream --> ProactiveStore
    SuggestStream --> ProactiveStore
    PetStream --> PetStore

    Demux --> ExecStore
    Demux --> ChatStore
    Demux --> GraphStore
    Demux --> PetStore

    ChatStore --> ChatView
    GraphStore --> GraphView
    PetStore --> PetCanvas
    VoiceStore --> DictationHUD
    ProactiveStore --> TimelineView
```

---

## 2. React 19 Component Hierarchy

```mermaid
graph TD
    App["App.tsx (Root Component & Global Hotkey Listener)"]
    App --> ErrorBoundary["ErrorBoundary.tsx (Graceful Crash Recovery)"]
    ErrorBoundary --> AppLayout["AppLayout.tsx (Master Layout)"]

    AppLayout --> Sidebar["Sidebar.tsx (Navigation & Pet Character Card)"]
    AppLayout --> MainContent["Main Content Router (Tabs)"]

    MainContent --> ChatTab["Chat & Execution View (Split Panel)"]
    MainContent --> GraphTab["Full Canvas Graph View"]
    MainContent --> ActivityTab["ActivityTimeline.tsx"]
    MainContent --> MemoryTab["MemoryView.tsx (SQLite Memory Explorer)"]
    MainContent --> ModelsTab["ModelManagerView.tsx (Download Manager)"]
    MainContent --> DiagTab["AttentionDiagnosticsView.tsx"]
    MainContent --> SettingsTab["SettingsView.tsx"]

    ChatTab --> ChatView["ChatView.tsx"]
    ChatTab --> InlineGraph["ExecutionGraph.tsx"]

    App --> DictationHUD["DictationHUD.tsx (Floating Audio Indicator)"]
    App --> OnboardingModal["OnboardingWizard.tsx (First-Run Setup)"]
```

---

## 3. React Flow Dynamic Dagre Layout Computation

When a new plan is received or replanned, `graphStore` computes hierarchical Directed Acyclic Graph (DAG) coordinates using Dagre:

```mermaid
sequenceDiagram
    autonumber
    participant Event as ExecutionEvent (PlanCreated / PlanUpdated)
    participant Store as useGraphStore
    participant Dagre as Dagre Graph Engine
    participant ReactFlow as @xyflow/react Canvas

    Event->>Store: processEvent(PlanCreated { plan })
    Store->>Store: Transform PlanSteps into React Flow Nodes
    Store->>Store: Transform Dependencies into React Flow Edges
    Store->>Dagre: Set Nodes, Edges, RankDir ('TB'), NodeSep (60), RankSep (70)
    Dagre->>Dagre: dagre.layout(g)
    Dagre-->>Store: Node X & Y Pixel Coordinates
    Store->>ReactFlow: setNodes(layoutedNodes), setEdges(layoutedEdges)
    ReactFlow-->>ReactFlow: Animate Nodes to New Coordinates (Smooth Transitions)
```
