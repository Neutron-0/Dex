// Dedicated Voice & Dictation Workspace
// Clearly separates Voice Assistant (F9) from Smart Dictation (F8) and surfaces
// local model downloads (with confirmation, progress, cancel, SHA-256), microphone
// selection, Polish/trigger settings, dictionary, replacements, snippets, and history.

import React, { useCallback, useEffect, useState } from 'react';
import {
  AlertCircle,
  BookOpen,
  Bot,
  CheckCircle2,
  ClipboardPaste,
  Copy,
  Download,
  History,
  Mic,
  MicOff,
  Plus,
  ShieldCheck,
  Sparkles,
  Square,
  Trash2,
  Volume2,
  X,
} from 'lucide-react';
import { useVoiceStore } from '../../stores/voiceStore';
import { useExecutionStore } from '../../stores/executionStore';
import { usePrivacyStore } from '../../stores/privacyStore';
import { tauriService } from '../../services/tauri';
import { safeInvoke, safeListen } from '../../services/tauriBridge';
import {
  Badge,
  Button,
  Dialog,
  EmptyState,
  ErrorBanner,
  Input,
  Kbd,
  SectionHeading,
  Select,
  Switch,
} from '../../components/ui';
import type { AppSettings } from '../../types/settings';
import type {
  AudioInputDeviceInfo,
  CleanupModelStatus,
  DevCaseMode,
  DictationHistoryEntry,
  DownloadProgress,
  ParakeetModelStatus,
} from '../../types/voice';

