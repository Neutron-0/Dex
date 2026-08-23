//! Chat companion window — a blazing-fast, glassmorphic speech bubble companion.
//!
//! Layout matches the reference desktop companion:
//! - Glassmorphic dark panel with subtle violet border and top highlight.
//! - Header with active provider badge, push-to-talk mic button, clear transcript, and close.
//! - Fast lock-free streaming pipeline via `mpsc::channel` (zero UI mutex contention).
//! - Rich message formatting with code blocks, copy buttons, and tool action tags.
//! - Instant-response pinned input bar.

use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

use eframe::egui;
use egui::{
    Align, CentralPanel, CornerRadius, Frame, Key, Margin, RichText, ScrollArea, Stroke, TextEdit,
    TopBottomPanel, ViewportId,
};

use crate::ai;
use crate::pet::states::PetState;
use crate::providers;

/// A single chat message in transcript history.
#[derive(Clone)]
pub struct ChatMessage {
    pub role: &'static str, // "user" | "assistant"
    pub content: String,
    /// Provider id tagged on assistant replies.
    pub provider: Option<String>,
    /// Creation timestamp for relative age calculation.
    pub at: Instant,
}

/// Chat transcript, input state, and lock-free streaming channel.
pub struct ChatState {
    /// Transcript behind `Arc<RwLock<..>>` for zero-copy UI reads.
    pub messages: Arc<RwLock<Vec<ChatMessage>>>,
    pub input: String,
    pub loading: bool,
    /// Completed AI turn awaiting final render.
    pub result: Option<ai::AiResult>,
    /// Live partial reply text while streaming.
    pub stream_text: Arc<RwLock<String>>,
    /// Lock-free streaming delta receiver (avoids locking UiShared on SSE chunks).
    pub delta_rx: Option<Receiver<String>>,
    /// True once transcript was trimmed to cap.
    pub trimmed: bool,
}

impl Default for ChatState {
    fn default() -> Self {
        Self {
            messages: Arc::new(RwLock::new(Vec::new())),
            input: String::new(),
            loading: false,
            result: None,
            stream_text: Arc::new(RwLock::new(String::new())),
            delta_rx: None,
            trimmed: false,
        }
    }
}

/// Hard cap on transcript length (memory + disk).
pub const MAX_MESSAGES: usize = 200;

/// Cap the transcript to newest MAX_MESSAGES.
pub fn trim_transcript(s: &mut super::UiShared) {
    let trimmed = {
        let mut msgs = s.chat.messages.write().unwrap();
        if msgs.len() > MAX_MESSAGES {
            let excess = msgs.len() - MAX_MESSAGES;
            msgs.drain(0..excess);
            true
        } else {
            false
        }
    };
    if trimmed {
        s.chat.trimmed = true;
    }
}

// ─────────────────────────── persistence ───────────────────────────

#[derive(serde::Serialize, serde::Deserialize)]
struct PersistedMessage {
    role: String,
    content: String,
    provider: Option<String>,
    at_epoch_ms: u128,
}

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

/// Restore transcript from disk (best-effort).
pub fn load_history() -> (Vec<ChatMessage>, bool) {
    let Ok(text) = std::fs::read_to_string(history_path()) else {
        return (Vec::new(), false);
    };
    match serde_json::from_str::<Vec<PersistedMessage>>(&text) {
        Ok(v) => {
            let mut msgs: Vec<ChatMessage> = v.into_iter().map(from_persisted).collect();
            let trimmed = msgs.len() > MAX_MESSAGES;
            if trimmed {
                msgs.drain(0..(msgs.len() - MAX_MESSAGES));
            }
            (msgs, trimmed)
        }
        Err(_) => (Vec::new(), false),
    }
}

/// Asynchronously write transcript to disk.
pub fn persist(shared: &super::Shared) {
    let messages = shared.lock().unwrap().chat.messages.clone();
    std::thread::spawn(move || {
        let msgs = messages.read().unwrap().clone();
        let data: Vec<PersistedMessage> = msgs.iter().map(to_persisted).collect();
        let Ok(text) = serde_json::to_string(&data) else {
            return;
        };
        let _ = std::fs::write(history_path(), text);
    });
}

