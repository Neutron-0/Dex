//! Native Windows Text-to-Speech (TTS) Engine
//!
//! Provides ultra-low-latency, zero-subscription offline desktop speech synthesis
//! using Piper neural TTS with Windows SAPI/OneCore fallback.
//! Features instant interruption (barge-in) and installed voice discovery.

use base64::Engine;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::Arc;

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct NativeVoiceInfo {
    pub id: String,
    pub name: String,
    pub gender: String,
    pub lang: String,
    pub description: String,
}

static ACTIVE_TTS_PID: AtomicU32 = AtomicU32::new(0);

/// Immediately stop any active native TTS playback from synchronous contexts (e.g. barge-in).
pub fn stop_speaking() {
    let pid = ACTIVE_TTS_PID.swap(0, Ordering::SeqCst);
    if pid > 0 {
        unsafe {
            if let Ok(handle) = windows::Win32::System::Threading::OpenProcess(
                windows::Win32::System::Threading::PROCESS_TERMINATE,
                false,
                pid,
            ) {
                let _ = windows::Win32::System::Threading::TerminateProcess(handle, 1);
                let _ = windows::Win32::Foundation::CloseHandle(handle);
            }
        }
    }
}

pub struct NativeTtsEngine {
    is_speaking: Arc<AtomicBool>,
    current_pid: Arc<AtomicU32>,
    /// Bumped by every speak() and stop(): a synthesis/playback started
    /// under an older generation must not resurrect after barge-in.
    generation: Arc<std::sync::atomic::AtomicU64>,
    /// Serializes concurrent speak() calls (second caller queues instead
    /// of clobbering the first playback's PID/state).
    speak_lock: Arc<tokio::sync::Mutex<()>>,
    aec: std::sync::Mutex<Option<Arc<crate::voice::aec::AcousticEchoCanceller>>>,
    wake_word: std::sync::Mutex<Option<Arc<crate::voice::wakeword::WakeWordEngine>>>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct TtsStatus {
    pub piper_available: bool,
    pub piper_path: Option<String>,
    pub piper_voices: Vec<String>,
    pub sapi_available: bool,
}

/// Piper voice model files Dex knows how to use, in preference order per persona below.
pub const PIPER_VOICE_FILES: &[&str] = &[
    "en_US-lessac-medium.onnx",
    "en_US-amy-medium.onnx",
    "en_GB-alan-medium.onnx",
];

/// Pick a Piper voice file for a persona request from the voices actually on
/// disk. Female personas prefer Amy, British personas prefer Alan, everything
/// else prefers Lessac; falls back to the first available voice.
pub fn piper_voice_for(requested: Option<&str>, available: &[String]) -> Option<String> {
    if available.is_empty() {
        return None;
    }
    let v = requested.unwrap_or("").to_lowercase();
    let preferred = if v.contains("jenny") || v.contains("zira") || v.contains("aria") || v.contains("amy") || v.contains("female") {
        "en_US-amy-medium.onnx"
    } else if v.contains("ryan") || v.contains("sonia") || v.contains("hazel") || v.contains("alan") || v.contains("gb") {
        "en_GB-alan-medium.onnx"
    } else {
        "en_US-lessac-medium.onnx"
    };
    if available.iter().any(|a| a == preferred) {
        return Some(preferred.to_string());
    }
    available.first().cloned()
}

fn tts_search_dirs() -> Vec<std::path::PathBuf> {
    let mut dirs = vec![
        std::path::PathBuf::from("models/tts"),
        std::path::PathBuf::from("src-tauri/models/tts"),
        std::path::PathBuf::from("../models/tts"),
    ];
    if let Some(data) = dirs::data_dir() {
        dirs.push(data.join("Dex").join("models").join("tts"));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            dirs.push(parent.join("models").join("tts"));
            dirs.push(parent.join("tts"));
        }
    }
    dirs
}

/// Locate a Piper binary installed by scripts/setup-piper.ps1 (or manually).
pub fn find_piper() -> Option<std::path::PathBuf> {
    if let Ok(custom) = std::env::var("DEX_PIPER_PATH") {
        let p = std::path::PathBuf::from(custom);
        if p.exists() {
            return Some(p);
        }
    }
    for dir in tts_search_dirs() {
        for candidate in [
            dir.join("piper/piper/piper.exe"),
            dir.join("piper/piper.exe"),
            dir.join("piper.exe"),
        ] {
            if candidate.exists() {
                return Some(candidate);
            }
        }
    }
    None
}

