//! Energy-based Voice Activity Detection (VAD) & Silence Trimming
//!
//! Adapted from Halfvoice (MIT License, Copyright (c) 2026 aimingeye).
//! Uses 30ms frames at 16 kHz to score RMS energy in dBFS.

pub const SAMPLE_RATE: u32 = 16_000;
/// 30 ms frame at 16 kHz mono = 480 samples
pub const FRAME_SAMPLES: usize = 480;
/// Margin kept around detected speech when trimming: ~100 ms at 16 kHz
pub const MARGIN_SAMPLES: usize = 1600;
/// Floor returned for digital silence (-100.0 dBFS)
pub const FLOOR_DB: f32 = -100.0;

/// Calculate RMS energy of a frame in dBFS (0.0 = full scale, silence ≈ -90).
pub fn frame_db(frame: &[f32]) -> f32 {
    if frame.is_empty() {
        return FLOOR_DB;
    }
    let sum_sq: f64 = frame.iter().map(|&s| (s as f64) * (s as f64)).sum();
    let rms = (sum_sq / frame.len() as f64).sqrt();
    if !(rms > 0.0) || !rms.is_finite() {
        return FLOOR_DB;
    }
    ((20.0 * rms.log10()) as f32).max(FLOOR_DB)
}

/// Convert dBFS to a normalized 0.0..1.0 volume level for UI visualizers.
pub fn db_to_level(db: f32, min_db: f32, max_db: f32) -> f32 {
    if db <= min_db {
        0.0
    } else if db >= max_db {
        1.0
    } else {
        (db - min_db) / (max_db - min_db)
    }
}

/// Trim leading and trailing silence below `threshold_db`, keeping ~100ms margin.
pub fn trim_silence(samples: &[f32], threshold_db: f32) -> &[f32] {
    let mut first_voiced: Option<usize> = None;
    let mut last_voiced: Option<usize> = None;

    for (i, frame) in samples.chunks(FRAME_SAMPLES).enumerate() {
        if frame_db(frame) >= threshold_db {
            if first_voiced.is_none() {
                first_voiced = Some(i);
            }
            last_voiced = Some(i);
        }
    }

    let (Some(first), Some(last)) = (first_voiced, last_voiced) else {
        return &samples[..0];
    };

    let start = (first * FRAME_SAMPLES).saturating_sub(MARGIN_SAMPLES);
    let end = ((last + 1) * FRAME_SAMPLES + MARGIN_SAMPLES).min(samples.len());
    &samples[start..end]
}

/// Streaming utterance-end detector for toggle mode.
pub struct SilenceDetector {
    threshold_db: f32,
    hangover_samples: usize,
    pending: Vec<f32>,
    speech_seen: bool,
    silence_run: usize,
    done: bool,
}

impl SilenceDetector {
    pub fn new(threshold_db: f32, hangover_ms: u32) -> Self {
        let hangover_samples =
            (hangover_ms as usize * SAMPLE_RATE as usize / 1000).max(FRAME_SAMPLES);
        SilenceDetector {
            threshold_db,
            hangover_samples,
            pending: Vec::with_capacity(FRAME_SAMPLES * 2),
            speech_seen: false,
            silence_run: 0,
            done: false,
        }
    }

    /// Feed captured audio incrementally; returns `true` once speech has been heard
    /// and then continuous silence exceeds `hangover_ms`.
    pub fn feed(&mut self, samples: &[f32]) -> bool {
        if self.done {
            return true;
        }
        self.pending.extend_from_slice(samples);
        let mut consumed = 0;
        while self.pending.len() - consumed >= FRAME_SAMPLES {
            let frame = &self.pending[consumed..consumed + FRAME_SAMPLES];
            if frame_db(frame) >= self.threshold_db {
                self.speech_seen = true;
                self.silence_run = 0;
            } else if self.speech_seen {
                self.silence_run += FRAME_SAMPLES;
                if self.silence_run >= self.hangover_samples {
                    self.done = true;
                }
            }
            consumed += FRAME_SAMPLES;
            if self.done {
                break;
            }
        }
        self.pending.drain(..consumed);
        self.done
    }

    pub fn speech_detected(&self) -> bool {
        self.speech_seen
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn generate_tone(amplitude: f32, num_samples: usize) -> Vec<f32> {
        (0..num_samples)
            .map(|i| {
                amplitude
                    * (2.0 * std::f32::consts::PI * 1000.0 * i as f32 / SAMPLE_RATE as f32).sin()
            })
            .collect()
    }

    #[test]
    fn test_frame_db_silence() {
        assert_eq!(frame_db(&[0.0; FRAME_SAMPLES]), FLOOR_DB);
        assert_eq!(frame_db(&[]), FLOOR_DB);
    }

    #[test]
    fn test_frame_db_sine() {
        let sine = generate_tone(1.0, FRAME_SAMPLES);
        let db = frame_db(&sine);
        assert!((db + 3.01).abs() < 0.2, "Expected ~ -3 dBFS, got {db}");
    }

    #[test]
    fn test_trim_silence() {
        let mut samples = vec![0.0f32; 16000]; // 1s silence
        samples.extend(generate_tone(0.5, 8000)); // 0.5s speech
        samples.extend(vec![0.0f32; 16000]); // 1s silence

        let trimmed = trim_silence(&samples, -50.0);
        assert!(!trimmed.is_empty());
        assert!(trimmed.len() < samples.len());
    }

    #[test]
    fn test_silence_detector_hangover() {
        let mut detector = SilenceDetector::new(-45.0, 300);
        // Silence -> should not trigger
        assert!(!detector.feed(&vec![0.0f32; FRAME_SAMPLES * 5]));
        // Speech -> should register speech but not finish
        assert!(!detector.feed(&generate_tone(0.6, FRAME_SAMPLES * 10)));
        // 100ms silence -> still within 300ms hangover
        assert!(!detector.feed(&vec![0.0f32; FRAME_SAMPLES * 3]));
        // Additional 300ms silence -> should trigger done
        assert!(detector.feed(&vec![0.0f32; FRAME_SAMPLES * 10]));
    }
}
