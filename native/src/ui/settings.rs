//! Settings companion window — an egui child viewport mirroring `SettingsModal.tsx`.
//!
//! Layout: header (top panel, also the drag region) + scrollable body (central
//! panel), so every field stays reachable even on small window sizes.
//!
//! The Model dropdown is fed from the provider's `/models` API (fetched in a
//! background task) when possible, falling back to the static provider list.
//!
//! Deferred-viewport note: child windows repaint via a `Fn(&Context)` callback that
//! may run many times, so *all* mutable UI state (draft, show_key, pending actions,
//! model cache) lives in the shared `Arc<Mutex<UiShared>>` rather than closure
//! captures. Closing sends an explicit `ViewportCommand::Close` (see chat.rs docs).

use eframe::egui;
use egui::{
    Align, CentralPanel, ComboBox, Frame, Margin, RichText, ScrollArea, TextEdit, TopBottomPanel,
    ViewportId,
};

use crate::ai;
use crate::providers;
use crate::settings::{save_settings, AppSettings};

/// Window size (points) — used by both the viewport builder and the
/// "position next to the pet" logic so they can't drift apart.
const SETTINGS_SIZE: egui::Vec2 = egui::vec2(380.0, 500.0);

const BG_TOP: egui::Color32 = egui::Color32::from_rgb(0x1a, 0x14, 0x24);
const BG_BOTTOM: egui::Color32 = egui::Color32::from_rgb(0x24, 0x1d, 0x35);
const PANEL: egui::Color32 = egui::Color32::from_rgb(0x1f, 0x18, 0x30);
const CARD: egui::Color32 = egui::Color32::from_rgb(0x2a, 0x21, 0x40);
const VIOLET: egui::Color32 = egui::Color32::from_rgb(0x8b, 0x5c, 0xf6);

