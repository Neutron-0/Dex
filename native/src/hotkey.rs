//! Global hotkey — toggles the chat window from anywhere on the desktop.
//!
//! Same event pattern as the system tray: a global receiver is polled once per
//! frame from the app, and registration happens on the main thread (winit's
//! loop pumps the underlying messages on Windows).

use global_hotkey::{
    hotkey::{Code, HotKey, Modifiers},
    GlobalHotKeyEvent, GlobalHotKeyManager,
};

/// Code for every letter, digit and F-key, indexed as usual.
const LETTERS: [Code; 26] = [
    Code::KeyA,
    Code::KeyB,
    Code::KeyC,
    Code::KeyD,
    Code::KeyE,
    Code::KeyF,
    Code::KeyG,
    Code::KeyH,
    Code::KeyI,
    Code::KeyJ,
    Code::KeyK,
    Code::KeyL,
    Code::KeyM,
    Code::KeyN,
    Code::KeyO,
    Code::KeyP,
    Code::KeyQ,
    Code::KeyR,
    Code::KeyS,
    Code::KeyT,
    Code::KeyU,
    Code::KeyV,
    Code::KeyW,
    Code::KeyX,
    Code::KeyY,
    Code::KeyZ,
];
const DIGITS: [Code; 10] = [
    Code::Digit0,
    Code::Digit1,
    Code::Digit2,
    Code::Digit3,
    Code::Digit4,
    Code::Digit5,
    Code::Digit6,
    Code::Digit7,
    Code::Digit8,
    Code::Digit9,
];
const FUNCTIONS: [Code; 24] = [
    Code::F1,
    Code::F2,
    Code::F3,
    Code::F4,
    Code::F5,
    Code::F6,
    Code::F7,
    Code::F8,
    Code::F9,
    Code::F10,
    Code::F11,
    Code::F12,
    Code::F13,
    Code::F14,
    Code::F15,
    Code::F16,
    Code::F17,
    Code::F18,
    Code::F19,
    Code::F20,
    Code::F21,
    Code::F22,
    Code::F23,
    Code::F24,
];

/// What a registered hotkey is for — lets the app tell them apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HotkeyKind {
    /// Toggle the chat window (primary hotkey).
    ToggleChat,
    /// Push-to-talk: start/stop voice listening.
    PushToTalk,
}

pub struct Hotkey {
    manager: GlobalHotKeyManager,
    entries: Vec<(HotKey, HotkeyKind)>,
}

impl Hotkey {
    /// Create the manager (may fail on unsupported platforms).
    pub fn new() -> Option<Self> {
        GlobalHotKeyManager::new().ok().map(|manager| Self {
            manager,
            entries: Vec::new(),
        })
    }

    /// (Re)register the hotkey described by `spec` (e.g. "CmdOrCtrl+Shift+D")
    /// for the given purpose. Returns a human-readable status for Settings.
    pub fn register(&mut self, spec: &str, kind: HotkeyKind) -> String {
        let hotkey = match parse_hotkey(spec) {
            Ok(h) => h,
            Err(e) => return format!("⚠️ {e}"),
        };
        // Replace any existing registration for the same kind.
        if let Some((old, _)) = self.entries.iter().find(|(_, k)| *k == kind) {
            let _ = self.manager.unregister(*old);
        }
        self.entries.retain(|(_, k)| *k != kind);
        match self.manager.register(hotkey) {
            Ok(()) => {
                self.entries.push((hotkey, kind));
                format!("✅ Global hotkey: {spec}")
            }
            Err(e) => format!("⚠️ Could not register hotkey: {e}"),
        }
    }

    /// Which hotkey was pressed/released, if any (non-blocking).
    pub fn poll(&self) -> Option<(HotkeyKind, global_hotkey::HotKeyState)> {
        while let Ok(event) = GlobalHotKeyEvent::receiver().try_recv() {
            for (hotkey, kind) in &self.entries {
                if hotkey.id() == event.id {
                    return Some((*kind, event.state));
                }
            }
        }
        None
    }
}

fn parse_hotkey(spec: &str) -> Result<HotKey, String> {
    let mut mods = Modifiers::empty();
    let mut code = None;
    for tok in spec.split('+') {
        let t = tok.trim();
        if t.is_empty() {
            continue;
        }
        match t.to_ascii_lowercase().as_str() {
            "cmdorctrl" | "ctrl" | "control" => mods |= Modifiers::CONTROL,
            "shift" => mods |= Modifiers::SHIFT,
            "alt" => mods |= Modifiers::ALT,
            "cmd" | "super" | "win" => mods |= Modifiers::SUPER,
            _ => code = Some(parse_code(t)?),
        }
    }
    let code = code.ok_or_else(|| "hotkey needs a key, e.g. CmdOrCtrl+Shift+D".to_string())?;
    Ok(HotKey::new(Some(mods), code))
}

fn parse_code(t: &str) -> Result<Code, String> {
    let upper = t.to_uppercase();
    if let Some(rest) = upper.strip_prefix('F') {
        if let Ok(n) = rest.parse::<u8>() {
            if (1..=24).contains(&n) {
                return Ok(FUNCTIONS[(n - 1) as usize]);
            }
        }
    }
    let bytes = upper.as_bytes();
    if bytes.len() == 1 {
        let b = bytes[0];
        if b.is_ascii_alphabetic() {
            return Ok(LETTERS[(b - b'A') as usize]);
        }
        if b.is_ascii_digit() {
            return Ok(DIGITS[(b - b'0') as usize]);
        }
    }
    Err(format!("unknown key: {t}"))
}
