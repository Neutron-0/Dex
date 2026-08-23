//! Main eframe application — hosts the transparent pet window, state machine,
//! animation, interaction handling, companion chat/settings windows, and the
//! system tray.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use eframe::egui;

use crate::hotkey::HotkeyKind;
use crate::pet::{
    animation::PetAnimation,
    renderer::{draw_pet, PetPalette, PetRenderView},
    state_machine::PetStateMachine,
    states::{EventSource, PetState},
};
use crate::settings::load_settings;
use crate::tray::{Tray, TrayAction};
use crate::ui::{MenuAction, Shared, UiShared};
use crate::voice::VoiceEngine;

/// Margin (logical points) between the pet and its window edge, so the bob
/// animation never clips. The pet window sizes to `pet_size + 2 * margin`.
pub const PET_WINDOW_MARGIN: f32 = 22.0;

/// Root application state.
pub struct DexPetApp {
    palette: PetPalette,
    anim: PetAnimation,
    state_machine: PetStateMachine,
    /// Last resolved active state (to detect changes).
    last_state: PetState,
    /// Shared state bridging the pet window and companion windows.
    shared: Shared,
    /// System tray (optional — creation can fail).
    tray: Option<Tray>,
    /// Last frame's open flags — used to force-close companion viewports.
    last_chat_open: bool,
    last_settings_open: bool,
    /// Right-click menu on the pet (None = hidden) + its last drawn bounds.
    pet_menu: Option<egui::Pos2>,
    pet_menu_rect: Option<egui::Rect>,
    /// Whether the context-menu viewport was open last frame (force-close sync).
    last_menu_open: bool,
    /// Last pet-window size applied (drives resizing to the pet-size setting).
    applied_pet_size: Option<f32>,
    /// Global hotkey manager (chat toggle + push-to-talk).
    hotkey: Option<crate::hotkey::Hotkey>,
    /// Voice engine (mic → offline speech-to-text) for spoken commands.
    voice: VoiceEngine,
    /// When speech was last heard (partial or level) — drives silence auto-stop.
    last_voice_speech: std::time::Instant,
    /// Petting and stroke interaction detector.
    petting: crate::pet::physics::PettingDetector,
    /// Drag inertia and landing physics.
    physics: crate::pet::physics::PetPhysics,
    /// Autonomous roaming engine.
    roamer: crate::pet::roam::RoamEngine,
    /// Lazy-loaded Cyber Cat animated sprite theme.
    cybercat_theme: Option<crate::pet::theme::SpriteTheme>,
    /// Proactive companion engine (break reminders, battery alerts, Pomodoro).
    proactive: crate::proactive::ProactiveEngine,
    /// Dictation & Voice Typing engine (Halfvoice + Wispr Flow).
    dictation: crate::dictation::engine::DictationEngine,
    /// Timestamps for periodic background watchdog checks.
    last_proactive_check: std::time::Instant,
    last_context_check: std::time::Instant,
    /// Global application start time.
    start_time: std::time::Instant,
}

