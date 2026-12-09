// Boot surface handoff for the floating desktop pet window.
//
// `index.html` paints an inline, dependency-free stand-in for the pet because
// the `widget` window is a transparent WebView2 surface: before the React
// bundle finishes booting it renders nothing at all, and a transparent window
// with no content is indistinguishable from a broken/invisible app. The real
// <PetCanvas> takes over and calls `dismissPetBootSurface()` on its first
// painted frame.
//
// `shouldShowPetBootSurface` mirrors the inline gate in index.html; keep the
// two in sync (the inline copy cannot import modules, it runs pre-bundle).

export const PET_BOOT_ROOT_CLASS = 'dex-widget-boot';
export const PET_BOOT_ELEMENT_ID = 'dex-boot-pet';

/**
 * Largest logical edge of the pet window (`widget` in tauri.conf.json is
 * 260x320). `main` cannot go below 960x640 and `overlay` is fullscreen, so
 * any window this small is the floating pet.
 */
export const PET_BOOT_MAX_EDGE = 480;

export interface PetBootEnvironment {
  /** `?window=<label>` query param; only set in browser previews. */
  windowParam?: string | null;
  /** Logical (CSS px) viewport width of the current window. */
  innerWidth: number;
  /** Logical (CSS px) viewport height of the current window. */
  innerHeight: number;
}

export function shouldShowPetBootSurface(env: PetBootEnvironment): boolean {
  if (env.windowParam === 'widget') return true;
  // An explicit non-widget label always wins (browser preview of `main`).
  if (env.windowParam !== null && env.windowParam !== undefined) return false;

  const { innerWidth, innerHeight } = env;
  if (!Number.isFinite(innerWidth) || !Number.isFinite(innerHeight)) return false;
  if (innerWidth <= 0 || innerHeight <= 0) return false;
  return innerWidth <= PET_BOOT_MAX_EDGE && innerHeight <= PET_BOOT_MAX_EDGE;
}

/** Read the values the inline gate in index.html uses. */
export function readPetBootEnvironment(): PetBootEnvironment {
  if (typeof window === 'undefined') {
    return { windowParam: null, innerWidth: 0, innerHeight: 0 };
  }
  let windowParam: string | null = null;
  try {
    windowParam = new URLSearchParams(window.location.search).get('window');
  } catch {
    windowParam = null;
  }
  return { windowParam, innerWidth: window.innerWidth, innerHeight: window.innerHeight };
}

/**
 * Remove the static boot stand-in so the live canvas is the only pet on
 * screen. Idempotent and safe to call from any window (a no-op when the boot
 * surface was never shown, e.g. inside `main` or `overlay`).
 *
 * @returns `true` when a boot surface was actually dismissed.
 */
export function dismissPetBootSurface(
  doc: Document | null | undefined = typeof document !== 'undefined' ? document : undefined,
): boolean {
  if (!doc) return false;

  const root = doc.documentElement;
  const wasActive = root?.classList.contains(PET_BOOT_ROOT_CLASS) ?? false;

  root?.classList.remove(PET_BOOT_ROOT_CLASS);
  doc.getElementById(PET_BOOT_ELEMENT_ID)?.remove();

  return wasActive;
}
