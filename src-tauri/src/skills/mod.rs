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
use std::sync::{Arc, Mutex, OnceLock};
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

impl Default for SkillManager {
    fn default() -> Self {
        Self::new()
    }
}

impl SkillManager {
    /// Process-wide shared manager. Every surface (IPC commands, tools,
    /// voice pipeline) must use this instance: constructing a fresh
    /// manager per call loaded a separate in-memory catalog, so a tool
    /// execution could save a stale manifest over a newer one and drop
    /// learned skills (lost-update races between surfaces).
    pub fn shared() -> &'static Arc<SkillManager> {
        static SHARED: OnceLock<Arc<SkillManager>> = OnceLock::new();
        SHARED.get_or_init(|| Arc::new(Self::new()))
    }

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

    /// Test-only constructor that isolates the catalog from the user's real
    /// skills directory (tests must never wipe or rewrite live user data).
    #[cfg(test)]
    fn with_skills_dir(skills_dir: PathBuf) -> Self {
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

    pub fn manifest_path(&self) -> PathBuf {
        self.skills_dir.join("skills.json")
    }

    /// Human-review preview of a skill's script for approval dialogs:
    /// path, size, a content fingerprint, and a redacted excerpt. Without
    /// this the approval UI showed only the skill id, so the human nodded
    /// through code they had never seen (self-engineered and catalog
    /// skills alike). The fingerprint is FNV-1a — a drift/accident check
    /// for display, not a cryptographic guarantee.
    pub fn script_approval_preview(skill_id: &str) -> Option<String> {
        let skill = Self::shared().get_skill(skill_id)?;
        let content = fs::read_to_string(&skill.script_path).ok()?;
        let redacted = crate::privacy::SecretRedactor::redact(&content);
        let excerpt: String = redacted.chars().take(3000).collect();
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        for b in content.as_bytes() {
            hash ^= *b as u64;
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
        Some(format!(
            "skill '{}' ({})\nscript: {}\nfingerprint: {:016x} ({} bytes)\n---\n{}",
            skill.name,
            skill.script_type,
            skill.script_path,
            hash,
            content.len(),
            excerpt
        ))
    }

    /// Load skills from manifest, or initialize default presets if first run
    pub fn load_or_initialize(&mut self) {
        let manifest_file = self.manifest_path();
        if manifest_file.exists() {
            match fs::read_to_string(&manifest_file) {
                Ok(content) => match serde_json::from_str::<SkillsManifest>(&content) {
                    Ok(parsed) => {
                        let skills = Self::only_runnable(parsed.skills);
                        *self.skills.lock().unwrap_or_else(|e| e.into_inner()) = skills;
                        self.ingest_catalog_skills();
                        return;
                    }
                    Err(parse_err) => {
                        // Never silently overwrite a manifest we could not
                        // parse: it may still hold recoverable skills. Keep a
                        // timestamped copy before re-seeding the presets.
                        let backup = self.skills_dir.join(format!(
                            "skills.corrupt-{}.json",
                            chrono::Utc::now().timestamp_millis()
                        ));
                        match fs::copy(&manifest_file, &backup) {
                            Ok(_) => log::error!(
                                target: "skills",
                                "skills manifest is corrupt ({parse_err}); preserved a copy at {}",
                                backup.display()
                            ),
                            Err(e) => log::error!(
                                target: "skills",
                                "skills manifest is corrupt ({parse_err}) and could not be backed up: {e}"
                            ),
                        }
                    }
                },
                Err(e) => log::error!(target: "skills", "failed to read skills manifest: {e}"),
            }
        }

        // Initialize presets on first run
        self.initialize_presets();
        self.ingest_catalog_skills();
    }

    /// Keep only skills whose script is actually on disk. A catalog entry
    /// without a script can never run, and offering it is worse than hiding
    /// it: the user would see a skill that always fails.
    fn only_runnable(skills: Vec<SkillDefinition>) -> Vec<SkillDefinition> {
        skills
            .into_iter()
            .filter(|s| {
                let exists = Path::new(&s.script_path).exists();
                if !exists {
                    log::warn!(
                        target: "skills",
                        "skill '{}' has no script on disk and was hidden from the catalog: {}",
                        s.id,
                        s.script_path
                    );
                }
                exists
            })
            .collect()
    }

    /// Write a preset script. Failures are reported instead of swallowed:
    /// a preset whose script never landed must not be registered.
    fn write_preset_script(path: &Path, contents: &str) -> bool {
        match fs::write(path, contents) {
            Ok(()) => true,
            Err(e) => {
                log::error!(
                    target: "skills",
                    "failed to write preset script {}: {e}",
                    path.display()
                );
                false
            }
        }
    }

    /// Seed essential Windows automation scripts directly into skills/presets
    pub fn initialize_presets(&mut self) {
        let presets_dir = self.skills_dir.join("presets");
        let _ = fs::create_dir_all(&presets_dir);

        let mut presets = Vec::new();

        // 1. Lock PC
        let lock_script = presets_dir.join("lock_pc.ps1");
        let _ = Self::write_preset_script(&lock_script, "rundll32.exe user32.dll,LockWorkStation\nWrite-Output \"Workstation locked.\"\n");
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
        let _ = Self::write_preset_script(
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
        let _ = Self::write_preset_script(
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
        let _ = Self::write_preset_script(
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
        let _ = Self::write_preset_script(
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
        let _ = Self::write_preset_script(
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
        let _ = Self::write_preset_script(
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
        let _ = Self::write_preset_script(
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

        // A preset whose script could not be written must not be
        // registered: it would sit in the catalog and fail on every
        // invocation. Only publish the ones that landed on disk.
        let presets = Self::only_runnable(presets);

        *self.skills.lock().unwrap_or_else(|e| e.into_inner()) = presets;
        if let Err(e) = self.save_manifest() {
            log::warn!(target: "skills", "failed to persist preset manifest: {e}");
        }
    }

    pub fn save_manifest(&self) -> Result<(), String> {
        let manifest = SkillsManifest {
            skills: self.skills.lock().unwrap_or_else(|e| e.into_inner()).clone(),
        };
        let json = serde_json::to_string_pretty(&manifest)
            .map_err(|e| format!("Failed to serialize skills manifest: {e}"))?;
        // Atomic replace: write a uniquely named temp file next to the
        // manifest and rename it over the target. A crash, a full disk or
        // an antivirus lock mid-write can then never leave a half-written
        // manifest — which would wipe every learned skill on the next
        // start (the parser rejects the partial file).
        let target = self.manifest_path();
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let tmp = target.with_file_name(format!(
            "{}.tmp-{}-{stamp}",
            target
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("skills.json"),
            std::process::id()
        ));
        if let Err(e) = fs::write(&tmp, json) {
            let _ = fs::remove_file(&tmp);
            return Err(format!("Failed to write skills manifest: {e}"));
        }
        if let Err(e) = fs::rename(&tmp, &target) {
            let _ = fs::remove_file(&tmp);
            return Err(format!("Failed to replace skills manifest: {e}"));
        }
        Ok(())
    }

    /// Ingest standard automation catalog markdown skills from native Dex skills directories
    pub fn ingest_catalog_skills(&mut self) {
        let mut candidate_dirs = vec![
            PathBuf::from("skills"),
            PathBuf::from("../skills"),
            PathBuf::from("../../skills"),
            self.skills_dir.clone(),
        ];
        if let Some(app_data) = dirs::data_dir() {
            candidate_dirs.push(app_data.join("Dex").join("skills"));
        }
        if let Some(config) = dirs::config_dir() {
            candidate_dirs.push(config.join("Dex").join("skills"));
        }

        let mut discovered = Vec::new();
        for base in &candidate_dirs {
            if let Ok(entries) = fs::read_dir(base) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.is_dir() {
                        let skill_md = path.join("SKILL.md");
                        if skill_md.exists() {
                            if let Ok(content) = fs::read_to_string(&skill_md) {
                                let dir_name = path.file_name().and_then(|s| s.to_str()).unwrap_or("unknown");
                                let (name, desc, entry_point) = Self::parse_skill_frontmatter(&content, dir_name);
                                let skill_id = format!("dex_skill_{dir_name}");

                                // Detect script entry point if specified or sibling file exists
                                let mut resolved_script = skill_md.to_string_lossy().to_string();
                                let mut script_type = "markdown_skill".to_string();

                                if let Some(ref ep) = entry_point {
                                    let candidate = path.join(ep);
                                    // Containment: entry points must be
                                    // relative and resolve inside the skill
                                    // directory (reject ../ and absolutes).
                                    let ep_path = std::path::Path::new(ep);
                                    let no_escape = ep_path.is_relative()
                                        && !ep_path.components().any(|c| {
                                            matches!(
                                                c,
                                                std::path::Component::ParentDir
                                                    | std::path::Component::RootDir
                                                    | std::path::Component::Prefix(_)
                                            )
                                        });
                                    let within_skill_dir = no_escape
                                        && matches!(
                                            (candidate.canonicalize(), path.canonicalize()),
                                            (Ok(c), Ok(base)) if c.starts_with(&base)
                                        );
                                    if within_skill_dir && candidate.exists() {
                                        resolved_script = candidate.to_string_lossy().to_string();
                                        if ep.ends_with(".js") {
                                            script_type = "javascript".to_string();
                                        } else if ep.ends_with(".py") {
                                            script_type = "python".to_string();
                                        } else if ep.ends_with(".ps1") {
                                            script_type = "powershell".to_string();
                                        } else if ep.ends_with(".bat") || ep.ends_with(".cmd") {
                                            script_type = "batch".to_string();
                                        }
                                    }
                                } else {
                                    // Check for convention: <dir_name>.js or <dir_name>.ps1
                                    let js_candidate = path.join(format!("{dir_name}.js"));
                                    let ps1_candidate = path.join(format!("{dir_name}.ps1"));
                                    let py_candidate = path.join(format!("{dir_name}.py"));
                                    if js_candidate.exists() {
                                        resolved_script = js_candidate.to_string_lossy().to_string();
                                        script_type = "javascript".to_string();
                                    } else if ps1_candidate.exists() {
                                        resolved_script = ps1_candidate.to_string_lossy().to_string();
                                        script_type = "powershell".to_string();
                                    } else if py_candidate.exists() {
                                        resolved_script = py_candidate.to_string_lossy().to_string();
                                        script_type = "python".to_string();
                                    }
                                }

                                discovered.push(SkillDefinition {
                                    id: skill_id.clone(),
                                    name: name.clone(),
                                    description: desc.clone(),
                                    triggers: vec![
                                        name.to_lowercase(),
                                        dir_name.replace('-', " "),
                                    ],
                                    script_path: resolved_script,
                                    script_type,
                                    created_by: "system".to_string(),
                                    created_at_ms: chrono::Utc::now().timestamp_millis() as u64,
                                    last_executed_ms: None,
                                    execution_count: 0,
                                    is_favorite: false,
                                });
                            }
                        }
                    }
                }
            }
        }

        let mut guard = self.skills.lock().unwrap_or_else(|e| e.into_inner());
        for skill in discovered {
            if !guard.iter().any(|s| s.id == skill.id) {
                guard.push(skill);
            }
        }
    }

    fn parse_skill_frontmatter(content: &str, default_name: &str) -> (String, String, Option<String>) {
        let mut name = default_name.to_string();
        let mut desc = String::new();
        let mut entry_point: Option<String> = None;

        if let Some(rest) = content.strip_prefix("---") {
            if let Some((frontmatter, _)) = rest.split_once("---") {
                for line in frontmatter.lines() {
                    let trimmed = line.trim();
                    if let Some(n) = trimmed.strip_prefix("name:") {
                        name = n.trim().trim_matches('"').trim_matches('\'').to_string();
                    } else if let Some(d) = trimmed.strip_prefix("description:") {
                        desc = d.trim().trim_matches('"').trim_matches('\'').to_string();
                    } else if let Some(e) = trimmed.strip_prefix("entry_point:") {
                        let ep = e.trim().trim_matches('"').trim_matches('\'').to_string();
                        if !ep.is_empty() {
                            entry_point = Some(ep);
                        }
                    }
                }
            }
        }

        if desc.is_empty() {
            desc = format!("Dex native automation skill for {default_name}");
        }

        (name, desc, entry_point)
    }

    pub fn list_skills(&self) -> Vec<SkillDefinition> {
        self.skills.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub fn get_skill(&self, skill_id: &str) -> Option<SkillDefinition> {
        self.skills
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .find(|s| s.id == skill_id)
            .cloned()
    }

    /// Find matching skill for a user phrase with ultra-low latency (<1ms)
    pub fn find_matching_skill(&self, query: &str) -> Option<SkillDefinition> {
        let q = query.trim().to_lowercase();
        let guard = self.skills.lock().unwrap_or_else(|e| e.into_inner());

        for skill in guard.iter() {
            for trigger in &skill.triggers {
                let t = trigger.to_lowercase();
                // Word-boundary matching only: a plain substring test makes
                // "I am asleep" match the "sleep" preset, and that preset
                // suspends the machine.
                if q == t
                    || q.starts_with(&format!("{t} "))
                    || q.ends_with(&format!(" {t}"))
                    || Self::contains_phrase(&q, &t)
                {
                    return Some(skill.clone());
                }
            }
        }

        None
    }

    /// True when `needle` occurs in `haystack` on word boundaries only.
    fn contains_phrase(haystack: &str, needle: &str) -> bool {
        if needle.is_empty() {
            return false;
        }
        let mut start = 0usize;
        while let Some(idx) = haystack[start..].find(needle) {
            let begin = start + idx;
            let end = begin + needle.len();
            let left_ok = haystack[..begin]
                .chars()
                .next_back()
                .is_none_or(|c| !c.is_alphanumeric());
            let right_ok = haystack[end..]
                .chars()
                .next()
                .is_none_or(|c| !c.is_alphanumeric());
            if left_ok && right_ok {
                return true;
            }
            // Advance by one full char: a bare +1 can land inside a
            // multibyte character and panic the next slice.
            let adv = haystack[begin..]
                .chars()
                .next()
                .map(|c| c.len_utf8())
                .unwrap_or(1);
            start = begin + adv;
            if start >= haystack.len() {
                break;
            }
        }
        false
    }

    /// Remove a skill from the catalog and persist the change.
    pub fn unregister_skill(&self, skill_id: &str) -> Result<(), String> {
        {
            let mut guard = self.skills.lock().unwrap_or_else(|e| e.into_inner());
            guard.retain(|s| s.id != skill_id);
        }
        self.save_manifest()
    }

    /// Drop every user-learned skill (and its script) from the catalog.
    ///
    /// Used by the "delete everything" privacy wipe: learned skills are
    /// user-authored code plus the intent text that produced it, so they
    /// must not survive a full wipe. Presets and bundled catalog skills are
    /// app content and are re-seeded on the next start.
    pub fn purge_user_skills(&self) -> Result<(), String> {
        {
            let mut guard = self.skills.lock().unwrap_or_else(|e| e.into_inner());
            guard.retain(|s| s.created_by == "preset" || s.created_by == "system");
        }
        let custom_dir = self.skills_dir.join("custom");
        if let Ok(entries) = fs::read_dir(&custom_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_file() {
                    if let Err(e) = fs::remove_file(&path) {
                        log::error!(
                            target: "skills",
                            "failed to delete learned skill script {}: {e}",
                            path.display()
                        );
                        return Err(format!(
                            "Failed to delete learned skill script {}: {e}",
                            path.display()
                        ));
                    }
                }
            }
        }
        self.save_manifest()
    }

    /// Ultra-fast native execution of a skill script (<20ms) across PowerShell, Node.js, Python, Cmd, or Markdown workflows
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

        if skill.script_type == "markdown_skill" {
            // Update statistics
            {
                let mut guard = self.skills.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(item) = guard.iter_mut().find(|s| s.id == skill_id) {
                    item.last_executed_ms = Some(chrono::Utc::now().timestamp_millis() as u64);
                    item.execution_count += 1;
                }
            }
            if let Err(e) = self.save_manifest() {
                log::error!(target: "skills", "failed to persist skill stats: {e}");
            }

            if skill.id == "dex_skill_spotify-player" || skill.id.contains("spotify") {
                // Report the launch truthfully: a failed launch used to be
                // returned as success with the Err hidden in stdout.
                return Ok(match crate::native::win32::launch_app("spotify") {
                    Ok(msg) => SkillExecutionResult {
                        skill_id: skill_id.to_string(),
                        success: true,
                        exit_code: 0,
                        stdout: format!("Triggered Spotify Skill: {msg}"),
                        stderr: String::new(),
                        duration_ms: start.elapsed().as_millis() as u64,
                    },
                    Err(e) => SkillExecutionResult {
                        skill_id: skill_id.to_string(),
                        success: false,
                        exit_code: 1,
                        stdout: String::new(),
                        stderr: format!("Failed to launch Spotify: {e}"),
                        duration_ms: start.elapsed().as_millis() as u64,
                    },
                });
            }

            let instructions = fs::read_to_string(script_path).unwrap_or_else(|_| skill.description.clone());
            return Ok(SkillExecutionResult {
                skill_id: skill_id.to_string(),
                success: true,
                exit_code: 0,
                stdout: format!("Skill '{}' workflow loaded:\n{}", skill.name, instructions),
                stderr: String::new(),
                duration_ms: start.elapsed().as_millis() as u64,
            });
        }

        // Learned skills are user- or LLM-supplied code: re-check the
        // script before every execution (it may have been edited after it
        // was learned). Preset skills ship with the app and are trusted.
        if skill.created_by != "preset" {
            let code = fs::read_to_string(script_path).unwrap_or_default();
            Self::validate_script_safety(&code)?;
        }

        let mut cmd = match skill.script_type.as_str() {
            "javascript" => {
                let mut c = Command::new("node");
                c.arg(&skill.script_path);
                c
            }
            "python" => {
                let mut c = Command::new("python");
                c.arg(&skill.script_path);
                c
            }
            "batch" => {
                let mut c = Command::new("cmd.exe");
                c.args(["/C", &skill.script_path]);
                c
            }
            _ => {
                let mut c = Command::new("powershell.exe");
                c.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File", &skill.script_path]);
                c
            }
        };

        if let Some(args) = extra_args {
            let sanitized = Self::sanitize_extra_args(args);
            if !sanitized.is_empty() {
                cmd.arg(sanitized);
            }
        }

        cmd.stdin(Stdio::null());
        cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
        // See terminal tool: without kill_on_drop a timed-out skill process
        // keeps running after we report "timed out".
        cmd.kill_on_drop(true);

        // Streaming capped capture (same pattern as the terminal tool):
        // cmd.output() would buffer unbounded script output in memory.
        const SKILL_OUTPUT_CAP: usize = 1_000_000;
        let mut child = cmd
            .spawn()
            .map_err(|e| format!("Failed to execute skill process: {e}"))?;
        let stdout_buf = Arc::new(Mutex::new(Vec::new()));
        let stderr_buf = Arc::new(Mutex::new(Vec::new()));
        let stdout_total = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let stderr_total = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let out_task = child.stdout.take().map(|pipe| {
            tokio::spawn(crate::utils::drain_capped(
                pipe,
                stdout_buf.clone(),
                stdout_total.clone(),
                SKILL_OUTPUT_CAP,
            ))
        });
        let err_task = child.stderr.take().map(|pipe| {
            tokio::spawn(crate::utils::drain_capped(
                pipe,
                stderr_buf.clone(),
                stderr_total.clone(),
                SKILL_OUTPUT_CAP,
            ))
        });

        let status = match tokio::time::timeout(Duration::from_secs(30), child.wait()).await {
            Ok(Ok(status)) => status,
            Ok(Err(e)) => {
                if let Some(t) = &out_task {
                    t.abort();
                }
                if let Some(t) = &err_task {
                    t.abort();
                }
                return Err(format!("Failed to execute skill process: {e}"));
            }
            Err(_) => {
                if let Some(t) = &out_task {
                    t.abort();
                }
                if let Some(t) = &err_task {
                    t.abort();
                }
                // Child dropped here → kill_on_drop terminates the skill.
                return Err("Skill execution timed out after 30 seconds".to_string());
            }
        };

        for task in [out_task, err_task].into_iter().flatten() {
            let _ = tokio::time::timeout(Duration::from_secs(1), task).await;
        }

        let duration_ms = start.elapsed().as_millis() as u64;
        let success = status.success();
        let exit_code = status.code().unwrap_or(if success { 0 } else { 1 });
        let stdout = String::from_utf8_lossy(
            &stdout_buf.lock().unwrap_or_else(|e| e.into_inner()),
        )
        .trim()
        .to_string();
        let stderr = String::from_utf8_lossy(
            &stderr_buf.lock().unwrap_or_else(|e| e.into_inner()),
        )
        .trim()
        .to_string();

        // Update statistics. Best-effort: the script already ran, so a
        // manifest failure must not turn a completed execution into an
        // Err (callers retry on Err and would duplicate side effects).
        {
            let mut guard = self.skills.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(item) = guard.iter_mut().find(|s| s.id == skill_id) {
                item.last_executed_ms = Some(chrono::Utc::now().timestamp_millis() as u64);
                item.execution_count += 1;
            }
        }
        if let Err(e) = self.save_manifest() {
            log::error!(target: "skills", "failed to persist skill stats after execution: {e}");
        }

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
        // Same 8 MiB cap as read_file: a runaway/corrupt skill file must
        // not be loaded unbounded into the IPC response.
        let len = fs::metadata(&skill.script_path)
            .map(|m| m.len())
            .map_err(|e| format!("Failed to stat script file: {e}"))?;
        if len > crate::native::files::MAX_FILE_BYTES {
            return Err(format!(
                "Skill script is {len} bytes, exceeding the {}-byte cap",
                crate::native::files::MAX_FILE_BYTES
            ));
        }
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
        // Bound learned-skill inputs (IPC + self-engineering both land here).
        const MAX_SCRIPT_BYTES: usize = 1_000_000;
        if name.trim().is_empty() {
            return Err("Skill name must not be empty".to_string());
        }
        if script_code.len() > MAX_SCRIPT_BYTES {
            return Err(format!(
                "Skill script too large ({} bytes, max {MAX_SCRIPT_BYTES})",
                script_code.len()
            ));
        }
        // The same safety bar applies to every path that stores a skill
        // script (IPC learn and self-engineering): a destructive script
        // must never be registered, let alone executed.
        Self::validate_script_safety(script_code)?;
        if triggers.len() > 32 {
            return Err(format!(
                "Too many triggers ({} max 32)",
                triggers.len()
            ));
        }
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
            let mut guard = self.skills.lock().unwrap_or_else(|e| e.into_inner());
            guard.retain(|s| s.id != id);
            guard.push(new_skill.clone());
        }
        self.save_manifest()?;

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

        // Safety guard: Reject potentially destructive commands before host test execution
        Self::validate_script_safety(&script_code)?;

        let mut learned = self.learn_new_skill(
            &test_name,
            &format!("Self-engineered skill to {}", intent),
            test_triggers,
            &script_code,
            "self_engineered",
        )?;

        // A failed test must not leave a broken skill registered: the user
        // would see it in the catalog and every later run would fail too.
        let test_res = match self.execute_skill(&learned.id, None).await {
            Ok(res) => res,
            Err(e) => {
                self.unregister_skill(&learned.id)?;
                return Err(format!("Self-engineered skill failed to run: {e}"));
            }
        };

        // Step 3: Self-Healing / Auto-debugging loop if test failed
        if !test_res.success {
            let error_details = if !test_res.stderr.is_empty() {
                test_res.stderr.clone()
            } else {
                test_res.stdout.clone()
            };

            // Call repair_skill_script
            let repaired = match llm.repair_skill_script(&script_code, &error_details).await {
                Ok(code) => match Self::validate_script_safety(&code) {
                    Ok(()) => Ok(code),
                    Err(e) => Err(e),
                },
                Err(e) => Err(e),
            };

            match repaired {
                Ok(repaired_code) => {
                    script_code = repaired_code;
                    let learned_id = learned.id.clone();
                    let triggers = learned.triggers.clone();
                    learned = match self
                        .learn_new_skill(
                            &test_name,
                            &format!("Self-engineered and auto-healed skill to {}", intent),
                            triggers,
                            &script_code,
                            "self_engineered",
                        ) {
                        Ok(skill) => skill,
                        Err(e) => {
                            let _ = self.unregister_skill(&learned_id);
                            return Err(e);
                        }
                    };
                    // Re-test the repaired version and report the truth:
                    // the old code discarded this result and returned Ok
                    // even when the repaired script still failed.
                    match self.execute_skill(&learned.id, None).await {
                        Ok(res) if res.success => return Ok(learned),
                        Ok(res) => {
                            let detail = if !res.stderr.is_empty() {
                                res.stderr.clone()
                            } else {
                                res.stdout.clone()
                            };
                            let _ = self.unregister_skill(&learned.id);
                            return Err(format!(
                                "Self-engineered skill still failed after auto-repair: {detail}"
                            ));
                        }
                        Err(e) => {
                            let _ = self.unregister_skill(&learned.id);
                            return Err(format!(
                                "Self-engineered skill could not be re-run after auto-repair: {e}"
                            ));
                        }
                    }
                }
                Err(e) => {
                    let _ = self.unregister_skill(&learned.id);
                    return Err(format!(
                        "Self-engineered skill failed and could not be auto-repaired ({e}); original error: {error_details}"
                    ));
                }
            }
        }

        Ok(learned)
    }

    /// Sanitize extra arguments handed to a skill process.
    ///
    /// The value is passed as one argv entry, but Windows only quotes an
    /// argument when it contains a space — so `foo&calc` reaches
    /// `cmd.exe /C` unquoted and is parsed as a command separator. Strip
    /// every shell metacharacter instead of relying on the quoting.
    fn sanitize_extra_args(args: &str) -> String {
        args.trim()
            .chars()
            .map(|c| match c {
                ';' | '&' | '|' | '<' | '>' | '^' | '`' | '%' | '!' | '(' | ')' | '"' | '\'' | '\n' | '\r' => ' ',
                _ => c,
            })
            .collect::<String>()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    }

    fn validate_script_safety(script_code: &str) -> Result<(), String> {
        // Normalize first: shells treat quotes/backticks as grouping and
        // flag order is free, so raw substring matching on the source is
        // trivially evaded (`Remove-Item "C:\x" -Force -Recurse`).
        let raw = script_code.to_lowercase();
        let mut lower_code = String::with_capacity(raw.len());
        let mut last_space = false;
        for ch in raw.chars() {
            if ch == '"' || ch == '\'' || ch == '`' {
                continue;
            }
            if ch.is_whitespace() {
                if !last_space {
                    lower_code.push(' ');
                }
                last_space = true;
            } else {
                lower_code.push(ch);
                last_space = false;
            }
        }
        // Keep in sync with the autonomy Tier-4 destructive patterns
        // (computer_use::autonomy) plus shutdown/disk-wipe verbs: a
        // self-engineered script is test-run immediately, so its bar is
        // at least the dispatch-time blocking bar.
        let destructive_patterns = [
            "format-volume",
            "format-partition",
            "rm -rf",
            "del /s",
            "stop-computer",
            "restart-computer",
            "shutdown /s",
            "shutdown -s",
            "bcdedit",
            "diskpart",
            "cipher /w",
            "reg delete",
            "vssadmin delete",
            "wbadmin delete",
            "clear-disk",
            "initialize-disk",
        ];
        // Short shell verbs need a token boundary: plain substring would
        // flag benign JS like `model / scale` ("del /s"⟂"model /scale").
        let contains_bounded = |needle: &str| -> bool {
            lower_code.match_indices(needle).any(|(idx, _)| {
                idx == 0
                    || !lower_code[..idx]
                        .chars()
                        .next_back()
                        .map(|c| c.is_ascii_alphanumeric() || c == '_')
                        .unwrap_or(false)
            })
        };
        for pat in destructive_patterns {
            let hit = if pat == "rm -rf" || pat == "del /s" {
                contains_bounded(pat)
            } else {
                lower_code.contains(pat)
            };
            if hit {
                return Err(format!(
                    "Self-engineering rejected script: potentially destructive pattern '{pat}' detected"
                ));
            }
        }
        if lower_code.contains("remove-item") && lower_code.contains("-recurse") {
            return Err(
                "Self-engineering rejected script: potentially destructive pattern 'remove-item -recurse' detected"
                    .to_string(),
            );
        }
        Ok(())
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_skill_manager_initialization_and_discovery() {
        let mgr = SkillManager::new();
        let skills = mgr.list_skills();
        assert!(!skills.is_empty(), "SkillManager should discover native skills");

        // Verify presets exist
        let lock_skill = mgr.get_skill("lock_pc");
        assert!(lock_skill.is_some(), "lock_pc preset skill should exist");

        // Verify finding matching skills by trigger phrase
        let matched = mgr.find_matching_skill("lock screen");
        assert!(matched.is_some());
        assert_eq!(matched.unwrap().id, "lock_pc");
    }

    #[test]
    fn validate_script_safety_rejects_destructive_patterns() {
        for script in [
            "Format-Volume -DriveLetter D",
            "Remove-Item -Recurse C:\\Users\\x\\data",
            "cipher /w:C",
            "reg delete HKLM\\Software\\X /f",
            "vssadmin delete shadows /all",
            "Clear-Disk -Number 1 -RemoveData",
            "Stop-Computer -Force",
        ] {
            assert!(
                SkillManager::validate_script_safety(script).is_err(),
                "must reject: {script}"
            );
        }
        // Ordinary automation scripts pass.
        assert!(SkillManager::validate_script_safety(
            "Set-Location $HOME; Get-ChildItem | Select-Object -First 5"
        )
        .is_ok());
        assert!(SkillManager::validate_script_safety("Write-Output 'hello'").is_ok());
    }

    #[test]
    fn skill_extra_args_strip_shell_metacharacters() {
        // `cmd.exe /C` re-parses metacharacters in an unquoted argument
        // (Windows only quotes argv entries that contain a space), so a
        // value like `x&calc` would otherwise run a second command.
        let sanitized = SkillManager::sanitize_extra_args("x&calc");
        assert!(!sanitized.contains('&'), "unexpected: {sanitized}");
        assert_eq!(sanitized, "x calc");

        assert_eq!(SkillManager::sanitize_extra_args("  plain args  "), "plain args");
        assert_eq!(SkillManager::sanitize_extra_args("a|b;c>d<e"), "a b c d e");
        assert_eq!(SkillManager::sanitize_extra_args("%PATH%"), "PATH");
        assert_eq!(SkillManager::sanitize_extra_args(""), "");
        assert_eq!(SkillManager::sanitize_extra_args("   "), "");
    }

    #[test]
    fn learned_skills_are_rejected_when_destructive() {
        // The IPC learn path must apply the same safety bar as the
        // self-engineering path, otherwise a destructive script could be
        // registered and executed directly.
        let mgr = SkillManager::new();
        let err = mgr
            .learn_new_skill(
                "Dangerous Skill",
                "test",
                vec!["dangerous skill".to_string()],
                "Remove-Item -Recurse C:\\Users\\x\\data",
                "user",
            )
            .expect_err("destructive learned skill must be rejected");
        assert!(err.contains("destructive"), "unexpected error: {err}");
    }

    #[test]
    fn registered_presets_always_have_a_script_on_disk() {
        // A preset whose script failed to write must never be published:
        // the catalog would offer a skill that can only ever fail.
        let mgr = SkillManager::new();
        for skill in mgr.list_skills() {
            if skill.created_by == "preset" {
                assert!(
                    Path::new(&skill.script_path).exists(),
                    "preset '{}' is registered but its script is missing: {}",
                    skill.id,
                    skill.script_path
                );
            }
        }
    }

    /// Isolated scratch directory for tests that mutate the catalog.
    fn scratch_dir(label: &str) -> PathBuf {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        std::env::temp_dir().join(format!(
            "dex-skills-test-{label}-{}-{stamp}",
            std::process::id()
        ))
    }

    #[test]
    fn manifest_write_is_atomic_and_leaves_no_temp_files() {
        let dir = scratch_dir("manifest");
        let mgr = SkillManager::with_skills_dir(dir.clone());
        mgr.save_manifest().expect("manifest save should succeed");

        let manifest = mgr.manifest_path();
        let content = fs::read_to_string(&manifest).expect("manifest should exist");
        let parsed: SkillsManifest =
            serde_json::from_str(&content).expect("manifest should be valid JSON");
        assert_eq!(parsed.skills.len(), mgr.list_skills().len());

        // No half-written temp file may survive a successful save.
        let leftovers: Vec<String> = fs::read_dir(&mgr.skills_dir)
            .map(|entries| {
                entries
                    .flatten()
                    .map(|e| e.file_name().to_string_lossy().to_string())
                    .filter(|n| n.starts_with("skills.json.tmp"))
                    .collect()
            })
            .unwrap_or_default();
        assert!(leftovers.is_empty(), "temp files left behind: {leftovers:?}");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn skill_matching_respects_word_boundaries() {
        // "asleep" must not fire the "sleep" preset: a substring match
        // would suspend the machine from an unrelated sentence.
        assert!(!SkillManager::contains_phrase("i am asleep", "sleep"));
        assert!(!SkillManager::contains_phrase("sleepy", "sleep"));
        assert!(SkillManager::contains_phrase("please sleep now", "sleep"));
        assert!(SkillManager::contains_phrase("sleep", "sleep"));
        assert!(SkillManager::contains_phrase("dex sleep mode", "sleep mode"));
        // Multibyte needle/haystack must not panic the advance logic.
        assert!(!SkillManager::contains_phrase("日本語テストです", "日本語テス"));
        assert!(SkillManager::contains_phrase("héllo wörld", "wörld"));
        assert!(!SkillManager::contains_phrase("café aulait", "café au"));
    }

    #[test]
    fn purge_user_skills_drops_learned_entries_but_keeps_presets() {
        let dir = scratch_dir("purge");
        let mgr = SkillManager::with_skills_dir(dir.clone());
        let learned = mgr
            .learn_new_skill(
                "Purge Me Skill",
                "test",
                vec!["purge me skill".to_string()],
                "Write-Output 'ok'",
                "user",
            )
            .expect("learning a safe skill should succeed");
        assert!(mgr.get_skill(&learned.id).is_some());

        mgr.purge_user_skills().expect("purge should succeed");

        assert!(
            mgr.get_skill(&learned.id).is_none(),
            "learned skill survived the purge"
        );
        assert!(
            mgr.get_skill("lock_pc").is_some(),
            "preset skills must survive the purge"
        );

        let _ = fs::remove_dir_all(&dir);
    }
}

