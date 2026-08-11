//! Chat companion window — an egui child viewport mirroring `ChatBubble.tsx`.
//!
//! Layout is the canonical chat stack so the input row can never be clipped:
//! header (top panel, also the drag region) / scrollable transcript (central
//! panel) / input row (bottom panel, pinned to the window edge).
//!
//! Closing: the ✕ button, Esc, and the OS close all send an explicit
//! `ViewportCommand::Close` — egui 0.31 does *not* auto-close deferred
//! viewports that stop being shown, so without it the window would linger
//! frozen on screen.
//!
//! Deferred-viewport note: child windows repaint via a `Fn(&Context)` callback
//! that may run many times, so all mutable chat state lives in the shared
//! `Arc<Mutex<UiShared>>` rather than closure captures.

use std::time::{Duration, Instant};

use eframe::egui;
use egui::{
    Align, CentralPanel, CornerRadius, Frame, Key, Margin, RichText, ScrollArea, Stroke, TextEdit,
    TopBottomPanel, ViewportId,
};

use crate::ai;
use crate::pet::states::PetState;
use crate::providers;

/// A single chat message.
#[derive(Clone)]
pub struct ChatMessage {
    pub role: &'static str, // "user" | "assistant"
    pub content: String,
    /// Provider id whose display name is tagged on assistant replies.
    pub provider: Option<String>,
    /// When the message was created (for the relative timestamp).
    pub at: Instant,
}

/// Chat transcript + input + in-flight AI-turn bookkeeping.
#[derive(Default)]
pub struct ChatState {
    pub messages: Vec<ChatMessage>,
    pub input: String,
    pub loading: bool,
    /// Completed AI turn awaiting render (set by the background request task).
    pub result: Option<ai::AiResult>,
    /// Live partial reply text while a streaming turn is in flight.
    pub stream_text: String,
}

// ─────────────────────────── persistence ───────────────────────────

/// Disk format for one message (`Instant`/`&'static str` don't serialize).
#[derive(serde::Serialize, serde::Deserialize)]
struct PersistedMessage {
    role: String,
    content: String,
    provider: Option<String>,
    /// Epoch millis the message was created (used to rebuild the timestamp).
    at_epoch_ms: u128,
}

/// History file lives next to the settings TOML (`dex-pet/chat_history.json`
/// under the user's config dir).
fn history_path() -> std::path::PathBuf {
    let base = dirs::config_dir().unwrap_or_else(std::env::temp_dir);
    base.join("dex-pet").join("chat_history.json")
}

fn epoch_ms() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

fn to_persisted(m: &ChatMessage) -> PersistedMessage {
    PersistedMessage {
        role: m.role.to_string(),
        content: m.content.clone(),
        provider: m.provider.clone(),
        at_epoch_ms: epoch_ms().saturating_sub(m.at.elapsed().as_millis()),
    }
}

fn from_persisted(p: PersistedMessage) -> ChatMessage {
    let age_ms = epoch_ms().saturating_sub(p.at_epoch_ms);
    ChatMessage {
        role: if p.role == "assistant" {
            "assistant"
        } else {
            "user"
        },
        content: p.content,
        provider: p.provider,
        at: Instant::now() - Duration::from_millis(age_ms.min(u64::MAX as u128) as u64),
    }
}

/// Restore the transcript from disk (best-effort; a missing/corrupt file
/// simply starts empty).
pub fn load_history() -> Vec<ChatMessage> {
    let Ok(text) = std::fs::read_to_string(history_path()) else {
        return Vec::new();
    };
    serde_json::from_str::<Vec<PersistedMessage>>(&text)
        .map(|v| v.into_iter().map(from_persisted).collect())
        .unwrap_or_default()
}

/// Write the current transcript to disk (best-effort; failure is non-fatal).
pub fn persist(shared: &super::Shared) {
    let msgs = shared.lock().unwrap().chat.messages.clone();
    let data: Vec<PersistedMessage> = msgs.iter().map(to_persisted).collect();
    if let Ok(text) = serde_json::to_string(&data) {
        let _ = std::fs::write(history_path(), text);
    }
}

