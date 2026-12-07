// Settings, Model Provider & Privacy Gate View

import React, { useState, useEffect } from 'react';
import {
  Settings,
  Save,
  Key,
  Cpu,
  Check,
  Mic,
  BookOpen,
  Plus,
  Trash2,
  Lock,
  Eye,
  Terminal,
  RotateCcw,
  ShieldCheck,
  Globe,
  Loader2,
  AlertCircle,
  Sparkles,
  Volume2,
  Play,
} from 'lucide-react';
import { tauriService } from '../../services/tauri';
import { safeInvoke } from '../../services/tauriBridge';
import { ttsService, NEURAL_VOICES } from '../../services/ttsService';
import { useVoiceStore } from '../../stores/voiceStore';
import { usePrivacyStore } from '../../stores/privacyStore';
import { useOnboardingStore } from '../../stores/onboardingStore';
import { AppSettings } from '../../types/settings';
import type { DevCaseMode } from '../../types/voice';

const PROVIDER_PRESETS: Record<
  string,
  { name: string; label: string; defaultModel: string; defaultBaseUrl: string; tag?: string }
> = {
  openrouter: {
    name: 'openrouter',
    label: 'OpenRouter',
    defaultModel: 'meta-llama/llama-3.3-70b-instruct',
    defaultBaseUrl: 'https://openrouter.ai/api/v1',
    tag: 'Multi-LLM',
  },
  nvidia: {
    name: 'nvidia',
    label: 'NVIDIA NIM',
    defaultModel: 'meta/llama-3.3-70b-instruct',
    defaultBaseUrl: 'https://integrate.api.nvidia.com/v1',
    tag: 'Accelerated',
  },
  groq: {
    name: 'groq',
    label: 'Groq LPU',
    defaultModel: 'llama-3.3-70b-versatile',
    defaultBaseUrl: 'https://api.groq.com/openai/v1',
    tag: 'Ultra Fast',
  },
  grok: {
    name: 'grok',
    label: 'xAI Grok',
    defaultModel: 'grok-2',
    defaultBaseUrl: 'https://api.x.ai/v1',
    tag: 'Primary',
  },
  gemini: {
    name: 'gemini',
    label: 'Google Gemini',
    defaultModel: 'gemini-2.0-flash',
    defaultBaseUrl: 'https://generativelanguage.googleapis.com/v1beta/openai',
  },
  deepseek: {
    name: 'deepseek',
    label: 'DeepSeek',
    defaultModel: 'deepseek-chat',
    defaultBaseUrl: 'https://api.deepseek.com/v1',
  },
  openai: {
    name: 'openai',
    label: 'OpenAI',
    defaultModel: 'gpt-4o-mini',
    defaultBaseUrl: 'https://api.openai.com/v1',
  },
  anthropic: {
    name: 'anthropic',
    label: 'Anthropic',
    defaultModel: 'claude-3-5-sonnet-20241022',
    defaultBaseUrl: 'https://api.anthropic.com/v1',
  },
  ollama: {
    name: 'ollama',
    label: 'Ollama Local',
    defaultModel: 'llama3:8b',
    defaultBaseUrl: 'http://localhost:11434/v1',
    tag: 'Offline',
  },
  custom: {
    name: 'custom',
    label: 'Custom / Proxy',
    defaultModel: '',
    defaultBaseUrl: '',
  },
};

