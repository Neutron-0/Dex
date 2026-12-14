//! Automated Test Suite for Phase 3 Smart Dictation Subsystem

use dex_lib::voice::commands::{CommandParser, SpokenCommand};
use dex_lib::voice::dictionary::PersonalDictionary;
use dex_lib::voice::formatter::DictationFormatter;
use dex_lib::voice::profile::{DevCaseMode, LanguageProfile};

#[test]
fn test_filler_removal() {
    let fillers = "um I think uh we should er definitely go ah today umm";
    let cleaned = DictationFormatter::remove_fillers(fillers);
    assert_eq!(cleaned, "I think we should definitely go today");
}

#[test]
fn test_spoken_punctuation_transformations() {
    let text = "hello comma world period are you ready question mark yes exclamation point";
    let formatted = DictationFormatter::replace_spoken_punctuation(text);
    // Punctuation replacements glue to the preceding word (no leading
    // space) — the spaced form was the old split/join artifact.
    assert_eq!(formatted, "hello, world. are you ready? yes!");
}

#[test]
fn test_word_boundary_collision_protection() {
    let profile = LanguageProfile::default();

    // 1. "periodically" must not become ".ically" or "period ."
    let s1 = DictationFormatter::format("we inspect periodically period", &profile, None);
    assert_eq!(s1, "We inspect periodically.");

    // 2. "questionable" must not become "?able"
    let s2 = DictationFormatter::format("this is questionable behavior period", &profile, None);
    assert_eq!(s2, "This is questionable behavior.");

    // 3. "comma-separated" or "pointing"
    let s3 = DictationFormatter::format("pointing out comma-separated values period", &profile, None);
    assert_eq!(s3, "Pointing out comma-separated values.");
}

#[test]
fn test_punctuation_spacing_polish() {
    let raw = "first line , second line . third line ? yes !";
    let cleaned = DictationFormatter::clean_punctuation_spacing(raw);
    assert_eq!(cleaned, "first line, second line. third line? yes!");
}

#[test]
fn test_multi_sentence_capitalization() {
    let input = "welcome to dex. let us begin. are you listening? great!";
    let capitalized = DictationFormatter::capitalize_sentences(input);
    assert_eq!(capitalized, "Welcome to dex. Let us begin. Are you listening? Great!");
}

#[test]
fn test_developer_case_formatting() {
    let input = "create new execution node";

    assert_eq!(
        DictationFormatter::apply_dev_case(input, DevCaseMode::CamelCase),
        "createNewExecutionNode"
    );
    assert_eq!(
        DictationFormatter::apply_dev_case(input, DevCaseMode::PascalCase),
        "CreateNewExecutionNode"
    );
    assert_eq!(
        DictationFormatter::apply_dev_case(input, DevCaseMode::SnakeCase),
        "create_new_execution_node"
    );
    assert_eq!(
        DictationFormatter::apply_dev_case(input, DevCaseMode::KebabCase),
        "create-new-execution-node"
    );
}

#[test]
fn test_command_parser_exact_scratch_that() {
    let r1 = CommandParser::parse("scratch that");
    assert_eq!(r1.command, SpokenCommand::ScratchThat);
    assert!(r1.remaining_text.is_empty());

    let r2 = CommandParser::parse("delete that.");
    assert_eq!(r2.command, SpokenCommand::ScratchThat);
}

#[test]
fn test_command_parser_inline_correction() {
    let r = CommandParser::parse("let us meet on Friday, scratch that, Thursday");
    assert_eq!(r.command, SpokenCommand::None);
    assert_eq!(r.remaining_text, "Thursday");
}

#[test]
fn test_command_parser_natural_speech_passthrough() {
    let r = CommandParser::parse("please scratch that item off the list");
    assert_eq!(r.command, SpokenCommand::None);
    assert_eq!(r.remaining_text, "please scratch that item off the list");
}

#[test]
fn test_personal_dictionary_local_persistence_and_application() {
    let test_dir = std::env::temp_dir().join(format!("dex_dict_test_{}", uuid::Uuid::new_v4()));
    let _ = std::fs::create_dir_all(&test_dir);
    let dict_path = test_dir.join("test_dictionary.json");

    let dict = PersonalDictionary::with_path(dict_path.clone());
    assert!(dict.list_terms().is_empty());

    // Add terms
    dict.add_term("PostgreSQL").unwrap();
    dict.add_term("Kubernetes").unwrap();
    dict.add_replacement("vs code", "VS Code").unwrap();

    let terms = dict.list_terms();
    assert_eq!(terms.len(), 2);
    assert!(terms.contains(&"PostgreSQL".to_string()));

    // Apply to text
    let raw = "we deploy postgresql on kubernetes using vs code";
    let formatted = dict.apply_to_text(raw);
    assert!(formatted.contains("PostgreSQL"));
    assert!(formatted.contains("Kubernetes"));
    assert!(formatted.contains("VS Code"));

    // Remove term
    dict.remove_term("Kubernetes").unwrap();
    assert_eq!(dict.list_terms().len(), 1);

    let _ = std::fs::remove_dir_all(&test_dir);
}

#[test]
fn test_full_smart_dictation_pipeline() {
    let profile = LanguageProfile::default();
    let raw = "um hello comma world period are you ready question mark";
    let formatted = DictationFormatter::format(raw, &profile, None);
    assert_eq!(formatted, "Hello, world. Are you ready?");
}
