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
} from 'lucide-react';
import { tauriService } from '../../services/tauri';
import { useVoiceStore } from '../../stores/voiceStore';
import { usePrivacyStore } from '../../stores/privacyStore';
import { useOnboardingStore } from '../../stores/onboardingStore';
import { AppSettings } from '../../types/settings';
import type { DevCaseMode } from '../../types/voice';

export const SettingsView: React.FC = () => {
  const [settings, setSettings] = useState<AppSettings>({
    provider: 'openai',
    model: 'gpt-4o-mini',
    api_key: '',
    base_url: '',
    persona: '',
    auto_start: false,
    voice_language: 'en-us',
    hotkey: 'Ctrl+Shift+D',
    voice_hotkey: 'Ctrl+Shift+V',
  });
  const [saved, setSaved] = useState(false);
  const [newTerm, setNewTerm] = useState('');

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

  const handleSave = async () => {
    await tauriService.saveAppSettings(settings);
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
          <label className="text-xs font-semibold text-gray-300 block">LLM Provider</label>
          <div className="grid grid-cols-2 sm:grid-cols-4 gap-3">
            {(['openai', 'anthropic', 'gemini', 'ollama'] as const).map((p) => (
              <button
                key={p}
                type="button"
                onClick={() => setSettings({ ...settings, provider: p })}
                className={`flex items-center justify-center gap-2 py-2.5 px-3 rounded-xl border text-xs font-medium transition-colors ${
                  settings.provider === p
                    ? 'bg-violet-600/15 border-violet-500 text-violet-300'
                    : 'bg-[#1c1d2e] border-[#2d2f47] text-gray-400 hover:text-gray-200'
                }`}
              >
                <Cpu className="w-3.5 h-3.5" />
                <span className="capitalize">{p}</span>
              </button>
            ))}
          </div>
        </div>

        {/* Model Slug */}
        <div className="p-4 rounded-2xl bg-[#141522] border border-[#24263a] space-y-3">
          <label className="text-xs font-semibold text-gray-300 block">Model Name / Slug</label>
          <input
            type="text"
            value={settings.model}
            onChange={(e) => setSettings({ ...settings, model: e.target.value })}
            placeholder="e.g. gpt-4o-mini or gemini-2.5-flash"
            className="w-full px-3 py-2.5 rounded-xl bg-[#1c1d2e] border border-[#2d2f47] text-gray-200 focus:outline-none focus:border-violet-500 font-mono"
          />
        </div>

        {/* API Key */}
        <div className="p-4 rounded-2xl bg-[#141522] border border-[#24263a] space-y-3">
          <label className="text-xs font-semibold text-gray-300 block">API Key</label>
          <div className="relative">
            <Key className="w-4 h-4 text-gray-500 absolute left-3.5 top-3" />
            <input
              type="password"
              value={settings.api_key}
              onChange={(e) => setSettings({ ...settings, api_key: e.target.value })}
              placeholder="Paste API key here..."
              className="w-full pl-10 pr-4 py-2.5 rounded-xl bg-[#1c1d2e] border border-[#2d2f47] text-gray-200 focus:outline-none focus:border-violet-500 font-mono"
            />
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
                value="F8 (Push-to-Talk)"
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
            className="flex items-center gap-2 px-5 py-2.5 rounded-xl bg-violet-600 hover:bg-violet-500 text-white font-medium transition-colors shadow-lg shadow-violet-600/30"
          >
            {saved ? <Check className="w-4 h-4" /> : <Save className="w-4 h-4" />}
            {saved ? 'Settings Saved' : 'Save Settings'}
          </button>
        </div>
      </div>
    </div>
  );
};
