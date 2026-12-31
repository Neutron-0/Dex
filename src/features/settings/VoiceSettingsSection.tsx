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
          'No speech engine produced audio for this voice. Install Piper (scripts/setup-piper.ps1) or pick a Windows voice.'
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
      <div className="p-4 rounded-2xl bg-[var(--bg-surface)] border border-[var(--border-subtle)] space-y-4">
        <div className="flex items-center gap-2 text-xs font-semibold text-[var(--text-primary)]">
          <Mic className="w-4 h-4 text-[var(--accent)]" />
          <span>Smart Dictation Profile</span>
        </div>

        <div className="grid grid-cols-1 sm:grid-cols-2 gap-3 text-xs">
          <label className="flex items-center gap-2.5 p-3 rounded-xl bg-[var(--bg-elevated)] border border-[var(--border-subtle)] cursor-pointer">
            <input
              type="checkbox"
              checked={profile.remove_fillers}
              onChange={(e) => {
                void onUpdateProfile({ remove_fillers: e.target.checked }).catch(() => undefined);
              }}
              className="rounded border-gray-700 bg-[var(--bg-app)] text-[var(--accent)] focus:ring-0"
            />
            <span>Auto-Remove Fillers (um, uh, like)</span>
          </label>

          <label className="flex items-center gap-2.5 p-3 rounded-xl bg-[var(--bg-elevated)] border border-[var(--border-subtle)] cursor-pointer">
            <input
              type="checkbox"
              checked={profile.spoken_punctuation}
              onChange={(e) => {
                void onUpdateProfile({ spoken_punctuation: e.target.checked }).catch(() => undefined);
              }}
              className="rounded border-gray-700 bg-[var(--bg-app)] text-[var(--accent)] focus:ring-0"
            />
            <span>Spoken Punctuation (comma, period)</span>
          </label>

          <label className="flex items-center gap-2.5 p-3 rounded-xl bg-[var(--bg-elevated)] border border-[var(--border-subtle)] cursor-pointer">
            <input
              type="checkbox"
              checked={profile.auto_capitalize}
              onChange={(e) => {
                void onUpdateProfile({ auto_capitalize: e.target.checked }).catch(() => undefined);
              }}
              className="rounded border-gray-700 bg-[var(--bg-app)] text-[var(--accent)] focus:ring-0"
            />
            <span>Sentence Capitalization</span>
          </label>
        </div>

        <div className="space-y-1.5 pt-1">
          <label className="text-[11px] font-medium text-[var(--text-secondary)]">Default Code Casing Mode</label>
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
                    ? 'bg-[var(--accent-soft)] text-[var(--accent)] border-[var(--accent-border)]/40 font-semibold'
                    : 'bg-[var(--bg-input)] text-[var(--text-secondary)] border-[var(--border-subtle)] hover:text-[var(--text-primary)]'
                }`}
              >
                {mode}
              </button>
            ))}
          </div>
        </div>
      </div>

      {/* Voice Studio: engine + voice audition */}
      <div className="p-4 rounded-2xl bg-[var(--bg-surface)] border border-[var(--border-subtle)] space-y-3">
        <div className="flex items-center justify-between">
          <div className="flex items-center gap-2 text-xs font-semibold text-[var(--text-primary)]">
            <Volume2 className="w-4 h-4 text-cyan-400" />
            <span>Voice Studio — spoken assistant voice</span>
          </div>
          <span className="text-[11px] text-cyan-400 font-medium">
            {engine === 'piper' ? 'Piper (local neural)' : engine === 'windows' ? 'Windows SAPI (local)' : 'Auto (local first)'}
          </span>
        </div>
        <p className="text-[var(--text-secondary)] text-[11px]">
          Pick the offline speech engine. <span className="text-[var(--text-primary)]">Auto</span> uses local Piper when
          installed, otherwise Windows voices. Preview plays the exact selected engine and voice.
        </p>

        <div className="grid grid-cols-3 gap-2 pt-1">
          {(
            [
              ['auto', 'Auto (local)'],
              ['piper', 'Piper local'],
              ['windows', 'Windows'],
            ] as [TtsEngine, string][]
          ).map(([key, label]) => (
            <button
              key={key}
              type="button"
              onClick={() => handleSelectEngine(key)}
              className={`px-2.5 py-2 rounded-xl border text-[11px] font-medium transition-all cursor-pointer ${
                engine === key
                  ? 'bg-[var(--accent-soft)] border-[var(--accent-border)] text-[var(--text-primary)]'
                  : 'bg-[var(--bg-elevated)] border-[var(--border-subtle)] text-[var(--text-secondary)] hover:border-[var(--border-strong)]'
              }`}
            >
              {label}
            </button>
          ))}
        </div>

        <p className="text-[10px] text-[var(--text-muted)]">
          {ttsStatus === null
            ? 'Checking installed voice engines…'
            : ttsStatus.piper_available
              ? `Piper installed (${ttsStatus.piper_voices.length} voice(s) on disk). Fully offline.`
              : 'Piper not installed — run scripts/setup-piper.ps1 for an offline natural voice. Windows voices are robotic by comparison.'}
        </p>

        <div className="flex items-center gap-3 pt-1">
          <span className="text-[11px] text-[var(--text-secondary)] w-24 shrink-0">Speech rate {rate.toFixed(2)}×</span>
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

        <div className="grid grid-cols-1 sm:grid-cols-2 gap-2.5 pt-1" role="radiogroup" aria-label="Voice selection">
          {(engine === 'piper'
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
                className={`flex items-center justify-between p-3 rounded-[var(--radius-md)] border transition-colors ${
                  selectedVoice === v.id
                    ? 'bg-[var(--accent-soft)] border-[var(--accent-border)] text-[var(--text-primary)]'
                    : 'bg-[var(--bg-elevated)] border-[var(--border-subtle)] text-[var(--text-secondary)] hover:border-[var(--border-strong)]'
                } ${piperMissing ? 'opacity-55' : ''}`}
              >
                <button
                  type="button"
                  role="radio"
                  aria-checked={selectedVoice === v.id}
                  onClick={() => handleSelectVoice(v.id)}
                  className="flex-1 text-left space-y-0.5 cursor-pointer pr-2"
                >
                  <div className="flex items-center gap-2">
                    <span className="text-xs font-semibold text-[var(--text-primary)]">{v.name}</span>
                    <span className="text-[10px] px-1.5 py-0.5 rounded bg-[var(--bg-surface)] text-[var(--text-secondary)] font-mono">
                      {v.accent}
                    </span>
                    {piperMissing && (
                      <span className="text-[10px] px-1.5 py-0.5 rounded bg-[var(--warning-soft)] text-[var(--warning)] border border-[var(--warning-border)] font-mono">
                        not downloaded
                      </span>
                    )}
                  </div>
                  <p className="text-[11px] text-[var(--text-muted)]">{v.description}</p>
                </button>
                <button
                  type="button"
                  onClick={(e) => {
                    e.stopPropagation();
                    void handlePreviewVoice(v.id);
                  }}
                  disabled={previewingVoice === v.id || piperMissing}
                  className="p-2 rounded-lg bg-[var(--bg-hover)] hover:bg-cyan-600 text-[var(--text-secondary)] hover:text-white transition-colors disabled:opacity-50"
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
        <p className="text-[10px] text-[var(--text-muted)]">
          Audition sentence: “{VOICE_AUDITION_TEXT}”
        </p>
        {previewError && (
          <p className="text-[11px] text-amber-300 bg-amber-500/10 border border-amber-500/30 rounded-lg px-3 py-2">
            {previewError}
          </p>
        )}
      </div>

      {/* Personal Dictionary Management */}
      <div className="p-4 rounded-2xl bg-[var(--bg-surface)] border border-[var(--border-subtle)] space-y-3">
        <div className="flex items-center gap-2 text-xs font-semibold text-[var(--text-primary)]">
          <BookOpen className="w-4 h-4 text-[var(--accent)]" />
          <span>Personal Developer Dictionary</span>
        </div>

        <form onSubmit={handleAddTerm} className="flex gap-2">
          <input
            type="text"
            aria-label="Add custom dictionary term"
            maxLength={128}
            value={newTerm}
            onChange={(e) => setNewTerm(e.target.value)}
            placeholder="e.g. TypeScript, Zustand, Tauri, GraphQL"
            className="flex-1 px-3 py-2 rounded-xl bg-[var(--bg-input)] border border-[var(--border-subtle)] text-[var(--text-primary)] placeholder:text-[var(--text-muted)] text-xs font-mono focus:outline-none focus:border-[var(--accent-border)]"
          />
          <button
            type="submit"
            className="flex items-center gap-1.5 px-3 py-2 rounded-xl bg-[var(--accent)] hover:bg-[var(--accent-hover)] text-[var(--accent-fg)] text-xs font-medium transition-colors cursor-pointer"
          >
            <Plus className="w-3.5 h-3.5" />
            <span>Add</span>
          </button>
        </form>

        <div className="flex flex-wrap gap-2 pt-1 max-h-36 overflow-y-auto">
          {dictionary.map((term) => (
            <span
              key={term}
              className="flex items-center gap-1.5 px-2.5 py-1 rounded-lg bg-[var(--bg-elevated)] border border-[var(--border-subtle)] text-xs font-mono text-[var(--text-primary)]"
            >
              <span>{term}</span>
              <button
                type="button"
                aria-label={`Remove ${term}`}
                onClick={() => {
                  void onRemoveDictionaryTerm(term).catch(() => undefined);
                }}
                className="text-[var(--text-muted)] hover:text-[var(--error)] transition-colors cursor-pointer"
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
