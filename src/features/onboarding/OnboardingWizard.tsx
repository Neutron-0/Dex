import React, { useState, useEffect, useRef } from 'react';
import { useOnboardingStore } from '../../stores/onboardingStore';
import { usePrivacyStore } from '../../stores/privacyStore';
import { tauriService } from '../../services/tauri';
import { safeInvoke, safeListen } from '../../services/tauriBridge';
import type { DetectedLocalPaths } from '../../types/settings';
import type {
  AudioInputDeviceInfo,
  CleanupModelStatus,
  DownloadProgress,
  ParakeetModelStatus,
} from '../../types/voice';
import {
  ShieldCheck,
  Mic,
  Keyboard,
  Cpu,
  CheckCircle2,
  AlertCircle,
  ArrowRight,
  ArrowLeft,
  Zap,
  Lock,
  Eye,
  Server,
  Terminal,
  Loader2,
  Check,
} from 'lucide-react';
import type { PreflightReport, ProviderHealth } from '../../types/onboarding';

export const OnboardingWizard: React.FC = () => {
  const {
    currentStep,
    report,
    selectedProvider,
    setStep,
    setSelectedProvider,
    completeOnboarding,
    fetchReport,
  } = useOnboardingStore();

  const { policy, policyLoaded, updatePolicy, fetchPolicy } = usePrivacyStore();

  const [modelPath, setModelPath] = useState('');
  const [mmprojPath, setMmprojPath] = useState('');
  const [llamaPort, setLlamaPort] = useState(8080);
  const [testingKey, setTestingKey] = useState(false);
  const [testResult, setTestResult] = useState<{ success: boolean; message: string } | null>(null);
  const [saveError, setSaveError] = useState<string | null>(null);
  const [preflight, setPreflight] = useState<PreflightReport | null>(null);
  const [detectedPaths, setDetectedPaths] = useState<DetectedLocalPaths | null>(null);
  const [audioDevices, setAudioDevices] = useState<AudioInputDeviceInfo[]>([]);
  const [parakeetStatus, setParakeetStatus] = useState<ParakeetModelStatus | null>(null);
  const [cleanupStatus, setCleanupStatus] = useState<CleanupModelStatus | null>(null);
  const [dlProgress, setDlProgress] = useState<Record<string, DownloadProgress>>({});
  const [dlBusy, setDlBusy] = useState<'parakeet' | 'cleanup' | null>(null);
  const [dlError, setDlError] = useState<string | null>(null);
  const dirtyRef = useRef({ modelPath: false, mmprojPath: false });
  const testSeqRef = useRef(0);
  const invalidateTest = () => {
    testSeqRef.current += 1;
    setTestingKey(false);
    setTestResult(null);
  };

  useEffect(() => {
    if (currentStep !== 6) return;
    let cancelled = false;
    tauriService
      .runPreflight()
      .then((report) => {
        if (!cancelled) setPreflight(report);
      })
      .catch(() => {
        if (!cancelled) setPreflight(null);
      });
    return () => {
      cancelled = true;
    };
  }, [currentStep]);

  useEffect(() => {
    void fetchReport();
    void fetchPolicy();
    setSelectedProvider('llama-server');
    tauriService
      .getAppSettings()
      .then((s) => {
        if (s) {
          if (s.llama_model_path && !dirtyRef.current.modelPath) setModelPath(s.llama_model_path);
          if (s.llama_mmproj_path && !dirtyRef.current.mmprojPath) setMmprojPath(s.llama_mmproj_path);
          if (s.llama_port) setLlamaPort(s.llama_port);
        }
      })
      .catch((err: unknown) => {
        console.warn('Failed to load settings for the wizard:', err);
      });
    void safeInvoke<DetectedLocalPaths>('detect_local_paths')
      .then((paths) => {
        setDetectedPaths(paths);
        if (paths.llama_model_path && !dirtyRef.current.modelPath) {
          setModelPath((prev) => prev || paths.llama_model_path || '');
        }
        if (paths.llama_mmproj_path && !dirtyRef.current.mmprojPath) {
          setMmprojPath((prev) => prev || paths.llama_mmproj_path || '');
        }
      })
      .catch(() => {});
    void safeInvoke<AudioInputDeviceInfo[]>('list_audio_input_devices')
      .then((list) => setAudioDevices(Array.isArray(list) ? list : []))
      .catch(() => {});
    void safeInvoke<ParakeetModelStatus>('get_parakeet_status')
      .then((s) => setParakeetStatus(s))
      .catch(() => {});
    void safeInvoke<CleanupModelStatus>('get_cleanup_model_status')
      .then((s) => setCleanupStatus(s))
      .catch(() => {});

    let unlisten: (() => void) | undefined;
    let cancelled = false;
    void safeListen<DownloadProgress>('download:progress', (ev) => {
      setDlProgress((prev) => ({ ...prev, [ev.payload.id]: ev.payload }));
    })
      .then((fn) => {
        unlisten = fn;
        if (cancelled) fn();
      })
      .catch(() => {});
    return () => {
      cancelled = true;
      if (unlisten) unlisten();
    };
  }, [fetchReport, setSelectedProvider]);

  const handleWizardDownload = async (kind: 'parakeet' | 'cleanup') => {
    setDlBusy(kind);
    setDlError(null);
    try {
      if (kind === 'parakeet') {
        const s = await safeInvoke<ParakeetModelStatus>('download_parakeet_model', {
          confirmed: true,
        });
        setParakeetStatus(s);
      } else {
        const s = await safeInvoke<CleanupModelStatus>('download_cleanup_model', {
          confirmed: true,
        });
        setCleanupStatus(s);
      }
    } catch (e) {
      setDlError(String(e));
    } finally {
      setDlBusy(null);
    }
  };

  const handleSelectProvider = (provId: string) => {
    setSelectedProvider(provId);
    invalidateTest();
  };

  const handleTestLocalServer = async () => {
    const seq = ++testSeqRef.current;
    setTestingKey(true);
    setTestResult(null);
    try {
      const currentSettings = await tauriService.getAppSettings();
      const res = await safeInvoke<string>('test_llm_connection', {
        settings: {
          ...currentSettings,
          llama_model_path: modelPath || currentSettings.llama_model_path,
          llama_mmproj_path: mmprojPath || currentSettings.llama_mmproj_path,
          llama_port: llamaPort || currentSettings.llama_port,
        },
      });
      if (seq !== testSeqRef.current) return;
      setTestResult({ success: true, message: res || 'Local llama-server is reachable!' });
    } catch (err: unknown) {
      if (seq !== testSeqRef.current) return;
      setTestResult({ success: false, message: String(err) });
    } finally {
      if (seq === testSeqRef.current) {
        setTestingKey(false);
      }
    }
  };

  const saveWizardSettings = async (): Promise<boolean> => {
    setSaveError(null);
    try {
      const currentSettings = await tauriService.getAppSettings();
      await tauriService.saveAppSettings({
        ...currentSettings,
        llama_model_path: modelPath || currentSettings.llama_model_path,
        llama_mmproj_path: mmprojPath || currentSettings.llama_mmproj_path,
        llama_port: llamaPort || currentSettings.llama_port,
      });
      return true;
    } catch (err) {
      console.warn('Failed to save wizard settings:', err);
      setSaveError(`Could not save settings: ${String(err)}`);
      return false;
    }
  };

  const totalSteps = 6;

  const getHealthBadge = (health?: ProviderHealth) => {
    if (!health) return null;
    if (health.status === 'ready') {
      return (
        <span className="text-[10px] px-2 py-0.5 rounded-md bg-emerald-500/15 text-emerald-300 border border-emerald-500/30 flex items-center gap-1">
          <CheckCircle2 className="w-3 h-3" />
          Ready
        </span>
      );
    }
    if (health.status === 'degraded') {
      return (
        <span className="text-[10px] px-2 py-0.5 rounded-md bg-amber-500/15 text-amber-300 border border-amber-500/30 flex items-center gap-1">
          <AlertCircle className="w-3 h-3" />
          Degraded
        </span>
      );
    }
    if (health.status === 'unavailable') {
      return (
        <span className="text-[10px] px-2 py-0.5 rounded-md bg-rose-500/15 text-rose-300 border border-rose-500/30">
          Unavailable
        </span>
      );
    }
    return (
      <span className="text-[10px] px-2 py-0.5 rounded-md bg-neutral-800 text-neutral-400 border border-neutral-700">
        Not Configured
      </span>
    );
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-[var(--bg-elevated)] select-none">
      <div className="w-full max-w-xl bg-[var(--bg-surface)] border border-[var(--border-subtle)] rounded-[8px] shadow-[var(--shadow-floating)] overflow-hidden flex flex-col max-h-[90vh]">
        {/* Header with Step Indicator */}
        <div className="px-6 py-4 border-b border-[var(--border-subtle)] flex items-center justify-between bg-[var(--bg-sidebar)]">
          <div className="flex items-center gap-3">
            <div className="w-8 h-8 rounded-[4px] bg-[var(--accent-soft)] border border-[var(--accent-border)] flex items-center justify-center text-[var(--accent)]">
              <Zap className="w-4 h-4" />
            </div>
            <div>
              <h1 className="text-[14px] font-semibold text-[var(--text-primary)]">Dex setup</h1>
              <p className="text-[12px] text-[var(--text-muted)]">
                Step {currentStep} of {totalSteps}
              </p>
            </div>
          </div>

          <div className="flex items-center gap-1.5">
            {Array.from({ length: totalSteps }).map((_, idx) => (
              <div
                key={idx}
                className={`h-1.5 rounded-full transition-all duration-[var(--duration-fast)] ${
                  idx + 1 === currentStep
                    ? 'w-6 bg-[var(--accent)]'
                    : idx + 1 < currentStep
                    ? 'w-2 bg-[var(--accent)] opacity-50'
                    : 'w-2 bg-[var(--border-strong)]'
                }`}
              />
            ))}
          </div>
        </div>

        {/* Wizard Body */}
        <div className="flex-1 overflow-y-auto p-8 space-y-6">
          {/* STEP 1: Welcome */}
          {currentStep === 1 && (
            <div className="space-y-4 text-center py-4">
              <div className="w-16 h-16 rounded-3xl bg-[var(--accent-soft)] border border-[var(--accent-border)]/20 flex items-center justify-center text-[var(--accent)] mx-auto">
                <ShieldCheck className="w-8 h-8" />
              </div>
              <div className="space-y-2">
                <h2 className="text-xl font-semibold text-[var(--text-primary)]">Welcome to Dex</h2>
                <p className="text-[13px] text-[var(--text-secondary)] leading-relaxed max-w-md mx-auto">
                  Your private, local-first AI assistant for Windows. Talk naturally, dictate into any app, and automate everyday tasks—right on your PC.
                </p>
              </div>

              <div className="p-4 rounded-[var(--radius-lg)] bg-[var(--bg-elevated)] border border-[var(--border-subtle)] text-left space-y-1.5">
                <div className="flex items-center gap-2 text-[13px] font-medium text-[var(--success)]">
                  <CheckCircle2 className="w-4 h-4" />
                  <span>Private by default</span>
                </div>
                <p className="text-xs text-[var(--text-secondary)] leading-relaxed">
                  Voice recognition and assistant actions stay on your computer. Screen capture and clipboard access start off, and Dex always asks before taking important actions. Press Esc anytime to stop.
                </p>
              </div>
            </div>
          )}

          {/* STEP 2: Privacy Gate */}
          {currentStep === 2 && (
            <div className="space-y-4">
              <div className="space-y-1">
                <h2 className="text-sm font-bold text-[var(--text-primary)] flex items-center gap-2">
                  <Lock className="w-4 h-4 text-[var(--accent)]" />
                  <span>Privacy Gate & Signal Permissions</span>
                </h2>
                <p className="text-xs text-[var(--text-secondary)]">
                  Configure which system signals Dex is permitted to observe.
                </p>
              </div>

              {!policyLoaded && (
                <p className="text-[11px] text-amber-300 bg-amber-500/10 border border-amber-500/30 rounded-xl px-3 py-2">
                  Privacy permissions are still loading — the toggles unlock once they arrive. If loading failed, use Retry on the banner above (the wizard keeps the last known defaults meanwhile).
                </p>
              )}
              <div className="space-y-2.5" inert={!policyLoaded}>
                <label className="flex items-start gap-3 p-3.5 rounded-2xl bg-[var(--bg-elevated)] border border-[var(--border-subtle)] cursor-pointer hover:border-[var(--border-strong)] transition-colors">
                  <input
                    type="checkbox"
                    checked={policy.allow_audio_capture}
                    onChange={(e) => {
                      void updatePolicy({ allow_audio_capture: e.target.checked }).catch((err: unknown) =>
                        setSaveError(`Privacy setting not saved: ${String(err)}`)
                      );
                    }}
                    className="mt-1 rounded border-gray-700 bg-[var(--bg-app)] text-[var(--accent)] focus:ring-0"
                  />
                  <div className="flex-1 text-xs">
                    <div className="font-semibold text-[var(--text-primary)] flex items-center gap-1.5">
                      <Mic className="w-3.5 h-3.5 text-[var(--accent)]" />
                      <span>Audio Input (Microphone)</span>
                    </div>
                    <p className="text-[var(--text-secondary)] text-[11px] mt-0.5">
                      Permits local Vosk speech-to-text for dictation and voice commands.
                    </p>
                  </div>
                </label>

                <label className="flex items-start gap-3 p-3.5 rounded-2xl bg-[var(--bg-elevated)] border border-[var(--border-subtle)] cursor-pointer hover:border-[var(--border-strong)] transition-colors">
                  <input
                    type="checkbox"
                    checked={policy.allow_window_inspection}
                    onChange={(e) => {
                      void updatePolicy({ allow_window_inspection: e.target.checked }).catch((err: unknown) => setSaveError(`Privacy setting not saved: ${String(err)}`));
                    }}
                    className="mt-1 rounded border-gray-700 bg-[var(--bg-app)] text-[var(--accent)] focus:ring-0"
                  />
                  <div className="flex-1 text-xs">
                    <div className="font-semibold text-[var(--text-primary)] flex items-center gap-1.5">
                      <Eye className="w-3.5 h-3.5 text-cyan-400" />
                      <span>Active Window Title Query</span>
                    </div>
                    <p className="text-[var(--text-secondary)] text-[11px] mt-0.5">
                      Allows Dex to identify the active window title for context-aware dictation formatting.
                    </p>
                  </div>
                </label>

                <label className="flex items-start gap-3 p-3.5 rounded-2xl bg-[var(--bg-elevated)] border border-[var(--border-subtle)] cursor-pointer hover:border-[var(--border-strong)] transition-colors">
                  <input
                    type="checkbox"
                    checked={policy.allow_agent_observation}
                    onChange={(e) => {
                      void updatePolicy({ allow_agent_observation: e.target.checked }).catch((err: unknown) => setSaveError(`Privacy setting not saved: ${String(err)}`));
                    }}
                    className="mt-1 rounded border-gray-700 bg-[var(--bg-app)] text-[var(--accent)] focus:ring-0"
                  />
                  <div className="flex-1 text-xs">
                    <div className="font-semibold text-[var(--text-primary)] flex items-center gap-1.5">
                      <Terminal className="w-3.5 h-3.5 text-amber-400" />
                      <span>External Coding Agent Awareness</span>
                    </div>
                    <p className="text-[var(--text-secondary)] text-[11px] mt-0.5">
                      Allows non-invasive observation of Cursor and Claude Code process states and logs.
                    </p>
                  </div>
                </label>

                <label className="flex items-start gap-3 p-3.5 rounded-2xl bg-[var(--bg-elevated)] border border-[var(--border-subtle)] cursor-pointer hover:border-[var(--border-strong)] transition-colors">
                  <input
                    type="checkbox"
                    checked={policy.allow_screen_capture}
                    onChange={(e) => {
                      void updatePolicy({ allow_screen_capture: e.target.checked }).catch((err: unknown) => setSaveError(`Privacy setting not saved: ${String(err)}`));
                    }}
                    className="mt-1 rounded border-gray-700 bg-[var(--bg-app)] text-[var(--accent)] focus:ring-0"
                  />
                  <div className="flex-1 text-xs">
                    <div className="font-semibold text-[var(--text-primary)]">
                      <span>Screen Capture Tool (Disabled by default)</span>
                    </div>
                    <p className="text-[var(--text-secondary)] text-[11px] mt-0.5">
                      Allows manual execution of the desktop screenshot tool on command.
                    </p>
                  </div>
                </label>
              </div>
            </div>
          )}

          {/* STEP 3: Provider Configuration */}
          {currentStep === 3 && (
            <div className="space-y-4">
              <div className="space-y-1">
                <h2 className="text-sm font-bold text-[var(--text-primary)] flex items-center gap-2">
                  <Cpu className="w-4 h-4 text-[var(--accent)]" />
                  <span>AI Engine & Provider Selection</span>
                </h2>
                <p className="text-xs text-[var(--text-secondary)]">
                  Select your primary execution backend. Health is evaluated live by the backend.
                </p>
              </div>

              <div className="space-y-2.5 max-h-56 overflow-y-auto pr-1">
                {report?.providers.map((prov) => (
                  <button
                    type="button"
                    key={prov.id}
                    aria-pressed={selectedProvider === prov.id}
                    onClick={() => handleSelectProvider(prov.id)}
                    className={`w-full text-left p-3.5 rounded-2xl border cursor-pointer transition-colors ${
                      selectedProvider === prov.id
                        ? 'bg-[var(--accent-soft)] border-[var(--accent-border)]/40 text-[var(--text-primary)]'
                        : 'bg-[var(--bg-elevated)] border-[var(--border-subtle)] text-[var(--text-secondary)] hover:border-[var(--border-strong)]'
                    }`}
                  >
                    <div className="flex items-center justify-between">
                      <div className="flex items-center gap-2 font-semibold text-xs">
                        <Server className="w-4 h-4 text-[var(--accent)]" />
                        <span>{prov.name}</span>
                      </div>
                      {getHealthBadge(prov.health)}
                    </div>
                    <p className="text-[11px] text-[var(--text-secondary)] mt-1">
                      Models: {prov.models.join(', ')}
                    </p>
                  </button>
                ))}
              </div>

              {/* Local Holo3.1-4B GGUF Paths */}
              <div className="p-4 rounded-2xl bg-[var(--bg-elevated)] border border-[var(--border-subtle)] space-y-3 pt-3">
                <div className="flex items-center justify-between">
                  <span className="text-xs font-semibold text-[var(--text-primary)] flex items-center gap-1.5">
                    <Cpu className="w-3.5 h-3.5 text-[var(--accent)]" />
                    <span>Holo3.1-4B Q8_0 Local Paths (127.0.0.1:{llamaPort})</span>
                  </span>
                  <span className="text-[10px] text-emerald-400">100% Local</span>
                </div>

                <div className="grid grid-cols-1 gap-2.5">
                  <div>
                    <label className="text-[10px] text-[var(--text-secondary)] block mb-1">Holo3.1-4B Q8_0 GGUF Path</label>
                    <input
                      type="text"
                      value={modelPath}
                      onChange={(e) => {
                        dirtyRef.current.modelPath = true;
                        setModelPath(e.target.value);
                        invalidateTest();
                      }}
                      placeholder="C:\Models\Holo3.1-4B-Q8_0.gguf"
                      className="w-full px-3 py-1.5 rounded-xl bg-[var(--bg-app)] border border-[var(--border-subtle)] text-[var(--text-primary)] text-xs font-mono focus:outline-none focus:border-[var(--accent-border)]"
                    />
                  </div>
                  <div>
                    <label className="text-[10px] text-[var(--text-secondary)] block mb-1">mmproj Vision File Path</label>
                    <input
                      type="text"
                      value={mmprojPath}
                      onChange={(e) => {
                        dirtyRef.current.mmprojPath = true;
                        setMmprojPath(e.target.value);
                        invalidateTest();
                      }}
                      placeholder="C:\Models\mmproj-Holo3.1-4B-F16.gguf"
                      className="w-full px-3 py-1.5 rounded-xl bg-[var(--bg-app)] border border-[var(--border-subtle)] text-[var(--text-primary)] text-xs font-mono focus:outline-none focus:border-[var(--accent-border)]"
                    />
                  </div>
                </div>

                <div className="flex items-center gap-2 pt-1">
                  <button
                    type="button"
                    disabled={testingKey}
                    onClick={() => void handleTestLocalServer()}
                    className="flex items-center gap-1.5 px-3 py-1 rounded-lg bg-[var(--bg-elevated)] hover:bg-[var(--accent-soft)] text-[var(--text-secondary)] text-xs font-medium border border-[var(--border-subtle)] transition-colors disabled:opacity-40 cursor-pointer"
                  >
                    {testingKey ? (
                      <>
                        <Loader2 className="w-3 h-3 animate-spin text-[var(--accent)]" />
                        <span>Testing...</span>
                      </>
                    ) : (
                      <>
                        <Zap className="w-3 h-3 text-[var(--accent)]" />
                        <span>Test Local Server</span>
                      </>
                    )}
                  </button>

                  {testResult && (
                    <span
                      className={`text-[11px] font-medium flex items-center gap-1 px-2 py-0.5 rounded-md ${
                        testResult.success
                          ? 'text-emerald-300 bg-emerald-500/10'
                          : 'text-rose-300 bg-rose-500/10'
                        }`}
                      >
                        {testResult.success ? <Check className="w-3 h-3" /> : <AlertCircle className="w-3 h-3" />}
                        <span className="truncate max-w-xs">{testResult.message}</span>
                      </span>
                  )}
                </div>
              </div>
            </div>
          )}

          {/* STEP 4: Effective Capabilities & Mic Check */}
          {currentStep === 4 && (
            <div className="space-y-4">
              <div className="space-y-1">
                <h2 className="text-sm font-bold text-[var(--text-primary)] flex items-center gap-2">
                  <Mic className="w-4 h-4 text-[var(--accent)]" />
                  <span>Effective Capabilities & Hardware Verification</span>
                </h2>
                <p className="text-xs text-[var(--text-secondary)]">
                  Aggregated capability readiness determined by backend provider status and privacy policy.
                </p>
              </div>

              <div className="space-y-3">
                <div className="p-4 rounded-2xl bg-[var(--bg-elevated)] border border-[var(--border-subtle)] space-y-2.5 text-xs">
                  <div className="flex items-center justify-between">
                    <span className="text-[var(--text-secondary)]">Default Input Device:</span>
                    <span className="font-semibold text-[var(--text-primary)]">
                      {report?.audio_device_name ||
                        audioDevices.find((d) => d.is_default)?.name ||
                        'System Default Microphone'}
                    </span>
                  </div>
                  {audioDevices.length > 0 && (
                    <div className="text-[11px] text-[var(--text-muted)]">
                      Detected microphones: {audioDevices.map((d) => d.name).join(', ')}
                    </div>
                  )}
                  {detectedPaths?.models_root_dir && (
                    <div className="text-[11px] text-[var(--text-muted)] font-mono break-all">
                      Models folder: {detectedPaths.models_root_dir}
                    </div>
                  )}
                </div>

                {/* Optional one-click local speech & cleanup model downloads */}
                <div className="p-4 rounded-2xl bg-[var(--bg-elevated)] border border-[var(--border-subtle)] space-y-3 text-xs">
                  <div className="font-semibold text-[var(--text-primary)]">
                    Local Speech Models (optional download, SHA-256 verified)
                  </div>
                  {dlError && (
                    <div className="text-[11px] text-[var(--error)] bg-[var(--error-soft)] border border-[var(--error-border)] rounded-lg px-2.5 py-1.5">
                      {dlError}
                    </div>
                  )}
                  <div className="flex items-center justify-between gap-2">
                    <div className="min-w-0">
                      <div className="font-medium text-[var(--text-primary)]">
                        Parakeet Unified EN ({parakeetStatus?.size_mb ?? 697} MB)
                      </div>
                      <div className="text-[11px] text-[var(--text-muted)]">
                        {parakeetStatus?.installed
                          ? 'Installed and ready'
                          : dlBusy === 'parakeet'
                            ? `${Object.values(dlProgress).find((p) => p.id.startsWith('parakeet:'))?.phase ?? 'downloading'}…`
                            : 'Not installed (CC-BY-4.0)'}
                      </div>
                    </div>
                    {dlBusy === 'parakeet' ? (
                      <button
                        type="button"
                        onClick={() => void safeInvoke('cancel_parakeet_download')}
                        className="px-3 py-1 rounded-lg bg-[var(--error-soft)] border border-[var(--error-border)] text-[var(--error)] text-[11px] font-medium cursor-pointer"
                      >
                        Cancel
                      </button>
                    ) : !parakeetStatus?.installed ? (
                      <button
                        type="button"
                        disabled={dlBusy !== null}
                        onClick={() => void handleWizardDownload('parakeet')}
                        className="px-3 py-1 rounded-lg bg-[var(--accent-soft)] text-[var(--accent-fg)] text-[11px] font-medium disabled:opacity-50 cursor-pointer"
                      >
                        Download
                      </button>
                    ) : null}
                  </div>
                  <div className="flex items-center justify-between gap-2">
                    <div className="min-w-0">
                      <div className="font-medium text-[var(--text-primary)]">
                        CleanupTaggerV3.1 ({cleanupStatus?.size_mb ?? 25} MB)
                      </div>
                      <div className="text-[11px] text-[var(--text-muted)]">
                        {cleanupStatus?.installed
                          ? 'Installed and ready'
                          : dlBusy === 'cleanup'
                            ? `${dlProgress['cleanup:v3']?.phase ?? 'downloading'}…`
                            : 'Not installed (Apache-2.0)'}
                      </div>
                    </div>
                    {dlBusy === 'cleanup' ? (
                      <button
                        type="button"
                        onClick={() => void safeInvoke('cancel_cleanup_download')}
                        className="px-3 py-1 rounded-lg bg-[var(--error-soft)] border border-[var(--error-border)] text-[var(--error)] text-[11px] font-medium cursor-pointer"
                      >
                        Cancel
                      </button>
                    ) : !cleanupStatus?.installed ? (
                      <button
                        type="button"
                        disabled={dlBusy !== null}
                        onClick={() => void handleWizardDownload('cleanup')}
                        className="px-3 py-1 rounded-lg bg-[var(--accent-soft)] text-[var(--accent-fg)] text-[11px] font-medium disabled:opacity-50 cursor-pointer"
                      >
                        Download
                      </button>
                    ) : null}
                  </div>
                </div>

                <div className="p-4 rounded-2xl bg-[var(--bg-elevated)] border border-[var(--border-subtle)] space-y-2.5 text-xs">
                  <div className="flex items-center justify-between">
                    <span className="text-[var(--text-secondary)]">Smart Dictation Ready:</span>
                    <span
                      className={`font-semibold flex items-center gap-1 ${
                        report?.effective_capabilities.dictation_available
                          ? 'text-emerald-400'
                          : 'text-amber-400'
                      }`}
                    >
                      <CheckCircle2 className="w-3.5 h-3.5" />
                      {report?.effective_capabilities.dictation_available
                        ? 'Ready & Enabled'
                        : 'Unavailable'}
                    </span>
                  </div>
                  <div className="flex items-center justify-between">
                    <span className="text-[var(--text-secondary)]">Offline Autonomy Guaranteed:</span>
                    <span className="text-emerald-400 font-semibold flex items-center gap-1">
                      <CheckCircle2 className="w-3.5 h-3.5" />
                      {report?.effective_capabilities.offline_guaranteed ? 'Enforced' : 'Cloud Enabled'}
                    </span>
                  </div>
                  <div className="flex items-center justify-between">
                    <span className="text-[var(--text-secondary)]">Coding Agent Monitoring:</span>
                    <span
                      className={`font-semibold flex items-center gap-1 ${
                        report?.effective_capabilities.agent_monitoring_available
                          ? 'text-emerald-400'
                          : 'text-[var(--text-muted)]'
                      }`}
                    >
                      <CheckCircle2 className="w-3.5 h-3.5" />
                      {report?.effective_capabilities.agent_monitoring_available
                        ? 'Active & Ready'
                        : 'Disabled / No Agents'}
                    </span>
                  </div>
                </div>
              </div>
            </div>
          )}

          {/* STEP 5: Hotkey Check */}
          {currentStep === 5 && (
            <div className="space-y-4">
              <div className="space-y-1">
                <h2 className="text-sm font-bold text-[var(--text-primary)] flex items-center gap-2">
                  <Keyboard className="w-4 h-4 text-[var(--accent)]" />
                  <span>Global Hotkey Configuration</span>
                </h2>
                <p className="text-xs text-[var(--text-secondary)]">
                  Dex provides system-wide instant voice hotkeys.
                </p>
              </div>

              <div className="grid grid-cols-2 gap-3">
                <div className="p-4 rounded-2xl bg-[var(--bg-elevated)] border border-[var(--border-subtle)] space-y-2 text-center">
                  <div className="px-3 py-1.5 rounded-xl bg-[var(--bg-elevated)] border border-[var(--border-subtle)] font-mono text-sm font-bold text-[var(--accent)] inline-block">
                    F8
                  </div>
                  <div className="font-semibold text-xs text-[var(--text-primary)]">Smart Dictation</div>
                  <p className="text-[10px] text-[var(--text-secondary)]">
                    Push-to-talk speech to formatted text in any active window.
                  </p>
                </div>

                <div className="p-4 rounded-2xl bg-[var(--bg-elevated)] border border-[var(--border-subtle)] space-y-2 text-center">
                  <div className="px-3 py-1.5 rounded-[4px] bg-[var(--bg-elevated)] border border-[var(--border-subtle)] font-mono text-[14px] font-semibold text-[var(--accent)] inline-block">
                    F9
                  </div>
                  <div className="font-semibold text-xs text-[var(--text-primary)]">Voice Assistant</div>
                  <p className="text-[10px] text-[var(--text-secondary)]">
                    Fast deterministic tool dispatch or multi-step execution.
                  </p>
                </div>
              </div>
            </div>
          )}

          {/* STEP 6: Complete & Ready */}
          {currentStep === 6 && (
            <div className="space-y-4 text-center py-4">
              <div className="w-12 h-12 rounded-[8px] bg-[var(--success-soft)] border border-[var(--success-border)] flex items-center justify-center text-[var(--state-ok)] mx-auto">
                <CheckCircle2 className="w-6 h-6" />
              </div>
              <div className="space-y-1">
                <h2 className="text-[18px] font-semibold text-[var(--text-primary)]">Setup complete</h2>
                <p className="text-[14px] text-[var(--text-secondary)] leading-snug max-w-md mx-auto">
                  You can change any option later in Settings.
                </p>
              </div>

              {preflight && (
                <div className="max-w-md mx-auto text-left p-3 rounded-[4px] bg-[var(--bg-elevated)] border border-[var(--border-subtle)] space-y-1.5">
                  <div className="text-[12px] uppercase tracking-wide text-[var(--text-muted)] font-semibold">
                    Preflight —{' '}
                    {preflight.checks.some(
                      (c) => c.status !== 'ok' || /unknown|unavailable/i.test(c.detail)
                    )
                      ? 'INCOMPLETE'
                      : preflight.status}
                  </div>
                  {preflight.checks.map((check) => (
                    <div key={check.id} className="flex items-start gap-2 text-[12px]">
                      <span
                        className={
                          check.status === 'ok'
                            ? 'text-[var(--state-ok)] mt-0.5'
                            : check.status === 'warn'
                              ? 'text-[var(--state-approval)] mt-0.5'
                              : 'text-[var(--state-error)] mt-0.5'
                        }
                      >
                        {check.status === 'ok' ? '✓' : check.status === 'warn' ? '!' : '×'}
                      </span>
                      <span className="text-[var(--text-secondary)]">
                        <span className="text-[var(--text-primary)]">{check.label}</span> — {check.detail}
                        {check.advice && (
                          <span className="block text-[var(--state-approval)]">{check.advice}</span>
                        )}
                      </span>
                    </div>
                  ))}
                </div>
              )}
            </div>
          )}
        </div>

        {/* Wizard Footer Navigation */}
        {saveError && (
          <div className="mx-8 mt-3 px-4 py-2.5 rounded-xl bg-rose-600/15 border border-rose-500/40 text-rose-200 text-xs">
            {saveError}
          </div>
        )}
        <div className="px-8 py-4 border-t border-[var(--border-subtle)] flex items-center justify-between bg-[var(--bg-sidebar)]">
          {currentStep > 1 ? (
            <button
              onClick={() => setStep(currentStep - 1)}
              className="flex items-center gap-1.5 px-4 py-2 rounded-xl bg-[var(--bg-input)] hover:bg-[var(--bg-hover)] text-[var(--text-secondary)] text-xs font-medium border border-[var(--border-subtle)] transition-colors"
            >
              <ArrowLeft className="w-3.5 h-3.5" />
              <span>Back</span>
            </button>
          ) : (
            <div />
          )}

          {currentStep < totalSteps ? (
            <div className="flex items-center gap-2">
              <button
                onClick={async () => {
                  try {
                    await completeOnboarding();
                  } catch (err: unknown) {
                    setSaveError(`Could not finish setup: ${String(err)}`);
                  }
                }}
                className="px-3.5 py-2 rounded-xl text-[var(--text-secondary)] hover:text-[var(--text-primary)] text-xs font-medium transition-colors cursor-pointer"
              >
                Skip Setup
              </button>
              <button
                onClick={async () => {
                  if (currentStep === 3) {
                    const saved = await saveWizardSettings();
                    if (!saved) return; // stay on step; error banner shows why
                    await fetchReport();
                  }
                  setStep(currentStep + 1);
                }}
                className="flex items-center gap-1.5 px-4 h-8 rounded-[4px] bg-[var(--accent)] hover:bg-[var(--accent-hover)] text-[var(--accent-fg)] text-[12px] font-semibold transition-colors cursor-pointer"
              >
                <span>Continue</span>
                <ArrowRight className="w-3.5 h-3.5" />
              </button>
            </div>
          ) : (
            <button
              onClick={async () => {
                const saved = await saveWizardSettings();
                if (!saved) return; // do not complete onboarding unsaved
                try {
                  await completeOnboarding();
                } catch (err: unknown) {
                  setSaveError(`Could not finish setup: ${String(err)}`);
                }
              }}
              className="flex items-center gap-1.5 px-4 h-8 rounded-[4px] bg-[var(--accent)] hover:bg-[var(--accent-hover)] text-[var(--accent-fg)] text-[12px] font-semibold transition-colors cursor-pointer"
            >
              <span>Done</span>
              <CheckCircle2 className="w-3.5 h-3.5" />
            </button>
          )}
        </div>
      </div>
    </div>
  );
};
