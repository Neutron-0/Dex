//! Microphone capture and 16 kHz mono resampling buffer.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{Sample, SampleFormat};

pub const SAMPLE_RATE: u32 = 16_000;

/// Streaming linear resampler converting from hardware sample rate to 16 kHz.
#[derive(Debug, Clone)]
pub struct StreamResampler {
    from_hz: u32,
    to_hz: u32,
    phase: f64,
}

impl StreamResampler {
    pub fn new(from_hz: u32, to_hz: u32) -> Self {
        Self {
            from_hz: from_hz.max(1),
            to_hz: to_hz.max(1),
            phase: 0.0,
        }
    }

    pub fn reset(&mut self) {
        self.phase = 0.0;
    }

    /// Resample mono `input` slice into `output` buffer.
    pub fn process(&mut self, input: &[f32], output: &mut Vec<f32>) {
        if input.is_empty() {
            return;
        }

        if self.from_hz == self.to_hz {
            output.extend_from_slice(input);
            return;
        }

        let ratio = self.from_hz as f64 / self.to_hz as f64;
        let mut idx = self.phase;

        while (idx as usize) + 1 < input.len() {
            let i = idx as usize;
            let frac = (idx - i as f64) as f32;
            let s0 = input[i];
            let s1 = input[i + 1];
            output.push(s0 + frac * (s1 - s0));
            idx += ratio;
        }

        self.phase = idx - (input.len().saturating_sub(1) as f64).min(idx);
    }
}

/// Shared audio accumulator state between cpal thread and engine.
struct SharedAccumulator {
    samples: Vec<f32>,
    resampler: StreamResampler,
    scratch: Vec<f32>,
}

impl SharedAccumulator {
    fn new(from_hz: u32) -> Self {
        Self {
            samples: Vec::new(),
            resampler: StreamResampler::new(from_hz, SAMPLE_RATE),
            scratch: Vec::new(),
        }
    }

    fn ingest(&mut self, interleaved: &[f32], channels: u16) {
        self.scratch.clear();
        if channels <= 1 {
            self.scratch.extend_from_slice(interleaved);
        } else {
            let ch = channels as usize;
            for frame in interleaved.chunks_exact(ch) {
                self.scratch.push(frame.iter().sum::<f32>() / ch as f32);
            }
        }
        let SharedAccumulator { resampler, samples, scratch } = self;
        resampler.process(scratch, samples);
    }

    fn clear(&mut self) {
        self.samples.clear();
        self.resampler.reset();
        self.scratch.clear();
    }
}

/// Hardware microphone capture manager.
pub struct AudioRecorder {
    stream: Option<cpal::Stream>,
    shared: Arc<Mutex<SharedAccumulator>>,
    recording: Arc<AtomicBool>,
}

impl Default for AudioRecorder {
    fn default() -> Self {
        Self::new()
    }
}

impl AudioRecorder {
    pub fn new() -> Self {
        let host = cpal::default_host();
        let device = host.default_input_device();
        let (stream, shared, recording) = if let Some(dev) = device {
            if let Ok(config) = dev.default_input_config() {
                let sample_rate = config.sample_rate().0;
                let channels = config.channels();
                let shared = Arc::new(Mutex::new(SharedAccumulator::new(sample_rate)));
                let recording = Arc::new(AtomicBool::new(false));

                let shared_clone = Arc::clone(&shared);
                let rec_clone = Arc::clone(&recording);

                let err_fn = |err| {
                    crate::log::log(&format!("Audio capture stream error: {err}"));
                };

                let stream = match config.sample_format() {
                    SampleFormat::F32 => dev.build_input_stream(
                        &config.into(),
                        move |data: &[f32], _: &_| {
                            if rec_clone.load(Ordering::Relaxed) {
                                if let Ok(mut lock) = shared_clone.lock() {
                                    lock.ingest(data, channels);
                                }
                            }
                        },
                        err_fn,
                        None,
                    ).ok(),
                    SampleFormat::I16 => dev.build_input_stream(
                        &config.into(),
                        move |data: &[i16], _: &_| {
                            if rec_clone.load(Ordering::Relaxed) {
                                let f32_data: Vec<f32> = data.iter().map(|s| s.to_float_sample()).collect();
                                if let Ok(mut lock) = shared_clone.lock() {
                                    lock.ingest(&f32_data, channels);
                                }
                            }
                        },
                        err_fn,
                        None,
                    ).ok(),
                    _ => None,
                };

                if let Some(ref s) = stream {
                    let _ = s.play();
                }

                (stream, shared, recording)
            } else {
                (None, Arc::new(Mutex::new(SharedAccumulator::new(SAMPLE_RATE))), Arc::new(AtomicBool::new(false)))
            }
        } else {
            (None, Arc::new(Mutex::new(SharedAccumulator::new(SAMPLE_RATE))), Arc::new(AtomicBool::new(false)))
        };

        Self {
            stream,
            shared,
            recording,
        }
    }

    /// Begin accumulating audio samples on push-to-talk key press.
    pub fn start(&self) {
        if let Ok(mut lock) = self.shared.lock() {
            lock.clear();
        }
        self.recording.store(true, Ordering::SeqCst);
    }

    /// Stop recording and return the accumulated 16 kHz mono samples.
    pub fn stop(&self) -> Vec<f32> {
        self.recording.store(false, Ordering::SeqCst);
        if let Ok(mut lock) = self.shared.lock() {
            let res = lock.samples.clone();
            lock.clear();
            res
        } else {
            Vec::new()
        }
    }

    /// Check if recording is actively enabled.
    pub fn is_recording(&self) -> bool {
        self.recording.load(Ordering::Relaxed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stream_resampler_identity() {
        let mut resampler = StreamResampler::new(16_000, 16_000);
        let input = vec![0.1, 0.2, 0.3, 0.4];
        let mut output = Vec::new();
        resampler.process(&input, &mut output);
        assert_eq!(input, output);
    }

    #[test]
    fn stream_resampler_downsample() {
        let mut resampler = StreamResampler::new(32_000, 16_000);
        let input = vec![0.0, 0.2, 0.4, 0.6, 0.8, 1.0];
        let mut output = Vec::new();
        resampler.process(&input, &mut output);
        assert!(!output.is_empty());
        assert!(output.len() < input.len());
    }
}