// ─────────────────────────── styling ───────────────────────────

// Modern glassmorphic dark palette (MiniCPM reference aesthetic)
const BG_PANEL: egui::Color32 = egui::Color32::from_rgb(0x16, 0x1a, 0x24);
const BG_HEADER: egui::Color32 = egui::Color32::from_rgb(0x1a, 0x1f, 0x2c);
const BG_INPUT: egui::Color32 = egui::Color32::from_rgb(0x1e, 0x24, 0x33);
const ACCENT: egui::Color32 = egui::Color32::from_rgb(0x6a, 0x70, 0xe5);
const BORDER_MAIN: egui::Color32 = egui::Color32::from_rgba_premultiplied(255, 255, 255, 22);
const USER_BUBBLE: egui::Color32 = egui::Color32::from_rgb(0x2f, 0x28, 0x54);
const ASSIST_BUBBLE: egui::Color32 = egui::Color32::from_rgb(0x1e, 0x23, 0x30);
const ASSIST_BORDER: egui::Color32 = egui::Color32::from_rgba_premultiplied(106, 112, 229, 45);
const CODE_BG: egui::Color32 = egui::Color32::from_rgb(0x12, 0x15, 0x1c);
const TOOL_BG: egui::Color32 = egui::Color32::from_rgb(0x22, 0x1d, 0x3b);
const TOOL_BORDER: egui::Color32 = egui::Color32::from_rgb(0x56, 0x48, 0x88);

const CHAT_SIZE: egui::Vec2 = egui::vec2(380.0, 520.0);

const SUGGESTIONS: [&str; 4] = [
    "Check system stats",
    "Describe active screen",
    "Search web for latest news",
    "Enter work mode",
];

fn builder() -> egui::ViewportBuilder {
    egui::ViewportBuilder::default()
        .with_title("Dex Chat")
        .with_inner_size(CHAT_SIZE)
        .with_min_inner_size([340.0, 380.0])
        .with_decorations(false)
        .with_always_on_top()
        .with_resizable(true)
        .with_taskbar(false)
}

/// Drain incoming lock-free deltas and final results each frame.
fn drain_stream(ctx: &egui::Context, shared: &super::Shared) {
    let mut chunks = Vec::new();
    let has_result = {
        let s = shared.lock().unwrap();
        if let Some(rx) = &s.chat.delta_rx {
            while let Ok(chunk) = rx.try_recv() {
                chunks.push(chunk);
            }
        }
        s.chat.result.is_some()
    };

    if !chunks.is_empty() {
        let combined = chunks.concat();
        let mut s = shared.lock().unwrap();
        s.chat.stream_text.write().unwrap().push_str(&combined);
        if s.pet_override != Some(PetState::Working) {
            s.pet_override = Some(PetState::Working);
        }
        ctx.request_repaint();
    }

    if has_result {
        let (speak, speak_text) = {
            let mut s = shared.lock().unwrap();
            let res = s.chat.result.take().unwrap();
            s.chat.delta_rx = None;
            let provider = s.settings.provider.clone();
            let speak = s.settings.voice_replies && !res.is_error;
            let speak_text = res.content.clone();

            s.chat.messages.write().unwrap().push(ChatMessage {
                role: "assistant",
                content: res.content,
                provider: Some(provider),
                at: Instant::now(),
            });
            trim_transcript(&mut s);
            s.chat.loading = false;
            s.chat.stream_text.write().unwrap().clear();
            s.pet_override = Some(PetState::Speaking);
            (speak, speak_text)
        };
        persist(shared);
        if speak {
            let voice = shared.lock().unwrap().settings.tts_voice.clone();
            crate::tts::speak_async(speak_text, voice);
        }
        ctx.request_repaint();
    }
}

