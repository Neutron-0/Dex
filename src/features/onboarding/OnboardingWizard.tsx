import React, { useState, useEffect, useRef } from 'react';
import { useOnboardingStore } from '../../stores/onboardingStore';
import { usePrivacyStore } from '../../stores/privacyStore';
import { tauriService } from '../../services/tauri';
import { safeInvoke } from '../../services/tauriBridge';
import {
  ShieldCheck,
  Mic,
  Keyboard,
  Cpu,
  CheckCircle2,
  AlertCircle,
  ArrowRight,
  ArrowLeft,
  Sparkles,
  Lock,
  Eye,
  Server,
  Terminal,
  Key,
  Loader2,
  Check,
} from 'lucide-react';
import type { PreflightReport, ProviderHealth } from '../../types/onboarding';

const DEFAULT_MODELS: Record<string, string> = {
  grok: 'grok-2',
  groq: 'llama-3.3-70b-versatile',
  gemini: 'gemini-2.0-flash',
  deepseek: 'deepseek-chat',
  openai: 'gpt-4o-mini',
  anthropic: 'claude-3-5-sonnet-20241022',
  ollama: 'llama3',
};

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

  const [apiKey, setApiKey] = useState('');
  const [modelName, setModelName] = useState('llama-3.3-70b-versatile');
  const [testingKey, setTestingKey] = useState(false);
  const [testResult, setTestResult] = useState<{ success: boolean; message: string } | null>(null);
  const [saveError, setSaveError] = useState<string | null>(null);
  const [preflight, setPreflight] = useState<PreflightReport | null>(null);
  // Fields the user has touched: the initial settings load must not
  // overwrite their edits when it resolves late.
  const dirtyRef = useRef({ apiKey: false, model: false, provider: false });
  // Connection-test sequence: edits/provider changes invalidate in-flight
  // results (a green banner for the previous key/model is a false claim).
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
    tauriService
      .getAppSettings()
      .then((s) => {
        if (s) {
          if (s.api_key && !dirtyRef.current.apiKey) setApiKey(s.api_key);
          if (s.model && !dirtyRef.current.model) setModelName(s.model);
          if (s.provider && !dirtyRef.current.provider) setSelectedProvider(s.provider);
        }
      })
      // Never leave an unhandled rejection: a failed load must not crash
      // the wizard (it simply keeps its defaults).
      .catch((err: unknown) => {
        console.warn('Failed to load settings for the wizard:', err);
      });
  }, [fetchReport, fetchPolicy, setSelectedProvider]);

  const handleSelectProvider = (provId: string) => {
    dirtyRef.current.provider = true;
    setSelectedProvider(provId);
    if (DEFAULT_MODELS[provId]) {
      dirtyRef.current.model = true;
      setModelName(DEFAULT_MODELS[provId]);
    }
    invalidateTest();
  };

  const handleTestKey = async () => {
    const seq = ++testSeqRef.current;
    setTestingKey(true);
    setTestResult(null);
    try {
      const base_url =
        selectedProvider === 'grok' ? 'https://api.x.ai/v1' :
        selectedProvider === 'groq' ? 'https://api.groq.com/openai/v1' :
        selectedProvider === 'gemini' ? 'https://generativelanguage.googleapis.com/v1beta/openai' :
        selectedProvider === 'deepseek' ? 'https://api.deepseek.com/v1' :
        selectedProvider === 'anthropic' ? 'https://api.anthropic.com/v1' :
        selectedProvider === 'ollama' ? 'http://localhost:11434/v1' : '';

      const res = await safeInvoke<string>('test_llm_connection', {
        settings: {
          provider: selectedProvider,
          model: modelName,
          api_key: apiKey,
          base_url,
          persona: '',
          auto_start: false,
          voice_language: 'en-us',
          hotkey: 'Ctrl+Shift+D',
          voice_hotkey: 'Ctrl+Shift+V',
        },
      });
      if (seq !== testSeqRef.current) return;
      setTestResult({ success: true, message: res || 'API Key is valid and working!' });
    } catch (err: unknown) {
      if (seq !== testSeqRef.current) return;
      setTestResult({ success: false, message: String(err) });
    } finally {
      if (seq === testSeqRef.current) {
        setTestingKey(false);
      }
    }
  };

  // Returns false (and surfaces the error) when saving fails — callers
  // must not advance/complete the wizard on an unsaved configuration.
  const saveWizardSettings = async (): Promise<boolean> => {
    setSaveError(null);
    try {
      const currentSettings = await tauriService.getAppSettings();
      const base_url =
        selectedProvider === 'grok' ? 'https://api.x.ai/v1' :
        selectedProvider === 'groq' ? 'https://api.groq.com/openai/v1' :
        selectedProvider === 'gemini' ? 'https://generativelanguage.googleapis.com/v1beta/openai' :
        selectedProvider === 'deepseek' ? 'https://api.deepseek.com/v1' :
        selectedProvider === 'anthropic' ? 'https://api.anthropic.com/v1' :
        selectedProvider === 'ollama' ? 'http://localhost:11434/v1' :
        currentSettings.base_url;

      await tauriService.saveAppSettings({
        ...currentSettings,
        provider: selectedProvider,
        model: modelName || currentSettings.model,
        api_key: apiKey || currentSettings.api_key,
        base_url,
      });

      if (selectedProvider !== 'ollama' && selectedProvider !== 'local-react' && selectedProvider !== 'local-vosk') {
        // The privacy policy must be loaded before it can be written: the
        // store refuses to overwrite unread permissions with defaults.
        if (!policyLoaded) {
          await fetchPolicy();
        }
        await updatePolicy({ local_only_mode: false, allow_cloud_egress: true });
      }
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
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-[#07080d]/90 backdrop-blur-md select-none">
      <div className="w-full max-w-xl bg-[#11121c] border border-[#23263b] rounded-3xl shadow-2xl overflow-hidden flex flex-col max-h-[90vh]">
        {/* Header with Step Indicator */}
        <div className="px-8 py-5 border-b border-[#1e2030] flex items-center justify-between bg-[#151624]">
          <div className="flex items-center gap-3">
            <div className="w-8 h-8 rounded-xl bg-violet-600/15 border border-violet-500/30 flex items-center justify-center text-violet-400">
              <Sparkles className="w-4 h-4" />
            </div>
            <div>
              <h1 className="text-sm font-semibold text-gray-100">Dex Setup & Privacy</h1>
              <p className="text-[11px] text-gray-400">
                Step {currentStep} of {totalSteps}
              </p>
            </div>
          </div>

          <div className="flex items-center gap-1.5">
            {Array.from({ length: totalSteps }).map((_, idx) => (
              <div
                key={idx}
                className={`h-1.5 rounded-full transition-all duration-300 ${
                  idx + 1 === currentStep
                    ? 'w-6 bg-violet-400'
                    : idx + 1 < currentStep
                    ? 'w-2 bg-violet-600'
                    : 'w-2 bg-[#25283d]'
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
              <div className="w-16 h-16 rounded-3xl bg-violet-600/10 border border-violet-500/20 flex items-center justify-center text-violet-400 mx-auto">
                <ShieldCheck className="w-8 h-8" />
              </div>
              <div className="space-y-2">
                <h2 className="text-lg font-bold text-gray-100">Welcome to Dex</h2>
                <p className="text-xs text-gray-400 leading-relaxed max-w-md mx-auto">
                  Dex is your local-first intelligent assistant. Unlike cloud agents, Dex processes
                  voice, dictation, and tools entirely on your machine by default with zero cloud telemetry.
                </p>
              </div>

              <div className="p-4 rounded-2xl bg-[#171827] border border-[#26283d] text-left space-y-2">
                <div className="flex items-center gap-2 text-xs font-semibold text-emerald-400">
                  <CheckCircle2 className="w-4 h-4" />
                  <span>Strict Local Execution Guarantee</span>
                </div>
                <p className="text-[11px] text-gray-400">
                  All speech-to-text models, deterministic commands, and activity logs remain on your device.
                  Screenshots and clipboard access start OFF and stay on your machine unless you enable them below; consequential actions (typing, hotkeys, launches, destructive clicks) ask for your approval first, and Esc rejects or stops at any time.
                </p>
              </div>
            </div>
          )}

          {/* STEP 2: Privacy Gate */}
          {currentStep === 2 && (
            <div className="space-y-4">
              <div className="space-y-1">
                <h2 className="text-sm font-bold text-gray-100 flex items-center gap-2">
                  <Lock className="w-4 h-4 text-violet-400" />
                  <span>Privacy Gate & Signal Permissions</span>
                </h2>
                <p className="text-xs text-gray-400">
                  Configure which system signals Dex is permitted to observe.
                </p>
              </div>

              {!policyLoaded && (
                <p className="text-[11px] text-amber-300 bg-amber-500/10 border border-amber-500/30 rounded-xl px-3 py-2">
                  Privacy permissions are still loading — the toggles unlock once they arrive. If loading failed, use Retry on the banner above (the wizard keeps the last known defaults meanwhile).
                </p>
              )}
              <div className="space-y-2.5" inert={!policyLoaded}>
                <label className="flex items-start gap-3 p-3.5 rounded-2xl bg-[#171827] border border-[#26283d] cursor-pointer hover:border-[#353852] transition-colors">
                  <input
                    type="checkbox"
                    checked={policy.allow_audio_capture}
                    onChange={(e) => {
                      void updatePolicy({ allow_audio_capture: e.target.checked }).catch((err: unknown) =>
                        setSaveError(`Privacy setting not saved: ${String(err)}`)
                      );
                    }}
                    className="mt-1 rounded border-gray-700 bg-[#10111a] text-violet-500 focus:ring-0"
                  />
                  <div className="flex-1 text-xs">
                    <div className="font-semibold text-gray-200 flex items-center gap-1.5">
                      <Mic className="w-3.5 h-3.5 text-violet-400" />
                      <span>Audio Input (Microphone)</span>
                    </div>
                    <p className="text-gray-400 text-[11px] mt-0.5">
                      Permits local Vosk speech-to-text for dictation and voice commands.
                    </p>
                  </div>
                </label>

                <label className="flex items-start gap-3 p-3.5 rounded-2xl bg-[#171827] border border-[#26283d] cursor-pointer hover:border-[#353852] transition-colors">
                  <input
                    type="checkbox"
                    checked={policy.allow_window_inspection}
                    onChange={(e) => {
                      void updatePolicy({ allow_window_inspection: e.target.checked }).catch((err: unknown) => setSaveError(`Privacy setting not saved: ${String(err)}`));
                    }}
                    className="mt-1 rounded border-gray-700 bg-[#10111a] text-violet-500 focus:ring-0"
                  />
                  <div className="flex-1 text-xs">
                    <div className="font-semibold text-gray-200 flex items-center gap-1.5">
                      <Eye className="w-3.5 h-3.5 text-cyan-400" />
                      <span>Active Window Title Query</span>
                    </div>
                    <p className="text-gray-400 text-[11px] mt-0.5">
                      Allows Dex to identify the active window title for context-aware dictation formatting.
                    </p>
                  </div>
                </label>

                <label className="flex items-start gap-3 p-3.5 rounded-2xl bg-[#171827] border border-[#26283d] cursor-pointer hover:border-[#353852] transition-colors">
                  <input
                    type="checkbox"
                    checked={policy.allow_agent_observation}
                    onChange={(e) => {
                      void updatePolicy({ allow_agent_observation: e.target.checked }).catch((err: unknown) => setSaveError(`Privacy setting not saved: ${String(err)}`));
                    }}
                    className="mt-1 rounded border-gray-700 bg-[#10111a] text-violet-500 focus:ring-0"
                  />
                  <div className="flex-1 text-xs">
                    <div className="font-semibold text-gray-200 flex items-center gap-1.5">
                      <Terminal className="w-3.5 h-3.5 text-amber-400" />
                      <span>External Coding Agent Awareness</span>
                    </div>
                    <p className="text-gray-400 text-[11px] mt-0.5">
                      Allows non-invasive observation of Cursor and Claude Code process states and logs.
                    </p>
                  </div>
                </label>

                <label className="flex items-start gap-3 p-3.5 rounded-2xl bg-[#171827] border border-[#26283d] cursor-pointer hover:border-[#353852] transition-colors">
                  <input
                    type="checkbox"
                    checked={policy.allow_screen_capture}
                    onChange={(e) => {
                      void updatePolicy({ allow_screen_capture: e.target.checked }).catch((err: unknown) => setSaveError(`Privacy setting not saved: ${String(err)}`));
                    }}
                    className="mt-1 rounded border-gray-700 bg-[#10111a] text-violet-500 focus:ring-0"
                  />
                  <div className="flex-1 text-xs">
                    <div className="font-semibold text-gray-200">
                      <span>Screen Capture Tool (Disabled by default)</span>
                    </div>
                    <p className="text-gray-400 text-[11px] mt-0.5">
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
                <h2 className="text-sm font-bold text-gray-100 flex items-center gap-2">
                  <Cpu className="w-4 h-4 text-violet-400" />
                  <span>AI Engine & Provider Selection</span>
                </h2>
                <p className="text-xs text-gray-400">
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
                        ? 'bg-violet-600/15 border-violet-500/40 text-gray-100'
                        : 'bg-[#171827] border-[#26283d] text-gray-300 hover:border-[#353852]'
                    }`}
                  >
                    <div className="flex items-center justify-between">
                      <div className="flex items-center gap-2 font-semibold text-xs">
                        <Server className="w-4 h-4 text-violet-400" />
                        <span>{prov.name}</span>
                      </div>
                      {getHealthBadge(prov.health)}
                    </div>
                    <p className="text-[11px] text-gray-400 mt-1">
                      Models: {prov.models.join(', ')}
                    </p>
                  </button>
                ))}
              </div>

              {/* API Key & Model Configuration for Selected Provider */}
              {selectedProvider !== 'local-react' && selectedProvider !== 'local-vosk' && (
                <div className="p-4 rounded-2xl bg-[#171827] border border-[#26283d] space-y-3 pt-3">
                  <div className="flex items-center justify-between">
                    <span className="text-xs font-semibold text-gray-200 flex items-center gap-1.5">
                      <Key className="w-3.5 h-3.5 text-violet-400" />
                      <span>Configure {selectedProvider.toUpperCase()} Credentials</span>
                    </span>
                    <span className="text-[10px] text-gray-400">Stored locally</span>
                  </div>

                  <div className="grid grid-cols-1 sm:grid-cols-2 gap-2.5">
                    <div>
                      <label className="text-[10px] text-gray-400 block mb-1">Model Name</label>
                      <input
                        type="text"
                        value={modelName}
                        onChange={(e) => {
                          dirtyRef.current.model = true;
                          setModelName(e.target.value);
                          invalidateTest();
                        }}
                        placeholder="e.g. grok-2 or llama-3.3-70b"
                        className="w-full px-3 py-1.5 rounded-xl bg-[#10111a] border border-[#2d2f47] text-gray-200 text-xs font-mono focus:outline-none focus:border-violet-500"
                      />
                    </div>
                    <div>
                      <label className="text-[10px] text-gray-400 block mb-1">API Key</label>
                      <input
                        type="password"
                        value={apiKey}
                        onChange={(e) => {
                          dirtyRef.current.apiKey = true;
                          setApiKey(e.target.value);
                          invalidateTest();
                        }}
                        placeholder="Paste API key here..."
                        className="w-full px-3 py-1.5 rounded-xl bg-[#10111a] border border-[#2d2f47] text-gray-200 text-xs font-mono focus:outline-none focus:border-violet-500"
                      />
                    </div>
                  </div>

                  <div className="flex items-center gap-2 pt-1">
                    <button
                      type="button"
                      disabled={testingKey || !apiKey.trim()}
                      onClick={() => void handleTestKey()}
                      className="flex items-center gap-1.5 px-3 py-1 rounded-lg bg-[#222438] hover:bg-violet-600/30 text-gray-300 text-xs font-medium border border-[#343752] transition-colors disabled:opacity-40 cursor-pointer"
                    >
                      {testingKey ? (
                        <>
                          <Loader2 className="w-3 h-3 animate-spin text-violet-400" />
                          <span>Testing...</span>
                        </>
                      ) : (
                        <>
                          <Sparkles className="w-3 h-3 text-violet-400" />
                          <span>Test API Key</span>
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
              )}

              {/* Egress notice: finishing setup turns off Strict Local-Only
                  Mode for cloud providers. Never flip that policy silently —
                  the user is told exactly what leaves the machine. */}
              {selectedProvider !== 'local-react' && selectedProvider !== 'local-vosk' && (
                <div className="p-3 rounded-xl bg-amber-500/10 border border-amber-500/30 text-[11px] text-amber-200 flex items-start gap-2">
                  <AlertCircle className="w-3.5 h-3.5 shrink-0 mt-0.5" />
                  <span>
                    Cloud provider selected: finishing setup enables cloud egress and turns off Strict
                    Local-Only Mode so {selectedProvider.toUpperCase()} can answer your requests. The
                    local providers keep everything on this machine. Change it any time in
                    Settings → Privacy.
                  </span>
                </div>
              )}
            </div>
          )}

          {/* STEP 4: Effective Capabilities & Mic Check */}
          {currentStep === 4 && (
            <div className="space-y-4">
              <div className="space-y-1">
                <h2 className="text-sm font-bold text-gray-100 flex items-center gap-2">
                  <Mic className="w-4 h-4 text-violet-400" />
                  <span>Effective Capabilities & Hardware Verification</span>
                </h2>
                <p className="text-xs text-gray-400">
                  Aggregated capability readiness determined by backend provider status and privacy policy.
                </p>
              </div>

              <div className="space-y-3">
                <div className="p-4 rounded-2xl bg-[#171827] border border-[#26283d] space-y-2.5 text-xs">
                  <div className="flex items-center justify-between">
                    <span className="text-gray-400">Default Input Device:</span>
                    <span className="font-semibold text-gray-200">
                      {report?.audio_device_name || 'System Default Microphone'}
                    </span>
                  </div>
                  <div className="flex items-center justify-between">
                    <span className="text-gray-400">Smart Dictation Ready:</span>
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
                    <span className="text-gray-400">Offline Autonomy Guaranteed:</span>
                    <span className="text-emerald-400 font-semibold flex items-center gap-1">
                      <CheckCircle2 className="w-3.5 h-3.5" />
                      {report?.effective_capabilities.offline_guaranteed ? 'Enforced' : 'Cloud Enabled'}
                    </span>
                  </div>
                  <div className="flex items-center justify-between">
                    <span className="text-gray-400">Coding Agent Monitoring:</span>
                    <span
                      className={`font-semibold flex items-center gap-1 ${
                        report?.effective_capabilities.agent_monitoring_available
                          ? 'text-emerald-400'
                          : 'text-gray-500'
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
                <h2 className="text-sm font-bold text-gray-100 flex items-center gap-2">
                  <Keyboard className="w-4 h-4 text-violet-400" />
                  <span>Global Hotkey Configuration</span>
                </h2>
                <p className="text-xs text-gray-400">
                  Dex provides system-wide instant voice hotkeys.
                </p>
              </div>

              <div className="grid grid-cols-2 gap-3">
                <div className="p-4 rounded-2xl bg-[#171827] border border-[#26283d] space-y-2 text-center">
                  <div className="px-3 py-1.5 rounded-xl bg-[#222438] border border-[#343752] font-mono text-sm font-bold text-violet-300 inline-block">
                    F8
                  </div>
                  <div className="font-semibold text-xs text-gray-200">Smart Dictation</div>
                  <p className="text-[10px] text-gray-400">
                    Push-to-talk speech to formatted text in any active window.
                  </p>
                </div>

                <div className="p-4 rounded-2xl bg-[#171827] border border-[#26283d] space-y-2 text-center">
                  <div className="px-3 py-1.5 rounded-xl bg-[#222438] border border-[#343752] font-mono text-sm font-bold text-cyan-300 inline-block">
                    F9
                  </div>
                  <div className="font-semibold text-xs text-gray-200">Voice Assistant</div>
                  <p className="text-[10px] text-gray-400">
                    Fast deterministic tool dispatch or multi-step execution.
                  </p>
                </div>
              </div>
            </div>
          )}

          {/* STEP 6: Complete & Ready */}
          {currentStep === 6 && (
            <div className="space-y-4 text-center py-4">
              <div className="w-16 h-16 rounded-3xl bg-emerald-500/10 border border-emerald-500/20 flex items-center justify-center text-emerald-400 mx-auto">
                <CheckCircle2 className="w-8 h-8" />
              </div>
              <div className="space-y-2">
                <h2 className="text-lg font-bold text-gray-100">Dex is Ready!</h2>
                <p className="text-xs text-gray-400 leading-relaxed max-w-md mx-auto">
                  Your environment and privacy preferences are configured. You can reconfigure any
                  setting at any time in the Settings tab.
                </p>
              </div>

              {preflight && (
                <div className="max-w-md mx-auto text-left p-3 rounded-2xl bg-[#171827] border border-[#26283d] space-y-1.5">
                  <div className="text-[10px] uppercase tracking-wide text-gray-500 font-semibold">
                    Machine preflight — {preflight.status}
                  </div>
                  {preflight.checks.map((check) => (
                    <div key={check.id} className="flex items-start gap-2 text-[11px]">
                      <span
                        className={
                          check.status === 'ok'
                            ? 'text-emerald-400 mt-0.5'
                            : check.status === 'warn'
                              ? 'text-amber-400 mt-0.5'
                              : 'text-rose-400 mt-0.5'
                        }
                      >
                        {check.status === 'ok' ? '✓' : check.status === 'warn' ? '!' : '×'}
                      </span>
                      <span className="text-gray-400">
                        <span className="text-gray-300">{check.label}</span> — {check.detail}
                        {check.advice && (
                          <span className="block text-amber-300/80">{check.advice}</span>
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
        <div className="px-8 py-4 border-t border-[#1e2030] flex items-center justify-between bg-[#151624]">
          {currentStep > 1 ? (
            <button
              onClick={() => setStep(currentStep - 1)}
              className="flex items-center gap-1.5 px-4 py-2 rounded-xl bg-[#1c1d2e] hover:bg-[#272940] text-gray-300 text-xs font-medium border border-[#2c2f48] transition-colors"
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
                className="px-3.5 py-2 rounded-xl text-gray-400 hover:text-gray-200 text-xs font-medium transition-colors cursor-pointer"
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
                className="flex items-center gap-1.5 px-5 py-2 rounded-xl bg-violet-600 hover:bg-violet-500 text-white text-xs font-semibold shadow-lg shadow-violet-600/25 transition-all cursor-pointer"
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
              className="flex items-center gap-1.5 px-6 py-2 rounded-xl bg-emerald-600 hover:bg-emerald-500 text-white text-xs font-semibold shadow-lg shadow-emerald-600/25 transition-all cursor-pointer"
            >
              <span>Get Started</span>
              <CheckCircle2 className="w-3.5 h-3.5" />
            </button>
          )}
        </div>
      </div>
    </div>
  );
};
