//! Ordered dictation output pipeline per app or website (M2).
//!
//! Pipeline stages execute deterministically in configured order:
//! `replacements` -> `builtin_cleanup` -> `user_script` (approval-gated) -> `holo_polish`.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OutputStepKind {
    Replacements,
    BuiltinCleanup,
    UserScript,
    HoloPolish,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OutputPipelineStep {
    pub kind: OutputStepKind,
    pub enabled: bool,
    /// Optional label or script identifier (for `UserScript` steps).
    #[serde(default)]
    pub script_name: Option<String>,
    /// Explicit approval flag required before any `UserScript` step may run.
    #[serde(default)]
    pub approved: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OutputPipelineConfig {
    pub default_steps: Vec<OutputPipelineStep>,
    #[serde(default)]
    pub app_overrides: HashMap<String, Vec<OutputPipelineStep>>,
}

impl Default for OutputPipelineConfig {
    fn default() -> Self {
        Self {
            default_steps: vec![
                OutputPipelineStep {
                    kind: OutputStepKind::Replacements,
                    enabled: true,
                    script_name: None,
                    approved: true,
                },
                OutputPipelineStep {
                    kind: OutputStepKind::BuiltinCleanup,
                    enabled: true,
                    script_name: None,
                    approved: true,
                },
                OutputPipelineStep {
                    kind: OutputStepKind::UserScript,
                    enabled: false,
                    script_name: None,
                    approved: false,
                },
                OutputPipelineStep {
                    kind: OutputStepKind::HoloPolish,
                    enabled: false,
                    script_name: None,
                    approved: true,
                },
            ],
            app_overrides: HashMap::new(),
        }
    }
}

pub fn config_path() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("Dex")
        .join("output_pipeline.json")
}

pub fn load_config() -> OutputPipelineConfig {
    fs::read_to_string(config_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save_config(cfg: &OutputPipelineConfig) -> Result<(), String> {
    let json = serde_json::to_string_pretty(cfg).map_err(|e| e.to_string())?;
    crate::utils::write_atomic(&config_path(), &json)
}

impl OutputPipelineConfig {
    pub fn steps_for_target(&self, app_or_site: Option<&str>) -> &[OutputPipelineStep] {
        if let Some(target) = app_or_site {
            let key = target.trim().to_ascii_lowercase();
            if let Some(steps) = self.app_overrides.get(&key) {
                return steps.as_slice();
            }
        }
        self.default_steps.as_slice()
    }

    /// Check whether a configured user script step is permitted to execute.
    /// Always fails closed unless `approved == true`.
    pub fn validate_step_safety(step: &OutputPipelineStep) -> Result<(), String> {
        if step.kind == OutputStepKind::UserScript && step.enabled && !step.approved {
            return Err(format!(
                "User script step '{}' requires explicit approval before running",
                step.script_name.as_deref().unwrap_or("unnamed")
            ));
        }
        Ok(())
    }
}

/// Apply non-async deterministic steps (`Replacements` + `BuiltinCleanup`) in order
/// and report whether `UserScript` (if approved) or `HoloPolish` should run next.
pub fn run_deterministic_stages(
    config: &OutputPipelineConfig,
    app_or_site: Option<&str>,
    raw_text: &str,
    dict: &crate::voice::dictionary::PersonalDictionary,
) -> Result<(String, bool), String> {
    let mut text = raw_text.trim().to_string();
    let mut wants_polish = false;

    for step in config.steps_for_target(app_or_site) {
        if !step.enabled {
            continue;
        }
        OutputPipelineConfig::validate_step_safety(step)?;
        match step.kind {
            OutputStepKind::Replacements => {
                text = dict.apply_to_text(&text);
            }
            OutputStepKind::BuiltinCleanup => {
                text = text.split_whitespace().collect::<Vec<_>>().join(" ");
            }
            OutputStepKind::UserScript => {
                // Sandboxed script execution is explicitly gated by approval above;
                // no arbitrary JS/shell runs implicitly in this layer.
            }
            OutputStepKind::HoloPolish => {
                wants_polish = true;
            }
        }
    }

    Ok((text, wants_polish))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ordered_pipeline_applies_overrides_and_gates_unapproved_scripts() {
        let mut cfg = OutputPipelineConfig::default();
        let dict_path = std::env::temp_dir().join(format!(
            "dex_pipe_dict_{}.json",
            std::process::id()
        ));
        let dict = crate::voice::dictionary::PersonalDictionary::with_path(dict_path.clone());
        dict.add_replacement("vs code", "VS Code").unwrap();

        let (out, polish) = run_deterministic_stages(&cfg, None, "open   vs code", &dict).unwrap();
        assert_eq!(out, "open VS Code");
        assert!(!polish);

        cfg.app_overrides.insert(
            "outlook.exe".into(),
            vec![
                OutputPipelineStep {
                    kind: OutputStepKind::Replacements,
                    enabled: true,
                    script_name: None,
                    approved: true,
                },
                OutputPipelineStep {
                    kind: OutputStepKind::UserScript,
                    enabled: true,
                    script_name: Some("format_sig".into()),
                    approved: false,
                },
            ],
        );
        let err = run_deterministic_stages(&cfg, Some("outlook.exe"), "hi", &dict).unwrap_err();
        assert!(err.contains("requires explicit approval"));
        let _ = fs::remove_file(&dict_path);
    }
}
