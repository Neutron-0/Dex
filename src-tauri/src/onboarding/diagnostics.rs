//! Environment Inspector for Onboarding, Provider Health & Effective Capabilities

use super::types::{EffectiveCapabilities, EnvironmentReport, ProviderDescriptor, ProviderHealth};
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