impl DexPetApp {
    pub fn new(tray: Option<Tray>) -> Self {
        let mut state_machine = PetStateMachine::new();
        // Start in idle.
        state_machine.push(PetState::Idle, EventSource::System);
        let last_state = PetState::Idle;
        let mut anim = PetAnimation::new(PetState::Idle);
        anim.on_state_changed(last_state);

        let settings = load_settings();
        // Honor the auto-start preference at launch (idempotent).
        let _ = crate::os::set_auto_start(settings.auto_start);

        // Register the saved global hotkeys (chat toggle + push-to-talk).
        let mut hotkey = crate::hotkey::Hotkey::new();
        if let Some(hk) = &mut hotkey {
            let _ = hk.register(&settings.hotkey, HotkeyKind::ToggleChat);
            let _ = hk.register(&settings.voice_hotkey, HotkeyKind::PushToTalk);
        }
        // Preload the voice model in the background (first toggle is instant).
        let mut voice = VoiceEngine::default();
        voice.set_language(&settings.voice_language);
        voice.warm_async();

        let shared: Shared = Arc::new(Mutex::new(UiShared {
            draft: settings.clone(),
            settings,
            ..Default::default()
        }));
        // Restore the chat transcript from the previous session (P1-3).
        let (history, trimmed) = crate::ui::chat::load_history();
        {
            let mut s = shared.lock().unwrap();
            *s.chat.messages.write().unwrap() = history;
            s.chat.trimmed = trimmed;
        }
        // First-run hint: make the missing model discoverable instead of letting
        // the first push-to-talk fail with zero explanation.
        if !crate::voice::model_ready(&shared.lock().unwrap().settings.voice_language) {
            let spec = crate::voice::model_spec(&shared.lock().unwrap().settings.voice_language);
            shared.lock().unwrap().voice_status = format!(
                "{} voice model not installed — press the Mic button in Chat to download it (≈{} MB, one-time)",
                spec.label, spec.approx_mb
            );
        }

        Self {
            palette: PetPalette::default(),
            anim,
            state_machine,
            last_state,
            shared,
            tray,
            last_chat_open: false,
            last_settings_open: false,
            pet_menu: None,
            pet_menu_rect: None,
            last_menu_open: false,
            applied_pet_size: None,
            hotkey,
            voice,
            last_voice_speech: std::time::Instant::now(),
            petting: crate::pet::physics::PettingDetector::default(),
            physics: crate::pet::physics::PetPhysics::default(),
            roamer: crate::pet::roam::RoamEngine::default(),
            cybercat_theme: None,
            proactive: crate::proactive::ProactiveEngine::default(),
            dictation: crate::dictation::engine::DictationEngine::default(),
            last_proactive_check: std::time::Instant::now(),
            last_context_check: std::time::Instant::now(),
            start_time: std::time::Instant::now(),
        }
    }

    /// Start/stop voice listening; surface errors loudly (chat + pet + voice).
    fn toggle_voice(&mut self) {
        if let Err(e) = self.voice.toggle() {
            self.handle_voice_error(e);
        } else {
            // A fresh session — allow the same error to be surfaced again later.
            self.shared.lock().unwrap().voice_last_error.clear();
            self.last_voice_speech = std::time::Instant::now();
        }
    }

    /// Hold-to-talk: hotkey press → start listening (no-op if already on).
    fn start_voice(&mut self) {
        if !self.voice.is_listening() {
            self.toggle_voice();
        }
    }

    /// Hold-to-talk: hotkey release → stop listening (no-op if already off).
    fn stop_voice(&mut self) {
        if self.voice.is_listening() {
            self.voice.stop();
            self.last_voice_speech = std::time::Instant::now();
        }
    }

    /// A voice failure must never be silent: it lands in the chat transcript,
    /// flips the pet into Error, sets the status line, and is spoken aloud. If
    /// the failure is "model missing", kick off the one-time download instead.
    /// Identical repeats (a dying mic can spam the same error) are suppressed
    /// entirely — status line still updates, transcript/TTS/pet don't re-fire.
    fn handle_voice_error(&mut self, err: String) {
        let auto_download = err.contains("model isn't downloaded");
        let mut fresh = false;
        {
            let mut s = self.shared.lock().unwrap();
            s.voice_status = err.clone();
            s.voice_listening = false;
            s.voice_partial.clear();
            if s.voice_last_error != err {
                fresh = true;
                s.voice_last_error = err.clone();
                s.chat.messages.write().unwrap().push(crate::ui::chat::ChatMessage {
                    role: "user",
                    content: "(voice input)".to_string(),
                    provider: None,
                    at: std::time::Instant::now(),
                });
                s.chat.messages.write().unwrap().push(crate::ui::chat::ChatMessage {
                    role: "assistant",
                    content: format!("Error: {err}"),
                    provider: Some("dex".to_string()),
                    at: std::time::Instant::now(),
                });
                crate::ui::chat::trim_transcript(&mut s);
                if auto_download {
                    s.voice_download_request = true;
                }
            }
        }
        if !fresh {
            return;
        }
        self.push_state(PetState::Error);
        let spoken = if auto_download {
            "I'm downloading my voice model — give me a moment.".to_string()
        } else {
            format!("Sorry, {err}")
        };
        let voice = self.shared.lock().unwrap().settings.tts_voice.clone();
        crate::tts::speak_async(spoken, voice);
    }