/// Voice model files present on disk (bare filenames).
pub fn available_piper_voices() -> Vec<String> {
    let mut found = Vec::new();
    for dir in tts_search_dirs() {
        for file in PIPER_VOICE_FILES {
            if dir.join("voices").join(file).exists() && !found.iter().any(|f| f == file) {
                found.push(file.to_string());
            }
        }
    }
    found
}

pub fn tts_status() -> TtsStatus {
    let piper_path = find_piper();
    TtsStatus {
        piper_available: piper_path.is_some(),
        piper_path: piper_path.map(|p| p.display().to_string()),
        piper_voices: available_piper_voices(),
        sapi_available: true,
    }
}

impl Default for NativeTtsEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl NativeTtsEngine {
    pub fn new() -> Self {
        Self {
            is_speaking: Arc::new(AtomicBool::new(false)),
            current_pid: Arc::new(AtomicU32::new(0)),
            generation: Arc::new(AtomicU64::new(0)),
            speak_lock: Arc::new(tokio::sync::Mutex::new(())),
            aec: std::sync::Mutex::new(None),
            wake_word: std::sync::Mutex::new(None),
        }
    }

    /// Bind shared AEC and WakeWordEngine so TTS playback feeds speaker
    /// reference audio to AEC and guards wake-word against self-triggering.
    pub fn bind_voice_loop(
        &self,
        aec: Arc<crate::voice::aec::AcousticEchoCanceller>,
        wake_word: Arc<crate::voice::wakeword::WakeWordEngine>,
    ) {
        if let Ok(mut g) = self.aec.lock() {
            *g = Some(aec);
        }
        if let Ok(mut g) = self.wake_word.lock() {
            *g = Some(wake_word);
        }
    }

    fn set_playback_active(&self, active: bool) {
        self.is_speaking.store(active, Ordering::SeqCst);
        if let Ok(g) = self.wake_word.lock() {
            if let Some(ref ww) = *g {
                ww.set_playback_active(active);
            }
        }
    }

    /// List all real voice actors installed on this Windows machine
    pub async fn list_installed_voices() -> Vec<NativeVoiceInfo> {
        let script = "Add-Type -AssemblyName System.Speech; $synth = New-Object System.Speech.Synthesis.SpeechSynthesizer; $synth.GetInstalledVoices() | ForEach-Object { $v = $_.VoiceInfo; [PSCustomObject]@{ id = $v.Name; name = $v.Name; gender = $v.Gender.ToString(); lang = $v.Culture.Name; description = $v.Description } } | ConvertTo-Json -Compress";

        let output = tokio::process::Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", script])
            .output()
            .await;

        if let Ok(out) = output {
            let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !stdout.is_empty() {
                if let Ok(list) = serde_json::from_str::<Vec<NativeVoiceInfo>>(&stdout) {
                    return list;
                } else if let Ok(single) = serde_json::from_str::<NativeVoiceInfo>(&stdout) {
                    return vec![single];
                }
            }
        }

        vec![
            NativeVoiceInfo {
                id: "Microsoft David Desktop".to_string(),
                name: "David (US English Male)".to_string(),
                gender: "Male".to_string(),
                lang: "en-US".to_string(),
                description: "Deep, authoritative male tone".to_string(),
            },
            NativeVoiceInfo {
                id: "Microsoft Hazel Desktop".to_string(),
                name: "Hazel (British English Female)".to_string(),
                gender: "Female".to_string(),
                lang: "en-GB".to_string(),
                description: "Polished, elegant British lady tone".to_string(),
            },
            NativeVoiceInfo {
                id: "Microsoft Zira Desktop".to_string(),
                name: "Zira (US English Female)".to_string(),
                gender: "Female".to_string(),
                lang: "en-US".to_string(),
                description: "Warm, clear companion tone".to_string(),
            },
        ]
    }

    /// Stop any ongoing speech immediately (Acoustic Barge-in). Bumps the
    /// generation so an in-flight synthesis cannot resurrect playback.
    pub async fn stop(&self) {
        self.generation.fetch_add(1, Ordering::SeqCst);
        self.stop_playback().await;
    }

