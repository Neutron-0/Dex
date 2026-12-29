//! Audio Capture Pipeline via cpal (Threaded Audio Worker)
//!
//! Adapted from Halfvoice (MIT License, Copyright (c) 2026 aimingeye).
//! Runs `cpal::Stream` on a dedicated OS thread, exposing a thread-safe `Send + Sync` handle.

use crate::voice::vad::{db_to_level, frame_db, SAMPLE_RATE};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{Sample, SampleFormat};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};

/// Linear-interpolation resampler for arbitrary sample rate downmix to 16 kHz mono.
#[derive(Debug, Clone, Copy)]
pub struct StreamResampler {
    step: f64,
    pos: f64,
    prev: f32,
}

impl StreamResampler {
    pub fn new(from_hz: u32, to_hz: u32) -> Self {
        // Guard against 0 Hz reports: step inf/NaN would loop forever
        // inside the audio callback holding the shared buffer lock.
        let step = if from_hz == 0 || to_hz == 0 {
            1.0
        } else {
            // Wide clamp: 192 kHz -> 16 kHz needs step 12 (the old 10.0 cap
            // pitched audio ~17% fast). Iteration count shrinks with step,
            // so a large finite ratio is safe; garbage rates just yield
            // very few output samples per chunk.
            (from_hz as f64 / to_hz as f64).clamp(0.02, 100.0)
        };
        Self {
            step,
            pos: 1.0,
            prev: 0.0,
        }
    }

    pub fn reset(&mut self) {
        self.pos = 1.0;
        self.prev = 0.0;
    }

    pub fn process(&mut self, input: &[f32], out: &mut Vec<f32>) {
        if input.is_empty() || !self.step.is_finite() || self.step <= 0.0 {
            return;
        }
        let n = input.len();
        let get = |i: usize| -> f32 {
            if i == 0 {
                self.prev
            } else {
                input[i - 1]
            }
        };
        let mut pos = self.pos;
        while pos <= n as f64 {
            let i = pos.floor() as usize;
            let frac = (pos - i as f64) as f32;
            let a = get(i);
            let sample = if i < n {
                let b = get(i + 1);
                a + (b - a) * frac
            } else {
                a
            };
            out.push(sample);
            pos += self.step;
        }
        self.prev = input[n - 1];
        self.pos = pos - n as f64;
    }
}

/// Rolling pre-roll buffer (300 ms at 16 kHz = 4,800 samples) so the first
/// word of a dictation is never clipped while the capture stream starts.
#[derive(Debug, Clone)]
pub struct PreRollBuffer {
    max_samples: usize,
    samples: std::collections::VecDeque<f32>,
}

impl Default for PreRollBuffer {
    fn default() -> Self {
        Self::new(SAMPLE_RATE as usize * 300 / 1000)
    }
}

impl PreRollBuffer {
    pub fn new(max_samples: usize) -> Self {
        Self {
            max_samples,
            samples: std::collections::VecDeque::with_capacity(max_samples),
        }
    }

    pub fn push(&mut self, chunk: &[f32]) {
        for &s in chunk {
            if self.samples.len() >= self.max_samples {
                self.samples.pop_front();
            }
            self.samples.push_back(s);
        }
    }

    pub fn take_all(&mut self) -> Vec<f32> {
        self.samples.drain(..).collect()
    }

    pub fn clear(&mut self) {
        self.samples.clear();
    }
}

/// Hard recording cap: 10 minutes at 16 kHz f32 (~38 MB). Beyond this the
/// buffer stops growing and `capped` latches so the pipeline finalizes
/// the session with the audio captured so far instead of growing forever
/// (~230 MB/hour uncapped).
const MAX_SAMPLES: usize = SAMPLE_RATE as usize * 600;

struct SharedAudioBuffer {
    samples: Vec<f32>,
    drained: usize,
    resampler: StreamResampler,
    mono_scratch: Vec<f32>,
    latest_db: f32,
    latest_level: f32,
    capped: bool,
}

impl SharedAudioBuffer {
    fn new(from_hz: u32) -> Self {
        Self {
            samples: Vec::new(),
            drained: 0,
            resampler: StreamResampler::new(from_hz, SAMPLE_RATE),
            mono_scratch: Vec::new(),
            latest_db: -100.0,
            latest_level: 0.0,
            capped: false,
        }
    }

