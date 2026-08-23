//! Voice Pipeline Latency & Telemetry Instrumentation
//!
//! Measures per-stage latency across the dictation lifecycle.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct VoiceLatencyMetrics {
    /// Speech end / release → audio buffer finalized
    pub capture_finalization_ms: u64,
    /// VAD silence trimming & framing duration
    pub vad_ms: u64,
    /// Time audio waited in channel before ASR worker picked it up
    pub queue_wait_ms: u64,
    /// ASR acoustic decode duration
    pub asr_ms: u64,
    /// Post-processing / cleanup / formatting duration
    pub formatting_ms: u64,
    /// Synthetic keystroke / paste injection duration
    pub injection_ms: u64,
    /// Total end-to-end latency: speech end → text inserted
    pub total_latency_ms: u64,
}

impl VoiceLatencyMetrics {
    pub fn compute_total(&mut self) {
        self.total_latency_ms = self.capture_finalization_ms
            + self.vad_ms
            + self.queue_wait_ms
            + self.asr_ms
            + self.formatting_ms
            + self.injection_ms;
    }
}
