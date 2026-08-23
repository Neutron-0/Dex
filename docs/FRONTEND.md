# DEX — Frontend Architecture & State Projections

## Overview

The Dex frontend is a modern web application built with **React 19**, **TypeScript 5.7**, **Vite 6**, and **Tailwind CSS v4**. It runs inside Tauri's native WebView2 container on Windows.

The frontend does not contain execution logic; it serves as a **reactive projection layer** that visualizes authoritative state emitted from the Rust backend.

---

## 1. Directory Structure

```text
src/
├── types/
│   ├── execution.ts        # Canonical domain models & discriminated event union
│   └── settings.ts         # Configuration & telemetry interfaces
├── services/
│   └── tauri.ts            # Typed IPC invocations & event listener bridge
├── stores/
│   ├── executionStore.ts   # Authoritative execution cache
│   ├── chatStore.ts        # Chat transcript, message cards & approval modals
│   ├── graphStore.ts       # React Flow nodes, Dagre layout & Inspector state
│   └── petStore.ts         # Null Wisp mood, scale & animation parameters
├── features/
│   ├── chat/               # ChatView, StepCard, ApprovalModal
│   ├── graph/              # ExecutionGraph, ExecutionNode, InspectorDrawer
│   ├── pet/                # PetCanvas (HTML5 Canvas vector renderer)
│   ├── memory/             # MemoryView (Semantic memory explorer)
│   └── settings/           # SettingsView (AI provider configuration)
├── layout/
│   ├── AppLayout.tsx       # Master Split View (Chat + Graph)
│   └── Sidebar.tsx         # Navigation & Living Character Card
├── styles/
│   └── global.css          # Tailwind base & custom scrollbar / graph styles
├── App.tsx                 # Root component & central event demux
└── main.tsx                # React DOM entrypoint
```

---

## 2. Zustand Store Separation

To maintain 60fps performance and prevent unnecessary re-renders during high-frequency execution:

```text
               Central Event Stream (`execution:event`)
                                  │
          ┌───────────────────────┼───────────────────────┐
          ▼                       ▼                       ▼
   `useExecutionStore`       `useChatStore`          `useGraphStore`
  (Lifecycle & Steps)     (Transcript & Cards)      (Nodes & Dagre)
```

1. **`useExecutionStore`**: Tracks `currentExecution`, active step ID, and run status.
2. **`useChatStore`**: Maintains message history, autonomous step accordions, and human-in-the-loop approval dialogs.
3. **`useGraphStore`**: Manages React Flow nodes, layout positions, edge connections, and Inspector drawer state.
4. **`usePetStore`**: Drives vector character moods (`Idle`, `Thinking`, `Working`, `Happy`, `Annoyed`, `Error`).

---

## 3. Performance & Memoization Rules

* **Custom Nodes are Memoized**: `ExecutionNode` wraps its render function in `React.memo` to prevent re-rendering unaffected nodes when another node updates.
* **Separation of Presentation**: Node coordinates are computed deterministically via Dagre and cached. Status changes update only the node's `data` payload in place.
