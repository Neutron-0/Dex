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

        // 3. Developer mode casing transformation (if configured). The
        // dictionary step below still runs afterwards (the old early
        // return skipped vocabulary corrections entirely in dev modes).
        let dev_case_applied =
            profile.dev_case_mode != DevCaseMode::Normal && profile.dev_case_mode != DevCaseMode::Auto;
        if dev_case_applied {
            text = Self::apply_dev_case(&text, profile.dev_case_mode);
        } else {
            // 4. Polish spacing around punctuation marks
            text = Self::clean_punctuation_spacing(&text);

            // 5. Capitalize sentences
            if profile.auto_capitalize {
                text = Self::capitalize_sentences(&text);
            }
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
        let style = crate::voice::cleanup::AppWritingStyle::from_process(active_app_process);
        if style == crate::voice::cleanup::AppWritingStyle::Literal
            && personalization.is_none()
            && profile.dev_case_mode == DevCaseMode::Normal
        {
            // Editors and terminals: preserve literal text + dictionary/snippets only,
            // never rewrite casing/punctuation or press Enter.
            let mut literal = raw_text.trim().to_string();
            if let Some(dict) = dictionary {
                literal = dict.apply_to_text(&literal);
            }
            return literal;
        }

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
                // Preserve only the TRAILING punctuation suffix ("um," -> ","
                // moves to the previous word). Collecting every non-alnum
                // char also dragged leading punctuation like "(um)" parens
                // onto the previous word.
                // Only sentence punctuation carries over ("um," -> ",");
                // brackets around a filler ("(um)") are dropped with it.
                let trailing: String = word
                    .chars()
                    .rev()
                    .take_while(|c| matches!(c, '.' | ',' | '!' | '?' | ';' | ':'))
                    .collect::<String>()
                    .chars()
                    .rev()
                    .collect();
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

    /// Split a word token into (leading punctuation, core, trailing
    /// punctuation) at alphanumeric boundaries.
    fn split_word_punct(word: &str) -> (String, String, String) {
        let first = word.find(|c: char| c.is_alphanumeric());
        let last = word.rfind(|c: char| c.is_alphanumeric());
        match (first, last) {
            (Some(f), Some(l)) if f <= l => (
                word[..f].to_string(),
                word[f..=l].to_string(),
                word[l + 1..].to_string(),
            ),
            _ => (String::new(), String::new(), word.to_string()),
        }
    }

    /// Helper to replace whole words only (case-insensitive) while protecting derived words.
    ///
    /// Whitespace separators are preserved verbatim (including the
    /// newlines inserted by earlier "new paragraph"/"new line"
    /// replacements, which the old split_whitespace+join destroyed).
    /// Leading punctuation of a matched word/phrase and trailing
    /// punctuation of its last word are kept around the replacement.
    fn replace_word_boundary_phrase(text: &str, phrase: &str, replacement: &str) -> String {
        // Tokenize into alternating word / whitespace-separator parts.
        let mut parts: Vec<(bool, String)> = Vec::new(); // (is_word, text)
        let mut cur = String::new();
        let mut cur_is_word: Option<bool> = None;
        for ch in text.chars() {
            let is_word = !ch.is_whitespace();
            match cur_is_word {
                Some(w) if w == is_word => cur.push(ch),
                Some(w) => {
                    parts.push((w, std::mem::take(&mut cur)));
                    cur_is_word = Some(is_word);
                    cur.push(ch);
                }
                None => {
                    cur_is_word = Some(is_word);
                    cur.push(ch);
                }
            }
        }
        if let Some(w) = cur_is_word {
            parts.push((w, cur));
        }
        if parts.is_empty() {
            return text.to_string();
        }

        let phrase_parts: Vec<&str> = phrase.split_whitespace().collect();
        let phrase_len = phrase_parts.len();
        // Word-part indices in order.
        let word_indices: Vec<usize> = parts
            .iter()
            .enumerate()
            .filter(|(_, (is_word, _))| *is_word)
            .map(|(i, _)| i)
            .collect();
        let core_of = |part_idx: usize| -> String {
            Self::split_word_punct(&parts[part_idx].1).1.to_lowercase()
        };

        let mut matched_word_positions: Vec<usize> = Vec::new(); // word_indices positions consumed
        let mut wi = 0usize;
        let mut replacements: std::collections::HashMap<usize, String> = std::collections::HashMap::new();
        while wi < word_indices.len() {
            let matches = wi + phrase_len <= word_indices.len()
                && (0..phrase_len).all(|off| {
                    core_of(word_indices[wi + off]) == phrase_parts[off].to_lowercase()
                });
            if matches {
                let first_lead = Self::split_word_punct(&parts[word_indices[wi]].1).0;
                let last_trail_full = Self::split_word_punct(&parts[word_indices[wi + phrase_len - 1]].1).2;
                let trail = last_trail_full
                    .strip_prefix(replacement)
                    .map(|s| s.to_string())
                    .unwrap_or(last_trail_full);
                replacements.insert(
                    wi,
                    format!("{first_lead}{replacement}{trail}"),
                );
                for off in 1..phrase_len {
                    matched_word_positions.push(wi + off);
                }
                wi += phrase_len;
            } else {
                wi += 1;
            }
        }
        let mut final_out = String::with_capacity(text.len());
        let mut word_pos = 0usize;
        for (is_word, part_text) in parts.iter() {
            if *is_word {
                if let Some(rep) = replacements.get(&word_pos) {
                    final_out.push_str(rep);
                } else if !matched_word_positions.contains(&word_pos) {
                    final_out.push_str(part_text);
                }
                word_pos += 1;
            } else {
                // Preserve separator unless it lies strictly INSIDE a
                // matched phrase (between its first word and a consumed
                // following word).
                let inside_phrase = {
                    let mut inside = false;
                    if word_pos >= 1 {
                        // separator following word (word_pos-1): inside a
                        // phrase iff that word was a phrase START and more
                        // phrase words follow, i.e. the next word position
                        // is a consumed continuation.
                        if replacements.contains_key(&(word_pos - 1))
                            && matched_word_positions.contains(&word_pos)
                        {
                            inside = true;
                        }
                    }
                    inside
                };
                // Glue punctuation replacements to the previous word: the
                // separator before a replacement that STARTS with sentence
                // punctuation (".", ",", "!", "?", ":", ";") is dropped, so
                // "end period." becomes "end." not "end .".
                let glue_punct = !inside_phrase
                    && part_text.chars().all(|c| c != '\n')
                    && replacements.get(&word_pos).is_some_and(|rep| {
                        rep.starts_with(['.', ',', '!', '?', ':', ';'])
                    });
                if !inside_phrase && !glue_punct {
                    final_out.push_str(part_text);
                }
            }
        }
        final_out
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

    /// Capitalize the first letter of each sentence.
    ///
    /// Exceptions so common text is not mangled: a period followed by a
    /// digit is a decimal (`3.14 is` stays lowercase), and a period after
    /// a single-letter abbreviation segment (`e.g. this`, `i.e. that`)
    /// does not start a new sentence.
    pub fn capitalize_sentences(text: &str) -> String {
        let chars: Vec<char> = text.chars().collect();
        let mut result = String::with_capacity(text.len());
        let mut capitalize_next = true;

        for (i, &ch) in chars.iter().enumerate() {
            if capitalize_next && ch.is_alphabetic() {
                result.extend(ch.to_uppercase());
                capitalize_next = false;
                continue;
            }
            result.push(ch);
            if ch == '.' {
                let next_is_digit = chars.get(i + 1).is_some_and(|c| c.is_ascii_digit());
                // Abbreviation/initial: a dot right after a SINGLE letter
                // ("e.g.", "i.e.", "U.S.A.") does not end a sentence. A
                // full word before the dot ("world.") does.
                let mut run = 0usize;
                let mut j = i;
                while j > 0 && chars[j - 1].is_alphabetic() {
                    run += 1;
                    j -= 1;
                }
                let abbrev = run == 1;
                if !next_is_digit && !abbrev {
                    capitalize_next = true;
                }
            } else if ch == '!' || ch == '?' || ch == '\n' {
                capitalize_next = true;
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
                        result.extend(chars.flat_map(|c| c.to_lowercase()));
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
                        result.extend(chars.flat_map(|c| c.to_lowercase()));
                    }
                }
                result
            }
            DevCaseMode::Normal | DevCaseMode::Auto => text.to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn profile() -> LanguageProfile {
        LanguageProfile {
            spoken_punctuation: true,
            remove_fillers: true,
            auto_capitalize: true,
            dev_case_mode: DevCaseMode::Normal,
            language: "en".to_string(),
        }
    }

    #[test]
    fn new_paragraph_newline_survives_formatting() {
        let out = DictationFormatter::format(
            "first part new paragraph second part period",
            &profile(),
            None,
        );
        assert!(out.contains("\n\n"), "paragraph break lost: {out:?}");
        assert!(out.ends_with('.'), "final period expected: {out:?}");
    }

    #[test]
    fn spoken_period_does_not_double_punctuation() {
        let out = DictationFormatter::replace_spoken_punctuation("end period.");
        assert_eq!(out, "end..".replace("..", "."));
        let out2 = DictationFormatter::replace_spoken_punctuation("hello comma, world");
        assert_eq!(out2, "hello, world");
    }

    #[test]
    fn capitalize_skips_decimals_and_abbreviations() {
        assert_eq!(
            DictationFormatter::capitalize_sentences("pi is 3.14 and e.g. this stays"),
            "Pi is 3.14 and e.g. this stays"
        );
        assert_eq!(
            DictationFormatter::capitalize_sentences("hello world. next sentence"),
            "Hello world. Next sentence"
        );
    }

    #[test]
    fn filler_leading_punct_not_dragged_to_previous_word() {
        let out = DictationFormatter::remove_fillers("hello (um) world");
        assert_eq!(out, "hello world");
    }
}
