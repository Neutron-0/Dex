//! Text Injection Subsystem
//!
//! Provides dual-mode text insertion into active Windows applications:
//! 1. `Type` mode: Synthetic Unicode keystroke streaming via Win32 `SendInput`.
//! 2. `Paste` mode: Clipboard injection with automatic backup and restoration of prior clipboard content.

use arboard::Clipboard;
use std::time::Duration;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, KEYEVENTF_UNICODE,
    VK_CONTROL, VK_V, VIRTUAL_KEY,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InjectionMode {
    Type,
    Paste,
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
            restore_grace_ms: 75,
        }
    }
}

impl TextInjector {
    pub fn new(mode: InjectionMode) -> Self {
        Self {
            mode,
            restore_grace_ms: 75,
        }
    }

    /// Inject text into the active foreground window.
    pub fn inject(&self, text: &str) -> Result<(), String> {
        if text.is_empty() {
            return Ok(());
        }

        match self.mode {
            InjectionMode::Type => self.inject_keystrokes(text),
            InjectionMode::Paste => self.inject_clipboard_paste(text),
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
                // Verify insertion: silently dropping keystrokes would
                // corrupt dictated text without any signal to the caller.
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

    /// Clipboard injection: backup clipboard, write new text, trigger Ctrl+V, restore clipboard.
    pub fn inject_clipboard_paste(&self, text: &str) -> Result<(), String> {
        // Refuse when the clipboard holds non-text formats (images, files,
        // HTML/RTF): arboard backup/restore only preserves TEXT, so a
        // paste would permanently destroy the user's copied image/files.
        if clipboard_has_nontext_format() {
            return Err(
                "Clipboard contains non-text content (image/files/formatted); refusing paste injection to avoid destroying it. Copy text first or dictation will not paste."
                    .to_string(),
            );
        }
        let mut clipboard = Clipboard::new().map_err(|e| format!("Clipboard open error: {e}"))?;
        let previous_text = clipboard.get_text().ok();
        let had_previous_text = previous_text.is_some();

        // 1. Copy text to clipboard
        clipboard
            .set_text(text)
            .map_err(|e| format!("Clipboard set error: {e}"))?;

        // 2. Synthesize Ctrl + V keydown & keyup
        unsafe {
            let inputs = [
                // Ctrl down
                INPUT {
                    r#type: INPUT_KEYBOARD,
                    Anonymous: INPUT_0 {
                        ki: KEYBDINPUT {
                            wVk: VK_CONTROL,
                            wScan: 0,
                            dwFlags: windows::Win32::UI::Input::KeyboardAndMouse::KEYBD_EVENT_FLAGS(0),
                            time: 0,
                            dwExtraInfo: 0,
                        },
                    },
                },
                // V down
                INPUT {
                    r#type: INPUT_KEYBOARD,
                    Anonymous: INPUT_0 {
                        ki: KEYBDINPUT {
                            wVk: VK_V,
                            wScan: 0,
                            dwFlags: windows::Win32::UI::Input::KeyboardAndMouse::KEYBD_EVENT_FLAGS(0),
                            time: 0,
                            dwExtraInfo: 0,
                        },
                    },
                },
                // V up
                INPUT {
                    r#type: INPUT_KEYBOARD,
                    Anonymous: INPUT_0 {
                        ki: KEYBDINPUT {
                            wVk: VK_V,
                            wScan: 0,
                            dwFlags: KEYEVENTF_KEYUP,
                            time: 0,
                            dwExtraInfo: 0,
                        },
                    },
                },
                // Ctrl up
                INPUT {
                    r#type: INPUT_KEYBOARD,
                    Anonymous: INPUT_0 {
                        ki: KEYBDINPUT {
                            wVk: VK_CONTROL,
                            wScan: 0,
                            dwFlags: KEYEVENTF_KEYUP,
                            time: 0,
                            dwExtraInfo: 0,
                        },
                    },
                },
            ];

            let inserted = SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);

            // 3. Grace delay to allow target application to process paste message
            std::thread::sleep(Duration::from_millis(self.restore_grace_ms));

            // 4. Restore the original clipboard ONLY if it still holds our
            // injected text. Unconditional restore would clobber anything
            // the user copied during the grace window (same guard the
            // multi-app orchestrator uses). With no previous text, CLEAR
            // our dictated text back out instead of leaving it behind.
            let mut restore_error: Option<String> = None;
            if clipboard.get_text().ok().as_deref() == Some(text) {
                let restore_result = if had_previous_text {
                    clipboard.set_text(previous_text.as_deref().unwrap_or(""))
                } else {
                    clipboard.clear()
                };
                if let Err(e) = restore_result {
                    restore_error = Some(format!("clipboard restore failed: {e}"));
                }
            }

            if inserted != 4 {
                return Err(format!(
                    "SendInput inserted {inserted}/4 paste events; target may be elevated or hung"
                ));
            }
            if let Some(e) = restore_error {
                return Err(format!(
                    "Text pasted, but {e}; your previous clipboard content may not have been restored"
                ));
            }
            Ok(())
        }
    }
}

/// True when the clipboard currently holds any non-text format (bitmap,
/// DIB, file list, HTML/RTF registered formats, ...). Text formats
/// (CF_TEXT=1, CF_OEMTEXT=7, CF_UNICODETEXT=13, CF_LOCALE=16) are fine —
/// arboard backup/restore preserves those via get_text/set_text.
#[cfg(target_os = "windows")]
fn clipboard_has_nontext_format() -> bool {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::System::DataExchange::{
        CloseClipboard, CountClipboardFormats, EnumClipboardFormats, OpenClipboard,
    };
    unsafe {
        if OpenClipboard(HWND(std::ptr::null_mut())).is_err() {
            return false; // cannot inspect; arboard open will surface errors
        }
        let mut nontext = false;
        if CountClipboardFormats() > 0 {
            let mut fmt = EnumClipboardFormats(0);
            while fmt != 0 {
                if !matches!(fmt, 1 | 7 | 13 | 16) {
                    nontext = true;
                    break;
                }
                fmt = EnumClipboardFormats(fmt);
            }
        }
        let _ = CloseClipboard();
        nontext
    }
}

#[cfg(not(target_os = "windows"))]
fn clipboard_has_nontext_format() -> bool {
    false
}
