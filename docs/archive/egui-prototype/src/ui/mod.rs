//! Companion windows (chat + settings) for the pet, rendered as egui
//! child viewports (separate native windows) of the root transparent pet window.

pub mod approval;
pub mod bubble;
pub mod chat;
pub mod settings;

use std::sync::{Arc, Mutex};

use crate::pet::states::PetState;
use crate::settings::AppSettings;

/// Shared cross-window state. Deferred child viewports run their UI on their own
/// repaint cycles via `Fn(&Context) + Send + Sync` callbacks, so all mutable state
/// they need travels through this `Arc<Mutex<..>>`.
/// Action chosen from the pet's right-click context menu (rendered in its own
/// child viewport); drained by the app each frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuAction {
    OpenChat,
    OpenSettings,
    Quit,
}

pub struct UiShared {
    /// Whether the chat window should be visible.
    pub open_chat: bool,
    /// Whether the anchored thought/speech bubble should be visible.
    pub open_bubble: bool,
    /// Whether the settings window should be visible.
    pub open_settings: bool,
    /// Pet window rect (logical points), stashed by the app each frame so
    /// companion windows can open next to the pet instead of wherever the OS
    /// dumps new windows (top-left).
    pub pet_rect: egui::Rect,
    /// Pet window's DPI scale — companion windows convert pet-relative
    /// coordinates through it so multi-monitor mixed-DPI setups stay correct.
    pub pet_ppp: f32,
    /// Whether the chat window has been positioned for this open (avoids
    /// re-snapping it every frame while the user drags it).
    pub chat_positioned: bool,
    /// Same, for the settings window.
    pub settings_positioned: bool,
    /// Cached native window handles for the companion windows — resolved once
    /// per open instead of via `find_window` every frame.
    pub chat_hwnd: Option<isize>,
    pub settings_hwnd: Option<isize>,
    /// Last opacity applied to each window's HWND (applied only on change).
    pub chat_opacity_applied: Option<f32>,
    pub settings_opacity_applied: Option<f32>,
    /// Action picked in the pet context menu (drained by the app).
    pub menu_action: Option<MenuAction>,
    /// Set by the menu viewport when it should close (Esc / focus loss / close).
    pub menu_dismiss: bool,
    /// When the context menu was opened — grace period before focus-loss
    /// dismissal kicks in (the viewport can briefly report unfocused at birth).
    pub menu_open_since: Option<std::time::Instant>,
    /// Chat transcript + input state.
    pub chat: chat::ChatState,
    /// Active tab in the settings sidebar navigation.
    pub settings_tab: settings::SettingsTab,
    /// Editable settings draft (unedited copy of `settings` while open).
    pub draft: AppSettings,
    /// Whether the API-key field shows plaintext (persists across repaints).
    pub show_key: bool,
    /// Persisted settings (the last-saved snapshot).
    pub settings: AppSettings,
    /// One-shot mood request from a companion window → applied by the pet app.
    pub pet_override: Option<PetState>,
    /// Model list fetched from the provider's API (populated by Settings).
    pub models_cache: Arc<Vec<String>>,
    /// Provider id the cached model list belongs to.
    pub models_provider: String,
    /// Provider we last *attempted* to fetch models for (guards auto-refetch).
    pub models_attempted: String,
    /// Status line for the model fetch ("N models" or a friendly error).
    pub models_status: Option<String>,
    /// Whether a model fetch is currently in flight (prevents duplicate spawns).
    pub models_loading: bool,
    /// Result of the last settings save ("Saved" / error), shown in Settings.
    pub save_status: Option<String>,
    /// Hotkey spec to (re)register — set by Settings, drained by the app.
    pub hotkey_request: Option<String>,
    /// Whether the voice engine is currently listening (UI mirror).
    pub voice_listening: bool,
    /// Live partial transcript while listening (chat header indicator).
    pub voice_partial: String,
    /// Live mic level 0..=1 while listening (chat level meter).
    pub voice_level: f32,
    /// Set by the chat Mic button / Settings test — drained by the app to
    /// toggle the voice engine.
    pub voice_toggle_request: bool,
    /// Set by Settings — drained by the app to spawn the model download.
    pub voice_download_request: bool,
    /// Language override for the next download (None = use saved settings).
    pub voice_download_language: Option<String>,
    /// 0..=1 download progress (None = not downloading).
    pub voice_download_progress: Option<f32>,
    /// Human-readable voice status line (model state / last error).
    pub voice_status: String,
    /// Last error surfaced into the transcript — identical repeats (a dying
    /// mic stream can spam the same error) are suppressed.
    pub voice_last_error: String,
    /// Set when Dex should quit (command engine) — drained by the app.
    pub quit_request: bool,
}

