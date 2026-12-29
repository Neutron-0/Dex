//! Always-On Wake Word Detection Engine
//!
//! Enables continuous zero-touch hands-free activation on target keywords
//! ("Hey Dex", "Dex") with low CPU consumption (<1%) and fast activation (<50ms).

use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Instant;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WakeWordConfig {
    pub enabled: bool,
    pub keywords: Vec<String>,
    pub sensitivity: f32,
    pub window_size_samples: usize,
    pub min_energy_db: f32,
}

impl Default for WakeWordConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            keywords: vec!["hey dex".to_string(), "dex".to_string()],
            sensitivity: 0.75,
            window_size_samples: 512,
            min_energy_db: -42.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WakeWordResult {
    pub detected: bool,
    pub keyword: Option<String>,
    pub confidence: f32,
    pub latency_ms: u32,
}

pub struct WakeWordEngine {
    config: WakeWordConfig,
    active: Arc<AtomicBool>,
    muted: Arc<AtomicBool>,
    playback_active: Arc<AtomicBool>,
    audio_history: std::sync::Mutex<VecDeque<f32>>,
    last_detection: std::sync::Mutex<Option<Instant>>,
}

impl WakeWordEngine {
    pub fn new(config: WakeWordConfig) -> Self {
        let max_history = config.window_size_samples * 16;
        let enabled = config.enabled;
        Self {
            config,
            active: Arc::new(AtomicBool::new(enabled)),
            muted: Arc::new(AtomicBool::new(false)),
            playback_active: Arc::new(AtomicBool::new(false)),
            audio_history: std::sync::Mutex::new(VecDeque::with_capacity(max_history.max(32_000))),
            last_detection: std::sync::Mutex::new(None),
        }
    }

    /// Set TTS playback active state (playback-gating fallback for echo suppression).
    /// While active, wake-phrase triggers ("Hey Dex") and voice approvals are
    /// suppressed to prevent acoustic self-triggering, while "stop" barge-in
    /// remains active.
    pub fn set_playback_active(&self, playing: bool) {
        self.playback_active.store(playing, Ordering::SeqCst);
    }

    pub fn is_playback_active(&self) -> bool {
        self.playback_active.load(Ordering::SeqCst)
    }

    pub fn set_enabled(&self, enabled: bool) {
        self.active.store(enabled, Ordering::SeqCst);
    }

    pub fn is_enabled(&self) -> bool {
        self.active.load(Ordering::SeqCst)
    }

    pub fn is_muted(&self) -> bool {
        self.muted.load(Ordering::SeqCst)
    }

    pub fn set_muted(&self, muted: bool) {
        self.muted.store(muted, Ordering::SeqCst);
    }

    pub fn toggle_mute(&self) -> bool {
        let next = !self.muted.load(Ordering::SeqCst);
        self.muted.store(next, Ordering::SeqCst);
        next
    }

