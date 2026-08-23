//! Wispr Flow LLM Layer via Groq `groq/compound-mini` — formatting, filler removal, and agentic dictation.

use serde_json::json;
use crate::settings::AppSettings;

pub const WISPR_FLOW_SYSTEM_PROMPT: &str = 
"You are an invisible dictation formatting engine. Your input is raw, messy voice transcription. Remove all filler words (ums, ahs), correct false starts, and apply perfect punctuation. Output ONLY the final cleaned text string. Do not include markdown code blocks unless explicitly requested. Do not converse.";

/// Format raw voice transcription using Groq `compound-mini` or active provider.
pub async fn format_dictation(raw_text: &str, settings: &AppSettings) -> Result<String, String> {
    let text = raw_text.trim();
    if text.is_empty() {
        return Ok(String::new());
    }

    // Check for agentic command queries ("Pet, what is...", "Dex calculate...", etc.)
    let lower = text.to_ascii_lowercase();
    let is_command = lower.starts_with("pet") 
        || lower.starts_with("dex") 
        || lower.starts_with("hey pet") 
        || lower.starts_with("hey dex");

    if is_command {
        // Strip pet trigger word
        let query = text
            .trim_start_matches("hey ")
            .trim_start_matches("Hey ")
            .trim_start_matches("pet,")
            .trim_start_matches("Pet,")
            .trim_start_matches("dex,")
            .trim_start_matches("Dex,")
            .trim_start_matches("pet ")
            .trim_start_matches("Pet ")
            .trim_start_matches("dex ")
            .trim_start_matches("Dex ")
            .trim();

        // If it asks for time/date/system, handle immediately
        if query.contains("time") {
            return Ok(crate::system::time_now());
        }
        if query.contains("date") || query.contains("today") {
            return Ok(crate::system::date_now());
        }
        if query.contains("battery") {
            return Ok(crate::system::get_battery_info());
        }

        // Otherwise, ask LLM for direct concise answer
        let base_url = if settings.provider == "groq" {
            "https://api.groq.com/openai/v1"
        } else if !settings.base_url.is_empty() {
            &settings.base_url
        } else {
            "https://api.groq.com/openai/v1"
        };

        let model = if settings.provider == "groq" {
            "groq/compound-mini"
        } else if !settings.model.is_empty() {
            &settings.model
        } else {
            "groq/compound-mini"
        };

        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(8))
            .build()
            .map_err(|e| format!("HTTP client build error: {e}"))?;

        let payload = json!({
            "model": model,
            "messages": [
                {
                    "role": "system",
                    "content": "You are an agentic assistant for voice dictation. Provide a concise, direct answer to the user's question without pleasantries or conversational filler, ready to be injected into the user's active document."
                },
                {
                    "role": "user",
                    "content": query
                }
            ],
            "temperature": 0.3
        });

        let mut req = client.post(format!("{base_url}/chat/completions")).json(&payload);
        if !settings.api_key.is_empty() {
            req = req.header("Authorization", format!("Bearer {}", settings.api_key));
        }

        let resp = req.send().await.map_err(|e| format!("LLM request error: {e}"))?;
        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            return Err(format!("LLM returned {status}: {body}"));
        }

        let val: serde_json::Value = resp.json().await.map_err(|e| format!("JSON parse error: {e}"))?;
        let result = val["choices"][0]["message"]["content"]
            .as_str()
            .unwrap_or(query)
            .trim()
            .to_string();

        return Ok(result);
    }

    // Standard Wispr Flow dictation formatting:
    // If Groq API key is available, clean and punctuate.
    let base_url = if settings.provider == "groq" {
        "https://api.groq.com/openai/v1"
    } else if !settings.base_url.is_empty() {
        &settings.base_url
    } else {
        "https://api.groq.com/openai/v1"
    };

    let model = if settings.provider == "groq" {
        "groq/compound-mini"
    } else if !settings.model.is_empty() {
        &settings.model
    } else {
        "groq/compound-mini"
    };

    if settings.api_key.is_empty() && settings.provider != "custom" && settings.provider != "ollama" {
        // Fallback to local basic cleanup if no API key
        return Ok(clean_local_fallback(text));
    }

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(6))
        .build()
        .map_err(|e| format!("HTTP client build error: {e}"))?;

    let payload = json!({
        "model": model,
        "messages": [
            {
                "role": "system",
                "content": WISPR_FLOW_SYSTEM_PROMPT
            },
            {
                "role": "user",
                "content": text
            }
        ],
        "temperature": 0.1
    });

    let mut req = client.post(format!("{base_url}/chat/completions")).json(&payload);
    if !settings.api_key.is_empty() {
        req = req.header("Authorization", format!("Bearer {}", settings.api_key));
    }

    let resp = req.send().await.map_err(|e| format!("LLM request error: {e}"))?;
    if !resp.status().is_success() {
        // Graceful fallback to raw text if API rate-limited
        return Ok(clean_local_fallback(text));
    }

    let val: serde_json::Value = resp.json().await.map_err(|e| format!("JSON parse error: {e}"))?;
    let cleaned = val["choices"][0]["message"]["content"]
        .as_str()
        .unwrap_or(text)
        .trim()
        .to_string();

    Ok(cleaned)
}

/// Fast offline fallback cleanup for filler words and casing.
pub fn clean_local_fallback(text: &str) -> String {
    let fillers = ["um", "uh", "ah", "er", "like"];
    let words: Vec<&str> = text
        .split_whitespace()
        .filter(|w| {
            let lower = w.trim_matches(|c: char| !c.is_alphanumeric()).to_ascii_lowercase();
            !fillers.contains(&lower.as_str())
        })
        .collect();

    let mut cleaned = words.join(" ");
    if !cleaned.is_empty() {
        // Capitalize first character
        let mut chars = cleaned.chars();
        if let Some(first) = chars.next() {
            cleaned = first.to_uppercase().collect::<String>() + chars.as_str();
        }
    }
    cleaned
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_fallback_cleanup() {
        let raw = "um this is uh a test ah sentence";
        let cleaned = clean_local_fallback(raw);
        assert_eq!(cleaned, "This is a test sentence");
    }

    #[test]
    fn system_prompt_is_valid() {
        assert!(WISPR_FLOW_SYSTEM_PROMPT.contains("invisible dictation formatting engine"));
    }
}
