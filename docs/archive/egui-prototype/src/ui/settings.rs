//! Settings companion window — a modern 2-column tabbed sidebar interface.
//!
//! Layout matches the reference desktop companion:
//! - Left column: Tabbed category navigation (AI Providers, Voice & Audio, Capabilities, Workspaces, Appearance, Diagnostics).
//! - Right column: Content panel with styled cards, sliders, toggles, and live diagnostic widgets.
//! - Bottom bar: Cancel and Save buttons with instant status feedback.

use std::sync::Arc;

use eframe::egui;
use egui::{
    Align, CentralPanel, ComboBox, Frame, Margin, RichText, ScrollArea, SidePanel, Slider, Stroke,
    TextEdit, TopBottomPanel, ViewportId,
};

use crate::ai;
use crate::providers;
use crate::settings::save_settings;

/// Tabs available in the settings navigation sidebar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SettingsTab {
    #[default]
    AiProviders,
    VoiceAudio,
    Capabilities,
    Workspaces,
    Appearance,
    Diagnostics,
}

const SETTINGS_SIZE: egui::Vec2 = egui::vec2(580.0, 480.0);

const BG_PANEL: egui::Color32 = egui::Color32::from_rgb(0x16, 0x1a, 0x24);
const BG_HEADER: egui::Color32 = egui::Color32::from_rgb(0x1a, 0x1f, 0x2c);
const BG_SIDEBAR: egui::Color32 = egui::Color32::from_rgb(0x13, 0x16, 0x20);
const BG_CARD: egui::Color32 = egui::Color32::from_rgb(0x1d, 0x22, 0x30);
const BG_INPUT: egui::Color32 = egui::Color32::from_rgb(0x12, 0x15, 0x1e);
const ACCENT: egui::Color32 = egui::Color32::from_rgb(0x6a, 0x70, 0xe5);
const BORDER_MAIN: egui::Color32 = egui::Color32::from_rgba_premultiplied(255, 255, 255, 20);
const TEXT_MUTED: egui::Color32 = egui::Color32::from_rgb(0x94, 0x9e, 0xb4);
const SUCCESS_GREEN: egui::Color32 = egui::Color32::from_rgb(0x34, 0xd3, 0x99);

fn builder() -> egui::ViewportBuilder {
    egui::ViewportBuilder::default()
        .with_title("Dex Settings")
        .with_inner_size(SETTINGS_SIZE)
        .with_min_inner_size([500.0, 420.0])
        .with_decorations(false)
        .with_always_on_top()
        .with_resizable(true)
        .with_taskbar(false)
}

