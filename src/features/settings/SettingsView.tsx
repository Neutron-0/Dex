// Settings, Model Provider & Privacy Gate View

import React, { useState, useEffect, useRef } from 'react';
import { Settings, Save, Check } from 'lucide-react';
import { tauriService } from '../../services/tauri';
import { useVoiceStore } from '../../stores/voiceStore';
import { usePrivacyStore } from '../../stores/privacyStore';
import { useOnboardingStore } from '../../stores/onboardingStore';
import { AppSettings } from '../../types/settings';
import { PrivacySettingsSection } from './PrivacySettingsSection';
import { VoiceSettingsSection } from './VoiceSettingsSection';
import { ProviderSettingsSection } from './ProviderSettingsSection';
import { LayaSettingsSection } from './LayaSettingsSection';
import { AutonomySettingsSection } from './AutonomySettingsSection';
import { BridgeTokensSection } from './BridgeTokensSection';
import { CyberCatGallery } from '../pet/CyberCatGallery';
import { SystemHealthSection } from './SystemHealthSection';

export const SettingsView: React.FC = () => {
  const [settings, setSettings] = useState<AppSettings>({
    provider: 'groq',
    model: 'llama-3.3-70b-versatile',
    api_key: '',
    base_url: 'https://api.groq.com/openai/v1',
    persona: '',
    auto_start: false,
    voice_language: 'en-us',
    hotkey: 'Ctrl+Shift+D',
    voice_hotkey: 'Ctrl+Shift+V',
    script_model: 'llama-3.3-70b-versatile',
    vision_model: 'llama-3.2-11b-vision-preview',
    research_model: 'llama-3.3-70b-versatile',
    max_autonomous_tier: 'tier2',
    require_plan_approval: false,
  });
  const [saved, setSaved] = useState(false);
  const [egressNotice, setEgressNotice] = useState<string | null>(null);
  const [saveError, setSaveError] = useState<string | null>(null);
  // The authoritative settings must load before anything may be written
  // back: saving the local defaults would overwrite the user's stored
  // provider, model and autonomy choices.
  const [loaded, setLoaded] = useState(false);
  const [loadError, setLoadError] = useState<string | null>(null);
  const savedTimerRef = useRef<number | null>(null);

  useEffect(() => {
    return () => {
      if (savedTimerRef.current !== null) window.clearTimeout(savedTimerRef.current);
    };
  }, []);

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
    let cancelled = false;
    tauriService
      .getAppSettings()
      .then((s) => {
        if (cancelled) return;
        if (s) setSettings(s);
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

  const handleSave = async () => {
    setSaveError(null);
    try {
      await tauriService.saveAppSettings(settings);
    } catch (err: unknown) {
      // A failed save must be visible: the backend now surfaces persistence
      // failures, and swallowing them here would leave the user believing
      // their settings were applied.
      setSaved(false);
      setEgressNotice(null);
      setSaveError(`Settings were not saved: ${String(err)}`);
      return;
    }
    // Never silently revoke the user's privacy guarantee: saving an unrelated
    // preference (hotkey, persona) must not flip Strict Local-Only Mode off
    // just because a provider key happens to be stored. Surface the block and
    // let the user decide in the Privacy section instead.
    // A stored (masked) key counts as configured: the backend returns an
    // empty `api_key` with `has_api_key: true`, and ignoring that hid the
    // egress block from users whose key was already saved.
    const hasCredential =
      settings.api_key.trim().length > 0 || settings.has_api_key === true;
    if (
      settings.provider !== 'ollama' &&
      hasCredential &&
      (policy.local_only_mode || !policy.allow_cloud_egress)
    ) {
      setEgressNotice(
        'Saved. Cloud egress is currently blocked (Strict Local-Only Mode / cloud egress off), so requests to this provider will fail until you allow cloud egress in "Privacy Gate & Signal Permissions" above.'
      );
    } else {
      setEgressNotice(null);
    }
    setSaved(true);
    // Tracked timer: rapid re-saves must not let an earlier timer clear
    // the indicator early, and unmount must not set state afterwards.
    if (savedTimerRef.current !== null) window.clearTimeout(savedTimerRef.current);
    savedTimerRef.current = window.setTimeout(() => {
      savedTimerRef.current = null;
      setSaved(false);
    }, 2500);
  };

  return (
    <div className="flex flex-col h-full bg-[#0e0f17] text-gray-200 p-6 space-y-6 overflow-y-auto">
      <div>
        <h2 className="text-base font-bold text-gray-100 flex items-center gap-2">
          <Settings className="w-5 h-5 text-violet-400" />
          <span>System Settings, Voice & Privacy</span>
        </h2>
        <p className="text-xs text-gray-400 mt-1">
          Configure model providers, offline smart dictation formatting, personal dictionary, and privacy
          permissions.
        </p>
      </div>

      <div className="max-w-2xl space-y-6 text-sm">
        <PrivacySettingsSection
          policy={policy}
          policyLoaded={policyLoaded}
          onUpdatePolicy={updatePolicy}
          onResetOnboarding={resetOnboarding}
        />

        <VoiceSettingsSection
          profile={profile}
          dictionary={dictionary}
          onUpdateProfile={updateProfile}
          onAddDictionaryTerm={addDictionaryTerm}
          onRemoveDictionaryTerm={removeDictionaryTerm}
        />

        {/* Inert until the authoritative settings load: edits made
            against the local defaults would be discarded by the late
            setSettings(load) (and could be saved over stored values). */}
        <div inert={!loaded} className="space-y-6">
          <ProviderSettingsSection settings={settings} setSettings={setSettings} />

          <LayaSettingsSection
            settings={settings}
            onChange={(patch) => setSettings((prev) => ({ ...prev, ...patch }))}
          />

          <AutonomySettingsSection
            settings={settings}
            onChange={(patch) => setSettings((prev) => ({ ...prev, ...patch }))}
          />
        </div>

        <BridgeTokensSection />

        <CyberCatGallery />

        <SystemHealthSection />

        {/* Hotkeys */}
        <div className="p-4 rounded-2xl bg-[#141522] border border-[#24263a] space-y-3">
          <label className="text-xs font-semibold text-gray-300 block">Global Hotkeys</label>
          <div className="grid grid-cols-2 gap-3">
            <div>
              <span className="text-[11px] text-gray-400 block mb-1">Smart Dictation</span>
              <input
                type="text"
                value="F8 (Push-to-Talk / Toggle)"
                readOnly
                className="w-full px-3 py-2 rounded-xl bg-[#1c1d2e] border border-[#2d2f47] text-gray-400 font-mono text-xs cursor-not-allowed"
              />
            </div>
            <div>
              <span className="text-[11px] text-gray-400 block mb-1">Voice Assistant</span>
              <input
                type="text"
                value="F9 (Push-to-Talk / Toggle)"
                readOnly
                className="w-full px-3 py-2 rounded-xl bg-[#1c1d2e] border border-[#2d2f47] text-gray-400 font-mono text-xs cursor-not-allowed"
              />
            </div>
          </div>
        </div>

        {/* Save Button */}
        <div className="pt-2 space-y-2">
          {loadError && (
            <p className="text-[11px] text-rose-300 bg-rose-500/10 border border-rose-500/30 rounded-xl px-3 py-2">
              {loadError} Saving is disabled until the settings load succeeds.
            </p>
          )}
          {saveError && (
            <p className="text-[11px] text-rose-300 bg-rose-500/10 border border-rose-500/30 rounded-xl px-3 py-2">
              {saveError}
            </p>
          )}
          {privacyError && (
            <p className="text-[11px] text-rose-300 bg-rose-500/10 border border-rose-500/30 rounded-xl px-3 py-2">
              Privacy setting was not applied: {privacyError}
            </p>
          )}
          {voiceError && (
            <p className="text-[11px] text-rose-300 bg-rose-500/10 border border-rose-500/30 rounded-xl px-3 py-2">
              Voice/dictionary change was not saved: {voiceError}
            </p>
          )}
          {egressNotice && (
            <p className="text-[11px] text-amber-300 bg-amber-500/10 border border-amber-500/30 rounded-xl px-3 py-2">
              {egressNotice}
            </p>
          )}
          <button
            onClick={handleSave}
            disabled={!loaded}
            className="flex items-center gap-2 px-6 py-2.5 rounded-xl bg-violet-600 hover:bg-violet-500 text-white font-medium transition-colors shadow-lg shadow-violet-600/30 cursor-pointer disabled:opacity-50 disabled:cursor-not-allowed"
          >
            {saved ? <Check className="w-4 h-4" /> : <Save className="w-4 h-4" />}
            {saved ? 'Settings Saved' : 'Save Settings'}
          </button>
        </div>
      </div>
    </div>
  );
};
