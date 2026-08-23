//! Local command engine — turns free-text commands (typed **or** spoken) into
//! Win32 actions with no API key required. Anything it doesn't recognize is
//! passed through to the LLM chat instead, so Dex stays a normal assistant too.
//!
//! The pipeline is: `classify(text)` → a `Verb` (pure, unit-testable) →
//! `execute(verb)` runs it against `system.rs`, wrapping failures into
//! friendly replies.

use crate::system;

/// What a command ultimately does — everything the chat/voice layers need.
#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    /// A local reply to show in chat (and optionally speak aloud).
    Reply(String),
    /// Dex-internal window actions.
    OpenChat,
    OpenSettings,
    Sleep,
    Wake,
    Quit,
    /// Not a local command — hand the text to the LLM.
    Passthrough,
}

/// The parsed intent behind a command (no side effects).
#[derive(Debug, Clone, PartialEq)]
enum Verb {
    Open(String),
    Close(String),
    Minimize(String),
    Maximize(String),
    Restore(String),
    Focus(String),
    Type(String),
    Click,
    VolumeUp,
    VolumeDown,
    VolumeMute(bool),
    VolumeSet(f32),
    VolumeQuery,
    ListWindows,
    Stats,
    Battery,
    Clipboard,
    Screenshot,
    Workspace(String),
    Time,
    Date,
    Identity,
    Help,
    OpenChat,
    OpenSettings,
    Sleep,
    Wake,
    Quit,
}

/// Normalize a raw utterance: lowercase, collapse spaces, strip common
/// "wake" prefixes ("hey dex,", "please", "okay dex"…).
fn normalize(text: &str) -> String {
    let mut s = text.trim().to_ascii_lowercase();
    for prefix in [
        "hey dex,",
        "hey dex",
        "okay dex,",
        "okay dex",
        "please ",
        "can you ",
    ] {
        if s.starts_with(prefix) {
            s = s[prefix.len()..].to_string();
            break;
        }
    }
    let mut out = String::with_capacity(s.len());
    let mut prev_space = false;
    for c in s.trim().chars() {
        if c.is_whitespace() {
            if !prev_space {
                out.push(' ');
            }
            prev_space = true;
        } else {
            out.push(c);
            prev_space = false;
        }
    }
    out.trim().to_string()
}

/// Split "verb the rest" — strips a leading "the"/"a".
fn arg_of(text: &str, verb: &str) -> Option<String> {
    let rest = text[verb.len()..].trim();
    let rest = rest
        .strip_prefix("the ")
        .or_else(|| rest.strip_prefix("a "))
        .unwrap_or(rest)
        .trim();
    if rest.is_empty() {
        None
    } else {
        Some(rest.to_string())
    }
}