/// Call once per frame from the root app when the settings window is open.
pub fn show(ctx: &egui::Context, shared: super::Shared) {
    ctx.show_viewport_deferred(
        ViewportId::from_hash_of("dex_settings"),
        builder(),
        move |ctx, _class| {
            crate::theme::apply(ctx);

            // Initial positioning next to the pet
            let (needs_position, pet_rect, pet_ppp) = {
                let s = shared.lock().unwrap();
                (s.open_settings && !s.settings_positioned, s.pet_rect, s.pet_ppp)
            };
            if needs_position && pet_rect.width() > 0.0 && pet_rect.height() > 0.0 {
                let ppp = ctx.pixels_per_point();
                let ratio = if ppp > 0.0 { pet_ppp / ppp } else { 1.0 };
                let desired = egui::pos2(
                    (pet_rect.left() - 8.0 - SETTINGS_SIZE.x) * ratio,
                    (pet_rect.center().y - SETTINGS_SIZE.y * 0.5) * ratio,
                );
                let pos = super::clamp_to_work_area(ctx, desired, SETTINGS_SIZE);
                ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(pos));
                shared.lock().unwrap().settings_positioned = true;
            }

            if ctx.input(|i| i.viewport().close_requested()) || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                close_window(ctx, &shared);
                return;
            }

            // Trigger background model list fetch if provider changed
            maybe_fetch_models(&shared);

            // ── Top Header ──
            TopBottomPanel::top("settings_header")
                .frame(
                    Frame::default()
                        .fill(BG_HEADER)
                        .stroke(Stroke::new(1.0_f32, BORDER_MAIN))
                        .inner_margin(Margin::symmetric(14, 10)),
                )
                .show(ctx, |ui| {
                    let drag = ui.interact(
                        ui.max_rect(),
                        ui.id().with("settings_header_drag"),
                        egui::Sense::click_and_drag(),
                    );
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Settings").strong().size(14.5).color(egui::Color32::WHITE));
                        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                            if crate::icons::icon_button(ui, crate::icons::Icon::Close, 22.0, "Close") {
                                close_window(ctx, &shared);
                            }
                        });
                    });
                    if drag.drag_started() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                    }
                });

            // ── Bottom Action Footer ──
            TopBottomPanel::bottom("settings_footer")
                .frame(
                    Frame::default()
                        .fill(BG_HEADER)
                        .stroke(Stroke::new(1.0_f32, BORDER_MAIN))
                        .inner_margin(Margin::symmetric(14, 10)),
                )
                .show(ctx, |ui| {
                    footer_row(ui, ctx, &shared);
                });

            // ── Left Navigation Sidebar ──
            SidePanel::left("settings_nav")
                .exact_width(140.0)
                .resizable(false)
                .frame(
                    Frame::default()
                        .fill(BG_SIDEBAR)
                        .stroke(Stroke::new(1.0_f32, BORDER_MAIN))
                        .inner_margin(Margin::symmetric(8, 12)),
                )
                .show(ctx, |ui| {
                    sidebar_nav(ui, &shared);
                });

            // ── Right Main Content ──
            CentralPanel::default()
                .frame(Frame::default().fill(BG_PANEL).inner_margin(14.0))
                .show(ctx, |ui| {
                    ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            let tab = shared.lock().unwrap().settings_tab;
                            match tab {
                                SettingsTab::AiProviders => tab_ai_providers(ui, &shared),
                                SettingsTab::VoiceAudio => tab_voice_audio(ui, &shared),
                                SettingsTab::Capabilities => tab_capabilities(ui, &shared),
                                SettingsTab::Workspaces => tab_workspaces(ui, &shared),
                                SettingsTab::Appearance => tab_appearance(ui, &shared),
                                SettingsTab::Diagnostics => tab_diagnostics(ui),
                            }
                        });
                });
        },
    );
}

fn close_window(ctx: &egui::Context, shared: &super::Shared) {
    let mut s = shared.lock().unwrap();
    s.open_settings = false;
    s.settings_positioned = false;
    s.draft = s.settings.clone();
    s.save_status = None;
    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
}

fn sidebar_nav(ui: &mut egui::Ui, shared: &super::Shared) {
    let current = shared.lock().unwrap().settings_tab;

    let items = [
        (SettingsTab::AiProviders, "AI Providers"),
        (SettingsTab::VoiceAudio, "Voice & Audio"),
        (SettingsTab::Capabilities, "Capabilities"),
        (SettingsTab::Workspaces, "Workspaces"),
        (SettingsTab::Appearance, "Appearance"),
        (SettingsTab::Diagnostics, "Diagnostics"),
    ];

    ui.vertical(|ui| {
        for (tab, label) in items {
            let active = current == tab;
            let bg = if active { ACCENT } else { egui::Color32::TRANSPARENT };
            let text_color = if active { egui::Color32::WHITE } else { TEXT_MUTED };

            let btn = ui.add(
                egui::Button::new(RichText::new(label).size(12.0).color(text_color))
                    .fill(bg)
                    .corner_radius(8)
                    .min_size(egui::vec2(ui.available_width(), 30.0)),
            );

            if btn.clicked() {
                shared.lock().unwrap().settings_tab = tab;
            }
            ui.add_space(3.0);
        }
    });
}

// ─────────────────────────── Tab: AI Providers ───────────────────────────

