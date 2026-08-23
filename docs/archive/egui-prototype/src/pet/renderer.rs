//! Pet renderer — draws an original "Null Wisp" with egui shapes.
//!
//! An original vector recreation of the OpenPets Null Wisp (used strictly as a
//! visual reference): a small purple shadow wisp with a soft flame silhouette.
//! Fully vector; no image assets. The body is a violet flame/teardrop with a
//! dark shadow core, two glowing lavender-white eyes, and a soft pulsing
//! under-glow. The state-driven expressions (eyes, mouth, body tint, glow)
//! mirror the earlier cat design and are driven by the same animation engine.

use egui::epaint::PathShape;
use egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, Vec2};

use super::animation::PetAnimation;
use super::states::PetState;

/// Palette for the pet (purple shadow wisp).
pub struct PetPalette {
    /// Main wisp body (bright violet).
    pub body: Color32,
    /// Deep violet used for the lower body shading.
    pub body_dark: Color32,
    /// Near-black violet "shadow" core (the wisp's face zone).
    pub core: Color32,
    /// Soft outer glow (translucent violet halo).
    pub glow: Color32,
    /// Glowing eye color (lavender-white).
    pub eye: Color32,
    /// White specular highlight on the eyes / body sheen.
    pub eye_highlight: Color32,
    /// Blush tint (soft pink-violet, translucent).
    pub blush: Color32,
    /// Ember accent used for the listening pulse dots.
    pub ember: Color32,
}

impl Default for PetPalette {
    fn default() -> Self {
        Self {
            body: Color32::from_rgb(0xb0, 0x58, 0xf8), // violet --wisp body
            body_dark: Color32::from_rgb(0x2a, 0x15, 0x58),
            core: Color32::from_rgb(0x14, 0x0a, 0x30),
            glow: Color32::from_rgba_unmultiplied(0xb0, 0x58, 0xf8, 55),
            eye: Color32::from_rgb(0xf0, 0xe6, 0xff), // lavender-white glow
            eye_highlight: Color32::WHITE,
            blush: Color32::from_rgba_unmultiplied(0xe0, 0x9a, 0xff, 90),
            ember: Color32::from_rgb(0xd8, 0xb4, 0xfe),
        }
    }
}

/// View-model: where to center the pet and how big to draw it.
pub struct PetRenderView {
    pub center: Pos2,
    pub scale: f32,
}

