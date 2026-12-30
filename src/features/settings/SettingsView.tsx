// Structured Assistant-First Settings Experience
// Left-side category navigation, section search, real backend settings, and clean typography.

import React, { useEffect, useMemo, useRef, useState } from 'react';
import {
  Bot,
  CalendarClock,
  Cat,
  Check,
  Database,
  Mic,
  Palette,
  RotateCcw,
  Save,
  Search,
  Shield,
  Sliders,
  Wrench,
} from 'lucide-react';
import { tauriService } from '../../services/tauri';
import { safeInvoke } from '../../services/tauriBridge';
import { useVoiceStore } from '../../stores/voiceStore';
import { usePrivacyStore } from '../../stores/privacyStore';
import { useOnboardingStore } from '../../stores/onboardingStore';
import { useThemeStore, type AccentPreset, type ThemeMode, type UiDensity } from '../../stores/themeStore';
import type { AppSettings, HotkeyConflict, McpToolSpec } from '../../types/settings';
import { PrivacySettingsSection } from './PrivacySettingsSection';
import { VoiceSettingsSection } from './VoiceSettingsSection';
import { LlamaServerSettingsSection } from './LlamaServerSettingsSection';
import { AutonomySettingsSection } from './AutonomySettingsSection';
import { BridgeTokensSection } from './BridgeTokensSection';
import { CyberCatGallery } from '../pet/CyberCatGallery';
import { SystemHealthSection } from './SystemHealthSection';
import {
  Button,
  ErrorBanner,
  Input,
  SectionHeading,
  Select,
  Switch,
  Textarea,
  useToastStore,
} from '../../components/ui';

export type SettingsSectionId =
  | 'general'
  | 'appearance'
  | 'assistant'
  | 'voice'
  | 'automations'
  | 'memory'
  | 'privacy'
  | 'companion'
  | 'advanced';

interface CategoryDef {
  id: SettingsSectionId;
  label: string;
  keywords: string;
  icon: React.ReactNode;
}

const CATEGORIES: CategoryDef[] = [
  { id: 'general', label: 'General', keywords: 'startup language onboarding', icon: <Sliders className="w-4 h-4" /> },
  { id: 'appearance', label: 'Appearance', keywords: 'dark light system theme accent density motion sidebar', icon: <Palette className="w-4 h-4" /> },
  { id: 'assistant', label: 'Assistant', keywords: 'model llama persona autonomy approval', icon: <Bot className="w-4 h-4" /> },
  { id: 'voice', label: 'Voice & Dictation', keywords: 'mic voice tts piper windows dictation hotkey wake word dictionary', icon: <Mic className="w-4 h-4" /> },
  { id: 'privacy', label: 'Privacy & Permissions', keywords: 'microphone screen network export delete', icon: <Shield className="w-4 h-4" /> },
  { id: 'companion', label: 'Companion', keywords: 'cyber cat widget animation', icon: <Cat className="w-4 h-4" /> },
  { id: 'advanced', label: 'Advanced', keywords: 'health diagnostics bridge telegram mcp', icon: <Wrench className="w-4 h-4" /> },
];

const DEFAULT_APP_SETTINGS: AppSettings = {
  llama_binary_path: 'llama-server',
  llama_model_path: '',
  llama_mmproj_path: '',
  llama_port: 8080,
  llama_ctx_size: 8192,
  llama_gpu_layers: 99,
  model: 'Holo3.1-4B',
  base_url: 'http://127.0.0.1:8080/v1',
  persona: '',
  auto_start: false,
  voice_language: 'en-us',
  hotkey: 'Ctrl+Shift+D',
  voice_hotkey: 'Ctrl+Shift+V',
  wake_word_enabled: true,
  wake_word_muted: false,
  wake_word_mute_hotkey: 'Ctrl+Shift+M',
  max_autonomous_tier: 'tier2',
  require_plan_approval: false,
  telegram_bot_token: '',
  has_telegram_token: false,
  telegram_chat_id: '',
  mcp_servers: [],
  dictation_trigger_mode: 'hold',
  paste_last_hotkey: 'Ctrl+Alt+V',
  command_mode_hotkey: 'Ctrl+Alt+C',
  parakeet_model: 'parakeet_unified_en',
  parakeet_idle_unload_secs: 0,
  dictation_polish_enabled: false,
  dictation_polish_timeout_ms: 2500,
  dictation_history_retention: 'week',
};