fn tab_ai_providers(ui: &mut egui::Ui, shared: &super::Shared) {
    card_container(ui, "AI Provider & Model", |ui| {
        let (mut draft_provider, mut draft_key, mut draft_model, mut draft_base_url, show_key, models_status) = {
            let s = shared.lock().unwrap();
            (
                s.draft.provider.clone(),
                s.draft.api_key.clone(),
                s.draft.model.clone(),
                s.draft.base_url.clone(),
                s.show_key,
                s.models_status.clone(),
            )
        };

        // Provider dropdown
        ui.label(RichText::new("Active Provider").size(11.5).strong().color(egui::Color32::WHITE));
        let prev_provider = draft_provider.clone();
        ComboBox::from_id_salt("provider_select")
            .selected_text(providers::display(&draft_provider))
            .width(ui.available_width())
            .show_ui(ui, |ui| {
                for p in providers::all() {
                    ui.selectable_value(&mut draft_provider, p.id.to_string(), p.name);
                }
            });

        if draft_provider != prev_provider {
            draft_model = providers::default_model(&draft_provider).to_string();
            let mut s = shared.lock().unwrap();
            s.draft.provider = draft_provider.clone();
            s.draft.model = draft_model.clone();
            s.models_cache = Arc::new(Vec::new());
            s.models_provider.clear();
            s.models_attempted.clear();
            s.models_status = None;
        }

        ui.add_space(8.0);

        // API Key input
        ui.label(RichText::new("API Key").size(11.5).strong().color(egui::Color32::WHITE));
        ui.horizontal(|ui| {
            let edit = TextEdit::singleline(&mut draft_key)
                .password(!show_key)
                .margin(Margin::symmetric(8, 6))
                .desired_width(ui.available_width() - 56.0);
            ui.add(edit);

            let key_btn = ui.add(
                egui::Button::new(RichText::new(if show_key { "Hide" } else { "Show" }).size(11.0))
                    .fill(BG_INPUT)
                    .corner_radius(6)
                    .min_size(egui::vec2(50.0, 26.0)),
            );
            if key_btn.clicked() {
                let mut s = shared.lock().unwrap();
                s.show_key = !s.show_key;
            }
        });

        ui.add_space(8.0);

        // Model selector
        ui.label(RichText::new("Model").size(11.5).strong().color(egui::Color32::WHITE));
        let models = {
            let s = shared.lock().unwrap();
            s.models_cache.clone()
        };
        if models.is_empty() {
            ui.add(TextEdit::singleline(&mut draft_model).desired_width(ui.available_width()));
        } else {
            ComboBox::from_id_salt("model_select")
                .selected_text(&draft_model)
                .width(ui.available_width())
                .show_ui(ui, |ui| {
                    for m in models.iter() {
                        ui.selectable_value(&mut draft_model, m.clone(), m);
                    }
                });
        }

        ui.horizontal(|ui| {
            if let Some(status) = models_status {
                ui.label(RichText::new(status).size(10.5).color(TEXT_MUTED));
            }
            ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                if ui.button(RichText::new("Auto-Detect Local Models").size(10.5)).clicked() {
                    let shared_clone = shared.clone();
                    tokio::spawn(async move {
                        let instances = crate::discovery::probe_all_local().await;
                        let mut s = shared_clone.lock().unwrap();
                        if let Some(first) = instances.first() {
                            s.draft.provider = "custom".to_string();
                            s.draft.base_url = first.base_url.to_string();
                            s.draft.model = first.default_model.clone();
                            s.models_cache = Arc::new(first.available_models.clone());
                            s.models_status = Some(format!("Discovered {} with {} model(s)", first.name, first.available_models.len()));
                        } else {
                            s.models_status = Some("No local Ollama or LM Studio running".to_string());
                        }
                    });
                }
            });
        });

        // Custom base URL (shown for custom or local providers)
        if draft_provider == "custom" || draft_provider == "ollama" {
            ui.add_space(8.0);
            ui.label(RichText::new("Base URL / Endpoint").size(11.5).strong().color(egui::Color32::WHITE));
            ui.add(TextEdit::singleline(&mut draft_base_url).desired_width(ui.available_width()));
        }

        // Update shared draft
        {
            let mut s = shared.lock().unwrap();
            s.draft.provider = draft_provider;
            s.draft.api_key = draft_key;
            s.draft.model = draft_model;
            s.draft.base_url = draft_base_url;
        }
    });
}

// ─────────────────────────── Tab: Voice & Audio ───────────────────────────