// Palette — Dex brand (violet accent) on a deep purple.
const BG_TOP: egui::Color32 = egui::Color32::from_rgb(0x1a, 0x14, 0x24);
const BG_BOTTOM: egui::Color32 = egui::Color32::from_rgb(0x24, 0x1d, 0x35);
const PANEL: egui::Color32 = egui::Color32::from_rgb(0x1f, 0x18, 0x30);
const VIOLET: egui::Color32 = egui::Color32::from_rgb(0x8b, 0x5c, 0xf6);
const VIOLET_DARK: egui::Color32 = egui::Color32::from_rgb(0x6d, 0x28, 0xd9);
const USER_BUBBLE: egui::Color32 = egui::Color32::from_rgb(0x7c, 0x3a, 0xed);
const ASSIST_BUBBLE: egui::Color32 = egui::Color32::from_rgb(0x2a, 0x21, 0x40);
const ASSIST_BORDER: egui::Color32 = egui::Color32::from_rgb(0x45, 0x3a, 0x63);
const CHIP_BG: egui::Color32 = egui::Color32::from_rgb(0x2a, 0x21, 0x40);
const EYE: egui::Color32 = egui::Color32::from_rgb(0x2d, 0x21, 0x48);

/// Window size (points) — used by both the viewport builder and the
/// "position next to the pet" logic so they can't drift apart.
const CHAT_SIZE: egui::Vec2 = egui::vec2(380.0, 500.0);

/// Quick-start prompts shown in the empty transcript.
const SUGGESTIONS: [&str; 4] = [
    "Plan my day 📅",
    "Write a haiku 🌸",
    "Give me a fun fact 🎉",
    "Explain like I'm 5 🧒",
];

fn builder() -> egui::ViewportBuilder {
    egui::ViewportBuilder::default()
        .with_title("Dex Chat")
        .with_inner_size(CHAT_SIZE)
        .with_min_inner_size([340.0, 360.0])
        .with_decorations(false)
        .with_always_on_top()
        .with_resizable(true)
        .with_taskbar(false)
}

/// Call once per frame from the root app to show the chat window.
pub fn show(ctx: &egui::Context, shared: super::Shared) {
    ctx.show_viewport_deferred(
        ViewportId::from_hash_of("dex_chat"),
        builder(),
        move |ctx, _class| {
            crate::theme::apply(ctx); // child viewports don't inherit the theme

            // Keep opacity in sync with the setting (pet + companion windows).
            let opacity = shared.lock().unwrap().settings.window_opacity;
            if let Some(hwnd) = crate::os::find_window("Dex Chat") {
                crate::os::apply_window_opacity(hwnd, opacity);
            }

            // Position the window once, next to the pet, when it first opens —
            // the OS otherwise dumps new windows at the top-left of the screen.
            let (needs_position, pet_rect, pet_ppp) = {
                let s = shared.lock().unwrap();
                (s.open_chat && !s.chat_positioned, s.pet_rect, s.pet_ppp)
            };
            if needs_position && pet_rect.width() > 0.0 && pet_rect.height() > 0.0 {
                // Convert the pet-relative anchor from the pet's DPI scale to
                // this window's, so mixed-DPI monitors stay correct.
                let ppp = ctx.pixels_per_point();
                let ratio = if ppp > 0.0 { pet_ppp / ppp } else { 1.0 };
                let desired = egui::pos2(
                    (pet_rect.right() + 8.0) * ratio,
                    (pet_rect.center().y - CHAT_SIZE.y * 0.5) * ratio,
                );
                let pos = super::clamp_to_work_area(ctx, desired, CHAT_SIZE);
                ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(pos));
                shared.lock().unwrap().chat_positioned = true;
            }

            drain_result(&shared);

            if ctx.input(|i| i.viewport().close_requested()) {
                shared.lock().unwrap().open_chat = false;
            }
            // Esc closes the chat window too.
            if ctx.input(|i| i.key_pressed(Key::Escape)) {
                close_window(ctx, &shared);
            }

            // ── Header: title + provider badge + close; drag region. ──
            TopBottomPanel::top("chat_header")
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
                    header(ui, ctx, &shared);
                    if drag.drag_started() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                    }
                });

            // ── Input row pinned to the bottom (never clipped). ──
            TopBottomPanel::bottom("chat_input")
                .frame(
                    Frame::default()
                        .fill(PANEL)
                        .inner_margin(Margin::symmetric(10, 8)),
                )
                .show(ctx, |ui| input_row(ui, &shared));

            // ── Transcript fills exactly the middle. ──
            CentralPanel::default()
                .frame(Frame::default().fill(BG_TOP).inner_margin(10.0))
                .show(ctx, |ui| {
                    super::gradient_bg(ui.painter(), ui.max_rect(), BG_TOP, BG_BOTTOM);
                    message_list(ui, &shared);
                });

            // Keep repainting for the typing indicator / pending reply.
            ctx.request_repaint_after(Duration::from_millis(16));
        },
    );
}