fn builder() -> egui::ViewportBuilder {
    egui::ViewportBuilder::default()
        .with_title("Dex Settings")
        .with_inner_size(SETTINGS_SIZE)
        .with_min_inner_size([320.0, 360.0])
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
            crate::theme::apply(ctx); // child viewports don't inherit the theme

            // Keep opacity in sync with the setting (pet + companion windows).
            let opacity = shared.lock().unwrap().settings.window_opacity;
            if let Some(hwnd) = crate::os::find_window("Dex Settings") {
                crate::os::apply_window_opacity(hwnd, opacity);
            }

            // Position the window once, next to the pet, when it first opens.
            let (needs_position, pet_rect, pet_ppp) = {
                let s = shared.lock().unwrap();
                (
                    s.open_settings && !s.settings_positioned,
                    s.pet_rect,
                    s.pet_ppp,
                )
            };
            if needs_position && pet_rect.width() > 0.0 && pet_rect.height() > 0.0 {
                // Convert the pet-relative anchor from the pet's DPI scale to
                // this window's, so mixed-DPI monitors stay correct.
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

            if ctx.input(|i| i.viewport().close_requested()) {
                shared.lock().unwrap().open_settings = false;
            }

            let (draft, show_key) = {
                let s = shared.lock().unwrap();
                (s.draft.clone(), s.show_key)
            };
            let mut d = draft;
            let mut actions = Pending::default();

            // Auto-fetch the provider's model list once per provider, unless a
            // fetch is already in flight or was already attempted for it.
            {
                let s = shared.lock().unwrap();
                if s.models_attempted != d.provider && !s.models_loading {
                    actions.fetch_models = true;
                }
            }

            // ── Header: title + close button; doubles as the drag region. ──
            TopBottomPanel::top("settings_header")
                .frame(
                    Frame::default()
                        .fill(PANEL)
                        .inner_margin(Margin::symmetric(12, 8)),
                )
                .show(ctx, |ui| {
                    let drag = ui.interact(
                        ui.max_rect(),
                        ui.id().with("header_drag"),
                        egui::Sense::click_and_drag(),
                    );
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("⚙️ Settings").size(16.0).strong());
                        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                            if ui.button("✕").clicked() {
                                actions.close = true;
                            }
                        });
                    });
                    if drag.drag_started() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                    }
                });

            // ── Footer pinned so Save/Cancel are never scrolled out of view ──
            // (previously they lived inside the scroll body and could be cut off
            // on small windows — the same bug chat's input row already avoided).
            TopBottomPanel::bottom("settings_footer")
                .frame(
                    Frame::default()
                        .fill(PANEL)
                        .inner_margin(Margin::symmetric(12, 8)),
                )
                .show(ctx, |ui| footer(ui, &mut actions, shared.clone()));

            // ── Body in a scroll area so nothing clips on small sizes. ──
            CentralPanel::default()
                .frame(
                    Frame::default()
                        .fill(BG_TOP)
                        .inner_margin(Margin::symmetric(12, 10)),
                )
                .show(ctx, |ui| {
                    super::gradient_bg(ui.painter(), ui.max_rect(), BG_TOP, BG_BOTTOM);
                    ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            body(ui, &mut d, show_key, &mut actions, shared.clone())
                        });
                });

            let mut s = shared.lock().unwrap();
            s.draft = d;
            if actions.toggle_key {
                s.show_key = !s.show_key;
            }
            if actions.close {
                s.open_settings = false;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            if actions.save {
                s.settings = s.draft.clone();
                match save_settings(&s.settings) {
                    Ok(()) => {
                        s.save_status = Some("✅ Settings saved".to_string());
                        // Apply the auto-start preference immediately.
                        let auto_start = s.settings.auto_start;
                        match crate::os::set_auto_start(auto_start) {
                            Ok(()) => {}
                            Err(e) => {
                                s.save_status =
                                    Some(format!("✅ Saved — ⚠️ auto-start failed: {e}"));
                            }
                        }
                        // Re-register the global hotkey (drained by the app).
                        s.hotkey_request = Some(s.settings.hotkey.clone());
                    }
                    Err(e) => {
                        s.save_status = Some(format!("⚠️ Could not save settings: {e}"));
                    }
                }
            }
            if actions.fetch_models && !s.models_loading {
                s.models_attempted = s.draft.provider.clone();
                s.models_loading = true;
                s.models_status = Some("Testing connection…".to_string());
                let snapshot = s.draft.clone();
                let shared_task = shared.clone();
                let provider_id = s.draft.provider.clone();
                tokio::spawn(async move {
                    let outcome = ai::fetch_models(&snapshot).await;
                    let mut st = shared_task.lock().unwrap();
                    match outcome {
                        Ok(models) => {
                            st.models_cache = models.clone();
                            st.models_provider = provider_id.clone();
                            st.models_status = Some(format!("{} models from API", models.len()));
                        }
                        Err(e) => {
                            st.models_cache.clear();
                            st.models_provider.clear();
                            let name = providers::find(&provider_id)
                                .map(|p| p.name)
                                .unwrap_or("provider");
                            st.models_status = Some(format!(
                                "⚠️ {} — showing known models",
                                e.user_message(name)
                            ));
                        }
                    }
                    st.models_loading = false;
                });
            }
        },
    );
}