fn tab_voice_audio(ui: &mut egui::Ui, shared: &super::Shared) {
    card_container(ui, "Speech Recognition (Vosk)", |ui| {
        let (mut voice_enabled, mut voice_lang, mut hold_to_talk, mut auto_stop, progress, status) = {
            let s = shared.lock().unwrap();
            (
                s.draft.voice_enabled,
                s.draft.voice_language.clone(),
                s.draft.voice_hold_to_talk,
                s.draft.voice_auto_stop,
                s.voice_download_progress,
                s.voice_status.clone(),
            )
        };

        ui.checkbox(&mut voice_enabled, "Enable Voice Input");

        if voice_enabled {
            ui.add_space(6.0);
            ui.label(RichText::new("Recognition Language").size(11.5).strong().color(egui::Color32::WHITE));
            ComboBox::from_id_salt("voice_lang_select")
                .selected_text(crate::voice::model_spec(&voice_lang).label)
                .width(ui.available_width())
                .show_ui(ui, |ui| {
                    for spec in crate::voice::MODELS {
                        ui.selectable_value(&mut voice_lang, spec.lang.to_string(), spec.label);
                    }
                });

            ui.add_space(6.0);
            ui.checkbox(&mut hold_to_talk, "Hold hotkey to talk (release to send)");
            ui.checkbox(&mut auto_stop, "Auto-stop on 4s silence");

            if let Some(p) = progress {
                ui.add_space(6.0);
                ui.add(egui::ProgressBar::new(p).text(format!("Downloading model: {:.0}%", p * 100.0)));
            } else if !status.is_empty() {
                ui.add_space(4.0);
                ui.label(RichText::new(status).size(10.5).color(TEXT_MUTED));
            }
        }

        let mut s = shared.lock().unwrap();
        s.draft.voice_enabled = voice_enabled;
        s.draft.voice_language = voice_lang;
        s.draft.voice_hold_to_talk = hold_to_talk;
        s.draft.voice_auto_stop = auto_stop;
    });

    ui.add_space(10.0);

    card_container(ui, "Speech Synthesis (TTS) & Audio", |ui| {
        let (mut voice_replies, mut tts_voice, mut sound_effects) = {
            let s = shared.lock().unwrap();
            (s.draft.voice_replies, s.draft.tts_voice.clone(), s.draft.sound_effects)
        };

        ui.checkbox(&mut voice_replies, "Speak assistant replies (Windows SAPI TTS)");
        if voice_replies {
            ui.add_space(6.0);
            ui.label(RichText::new("TTS Voice").size(11.5).strong().color(egui::Color32::WHITE));
            let voices = crate::tts::list_voices();
            if !voices.is_empty() {
                ComboBox::from_id_salt("tts_voice_select")
                    .selected_text(if tts_voice.is_empty() { "System Default" } else { &tts_voice })
                    .width(ui.available_width())
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut tts_voice, String::new(), "System Default");
                        for v in voices {
                            ui.selectable_value(&mut tts_voice, v.clone(), v);
                        }
                    });
            }
        }

        ui.add_space(6.0);
        ui.checkbox(&mut sound_effects, "Enable procedural audio chimes on voice actions");

        let mut s = shared.lock().unwrap();
        s.draft.voice_replies = voice_replies;
        s.draft.tts_voice = tts_voice;
        s.draft.sound_effects = sound_effects;
    });
}

// ─────────────────────────── Tab: Capabilities ───────────────────────────

fn tab_capabilities(ui: &mut egui::Ui, shared: &super::Shared) {
    card_container(ui, "Assistant Capabilities & Tools", |ui| {
        let (mut vision, mut files, mut web, mut memory, mut system) = {
            let s = shared.lock().unwrap();
            (
                s.draft.vision_enabled,
                s.draft.file_access_enabled,
                s.draft.web_search_enabled,
                s.draft.memory_enabled,
                s.draft.system_control,
            )
        };

        ui.checkbox(&mut vision, "Screen Vision & Desktop Perception");
        ui.label(RichText::new("Allows Dex to take screen captures and describe visible content.").size(10.5).color(TEXT_MUTED));
        ui.add_space(6.0);

        ui.checkbox(&mut files, "Sandboxed File Operations");
        ui.label(RichText::new("Allows reading, writing, and searching files in Desktop, Documents, and Downloads.").size(10.5).color(TEXT_MUTED));
        ui.add_space(6.0);

        ui.checkbox(&mut web, "Live Web Search & Content Fetcher");
        ui.label(RichText::new("Enables live DuckDuckGo searches and web page scraping.").size(10.5).color(TEXT_MUTED));
        ui.add_space(6.0);

        ui.checkbox(&mut memory, "Persistent Long-Term Memory Bank");
        ui.label(RichText::new("Stores user facts and preferences in AppData for recall in future turns.").size(10.5).color(TEXT_MUTED));
        ui.add_space(6.0);

        ui.checkbox(&mut system, "System & Window Control");
        ui.label(RichText::new("Enables window minimization, volume adjustments, and application launching.").size(10.5).color(TEXT_MUTED));

        let mut s = shared.lock().unwrap();
        s.draft.vision_enabled = vision;
        s.draft.file_access_enabled = files;
        s.draft.web_search_enabled = web;
        s.draft.memory_enabled = memory;
        s.draft.system_control = system;
    });
}

