// Settings & Model Provider View

import React, { useState, useEffect } from 'react';
import { Settings, Save, Key, Cpu, Sparkles, Check } from 'lucide-react';
import { tauriService } from '../../services/tauri';
import { AppSettings } from '../../types/settings';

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

  useEffect(() => {
    tauriService.getAppSettings().then((s) => {
      if (s) setSettings(s);
    });
  }, []);

  const handleSave = async () => {
    await tauriService.saveAppSettings(settings);
    setSaved(true);
    setTimeout(() => setSaved(false), 2500);
  };

  return (
    <div className="flex flex-col h-full bg-[#0e0f17] text-gray-200 p-6 space-y-6 overflow-y-auto">
      <div>
        <h2 className="text-base font-bold text-gray-100 flex items-center gap-2">
          <Settings className="w-5 h-5 text-violet-400" />
          Settings & Model Configuration
        </h2>
        <p className="text-xs text-gray-400 mt-0.5">
          Configure AI provider endpoints, API keys, and hotkeys.
        </p>
      </div>

      <div className="space-y-4 max-w-2xl text-xs">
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
