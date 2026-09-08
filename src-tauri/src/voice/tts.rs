//! Native Windows Text-to-Speech (TTS) Engine
//!
//! Provides ultra-low-latency, zero-subscription desktop speech synthesis
//! leveraging installed Windows SAPI/OneCore voice actors (e.g. Hazel for UK English,
//! David for Butler/Jarvis, Zira for companion) and optional OpenAI Neural TTS.
//! Features instant interruption (barge-in) and installed voice discovery.

use base64::Engine;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct NativeVoiceInfo {
    pub id: String,
    pub name: String,
    pub gender: String,
    pub lang: String,
    pub description: String,
}

pub struct NativeTtsEngine {
    is_speaking: Arc<AtomicBool>,
    current_pid: Arc<AtomicU32>,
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

    /// Stop any ongoing speech immediately (Acoustic Barge-in)
    pub async fn stop(&self) {
        self.is_speaking.store(false, Ordering::SeqCst);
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

    /// Speak text using the most appropriate voice persona
    pub async fn speak(&self, text: &str, requested_voice: Option<&str>) -> Result<(), String> {
        let clean_text = text.trim();
        if clean_text.is_empty() {
            return Ok(());
        }

        self.stop().await;
        self.is_speaking.store(true, Ordering::SeqCst);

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

        let mut child = cmd.spawn().map_err(|e| format!("Failed to spawn TTS speech: {e}"))?;

        if let Some(pid) = child.id() {
            self.current_pid.store(pid, Ordering::SeqCst);
        }

        let is_speaking_flag = self.is_speaking.clone();
        let current_pid_slot = self.current_pid.clone();

        tokio::spawn(async move {
            let _ = child.wait().await;
            is_speaking_flag.store(false, Ordering::SeqCst);
            current_pid_slot.store(0, Ordering::SeqCst);
        });

        Ok(())
    }
}
