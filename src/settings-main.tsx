import { useState, useCallback, useEffect } from "react";
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import SettingsModal, { DEFAULT_SETTINGS, type AppSettings } from "./components/SettingsModal";

import "./styles/global.css";
import "./styles/settings.css";

export default function SettingsApp() {
  const [settings, setSettings] = useState<AppSettings>(DEFAULT_SETTINGS);

  useEffect(() => {
    (async () => {
      try {
        const loaded = await invoke<AppSettings>("load_settings");
        // Merge so any new fields added in Rust get defaults, not undefined.
        setSettings({ ...DEFAULT_SETTINGS, ...loaded });
      } catch {
        /* use defaults */
      }
    })();
  }, []);

  const handleSave = useCallback(async (newSettings: AppSettings) => {
    setSettings(newSettings);
    try {
      await invoke("save_settings", { settings: newSettings });
    } catch {
      /* keep in memory */
    }
    // Close the settings window after saving
    const win = getCurrentWindow();
    await win.close();
  }, []);

  const handleClose = useCallback(async () => {
    const win = getCurrentWindow();
    await win.close();
  }, []);

  return (
    <div style={{ width: "100vw", height: "100vh" }}>
      <SettingsModal
        settings={settings}
        onSave={handleSave}
        onClose={handleClose}
      />
    </div>
  );
}
