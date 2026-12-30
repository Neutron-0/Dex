// Dedicated Voice & Dictation Workspace
// Clearly separates Voice Assistant (F9) from Smart Dictation (F8) and surfaces
// microphone permissions, wake-word state, writing profile, dictionary, snippets, and history.

import React, { useCallback, useEffect, useState } from 'react';
import {
  AlertCircle,
  BookOpen,
  Bot,
  ClipboardPaste,
  History,
  Mic,
  MicOff,
  Plus,
  ShieldCheck,
  Sparkles,
  Trash2,
  Volume2,
} from 'lucide-react';
import { useVoiceStore } from '../../stores/voiceStore';
import { useExecutionStore } from '../../stores/executionStore';
import { usePrivacyStore } from '../../stores/privacyStore';
import { safeInvoke } from '../../services/tauriBridge';
import {
  Badge,
  Button,
  EmptyState,
  ErrorBanner,
  Input,
  Kbd,
  SectionHeading,
  Select,
  Switch,
} from '../../components/ui';
import type { DevCaseMode } from '../../types/voice';

interface DictationHistoryEntry {
  id?: string;
  text: string;
  timestamp_ms?: number;
}

export const VoiceView: React.FC = () => {
  const {
    state: voiceState,
    sessionType,
    audioLevel,
    lastTranscript,
    assistantFeedback,
    error: voiceError,
    dictionary,
    profile,
    profileLoaded,
    startDictation,
    startAssistant,
    stopDictation,
    cancelDictation,
    fetchDictionary,
    addDictionaryTerm,
    removeDictionaryTerm,
    fetchProfile,
    updateProfile,
  } = useVoiceStore();

  const execStatus = useExecutionStore((s) => s.status);
  const { policy, policyLoaded, fetchPolicy, updatePolicy } = usePrivacyStore();

  const [wakeStatus, setWakeStatus] = useState<{ enabled: boolean; muted: boolean }>({
    enabled: false,
    muted: false,
  });
  const [snippets, setSnippets] = useState<Record<string, string>>({});
  const [history, setHistory] = useState<DictationHistoryEntry[]>([]);
  const [historyQuery, setHistoryQuery] = useState('');
  const [newTerm, setNewTerm] = useState('');
  const [newSnippetTrigger, setNewSnippetTrigger] = useState('');
  const [newSnippetExpansion, setNewSnippetExpansion] = useState('');
  const [localError, setLocalError] = useState<string | null>(null);

  const loadExtras = useCallback(async () => {
    try {
      const [wake, snips, hist] = await Promise.all([
        safeInvoke<{ enabled?: boolean; muted?: boolean }>('get_wake_word_status').catch(() => ({
          enabled: false,
          muted: false,
        })),
        safeInvoke<Record<string, string>>('list_dictation_snippets').catch(() => ({})),
        safeInvoke<DictationHistoryEntry[]>('search_dictation_history', {
          query: historyQuery,
        }).catch(() => []),
      ]);
      setWakeStatus({ enabled: Boolean(wake?.enabled), muted: Boolean(wake?.muted) });
      setSnippets(snips || {});
      setHistory(Array.isArray(hist) ? hist : []);
    } catch (e) {
      setLocalError(String(e));
    }
  }, [historyQuery]);

  useEffect(() => {
    void fetchDictionary();
    void fetchProfile();
    void fetchPolicy();
    void loadExtras();
  }, [fetchDictionary, fetchProfile, fetchPolicy, loadExtras]);

  const isAssistantListening = voiceState === 'listening' && sessionType === 'assistant';
  const isDictationListening = voiceState === 'listening' && sessionType === 'dictation';

  const assistantStateLabel = (() => {
    if (sessionType !== 'assistant' || voiceState === 'idle') {
      if (execStatus === 'waiting_approval') return 'Awaiting approval';
      if (execStatus === 'planning') return 'Thinking';
      if (execStatus === 'executing') return 'Acting';
      return 'Idle';
    }
    if (voiceState === 'listening') return 'Listening';
    if (voiceState === 'transcribing' || voiceState === 'routing') return 'Thinking';
    if (voiceState === 'error') return 'Error';
    return 'Active';
  })();

  const dictationStateLabel = (() => {
    if (sessionType !== 'dictation' || voiceState === 'idle') return 'Ready';
    if (voiceState === 'listening') return 'Recording';
    if (voiceState === 'transcribing') return 'Processing';
    if (voiceState === 'routing') return 'Cleaning';
    if (voiceState === 'cancelled') return 'Cancelled';
    if (voiceState === 'error') return 'Failed';
    return 'Completed';
  })();

  const handleAddTerm = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!newTerm.trim()) return;
    try {
      await addDictionaryTerm(newTerm.trim());
      setNewTerm('');
    } catch (err) {
      setLocalError(String(err));
    }
  };

  const handleAddSnippet = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!newSnippetTrigger.trim() || !newSnippetExpansion.trim()) return;
    try {
      await safeInvoke('add_dictation_snippet', {
        trigger: newSnippetTrigger.trim(),
        expansion: newSnippetExpansion.trim(),
      });
      setNewSnippetTrigger('');
      setNewSnippetExpansion('');
      await loadExtras();
    } catch (err) {
      setLocalError(String(err));
    }
  };

  const handleRemoveSnippet = async (trigger: string) => {
    try {
      await safeInvoke('remove_dictation_snippet', { trigger });
      await loadExtras();
    } catch (err) {
      setLocalError(String(err));
    }
  };

  const micAllowed = policyLoaded ? policy.allow_audio_capture : true;

  return (
    <div className="h-full overflow-y-auto px-6 py-6">
      <div className="max-w-4xl mx-auto space-y-8">
        <SectionHeading
          title="Voice & Dictation"
          description="Use Voice Assistant to talk directly with Dex, or Smart Dictation to speak text into any Windows application."
        />

        {(voiceError || localError) && (
          <ErrorBanner
            message={voiceError || localError || ''}
            onDismiss={() => setLocalError(null)}
          />
        )}

        {/* Microphone Permission Notice */}
        {policyLoaded && !micAllowed && (
          <div className="flex items-center justify-between gap-4 p-4 rounded-[var(--radius-lg)] bg-[var(--warning-soft)] border border-[var(--warning-border)]">
            <div className="flex items-start gap-3">
              <AlertCircle className="w-4 h-4 text-[var(--warning)] mt-0.5 shrink-0" />
              <div>
                <div className="text-[13px] font-medium text-[var(--text-primary)]">
                  Microphone access is turned off in Privacy
                </div>
                <p className="text-xs text-[var(--text-secondary)] mt-0.5">
                  Enable microphone permission to use Voice Assistant or Smart Dictation.
                </p>
              </div>
            </div>
            <Button
              size="sm"
              variant="secondary"
              leftIcon={<ShieldCheck className="w-3.5 h-3.5" />}
              onClick={() => void updatePolicy({ allow_audio_capture: true })}
            >
              Allow Microphone
            </Button>
          </div>
        )}

        {/* Two Distinct Voice Workflows */}
        <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
          {/* Voice Assistant */}
          <section className="p-5 rounded-[var(--radius-xl)] bg-[var(--bg-surface)] border border-[var(--border-subtle)] space-y-4">
            <div className="flex items-start justify-between gap-3">
              <div className="flex items-center gap-2.5">
                <span className="w-9 h-9 rounded-[var(--radius-md)] bg-[var(--accent-soft)] border border-[var(--accent-border)] flex items-center justify-center text-[var(--accent)]">
                  <Bot className="w-4 h-4" />
                </span>
                <div>
                  <h3 className="text-sm font-semibold text-[var(--text-primary)]">
                    Voice Assistant
                  </h3>
                  <p className="text-xs text-[var(--text-muted)]">
                    Speak directly to Dex
                  </p>
                </div>
              </div>
              <Badge tone={isAssistantListening ? 'accent' : 'neutral'}>
                {assistantStateLabel}
              </Badge>
            </div>

            <p className="text-[13px] text-[var(--text-secondary)] leading-relaxed">
              Ask questions, run tasks, or control Windows hands-free. Press <Kbd>F9</Kbd> anywhere to start or stop.
            </p>

            {isAssistantListening && (
              <div className="space-y-1">
                <div className="flex justify-between text-[11px] text-[var(--text-muted)]">
                  <span>Input level</span>
                  <span className="font-mono">{Math.round(audioLevel * 100)}%</span>
                </div>
                <div className="w-full h-1.5 rounded-full bg-[var(--bg-elevated)] overflow-hidden">
                  <div
                    className="h-full bg-[var(--accent)] transition-all duration-75"
                    style={{ width: `${Math.max(4, audioLevel * 100)}%` }}
                  />
                </div>
              </div>
            )}

            {assistantFeedback && (
              <div className="p-2.5 rounded-[var(--radius-md)] bg-[var(--bg-elevated)] text-xs text-[var(--text-secondary)]">
                {assistantFeedback}
              </div>
            )}

            <div className="flex items-center justify-between gap-2 pt-1">
              <div className="flex items-center gap-2">
                <Button
                  variant={isAssistantListening ? 'danger' : 'primary'}
                  size="sm"
                  disabled={!micAllowed}
                  leftIcon={isAssistantListening ? <MicOff className="w-3.5 h-3.5" /> : <Volume2 className="w-3.5 h-3.5" />}
                  onClick={() =>
                    isAssistantListening ? void stopDictation() : void startAssistant('toggle')
                  }
                >
                  {isAssistantListening ? 'Stop Assistant' : 'Start Assistant'}
                </Button>
                {isAssistantListening && (
                  <Button size="sm" variant="ghost" onClick={() => void cancelDictation()}>
                    Cancel
                  </Button>
                )}
              </div>

              <Button
                size="sm"
                variant="secondary"
                onClick={() => {
                  void safeInvoke<boolean>('toggle_wake_word_mute')
                    .then((m) => setWakeStatus((prev) => ({ ...prev, muted: Boolean(m) })))
                    .catch(() => {});
                }}
              >
                {!wakeStatus.enabled
                  ? 'Wake word off'
                  : wakeStatus.muted
                    ? 'Unmute wake word'
                    : 'Mute wake word'}
              </Button>
            </div>
          </section>

          {/* Smart Dictation */}
          <section className="p-5 rounded-[var(--radius-xl)] bg-[var(--bg-surface)] border border-[var(--border-subtle)] space-y-4">
            <div className="flex items-start justify-between gap-3">
              <div className="flex items-center gap-2.5">
                <span className="w-9 h-9 rounded-[var(--radius-md)] bg-[var(--info-soft)] border border-[var(--info-border)] flex items-center justify-center text-[var(--info)]">
                  <Mic className="w-4 h-4" />
                </span>
                <div>
                  <h3 className="text-sm font-semibold text-[var(--text-primary)]">
                    Smart Dictation
                  </h3>
                  <p className="text-xs text-[var(--text-muted)]">
                    Insert cleaned text into any app
                  </p>
                </div>
              </div>
              <Badge tone={isDictationListening ? 'info' : 'neutral'}>
                {dictationStateLabel}
              </Badge>
            </div>

            <p className="text-[13px] text-[var(--text-secondary)] leading-relaxed">
              Dictate naturally and let Dex clean fillers and punctuation before typing into the focused window. Press <Kbd>F8</Kbd>.
            </p>

            {isDictationListening && (
              <div className="space-y-1">
                <div className="flex justify-between text-[11px] text-[var(--text-muted)]">
                  <span>Input level</span>
                  <span className="font-mono">{Math.round(audioLevel * 100)}%</span>
                </div>
                <div className="w-full h-1.5 rounded-full bg-[var(--bg-elevated)] overflow-hidden">
                  <div
                    className="h-full bg-[var(--info)] transition-all duration-75"
                    style={{ width: `${Math.max(4, audioLevel * 100)}%` }}
                  />
                </div>
              </div>
            )}

            {lastTranscript && (
              <div className="p-2.5 rounded-[var(--radius-md)] bg-[var(--bg-elevated)] text-xs text-[var(--text-secondary)]">
                Last: "{lastTranscript}"
              </div>
            )}

            <div className="flex items-center justify-between gap-2 pt-1">
              <Button
                variant={isDictationListening ? 'danger' : 'primary'}
                size="sm"
                disabled={!micAllowed}
                leftIcon={isDictationListening ? <MicOff className="w-3.5 h-3.5" /> : <Mic className="w-3.5 h-3.5" />}
                onClick={() =>
                  isDictationListening ? void stopDictation() : void startDictation('toggle')
                }
              >
                {isDictationListening ? 'Stop Dictation' : 'Start Dictation'}
              </Button>
              <Button
                size="sm"
                variant="secondary"
                leftIcon={<ClipboardPaste className="w-3.5 h-3.5" />}
                onClick={() => void safeInvoke('paste_last_dictation').catch((e) => setLocalError(String(e)))}
              >
                Paste last
              </Button>
            </div>
          </section>
        </div>

        {/* Writing Profile */}
        <section className="space-y-3">
          <h3 className="text-sm font-semibold text-[var(--text-primary)] flex items-center gap-2">
            <Sparkles className="w-4 h-4 text-[var(--accent)]" />
            Dictation Formatting & Writing Profile
          </h3>
          <div className="p-4 rounded-[var(--radius-lg)] bg-[var(--bg-surface)] border border-[var(--border-subtle)] divide-y divide-[var(--border-subtle)]">
            <Switch
              label="Remove filler words"
              description="Automatically strip hesitation words like 'um', 'uh', and 'like'."
              checked={profile.remove_fillers}
              disabled={!profileLoaded}
              onChange={(v) => void updateProfile({ remove_fillers: v }).catch(() => undefined)}
            />
            <Switch
              label="Spoken punctuation"
              description="Convert spoken phrases like 'comma', 'period', and 'new line' into punctuation."
              checked={profile.spoken_punctuation}
              disabled={!profileLoaded}
              onChange={(v) => void updateProfile({ spoken_punctuation: v }).catch(() => undefined)}
            />
            <Switch
              label="Auto-capitalize sentences"
              description="Capitalize the first letter of new sentences automatically."
              checked={profile.auto_capitalize}
              disabled={!profileLoaded}
              onChange={(v) => void updateProfile({ auto_capitalize: v }).catch(() => undefined)}
            />
            <div className="pt-3 grid grid-cols-1 sm:grid-cols-2 gap-4">
              <Select
                label="Casing style"
                value={profile.dev_case_mode}
                disabled={!profileLoaded}
                onChange={(e) =>
                  void updateProfile({ dev_case_mode: e.target.value as DevCaseMode }).catch(
                    () => undefined
                  )
                }
              >
                <option value="normal">Standard prose</option>
                <option value="auto">Automatic</option>
                <option value="camel_case">camelCase</option>
                <option value="snake_case">snake_case</option>
                <option value="kebab_case">kebab-case</option>
                <option value="pascal_case">PascalCase</option>
              </Select>
              <Select
                label="Recognition language"
                value={profile.language}
                disabled={!profileLoaded}
                onChange={(e) =>
                  void updateProfile({ language: e.target.value }).catch(() => undefined)
                }
              >
                <option value="en">English (en)</option>
                <option value="en-us">English (US)</option>
                <option value="en-gb">English (UK)</option>
              </Select>
            </div>
          </div>
        </section>

        {/* Personal Dictionary & Snippets */}
        <div className="grid grid-cols-1 md:grid-cols-2 gap-6">
          <section className="space-y-3">
            <h3 className="text-sm font-semibold text-[var(--text-primary)] flex items-center gap-2">
              <BookOpen className="w-4 h-4 text-[var(--accent)]" />
              Personal Dictionary ({dictionary.length})
            </h3>
            <form onSubmit={handleAddTerm} className="flex gap-2">
              <Input
                placeholder="Add custom word, name, or acronym…"
                value={newTerm}
                onChange={(e) => setNewTerm(e.target.value)}
              />
              <Button type="submit" variant="secondary" leftIcon={<Plus className="w-3.5 h-3.5" />}>
                Add
              </Button>
            </form>
            <div className="flex flex-wrap gap-1.5">
              {dictionary.length === 0 ? (
                <p className="text-xs text-[var(--text-muted)]">
                  No custom terms added yet.
                </p>
              ) : (
                dictionary.map((term) => (
                  <span
                    key={term}
                    className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-full bg-[var(--bg-surface)] border border-[var(--border-subtle)] text-xs text-[var(--text-primary)]"
                  >
                    <span>{term}</span>
                    <button
                      type="button"
                      onClick={() => void removeDictionaryTerm(term)}
                      aria-label={`Remove ${term}`}
                      className="text-[var(--text-muted)] hover:text-[var(--error)] cursor-pointer"
                    >
                      <Trash2 className="w-3 h-3" />
                    </button>
                  </span>
                ))
              )}
            </div>
          </section>

          <section className="space-y-3">
            <h3 className="text-sm font-semibold text-[var(--text-primary)]">
              Voice Snippets ({Object.keys(snippets).length})
            </h3>
            <form onSubmit={handleAddSnippet} className="flex gap-2">
              <Input
                placeholder="Trigger phrase"
                value={newSnippetTrigger}
                onChange={(e) => setNewSnippetTrigger(e.target.value)}
              />
              <Input
                placeholder="Expands to…"
                value={newSnippetExpansion}
                onChange={(e) => setNewSnippetExpansion(e.target.value)}
              />
              <Button type="submit" variant="secondary" leftIcon={<Plus className="w-3.5 h-3.5" />}>
                Add
              </Button>
            </form>
            <div className="space-y-1.5">
              {Object.keys(snippets).length === 0 ? (
                <p className="text-xs text-[var(--text-muted)]">
                  No voice snippets configured yet.
                </p>
              ) : (
                Object.entries(snippets).map(([trigger, expansion]) => (
                  <div
                    key={trigger}
                    className="flex items-center justify-between gap-2 px-3 py-2 rounded-[var(--radius-md)] bg-[var(--bg-surface)] border border-[var(--border-subtle)] text-xs"
                  >
                    <div className="min-w-0 truncate">
                      <span className="font-medium text-[var(--text-primary)]">{trigger}</span>
                      <span className="mx-2 text-[var(--text-muted)]">→</span>
                      <span className="text-[var(--text-secondary)]">{expansion}</span>
                    </div>
                    <button
                      type="button"
                      onClick={() => void handleRemoveSnippet(trigger)}
                      aria-label={`Remove snippet ${trigger}`}
                      className="text-[var(--text-muted)] hover:text-[var(--error)] cursor-pointer shrink-0"
                    >
                      <Trash2 className="w-3.5 h-3.5" />
                    </button>
                  </div>
                ))
              )}
            </div>
          </section>
        </div>

        {/* Transcription History */}
        <section className="space-y-3 pb-4">
          <div className="flex items-center justify-between gap-3">
            <h3 className="text-sm font-semibold text-[var(--text-primary)] flex items-center gap-2">
              <History className="w-4 h-4 text-[var(--text-muted)]" />
              Recent Transcriptions
            </h3>
            <div className="flex items-center gap-2">
              <Input
                placeholder="Search transcriptions…"
                value={historyQuery}
                onChange={(e) => setHistoryQuery(e.target.value)}
                className="w-48 h-8"
              />
              {history.length > 0 && (
                <Button
                  size="sm"
                  variant="ghost"
                  onClick={() =>
                    void safeInvoke('clear_dictation_history')
                      .then(() => setHistory([]))
                      .catch((e) => setLocalError(String(e)))
                  }
                >
                  Clear
                </Button>
              )}
            </div>
          </div>

          {history.length === 0 ? (
            <EmptyState
              icon={<Mic className="w-5 h-5" />}
              title="No recent transcriptions"
              description="Dictations you complete with F8 will appear here for quick reference or re-pasting."
            />
          ) : (
            <div className="space-y-1.5">
              {history.map((entry, idx) => (
                <div
                  key={entry.id ?? idx}
                  className="p-3 rounded-[var(--radius-md)] bg-[var(--bg-surface)] border border-[var(--border-subtle)] text-[13px] text-[var(--text-primary)]"
                >
                  {entry.text}
                </div>
              ))}
            </div>
          )}
        </section>
      </div>
    </div>
  );
};