    /// Kill the current playback/synthesis process without bumping the
    /// generation (used internally when a new speak() supersedes).
    async fn stop_playback(&self) {
        self.set_playback_active(false);
        ACTIVE_TTS_PID.store(0, Ordering::SeqCst);
        let pid = self.current_pid.swap(0, Ordering::SeqCst);
        if pid > 0 {
            unsafe {
                if let Ok(handle) = windows::Win32::System::Threading::OpenProcess(
                    windows::Win32::System::Threading::PROCESS_TERMINATE,
                    false,
                    pid,
                ) {
                    let _ = windows::Win32::System::Threading::TerminateProcess(handle, 1);
                    let _ = windows::Win32::Foundation::CloseHandle(handle);
                }
            }
        }
    }

    /// Check if audio is currently playing
    pub fn is_speaking(&self) -> bool {
        self.is_speaking.load(Ordering::SeqCst)
    }

    /// Speak text with the requested offline engine:
    /// - `piper`   local neural TTS (requires scripts/setup-piper.ps1 install)
    /// - `windows` local Windows SAPI voices (always available offline)
    /// - `auto`    Piper when installed, otherwise Windows SAPI
    pub async fn speak(&self, text: &str, requested_voice: Option<&str>, engine: Option<&str>, rate: Option<f32>) -> Result<(), String> {
        let clean_text = text.trim();
        if clean_text.is_empty() {
            return Ok(());
        }
        // Serialize speaks: a second speak queues behind the first instead
        // of clobbering its tracked PID (which made the first playback
        // unstoppable). Barge-in still works: stop() kills the tracked
        // process and bumps the generation checked after synthesis.
        let _speak_guard = self.speak_lock.lock().await;
        let generation = self.generation.fetch_add(1, Ordering::SeqCst) + 1;
        let engine = engine.unwrap_or("auto").to_lowercase();
        match engine.as_str() {
            "piper" => self.piper_speak(clean_text, requested_voice, rate, generation).await,
            "windows" | "sapi" => self.sapi_speak(clean_text, requested_voice, rate, generation).await,
            _ => {
                if find_piper().is_some() && !available_piper_voices().is_empty() {
                    self.piper_speak(clean_text, requested_voice, rate, generation).await
                } else {
                    self.sapi_speak(clean_text, requested_voice, rate, generation).await
                }
            }
        }
    }

