//! Theme and character skin manager supporting both procedural vector rendering
//! and embedded / disk-loaded multi-frame animated GIF skins.

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

use eframe::egui::{Context, TextureHandle};

use crate::pet::sprite::{AnimatedSprite, TexturePlayer};
use crate::pet::states::PetState;

// Embedded Cyber Cat reference asset bytes for 100% self-contained standalone execution.
const CYBERCAT_IDLE: &[u8] = include_bytes!("../../../refrences/art/cybercat/assets/cybercat-idle.gif");
const CYBERCAT_THINKING: &[u8] = include_bytes!("../../../refrences/art/cybercat/assets/cybercat-thinking.gif");
const CYBERCAT_WORKING: &[u8] = include_bytes!("../../../refrences/art/cybercat/assets/cybercat-working.gif");
const CYBERCAT_JUGGLING: &[u8] = include_bytes!("../../../refrences/art/cybercat/assets/cybercat-juggling.gif");
const CYBERCAT_HAPPY: &[u8] = include_bytes!("../../../refrences/art/cybercat/assets/cybercat-happy.gif");
const CYBERCAT_SLEEPING: &[u8] = include_bytes!("../../../refrences/art/cybercat/assets/cybercat-sleeping.gif");
const CYBERCAT_DRAGGING: &[u8] = include_bytes!("../../../refrences/art/cybercat/assets/cybercat-dragging.gif");
const CYBERCAT_ANNOYING: &[u8] = include_bytes!("../../../refrences/art/cybercat/assets/cybercat-annoying.gif");
const CYBERCAT_ERROR: &[u8] = include_bytes!("../../../refrences/art/cybercat/assets/cybercat-error.gif");

/// Available character skins.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CharacterSkin {
    NullWisp,
    CyberCat,
    Custom(String),
}

impl CharacterSkin {
    pub fn from_str(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "cybercat" | "cat" | "cyber_cat" => Self::CyberCat,
            "wisp" | "null_wisp" | "nullwisp" => Self::NullWisp,
            other => Self::Custom(other.to_string()),
        }
    }

    pub fn id(&self) -> &str {
        match self {
            Self::NullWisp => "wisp",
            Self::CyberCat => "cybercat",
            Self::Custom(name) => name.as_str(),
        }
    }

    pub fn label(&self) -> &str {
        match self {
            Self::NullWisp => "Null Wisp (Procedural Vector)",
            Self::CyberCat => "Cyber Cat (Animated Sprites)",
            Self::Custom(name) => name.as_str(),
        }
    }
}

/// The runtime sprite theme container managing texture handles for all pet states.
pub struct SpriteTheme {
    pub skin: CharacterSkin,
    pub players: HashMap<PetState, TexturePlayer>,
}

impl SpriteTheme {
    /// Initialize a sprite theme from embedded assets.
    pub fn load_cybercat(ctx: &Context) -> Result<Self, String> {
        let mut players = HashMap::new();

        let state_map: [(PetState, &[u8], &str); 9] = [
            (PetState::Idle, CYBERCAT_IDLE, "cat_idle"),
            (PetState::Thinking, CYBERCAT_THINKING, "cat_thinking"),
            (PetState::Listening, CYBERCAT_IDLE, "cat_listening"),
            (PetState::Working, CYBERCAT_WORKING, "cat_working"),
            (PetState::Juggling, CYBERCAT_JUGGLING, "cat_juggling"),
            (PetState::Happy, CYBERCAT_HAPPY, "cat_happy"),
            (PetState::Annoyed, CYBERCAT_ANNOYING, "cat_annoyed"),
            (PetState::Sleeping, CYBERCAT_SLEEPING, "cat_sleeping"),
            (PetState::Dragging, CYBERCAT_DRAGGING, "cat_dragging"),
        ];

        for (state, bytes, prefix) in state_map {
            if let Ok(sprite) = AnimatedSprite::from_gif_bytes(bytes) {
                players.insert(state, sprite.to_texture_player(ctx, prefix));
            }
        }

        // Fallbacks for missing states
        if let Ok(err_sprite) = AnimatedSprite::from_gif_bytes(CYBERCAT_ERROR) {
            players.insert(PetState::Error, err_sprite.to_texture_player(ctx, "cat_error"));
        }

        Ok(Self {
            skin: CharacterSkin::CyberCat,
            players,
        })
    }

    /// Retrieve the active texture handle for the given state and elapsed animation time.
    pub fn get_texture(&self, state: PetState, elapsed: Duration) -> Option<&TextureHandle> {
        if let Some(player) = self.players.get(&state) {
            player.get_texture(elapsed)
        } else if let Some(idle) = self.players.get(&PetState::Idle) {
            idle.get_texture(elapsed)
        } else {
            None
        }
    }
}

/// Directory holding custom user themes: `%APPDATA%/dex-pet/themes/`.
pub fn custom_themes_dir() -> PathBuf {
    let base = dirs::config_dir().unwrap_or_else(std::env::temp_dir);
    base.join("dex-pet").join("themes")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn character_skin_parsing() {
        assert_eq!(CharacterSkin::from_str("cybercat"), CharacterSkin::CyberCat);
        assert_eq!(CharacterSkin::from_str("wisp"), CharacterSkin::NullWisp);
        assert_eq!(CharacterSkin::from_str("custom_dragon"), CharacterSkin::Custom("custom_dragon".to_string()));
    }

    #[test]
    fn character_skin_ids() {
        assert_eq!(CharacterSkin::NullWisp.id(), "wisp");
        assert_eq!(CharacterSkin::CyberCat.id(), "cybercat");
    }

    #[test]
    fn embedded_cybercat_gif_decodes() {
        let sprite = AnimatedSprite::from_gif_bytes(CYBERCAT_IDLE);
        assert!(sprite.is_ok(), "Embedded Cybercat idle GIF should decode cleanly");
        let s = sprite.unwrap();
        assert!(!s.frames.is_empty(), "Cybercat idle GIF should have frames");
        assert!(s.total_duration > Duration::ZERO);
    }
}