    /// A transcribed utterance is treated exactly like a typed chat message:
    /// local commands run, everything else goes to the LLM (and replies are
    /// spoken when voice replies are enabled).
    fn handle_spoken(&mut self, text: &str) {
        crate::ui::chat::submit(&self.shared, text.to_string());
    }

    /// Apply a new mood from the state machine, restarting transitions on change.
    fn apply_state(&mut self, state: PetState) {
        if state != self.last_state {
            self.last_state = state;
            self.anim.on_state_changed(state);
        }
    }

    fn push_state(&mut self, state: PetState) {
        self.state_machine.push(state, EventSource::System);
        let current = self.state_machine.current();
        self.apply_state(current);
    }

    /// Drain any one-shot mood request coming from a companion window.
    fn apply_shared_override(&mut self) {
        let override_state = self.shared.lock().unwrap().pet_override.take();
        if let Some(state) = override_state {
            self.push_state(state);
        }
    }

    /// Open the settings window with a fresh draft.
    fn open_settings(&mut self) {
        let mut s = self.shared.lock().unwrap();
        s.open_settings = true;
        s.draft = s.settings.clone();
        s.save_status = None;
    }

    /// Handle an action requested from the system tray.
    fn handle_tray_action(&mut self, ctx: &egui::Context, action: TrayAction) {
        match action {
            TrayAction::OpenChat => {
                self.shared.lock().unwrap().open_chat = true;
            }
            TrayAction::OpenSettings => self.open_settings(),
            TrayAction::Quit => {
                // Closing the root viewport ends `eframe::run_native`.
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }

    /// Force-close companion viewports that stopped being shown. egui 0.31 does
    /// not auto-close deferred viewports, so without this the windows linger
    /// frozen on screen after the close button is pressed.
    fn sync_companion_viewports(
        &mut self,
        ctx: &egui::Context,
        chat_open: bool,
        settings_open: bool,
    ) {
        if self.last_chat_open && !chat_open {  
            ctx.send_viewport_cmd_to(
                egui::ViewportId::from_hash_of("dex_chat"),
                egui::ViewportCommand::Close,
            );
        }
        if self.last_settings_open && !settings_open {
            ctx.send_viewport_cmd_to(
                egui::ViewportId::from_hash_of("dex_settings"),
                egui::ViewportCommand::Close,
            );
        }
        if self.last_menu_open && self.pet_menu.is_none() {
            ctx.send_viewport_cmd_to(
                egui::ViewportId::from_hash_of("dex_menu"),
                egui::ViewportCommand::Close,
            );
        }
        self.last_chat_open = chat_open;
        self.last_settings_open = settings_open;
        self.last_menu_open = self.pet_menu.is_some();
    }

    /// Draw the pet's right-click popup menu (Open Chat / Settings / Quit) in
    /// its own always-on-top child viewport. The pet window is now pet-sized
    /// (too small to host a 164px menu), and a dedicated viewport can never be
    /// clipped the way an in-window `Area` was at screen edges.
    fn pet_menu_ui(&mut self, ctx: &egui::Context) {
        let Some(anchor) = self.pet_menu else {
            self.pet_menu_rect = None;
            return;
        };

        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.pet_menu = None;
            self.pet_menu_rect = None;
            return;
        }

        const MENU_SIZE: egui::Vec2 = egui::vec2(164.0, 132.0);
        // Clamp into the monitor work area (not the tiny pet window) so the
        // menu is never cut off at a screen edge.
        let clamped = crate::ui::clamp_to_work_area(ctx, anchor, MENU_SIZE);
        self.pet_menu_rect = Some(egui::Rect::from_min_size(clamped, MENU_SIZE));

        let shared = self.shared.clone();
        ctx.show_viewport_deferred(
            egui::ViewportId::from_hash_of("dex_menu"),
            egui::ViewportBuilder::default()
                .with_title("Dex Menu")
                .with_inner_size(MENU_SIZE)
                .with_min_inner_size(MENU_SIZE)
                .with_decorations(false)
                .with_transparent(true)
                .with_always_on_top()
                .with_resizable(false)
                .with_taskbar(false)
                .with_position(clamped),
            move |mctx, _class| {
                crate::theme::apply(mctx);

                // Dismiss on Esc, OS close, or focus loss (user clicked away)
                // — but never within the first moments of opening, while the
                // new viewport may still report itself unfocused. Focus is
                // requested only during that birth window: requesting it every
                // frame would re-grab focus after the user clicks away and
                // defeat the focus-loss dismissal.
                let just_opened = match shared.lock().unwrap().menu_open_since {
                    Some(t) => t.elapsed() < std::time::Duration::from_millis(300),
                    None => true,
                };
                if just_opened {
                    mctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
                let focused = mctx.input(|i| i.viewport().focused);
                if mctx
                    .input(|i| i.key_pressed(egui::Key::Escape) || i.viewport().close_requested())
                    || (!just_opened && focused == Some(false))
                {
                    shared.lock().unwrap().menu_dismiss = true;
                    mctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    return;
                }

                egui::CentralPanel::default()
                    .frame(
                        egui::Frame::default()
                            .fill(egui::Color32::from_rgb(0x24, 0x1d, 0x35))
                            .corner_radius(10)
                            .stroke(egui::Stroke::new(
                                1.0_f32,
                                egui::Color32::from_rgb(0x45, 0x3a, 0x63),
                            ))
                            .inner_margin(egui::Margin::symmetric(6, 6)),
                    )
                    .show(mctx, |ui| {
                        let mut picked = None;
                        if crate::icons::menu_row(ui, crate::icons::Icon::Chat, "Open Chat") {
                            picked = Some(MenuAction::OpenChat);
                        }
                        if crate::icons::menu_row(ui, crate::icons::Icon::Settings, "Settings") {
                            picked = Some(MenuAction::OpenSettings);
                        }
                        ui.separator();
                        if crate::icons::menu_row(ui, crate::icons::Icon::Close, "Quit Dex") {
                            picked = Some(MenuAction::Quit);
                        }
                        if let Some(action) = picked {
                            shared.lock().unwrap().menu_action = Some(action);
                            mctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    });
            },
        );

        // Drain dismissal / choice signalled by the menu viewport.
        let mut s = self.shared.lock().unwrap();
        if s.menu_dismiss {
            s.menu_dismiss = false;
            s.menu_open_since = None;
            self.pet_menu = None;
            self.pet_menu_rect = None;
        }
        let action = s.menu_action.take();
        drop(s);

        match action {
            Some(MenuAction::OpenChat) => {
                self.pet_menu = None;
                self.pet_menu_rect = None;
                let mut s = self.shared.lock().unwrap();
                s.menu_open_since = None;
                s.open_chat = true;
            }
            Some(MenuAction::OpenSettings) => {
                self.pet_menu = None;
                self.pet_menu_rect = None;
                self.shared.lock().unwrap().menu_open_since = None;
                self.open_settings();
            }
            Some(MenuAction::Quit) => {
                self.pet_menu = None;
                self.pet_menu_rect = None;
                self.shared.lock().unwrap().menu_open_since = None;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            None => {}
        }
    }

    /// Close the pet menu when the user clicks outside its drawn bounds.
    fn dismiss_pet_menu(&mut self, ctx: &egui::Context) {
        if self.pet_menu.is_none() {
            return;
        }
        let Some(rect) = self.pet_menu_rect else {
            return;
        };
        let Some(pos) = ctx.input(|i| i.pointer.interact_pos()) else {
            return;
        };
        if ctx.input(|i| i.pointer.any_click()) && !rect.contains(pos) {
            self.pet_menu = None;
            self.pet_menu_rect = None;
            self.shared.lock().unwrap().menu_open_since = None;
        }
    }
}



impl eframe::App for DexPetApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        // Fully transparent so the window itself is invisible — the pet
        // "floats" over the desktop instead of sitting in a solid box.
        [0.0, 0.0, 0.0, 0.0] // RGBA, alpha 0
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Repaint adaptively: 60 fps while the pet is visibly active (idle /
        // sleeping / error reuse ≈30 fps — the slow bob is visually identical
        // at 30 fps), so an idle pet no longer burns a constant 60 fps on a
        // transparent layered window.
        let repaint_ms = match self.state_machine.current() {
            PetState::Idle | PetState::Sleeping | PetState::Error => 33,
            _ => 16, // Speaking / Listening / Thinking / Happy
        };
        ctx.request_repaint_after(Duration::from_millis(repaint_ms));

        // Pick up a finished background voice-model load (if any). A deferred
        // start auto-enters once the model lands; a missing model surfaces as
        // an error here (which also kicks off the one-time download).
        if let Some(err) = self.voice.poll_model() {
            self.handle_voice_error(err);
        }

        // Apply any mood change requested by a companion window.
        self.apply_shared_override();

        // System tray: actions + live active/inactive indicator.
        if let Some(tray) = &mut self.tray {
            if let Some(action) = tray.poll() {
                self.handle_tray_action(ctx, action);
            }
        }

        // Global hotkey: re-register on request; dispatch presses.
        {
            let mut s = self.shared.lock().unwrap();
            if let Some(_spec) = s.hotkey_request.take() {
                if let Some(hk) = &mut self.hotkey {
                    let chat = hk.register(&s.settings.hotkey, HotkeyKind::ToggleChat);
                    let voice = hk.register(&s.settings.voice_hotkey, HotkeyKind::PushToTalk);
                    let is_err = |msg: &str| msg.starts_with("Error") || msg.starts_with("Could not");
                    if is_err(&chat) || is_err(&voice) {
                        s.save_status = Some(format!("{chat} {voice}"));
                    }
                    // A failed voice-hotkey registration must not hide in
                    // Settings only — mirror it into the voice status line.
                    if is_err(&voice) {
                        s.voice_status = voice;
                    }
                }
                // Voice language may have changed on save — reload the model
                // so the next push-to-talk uses the newly selected language.
                let lang = s.settings.voice_language.clone();
                drop(s);
                self.voice.set_language(&lang);
                self.voice.warm_async();
            }
        }
        if let Some(hk) = &self.hotkey {
            if let Some((kind, state)) = hk.poll() {
                use global_hotkey::HotKeyState;
                match kind {
                    HotkeyKind::ToggleChat => {
                        if state == HotKeyState::Pressed {
                            let mut s = self.shared.lock().unwrap();
                            s.open_chat = !s.open_chat;
                        }
                    }
                    HotkeyKind::PushToTalk => {
                        match state {
                            HotKeyState::Pressed => {
                                self.dictation.start_listening();
                                self.push_state(PetState::Thinking);
                            }
                            HotKeyState::Released => {
                                let settings = self.shared.lock().unwrap().settings.clone();
                                self.dictation.finish_listening(settings);
                                self.push_state(PetState::Thinking);
                            }
                        }
                    }
                }
            }
        }

        // ── Poll Dictation Engine State ──
        if let Some(dstate) = self.dictation.poll_state() {
            match dstate {
                crate::dictation::DictationState::Listening => {
                    self.push_state(PetState::Thinking);
                }
                crate::dictation::DictationState::Transcribing | crate::dictation::DictationState::Formatting => {
                    self.push_state(PetState::Thinking);
                }
                crate::dictation::DictationState::Injecting => {
                    self.push_state(PetState::Working);
                }
                crate::dictation::DictationState::Success(text) => {
                    self.push_state(PetState::Happy);
                    crate::audio::play_sound_async(crate::audio::SoundEffect::ActionSuccess);
                    let stream_text = self.shared.lock().unwrap().chat.stream_text.clone();
                    if let Ok(mut st) = stream_text.write() {
                        *st = text;
                    };
                }
                crate::dictation::DictationState::Error(err) => {
                    self.push_state(PetState::Error);
                    crate::audio::play_sound_async(crate::audio::SoundEffect::ActionError);
                    crate::log::log(&format!("Dictation error: {err}"));
                }
                crate::dictation::DictationState::Idle => {}
            }
        }

        // Tick animation and re-resolve active state.
        self.anim.tick();
        let active = self.state_machine.current();
        self.apply_state(active);

        // Current pet size + window opacity from settings. Opacity is applied
        // in the renderer (per-pixel alpha), not via Win32 — the pet window's
        // transparency must never be broken (SetLayeredWindowAttributes would
        // blank a per-pixel-alpha window).
        let (pet_size, pet_skin, roam_enabled, opacity, break_mins) = {
            let s = self.shared.lock().unwrap();
            (
                s.settings.pet_size,
                s.settings.pet_skin.clone(),
                s.settings.roam_enabled,
                s.settings.window_opacity.clamp(0.3, 1.0),
                s.settings.break_reminder_minutes,
            )
        };
        self.roamer.enabled = roam_enabled;

        // ── Proactive companion watchdog (every 2s) ──
        if self.last_proactive_check.elapsed() >= std::time::Duration::from_secs(2) {
            self.last_proactive_check = std::time::Instant::now();
            if let Some(alert) = self.proactive.tick(break_mins) {
                let alert_msg = match alert {
                    crate::proactive::ProactiveAlert::BreakReminder(m) => m,
                    crate::proactive::ProactiveAlert::BatteryLow(m) => m,
                    crate::proactive::ProactiveAlert::PomodoroComplete(m) => m,
                };
                {
                    let mut s = self.shared.lock().unwrap();
                    *s.chat.stream_text.write().unwrap() = alert_msg;
                    s.open_bubble = true;
                }
                self.push_state(PetState::Happy);
                crate::audio::play_sound_async(crate::audio::SoundEffect::ActionSuccess);
                ctx.request_repaint();
            }
        }

        // ── Contextual application awareness (every 4s when idle) ──
        if active == PetState::Idle && self.last_context_check.elapsed() >= std::time::Duration::from_secs(4) {
            self.last_context_check = std::time::Instant::now();
            let title = crate::context::get_foreground_window_title();
            if let Some(mood) = crate::context::suggest_mood_for_title(&title) {
                self.push_state(mood);
            }
        }

        // ── Autonomous desktop roaming tick ──
        let work_area = ctx.screen_rect();
        if let Some(pos) = ctx.input(|i| i.viewport().outer_rect.map(|r| r.min)) {
            let (new_pos, roam_state) = self.roamer.tick(pos, work_area, pet_size);
            if let Some(np) = new_pos {
                ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(np));
            }
            if let Some(st) = roam_state {
                self.apply_state(st);
            }
        }

        // ── Root (pet) window ──
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(egui::Color32::TRANSPARENT))
            .show(ctx, |ui| {
                let size = ui.available_size();
                let center = egui::pos2(size.x * 0.5, size.y * 0.5);
                let desired_scale = pet_size / 72.0;
                let max_scale = ((size.x.min(size.y) - 16.0) / 72.0).max(0.1);
                let scale = desired_scale.min(max_scale);

                let response = ui.interact(
                    ui.max_rect(),
                    ui.id().with("pet_drag"),
                    egui::Sense::click_and_drag(),
                );

                // ── Draw pet (Cyber Cat animated sprites vs Null Wisp procedural) ──
                if pet_skin == "cybercat" {
                    if self.cybercat_theme.is_none() {
                        if let Ok(theme) = crate::pet::theme::SpriteTheme::load_cybercat(ctx) {
                            self.cybercat_theme = Some(theme);
                        }
                    }

                    if let Some(theme) = &self.cybercat_theme {
                        let elapsed = self.start_time.elapsed();
                        if let Some(tex) = theme.get_texture(active, elapsed) {
                            let tex_size = tex.size_vec2();
                            let aspect = tex_size.x / tex_size.y.max(1.0);
                            let draw_h = pet_size.min(size.y - 8.0);
                            let draw_w = draw_h * aspect;
                            let pet_rect = egui::Rect::from_center_size(center, egui::vec2(draw_w, draw_h));
                            ui.put(pet_rect, egui::Image::new(tex).fit_to_exact_size(egui::vec2(draw_w, draw_h)));
                        }
                    }
                } else {
                    let mut painter = ui.painter().clone();
                    painter.set_opacity(opacity);
                    draw_pet(
                        &painter,
                        PetRenderView {
                            center: center + egui::vec2(0.0, self.anim.bob_offset() * 0.3),
                            scale,
                        },
                        &self.anim,
                        &self.palette,
                    );
                }

                // ── Interactions & Petting ──
                if response.clicked() {
                    self.roamer.touch();
                    match self.petting.record_click() {
                        crate::pet::physics::PettingReaction::Happy => {
                            self.push_state(PetState::Happy);
                            crate::audio::play_sound_async(crate::audio::SoundEffect::ActionSuccess);
                        }
                        crate::pet::physics::PettingReaction::Annoyed => {
                            self.push_state(PetState::Annoyed);
                            crate::audio::play_sound_async(crate::audio::SoundEffect::ActionError);
                        }
                        crate::pet::physics::PettingReaction::None => {
                            {
                                let mut s = self.shared.lock().unwrap();
                                s.open_bubble = !s.open_bubble;
                            }
                            self.push_state(PetState::Happy);
                        }
                    }
                }
                if response.secondary_clicked() {
                    // Right-click: popup menu (chat / settings / quit).
                    self.pet_menu = ctx.input(|i| i.pointer.interact_pos());
                    self.pet_menu = self
                        .pet_menu
                        .or_else(|| ctx.input(|i| i.pointer.latest_pos()));
                    if self.pet_menu.is_some() {
                        self.shared.lock().unwrap().menu_open_since =
                            Some(std::time::Instant::now());
                    }
                }

                // ── Drag to move the window ──
                if response.drag_started() {
                    self.roamer.touch();
                    self.push_state(PetState::Dragging);
                    ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                }
            });

        // Anchored thought & speech balloon
        crate::ui::bubble::show(ctx, self.shared.clone(), ctx.screen_rect(), ctx.pixels_per_point());

        // Pet right-click popup menu (drawn above the pet window).
        self.dismiss_pet_menu(ctx);
        self.pet_menu_ui(ctx);

        // ── Companion windows (shown only while flagged open) ──
        let (chat_open, settings_open) = {
            let s = self.shared.lock().unwrap();
            (s.open_chat, s.open_settings)
        };

        {
            // Stash the pet window rect + DPI so companion windows can open
            // next to the pet; reset the "positioned once" flags on close.
            let mut s = self.shared.lock().unwrap();
            s.pet_rect = ctx.screen_rect();
            s.pet_ppp = ctx.pixels_per_point();
            if !chat_open {
                s.chat_positioned = false;
            }
            if !settings_open {
                s.settings_positioned = false;
            }
        }

        // Force-close viewports that stopped being shown (see sync fn docs).
        self.sync_companion_viewports(ctx, chat_open, settings_open);

        // Tray indicator: brightens while Dex is actively engaged (chat open,
        // an AI turn in flight, or listening).
        if let Some(tray) = &mut self.tray {
            let engaged = {
                let s = self.shared.lock().unwrap();
                chat_open || s.chat.loading || s.voice_listening
            };
            tray.sync(engaged, None);
        }

        // ── Voice: request drains, transcript drain, pet mood mirror. ──
        let mut voice_toggle = false;
        let mut voice_download = false;
        {
            let mut s = self.shared.lock().unwrap();
            if s.voice_toggle_request {
                s.voice_toggle_request = false;
                s.voice_partial.clear();
                voice_toggle = true;
            }
            if s.voice_download_request {
                s.voice_download_request = false;
                s.voice_download_progress = Some(0.0);
                s.voice_status = "Downloading voice model…".to_string();
                voice_download = true;
            }
            if s.quit_request {
                s.quit_request = false;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
        if voice_toggle {
            self.toggle_voice();
        }
        if voice_download {
            let shared = self.shared.clone();
            let lang = {
                let mut s = shared.lock().unwrap();
                s.voice_download_language
                    .take()
                    .unwrap_or_else(|| s.settings.voice_language.clone())
            };
            tokio::spawn(async move {
                let outcome = crate::voice::download_model(&lang, {
                    let shared = shared.clone();
                    move |p| {
                        shared.lock().unwrap().voice_download_progress = Some(p);
                    }
                })
                .await;
                let mut st = shared.lock().unwrap();
                st.voice_download_progress = None;
                // Download complete (success or failure): a stale dedupe marker
                // must not swallow the next mic attempt's real outcome.
                st.voice_last_error.clear();
                st.voice_status = match outcome {
                    Ok(()) => "Voice model downloaded — press the Mic button to start listening".to_string(),
                    Err(e) => format!("Error: {e}"),
                };
            });
        }

        // Fatal capture error (no mic, stream died…) → surface + auto-recover.
        if let Some(err) = self.voice.poll_error() {
            self.handle_voice_error(err);
        }

        // Finished utterance → run it like a typed command and auto-stop listening.
        if let Some(text) = self.voice.poll_text() {
            let text = text.trim().to_string();
            if !text.is_empty() {
                self.shared.lock().unwrap().voice_partial.clear();
                self.handle_spoken(&text);
                let hold = self.shared.lock().unwrap().settings.voice_hold_to_talk;
                if !hold {
                    self.stop_voice();
                }
            }
        }
        if let Some(partial) = self.voice.poll_partial() {
            self.shared.lock().unwrap().voice_partial = partial;
        }
        // Mirror listening to the UI and drive the pet's Listening mood.
        let listening = self.voice.is_listening();
        let listening_changed = {
            let mut s = self.shared.lock().unwrap();
            let changed = s.voice_listening != listening;
            s.voice_listening = listening;
            if !listening {
                s.voice_partial.clear();
            }
            changed
        };
        if listening_changed {
            if listening {
                self.push_state(PetState::Listening);
            } else {
                self.state_machine.clear();
                self.push_state(PetState::Idle);
            }
        }

        // Silence auto-stop: ~4s with no speech while listening ends the
        // session so Dex isn't left "eavesdropping" indefinitely.
        let auto_stop = {
            let s = self.shared.lock().unwrap();
            s.settings.voice_auto_stop
        };
        if listening && auto_stop && self.last_voice_speech.elapsed() >= Duration::from_secs(4) {
            self.stop_voice();
        }

        // Live mic level → shared state (chat chip meter); 0 when idle.
        if listening {
            if let Some(level) = self.voice.poll_level() {
                self.shared.lock().unwrap().voice_level = level;
                if level > 0.01 {
                    self.last_voice_speech = std::time::Instant::now();
                }
            }
        } else {
            self.shared.lock().unwrap().voice_level = 0.0;
        }

        if chat_open {
            crate::ui::chat::show(ctx, self.shared.clone());
        }
        if settings_open {
            crate::ui::settings::show(ctx, self.shared.clone());
        }
    }
}
