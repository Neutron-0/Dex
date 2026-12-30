# Dex Continuous Visual Quality Log

Process: **Observe → Criticize → Prioritize → Improve → Verify → Compare → Repeat**

---

## Baseline Assessment (2026-12-30)

- **Evidence:** `docs/design/visual-reviews/baseline/` (19 screenshots across 1280×720, 1440×900, 1920×1080, 900×720, Dark & Light themes, Command Palette, Floating Companion, and Onboarding).
- **Independent 4-Role Review:** Principal Product Designer (A), Desktop UX Specialist (B), Senior Visual Designer (C), and Accessibility & Windows Specialist (D).
- **Baseline Score:** **2.75 / 5.0** (`docs/design/SCREEN_SCORECARD.md`).

---

## Round 1 — Theme Parity, WCAG Contrast, Header/HUD Cleanup & Proactive Restraint

- **Screens Reviewed:** Assistant Home (Dark & Light), Conversation, Settings (Appearance & Privacy), Narrow 900×720.
- **Main Weaknesses Identified:**
  - Hardcoded dark hex colors in `ProactiveSuggestionsFeed`, `OnboardingWizard`, all 7 Settings sub-sections, `SkillsView`, `HistoryView`, and `FloatingWidget` broke Light theme.
  - Stale `"Task completed"` badge leaked across unrelated tabs; permanent `(!) Stop` and active-styled `Wake word ready` added idle visual noise.
  - `DictationHUD` overlapped bottom starter cards and Settings controls; `--text-muted` and `--accent-dark` failed WCAG AA 4.5:1.
- **Changes Made:**
  - Converted all legacy dark-only hex surfaces in Settings sub-sections, `ProactiveSuggestionsFeed`, `OnboardingWizard`, `SkillsView`, and `HistoryView` to semantic CSS variables.
  - Raised `--text-muted` (dark `#9399ad`, light `#565d6e`) and `--accent-dark` (`#6d5ce8`) to ≥4.5:1 WCAG AA; added `@media (forced-colors: active)` focus outlines.
  - Scoped `ProactiveSuggestionsFeed` to Assistant Home only with plain-English copy and a single dismiss button; removed stale `"Task completed"` header badge and idle `Stop` button; repositioned `DictationHUD` to `bottom-4 right-5`.
- **Evidence:** `docs/design/visual-reviews/round-1/`

---

## Round 2 — Information Architecture, Combobox Accessibility & Visual Hierarchy

- **Screens Reviewed:** Assistant Home, Active Conversation, Conversations, Automations, Memory, Voice & Dictation, Activity, Command Palette.
- **Main Weaknesses Identified:**
  - Duplicate `+ New Chat` CTA in `ConversationsView` header; dead-end Automations/Memory stubs in Settings; stretched full-width `<select>` controls.
  - `CommandPalette` lacked WAI-ARIA `role="combobox"`, `aria-activedescendant`, and `scrollIntoView`; `MemoryView` had box-within-box border clutter; `VoiceView` had asymmetric button hierarchies; `Automations` had vast empty space.
- **Changes Made:**
  - Removed duplicate `+ New Chat` in `ConversationsView` and dead-end stubs in `SettingsView`; constrained `<select>` widths (`max-w-xs`).
  - Upgraded `CommandPalette` to WAI-ARIA Combobox + Listbox with `aria-activedescendant`, `Home`/`End`, `scrollIntoView`, clear button, and keyboard legend footer.
  - Replaced `MemoryView` stacked cards with a clean `divide-y` list; unified `ActivityTimeline` control heights (`h-8`); symmetrized `VoiceView` card actions; added starter templates to `SchedulerView` empty states; changed `MessageComposer` Voice icon to `AudioLines`.
- **Evidence:** `docs/design/visual-reviews/round-2/`

---

## Round 3 — Narrow Viewport Auto-Collapse, Reduced Motion & Companion Accessibility

- **Screens Reviewed:** Settings (Narrow 900×720, Light Privacy, Light Appearance), Assistant Home (Light), Automations, Floating Companion Widget.
- **Main Weaknesses Identified:**
  - At `900×720`, expanded 240px sidebar + 240px Settings rail squeezed content.
  - `PetCanvas` animated GIFs kept looping when `reducedMotion` was enabled; `FloatingWidget` lacked `focus-within` tool-pill reveal, `aria-label`s, and theme tokens.
  - `VoiceSettingsSection` nested a `<button>` inside `role="radio"`.
- **Changes Made:**
  - Added responsive sidebar auto-collapse below `1024px` in `AppLayout`.
  - Added `<canvas>` static first-frame rendering in `PetCanvas` when `reducedMotion` is active and cross-window `storage` listener in `themeStore`.
  - Separated radio selection `<button role="radio">` from preview `<button>` in `VoiceSettingsSection`; themed `FloatingWidget` and removed the `min-h-[56px]` idle bubble gap.
- **Evidence:** `docs/design/visual-reviews/round-3/`

---

## Round 4 — Convergence Audit & Final Accessibility / Polish Fixes

- **Independent Convergence Re-Review:**
  - Reviewer A (Principal Product Designer): **0 P0/P1 defects remaining** (Average **4.28 / 5.0**), noted 2 minor P2 polish items (Markdown markers in Conversations preview, primary CTA emphasis in Automations).
  - Reviewer D (Accessibility & Windows Specialist): Caught 3 remaining high-impact a11y bugs (`Dialog` unmounting `<dialog>` before focus restore, `PetCanvas` missing `useEffect` draw on runtime toggle + missing `initThemeListener` in `FloatingWidget`, and 3 hardcoded low-contrast colors in `PrivacySettingsSection` & `VoiceSettingsSection` + hover contrast on `--accent-hover-dark`).
- **Changes Made:**
  - Kept `<dialog>` mounted in `Dialog` (`src/components/ui/index.tsx`) so `el.close()` and `previousFocusRef.current.focus()` always execute reliably.
  - Added `useEffect` in `PetCanvas` to draw already-loaded images onto `<canvas>` immediately when `reducedMotion` toggles; wired `initThemeListener()` in `FloatingWidget` and added `aria-label`s to all remaining widget buttons.
  - Fixed `--accent-hover-dark` (`#5b4cd4`, >5.8:1), replaced `text-emerald-400` in `PrivacySettingsSection` with `text-[var(--success)]`, fixed `VoiceSettingsSection` active engine/button tokens and added missing `aria-label`s.
  - Stripped Markdown syntax from `ConversationsView` previews and prioritized `+ New Routine` in `SchedulerView`.
- **Evidence:** `docs/design/visual-reviews/round-4/`
- **Convergence Status:** All P0/P1 visual, UX, and accessibility defects resolved across Dark/Light themes and 900×720, 1280×720, 1440×900, and 1920×1080 viewports.
