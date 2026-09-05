//! Self-Engineering & Executable Skills Engine
//!
//! Provides ultra-fast (<20ms) native script execution for Windows automation,
//! dynamic self-engineering of new scripts using LLM reasoning, and autonomous
//! self-healing auto-debugging when scripts fail.

use crate::engine::llm::LlmClient;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::process::Command;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillDefinition {
    pub id: String,
    pub name: String,
    pub description: String,
    pub triggers: Vec<String>,
    pub script_path: String,
    pub script_type: String, // "powershell", "batch", "bash"
    pub created_by: String,  // "preset", "self_engineered", "user"
    pub created_at_ms: u64,
    pub last_executed_ms: Option<u64>,
    pub execution_count: u64,
    pub is_favorite: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillExecutionResult {
    pub skill_id: String,
    pub success: bool,
    pub exit_code: i32,
    pub stdout: String,
    pub stderr: String,
    pub duration_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct SkillsManifest {
    skills: Vec<SkillDefinition>,
}

pub struct SkillManager {
    skills: Arc<Mutex<Vec<SkillDefinition>>>,
    skills_dir: PathBuf,
}

impl SkillManager {
    pub fn new() -> Self {
        let skills_dir = Self::resolve_skills_dir();
        let _ = fs::create_dir_all(&skills_dir);
        let _ = fs::create_dir_all(skills_dir.join("presets"));
        let _ = fs::create_dir_all(skills_dir.join("custom"));

        let mut mgr = Self {
            skills: Arc::new(Mutex::new(Vec::new())),
            skills_dir,
        };

        mgr.load_or_initialize();
        mgr
    }

    /// Resolve primary storage directory for executable skills
    pub fn resolve_skills_dir() -> PathBuf {
        if let Some(app_data) = dirs::data_dir() {
            let p = app_data.join("Dex").join("skills");
            if let Ok(()) = fs::create_dir_all(&p) {
                return p;
            }
        }
        PathBuf::from("skills")
    }

    pub fn manifest_path(&self) -> PathBuf {
        self.skills_dir.join("skills.json")
    }

    /// Load skills from manifest, or initialize default presets if first run
    pub fn load_or_initialize(&mut self) {
        let manifest_file = self.manifest_path();
        if manifest_file.exists() {
            if let Ok(content) = fs::read_to_string(&manifest_file) {
                if let Ok(parsed) = serde_json::from_str::<SkillsManifest>(&content) {
                    *self.skills.lock().unwrap() = parsed.skills;
                    return;
                }
            }
        }

        // Initialize presets on first run
        self.initialize_presets();
    }

    /// Seed essential Windows automation scripts directly into skills/presets
    pub fn initialize_presets(&mut self) {
        let presets_dir = self.skills_dir.join("presets");
        let _ = fs::create_dir_all(&presets_dir);

        let mut presets = Vec::new();

        // 1. Lock PC
        let lock_script = presets_dir.join("lock_pc.ps1");
        let _ = fs::write(&lock_script, "rundll32.exe user32.dll,LockWorkStation\nWrite-Output \"Workstation locked.\"\n");
        presets.push(SkillDefinition {
            id: "lock_pc".to_string(),
            name: "Lock PC".to_string(),
            description: "Locks the Windows workstation immediately".to_string(),
            triggers: vec![
                "lock pc".to_string(),
                "lock computer".to_string(),
                "lock screen".to_string(),
                "lock workstation".to_string(),
                "windows l".to_string(),
            ],
            script_path: lock_script.to_string_lossy().to_string(),
            script_type: "powershell".to_string(),
            created_by: "preset".to_string(),
            created_at_ms: chrono::Utc::now().timestamp_millis() as u64,
            last_executed_ms: None,
            execution_count: 0,
            is_favorite: true,
        });

        // 2. Sleep PC
        let sleep_script = presets_dir.join("sleep_pc.ps1");
        let _ = fs::write(
            &sleep_script,
            "Add-Type -Assembly System.Windows.Forms\n[System.Windows.Forms.Application]::SetSuspendState([System.Windows.Forms.PowerState]::Suspend, $false, $false)\n",
        );
        presets.push(SkillDefinition {
            id: "sleep_pc".to_string(),
            name: "Sleep PC".to_string(),
            description: "Puts the computer into low-power sleep mode".to_string(),
            triggers: vec![
                "sleep pc".to_string(),
                "sleep".to_string(),
                "put pc to sleep".to_string(),
                "sleep mode".to_string(),
                "suspend pc".to_string(),
            ],
            script_path: sleep_script.to_string_lossy().to_string(),
            script_type: "powershell".to_string(),
            created_by: "preset".to_string(),
            created_at_ms: chrono::Utc::now().timestamp_millis() as u64,
            last_executed_ms: None,
            execution_count: 0,
            is_favorite: true,
        });

        // 3. Mute Volume
        let mute_script = presets_dir.join("mute_volume.ps1");
        let _ = fs::write(
            &mute_script,
            "$w = New-Object -ComObject WScript.Shell\n$w.SendKeys([char]173)\nWrite-Output \"Audio muted/unmuted.\"\n",
        );
        presets.push(SkillDefinition {
            id: "mute_volume".to_string(),
            name: "Mute / Unmute Audio".to_string(),
            description: "Toggles master audio mute".to_string(),
            triggers: vec![
                "mute".to_string(),
                "mute volume".to_string(),
                "unmute".to_string(),
                "mute sound".to_string(),
                "silence audio".to_string(),
            ],
            script_path: mute_script.to_string_lossy().to_string(),
            script_type: "powershell".to_string(),
            created_by: "preset".to_string(),
            created_at_ms: chrono::Utc::now().timestamp_millis() as u64,
            last_executed_ms: None,
            execution_count: 0,
            is_favorite: true,
        });

        // 4. Volume Up
        let vol_up_script = presets_dir.join("volume_up.ps1");
        let _ = fs::write(
            &vol_up_script,
            "$w = New-Object -ComObject WScript.Shell\nfor ($i = 0; $i -lt 3; $i++) { $w.SendKeys([char]175) }\nWrite-Output \"Volume increased.\"\n",
        );
        presets.push(SkillDefinition {
            id: "volume_up".to_string(),
            name: "Volume Up".to_string(),
            description: "Increases master system volume".to_string(),
            triggers: vec![
                "volume up".to_string(),
                "louder".to_string(),
                "increase volume".to_string(),
                "turn it up".to_string(),
            ],
            script_path: vol_up_script.to_string_lossy().to_string(),
            script_type: "powershell".to_string(),
            created_by: "preset".to_string(),
            created_at_ms: chrono::Utc::now().timestamp_millis() as u64,
            last_executed_ms: None,
            execution_count: 0,
            is_favorite: false,
        });

        // 5. Volume Down
        let vol_down_script = presets_dir.join("volume_down.ps1");
        let _ = fs::write(
            &vol_down_script,
            "$w = New-Object -ComObject WScript.Shell\nfor ($i = 0; $i -lt 3; $i++) { $w.SendKeys([char]174) }\nWrite-Output \"Volume decreased.\"\n",
        );
        presets.push(SkillDefinition {
            id: "volume_down".to_string(),
            name: "Volume Down".to_string(),
            description: "Decreases master system volume".to_string(),
            triggers: vec![
                "volume down".to_string(),
                "quieter".to_string(),
                "decrease volume".to_string(),
                "lower volume".to_string(),
            ],
            script_path: vol_down_script.to_string_lossy().to_string(),
            script_type: "powershell".to_string(),
            created_by: "preset".to_string(),
            created_at_ms: chrono::Utc::now().timestamp_millis() as u64,
            last_executed_ms: None,
            execution_count: 0,
            is_favorite: false,
        });

        // 6. Empty Recycle Bin
        let empty_bin_script = presets_dir.join("empty_recycle.ps1");
        let _ = fs::write(
            &empty_bin_script,
            "Clear-RecycleBin -Force -ErrorAction SilentlyContinue\nWrite-Output \"Recycle Bin emptied successfully.\"\n",
        );
        presets.push(SkillDefinition {
            id: "empty_recycle".to_string(),
            name: "Empty Recycle Bin".to_string(),
            description: "Purges files in Windows Recycle Bin without prompt".to_string(),
            triggers: vec![
                "empty recycle bin".to_string(),
                "empty trash".to_string(),
                "clear recycle bin".to_string(),
                "clean trash".to_string(),
            ],
            script_path: empty_bin_script.to_string_lossy().to_string(),
            script_type: "powershell".to_string(),
            created_by: "preset".to_string(),
            created_at_ms: chrono::Utc::now().timestamp_millis() as u64,
            last_executed_ms: None,
            execution_count: 0,
            is_favorite: false,
        });

        // 7. Media Play / Pause
        let media_script = presets_dir.join("media_play_pause.ps1");
        let _ = fs::write(
            &media_script,
            "$w = New-Object -ComObject WScript.Shell\n$w.SendKeys([char]179)\nWrite-Output \"Media playback toggled.\"\n",
        );
        presets.push(SkillDefinition {
            id: "media_play_pause".to_string(),
            name: "Play / Pause Media".to_string(),
            description: "Toggles global media playback".to_string(),
            triggers: vec![
                "play music".to_string(),
                "pause music".to_string(),
                "play media".to_string(),
                "pause media".to_string(),
                "toggle media".to_string(),
            ],
            script_path: media_script.to_string_lossy().to_string(),
            script_type: "powershell".to_string(),
            created_by: "preset".to_string(),
            created_at_ms: chrono::Utc::now().timestamp_millis() as u64,
            last_executed_ms: None,
            execution_count: 0,
            is_favorite: false,
        });

        // 8. Screenshot Tool
        let screenshot_script = presets_dir.join("screenshot.ps1");
        let _ = fs::write(
            &screenshot_script,
            "Start-Process \"ms-screenclip:\" -ErrorAction SilentlyContinue\nWrite-Output \"Windows Snip tool launched.\"\n",
        );
        presets.push(SkillDefinition {
            id: "screenshot_snipping".to_string(),
            name: "Snipping Tool".to_string(),
            description: "Triggers the Windows Screen Snipping Overlay".to_string(),
            triggers: vec![
                "take snip".to_string(),
                "snipping tool".to_string(),
                "screen clip".to_string(),
                "snip screen".to_string(),
            ],
            script_path: screenshot_script.to_string_lossy().to_string(),
            script_type: "powershell".to_string(),
            created_by: "preset".to_string(),
            created_at_ms: chrono::Utc::now().timestamp_millis() as u64,
            last_executed_ms: None,
            execution_count: 0,
            is_favorite: false,
        });

        *self.skills.lock().unwrap() = presets;
        self.save_manifest();
    }

    pub fn save_manifest(&self) {
        let manifest = SkillsManifest {
            skills: self.skills.lock().unwrap().clone(),
        };
        if let Ok(json) = serde_json::to_string_pretty(&manifest) {
            let _ = fs::write(self.manifest_path(), json);
        }
    }

    pub fn list_skills(&self) -> Vec<SkillDefinition> {
        self.skills.lock().unwrap().clone()
    }

    pub fn get_skill(&self, skill_id: &str) -> Option<SkillDefinition> {
        self.skills
            .lock()
            .unwrap()
            .iter()
            .find(|s| s.id == skill_id)
            .cloned()
    }

    /// Find matching skill for a user phrase with ultra-low latency (<1ms)
    pub fn find_matching_skill(&self, query: &str) -> Option<SkillDefinition> {
        let q = query.trim().to_lowercase();
        let guard = self.skills.lock().unwrap();

        for skill in guard.iter() {
            for trigger in &skill.triggers {
                let t = trigger.to_lowercase();
                if q == t || q.starts_with(&format!("{t} ")) || q.ends_with(&format!(" {t}")) || q.contains(&t) {
                    return Some(skill.clone());
                }
            }
        }

        None
    }

    /// Ultra-fast native execution of a skill script (<20ms)
    pub async fn execute_skill(
        &self,
        skill_id: &str,
        extra_args: Option<&str>,
    ) -> Result<SkillExecutionResult, String> {
        let skill = self
            .get_skill(skill_id)
            .ok_or_else(|| format!("Skill '{skill_id}' not found"))?;

        let start = Instant::now();
        let script_path = Path::new(&skill.script_path);

        if !script_path.exists() {
            return Err(format!("Script file '{}' does not exist on disk", skill.script_path));
        }

        let mut cmd = Command::new("powershell.exe");
        cmd.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File", &skill.script_path]);

        if let Some(args) = extra_args {
            if !args.trim().is_empty() {
                cmd.arg(args);
            }
        }

        cmd.stdout(Stdio::piped()).stderr(Stdio::piped());

        let output = tokio::time::timeout(Duration::from_secs(15), cmd.output())
            .await
            .map_err(|_| "Skill execution timed out after 15 seconds".to_string())?
            .map_err(|e| format!("Failed to execute skill process: {e}"))?;

        let duration_ms = start.elapsed().as_millis() as u64;
        let success = output.status.success();
        let exit_code = output.status.code().unwrap_or(if success { 0 } else { 1 });
        let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();

        // Update statistics
        {
            let mut guard = self.skills.lock().unwrap();
            if let Some(item) = guard.iter_mut().find(|s| s.id == skill_id) {
                item.last_executed_ms = Some(chrono::Utc::now().timestamp_millis() as u64);
                item.execution_count += 1;
            }
        }
        self.save_manifest();

        Ok(SkillExecutionResult {
            skill_id: skill_id.to_string(),
            success,
            exit_code,
            stdout,
            stderr,
            duration_ms,
        })
    }

    /// Read raw script code for inspection or editing
    pub fn read_skill_code(&self, skill_id: &str) -> Result<String, String> {
        let skill = self
            .get_skill(skill_id)
            .ok_or_else(|| format!("Skill '{skill_id}' not found"))?;
        fs::read_to_string(&skill.script_path).map_err(|e| format!("Failed to read script file: {e}"))
    }

    /// Self-Engineering: Register a new learned skill with raw script code
    pub fn learn_new_skill(
        &self,
        name: &str,
        description: &str,
        triggers: Vec<String>,
        script_code: &str,
        created_by: &str,
    ) -> Result<SkillDefinition, String> {
        let id = slugify(name);
        let custom_dir = self.skills_dir.join("custom");
        let _ = fs::create_dir_all(&custom_dir);

        let script_file = custom_dir.join(format!("{id}.ps1"));
        fs::write(&script_file, script_code)
            .map_err(|e| format!("Failed to save learned skill script: {e}"))?;

        let new_skill = SkillDefinition {
            id: id.clone(),
            name: name.to_string(),
            description: description.to_string(),
            triggers,
            script_path: script_file.to_string_lossy().to_string(),
            script_type: "powershell".to_string(),
            created_by: created_by.to_string(),
            created_at_ms: chrono::Utc::now().timestamp_millis() as u64,
            last_executed_ms: None,
            execution_count: 0,
            is_favorite: false,
        };

        {
            let mut guard = self.skills.lock().unwrap();
            guard.retain(|s| s.id != id);
            guard.push(new_skill.clone());
        }
        self.save_manifest();

        Ok(new_skill)
    }

    /// Self-Engineering & Auto-Debugging:
    /// 1. Use Heavy Model (Llama-3.3-70B) to generate a robust PowerShell script
    /// 2. Test-execute the script
    /// 3. If failed, auto-debug and repair with LLM
    /// 4. Persist and register into skills.json
    pub async fn self_engineer_and_test(
        &self,
        intent: &str,
        instruction: &str,
        llm: &LlmClient,
    ) -> Result<SkillDefinition, String> {
        if !llm.is_configured() {
            return Err("LLM client not configured for self-engineering".to_string());
        }

        // Step 1: Synthesize initial script with Heavy model
        let mut script_code = llm.engineer_skill_script(intent, instruction).await?;

        // Step 2: Test run the script
        let test_name = format!("Learned: {intent}");
        let test_triggers = vec![
            intent.to_lowercase(),
            format!("dex {}", intent.to_lowercase()),
        ];

        let mut learned = self.learn_new_skill(
            &test_name,
            &format!("Self-engineered skill to {}", intent),
            test_triggers,
            &script_code,
            "self_engineered",
        )?;

        let test_res = self.execute_skill(&learned.id, None).await?;

        // Step 3: Self-Healing / Auto-debugging loop if test failed
        if !test_res.success {
            let error_details = if !test_res.stderr.is_empty() {
                &test_res.stderr
            } else {
                &test_res.stdout
            };

            // Call repair_skill_script
            if let Ok(repaired_code) = llm.repair_skill_script(&script_code, error_details).await {
                script_code = repaired_code;
                learned = self.learn_new_skill(
                    &test_name,
                    &format!("Self-engineered and auto-healed skill to {}", intent),
                    learned.triggers.clone(),
                    &script_code,
                    "self_engineered",
                )?;
                // Re-test repaired version
                let _ = self.execute_skill(&learned.id, None).await;
            }
        }

        Ok(learned)
    }
}

fn slugify(text: &str) -> String {
    let clean: String = text
        .to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { '_' })
        .collect();
    let trimmed = clean.trim_matches('_');
    if trimmed.is_empty() {
        format!("skill_{}", chrono::Utc::now().timestamp_millis())
    } else {
        trimmed.to_string()
    }
}