/// Parse a normalized utterance into a `Verb`. Returns `None` when the text is
/// not a command (→ passthrough to the LLM).
fn classify(t: &str) -> Option<Verb> {
    let t = normalize(t);

    // ── Dex-internal actions (checked before generic verbs) ──
    if t == "open chat" || t == "show chat" || t == "chat" || t == "open the chat" {
        return Some(Verb::OpenChat);
    }
    if t == "open settings" || t == "show settings" || t == "settings" || t == "open the settings" {
        return Some(Verb::OpenSettings);
    }
    if t == "sleep" || t == "go to sleep" || t == "take a nap" {
        return Some(Verb::Sleep);
    }
    if t == "wake up" || t == "wake" || t == "wakey wakey" {
        return Some(Verb::Wake);
    }
    if t == "quit"
        || t == "exit"
        || t == "quit dex"
        || t == "close dex"
        || t == "shut down"
        || t == "goodbye"
        || t == "good night"
    {
        return Some(Verb::Quit);
    }
    if t == "help"
        || t == "help me"
        || t == "what can you do"
        || t == "commands"
        || t == "list commands"
        || t == "how do i use you"
    {
        return Some(Verb::Help);
    }
    if t == "who are you" || t == "what are you" || t == "your name" || t == "introduce yourself" {
        return Some(Verb::Identity);
    }
    if t == "what time is it"
        || t == "what's the time"
        || t == "the time"
        || t == "time"
        || t == "tell me the time"
    {
        return Some(Verb::Time);
    }
    if t == "what's the date"
        || t == "what is the date"
        || t == "the date"
        || t == "date"
        || t == "today's date"
        || t == "what day is it"
    {
        return Some(Verb::Date);
    }
    if t == "what's open"
        || t == "what is open"
        || t == "list windows"
        || t == "what windows are open"
        || t == "what apps are open"
    {
        return Some(Verb::ListWindows);
    }
    if t == "stats" || t == "system stats" || t == "hardware stats" || t == "cpu" || t == "ram" {
        return Some(Verb::Stats);
    }
    if t == "battery" || t == "battery level" || t == "battery status" {
        return Some(Verb::Battery);
    }
    if t == "clipboard" || t == "read clipboard" || t == "paste clipboard" || t == "what's on clipboard" {
        return Some(Verb::Clipboard);
    }
    if t == "screenshot" || t == "take screenshot" || t == "capture screen" {
        return Some(Verb::Screenshot);
    }
    if t.starts_with("enter ") || t.starts_with("activate ") || t.ends_with(" mode") {
        let name = t
            .strip_prefix("enter ")
            .or_else(|| t.strip_prefix("activate "))
            .unwrap_or(&t);
        return Some(Verb::Workspace(name.to_string()));
    }

    // ── Volume ──
    if t == "volume up" || t == "turn it up" || t == "louder" {
        return Some(Verb::VolumeUp);
    }
    if t == "volume down" || t == "turn it down" || t == "quieter" {
        return Some(Verb::VolumeDown);
    }
    if t == "mute" || t == "mute volume" || t == "silence" || t == "volume mute" {
        return Some(Verb::VolumeMute(true));
    }
    if t == "unmute" || t == "unmute volume" || t == "unmute the volume" || t == "volume on" {
        return Some(Verb::VolumeMute(false));
    }
    if t == "what's the volume" || t == "volume" || t == "check volume" || t == "volume level" {
        return Some(Verb::VolumeQuery);
    }
    // "volume 50" / "set volume to 50" / "volume at 30 percent" / "volume 50%"
    if let Some(num) = parse_volume_level(&t) {
        return Some(Verb::VolumeSet(num));
    }

    // ── Window actions ──
    type WindowVerb = (&'static str, fn(String) -> Verb);
    let window_verbs: [WindowVerb; 13] = [
        ("close window ", Verb::Close),
        ("close the window ", Verb::Close),
        ("close ", Verb::Close),
        ("kill ", Verb::Close),
        ("minimize ", Verb::Minimize),
        ("minimise ", Verb::Minimize),
        ("maximize ", Verb::Maximize),
        ("maximise ", Verb::Maximize),
        ("restore ", Verb::Restore),
        ("unminimize ", Verb::Restore),
        ("focus ", Verb::Focus),
        ("switch to ", Verb::Focus),
        ("switch to the ", Verb::Focus),
    ];
    for (prefix, verb) in window_verbs {
        if t.starts_with(prefix) {
            if let Some(arg) = arg_of(&t, prefix) {
                return Some(verb(arg));
            }
            return None;
        }
    }
    // "show X" — window focus, unless it's one of Dex's windows (handled above).
    if t.strip_prefix("show ").is_some() {
        if let Some(arg) = arg_of(&t, "show ") {
            return Some(Verb::Focus(arg));
        }
    }

    // ── Launch ──
    for prefix in ["open ", "launch ", "start ", "run "] {
        if t.starts_with(prefix) {
            if let Some(arg) = arg_of(&t, prefix) {
                return Some(Verb::Open(arg));
            }
            return None;
        }
    }

    // ── Typing / clicking ──
    if let Some(rest) = t.strip_prefix("type the text ") {
        return Some(Verb::Type(rest.trim().to_string()));
    }
    if let Some(rest) = t.strip_prefix("type ") {
        return Some(Verb::Type(rest.trim().to_string()));
    }
    if t == "click" || t == "click now" || t == "left click" {
        return Some(Verb::Click);
    }

    None
}

/// "volume 50", "set volume to 50", "volume at 30 percent", "volume 50%".
fn parse_volume_level(t: &str) -> Option<f32> {
    let body = t
        .strip_prefix("set volume to ")
        .or_else(|| t.strip_prefix("set the volume to "))
        .or_else(|| t.strip_prefix("volume to "))
        .or_else(|| t.strip_prefix("volume at "))
        .or_else(|| t.strip_prefix("volume "))?;
    let digits: String = body
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    if digits.is_empty() {
        return None;
    }
    let v: f32 = digits.parse().ok()?;
    if !(0.0..=100.0).contains(&v) {
        return None;
    }
    Some(v / 100.0)
}

/// Execute a verb. Never panics — every outcome is a reply/effect.
fn run(verb: Verb, system_control: bool) -> Effect {
    let sys = |v: Verb| -> Effect {
        if !system_control {
            return Effect::Reply(
                "System control is turned off — enable it in Settings → System.".to_string(),
            );
        }
        match v {
            Verb::Open(target) => match system::open(&target) {
                Ok(()) => Effect::Reply(format!("Opening {target}…")),
                Err(e) => Effect::Reply(format!("Error: {e}")),
            },
            Verb::Close(target) => match system::close_window(&target) {
                Ok(()) => Effect::Reply(format!("Closing {target}…")),
                Err(e) => Effect::Reply(format!("Error: {e}")),
            },
            Verb::Minimize(target) => match system::minimize_window(&target) {
                Ok(()) => Effect::Reply(format!("Minimized {target}.")),
                Err(e) => Effect::Reply(format!("Error: {e}")),
            },
            Verb::Maximize(target) => match system::maximize_window(&target) {
                Ok(()) => Effect::Reply(format!("Maximized {target}.")),
                Err(e) => Effect::Reply(format!("Error: {e}")),
            },
            Verb::Restore(target) => match system::restore_window(&target) {
                Ok(()) => Effect::Reply(format!("Restored {target}.")),
                Err(e) => Effect::Reply(format!("Error: {e}")),
            },
            Verb::Focus(target) => match system::focus_window(&target) {
                Ok(()) => Effect::Reply(format!("Switched to {target}.")),
                Err(e) => Effect::Reply(format!("Error: {e}")),
            },
            Verb::Type(text) => match system::type_text(&text) {
                Ok(()) => Effect::Reply("Typed it.".to_string()),
                Err(e) => Effect::Reply(format!("Error: {e}")),
            },
            Verb::Click => match system::mouse_click_at_cursor() {
                Ok(()) => Effect::Reply("Clicked.".to_string()),
                Err(e) => Effect::Reply(format!("Error: {e}")),
            },
            Verb::VolumeUp => match system::volume_step(0.1) {
                Ok(()) => Effect::Reply("Volume up.".to_string()),
                Err(e) => Effect::Reply(format!("Error: {e}")),
            },
            Verb::VolumeDown => match system::volume_step(-0.1) {
                Ok(()) => Effect::Reply("Volume down.".to_string()),
                Err(e) => Effect::Reply(format!("Error: {e}")),
            },
            Verb::VolumeMute(m) => match system::volume_mute(m) {
                Ok(()) => Effect::Reply(if m { "Muted." } else { "Unmuted." }.to_string()),
                Err(e) => Effect::Reply(format!("Error: {e}")),
            },
            Verb::VolumeSet(v) => match system::volume_set(v) {
                Ok(()) => Effect::Reply(format!("Volume set to {}%.", (v * 100.0).round() as u32)),
                Err(e) => Effect::Reply(format!("Error: {e}")),
            },
            Verb::VolumeQuery => match system::volume_get() {
                Ok(v) => Effect::Reply(format!("Volume is at {}%.", (v * 100.0).round() as u32)),
                Err(e) => Effect::Reply(format!("Error: {e}")),
            },
            Verb::ListWindows => {
                Effect::Reply(format!("Open windows: {}", system::window_summary()))
            }
            Verb::Stats => {
                Effect::Reply(system::get_system_stats())
            }
            Verb::Battery => {
                Effect::Reply(system::get_battery_info())
            }
            Verb::Clipboard => match crate::clipboard::read_clipboard_text() {
                Ok(text) => Effect::Reply(format!("Clipboard: {text}")),
                Err(e) => Effect::Reply(format!("Clipboard empty: {e}")),
            },
            Verb::Screenshot => match crate::screen::capture_screen_png() {
                Ok(_) => Effect::Reply("Captured screen.".to_string()),
                Err(e) => Effect::Reply(format!("Screen capture error: {e}")),
            },
            Verb::Workspace(name) => {
                let settings = crate::settings::load_settings();
                match crate::workspace::activate_preset(&name, &settings.workspace_presets) {
                    Ok(msg) => Effect::Reply(msg),
                    Err(e) => Effect::Reply(format!("Error: {e}")),
                }
            }
            _ => Effect::Passthrough,
        }
    };

    match verb {
        Verb::OpenChat => Effect::OpenChat,
        Verb::OpenSettings => Effect::OpenSettings,
        Verb::Sleep => Effect::Sleep,
        Verb::Wake => Effect::Wake,
        Verb::Quit => Effect::Quit,
        Verb::Help => Effect::Reply(help_text()),
        Verb::Identity => Effect::Reply(
            "I'm Dex — your desktop pet companion. I live on your screen, chat with you, \
             and can control your PC by voice or text: screen vision, file search, web search, memory, open apps, close windows, \
             adjust volume, and more. Say “help” for the full list."
                .to_string(),
        ),
        Verb::Time => Effect::Reply(format!("It's {}.", system::time_now())),
        Verb::Date => Effect::Reply(format!("Today is {}.", system::date_now())),
        v @ (Verb::Open(_)
        | Verb::Close(_)
        | Verb::Minimize(_)
        | Verb::Maximize(_)
        | Verb::Restore(_)
        | Verb::Focus(_)
        | Verb::Type(_)
        | Verb::Click
        | Verb::VolumeUp
        | Verb::VolumeDown
        | Verb::VolumeMute(_)
        | Verb::VolumeSet(_)
        | Verb::VolumeQuery
        | Verb::ListWindows
        | Verb::Stats
        | Verb::Battery
        | Verb::Clipboard
        | Verb::Screenshot
        | Verb::Workspace(_)) => sys(v),
    }
}

fn help_text() -> String {
    [
        "Here's what I can do:",
        "• “open calculator” / “launch chrome” / “open youtube.com”",
        "• “close notepad” / “minimize chrome” / “focus spotify”",
        "• “volume up” / “volume 40” / “mute” / “unmute”",
        "• “type hello world” / “click”",
        "• “what's open” / “what time is it” / “what's the date”",
        "• “open chat” / “open settings” / “sleep” / “wake up” / “quit”",
        "Anything else — just ask me like a normal assistant.",
    ]
    .join("\n")
}

/// The public entry point. `system_control` gates the Win32 verbs.
pub fn execute(text: &str, system_control: bool) -> Effect {
    match classify(text) {
        Some(verb) => run(verb, system_control),
        None => Effect::Passthrough,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn verb_of(text: &str) -> Option<Verb> {
        classify(text)
    }

    #[test]
    fn dex_actions() {
        assert_eq!(verb_of("open chat"), Some(Verb::OpenChat));
        assert_eq!(verb_of("Hey dex, open settings"), Some(Verb::OpenSettings));
        assert_eq!(verb_of("show chat"), Some(Verb::OpenChat));
        assert_eq!(verb_of("sleep"), Some(Verb::Sleep));
        assert_eq!(verb_of("wake up"), Some(Verb::Wake));
        assert_eq!(verb_of("quit"), Some(Verb::Quit));
        assert_eq!(verb_of("goodbye"), Some(Verb::Quit));
    }

    #[test]
    fn launch_verbs() {
        assert_eq!(
            verb_of("open calculator"),
            Some(Verb::Open("calculator".into()))
        );
        assert_eq!(
            verb_of("open the calculator"),
            Some(Verb::Open("calculator".into()))
        );
        assert_eq!(verb_of("launch chrome"), Some(Verb::Open("chrome".into())));
        assert_eq!(verb_of("start spotify"), Some(Verb::Open("spotify".into())));
        assert_eq!(verb_of("run notepad"), Some(Verb::Open("notepad".into())));
        assert_eq!(
            verb_of("open youtube.com"),
            Some(Verb::Open("youtube.com".into()))
        );
    }

    #[test]
    fn window_verbs() {
        assert_eq!(
            verb_of("close notepad"),
            Some(Verb::Close("notepad".into()))
        );
        assert_eq!(
            verb_of("close the notepad"),
            Some(Verb::Close("notepad".into()))
        );
        assert_eq!(verb_of("kill chrome"), Some(Verb::Close("chrome".into())));
        assert_eq!(
            verb_of("minimize chrome"),
            Some(Verb::Minimize("chrome".into()))
        );
        assert_eq!(
            verb_of("maximize notepad"),
            Some(Verb::Maximize("notepad".into()))
        );
        assert_eq!(
            verb_of("restore chrome"),
            Some(Verb::Restore("chrome".into()))
        );
        assert_eq!(verb_of("focus chrome"), Some(Verb::Focus("chrome".into())));
        assert_eq!(
            verb_of("switch to spotify"),
            Some(Verb::Focus("spotify".into()))
        );
        assert_eq!(verb_of("show chrome"), Some(Verb::Focus("chrome".into())));
    }

    #[test]
    fn volume_verbs() {
        assert_eq!(verb_of("volume up"), Some(Verb::VolumeUp));
        assert_eq!(verb_of("volume down"), Some(Verb::VolumeDown));
        assert_eq!(verb_of("mute"), Some(Verb::VolumeMute(true)));
        assert_eq!(verb_of("unmute"), Some(Verb::VolumeMute(false)));
        assert_eq!(verb_of("volume 50"), Some(Verb::VolumeSet(0.5)));
        assert_eq!(verb_of("set volume to 25"), Some(Verb::VolumeSet(0.25)));
        assert_eq!(verb_of("volume at 80 percent"), Some(Verb::VolumeSet(0.8)));
        assert_eq!(verb_of("volume 100%"), Some(Verb::VolumeSet(1.0)));
        assert_eq!(verb_of("what's the volume"), Some(Verb::VolumeQuery));
    }

    #[test]
    fn typing_and_clicking() {
        assert_eq!(
            verb_of("type hello world"),
            Some(Verb::Type("hello world".into()))
        );
        assert_eq!(
            verb_of("type the text good morning"),
            Some(Verb::Type("good morning".into()))
        );
        assert_eq!(verb_of("click"), Some(Verb::Click));
    }

    #[test]
    fn queries() {
        assert_eq!(verb_of("what time is it"), Some(Verb::Time));
        assert_eq!(verb_of("time"), Some(Verb::Time));
        assert_eq!(verb_of("what's the date"), Some(Verb::Date));
        assert_eq!(verb_of("what's open"), Some(Verb::ListWindows));
        assert_eq!(verb_of("help"), Some(Verb::Help));
        assert_eq!(verb_of("who are you"), Some(Verb::Identity));
    }

    #[test]
    fn unknowns_pass_through() {
        assert_eq!(verb_of("tell me a story"), None);
        assert_eq!(verb_of("write a haiku"), None);
        assert_eq!(verb_of(""), None);
    }

    #[test]
    fn execute_returns_effects() {
        assert_eq!(execute("open chat", true), Effect::OpenChat);
        assert_eq!(execute("tell me a story", true), Effect::Passthrough);
        match execute("help", true) {
            Effect::Reply(s) => assert!(s.contains("open calculator")),
            other => panic!("expected reply, got {other:?}"),
        }
        match execute("what time is it", true) {
            Effect::Reply(s) => assert!(s.contains("It's")),
            other => panic!("expected reply, got {other:?}"),
        }
    }

    #[test]
    fn system_control_gate() {
        // A system verb with control disabled must reply, not execute.
        match execute("close notepad", false) {
            Effect::Reply(s) => assert!(s.contains("System control")),
            other => panic!("expected gated reply, got {other:?}"),
        }
    }

    #[test]
    fn normalize_cleans_input() {
        assert_eq!(normalize("  Hey Dex,   Open   Chat  "), "open chat");
        assert_eq!(normalize("Please close notepad"), "close notepad");
    }
}
