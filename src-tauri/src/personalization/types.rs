//! Personalization Domain Types & Declarative App Style Mappings

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AppStyleMapping {
    pub process_name: String,
    pub dev_case_mode: String, // camel_case, snake_case, kebab_case, pascal_case, normal
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PersonalizationProfile {
    pub app_mappings: Vec<AppStyleMapping>,
    pub default_casing: String,
    pub auto_minimize_hud_after_dictation: bool,
    pub preferred_voice_tone: String,
    pub updated_at_utc: String,
}

impl Default for PersonalizationProfile {
    fn default() -> Self {
        Self {
            app_mappings: vec![
                AppStyleMapping {
                    process_name: "code.exe".to_string(),
                    dev_case_mode: "camel_case".to_string(),
                },
                AppStyleMapping {
                    process_name: "cursor.exe".to_string(),
                    dev_case_mode: "camel_case".to_string(),
                },
                AppStyleMapping {
                    process_name: "windowsterminal.exe".to_string(),
                    dev_case_mode: "snake_case".to_string(),
                },
                AppStyleMapping {
                    process_name: "powershell.exe".to_string(),
                    dev_case_mode: "snake_case".to_string(),
                },
                AppStyleMapping {
                    process_name: "cmd.exe".to_string(),
                    dev_case_mode: "snake_case".to_string(),
                },
                AppStyleMapping {
                    process_name: "slack.exe".to_string(),
                    dev_case_mode: "normal".to_string(),
                },
                AppStyleMapping {
                    process_name: "chrome.exe".to_string(),
                    dev_case_mode: "normal".to_string(),
                },
            ],
            default_casing: "normal".to_string(),
            auto_minimize_hud_after_dictation: true,
            preferred_voice_tone: "calm".to_string(),
            updated_at_utc: chrono::Utc::now().to_rfc3339(),
        }
    }
}
