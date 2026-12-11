//! Model Management Zustand Store

import { create } from 'zustand';
import { safeInvoke, listenOwned } from '../services/tauriBridge';
import type { ModelDownloadProgress, ModelSpec } from '../types/models';

interface ModelStoreState {
  models: ModelSpec[];
  isLoading: boolean;
  error: string | null;
  downloadProgress: Record<string, number>; // model_id -> percent

  // Actions
  fetchModels: () => Promise<void>;
  setActiveModel: (modelId: string) => Promise<void>;
  downloadModel: (modelId: string) => Promise<void>;
  cancelDownload: (modelId: string) => Promise<void>;
  warmupModel: (modelId: string) => Promise<string>;
}

export const useModelStore = create<ModelStoreState>((set, get) => {
  // Listen for background download progress events
  void listenOwned<ModelDownloadProgress>('model-store:download-progress', 'models:download_progress', (event) => {
    const { model_id, percent } = event.payload;
    set((state) => ({
      downloadProgress: {
        ...state.downloadProgress,
        [model_id]: percent,
      },
    }));
    if (percent >= 100) {
      void get().fetchModels();
    }
  });

  return {
    models: [],
    isLoading: false,
    error: null,
    downloadProgress: {},

    fetchModels: async () => {
      try {
        set({ isLoading: true });
        const models = await safeInvoke<ModelSpec[]>('list_models');
        set({ models, isLoading: false, error: null });
      } catch (err: unknown) {
        set({ error: String(err), isLoading: false });
      }
    },

    setActiveModel: async (modelId: string) => {
      try {
        await safeInvoke('set_active_model', { modelId });
        await get().fetchModels();
      } catch (err: unknown) {
        set({ error: String(err) });
      }
    },

    downloadModel: async (modelId: string) => {
      try {
        set((state) => ({
          downloadProgress: { ...state.downloadProgress, [modelId]: 1 },
        }));
        await safeInvoke('download_model', { modelId });
        await get().fetchModels();
      } catch (err: unknown) {
        set({ error: String(err) });
      }
    },

    cancelDownload: async (modelId: string) => {
      try {
        await safeInvoke('cancel_model_download', { modelId });
        set((state) => {
          const updated = { ...state.downloadProgress };
          delete updated[modelId];
          return { downloadProgress: updated };
        });
        await get().fetchModels();
      } catch (err: unknown) {
        set({ error: String(err) });
      }
    },

    warmupModel: async (modelId: string) => {
      return await safeInvoke<string>('warmup_model', { modelId });
    },
  };
});
