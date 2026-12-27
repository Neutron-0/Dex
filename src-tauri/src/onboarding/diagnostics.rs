//! Environment Inspector for Onboarding, Provider Health & Effective Capabilities

use super::types::{
    EffectiveCapabilities, EnvironmentReport, PreflightCheck, PreflightReport, PreflightStatus,
    ProviderDescriptor, ProviderHealth,
};
use crate::privacy::PrivacyPolicy;
use cpal::traits::{DeviceTrait, HostTrait};
use std::path::PathBuf;

pub struct EnvironmentInspector;

/// Whether the primary global hotkeys (F8/F9/Ctrl+Shift+D) actually
/// registered at startup. Set once by the app setup from the real
/// registration results — the report must not hardcode `true`.
pub static HOTKEYS_REGISTERED: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// Record the outcome of primary-hotkey registration (all-or-nothing:
/// only a full success counts).
pub fn record_hotkey_registration(all_ok: bool) {
    if all_ok {
        HOTKEYS_REGISTERED.store(true, std::sync::atomic::Ordering::SeqCst);
    }
}

impl EnvironmentInspector {
    /// Inspect local hardware, provider endpoints, and compute effective capabilities
    pub fn inspect(policy: &PrivacyPolicy) -> EnvironmentReport {
        // 1. Audio input device inspection
        let (audio_device_available, audio_device_name) = match cpal::default_host().default_input_device() {
            Some(dev) => (true, dev.name().ok()),
            None => (false, None),
        };

        // 2. Vosk offline model readiness. Resolve against the install
        // models dir too (a bare relative path depends on the launch CWD
        // and flips ready->missing when launched from a shortcut).
        let model_candidates = [
            PathBuf::from("models/vosk-model-small-en-us-0.15"),
            dirs::data_dir()
                .map(|d| d.join("Dex").join("models").join("vosk-model-small-en-us-0.15"))
                .unwrap_or_default(),
        ];
        let model_dir = model_candidates
            .into_iter()
            .find(|p| p.exists() && p.join("am").exists())
            .unwrap_or_else(|| PathBuf::from("models/vosk-model-small-en-us-0.15"));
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
        let llama_port = if settings.llama_port == 0 { 8080 } else { settings.llama_port };
        let llama_addr: std::net::SocketAddr = format!("127.0.0.1:{llama_port}")
            .parse()
            .unwrap_or_else(|_| "127.0.0.1:8080".parse().unwrap());
        let llama_reachable = std::net::TcpStream::connect_timeout(
            &llama_addr,
            std::time::Duration::from_millis(300),
        )
        .is_ok();

        // 4. Local Provider Descriptors & Health
        let providers = vec![
            ProviderDescriptor {
                id: "llama-server".to_string(),
                name: "Local Holo3.1-4B (llama-server)".to_string(),
                health: if llama_reachable {
                    ProviderHealth::Ready
                } else if settings.llama_model_path.trim().is_empty() {
                    ProviderHealth::NotConfigured
                } else {
                    ProviderHealth::Degraded(format!(
                        "Local llama-server not listening on 127.0.0.1:{llama_port}"
                    ))
                },
                is_local: true,
                models: vec![settings.model.clone()],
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
        // Cloud STT needs BOTH a Groq/OpenAI key AND egress permission:
        // local_only=false alone (with egress still off, no key, no model)
        // previously reported dictation available with no engine behind it.
        let stt_available = audio_device_available && vosk_model_ready && policy.allow_audio_capture;

        let effective_capabilities = EffectiveCapabilities {
            dictation_available: stt_available,
            voice_assistant_available: stt_available,
            local_planning_available: true,
            cloud_planning_available: false,
            agent_monitoring_available: policy.allow_agent_observation && (cursor_detected || claude_detected),
            screen_tools_available: policy.allow_screen_capture,
            offline_guaranteed: policy.local_only_mode,
        };

        EnvironmentReport {
            audio_device_available,
            audio_device_name,
            hotkeys_registered: HOTKEYS_REGISTERED.load(std::sync::atomic::Ordering::SeqCst),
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

        // Free disk on the data drive (logs, models, updates). The relevant
        // disk is the LONGEST mount prefix of the data dir (nested mounts
        // win), and "unknown" is a warning — never silently healthy.
        let data_dir = dirs::data_dir().unwrap_or_else(|| std::path::PathBuf::from("."));
        let disks = sysinfo::Disks::new_with_refreshed_list();
        let free_gb = disks
            .list()
            .iter()
            .filter(|disk| data_dir.starts_with(disk.mount_point()))
            .max_by_key(|disk| disk.mount_point().as_os_str().len())
            .map(|disk| disk.available_space() as f64 / (1024.0 * 1024.0 * 1024.0));
        let (disk_status, disk_advice) = match free_gb {
            Some(gb) if gb < 1.0 => (
                PreflightStatus::Fail,
                Some("Free at least 1 GB for logs, models and updates.".to_string()),
            ),
            Some(gb) if gb < 3.0 => (
                PreflightStatus::Warn,
                Some("Less than 3 GB free; model downloads or updates may fail.".to_string()),
            ),
            Some(_) => (PreflightStatus::Ok, None),
            None => (
                PreflightStatus::Warn,
                Some("Could not determine free disk space for the data directory.".to_string()),
            ),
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

        let settings = crate::state::settings::load_settings();
        let llama_bin = crate::llama_server::LlamaServerManager::resolve_binary_path(&settings.llama_binary_path);
        let llama_bin_ok = llama_bin.exists() || llama_bin.to_string_lossy() == "llama-server";
        checks.push(PreflightCheck {
            id: "llama_server".to_string(),
            label: "llama-server binary".to_string(),
            status: if llama_bin_ok { PreflightStatus::Ok } else { PreflightStatus::Fail },
            detail: llama_bin.to_string_lossy().to_string(),
            advice: if llama_bin_ok {
                None
            } else {
                Some("Install llama.cpp (winget install ggml.llamacpp) or set the binary path in Settings.".to_string())
            },
        });

        let model_ok = !settings.llama_model_path.trim().is_empty()
            && std::path::Path::new(settings.llama_model_path.trim()).exists();
        checks.push(PreflightCheck {
            id: "holo_model".to_string(),
            label: "Holo3.1-4B Q8_0 GGUF".to_string(),
            status: if model_ok { PreflightStatus::Ok } else { PreflightStatus::Warn },
            detail: if model_ok { settings.llama_model_path.clone() } else { "Not configured or missing".to_string() },
            advice: if model_ok {
                None
            } else {
                Some("Download Holo3.1-4B-Q8_0.gguf and set its path in Settings -> Local Holo3.1-4B.".to_string())
            },
        });

        let mmproj_ok = !settings.llama_mmproj_path.trim().is_empty()
            && std::path::Path::new(settings.llama_mmproj_path.trim()).exists();
        checks.push(PreflightCheck {
            id: "holo_mmproj".to_string(),
            label: "Holo3.1-4B mmproj vision file".to_string(),
            status: if mmproj_ok { PreflightStatus::Ok } else { PreflightStatus::Warn },
            detail: if mmproj_ok { settings.llama_mmproj_path.clone() } else { "Not configured or missing".to_string() },
            advice: if mmproj_ok {
                None
            } else {
                Some("Set the mmproj GGUF path in Settings -> Local Holo3.1-4B for screen vision.".to_string())
            },
        });

        let tts = crate::voice::tts::tts_status();
        checks.push(PreflightCheck {
            id: "speaker_tts".to_string(),
            label: "Speaker / Offline TTS".to_string(),
            status: if tts.piper_available || tts.sapi_available { PreflightStatus::Ok } else { PreflightStatus::Warn },
            detail: if tts.piper_available {
                format!("Piper ({} voices) + Windows SAPI", tts.piper_voices.len())
            } else {
                "Windows SAPI available (Piper optional)".to_string()
            },
            advice: if tts.piper_available {
                None
            } else {
                Some("Run scripts/setup-piper.ps1 for neural offline Piper voices.".to_string())
            },
        });

        let screen_ok = cfg!(target_os = "windows");
        checks.push(PreflightCheck {
            id: "screen_capture".to_string(),
            label: "Screen capture".to_string(),
            status: if screen_ok { PreflightStatus::Ok } else { PreflightStatus::Warn },
            detail: if screen_ok { "Windows Desktop GDI/DXGI available".to_string() } else { "Non-Windows".to_string() },
            advice: None,
        });

        let tg_ok = crate::telegram::is_configured(&settings);
        checks.push(PreflightCheck {
            id: "telegram".to_string(),
            label: "Telegram phone approvals".to_string(),
            status: if tg_ok { PreflightStatus::Ok } else { PreflightStatus::Warn },
            detail: if tg_ok { format!("Locked to chat_id {}", settings.telegram_chat_id) } else { "Not configured (optional)".to_string() },
            advice: if tg_ok {
                None
            } else {
                Some("Add Telegram bot token and numeric chat ID in Settings for remote Tier-3 approvals.".to_string())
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
        // Unique probe name (create_new): concurrent preflights must not
        // race on one shared .write-probe file.
        let log_ok = {
            let dir = crate::logging::log_dir();
            let _ = std::fs::create_dir_all(&dir);
            let probe_name = format!(
                ".write-probe-{}-{}",
                std::process::id(),
                &uuid::Uuid::new_v4().simple().to_string()[..8]
            );
            let probe = dir.join(probe_name);
            let wrote = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&probe)
                .is_ok();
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
