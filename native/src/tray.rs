//! System tray — keeps Dex present on the desktop.
//!
//! Provides: a menu (💬 Open Chat / ⚙️ Settings / ✕ Quit Dex), left-click to
//! open chat, and a live icon/tooltip that reflects whether the chat window is
//! active. The icon is drawn procedurally in Dex's brand palette (coral
//! cloud-ball with a face) so it always matches the pet.

use tray_icon::{
    menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem},
    Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent,
};

/// What the user requested from the tray; polled once per frame by the app.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayAction {
    OpenChat,
    OpenSettings,
    Quit,
}

const MENU_CHAT: &str = "open_chat";
const MENU_SETTINGS: &str = "open_settings";
const MENU_QUIT: &str = "quit";

pub struct Tray {
    icon: TrayIcon,
    open_chat: MenuItem,
    settings: MenuItem,
    quit: MenuItem,
    active: Option<bool>,
    tooltip: String,
}

/// Create the tray on the main thread (winit's loop pumps its messages).
pub fn build() -> Option<Tray> {
    let menu = Menu::new();
    let open_chat = MenuItem::with_id(MENU_CHAT, "💬 Open Chat", true, None);
    let settings = MenuItem::with_id(MENU_SETTINGS, "⚙️ Settings", true, None);
    let quit = MenuItem::with_id(MENU_QUIT, "✕ Quit Dex", true, None);
    menu.append_items(&[
        &open_chat,
        &settings,
        &PredefinedMenuItem::separator(),
        &quit,
    ])
    .ok()?;

    let icon = TrayIconBuilder::new()
        .with_icon(pet_icon(false))
        .with_menu(Box::new(menu))
        .with_tooltip("Dex — idle")
        .build()
        .ok()?;

    Some(Tray {
        icon,
        open_chat,
        settings,
        quit,
        active: None,
        tooltip: String::new(),
    })
}

impl Tray {
    /// Drain pending tray/menu events (non-blocking). Returns the most recent
    /// user action, if any.
    pub fn poll(&self) -> Option<TrayAction> {
        // Menu events are explicit choices — handle all of them, last wins.
        let mut action = None;
        while let Ok(event) = MenuEvent::receiver().try_recv() {
            if event.id == *self.open_chat.id() {
                action = Some(TrayAction::OpenChat);
            } else if event.id == *self.settings.id() {
                action = Some(TrayAction::OpenSettings);
            } else if event.id == *self.quit.id() {
                action = Some(TrayAction::Quit);
            }
        }
        if action.is_some() {
            return action;
        }

        // Left-click on the tray icon: open the chat window.
        while let Ok(event) = TrayIconEvent::receiver().try_recv() {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                return Some(TrayAction::OpenChat);
            }
        }
        None
    }

    /// Reflect chat activity: brightens the icon and swaps the tooltip.
    /// No-op unless the state actually changed (avoids spamming Win32).
    pub fn sync(&mut self, active: bool, tooltip: Option<&str>) {
        if self.active != Some(active) {
            self.active = Some(active);
            let _ = self.icon.set_icon(Some(pet_icon(active)));
        }
        let tooltip = tooltip.unwrap_or(if active {
            "Dex — chatting"
        } else {
            "Dex — idle"
        });
        if self.tooltip != tooltip {
            self.tooltip = tooltip.to_string();
            let _ = self.icon.set_tooltip(Some(self.tooltip.clone()));
        }
    }
}

// ─────────────────────────── procedural icon ───────────────────────────

const SIZE: u32 = 32;

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Draw Dex's cloud-ball face at 32×32 RGBA. `active` brightens the body and
/// adds a warm amber glow (chat open vs idle).
fn pet_icon(active: bool) -> Icon {
    let mut rgba = vec![0u8; (SIZE * SIZE * 4) as usize];
    let (w, h) = (SIZE as f32, SIZE as f32);
    let (cx, cy) = (w / 2.0, h / 2.0 + 1.0);

    // Cloud lobes: main body + three bumps (soft union, 1px AA edges).
    let lobes: [(f32, f32, f32); 4] = [
        (cx, cy, 9.5),
        (cx - 5.0, cy - 2.5, 6.0),
        (cx + 5.5, cy - 2.0, 5.5),
        (cx, cy - 4.5, 7.0),
    ];
    let (hi_r, hi_g, hi_b) = if active {
        (0xff, 0x9b, 0x7a)
    } else {
        (0xff, 0x6e, 0x5a)
    };
    let (lo_r, lo_g, lo_b) = if active {
        (0xe2, 0x45, 0x2c)
    } else {
        (0xd9, 0x47, 0x33)
    };
    let eyes: [(f32, f32); 2] = [(cx - 3.0, cy - 1.0), (cx + 3.0, cy - 1.0)];
    let blush: [(f32, f32); 2] = [(cx - 5.5, cy + 2.5), (cx + 5.5, cy + 2.5)];

    for y in 0..SIZE {
        for x in 0..SIZE {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);

            let mut body_cov = 0.0f32;
            for &(lx, ly, r) in &lobes {
                let d = ((px - lx).powi(2) + (py - ly).powi(2)).sqrt();
                body_cov = body_cov.max((0.5 + (r - d)).clamp(0.0, 1.0));
            }
            if body_cov < 0.02 {
                continue;
            }

            // Warm halo when active.
            let mut halo = 0.0f32;
            if active {
                let d = ((px - cx).powi(2) + (py - cy - 1.0).powi(2)).sqrt();
                halo = (13.0 - d).clamp(0.0, 1.0) * 0.30;
            }
            let alpha = body_cov.max(halo);
            if alpha < 0.03 {
                continue;
            }

            // Body vertical gradient (lighter top → deeper bottom).
            let t = (py / h).clamp(0.0, 1.0);
            let (mut r, mut g, mut b) = (
                lerp(hi_r as f32, lo_r as f32, t),
                lerp(hi_g as f32, lo_g as f32, t),
                lerp(hi_b as f32, lo_b as f32, t),
            );
            // Blend the halo (amber) under the body where they overlap.
            let mix = body_cov / (body_cov + halo).max(1e-4);
            r = lerp(0xff as f32, r, mix);
            g = lerp(0xd1 as f32, g, mix);
            b = lerp(0x66 as f32, b, mix);

            // Face details on the solid body.
            if body_cov > 0.5 {
                let in_eye = eyes
                    .iter()
                    .any(|&(ex, ey)| (px - ex).powi(2) + (py - ey).powi(2) <= 1.7f32.powi(2));
                if in_eye {
                    (r, g, b) = (0x2d as f32, 0x37 as f32, 0x48 as f32); // dark eyes
                } else {
                    let in_blush = blush
                        .iter()
                        .any(|&(ex, ey)| (px - ex).powi(2) + (py - ey).powi(2) <= 2.2f32.powi(2));
                    if in_blush {
                        (r, g, b) = (0xff as f32, 0x99 as f32, 0x99 as f32); // soft blush
                    }
                }
            }

            let i = ((y * SIZE + x) * 4) as usize;
            rgba[i] = r as u8;
            rgba[i + 1] = g as u8;
            rgba[i + 2] = b as u8;
            rgba[i + 3] = (alpha * 255.0).clamp(0.0, 255.0) as u8;
        }
    }

    Icon::from_rgba(rgba, SIZE, SIZE).expect("valid 32x32 rgba icon")
}