interface SettingsViewProps {
  initialSection?: string;
}

export const SettingsView: React.FC<SettingsViewProps> = ({ initialSection = 'general' }) => {
  const [activeSection, setActiveSection] = useState<SettingsSectionId>(
    (CATEGORIES.some((c) => c.id === initialSection) ? initialSection : 'general') as SettingsSectionId
  );
  const [sectionQuery, setSectionQuery] = useState('');
  const [settings, setSettings] = useState<AppSettings>(DEFAULT_APP_SETTINGS);
  const [baselineJson, setBaselineJson] = useState<string>(JSON.stringify(DEFAULT_APP_SETTINGS));
  const [loaded, setLoaded] = useState(false);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  const [saved, setSaved] = useState(false);
  const [saveError, setSaveError] = useState<string | null>(null);
  const [hotkeyConflicts, setHotkeyConflicts] = useState<HotkeyConflict[]>([]);
  const [mcpTools, setMcpTools] = useState<McpToolSpec[]>([]);
  const [mcpLoading, setMcpLoading] = useState(false);
  const [mcpError, setMcpError] = useState<string | null>(null);
  const [actionLog, setActionLog] = useState<string[]>([]);
  const [actionLogError, setActionLogError] = useState<string | null>(null);
  const savedTimerRef = useRef<number | null>(null);
  const pushToast = useToastStore((s) => s.push);

  const {
    themeMode,
    accent,
    density,
    reducedMotion,
    sidebarCollapsed,
    setThemeMode,
    setAccent,
    setDensity,
    setReducedMotion,
    setSidebarCollapsed,
    resetAppearance,
  } = useThemeStore();

  const {
    dictionary,
    profile,
    fetchDictionary,
    addDictionaryTerm,
    removeDictionaryTerm,
    fetchProfile,
    updateProfile,
    error: voiceError,
  } = useVoiceStore();

  const { policy, policyLoaded, updatePolicy, fetchPolicy, error: privacyError } = usePrivacyStore();
  const { resetOnboarding } = useOnboardingStore();

  useEffect(() => {
    if (CATEGORIES.some((c) => c.id === initialSection)) {
      setActiveSection(initialSection as SettingsSectionId);
    }
  }, [initialSection]);

  useEffect(() => {
    return () => {
      if (savedTimerRef.current !== null) window.clearTimeout(savedTimerRef.current);
    };
  }, []);

  useEffect(() => {
    let cancelled = false;
    tauriService
      .getAppSettings()
      .then((s) => {
        if (cancelled) return;
        if (s) {
          setSettings(s);
          setBaselineJson(JSON.stringify(s));
        }
        setLoaded(true);
      })
      .catch((err: unknown) => {
        if (cancelled) return;
        setLoadError(`Settings could not be loaded: ${String(err)}`);
      });
    void fetchDictionary();
    void fetchProfile();
    void fetchPolicy();
    return () => {
      cancelled = true;
    };
  }, [fetchDictionary, fetchProfile, fetchPolicy]);

  useEffect(() => {
    if (!loaded) return;
    let cancelled = false;
    void safeInvoke<HotkeyConflict[]>('check_hotkey_conflicts', { settings })
      .then((c) => {
        if (!cancelled) setHotkeyConflicts(Array.isArray(c) ? c : []);
      })
      .catch(() => {
        if (!cancelled) setHotkeyConflicts([]);
      });
    return () => {
      cancelled = true;
    };
  }, [loaded, settings]);

  const handleDiscoverMcpTools = async () => {
    setMcpLoading(true);
    setMcpError(null);
    try {
      const tools = await safeInvoke<McpToolSpec[]>('list_mcp_tools');
      setMcpTools(Array.isArray(tools) ? tools : []);
    } catch (e) {
      setMcpError(String(e));
    } finally {
      setMcpLoading(false);
    }
  };

  const handleLoadActionLog = async () => {
    setActionLogError(null);
    try {
      const lines = await safeInvoke<string[]>('get_action_log', { limit: 100 });
      setActionLog(Array.isArray(lines) ? lines : []);
    } catch (e) {
      setActionLogError(String(e));
    }
  };

  const isDirty = loaded && JSON.stringify(settings) !== baselineJson;

  const filteredCategories = useMemo(() => {
    const q = sectionQuery.trim().toLowerCase();
    if (!q) return CATEGORIES;
    return CATEGORIES.filter(
      (c) => c.label.toLowerCase().includes(q) || c.keywords.includes(q)
    );
  }, [sectionQuery]);

  const handleSave = async () => {
    setSaving(true);
    setSaveError(null);
    try {
      await tauriService.saveAppSettings(settings);
      setBaselineJson(JSON.stringify(settings));
      setSaved(true);
      pushToast('Settings saved', 'success');
      if (savedTimerRef.current !== null) window.clearTimeout(savedTimerRef.current);
      savedTimerRef.current = window.setTimeout(() => {
        savedTimerRef.current = null;
        setSaved(false);
      }, 2500);
    } catch (err: unknown) {
      setSaved(false);
      setSaveError(`Settings were not saved: ${String(err)}`);
    } finally {
      setSaving(false);
    }
  };

  const navigateToTab = (tab: string) => {
    window.dispatchEvent(new CustomEvent('dex:navigate-tab', { detail: tab }));
  };

  return (
    <div className="flex flex-col md:flex-row h-full bg-[var(--bg-app)] text-[var(--text-primary)] overflow-hidden">
      {/* Left Settings Navigation */}
      <aside
        aria-label="Settings categories"
        className="w-full md:w-60 shrink-0 border-b md:border-b-0 md:border-r border-[var(--border-subtle)] bg-[var(--bg-sidebar)] p-3 flex flex-col gap-3 overflow-y-auto"
      >
        <Input
          leftSlot={<Search className="w-3.5 h-3.5" />}
          placeholder="Search settings…"
          value={sectionQuery}
          onChange={(e) => setSectionQuery(e.target.value)}
          aria-label="Search settings categories"
        />

        <nav className="flex md:flex-col gap-1 overflow-x-auto md:overflow-x-visible pb-1 md:pb-0">
          {filteredCategories.map((cat) => {
            const active = activeSection === cat.id;
            return (
              <button
                key={cat.id}
                type="button"
                onClick={() => setActiveSection(cat.id)}
                aria-current={active ? 'page' : undefined}
                className={`flex items-center gap-2.5 px-3 h-9 rounded-[var(--radius-md)] text-[13px] font-medium whitespace-nowrap transition-colors cursor-pointer ${
                  active
                    ? 'bg-[var(--accent-soft)] text-[var(--accent)] border border-[var(--accent-border)]'
                    : 'text-[var(--text-secondary)] hover:text-[var(--text-primary)] hover:bg-[var(--bg-hover)] border border-transparent'
                }`}
              >
                {cat.icon}
                <span>{cat.label}</span>
              </button>
            );
          })}
        </nav>
      </aside>

      {/* Main Settings Content */}
      <div className="flex-1 flex flex-col min-w-0 overflow-hidden">
        <div className="flex-1 overflow-y-auto px-6 py-6">
          <div className="max-w-2xl space-y-6">
            {loadError && (
              <ErrorBanner message={`${loadError} Saving is disabled until settings load.`} />
            )}
            {saveError && <ErrorBanner message={saveError} onDismiss={() => setSaveError(null)} />}
            {privacyError && <ErrorBanner message={`Privacy setting not applied: ${privacyError}`} />}
            {voiceError && <ErrorBanner message={`Voice setting not applied: ${voiceError}`} />}

            {activeSection === 'general' && (
              <section className="space-y-6">
                <SectionHeading
                  title="General"
                  description="Startup behavior, language preferences, and first-run setup."
                />

                <div inert={!loaded} className={`space-y-4 ${!loaded ? 'opacity-60' : ''}`}>
                  <Switch
                    label="Launch Dex when Windows starts"
                    description="Start Dex quietly in the background when you sign in to Windows."
                    checked={settings.auto_start}
                    onChange={(v) => setSettings((s) => ({ ...s, auto_start: v }))}
                  />

                  <Select
                    label="Default speech language"
                    value={settings.voice_language}
                    onChange={(e) => setSettings((s) => ({ ...s, voice_language: e.target.value }))}
                    hint="Used by local offline speech recognition."
                    className="max-w-xs"
                  >
                    <option value="en-us">English (United States)</option>
                    <option value="en-gb">English (United Kingdom)</option>
                    <option value="en">English (Generic)</option>
                  </Select>

                  <div className="pt-4 border-t border-[var(--border-subtle)] flex items-center justify-between gap-4">
                    <div>
                      <div className="text-[13px] font-medium text-[var(--text-primary)]">
                        Setup Wizard
                      </div>
                      <p className="text-xs text-[var(--text-muted)] mt-0.5">
                        Re-run the guided onboarding flow to check local models and permissions.
                      </p>
                    </div>
                    <Button variant="secondary" size="sm" onClick={() => void resetOnboarding()}>
                      Run Setup Again
                    </Button>
                  </div>
                </div>
              </section>
            )}

            {activeSection === 'appearance' && (
              <section className="space-y-6">
                <SectionHeading
                  title="Appearance"
                  description="Customize theme, accent color, layout density, and motion."
                  action={
                    <Button
                      variant="ghost"
                      size="sm"
                      leftIcon={<RotateCcw className="w-3.5 h-3.5" />}
                      onClick={() => {
                        resetAppearance();
                        pushToast('Appearance reset to defaults', 'info');
                      }}
                    >
                      Reset
                    </Button>
                  }
                />

                <div className="space-y-5">
                  <div>
                    <label className="block text-[13px] font-medium text-[var(--text-primary)] mb-2">
                      Theme
                    </label>
                    <div className="grid grid-cols-3 gap-2.5">
                      {(['system', 'dark', 'light'] as ThemeMode[]).map((mode) => (
                        <button
                          key={mode}
                          type="button"
                          onClick={() => setThemeMode(mode)}
                          aria-pressed={themeMode === mode}
                          className={`h-10 rounded-[var(--radius-md)] border text-[13px] font-medium capitalize cursor-pointer transition-colors ${
                            themeMode === mode
                              ? 'bg-[var(--accent-soft)] border-[var(--accent-border)] text-[var(--accent)]'
                              : 'bg-[var(--bg-surface)] border-[var(--border-subtle)] text-[var(--text-secondary)] hover:text-[var(--text-primary)]'
                          }`}
                        >
                          {mode}
                        </button>
                      ))}
                    </div>
                  </div>

                  <div>
                    <label className="block text-[13px] font-medium text-[var(--text-primary)] mb-2">
                      Accent color
                    </label>
                    <div className="grid grid-cols-2 lg:grid-cols-4 gap-2.5">
                      {(
                        [
                          ['indigo', 'Indigo', '#7c6cf0'],
                          ['blue', 'Windows Blue', '#0078d4'],
                          ['emerald', 'Emerald', '#10b981'],
                          ['amber', 'Amber', '#f59e0b'],
                        ] as Array<[AccentPreset, string, string]>
                      ).map(([id, label, swatch]) => (
                        <button
                          key={id}
                          type="button"
                          onClick={() => setAccent(id)}
                          aria-pressed={accent === id}
                          className={`flex items-center gap-2 px-3 h-10 rounded-[var(--radius-md)] border text-xs font-medium cursor-pointer transition-colors ${
                            accent === id
                              ? 'bg-[var(--accent-soft)] border-[var(--accent-border)] text-[var(--text-primary)]'
                              : 'bg-[var(--bg-surface)] border-[var(--border-subtle)] text-[var(--text-secondary)]'
                          }`}
                        >
                          <span
                            className="w-3 h-3 rounded-full shrink-0"
                            style={{ backgroundColor: swatch }}
                          />
                          <span className="truncate">{label}</span>
                        </button>
                      ))}
                    </div>
                  </div>

                  <Select
                    label="Interface density"
                    value={density}
                    onChange={(e) => setDensity(e.target.value as UiDensity)}
                    className="max-w-xs"
                  >
                    <option value="comfortable">Comfortable</option>
                    <option value="compact">Compact</option>
                  </Select>

                  <Switch
                    label="Start with collapsed sidebar"
                    description="Keep only icons visible in the left navigation bar."
                    checked={sidebarCollapsed}
                    onChange={setSidebarCollapsed}
                  />

                  <Switch
                    label="Reduce motion"
                    description="Minimize animations and transitions across Dex."
                    checked={reducedMotion}
                    onChange={setReducedMotion}
                  />
                </div>
              </section>
            )}

            {activeSection === 'assistant' && (
              <section className="space-y-6">
                <SectionHeading
                  title="Assistant"
                  description="Local AI model runtime, assistant personality, and safety permissions."
                />
                <div inert={!loaded} className={`space-y-6 ${!loaded ? 'opacity-60' : ''}`}>
                  <LlamaServerSettingsSection settings={settings} setSettings={setSettings} />

                  <Textarea
                    label="Assistant instructions & persona"
                    rows={3}
                    placeholder="Optional guidance for Dex's tone and preferences (e.g., 'Be concise and prefer plain language')…"
                    value={settings.persona}
                    onChange={(e) => setSettings((s) => ({ ...s, persona: e.target.value }))}
                  />

                  <AutonomySettingsSection
                    settings={settings}
                    onChange={(patch) => setSettings((prev) => ({ ...prev, ...patch }))}
                  />
                </div>
              </section>
            )}

            {activeSection === 'voice' && (
              <section className="space-y-6">
                <SectionHeading
                  title="Voice & Dictation"
                  description="Configure speech recognition, neural voices, wake-word mute, hotkeys, and dictionary."
                />

                <div inert={!loaded} className={`space-y-4 ${!loaded ? 'opacity-60' : ''}`}>
                  <Switch
                    label="Enable wake word"
                    description="Allow hands-free activation when unmuted."
                    checked={Boolean(settings.wake_word_enabled)}
                    onChange={(v) => setSettings((s) => ({ ...s, wake_word_enabled: v }))}
                  />

                  <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
                    <Input
                      label="Dashboard shortcut"
                      value={settings.hotkey}
                      onChange={(e) => setSettings((s) => ({ ...s, hotkey: e.target.value }))}
                    />
                    <Input
                      label="Dictation shortcut"
                      value={settings.voice_hotkey}
                      onChange={(e) => setSettings((s) => ({ ...s, voice_hotkey: e.target.value }))}
                    />
                    <Input
                      label="Wake-word mute shortcut"
                      value={settings.wake_word_mute_hotkey ?? 'Ctrl+Shift+M'}
                      onChange={(e) =>
                        setSettings((s) => ({ ...s, wake_word_mute_hotkey: e.target.value }))
                      }
                    />
                    <Input
                      label="Paste last dictation shortcut"
                      value={settings.paste_last_hotkey ?? 'Ctrl+Alt+V'}
                      onChange={(e) =>
                        setSettings((s) => ({ ...s, paste_last_hotkey: e.target.value }))
                      }
                    />
                    <Input
                      label="Command Mode shortcut"
                      value={settings.command_mode_hotkey ?? 'Ctrl+Alt+C'}
                      onChange={(e) =>
                        setSettings((s) => ({ ...s, command_mode_hotkey: e.target.value }))
                      }
                    />
                    <Input label="Emergency stop (reserved)" value="Ctrl+Shift+K" readOnly />
                  </div>
                  {hotkeyConflicts.length > 0 && (
                    <div className="space-y-1.5">
                      {hotkeyConflicts.map((c) => (
                        <ErrorBanner key={c.hotkey} message={c.message} />
                      ))}
                    </div>
                  )}
                </div>

                <VoiceSettingsSection
                  profile={profile}
                  dictionary={dictionary}
                  onUpdateProfile={updateProfile}
                  onAddDictionaryTerm={addDictionaryTerm}
                  onRemoveDictionaryTerm={removeDictionaryTerm}
                />
              </section>
            )}

            {activeSection === 'automations' && (
              <section className="space-y-6">
                <SectionHeading
                  title="Automations"
                  description="Manage routines, voice triggers, and recurring scheduled tasks."
                  action={
                    <Button variant="secondary" size="sm" onClick={() => navigateToTab('automations')}>
                      Open Automations
                    </Button>
                  }
                />
                <p className="text-[13px] text-[var(--text-secondary)] leading-relaxed">
                  Routines can run manually, on a recurring schedule, or when you speak a trigger phrase. All scheduled tasks respect your active autonomy and approval rules.
                </p>
              </section>
            )}

            {activeSection === 'memory' && (
              <section className="space-y-6">
                <SectionHeading
                  title="Memory"
                  description="Control how Dex stores personal facts and preferences locally."
                  action={
                    <Button variant="secondary" size="sm" onClick={() => navigateToTab('memory')}>
                      Browse Memory
                    </Button>
                  }
                />
                <p className="text-[13px] text-[var(--text-secondary)] leading-relaxed">
                  Memories are stored locally in Dex's SQLite database. Secret keys, passwords, and tokens are automatically blocked from long-term memory.
                </p>
                <div className="pt-2">
                  <Button
                    variant="danger"
                    size="sm"
                    onClick={() => {
                      void safeInvoke<number>('clear_memories')
                        .then((count) => pushToast(`Cleared ${count} stored memories`, 'info'))
                        .catch((e) => setSaveError(String(e)));
                    }}
                  >
                    Clear All Memories
                  </Button>
                </div>
              </section>
            )}

            {activeSection === 'privacy' && (
              <section className="space-y-6">
                <SectionHeading
                  title="Privacy & Permissions"
                  description="Control microphone, screen capture, local data retention, and export."
                />
                <PrivacySettingsSection
                  policy={policy}
                  policyLoaded={policyLoaded}
                  onUpdatePolicy={updatePolicy}
                  onResetOnboarding={resetOnboarding}
                />
              </section>
            )}

            {activeSection === 'companion' && (
              <section className="space-y-6">
                <SectionHeading
                  title="Companion"
                  description="Preview Cyber Cat expressions and manage floating desktop behavior."
                />
                <Switch
                  label="Reduce companion animations"
                  description="Respect reduced motion across the dashboard and companion."
                  checked={reducedMotion}
                  onChange={setReducedMotion}
                />
                <CyberCatGallery />
              </section>
            )}

            {activeSection === 'advanced' && (
              <section className="space-y-6">
                <SectionHeading
                  title="Advanced"
                  description="System health, local bridge tokens, and external integrations."
                />
                <SystemHealthSection />
                <BridgeTokensSection />

                <div className="p-4 rounded-[var(--radius-lg)] bg-[var(--bg-surface)] border border-[var(--border-subtle)] space-y-3">
                  <div className="flex items-center justify-between gap-2">
                    <div>
                      <h3 className="text-[13px] font-semibold text-[var(--text-primary)]">
                        MCP Tool Discovery
                      </h3>
                      <p className="text-xs text-[var(--text-muted)]">
                        Query configured stdio MCP servers to inspect available tools.
                      </p>
                    </div>
                    <Button
                      size="sm"
                      variant="secondary"
                      loading={mcpLoading}
                      onClick={() => void handleDiscoverMcpTools()}
                    >
                      Discover MCP Tools
                    </Button>
                  </div>
                  {mcpError && <ErrorBanner message={mcpError} />}
                  {mcpTools.length > 0 ? (
                    <div className="space-y-1.5 max-h-48 overflow-y-auto">
                      {mcpTools.map((t) => (
                        <div
                          key={`${t.server_name}:${t.name}`}
                          className="px-3 py-2 rounded-[var(--radius-sm)] bg-[var(--bg-elevated)] border border-[var(--border-subtle)] text-xs"
                        >
                          <div className="font-mono font-medium text-[var(--text-primary)]">
                            {t.server_name} · {t.name}
                          </div>
                          {t.description && (
                            <p className="text-[var(--text-muted)] mt-0.5">{t.description}</p>
                          )}
                        </div>
                      ))}
                    </div>
                  ) : (
                    <p className="text-xs text-[var(--text-muted)]">
                      No MCP tools loaded. Click Discover MCP Tools to query enabled servers.
                    </p>
                  )}
                </div>

                <div className="p-4 rounded-[var(--radius-lg)] bg-[var(--bg-surface)] border border-[var(--border-subtle)] space-y-3">
                  <div className="flex items-center justify-between gap-2">
                    <div>
                      <h3 className="text-[13px] font-semibold text-[var(--text-primary)]">
                        Action Audit Log
                      </h3>
                      <p className="text-xs text-[var(--text-muted)]">
                        Recent secret-redacted approvals, tool calls, and emergency stops.
                      </p>
                    </div>
                    <Button
                      size="sm"
                      variant="secondary"
                      onClick={() => void handleLoadActionLog()}
                    >
                      Refresh Log
                    </Button>
                  </div>
                  {actionLogError && <ErrorBanner message={actionLogError} />}
                  {actionLog.length > 0 ? (
                    <pre className="p-3 rounded-[var(--radius-sm)] bg-[var(--bg-elevated)] border border-[var(--border-subtle)] text-[11px] font-mono text-[var(--text-secondary)] max-h-48 overflow-y-auto whitespace-pre-wrap break-all">
                      {actionLog.join('\n')}
                    </pre>
                  ) : (
                    <p className="text-xs text-[var(--text-muted)]">
                      No log entries loaded yet.
                    </p>
                  )}
                </div>
              </section>
            )}
          </div>
        </div>

        {/* Sticky Save Footer (only shown when loaded & on backend-persisted sections or dirty) */}
        {(isDirty || saved) && (
          <div className="border-t border-[var(--border-subtle)] bg-[var(--bg-surface)] px-6 py-3 flex items-center justify-between gap-4 shrink-0">
            <span className="text-xs text-[var(--text-secondary)]">
              {saved ? 'All changes saved.' : 'You have unsaved changes.'}
            </span>
            <Button
              variant="primary"
              size="sm"
              loading={saving}
              disabled={!loaded || Boolean(loadError)}
              leftIcon={saved ? <Check className="w-3.5 h-3.5" /> : <Save className="w-3.5 h-3.5" />}
              onClick={() => void handleSave()}
            >
              {saved ? 'Saved' : 'Save Changes'}
            </Button>
          </div>
        )}
      </div>
    </div>
  );
};