// ─────────────────────────── Tab: Workspaces ───────────────────────────

fn tab_workspaces(ui: &mut egui::Ui, shared: &super::Shared) {
    card_container(ui, "Workspace Presets", |ui| {
        ui.label(RichText::new("Activate predefined desktop routines with a single click:").size(11.5).color(TEXT_MUTED));
        ui.add_space(8.0);

        let presets = crate::workspace::default_presets();
        for p in &presets {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new(&p.name).strong().size(12.0).color(egui::Color32::WHITE));
                    ui.label(RichText::new(format!("{} action(s)", p.actions.len())).size(10.5).color(TEXT_MUTED));
                });
                ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                    if ui.button("Activate").clicked() {
                        if let Ok(msg) = crate::workspace::activate_preset(&p.name, &presets) {
                            super::push_assistant_reply(shared, msg, "system");
                        }
                    }
                });
            });
            ui.separator();
        }
    });
}

// ─────────────────────────── Tab: Appearance ───────────────────────────

fn tab_appearance(ui: &mut egui::Ui, shared: &super::Shared) {
    card_container(ui, "Character Skin & Appearance", |ui| {
        let (mut pet_skin, mut pet_size, mut opacity, mut idle_anim, mut roam, mut break_mins, mut chat_hk, mut voice_hk, mut autostart) = {
            let s = shared.lock().unwrap();
            (
                s.draft.pet_skin.clone(),
                s.draft.pet_size,
                s.draft.window_opacity,
                s.draft.idle_animations,
                s.draft.roam_enabled,
                s.draft.break_reminder_minutes,
                s.draft.hotkey.clone(),
                s.draft.voice_hotkey.clone(),
                s.draft.auto_start,
            )
        };

        ui.label(RichText::new("Character Skin").size(11.5).strong().color(egui::Color32::WHITE));
        let skin_label = if pet_skin == "cybercat" {
            "Cyber Cat (Animated Sprites)"
        } else {
            "Null Wisp (Procedural Vector)"
        };
        ComboBox::from_id_salt("pet_skin_select")
            .selected_text(skin_label)
            .width(ui.available_width())
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut pet_skin, "wisp".to_string(), "Null Wisp (Procedural Vector)");
                ui.selectable_value(&mut pet_skin, "cybercat".to_string(), "Cyber Cat (Animated Sprites)");
            });
        ui.add_space(8.0);

        ui.label(RichText::new(format!("Pet Scale: {:.0} px", pet_size)).size(11.5).strong().color(egui::Color32::WHITE));
        ui.add(Slider::new(&mut pet_size, 80.0..=200.0).show_value(false));
        ui.add_space(8.0);

        ui.label(RichText::new(format!("Window Opacity: {:.0}%", opacity * 100.0)).size(11.5).strong().color(egui::Color32::WHITE));
        ui.add(Slider::new(&mut opacity, 0.3..=1.0).show_value(false));
        ui.add_space(8.0);

        ui.checkbox(&mut idle_anim, "Enable Idle Wander & State Animations");
        ui.checkbox(&mut roam, "Autonomous Desktop Roaming along Taskbar");
        ui.checkbox(&mut autostart, "Launch Dex on Windows Startup");
        ui.add_space(8.0);

        ui.label(RichText::new(format!("Break Reminder: {} minutes", break_mins)).size(11.5).strong().color(egui::Color32::WHITE));
        ui.add(Slider::new(&mut break_mins, 15..=120).show_value(false));
        ui.add_space(8.0);

        ui.label(RichText::new("Chat Toggle Hotkey").size(11.5).strong().color(egui::Color32::WHITE));
        ui.add(TextEdit::singleline(&mut chat_hk).desired_width(ui.available_width()));
        ui.add_space(6.0);

        ui.label(RichText::new("Push-to-Talk Hotkey").size(11.5).strong().color(egui::Color32::WHITE));
        ui.add(TextEdit::singleline(&mut voice_hk).desired_width(ui.available_width()));

        let mut s = shared.lock().unwrap();
        s.draft.pet_skin = pet_skin;
        s.draft.pet_size = pet_size;
        s.draft.window_opacity = opacity;
        s.draft.idle_animations = idle_anim;
        s.draft.roam_enabled = roam;
        s.draft.break_reminder_minutes = break_mins;
        s.draft.auto_start = autostart;
        s.draft.hotkey = chat_hk;
        s.draft.voice_hotkey = voice_hk;
    });
}