    /// Local neural synthesis via the Piper CLI, then WAV playback.
    /// Stop() terminates the playback process (barge-in).
    async fn piper_speak(&self, clean_text: &str, requested_voice: Option<&str>, rate: Option<f32>, generation: u64) -> Result<(), String> {
        let piper_exe = find_piper().ok_or_else(|| {
            "Piper TTS is not installed. Run scripts/setup-piper.ps1 or choose another voice engine.".to_string()
        })?;
        let available = available_piper_voices();
        let voice_file = piper_voice_for(requested_voice, &available)
            .ok_or_else(|| "No Piper voice model found in models/tts/voices. Run scripts/setup-piper.ps1.".to_string())?;
        let voice_path = tts_search_dirs()
            .iter()
            .map(|d| d.join("voices").join(&voice_file))
            .find(|p| p.exists())
            .ok_or_else(|| format!("Piper voice model {voice_file} not found"))?;

        self.stop_playback().await;
        self.set_playback_active(true);

        let unique = format!(
            "dex_tts_{}_{}.wav",
            std::process::id(),
            chrono::Utc::now().timestamp_millis()
        );
        let wav_path = std::env::temp_dir().join(unique);

        let mut cmd = tokio::process::Command::new(&piper_exe);
        cmd.arg("--model").arg(&voice_path);
        cmd.arg("--output_file").arg(&wav_path);
        if let Some(r) = rate {
            if r > 0.1 {
                cmd.arg("--length-scale").arg(format!("{:.3}", 1.0 / r));
            }
        }
        cmd.stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null());

        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => {
                self.is_speaking.store(false, Ordering::SeqCst);
                return Err(format!("Failed to spawn Piper TTS: {e}"));
            }
        };
        // Track the SYNTHESIS pid too: stop() during synthesis must be
        // able to kill it instead of letting it finish and start playing.
        if let Some(pid) = child.id() {
            self.current_pid.store(pid, Ordering::SeqCst);
            ACTIVE_TTS_PID.store(pid, Ordering::SeqCst);
        }
        if let Some(mut stdin) = child.stdin.take() {
            use tokio::io::AsyncWriteExt;
            let _ = stdin.write_all(clean_text.as_bytes()).await;
        }
        let status = match tokio::time::timeout(std::time::Duration::from_secs(30), child.wait()).await {
            Ok(Ok(s)) => s,
            Ok(Err(e)) => {
                self.is_speaking.store(false, Ordering::SeqCst);
                let _ = tokio::fs::remove_file(&wav_path).await;
                return Err(format!("Piper TTS failed: {e}"));
            }
            Err(_) => {
                let _ = child.kill().await;
                self.is_speaking.store(false, Ordering::SeqCst);
                let _ = tokio::fs::remove_file(&wav_path).await;
                return Err("Piper TTS synthesis timed out after 30s".to_string());
            }
        };
        if !status.success() || !wav_path.exists() {
            self.is_speaking.store(false, Ordering::SeqCst);
            let _ = tokio::fs::remove_file(&wav_path).await;
            return Err("Piper TTS synthesis failed (empty output)".to_string());
        }

        // Superseded/stopped during synthesis: never resurrect playback.
        if self.generation.load(Ordering::SeqCst) != generation {
            self.set_playback_active(false);
            let _ = tokio::fs::remove_file(&wav_path).await;
            return Ok(());
        }

        // Feed synthesized Piper PCM16 audio into AcousticEchoCanceller speaker reference.
        let aec_opt = self.aec.lock().ok().and_then(|g| g.clone());
        if let Some(aec) = aec_opt {
            if let Ok(wav_bytes) = tokio::fs::read(&wav_path).await {
                let pcm = extract_wav_pcm16_f32(&wav_bytes);
                if !pcm.is_empty() {
                    aec.push_speaker_reference(&pcm);
                }
            }
        }

        // Play the WAV through Windows Media Foundation via PowerShell; the
        // child PID is tracked so stop() can barge-in immediately.
        let wav_b64_path = wav_path.display().to_string();
        let ps_command = format!(
            "$player = New-Object Media.SoundPlayer; $player.SoundLocation = '{}'; $player.PlaySync();",
            wav_b64_path.replace('\'', "''")
        );
        let mut player = tokio::process::Command::new("powershell");
        player.args(["-NoProfile", "-NonInteractive", "-Command", &ps_command]);
        let mut player_child = match player.spawn() {
            Ok(c) => c,
            Err(e) => {
                self.is_speaking.store(false, Ordering::SeqCst);
                let _ = tokio::fs::remove_file(&wav_path).await;
                return Err(format!("Failed to start audio playback: {e}"));
            }
        };
        let my_pid = player_child.id();
        if let Some(pid) = my_pid {
            self.current_pid.store(pid, Ordering::SeqCst);
            ACTIVE_TTS_PID.store(pid, Ordering::SeqCst);
        }
        let is_speaking_flag = self.is_speaking.clone();
        let current_pid_slot = self.current_pid.clone();
        let wake_word_ref = self.wake_word.lock().ok().and_then(|g| g.clone());
        let wav_for_cleanup = wav_path.clone();
        tokio::spawn(async move {
            let _ = player_child.wait().await;
            // Only clear shared state if it still refers to THIS playback;
            // a newer speak() may have replaced it (PID clobber race).
            let still_mine = match my_pid {
                Some(pid) => current_pid_slot
                    .compare_exchange(pid, 0, Ordering::SeqCst, Ordering::SeqCst)
                    .is_ok(),
                None => true,
            };
            if still_mine {
                is_speaking_flag.store(false, Ordering::SeqCst);
                ACTIVE_TTS_PID.store(0, Ordering::SeqCst);
                if let Some(ww) = wake_word_ref {
                    ww.set_playback_active(false);
                }
            }
            let _ = tokio::fs::remove_file(wav_for_cleanup).await;
        });
        Ok(())
    }

    /// Speak text using the most appropriate Windows SAPI voice persona (fallback engine).
    async fn sapi_speak(&self, clean_text: &str, requested_voice: Option<&str>, rate_override: Option<f32>, generation: u64) -> Result<(), String> {
        self.stop_playback().await;
        if self.generation.load(Ordering::SeqCst) != generation {
            return Ok(());
        }
        self.set_playback_active(true);

        let voice_target = requested_voice.unwrap_or("en-US-ChristopherNeural");

        // Map persona ID to native Windows voice name & rate modulation
        let (native_voice_name, rate) = match voice_target {
            v if v.contains("Ryan") || v.contains("Sonia") || v.contains("Hazel") || v.contains("GB") => {
                ("Microsoft Hazel Desktop", 0) // Crisp British English
            }
            v if v.contains("Jenny") || v.contains("Zira") || v.contains("Aria") => {
                ("Microsoft Zira Desktop", 1) // Warm US Female
            }
            v if v.contains("Haruka") || v.contains("ja") => {
                ("Microsoft Haruka Desktop", 0)
            }
            _ => {
                ("Microsoft David Desktop", -1) // Deep Butler / Jarvis tone
            }
        };
        let rate = match rate_override {
            Some(r) => (((r - 1.0) * 4.0).round() as i32).clamp(-3, 3),
            None => rate,
        };

        // Encode clean_text to Base64 to eliminate command injection
        let b64_text = base64::engine::general_purpose::STANDARD.encode(clean_text.as_bytes());
        let safe_voice_name: String = native_voice_name
            .chars()
            .filter(|c| c.is_alphanumeric() || *c == ' ' || *c == '-' || *c == '.')
            .collect();

        let ps_command = format!(
            "$bytes = [System.Convert]::FromBase64String('{}'); \
             $text = [System.Text.Encoding]::UTF8.GetString($bytes); \
             Add-Type -AssemblyName System.Speech; \
             $synth = New-Object System.Speech.Synthesis.SpeechSynthesizer; \
             $synth.Rate = {}; \
             try {{ $synth.SelectVoice('{}') }} catch {{}}; \
             $synth.Speak($text);",
            b64_text, rate, safe_voice_name
        );

        let mut cmd = tokio::process::Command::new("powershell");
        cmd.args(["-NoProfile", "-NonInteractive", "-Command", &ps_command]);

        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => {
                self.is_speaking.store(false, Ordering::SeqCst);
                return Err(format!("Failed to spawn TTS speech: {e}"));
            }
        };

        let my_pid = child.id();
        if let Some(pid) = my_pid {
            self.current_pid.store(pid, Ordering::SeqCst);
        }

        let is_speaking_flag = self.is_speaking.clone();
        let current_pid_slot = self.current_pid.clone();

        tokio::spawn(async move {
            let _ = child.wait().await;
            // See piper_speak: don't clobber a newer playback's PID/state.
            let still_mine = match my_pid {
                Some(pid) => current_pid_slot
                    .compare_exchange(pid, 0, Ordering::SeqCst, Ordering::SeqCst)
                    .is_ok(),
                None => true,
            };
            if still_mine {
                is_speaking_flag.store(false, Ordering::SeqCst);
            }
        });

        Ok(())
    }
}

