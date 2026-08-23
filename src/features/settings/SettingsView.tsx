// Settings & Model Provider View

import React, { useState, useEffect } from 'react';
import { Settings, Save, Key, Cpu, Sparkles, Check, Mic, BookOpen, Plus, Trash2 } from 'lucide-react';
import { tauriService } from '../../services/tauri';
import { useVoiceStore } from '../../stores/voiceStore';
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

  useEffect(() => {
    tauriService.getAppSettings().then((s) => {
      if (s) setSettings(s);
    });
    void fetchDictionary();
    void fetchProfile();
  }, [fetchDictionary, fetchProfile]);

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
          Settings & Configuration
        </h2>
        <p className="text-xs text-gray-400 mt-0.5">
          Configure AI provider endpoints, smart dictation rules, and local technical dictionary.
        </p>
      </div>

      <div className="space-y-6 max-w-2xl text-xs">
        {/* Smart Dictation Formatting Profile */}
        <div className="p-4 rounded-2xl bg-[#141522] border border-[#24263a] space-y-4">
          <div className="flex items-center gap-2">
            <Mic className="w-4 h-4 text-cyan-400" />
            <h3 className="text-xs font-semibold text-gray-200">Smart Dictation Rules</h3>
          </div>

          <div className="grid grid-cols-2 gap-4">
            <label className="flex items-center gap-2.5 cursor-pointer">
              <input
                type="checkbox"
                checked={profile.spoken_punctuation}
                onChange={(e) => void updateProfile({ spoken_punctuation: e.target.checked })}
                className="w-4 h-4 rounded border-gray-700 bg-[#1c1d2e] text-cyan-500 focus:ring-0"
              />
              <span className="text-gray-300">Spoken Punctuation ("comma" → ",")</span>
            </label>

            <label className="flex items-center gap-2.5 cursor-pointer">
              <input
                type="checkbox"
                checked={profile.remove_fillers}
                onChange={(e) => void updateProfile({ remove_fillers: e.target.checked })}
                className="w-4 h-4 rounded border-gray-700 bg-[#1c1d2e] text-cyan-500 focus:ring-0"
              />
              <span className="text-gray-300">Remove Fillers ("um", "uh")</span>
            </label>

            <label className="flex items-center gap-2.5 cursor-pointer">
              <input
                type="checkbox"
                checked={profile.auto_capitalize}
                onChange={(e) => void updateProfile({ auto_capitalize: e.target.checked })}
                className="w-4 h-4 rounded border-gray-700 bg-[#1c1d2e] text-cyan-500 focus:ring-0"
              />
              <span className="text-gray-300">Auto-Capitalize Sentences</span>
            </label>

            <div className="space-y-1">
              <span className="text-[11px] text-gray-400 block">Developer Casing</span>
              <select
                value={profile.dev_case_mode}
                onChange={(e) => void updateProfile({ dev_case_mode: e.target.value as DevCaseMode })}
                className="w-full px-2.5 py-1.5 rounded-lg bg-[#1c1d2e] border border-[#2d2f47] text-gray-200 text-xs focus:outline-none focus:border-cyan-500"
              >
                <option value="normal">Normal Prose</option>
                <option value="camel_case">camelCase</option>
                <option value="snake_case">snake_case</option>
                <option value="pascal_case">PascalCase</option>
                <option value="kebab_case">kebab-case</option>
              </select>
            </div>
          </div>
        </div>

        {/* Local Personal Dictionary */}
        <div className="p-4 rounded-2xl bg-[#141522] border border-[#24263a] space-y-4">
          <div className="flex items-center justify-between">
            <div className="flex items-center gap-2">
              <BookOpen className="w-4 h-4 text-emerald-400" />
              <h3 className="text-xs font-semibold text-gray-200">Personal Dictionary</h3>
            </div>
            <span className="text-[10px] text-gray-400 bg-[#1c1d2e] px-2 py-0.5 rounded-full border border-gray-800">
              Local-Only (Zero Cloud Egress)
            </span>
          </div>

          <p className="text-[11px] text-gray-400">
            Define custom domain vocabulary, library names, and proper nouns.
          </p>

          <form onSubmit={handleAddTerm} className="flex gap-2">
            <input
              type="text"
              value={newTerm}
              onChange={(e) => setNewTerm(e.target.value)}
              placeholder="e.g. Kubernetes, PostgreSQL, Zustand..."
              className="flex-1 px-3 py-2 rounded-xl bg-[#1c1d2e] border border-[#2d2f47] text-gray-200 focus:outline-none focus:border-emerald-500 text-xs"
            />
            <button
              type="submit"
              disabled={!newTerm.trim()}
              className="px-3.5 py-2 rounded-xl bg-emerald-600 hover:bg-emerald-500 disabled:opacity-40 text-white font-medium flex items-center gap-1.5 transition-colors"
            >
              <Plus className="w-3.5 h-3.5" />
              Add Term
            </button>
          </form>

          {/* Dictionary Term Badges */}
          <div className="flex flex-wrap gap-2 pt-1 max-h-36 overflow-y-auto">
            {dictionary.length === 0 ? (
              <span className="text-gray-500 text-[11px] italic">No custom terms added yet.</span>
            ) : (
              dictionary.map((term) => (
                <span
                  key={term}
                  className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-lg bg-[#1a1c2b] border border-[#2e3149] text-gray-200 text-xs font-mono"
                >
                  {term}
                  <button
                    type="button"
                    onClick={() => void removeDictionaryTerm(term)}
                    className="text-gray-500 hover:text-rose-400 transition-colors"
                    title={`Delete ${term}`}
                  >
                    <Trash2 className="w-3 h-3" />
                  </button>
                </span>
              ))
            )}
          </div>
        </div>

        {/* Provider Selection */}
        <div className="p-4 rounded-2xl bg-[#141522] border border-[#24263a] space-y-3">
          <label className="text-xs font-semibold text-gray-300 block">AI Provider</label>
          <select
            value={settings.provider}
            onChange={(e) => setSettings({ ...settings, provider: e.target.value })}
            className="w-full px-3 py-2.5 rounded-xl bg-[#1c1d2e] border border-[#2d2f47] text-gray-200 focus:outline-none focus:border-violet-500"
          >
            <option value="openai">OpenAI (GPT-4o, o3-mini)</option>
            <option value="gemini">Google Gemini (Gemini 2.5 Flash / Pro)</option>
            <option value="anthropic">Anthropic Claude (Claude 3.7 Sonnet)</option>
            <option value="groq">Groq Cloud (Llama 3.3 70B)</option>
            <option value="ollama">Ollama (Local)</option>
            <option value="custom">Custom OpenAI-Compatible</option>
          </select>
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
              <span className="text-[11px] text-gray-400 block mb-1">Chat Toggle</span>
              <input
                type="text"
                value={settings.hotkey}
                onChange={(e) => setSettings({ ...settings, hotkey: e.target.value })}
                className="w-full px-3 py-2 rounded-xl bg-[#1c1d2e] border border-[#2d2f47] text-gray-200 font-mono text-xs"
              />
            </div>
            <div>
              <span className="text-[11px] text-gray-400 block mb-1">Voice Hotkey</span>
              <input
                type="text"
                value={settings.voice_hotkey}
                onChange={(e) => setSettings({ ...settings, voice_hotkey: e.target.value })}
                className="w-full px-3 py-2 rounded-xl bg-[#1c1d2e] border border-[#2d2f47] text-gray-200 font-mono text-xs"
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