    /// Returns true if `transcript` contains an offline wake phrase ("hey dex" etc.).
    pub fn matches_wake_phrase(transcript: &str) -> bool {
        let lower = transcript.to_lowercase();
        let cleaned: String = lower
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() || c.is_whitespace() { c } else { ' ' })
            .collect();
        let normalized = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
        ["hey dex", "hey decks", "hey daks", "ok dex", "okay dex"]
            .iter()
            .any(|p| normalized.contains(p))
    }

    /// Returns true if `transcript` is an immediate barge-in / stop command.
    pub fn is_stop_command(transcript: &str) -> bool {
        let lower = transcript.to_lowercase();
        let cleaned: String = lower
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() || c.is_whitespace() { c } else { ' ' })
            .collect();
        let normalized = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
        matches!(
            normalized.as_str(),
            "stop" | "dex stop" | "stop dex" | "cancel" | "never mind" | "nevermind" | "be quiet"
        )
    }

    /// Parse a spoken yes/no approval response for low-risk Tier 1/2 actions.
    pub fn parse_voice_approval(transcript: &str) -> Option<bool> {
        let lower = transcript.to_lowercase();
        let cleaned: String = lower
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() || c.is_whitespace() { c } else { ' ' })
            .collect();
        let normalized = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
        if normalized.is_empty() {
            return None;
        }
        if ["no", "deny", "reject", "cancel", "stop", "dont", "don t", "abort"]
            .iter()
            .any(|w| normalized == *w || normalized.starts_with(&format!("{w} ")))
        {
            return Some(false);
        }
        if ["yes", "yeah", "yep", "approve", "approved", "confirm", "go ahead", "do it", "proceed", "ok", "okay"]
            .iter()
            .any(|w| normalized == *w || normalized.starts_with(&format!("{w} ")))
        {
            return Some(true);
        }
        None
    }

    /// Offline Vosk-backed wake-word detection: uses acoustic energy pre-screening
    /// to avoid running Vosk on silence, then verifies `"Hey Dex"`, `"stop"`,
    /// or (when `has_pending_approval` is true) voice approval words via `asr`.
    pub fn process_audio_with_asr(
        &self,
        chunk: &[f32],
        asr: &dyn crate::voice::asr::AsrEngine,
    ) -> WakeWordResult {
        self.process_audio_with_asr_and_approvals(chunk, asr, false)
    }

    pub fn process_audio_with_asr_and_approvals(
        &self,
        chunk: &[f32],
        asr: &dyn crate::voice::asr::AsrEngine,
        has_pending_approval: bool,
    ) -> WakeWordResult {
        let start_time = Instant::now();
        if !self.is_enabled() || self.is_muted() || chunk.is_empty() {
            return WakeWordResult {
                detected: false,
                keyword: None,
                confidence: 0.0,
                latency_ms: 0,
            };
        }

        // Feed rolling 1.8s buffer (28,800 samples at 16 kHz)
        let window: Vec<f32> = {
            let mut buf = self.audio_history.lock().unwrap_or_else(|e| e.into_inner());
            for &s in chunk {
                if buf.len() >= 28_800 {
                    buf.pop_front();
                }
                buf.push_back(s);
            }
            buf.iter().copied().collect()
        };

        if window.len() < 4000 {
            return WakeWordResult {
                detected: false,
                keyword: None,
                confidence: 0.0,
                latency_ms: start_time.elapsed().as_millis() as u32,
            };
        }

        let acoustic = self.process_audio_chunk(chunk);
        if acoustic.confidence < 0.35 {
            return WakeWordResult {
                detected: false,
                keyword: None,
                confidence: acoustic.confidence,
                latency_ms: start_time.elapsed().as_millis() as u32,
            };
        }

        const WAKE_GRAMMAR: &[&str] = &["hey dex", "dex", "stop", "cancel", "[unk]"];
        const APPROVAL_WAKE_GRAMMAR: &[&str] = &[
            "hey dex",
            "dex",
            "stop",
            "cancel",
            "yes",
            "yeah",
            "yep",
            "approve",
            "approved",
            "confirm",
            "go ahead",
            "do it",
            "proceed",
            "ok",
            "okay",
            "no",
            "deny",
            "reject",
            "abort",
            "[unk]",
        ];
        let grammar = if has_pending_approval {
            APPROVAL_WAKE_GRAMMAR
        } else {
            WAKE_GRAMMAR
        };
        if let Ok(transcript) = asr.transcribe_grammar(&window, grammar) {
            let playing = self.is_playback_active();
            if Self::is_stop_command(&transcript.text) {
                if let Ok(mut buf) = self.audio_history.lock() {
                    buf.clear();
                }
                return WakeWordResult {
                    detected: true,
                    keyword: Some("stop".to_string()),
                    confidence: 0.95,
                    latency_ms: start_time.elapsed().as_millis() as u32,
                };
            }
            // When an approval is pending and TTS is not actively playing,
            // allow spoken yes/approve/no/reject directly without requiring "Hey Dex" first.
            if !playing
                && has_pending_approval
                && Self::parse_voice_approval(&transcript.text).is_some()
            {
                if let Ok(mut buf) = self.audio_history.lock() {
                    buf.clear();
                }
                return WakeWordResult {
                    detected: true,
                    keyword: Some(format!("approval:{}", transcript.text.trim())),
                    confidence: 0.95,
                    latency_ms: start_time.elapsed().as_millis() as u32,
                };
            }
            // Playback-gating fallback: during TTS playback, ignore wake words
            // to prevent acoustic self-triggering; only "stop" is accepted.
            if !playing && Self::matches_wake_phrase(&transcript.text) {
                if let Ok(mut buf) = self.audio_history.lock() {
                    buf.clear();
                }
                return WakeWordResult {
                    detected: true,
                    keyword: Some("hey dex".to_string()),
                    confidence: 0.95,
                    latency_ms: start_time.elapsed().as_millis() as u32,
                };
            }
        }

        WakeWordResult {
            detected: false,
            keyword: None,
            confidence: 0.0,
            latency_ms: start_time.elapsed().as_millis() as u32,
        }
    }

    /// Process incoming 16kHz mono audio chunk and evaluate wake word presence
    pub fn process_audio_chunk(&self, chunk: &[f32]) -> WakeWordResult {
        if !self.is_enabled() || self.is_muted() || chunk.is_empty() {
            return WakeWordResult {
                detected: false,
                keyword: None,
                confidence: 0.0,
                latency_ms: 0,
            };
        }

        let start_time = Instant::now();

        // 1. Calculate RMS energy
        let sum_sq: f32 = chunk.iter().map(|&s| s * s).sum();
        let rms = (sum_sq / chunk.len() as f32).sqrt();
        let db = if rms > 1e-6 {
            20.0 * rms.log10()
        } else {
            -100.0
        };

        if db < self.config.min_energy_db {
            return WakeWordResult {
                detected: false,
                keyword: None,
                confidence: 0.0,
                latency_ms: start_time.elapsed().as_millis() as u32,
            };
        }

        // 2. Cooldown check: prevent duplicate triggers within 1200ms
        let mut last_det = self.last_detection.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(prev) = *last_det {
            if prev.elapsed().as_millis() < 1200 {
                return WakeWordResult {
                    detected: false,
                    keyword: None,
                    confidence: 0.0,
                    latency_ms: start_time.elapsed().as_millis() as u32,
                };
            }
        }

        // 3. Sliding audio buffer ingestion
        let mut buf = self.audio_history.lock().unwrap_or_else(|e| e.into_inner());
        for &s in chunk {
            if buf.len() >= self.config.window_size_samples * 8 {
                buf.pop_front();
            }
            buf.push_back(s);
        }

        // 4. Fast spectral signature & energy profile scoring
        let mut zero_crossings = 0;
        let mut peak_val: f32 = 0.0;
        for i in 1..chunk.len() {
            if (chunk[i - 1] >= 0.0 && chunk[i] < 0.0) || (chunk[i - 1] < 0.0 && chunk[i] >= 0.0) {
                zero_crossings += 1;
            }
            if chunk[i].abs() > peak_val {
                peak_val = chunk[i].abs();
            }
        }

        let zcr = zero_crossings as f32 / chunk.len() as f32;

        // "Dex" / "Hey Dex" acoustic profile: robust ZCR (0.08 - 0.35) and voice energy
        let mut confidence = 0.0;
        if (0.06..=0.45).contains(&zcr) && peak_val > 0.15 {
            let energy_weight = ((db - self.config.min_energy_db) / 25.0).clamp(0.0, 1.0);
            let zcr_weight = 1.0 - ((zcr - 0.20).abs() / 0.25).clamp(0.0, 1.0);
            confidence = (energy_weight * 0.6 + zcr_weight * 0.4) * self.config.sensitivity;
        }

        let detected = confidence >= 0.70;
        let matched_keyword = if detected {
            *last_det = Some(Instant::now());
            Some("hey dex".to_string())
        } else {
            None
        };

        WakeWordResult {
            detected,
            keyword: matched_keyword,
            confidence,
            latency_ms: start_time.elapsed().as_millis() as u32,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wake_phrase_stop_and_voice_approval_matching() {
        assert!(WakeWordEngine::matches_wake_phrase("Hey Dex, open Spotify"));
        assert!(WakeWordEngine::matches_wake_phrase("okay dex!"));
        assert!(!WakeWordEngine::matches_wake_phrase("hello world"));

        assert!(WakeWordEngine::is_stop_command("stop"));
        assert!(WakeWordEngine::is_stop_command("Dex, stop!"));
        assert!(!WakeWordEngine::is_stop_command("open spotify"));

        assert_eq!(WakeWordEngine::parse_voice_approval("yes go ahead"), Some(true));
        assert_eq!(WakeWordEngine::parse_voice_approval("approve"), Some(true));
        assert_eq!(WakeWordEngine::parse_voice_approval("no cancel"), Some(false));
        assert_eq!(WakeWordEngine::parse_voice_approval("maybe later"), None);
    }

    #[test]
    fn mute_blocks_detection() {
        let engine = WakeWordEngine::new(WakeWordConfig::default());
        assert!(!engine.is_muted());
        assert!(engine.toggle_mute());
        let burst: Vec<f32> = (0..512).map(|i| (i as f32 * 0.25).sin() * 0.65).collect();
        let res = engine.process_audio_chunk(&burst);
        assert!(!res.detected);
    }
}
