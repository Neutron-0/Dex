//! Workspace presets for batch execution of multi-step desktop workflows.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum PresetAction {
    Launch(String),
    SetVolume(f32),
    Focus(String),
    SetPetMood(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct WorkspacePreset {
    pub name: String,
    pub actions: Vec<PresetAction>,
}

/// Generate default workspace presets for first run.
pub fn default_presets() -> Vec<WorkspacePreset> {
    vec![
        WorkspacePreset {
            name: "Work Mode".to_string(),
            actions: vec![
                PresetAction::Launch("wt.exe".to_string()),
                PresetAction::SetVolume(0.30),
                PresetAction::SetPetMood("working".to_string()),
            ],
        },
        WorkspacePreset {
            name: "Relax Mode".to_string(),
            actions: vec![
                PresetAction::SetVolume(0.50),
                PresetAction::SetPetMood("happy".to_string()),
            ],
        },
        WorkspacePreset {
            name: "Silent Focus".to_string(),
            actions: vec![
                PresetAction::SetVolume(0.0),
                PresetAction::SetPetMood("thinking".to_string()),
            ],
        },
    ]
}

/// Execute all actions in a matching workspace preset.
pub fn activate_preset(name: &str, presets: &[WorkspacePreset]) -> Result<String, String> {
    let q = name.trim().to_lowercase();
    let preset = presets
        .iter()
        .find(|p| p.name.to_lowercase() == q || p.name.to_lowercase().starts_with(&q))
        .ok_or_else(|| format!("Workspace preset '{name}' not found."))?;

    let mut executed = Vec::new();
    for action in &preset.actions {
        match action {
            PresetAction::Launch(app) => {
                if let Ok(()) = crate::system::open(app) {
                    executed.push(format!("Launched {app}"));
                }
            }
            PresetAction::SetVolume(lvl) => {
                if let Ok(()) = crate::system::volume_set(*lvl) {
                    executed.push(format!("Volume set to {:.0}%", lvl * 100.0));
                }
            }
            PresetAction::Focus(w) => {
                if let Ok(()) = crate::system::focus_window(w) {
                    executed.push(format!("Focused {w}"));
                }
            }
            PresetAction::SetPetMood(m) => {
                executed.push(format!("Mood -> {m}"));
            }
        }
    }

    Ok(format!("Activated '{}': {}", preset.name, executed.join(", ")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_presets_exist() {
        let presets = default_presets();
        assert_eq!(presets.len(), 3);
        assert_eq!(presets[0].name, "Work Mode");
    }
}
