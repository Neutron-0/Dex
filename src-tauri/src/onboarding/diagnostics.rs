//! Environment Inspector for Onboarding, Provider Health & Effective Capabilities

use super::types::{
    EffectiveCapabilities, EnvironmentReport, PreflightCheck, PreflightReport, PreflightStatus,
    ProviderDescriptor, ProviderHealth,
};
use crate::privacy::PrivacyPolicy;
use cpal::traits::{DeviceTrait, HostTrait};
use std::path::PathBuf;

pub struct EnvironmentInspector;

impl EnvironmentInspector {
    /// Inspect local hardware, provider endpoints, and compute effective capabilities
    pub fn inspect(policy: &PrivacyPolicy) -> EnvironmentReport {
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

        let settings = crate::state::settings::load_settings();
        let has_cloud_stt_key = !settings.api_key.trim().is_empty();

        // 4. Provider Descriptors & Health
        let providers = vec![
            ProviderDescriptor {
                id: "grok".to_string(),
                name: "xAI Grok Cloud Engine".to_string(),
                health: if policy.local_only_mode {
                    ProviderHealth::Unavailable("Blocked by strict Local-Only Privacy Mode".to_string())
                } else if settings.provider == "grok" && has_cloud_stt_key {
                    ProviderHealth::Ready
                } else {
                    ProviderHealth::NotConfigured
                },
                is_local: false,
                models: vec!["grok-2".to_string(), "grok-beta".to_string()],
            },
            ProviderDescriptor {
                id: "groq".to_string(),
                name: "Groq Ultra-Fast LPU Engine".to_string(),
                health: if policy.local_only_mode {
                    ProviderHealth::Unavailable("Blocked by strict Local-Only Privacy Mode".to_string())
                } else if settings.provider == "groq" && has_cloud_stt_key {
                    ProviderHealth::Ready
                } else {
                    ProviderHealth::NotConfigured
                },
                is_local: false,
                models: vec!["llama-3.3-70b-versatile".to_string(), "mixtral-8x7b-32768".to_string()],
            },
            ProviderDescriptor {
                id: "gemini".to_string(),
                name: "Google Gemini Cloud Engine".to_string(),
                health: if policy.local_only_mode {
                    ProviderHealth::Unavailable("Blocked by strict Local-Only Privacy Mode".to_string())
                } else if settings.provider == "gemini" && has_cloud_stt_key {
                    ProviderHealth::Ready
                } else {
                    ProviderHealth::NotConfigured
                },
                is_local: false,
                models: vec!["gemini-2.5-flash".to_string(), "gemini-1.5-pro".to_string()],
            },
            ProviderDescriptor {
                id: "deepseek".to_string(),
                name: "DeepSeek Reasoning Engine".to_string(),
                health: if policy.local_only_mode {
                    ProviderHealth::Unavailable("Blocked by strict Local-Only Privacy Mode".to_string())
                } else if settings.provider == "deepseek" && has_cloud_stt_key {
                    ProviderHealth::Ready
                } else {
                    ProviderHealth::NotConfigured
                },
                is_local: false,
                models: vec!["deepseek-chat".to_string(), "deepseek-reasoner".to_string()],
            },
            ProviderDescriptor {
                id: "openai".to_string(),
                name: "OpenAI Cloud Engine".to_string(),
                health: if policy.local_only_mode {
                    ProviderHealth::Unavailable("Blocked by strict Local-Only Privacy Mode".to_string())
                } else if settings.provider == "openai" && has_cloud_stt_key {
                    ProviderHealth::Ready
                } else {
                    ProviderHealth::NotConfigured
                },
                is_local: false,
                models: vec!["gpt-4o-mini".to_string(), "gpt-4o".to_string()],
            },
            ProviderDescriptor {
                id: "anthropic".to_string(),
                name: "Anthropic Claude Cloud Engine".to_string(),
                health: if policy.local_only_mode {
                    ProviderHealth::Unavailable("Blocked by strict Local-Only Privacy Mode".to_string())
                } else if settings.provider == "anthropic" && has_cloud_stt_key {
                    ProviderHealth::Ready
                } else {
                    ProviderHealth::NotConfigured
                },
                is_local: false,
                models: vec!["claude-3-5-sonnet".to_string()],
            },
            ProviderDescriptor {
                id: "ollama".to_string(),
                name: "Ollama Local Engine".to_string(),
                health: ProviderHealth::Degraded("Local endpoint localhost:11434 idle".to_string()),
                is_local: true,
                models: vec!["llama3:8b".to_string(), "qwen2.5-coder:7b".to_string()],
            },
            ProviderDescriptor {
                id: "local-vosk".to_string(),
                name: "Offline Vosk Speech Engine".to_string(),
                health: if vosk_model_ready {
                    ProviderHealth::Ready
                } else {
                    ProviderHealth::Unavailable("Vosk acoustic model missing in models/".to_string())
                },
                is_local: true,
                models: vec!["vosk-model-small-en-us-0.15".to_string()],
            },
            ProviderDescriptor {
                id: "local-react".to_string(),
                name: "Deterministic ReAct Engine".to_string(),
                health: ProviderHealth::Ready,
                is_local: true,
                models: vec!["rule-based-planner-v1".to_string()],
            },
        ];

        // 5. Effective Capabilities (Backend-Owned Authority)
        let stt_available = audio_device_available && (vosk_model_ready || has_cloud_stt_key || !policy.local_only_mode) && policy.allow_audio_capture;

        let effective_capabilities = EffectiveCapabilities {
            dictation_available: stt_available,
            voice_assistant_available: stt_available,
            local_planning_available: true,
            cloud_planning_available: !policy.local_only_mode && policy.allow_cloud_egress,
            agent_monitoring_available: policy.allow_agent_observation && (cursor_detected || claude_detected),
            screen_tools_available: policy.allow_screen_capture,
            offline_guaranteed: policy.local_only_mode,
        };

        EnvironmentReport {
            audio_device_available,
            audio_device_name,
            hotkeys_registered: true, // F8 and F9 managed by native event pipeline
            vosk_model_ready,
            vosk_model_path,
            providers,
            effective_capabilities,
            cursor_detected,
            claude_detected,
        }
    }
}