/// Close the chat window: unset the flag *and* close the native viewport.
fn close_window(ctx: &egui::Context, shared: &super::Shared) {
    shared.lock().unwrap().open_chat = false;
    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
}

/// If a background AI turn finished, append the reply (or error), clear
/// loading, and — when voice replies are on — speak it aloud so spoken turns
/// genuinely "talk back" instead of answering only on screen.
fn drain_result(shared: &super::Shared) {
    let (speak, speak_text) = {
        let mut s = shared.lock().unwrap();
        if let Some(outcome) = s.chat.result.take() {
            let content = if outcome.is_error {
                format!("⚠️ {}", outcome.content)
            } else {
                outcome.content
            };
            let speak_text = content.clone();
            let speak = s.settings.voice_replies && s.settings.voice_enabled;
            s.chat.messages.push(ChatMessage {
                role: "assistant",
                content,
                provider: Some(outcome.provider),
                at: Instant::now(),
            });
            s.chat.loading = false;
            s.chat.stream_text.clear(); // live bubble replaced by the final message
            s.pet_override = Some(PetState::Speaking);
            (speak, speak_text)
        } else {
            (false, String::new())
        }
    };
    persist(shared);
    if speak {
        let voice = shared.lock().unwrap().settings.tts_voice.clone();
        crate::tts::speak_async(speak_text, voice);
    }
}

/// Push the user message, then route it: local commands run through the
/// command engine (no API key needed); everything else goes to the LLM.
/// Also used by the voice pipeline for transcribed utterances.
pub fn submit(shared: &super::Shared, text: String) {
    let system_control = shared.lock().unwrap().settings.system_control;

    // Record the user message up front — both paths show it.
    {
        let mut s = shared.lock().unwrap();
        s.chat.messages.push(ChatMessage {
            role: "user",
            content: text.clone(),
            provider: None,
            at: Instant::now(),
        });
        s.chat.input.clear();
    }
    persist(shared);

    // Local command? (typed or spoken) — works with no API key.
    let effect = crate::command::execute(&text, system_control);
    if effect != crate::command::Effect::Passthrough {
        shared.lock().unwrap().chat.loading = false;
        super::apply_effect(shared, effect);
        return;
    }

    // ── LLM path ──
    let mut s = shared.lock().unwrap();
    s.chat.loading = true;
    s.pet_override = Some(PetState::Thinking);

    // Snapshot settings + transcript; the task only publishes the outcome
    // (`drain_result` clears loading), so a new turn can never clobber an
    // unrendered reply and the "thinking…" indicator stays honest.
    let settings = s.settings.clone();
    let history: Vec<(String, String)> = s
        .chat
        .messages
        .iter()
        .filter(|m| m.role == "user" || m.role == "assistant")
        .map(|m| (m.role.to_string(), m.content.clone()))
        .collect();
    let shared_task = shared.clone();
    tokio::spawn(async move {
        let outcome = ai::stream_chat(&settings, &history, {
            // Each SSE delta appends to the live bubble shown in the transcript.
            let st = shared_task.clone();
            move |delta| {
                st.lock().unwrap().chat.stream_text.push_str(&delta);
            }
        })
        .await;
        shared_task.lock().unwrap().chat.result = Some(outcome);
    });
}

