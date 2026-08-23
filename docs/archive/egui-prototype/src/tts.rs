//! Text-to-speech — Dex talks back out loud using Windows SAPI.
//!
//! Uses the Windows Speech API (ISpVoice) through the `windows` crate — free,
//! offline, no API keys. Runs on a worker thread so the UI never blocks while
//! a sentence is being spoken. The user can pick any installed SAPI voice;
//! the choice is applied via `<voice required="…"/>` XML markup.

use windows::core::{w, PCWSTR};
use windows::Win32::Media::Speech::{
    ISpObjectTokenCategory, ISpVoice, SpObjectTokenCategory, SpVoice,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_APARTMENTTHREADED,
};

/// Escape text so it is safe to hand SAPI with the `SPF_IS_XML` flag
/// (`&`, `<`, `>` are XML-significant; plain text would otherwise garble).
fn escape_xml(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            _ => out.push(ch),
        }
    }
    out
}

/// Wrap text in a `<voice required="…"/>` tag when a specific voice was
/// chosen (empty voice = system default, no markup).
fn with_voice(text: &str, voice: &str) -> String {
    let voice = voice.trim();
    if voice.is_empty() {
        return text.to_string();
    }
    format!("<voice required=\"{}\">{text}</voice>", escape_xml(voice))
}

/// Speak synchronously. Returns when the sentence finishes (or fails).
/// `voice` is a SAPI voice name (e.g. "Microsoft David Desktop"); empty =
/// system default.
pub fn speak(text: &str, voice: &str) -> Result<(), String> {
    let text = escape_xml(text.trim());
    if text.is_empty() {
        return Ok(());
    }
    let text = with_voice(&text, voice);
    unsafe {
        let hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let result = (|| {
            let sapi_voice: ISpVoice = CoCreateInstance(&SpVoice, None, CLSCTX_ALL)?;
            let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
            // SPF_IS_XML (0x8) lets us pass escaped markup safely.
            sapi_voice.Speak(PCWSTR(wide.as_ptr()), 0x8, None)?;
            Ok::<(), windows::core::Error>(())
        })();
        // Balance only a fresh S_OK; S_FALSE/RPC_E_CHANGED_MODE must not uninit.
        if hr.0 == 0 {
            CoUninitialize();
        }
        result.map_err(|e| e.to_string())
    }
}

/// Speak on a background thread (fire-and-forget for the UI).
pub fn speak_async(text: String, voice: String) {
    std::thread::spawn(move || {
        let _ = speak(&text, &voice);
    });
}

/// Enumerate installed SAPI voices (cached after the first call — the set
/// only changes when the user installs new voices, and a stale list for a
/// settings picker is harmless). Never panics; returns whatever is
/// available, or an empty vec if SAPI/COM is unavailable.
pub fn list_voices() -> Vec<String> {
    use std::sync::OnceLock;
    static CACHE: OnceLock<Vec<String>> = OnceLock::new();
    CACHE
        .get_or_init(|| {
            unsafe {
                let hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
                let result = (|| {
                    let category: ISpObjectTokenCategory =
                        CoCreateInstance(&SpObjectTokenCategory, None, CLSCTX_ALL)?;
                    // "Voices" token category under HKLM\SOFTWARE\Microsoft\Speech.
                    let category_id: Vec<u16> =
                        "HKEY_LOCAL_MACHINE\\SOFTWARE\\Microsoft\\Speech\\Voices"
                            .encode_utf16()
                            .chain(std::iter::once(0))
                            .collect();
                    category.SetId(PCWSTR(category_id.as_ptr()), false)?;
                    let tokens =
                        category.EnumTokens(PCWSTR(std::ptr::null()), PCWSTR(std::ptr::null()))?;
                    let mut names = Vec::new();
                    let mut count: u32 = 0;
                    tokens.GetCount(&mut count)?;
                    for i in 0..count {
                        let token = tokens.Item(i)?;
                        // The token's "Description" registry value is the name
                        // shown in Windows' voice list (inherited ISpDataKey).
                        if let Ok(desc) = token.GetStringValue(w!("Description")) {
                            if let Ok(name) = desc.to_string() {
                                names.push(name);
                            }
                        }
                    }
                    names.sort();
                    Ok::<Vec<String>, windows::core::Error>(names)
                })();
                if hr.0 == 0 {
                    CoUninitialize();
                }
                result.unwrap_or_default()
            }
        })
        .clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xml_escaping_is_safe() {
        assert_eq!(escape_xml("a & b <c>"), "a &amp; b &lt;c&gt;");
        assert_eq!(escape_xml("plain"), "plain");
        assert_eq!(escape_xml(""), "");
    }

    #[test]
    fn voice_wrapping_uses_default_when_empty() {
        assert_eq!(with_voice("hello", ""), "hello");
        assert_eq!(with_voice("hello", "  "), "hello");
    }

    #[test]
    fn voice_wrapping_marks_up_selected_voice() {
        assert_eq!(
            with_voice("hello", "Microsoft David Desktop"),
            "<voice required=\"Microsoft David Desktop\">hello</voice>"
        );
        // Voice names that contain XML-significant chars must be escaped.
        assert_eq!(
            with_voice("hi", "A & B"),
            "<voice required=\"A &amp; B\">hi</voice>"
        );
    }
}
