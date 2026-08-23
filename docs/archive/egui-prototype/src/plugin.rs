//! Dynamic Plugin & Custom Skill Engine — loads user-defined skills from `%APPDATA%/dex-pet/plugins/`.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::process::Command;

/// Metadata manifest for a custom Dex plugin.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PluginManifest {
    pub name: String,
    pub version: String,
    pub description: String,
    pub author: Option<String>,
    pub skills: Vec<PluginSkill>,
}

/// A specific tool/skill exposed by a plugin.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PluginSkill {
    pub name: String,
    pub description: String,
    pub command: String,
    pub args_template: Option<Vec<String>>,
}

/// Discovered plugin loaded from disk.
#[derive(Debug, Clone)]
pub struct LoadedPlugin {
    pub manifest: PluginManifest,
    pub root_dir: PathBuf,
}

/// Get the standard plugin directory path `%APPDATA%/dex-pet/plugins/`.
pub fn get_plugins_dir() -> PathBuf {
    let base = dirs::config_dir().unwrap_or_else(std::env::temp_dir);
    base.join("dex-pet").join("plugins")
}

/// Scan and load all valid plugins from disk.
pub fn scan_plugins() -> Vec<LoadedPlugin> {
    let dir = get_plugins_dir();
    let mut plugins = Vec::new();

    if !dir.exists() {
        let _ = std::fs::create_dir_all(&dir);
        return plugins;
    }

    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                let manifest_path = path.join("plugin.json");
                if manifest_path.exists() {
                    if let Ok(content) = std::fs::read_to_string(&manifest_path) {
                        if let Ok(manifest) = serde_json::from_str::<PluginManifest>(&content) {
                            plugins.push(LoadedPlugin {
                                manifest,
                                root_dir: path,
                            });
                        }
                    }
                }
            }
        }
    }

    plugins
}

/// Execute a custom plugin skill.
pub fn execute_plugin_skill(
    plugin: &LoadedPlugin,
    skill_name: &str,
    args: &serde_json::Value,
) -> Result<String, String> {
    let skill = plugin
        .manifest
        .skills
        .iter()
        .find(|s| s.name == skill_name)
        .ok_or_else(|| format!("Skill '{skill_name}' not found in plugin '{}'", plugin.manifest.name))?;

    let args_str = serde_json::to_string(args).unwrap_or_default();

    let output = Command::new("cmd")
        .args(["/C", &skill.command])
        .env("DEX_PLUGIN_ARGS", args_str)
        .current_dir(&plugin.root_dir)
        .output()
        .map_err(|e| format!("Failed to execute plugin command: {e}"))?;

    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();

    if !output.status.success() {
        Err(if !stderr.is_empty() { stderr } else { stdout })
    } else {
        Ok(stdout)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plugin_manifest_deserialization() {
        let json_data = r#"{
            "name": "calc-plugin",
            "version": "1.0.0",
            "description": "Calculates math expressions",
            "skills": [
                {
                    "name": "calc_expr",
                    "description": "Evaluate math expression",
                    "command": "calc.exe"
                }
            ]
        }"#;

        let parsed: Result<PluginManifest, _> = serde_json::from_str(json_data);
        assert!(parsed.is_ok());
        let m = parsed.unwrap();
        assert_eq!(m.name, "calc-plugin");
        assert_eq!(m.skills.len(), 1);
        assert_eq!(m.skills[0].name, "calc_expr");
    }
}