/// Extract mono f32 samples from a standard 16-bit PCM WAV buffer for AEC reference.
pub fn extract_wav_pcm16_f32(wav: &[u8]) -> Vec<f32> {
    if wav.len() <= 44 || &wav[0..4] != b"RIFF" {
        return Vec::new();
    }
    // Locate the "data" subchunk instead of assuming a fixed 44-byte header.
    let mut pos = 12usize;
    while pos + 8 <= wav.len() {
        let chunk_id = &wav[pos..pos + 4];
        let chunk_size = u32::from_le_bytes([
            wav[pos + 4],
            wav[pos + 5],
            wav[pos + 6],
            wav[pos + 7],
        ]) as usize;
        pos += 8;
        if chunk_id == b"data" {
            let end = (pos + chunk_size).min(wav.len());
            return wav[pos..end]
                .chunks_exact(2)
                .map(|c| i16::from_le_bytes([c[0], c[1]]) as f32 / 32768.0)
                .collect();
        }
        pos = pos.saturating_add(chunk_size + (chunk_size % 2));
    }
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn piper_voice_persona_mapping() {
        let all = vec![
            "en_US-lessac-medium.onnx".to_string(),
            "en_US-amy-medium.onnx".to_string(),
            "en_GB-alan-medium.onnx".to_string(),
        ];
        assert_eq!(piper_voice_for(Some("en-US-JennyNeural"), &all).unwrap(), "en_US-amy-medium.onnx");
        assert_eq!(piper_voice_for(Some("en-GB-SoniaNeural"), &all).unwrap(), "en_GB-alan-medium.onnx");
        assert_eq!(piper_voice_for(Some("en-US-ChristopherNeural"), &all).unwrap(), "en_US-lessac-medium.onnx");
        assert_eq!(piper_voice_for(None, &all).unwrap(), "en_US-lessac-medium.onnx");
    }

    #[test]
    fn piper_voice_fallback_and_empty() {
        let only_lessac = vec!["en_US-lessac-medium.onnx".to_string()];
        assert_eq!(piper_voice_for(Some("en-US-JennyNeural"), &only_lessac).unwrap(), "en_US-lessac-medium.onnx");
        assert!(piper_voice_for(Some("en-US-JennyNeural"), &[]).is_none());
    }
}