/// Draw the pet at the given center/scale using an animation + palette.
pub fn draw_pet(
    painter: &Painter,
    view: PetRenderView,
    anim: &PetAnimation,
    palette: &PetPalette,
) -> Rect {
    let c = view.center;
    let s = view.scale;
    // Perfect square viewBox 0..100 mapped to s points per unit.
    let u = |x: f32, y: f32| Pos2::new(c.x + (x - 50.0) * s, c.y + (y - 50.0) * s);

    // 0..1 oscillator for the flame flicker + glow pulse.
    let phase = anim.bob_phase();
    // -1..1 flicker factor (breathing + tip sway).
    let flicker = (phase - 0.5) * 2.0;
    // Vertical bob applied to the whole body (slight).
    let bob = anim.bob_offset() * 0.4;

    let (body_color, glow_color, glow_r) = match anim.state {
        PetState::Sleeping => (
            lighten(palette.body, -32),
            Color32::from_rgba_unmultiplied(0x70, 0x38, 0xb0, 28),
            0.7,
        ),
        PetState::Error => (
            lighten(palette.body, -25),
            Color32::from_rgba_unmultiplied(0x90, 0x48, 0xc8, 40),
            0.85,
        ),
        PetState::Thinking => (lighten(palette.body, 10), palette.glow, 1.0),
        PetState::Working => (lighten(palette.body, 16), palette.glow, 1.1),
        PetState::Listening => (lighten(palette.body, 12), palette.glow, 1.05),
        PetState::Happy => (lighten(palette.body, 6), palette.glow, 1.1),
        PetState::Speaking => (lighten(palette.body, 4), palette.glow, 1.05),
        _ => (palette.body, palette.glow, 1.0),
    };

    // ── Soft outer halo (pulses gently) ──
    let halo_r = 34.0 * s * (1.0 + flicker * 0.04) * glow_r;
    paint_ellipse(painter, u(50.0, 50.0 + bob), halo_r, halo_r * 1.05, glow_color);

    // ── Body: flame/teardrop silhouette ──
    // Left side (bottom tip → top tip), then mirrored right side. Flicker
    // sways the flame tip and breathes the body slightly.
    let tip_sway = flicker * 1.4;
    let breathe = 1.0 + flicker * 0.05;
    let left: [(f32, f32); 15] = [
        (0.0, 82.0),      // bottom tip
        (5.0, 76.0),
        (11.0, 70.0),
        (16.0, 64.0),
        (20.0, 58.0),
        (22.5, 52.0),
        (23.0, 46.0),     // widest
        (21.5, 40.0),
        (18.0, 35.0),
        (14.0, 31.0),
        (10.0, 27.5),
        (6.0, 24.5),
        (3.0, 22.0),
        (1.2, 19.5),
        (0.0, 17.5),      // top tip
    ];
    let mut pts: Vec<Pos2> = Vec::with_capacity(2 * left.len());
    for (dx, y) in left {
        // Tip sway applies strongest near the top; breathe applies to width.
        let t = ((82.0 - y) / (82.0 - 17.5)).clamp(0.0, 1.0); // 0 bottom, 1 top
        let sway = tip_sway * t * t;
        pts.push(u(50.0 + dx * breathe * s, y + bob + sway * 0.6));
    }
    for (dx, y) in left.iter().rev().skip(1) {
        let t = ((82.0 - y) / (82.0 - 17.5)).clamp(0.0, 1.0);
        let sway = tip_sway * t * t;
        pts.push(u(50.0 - dx * breathe * s, y + bob + sway * 0.6));
    }
    painter.add(Shape::Path(PathShape {
        points: pts,
        closed: true,
        fill: body_color,
        stroke: Stroke::NONE.into(),
    }));

    // ── Lower body shading (deep violet) ──
    paint_ellipse(painter, u(50.0, 68.0 + bob), 16.0 * s, 11.0 * s, palette.body_dark);

    // ── Highlight sheen (upper-left, translucent white) ──
    paint_ellipse(
        painter,
        u(39.0, 33.0 + bob),
        8.0 * s,
        3.5 * s,
        Color32::from_rgba_unmultiplied(0xff, 0xff, 0xff, 45),
    );

    // ── Shadow face core (dark zone in the upper-middle) ──
    let face_y = 43.0 + bob;
    paint_ellipse(painter, u(50.0, face_y), 12.5 * s, 9.5 * s, palette.core);

    // ── Eyes (state-driven, glowing) ──
    let eye_glow_r = 3.4 * s;
    let eye_y = if anim.blink_on {
        face_y + 1.0
    } else {
        face_y - 1.2
    };
    let eye_ry = if anim.blink_on { 0.8 } else { 1.7 };
    match anim.state {
        PetState::Listening => {
            // Listening: eyes look slightly up (eager) with a brighter glow.
            let up = face_y - 3.0;
            for ex in [41.0f32, 59.0] {
                paint_ellipse(
                    painter,
                    u(ex, up),
                    eye_glow_r * 1.5,
                    eye_glow_r * 1.5 * 0.7,
                    Color32::from_rgba_unmultiplied(0xf0, 0xe6, 0xff, 70),
                );
                paint_ellipse(painter, u(ex, up), 2.2 * s, 1.6 * s, palette.eye);
                paint_circle(painter, u(ex + 0.8, up - 0.9), 0.8 * s, palette.eye_highlight);
            }
        }
        PetState::Sleeping => {
            // Sleeping: closed "U" curves, dim glow.
            paint_stroke(painter, u(39.5, face_y + 0.5), u(43.0, face_y + 1.6), 1.2, palette.eye);
            paint_stroke(painter, u(57.0, face_y + 1.6), u(60.5, face_y + 0.5), 1.2, palette.eye);
        }
        PetState::Happy => {
            // Happy: downward-arc "closed smile" eyes.
            paint_arc(painter, u(41.5, face_y), 2.0, true, palette.eye);
            paint_arc(painter, u(58.5, face_y), 2.0, true, palette.eye);
        }
        PetState::Error => {
            // Error: X eyes.
            for ex in [41.0f32, 59.0] {
                paint_stroke(painter, u(ex - 1.2, face_y - 1.4), u(ex + 1.2, face_y + 1.4), 1.4, palette.eye);
                paint_stroke(painter, u(ex - 1.2, face_y + 1.4), u(ex + 1.2, face_y - 1.4), 1.4, palette.eye);
            }
        }
        _ => {
            // Normal glowing eyes with a specular highlight dot.
            for ex in [41.0f32, 59.0] {
                paint_ellipse(
                    painter,
                    u(ex, eye_y),
                    eye_glow_r * 1.4,
                    eye_glow_r * 1.4 * 0.7,
                    Color32::from_rgba_unmultiplied(0xf0, 0xe6, 0xff, 60),
                );
                paint_ellipse(painter, u(ex, eye_y), 2.2 * s, eye_ry * s, palette.eye);
                if !anim.blink_on {
                    paint_circle(painter, u(ex + 0.8, eye_y - 0.9), 0.8 * s, palette.eye_highlight);
                }
            }
        }
    }

    // ── Mouth (inside the shadow core) ──
    let mouth_y = face_y + 3.4;
    match anim.state {
        PetState::Happy | PetState::Speaking => {
            paint_arc(painter, u(50.0, mouth_y - 0.5), 2.6, false, palette.eye);
        }
        PetState::Error => {
            paint_arc(painter, u(50.0, mouth_y + 0.5), 2.6, true, palette.eye);
        }
        PetState::Sleeping => {
            paint_arc(painter, u(50.0, mouth_y), 1.2, false, palette.eye);
        }
        _ => {
            // Wisp "ω" mouth: two small arcs side by side.
            paint_arc(painter, u(47.6, mouth_y), 1.5, false, palette.eye);
            paint_arc(painter, u(52.4, mouth_y), 1.5, false, palette.eye);
        }
    }

    // ── Blush ──
    if !matches!(anim.state, PetState::Error | PetState::Sleeping) {
        paint_circle(painter, u(34.0, face_y + 3.0), 3.4 * s, palette.blush);
        paint_circle(painter, u(66.0, face_y + 3.0), 3.4 * s, palette.blush);
    }

    // ── Under-glow (soft violet pool beneath the wisp, pulsing) ──
    let pool_r = 15.0 * s * (1.0 + flicker * 0.1);
    paint_ellipse(
        painter,
        u(50.0, 84.0 + bob * 0.5),
        pool_r,
        pool_r * 0.35,
        glow_color,
    );

    // ── Listening pulse: three ember dots under the pet ──
    if anim.state == PetState::Listening {
        let wave = phase;
        for (dx, factor) in [(-8.0f32, 0.35f32), (0.0, 0.75), (8.0, 0.45)] {
            let r = (2.2 + wave * 2.0) * s * factor;
            paint_circle(painter, u(50.0 + dx, 95.0), r, palette.ember);
        }
    }

    // Return the bounding area the pet occupies (rough square).
    Rect::from_center_size(c, Vec2::splat(72.0 * s))
}

