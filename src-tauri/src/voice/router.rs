//! Fast Deterministic Voice Command Router
//!
//! Evaluates spoken transcripts against high-confidence deterministic patterns:
//! - Direct tool invocation (e.g. "open VS Code", "take screenshot", "system stats", "show numbers", "click 14")
//! - Conservative matching: any compound intent (e.g. "open X and tell me Y") or ambiguous question
//!   safely falls back to the full Execution Engine (LLM Planner).

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContinuityDirective {
    StopOrPause,
    SwitchWindow,
    ModifyLastAction,
    ExplainCurrentAction,
    ResumeOrContinue,
    UndoLastAction,
}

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
    /// Overlay numbered Set-of-Mark badges on interactive screen controls
    ShowSomNumbers,
    /// Click a numbered Set-of-Mark badge (e.g. "click 14")
    ClickSomNumber { number: u32 },
    /// Snap active window (left, right, top, bottom, maximize, minimize)
    SnapWindow { direction: String },
    /// Control hardware settings (volume, mute, brightness)
    ControlHardware { setting: String, action: String, value: Option<i64> },
    /// Spoken text manipulation (select all, delete line, indent, casing)
    VoiceTextEdit { action: String, target: Option<String>, replacement: Option<String> },
    /// Scroll mouse wheel (lines up/down)
    ScrollMouse { delta_lines: i32 },
    /// Send keyboard hotkey/shortcut
    SendHotkey { combination: String },
    /// Autonomous Deep Web Research
    DeepResearch { topic: String },
    /// Instant native skill execution
    ExecuteSkill { skill_id: String, skill_name: String },
    /// Self-engineering new skill from user instruction
    SelfEngineerSkill { intent: String, instruction: String },
    /// Mid-task conversational continuity / modification directive
    TaskContinuity { directive: ContinuityDirective, instruction: String },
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

        // Clean leading and trailing politeness phrases
        let cleaned = Self::clean_utterance(raw);
        let lower = cleaned.to_lowercase();

        // 0. MID-TASK CONTINUITY / INTERRUPTION DIRECTIVES
        // (before the raw meta-check below: "explain what you're doing" is
        // a continuity directive, not a meta question for the engine)
        if let Some(decision) = Self::match_continuity_directive(raw, &lower) {
            return decision;
        }

        // Meta/question check on the RAW utterance BEFORE cleaning takes
        // effect: cleaning strips courtesy prefixes, which previously
        // turned "tell me how to take a screenshot" into the command
        // "take a screenshot". Questions go to the engine, never shortcuts.
        {
            let raw_lower = raw.to_lowercase();
            if Self::is_meta_or_explanatory_question(&raw_lower)
                || raw_lower.starts_with("tell me how to")
                || raw_lower.starts_with("how to ")
                || raw_lower.starts_with("how do i")
                || raw_lower.starts_with("how can i")
            {
                return RoutingDecision::ExecutionEngine {
                    prompt: raw.to_string(),
                };
            }
        }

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

        // Self-Engineering Voice Teaching ("learn this: to [intent], do [instruction]" or "learn how to ...")
        if lower.starts_with("learn this:") || lower.starts_with("learn to ") || lower.starts_with("learn how to ") {
            let rest = lower.strip_prefix("learn this:").or_else(|| lower.strip_prefix("learn to ")).or_else(|| lower.strip_prefix("learn how to ")).unwrap_or("").trim();
            if let Some((intent, instruction)) = rest.split_once(':').or_else(|| rest.split_once(" do ")).or_else(|| rest.split_once(" use ")) {
                return RoutingDecision::Deterministic {
                    action: DeterministicAction::SelfEngineerSkill {
                        intent: intent.trim().to_string(),
                        instruction: instruction.trim().to_string(),
                    },
                    confirmation_message: format!("Learning how to {}...", intent.trim()),
                };
            }
        }

        // Lock PC (Instant Skill)
        if lower == "lock pc" || lower == "lock my pc" || lower == "lock screen" || lower == "lock workstation" || lower == "lock the pc" {
            return RoutingDecision::Deterministic {
                action: DeterministicAction::ExecuteSkill {
                    skill_id: "lock_pc".to_string(),
                    skill_name: "Lock PC".to_string(),
                },
                confirmation_message: "Locking PC.".to_string(),
            };
        }

        // Sleep PC (Instant Skill)
        if lower == "sleep" || lower == "sleep pc" || lower == "put pc to sleep" || lower == "sleep mode" || lower == "sleep the pc" {
            return RoutingDecision::Deterministic {
                action: DeterministicAction::ExecuteSkill {
                    skill_id: "sleep_pc".to_string(),
                    skill_name: "Sleep PC".to_string(),
                },
                confirmation_message: "Putting PC to sleep.".to_string(),
            };
        }

        // Empty Recycle Bin (Instant Skill)
        if lower == "empty recycle bin" || lower == "empty trash" || lower == "clear recycle bin" {
            return RoutingDecision::Deterministic {
                action: DeterministicAction::ExecuteSkill {
                    skill_id: "empty_recycle".to_string(),
                    skill_name: "Empty Recycle Bin".to_string(),
                },
                confirmation_message: "Emptying recycle bin.".to_string(),
            };
        }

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

        // System Stats & Hardware Temperature
        if lower == "system stats"
            || lower == "get system stats"
            || lower == "show system stats"
            || lower == "what is my cpu usage"
            || lower == "what is my ram usage"
            || lower == "check cpu usage"
            || lower == "check system resources"
            || lower == "what is my cpu temp"
            || lower == "what is my cpu temperature"
            || lower == "what's my cpu temp"
            || lower == "what's my cpu temperature"
            || lower == "what is the cpu temp"
            || lower == "what is the cpu temperature"
            || lower == "cpu temp"
            || lower == "cpu temperature"
            || lower == "how hot is my cpu"
            || lower == "how hot is my computer"
            || lower == "how hot is my pc"
            || lower == "system temperature"
            || lower == "check temperature"
            || lower == "pc temperature"
            || lower == "check cpu temp"
            || lower == "how is my pc running"
            || lower == "check my computer"
            || lower == "check my pc"
        {
            return RoutingDecision::Deterministic {
                action: DeterministicAction::GetSystemStats,
                confirmation_message: "Checking system stats.".to_string(),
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

        // Set-of-Mark: Show Numbers
        if lower == "show numbers"
            || lower == "show badges"
            || lower == "show click targets"
            || lower == "show som numbers"
            || lower == "display numbers"
        {
            return RoutingDecision::Deterministic {
                action: DeterministicAction::ShowSomNumbers,
                confirmation_message: "Displaying interactive numbers.".to_string(),
            };
        }

        // Set-of-Mark: Click Number ("click 14", "click number 14", "press 7", "badge 5", "tap 12")
        if let Some(num) = Self::extract_badge_number(&lower) {
            return RoutingDecision::Deterministic {
                action: DeterministicAction::ClickSomNumber { number: num },
                confirmation_message: format!("Clicking #{num}."),
            };
        }

        // Window Snapping ("snap left", "snap right", "maximize window", "minimize window")
        if lower == "snap left" || lower == "snap window left" {
            return RoutingDecision::Deterministic {
                action: DeterministicAction::SnapWindow { direction: "left".to_string() },
                confirmation_message: "Snapping window left.".to_string(),
            };
        }
        if lower == "snap right" || lower == "snap window right" {
            return RoutingDecision::Deterministic {
                action: DeterministicAction::SnapWindow { direction: "right".to_string() },
                confirmation_message: "Snapping window right.".to_string(),
            };
        }
        if lower == "maximize" || lower == "maximize window" || lower == "full screen" {
            return RoutingDecision::Deterministic {
                action: DeterministicAction::SnapWindow { direction: "maximize".to_string() },
                confirmation_message: "Maximizing window.".to_string(),
            };
        }
        if lower == "minimize" || lower == "minimize window" {
            return RoutingDecision::Deterministic {
                action: DeterministicAction::SnapWindow { direction: "minimize".to_string() },
                confirmation_message: "Minimizing window.".to_string(),
            };
        }

        // Hardware Controls ("mute", "unmute", "volume up", "volume down", "play", "pause", "resume", "skip", "next song")
        // NOTE: "stop music" is deliberately NOT here — VK_MEDIA_PLAY_PAUSE
        // toggles, so it would RESUME playback when already paused.
        if lower == "play" || lower == "play the song" || lower == "play music" || lower == "play song"
            || lower == "resume" || lower == "resume music" || lower == "resume the song"
            || lower == "pause" || lower == "pause the song" || lower == "pause music"
            || lower == "toggle playback" || lower == "media play"
        {
            return RoutingDecision::Deterministic {
                action: DeterministicAction::ControlHardware {
                    setting: "volume".to_string(),
                    action: "media_play_pause".to_string(),
                    value: None,
                },
                confirmation_message: "Toggled media playback.".to_string(),
            };
        }
        if lower == "next song" || lower == "next track" || lower == "skip" || lower == "skip song" || lower == "skip track" {
            return RoutingDecision::Deterministic {
                action: DeterministicAction::ControlHardware {
                    setting: "volume".to_string(),
                    action: "media_next".to_string(),
                    value: None,
                },
                confirmation_message: "Next track.".to_string(),
            };
        }
        if lower == "previous song" || lower == "previous track" || lower == "prev song" || lower == "restart song" {
            return RoutingDecision::Deterministic {
                action: DeterministicAction::ControlHardware {
                    setting: "volume".to_string(),
                    action: "media_prev".to_string(),
                    value: None,
                },
                confirmation_message: "Previous track.".to_string(),
            };
        }
        if lower == "mute" || lower == "mute audio" || lower == "mute system" {
            return RoutingDecision::Deterministic {
                action: DeterministicAction::ControlHardware { setting: "volume".to_string(), action: "mute".to_string(), value: None },
                confirmation_message: "Muted audio.".to_string(),
            };
        }
        if lower == "unmute" || lower == "unmute audio" {
            return RoutingDecision::Deterministic {
                action: DeterministicAction::ControlHardware { setting: "volume".to_string(), action: "unmute".to_string(), value: None },
                confirmation_message: "Unmuted audio.".to_string(),
            };
        }
        if lower == "volume up" || lower == "turn volume up" || lower == "louder" {
            return RoutingDecision::Deterministic {
                action: DeterministicAction::ControlHardware { setting: "volume".to_string(), action: "volume_up".to_string(), value: Some(10) },
                confirmation_message: "Increasing volume.".to_string(),
            };
        }
        if lower == "volume down" || lower == "turn volume down" || lower == "quieter" {
            return RoutingDecision::Deterministic {
                action: DeterministicAction::ControlHardware { setting: "volume".to_string(), action: "volume_down".to_string(), value: Some(10) },
                confirmation_message: "Decreasing volume.".to_string(),
            };
        }

        // Voice Text Editing ("select all", "delete line", "indent line", "unindent line")
        if lower == "select all" {
            return RoutingDecision::Deterministic {
                action: DeterministicAction::VoiceTextEdit { action: "select_all".to_string(), target: None, replacement: None },
                confirmation_message: "Selecting all text.".to_string(),
            };
        }
        if lower == "delete line" || lower == "delete this line" {
            return RoutingDecision::Deterministic {
                action: DeterministicAction::VoiceTextEdit { action: "delete_line".to_string(), target: None, replacement: None },
                confirmation_message: "Deleting line.".to_string(),
            };
        }
        if lower == "indent" || lower == "indent line" {
            return RoutingDecision::Deterministic {
                action: DeterministicAction::VoiceTextEdit { action: "indent".to_string(), target: None, replacement: None },
                confirmation_message: "Indenting line.".to_string(),
            };
        }
        if lower == "unindent" || lower == "unindent line" {
            return RoutingDecision::Deterministic {
                action: DeterministicAction::VoiceTextEdit { action: "unindent".to_string(), target: None, replacement: None },
                confirmation_message: "Unindenting line.".to_string(),
            };
        }

        // Mouse Scrolling ("scroll down", "scroll up", "page down", "page up")
        if lower == "scroll down" || lower == "scroll down a bit" {
            return RoutingDecision::Deterministic {
                action: DeterministicAction::ScrollMouse { delta_lines: -5 },
                confirmation_message: "Scrolling down.".to_string(),
            };
        }
        if lower == "scroll up" || lower == "scroll up a bit" {
            return RoutingDecision::Deterministic {
                action: DeterministicAction::ScrollMouse { delta_lines: 5 },
                confirmation_message: "Scrolling up.".to_string(),
            };
        }
        if lower == "page down" || lower == "scroll page down" {
            return RoutingDecision::Deterministic {
                action: DeterministicAction::ScrollMouse { delta_lines: -12 },
                confirmation_message: "Scrolling down a page.".to_string(),
            };
        }
        if lower == "page up" || lower == "scroll page up" {
            return RoutingDecision::Deterministic {
                action: DeterministicAction::ScrollMouse { delta_lines: 12 },
                confirmation_message: "Scrolling up a page.".to_string(),
            };
        }

        // Spoken Hotkeys ("press enter", "press escape", "save file", "copy this", "paste this")
        if lower == "press enter" || lower == "hit enter" {
            return RoutingDecision::Deterministic {
                action: DeterministicAction::SendHotkey { combination: "Enter".to_string() },
                confirmation_message: "Pressed Enter.".to_string(),
            };
        }
        if lower == "press escape" || lower == "hit escape" {
            return RoutingDecision::Deterministic {
                action: DeterministicAction::SendHotkey { combination: "Escape".to_string() },
                confirmation_message: "Pressed Escape.".to_string(),
            };
        }
        if lower == "save file" || lower == "save this" || lower == "press ctrl s" {
            return RoutingDecision::Deterministic {
                action: DeterministicAction::SendHotkey { combination: "Ctrl+S".to_string() },
                confirmation_message: "Saved file (Ctrl+S).".to_string(),
            };
        }
        if lower == "copy this" || lower == "copy selection" || lower == "press ctrl c" {
            return RoutingDecision::Deterministic {
                action: DeterministicAction::SendHotkey { combination: "Ctrl+C".to_string() },
                confirmation_message: "Copied (Ctrl+C).".to_string(),
            };
        }
        if lower == "paste this" || lower == "press ctrl v" {
            return RoutingDecision::Deterministic {
                action: DeterministicAction::SendHotkey { combination: "Ctrl+V".to_string() },
                confirmation_message: "Pasted (Ctrl+V).".to_string(),
            };
        }
        if lower == "switch window" || lower == "next window" || lower == "press alt tab" {
            return RoutingDecision::Deterministic {
                action: DeterministicAction::SendHotkey { combination: "Alt+Tab".to_string() },
                confirmation_message: "Switched window (Alt+Tab).".to_string(),
            };
        }

        // Autonomous Deep Research ("deep research <topic>", "research <topic>", "investigate <topic>", "search the web for <topic>")
        for prefix in ["deep research ", "research ", "investigate ", "search the web for "] {
            if lower.starts_with(prefix) {
                let topic = cleaned[prefix.len()..].trim().trim_matches(['.', '!', '?']).to_string();
                if !topic.is_empty() && topic.len() > 2 {
                    return RoutingDecision::Deterministic {
                        action: DeterministicAction::DeepResearch { topic: topic.clone() },
                        confirmation_message: format!("Researching {topic}."),
                    };
                }
            }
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

        // Focus App ("switch to <app>", "focus <app>", "bring up <app>")
        for prefix in ["switch to ", "focus ", "bring up "] {
            if lower.starts_with(prefix) {
                let target = cleaned[prefix.len()..].trim().trim_matches(['.', '!', '?']).to_string();
                if !target.is_empty() && !Self::is_vague_target(&target) {
                    let formatted_app = Self::normalize_app_name(&target);
                    return RoutingDecision::Deterministic {
                        action: DeterministicAction::FocusApp {
                            app_name: formatted_app.clone(),
                        },
                        confirmation_message: format!("Focusing {formatted_app}."),
                    };
                }
            }
        }

        // Fallback to Execution Engine
        RoutingDecision::ExecutionEngine {
            prompt: raw.to_string(),
        }
    }

    /// Extract numeric badge from phrases like "click 14", "click number 14", "badge 5", "tap 12"
    fn extract_badge_number(lower: &str) -> Option<u32> {
        let prefixes = ["click number ", "click badge ", "click ", "press ", "tap ", "badge "];
        for prefix in prefixes {
            if let Some(remainder) = lower.strip_prefix(prefix) {
                let remainder = remainder.trim();
                if let Ok(num) = remainder.parse::<u32>() {
                    return Some(num);
                }
            }
        }
        None
    }

    /// Match mid-task conversational continuity and interruption directives
    fn match_continuity_directive(raw: &str, lower: &str) -> Option<RoutingDecision> {
        let stripped = lower.trim_end_matches(['.', '!', '?']).trim();

        let directive = if matches!(
            stripped,
            "wait, don't do that"
                | "wait don't do that"
                | "don't do that"
                | "stop doing that"
                | "hold on"
                | "wait"
        ) {
            Some((ContinuityDirective::StopOrPause, "Paused and cancelled active operation."))
        } else if stripped == "use the other window" || stripped == "switch to the other window" {
            Some((ContinuityDirective::SwitchWindow, "Switching to the previous window."))
        } else if stripped.starts_with("actually, change that")
            || stripped.starts_with("actually change that")
            || stripped.starts_with("instead ")
        {
            Some((ContinuityDirective::ModifyLastAction, "Incorporating your updated instruction."))
        } else if stripped == "explain what you're doing"
            || stripped == "what are you doing"
            || stripped == "explain what you are doing"
        {
            Some((ContinuityDirective::ExplainCurrentAction, "Explaining current execution state."))
        } else if stripped == "continue" || stripped == "keep going" || stripped == "proceed" {
            Some((ContinuityDirective::ResumeOrContinue, "Continuing task."))
        } else if stripped == "undo that"
            || stripped == "undo that if possible"
            || stripped == "revert that"
        {
            Some((ContinuityDirective::UndoLastAction, "Attempting to undo last action."))
        } else {
            None
        };

        directive.map(|(dir, msg)| RoutingDecision::Deterministic {
            action: DeterministicAction::TaskContinuity {
                directive: dir,
                instruction: raw.to_string(),
            },
            confirmation_message: msg.to_string(),
        })
    }

    /// Clean leading and trailing courtesy phrases and punctuation from spoken input
    pub fn clean_utterance(s: &str) -> String {
        let mut cur = s.trim();
        let prefixes = [
            "dex, ", "dex ", "hey dex, ", "hey dex ", "please ", "can you ", "could you ",
            "would you ", "i want you to ", "i want to ", "i'd like to ",
            // "tell me how to " deliberately NOT stripped: it marks a
            // question ("tell me how to take a screenshot" must not
            // become the command "take a screenshot").
            "just ", "go ahead and ", "can we ",
        ];
        let suffixes = [
            " for me", " please", " right now", " now", " thanks", " thank you",
        ];

        let mut changed = true;
        while changed {
            changed = false;
            let lower = cur.to_lowercase();
            for p in &prefixes {
                if lower.starts_with(p) {
                    cur = cur[p.len()..].trim();
                    changed = true;
                    break;
                }
            }
            let lower = cur.to_lowercase();
            for sfx in &suffixes {
                if lower.ends_with(sfx) {
                    cur = cur[..cur.len() - sfx.len()].trim();
                    changed = true;
                    break;
                }
            }
            cur = cur.trim_end_matches(['.', '!', '?', ',']).trim();
        }
        cur.to_string()
    }


    /// Deterministically classify whether an utterance is an imperative desktop instruction/action
    /// vs an informational/conversational question.
    pub fn is_instruction(transcript: &str) -> bool {
        let cleaned = Self::clean_utterance(transcript);
        let lower = cleaned.to_lowercase();
        if lower.is_empty() {
            return false;
        }

        // If it starts with question words, it's asking / question
        let question_starters = [
            "what is", "what's", "what are", "what was", "what were", "what does", "what can",
            "who is", "who's", "who was", "who are",
            "where is", "where's", "where are",
            "when is", "when did", "when was",
            "why is", "why did", "why do", "why does", "why are", "why can't",
            "how do", "how does", "how can", "how is", "how are", "how much", "how many", "how to",
            "is it", "are you", "can an ai", "explain", "tell me about",
        ];
        for q in &question_starters {
            if lower.starts_with(q) {
                return false;
            }
        }

        // Imperative action verbs
        let action_verbs = [
            "open", "launch", "start", "close", "exit", "quit", "kill", "focus", "switch",
            "play", "pause", "resume", "stop", "skip", "mute", "unmute", "turn", "increase", "decrease",
            "lock", "sleep", "restart", "shutdown", "empty", "clear", "take", "capture",
            "snap", "maximize", "minimize", "restore", "scroll", "press", "hit", "save", "copy",
            "paste", "select", "delete", "indent", "unindent", "type", "click", "tap", "show", "hide",
            "find", "search for", "download", "install", "create", "write", "make", "run", "execute",
            "learn", "teach", "deep research", "research", "investigate",
        ];
        for verb in &action_verbs {
            if lower.starts_with(verb) {
                return true;
            }
        }

        // Action keywords anywhere in short queries
        lower.contains("screenshot") || lower.contains("recycle bin") || lower.contains("task manager")
            || lower.contains("lock screen") || lower.contains("sleep mode") || lower.contains("spotify")
            || lower.contains("volume") || lower.contains("music")
    }

    fn is_compound_utterance(lower: &str) -> bool {
        let conjunctions = [
            " and ", " then ", " but ", " after that ", " if ", " while ", " before ",
            " also ", " or ", " because ", " so that ", " with ",
        ];
        conjunctions.iter().any(|cfx| lower.contains(cfx))
    }

    fn is_meta_or_explanatory_question(lower: &str) -> bool {
        let meta_indicators = [
            "why did you", "what did you", "how do i", "how can i", "why is", "what is the difference",
            "explain", "what does", "who are you", "what can you do", "help me",
        ];
        meta_indicators.iter().any(|indfx| lower.starts_with(indfx))
    }

    fn is_vague_target(target: &str) -> bool {
        let lower = target.to_lowercase();
        let vague = [
            "something", "the window", "this", "that", "it", "an app", "application",
            "program", "file", "all", "everything",
        ];
        vague.contains(&lower.as_str())
    }

    fn normalize_app_name(target: &str) -> String {
        let lower = target.to_lowercase();
        match lower.as_str() {
            "code" | "vscode" | "vs code" | "visual studio code" => "Visual Studio Code".to_string(),
            "chrome" | "google chrome" => "Google Chrome".to_string(),
            "edge" | "microsoft edge" => "Microsoft Edge".to_string(),
            "opera" | "opera gx" | "operagx" | "opera-gx" => "Opera GX".to_string(),
            "brave" | "brave browser" => "Brave".to_string(),
            "firefox" | "mozilla firefox" => "Firefox".to_string(),
            "terminal" | "windows terminal" | "powershell" => "PowerShell".to_string(),
            "cmd" | "command prompt" => "Command Prompt".to_string(),
            "spotify" => "Spotify".to_string(),
            "discord" => "Discord".to_string(),
            "slack" => "Slack".to_string(),
            "notepad" => "Notepad".to_string(),
            "calculator" | "calc" => "Calculator".to_string(),
            _ => target.to_string(),
        }
    }

    /// 3-Tier Hybrid Routing: Regex (<0.05ms) -> Laya System 1 Decision Engine (~25ms) -> ReAct LLM Planner
    pub async fn route_with_laya(
        transcript: &str,
        laya_engine: &crate::engine::LayaEngine,
    ) -> RoutingDecision {
        let initial_decision = Self::route(transcript);
        match initial_decision {
            RoutingDecision::Deterministic { .. } => initial_decision,
            RoutingDecision::ExecutionEngine { prompt } => {
                let raw = prompt.trim();
                let lower = raw.to_lowercase();

                // Respect compound or explicit meta questions
                if Self::is_compound_utterance(&lower) || Self::is_meta_or_explanatory_question(&lower) {
                    return RoutingDecision::ExecutionEngine { prompt: prompt.clone() };
                }

                // Query Laya System 1 Decision Engine (source-aware: the
                // offline fallback invents confidences, so only a real
                // server prediction may be shown as a percentage).
                if let Some((intent, confidence, source)) =
                    laya_engine.classify_voice_intent_with_source(raw).await
                {
                    let conf_label = if source == "laya_server" {
                        format!(" (Laya: {:.0}%)", confidence * 100.0)
                    } else {
                        String::new()
                    };
                    match intent.as_str() {
                        "snap_window" => {
                            let direction = if lower.contains("left") {
                                "left"
                            } else if lower.contains("right") {
                                "right"
                            } else if lower.contains("top") || lower.contains("up") {
                                "top"
                            } else if lower.contains("bottom") || lower.contains("down") {
                                "bottom"
                            } else if lower.contains("max") {
                                "maximize"
                            } else if lower.contains("min") {
                                "minimize"
                            } else {
                                "left"
                            };
                            return RoutingDecision::Deterministic {
                                action: DeterministicAction::SnapWindow {
                                    direction: direction.to_string(),
                                },
                                confirmation_message: format!("Snapping window to {}{}.", direction, conf_label),
                            };
                        }
                        "system_stats" => {
                            return RoutingDecision::Deterministic {
                                action: DeterministicAction::GetSystemStats,
                                confirmation_message: format!("Gathering system stats{}.", conf_label),
                            };
                        }
                        "take_screenshot" => {
                            return RoutingDecision::Deterministic {
                                action: DeterministicAction::TakeScreenshot,
                                confirmation_message: format!("Capturing screenshot{}.", conf_label),
                            };
                        }
                        "control_hardware" => {
                            // "unmute" contains "mute": check it FIRST.
                            if lower.contains("unmute") {
                                return RoutingDecision::Deterministic {
                                    action: DeterministicAction::ControlHardware {
                                        setting: "volume".to_string(),
                                        action: "unmute".to_string(),
                                        value: None,
                                    },
                                    confirmation_message: "Unmuting audio.".to_string(),
                                };
                            } else if lower.contains("mute") {
                                return RoutingDecision::Deterministic {
                                    action: DeterministicAction::ControlHardware {
                                        setting: "volume".to_string(),
                                        action: "mute".to_string(),
                                        value: None,
                                    },
                                    confirmation_message: "Muting audio.".to_string(),
                                };
                            } else if lower.contains("up") || lower.contains("louder") {
                                return RoutingDecision::Deterministic {
                                    action: DeterministicAction::ControlHardware {
                                        setting: "volume".to_string(),
                                        action: "volume_up".to_string(),
                                        value: Some(10),
                                    },
                                    confirmation_message: "Increasing volume.".to_string(),
                                };
                            } else if lower.contains("down") || lower.contains("quieter") {
                                return RoutingDecision::Deterministic {
                                    action: DeterministicAction::ControlHardware {
                                        setting: "volume".to_string(),
                                        action: "volume_down".to_string(),
                                        value: Some(10),
                                    },
                                    confirmation_message: "Decreasing volume.".to_string(),
                                };
                            }
                        }
                        "deep_research" => {
                            let topic = raw
                                .trim_start_matches("research")
                                .trim_start_matches("deep research")
                                .trim_start_matches("investigate")
                                .trim()
                                .to_string();
                            if !topic.is_empty() {
                                return RoutingDecision::Deterministic {
                                    action: DeterministicAction::DeepResearch { topic: topic.clone() },
                                    confirmation_message: format!("Initiating autonomous deep research on '{}'{}...", topic, conf_label),
                                };
                            }
                        }
                        _ => {}
                    }
                }

                RoutingDecision::ExecutionEngine { prompt }
            }
        }
    }
}
