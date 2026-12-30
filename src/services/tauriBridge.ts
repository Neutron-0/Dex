// Production-Safe Tauri IPC Bridge
//
// In production builds (`vite build`), browser mock data is strictly excluded
// via `__DEX_DEV_MOCKS__` (`false`). Running a production build outside Tauri
// throws a loud, unmistakable error instead of returning fake data.
// Mock fallbacks exist solely for Vite dev server (`npm run dev`) and Node
// unit tests (`npm test`).

import { invoke as tauriInvoke } from '@tauri-apps/api/core';
import { listen as tauriListen, type UnlistenFn } from '@tauri-apps/api/event';

declare const __DEX_DEV_MOCKS__: boolean;

export const isTauri = (): boolean => {
  return typeof window !== 'undefined' && ('__TAURI_INTERNALS__' in window || '__TAURI__' in window);
};

export const isDevMockMode = (): boolean => {
  if (isTauri()) return false;
  if (typeof __DEX_DEV_MOCKS__ !== 'undefined') {
    return __DEX_DEV_MOCKS__;
  }
  return typeof process !== 'undefined' && Boolean(process.versions?.node);
};

export async function safeInvoke<T>(cmd: string, args: Record<string, unknown> = {}): Promise<T> {
  if (isTauri()) {
    try {
      return await tauriInvoke<T>(cmd, args);
    } catch (err) {
      console.error(`[Tauri IPC Error] Command '${cmd}':`, err);
      throw err;
    }
  }

  // Strictly dead-code-eliminated by Vite in production builds (`__DEX_DEV_MOCKS__ === false`).
  if (typeof __DEX_DEV_MOCKS__ !== 'undefined' && __DEX_DEV_MOCKS__) {
    const mod = await import('./tauriMock.dev');
    return mod.mockInvoke<T>(cmd, args);
  }

  // Node.js frontend unit test runner (Vite define is absent in Node).
  if (
    typeof __DEX_DEV_MOCKS__ === 'undefined' &&
    typeof process !== 'undefined' &&
    Boolean(process.versions?.node)
  ) {
    const mod = await import('./tauriMock.dev');
    return mod.mockInvoke<T>(cmd, args);
  }

  throw new Error(
    `Dex backend is unavailable outside the Tauri desktop app (cannot invoke '${cmd}'). Mock data is disabled in production builds.`
  );
}

export async function safeListen<T>(
  event: string,
  handler: (event: { payload: T }) => void
): Promise<UnlistenFn> {
  if (isTauri()) {
    try {
      return await tauriListen<T>(event, handler);
    } catch (err) {
      console.warn(`[Tauri Event Listener] Failed to subscribe to '${event}':`, err);
      return () => {};
    }
  }
  return () => {};
}

/**
 * Owned listener registration for app-lifetime store subscriptions.
 *
 * Store modules register exactly once at module load; the returned
 * unlisten handle is retained in a globalThis-keyed registry so an HMR
 * re-evaluation (dev) replaces the previous registration instead of
 * stacking duplicates, and production has exactly one live handler per
 * key for the process lifetime. Re-registering the same key tears the
 * old subscription down first.
 */
const OWNED_LISTENERS_KEY = '__dexOwnedListeners';

export async function listenOwned<T>(
  key: string,
  event: string,
  handler: (event: { payload: T }) => void
): Promise<void> {
  const g = globalThis as unknown as { [k: string]: unknown };
  let registry = g[OWNED_LISTENERS_KEY] as Map<string, UnlistenFn> | undefined;
  if (!registry) {
    registry = new Map<string, UnlistenFn>();
    g[OWNED_LISTENERS_KEY] = registry;
  }
  registry.get(key)?.();
  const unlisten = await safeListen<T>(event, handler);
  registry.set(key, unlisten);
}