fn lighten(c: Color32, amount: i32) -> Color32 {
    let f = |v: u8| ((v as i32) + amount).clamp(0, 255) as u8;
    Color32::from_rgb(f(c.r()), f(c.g()), f(c.b()))
}

fn paint_circle(painter: &Painter, center: Pos2, radius: f32, fill: Color32) {
    if radius <= 0.0 {
        return;
    }
    painter.add(Shape::circle_filled(center, radius, fill));
}

fn paint_ellipse(painter: &Painter, center: Pos2, rx: f32, ry: f32, fill: Color32) {
    if rx <= 0.0 || ry <= 0.0 {
        return;
    }
    painter.add(Shape::ellipse_filled(center, egui::vec2(rx, ry), fill));
}

fn paint_stroke(painter: &Painter, a: Pos2, b: Pos2, width: f32, color: Color32) {
    painter.add(Shape::line_segment([a, b], Stroke::new(width, color)));
}

/// Draw an arc. `frown=true` renders the arc opening downward (frown), `false`
/// a smile/arch (the "ω" mouth uses two small arches).
fn paint_arc(painter: &Painter, center: Pos2, radius: f32, frown: bool, color: Color32) {
    let points: Vec<Pos2> = (0..=12)
        .map(|i| {
            let t = i as f32 / 12.0;
            let angle = std::f32::consts::PI * t; // 0..PI
            let base_y = if frown { radius } else { 0.0 };
            let x = center.x + (t * 2.0 - 1.0) * radius;
            let y = center.y + base_y - angle.sin() * radius;
            Pos2::new(x, y)
        })
        .collect();
    painter.add(Shape::line(points, Stroke::new(1.2_f32, color)));
}
