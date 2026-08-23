// Typed Tauri IPC Bridge

import { invoke } from '@tauri-apps/api/core';
import { listen, UnlistenFn } from '@tauri-apps/api/event';
import { Execution, ExecutionEvent, ExecutionSummary } from '../types/execution';
import { AppSettings, SystemStats, WindowInfo } from '../types/settings';

export const tauriService = {
  // Execution Commands
  async startExecution(goal: string): Promise<string> {
    return invoke<string>('start_execution', { goal });
  },

  async cancelExecution(executionId: string): Promise<void> {
    return invoke<void>('cancel_execution', { executionId });
  },

  async approveStep(executionId: string, stepId: string, approved: boolean): Promise<void> {
    return invoke<void>('approve_step', { executionId, stepId, approved });
  },

  async getExecution(executionId: string): Promise<Execution | null> {
    return invoke<Execution | null>('get_execution', { executionId });
  },

  async getExecutionHistory(limit?: number): Promise<ExecutionSummary[]> {
    return invoke<ExecutionSummary[]>('get_execution_history', { limit });
  },

  async getPayload(executionId: string, payloadKey: string): Promise<any> {
    return invoke<any>('get_payload', { executionId, payloadKey });
  },

  // Settings & System Commands
  async getAppSettings(): Promise<AppSettings> {
    return invoke<AppSettings>('get_app_settings');
  },

  async saveAppSettings(settings: AppSettings): Promise<void> {
    return invoke<void>('save_app_settings', { settings });
  },

  async getSystemStats(): Promise<SystemStats> {
    return invoke<SystemStats>('get_system_stats');
  },

  async listDesktopWindows(): Promise<WindowInfo[]> {
    return invoke<WindowInfo[]>('list_desktop_windows');
  },

  // Event Listener Subscriptions
  async onExecutionEvent(callback: (event: ExecutionEvent) => void): Promise<UnlistenFn> {
    return listen<ExecutionEvent>('execution:event', (tauriEvent) => {
      callback(tauriEvent.payload);
    });
  },
};
