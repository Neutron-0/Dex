import React, { useCallback, useEffect, useRef, useState } from 'react';
import {
  Cpu,
  Key,
  Sparkles,
  Loader2,
  AlertCircle,
  Check,
  Globe,
  RefreshCw,
} from 'lucide-react';
import { tauriService } from '../../services/tauri';
import {
  AppSettings,
  ModelCapability,
  ModelInfo,
  ProviderValidationResult,
  ProviderValidationStatus,
} from '../../types/settings';
import { PROVIDER_PRESETS } from './providerPresets';
import { applyProviderSelection } from './providerSelection';

interface ProviderSettingsSectionProps {
  settings: AppSettings;
  setSettings: React.Dispatch<React.SetStateAction<AppSettings>>;
}

type RoleKey =
  | 'model'
  | 'script_model'
  | 'fast_model'
  | 'research_model'
  | 'transcription_model'
  | 'tts_model'
  | 'vision_model'
  | 'embedding_model';

interface RoleDef {
  key: RoleKey;
  label: string;
  tag: string;
  tagClass: string;
  description: string;
  capabilities: ModelCapability[];
}

/** Independent model assignments. Each role is selectable on its own; the
 *  dropdowns are populated from the live provider catalogue, grouped by
 *  verified capability. Models with unknown capability remain selectable
 *  explicitly (their "Other" group) rather than being hidden or guessed. */
const ROLE_DEFS: RoleDef[] = [
  {
    key: 'model',
    label: 'Primary assistant',
    tag: 'Conversation',
    tagClass: 'text-cyan-400',
    description: 'Normal conversational responses and voice answers.',
    capabilities: ['chat'],
  },
  {
    key: 'script_model',
    label: 'Complex reasoning',
    tag: 'Reasoning',
    tagClass: 'text-amber-400',
    description: 'Difficult planning, scripts, debugging and hard problem solving.',
    capabilities: ['chat', 'reasoning'],
  },
  {
    key: 'fast_model',
    label: 'Fast responses',
    tag: 'Low latency',
    tagClass: 'text-emerald-400',
    description: 'Quick turns where speed matters more than depth.',
    capabilities: ['chat'],
  },
  {
    key: 'research_model',
    label: 'Deep research',
    tag: 'Synthesis',
    tagClass: 'text-violet-400',
    description: 'Multi-source web research and comprehensive summaries.',
    capabilities: ['chat', 'reasoning'],
  },
  {
    key: 'transcription_model',
    label: 'Speech recognition',
    tag: 'Audio input',
    tagClass: 'text-sky-400',
    description: 'Transcribes microphone audio (e.g. a Whisper model). Audio-only: cannot chat.',
    capabilities: ['speech_to_text'],
  },
  {
    key: 'tts_model',
    label: 'Text-to-speech (provider)',
    tag: 'Audio output',
    tagClass: 'text-pink-400',
    description: 'Provider-hosted voice model, if offered. Local TTS is chosen in Voice settings.',
    capabilities: ['text_to_speech'],
  },
  {
    key: 'vision_model',
    label: 'Vision',
    tag: 'Multimodal',
    tagClass: 'text-emerald-400',
    description: 'Understands screenshots and images.',
    capabilities: ['vision'],
  },
  {
    key: 'embedding_model',
    label: 'Embeddings',
    tag: 'Memory',
    tagClass: 'text-orange-400',
    description: 'Vector embeddings for memory and retrieval, if supported.',
    capabilities: ['embedding'],
  },
];

const CAPABILITY_LABELS: Record<ModelCapability, string> = {
  chat: 'Chat',
  reasoning: 'Reasoning',
  tool_calling: 'Tool calling',
  speech_to_text: 'Speech-to-text',
  text_to_speech: 'Text-to-speech',
  vision: 'Vision',
  embedding: 'Embedding',
};

