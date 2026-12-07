import React, { useState } from 'react';
import {
  Cpu,
  Key,
  RotateCcw,
  Sparkles,
  Loader2,
  AlertCircle,
  Check,
  Globe,
} from 'lucide-react';
import { tauriService } from '../../services/tauri';
import { AppSettings, ModelInfo } from '../../types/settings';
import { PROVIDER_PRESETS } from './providerPresets';

interface ProviderSettingsSectionProps {
  settings: AppSettings;
  setSettings: React.Dispatch<React.SetStateAction<AppSettings>>;
}

export const ProviderSettingsSection: React.FC<ProviderSettingsSectionProps> = ({
  settings,
  setSettings,
}) => {
  const [testing, setTesting] = useState(false);
  const [testResult, setTestResult] = useState<{ success: boolean; message: string } | null>(null);
  const [latencyMs, setLatencyMs] = useState<number | null>(null);
  const [availableModels, setAvailableModels] = useState<ModelInfo[]>([]);
  const [fetchingModels, setFetchingModels] = useState(false);
  const [fetchError, setFetchError] = useState<string | null>(null);

  const selectProvider = (newProvider: string) => {
    const currentProvider = settings.provider;
    const currentProviders = { ...(settings.providers || {}) };

    currentProviders[currentProvider] = {
      api_key: settings.api_key,
      base_url: settings.base_url,
      default_model: settings.model,
      script_model: settings.script_model || '',
      vision_model: settings.vision_model || '',
      research_model: settings.research_model || '',
    };

    const nextPreset = PROVIDER_PRESETS[newProvider];
    const savedForNext = currentProviders[newProvider];

    setSettings((prev) => ({
      ...prev,
      provider: newProvider,
      api_key:
        savedForNext?.api_key !== undefined
          ? savedForNext.api_key
          : newProvider === 'groq'
          ? prev.api_key
          : '',
      base_url: savedForNext?.base_url || nextPreset?.defaultBaseUrl || '',
      model: savedForNext?.default_model || nextPreset?.defaultModel || '',
      script_model:
        savedForNext?.script_model || (newProvider === 'groq' ? 'llama-3.3-70b-versatile' : ''),
      vision_model:
        savedForNext?.vision_model || (newProvider === 'groq' ? 'llama-3.2-11b-vision-preview' : ''),
      research_model:
        savedForNext?.research_model || (newProvider === 'groq' ? 'llama-3.3-70b-versatile' : ''),
      providers: currentProviders,
    }));

    setTestResult(null);
    setLatencyMs(null);
    setAvailableModels([]);
    setFetchError(null);
  };

  const handleFetchModels = async () => {
    if (!settings.api_key.trim() && settings.provider !== 'ollama') {
      setFetchError('Please enter an API key first');
      return;
    }
    setFetchingModels(true);
    setFetchError(null);
    try {
      const models = await tauriService.fetchAvailableModels(
        settings.provider,
        settings.api_key,
        settings.base_url
      );
      setAvailableModels(models);
      if (models.length === 0) {
        setFetchError('No models returned from provider');
      }
    } catch (e) {
      setFetchError(String(e));
    } finally {
      setFetchingModels(false);
    }
  };

  const handleTestConnection = async () => {
    setTesting(true);
    setTestResult(null);
    setLatencyMs(null);
    try {
      const res = await tauriService.testModelConnection(
        settings.provider,
        settings.model,
        settings.api_key,
        settings.base_url
      );
      if (res.success) {
        setTestResult({ success: true, message: res.message });
        setLatencyMs(res.latency_ms);
      } else {
        setTestResult({ success: false, message: res.message });
      }
    } catch (err: unknown) {
      setTestResult({ success: false, message: String(err) });
    } finally {
      setTesting(false);
    }
  };

  return (
    <>
      {/* Provider Selection */}
      <div className="p-4 rounded-2xl bg-[#141522] border border-[#24263a] space-y-3">
        <div className="flex items-center justify-between">
          <label className="text-xs font-semibold text-gray-300 block">
            AI Engine & Model Provider
          </label>
          <span className="text-[11px] text-violet-400 font-medium">Native Routing Enabled</span>
        </div>
        <div className="grid grid-cols-2 sm:grid-cols-4 gap-2.5">
          {Object.entries(PROVIDER_PRESETS).map(([key, p]) => (
            <button
              key={key}
              type="button"
              onClick={() => selectProvider(key)}
              className={`flex flex-col items-center justify-center p-2.5 rounded-xl border text-xs font-medium transition-all relative ${
                settings.provider === key
                  ? 'bg-violet-600/20 border-violet-500 text-violet-200 shadow-sm shadow-violet-500/20'
                  : 'bg-[#1c1d2e] border-[#2d2f47] text-gray-400 hover:text-gray-200 hover:border-[#3d4160]'
              }`}
            >
              {p.tag && (
                <span className="absolute top-1 right-1 text-[8px] uppercase tracking-wider px-1 rounded bg-violet-500/30 text-violet-300">
                  {p.tag}
                </span>
              )}
              <Cpu className="w-4 h-4 mb-1 text-violet-400" />
              <span className="font-semibold text-[11px]">{p.label}</span>
            </button>
          ))}
        </div>
      </div>

      {/* API Key, Model Discovery & Verification */}
      <div className="p-4 rounded-2xl bg-[#141522] border border-[#24263a] space-y-3">
        <div className="flex items-center justify-between">
          <label className="text-xs font-semibold text-gray-300">API Key</label>
          <span className="text-[10px] text-gray-400">Stored locally in settings</span>
        </div>
        <div className="relative">
          <Key className="w-4 h-4 text-gray-500 absolute left-3.5 top-3" />
          <input
            type="password"
            value={settings.api_key}
            onChange={(e) => setSettings((prev) => ({ ...prev, api_key: e.target.value }))}
            placeholder="Paste provider API key here..."
            className="w-full pl-10 pr-4 py-2.5 rounded-xl bg-[#1c1d2e] border border-[#2d2f47] text-gray-200 focus:outline-none focus:border-violet-500 font-mono text-xs"
          />
        </div>

        <div className="pt-1 flex flex-wrap items-center gap-2.5">
          <button
            type="button"
            disabled={fetchingModels || (!settings.api_key.trim() && settings.provider !== 'ollama')}
            onClick={() => void handleFetchModels()}
            className="flex items-center justify-center gap-1.5 px-3.5 py-1.5 rounded-xl bg-violet-600/20 hover:bg-violet-600/30 text-violet-300 text-xs font-medium border border-violet-500/40 transition-colors disabled:opacity-50 cursor-pointer"
          >
            {fetchingModels ? (
              <>
                <Loader2 className="w-3.5 h-3.5 animate-spin text-violet-400" />
                <span>Fetching Available Models...</span>
              </>
            ) : (
              <>
                <RotateCcw className="w-3.5 h-3.5 text-violet-400" />
                <span>Fetch Models from Key</span>
              </>
            )}
          </button>

          <button
            type="button"
            disabled={testing}
            onClick={() => void handleTestConnection()}
            className="flex items-center justify-center gap-1.5 px-3.5 py-1.5 rounded-xl bg-[#1c1d2e] hover:bg-[#272940] text-gray-200 text-xs font-medium border border-[#2c2f48] transition-colors disabled:opacity-50 cursor-pointer"
          >
            {testing ? (
              <>
                <Loader2 className="w-3.5 h-3.5 animate-spin text-violet-400" />
                <span>Testing Connection...</span>
              </>
            ) : (
              <>
                <Sparkles className="w-3.5 h-3.5 text-violet-400" />
                <span>Test API Connection</span>
              </>
            )}
          </button>

          {availableModels.length > 0 && (
            <span className="text-[11px] px-2.5 py-1 rounded-lg bg-cyan-500/10 text-cyan-300 border border-cyan-500/30 font-medium">
              {availableModels.length} models discovered
            </span>
          )}

          {latencyMs !== null && (
            <span className="text-[11px] px-2.5 py-1 rounded-lg bg-emerald-500/10 text-emerald-300 border border-emerald-500/30 font-mono font-medium">
              {latencyMs}ms latency
            </span>
          )}
        </div>

        {fetchError && (
          <div className="flex items-center gap-1.5 px-3 py-2 rounded-xl text-xs bg-rose-500/10 text-rose-300 border border-rose-500/30">
            <AlertCircle className="w-3.5 h-3.5 shrink-0" />
            <span>{fetchError}</span>
          </div>
        )}

        {testResult && (
          <div
            className={`flex items-center gap-1.5 px-2.5 py-1 rounded-lg text-xs font-medium ${
              testResult.success
                ? 'bg-emerald-500/15 text-emerald-300 border border-emerald-500/30'
                : 'bg-rose-500/15 text-rose-300 border border-rose-500/30'
            }`}
          >
            {testResult.success ? <Check className="w-3.5 h-3.5" /> : <AlertCircle className="w-3.5 h-3.5" />}
            <span className="truncate max-w-sm">{testResult.message}</span>
          </div>
        )}
      </div>

      {/* Role-Based Dynamic Model Routing */}
      <div className="p-4 rounded-2xl bg-[#141522] border border-[#24263a] space-y-4">
        <div className="flex items-center justify-between">
          <div>
            <label className="text-xs font-semibold text-gray-200 block">
              Role-Based Dynamic Model Routing
            </label>
            <p className="text-[11px] text-gray-400 mt-0.5">
              Dex routes requests to specialized models for the active provider (
              {PROVIDER_PRESETS[settings.provider]?.label || settings.provider}).
            </p>
          </div>
          <span className="text-[10px] px-2 py-0.5 rounded bg-violet-500/20 text-violet-300 border border-violet-500/30 uppercase font-mono">
            Role Routing
          </span>
        </div>

        <datalist id="discovered-models-list">
          {availableModels.map((m) => (
            <option key={m.id} value={m.id}>
              {m.name} {m.context_length ? `(${Math.round(m.context_length / 1000)}k)` : ''}
            </option>
          ))}
        </datalist>

        <div className="grid grid-cols-1 sm:grid-cols-2 gap-3.5 text-xs">
          <div className="p-3 rounded-xl bg-[#1a1b2b] border border-[#2c2f48] space-y-1.5">
            <div className="flex items-center justify-between">
              <span className="font-semibold text-gray-200">Default / Conversational</span>
              <span className="text-[10px] text-cyan-400 font-mono">Fast Turns</span>
            </div>
            <p className="text-[10px] text-gray-400">
              Low-latency queries, spoken voice answers, and simple plans.
            </p>
            <input
              type="text"
              list="discovered-models-list"
              value={settings.model}
              onChange={(e) => setSettings((prev) => ({ ...prev, model: e.target.value }))}
              placeholder="e.g. llama-3.3-70b-versatile, gpt-4o-mini, grok-2"
              className="w-full px-2.5 py-1.5 rounded-lg bg-[#12131f] border border-[#2b2d42] text-gray-200 font-mono text-xs focus:outline-none focus:border-violet-500"
            />
          </div>

          <div className="p-3 rounded-xl bg-[#1a1b2b] border border-[#2c2f48] space-y-1.5">
            <div className="flex items-center justify-between">
              <span className="font-semibold text-gray-200">Script & Heavy Tasks</span>
              <span className="text-[10px] text-amber-400 font-mono">Reasoning</span>
            </div>
            <p className="text-[10px] text-gray-400">
              PowerShell synthesis, self-engineering scripts, and debugging.
            </p>
            <input
              type="text"
              list="discovered-models-list"
              value={settings.script_model || ''}
              onChange={(e) => setSettings((prev) => ({ ...prev, script_model: e.target.value }))}
              placeholder="e.g. llama-3.3-70b-versatile, claude-3.5-sonnet"
              className="w-full px-2.5 py-1.5 rounded-lg bg-[#12131f] border border-[#2b2d42] text-gray-200 font-mono text-xs focus:outline-none focus:border-violet-500"
            />
          </div>

          <div className="p-3 rounded-xl bg-[#1a1b2b] border border-[#2c2f48] space-y-1.5">
            <div className="flex items-center justify-between">
              <span className="font-semibold text-gray-200">Screen Vision & Perception</span>
              <span className="text-[10px] text-emerald-400 font-mono">Multimodal</span>
            </div>
            <p className="text-[10px] text-gray-400">
              Desktop screenshots, OCR, and coordinate visual grounding.
            </p>
            <input
              type="text"
              list="discovered-models-list"
              value={settings.vision_model || ''}
              onChange={(e) => setSettings((prev) => ({ ...prev, vision_model: e.target.value }))}
              placeholder="e.g. llama-3.2-11b-vision-preview, gemini-2.0-flash"
              className="w-full px-2.5 py-1.5 rounded-lg bg-[#12131f] border border-[#2b2d42] text-gray-200 font-mono text-xs focus:outline-none focus:border-violet-500"
            />
          </div>

          <div className="p-3 rounded-xl bg-[#1a1b2b] border border-[#2c2f48] space-y-1.5">
            <div className="flex items-center justify-between">
              <span className="font-semibold text-gray-200">Deep Web Research</span>
              <span className="text-[10px] text-violet-400 font-mono">Synthesis</span>
            </div>
            <p className="text-[10px] text-gray-400">
              Multi-source web searches and comprehensive summaries.
            </p>
            <input
              type="text"
              list="discovered-models-list"
              value={settings.research_model || ''}
              onChange={(e) => setSettings((prev) => ({ ...prev, research_model: e.target.value }))}
              placeholder="e.g. deepseek-reasoner, llama-3.3-70b-versatile"
              className="w-full px-2.5 py-1.5 rounded-lg bg-[#12131f] border border-[#2b2d42] text-gray-200 font-mono text-xs focus:outline-none focus:border-violet-500"
            />
          </div>
        </div>
      </div>

      {/* Base URL Override */}
      <div className="p-4 rounded-2xl bg-[#141522] border border-[#24263a] space-y-2">
        <div className="flex items-center justify-between">
          <label className="text-xs font-semibold text-gray-300 flex items-center gap-1.5">
            <Globe className="w-3.5 h-3.5 text-violet-400" />
            <span>Base URL / Endpoint</span>
          </label>
          <span className="text-[10px] text-gray-400 font-mono">Auto-configured per provider</span>
        </div>
        <input
          type="text"
          value={settings.base_url}
          onChange={(e) => setSettings((prev) => ({ ...prev, base_url: e.target.value }))}
          placeholder="https://api.x.ai/v1 or custom proxy"
          className="w-full px-3 py-2.5 rounded-xl bg-[#1c1d2e] border border-[#2d2f47] text-gray-200 focus:outline-none focus:border-violet-500 font-mono text-xs"
        />
      </div>
    </>
  );
};
