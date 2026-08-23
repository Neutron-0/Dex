//! Smart Dictation Natural Speech Formatter
//!
//! Transforms raw ASR transcripts into polished text:
//! - Removes vocal fillers ("um", "uh", "er", "ah")
//! - Replaces spoken punctuation ("comma" -> ",", "period" -> ".")
//! - Protects words containing punctuation terms (e.g. "periodically", "questionable")
//! - Applies sentence capitalization and whitespace normalization
//! - Formats developer casing styles (camelCase, snake_case)
//! - Applies Personal Dictionary corrections

use super::dictionary::PersonalDictionary;
use super::profile::{DevCaseMode, LanguageProfile};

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
        if profile.dev_case_mode != DevCaseMode::Normal {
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
            ("open bracket", "["),
            ("close bracket", "]"),
        ];

        for (phrase, replacement) in multi_phrase_replacements {
            result = replace_isolated_phrase(&result, phrase, replacement);
        }

        // Single-word punctuation
        let single_word_replacements = [
            ("period", "."),
            ("comma", ","),
            ("colon", ":"),
            ("semicolon", ";"),
            ("hyphen", "-"),
            ("dash", "-"),
        ];

        for (word, replacement) in single_word_replacements {
            result = replace_isolated_word(&result, word, replacement);
        }

        result
    }

    /// Clean up spacing around punctuation marks.
    pub fn clean_punctuation_spacing(text: &str) -> String {
        let mut result = text.to_string();

        // 1. Remove space before punctuation marks: "hello , world ." -> "hello, world."
        for p in [',', '.', '?', '!', ':', ';', ')', ']'] {
            result = result.replace(&format!(" {p}"), &p.to_string());
        }

        // 2. Remove space after opening brackets/quotes
        for p in ['(', '['] {
            result = result.replace(&format!("{p} "), &p.to_string());
        }

        // 3. Ensure single space after punctuation if immediately followed by an alphanumeric character
        let mut formatted = String::with_capacity(result.len());
        let chars: Vec<char> = result.chars().collect();
        for i in 0..chars.len() {
            formatted.push(chars[i]);
            if (chars[i] == ',' || chars[i] == '.' || chars[i] == '?' || chars[i] == '!' || chars[i] == ':' || chars[i] == ';')
                && i + 1 < chars.len()
                && chars[i + 1].is_alphanumeric()
            {
                formatted.push(' ');
            }
        }

        // 4. Collapse multiple spaces
        while formatted.contains("  ") {
            formatted = formatted.replace("  ", " ");
        }

        formatted
    }

    /// Capitalize the first letter of each sentence.
    pub fn capitalize_sentences(text: &str) -> String {
        let mut out = String::with_capacity(text.len());
        let mut capitalize_next = true;

        for c in text.chars() {
            if capitalize_next && c.is_alphabetic() {
                out.extend(c.to_uppercase());
                capitalize_next = false;
            } else {
                out.push(c);
                if c == '.' || c == '?' || c == '!' || c == '\n' {
                    capitalize_next = true;
                }
            }
        }
        out
    }

    /// Apply developer case transformations.
    pub fn apply_dev_case(text: &str, mode: DevCaseMode) -> String {
        let words: Vec<&str> = text
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .collect();

        if words.is_empty() {
            return String::new();
        }

        match mode {
            DevCaseMode::CamelCase => {
                let mut out = words[0].to_lowercase();
                for word in &words[1..] {
                    let mut chars = word.chars();
                    if let Some(first) = chars.next() {
                        out.extend(first.to_uppercase());
                        out.extend(chars.map(|c| c.to_ascii_lowercase()));
                    }
                }
                out
            }
            DevCaseMode::PascalCase => {
                let mut out = String::new();
                for word in words {
                    let mut chars = word.chars();
                    if let Some(first) = chars.next() {
                        out.extend(first.to_uppercase());
                        out.extend(chars.map(|c| c.to_ascii_lowercase()));
                    }
                }
                out
            }
            DevCaseMode::SnakeCase => words
                .iter()
                .map(|w| w.to_lowercase())
                .collect::<Vec<_>>()
                .join("_"),
            DevCaseMode::KebabCase => words
                .iter()
                .map(|w| w.to_lowercase())
                .collect::<Vec<_>>()
                .join("-"),
            DevCaseMode::Normal => text.to_string(),
        }
    }
}