fn header(ui: &mut egui::Ui, ctx: &egui::Context, shared: &super::Shared) {
    ui.horizontal(|ui| {
        ui.label(RichText::new("💬 Chat").size(16.0).strong());
        // Active provider + model as a small badge.
        let (provider, model) = {
            let s = shared.lock().unwrap();
            (s.settings.provider.clone(), s.settings.model.clone())
        };
        let tag = if model.is_empty() {
            providers::display(&provider)
        } else {
            format!("{} · {model}", providers::display(&provider))
        };
        Frame::default()
            .fill(egui::Color32::from_rgb(0x2a, 0x21, 0x40))
            .corner_radius(9)
            .inner_margin(Margin::symmetric(7, 3))
            .show(ui, |ui| {
                ui.label(RichText::new(tag).size(11.0).weak());
            });
        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
            if ui
                .add(
                    egui::Button::new(RichText::new("✕").size(14.0))
                        .fill(egui::Color32::TRANSPARENT)
                        .corner_radius(6)
                        .min_size(egui::vec2(24.0, 24.0)),
                )
                .clicked()
            {
                close_window(ctx, shared);
            }
            // Clear the transcript (persists the emptied history immediately).
            if ui
                .add(
                    egui::Button::new(RichText::new("🗑").size(13.0))
                        .fill(egui::Color32::TRANSPARENT)
                        .corner_radius(6)
                        .min_size(egui::vec2(24.0, 24.0)),
                )
                .on_hover_text("Clear chat history")
                .clicked()
            {
                shared.lock().unwrap().chat.messages.clear();
                persist(shared);
            }
            // Voice: live listening chip + push-to-talk toggle.
            let (listening, voice_language) = {
                let s = shared.lock().unwrap();
                (s.voice_listening, s.settings.voice_language.clone())
            };
            let lang_label = crate::voice::model_spec(&voice_language).label;
            if listening {
                let (level, label) = {
                    let s = shared.lock().unwrap();
                    let mut label = if s.voice_partial.trim().is_empty() {
                        format!("🎙️ {lang_label} · Listening…")
                    } else {
                        format!("🎙️ {lang_label} · {}", s.voice_partial)
                    };
                    if label.chars().count() > 24 {
                        label = label.chars().take(24).collect::<String>() + "…";
                    }
                    (s.voice_level, label)
                };
                Frame::default()
                    .fill(egui::Color32::from_rgb(0x6d, 0x28, 0xd9))
                    .corner_radius(9)
                    .inner_margin(Margin::symmetric(7, 3))
                    .show(ui, |ui| {
                        ui.label(RichText::new(label).size(11.0).color(egui::Color32::WHITE));
                        // Live mic meter (P0-4): a 3-segment bar whose filled
                        // segments track the RMS level.
                        let bar_w = 54.0;
                        let filled = (level * 3.0).round() as usize;
                        let (rect, _) =
                            ui.allocate_exact_size(egui::vec2(bar_w, 4.0), egui::Sense::hover());
                        let painter = ui.painter();
                        painter.rect_filled(rect, 2.0, egui::Color32::from_black_alpha(60));
                        let seg = bar_w / 3.0;
                        for i in 0..filled.min(3) {
                            painter.rect_filled(
                                egui::Rect::from_min_size(
                                    egui::pos2(rect.min.x + i as f32 * seg + 1.0, rect.min.y + 1.0),
                                    egui::vec2(seg - 2.0, 2.0),
                                ),
                                1.0,
                                egui::Color32::WHITE,
                            );
                        }
                    });
            }
            let mic =
                egui::Button::new(RichText::new(if listening { "🛑" } else { "🎤" }).size(13.0))
                    .fill(if listening {
                        egui::Color32::from_rgb(0x6d, 0x28, 0xd9)
                    } else {
                        egui::Color32::from_rgb(0x2a, 0x21, 0x40)
                    })
                    .corner_radius(6)
                    .min_size(egui::vec2(26.0, 26.0));
            if ui
                .add(mic)
                .on_hover_text(format!(
                    "Push-to-talk: toggle voice listening ({lang_label})"
                ))
                .clicked()
            {
                shared.lock().unwrap().voice_toggle_request = true;
            }
        });
    });
}