/// Call once per frame from the root app to show the chat window.
pub fn show(ctx: &egui::Context, shared: super::Shared) {
    ctx.show_viewport_deferred(
        ViewportId::from_hash_of("dex_chat"),
        builder(),
        move |ctx, _class| {
            crate::theme::apply(ctx);

            // Fast lock-free delta drainage
            drain_stream(ctx, &shared);

            // Initial positioning next to the pet
            let (needs_position, pet_rect, pet_ppp) = {
                let s = shared.lock().unwrap();
                (s.open_chat && !s.chat_positioned, s.pet_rect, s.pet_ppp)
            };
            if needs_position && pet_rect.width() > 0.0 && pet_rect.height() > 0.0 {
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

            if ctx.input(|i| i.viewport().close_requested()) || ctx.input(|i| i.key_pressed(Key::Escape)) {
                close_window(ctx, &shared);
                return;
            }

            // ── Top Header ──
            TopBottomPanel::top("chat_header")
                .frame(
                    Frame::default()
                        .fill(BG_HEADER)
                        .stroke(Stroke::new(1.0_f32, BORDER_MAIN))
                        .inner_margin(Margin::symmetric(12, 9)),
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

            // ── Bottom Input Row ──
            TopBottomPanel::bottom("chat_input")
                .frame(
                    Frame::default()
                        .fill(BG_HEADER)
                        .stroke(Stroke::new(1.0_f32, BORDER_MAIN))
                        .inner_margin(Margin::symmetric(10, 8)),
                )
                .show(ctx, |ui| input_row(ui, ctx, &shared));

            // ── Central Transcript ──
            CentralPanel::default()
                .frame(Frame::default().fill(BG_PANEL).inner_margin(12.0))
                .show(ctx, |ui| {
                    message_list(ui, &shared);
                });
        },
    );
}

fn close_window(ctx: &egui::Context, shared: &super::Shared) {
    let mut s = shared.lock().unwrap();
    s.open_chat = false;
    s.chat_positioned = false;
    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
}

/// Push user message, evaluate offline commands or dispatch to LLM via lock-free stream.
pub fn submit(shared: &super::Shared, text: String) {
    if shared.lock().unwrap().chat.loading {
        return;
    }
    let text = text.trim().to_string();
    if text.is_empty() {
        return;
    }
    let system_control = shared.lock().unwrap().settings.system_control;

    // Record user message
    {
        let mut s = shared.lock().unwrap();
        s.chat.messages.write().unwrap().push(ChatMessage {
            role: "user",
            content: text.clone(),
            provider: None,
            at: Instant::now(),
        });
        trim_transcript(&mut s);
        s.chat.input.clear();
    }
    persist(shared);

    // Fast local command path
    let effect = crate::command::execute(&text, system_control);
    if effect != crate::command::Effect::Passthrough {
        shared.lock().unwrap().chat.loading = false;
        super::apply_effect(shared, effect);
        return;
    }

    // Background LLM path with non-blocking mpsc channel
    let (tx, rx): (Sender<String>, Receiver<String>) = channel();
    let (settings, history) = {
        let mut s = shared.lock().unwrap();
        s.chat.loading = true;
        s.chat.delta_rx = Some(rx);
        s.chat.stream_text.write().unwrap().clear();
        s.pet_override = Some(PetState::Thinking);

        let settings = s.settings.clone();
        let hist: Vec<(String, String)> = s
            .chat
            .messages
            .read()
            .unwrap()
            .iter()
            .filter(|m| m.role == "user" || m.role == "assistant")
            .map(|m| (m.role.to_string(), m.content.clone()))
            .collect();
        (settings, hist)
    };

    let shared_task = shared.clone();
    tokio::spawn(async move {
        let outcome = ai::stream_chat(&settings, &history, move |delta| {
            let _ = tx.send(delta);
        })
        .await;
        shared_task.lock().unwrap().chat.result = Some(outcome);
    });
}

fn header(ui: &mut egui::Ui, ctx: &egui::Context, shared: &super::Shared) {
    ui.horizontal(|ui| {
        ui.label(RichText::new("Dex").strong().size(14.0).color(egui::Color32::WHITE));

        // Provider badge
        let (provider, model) = {
            let s = shared.lock().unwrap();
            (s.settings.provider.clone(), s.settings.model.clone())
        };
        let tag = if model.is_empty() {
            providers::display(&provider)
        } else {
            format!("{} : {model}", providers::display(&provider))
        };
        Frame::default()
            .fill(egui::Color32::from_rgb(0x24, 0x29, 0x38))
            .corner_radius(8)
            .inner_margin(Margin::symmetric(7, 3))
            .show(ui, |ui| {
                ui.label(RichText::new(tag).size(11.0).color(egui::Color32::from_rgb(0xa0, 0xa8, 0xc0)));
            });

        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
            if crate::icons::icon_button(ui, crate::icons::Icon::Close, 22.0, "Close") {
                close_window(ctx, shared);
            }

            if crate::icons::icon_button(ui, crate::icons::Icon::Trash, 22.0, "Clear history") {
                let mut s = shared.lock().unwrap();
                s.chat.messages.write().unwrap().clear();
                s.chat.trimmed = false;
                persist(shared);
            }

            // Voice Listening / PTT indicator
            let (listening, voice_language) = {
                let s = shared.lock().unwrap();
                (s.voice_listening, s.settings.voice_language.clone())
            };
            let lang_label = crate::voice::model_spec(&voice_language).label;
            if listening {
                let (level, label) = {
                    let s = shared.lock().unwrap();
                    let mut label = if s.voice_partial.trim().is_empty() {
                        format!("{lang_label} : Listening...")
                    } else {
                        format!("{lang_label} : {}", s.voice_partial)
                    };
                    if label.chars().count() > 22 {
                        label = label.chars().take(22).collect::<String>() + "...";
                    }
                    (s.voice_level, label)
                };
                Frame::default()
                    .fill(ACCENT)
                    .corner_radius(8)
                    .inner_margin(Margin::symmetric(7, 3))
                    .show(ui, |ui| {
                        ui.label(RichText::new(label).size(11.0).color(egui::Color32::WHITE));
                        let bar_w = 48.0;
                        let filled = (level * 3.0).round() as usize;
                        let (rect, _) = ui.allocate_exact_size(egui::vec2(bar_w, 4.0), egui::Sense::hover());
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

            let hint = format!("Voice listening ({lang_label})");
            let mic_clicked = if listening {
                crate::icons::icon_button(ui, crate::icons::Icon::Stop, 24.0, &hint)
            } else {
                crate::icons::icon_button(ui, crate::icons::Icon::Mic, 24.0, &hint)
            };
            if mic_clicked {
                shared.lock().unwrap().voice_toggle_request = true;
            }
        });
    });
}

fn message_list(ui: &mut egui::Ui, shared: &super::Shared) {
    let (msgs, loading, stream_text, trimmed) = {
        let s = shared.lock().unwrap();
        (
            s.chat.messages.clone(),
            s.chat.loading,
            s.chat.stream_text.clone(),
            s.chat.trimmed,
        )
    };

    ScrollArea::vertical()
        .auto_shrink([false, false])
        .stick_to_bottom(true)
        .show(ui, |ui| {
            if trimmed {
                ui.add_space(2.0);
                ui.label(RichText::new("Showing last 200 messages").size(10.5).weak());
                ui.add_space(6.0);
            }
            if msgs.read().unwrap().is_empty() && !loading {
                welcome_card(ui, shared);
            } else {
                let msgs_guard = msgs.read().unwrap();
                let stream_guard = stream_text.read().unwrap();
                for m in msgs_guard.iter() {
                    bubble(ui, m);
                    ui.add_space(10.0);
                }
                if loading {
                    if stream_guard.is_empty() {
                        typing_card(ui);
                    } else {
                        streaming_card(ui, stream_guard.as_str());
                    }
                }
            }
            ui.add_space(4.0);
        });
}

fn welcome_card(ui: &mut egui::Ui, shared: &super::Shared) {
    ui.add_space(20.0);
    ui.vertical_centered(|ui| {
        Frame::default()
            .fill(BG_HEADER)
            .stroke(Stroke::new(1.0_f32, BORDER_MAIN))
            .corner_radius(14)
            .inner_margin(Margin::symmetric(18, 16))
            .show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new("Dex Desktop Assistant").size(16.0).strong().color(egui::Color32::WHITE));
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new("How can I help you today? Type below or pick a quick start:")
                            .size(12.0)
                            .color(egui::Color32::from_rgb(0xa0, 0xa8, 0xc0)),
                    );
                    ui.add_space(12.0);
                    for s in SUGGESTIONS {
                        if suggestion_chip(ui, s) {
                            submit(shared, (*s).to_string());
                        }
                        ui.add_space(4.0);
                    }
                });
            });
    });
}

