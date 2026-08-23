//! Voice — Dex hears you.
//!
//! Mic capture via `cpal`, offline speech-to-text via `Vosk` (no API key,
//! fully private), plus one-time model download + extraction (a ~40 MB zip
//! pulled from alphacephei.com — with a Hugging Face mirror fallback — and
//! unzipped into `%APPDATA%/dex-pet/vosk/`).
//!
//! The engine runs a capture session per "listening" period: a cpal input
//! stream feeds raw samples into a shared buffer, a consumer thread resamples
//! them to 16 kHz mono and pushes them through Vosk. Finished utterances come
//! out of `poll_text()`, live partials out of `poll_partial()`.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

/// A downloadable Vosk model: which language, what folder it extracts to,
/// and where to fetch it (primary + verified mirror).
pub struct ModelSpec {
    /// Language code stored in settings: "en" (English only).
    pub lang: &'static str,
    /// Human label shown in the UI, e.g. "English".
    pub label: &'static str,
    /// Folder name after extraction (also the zip stem).
    pub version: &'static str,
    /// Primary download source.
    pub url: &'static str,
    /// Fallback mirror (used if the primary is down or throttled).
    pub mirror: &'static str,
    /// Approximate download size, for the UI hint.
    pub approx_mb: &'static str,
}

/// Supported offline STT models. `model_spec()` falls back to English for
/// unknown codes, so adding a language here (plus a settings option) is all
/// that's needed to support it.
pub const MODELS: &[ModelSpec] = &[ModelSpec {
    lang: "en",
    label: "English",
    version: "vosk-model-small-en-us-0.15",
    url: "https://alphacephei.com/vosk/models/vosk-model-small-en-us-0.15.zip",
    mirror:
        "https://huggingface.co/grimso/vosk-models/resolve/main/vosk-model-small-en-us-0.15.zip",
    approx_mb: "40",
}];

/// The model spec for a language code (unknown codes → English).
pub fn model_spec(lang: &str) -> &'static ModelSpec {
    MODELS.iter().find(|m| m.lang == lang).unwrap_or(&MODELS[0])
}

/// `%APPDATA%/dex-pet/vosk/` — holds the downloaded model folders.
pub fn models_root() -> PathBuf {
    let base = std::env::var("APPDATA").unwrap_or_else(|_| ".".to_string());
    PathBuf::from(base).join("dex-pet").join("vosk")
}

/// The model directory for a language (exists once downloaded + extracted).
pub fn model_dir(lang: &str) -> PathBuf {
    models_root().join(model_spec(lang).version)
}

/// Whether the voice model for a language is present on disk.
pub fn model_ready(lang: &str) -> bool {
    model_dir(lang).join("am").exists()
}

/// Load the Vosk model (None if not downloaded).
fn load_model(lang: &str) -> Option<Arc<vosk::Model>> {
    if !model_ready(lang) {
        return None;
    }
    let path = model_dir(lang).to_string_lossy().to_string();
    vosk::Model::new(path).map(Arc::new)
}

/// Download + extract the voice model for a language. Reports 0.0..=1.0
/// progress via the callback. Safe to call repeatedly; skips re-extraction
/// once ready.
///
/// Hardened against the failure modes that used to strand users with a
/// half-downloaded `.part` and no way forward:
/// - a real User-Agent + 10-minute timeout (the default client is sometimes
///   rejected / too slow for a 40 MB file),
/// - a verified mirror fallback when the primary source fails,
/// - `Range`-based resume so an interrupted download picks up where it left
///   off instead of restarting (and a stale `.part` is deleted on failure so
///   a retry starts clean),
/// - errors that say *which* source failed and what to do.
pub async fn download_model(
    lang: &str,
    mut progress: impl FnMut(f32) + Send + 'static,
) -> Result<(), String> {
    let spec = model_spec(lang);
    let root = models_root();
    std::fs::create_dir_all(&root).map_err(|e| e.to_string())?;
    if model_ready(lang) {
        progress(1.0);
        return Ok(());
    }
    let version = spec.version;
    let tmp = root.join(format!("{version}.zip.part"));
    let final_zip = root.join(format!("{version}.zip"));

    // One client shared across sources: honest UA, generous timeout.
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(600))
        .user_agent("dex-pet/0.1.3 (Windows desktop pet; voice model download)")
        .build()
        .map_err(|e| format!("http client init failed: {e}"))?;

    let mut failures: Vec<String> = Vec::new();
    for url in [spec.url, spec.mirror] {
        match fetch_zip(&client, url, &tmp, &final_zip, &mut progress).await {
            Ok(()) => {
                progress(0.99);
                return extract_model(lang);
            }
            Err(e) => failures.push(format!("{url}: {e}")),
        }
    }
    // Both sources failed — clean the stale partial so a retry starts fresh.
    let _ = std::fs::remove_file(&tmp);
    Err(format!(
        "download failed — tried {} and its mirror ({}). Check your internet and try again.",
        spec.url,
        failures.join("; ")
    ))
}

