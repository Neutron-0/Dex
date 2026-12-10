// Auto-update client (Tauri updater plugin).
//
// The updater is intentionally lazy: nothing talks to the network until the
// user (or the Settings panel) asks. Updates are minisign-verified by the
// plugin against the public key in `tauri.conf.json`, so a compromised
// download host cannot inject code.

import { check, type Update } from '@tauri-apps/plugin-updater';
import { relaunch } from '@tauri-apps/plugin-process';
import { isTauri } from './tauriBridge';

export interface UpdateInfo {
  version: string;
  currentVersion: string;
  date?: string;
  body?: string;
}

export interface UpdateProgress {
  downloaded: number;
  total?: number;
  phase: 'downloading' | 'installing' | 'done';
}

function pendingUpdate(info: UpdateInfo): Update {
  // The plugin returns an `Update` handle that must be kept to install it.
  const handle = (globalThis as unknown as { __dexUpdate?: Update }).__dexUpdate;
  if (!handle) {
    throw new Error(`Update ${info.version} is no longer available; check again.`);
  }
  return handle;
}

/** Returns update metadata when a newer signed release exists, else null. */
export async function checkForUpdate(): Promise<UpdateInfo | null> {
  if (!isTauri()) {
    throw new Error('Updates are only available in the installed desktop app.');
  }
  const update = await check();
  if (!update) return null;
  (globalThis as unknown as { __dexUpdate?: Update }).__dexUpdate = update;
  return {
    version: update.version,
    currentVersion: update.currentVersion,
    date: update.date,
    body: update.body,
  };
}

/** Download + install the pending update, reporting progress. */
export async function installUpdate(
  info: UpdateInfo,
  onProgress: (progress: UpdateProgress) => void
): Promise<void> {
  const update = pendingUpdate(info);
  let downloaded = 0;
  let total: number | undefined;

  await update.downloadAndInstall((event) => {
    switch (event.event) {
      case 'Started':
        total = event.data.contentLength;
        onProgress({ downloaded: 0, total, phase: 'downloading' });
        break;
      case 'Progress':
        downloaded += event.data.chunkLength;
        onProgress({ downloaded, total, phase: 'downloading' });
        break;
      case 'Finished':
        onProgress({ downloaded, total, phase: 'installing' });
        break;
      default:
        break;
    }
  });

  onProgress({ downloaded, total, phase: 'done' });
}

/** Restart into the newly installed version. */
export async function relaunchApp(): Promise<void> {
  await relaunch();
}