    fn ingest(&mut self, interleaved: &[f32], channels: u16) {
        self.mono_scratch.clear();
        if channels <= 1 {
            self.mono_scratch.extend_from_slice(interleaved);
        } else {
            let ch = channels as usize;
            for frame in interleaved.chunks_exact(ch) {
                self.mono_scratch.push(frame.iter().sum::<f32>() / ch as f32);
            }
        }

        let db = frame_db(&self.mono_scratch);
        self.latest_db = db;
        self.latest_level = db_to_level(db, -60.0, 0.0);

        if self.capped || self.samples.len() >= MAX_SAMPLES {
            self.capped = true;
            return;
        }
        let SharedAudioBuffer {
            resampler,
            samples,
            mono_scratch,
            ..
        } = self;
        resampler.process(mono_scratch, samples);
        if samples.len() > MAX_SAMPLES {
            samples.truncate(MAX_SAMPLES);
        }
    }
}

enum AudioCommand {
    Start(Sender<Result<(), String>>),
    Stop(Sender<Result<Vec<f32>, String>>),
    Terminate,
}

#[derive(Clone)]
pub struct AudioCaptureHandle {
    cmd_tx: Sender<AudioCommand>,
    shared: Arc<Mutex<SharedAudioBuffer>>,
    recording: Arc<AtomicBool>,
    stream_dead: Arc<AtomicBool>,
}

impl AudioCaptureHandle {
    pub fn new(device_needle: Option<String>) -> Result<Self, String> {
        let (cmd_tx, cmd_rx) = channel::<AudioCommand>();
        let (init_tx, init_rx) = channel::<Result<(Arc<Mutex<SharedAudioBuffer>>, Arc<AtomicBool>), String>>();

        let recording = Arc::new(AtomicBool::new(false));
        let recording_thread = Arc::clone(&recording);

        std::thread::Builder::new()
            .name("dex-audio-worker".to_string())
            .spawn(move || {
                run_audio_worker(device_needle, recording_thread, init_tx, cmd_rx);
            })
            .map_err(|e| format!("Failed to spawn audio worker thread: {e}"))?;

        let (shared, stream_dead) = init_rx
            .recv_timeout(std::time::Duration::from_secs(5))
            .map_err(|e| format!("Timed out initializing audio capture worker: {e}"))??;

        Ok(Self {
            cmd_tx,
            shared,
            recording,
            stream_dead,
        })
    }

    pub fn is_stream_dead(&self) -> bool {
        self.stream_dead.load(Ordering::Relaxed)
    }

    pub fn start(&self) -> Result<(), String> {
        let (resp_tx, resp_rx) = channel();
        self.cmd_tx
            .send(AudioCommand::Start(resp_tx))
            .map_err(|e| format!("Audio worker channel send error: {e}"))?;
        // Bounded wait: a hung/panicked worker thread must not block the
        // caller (which holds the voice pipeline mutex) forever.
        resp_rx
            .recv_timeout(std::time::Duration::from_secs(5))
            .map_err(|e| format!("Audio worker did not respond to start: {e}"))?
    }

    pub fn stop(&self) -> Result<Vec<f32>, String> {
        let (resp_tx, resp_rx) = channel();
        self.cmd_tx
            .send(AudioCommand::Stop(resp_tx))
            .map_err(|e| format!("Audio worker channel send error: {e}"))?;
        resp_rx
            .recv_timeout(std::time::Duration::from_secs(5))
            .map_err(|e| format!("Audio worker did not respond to stop: {e}"))?
    }

    /// Peek at samples captured since the last drain WITHOUT consuming
    /// them (stop() still needs the full recording for ASR). The old code
    /// never advanced `drained`, so every 40 ms poll returned the entire
    /// history — O(n²) detector work over a long toggle recording.
    pub fn drain_new(&self) -> Vec<f32> {
        if let Ok(mut guard) = self.shared.lock() {
            let drained = guard.drained.min(guard.samples.len());
            let new = guard.samples[drained..].to_vec();
            guard.drained = guard.samples.len();
            new
        } else {
            Vec::new()
        }
    }

    /// True once the recording hit MAX_SAMPLES (pipeline should finalize).
    pub fn is_capped(&self) -> bool {
        if let Ok(guard) = self.shared.lock() {
            guard.capped
        } else {
            false
        }
    }

    pub fn get_live_level(&self) -> (f32, f32) {
        if let Ok(guard) = self.shared.lock() {
            (guard.latest_db, guard.latest_level)
        } else {
            (-100.0, 0.0)
        }
    }

    pub fn is_recording(&self) -> bool {
        self.recording.load(Ordering::Relaxed)
    }
}

impl Drop for AudioCaptureHandle {
    fn drop(&mut self) {
        let _ = self.cmd_tx.send(AudioCommand::Terminate);
    }
}

