//! Environment Inspector for Onboarding & Diagnostics

use super::types::EnvironmentReport;
use cpal::traits::{DeviceTrait, HostTrait};
use std::path::PathBuf;

pub struct EnvironmentInspector;

impl EnvironmentInspector {
    pub fn inspect() -> EnvironmentReport {
        // 1. Audio input device inspection
        let (audio_device_available, audio_device_name) = match cpal::default_host().default_input_device() {
            Some(dev) => (true, dev.name().ok()),
            None => (false, None),
        };

        // 2. Vosk offline model readiness
        let model_dir = PathBuf::from("models/vosk-model-small-en-us-0.15");
        let vosk_model_ready = model_dir.exists() && model_dir.join("am").exists();
        let vosk_model_path = if vosk_model_ready {
            Some(model_dir.to_string_lossy().to_string())
        } else {
            None
        };

        // 3. Coding Agents check
        let cursor_detected = dirs::data_dir()
            .map(|p| p.join("Cursor").exists())
            .unwrap_or(false);

        let claude_detected = dirs::home_dir()
            .map(|p| p.join(".claude").exists())
            .unwrap_or(false);

        EnvironmentReport {
            audio_device_available,
            audio_device_name,
            hotkeys_registered: true, // F8 and F9 managed by native event pipeline
            vosk_model_ready,
            vosk_model_path,
            active_provider: "offline-vosk-react".to_string(),
            provider_ready: true,
            cursor_detected,
            claude_detected,
        }
    }
}
