//! OS-level text injection layer — pasting via clipboard preservation or direct keystroke typing.

use std::time::Duration;
use enigo::{Direction, Enigo, Key, Keyboard, Settings};

const RESTORE_GRACE: Duration = Duration::from_millis(250);

/// Injection strategy mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InjectionMode {
    /// Put text on clipboard, press Ctrl+V, and restore previous clipboard contents.
    Paste,
    /// Synthesize individual keystrokes.
    Type,
}

/// Windows text segment for typing newline/tab characters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Segment<'a> {
    Text(&'a str),
    Newline,
    Tab,
}

/// Split text into plain text runs and newline / tab separators.
pub fn split_for_windows(text: &str) -> Vec<Segment<'_>> {
    let mut segments = Vec::new();
    let mut rest = text;
    while let Some(i) = rest.find(['\n', '\t']) {
        if i > 0 {
            segments.push(Segment::Text(&rest[..i]));
        }
        segments.push(if rest.as_bytes()[i] == b'\n' {
            Segment::Newline
        } else {
            Segment::Tab
        });
        rest = &rest[i + 1..];
    }
    if !rest.is_empty() {
        segments.push(Segment::Text(rest));
    }
    segments
}

pub struct TextInjector {
    enigo: Option<Enigo>,
    mode: InjectionMode,
    restore_clipboard: bool,
}

impl Default for TextInjector {
    fn default() -> Self {
        Self::new(InjectionMode::Paste, true)
    }
}

impl TextInjector {
    pub fn new(mode: InjectionMode, restore_clipboard: bool) -> Self {
        let enigo = Enigo::new(&Settings::default()).ok();
        Self {
            enigo,
            mode,
            restore_clipboard,
        }
    }

    /// Deliver text to the active application window.
    pub fn inject(&mut self, text: &str) -> Result<(), String> {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return Ok(());
        }

        match self.mode {
            InjectionMode::Paste => self.paste_text(trimmed),
            InjectionMode::Type => self.type_keystrokes(trimmed),
        }
    }

    /// Paste mode: puts text on clipboard, sends Ctrl+V chord, and restores previous clipboard.
    fn paste_text(&mut self, text: &str) -> Result<(), String> {
        let mut clipboard = arboard::Clipboard::new().map_err(|e| format!("Clipboard open error: {e}"))?;
        let saved = if self.restore_clipboard {
            clipboard.get_text().ok()
        } else {
            None
        };

        clipboard.set_text(text).map_err(|e| format!("Clipboard set error: {e}"))?;

        self.press_paste_chord()?;

        if self.restore_clipboard {
            std::thread::sleep(RESTORE_GRACE);
            if let Some(prev) = saved {
                let _ = clipboard.set_text(prev);
            }
        }

        Ok(())
    }

    /// Type mode: synthesize keystrokes for text.
    fn type_keystrokes(&mut self, text: &str) -> Result<(), String> {
        let enigo = self.enigo.as_mut().ok_or_else(|| "Keyboard injection not available".to_string())?;
        for segment in split_for_windows(text) {
            match segment {
                Segment::Text(s) => {
                    let _ = enigo.text(s);
                }
                Segment::Newline => {
                    let _ = enigo.key(Key::Return, Direction::Click);
                }
                Segment::Tab => {
                    let _ = enigo.key(Key::Tab, Direction::Click);
                }
            }
        }
        Ok(())
    }

    /// Press Ctrl+V key combination.
    fn press_paste_chord(&mut self) -> Result<(), String> {
        let enigo = self.enigo.as_mut().ok_or_else(|| "Keyboard injection not available".to_string())?;
        let _ = enigo.key(Key::Control, Direction::Press);
        let _ = enigo.key(Key::Unicode('v'), Direction::Click);
        let _ = enigo.key(Key::Control, Direction::Release);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_plain_text() {
        let segs = split_for_windows("hello world");
        assert_eq!(segs, vec![Segment::Text("hello world")]);
    }

    #[test]
    fn split_newlines_and_tabs() {
        let segs = split_for_windows("line 1\nline 2\ttabbed");
        assert_eq!(
            segs,
            vec![
                Segment::Text("line 1"),
                Segment::Newline,
                Segment::Text("line 2"),
                Segment::Tab,
                Segment::Text("tabbed"),
            ]
        );
    }
}