/// Stream one URL into `tmp` (resuming via `Range` when a partial exists),
/// then move it into place. Returns Ok on success.
async fn fetch_zip(
    client: &reqwest::Client,
    url: &str,
    tmp: &PathBuf,
    final_zip: &PathBuf,
    progress: &mut impl FnMut(f32),
) -> Result<(), String> {
    use futures_util::StreamExt;
    use tokio::io::AsyncWriteExt;

    // Resume: if a partial download exists, ask the server for the rest.
    let existing = std::fs::metadata(tmp).map(|m| m.len()).unwrap_or(0);
    let mut request = client.get(url);
    if existing > 0 {
        request = request.header("Range", format!("bytes={existing}-"));
    }
    let response = request.send().await.map_err(|e| e.to_string())?;
    let status = response.status();
    // 206 = server honored the resume; anything else 2xx = fresh download.
    let resumed = status == reqwest::StatusCode::PARTIAL_CONTENT;
    if !status.is_success() {
        return Err(format!("HTTP {}", status.as_u16()));
    }
    let total = response.content_length().unwrap_or(0) + if resumed { existing } else { 0 };
    let mut file = tokio::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false) // resume-aware: fresh downloads are zeroed via set_len below
        .open(tmp)
        .await
        .map_err(|e| e.to_string())?;
    if !resumed {
        file.set_len(0).await.map_err(|e| e.to_string())?;
    } else {
        // Seek to the end of the partial so new bytes append after it.
        use tokio::io::AsyncSeekExt;
        file.seek(std::io::SeekFrom::End(0))
            .await
            .map_err(|e| e.to_string())?;
    }
    let mut downloaded: u64 = if resumed { existing } else { 0 };
    let mut stream = response.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|e| e.to_string())?;
        file.write_all(&chunk).await.map_err(|e| e.to_string())?;
        downloaded += chunk.len() as u64;
        if total > 0 {
            progress(downloaded as f32 / total as f32);
        }
    }
    file.flush().await.map_err(|e| e.to_string())?;
    drop(file);
    std::fs::rename(tmp, final_zip).map_err(|e| e.to_string())?;
    Ok(())
}

/// Extract `final_zip` into the models root (path-traversal safe via
/// `enclosed_name()`), delete the zip, and verify the expected files exist.
fn extract_model(lang: &str) -> Result<(), String> {
    let root = models_root();
    let final_zip = root.join(format!("{}.zip", model_spec(lang).version));
    let file = std::fs::File::open(&final_zip).map_err(|e| e.to_string())?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| e.to_string())?;
        let Some(name) = entry.enclosed_name() else {
            continue;
        };
        let dest = root.join(&name);
        if entry.is_dir() {
            std::fs::create_dir_all(&dest).map_err(|e| e.to_string())?;
        } else {
            if let Some(parent) = dest.parent() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            let mut out = std::fs::File::create(&dest).map_err(|e| e.to_string())?;
            std::io::copy(&mut entry, &mut out).map_err(|e| e.to_string())?;
        }
    }
    let _ = std::fs::remove_file(&final_zip);
    if !model_ready(lang) {
        return Err("model extracted, but expected files are missing".to_string());
    }
    Ok(())
}

/// One active capture session (mic stream + Vosk consumer thread).
struct VoiceSession {
    stop: Arc<AtomicBool>,
    handle: Option<std::thread::JoinHandle<()>>,
}

impl VoiceSession {
    /// Signal the capture loop to stop and wait for it to finish. The `join`
    /// happens on a background thread so a mic release / hold-to-talk stop /
    /// mic error never blocks the egui (UI) thread for the capture loop's
    /// 40–100 ms sleep tick — which previously caused small UI hitches.
    fn stop_and_join(mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(h) = self.handle.take() {
            std::thread::spawn(move || {
                let _ = h.join();
            });
        }
    }
}

