//! Procedural audio synthesis for companion sound effects via CPAL.

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::f32::consts::PI;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)]
pub enum SoundEffect {
    ListenStart,
    ListenStop,
    ActionSuccess,
    ActionError,
}

/// Play a procedural sound effect asynchronously on a background thread.
pub fn play_sound_async(effect: SoundEffect) {
    std::thread::spawn(move || {
        let _ = play_sound_blocking(effect);
    });
}

fn play_sound_blocking(effect: SoundEffect) -> Result<(), String> {
    let host = cpal::default_host();
    let device = host
        .default_output_device()
        .ok_or_else(|| "No audio output device found".to_string())?;

    let config = device
        .default_output_config()
        .map_err(|e| format!("Failed to get default output config: {e}"))?;

    let sample_rate = config.sample_rate().0 as f32;
    let channels = config.channels() as usize;

    let samples = generate_samples(effect, sample_rate);
    let mut sample_idx = 0;
    let total_samples = samples.len();

    let stream = match config.sample_format() {
        cpal::SampleFormat::F32 => device.build_output_stream(
            &config.into(),
            move |data: &mut [f32], _: &cpal::OutputCallbackInfo| {
                for frame in data.chunks_mut(channels) {
                    let s = if sample_idx < total_samples {
                        let val = samples[sample_idx];
                        sample_idx += 1;
                        val
                    } else {
                        0.0
                    };
                    for sample in frame.iter_mut() {
                        *sample = s;
                    }
                }
            },
            |err| eprintln!("Audio stream error: {err}"),
            None,
        ),
        _ => return Err("Unsupported audio format".to_string()),
    }.map_err(|e| format!("Build output stream error: {e}"))?;

    stream.play().map_err(|e| format!("Play error: {e}"))?;
    std::thread::sleep(Duration::from_millis(250));
    Ok(())
}

fn generate_samples(effect: SoundEffect, sample_rate: f32) -> Vec<f32> {
    match effect {
        SoundEffect::ListenStart => {
            // Rising sine sweep: 440 Hz -> 880 Hz over 120ms with envelope
            let duration_secs = 0.12;
            let total = (duration_secs * sample_rate) as usize;
            let mut samples = Vec::with_capacity(total);
            let mut phase = 0.0;
            for i in 0..total {
                let t = i as f32 / total as f32;
                let freq = 440.0 + (880.0 - 440.0) * t;
                phase += 2.0 * PI * freq / sample_rate;
                let envelope = (t * PI).sin(); // Smooth bell envelope
                samples.push(phase.sin() * envelope * 0.25);
            }
            samples
        }
        SoundEffect::ListenStop => {
            // Falling sine sweep: 660 Hz -> 330 Hz over 120ms
            let duration_secs = 0.12;
            let total = (duration_secs * sample_rate) as usize;
            let mut samples = Vec::with_capacity(total);
            let mut phase = 0.0;
            for i in 0..total {
                let t = i as f32 / total as f32;
                let freq = 660.0 - (660.0 - 330.0) * t;
                phase += 2.0 * PI * freq / sample_rate;
                let envelope = (t * PI).sin();
                samples.push(phase.sin() * envelope * 0.25);
            }
            samples
        }
        SoundEffect::ActionSuccess => {
            // Double ping: C5 (523 Hz) then E5 (659 Hz)
            let duration_secs = 0.14;
            let total = (duration_secs * sample_rate) as usize;
            let mid = total / 2;
            let mut samples = Vec::with_capacity(total);
            let mut phase = 0.0;
            for i in 0..total {
                let (freq, t) = if i < mid {
                    (523.25, i as f32 / mid as f32)
                } else {
                    (659.25, (i - mid) as f32 / (total - mid) as f32)
                };
                phase += 2.0 * PI * freq / sample_rate;
                let envelope = (t * PI).sin();
                samples.push(phase.sin() * envelope * 0.22);
            }
            samples
        }
        SoundEffect::ActionError => {
            // Low buzz 130 Hz with decay
            let duration_secs = 0.18;
            let total = (duration_secs * sample_rate) as usize;
            let mut samples = Vec::with_capacity(total);
            let mut phase = 0.0;
            for i in 0..total {
                let t = i as f32 / total as f32;
                phase += 2.0 * PI * 130.0 / sample_rate;
                let square = if phase.sin() > 0.0 { 0.5 } else { -0.5 };
                let envelope = (1.0 - t).powi(2);
                samples.push(square * envelope * 0.20);
            }
            samples
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sample_generation_lengths() {
        let s = generate_samples(SoundEffect::ListenStart, 44100.0);
        assert!(!s.is_empty());
        let s = generate_samples(SoundEffect::ActionSuccess, 44100.0);
        assert!(!s.is_empty());
    }
}
