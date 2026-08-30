//! Acoustic Echo Cancellation (AEC) Engine
//!
//! Prevents audio feedback loops by subtracting speaker playback reference buffers
//! from incoming microphone audio streams before feeding to VAD, WakeWord, and ASR.

use std::collections::VecDeque;
use std::sync::Mutex;

#[derive(Debug, Clone)]
pub struct AecConfig {
    pub enabled: bool,
    pub filter_length_samples: usize,
    pub adaptation_rate: f32,
    pub suppression_gain: f32,
}

impl Default for AecConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            filter_length_samples: 512,
            adaptation_rate: 0.025,
            suppression_gain: 0.85,
        }
    }
}

pub struct AcousticEchoCanceller {
    config: AecConfig,
    speaker_ring_buffer: Mutex<VecDeque<f32>>,
    max_history_samples: usize,
    filter_weights: Mutex<Vec<f32>>,
}

impl AcousticEchoCanceller {
    pub fn new(config: AecConfig) -> Self {
        let max_history_samples = config.filter_length_samples * 8;
        let filter_length = config.filter_length_samples;
        Self {
            config,
            speaker_ring_buffer: Mutex::new(VecDeque::with_capacity(max_history_samples)),
            max_history_samples,
            filter_weights: Mutex::new(vec![0.0; filter_length]),
        }
    }

    /// Feed audio samples that are currently being output through the laptop/PC speakers
    pub fn push_speaker_reference(&self, samples: &[f32]) {
        if !self.config.enabled || samples.is_empty() {
            return;
        }

        let mut buf = match self.speaker_ring_buffer.lock() {
            Ok(b) => b,
            Err(_) => return,
        };

        for &sample in samples {
            if buf.len() >= self.max_history_samples {
                buf.pop_front();
            }
            buf.push_back(sample);
        }
    }

    /// Process incoming microphone samples and subtract estimated acoustic speaker echo
    pub fn process_microphone_chunk(&self, mic_samples: &[f32]) -> Vec<f32> {
        if !self.config.enabled {
            return mic_samples.to_vec();
        }

        let speaker_buf = match self.speaker_ring_buffer.lock() {
            Ok(b) => b,
            Err(_) => return mic_samples.to_vec(),
        };

        let mut weights = match self.filter_weights.lock() {
            Ok(w) => w,
            Err(_) => return mic_samples.to_vec(),
        };

        let mut clean_output = Vec::with_capacity(mic_samples.len());
        let filter_len = weights.len();

        for (i, &mic_val) in mic_samples.iter().enumerate() {
            // Compute estimated echo via FIR adaptive filter over speaker history
            let mut estimated_echo = 0.0;
            if speaker_buf.len() >= filter_len {
                let start_idx = speaker_buf.len().saturating_sub(filter_len + i);
                for k in 0..filter_len {
                    if let Some(&ref_val) = speaker_buf.get(start_idx + k) {
                        estimated_echo += weights[k] * ref_val;
                    }
                }
            }

            // Subtract estimated echo
            let error = mic_val - (estimated_echo * self.config.suppression_gain);

            // Update NLMS adaptive filter weights
            if speaker_buf.len() >= filter_len {
                let start_idx = speaker_buf.len().saturating_sub(filter_len + i);
                let mut ref_energy = 0.0001;
                for k in 0..filter_len {
                    if let Some(&ref_val) = speaker_buf.get(start_idx + k) {
                        ref_energy += ref_val * ref_val;
                    }
                }

                let step_size = self.config.adaptation_rate / ref_energy;
                for k in 0..filter_len {
                    if let Some(&ref_val) = speaker_buf.get(start_idx + k) {
                        weights[k] += step_size * error * ref_val;
                        // Clamp weights to prevent divergence
                        weights[k] = weights[k].clamp(-1.0, 1.0);
                    }
                }
            }

            clean_output.push(error);
        }

        clean_output
    }

    /// Reset internal filter state
    pub fn reset(&self) {
        if let Ok(mut buf) = self.speaker_ring_buffer.lock() {
            buf.clear();
        }
        if let Ok(mut weights) = self.filter_weights.lock() {
            weights.fill(0.0);
        }
    }
}
