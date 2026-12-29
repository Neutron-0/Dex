//! Text Injection Subsystem
//!
//! Provides dual-mode text insertion into active Windows applications:
//! 1. `Type` mode: Synthetic Unicode keystroke streaming via Win32 `SendInput`.
//! 2. `Paste` mode: Generation-safe clipboard injection (`GetClipboardSequenceNumber`)
//!    that snapshots and restores both text and image clipboard content without
//!    overwriting anything the user copied meanwhile.

use arboard::{Clipboard, ImageData};
use std::borrow::Cow;
use std::time::Duration;
use windows::Win32::System::DataExchange::{CountClipboardFormats, GetClipboardSequenceNumber};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP,
    KEYEVENTF_UNICODE, VIRTUAL_KEY, VK_C, VK_CONTROL, VK_SHIFT, VK_V,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetGUIThreadInfo, GetWindowLongW, GUITHREADINFO, GWL_STYLE,
};

const ES_PASSWORD: i32 = 0x0020;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InjectionMode {
    Type,
    Paste,
}

#[derive(Debug, Clone)]
pub enum ClipboardSnapshot {
    Empty,
    Text(String),
    Image {
        width: usize,
        height: usize,
        bytes: Vec<u8>,
    },
}

impl ClipboardSnapshot {
    pub fn read(clipboard: &mut Clipboard) -> Result<Self, String> {
        if let Ok(text) = clipboard.get_text() {
            return Ok(Self::Text(text));
        }
        if let Ok(img) = clipboard.get_image() {
            return Ok(Self::Image {
                width: img.width,
                height: img.height,
                bytes: img.bytes.into_owned(),
            });
        }
        let count = unsafe { CountClipboardFormats() };
        if count == 0 {
            return Ok(Self::Empty);
        }
        Err("Clipboard holds an unsupported binary format that cannot be safely restored".to_string())
    }

    pub fn restore(self, clipboard: &mut Clipboard) -> Result<(), String> {
        match self {
            Self::Empty => clipboard.clear().map_err(|e| e.to_string()),
            Self::Text(text) => clipboard.set_text(text).map_err(|e| e.to_string()),
            Self::Image {
                width,
                height,
                bytes,
            } => clipboard
                .set_image(ImageData {
                    width,
                    height,
                    bytes: Cow::Owned(bytes),
                })
                .map_err(|e| e.to_string()),
        }
    }
}

/// Pure decision helper: only restore the clipboard if its sequence number
/// still matches the sequence number immediately after we wrote our paste text.
pub fn should_restore_clipboard(seq_after_write: u32, seq_now: u32) -> bool {
    seq_after_write != 0 && seq_after_write == seq_now
}

/// Returns true when the currently focused Win32 control has `ES_PASSWORD` style.
pub fn is_focused_password_field() -> bool {
    unsafe {
        let mut info = GUITHREADINFO {
            cbSize: std::mem::size_of::<GUITHREADINFO>() as u32,
            ..Default::default()
        };
        if GetGUIThreadInfo(0, &mut info).is_err() || info.hwndFocus.0.is_null() {
            return false;
        }
        let style = GetWindowLongW(info.hwndFocus, GWL_STYLE);
        (style & ES_PASSWORD) != 0
    }
}

#[derive(Clone)]
pub struct TextInjector {
    mode: InjectionMode,
    restore_grace_ms: u64,
}

impl Default for TextInjector {
    fn default() -> Self {
        Self {
            mode: InjectionMode::Paste,
            restore_grace_ms: 140,
        }
    }
}

impl TextInjector {
    pub fn new(mode: InjectionMode) -> Self {
        Self {
            mode,
            restore_grace_ms: 140,
        }
    }

    /// Inject text into the active foreground window (standard Ctrl+V).
    pub fn inject(&self, text: &str) -> Result<(), String> {
        self.inject_with_options(text, false)
    }

    /// Inject text into the active foreground window, optionally using
    /// `Ctrl+Shift+V` for terminal emulators. Never presses Enter.
    pub fn inject_with_options(&self, text: &str, terminal_shift: bool) -> Result<(), String> {
        if text.is_empty() {
            return Ok(());
        }

        match self.mode {
            InjectionMode::Type => self.inject_keystrokes(text),
            InjectionMode::Paste => self.inject_clipboard_paste(text, terminal_shift),
        }
    }