fn message_list(ui: &mut egui::Ui, shared: &super::Shared) {
    let (msgs, loading, stream_text) = {
        let s = shared.lock().unwrap();
        (
            s.chat.messages.clone(),
            s.chat.loading,
            s.chat.stream_text.clone(),
        )
    };

    ScrollArea::vertical()
        .auto_shrink([false, false])
        .stick_to_bottom(true)
        .show(ui, |ui| {
            if msgs.is_empty() && !loading {
                welcome_card(ui, shared);
            } else {
                for m in &msgs {
                    bubble(ui, m);
                    ui.add_space(8.0);
                }
                if loading {
                    if stream_text.is_empty() {
                        typing(ui);
                    } else {
                        streaming_bubble(ui, &stream_text);
                    }
                }
            }
            ui.add_space(4.0);
        });
}

/// Empty-state hero card with quick-start chips.
fn welcome_card(ui: &mut egui::Ui, shared: &super::Shared) {
    ui.add_space(24.0);
    ui.vertical_centered(|ui| {
        Frame::default()
            .fill(egui::Color32::from_rgb(0x24, 0x1d, 0x35))
            .corner_radius(16)
            .inner_margin(Margin::symmetric(18, 16))
            .show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new("👋 Hey, I'm Dex!").size(19.0).strong());
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(
                            "Your AI companion on the desktop. Ask me anything, or try a quick start:",
                        )
                        .size(12.5)
                        .weak(),
                    );
                    ui.add_space(10.0);
                    ui.horizontal_wrapped(|ui| {
                        for s in SUGGESTIONS {
                            if suggestion_chip(ui, s) {
                                submit(shared, (*s).to_string());
                            }
                        }
                    });
                });
            });
    });
    ui.add_space(24.0);
}

fn suggestion_chip(ui: &mut egui::Ui, label: &str) -> bool {
    ui.add(
        egui::Button::new(
            RichText::new(label)
                .size(12.0)
                .color(egui::Color32::from_rgb(0xdd, 0xd4, 0xf2)),
        )
        .fill(CHIP_BG)
        .stroke(Stroke::new(
            1.0_f32,
            egui::Color32::from_rgb(0x45, 0x3a, 0x63),
        ))
        .corner_radius(13)
        .min_size(egui::vec2(0.0, 26.0)),
    )
    .clicked()
}

fn bubble(ui: &mut egui::Ui, m: &ChatMessage) {
    let is_user = m.role == "user";
    let time = when_label(m.at);

    if is_user {
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(Align::Min), |ui| {
                bubble_frame(ui, USER_BUBBLE, Stroke::NONE, |ui| {
                    ui.add(egui::Label::new(&m.content).wrap_mode(egui::TextWrapMode::Wrap));
                });
                ui.label(RichText::new(time).size(10.0).weak());
            });
        });
    } else {
        ui.horizontal_top(|ui| {
            pet_avatar(ui);
            ui.vertical(|ui| {
                bubble_frame(
                    ui,
                    ASSIST_BUBBLE,
                    Stroke::new(1.0_f32, ASSIST_BORDER),
                    |ui| {
                        ui.add(egui::Label::new(&m.content).wrap_mode(egui::TextWrapMode::Wrap));
                    },
                );
                ui.horizontal(|ui| {
                    if let Some(provider_id) = &m.provider {
                        provider_badge(ui, &providers::display(provider_id));
                    }
                    ui.label(RichText::new(time).size(10.0).weak());
                });
            });
        });
    }
}