/// The voice engine held by the app.
pub struct VoiceEngine {
    /// STT language code ("en") — which model folder to load.
    lang: String,
    model: Option<Arc<vosk::Model>>,
    /// Receiver for a background model load (started by `warm_async`).
    model_rx: Option<mpsc::Receiver<Option<Arc<vosk::Model>>>>,
    /// Whether a background load is in flight (prevents overlapping loads).
    loading: bool,
    /// Set when the user asked to listen but the model wasn't ready — the
    /// session auto-starts once the background load lands (`poll_model`).
    pending_start: bool,
    listening: bool,
    session: Option<VoiceSession>,
    rx: mpsc::Receiver<String>,
    partial_rx: mpsc::Receiver<String>,
    err_rx: mpsc::Receiver<String>,
    level_rx: mpsc::Receiver<f32>,
}

impl Default for VoiceEngine {
    fn default() -> Self {
        let (tx, rx) = mpsc::channel();
        let (_ptx, partial_rx) = mpsc::channel();
        let (_etx, err_rx) = mpsc::channel();
        let (_ltx, level_rx) = mpsc::channel();
        drop(tx);
        Self {
            lang: "en".to_string(),
            model: None,
            model_rx: None,
            loading: false,
            pending_start: false,
            listening: false,
            session: None,
            rx,
            partial_rx,
            err_rx,
            level_rx,
        }
    }
}

impl VoiceEngine {
    pub fn is_listening(&self) -> bool {
        self.listening
    }

    /// Switch the STT language. Drops the cached model so the next
    /// `warm()`/`start()` loads the model for the new language.
    pub fn set_language(&mut self, lang: &str) {
        if self.lang != lang {
            self.lang = lang.to_string();
            self.drop_model();
        }
    }

    /// Drop the cached model and any in-flight background load.
    fn drop_model(&mut self) {
        self.model = None;
        self.model_rx = None;
        self.loading = false;
    }

    /// Preload the model on a background thread so startup / settings-save
    /// never stalls the UI thread (~200–800 ms for a ~40 MB model).
    pub fn warm_async(&mut self) {
        if self.model.is_some() || self.loading {
            return;
        }
        let lang = self.lang.clone();
        let (tx, rx) = mpsc::channel::<Option<Arc<vosk::Model>>>();
        self.model_rx = Some(rx);
        self.loading = true;
        std::thread::spawn(move || {
            let _ = tx.send(load_model(&lang));
        });
    }

    /// Pick up a finished background model load. Call every frame. Returns an
    /// error to surface (e.g. "model not downloaded") when a deferred start
    /// can't complete; auto-starts the listening session once the model lands.
    pub fn poll_model(&mut self) -> Option<String> {
        if let Some(rx) = &self.model_rx {
            match rx.try_recv() {
                Ok(Some(m)) => {
                    self.model = Some(m);
                    self.model_rx = None;
                    self.loading = false;
                    if self.pending_start {
                        self.pending_start = false;
                        // The model arrived — enter the session now.
                        let _ = self.start();
                    }
                    None
                }
                Ok(None) => {
                    // Model isn't downloaded yet — clear the pending load so a
                    // later call (after the user downloads it) can retry.
                    self.model_rx = None;
                    self.loading = false;
                    if self.pending_start {
                        self.pending_start = false;
                        Some(format!(
                            "{} voice model isn't downloaded yet — install it in Settings → Voice",
                            model_spec(&self.lang).label
                        ))
                    } else {
                        None
                    }
                }
                Err(_) => None,
            }
        } else {
            None
        }
    }

    /// Toggle listening on/off. Errors (no mic, no model) come back as text.
    pub fn toggle(&mut self) -> Result<(), String> {
        if self.listening {
            self.stop();
            Ok(())
        } else {
            self.start()
        }
    }

    pub fn stop(&mut self) {
        if self.listening {
            let settings = crate::settings::load_settings();
            if settings.sound_effects {
                crate::audio::play_sound_async(crate::audio::SoundEffect::ListenStop);
            }
        }
        if let Some(session) = self.session.take() {
            session.stop_and_join();
        }
        self.listening = false;
        // Drop any failure queued by a session the user already ended — no
        // point surfacing an error for a session they deliberately stopped.
        while self.err_rx.try_recv().is_ok() {}
    }

