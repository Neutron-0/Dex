# Dex — Assistant-First UI/UX Redesign

## Design Philosophy

Dex is a local-first personal AI desktop assistant for Windows—not a developer IDE, monitoring console, or SaaS dashboard. The interface prioritizes:

1. **Conversation First**: Opening Dex lands on a calm Assistant Home screen with a time-aware greeting, a centered multiline composer, and a small set of real, working capability suggestions.
2. **Progressive Disclosure**: Technical subsystems (Execution Graph, Context Inspector, Coding Agents, Attention Diagnostics) remain intact and accessible under a collapsible **Advanced** group or optional split-view toggle, rather than competing with everyday assistant navigation.
3. **Readable, Restrained Surfaces**: 4px spacing scale, Windows-native typography (`Segoe UI Variable` / `Inter` fallback), 15px conversational body text, safe Markdown rendering, and System/Dark/Light theme support.
4. **Clear Voice Separation**: **Voice Assistant (`F9`)** and **Smart Dictation (`F8`)** are visually distinct in the composer, the non-focus-stealing `DictationHUD`, and the dedicated **Voice & Dictation** workspace.

## Navigation Architecture

### Primary Navigation
- **Assistant** (`assistant`, legacy `?tab=chat`): Assistant Home & active conversation.
- **Conversations** (`conversations`): Search, pin, rename, archive, restore, and delete persisted conversations.
- **Automations** (`automations`, legacy `?tab=scheduler`): Routines, voice triggers, and recurring scheduled tasks.
- **Memory** (`memory`): Personal facts and preferences stored locally in SQLite.
- **Voice & Dictation** (`voice`): Voice Assistant (`F9`), Smart Dictation (`F8`), writing profile, personal dictionary, snippets, and transcription history.

### Additional Capabilities
- **Skills** (`skills`): Reusable assistant capabilities.
- **Activity** (`activity`, legacy `?tab=timeline` and `?tab=history`): Unified Activity Feed and Task Runs.

### Advanced (Collapsible)
- **Execution Graph** (`graph`)
- **Context Inspector** (`context`)
- **Coding Agents** (`agents`)
- **Diagnostics** (`diagnostics`)

### Bottom Section
- **Companion**: Quick access to Cyber Cat companion preferences.
- **Settings** (`settings`): Categorized settings with left-side navigation and search.

## Design Tokens

Centralized in `src/styles/global.css` and managed by `src/stores/themeStore.ts`:
- Surfaces: `--bg-app`, `--bg-sidebar`, `--bg-surface`, `--bg-elevated`, `--bg-hover`, `--bg-input`
- Borders: `--border-subtle`, `--border-strong`
- Text: `--text-primary`, `--text-secondary`, `--text-muted`
- Accent: `--accent`, `--accent-hover`, `--accent-soft`, `--accent-border`, `--accent-fg` (presets: `indigo`, `blue`, `emerald`, `amber`)
- Semantic: `--success`, `--warning`, `--error`, `--info`
- Radii & Spacing: 4px base (`--space-1` through `--space-12`), `--radius-sm` through `--radius-xl`
- Theme Modes: `system` (default), `dark`, `light` with `color-scheme: light dark`

## Reusable Components

Located in `src/components/ui/index.tsx` and `src/components/`:
- `Button`, `IconButton`
- `Input`, `Textarea`, `Select`, `Switch`
- `Dialog` (native `<dialog>` with `showModal()`, `Esc` handling, and `overscroll-behavior: contain`)
- `Badge`, `StatusIndicator`, `SectionHeading`, `EmptyState`, `ErrorBanner`, `Kbd`, `ToastContainer`
- `MarkdownRenderer` (`src/components/MarkdownRenderer.tsx`): zero-HTML-execution Markdown with code-block copy buttons and safe URL validation
- `CommandPalette` (`src/components/CommandPalette.tsx`): `Ctrl+K` quick launcher

## Conversation Persistence

Persisted in local SQLite (`dex.db`) via `conversations` and `conversation_messages` tables (`src-tauri/src/storage/db.rs`, `src-tauri/src/commands/conversations.rs`), mirrored in `src/services/tauriBridge.ts` for browser preview and tests.

## Keyboard Shortcuts

- `Ctrl+K`: Open Command Palette
- `Enter` / `Shift+Enter`: Send message / newline (IME-safe)
- `F8` / `Alt+V`: Smart Dictation toggle
- `F9` / `Alt+A` / `Ctrl+Shift+A`: Voice Assistant toggle
- `Ctrl+Shift+M`: Toggle wake-word mute
- `Ctrl+Shift+K`: Emergency Stop
- `Esc`: Reject pending approval, cancel active voice session, or stop running execution

## Accessibility & Migration

- Native `<dialog>` for modals (`ApprovalModal`, `CommandPalette`, delete confirmations).
- `:focus-visible` focus rings across interactive controls, `aria-label` on icon-only buttons, `aria-current="page"` on active navigation, and `prefers-reduced-motion` support.
- Legacy `?tab=` deep links and `dex:navigate-tab` events (`chat`, `scheduler`, `timeline`, `history`) automatically normalize to the new routes.

## Future Feature Integration Guidelines

- New assistant capabilities should integrate as a primary or capability view using `SectionHeading`, design tokens, and `EmptyState`/`ErrorBanner` primitives rather than adding raw dark-only hex colors or heavy card wrappers.
- Keep technical diagnostics inside **Advanced** or collapsible drawers so the default Assistant experience stays calm and approachable.