const STATUS_STYLES: Record<ProviderValidationStatus, { banner: string; label: string }> = {
  not_configured: { banner: 'bg-gray-500/10 text-gray-300 border-gray-500/30', label: 'Not configured' },
  authenticated: { banner: 'bg-emerald-500/10 text-emerald-300 border-emerald-500/30', label: 'Authenticated — models discovered' },
  invalid_key: { banner: 'bg-rose-500/10 text-rose-300 border-rose-500/30', label: 'Invalid API key' },
  permission_denied: { banner: 'bg-rose-500/10 text-rose-300 border-rose-500/30', label: 'Permission denied' },
  rate_limited: { banner: 'bg-amber-500/10 text-amber-300 border-amber-500/30', label: 'Rate limited' },
  network_unavailable: { banner: 'bg-amber-500/10 text-amber-300 border-amber-500/30', label: 'Network unavailable' },
  provider_unavailable: { banner: 'bg-rose-500/10 text-rose-300 border-rose-500/30', label: 'Provider unavailable' },
  privacy_blocked: { banner: 'bg-amber-500/10 text-amber-300 border-amber-500/30', label: 'Blocked by privacy policy' },
};

/** Preferred initial assignments applied only when the live catalogue
 *  confirms the model exists and the role is currently unassigned. Never
 *  overwrites a user's existing selection on refresh. */
function preferredAssignments(models: ModelInfo[], current: AppSettings): Partial<AppSettings> {
  const ids = new Set(models.map((m) => m.id));
  const patch: Partial<AppSettings> = {};
  const llama70b = 'llama-3.3-70b-versatile';
  if (ids.has(llama70b)) {
    if (!current.model?.trim()) patch.model = llama70b;
    if (!current.script_model?.trim()) patch.script_model = llama70b;
    if (!current.research_model?.trim()) patch.research_model = llama70b;
  }
  const whisperLarge = 'whisper-large-v3';
  if (ids.has(whisperLarge) && !current.transcription_model?.trim()) {
    patch.transcription_model = whisperLarge;
  }
  return patch;
}

