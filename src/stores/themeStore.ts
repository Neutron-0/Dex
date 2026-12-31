// Theme & UI Preference Store
// Manages System/Dark/Light theme, restrained accent preset, density,
// reduced motion, and sidebar collapse state.

import { create } from 'zustand';

export type ThemeMode = 'system' | 'dark' | 'light';
export type ResolvedTheme = 'dark' | 'light';
export type AccentPreset = 'blue' | 'teal' | 'slate';
export type UiDensity = 'comfortable' | 'compact';

const STORAGE_KEY = 'dex_ui_preferences_v1';

interface PersistedPreferences {
  themeMode: ThemeMode;
  accent: AccentPreset;
  density: UiDensity;
  reducedMotion: boolean;
  sidebarCollapsed: boolean;
}

const DEFAULT_PREFS: PersistedPreferences = {
  themeMode: 'system',
  accent: 'blue',
  density: 'compact',
  reducedMotion: false,
  sidebarCollapsed: false,
};

export function resolveSystemTheme(): ResolvedTheme {
  if (typeof window === 'undefined' || typeof window.matchMedia !== 'function') {
    return 'dark';
  }
  return window.matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light';
}

export function computeResolvedTheme(mode: ThemeMode): ResolvedTheme {
  return mode === 'system' ? resolveSystemTheme() : mode;
}

function normalizeAccent(raw: unknown): AccentPreset {
  if (raw === 'blue' || raw === 'teal' || raw === 'slate') return raw;
  return DEFAULT_PREFS.accent;
}

function loadPreferences(): PersistedPreferences {
  const base: PersistedPreferences = (() => {
    if (typeof window === 'undefined' || !window.localStorage) {
      return { ...DEFAULT_PREFS };
    }
    try {
      const raw = window.localStorage.getItem(STORAGE_KEY);
      if (!raw) return { ...DEFAULT_PREFS };
      const parsed = JSON.parse(raw) as Partial<PersistedPreferences>;
      return {
        themeMode:
          parsed.themeMode === 'dark' || parsed.themeMode === 'light' || parsed.themeMode === 'system'
            ? parsed.themeMode
            : DEFAULT_PREFS.themeMode,
        accent: normalizeAccent(parsed.accent),
        density:
          parsed.density === 'compact' || parsed.density === 'comfortable'
            ? parsed.density
            : DEFAULT_PREFS.density,
        reducedMotion: Boolean(parsed.reducedMotion),
        sidebarCollapsed: Boolean(parsed.sidebarCollapsed),
      };
    } catch {
      return { ...DEFAULT_PREFS };
    }
  })();

  if (typeof window !== 'undefined' && window.location?.search) {
    try {
      const themeParam = new URLSearchParams(window.location.search).get('theme');
      if (themeParam === 'light' || themeParam === 'dark') {
        return { ...base, themeMode: themeParam };
      }
    } catch {
      // ignore invalid URL
    }
  }
  return base;
}

function savePreferences(prefs: PersistedPreferences): void {
  if (typeof window === 'undefined' || !window.localStorage) return;
  try {
    window.localStorage.setItem(STORAGE_KEY, JSON.stringify(prefs));
  } catch {
    // Ignore storage quota errors
  }
}

export function applyThemeToDocument(
  resolvedTheme: ResolvedTheme,
  accent: AccentPreset,
  density: UiDensity,
  reducedMotion: boolean
): void {
  if (typeof document === 'undefined') return;
  const root = document.documentElement;
  root.setAttribute('data-theme', resolvedTheme);
  root.setAttribute('data-accent', accent);
  root.setAttribute('data-density', density);
  if (reducedMotion) {
    root.setAttribute('data-reduced-motion', 'true');
  } else {
    root.removeAttribute('data-reduced-motion');
  }
  root.classList.toggle('dark', resolvedTheme === 'dark');
}

