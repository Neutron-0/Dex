//! Spoken Command Parser for Dictation
//!
//! Recognizes voice editing actions (e.g. "scratch that", "undo that") with strict confidence thresholding
//! so normal prose containing these words (e.g. "please scratch that off") passes through as plain text.

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpokenCommand {
    /// Delete the last dictated phrase or emit backspaces
    ScratchThat,
    /// Trailing "..., scratch that": discard THIS utterance only
    /// (nothing was injected yet, so no backspaces into prior text)
    DiscardUtterance,
    /// Clear entire current field / input
    ClearAll,
    /// Undo last action
    Undo,
    /// Regular text (no command matched)
    None,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandParseResult {
    pub command: SpokenCommand,
    pub remaining_text: String,
}

pub struct CommandParser;

impl CommandParser {
    /// Parse spoken utterance for voice editing commands.
    /// Returns the command and any remaining clean text to inject.
    pub fn parse(text: &str) -> CommandParseResult {
        let trimmed = text.trim();
        let lower = trimmed.to_lowercase();

        // 1. Exact / standalone command phrases (with optional trailing punctuation)
        let exact_phrases = [
            "scratch that",
            "scratch that.",
            "scratch that!",
            "scratch that?",
            "scratch that,",
            "delete that",
            "delete that.",
            "delete that!",
            "delete that?",
            "delete that,",
        ];

        if exact_phrases.contains(&lower.as_str()) {
            return CommandParseResult {
                command: SpokenCommand::ScratchThat,
                remaining_text: String::new(),
            };
        }

        if matches!(
            lower.as_str(),
            "clear all" | "clear all." | "clear field" | "clear field." | "clear text" | "clear text."
        ) {
            return CommandParseResult {
                command: SpokenCommand::ClearAll,
                remaining_text: String::new(),
            };
        }

        if matches!(
            lower.as_str(),
            "undo that" | "undo that." | "undo that?" | "undo" | "undo." | "undo?"
        ) {
            return CommandParseResult {
                command: SpokenCommand::Undo,
                remaining_text: String::new(),
            };
        }

        // 2. Trailing "scratch that": e.g. "meeting at noon, scratch that"
        // Discards THIS utterance (not yet injected) — never backspaces
        // into the previous dictation.
        let trailing = [", scratch that", ". scratch that"];
        for suffix in trailing {
            if lower.ends_with(suffix) && lower.len() > suffix.len() {
                return CommandParseResult {
                    command: SpokenCommand::DiscardUtterance,
                    remaining_text: String::new(),
                };
            }
        }

        // 3. Inline correction with explicit punctuation: e.g. "... scratch that, <correction>", "... actually, <correction>"
        let correction_markers = [
            ", scratch that,",
            ", scratch that ",
            ", actually,",
            ", actually ",
            ", i mean,",
            ", i mean ",
            ", wait no,",
            ", wait no ",
            ", make that,",
            ", make that ",
        ];

        for marker in correction_markers {
            // Search in the ORIGINAL text (boundary-safe): indices into the
            // lowercased copy misalign when lowercasing expands a char
            // (e.g. 'İ' → 'i̇'), which panicked the slice below.
            if let Some((pos, end)) = crate::utils::find_case_insensitive(trimmed, marker) {
                // Only treat as correction if there was text preceding the marker
                if pos > 0 {
                    let after = trimmed[end..].trim();
                    if !after.is_empty() {
                        return CommandParseResult {
                            command: SpokenCommand::None,
                            remaining_text: after.to_string(),
                        };
                    }
                }
            }
        }

        // 4. Default: preserve user intent and pass through as text
        CommandParseResult {
            command: SpokenCommand::None,
            remaining_text: trimmed.to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_exact_scratch_that() {
        let res = CommandParser::parse("scratch that");
        assert_eq!(res.command, SpokenCommand::ScratchThat);
        assert!(res.remaining_text.is_empty());

        let res2 = CommandParser::parse("Scratch that.");
        assert_eq!(res2.command, SpokenCommand::ScratchThat);
    }

    #[test]
    fn test_trailing_scratch_that() {
        // Trailing form discards THIS utterance only (not yet injected) —
        // it must not backspace into the previous dictation.
        let res = CommandParser::parse("hello world, scratch that");
        assert_eq!(res.command, SpokenCommand::DiscardUtterance);
        assert!(res.remaining_text.is_empty());

        let res2 = CommandParser::parse("Scratch that?");
        assert_eq!(res2.command, SpokenCommand::ScratchThat);
    }

    #[test]
    fn test_inline_correction() {
        let res = CommandParser::parse("we meet on Tuesday, scratch that, Wednesday");
        assert_eq!(res.command, SpokenCommand::None);
        assert_eq!(res.remaining_text, "Wednesday");

        let res2 = CommandParser::parse("call John, actually, Sarah");
        assert_eq!(res2.command, SpokenCommand::None);
        assert_eq!(res2.remaining_text, "Sarah");

        let res3 = CommandParser::parse("send to Alice, I mean, Bob");
        assert_eq!(res3.command, SpokenCommand::None);
        assert_eq!(res3.remaining_text, "Bob");
    }

    #[test]
    fn test_natural_speech_passthrough() {
        let res = CommandParser::parse("please scratch that item off the list");
        assert_eq!(res.command, SpokenCommand::None);
        assert_eq!(res.remaining_text, "please scratch that item off the list");

        let res2 = CommandParser::parse("actually I wanted to ask something");
        assert_eq!(res2.command, SpokenCommand::None);
        assert_eq!(res2.remaining_text, "actually I wanted to ask something");
    }

    #[test]
    fn inline_correction_survives_unicode_lowercase_expansion() {
        // 'İ' lowercases to two chars (i + combining dot): byte indices
        // from the lowercased copy previously mis-sliced/panicked here.
        let res = CommandParser::parse("İstanbul meeting, actually, Ankara");
        assert_eq!(res.command, SpokenCommand::None);
        assert_eq!(res.remaining_text, "Ankara");
    }
}