    fn start(&mut self) -> Result<(), String> {
        if self.listening {
            return Ok(());
        }
        let model = match &self.model {
            Some(m) => m.clone(),
            None => {
                // Never load the model on the UI thread (~200–800 ms freeze).
                // If a background load isn't already running, start one; the
                // session defers until the model lands (`poll_model` drains
                // `pending_start` and enters it). A missing model surfaces as
                // an error from `poll_model`, not here.
                if !self.loading {
                    self.warm_async();
                }
                self.pending_start = true;
                return Ok(());
            }
        };
        let (tx, rx) = mpsc::channel();
        let (ptx, partial_rx) = mpsc::channel();
        // Fatal capture errors (no mic, stream failure…) come back here so the
        // app can surface them — previously they died in an invisible eprintln
        // and `listening` stayed stuck true forever.
        let (etx, err_rx) = mpsc::channel();
        let (ltx, level_rx) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let stop_in_thread = stop.clone();
        let model_in_thread = model.clone();
        let handle = std::thread::spawn(move || {
            // `run_capture` relays its own `Err` on the channel; the panic guard
            // here catches the other way a thread can die (an unwrap bug), so
            // `listening` can never stay stuck true after the session ends.
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let _ = run_capture(model_in_thread, tx, ptx, stop_in_thread, etx.clone(), ltx);
            }));
            if result.is_err() {
                crate::log::log("[dex-voice] capture thread panicked");
                let _ = etx.send("Voice capture crashed unexpectedly — try again".to_string());
            }
        });
        self.rx = rx;
        self.partial_rx = partial_rx;
        self.err_rx = err_rx;
        self.level_rx = level_rx;
        self.session = Some(VoiceSession {
            stop,
            handle: Some(handle),
        });
        self.listening = true;

        let settings = crate::settings::load_settings();
        if settings.sound_effects {
            crate::audio::play_sound_async(crate::audio::SoundEffect::ListenStart);
        }

        Ok(())
    }

    /// Finished utterance (if any).
    pub fn poll_text(&self) -> Option<String> {
        self.rx.try_recv().ok()
    }

    /// Live partial transcript (for the UI indicator).
    pub fn poll_partial(&self) -> Option<String> {
        self.partial_rx.try_recv().ok()
    }

    /// Latest mic level 0..=1 (for the level meter).
    pub fn poll_level(&self) -> Option<f32> {
        self.level_rx.try_recv().ok()
    }

    /// A fatal error from the capture session, if any (no mic, stream died…).
    /// Resets the stuck-`listening` state and tears the session down so a
    /// subsequent toggle starts fresh instead of believing it's still live.
    pub fn poll_error(&mut self) -> Option<String> {
        let e = self.err_rx.try_recv().ok()?;
        if let Some(s) = self.session.take() {
            s.stop_and_join();
        }
        self.listening = false;
        Some(e)
    }
}

impl Drop for VoiceEngine {
    fn drop(&mut self) {
        self.stop();
    }
}

// ─────────────────────────── capture pipeline ───────────────────────────

/// Build a cpal input stream pushing i16 samples into `buf`, for a concrete
/// sample type (three small variants rather than a generic — cpal's Sample
/// trait makes a one-size-fits-all closure awkward).
fn build_stream_f32(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    buf: Arc<Mutex<Vec<i16>>>,
    err_cb: impl Fn(cpal::StreamError) + Send + 'static,
) -> Result<cpal::Stream, String> {
    device
        .build_input_stream(
            config,
            move |data: &[f32], _| {
                let mut b = match buf.lock() {
                    Ok(b) => b,
                    Err(_) => return,
                };
                for &s in data {
                    b.push((s * 32767.0).clamp(-32768.0, 32767.0) as i16);
                }
            },
            err_cb,
            None,
        )
        .map_err(|e| e.to_string())
}

fn build_stream_i16(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    buf: Arc<Mutex<Vec<i16>>>,
    err_cb: impl Fn(cpal::StreamError) + Send + 'static,
) -> Result<cpal::Stream, String> {
    device
        .build_input_stream(
            config,
            move |data: &[i16], _| {
                let mut b = match buf.lock() {
                    Ok(b) => b,
                    Err(_) => return,
                };
                b.extend_from_slice(data);
            },
            err_cb,
            None,
        )
        .map_err(|e| e.to_string())
}

fn build_stream_u16(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    buf: Arc<Mutex<Vec<i16>>>,
    err_cb: impl Fn(cpal::StreamError) + Send + 'static,
) -> Result<cpal::Stream, String> {
    device
        .build_input_stream(
            config,
            move |data: &[u16], _| {
                let mut b = match buf.lock() {
                    Ok(b) => b,
                    Err(_) => return,
                };
                for &s in data {
                    let f = (s as f32 / 65535.0) * 2.0 - 1.0;
                    b.push((f * 32767.0).clamp(-32768.0, 32767.0) as i16);
                }
            },
            err_cb,
            None,
        )
        .map_err(|e| e.to_string())
}