    /// Synthetic Unicode keystroke injection via Win32 `SendInput`.
    pub fn inject_keystrokes(&self, text: &str) -> Result<(), String> {
        for c in text.encode_utf16() {
            let mut input = INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: VIRTUAL_KEY(0),
                        wScan: c,
                        dwFlags: KEYEVENTF_UNICODE,
                        time: 0,
                        dwExtraInfo: 0,
                    },
                },
            };
            unsafe {
                let pressed = SendInput(&[input], std::mem::size_of::<INPUT>() as i32);
                input.Anonymous.ki.dwFlags = KEYEVENTF_UNICODE | KEYEVENTF_KEYUP;
                let released = SendInput(&[input], std::mem::size_of::<INPUT>() as i32);
                if pressed != 1 || released != 1 {
                    return Err(format!(
                        "SendInput keystroke partially inserted (down={pressed}, up={released}); target may be elevated or hung"
                    ));
                }
            }
        }
        Ok(())
    }

    /// Generation-safe clipboard injection: snapshot previous clipboard (text or image),
    /// write dictated text, send Ctrl+V (or Ctrl+Shift+V), wait grace period, and restore
    /// only if the clipboard sequence number has not changed meanwhile.
    pub fn inject_clipboard_paste(&self, text: &str, terminal_shift: bool) -> Result<(), String> {
        let mut clipboard = Clipboard::new().map_err(|e| format!("Clipboard open error: {e}"))?;
        let snapshot = ClipboardSnapshot::read(&mut clipboard)?;

        clipboard
            .set_text(text)
            .map_err(|e| format!("Clipboard set error: {e}"))?;
        let seq_after_write = unsafe { GetClipboardSequenceNumber() };

        let inserted = send_paste_chord(terminal_shift);
        let expected = if terminal_shift { 6 } else { 4 };

        std::thread::sleep(Duration::from_millis(self.restore_grace_ms));

        let mut restore_error: Option<String> = None;
        let seq_now = unsafe { GetClipboardSequenceNumber() };
        if should_restore_clipboard(seq_after_write, seq_now) {
            if let Err(e) = snapshot.restore(&mut clipboard) {
                restore_error = Some(format!("clipboard restore failed: {e}"));
            }
        }

        if inserted != expected {
            return Err(format!(
                "SendInput inserted {inserted}/{expected} paste events; target may be elevated or hung"
            ));
        }
        if let Some(e) = restore_error {
            return Err(format!(
                "Text pasted, but {e}; your previous clipboard content may not have been restored"
            ));
        }
        Ok(())
    }

    /// Capture currently selected text in the active window via Ctrl+C for Command Mode,
    /// preserving the prior clipboard safely.
    pub fn capture_selected_text(&self) -> Result<String, String> {
        let mut clipboard = Clipboard::new().map_err(|e| format!("Clipboard open error: {e}"))?;
        let snapshot = ClipboardSnapshot::read(&mut clipboard)?;
        let _ = clipboard.clear();
        let seq_before = unsafe { GetClipboardSequenceNumber() };

        let inserted = send_copy_chord();
        if inserted != 4 {
            let _ = snapshot.restore(&mut clipboard);
            return Err("Failed to send Ctrl+C to capture selection".to_string());
        }

        std::thread::sleep(Duration::from_millis(120));
        let seq_after = unsafe { GetClipboardSequenceNumber() };
        let selected = if seq_after != seq_before {
            clipboard.get_text().unwrap_or_default()
        } else {
            String::new()
        };

        if seq_after == unsafe { GetClipboardSequenceNumber() } {
            let _ = snapshot.restore(&mut clipboard);
        }
        Ok(selected)
    }
}

fn key_input(vk: VIRTUAL_KEY, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: 0,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

fn send_paste_chord(terminal_shift: bool) -> u32 {
    let down = KEYBD_EVENT_FLAGS(0);
    unsafe {
        if terminal_shift {
            let inputs = [
                key_input(VK_CONTROL, down),
                key_input(VK_SHIFT, down),
                key_input(VK_V, down),
                key_input(VK_V, KEYEVENTF_KEYUP),
                key_input(VK_SHIFT, KEYEVENTF_KEYUP),
                key_input(VK_CONTROL, KEYEVENTF_KEYUP),
            ];
            SendInput(&inputs, std::mem::size_of::<INPUT>() as i32)
        } else {
            let inputs = [
                key_input(VK_CONTROL, down),
                key_input(VK_V, down),
                key_input(VK_V, KEYEVENTF_KEYUP),
                key_input(VK_CONTROL, KEYEVENTF_KEYUP),
            ];
            SendInput(&inputs, std::mem::size_of::<INPUT>() as i32)
        }
    }
}

fn send_copy_chord() -> u32 {
    let down = KEYBD_EVENT_FLAGS(0);
    unsafe {
        let inputs = [
            key_input(VK_CONTROL, down),
            key_input(VK_C, down),
            key_input(VK_C, KEYEVENTF_KEYUP),
            key_input(VK_CONTROL, KEYEVENTF_KEYUP),
        ];
        SendInput(&inputs, std::mem::size_of::<INPUT>() as i32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clipboard_restore_skips_when_sequence_changed() {
        assert!(should_restore_clipboard(42, 42));
        assert!(!should_restore_clipboard(42, 43));
        assert!(!should_restore_clipboard(0, 0));
    }
}