// ─────────────────────────── Tab: Diagnostics ───────────────────────────

fn tab_diagnostics(ui: &mut egui::Ui) {
    card_container(ui, "Real-Time System Metrics", |ui| {
        let stats = crate::system::get_system_stats();
        ui.label(RichText::new(stats).monospace().size(11.0).color(SUCCESS_GREEN));
    });

    ui.add_space(10.0);

    card_container(ui, "Active Windows", |ui| {
        let wins = crate::system::list_windows();
        if wins.is_empty() {
            ui.label(RichText::new("No active windows found").size(11.0).color(TEXT_MUTED));
        } else {
            for w in wins.iter().take(6) {
                ui.label(RichText::new(format!("• {}", w.title)).size(11.0).color(egui::Color32::from_rgb(0xd0, 0xd8, 0xec)));
            }
        }
    });
}

// ─────────────────────────── Helpers ───────────────────────────

fn card_container(ui: &mut egui::Ui, title: &str, content: impl FnOnce(&mut egui::Ui)) {
    Frame::default()
        .fill(BG_CARD)
        .stroke(Stroke::new(1.0_f32, BORDER_MAIN))
        .corner_radius(10)
        .inner_margin(Margin::symmetric(12, 10))
        .show(ui, |ui| {
            ui.label(RichText::new(title).strong().size(13.0).color(egui::Color32::WHITE));
            ui.add_space(8.0);
            content(ui);
        });
}

fn footer_row(ui: &mut egui::Ui, ctx: &egui::Context, shared: &super::Shared) {
    ui.horizontal(|ui| {
        let status = shared.lock().unwrap().save_status.clone();
        if let Some(msg) = status {
            let color = if msg.starts_with("Error") || msg.starts_with("Could not") {
                egui::Color32::from_rgb(0xf8, 0x71, 0x71)
            } else {
                SUCCESS_GREEN
            };
            ui.label(RichText::new(msg).size(11.5).color(color));
        }

        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
            // Save button
            let save_clicked = ui.add(
                egui::Button::new(RichText::new("Save Changes").size(12.0).strong().color(egui::Color32::WHITE))
                    .fill(ACCENT)
                    .corner_radius(8)
                    .min_size(egui::vec2(90.0, 28.0)),
            ).clicked();

            if save_clicked {
                let (draft, mut current_settings) = {
                    let s = shared.lock().unwrap();
                    (s.draft.clone(), s.settings.clone())
                };

                let changed_hotkey = draft.hotkey != current_settings.hotkey || draft.voice_hotkey != current_settings.voice_hotkey;
                current_settings = draft;

                match save_settings(&current_settings) {
                    Ok(_) => {
                        let mut s = shared.lock().unwrap();
                        s.settings = current_settings.clone();
                        s.save_status = Some("Settings saved successfully".to_string());
                        if changed_hotkey {
                            s.hotkey_request = Some(current_settings.hotkey.clone());
                        }
                    }
                    Err(e) => {
                        shared.lock().unwrap().save_status = Some(format!("Error saving: {e}"));
                    }
                }
            }

            // Cancel button
            if ui.button("Cancel").clicked() {
                close_window(ctx, shared);
            }
        });
    });
}

fn maybe_fetch_models(shared: &super::Shared) {
    let (draft_settings, should_fetch) = {
        let mut s = shared.lock().unwrap();
        let draft = s.draft.clone();
        let should = !s.models_loading && s.models_provider != draft.provider && s.models_attempted != draft.provider;
        if should {
            s.models_attempted = draft.provider.clone();
            s.models_loading = true;
            s.models_status = Some("Fetching available models...".to_string());
        }
        (draft, should)
    };

    if !should_fetch {
        return;
    }

    let shared_task = shared.clone();
    tokio::spawn(async move {
        let (models, status) = match ai::fetch_models(&draft_settings).await {
            Ok(list) => {
                let count = list.len();
                (list, format!("Loaded {count} models"))
            }
            Err(e) => (Vec::new(), format!("Could not fetch models: {:?}", e)),
        };

        let mut s = shared_task.lock().unwrap();
        s.models_cache = Arc::new(models);
        s.models_provider = draft_settings.provider;
        s.models_status = Some(status);
        s.models_loading = false;
    });
}