/// Downmix to mono and linearly resample to 16 kHz (fine for speech).
fn to_mono_16k(samples: &[i16], channels: usize, src_rate: f32) -> Vec<i16> {
    if samples.is_empty() {
        return Vec::new();
    }
    let ch = channels.max(1);
    let mono: Vec<i16> = if ch <= 1 {
        samples.to_vec()
    } else {
        samples
            .chunks(ch)
            .map(|frame| {
                let sum: i32 = frame.iter().map(|&s| s as i32).sum();
                (sum / ch as i32) as i16
            })
            .collect()
    };
    const DST: f32 = 16000.0;
    let ratio = src_rate / DST;
    if (ratio - 1.0).abs() < 0.001 {
        return mono;
    }
    let out_len = (mono.len() as f32 / ratio) as usize;
    let mut out = Vec::with_capacity(out_len);
    let mut idx = 0.0f32;
    while (idx as usize) < mono.len() && out.len() < out_len {
        let i = idx as usize;
        let j = (i + 1).min(mono.len() - 1);
        let t = idx - i as f32;
        out.push((mono[i] as f32 * (1.0 - t) + mono[j] as f32 * t) as i16);
        idx += ratio;
    }
    out
}

/// Route a mid-session mic error to both the log and the error channel.
fn mic_error_cb(etx: mpsc::Sender<String>) -> impl Fn(cpal::StreamError) + Send + 'static {
    move |e| {
        crate::log::log(&format!("[dex-voice] mic error: {e}"));
        let _ = etx.send(format!("Microphone error: {e}"));
    }
}

/// The session body: open the mic, feed Vosk, relay results. Runs until
/// `stop` is set, then flushes any trailing transcript. Fatal failures are
/// sent on `etx` (and also returned as `Err`) so the app can tell the user.
fn run_capture(
    model: Arc<vosk::Model>,
    tx: mpsc::Sender<String>,
    ptx: mpsc::Sender<String>,
    stop: Arc<AtomicBool>,
    etx: mpsc::Sender<String>,
    ltx: mpsc::Sender<f32>,
) -> Result<(), String> {
    let outcome = capture_inner(model, tx, ptx, stop.clone(), etx.clone(), ltx);
    // Relay fatal errors on the channel too — the thread wrapper also eprintln's
    // them, but with `windows_subsystem = "windows"` no console ever sees that.
    if let Err(e) = &outcome {
        let _ = etx.send(e.clone());
    }
    outcome
}