export const SettingsView: React.FC = () => {
  const [settings, setSettings] = useState<AppSettings>({
    provider: 'groq',
    model: 'llama-3.3-70b-versatile',
    api_key: '',
    base_url: 'https://api.groq.com/openai/v1',
    persona: '',
    auto_start: false,
    voice_language: 'en-us',
    hotkey: 'Ctrl+Shift+D',
    voice_hotkey: 'Ctrl+Shift+V',
    script_model: 'llama-3.3-70b-versatile',
    vision_model: 'llama-3.2-11b-vision-preview',
    research_model: 'llama-3.3-70b-versatile',
  });
  const [saved, setSaved] = useState(false);
  const [testing, setTesting] = useState(false);
  const [testResult, setTestResult] = useState<{ success: boolean; message: string } | null>(null);
  const [latencyMs, setLatencyMs] = useState<number | null>(null);
  const [availableModels, setAvailableModels] = useState<import('../../types/settings').ModelInfo[]>([]);
  const [fetchingModels, setFetchingModels] = useState(false);
  const [fetchError, setFetchError] = useState<string | null>(null);
  const [newTerm, setNewTerm] = useState('');
  const [selectedVoice, setSelectedVoice] = useState<string>(ttsService.getVoice());
  const [previewingVoice, setPreviewingVoice] = useState<string | null>(null);

  const handleSelectVoice = (voiceId: string) => {
    ttsService.setVoice(voiceId);
    setSelectedVoice(voiceId);
  };

  const handlePreviewVoice = async (voiceId: string) => {
    setPreviewingVoice(voiceId);
    try {
      await ttsService.speak("Hello! I am Dex, your ambient AI desktop companion. Ready for your command.", voiceId);
    } catch (e) {
      console.warn("Voice preview failed:", e);
    } finally {
      setPreviewingVoice(null);
    }
  };

  const [testingLaya, setTestingLaya] = useState(false);
  const [layaResult, setLayaResult] = useState<{ success: boolean; message: string } | null>(null);

  const handleTestLaya = async () => {
    setTestingLaya(true);
    setLayaResult(null);
    try {
      const res = await safeInvoke<string>('test_laya_connection', {
        endpoint: settings.laya_endpoint,
      });
      setLayaResult({ success: true, message: res || 'Laya Decision Engine operational' });
    } catch (e) {
      setLayaResult({ success: false, message: String(e) });
    } finally {
      setTestingLaya(false);
    }
  };

  const {
    dictionary,
    profile,
    fetchDictionary,
    addDictionaryTerm,
    removeDictionaryTerm,
    fetchProfile,
    updateProfile,
  } = useVoiceStore();

  const { policy, updatePolicy, fetchPolicy } = usePrivacyStore();
  const { resetOnboarding } = useOnboardingStore();

  useEffect(() => {
    tauriService.getAppSettings().then((s) => {
      if (s) setSettings(s);
    });
    void fetchDictionary();
    void fetchProfile();
    void fetchPolicy();
  }, [fetchDictionary, fetchProfile, fetchPolicy]);

  const selectProvider = (newProvider: string) => {
    const currentProvider = settings.provider;
    const currentProviders = { ...(settings.providers || {}) };

    // Save current active provider settings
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
      api_key: savedForNext?.api_key !== undefined ? savedForNext.api_key : (newProvider === 'groq' ? prev.api_key : ''),
      base_url: savedForNext?.base_url || nextPreset?.defaultBaseUrl || '',
      model: savedForNext?.default_model || nextPreset?.defaultModel || '',
      script_model: savedForNext?.script_model || (newProvider === 'groq' ? 'llama-3.3-70b-versatile' : ''),
      vision_model: savedForNext?.vision_model || (newProvider === 'groq' ? 'llama-3.2-11b-vision-preview' : ''),
      research_model: savedForNext?.research_model || (newProvider === 'groq' ? 'llama-3.3-70b-versatile' : ''),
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

  const handleSave = async () => {
    await tauriService.saveAppSettings(settings);
    // If cloud provider configured with api key, permit cloud egress
    if (settings.provider !== 'ollama' && settings.api_key.trim().length > 0) {
      if (policy.local_only_mode || !policy.allow_cloud_egress) {
        await updatePolicy({ local_only_mode: false, allow_cloud_egress: true });
      }
    }
    setSaved(true);
    setTimeout(() => setSaved(false), 2500);
  };

  const handleAddTerm = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!newTerm.trim()) return;
    await addDictionaryTerm(newTerm.trim());
    setNewTerm('');
  };

  return (
    <div className="flex flex-col h-full bg-[#0e0f17] text-gray-200 p-6 space-y-6 overflow-y-auto">
      <div>
        <h2 className="text-base font-bold text-gray-100 flex items-center gap-2">
          <Settings className="w-5 h-5 text-violet-400" />
          <span>System Settings, Voice & Privacy</span>
        </h2>
        <p className="text-xs text-gray-400 mt-1">
          Configure model providers, offline smart dictation formatting, personal dictionary, and
          privacy permissions.
        </p>
      </div>

      <div className="max-w-2xl space-y-6 text-sm">
        {/* Privacy Gate & Signal Permissions */}
        <div className="p-5 rounded-2xl bg-[#141522] border border-[#24263a] space-y-4">
          <div className="flex items-center justify-between">
            <div className="flex items-center gap-2 text-xs font-semibold text-gray-200">
              <Lock className="w-4 h-4 text-violet-400" />
              <span>Privacy Gate & Signal Permissions</span>
            </div>
            <button
              onClick={() => void resetOnboarding()}
              className="flex items-center gap-1.5 px-2.5 py-1 rounded-lg bg-[#1c1d2e] hover:bg-[#272940] text-gray-300 text-[11px] font-medium border border-[#2c2f48] transition-colors"
            >
              <RotateCcw className="w-3 h-3 text-violet-400" />
              <span>Rerun Setup Wizard</span>
            </button>
          </div>

          <div className="space-y-2.5">
            <label className="flex items-start gap-3 p-3 rounded-xl bg-[#1a1b2b] border border-[#2c2f48] cursor-pointer">
              <input
                type="checkbox"
                checked={policy.allow_audio_capture}
                onChange={(e) => void updatePolicy({ allow_audio_capture: e.target.checked })}
                className="mt-0.5 rounded border-gray-700 bg-[#10111a] text-violet-500"
              />
              <div className="flex-1 text-xs">
                <div className="font-semibold text-gray-200 flex items-center gap-1.5">
                  <Mic className="w-3.5 h-3.5 text-violet-400" />
                  <span>Audio Capture (Microphone)</span>
                </div>
                <p className="text-gray-400 text-[11px] mt-0.5">
                  Permits local Vosk speech-to-text processing on F8/F9 voice hotkeys.
                </p>
              </div>
            </label>

            <label className="flex items-start gap-3 p-3 rounded-xl bg-[#1a1b2b] border border-[#2c2f48] cursor-pointer">
              <input
                type="checkbox"
                checked={policy.allow_window_inspection}
                onChange={(e) => void updatePolicy({ allow_window_inspection: e.target.checked })}
                className="mt-0.5 rounded border-gray-700 bg-[#10111a] text-violet-500"
              />
              <div className="flex-1 text-xs">
                <div className="font-semibold text-gray-200 flex items-center gap-1.5">
                  <Eye className="w-3.5 h-3.5 text-cyan-400" />
                  <span>Active Window Title Query</span>
                </div>
                <p className="text-gray-400 text-[11px] mt-0.5">
                  Permits Dex to query active window title for context-aware developer casing.
                </p>
              </div>
            </label>

            <label className="flex items-start gap-3 p-3 rounded-xl bg-[#1a1b2b] border border-[#2c2f48] cursor-pointer">
              <input
                type="checkbox"
                checked={policy.allow_agent_observation}
                onChange={(e) => void updatePolicy({ allow_agent_observation: e.target.checked })}
                className="mt-0.5 rounded border-gray-700 bg-[#10111a] text-violet-500"
              />
              <div className="flex-1 text-xs">
                <div className="font-semibold text-gray-200 flex items-center gap-1.5">
                  <Terminal className="w-3.5 h-3.5 text-amber-400" />
                  <span>External Coding Agent Awareness</span>
                </div>
                <p className="text-gray-400 text-[11px] mt-0.5">
                  Permits non-invasive observation of Cursor IDE and Claude Code CLI processes.
                </p>
              </div>
            </label>

            <label className="flex items-start gap-3 p-3 rounded-xl bg-[#1a1b2b] border border-[#2c2f48] cursor-pointer">
              <input
                type="checkbox"
                checked={policy.allow_screen_capture}
                onChange={(e) => void updatePolicy({ allow_screen_capture: e.target.checked })}
                className="mt-0.5 rounded border-gray-700 bg-[#10111a] text-violet-500"
              />
              <div className="flex-1 text-xs">
                <div className="font-semibold text-gray-200">
                  <span>Screen Capture Tool</span>
                </div>
                <p className="text-gray-400 text-[11px] mt-0.5">
                  Permits execution of the desktop screenshot tool on user command.
                </p>
              </div>
            </label>

            <label className="flex items-start gap-3 p-3 rounded-xl bg-[#1a1b2b] border border-[#2c2f48] cursor-pointer">
              <input
                type="checkbox"
                checked={policy.local_only_mode}
                onChange={(e) => void updatePolicy({ local_only_mode: e.target.checked })}
                className="mt-0.5 rounded border-gray-700 bg-[#10111a] text-violet-500"
              />
              <div className="flex-1 text-xs">
                <div className="font-semibold text-emerald-400 flex items-center gap-1.5">
                  <ShieldCheck className="w-3.5 h-3.5" />
                  <span>Strict Local-Only Mode</span>
                </div>
                <p className="text-gray-400 text-[11px] mt-0.5">
                  Guarantees zero network cloud egress. All tools and voice models execute locally.
                </p>
              </div>
            </label>
          </div>
        </div>

        {/* Smart Dictation Profile Card */}
        <div className="p-4 rounded-2xl bg-[#141522] border border-[#24263a] space-y-4">
          <div className="flex items-center gap-2 text-xs font-semibold text-gray-200">
            <Mic className="w-4 h-4 text-violet-400" />
            <span>Smart Dictation Profile (Phase 3)</span>
          </div>

          <div className="grid grid-cols-1 sm:grid-cols-2 gap-3 text-xs">
            <label className="flex items-center gap-2.5 p-3 rounded-xl bg-[#1a1b2b] border border-[#2c2f48] cursor-pointer">
              <input
                type="checkbox"
                checked={profile.remove_fillers}
                onChange={(e) => void updateProfile({ remove_fillers: e.target.checked })}
                className="rounded border-gray-700 bg-[#10111a] text-violet-500 focus:ring-0"
              />
              <span>Auto-Remove Fillers (um, uh, like)</span>
            </label>

            <label className="flex items-center gap-2.5 p-3 rounded-xl bg-[#1a1b2b] border border-[#2c2f48] cursor-pointer">
              <input
                type="checkbox"
                checked={profile.spoken_punctuation}
                onChange={(e) => void updateProfile({ spoken_punctuation: e.target.checked })}
                className="rounded border-gray-700 bg-[#10111a] text-violet-500 focus:ring-0"
              />
              <span>Spoken Punctuation (comma, period)</span>
            </label>

            <label className="flex items-center gap-2.5 p-3 rounded-xl bg-[#1a1b2b] border border-[#2c2f48] cursor-pointer">
              <input
                type="checkbox"
                checked={profile.auto_capitalize}
                onChange={(e) => void updateProfile({ auto_capitalize: e.target.checked })}
                className="rounded border-gray-700 bg-[#10111a] text-violet-500 focus:ring-0"
              />
              <span>Sentence Capitalization</span>
            </label>
          </div>

          {/* Dev Case Mode Selector */}
          <div className="space-y-1.5 pt-1">
            <label className="text-[11px] font-medium text-gray-400">Default Code Casing Mode</label>
            <div className="grid grid-cols-4 gap-2 text-xs">
              {(['normal', 'camel_case', 'snake_case', 'kebab_case'] as DevCaseMode[]).map((mode) => (
                <button
                  key={mode}
                  type="button"
                  onClick={() => void updateProfile({ dev_case_mode: mode })}
                  className={`py-2 rounded-xl font-mono text-center border transition-colors ${
                    profile.dev_case_mode === mode
                      ? 'bg-violet-600/20 text-violet-300 border-violet-500/40 font-semibold'
                      : 'bg-[#181928] text-gray-400 border-[#2b2d42] hover:text-gray-200'
                  }`}
                >
                  {mode}
                </button>
              ))}
            </div>
          </div>
        </div>

        {/* Neural Voice Studio (Zero-Subscription Studio Human Quality) */}
        <div className="p-4 rounded-2xl bg-[#141522] border border-[#24263a] space-y-3">
          <div className="flex items-center justify-between">
            <div className="flex items-center gap-2 text-xs font-semibold text-gray-200">
              <Volume2 className="w-4 h-4 text-cyan-400" />
              <span>Studio Human Neural Voice (Zero-Subscription)</span>
            </div>
            <span className="text-[11px] text-cyan-400 font-medium">Edge Neural Engine</span>
          </div>
          <p className="text-gray-400 text-[11px]">
            High-fidelity natural human neural voice synthesis with real-time waveform modulation. Completely free with zero paid API subscriptions.
          </p>
          <div className="grid grid-cols-1 sm:grid-cols-2 gap-2.5 pt-1">
            {NEURAL_VOICES.map((v) => (
              <div
                key={v.id}
                onClick={() => handleSelectVoice(v.id)}
                className={`flex items-center justify-between p-3 rounded-xl border cursor-pointer transition-all ${
                  selectedVoice === v.id
                    ? 'bg-cyan-500/10 border-cyan-500 text-cyan-200 shadow-sm shadow-cyan-500/20'
                    : 'bg-[#1a1b2b] border-[#2c2f48] text-gray-300 hover:border-gray-600'
                }`}
              >
                <div className="space-y-0.5">
                  <div className="flex items-center gap-2">
                    <span className="text-xs font-semibold text-gray-100">{v.name}</span>
                    <span className="text-[9px] px-1.5 py-0.5 rounded bg-gray-800 text-gray-400 font-mono">
                      {v.accent}
                    </span>
                  </div>
                  <p className="text-[10px] text-gray-400">{v.description}</p>
                </div>
                <button
                  type="button"
                  onClick={(e) => {
                    e.stopPropagation();
                    void handlePreviewVoice(v.id);
                  }}
                  disabled={previewingVoice === v.id}
                  className="p-2 rounded-lg bg-[#24263a] hover:bg-cyan-600 text-gray-300 hover:text-white transition-colors"
                  title="Preview Voice"
                >
                  {previewingVoice === v.id ? (
                    <Loader2 className="w-3.5 h-3.5 animate-spin text-cyan-400" />
                  ) : (
                    <Play className="w-3.5 h-3.5" />
                  )}
                </button>
              </div>
            ))}
          </div>
        </div>

        {/* Personal Dictionary Management */}
        <div className="p-4 rounded-2xl bg-[#141522] border border-[#24263a] space-y-3">
          <div className="flex items-center gap-2 text-xs font-semibold text-gray-200">
            <BookOpen className="w-4 h-4 text-violet-400" />
            <span>Personal Developer Dictionary</span>
          </div>

          {/* Add Term Form */}
          <form onSubmit={handleAddTerm} className="flex gap-2">
            <input
              type="text"
              value={newTerm}
              onChange={(e) => setNewTerm(e.target.value)}
              placeholder="e.g. TypeScript, Zustand, Tauri, GraphQL"
              className="flex-1 px-3 py-2 rounded-xl bg-[#1c1d2e] border border-[#2d2f47] text-gray-200 text-xs font-mono focus:outline-none focus:border-violet-500"
            />
            <button
              type="submit"
              className="flex items-center gap-1.5 px-3 py-2 rounded-xl bg-violet-600 hover:bg-violet-500 text-white text-xs font-medium transition-colors"
            >
              <Plus className="w-3.5 h-3.5" />
              <span>Add</span>
            </button>
          </form>

          {/* Term Badges */}
          <div className="flex flex-wrap gap-2 pt-1 max-h-36 overflow-y-auto">
            {dictionary.map((term) => (
              <span
                key={term}
                className="flex items-center gap-1.5 px-2.5 py-1 rounded-lg bg-[#1c1e2f] border border-[#2f324d] text-xs font-mono text-violet-200"
              >
                <span>{term}</span>
                <button
                  type="button"
                  onClick={() => void removeDictionaryTerm(term)}
                  className="text-gray-500 hover:text-rose-400 transition-colors"
                >
                  <Trash2 className="w-3 h-3" />
                </button>
              </span>
            ))}
          </div>
        </div>

        {/* Provider Selection */}
        <div className="p-4 rounded-2xl bg-[#141522] border border-[#24263a] space-y-3">
          <div className="flex items-center justify-between">
            <label className="text-xs font-semibold text-gray-300 block">AI Engine & Model Provider</label>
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
            <span className="text-[10px] text-gray-400">Stored locally in encrypted settings</span>
          </div>
          <div className="relative">
            <Key className="w-4 h-4 text-gray-500 absolute left-3.5 top-3" />
            <input
              type="password"
              value={settings.api_key}
              onChange={(e) => setSettings({ ...settings, api_key: e.target.value })}
              placeholder="Paste provider API key here..."
              className="w-full pl-10 pr-4 py-2.5 rounded-xl bg-[#1c1d2e] border border-[#2d2f47] text-gray-200 focus:outline-none focus:border-violet-500 font-mono text-xs"
            />
          </div>

          {/* Action Buttons: Fetch Models & Test Connection */}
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
                ⚡ {latencyMs}ms latency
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
              {testResult.success ? (
                <Check className="w-3.5 h-3.5" />
              ) : (
                <AlertCircle className="w-3.5 h-3.5" />
              )}
              <span className="truncate max-w-sm">{testResult.message}</span>
            </div>
          )}
        </div>

        {/* Role-Based Dynamic Model Routing */}
        <div className="p-4 rounded-2xl bg-[#141522] border border-[#24263a] space-y-4">
          <div className="flex items-center justify-between">
            <div>
              <label className="text-xs font-semibold text-gray-200 block">Role-Based Dynamic Model Routing</label>
              <p className="text-[11px] text-gray-400 mt-0.5">
                Dex routes requests to specialized models for the active provider ({PROVIDER_PRESETS[settings.provider]?.label || settings.provider}).
              </p>
            </div>
            <span className="text-[10px] px-2 py-0.5 rounded bg-violet-500/20 text-violet-300 border border-violet-500/30 uppercase font-mono">
              Role Routing
            </span>
          </div>

          {/* Datalist for discovered models */}
          <datalist id="discovered-models-list">
            {availableModels.map((m) => (
              <option key={m.id} value={m.id}>
                {m.name} {m.context_length ? `(${Math.round(m.context_length / 1000)}k)` : ''}
              </option>
            ))}
          </datalist>

          <div className="grid grid-cols-1 sm:grid-cols-2 gap-3.5 text-xs">
            {/* 1. Default Model */}
            <div className="p-3 rounded-xl bg-[#1a1b2b] border border-[#2c2f48] space-y-1.5">
              <div className="flex items-center justify-between">
                <span className="font-semibold text-gray-200">Default / Conversational</span>
                <span className="text-[10px] text-cyan-400 font-mono">Fast Turns</span>
              </div>
              <p className="text-[10px] text-gray-400">Low-latency queries, spoken voice answers, and simple plans.</p>
              <input
                type="text"
                list="discovered-models-list"
                value={settings.model}
                onChange={(e) => setSettings({ ...settings, model: e.target.value })}
                placeholder="e.g. llama-3.3-70b-versatile, gpt-4o-mini, grok-2"
                className="w-full px-2.5 py-1.5 rounded-lg bg-[#12131f] border border-[#2b2d42] text-gray-200 font-mono text-xs focus:outline-none focus:border-violet-500"
              />
            </div>

            {/* 2. Script & Automation Model */}
            <div className="p-3 rounded-xl bg-[#1a1b2b] border border-[#2c2f48] space-y-1.5">
              <div className="flex items-center justify-between">
                <span className="font-semibold text-gray-200">Script & Heavy Tasks</span>
                <span className="text-[10px] text-amber-400 font-mono">Reasoning</span>
              </div>
              <p className="text-[10px] text-gray-400">PowerShell synthesis, self-engineering scripts, and debugging.</p>
              <input
                type="text"
                list="discovered-models-list"
                value={settings.script_model || ''}
                onChange={(e) => setSettings({ ...settings, script_model: e.target.value })}
                placeholder="e.g. llama-3.3-70b-versatile, claude-3.5-sonnet"
                className="w-full px-2.5 py-1.5 rounded-lg bg-[#12131f] border border-[#2b2d42] text-gray-200 font-mono text-xs focus:outline-none focus:border-violet-500"
              />
            </div>

            {/* 3. Screen Vision Model */}
            <div className="p-3 rounded-xl bg-[#1a1b2b] border border-[#2c2f48] space-y-1.5">
              <div className="flex items-center justify-between">
                <span className="font-semibold text-gray-200">Screen Vision & Perception</span>
                <span className="text-[10px] text-emerald-400 font-mono">Multimodal</span>
              </div>
              <p className="text-[10px] text-gray-400">Desktop screenshots, OCR, and coordinate visual grounding.</p>
              <input
                type="text"
                list="discovered-models-list"
                value={settings.vision_model || ''}
                onChange={(e) => setSettings({ ...settings, vision_model: e.target.value })}
                placeholder="e.g. llama-3.2-11b-vision-preview, gemini-2.0-flash"
                className="w-full px-2.5 py-1.5 rounded-lg bg-[#12131f] border border-[#2b2d42] text-gray-200 font-mono text-xs focus:outline-none focus:border-violet-500"
              />
            </div>

            {/* 4. Deep Web Research Model */}
            <div className="p-3 rounded-xl bg-[#1a1b2b] border border-[#2c2f48] space-y-1.5">
              <div className="flex items-center justify-between">
                <span className="font-semibold text-gray-200">Deep Web Research</span>
                <span className="text-[10px] text-violet-400 font-mono">Synthesis</span>
              </div>
              <p className="text-[10px] text-gray-400">Multi-source web searches and comprehensive summaries.</p>
              <input
                type="text"
                list="discovered-models-list"
                value={settings.research_model || ''}
                onChange={(e) => setSettings({ ...settings, research_model: e.target.value })}
                placeholder="e.g. deepseek-reasoner, llama-3.3-70b-versatile"
                className="w-full px-2.5 py-1.5 rounded-lg bg-[#12131f] border border-[#2b2d42] text-gray-200 font-mono text-xs focus:outline-none focus:border-violet-500"
              />
            </div>
          </div>
        </div>

        {/* Base URL (Optional / Override) */}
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
            onChange={(e) => setSettings({ ...settings, base_url: e.target.value })}
            placeholder="https://api.x.ai/v1 or custom proxy"
            className="w-full px-3 py-2.5 rounded-xl bg-[#1c1d2e] border border-[#2d2f47] text-gray-200 focus:outline-none focus:border-violet-500 font-mono text-xs"
          />
        </div>

        {/* Laya System 1 Decision Engine */}
        <div className="p-4 rounded-2xl bg-[#141522] border border-[#24263a] space-y-4">
          <div className="flex items-center justify-between">
            <div className="flex items-center gap-2">
              <Sparkles className="w-4 h-4 text-emerald-400" />
              <div>
                <label className="text-xs font-semibold text-gray-200 block">Laya System 1 Decision Engine</label>
                <p className="text-[11px] text-gray-400">Non-autoregressive ModernBERT model for ultra-fast (20ms) intent routing and risk scoring.</p>
              </div>
            </div>
            <label className="relative inline-flex items-center cursor-pointer">
              <input
                type="checkbox"
                checked={settings.laya_enabled !== false}
                onChange={(e) => setSettings({ ...settings, laya_enabled: e.target.checked })}
                className="sr-only peer"
              />
              <div className="w-9 h-5 bg-[#1c1d2e] border border-[#2d2f47] peer-focus:outline-none rounded-full peer peer-checked:after:translate-x-full peer-checked:after:border-white after:content-[''] after:absolute after:top-[2px] after:left-[2px] after:bg-gray-400 peer-checked:after:bg-white after:border-gray-300 after:border after:rounded-full after:h-4 after:w-4 after:transition-all peer-checked:bg-emerald-600 peer-checked:border-emerald-500"></div>
            </label>
          </div>

          <div className="space-y-3 pt-1 border-t border-[#1e2030]">
            <div>
              <span className="text-[11px] text-gray-400 block mb-1">Decision Endpoint (Local / Sidecar)</span>
              <div className="flex gap-2">
                <input
                  type="text"
                  value={settings.laya_endpoint || 'http://127.0.0.1:8000/api/decide'}
                  onChange={(e) => setSettings({ ...settings, laya_endpoint: e.target.value })}
                  placeholder="http://127.0.0.1:8000/api/decide"
                  className="flex-1 px-3 py-2 rounded-xl bg-[#1c1d2e] border border-[#2d2f47] text-gray-200 font-mono text-xs focus:outline-none focus:border-emerald-500"
                />
                <button
                  type="button"
                  onClick={handleTestLaya}
                  disabled={testingLaya}
                  className="px-3 py-2 rounded-xl bg-[#1c1d2e] hover:bg-[#25283d] text-emerald-300 text-xs font-medium border border-emerald-500/30 transition-all flex items-center gap-1.5 cursor-pointer disabled:opacity-50"
                >
                  {testingLaya ? <Loader2 className="w-3.5 h-3.5 animate-spin" /> : <ShieldCheck className="w-3.5 h-3.5 text-emerald-400" />}
                  <span>Test Laya</span>
                </button>
              </div>
            </div>

            {layaResult && (
              <div
                className={`p-2.5 rounded-xl text-xs flex items-center gap-2 ${
                  layaResult.success
                    ? 'bg-emerald-950/30 border border-emerald-500/30 text-emerald-300'
                    : 'bg-rose-950/30 border border-rose-500/30 text-rose-300'
                }`}
              >
                {layaResult.success ? <Check className="w-3.5 h-3.5" /> : <AlertCircle className="w-3.5 h-3.5" />}
                <span>{layaResult.message}</span>
              </div>
            )}

            <div>
              <div className="flex items-center justify-between text-[11px] text-gray-400 mb-1">
                <span>Confidence Threshold: {Math.round((settings.laya_confidence_threshold || 0.80) * 100)}%</span>
                <span className="text-[10px] text-gray-500">Determines fast deterministic dispatch vs ReAct fallback</span>
              </div>
              <input
                type="range"
                min="0.50"
                max="0.95"
                step="0.05"
                value={settings.laya_confidence_threshold || 0.80}
                onChange={(e) => setSettings({ ...settings, laya_confidence_threshold: parseFloat(e.target.value) })}
                className="w-full accent-emerald-500 bg-[#1c1d2e] h-1.5 rounded-lg appearance-none cursor-pointer"
              />
            </div>
          </div>
        </div>

        {/* Hotkeys */}
        <div className="p-4 rounded-2xl bg-[#141522] border border-[#24263a] space-y-3">
          <label className="text-xs font-semibold text-gray-300 block">Global Hotkeys</label>
          <div className="grid grid-cols-2 gap-3">
            <div>
              <span className="text-[11px] text-gray-400 block mb-1">Smart Dictation</span>
              <input
                type="text"
                value="F8 (Push-to-Talk / Toggle)"
                readOnly
                className="w-full px-3 py-2 rounded-xl bg-[#1c1d2e] border border-[#2d2f47] text-gray-400 font-mono text-xs cursor-not-allowed"
              />
            </div>
            <div>
              <span className="text-[11px] text-gray-400 block mb-1">Voice Assistant</span>
              <input
                type="text"
                value="F9 (Push-to-Talk / Toggle)"
                readOnly
                className="w-full px-3 py-2 rounded-xl bg-[#1c1d2e] border border-[#2d2f47] text-gray-400 font-mono text-xs cursor-not-allowed"
              />
            </div>
          </div>
        </div>

        {/* Save Button */}
        <div className="pt-2">
          <button
            onClick={handleSave}
            className="flex items-center gap-2 px-6 py-2.5 rounded-xl bg-violet-600 hover:bg-violet-500 text-white font-medium transition-colors shadow-lg shadow-violet-600/30 cursor-pointer"
          >
            {saved ? <Check className="w-4 h-4" /> : <Save className="w-4 h-4" />}
            {saved ? 'Settings Saved' : 'Save Settings'}
          </button>
        </div>
      </div>
    </div>
  );
};
