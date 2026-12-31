//! Local Control CLI (`dex status`, `dictation`, `paste-last`, `transcribe`,
//! `meetings`, `history`, `vocabulary`, `model`, `settings`, `mcp`) (M5).

use serde_json::json;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CliCommand {
    Status,
    Dictation { action: String },
    PasteLast,
    Transcribe { file: String },
    Meetings { query: Option<String> },
    History { query: Option<String> },
    Vocabulary { action: String, value: Option<String> },
    Model,
    Settings,
    Mcp,
}

pub fn parse_cli_args(args: &[String]) -> Result<Option<CliCommand>, String> {
    let Some(first) = args.first() else {
        return Ok(None);
    };
    let cmd = match first.as_str() {
        "status" => CliCommand::Status,
        "dictation" => CliCommand::Dictation {
            action: args.get(1).cloned().unwrap_or_else(|| "status".into()),
        },
        "paste-last" => CliCommand::PasteLast,
        "transcribe" => {
            let file = args
                .get(1)
                .cloned()
                .ok_or_else(|| "Usage: dex transcribe <audio-or-video-file>".to_string())?;
            CliCommand::Transcribe { file }
        }
        "meetings" => CliCommand::Meetings {
            query: args.get(1).cloned(),
        },
        "history" => CliCommand::History {
            query: args.get(1).cloned(),
        },
        "vocabulary" => CliCommand::Vocabulary {
            action: args.get(1).cloned().unwrap_or_else(|| "list".into()),
            value: args.get(2).cloned(),
        },
        "model" => CliCommand::Model,
        "settings" => CliCommand::Settings,
        "mcp" => CliCommand::Mcp,
        _ => return Ok(None),
    };
    Ok(Some(cmd))
}

/// Execute a parsed CLI command locally (exits with status code).
pub fn run_cli(cmd: CliCommand) -> Result<String, String> {
    match cmd {
        CliCommand::Mcp => {
            crate::mcp_server::run_stdio_server();
            Ok(String::new())
        }
        CliCommand::Status => {
            let s = crate::state::settings::load_settings();
            Ok(serde_json::to_string_pretty(&json!({
                "model": s.model,
                "llama_port": s.llama_port,
                "wake_word_enabled": s.wake_word_enabled,
                "dictation_trigger_mode": s.dictation_trigger_mode,
                "parakeet_model": s.parakeet_model,
            }))
            .unwrap_or_default())
        }
        CliCommand::Dictation { action } => Ok(json!({ "dictation": action, "note": "Use the running Dex app or loopback bridge API" }).to_string()),
        CliCommand::PasteLast => {
            let h = crate::voice::history::DictationHistory::new();
            match h.latest() {
                Some(entry) => Ok(entry.final_text),
                None => Err("No dictation history found".into()),
            }
        }
        CliCommand::Transcribe { file } => {
            let p = Path::new(&file);
            if !crate::meetings::is_supported_media_file(p) {
                return Err(format!("Unsupported media file extension: {}", p.display()));
            }
            if !p.is_file() {
                return Err(format!("File does not exist: {}", p.display()));
            }
            Ok(json!({ "file": file, "status": "validated", "note": "Open Meetings -> Transcribe File in Dex to decode with local ASR model" }).to_string())
        }
        CliCommand::Meetings { query } => {
            let mgr = crate::meetings::MeetingsManager::shared();
            let items = match query {
                Some(ref q) => mgr.search(q),
                None => mgr.list(),
            };
            Ok(serde_json::to_string_pretty(&items).unwrap_or_default())
        }
        CliCommand::History { query } => {
            let h = crate::voice::history::DictationHistory::new();
            let items = h.search(query.as_deref().unwrap_or(""), 50);
            Ok(serde_json::to_string_pretty(&items).unwrap_or_default())
        }
        CliCommand::Vocabulary { action, value } => {
            let dict = crate::voice::dictionary::PersonalDictionary::new();
            match action.as_str() {
                "add" => {
                    let term = value.ok_or_else(|| "Usage: dex vocabulary add <term>".to_string())?;
                    dict.add_term(&term)?;
                    Ok(format!("Added '{term}'"))
                }
                "remove" => {
                    let term = value.ok_or_else(|| "Usage: dex vocabulary remove <term>".to_string())?;
                    dict.remove_term(&term)?;
                    Ok(format!("Removed '{term}'"))
                }
                _ => Ok(serde_json::to_string_pretty(&dict.list_terms()).unwrap_or_default()),
            }
        }
        CliCommand::Model => {
            Ok(serde_json::to_string_pretty(&crate::voice::asr::catalog::list_speech_models())
                .unwrap_or_default())
        }
        CliCommand::Settings => {
            let mut s = crate::state::settings::load_settings();
            s.has_telegram_token = !s.telegram_bot_token.trim().is_empty();
            s.telegram_bot_token = String::new();
            Ok(serde_json::to_string_pretty(&s).unwrap_or_default())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cli_parser_handles_all_hex_parity_subcommands() {
        let s = |xs: &[&str]| xs.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        assert_eq!(parse_cli_args(&s(&["status"])).unwrap(), Some(CliCommand::Status));
        assert_eq!(parse_cli_args(&s(&["paste-last"])).unwrap(), Some(CliCommand::PasteLast));
        assert_eq!(parse_cli_args(&s(&["mcp"])).unwrap(), Some(CliCommand::Mcp));
        assert_eq!(parse_cli_args(&s(&["model"])).unwrap(), Some(CliCommand::Model));
        assert_eq!(parse_cli_args(&s(&["settings"])).unwrap(), Some(CliCommand::Settings));
        assert_eq!(
            parse_cli_args(&s(&["transcribe", "a.wav"])).unwrap(),
            Some(CliCommand::Transcribe { file: "a.wav".into() })
        );
        assert!(parse_cli_args(&s(&["transcribe"])).is_err());
        assert_eq!(parse_cli_args(&s(&["meetings", "ship"])).unwrap(), Some(CliCommand::Meetings { query: Some("ship".into()) }));
        assert_eq!(parse_cli_args(&s(&["vocabulary", "add", "Tauri"])).unwrap(), Some(CliCommand::Vocabulary { action: "add".into(), value: Some("Tauri".into()) }));
        assert_eq!(parse_cli_args(&s(&[])).unwrap(), None);
    }
}
