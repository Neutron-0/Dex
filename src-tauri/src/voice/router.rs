//! Fast Deterministic Voice Command Router
//!
//! Evaluates spoken transcripts against high-confidence deterministic patterns:
//! - Direct tool invocation (e.g. "open VS Code", "take screenshot", "system stats")
//! - Conservative matching: any compound intent (e.g. "open X and tell me Y") or ambiguous question
//!   safely falls back to the full Execution Engine (LLM Planner).

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", content = "payload")]
pub enum DeterministicAction {
    /// Open/launch or focus an application
    OpenApp { app_name: String },
    /// Close an application or active window
    CloseApp { app_name: String },
    /// Focus an open application window
    FocusApp { app_name: String },
    /// Query system statistics (CPU, RAM, battery)
    GetSystemStats,
    /// Capture screenshot of the primary screen
    TakeScreenshot,
    /// List open windows on the desktop
    ListWindows,
    /// Cancel active voice/agent operation
    Cancel,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum RoutingDecision {
    /// High-confidence deterministic shortcut (executes directly via tool validator)
    Deterministic {
        action: DeterministicAction,
        confirmation_message: String,
    },
    /// Complex, multi-step, or ambiguous request (routed to ReAct Execution Engine)
    ExecutionEngine {
        prompt: String,
    },
}

pub struct VoiceRouter;

impl VoiceRouter {
    /// Route spoken transcript to either a deterministic shortcut or the ReAct Execution Engine.
    pub fn route(transcript: &str) -> RoutingDecision {
        let raw = transcript.trim();
        if raw.is_empty() {
            return RoutingDecision::ExecutionEngine { prompt: String::new() };
        }

        // Clean leading politeness phrases ("please", "can you", "could you", "dex", "hey dex")
        let cleaned = Self::strip_courtesy_prefixes(raw);
        let lower = cleaned.to_lowercase();

        // 1. COMPOUND / CONDITIONAL INTENT CHECK
        // If utterance contains conjunctions or multi-part clauses, DO NOT match deterministically
        if Self::is_compound_utterance(&lower) {
            return RoutingDecision::ExecutionEngine {
                prompt: raw.to_string(),
            };
        }

        // 2. CONVERSATIONAL / META QUESTIONS CHECK
        // e.g. "why did you close spotify?", "what does open mean?", "how do I take a screenshot?"
        if Self::is_meta_or_explanatory_question(&lower) {
            return RoutingDecision::ExecutionEngine {
                prompt: raw.to_string(),
            };
        }

        // 3. DETERMINISTIC EXACT PATTERNS

        // Cancel / Stop
        if lower == "cancel" || lower == "stop" || lower == "abort" || lower == "cancel that" {
            return RoutingDecision::Deterministic {
                action: DeterministicAction::Cancel,
                confirmation_message: "Cancelled.".to_string(),
            };
        }

        // Screenshot
        if lower == "take a screenshot"
            || lower == "take screenshot"
            || lower == "capture screen"
            || lower == "screenshot"
            || lower == "screen capture"
        {
            return RoutingDecision::Deterministic {
                action: DeterministicAction::TakeScreenshot,
                confirmation_message: "Taking screenshot.".to_string(),
            };
        }

        // System Stats
        if lower == "system stats"
            || lower == "get system stats"
            || lower == "show system stats"
            || lower == "what is my cpu usage"
            || lower == "what is my ram usage"
            || lower == "check cpu usage"
            || lower == "check system resources"
        {
            return RoutingDecision::Deterministic {
                action: DeterministicAction::GetSystemStats,
                confirmation_message: "Retrieving system statistics.".to_string(),
            };
        }

        // List Windows
        if lower == "list windows"
            || lower == "list open windows"
            || lower == "show open windows"
            || lower == "what windows are open"
        {
            return RoutingDecision::Deterministic {
                action: DeterministicAction::ListWindows,
                confirmation_message: "Listing open windows.".to_string(),
            };
        }

        // Open App ("open <app>", "launch <app>", "start <app>")
        for prefix in ["open ", "launch ", "start "] {
            if lower.starts_with(prefix) {
                let target = cleaned[prefix.len()..].trim().trim_matches(['.', '!', '?']).to_string();
                if !target.is_empty() && !Self::is_vague_target(&target) {
                    let formatted_app = Self::normalize_app_name(&target);
                    return RoutingDecision::Deterministic {
                        action: DeterministicAction::OpenApp {
                            app_name: formatted_app.clone(),
                        },
                        confirmation_message: format!("Opening {formatted_app}."),
                    };
                }
            }
        }

        // Close App ("close <app>", "exit <app>", "quit <app>")
        for prefix in ["close ", "exit ", "quit "] {
            if lower.starts_with(prefix) {
                let target = cleaned[prefix.len()..].trim().trim_matches(['.', '!', '?']).to_string();
                if !target.is_empty() && !Self::is_vague_target(&target) {
                    let formatted_app = Self::normalize_app_name(&target);
                    return RoutingDecision::Deterministic {
                        action: DeterministicAction::CloseApp {
                            app_name: formatted_app.clone(),
                        },
                        confirmation_message: format!("Closing {formatted_app}."),
                    };
                }
            }
        }

        // Focus App ("focus <app>", "switch to <app>", "go to <app>")
        for prefix in ["focus ", "switch to ", "go to "] {
            if lower.starts_with(prefix) {
                let target = cleaned[prefix.len()..].trim().trim_matches(['.', '!', '?']).to_string();
                if !target.is_empty() && !Self::is_vague_target(&target) {
                    let formatted_app = Self::normalize_app_name(&target);
                    return RoutingDecision::Deterministic {
                        action: DeterministicAction::FocusApp {
                            app_name: formatted_app.clone(),
                        },
                        confirmation_message: format!("Switching to {formatted_app}."),
                    };
                }
            }
        }

        // 4. Default: Safe fallback to Execution Engine
        RoutingDecision::ExecutionEngine {
            prompt: raw.to_string(),
        }
    }

