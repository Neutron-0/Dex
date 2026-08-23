//! Action Approval Dialog — interactive security gating for high-impact tool execution.

use eframe::egui;
use egui::{Color32, Frame, Margin, RichText, Stroke};

const BG_APPROVAL: Color32 = Color32::from_rgb(0x1a, 0x1d, 0x28);
const BORDER_WARN: Color32 = Color32::from_rgb(0xe0, 0x8a, 0x3c);
const ACCENT: Color32 = Color32::from_rgb(0x6a, 0x70, 0xe5);
const DANGER_RED: Color32 = Color32::from_rgb(0xf0, 0x5a, 0x5a);

/// User approval decision on a sensitive action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApprovalDecision {
    AllowOnce,
    AlwaysAllow,
    Deny,
}

/// Renders an action approval card inside the chat stream.
pub fn render_approval_card(
    ui: &mut egui::Ui,
    action_name: &str,
    target_summary: &str,
) -> Option<ApprovalDecision> {
    let mut decision = None;

    Frame::default()
        .fill(BG_APPROVAL)
        .stroke(Stroke::new(1.0_f32, BORDER_WARN))
        .corner_radius(10)
        .inner_margin(Margin::symmetric(14, 12))
        .show(ui, |ui| {
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Action Confirmation Required").strong().size(12.5).color(BORDER_WARN));
                });

                ui.add_space(4.0);
                ui.label(RichText::new(format!("Dex is requesting permission to execute: {action_name}")).size(11.5).color(Color32::WHITE));
                ui.label(RichText::new(target_summary).monospace().size(11.0).color(Color32::from_rgb(0xd0, 0xd8, 0xec)));

                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.add(egui::Button::new(RichText::new("Allow Once").size(11.0)).fill(ACCENT).corner_radius(6)).clicked() {
                        decision = Some(ApprovalDecision::AllowOnce);
                    }
                    if ui.add(egui::Button::new(RichText::new("Always Allow").size(11.0)).fill(Color32::from_rgb(0x28, 0x2e, 0x42)).corner_radius(6)).clicked() {
                        decision = Some(ApprovalDecision::AlwaysAllow);
                    }
                    if ui.add(egui::Button::new(RichText::new("Deny").size(11.0)).fill(DANGER_RED).corner_radius(6)).clicked() {
                        decision = Some(ApprovalDecision::Deny);
                    }
                });
            });
        });

    decision
}
