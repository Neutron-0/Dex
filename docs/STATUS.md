# DEX — System Capabilities & Verification Status

> See [README.md](../README.md) for setup and commands, [DESIGN.md](DESIGN.md) for the redesign specification, [HEX_PARITY.md](HEX_PARITY.md) for the Hex integration roadmap (M0–M5), [ARCHITECTURE.md](ARCHITECTURE.md) for system topology, [SECURITY.md](../SECURITY.md) for security boundaries, and [PRIVACY.md](PRIVACY.md) for privacy policy enforcement.

**Branch Policy:** One branch and one PR per phase. Merge when `Windows Verification CI` is green, then delete the branch locally and remotely. Never have more than one open PR.
**Verification Label Policy:** Code checked only with builds, mocks, fixtures, and CI is labeled **CODE COMPLETE, NOT TESTED LIVE**. Live mic, screen, desktop, and model runs are excluded.

---

## 0. Redesign Resume Point

- **Baseline tag:** `pre-redesign` (`5f933e1`). All older `pre-*` tags deleted locally and remotely. Only `pre-redesign` and `v0.3.0` retained.
- **PR #10 (`chore/repo-hygiene`):** Open, waiting on GitHub Actions (`52916447589`). `main` (`5f933e1`) CI run `52915626635` in progress.
  - Removed `scripts/doc-builder.cjs`, `docs/BUGS.md`, `docs/UX_REDESIGN.md`, local `dist/`.
  - Merged `docs/SECURITY.md` into root `SECURITY.md` and deleted `docs/SECURITY.md`.
  - Updated `README.md` and `docs/STATUS.md`.
  - Added Cargo (`Swatinem/rust-cache@v2`) and vcpkg (`spirv-headers`) caching in `.github/workflows/windows-ci.yml`.
- **PR #11 (`feat/redesign-tokens-and-shell`):** Updated with unified searchable History (chats, dictations, task runs, meetings + rename/pin/archive/delete), navigation reachability test (`scripts/check-nav-reachability.mjs`), `ActivityLine` hidden when idle, Automations merged into one list with one empty state, and 16 re-captured light/dark state screenshots in `docs/review/` (fixed overlapping `DictationHUD`, violet dots/`"Dex is Ready!"`/low-contrast amber in `OnboardingWizard`, and `Bot` icon in `VoiceView`). **Holding open for user approval before merging; `docs/review/` kept on branch until approved.**
  - Wrote [DESIGN.md](DESIGN.md): product study (Claude/Codex desktop, Raycast, Hex, Wispr Flow, MiniCPM, Windows 11 Settings/PowerToys), 3 ASCII wireframe directions, chosen Direction C, binding visual tokens, banned list, screen contracts, copy rules.
  - Rewrote `src/styles/global.css` & `src/stores/themeStore.ts`: Segoe UI Variable, 4 sizes (`12`/`14`/`18`/`24`), 2 weights (`400`/`600`), neutral greys, Windows steel-blue accent (`blue`/`teal`/`slate` — no indigo/violet), `4px` control / `8px` surface radii, `<=160ms` motion, no glass blur, `forced-colors` focus outline.
  - Updated `src/components/ui/index.tsx`: added `Row`, `List`, `StatusDot`; removed pill buttons and blur.
  - Built signature `src/components/ActivityLine.tsx` shared across Main header (`AppLayout.tsx`), Summon bar (`CommandPalette.tsx`), and Overlay strip (`DictationHUD.tsx`).
  - Redesigned `Sidebar.tsx` (strictly 4 primary items: `Chat`, `Automations`, `History`, `Settings`), `AppLayout.tsx`, `ChatView.tsx` (no greeting hero, no suggestion cards, no pet orb, bottom-pinned composer even when empty, inline approval row with exact action/target), `MessageComposer.tsx`, `TaskDetailsDrawer.tsx`.
  - Updated `SettingsView.tsx`: token-based `blue`/`teal`/`slate` swatches, `Cpu` icon, `Developer` group linking to Graph, Context Inspector, Coding Agents, Attention Diagnostics, Memory, and Skills.
  - Eliminated **all 95 raw hex colors** in `src/**/*.{ts,tsx}` (0 remaining).
  - Eliminated **all `Sparkles` icons, `backdrop-blur`, and banned strings** in `src/` (0 remaining).
  - Verified locally: `npx tsc --noEmit` (0 errors), `npm run build` (clean, 0 dev mocks), `npm test` (24/24 passing).
- **Remaining phases (after PR #10 merges and PR #11 lands):**
  1. Visual polish loop (3+ screenshot rounds at 900×600, 1280×720, 1920×1080, light/dark, 100%/150% DPI).
  2. Split oversized frontend files (`VoiceView.tsx`, `OnboardingWizard.tsx`, `FloatingWidget.tsx`, `SettingsView.tsx`).
  3. Rust module decomposition & error/state-machine review.
  4. Unfinished features audit/completion or explicit UI hiding (Cleanup ONNX inference, Windows OCR, screen recording encode, meeting loopback capture, audio/video decode, Parakeet streaming callbacks).
  5. IPC contract test, frontend lint/a11y checks in CI, final critical diff review & one-page report.

---

## 1. Previous Master Run Summary (`5f933e1`, `CODE COMPLETE, NOT TESTED LIVE`)

- **PR #3 (`ux/assistant-first-redesign`):** Merged (`655857f`).
- **Phase 0 (Code Audit):** Merged (`a337167`).
- **Phase 1 (Setup and wiring):** Merged (`c861fa0`).
- **Phase 2 (Core assistant):** Merged (`5ed2da6`).
- **Phase 3 (Voice and dictation):** Merged (`d14abb0`).
- **Phase 4 (Hex parity):** Merged (`6c3c4cc`).
- **Phase 5 (Simplify):** Merged (`5f933e1`).

---

## 2. Current Automated Verification

- **Frontend (local):** `npx tsc --noEmit` (pass), `npm run build` (pass, 0 dev mocks), `npm test` (24/24 pass).
- **Rust / Windows CI:** Run `52915626635` on `main` (`5f933e1`) in progress; PR #10 run `52916447589` queued.
- **Hardware-Dependent (`UNVERIFIED`):** Live WASAPI microphone capture, live Parakeet Vulkan/CPU latency on RX 6800, live `SendInput` across desktop apps, and live `Holo3.1-4B` GPU inference.
