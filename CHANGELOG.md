# Changelog

All notable changes to Dex are recorded here.

## [0.2.0] — 2026-08-23

### Major — Complete Architecture Transformation
* **Migrated Framework**: Transformed application from legacy Rust/egui into a modern **Tauri 2.0 + React 19 + TypeScript + Vite** desktop architecture.
* **Authoritative Rust Execution Engine**: Centralized multi-step ReAct planning, step execution, and state machine transitions in Rust (`src-tauri/src/engine/`).
* **Visual Execution Graph**: Added real-time interactive execution graph using `@xyflow/react` (React Flow) with deterministic Dagre DAG layout and step inspector drawer.
* **Unified Tool Registry**: Standardized native capabilities into an async `Tool` trait with JSON Schema generation, category tagging, and security approval gates.
* **Strongly Typed Event Stream**: Replaced ad-hoc communication with a strongly typed discriminated union event bus over Tauri IPC (`execution:event`).
* **Synchronized Projections**: Chat transcripts, visual graph nodes, and pet character states are now reactive projections of the single authoritative Rust execution runtime.
* **HTML5 Canvas Null Wisp Renderer**: Recreated the Null Wisp living vector animation in React/TypeScript with state-driven moods.

---

## [0.1.3] — 2026-08-11

### Changed — Repository publish
- Published the project to GitHub as a private repository (Neutron-0/Dex).
- `refrences/` (vendored third-party design reference material) is now **excluded from the repository** via `.gitignore`.
- Documentation reworked for a professional presentation.

## [0.1.2] — 2026-08-11

### Changed — Null Wisp pet + purple theme
- Vector recreation of the Null Wisp character with violet flame silhouette and glowing lavender-white eyes.
- State-driven animations and expressions.

## [0.1.0] — 2026-08-11

### Added — Initial Prototype
- Native Win32 desktop pet prototype in Rust/egui.
- Win32 system controls, SAPI TTS, and Vosk speech-to-text.