impl EnvironmentInspector {
    /// First-run and support preflight: can this machine actually run Dex
    /// comfortably (RAM, disk, WebView2, microphone, logs, display)? Returns
    /// per-check severity plus actionable advice instead of a single boolean.
    pub fn preflight() -> PreflightReport {
        let mut checks: Vec<PreflightCheck> = Vec::new();

        // OS / architecture.
        checks.push(PreflightCheck {
            id: "os".to_string(),
            label: "Operating system".to_string(),
            status: if cfg!(target_os = "windows") {
                PreflightStatus::Ok
            } else {
                PreflightStatus::Fail
            },
            detail: format!(
                "{} {} ({})",
                std::env::consts::OS,
                std::env::consts::ARCH,
                std::env::consts::FAMILY
            ),
            advice: if cfg!(target_os = "windows") {
                None
            } else {
                Some("Dex targets Windows 10/11; other platforms are unsupported.".to_string())
            },
        });

        // RAM: WebView2 + three windows need headroom.
        let system = sysinfo::System::new_all();
        let total_gb = system.total_memory() as f64 / (1024.0 * 1024.0 * 1024.0);
        let (ram_status, ram_advice) = if total_gb < 4.0 {
            (
                PreflightStatus::Fail,
                Some("4 GB is below the supported minimum; close other apps or add RAM.".to_string()),
            )
        } else if total_gb < 8.0 {
            (
                PreflightStatus::Warn,
                Some("8 GB or more gives Dex comfortable headroom for the dashboard.".to_string()),
            )
        } else {
            (PreflightStatus::Ok, None)
        };
        checks.push(PreflightCheck {
            id: "ram".to_string(),
            label: "System memory".to_string(),
            status: ram_status,
            detail: format!("{total_gb:.1} GB total"),
            advice: ram_advice,
        });

        // Free disk on the data drive (logs, models, updates).
        let data_dir = dirs::data_dir().unwrap_or_else(|| std::path::PathBuf::from("."));
        let disks = sysinfo::Disks::new_with_refreshed_list();
        let free_gb = disks
            .list()
            .iter()
            .filter(|disk| data_dir.starts_with(disk.mount_point()))
            .map(|disk| disk.available_space() as f64 / (1024.0 * 1024.0 * 1024.0))
            .fold(None::<f64>, |acc, value| Some(acc.map_or(value, |a| a.max(value))));
        let (disk_status, disk_advice) = match free_gb {
            Some(gb) if gb < 1.0 => (
                PreflightStatus::Fail,
                Some("Free at least 1 GB for logs, models and updates.".to_string()),
            ),
            Some(gb) if gb < 3.0 => (
                PreflightStatus::Warn,
                Some("Less than 3 GB free; model downloads or updates may fail.".to_string()),
            ),
            _ => (PreflightStatus::Ok, None),
        };
        checks.push(PreflightCheck {
            id: "disk".to_string(),
            label: "Free disk space".to_string(),
            status: disk_status,
            detail: free_gb
                .map(|gb| format!("{gb:.1} GB free"))
                .unwrap_or_else(|| "unknown".to_string()),
            advice: disk_advice,
        });

        // WebView2 runtime: hard requirement for the UI.
        let webview = Self::webview2_version();
        checks.push(PreflightCheck {
            id: "webview2".to_string(),
            label: "WebView2 runtime".to_string(),
            status: if webview.is_some() {
                PreflightStatus::Ok
            } else {
                PreflightStatus::Fail
            },
            detail: webview
                .clone()
                .unwrap_or_else(|| "not detected".to_string()),
            advice: if webview.is_some() {
                None
            } else {
                Some("Install the Microsoft Edge WebView2 Evergreen Runtime.".to_string())
            },
        });

        // Microphone: voice features degrade gracefully, so this is a warning.
        let mic = cpal::default_host()
            .default_input_device()
            .and_then(|device| device.name().ok());
        let has_mic = mic.is_some();
        checks.push(PreflightCheck {
            id: "microphone".to_string(),
            label: "Microphone".to_string(),
            status: if has_mic {
                PreflightStatus::Ok
            } else {
                PreflightStatus::Warn
            },
            detail: mic.unwrap_or_else(|| "no input device found".to_string()),
            advice: if has_mic {
                None
            } else {
                Some("Voice input is unavailable; dictation needs a microphone.".to_string())
            },
        });

        // Display topology: multi-monitor/DPI edge cases are the usual source
        // of pet-position bugs, so report what we see.
        let monitors = Self::monitor_count();
        checks.push(PreflightCheck {
            id: "displays".to_string(),
            label: "Displays".to_string(),
            status: if monitors > 0 {
                PreflightStatus::Ok
            } else {
                PreflightStatus::Warn
            },
            detail: format!("{monitors} monitor(s) detected"),
            advice: if monitors > 1 {
                Some("Multi-monitor: verify the pet snaps to the correct edge per display.".to_string())
            } else {
                None
            },
        });

        // Logs must be writable, otherwise support becomes guesswork.
        let log_ok = {
            let dir = crate::logging::log_dir();
            let _ = std::fs::create_dir_all(&dir);
            let probe = dir.join(".write-probe");
            let wrote = std::fs::write(&probe, b"ok").is_ok();
            let _ = std::fs::remove_file(&probe);
            wrote
        };
        checks.push(PreflightCheck {
            id: "logs".to_string(),
            label: "Log directory".to_string(),
            status: if log_ok {
                PreflightStatus::Ok
            } else {
                PreflightStatus::Warn
            },
            detail: crate::logging::log_dir().display().to_string(),
            advice: if log_ok {
                None
            } else {
                Some("Logs cannot be written; crash reports will be lost.".to_string())
            },
        });

        let status = if checks.iter().any(|c| c.status == PreflightStatus::Fail) {
            PreflightStatus::Fail
        } else if checks.iter().any(|c| c.status == PreflightStatus::Warn) {
            PreflightStatus::Warn
        } else {
            PreflightStatus::Ok
        };

        PreflightReport {
            status,
            checks,
            generated_at: chrono::Local::now().to_rfc3339(),
        }
    }

    fn webview2_version() -> Option<String> {
        let root = std::path::PathBuf::from(r"C:\Program Files (x86)\Microsoft\EdgeWebView\Application");
        let entries = std::fs::read_dir(root).ok()?;
        let mut best: Option<String> = None;
        for entry in entries.flatten() {
            if entry.path().join("msedgewebview2.exe").exists() {
                let name = entry.file_name().to_string_lossy().to_string();
                if best.as_ref().map(|current| name > *current).unwrap_or(true) {
                    best = Some(name);
                }
            }
        }
        best
    }

    #[cfg(target_os = "windows")]
    fn monitor_count() -> i32 {
        use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CMONITORS};
        unsafe { GetSystemMetrics(SM_CMONITORS) }
    }

    #[cfg(not(target_os = "windows"))]
    fn monitor_count() -> i32 {
        1
    }
}
