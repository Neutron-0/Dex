//! Dual-Path Intent Router
//!
//! Classifies incoming user queries into Conversational Q&A vs Action / Automation.
//! Allows general knowledge questions to answer instantly (<500ms) without spinning up
//! multi-step tool execution graphs, while routing real desktop actions to the ReAct agent loop.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IntentType {
    /// Pure conversational response or general question (no OS actuation required)
    Conversational,
    /// Desktop action, tool invocation, web research, or script execution
    Action,
}

pub struct IntentRouter;

impl IntentRouter {
    /// Classify a user prompt into Conversational vs Action with sub-millisecond heuristics
    pub fn classify(prompt: &str) -> IntentType {
        let trimmed = prompt.trim().to_lowercase();

        if trimmed.is_empty() {
            return IntentType::Conversational;
        }

        // 1. High-priority action triggers
        let action_prefixes = [
            "open ", "launch ", "start ", "run ", "close ", "kill ", "stop ",
            "play ", "pause ", "resume ", "skip ", "mute ", "unmute ", "volume ",
            "search ", "google ", "find ", "look up ", "research ",
            "screenshot ", "screen ", "click ", "type ", "press ", "send key",
            "lock ", "sleep ", "restart ", "shutdown ",
            "switch to ", "focus ", "snap ", "maximize ", "minimize ",
            "write ", "edit ", "patch ", "git ", "commit ", "checkout ", "refactor ",
            "copy ", "paste ", "learn ", "make a script", "create a script",
        ];

        for prefix in &action_prefixes {
            if trimmed.starts_with(prefix) {
                return IntentType::Action;
            }
        }

        // 2. High-priority action keywords anywhere in prompt
        let action_keywords = [
            "spotify", "youtube", "opera", "opera gx", "operagx", "chrome", "edge", "brave", "antigravity", "chatgpt", "vs code", "terminal",
            "play the song", "play music", "lock my pc", "lock the pc", "take a screenshot",
            "deep research", "web search", "search the web", "look at my screen",
            "make a bash", "make a powershell", "make a script", "create a script",
            "switch between", "shuttle", "git worktree",
        ];

        for kw in &action_keywords {
            if trimmed.contains(kw) {
                return IntentType::Action;
            }
        }

        // 3. Conversational / Informational question prefixes
        let conversational_prefixes = [
            "what is ", "what are ", "what was ", "what's ",
            "who is ", "who are ", "who was ",
            "why is ", "why does ", "why do ", "why did ",
            "how does ", "how do ", "how can i ", "how to ",
            "explain ", "tell me about ", "describe ", "define ",
            "hello", "hi ", "hey", "good morning", "good evening",
            "help", "what can you do", "who are you",
        ];

        for prefix in &conversational_prefixes {
            if trimmed.starts_with(prefix) {
                // If it asks "how to play music on spotify", it's still conversational knowledge unless instructed
                if !trimmed.contains("play ") && !trimmed.contains("open ") && !trimmed.contains("lock ") {
                    return IntentType::Conversational;
                }
            }
        }

        // Default: If it contains a question mark and no explicit action verbs, assume conversational
        if trimmed.ends_with('?') && !trimmed.contains("please open") && !trimmed.contains("please play") {
            return IntentType::Conversational;
        }

        // Fallback for short imperative commands
        if trimmed.split_whitespace().count() <= 4 && !trimmed.ends_with('?') {
            IntentType::Action
        } else {
            IntentType::Conversational
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_action_classification() {
        assert_eq!(IntentRouter::classify("open Spotify"), IntentType::Action);
        assert_eq!(IntentRouter::classify("play Bohemian Rhapsody"), IntentType::Action);
        assert_eq!(IntentRouter::classify("search the web for latest space news"), IntentType::Action);
        assert_eq!(IntentRouter::classify("lock my PC"), IntentType::Action);
        assert_eq!(IntentRouter::classify("switch to Antigravity"), IntentType::Action);
        assert_eq!(IntentRouter::classify("take a screenshot"), IntentType::Action);
    }

    #[test]
    fn test_conversational_classification() {
        assert_eq!(IntentRouter::classify("What is quantum computing?"), IntentType::Conversational);
        assert_eq!(IntentRouter::classify("Explain the difference between a thread and a process"), IntentType::Conversational);
        assert_eq!(IntentRouter::classify("Hello Dex!"), IntentType::Conversational);
        assert_eq!(IntentRouter::classify("Who was Alan Turing?"), IntentType::Conversational);
    }
}