fn body(
    ui: &mut egui::Ui,
    d: &mut AppSettings,
    show_key: bool,
    actions: &mut Pending,
    shared: super::Shared,
) {
    // ── Credentials ──
    card(ui, "🔑 Credentials", |ui| {
        ui.label(RichText::new("API Key").strong());
        let prev_key = d.api_key.clone();
        ui.horizontal(|ui| {
            let mut api_key = d.api_key.clone();
            let edit = TextEdit::singleline(&mut api_key)
                .password(!show_key)
                .hint_text("Paste any provider API key...")
                .desired_width(ui.available_width() - 34.0);
            if ui.add(edit).changed() {
                d.api_key = api_key;
            }
            if ui
                .selectable_label(show_key, if show_key { "🙈" } else { "👁️" })
                .clicked()
            {
                actions.toggle_key = true;
            }
        });
        if d.api_key != prev_key {
            // A new key may unlock the provider's /models endpoint — clear the
            // "already attempted" marker so the model list auto-refetches.
            shared.lock().unwrap().models_attempted.clear();
        }
        ui.label(
            RichText::new("Stored locally, never sent to our servers")
                .weak()
                .small(),
        );
    });

    // ── Provider / Model / Endpoint ──
    card(ui, "🤖 Model", |ui| {
        ui.label(RichText::new("Provider").strong());
        let prev_provider = d.provider.clone();
        ComboBox::from_id_salt("provider_combo")
            .selected_text(providers::display(&d.provider))
            .width(ui.available_width())
            .show_ui(ui, |ui| {
                for p in providers::all() {
                    ui.selectable_value(
                        &mut d.provider,
                        p.id.to_string(),
                        providers::display(p.id),
                    );
                }
            });
        if d.provider != prev_provider {
            // Switching providers resets the model to that provider's default.
            d.model = providers::default_model(&d.provider).to_string();
        }

        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("Model").strong());
            ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add(
                        egui::Button::new(RichText::new("🔌 Test connection").size(11.0))
                            .fill(egui::Color32::from_rgb(0x2a, 0x21, 0x40))
                            .corner_radius(8)
                            .min_size(egui::vec2(0.0, 22.0)),
                    )
                    .on_hover_text("Verify the API key + endpoint and fetch the model list")
                    .clicked()
                {
                    actions.fetch_models = true;
                }
            });
        });

        let (cache, cache_provider, status, fetching) = {
            let s = shared.lock().unwrap();
            (
                s.models_cache.clone(),
                s.models_provider.clone(),
                s.models_status.clone(),
                s.models_loading,
            )
        };
        let using_fetched = cache_provider == d.provider && !cache.is_empty();
        let current = providers::find(&d.provider)
            .unwrap_or_else(|| providers::all().first().expect("provider list never empty"));

        if providers::is_custom(&d.provider) {
            // Custom provider: type any model name.
            let mut model = d.model.clone();
            let edit = TextEdit::singleline(&mut model)
                .hint_text("e.g. my-custom-model")
                .desired_width(f32::INFINITY);
            if ui.add(edit).changed() {
                d.model = model;
            }
        } else {
            let options: Vec<String> = if using_fetched {
                cache.clone()
            } else {
                current.models.iter().map(|m| (*m).to_string()).collect()
            };
            // Repair stale values only against the static list; the fetched
            // list is authoritative (the saved model may be absent from it).
            if !using_fetched && !options.is_empty() && !options.contains(&d.model) {
                d.model = options[0].clone();
            }
            let selected = if d.model.is_empty() {
                options.first().cloned().unwrap_or_default()
            } else {
                d.model.clone()
            };
            ComboBox::from_id_salt("model_combo")
                .selected_text(selected.clone())
                .width(ui.available_width())
                .show_ui(ui, |ui| {
                    for m in &options {
                        ui.selectable_value(&mut d.model, m.clone(), m.clone());
                    }
                });
        }

        if let Some(status) = status {
            ui.label(RichText::new(status).weak().small());
        } else if fetching {
            ui.label(RichText::new("Testing connection…").weak().small());
        }

        ui.add_space(6.0);
        ui.label(RichText::new("Base URL").strong());
        let mut base_url = d.base_url.clone();
        let burl = ui.add(
            TextEdit::singleline(&mut base_url)
                .hint_text(if providers::is_custom(&d.provider) {
                    "Endpoint required for custom provider"
                } else {
                    "Leave empty for the default endpoint"
                })
                .desired_width(f32::INFINITY),
        );
        if burl.changed() {
            d.base_url = base_url;
        }
        let default_url = providers::base_url(&d.provider);
        ui.label(
            RichText::new(if default_url.is_empty() {
                "Custom provider — supply your own endpoint".to_string()
            } else {
                format!("Default: {default_url}")
            })
            .weak()
            .small(),
        );
    });

    // ── Persona ──
    card(ui, "🤖 Persona", |ui| {
        ui.label(
            RichText::new(
                "How Dex behaves in chat. Leave empty to use the built-in Dex personality.",
            )
            .weak()
            .small(),
        );
        ui.add_space(4.0);
        let mut persona = d.persona.clone();
        let edit = ui.add(
            TextEdit::multiline(&mut persona)
                .hint_text("e.g. You are Dex, a snarky desk gremlin who answers in one-liners…")
                .desired_rows(3)
                .desired_width(f32::INFINITY),
        );
        if edit.changed() {
            d.persona = persona;
        }
    });

    // ── Appearance & Shortcuts ──
    card(ui, "🎨 Appearance & Shortcuts", |ui| {
        ui.label(RichText::new("Global Hotkey").strong());
        let mut hotkey = d.hotkey.clone();
        let hres = ui.add(
            TextEdit::singleline(&mut hotkey)
                .hint_text("e.g. CmdOrCtrl+Shift+D")
                .desired_width(f32::INFINITY),
        );
        if hres.changed() {
            d.hotkey = hotkey;
        }

        ui.add_space(6.0);
        ui.label(
            RichText::new(format!("Window Opacity: {:.0}%", d.window_opacity * 100.0)).strong(),
        );
        ui.add(egui::Slider::new(&mut d.window_opacity, 0.3..=1.0).step_by(0.05));

        ui.add_space(4.0);
        ui.label(RichText::new(format!("Pet Size: {:.0}px", d.pet_size)).strong());
        ui.add(egui::Slider::new(&mut d.pet_size, 80.0..=200.0).step_by(10.0));
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("Start on System Boot").strong());
            ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .selectable_label(d.auto_start, if d.auto_start { "ON" } else { "OFF" })
                    .clicked()
                {
                    d.auto_start = !d.auto_start;
                }
            });
        });
    });

    // ── Voice ──
    card(ui, "🎙️ Voice", |ui| {
        toggle_row(
            ui,
            "Voice input (say commands to Dex)",
            &mut d.voice_enabled,
        );
        toggle_row(ui, "Voice replies (Dex talks back)", &mut d.voice_replies);
        toggle_row(
            ui,
            "Hold-to-talk (press & hold the hotkey while speaking)",
            &mut d.voice_hold_to_talk,
        );
        toggle_row(
            ui,
            "Auto-stop after silence (≈4s of no speech)",
            &mut d.voice_auto_stop,
        );

        if d.voice_replies {
            ui.add_space(2.0);
            ui.label(RichText::new("Dex's voice").strong());
            let voices = crate::tts::list_voices();
            let mut chosen = d.tts_voice.clone();
            egui::ComboBox::from_id_salt("tts_voice")
                .selected_text(if chosen.is_empty() {
                    "System default".to_string()
                } else {
                    chosen.clone()
                })
                .width(220.0)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut chosen, String::new(), "System default");
                    for v in &voices {
                        ui.selectable_value(&mut chosen, v.clone(), v);
                    }
                });
            if chosen != d.tts_voice {
                d.tts_voice = chosen;
            }
            if voices.is_empty() {
                ui.label(
                    RichText::new("No extra voices found — Dex will use the system voice.")
                        .weak()
                        .small(),
                );
            }
        }

        ui.add_space(6.0);
        ui.label(RichText::new("Voice Hotkey").strong());
        let mut hotkey = d.voice_hotkey.clone();
        let hres = ui.add(
            TextEdit::singleline(&mut hotkey)
                .hint_text("e.g. CmdOrCtrl+Alt+V")
                .desired_width(f32::INFINITY),
        );
        if hres.changed() {
            d.voice_hotkey = hotkey;
        }

        ui.add_space(6.0);
        ui.label(RichText::new("Voice language (offline model)").strong());
        ui.label(RichText::new("English").strong());
        ui.label(
            RichText::new(
                "Dex recognizes English offline — download the model before using voice.",
            )
            .weak()
            .small(),
        );

        ui.add_space(6.0);
        let spec = crate::voice::model_spec(&d.voice_language);
        let model_ready = crate::voice::model_ready(&d.voice_language);
        let (progress, status) = {
            let s = shared.lock().unwrap();
            (s.voice_download_progress, s.voice_status.clone())
        };
        if model_ready {
            ui.label(
                RichText::new(format!(
                    "✅ {} voice model ready — offline, no API key needed",
                    spec.label
                ))
                .small(),
            );
        } else {
            ui.label(
                RichText::new(format!(
                    "{} voice model not downloaded yet (≈{} MB, one-time).",
                    spec.label, spec.approx_mb
                ))
                .weak()
                .small(),
            );
            if let Some(p) = progress {
                ui.add(
                    egui::ProgressBar::new(p)
                        .desired_width(f32::INFINITY)
                        .text("Downloading voice model…"),
                );
            } else if ui
                .add(
                    egui::Button::new(
                        RichText::new(format!("⬇️  Download {} voice model", spec.label))
                            .size(12.0),
                    )
                    .fill(egui::Color32::from_rgb(0x2a, 0x21, 0x40))
                    .corner_radius(8),
                )
                .clicked()
            {
                // Download follows the language chosen in this window, even
                // before it's saved.
                shared.lock().unwrap().voice_download_language = Some(d.voice_language.clone());
                shared.lock().unwrap().voice_download_request = true;
            }
        }
        if !status.is_empty() {
            ui.add_space(2.0);
            ui.label(RichText::new(status).weak().small());
        }

        ui.add_space(4.0);
        if ui
            .add(
                egui::Button::new(RichText::new("🎤  Test mic / start listening").size(12.0))
                    .fill(egui::Color32::from_rgb(0x2a, 0x21, 0x40))
                    .corner_radius(8),
            )
            .clicked()
        {
            shared.lock().unwrap().voice_toggle_request = true;
        }
    });

    // ── System & power ──
    card(ui, "🖥️ System", |ui| {
        toggle_row(
            ui,
            "System control: open/close windows, launch apps, volume, type, click",
            &mut d.system_control,
        );
        ui.label(
            RichText::new(
                "When ON, Dex can act on your PC from chat or voice (e.g. “close notepad”).",
            )
            .weak()
            .small(),
        );
    });
}