fn suggestion_chip(ui: &mut egui::Ui, label: &str) -> bool {
    ui.add(
        egui::Button::new(
            RichText::new(label)
                .size(11.5)
                .color(egui::Color32::from_rgb(0xe0, 0xe4, 0xf0)),
        )
        .fill(BG_INPUT)
        .stroke(Stroke::new(1.0_f32, BORDER_MAIN))
        .corner_radius(10)
        .min_size(egui::vec2(ui.available_width(), 26.0)),
    )
    .clicked()
}

fn bubble(ui: &mut egui::Ui, m: &ChatMessage) {
    let is_user = m.role == "user";
    let time = when_label(m.at);

    if is_user {
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(Align::Min), |ui| {
                Frame::default()
                    .fill(USER_BUBBLE)
                    .stroke(Stroke::new(1.0_f32, egui::Color32::from_rgba_premultiplied(167, 139, 250, 40)))
                    .corner_radius(CornerRadius::same(12))
                    .inner_margin(Margin::symmetric(12, 8))
                    .show(ui, |ui| {
                        ui.add(egui::Label::new(RichText::new(&m.content).color(egui::Color32::WHITE)).wrap_mode(egui::TextWrapMode::Wrap));
                    });
                ui.label(RichText::new(time).size(10.0).color(egui::Color32::from_rgb(0x70, 0x78, 0x90)));
            });
        });
    } else {
        ui.horizontal_top(|ui| {
            pet_avatar(ui);
            ui.vertical(|ui| {
                Frame::default()
                    .fill(ASSIST_BUBBLE)
                    .stroke(Stroke::new(1.0_f32, ASSIST_BORDER))
                    .corner_radius(CornerRadius::same(12))
                    .inner_margin(Margin::symmetric(12, 8))
                    .show(ui, |ui| {
                        render_formatted_content(ui, &m.content);
                    });
                ui.horizontal(|ui| {
                    if let Some(provider_id) = &m.provider {
                        Frame::default()
                            .fill(egui::Color32::from_rgb(0x22, 0x27, 0x35))
                            .corner_radius(6)
                            .inner_margin(Margin::symmetric(6, 2))
                            .show(ui, |ui| {
                                ui.label(RichText::new(providers::display(provider_id)).size(10.0).color(egui::Color32::from_rgb(0x90, 0x98, 0xb0)));
                            });
                    }
                    ui.label(RichText::new(time).size(10.0).color(egui::Color32::from_rgb(0x70, 0x78, 0x90)));
                });
            });
        });
    }
}