/// Helper: Replace isolated whole word (case-insensitive) while preserving sub-words
fn replace_isolated_word(text: &str, word: &str, replacement: &str) -> String {
    let tokens: Vec<&str> = text.split_whitespace().collect();
    let mut out: Vec<String> = Vec::with_capacity(tokens.len());

    for token in tokens {
        let clean = token.trim_matches(|c: char| !c.is_alphanumeric());
        if clean.eq_ignore_ascii_case(word) {
            out.push(token.replace(clean, replacement));
        } else {
            out.push(token.to_string());
        }
    }
    out.join(" ")
}

/// Helper: Replace isolated multi-word phrase (case-insensitive)
fn replace_isolated_phrase(text: &str, phrase: &str, replacement: &str) -> String {
    let phrase_lower = phrase.to_lowercase();
    let mut result = String::new();
    let mut remaining = text;

    while let Some(pos) = remaining.to_lowercase().find(&phrase_lower) {
        let before = &remaining[..pos];
        let matched = &remaining[pos..pos + phrase.len()];
        let after = &remaining[pos + phrase.len()..];

        // Check word boundaries before and after
        let boundary_before = before.is_empty() || before.ends_with(|c: char| !c.is_alphanumeric());
        let boundary_after = after.is_empty() || after.starts_with(|c: char| !c.is_alphanumeric());

        if boundary_before && boundary_after {
            result.push_str(before);
            result.push_str(replacement);
            remaining = after;
        } else {
            result.push_str(&remaining[..pos + matched.len()]);
            remaining = after;
        }
    }
    result.push_str(remaining);
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_filler_removal() {
        assert_eq!(DictationFormatter::remove_fillers("um hello world"), "hello world");
        assert_eq!(DictationFormatter::remove_fillers("I think uh we should go"), "I think we should go");
        assert_eq!(DictationFormatter::remove_fillers("umm this is um great"), "this is great");
    }

    #[test]
    fn test_spoken_punctuation() {
        assert_eq!(DictationFormatter::replace_spoken_punctuation("hello comma world"), "hello , world");
        assert_eq!(DictationFormatter::replace_spoken_punctuation("this is a test period"), "this is a test .");
        assert_eq!(DictationFormatter::replace_spoken_punctuation("are you ready question mark"), "are you ready ?");
    }

    #[test]
    fn test_word_protection() {
        // Words containing punctuation terms must stay intact
        let res = DictationFormatter::format(
            "we review periodically and have a questionable summary period",
            &LanguageProfile::default(),
            None,
        );
        assert_eq!(res, "We review periodically and have a questionable summary.");
    }

    #[test]
    fn test_clean_punctuation_spacing() {
        let raw = "hello , world . are you here ? yes !";
        let cleaned = DictationFormatter::clean_punctuation_spacing(raw);
        assert_eq!(cleaned, "hello, world. are you here? yes!");
    }

    #[test]
    fn test_sentence_capitalization() {
        let input = "hello world. this is dex. are you ready?";
        let capitalized = DictationFormatter::capitalize_sentences(input);
        assert_eq!(capitalized, "Hello world. This is dex. Are you ready?");
    }

    #[test]
    fn test_developer_case_formatting() {
        assert_eq!(
            DictationFormatter::apply_dev_case("get user profile", DevCaseMode::CamelCase),
            "getUserProfile"
        );
        assert_eq!(
            DictationFormatter::apply_dev_case("user auth service", DevCaseMode::PascalCase),
            "UserAuthService"
        );
        assert_eq!(
            DictationFormatter::apply_dev_case("current session id", DevCaseMode::SnakeCase),
            "current_session_id"
        );
        assert_eq!(
            DictationFormatter::apply_dev_case("chat step card", DevCaseMode::KebabCase),
            "chat-step-card"
        );
    }

    #[test]
    fn test_full_pipeline_formatting() {
        let profile = LanguageProfile::default();
        let raw = "um hello comma world period are you there question mark";
        let formatted = DictationFormatter::format(raw, &profile, None);
        assert_eq!(formatted, "Hello, world. Are you there?");
    }
}
