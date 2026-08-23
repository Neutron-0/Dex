//! Contextual desktop awareness — inspecting active windows and processes to adapt companion mood.

use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowTextW};
use crate::pet::states::PetState;

/// Desktop application context category.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppCategory {
    Coding,
    Writing,
    Media,
    Gaming,
    Browsing,
    General,
}

/// Retrieve the title of the currently focused window.
pub fn get_foreground_window_title() -> String {
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.0.is_null() {
            return String::new();
        }
        let mut buf = [0u16; 512];
        let len = GetWindowTextW(hwnd, &mut buf);
        if len > 0 {
            String::from_utf16_lossy(&buf[..len as usize])
        } else {
            String::new()
        }
    }
}

/// Categorize application context from window title.
pub fn categorize_title(title: &str) -> AppCategory {
    let lower = title.to_ascii_lowercase();

    if lower.contains("visual studio")
        || lower.contains("vscode")
        || lower.contains(".rs")
        || lower.contains(".py")
        || lower.contains(".js")
        || lower.contains(".cpp")
        || lower.contains("powershell")
        || lower.contains("terminal")
        || lower.contains("git")
        || lower.contains("cargo")
    {
        AppCategory::Coding
    } else if lower.contains("notion")
        || lower.contains("obsidian")
        || lower.contains("word")
        || lower.contains("excel")
        || lower.contains("docs.google")
    {
        AppCategory::Writing
    } else if lower.contains("spotify")
        || lower.contains("youtube")
        || lower.contains("netflix")
        || lower.contains("vlc")
        || lower.contains("music")
    {
        AppCategory::Media
    } else if lower.contains("steam") || lower.contains("game") || lower.contains("minecraft") {
        AppCategory::Gaming
    } else if lower.contains("chrome")
        || lower.contains("firefox")
        || lower.contains("edge")
        || lower.contains("brave")
    {
        AppCategory::Browsing
    } else {
        AppCategory::General
    }
}

/// Suggest an adaptive pet mood based on active foreground application context.
pub fn suggest_mood_for_title(title: &str) -> Option<PetState> {
    match categorize_title(title) {
        AppCategory::Coding => Some(PetState::Working),
        AppCategory::Writing => Some(PetState::Thinking),
        AppCategory::Media | AppCategory::Gaming => Some(PetState::Happy),
        AppCategory::Browsing | AppCategory::General => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn title_categorization_rules() {
        assert_eq!(categorize_title("main.rs - Visual Studio Code"), AppCategory::Coding);
        assert_eq!(categorize_title("Sprint Notes - Obsidian"), AppCategory::Writing);
        assert_eq!(categorize_title("Lo-fi Beats - Spotify"), AppCategory::Media);
        assert_eq!(categorize_title("Steam - Library"), AppCategory::Gaming);
    }
}
