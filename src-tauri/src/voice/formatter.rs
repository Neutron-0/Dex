//! Smart Dictation Natural Speech Formatter
//!
//! Transforms raw ASR transcripts into polished text:
//! - Removes vocal fillers ("um", "uh", "er", "ah")
//! - Replaces spoken punctuation ("comma" -> ",", "period" -> ".")
//! - Protects words containing punctuation terms (e.g. "periodically", "questionable")
//! - Applies sentence capitalization and whitespace normalization
//! - Formats developer casing styles (camelCase, snake_case)
//! - Applies Personal Dictionary corrections
//! - Context-aware casing resolution via PersonalizationManager

use super::dictionary::PersonalDictionary;
use super::profile::{DevCaseMode, LanguageProfile};
use crate::personalization::PersonalizationManager;

pub struct DictationFormatter;

impl DictationFormatter {
    /// Format raw transcribed speech according to LanguageProfile and PersonalDictionary.
    pub fn format(
        raw_text: &str,
        profile: &LanguageProfile,
        dictionary: Option<&PersonalDictionary>,
    ) -> String {
        let mut text = raw_text.trim().to_string();
        if text.is_empty() {
            return text;
        }

        // 1. Remove vocal hesitation fillers
        if profile.remove_fillers {
            text = Self::remove_fillers(&text);
        }

        // 2. Replace spoken punctuation (word-boundary safe)
        if profile.spoken_punctuation {
            text = Self::replace_spoken_punctuation(&text);
        }

        // 3. Developer mode casing transformation (if configured)
        if profile.dev_case_mode != DevCaseMode::Normal && profile.dev_case_mode != DevCaseMode::Auto {
            text = Self::apply_dev_case(&text, profile.dev_case_mode);
            return text;
        }

        // 4. Polish spacing around punctuation marks
        text = Self::clean_punctuation_spacing(&text);

        // 5. Capitalize sentences
        if profile.auto_capitalize {
            text = Self::capitalize_sentences(&text);
        }

        // 6. Apply Personal Dictionary custom vocabulary and proper nouns
        if let Some(dict) = dictionary {
            text = dict.apply_to_text(&text);
        }

        text.trim().to_string()
    }

    /// Context-aware formatting: dynamically resolves DevCaseMode::Auto using active app process
    pub fn format_with_context(
        raw_text: &str,
        profile: &LanguageProfile,
        dictionary: Option<&PersonalDictionary>,
        active_app_process: Option<&str>,
        personalization: Option<&PersonalizationManager>,
    ) -> String {
        let mut resolved_profile = profile.clone();
        if resolved_profile.dev_case_mode == DevCaseMode::Auto {
            if let (Some(app), Some(pm)) = (active_app_process, personalization) {
                let resolved_case_str = pm.resolve_casing_for_app(app);
                resolved_profile.dev_case_mode = DevCaseMode::from_str_lenient(&resolved_case_str);
            } else {
                resolved_profile.dev_case_mode = DevCaseMode::Normal;
            }
        }

        Self::format(raw_text, &resolved_profile, dictionary)
    }

    /// Remove vocal fillers ("um", "uh", "er", "ah", etc.)
    pub fn remove_fillers(text: &str) -> String {
        let fillers = [
            "um", "uh", "er", "ah", "umm", "uhh", "err", "ahh",
        ];

        let words: Vec<&str> = text.split_whitespace().collect();
        let mut clean_words: Vec<String> = Vec::with_capacity(words.len());

        for word in words {
            let stripped = word.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase();
            if fillers.contains(&stripped.as_str()) {
                // If the word had trailing punctuation attached (e.g. "um,"), preserve the punctuation on the previous word if possible
                let trailing: String = word.chars().filter(|c| !c.is_alphanumeric()).collect();
                if !trailing.is_empty() {
                    if let Some(prev) = clean_words.last_mut() {
                        prev.push_str(&trailing);
                    }
                }
                continue;
            }
            clean_words.push(word.to_string());
        }

        clean_words.join(" ")
    }

    /// Replace spoken punctuation words with standard punctuation marks.
    /// Preserves compound and derived words (e.g., "periodically", "questionable").
    pub fn replace_spoken_punctuation(text: &str) -> String {
        let mut result = text.to_string();

        // Multi-word punctuation phrases first
        let multi_phrase_replacements = [
            ("question mark", "?"),
            ("exclamation point", "!"),
            ("exclamation mark", "!"),
            ("full stop", "."),
            ("new paragraph", "\n\n"),
            ("new line", "\n"),
            ("open quote", "\""),
            ("close quote", "\""),
            ("open parenthesis", "("),
            ("close parenthesis", ")"),
            ("open paren", "("),
            ("close paren", ")"),
            ("open bracket", "["),
            ("close bracket", "]"),
            ("open brace", "{"),
            ("close brace", "}"),
        ];

        for (phrase, punct) in multi_phrase_replacements {
            result = Self::replace_word_boundary_phrase(&result, phrase, punct);
        }

        // Single-word punctuation
        let single_word_replacements = [
            ("period", "."),
            ("comma", ","),
            ("colon", ":"),
            ("semicolon", ";"),
            ("hyphen", "-"),
            ("dash", " — "),
            ("underscore", "_"),
            ("slash", "/"),
            ("backslash", "\\"),
            ("at sign", "@"),
            ("hashtag", "#"),
            ("dollar sign", "$"),
            ("percent sign", "%"),
        ];

        for (word, punct) in single_word_replacements {
            result = Self::replace_word_boundary_phrase(&result, word, punct);
        }

        result
    }