/// Formatted markdown-like parser: splits code blocks, tool badges, and text.
fn render_formatted_content(ui: &mut egui::Ui, text: &str) {
    let mut in_code_block = false;
    let mut code_buffer = String::new();

    for line in text.lines() {
        if line.starts_with("```") {
            if in_code_block {
                let code = code_buffer.clone();
                Frame::default()
                    .fill(CODE_BG)
                    .stroke(Stroke::new(1.0_f32, BORDER_MAIN))
                    .corner_radius(8)
                    .inner_margin(Margin::symmetric(8, 6))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Code").size(10.0).color(ACCENT));
                            ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                                if ui.small_button("Copy").clicked() {
                                    let _ = crate::clipboard::write_clipboard_text(&code);
                                }
                            });
                        });
                        ui.add(egui::Label::new(RichText::new(&code).monospace().size(11.5).color(egui::Color32::from_rgb(0xcc, 0xd4, 0xe8))).wrap_mode(egui::TextWrapMode::Wrap));
                    });
                code_buffer.clear();
                in_code_block = false;
            } else {
                in_code_block = true;
            }
            continue;
        }

        if in_code_block {
            if !code_buffer.is_empty() {
                code_buffer.push('\n');
            }
            code_buffer.push_str(line);
        } else if line.starts_with("[Tool") || line.starts_with("[Action") || line.starts_with("[Vision") || line.starts_with("[Memory") {
            Frame::default()
                .fill(TOOL_BG)
                .stroke(Stroke::new(1.0_f32, TOOL_BORDER))
                .corner_radius(6)
                .inner_margin(Margin::symmetric(7, 3))
                .show(ui, |ui| {
                    ui.label(RichText::new(line).size(11.0).color(egui::Color32::from_rgb(0xdd, 0xd5, 0xf5)));
                });
        } else {
            ui.add(egui::Label::new(RichText::new(line).size(12.5).color(egui::Color32::from_rgb(0xe6, 0xe8, 0xee))).wrap_mode(egui::TextWrapMode::Wrap));
        }
    }

    if in_code_block && !code_buffer.is_empty() {
        let code = code_buffer;
        Frame::default()
            .fill(CODE_BG)
            .stroke(Stroke::new(1.0_f32, BORDER_MAIN))
            .corner_radius(8)
            .inner_margin(Margin::symmetric(8, 6))
            .show(ui, |ui| {
                ui.add(egui::Label::new(RichText::new(&code).monospace().size(11.5).color(egui::Color32::from_rgb(0xcc, 0xd4, 0xe8))).wrap_mode(egui::TextWrapMode::Wrap));
            });
    }
}