    /// Strip polite courtesy prefixes ("please", "can you", "hey dex")
    fn strip_courtesy_prefixes(input: &str) -> &str {
        let mut s = input.trim();
        let prefixes = [
            "please ",
            "can you please ",
            "could you please ",
            "can you ",
            "could you ",
            "hey dex, ",
            "hey dex ",
            "dex, ",
            "dex ",
            "would you ",
        ];

        let mut changed = true;
        while changed {
            changed = false;
            let lower = s.to_lowercase();
            for prefix in prefixes {
                if lower.starts_with(prefix) {
                    s = s[prefix.len()..].trim();
                    changed = true;
                    break;
                }
            }
        }
        s
    }

    /// Detect multi-clause compound sentences ("open X and tell me Y", "close X but keep Y")
    fn is_compound_utterance(lower: &str) -> bool {
        let conjunctions = [
            " and ",
            " but ",
            " then ",
            " after that ",
            " also ",
            " while ",
            " because ",
            " so that ",
            " or else ",
        ];
        conjunctions.iter().any(|c| lower.contains(c))
    }

    /// Detect explanatory / interrogative queries that should NOT execute side effects
    fn is_meta_or_explanatory_question(lower: &str) -> bool {
        let meta_prefixes = [
            "why did you ",
            "why did dex ",
            "why did ",
            "how do i ",
            "how to ",
            "what does ",
            "explain ",
            "what happened when ",
        ];
        meta_prefixes.iter().any(|p| lower.starts_with(p))
    }

    /// Check if target name is too vague to be a distinct application
    fn is_vague_target(target: &str) -> bool {
        let lower = target.to_lowercase();
        let vague = [
            "it",
            "this",
            "that",
            "something",
            "everything",
            "the window",
            "the file",
            "the app",
            "a file",
        ];
        vague.contains(&lower.as_str())
    }

    /// Format and normalize common application names for Win32 lookup
    fn normalize_app_name(raw: &str) -> String {
        let lower = raw.to_lowercase();
        match lower.as_str() {
            "vs code" | "vscode" | "visual studio code" | "code" => "Visual Studio Code".to_string(),
            "chrome" | "google chrome" => "Google Chrome".to_string(),
            "edge" | "microsoft edge" => "Microsoft Edge".to_string(),
            "notepad" => "Notepad".to_string(),
            "spotify" => "Spotify".to_string(),
            "terminal" | "cmd" | "powershell" => "Windows Terminal".to_string(),
            "explorer" | "file explorer" | "files" => "File Explorer".to_string(),
            _ => raw.to_string(),
        }
    }
}