/// Rounded bubble, sized to its content.
fn bubble_frame(
    ui: &mut egui::Ui,
    fill: egui::Color32,
    stroke: Stroke,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    Frame::default()
        .fill(fill)
        .stroke(stroke)
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::symmetric(11, 8))
        .show(ui, add_contents);
}

/// Mini pet face avatar (coral circle + eyes).
fn pet_avatar(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(24.0, 24.0), egui::Sense::hover());
    let p = ui.painter();
    let c = rect.center();
    p.circle_filled(c, 12.0, VIOLET);
    p.circle_filled(c + egui::vec2(-3.6, -0.5), 2.0, EYE);
    p.circle_filled(c + egui::vec2(3.6, -0.5), 2.0, EYE);
}

/// Small pill showing which provider produced a reply.
fn provider_badge(ui: &mut egui::Ui, text: &str) {
    Frame::default()
        .fill(egui::Color32::from_rgb(0x2a, 0x21, 0x40))
        .corner_radius(9)
        .inner_margin(Margin::symmetric(7, 2))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(10.5).weak());
        });
}

fn typing(ui: &mut egui::Ui) {
    ui.horizontal_top(|ui| {
        pet_avatar(ui);
        ui.vertical(|ui| {
            bubble_frame(ui, ASSIST_BUBBLE, Stroke::NONE, |ui| {
                ui.label(RichText::new("thinking…").italics().weak());
            });
        });
    });
}

/// Live assistant bubble showing the reply as it streams in, with a blinking
/// cursor to signal it is still being written.
fn streaming_bubble(ui: &mut egui::Ui, text: &str) {
    ui.horizontal_top(|ui| {
        pet_avatar(ui);
        ui.vertical(|ui| {
            bubble_frame(
                ui,
                ASSIST_BUBBLE,
                Stroke::new(1.0_f32, ASSIST_BORDER),
                |ui| {
                    let blink = (ui.input(|i| i.time) as u32 / 8).is_multiple_of(2);
                    let cursor = if blink { "▍" } else { " " };
                    ui.add(
                        egui::Label::new(format!("{text}{cursor}"))
                            .wrap_mode(egui::TextWrapMode::Wrap),
                    );
                },
            );
        });
    });
}

/// Relative timestamp ("just now", "42s ago", "5m ago"…).
fn when_label(at: Instant) -> String {
    let secs = at.elapsed().as_secs();
    if secs < 5 {
        "just now".to_string()
    } else if secs < 60 {
        format!("{secs}s ago")
    } else if secs < 3600 {
        format!("{}m ago", secs / 60)
    } else {
        format!("{}h ago", secs / 3600)
    }
}

fn input_row(ui: &mut egui::Ui, shared: &super::Shared) {
    let (input, loading) = {
        let s = shared.lock().unwrap();
        (s.chat.input.clone(), s.chat.loading)
    };
    let mut buf = input;

    ui.horizontal(|ui| {
        let edit = ui.add(
            TextEdit::singleline(&mut buf)
                .hint_text("Ask Dex anything…")
                .margin(Margin::symmetric(10, 7))
                .desired_width(ui.available_width() - 44.0)
                .interactive(!loading),
        );
        let enter = edit.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
        let clicked = ui
            .add(
                egui::Button::new(if loading {
                    RichText::new("…").size(18.0)
                } else {
                    RichText::new("➤").size(18.0)
                })
                .fill(if loading { VIOLET_DARK } else { VIOLET })
                .corner_radius(17)
                .min_size(egui::vec2(34.0, 34.0)),
            )
            .clicked();

        if (enter || clicked) && !buf.trim().is_empty() && !loading {
            let text = buf.trim().to_string();
            submit(shared, text); // clears the input + spawns the AI turn
        } else {
            let mut s = shared.lock().unwrap();
            if buf != s.chat.input {
                s.chat.input = buf;
            }
        }
    });
}
