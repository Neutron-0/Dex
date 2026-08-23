# Contributing to Dex

Thank you for contributing to Dex!

---

## 1. Development Setup

### Prerequisites
* **Windows 10 or 11 (64-bit)**
* **Rust 1.80+** (`rustup default stable`)
* **Node.js 20+** or **22+**
* **Microsoft C++ Build Tools** (Visual Studio MSVC toolchain)

### Setup Steps
1. Clone the repository:
   ```bash
   git clone https://github.com/Neutron-0/Dex.git
   cd Dex
   ```
2. Install frontend dependencies:
   ```bash
   npm install
   ```
3. Launch desktop app in development mode:
   ```bash
   npm run tauri dev
   ```

---

## 2. Core Architectural Rules

When contributing code to Dex, adhere strictly to these rules:

1. **Rust is the Execution Authority**:
   - Never implement execution, planning, or tool dispatch logic inside React components.
   - All state transitions must originate in the Rust `ExecutionRuntime`.
2. **One Execution Engine. Multiple Projections**:
   - Never create a separate execution system for Chat, Graph, or Pet.
   - All UI features must project state from the central `ExecutionEvent` stream.
3. **The Graph is a Projection of Semantics**:
   - Never make the graph canvas the source of truth for execution.
   - React Flow visualizes execution; it does not drive it.
4. **Strong Typing for Events & IPC**:
   - Never use `any` for execution event payloads.
   - Maintain parity between Rust enum definitions in `engine/events.rs` and TypeScript unions in `types/execution.ts`.
5. **No UI Blocking**:
   - All native and asynchronous operations in Rust must run on Tokio async tasks.
   - Never block Tauri command handler threads with synchronous file/network operations.

---

## 3. Running Tests & Quality Checks

Before submitting changes:

```bash
# Run Rust tests
cd src-tauri
cargo test --test engine_tests
cargo check

# Run Frontend build & typecheck
cd ..
npm run build
```

---

## 4. License

By contributing to Dex, you agree that your contributions will be licensed under the project's [MIT License](LICENSE).
