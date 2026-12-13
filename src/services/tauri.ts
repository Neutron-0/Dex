// Typed Tauri IPC Bridge

import { safeInvoke, safeListen, isTauri } from './tauriBridge';
import type { UnlistenFn } from '@tauri-apps/api/event';
import { Execution, ExecutionEvent, ExecutionSummary } from '../types/execution';
import { AppSettings, BridgeTokenScope, BridgeTokenStatus, SystemStats, WindowInfo } from '../types/settings';

export { isTauri };

export const tauriService = {
  // Execution Commands
  async startExecution(goal: string, dryRun = false): Promise<string> {
    return dryRun
      ? safeInvoke<string>('start_execution_dry_run', { goal })
      : safeInvoke<string>('start_execution', { goal });
  },

  async cancelExecution(executionId: string): Promise<void> {
    return safeInvoke<void>('cancel_execution', { executionId });
  },

  async pauseExecution(executionId: string): Promise<void> {
    return safeInvoke<void>('pause_execution', { executionId });
  },

  async resumeExecution(executionId: string): Promise<void> {
    return safeInvoke<void>('resume_execution', { executionId });
  },

  async approveStep(executionId: string, stepId: string, approved: boolean): Promise<void> {
    return safeInvoke<void>('approve_step', { executionId, stepId, approved });
  },

  async getExecution(executionId: string): Promise<Execution | null> {
    return safeInvoke<Execution | null>('get_execution', { executionId });
  },

  async getExecutionHistory(limit?: number): Promise<ExecutionSummary[]> {
    return safeInvoke<ExecutionSummary[]>('get_execution_history', { limit });
  },

  async getPayload(executionId: string, payloadKey: string): Promise<any> {
    return safeInvoke<any>('get_payload', { executionId, payloadKey });
  },

  // Scoped bridge tokens (least-privilege credentials for external clients).
  // Status never exposes token values; generation returns the value once.
  async getBridgeTokenStatus(): Promise<BridgeTokenStatus> {
    return safeInvoke<BridgeTokenStatus>('get_bridge_token_status');
  },

  async generateBridgeToken(scope: BridgeTokenScope): Promise<string> {
    return safeInvoke<string>('generate_bridge_token', { scope });
  },

  async revokeBridgeToken(scope: BridgeTokenScope): Promise<void> {
    return safeInvoke<void>('revoke_bridge_token', { scope });
  },

  // Semantic long-term memory (direct IPC — not via executions).
  async getMemories(): Promise<{ key: string; value: string }[]> {
    return safeInvoke<{ key: string; value: string }[]>('get_memories');
  },

  async rememberMemory(key: string, value: string): Promise<void> {
    return safeInvoke<void>('remember_memory', { key, value });
  },

  async forgetMemory(key: string): Promise<void> {
    return safeInvoke<void>('forget_memory', { key });
  },

  // Settings & System Commands
  async getAppSettings(): Promise<AppSettings> {
    return safeInvoke<AppSettings>('get_app_settings');
  },

  async saveAppSettings(settings: AppSettings): Promise<void> {
    return safeInvoke<void>('save_app_settings', { settings });
  },

  async getSystemStats(): Promise<SystemStats> {
    return safeInvoke<SystemStats>('get_system_stats');
  },

  async listDesktopWindows(): Promise<WindowInfo[]> {
    return safeInvoke<WindowInfo[]>('list_desktop_windows');
  },

  async fetchAvailableModels(
    provider: string,
    apiKey: string,
    baseUrl: string
  ): Promise<import('../types/settings').ModelInfo[]> {
    return safeInvoke<import('../types/settings').ModelInfo[]>('fetch_available_models', {
      provider,
      apiKey,
      baseUrl,
    });
  },

  async validateProvider(
    provider: string,
    apiKey: string,
    baseUrl: string
  ): Promise<import('../types/settings').ProviderValidationResult> {
    return safeInvoke<import('../types/settings').ProviderValidationResult>('validate_provider', {
      provider,
      apiKey,
      baseUrl,
    });
  },

  async listNativeVoices(): Promise<{ id: string; name: string; gender: string; lang: string; description: string }[]> {
    return safeInvoke('list_native_voices');
  },

  async getTtsStatus(): Promise<import('./ttsService').TtsStatus> {
    return safeInvoke<import('./ttsService').TtsStatus>('tts_status');
  },

  async testModelConnection(
    provider: string,
    model: string,
    apiKey: string,
    baseUrl: string
  ): Promise<import('../types/settings').ModelTestResult> {
    return safeInvoke<import('../types/settings').ModelTestResult>('test_model_connection', {
      provider,
      model,
      apiKey,
      baseUrl,
    });
  },

  // System Health, Preflight & Diagnostics
  async runPreflight(): Promise<import('../types/onboarding').PreflightReport> {
    return safeInvoke<import('../types/onboarding').PreflightReport>('run_preflight');
  },

  async getLogDirectory(): Promise<string> {
    return safeInvoke<string>('get_log_directory');
  },

  async openLogDirectory(): Promise<void> {
    return safeInvoke<void>('open_log_directory');
  },

  async exportUserData(destination?: string): Promise<string> {
    return safeInvoke<string>('export_user_data', { destination });
  },

  async deleteUserData(includeSettings: boolean): Promise<void> {
    return safeInvoke<void>('delete_user_data', { includeSettings });
  },

  // Event Listener Subscriptions
  async onExecutionEvent(callback: (event: ExecutionEvent) => void): Promise<UnlistenFn> {    return safeListen<ExecutionEvent>('execution:event', (tauriEvent) => {
      callback(tauriEvent.payload);
    });
  },
};