interface ThemeStoreState extends PersistedPreferences {
  resolvedTheme: ResolvedTheme;
  setThemeMode: (mode: ThemeMode) => void;
  setAccent: (accent: AccentPreset) => void;
  setDensity: (density: UiDensity) => void;
  setReducedMotion: (reduced: boolean) => void;
  setSidebarCollapsed: (collapsed: boolean) => void;
  toggleSidebar: () => void;
  resetAppearance: () => void;
  initThemeListener: () => () => void;
}

const initial = loadPreferences();
const initialResolved = computeResolvedTheme(initial.themeMode);
applyThemeToDocument(initialResolved, initial.accent, initial.density, initial.reducedMotion);

export const useThemeStore = create<ThemeStoreState>((set, get) => ({
  ...initial,
  resolvedTheme: initialResolved,

  setThemeMode: (themeMode) => {
    const resolvedTheme = computeResolvedTheme(themeMode);
    const { accent, density, reducedMotion, sidebarCollapsed } = get();
    applyThemeToDocument(resolvedTheme, accent, density, reducedMotion);
    savePreferences({ themeMode, accent, density, reducedMotion, sidebarCollapsed });
    set({ themeMode, resolvedTheme });
  },

  setAccent: (accent) => {
    const { themeMode, resolvedTheme, density, reducedMotion, sidebarCollapsed } = get();
    applyThemeToDocument(resolvedTheme, accent, density, reducedMotion);
    savePreferences({ themeMode, accent, density, reducedMotion, sidebarCollapsed });
    set({ accent });
  },

  setDensity: (density) => {
    const { themeMode, resolvedTheme, accent, reducedMotion, sidebarCollapsed } = get();
    applyThemeToDocument(resolvedTheme, accent, density, reducedMotion);
    savePreferences({ themeMode, accent, density, reducedMotion, sidebarCollapsed });
    set({ density });
  },

  setReducedMotion: (reducedMotion) => {
    const { themeMode, resolvedTheme, accent, density, sidebarCollapsed } = get();
    applyThemeToDocument(resolvedTheme, accent, density, reducedMotion);
    savePreferences({ themeMode, accent, density, reducedMotion, sidebarCollapsed });
    set({ reducedMotion });
  },

  setSidebarCollapsed: (sidebarCollapsed) => {
    const { themeMode, accent, density, reducedMotion } = get();
    savePreferences({ themeMode, accent, density, reducedMotion, sidebarCollapsed });
    set({ sidebarCollapsed });
  },

  toggleSidebar: () => {
    get().setSidebarCollapsed(!get().sidebarCollapsed);
  },

  resetAppearance: () => {
    const resolvedTheme = computeResolvedTheme(DEFAULT_PREFS.themeMode);
    applyThemeToDocument(
      resolvedTheme,
      DEFAULT_PREFS.accent,
      DEFAULT_PREFS.density,
      DEFAULT_PREFS.reducedMotion
    );
    savePreferences(DEFAULT_PREFS);
    set({ ...DEFAULT_PREFS, resolvedTheme });
  },

  initThemeListener: () => {
    if (typeof window === 'undefined' || typeof window.matchMedia !== 'function') {
      return () => {};
    }
    const mq = window.matchMedia('(prefers-color-scheme: dark)');
    const onChange = () => {
      const state = get();
      if (state.themeMode === 'system') {
        const next = mq.matches ? 'dark' : 'light';
        applyThemeToDocument(next, state.accent, state.density, state.reducedMotion);
        set({ resolvedTheme: next });
      }
    };
    const onStorage = (e: StorageEvent) => {
      if (e.key !== STORAGE_KEY) return;
      const next = loadPreferences();
      const resolvedTheme = computeResolvedTheme(next.themeMode);
      applyThemeToDocument(resolvedTheme, next.accent, next.density, next.reducedMotion);
      set({ ...next, resolvedTheme });
    };
    mq.addEventListener('change', onChange);
    window.addEventListener('storage', onStorage);
    return () => {
      mq.removeEventListener('change', onChange);
      window.removeEventListener('storage', onStorage);
    };
  },
}));
