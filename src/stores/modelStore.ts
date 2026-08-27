//! Model Management Zustand Store

import { create } from 'zustand';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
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
  try {
    void listen<ModelDownloadProgress>('models:download_progress', (event) => {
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
  } catch (err: unknown) {
    console.warn('Tauri event listener not available:', err);
  }

  return {
    models: [],
    isLoading: false,
    error: null,
    downloadProgress: {},

    fetchModels: async () => {
      try {
        set({ isLoading: true });
        const models = await invoke<ModelSpec[]>('list_models');
        set({ models, isLoading: false, error: null });
      } catch (err: unknown) {
        set({ error: String(err), isLoading: false });
      }
    },

    setActiveModel: async (modelId: string) => {
      try {
        await invoke('set_active_model', { modelId });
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
        await invoke('download_model', { modelId });
        await get().fetchModels();
      } catch (err: unknown) {
        set({ error: String(err) });
      }
    },

    cancelDownload: async (modelId: string) => {
      try {
        await invoke('cancel_model_download', { modelId });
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
      return await invoke<string>('warmup_model', { modelId });
    },
  };
});