type AudioInitResult = Result<(Arc<Mutex<SharedAudioBuffer>>, Arc<AtomicBool>), String>;

fn run_audio_worker(
    device_needle: Option<String>,
    recording: Arc<AtomicBool>,
    init_tx: Sender<AudioInitResult>,
    cmd_rx: Receiver<AudioCommand>,
) {
    let host = cpal::default_host();
    let device_res = match &device_needle {
        Some(needle) => find_device(&host, needle)
            .or_else(|_| host.default_input_device().ok_or_else(|| "No default input device".to_string())),
        None => host
            .default_input_device()
            .ok_or_else(|| "No default audio input device found".to_string()),
    };

    let device = match device_res {
        Ok(d) => d,
        Err(e) => {
            let _ = init_tx.send(Err(e));
            return;
        }
    };

    let supported = match device.default_input_config() {
        Ok(c) => c,
        Err(e) => {
            let _ = init_tx.send(Err(format!("Query input config failed: {e}")));
            return;
        }
    };

    let sample_format = supported.sample_format();
    let channels = supported.channels();
    let native_rate = supported.sample_rate().0;
    let stream_config = supported.config();

    let shared = Arc::new(Mutex::new(SharedAudioBuffer::new(native_rate)));
    let stream_dead = Arc::new(AtomicBool::new(false));

    macro_rules! build_stream {
        ($t:ty) => {{
            let shared_clone = Arc::clone(&shared);
            let rec_clone = Arc::clone(&recording);
            let dead_clone = Arc::clone(&stream_dead);
            device.build_input_stream(
                &stream_config,
                move |data: &[$t], _: &cpal::InputCallbackInfo| {
                    if !rec_clone.load(Ordering::Relaxed) {
                        return;
                    }
                    let f32_buf: Vec<f32> = data.iter().map(|s| s.to_sample::<f32>()).collect();
                    if let Ok(mut guard) = shared_clone.lock() {
                        guard.ingest(&f32_buf, channels);
                    }
                },
                move |e| {
                    eprintln!("[AudioWorker] Stream error: {e}");
                    dead_clone.store(true, Ordering::Relaxed);
                },
                None,
            )
        }};
    }

    let stream = match sample_format {
        SampleFormat::F32 => build_stream!(f32),
        SampleFormat::F64 => build_stream!(f64),
        SampleFormat::I16 => build_stream!(i16),
        SampleFormat::I32 => build_stream!(i32),
        SampleFormat::U16 => build_stream!(u16),
        SampleFormat::U32 => build_stream!(u32),
        other => {
            let _ = init_tx.send(Err(format!("Unsupported sample format: {other:?}")));
            return;
        }
    };

    let stream = match stream {
        Ok(s) => s,
        Err(e) => {
            let _ = init_tx.send(Err(format!("Build input stream failed: {e}")));
            return;
        }
    };

    let _ = stream.pause();
    let _ = init_tx.send(Ok((Arc::clone(&shared), Arc::clone(&stream_dead))));

    while let Ok(cmd) = cmd_rx.recv() {
        match cmd {
            AudioCommand::Start(resp) => {
                if let Ok(mut guard) = shared.lock() {
                    guard.samples.clear();
                    guard.drained = 0;
                    guard.capped = false;
                    guard.resampler.reset();
                }
                let play_res = stream.play().map_err(|e| format!("Stream play failed: {e}"));
                if play_res.is_ok() {
                    recording.store(true, Ordering::Relaxed);
                    // A successful (re)start revives a previously dead
                    // stream handle instead of keeping it bricked forever.
                    stream_dead.store(false, Ordering::Relaxed);
                }
                let _ = resp.send(play_res);
            }
            AudioCommand::Stop(resp) => {
                recording.store(false, Ordering::Relaxed);
                let _ = stream.pause();
                let samples = match shared.lock() {
                    Ok(mut guard) => {
                        guard.drained = 0;
                        Ok(std::mem::take(&mut guard.samples))
                    }
                    Err(e) => Err(format!("Buffer lock error: {e}")),
                };
                let _ = resp.send(samples);
            }
            AudioCommand::Terminate => {
                let _ = stream.pause();
                break;
            }
        }
    }
}

fn find_device(host: &cpal::Host, needle: &str) -> Result<cpal::Device, String> {
    let needle_lc = needle.to_lowercase();
    let devices = host
        .input_devices()
        .map_err(|e| format!("Failed to list input devices: {e}"))?;
    for device in devices {
        if let Ok(name) = device.name() {
            if name.to_lowercase().contains(&needle_lc) {
                return Ok(device);
            }
        }
    }
    Err(format!("No input device matching '{needle}' found"))
}
