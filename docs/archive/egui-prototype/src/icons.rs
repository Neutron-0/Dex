//! Procedurally-drawn vector icons (no emoji glyphs, no image assets).
//!
//! The app renders everything with code (the pet, the tray icon, the UI), so
//! iconography is drawn the same way: small geometric shapes painted into a
//! square. This keeps the UI crisply aligned with the violet "Null Wisp" theme
//! and avoids depending on the OS emoji font (whose rendering varies).

use egui::{pos2, Align2, Color32, FontId, Painter, Rect, RichText, Sense, Stroke, Ui};

/// The small single-line icon set used across menus, headers and buttons.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Chat,
    Settings,
    Mic,
    Stop,
    Trash,
    Close,
}

impl Icon {
    fn color(&self) -> Color32 {
        Color32::from_rgb(0xcf, 0xc9, 0xff) // light violet — matches theme text/icons
    }

    /// Paint this icon centred inside `rect` with a subtle violet stroke.
    pub fn paint(&self, painter: &Painter, rect: Rect) {
        let min = rect.min;
        let s = rect.width();
        // Unit-coordinate helper: (x, y) in 0..=1 → point inside `rect`.
        let p = |x: f32, y: f32| pos2(min.x + x * s, min.y + y * s);
        let stroke = Stroke::new((s * 0.075).max(1.0), self.color());
        let fill = self.color();

        match self {
            Icon::Chat => {
                // Rounded bubble + tail + three dots.
                painter.rect_stroke(
                    Rect::from_min_max(p(0.12, 0.18), p(0.88, 0.74)),
                    0.16 * s,
                    stroke,
                    egui::StrokeKind::Middle,
                );
                painter.add(egui::Shape::convex_polygon(
                    vec![p(0.22, 0.72), p(0.34, 0.72), p(0.26, 0.86)],
                    fill,
                    Stroke::NONE,
                ));
                for (i, cx) in [0.34f32, 0.50, 0.66].iter().enumerate() {
                    let _ = i;
                    painter.circle_filled(p(*cx, 0.44), s * 0.05, fill);
                }
            }
            Icon::Settings => {
                // Gear: thick ring + 8 teeth + inner hub.
                painter.circle_stroke(p(0.5, 0.5), 0.32 * s, stroke);
                for a in [0.0f32, 45.0, 90.0, 135.0, 180.0, 225.0, 270.0, 315.0] {
                    let c = a.cos();
                    let s = a.sin();
                    painter.line_segment(
                        [
                            p(0.5 + 0.32 * c, 0.5 + 0.32 * s),
                            p(0.5 + 0.44 * c, 0.5 + 0.44 * s),
                        ],
                        stroke,
                    );
                }
                painter.circle_stroke(p(0.5, 0.5), 0.14 * s, stroke);
            }
            Icon::Mic => {
                // Capsule body + stand + base bar + a sound arc.
                painter.rect_stroke(
                    Rect::from_min_max(p(0.42, 0.16), p(0.58, 0.56)),
                    0.14 * s * 0.5,
                    stroke,
                    egui::StrokeKind::Middle,
                );
                painter.line_segment([p(0.5, 0.56), p(0.5, 0.74)], stroke);
                painter.line_segment([p(0.40, 0.74), p(0.60, 0.74)], stroke);
                painter.line_segment([p(0.70, 0.22), p(0.70, 0.42)], stroke);
                painter.line_segment([p(0.78, 0.16), p(0.78, 0.48)], stroke);
            }
            Icon::Stop => {
                // Filled rounded square (hard-stop).
                painter.rect_filled(Rect::from_min_max(p(0.26, 0.26), p(0.74, 0.74)), 0.08 * s, fill);
            }
            Icon::Trash => {
                // Bin outline + lid + handle + slats.
                painter.line_segment([p(0.28, 0.30), p(0.72, 0.30)], stroke);
                painter.rect_stroke(
                    Rect::from_min_max(p(0.34, 0.32), p(0.66, 0.80)),
                    0.03 * s,
                    stroke,
                    egui::StrokeKind::Middle,
                );
                painter.rect_stroke(
                    Rect::from_min_max(p(0.43, 0.20), p(0.57, 0.32)),
                    0.03 * s,
                    stroke,
                    egui::StrokeKind::Middle,
                );
                for x in [0.44f32, 0.50, 0.56] {
                    painter.line_segment([p(x, 0.38), p(x, 0.74)], stroke);
                }
            }
            Icon::Close => {
                painter.line_segment([p(0.22, 0.22), p(0.78, 0.78)], stroke);
                painter.line_segment([p(0.78, 0.22), p(0.22, 0.78)], stroke);
            }
        }
    }
}

/// A clickable square icon button. Returns whether it was clicked this frame.
pub fn icon_button(ui: &mut Ui, icon: Icon, size: f32, hint: &str) -> bool {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(size, size), Sense::click());
    if ui.is_rect_visible(rect) {
        if resp.hovered() {
            ui.painter()
                .rect_filled(rect, size * 0.22, Color32::from_rgba_unmultiplied(0x30, 0x2a, 0x48, 90));
        }
        icon.paint(&ui.painter_at(rect), rect.shrink(size * 0.22));
    }
    resp.on_hover_text(hint).clicked()
}

/// Draw an icon then a text label on one line (titles, status notes).
pub fn icon_note(ui: &mut Ui, icon: Icon, text: &str, text_size: f32) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(text_size, text_size), Sense::hover());
        icon.paint(&ui.painter_at(rect), rect.shrink(rect.width() * 0.14));
        ui.label(RichText::new(text).size(text_size).strong());
    });
}

/// A tappable full-width context-menu row: [icon] [text]. Returns click.
pub fn menu_row(ui: &mut Ui, icon: Icon, text: &str) -> bool {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(170.0, 30.0), Sense::click());
    if ui.is_rect_visible(rect) {
        if resp.hovered() {
            ui.painter()
                .rect_filled(rect, 8.0, Color32::from_rgba_unmultiplied(0x3a, 0x31, 0x58, 120));
        }
        let icon_rect = Rect::from_min_size(pos2(rect.min.x + 6.0, rect.min.y + 5.0), egui::vec2(20.0, 20.0));
        icon.paint(&ui.painter_at(icon_rect), icon_rect);
        let labels = ui.painter();
        labels.text(
            pos2(rect.min.x + 34.0, rect.center().y),
            Align2::LEFT_CENTER,
            text,
            FontId::proportional(13.0),
            Color32::from_rgb(0xe8, 0xe6, 0xf4),
        );
    }
    resp.clicked()
}