fn typing_card(ui: &mut egui::Ui) {
    ui.horizontal_top(|ui| {
        pet_avatar(ui);
        ui.vertical(|ui| {
            Frame::default()
                .fill(ASSIST_BUBBLE)
                .stroke(Stroke::new(1.0_f32, ASSIST_BORDER))
                .corner_radius(CornerRadius::same(12))
                .inner_margin(Margin::symmetric(12, 8))
                .show(ui, |ui| {
                    ui.label(RichText::new("Thinking...").italics().color(egui::Color32::from_rgb(0x90, 0x98, 0xb0)));
                });
        });
    });
}

fn streaming_card(ui: &mut egui::Ui, text: &str) {
    ui.horizontal_top(|ui| {
        pet_avatar(ui);
        ui.vertical(|ui| {
            Frame::default()
                .fill(ASSIST_BUBBLE)
                .stroke(Stroke::new(1.0_f32, ASSIST_BORDER))
                .corner_radius(CornerRadius::same(12))
                .inner_margin(Margin::symmetric(12, 8))
                .show(ui, |ui| {
                    let blink = (ui.input(|i| i.time) as u32 / 8).is_multiple_of(2);
                    let cursor = if blink { "|" } else { " " };
                    render_formatted_content(ui, &format!("{text}{cursor}"));
                });
        });
    });
}

fn pet_avatar(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(22.0, 22.0), egui::Sense::hover());
    let p = ui.painter();
    let c = rect.center();
    p.circle_filled(c, 11.0, ACCENT);
    p.circle_filled(c + egui::vec2(-3.2, -0.5), 1.8, egui::Color32::from_rgb(0x20, 0x15, 0x38));
    p.circle_filled(c + egui::vec2(3.2, -0.5), 1.8, egui::Color32::from_rgb(0x20, 0x15, 0x38));
}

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

fn input_row(ui: &mut egui::Ui, ctx: &egui::Context, shared: &super::Shared) {
    let (input, loading) = {
        let s = shared.lock().unwrap();
        (s.chat.input.clone(), s.chat.loading)
    };
    let mut buf = input;

    ui.horizontal(|ui| {
        let edit = ui.add(
            TextEdit::singleline(&mut buf)
                .hint_text("Ask Dex anything...")
                .margin(Margin::symmetric(10, 7))
                .desired_width(ui.available_width() - 44.0)
                .interactive(!loading),
        );
        let enter = edit.lost_focus() && ctx.input(|i| i.key_pressed(Key::Enter));
        let clicked = ui
            .add(
                egui::Button::new(RichText::new(if loading { "..." } else { "->" }).size(15.0).strong().color(egui::Color32::WHITE))
                    .fill(if loading { egui::Color32::from_rgb(0x35, 0x3b, 0x50) } else { ACCENT })
                    .corner_radius(16)
                    .min_size(egui::vec2(32.0, 32.0)),
            )
            .clicked();

        if (enter || clicked) && !buf.trim().is_empty() && !loading {
            let text = buf.trim().to_string();
            submit(shared, text);
            ctx.request_repaint();
        } else {
            let mut s = shared.lock().unwrap();
            if buf != s.chat.input {
                s.chat.input = buf;
            }
        }
    });
}
