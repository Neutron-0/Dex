import React, { useState } from 'react';
import { Mic, Volume2, Play, Loader2, BookOpen, Plus, Trash2 } from 'lucide-react';
import { ttsService, NEURAL_VOICES } from '../../services/ttsService';
import type { DevCaseMode, LanguageProfile } from '../../types/voice';

interface VoiceSettingsSectionProps {
  profile: LanguageProfile;
  dictionary: string[];
  onUpdateProfile: (patch: Partial<LanguageProfile>) => Promise<void>;
  onAddDictionaryTerm: (term: string) => Promise<void>;
  onRemoveDictionaryTerm: (term: string) => Promise<void>;
}

export const VoiceSettingsSection: React.FC<VoiceSettingsSectionProps> = ({
  profile,
  dictionary,
  onUpdateProfile,
  onAddDictionaryTerm,
  onRemoveDictionaryTerm,
}) => {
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
      await ttsService.speak(
        'Hello! I am Dex, your ambient AI desktop companion. Ready for your command.',
        voiceId
      );
    } catch (e) {
      console.warn('Voice preview failed:', e);
    } finally {
      setPreviewingVoice(null);
    }
  };

  const handleAddTerm = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!newTerm.trim()) return;
    await onAddDictionaryTerm(newTerm.trim());
    setNewTerm('');
  };

  return (
    <>
      {/* Smart Dictation Profile Card */}
      <div className="p-4 rounded-2xl bg-[#141522] border border-[#24263a] space-y-4">
        <div className="flex items-center gap-2 text-xs font-semibold text-gray-200">
          <Mic className="w-4 h-4 text-violet-400" />
          <span>Smart Dictation Profile</span>
        </div>

        <div className="grid grid-cols-1 sm:grid-cols-2 gap-3 text-xs">
          <label className="flex items-center gap-2.5 p-3 rounded-xl bg-[#1a1b2b] border border-[#2c2f48] cursor-pointer">
            <input
              type="checkbox"
              checked={profile.remove_fillers}
              onChange={(e) => void onUpdateProfile({ remove_fillers: e.target.checked })}
              className="rounded border-gray-700 bg-[#10111a] text-violet-500 focus:ring-0"
            />
            <span>Auto-Remove Fillers (um, uh, like)</span>
          </label>

          <label className="flex items-center gap-2.5 p-3 rounded-xl bg-[#1a1b2b] border border-[#2c2f48] cursor-pointer">
            <input
              type="checkbox"
              checked={profile.spoken_punctuation}
              onChange={(e) => void onUpdateProfile({ spoken_punctuation: e.target.checked })}
              className="rounded border-gray-700 bg-[#10111a] text-violet-500 focus:ring-0"
            />
            <span>Spoken Punctuation (comma, period)</span>
          </label>

          <label className="flex items-center gap-2.5 p-3 rounded-xl bg-[#1a1b2b] border border-[#2c2f48] cursor-pointer">
            <input
              type="checkbox"
              checked={profile.auto_capitalize}
              onChange={(e) => void onUpdateProfile({ auto_capitalize: e.target.checked })}
              className="rounded border-gray-700 bg-[#10111a] text-violet-500 focus:ring-0"
            />
            <span>Sentence Capitalization</span>
          </label>
        </div>

        <div className="space-y-1.5 pt-1">
          <label className="text-[11px] font-medium text-gray-400">Default Code Casing Mode</label>
          <div className="grid grid-cols-4 gap-2 text-xs">
            {(['normal', 'camel_case', 'snake_case', 'kebab_case'] as DevCaseMode[]).map((mode) => (
              <button
                key={mode}
                type="button"
                onClick={() => void onUpdateProfile({ dev_case_mode: mode })}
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

      {/* Neural Voice Studio */}
      <div className="p-4 rounded-2xl bg-[#141522] border border-[#24263a] space-y-3">
        <div className="flex items-center justify-between">
          <div className="flex items-center gap-2 text-xs font-semibold text-gray-200">
            <Volume2 className="w-4 h-4 text-cyan-400" />
            <span>Studio Human Neural Voice (Zero-Subscription)</span>
          </div>
          <span className="text-[11px] text-cyan-400 font-medium">Edge Neural Engine</span>
        </div>
        <p className="text-gray-400 text-[11px]">
          High-fidelity natural human neural voice synthesis with real-time waveform modulation. Completely free with
          zero paid API subscriptions.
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

        <div className="flex flex-wrap gap-2 pt-1 max-h-36 overflow-y-auto">
          {dictionary.map((term) => (
            <span
              key={term}
              className="flex items-center gap-1.5 px-2.5 py-1 rounded-lg bg-[#1c1e2f] border border-[#2f324d] text-xs font-mono text-violet-200"
            >
              <span>{term}</span>
              <button
                type="button"
                onClick={() => void onRemoveDictionaryTerm(term)}
                className="text-gray-500 hover:text-rose-400 transition-colors"
              >
                <Trash2 className="w-3 h-3" />
              </button>
            </span>
          ))}
        </div>
      </div>
    </>
  );
};
