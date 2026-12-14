import React, { useEffect, useRef, useState } from 'react';
import { Mic, Volume2, Play, Loader2, BookOpen, Plus, Trash2 } from 'lucide-react';
import {
  ttsService,
  NEURAL_VOICES,
  PIPER_VOICES,
  VOICE_AUDITION_TEXT,
  TTSVoiceOption,
  TtsEngine,
  TtsStatus,
} from '../../services/ttsService';
import { tauriService } from '../../services/tauri';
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
  const [engine, setEngine] = useState<TtsEngine>(ttsService.getEngine());
  const [rate, setRate] = useState<number>(ttsService.getRate());
  const [ttsStatus, setTtsStatus] = useState<TtsStatus | null>(null);
  const [windowsVoices, setWindowsVoices] = useState<TTSVoiceOption[]>([]);
  const [previewError, setPreviewError] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    void ttsService
      .getStatus()
      .then((s) => {
        if (!cancelled) setTtsStatus(s);
      })
      // A failed probe must not escape as an unhandled rejection.
      .catch(() => undefined);
    void tauriService
      .listNativeVoices()
      .then((list) => {
        if (cancelled) return;
        setWindowsVoices(
          list.map((v) => ({
            id: v.id,
            name: v.name,
            gender: v.gender === 'Female' ? 'female' : 'male',
            accent: v.lang,
            description: v.description,
          }))
        );
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
    };
  }, []);

  const handleSelectEngine = (next: TtsEngine) => {
    ttsService.setEngine(next);
    setEngine(next);
    const defaultVoice =
      next === 'piper'
        ? 'en_US-lessac-medium'
        : next === 'edge'
          ? 'en-US-ChristopherNeural'
          : windowsVoices[0]?.id || 'Microsoft David Desktop';
    ttsService.setVoice(defaultVoice);
    setSelectedVoice(defaultVoice);
  };

  const handleRateChange = (value: number) => {
    ttsService.setRate(value);
    setRate(value);
  };

  const handleSelectVoice = (voiceId: string) => {
    ttsService.setVoice(voiceId);
    setSelectedVoice(voiceId);
  };

  // Preview sequence: a stale preview finishing must not clear the newer
  // preview's spinner or overwrite its result/error.
  const previewSeqRef = useRef(0);

  const handlePreviewVoice = async (voiceId: string) => {
    const seq = ++previewSeqRef.current;
    setPreviewingVoice(voiceId);
    setPreviewError(null);
    try {
      // Preview goes through the exact selected engine + voice — the same
      // path normal assistant speech uses. No fake preview.
      const spoke = await ttsService.speak(VOICE_AUDITION_TEXT, voiceId, engine);
      if (seq !== previewSeqRef.current) return;
      if (!spoke) {
        setPreviewError(
          'No speech engine produced audio for this voice. Install Piper (scripts/setup-piper.ps1), allow cloud egress for Edge Neural, or pick a Windows voice.'
        );
      }
    } catch (e) {
      if (seq !== previewSeqRef.current) return;
      setPreviewError(String(e));
    } finally {
      if (seq === previewSeqRef.current) {
        setPreviewingVoice(null);
      }
    }
  };

  const handleAddTerm = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!newTerm.trim()) return;
    try {
      await onAddDictionaryTerm(newTerm.trim());
    } catch {
      // The store records the error; keep the input so the user can retry
      // instead of losing what they typed.
      return;
    }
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
              onChange={(e) => {
                void onUpdateProfile({ remove_fillers: e.target.checked }).catch(() => undefined);
              }}
              className="rounded border-gray-700 bg-[#10111a] text-violet-500 focus:ring-0"
            />
            <span>Auto-Remove Fillers (um, uh, like)</span>
          </label>

          <label className="flex items-center gap-2.5 p-3 rounded-xl bg-[#1a1b2b] border border-[#2c2f48] cursor-pointer">
            <input
              type="checkbox"
              checked={profile.spoken_punctuation}
              onChange={(e) => {
                void onUpdateProfile({ spoken_punctuation: e.target.checked }).catch(() => undefined);
              }}
              className="rounded border-gray-700 bg-[#10111a] text-violet-500 focus:ring-0"
            />
            <span>Spoken Punctuation (comma, period)</span>
          </label>

          <label className="flex items-center gap-2.5 p-3 rounded-xl bg-[#1a1b2b] border border-[#2c2f48] cursor-pointer">
            <input
              type="checkbox"
              checked={profile.auto_capitalize}
              onChange={(e) => {
                void onUpdateProfile({ auto_capitalize: e.target.checked }).catch(() => undefined);
              }}
              className="rounded border-gray-700 bg-[#10111a] text-violet-500 focus:ring-0"
            />
            <span>Sentence Capitalization</span>
          </label>
        </div>

        <div className="space-y-1.5 pt-1">
          <label className="text-[11px] font-medium text-gray-400">Default Code Casing Mode</label>
          <div className="grid grid-cols-3 gap-2 text-xs">
            {(['normal', 'camel_case', 'snake_case', 'kebab_case', 'pascal_case', 'auto'] as DevCaseMode[]).map((mode) => (
              <button
                key={mode}
                type="button"
                onClick={() => {
                  void onUpdateProfile({ dev_case_mode: mode }).catch(() => undefined);
                }}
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

      {/* Voice Studio: engine + voice audition */}
      <div className="p-4 rounded-2xl bg-[#141522] border border-[#24263a] space-y-3">
        <div className="flex items-center justify-between">
          <div className="flex items-center gap-2 text-xs font-semibold text-gray-200">
            <Volume2 className="w-4 h-4 text-cyan-400" />
            <span>Voice Studio — spoken assistant voice</span>
          </div>
          <span className="text-[11px] text-cyan-400 font-medium">
            {engine === 'edge' ? 'Edge Neural (cloud, free)' : engine === 'piper' ? 'Piper (local neural)' : engine === 'windows' ? 'Windows SAPI (local)' : 'Auto (local first)'}
          </span>
        </div>
        <p className="text-gray-400 text-[11px]">
          Pick the engine that actually speaks. <span className="text-gray-200">Auto</span> uses local Piper when
          installed, otherwise Windows voices. <span className="text-gray-200">Edge Neural</span> is free and natural
          but sends text to Microsoft's speech service (disabled in local-only mode). Preview plays the exact
          selected engine and voice.
        </p>

        <div className="grid grid-cols-2 sm:grid-cols-4 gap-2 pt-1">
          {(
            [
              ['auto', 'Auto (local)'],
              ['piper', 'Piper local'],
              ['edge', 'Edge Neural'],
              ['windows', 'Windows'],
            ] as [TtsEngine, string][]
          ).map(([key, label]) => (
            <button
              key={key}
              type="button"
              onClick={() => handleSelectEngine(key)}
              className={`px-2.5 py-2 rounded-xl border text-[11px] font-medium transition-all ${
                engine === key
                  ? 'bg-cyan-500/15 border-cyan-500 text-cyan-200'
                  : 'bg-[#1c1d2e] border-[#2d2f47] text-gray-400 hover:text-gray-200 hover:border-[#3d4160]'
              }`}
            >
              {label}
            </button>
          ))}
        </div>

        <p className="text-[10px] text-gray-500">
          {ttsStatus === null
            ? 'Checking installed voice engines…'
            : ttsStatus.piper_available
              ? `Piper installed (${ttsStatus.piper_voices.length} voice(s) on disk). Fully offline.`
              : 'Piper not installed — run scripts/setup-piper.ps1 for an offline natural voice. Windows voices are robotic by comparison.'}
        </p>

        <div className="flex items-center gap-3 pt-1">
          <span className="text-[11px] text-gray-400 w-24 shrink-0">Speech rate {rate.toFixed(2)}×</span>
          <input
            type="range"
            min={0.7}
            max={1.3}
            step={0.05}
            value={rate}
            onChange={(e) => handleRateChange(Number(e.target.value))}
            className="flex-1 accent-cyan-500"
          />
        </div>

        <div className="grid grid-cols-1 sm:grid-cols-2 gap-2.5 pt-1">
          {(engine === 'edge'
            ? NEURAL_VOICES
            : engine === 'piper'
              ? PIPER_VOICES
              : windowsVoices.length > 0
                ? windowsVoices
                : NEURAL_VOICES
          ).map((v) => {
            const piperMissing =
              engine === 'piper' && ttsStatus !== null && !ttsStatus.piper_voices.includes(`${v.id}.onnx`);
            return (
              <div
                key={v.id}
                role="radio"
                aria-checked={selectedVoice === v.id}
                aria-label={`Select voice ${v.name}`}
                tabIndex={0}
                onClick={() => handleSelectVoice(v.id)}
                onKeyDown={(e) => {
                  if (e.key === 'Enter' || e.key === ' ') {
                    e.preventDefault();
                    handleSelectVoice(v.id);
                  }
                }}
                className={`flex items-center justify-between p-3 rounded-xl border cursor-pointer transition-all focus:outline-none focus:ring-2 focus:ring-cyan-400/60 ${
                  selectedVoice === v.id
                    ? 'bg-cyan-500/10 border-cyan-500 text-cyan-200 shadow-sm shadow-cyan-500/20'
                    : 'bg-[#1a1b2b] border-[#2c2f48] text-gray-300 hover:border-gray-600'
                } ${piperMissing ? 'opacity-50' : ''}`}
              >
                <div className="space-y-0.5">
                  <div className="flex items-center gap-2">
                    <span className="text-xs font-semibold text-gray-100">{v.name}</span>
                    <span className="text-[9px] px-1.5 py-0.5 rounded bg-gray-800 text-gray-400 font-mono">
                      {v.accent}
                    </span>
                    {piperMissing && (
                      <span className="text-[9px] px-1.5 py-0.5 rounded bg-amber-500/15 text-amber-300 border border-amber-500/30 font-mono">
                        not downloaded
                      </span>
                    )}
                  </div>
                  <p className="text-[10px] text-gray-400">{v.description}</p>
                </div>
                <button
                  type="button"
                  onClick={(e) => {
                    e.stopPropagation();
                    void handlePreviewVoice(v.id);
                  }}
                  disabled={previewingVoice === v.id || piperMissing}
                  className="p-2 rounded-lg bg-[#24263a] hover:bg-cyan-600 text-gray-300 hover:text-white transition-colors disabled:opacity-50"
                  title="Preview this exact voice"
                  aria-label={`Preview voice ${v.name}`}
                >
                  {previewingVoice === v.id ? (
                    <Loader2 className="w-3.5 h-3.5 animate-spin text-cyan-400" />
                  ) : (
                    <Play className="w-3.5 h-3.5" />
                  )}
                </button>
              </div>
            );
          })}
        </div>
        <p className="text-[10px] text-gray-500">
          Audition sentence: “{VOICE_AUDITION_TEXT}”
        </p>
        {previewError && (
          <p className="text-[11px] text-amber-300 bg-amber-500/10 border border-amber-500/30 rounded-lg px-3 py-2">
            {previewError}
          </p>
        )}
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
            maxLength={128}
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
                onClick={() => {
                  void onRemoveDictionaryTerm(term).catch(() => undefined);
                }}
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
