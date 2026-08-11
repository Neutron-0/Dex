//! Global theme — dark, rounded, Dex-branded.
//!
//! egui's defaults are near-square, flat widgets, which made the UI look
//! unfinished. This applies one consistent rounded dark theme (violet accent on
//! deep purple) to *every* widget class, so buttons, combo boxes, text edits,
//! sliders and menus all match.

use eframe::egui;

/// Apply the theme to a context. Called on the root context at startup and
/// again inside every child-viewport closure (child viewports don't inherit
/// the root's visuals automatically in eframe 0.31).
pub fn apply(ctx: &egui::Context) {
    let mut v = egui::Visuals::dark();

    // ── Rounded corners everywhere ──
    let radius = egui::CornerRadius::same(8);
    for w in [
        &mut v.widgets.noninteractive,
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
    ] {
        w.corner_radius = radius;
    }
    v.window_corner_radius = egui::CornerRadius::same(12);
    v.menu_corner_radius = egui::CornerRadius::same(10);

    // ── Palette: deep purple surfaces, violet accent ──
    v.panel_fill = c(0x1a, 0x14, 0x24);
    v.window_fill = c(0x1f, 0x18, 0x30);
    v.extreme_bg_color = c(0x0f, 0x0b, 0x18);
    v.override_text_color = Some(c(0xe9, 0xe4, 0xf6));
    v.selection.bg_fill = c(0x8b, 0x5c, 0xf6);
    v.selection.stroke = egui::Stroke::NONE;
    v.hyperlink_color = c(0xc4, 0xb5, 0xfd);

    // ── Widget states ──
    v.widgets.noninteractive.bg_fill = c(0x24, 0x1d, 0x35);
    v.widgets.noninteractive.fg_stroke = egui::Stroke::new(BORDER, c(0xb9, 0xae, 0xd4));
    v.widgets.noninteractive.bg_stroke = egui::Stroke::new(BORDER, c(0x33, 0x2a, 0x4d));

    v.widgets.inactive.weak_bg_fill = c(0x2a, 0x21, 0x40);
    v.widgets.inactive.bg_fill = c(0x2a, 0x21, 0x40);
    v.widgets.inactive.fg_stroke = egui::Stroke::new(BORDER, c(0xdd, 0xd4, 0xf2));
    v.widgets.inactive.bg_stroke = egui::Stroke::new(BORDER, c(0x45, 0x3a, 0x63));

    v.widgets.hovered.weak_bg_fill = c(0x37, 0x2d, 0x54);
    v.widgets.hovered.bg_fill = c(0x37, 0x2d, 0x54);
    v.widgets.hovered.fg_stroke = egui::Stroke::new(1.5_f32, egui::Color32::WHITE);
    v.widgets.hovered.bg_stroke = egui::Stroke::new(BORDER, c(0x4d, 0x40, 0x6e));

    v.widgets.active.weak_bg_fill = c(0x6d, 0x28, 0xd9);
    v.widgets.active.bg_fill = c(0x6d, 0x28, 0xd9);
    v.widgets.active.fg_stroke = egui::Stroke::new(1.5_f32, egui::Color32::WHITE);

    ctx.set_visuals(v);

    // ── Spacing / layout ──
    let mut s = (*ctx.style()).clone();
    s.spacing.item_spacing = egui::vec2(8.0, 8.0);
    s.spacing.button_padding = egui::vec2(12.0, 6.0);
    s.spacing.window_margin = egui::Margin::same(8);
    s.spacing.slider_width = 120.0;
    s.spacing.combo_width = 0.0; // combo buttons size to content
    ctx.set_style(s);
}

const BORDER: f32 = 1.0;

fn c(r: u8, g: u8, b: u8) -> egui::Color32 {
    egui::Color32::from_rgb(r, g, b)
}
