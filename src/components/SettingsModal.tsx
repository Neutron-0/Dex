import { useState, useEffect } from "react";

/**
 * Mirrors the Rust `Settings` struct (src-tauri/src/config.rs) field-for-field
 * so `save_settings` round-trips every value. Keep names snake_case to match
 * serde serialization. The modal only edits a subset (the "minimal-6"), but
 * the full shape must be preserved or untouched fields reset to defaults.
 */
export interface AppSettings {
  engine_mode: "cloud_api" | "local";
  api_base_url: string;
  api_key: string;
  api_model_name: string;
  local_model_path: string | null;
  system_prompt: string;
  pet_name: string;
  pet_color: [number, number, number];
  accent: [number, number, number];
  persona_extra: string;
  streaming_mode: "off" | "cloud_only" | "local_only" | "both";
  auto_idle: boolean;
  lang: "en" | "zh";
  auto_react: boolean;
}

/** Must match `Settings::default()` in config.rs. */
export const DEFAULT_SETTINGS: AppSettings = {
  engine_mode: "cloud_api",
  api_base_url: "https://api.groq.com/openai/v1",
  api_key: "",
  api_model_name: "groq/compound-mini",
  local_model_path: null,
  system_prompt: "",
  pet_name: "Cloudling",
  pet_color: [255, 140, 90],
  accent: [90, 170, 255],
  persona_extra: "",
  streaming_mode: "both",
  auto_idle: true,
  lang: "en",
  auto_react: true,
};

interface SettingsModalProps {
  settings: AppSettings;
  onSave: (settings: AppSettings) => void;
  onClose: () => void;
}

/**
 * Floating settings panel with glassmorphism.
 * Edits the most-used settings (API key, engine, model, persona, streaming,
 * auto-idle); the full settings object is preserved on save.
 */
export default function SettingsModal({ settings, onSave, onClose }: SettingsModalProps) {
  const [local, setLocal] = useState<AppSettings>({ ...settings });
  const [showKey, setShowKey] = useState(false);
  const [saved, setSaved] = useState(false);

  useEffect(() => {
    setLocal({ ...settings });
  }, [settings]);

  const handleSave = () => {
    onSave(local);
    setSaved(true);
    setTimeout(() => setSaved(false), 1500);
  };

  const update = <K extends keyof AppSettings>(key: K, value: AppSettings[K]) => {
    setLocal((prev) => ({ ...prev, [key]: value }));
  };

  return (
    <div className="settings-overlay" onClick={onClose}>
      <div className="settings-panel" onClick={(e) => e.stopPropagation()}>
        {/* Header */}
        <div className="settings-header">
          <span className="settings-title">⚙️ Settings</span>
          <button className="settings-close" onClick={onClose}>✕</button>
        </div>

        <div className="settings-body">
          {/* API Key */}
          <div className="settings-group">
            <label className="settings-label">API Key</label>
            <div className="settings-key-row">
              <input
                className="settings-input"
                type={showKey ? "text" : "password"}
                placeholder="Enter your API key..."
                value={local.api_key}
                onChange={(e) => update("api_key", e.target.value)}
              />
              <button
                className="settings-key-toggle"
                onClick={() => setShowKey(!showKey)}
              >
                {showKey ? "🙈" : "👁️"}
              </button>
            </div>
            <span className="settings-hint">Stored locally, never sent to our servers</span>
          </div>

          {/* Engine Selection */}
          <div className="settings-group">
            <label className="settings-label">AI Engine</label>
            <div className="settings-engine-row">
              <button
                className={`settings-engine-btn ${local.engine_mode === "cloud_api" ? "active" : ""}`}
                onClick={() => update("engine_mode", "cloud_api")}
              >
                ☁️ Cloud
              </button>
              <button
                className={`settings-engine-btn ${local.engine_mode === "local" ? "active" : ""}`}
                onClick={() => update("engine_mode", "local")}
              >
                🖥️ Local
              </button>
            </div>
          </div>

          {/* Model Name */}
          <div className="settings-group">
            <label className="settings-label">Model</label>
            <input
              className="settings-input"
              type="text"
              value={local.api_model_name}
              onChange={(e) => update("api_model_name", e.target.value)}
              placeholder="e.g. groq/compound-mini"
            />
            <span className="settings-hint">Model slug for the selected cloud API</span>
          </div>

          {/* Persona Extra */}
          <div className="settings-group">
            <label className="settings-label">Persona Notes</label>
            <textarea
              className="settings-input settings-textarea"
              rows={2}
              value={local.persona_extra}
              onChange={(e) => update("persona_extra", e.target.value)}
              placeholder="Optional: extra instructions for how Dex behaves..."
            />
          </div>

          {/* Streaming Mode */}
          <div className="settings-group">
            <label className="settings-label">Streaming</label>
            <select
              className="settings-input"
              value={local.streaming_mode}
              onChange={(e) => update("streaming_mode", e.target.value as AppSettings["streaming_mode"])}
            >
              <option value="off">Off</option>
              <option value="cloud_only">Cloud only</option>
              <option value="local_only">Local only</option>
              <option value="both">Both</option>
            </select>
          </div>

          {/* Auto-idle */}
          <div className="settings-group settings-toggle-row">
            <label className="settings-label">Auto-idle</label>
            <button
              className={`settings-toggle ${local.auto_idle ? "on" : ""}`}
              onClick={() => update("auto_idle", !local.auto_idle)}
            >
              <span className="settings-toggle-knob" />
            </button>
          </div>
        </div>

        {/* Footer */}
        <div className="settings-footer">
          <button className="settings-btn cancel" onClick={onClose}>Cancel</button>
          <button className="settings-btn save" onClick={handleSave}>
            {saved ? "✓ Saved" : "Save"}
          </button>
        </div>
      </div>
    </div>
  );
}