type ConfirmDownloadTarget =
  | { kind: 'parakeet'; modelId: string; name: string; sizeMb: number; license: string; sha256: string }
  | { kind: 'cleanup'; name: string; sizeMb: number; license: string; sha256: string }
  | null;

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

  const [settings, setSettings] = useState<AppSettings | null>(null);
  const [wakeStatus, setWakeStatus] = useState<{ enabled: boolean; muted: boolean }>({
    enabled: false,
    muted: false,
  });
  const [devices, setDevices] = useState<AudioInputDeviceInfo[]>([]);
  const [selectedDevice, setSelectedDevice] = useState<string>('');
  const [parakeetStatus, setParakeetStatus] = useState<ParakeetModelStatus | null>(null);
  const [cleanupStatus, setCleanupStatus] = useState<CleanupModelStatus | null>(null);
  const [downloadProgress, setDownloadProgress] = useState<Record<string, DownloadProgress>>({});
  const [downloadingModel, setDownloadingModel] = useState<'parakeet' | 'cleanup' | null>(null);
  const [confirmDownload, setConfirmDownload] = useState<ConfirmDownloadTarget>(null);
  const [snippets, setSnippets] = useState<Record<string, string>>({});
  const [replacements, setReplacements] = useState<Record<string, string>>({});
  const [history, setHistory] = useState<DictationHistoryEntry[]>([]);
  const [speechModels, setSpeechModels] = useState<
    Array<{ id: string; display_name: string; family: string; languages: string; approx_size_mb: number; license: string; supports_streaming: boolean; installed: boolean }>
  >([]);
  const [customGgufPath, setCustomGgufPath] = useState('');
  const [pipelineSteps, setPipelineSteps] = useState<
    Array<{ kind: string; enabled: boolean; script_name?: string | null; approved: boolean }>
  >([]);
  const [historyQuery, setHistoryQuery] = useState('');
  const [expandedHistoryId, setExpandedHistoryId] = useState<string | null>(null);
  const [newTerm, setNewTerm] = useState('');
  const [newSnippetCue, setNewSnippetCue] = useState('');
  const [newSnippetExpansion, setNewSnippetExpansion] = useState('');
  const [newReplaceFrom, setNewReplaceFrom] = useState('');
  const [newReplaceTo, setNewReplaceTo] = useState('');
  const [localError, setLocalError] = useState<string | null>(null);
  const [statusNotice, setStatusNotice] = useState<string | null>(null);

  const loadExtras = useCallback(async () => {
    const errors: string[] = [];
    const capture = <T,>(label: string, p: Promise<T>, fallback: T): Promise<T> =>
      p.catch((err) => {
        errors.push(`${label}: ${String(err)}`);
        return fallback;
      });

    const [wake, snips, reps, hist, para, clean, devs, appSettings, catalog, outPipe] = await Promise.all([
      capture('Wake word status', safeInvoke<{ enabled?: boolean; muted?: boolean }>('get_wake_word_status'), {
        enabled: false,
        muted: false,
      }),
      capture('Snippets', safeInvoke<Record<string, string>>('list_dictation_snippets'), {}),
      capture('Replacements', safeInvoke<Record<string, string>>('list_dictation_replacements'), {}),
      capture(
        'Dictation history',
        safeInvoke<DictationHistoryEntry[]>('search_dictation_history', { query: historyQuery }),
        []
      ),
      capture<ParakeetModelStatus | null>(
        'Parakeet status',
        safeInvoke<ParakeetModelStatus>('get_parakeet_status'),
        null
      ),
      capture<CleanupModelStatus | null>(
        'Cleanup model status',
        safeInvoke<CleanupModelStatus>('get_cleanup_model_status'),
        null
      ),
      capture<AudioInputDeviceInfo[]>(
        'Audio devices',
        safeInvoke<AudioInputDeviceInfo[]>('list_audio_input_devices'),
        []
      ),
      capture<AppSettings | null>('Settings', tauriService.getAppSettings(), null),
      capture<Array<{ id: string; display_name: string; family: string; languages: string; approx_size_mb: number; license: string; supports_streaming: boolean; installed: boolean }>>(
        'Speech model catalog',
        safeInvoke('list_speech_models'),
        []
      ),
      capture<{ default_steps?: Array<{ kind: string; enabled: boolean; script_name?: string | null; approved: boolean }> }>(
        'Output pipeline',
        safeInvoke('get_output_pipeline'),
        {}
      ),
    ]);

    setWakeStatus({ enabled: Boolean(wake?.enabled), muted: Boolean(wake?.muted) });
    setSnippets(snips || {});
    setReplacements(reps || {});
    setHistory(Array.isArray(hist) ? hist : []);
    if (para) setParakeetStatus(para);
    if (clean) setCleanupStatus(clean);
    setDevices(Array.isArray(devs) ? devs : []);
    setSpeechModels(Array.isArray(catalog) ? catalog : []);
    setPipelineSteps(Array.isArray(outPipe?.default_steps) ? outPipe.default_steps : []);
    if (Array.isArray(devs) && devs.length > 0 && !selectedDevice) {
      const def = devs.find((d) => d.is_default) ?? devs[0];
      setSelectedDevice(def.name);
    }
    if (appSettings) setSettings(appSettings);
    if (errors.length > 0) {
      setLocalError(errors.join(' · '));
    }
  }, [historyQuery, selectedDevice]);

  useEffect(() => {
    void fetchDictionary();
    void fetchProfile();
    void fetchPolicy();
    void loadExtras();
  }, [fetchDictionary, fetchProfile, fetchPolicy, loadExtras]);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    let cancelled = false;
    void safeListen<DownloadProgress>('download:progress', (ev) => {
      const p = ev.payload;
      setDownloadProgress((prev) => ({ ...prev, [p.id]: p }));
    })
      .then((fn) => {
        unlisten = fn;
        if (cancelled) fn();
      })
      .catch((err) => setLocalError(`Download progress listener error: ${String(err)}`));
    return () => {
      cancelled = true;
      if (unlisten) unlisten();
    };
  }, []);

  const persistSettingsPatch = async (patch: Partial<AppSettings>) => {
    if (!settings) return;
    const next = { ...settings, ...patch };
    setSettings(next);
    try {
      await tauriService.saveAppSettings(next);
      setLocalError(null);
    } catch (err) {
      setSettings(settings);
      setLocalError(`Could not save voice setting: ${String(err)}`);
    }
  };

  const handleRetentionChange = async (retention: string) => {
    try {
      await safeInvoke('set_dictation_history_retention', { retention });
      await persistSettingsPatch({ dictation_history_retention: retention });
      setStatusNotice(`Dictation history retention set to "${retention}".`);
      await loadExtras();
    } catch (err) {
      setLocalError(`Could not update history retention: ${String(err)}`);
    }
  };

  const handleConfirmedDownload = async () => {
    const target = confirmDownload;
    setConfirmDownload(null);
    if (!target) return;
    setLocalError(null);
    setStatusNotice(null);
    setDownloadingModel(target.kind);
    try {
      if (target.kind === 'parakeet') {
        const status = await safeInvoke<ParakeetModelStatus>('download_parakeet_model', {
          modelId: target.modelId,
          confirmed: true,
        });
        setParakeetStatus(status);
        setStatusNotice(`Downloaded and verified ${status.display_name}.`);
      } else {
        const status = await safeInvoke<CleanupModelStatus>('download_cleanup_model', {
          confirmed: true,
        });
        setCleanupStatus(status);
        setStatusNotice('Downloaded and verified CleanupTaggerV3.1.');
      }
    } catch (err) {
      setLocalError(String(err));
    } finally {
      setDownloadingModel(null);
    }
  };

  const handleCancelDownload = async (kind: 'parakeet' | 'cleanup') => {
    try {
      await safeInvoke(kind === 'parakeet' ? 'cancel_parakeet_download' : 'cancel_cleanup_download');
    } catch (err) {
      setLocalError(String(err));
    }
  };

  const handleUnloadParakeet = async () => {
    try {
      await safeInvoke('unload_parakeet_model');
      const status = await safeInvoke<ParakeetModelStatus>('get_parakeet_status');
      setParakeetStatus(status);
      setStatusNotice('Parakeet model unloaded from memory.');
    } catch (err) {
      setLocalError(String(err));
    }
  };

  const handleBargeInStop = async () => {
    try {
      await safeInvoke('barge_in_stop');
    } catch (err) {
      setLocalError(`Could not stop active speech: ${String(err)}`);
    }
  };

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
    if (!newSnippetCue.trim() || !newSnippetExpansion.trim()) return;
    try {
      await safeInvoke('add_dictation_snippet', {
        cue: newSnippetCue.trim(),
        expansion: newSnippetExpansion.trim(),
      });
      setNewSnippetCue('');
      setNewSnippetExpansion('');
      await loadExtras();
    } catch (err) {
      setLocalError(String(err));
    }
  };

  const handleRemoveSnippet = async (cue: string) => {
    try {
      await safeInvoke('remove_dictation_snippet', { cue });
      await loadExtras();
    } catch (err) {
      setLocalError(String(err));
    }
  };

  const handleAddReplacement = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!newReplaceFrom.trim() || !newReplaceTo.trim()) return;
    try {
      await safeInvoke('add_dictation_replacement', {
        from: newReplaceFrom.trim(),
        to: newReplaceTo.trim(),
      });
      setNewReplaceFrom('');
      setNewReplaceTo('');
      await loadExtras();
    } catch (err) {
      setLocalError(String(err));
    }
  };

  const handleRemoveReplacement = async (from: string) => {
    try {
      await safeInvoke('remove_dictation_replacement', { from });
      await loadExtras();
    } catch (err) {
      setLocalError(String(err));
    }
  };

  const micAllowed = policyLoaded ? policy.allow_audio_capture : true;
  const parakeetProgress = Object.values(downloadProgress).find((p) => p.id.startsWith('parakeet:'));
  const cleanupProgress = downloadProgress['cleanup:v3'];

  const renderProgress = (prog?: DownloadProgress) => {
    if (!prog) return null;
    const pct =
      prog.total_bytes && prog.total_bytes > 0
        ? Math.min(100, Math.round((prog.bytes_downloaded / prog.total_bytes) * 100))
        : null;
    return (
      <div className="space-y-1 pt-2">
        <div className="flex justify-between text-[11px] text-[var(--text-muted)]">
          <span className="capitalize">{prog.phase}{prog.message ? ` — ${prog.message}` : ''}</span>
          <span className="font-mono">
            {pct !== null ? `${pct}%` : `${Math.round(prog.bytes_downloaded / (1024 * 1024))} MB`}
          </span>
        </div>
        <div className="w-full h-1.5 rounded-full bg-[var(--bg-elevated)] overflow-hidden">
          <div
            className="h-full bg-[var(--accent)] transition-all duration-150"
            style={{ width: `${pct ?? 15}%` }}
          />
        </div>
      </div>
    );
  };

  return (
    <div className="h-full overflow-y-auto px-6 py-6">
      <div className="max-w-4xl mx-auto space-y-8">
        <SectionHeading
          title="Voice & Dictation"
          description="Use Voice Assistant (F9) to talk directly with Dex, or Smart Dictation (F8) to speak text into any Windows application."
          action={
            voiceState !== 'idle' ? (
              <Button
                size="sm"
                variant="danger"
                leftIcon={<Square className="w-3.5 h-3.5" />}
                onClick={() => void handleBargeInStop()}
              >
                Stop Voice
              </Button>
            ) : undefined
          }
        />

        {(voiceError || localError) && (
          <ErrorBanner
            message={voiceError || localError || ''}
            onDismiss={() => setLocalError(null)}
          />
        )}

        {statusNotice && (
          <div
            role="status"
            className="flex items-center justify-between gap-2 px-3.5 py-2.5 rounded-[var(--radius-md)] bg-[var(--success-soft)] border border-[var(--success-border)] text-[var(--success)] text-[13px]"
          >
            <span className="flex items-center gap-2">
              <CheckCircle2 className="w-4 h-4 shrink-0" />
              {statusNotice}
            </span>
            <button
              type="button"
              onClick={() => setStatusNotice(null)}
              aria-label="Dismiss status message"
              className="p-0.5 cursor-pointer"
            >
              <X className="w-3.5 h-3.5" />
            </button>
          </div>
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
              onClick={() => void updatePolicy({ allow_audio_capture: true }).catch((e) => setLocalError(String(e)))}
            >
              Allow Microphone
            </Button>
          </div>
        )}

        {/* Two Distinct Voice Workflows */}
        <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
          <section className="p-5 rounded-[var(--radius-xl)] bg-[var(--bg-surface)] border border-[var(--border-subtle)] space-y-4">
            <div className="flex items-start justify-between gap-3">
              <div className="flex items-center gap-2.5">
                <span className="w-9 h-9 rounded-[var(--radius-md)] bg-[var(--accent-soft)] border border-[var(--accent-border)] flex items-center justify-center text-[var(--accent)]">
                  <Bot className="w-4 h-4" />
                </span>
                <div>
                  <h3 className="text-sm font-semibold text-[var(--text-primary)]">Voice Assistant</h3>
                  <p className="text-xs text-[var(--text-muted)]">Speak directly to Dex</p>
                </div>
              </div>
              <Badge tone={isAssistantListening ? 'accent' : 'neutral'}>{assistantStateLabel}</Badge>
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

            <div className="flex flex-wrap items-center justify-between gap-2 pt-1">
              <div className="flex items-center gap-2">
                <Button
                  variant={isAssistantListening ? 'danger' : 'primary'}
                  size="sm"
                  disabled={!micAllowed}
                  leftIcon={isAssistantListening ? <MicOff className="w-3.5 h-3.5" /> : <Volume2 className="w-3.5 h-3.5" />}
                  onClick={() => (isAssistantListening ? void stopDictation() : void startAssistant('toggle'))}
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
                    .catch((e) => setLocalError(`Wake word mute failed: ${String(e)}`));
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

          <section className="p-5 rounded-[var(--radius-xl)] bg-[var(--bg-surface)] border border-[var(--border-subtle)] space-y-4">
            <div className="flex items-start justify-between gap-3">
              <div className="flex items-center gap-2.5">
                <span className="w-9 h-9 rounded-[var(--radius-md)] bg-[var(--info-soft)] border border-[var(--info-border)] flex items-center justify-center text-[var(--info)]">
                  <Mic className="w-4 h-4" />
                </span>
                <div>
                  <h3 className="text-sm font-semibold text-[var(--text-primary)]">Smart Dictation</h3>
                  <p className="text-xs text-[var(--text-muted)]">Insert cleaned text into any app</p>
                </div>
              </div>
              <Badge tone={isDictationListening ? 'info' : 'neutral'}>{dictationStateLabel}</Badge>
            </div>

            <p className="text-[13px] text-[var(--text-secondary)] leading-relaxed">
              Dictate naturally and let Dex clean fillers and punctuation before typing into the focused window. Press{' '}
              <Kbd>F8</Kbd>.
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
                onClick={() => (isDictationListening ? void stopDictation() : void startDictation('toggle'))}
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

        {/* Local Speech Models (explicit confirmation, progress, cancel, SHA-256) */}
        <section className="space-y-3">
          <h3 className="text-sm font-semibold text-[var(--text-primary)] flex items-center gap-2">
            <Download className="w-4 h-4 text-[var(--accent)]" />
            Local Speech & Cleanup Models
          </h3>
          <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
            <div className="p-4 rounded-[var(--radius-lg)] bg-[var(--bg-surface)] border border-[var(--border-subtle)] space-y-2.5">
              <div className="flex items-start justify-between gap-2">
                <div>
                  <div className="text-[13px] font-semibold text-[var(--text-primary)]">
                    {parakeetStatus?.display_name || 'Parakeet Speech Recognition'}
                  </div>
                  <div className="text-xs text-[var(--text-muted)]">
                    {parakeetStatus
                      ? `${parakeetStatus.size_mb} MB · ${parakeetStatus.license} · ${parakeetStatus.active_backend}`
                      : 'Checking status…'}
                  </div>
                </div>
                <Badge tone={parakeetStatus?.installed ? 'success' : 'warning'}>
                  {parakeetStatus?.installed ? (parakeetStatus.loaded ? 'Loaded' : 'Installed') : 'Not installed'}
                </Badge>
              </div>
              {parakeetStatus && (
                <div className="text-[11px] font-mono text-[var(--text-muted)] break-all">
                  SHA-256: {parakeetStatus.sha256.slice(0, 24)}…
                </div>
              )}
              {renderProgress(parakeetProgress)}
              <div className="flex flex-wrap items-center gap-2 pt-1">
                {downloadingModel === 'parakeet' ? (
                  <Button size="sm" variant="danger" onClick={() => void handleCancelDownload('parakeet')}>
                    Cancel download
                  </Button>
                ) : (
                  <Button
                    size="sm"
                    variant="secondary"
                    disabled={!parakeetStatus || downloadingModel !== null}
                    leftIcon={<Download className="w-3.5 h-3.5" />}
                    onClick={() =>
                      parakeetStatus &&
                      setConfirmDownload({
                        kind: 'parakeet',
                        modelId: settings?.parakeet_model || parakeetStatus.id,
                        name: parakeetStatus.display_name,
                        sizeMb: parakeetStatus.size_mb,
                        license: parakeetStatus.license,
                        sha256: parakeetStatus.sha256,
                      })
                    }
                  >
                    {parakeetStatus?.installed ? 'Verify / Re-download' : 'Download model'}
                  </Button>
                )}
                {parakeetStatus?.loaded && (
                  <Button size="sm" variant="ghost" onClick={() => void handleUnloadParakeet()}>
                    Unload from RAM
                  </Button>
                )}
              </div>
            </div>

            <div className="p-4 rounded-[var(--radius-lg)] bg-[var(--bg-surface)] border border-[var(--border-subtle)] space-y-2.5">
              <div className="flex items-start justify-between gap-2">
                <div>
                  <div className="text-[13px] font-semibold text-[var(--text-primary)]">
                    CleanupTaggerV3.1 (ONNX)
                  </div>
                  <div className="text-xs text-[var(--text-muted)]">
                    {cleanupStatus
                      ? `${cleanupStatus.size_mb} MB · ${cleanupStatus.license}`
                      : 'Checking status…'}
                  </div>
                </div>
                <Badge tone={cleanupStatus?.installed ? 'success' : 'warning'}>
                  {cleanupStatus?.installed ? 'Installed' : 'Not installed'}
                </Badge>
              </div>
              {cleanupStatus && (
                <div className="text-[11px] font-mono text-[var(--text-muted)] break-all">
                  SHA-256: {cleanupStatus.sha256.slice(0, 24)}…
                </div>
              )}
              {renderProgress(cleanupProgress)}
              <div className="flex flex-wrap items-center gap-2 pt-1">
                {downloadingModel === 'cleanup' ? (
                  <Button size="sm" variant="danger" onClick={() => void handleCancelDownload('cleanup')}>
                    Cancel download
                  </Button>
                ) : (
                  <Button
                    size="sm"
                    variant="secondary"
                    disabled={!cleanupStatus || downloadingModel !== null}
                    leftIcon={<Download className="w-3.5 h-3.5" />}
                    onClick={() =>
                      cleanupStatus &&
                      setConfirmDownload({
                        kind: 'cleanup',
                        name: 'CleanupTaggerV3.1 (ONNX)',
                        sizeMb: cleanupStatus.size_mb,
                        license: cleanupStatus.license,
                        sha256: cleanupStatus.sha256,
                      })
                    }
                  >
                    {cleanupStatus?.installed ? 'Verify / Re-download' : 'Download model'}
                  </Button>
                )}
              </div>
            </div>
          </div>
        </section>

        {/* Full Speech Model Picker & Custom .gguf Import (M2) */}
        <section className="space-y-3">
          <h3 className="text-sm font-semibold text-[var(--text-primary)]">
            Speech Model Catalog & Custom .gguf Import
          </h3>
          <div className="p-4 rounded-[var(--radius-lg)] bg-[var(--bg-surface)] border border-[var(--border-subtle)] space-y-3">
            <div className="grid grid-cols-1 sm:grid-cols-2 gap-2">
              {speechModels.map((m) => (
                <div
                  key={m.id}
                  className="flex items-center justify-between gap-2 px-3 py-2 rounded-[var(--radius-md)] bg-[var(--bg-elevated)] border border-[var(--border-subtle)] text-xs"
                >
                  <div className="min-w-0 truncate">
                    <div className="font-medium text-[var(--text-primary)] truncate">{m.display_name}</div>
                    <div className="text-[11px] text-[var(--text-muted)]">
                      {m.languages} · {m.approx_size_mb} MB · {m.license}
                    </div>
                  </div>
                  <Button
                    size="sm"
                    variant={settings?.parakeet_model === m.id ? 'primary' : 'secondary'}
                    onClick={() =>
                      void safeInvoke('switch_speech_model', { modelId: m.id })
                        .then(() => {
                          setStatusNotice(`Selected speech model: ${m.display_name}`);
                          return loadExtras();
                        })
                        .catch((err) => setLocalError(String(err)))
                    }
                  >
                    {settings?.parakeet_model === m.id ? 'Active' : 'Select'}
                  </Button>
                </div>
              ))}
            </div>
            <div className="flex flex-col sm:flex-row gap-2 pt-2 border-t border-[var(--border-subtle)]">
              <Input
                placeholder="Path to local custom ASR .gguf model…"
                value={customGgufPath}
                onChange={(e) => setCustomGgufPath(e.target.value)}
              />
              <Button
                size="sm"
                variant="secondary"
                onClick={() => {
                  if (!customGgufPath.trim()) return;
                  void safeInvoke('import_custom_asr_model', { path: customGgufPath.trim() })
                    .then(() => {
                      setCustomGgufPath('');
                      setStatusNotice('Imported custom GGUF speech model.');
                      return loadExtras();
                    })
                    .catch((err) => setLocalError(String(err)));
                }}
              >
                Import .gguf
              </Button>
            </div>
          </div>
        </section>

        {/* Ordered Output Pipeline (M2) */}
        <section className="space-y-3">
          <div className="flex items-center justify-between gap-2">
            <h3 className="text-sm font-semibold text-[var(--text-primary)]">
              Ordered Output Pipeline
            </h3>
            <Button
              size="sm"
              variant="secondary"
              onClick={() =>
                void safeInvoke('save_output_pipeline', {
                  config: { default_steps: pipelineSteps, app_overrides: {} },
                })
                  .then(() => setStatusNotice('Saved output pipeline order.'))
                  .catch((err) => setLocalError(String(err)))
              }
            >
              Save Pipeline
            </Button>
          </div>
          <div className="p-4 rounded-[var(--radius-lg)] bg-[var(--bg-surface)] border border-[var(--border-subtle)] divide-y divide-[var(--border-subtle)]">
            {pipelineSteps.map((step, idx) => (
              <div key={`${step.kind}-${idx}`} className="flex items-center justify-between gap-3 py-2 text-xs">
                <div className="flex items-center gap-2">
                  <span className="font-mono text-[var(--text-muted)]">{idx + 1}.</span>
                  <span className="font-medium text-[var(--text-primary)]">{step.kind}</span>
                  {step.kind === 'user_script' && !step.approved && (
                    <Badge tone="warning">Approval required</Badge>
                  )}
                </div>
                <input
                  type="checkbox"
                  checked={step.enabled}
                  aria-label={`Enable pipeline step ${step.kind}`}
                  onChange={(e) => {
                    const checked = e.target.checked;
                    setPipelineSteps((prev) =>
                      prev.map((s, i) => (i === idx ? { ...s, enabled: checked } : s))
                    );
                  }}
                />
              </div>
            ))}
          </div>
        </section>

        {/* Writing Profile, Polish, Trigger & Microphone */}
        <section className="space-y-3">
          <h3 className="text-sm font-semibold text-[var(--text-primary)] flex items-center gap-2">
            <Sparkles className="w-4 h-4 text-[var(--accent)]" />
            Dictation Formatting, Polish & Behavior
          </h3>
          <div className="p-4 rounded-[var(--radius-lg)] bg-[var(--bg-surface)] border border-[var(--border-subtle)] divide-y divide-[var(--border-subtle)]">
            <Switch
              label="Remove filler words"
              description="Automatically strip hesitation words like 'um', 'uh', and 'like'."
              checked={profile.remove_fillers}
              disabled={!profileLoaded}
              onChange={(v) => void updateProfile({ remove_fillers: v }).catch((e) => setLocalError(String(e)))}
            />
            <Switch
              label="Spoken punctuation"
              description="Convert spoken phrases like 'comma', 'period', and 'new line' into punctuation."
              checked={profile.spoken_punctuation}
              disabled={!profileLoaded}
              onChange={(v) => void updateProfile({ spoken_punctuation: v }).catch((e) => setLocalError(String(e)))}
            />
            <Switch
              label="Auto-capitalize sentences"
              description="Capitalize the first letter of new sentences automatically."
              checked={profile.auto_capitalize}
              disabled={!profileLoaded}
              onChange={(v) => void updateProfile({ auto_capitalize: v }).catch((e) => setLocalError(String(e)))}
            />
            <Switch
              label="Polish with local Holo (Layer 3)"
              description="Optional local rewrite to fix self-corrections and formatting. Falls back cleanly on timeout."
              checked={Boolean(settings?.dictation_polish_enabled)}
              disabled={!settings}
              onChange={(v) => void persistSettingsPatch({ dictation_polish_enabled: v })}
            />
            <div className="pt-3 grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-4">
              <Select
                label="Dictation trigger mode"
                value={settings?.dictation_trigger_mode || 'hold'}
                disabled={!settings}
                onChange={(e) => void persistSettingsPatch({ dictation_trigger_mode: e.target.value })}
              >
                <option value="hold">Hold to talk</option>
                <option value="toggle">Tap to toggle</option>
              </Select>
              <Input
                label="Polish timeout (ms)"
                type="number"
                min={300}
                max={10000}
                step={100}
                disabled={!settings}
                value={settings?.dictation_polish_timeout_ms ?? 2500}
                onChange={(e) =>
                  void persistSettingsPatch({
                    dictation_polish_timeout_ms: Math.max(300, Math.min(10000, Number(e.target.value) || 2500)),
                  })
                }
              />
              <Select
                label="Microphone device"
                value={selectedDevice}
                onChange={(e) => setSelectedDevice(e.target.value)}
              >
                {devices.length === 0 ? (
                  <option value="">System default microphone</option>
                ) : (
                  devices.map((d) => (
                    <option key={d.name} value={d.name}>
                      {d.name}{d.is_default ? ' (default)' : ''}
                    </option>
                  ))
                )}
              </Select>
              <Select
                label="Casing style"
                value={profile.dev_case_mode}
                disabled={!profileLoaded}
                onChange={(e) =>
                  void updateProfile({ dev_case_mode: e.target.value as DevCaseMode }).catch((err) =>
                    setLocalError(String(err))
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
                  void updateProfile({ language: e.target.value }).catch((err) => setLocalError(String(err)))
                }
              >
                <option value="en">English (en)</option>
                <option value="en-us">English (US)</option>
                <option value="en-gb">English (UK)</option>
              </Select>
              <Select
                label="Speech model"
                value={settings?.parakeet_model || 'parakeet_unified_en'}
                disabled={!settings}
                onChange={(e) => void persistSettingsPatch({ parakeet_model: e.target.value })}
              >
                <option value="parakeet_unified_en">Parakeet Unified EN</option>
                <option value="parakeet_v3">Parakeet v3 Multilingual</option>
              </Select>
            </div>
          </div>
        </section>

        {/* Personal Dictionary, Replacements & Snippets */}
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
                <p className="text-xs text-[var(--text-muted)]">No custom terms added yet.</p>
              ) : (
                dictionary.map((term) => (
                  <span
                    key={term}
                    className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-full bg-[var(--bg-surface)] border border-[var(--border-subtle)] text-xs text-[var(--text-primary)]"
                  >
                    <span>{term}</span>
                    <button
                      type="button"
                      onClick={() => void removeDictionaryTerm(term).catch((e) => setLocalError(String(e)))}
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
              Word Replacements ({Object.keys(replacements).length})
            </h3>
            <form onSubmit={handleAddReplacement} className="flex gap-2">
              <Input
                placeholder="Spoken (e.g. vs code)"
                value={newReplaceFrom}
                onChange={(e) => setNewReplaceFrom(e.target.value)}
              />
              <Input
                placeholder="Replace with (e.g. VS Code)"
                value={newReplaceTo}
                onChange={(e) => setNewReplaceTo(e.target.value)}
              />
              <Button type="submit" variant="secondary" leftIcon={<Plus className="w-3.5 h-3.5" />}>
                Add
              </Button>
            </form>
            <div className="space-y-1.5">
              {Object.keys(replacements).length === 0 ? (
                <p className="text-xs text-[var(--text-muted)]">No replacements configured yet.</p>
              ) : (
                Object.entries(replacements).map(([from, to]) => (
                  <div
                    key={from}
                    className="flex items-center justify-between gap-2 px-3 py-2 rounded-[var(--radius-md)] bg-[var(--bg-surface)] border border-[var(--border-subtle)] text-xs"
                  >
                    <div className="min-w-0 truncate">
                      <span className="font-medium text-[var(--text-primary)]">{from}</span>
                      <span className="mx-2 text-[var(--text-muted)]">→</span>
                      <span className="text-[var(--text-secondary)]">{to}</span>
                    </div>
                    <button
                      type="button"
                      onClick={() => void handleRemoveReplacement(from)}
                      aria-label={`Remove replacement ${from}`}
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

        <section className="space-y-3">
          <h3 className="text-sm font-semibold text-[var(--text-primary)]">
            Voice Snippets ({Object.keys(snippets).length})
          </h3>
          <form onSubmit={handleAddSnippet} className="flex flex-col sm:flex-row gap-2">
            <Input
              placeholder="Spoken cue (e.g. my signoff)"
              value={newSnippetCue}
              onChange={(e) => setNewSnippetCue(e.target.value)}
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
              <p className="text-xs text-[var(--text-muted)]">No voice snippets configured yet.</p>
            ) : (
              Object.entries(snippets).map(([cue, expansion]) => (
                <div
                  key={cue}
                  className="flex items-center justify-between gap-2 px-3 py-2 rounded-[var(--radius-md)] bg-[var(--bg-surface)] border border-[var(--border-subtle)] text-xs"
                >
                  <div className="min-w-0 truncate">
                    <span className="font-medium text-[var(--text-primary)]">{cue}</span>
                    <span className="mx-2 text-[var(--text-muted)]">→</span>
                    <span className="text-[var(--text-secondary)]">{expansion}</span>
                  </div>
                  <button
                    type="button"
                    onClick={() => void handleRemoveSnippet(cue)}
                    aria-label={`Remove snippet ${cue}`}
                    className="text-[var(--text-muted)] hover:text-[var(--error)] cursor-pointer shrink-0"
                  >
                    <Trash2 className="w-3.5 h-3.5" />
                  </button>
                </div>
              ))
            )}
          </div>
        </section>

        {/* Transcription History (raw vs cleaned, copy, re-paste, retention) */}
        <section className="space-y-3 pb-4">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <h3 className="text-sm font-semibold text-[var(--text-primary)] flex items-center gap-2">
              <History className="w-4 h-4 text-[var(--text-muted)]" />
              Recent Transcriptions
            </h3>
            <div className="flex flex-wrap items-center gap-2">
              <select
                aria-label="Dictation history retention"
                value={settings?.dictation_history_retention || 'week'}
                onChange={(e) => void handleRetentionChange(e.target.value)}
                className="h-8 px-2.5 rounded-[var(--radius-md)] bg-[var(--bg-input)] border border-[var(--border-subtle)] text-xs text-[var(--text-primary)]"
              >
                <option value="off">Off (don't save)</option>
                <option value="day">Keep 1 day</option>
                <option value="week">Keep 7 days</option>
                <option value="month">Keep 30 days</option>
                <option value="forever">Keep forever</option>
              </select>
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
              description="Dictations you complete with F8 will appear here for review, copy, or re-pasting."
            />
          ) : (
            <div className="space-y-2">
              {history.map((entry) => {
                const expanded = expandedHistoryId === entry.id;
                return (
                  <div
                    key={entry.id}
                    className="p-3 rounded-[var(--radius-md)] bg-[var(--bg-surface)] border border-[var(--border-subtle)] space-y-2"
                  >
                    <div className="flex items-start justify-between gap-2">
                      <div className="min-w-0 flex-1">
                        <p className="text-[13px] text-[var(--text-primary)] whitespace-pre-wrap">
                          {entry.final_text || entry.raw_text}
                        </p>
                        <div className="flex flex-wrap items-center gap-2 mt-1 text-[11px] text-[var(--text-muted)]">
                          <span>{new Date(entry.timestamp_ms).toLocaleString()}</span>
                          {entry.app_process && <span className="font-mono">{entry.app_process}</span>}
                          <span>{entry.model}</span>
                          {entry.polish_used && <Badge tone="accent">Polished</Badge>}
                          <Badge tone={entry.pasted ? 'success' : 'warning'}>
                            {entry.pasted ? 'Pasted' : 'Saved only'}
                          </Badge>
                        </div>
                        {entry.skip_reason && (
                          <p className="text-[11px] text-[var(--warning)] mt-1">{entry.skip_reason}</p>
                        )}
                      </div>
                      <div className="flex items-center gap-1 shrink-0">
                        <Button
                          size="sm"
                          variant="ghost"
                          aria-label="Copy transcription"
                          onClick={() => {
                            void navigator.clipboard
                              ?.writeText(entry.final_text || entry.raw_text)
                              .then(() => setStatusNotice('Copied transcription to clipboard.'))
                              .catch((e) => setLocalError(`Copy failed: ${String(e)}`));
                          }}
                        >
                          <Copy className="w-3.5 h-3.5" />
                        </Button>
                        <Button
                          size="sm"
                          variant="ghost"
                          onClick={() => setExpandedHistoryId(expanded ? null : entry.id)}
                        >
                          {expanded ? 'Hide raw' : 'Compare'}
                        </Button>
                      </div>
                    </div>
                    {expanded && (
                      <div className="pt-2 border-t border-[var(--border-subtle)] grid grid-cols-1 md:grid-cols-2 gap-2 text-xs">
                        <div className="p-2 rounded bg-[var(--bg-elevated)]">
                          <div className="text-[10px] uppercase tracking-wide text-[var(--text-muted)] mb-0.5">
                            Raw ASR
                          </div>
                          <div className="text-[var(--text-secondary)]">{entry.raw_text}</div>
                        </div>
                        <div className="p-2 rounded bg-[var(--bg-elevated)]">
                          <div className="text-[10px] uppercase tracking-wide text-[var(--text-muted)] mb-0.5">
                            Cleaned Output
                          </div>
                          <div className="text-[var(--text-primary)]">{entry.final_text}</div>
                        </div>
                      </div>
                    )}
                  </div>
                );
              })}
            </div>
          )}
        </section>
      </div>

      {/* Explicit download confirmation dialog */}
      <Dialog
        open={confirmDownload !== null}
        onClose={() => setConfirmDownload(null)}
        titleId="confirm-model-download-title"
        lightDismiss
      >
        {confirmDownload && (
          <div className="space-y-4">
            <h2 id="confirm-model-download-title" className="text-base font-semibold text-[var(--text-primary)]">
              Confirm local model download
            </h2>
            <p className="text-[13px] text-[var(--text-secondary)]">
              Download <strong>{confirmDownload.name}</strong> ({confirmDownload.sizeMb} MB, license{' '}
              <code>{confirmDownload.license}</code>) into Dex's local models directory? Files are verified with SHA-256
              and support resuming if interrupted.
            </p>
            <div className="p-2.5 rounded-[var(--radius-sm)] bg-[var(--bg-elevated)] font-mono text-[11px] text-[var(--text-muted)] break-all">
              SHA-256: {confirmDownload.sha256}
            </div>
            <div className="flex items-center justify-end gap-2">
              <Button variant="secondary" onClick={() => setConfirmDownload(null)}>
                Cancel
              </Button>
              <Button variant="primary" onClick={() => void handleConfirmedDownload()}>
                Download ({confirmDownload.sizeMb} MB)
              </Button>
            </div>
          </div>
        )}
      </Dialog>
    </div>
  );
};