fn capture_inner(
    model: Arc<vosk::Model>,
    tx: mpsc::Sender<String>,
    ptx: mpsc::Sender<String>,
    stop: Arc<AtomicBool>,
    etx: mpsc::Sender<String>,
    ltx: mpsc::Sender<f32>,
) -> Result<(), String> {
    let host = cpal::default_host();
    let device = host.default_input_device().ok_or("no microphone found")?;
    let supported = device.default_input_config().map_err(|e| e.to_string())?;
    let sample_rate = supported.sample_rate().0 as f32;
    let channels = supported.channels() as usize;
    let stream_config: cpal::StreamConfig = supported.clone().into();
    let buf: Arc<Mutex<Vec<i16>>> = Arc::new(Mutex::new(Vec::new()));

    let stream = match supported.sample_format() {
        cpal::SampleFormat::F32 => build_stream_f32(
            &device,
            &stream_config,
            buf.clone(),
            mic_error_cb(etx.clone()),
        )?,
        cpal::SampleFormat::I16 => build_stream_i16(
            &device,
            &stream_config,
            buf.clone(),
            mic_error_cb(etx.clone()),
        )?,
        cpal::SampleFormat::U16 => build_stream_u16(
            &device,
            &stream_config,
            buf.clone(),
            mic_error_cb(etx.clone()),
        )?,
        other => return Err(format!("unsupported mic sample format: {other:?}")),
    };
    stream.play().map_err(|e| e.to_string())?;

    // Consumer: pull buffered samples → resample → Vosk.
    let consumer = {
        let buf = buf.clone();
        let stop = stop.clone();
        std::thread::spawn(move || {
            let mut recognizer = match vosk::Recognizer::new(&model, 16000.0) {
                Some(r) => r,
                None => {
                    crate::log::log("[dex-voice] recognizer init failed");
                    return;
                }
            };
            recognizer.set_words(true);
            let mut last_partial = String::new();
            loop {
                if stop.load(Ordering::Relaxed) {
                    break;
                }
                let samples: Vec<i16> = {
                    let mut b = match buf.lock() {
                        Ok(b) => b,
                        Err(_) => break,
                    };
                    std::mem::take(&mut *b)
                };
                if !samples.is_empty() {
                    // Normalized RMS level for the live meter (0..=1).
                    let mut sum = 0.0f64;
                    for &s in &samples {
                        sum += (s as f64) * (s as f64);
                    }
                    let level = ((sum / samples.len() as f64).sqrt() / 32767.0) as f32;
                    let _ = ltx.send(level.clamp(0.0, 1.0));

                    let mono = to_mono_16k(&samples, channels, sample_rate);
                    for chunk in mono.chunks(3200) {
                        if let Ok(state) = recognizer.accept_waveform(chunk) {
                            if state == vosk::DecodingState::Finalized {
                                if let Some(single) = recognizer.result().single() {
                                    let text = single.text.trim().to_string();
                                    if !text.is_empty() {
                                        let _ = tx.send(text);
                                    }
                                }
                            }
                            let partial = recognizer.partial_result().partial.trim().to_string();
                            if !partial.is_empty() && partial != last_partial {
                                last_partial = partial.clone();
                                let _ = ptx.send(partial);
                            }
                        }
                    }
                }
                std::thread::sleep(std::time::Duration::from_millis(40));
            }
            // Flush whatever was still being decoded.
            if let Some(single) = recognizer.final_result().single() {
                let text = single.text.trim().to_string();
                if !text.is_empty() {
                    let _ = tx.send(text);
                }
            }
        })
    };

    while !stop.load(Ordering::Relaxed) {
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    drop(stream);
    let _ = consumer.join();
    Ok(())
}

/// Transcribe raw 16 kHz mono f32 samples using the loaded/available offline model.
pub fn transcribe_samples_mono(samples_f32: &[f32], lang: &str) -> Result<String, String> {
    if samples_f32.is_empty() {
        return Ok(String::new());
    }
    let model = load_model(lang).ok_or_else(|| "Voice model not downloaded or not ready".to_string())?;
    let mut recognizer = vosk::Recognizer::new(&model, 16000.0)
        .ok_or_else(|| "Failed to initialize Vosk speech recognizer".to_string())?;

    // Convert f32 to i16 PCM samples
    let i16_samples: Vec<i16> = samples_f32
        .iter()
        .map(|&s| (s.clamp(-1.0, 1.0) * 32767.0) as i16)
        .collect();

    for chunk in i16_samples.chunks(4000) {
        let _ = recognizer.accept_waveform(chunk);
    }

    if let Some(single) = recognizer.final_result().single() {
        Ok(single.text.trim().to_string())
    } else {
        Ok(String::new())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resample_mono_keeps_length_proportional() {
        // 48 kHz 2ch → 16 kHz mono: 960 samples → 160.
        let input: Vec<i16> = (0..960).map(|i| (i % 100) as i16).collect();
        let out = to_mono_16k(&input, 2, 48000.0);
        assert!(
            (out.len() as f32 - 160.0).abs() <= 2.0,
            "len: {}",
            out.len()
        );
        // 16 kHz 1ch is a no-op.
        let out2 = to_mono_16k(&input[..160], 1, 16000.0);
        assert_eq!(out2.len(), 160);
    }

    #[test]
    fn model_ready_never_panics() {
        let _ = model_ready("en");
        let _ = model_dir("en");
    }

    #[test]
    fn unknown_language_falls_back_to_english() {
        let spec = model_spec("xx");
        assert_eq!(spec.lang, "en");
        // Every registered model must be fetchable (both sources non-empty).
        for m in MODELS {
            assert!(!m.url.is_empty());
            assert!(!m.mirror.is_empty());
            assert!(m.approx_mb.parse::<u32>().is_ok());
        }
    }

    #[test]
    fn english_model_spec_is_registered() {
        let spec = model_spec("en");
        assert_eq!(spec.lang, "en");
        assert_eq!(spec.version, "vosk-model-small-en-us-0.15");
        assert!(spec.url.contains("vosk-model-small-en-us-0.15"));
        assert!(spec.mirror.contains("vosk-model-small-en-us-0.15"));
    }
}