/// A labeled ON/OFF pill toggle row.
fn toggle_row(ui: &mut egui::Ui, label: &str, value: &mut bool) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).strong());
        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
            if ui
                .selectable_label(*value, if *value { "ON" } else { "OFF" })
                .clicked()
            {
                *value = !*value;
            }
        });
    });
}

/// Pinned footer: Cancel / Save always reachable, plus the last save result.
fn footer(ui: &mut egui::Ui, actions: &mut Pending, shared: super::Shared) {
    ui.horizontal(|ui| {
        if ui
            .add(egui::Button::new("Cancel").fill(egui::Color32::from_rgb(0x2a, 0x21, 0x40)))
            .clicked()
        {
            actions.close = true;
        }
        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
            if ui
                .add(
                    egui::Button::new(RichText::new("Save").strong())
                        .fill(VIOLET)
                        .corner_radius(8)
                        .min_size(egui::vec2(72.0, 30.0)),
                )
                .clicked()
            {
                actions.save = true;
            }
        });
    });
    // Last save result (visible without closing the window).
    let save_status = shared.lock().unwrap().save_status.clone();
    if let Some(status) = save_status {
        ui.add_space(2.0);
        ui.label(RichText::new(status).weak().small());
    }
}

/// A grouped, rounded "card" section.
fn card(ui: &mut egui::Ui, title: &str, add_contents: impl FnOnce(&mut egui::Ui)) {
    Frame::default()
        .fill(CARD)
        .corner_radius(12)
        .stroke(egui::Stroke::new(
            1.0_f32,
            egui::Color32::from_rgb(0x33, 0x2a, 0x4d),
        ))
        .inner_margin(Margin::symmetric(12, 10))
        .show(ui, |ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new(title).size(12.0).strong().color(VIOLET));
                ui.add_space(6.0);
                add_contents(ui);
            });
        });
    ui.add_space(8.0);
}

#[derive(Default)]
struct Pending {
    close: bool,
    save: bool,
    toggle_key: bool,
    fetch_models: bool,
}
