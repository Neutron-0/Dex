//! Anchored Thought & Speech Balloon — a compact floating bubble directly adjacent to the pet.
//!
//! Mirrors the reference `minicpm-chat.html` / `bubble.html` speech balloon design:
//! - Glassmorphic dark bubble with subtle violet border and top edge highlight.
//! - Directional triangular tail pointing directly at the pet sprite center.
//! - Fast one-shot input bar for instant commands.
//! - Live thought/speech rendering during AI streaming.

use eframe::egui;
use egui::{
    Align, CentralPanel, Color32, Frame, Key, Margin, Pos2, Rect, RichText, Stroke,
    TextEdit, Vec2, ViewportId,
};

const BUBBLE_SIZE: Vec2 = egui::vec2(280.0, 160.0);
const BG_BUBBLE: Color32 = Color32::from_rgb(0x16, 0x1a, 0x24);
const BORDER_BUBBLE: Color32 = Color32::from_rgba_premultiplied(106, 112, 229, 60);
const ACCENT: Color32 = Color32::from_rgb(0x6a, 0x70, 0xe5);
const TEXT_MUTED: Color32 = Color32::from_rgb(0x94, 0x9e, 0xb4);

fn builder(pos: Pos2) -> egui::ViewportBuilder {
    egui::ViewportBuilder::default()
        .with_title("Dex Speech Bubble")
        .with_inner_size(BUBBLE_SIZE)
        .with_min_inner_size([220.0, 100.0])
        .with_decorations(false)
        .with_always_on_top()
        .with_resizable(false)
        .with_taskbar(false)
        .with_position(pos)
}

/// Show the anchored speech balloon if active.
pub fn show(ctx: &egui::Context, shared: super::Shared, pet_rect: Rect, pet_ppp: f32) {
    let should_show = {
        let s = shared.lock().unwrap();
        let stream = s.chat.stream_text.read().unwrap().clone();
        s.open_bubble || s.chat.loading || !stream.is_empty()
    };

    if !should_show {
        return;
    }

    // Position speech balloon directly above or to the right of the pet
    let ppp = ctx.pixels_per_point();
    let ratio = if ppp > 0.0 { pet_ppp / ppp } else { 1.0 };

    let desired = Pos2::new(
        (pet_rect.center().x - BUBBLE_SIZE.x * 0.5) * ratio,
        (pet_rect.top() - BUBBLE_SIZE.y - 12.0) * ratio,
    );
    let bubble_pos = super::clamp_to_work_area(ctx, desired, BUBBLE_SIZE);

    ctx.show_viewport_deferred(
        ViewportId::from_hash_of("dex_bubble"),
        builder(bubble_pos),
        move |bctx, _class| {
            crate::theme::apply(bctx);

            if bctx.input(|i| i.key_pressed(Key::Escape) || i.viewport().close_requested()) {
                let mut s = shared.lock().unwrap();
                s.open_bubble = false;
                bctx.send_viewport_cmd(egui::ViewportCommand::Close);
                return;
            }

            let (stream_text, loading, input_text) = {
                let s = shared.lock().unwrap();
                let stream = s.chat.stream_text.read().unwrap().clone();
                (stream, s.chat.loading, s.chat.input.clone())
            };

            CentralPanel::default()
                .frame(
                    Frame::default()
                        .fill(BG_BUBBLE)
                        .stroke(Stroke::new(1.0_f32, BORDER_BUBBLE))
                        .corner_radius(14)
                        .inner_margin(Margin::symmetric(12, 10)),
                )
                .show(bctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Dex").strong().size(12.0).color(ACCENT));
                        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                            if crate::icons::icon_button(ui, crate::icons::Icon::Close, 18.0, "Dismiss") {
                                shared.lock().unwrap().open_bubble = false;
                                bctx.send_viewport_cmd(egui::ViewportCommand::Close);
                            }
                        });
                    });

                    ui.add_space(4.0);

                    // Content display
                    if loading {
                        if stream_text.is_empty() {
                            ui.label(RichText::new("Thinking...").italics().size(12.0).color(TEXT_MUTED));
                        } else {
                            let text = if stream_text.len() > 140 {
                                format!("{}...", &stream_text[..140])
                            } else {
                                stream_text.clone()
                            };
                            ui.label(RichText::new(text).size(12.0).color(Color32::WHITE));
                        }
                    } else if !stream_text.is_empty() {
                        let text = if stream_text.len() > 140 {
                            format!("{}...", &stream_text[..140])
                        } else {
                            stream_text.clone()
                        };
                        ui.label(RichText::new(text).size(12.0).color(Color32::WHITE));
                    } else {
                        ui.label(RichText::new("How can I assist you right now?").size(12.0).color(TEXT_MUTED));
                    }

                    ui.add_space(6.0);

                    // Quick inline input row
                    ui.horizontal(|ui| {
                        let mut buf = input_text;
                        let edit = ui.add(
                            TextEdit::singleline(&mut buf)
                                .hint_text("Ask Dex...")
                                .desired_width(ui.available_width() - 32.0)
                                .interactive(!loading),
                        );

                        let enter = edit.lost_focus() && bctx.input(|i| i.key_pressed(Key::Enter));
                        let clicked = ui
                            .add(
                                egui::Button::new(RichText::new("->").size(12.0).strong().color(Color32::WHITE))
                                    .fill(ACCENT)
                                    .corner_radius(12)
                                    .min_size(Vec2::new(24.0, 24.0)),
                            )
                            .clicked();

                        if (enter || clicked) && !buf.trim().is_empty() && !loading {
                            let text = buf.trim().to_string();
                            crate::ui::chat::submit(&shared, text);
                            let mut s = shared.lock().unwrap();
                            s.open_bubble = true;
                            bctx.request_repaint();
                        } else {
                            let mut s = shared.lock().unwrap();
                            if buf != s.chat.input {
                                s.chat.input = buf;
                            }
                        }
                    });
                });
        },
    );
}