    /// Helper to replace whole words only (case-insensitive) while protecting derived words
    fn replace_word_boundary_phrase(text: &str, phrase: &str, replacement: &str) -> String {
        let words: Vec<&str> = text.split_whitespace().collect();
        if words.is_empty() {
            return text.to_string();
        }

        let phrase_parts: Vec<&str> = phrase.split_whitespace().collect();
        let phrase_len = phrase_parts.len();

        if phrase_len == 1 {
            let target = phrase_parts[0];
            let mut result_words = Vec::with_capacity(words.len());

            for word in words {
                let stripped = word.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase();
                if stripped == target {
                    let mut rep = replacement.to_string();
                    let trailing: String = word.chars().filter(|c| !c.is_alphanumeric() && *c != '-' && *c != '_').collect();
                    rep.push_str(&trailing);
                    result_words.push(rep);
                } else {
                    result_words.push(word.to_string());
                }
            }

            result_words.join(" ")
        } else {
            // Multi-word phrase matching
            let mut i = 0;
            let mut result_words = Vec::new();

            while i < words.len() {
                if i + phrase_len <= words.len() {
                    let slice_matches = (0..phrase_len).all(|offset| {
                        let word_clean = words[i + offset].trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase();
                        word_clean == phrase_parts[offset]
                    });

                    if slice_matches {
                        result_words.push(replacement.to_string());
                        i += phrase_len;
                        continue;
                    }
                }

                result_words.push(words[i].to_string());
                i += 1;
            }

            result_words.join(" ")
        }
    }

    /// Clean up awkward whitespace around punctuation marks
    pub fn clean_punctuation_spacing(text: &str) -> String {
        let mut cleaned = text.to_string();

        // Remove space before punctuation marks: "hello , world" -> "hello, world"
        let pre_punct = [" ,", " .", " !", " ?", " :", " ;", " )", " ]", " }", " %"];
        for target in pre_punct {
            cleaned = cleaned.replace(target, &target[1..]);
        }

        // Remove space after opening brackets: "( hello" -> "(hello"
        let post_open = ["( ", "[ ", "{ "];
        for target in post_open {
            cleaned = cleaned.replace(target, &target[..1]);
        }

        cleaned
    }

    /// Capitalize the first letter of each sentence
    pub fn capitalize_sentences(text: &str) -> String {
        let mut result = String::with_capacity(text.len());
        let mut capitalize_next = true;

        for ch in text.chars() {
            if capitalize_next && ch.is_alphabetic() {
                result.extend(ch.to_uppercase());
                capitalize_next = false;
            } else {
                result.push(ch);
                if ch == '.' || ch == '!' || ch == '?' || ch == '\n' {
                    capitalize_next = true;
                }
            }
        }

        result
    }

    /// Apply Developer casing transformations
    pub fn apply_dev_case(text: &str, mode: DevCaseMode) -> String {
        let words: Vec<String> = text
            .split(|c: char| c.is_whitespace() || c == '_' || c == '-' || c == '.')
            .filter(|w| !w.is_empty())
            .map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()).to_string())
            .filter(|w| !w.is_empty())
            .collect();

        if words.is_empty() {
            return text.to_string();
        }

        match mode {
            DevCaseMode::CamelCase => {
                let mut result = words[0].to_lowercase();
                for word in &words[1..] {
                    let mut chars = word.chars();
                    if let Some(first) = chars.next() {
                        result.extend(first.to_uppercase());
                        result.extend(chars.map(|c| c.to_lowercase()).flatten());
                    }
                }
                result
            }
            DevCaseMode::SnakeCase => {
                words
                    .iter()
                    .map(|w| w.to_lowercase())
                    .collect::<Vec<_>>()
                    .join("_")
            }
            DevCaseMode::KebabCase => {
                words
                    .iter()
                    .map(|w| w.to_lowercase())
                    .collect::<Vec<_>>()
                    .join("-")
            }
            DevCaseMode::PascalCase => {
                let mut result = String::new();
                for word in &words {
                    let mut chars = word.chars();
                    if let Some(first) = chars.next() {
                        result.extend(first.to_uppercase());
                        result.extend(chars.map(|c| c.to_lowercase()).flatten());
                    }
                }
                result
            }
            DevCaseMode::Normal | DevCaseMode::Auto => text.to_string(),
        }
    }
}