impl Default for UiShared {
    fn default() -> Self {
        let settings = AppSettings::default();
        Self {
            open_chat: false,
            open_bubble: false,
            open_settings: false,
            pet_rect: egui::Rect::ZERO,
            pet_ppp: 1.0,
            chat_positioned: false,
            settings_positioned: false,
            chat_hwnd: None,
            settings_hwnd: None,
            chat_opacity_applied: None,
            settings_opacity_applied: None,
            menu_action: None,
            menu_dismiss: false,
            menu_open_since: None,
            chat: chat::ChatState::default(),
            settings_tab: settings::SettingsTab::default(),
            draft: settings.clone(),
            show_key: false,
            settings,
            pet_override: None,
            models_cache: Arc::new(Vec::new()),
            models_provider: String::new(),
            models_attempted: String::new(),
            models_status: None,
            models_loading: false,
            save_status: None,
            hotkey_request: None,
            voice_listening: false,
            voice_partial: String::new(),
            voice_level: 0.0,
            voice_toggle_request: false,
            voice_download_request: false,
            voice_download_language: None,
            voice_download_progress: None,
            voice_status: String::new(),
            voice_last_error: String::new(),
            quit_request: false,
        }
    }
}

pub type Shared = Arc<Mutex<UiShared>>;

/// Linear interpolation between two colors.
pub fn lerp_color(a: egui::Color32, b: egui::Color32, t: f32) -> egui::Color32 {
    egui::Color32::from_rgb(
        (a.r() as f32 + (b.r() as f32 - a.r() as f32) * t) as u8,
        (a.g() as f32 + (b.g() as f32 - a.g() as f32) * t) as u8,
        (a.b() as f32 + (b.b() as f32 - a.b() as f32) * t) as u8,
    )
}

/// Append an assistant reply (command result or spoken line) to the transcript
/// and nudge the pet into Speaking. If voice replies are enabled, say it aloud.
pub fn push_assistant_reply(shared: &Shared, text: String, provider: &str) {
    let speak_text = text.clone();
    let speak = {
        let mut s = shared.lock().unwrap();
        let speak = s.settings.voice_replies && s.settings.voice_enabled;
        s.chat.messages.write().unwrap().push(chat::ChatMessage {
            role: "assistant",
            content: text,
            provider: Some(provider.to_string()),
            at: std::time::Instant::now(),
        });
        chat::trim_transcript(&mut s);
        s.pet_override = Some(crate::pet::states::PetState::Speaking);
        speak
    };
    if speak {
        let voice = shared.lock().unwrap().settings.tts_voice.clone();
        crate::tts::speak_async(speak_text, voice);
    }
}

/// Apply a command-engine effect to shared state (chat transcript, windows,
/// pet mood, quit). Caller is responsible for having recorded the user message.
pub fn apply_effect(shared: &Shared, effect: crate::command::Effect) {
    match effect {
        crate::command::Effect::Reply(text) => push_assistant_reply(shared, text, "dex"),
        crate::command::Effect::OpenChat => {
            let mut s = shared.lock().unwrap();
            s.open_chat = true;
            s.pet_override = Some(crate::pet::states::PetState::Happy);
        }
        crate::command::Effect::OpenSettings => {
            shared.lock().unwrap().open_settings = true;
        }
        crate::command::Effect::Sleep => {
            shared.lock().unwrap().pet_override = Some(crate::pet::states::PetState::Sleeping);
        }
        crate::command::Effect::Wake => {
            shared.lock().unwrap().pet_override = Some(crate::pet::states::PetState::Happy);
        }
        crate::command::Effect::Quit => {
            shared.lock().unwrap().quit_request = true;
        }
        crate::command::Effect::Passthrough => {}
    }
}

/// Clamp a desired window position (logical points) into the monitor work
/// area containing `desired`, so companion windows never open half off-screen.
pub fn clamp_to_work_area(
    ctx: &egui::Context,
    desired: egui::Pos2,
    size: egui::Vec2,
) -> egui::Pos2 {
    let ppp = ctx.pixels_per_point();
    let (wl, wt, ww, wh) = crate::os::monitor_work_area_px(desired.x, desired.y);
    if ww <= 0 || wh <= 0 || ppp <= 0.0 {
        return desired;
    }
    let (left, top) = (wl as f32 / ppp, wt as f32 / ppp);
    let (right, bottom) = ((wl + ww) as f32 / ppp, (wt + wh) as f32 / ppp);
    egui::pos2(
        desired.x.clamp(left, (right - size.x).max(left)),
        desired.y.clamp(top, (bottom - size.y).max(top)),
    )
}

/// Paint a vertical color gradient across `rect` by stacking horizontal strips.
/// egui 0.31 predates native `Fill::LinearGradient`, so this emulates it.
pub fn gradient_bg(
    painter: &egui::Painter,
    rect: egui::Rect,
    top: egui::Color32,
    bottom: egui::Color32,
) {
    const STRIPS: i32 = 24;
    for i in 0..STRIPS {
        let t0 = i as f32 / STRIPS as f32;
        let t1 = (i + 1) as f32 / STRIPS as f32;
        let color = lerp_color(top, bottom, (t0 + t1) * 0.5);
        let strip = egui::Rect::from_min_max(
            egui::pos2(rect.left(), rect.top() + rect.height() * t0),
            egui::pos2(rect.right(), rect.top() + rect.height() * t1),
        );
        painter.rect_filled(strip, 0.0, color);
    }
}
