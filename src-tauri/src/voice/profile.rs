//! Language Profile Configuration for Smart Dictation
//!
//! Controls casing, punctuation interpretation, filler word removal, and developer formatting styles.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LanguageProfile {
    /// Enable natural punctuation replacement (e.g. "comma" -> ",")
    pub spoken_punctuation: bool,
    /// Enable automatic filler word removal (e.g. "um", "uh")
    pub remove_fillers: bool,
    /// Auto-capitalize first letter of sentences
    pub auto_capitalize: bool,
    /// Developer mode identifier formatting (None, CamelCase, SnakeCase, Auto)
    pub dev_case_mode: DevCaseMode,
    /// Language code (default "en")
    pub language: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum DevCaseMode {
    #[default]
    Normal,
    CamelCase,
    SnakeCase,
    KebabCase,
    PascalCase,
    Auto,
}

impl DevCaseMode {
    pub fn from_str_lenient(s: &str) -> Self {
        match s.to_lowercase().as_str() {
            "camel_case" | "camelcase" => Self::CamelCase,
            "snake_case" | "snakecase" => Self::SnakeCase,
            "kebab_case" | "kebabcase" => Self::KebabCase,
            "pascal_case" | "pascalcase" => Self::PascalCase,
            "auto" => Self::Auto,
            _ => Self::Normal,
        }
    }
}

impl Default for LanguageProfile {
    fn default() -> Self {
        Self {
            spoken_punctuation: true,
            remove_fillers: true,
            auto_capitalize: true,
            dev_case_mode: DevCaseMode::Normal,
            language: "en".to_string(),
        }
    }
}