export const ProviderSettingsSection: React.FC<ProviderSettingsSectionProps> = ({
  settings,
  setSettings,
}) => {
  const [validating, setValidating] = useState(false);
  const [validation, setValidation] = useState<ProviderValidationResult | null>(null);
  const [testing, setTesting] = useState(false);
  const [testResult, setTestResult] = useState<{ success: boolean; message: string } | null>(null);
  const [latencyMs, setLatencyMs] = useState<number | null>(null);

  const settingsRef = useRef(settings);
  settingsRef.current = settings;
  const debounceTimer = useRef<number | null>(null);
  // Independent monotonic sequences: validation and connection testing are
  // separate operations. Sharing one counter let a test make a validation
  // stale (whose `finally` then skipped clearing the spinner, leaving the
  // Validate button disabled forever).
  const validationSeqRef = useRef(0);
  const testSeqRef = useRef(0);

  // Any credential/model/endpoint edit invalidates an in-flight or
  // displayed connection-test result for the previous values.
  const invalidateTest = useCallback(() => {
    testSeqRef.current += 1;
    setTesting(false);
    setTestResult(null);
    setLatencyMs(null);
  }, []);

  const models = validation?.models ?? [];
  const discoveredIds = new Set(models.map((m) => m.id));

  const runValidation = useCallback(async () => {
    const current = settingsRef.current;
    const seq = ++validationSeqRef.current;
    const isStale = () => seq !== validationSeqRef.current;
    if (!current.api_key.trim() && !current.has_api_key && current.provider !== 'ollama') {
      setValidation({
        status: 'not_configured',
        message: 'Paste an API key first — validation runs automatically after you paste.',
        latency_ms: 0,
        http_status: null,
        models: [],
        provider: current.provider,
        base_url: current.base_url,
      });
      return;
    }
    setValidating(true);
    try {
      const result = await tauriService.validateProvider(current.provider, current.api_key, current.base_url);
      if (isStale()) return;
      setValidation(result);
      setLatencyMs(result.latency_ms);
      if (result.status === 'authenticated' && result.models.length > 0) {
        // Compute the patch against the *current* settings inside the
        // updater: preferredAssignments only fills empty fields, so a
        // model the user selected while validation was in flight must
        // win over the request-time snapshot (which saw it empty).
        setSettings((prev) => {
          const patch = preferredAssignments(result.models, prev);
          return Object.keys(patch).length > 0 ? { ...prev, ...patch } : prev;
        });
      }
    } catch (e) {
      if (isStale()) return;
      setValidation({
        status: 'network_unavailable',
        message: String(e),
        latency_ms: 0,
        http_status: null,
        models: [],
        provider: current.provider,
        base_url: current.base_url,
      });
    } finally {
      // Only the newest validation owns the spinner.
      if (seq === validationSeqRef.current) {
        setValidating(false);
      }
    }
  }, [setSettings]);

  const scheduleValidation = useCallback(() => {
    if (debounceTimer.current !== null) window.clearTimeout(debounceTimer.current);
    debounceTimer.current = window.setTimeout(() => {
      debounceTimer.current = null;
      void runValidation();
    }, 650);
  }, [runValidation]);

  useEffect(() => {
    return () => {
      if (debounceTimer.current !== null) window.clearTimeout(debounceTimer.current);
    };
  }, []);

  // If the parent replaces settings wholesale (initial load, wizard
  // re-fetch), stale validation/test state from the previous provider
  // must not survive under the new provider's fields.
  const prevProviderRef = useRef(settings.provider);
  useEffect(() => {
    if (prevProviderRef.current !== settings.provider) {
      prevProviderRef.current = settings.provider;
      validationSeqRef.current += 1;
      testSeqRef.current += 1;
      setValidating(false);
      setTesting(false);
      setValidation(null);
      setTestResult(null);
      setLatencyMs(null);
    }
  }, [settings.provider]);

  const selectProvider = (newProvider: string) => {
    // Invalidate both in-flight operations: their responses describe the
    // previous provider and must not repopulate this one's banner/models.
    validationSeqRef.current += 1;
    testSeqRef.current += 1;
    setValidating(false);
    setTesting(false);
    setSettings((prev) => applyProviderSelection(prev, newProvider));
    setTestResult(null);
    setLatencyMs(null);
    setValidation(null);
  };

  const handleTestConnection = async () => {
    const snapshot = {
      provider: settings.provider,
      model: settings.model,
      api_key: settings.api_key,
      base_url: settings.base_url,
    };
    const seq = ++testSeqRef.current;
    setTesting(true);
    setTestResult(null);
    setLatencyMs(null);
    try {
      const res = await tauriService.testModelConnection(
        snapshot.provider,
        snapshot.model,
        snapshot.api_key,
        snapshot.base_url
      );
      if (seq !== testSeqRef.current) return;
      setTestResult({ success: res.success, message: res.message });
      setLatencyMs(res.latency_ms);
    } catch (err: unknown) {
      if (seq !== testSeqRef.current) return;
      setTestResult({ success: false, message: String(err) });
    } finally {
      // The test owns its own spinner — it must never be cleared by (or
      // wait for) a validation run.
      if (seq === testSeqRef.current) {
        setTesting(false);
      }
    }
  };

  const roleValue = (def: RoleDef): string => {
    const v = settings[def.key];
    return typeof v === 'string' ? v : '';
  };

  const renderRoleSelect = (def: RoleDef) => {
    const value = roleValue(def);
    const capable = models.filter((m) => (m.capabilities ?? []).some((c) => def.capabilities.includes(c)));
    const other = models.filter((m) => !(m.capabilities ?? []).some((c) => def.capabilities.includes(c)));
    const selectedMissing = value.length > 0 && models.length > 0 && !discoveredIds.has(value);

    return (
      <div key={def.key} className="p-3 rounded-xl bg-[#1a1b2b] border border-[#2c2f48] space-y-1.5">
        <div className="flex items-center justify-between">
          <span className="font-semibold text-gray-200">{def.label}</span>
          <span className={`text-[10px] font-mono ${def.tagClass}`}>{def.tag}</span>
        </div>
        <p className="text-[10px] text-gray-400">{def.description}</p>
        <select
          value={value}
          onChange={(e) => {
            setSettings((prev) => ({ ...prev, [def.key]: e.target.value }));
            invalidateTest();
          }}
          className="w-full px-2.5 py-1.5 rounded-lg bg-[#12131f] border border-[#2b2d42] text-gray-200 font-mono text-xs focus:outline-none focus:border-violet-500"
        >
          <option value="">
            {models.length === 0 ? 'Not assigned — validate to discover models' : 'Not assigned'}
          </option>
          {selectedMissing && <option value={value}>{value} (not in current catalogue)</option>}
          {value && models.length === 0 && <option value={value}>{value}</option>}
          {capable.length > 0 && (
            <optgroup label="Suitable (verified capability)">
              {capable.map((m) => (
                <option key={m.id} value={m.id}>
                  {m.name} ({m.id})
                </option>
              ))}
            </optgroup>
          )}
          {other.length > 0 && (
            <optgroup label="Other discovered models (unverified capability)">
              {other.map((m) => (
                <option key={m.id} value={m.id}>
                  {m.name} ({m.id})
                </option>
              ))}
            </optgroup>
          )}
        </select>
        {selectedMissing && (
          <p className="text-[10px] text-amber-300">
            Previously selected model is not in the current catalogue. Dex will surface the provider error —
            pick a discovered model to replace it.
          </p>
        )}
      </div>
    );
  };

  const statusStyle = validation ? STATUS_STYLES[validation.status] : null;

  return (
    <>
      {/* Provider Selection */}
      <div className="p-4 rounded-2xl bg-[#141522] border border-[#24263a] space-y-3">
        <div className="flex items-center justify-between">
          <label className="text-xs font-semibold text-gray-300 block">
            AI Engine & Model Provider
          </label>
          <span className="text-[11px] text-violet-400 font-medium">Native Routing Enabled</span>
        </div>
        <div className="grid grid-cols-2 sm:grid-cols-4 gap-2.5">
          {Object.entries(PROVIDER_PRESETS).map(([key, p]) => (
            <button
              key={key}
              type="button"
              onClick={() => selectProvider(key)}
              className={`flex flex-col items-center justify-center p-2.5 rounded-xl border text-xs font-medium transition-all relative ${
                settings.provider === key
                  ? 'bg-violet-600/20 border-violet-500 text-violet-200 shadow-sm shadow-violet-500/20'
                  : 'bg-[#1c1d2e] border-[#2d2f47] text-gray-400 hover:text-gray-200 hover:border-[#3d4160]'
              }`}
            >
              {p.tag && (
                <span className="absolute top-1 right-1 text-[8px] uppercase tracking-wider px-1 rounded bg-violet-500/30 text-violet-300">
                  {p.tag}
                </span>
              )}
              <Cpu className="w-4 h-4 mb-1 text-violet-400" />
              <span className="font-semibold text-[11px]">{p.label}</span>
            </button>
          ))}
        </div>
      </div>

      {/* API Key, Validation & Discovery */}
      <div className="p-4 rounded-2xl bg-[#141522] border border-[#24263a] space-y-3">
        <div className="flex items-center justify-between">
          <label className="text-xs font-semibold text-gray-300">API Key</label>
          <span className="text-[10px] text-gray-400">Validated against the provider, then models are discovered automatically</span>
        </div>
        <div className="relative">
          <Key className="w-4 h-4 text-gray-500 absolute left-3.5 top-3" />
          <input
            type="password"
            maxLength={512}
            value={settings.api_key}
            onChange={(e) => {
              setSettings((prev) => ({ ...prev, api_key: e.target.value }));
              invalidateTest();
              // Key changed: previous validation no longer describes it,
              // and its in-flight response must not repopulate the banner.
              validationSeqRef.current += 1;
              setValidating(false);
              setValidation(null);
            }}
            onPaste={() => scheduleValidation()}
            onBlur={() => scheduleValidation()}
            placeholder={
              settings.has_api_key && !settings.api_key
                ? 'Saved key — paste to replace it'
                : 'Paste provider API key here...'
            }
            className="w-full pl-10 pr-4 py-2.5 rounded-xl bg-[#1c1d2e] border border-[#2d2f47] text-gray-200 focus:outline-none focus:border-violet-500 font-mono text-xs"
          />
        </div>

        <div className="pt-1 flex flex-wrap items-center gap-2.5">
          <button
            type="button"
            disabled={validating || (!settings.api_key.trim() && !settings.has_api_key && settings.provider !== 'ollama')}
            onClick={() => void runValidation()}
            className="flex items-center justify-center gap-1.5 px-3.5 py-1.5 rounded-xl bg-violet-600/20 hover:bg-violet-600/30 text-violet-300 text-xs font-medium border border-violet-500/40 transition-colors disabled:opacity-50 cursor-pointer"
          >
            {validating ? (
              <>
                <Loader2 className="w-3.5 h-3.5 animate-spin text-violet-400" />
                <span>Validating & discovering models...</span>
              </>
            ) : (
              <>
                <RefreshCw className="w-3.5 h-3.5 text-violet-400" />
                <span>Validate & refresh models</span>
              </>
            )}
          </button>

          <button
            type="button"
            disabled={testing || !settings.model.trim()}
            onClick={() => void handleTestConnection()}
            className="flex items-center justify-center gap-1.5 px-3.5 py-1.5 rounded-xl bg-[#1c1d2e] hover:bg-[#272940] text-gray-200 text-xs font-medium border border-[#2c2f48] transition-colors disabled:opacity-50 cursor-pointer"
            title={!settings.model.trim() ? 'Assign a Primary assistant model first' : 'Send a minimal test prompt to the Primary assistant model'}
          >
            {testing ? (
              <>
                <Loader2 className="w-3.5 h-3.5 animate-spin text-violet-400" />
                <span>Testing selected model...</span>
              </>
            ) : (
              <>
                <Sparkles className="w-3.5 h-3.5 text-violet-400" />
                <span>Test Primary model</span>
              </>
            )}
          </button>

          {models.length > 0 && (
            <span className="text-[11px] px-2.5 py-1 rounded-lg bg-cyan-500/10 text-cyan-300 border border-cyan-500/30 font-medium">
              {models.length} models discovered
            </span>
          )}

          {latencyMs !== null && latencyMs > 0 && (
            <span className="text-[11px] px-2.5 py-1 rounded-lg bg-emerald-500/10 text-emerald-300 border border-emerald-500/30 font-mono font-medium">
              {latencyMs}ms latency
            </span>
          )}
        </div>

        {validating && (
          <div className="flex items-center gap-1.5 px-3 py-2 rounded-xl text-xs bg-violet-500/10 text-violet-300 border border-violet-500/30">
            <Loader2 className="w-3.5 h-3.5 shrink-0 animate-spin" />
            <span>Validating credentials with {PROVIDER_PRESETS[settings.provider]?.label || settings.provider} and fetching its model catalogue…</span>
          </div>
        )}

        {statusStyle && validation && (
          <div className={`flex items-start gap-1.5 px-3 py-2 rounded-xl text-xs border ${statusStyle.banner}`}>
            {validation.status === 'authenticated' ? (
              <Check className="w-3.5 h-3.5 shrink-0 mt-0.5" />
            ) : (
              <AlertCircle className="w-3.5 h-3.5 shrink-0 mt-0.5" />
            )}
            <span>
              <span className="font-semibold">{statusStyle.label}. </span>
              {validation.message}
            </span>
          </div>
        )}

        {testResult && (
          <div
            className={`flex items-center gap-1.5 px-2.5 py-1 rounded-lg text-xs font-medium ${
              testResult.success
                ? 'bg-emerald-500/15 text-emerald-300 border border-emerald-500/30'
                : 'bg-rose-500/15 text-rose-300 border border-rose-500/30'
            }`}
          >
            {testResult.success ? <Check className="w-3.5 h-3.5" /> : <AlertCircle className="w-3.5 h-3.5" />}
            <span className="truncate max-w-sm">{testResult.message}</span>
          </div>
        )}
      </div>

      {/* Role-Based Model Assignments */}
      <div className="p-4 rounded-2xl bg-[#141522] border border-[#24263a] space-y-4">
        <div className="flex items-center justify-between">
          <div>
            <label className="text-xs font-semibold text-gray-200 block">
              Model assignments by responsibility
            </label>
            <p className="text-[11px] text-gray-400 mt-0.5">
              Each role is independent and saved per provider. Choices come from the live catalogue above —
              no model IDs to type by hand.
            </p>
          </div>
          <span className="text-[10px] px-2 py-0.5 rounded bg-violet-500/20 text-violet-300 border border-violet-500/30 uppercase font-mono">
            Role Routing
          </span>
        </div>

        <div className="grid grid-cols-1 sm:grid-cols-2 gap-3.5 text-xs">
          {ROLE_DEFS.map(renderRoleSelect)}
        </div>
      </div>

      {/* Discovered Catalogue */}
      {models.length > 0 && (
        <div className="p-4 rounded-2xl bg-[#141522] border border-[#24263a] space-y-3">
          <div className="flex items-center justify-between">
            <span className="text-xs font-semibold text-gray-200">
              Provider catalogue ({models.length} models)
            </span>
            <span className="text-[10px] text-gray-500">Source: provider model endpoint</span>
          </div>
          <div className="space-y-1.5 max-h-64 overflow-y-auto pr-1">
            {models.map((m) => (
              <div
                key={m.id}
                className="flex flex-wrap items-center gap-2 px-3 py-2 rounded-lg bg-[#1a1b2b] border border-[#2c2f48] text-xs"
              >
                <span className="font-mono text-gray-100">{m.id}</span>
                {m.owned_by && <span className="text-gray-500">{m.owned_by}</span>}
                {m.context_length ? (
                  <span className="text-gray-500">{Math.round(m.context_length / 1000)}k ctx</span>
                ) : null}
                <span className="ml-auto flex flex-wrap gap-1">
                  {(m.capabilities ?? []).length > 0 ? (
                    (m.capabilities ?? []).map((c) => (
                      <span
                        key={c}
                        className="text-[9px] px-1.5 py-0.5 rounded bg-violet-500/15 text-violet-300 border border-violet-500/25 font-mono"
                      >
                        {CAPABILITY_LABELS[c]}
                      </span>
                    ))
                  ) : (
                    <span className="text-[9px] px-1.5 py-0.5 rounded bg-gray-500/15 text-gray-400 border border-gray-500/25 font-mono">
                      Capability unknown
                    </span>
                  )}
                </span>
              </div>
            ))}
          </div>
          <p className="text-[10px] text-gray-500">
            Models with unknown capability are listed honestly — assign them explicitly if you know the provider supports the task.
          </p>
        </div>
      )}

      {/* Base URL Override */}
      <div className="p-4 rounded-2xl bg-[#141522] border border-[#24263a] space-y-2">
        <div className="flex items-center justify-between">
          <label className="text-xs font-semibold text-gray-300 flex items-center gap-1.5">
            <Globe className="w-3.5 h-3.5 text-violet-400" />
            <span>Base URL / Endpoint</span>
          </label>
          <span className="text-[10px] text-gray-400 font-mono">Auto-configured per provider</span>
        </div>
        <input
          type="text"
          maxLength={2048}
          value={settings.base_url}
          onChange={(e) => {
            setSettings((prev) => ({ ...prev, base_url: e.target.value }));
            invalidateTest();
            // Endpoint changed: any in-flight validation describes the
            // previous endpoint.
            validationSeqRef.current += 1;
            setValidating(false);
            setValidation(null);
          }}
          placeholder="https://api.x.ai/v1 or custom proxy"
          className="w-full px-3 py-2.5 rounded-xl bg-[#1c1d2e] border border-[#2d2f47] text-gray-200 focus:outline-none focus:border-violet-500 font-mono text-xs"
        />
      </div>
    </>
  );
};
