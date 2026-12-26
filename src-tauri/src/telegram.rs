//! Telegram Bot Approval Channel (locked strictly to `telegram_chat_id`).
//!
//! Used for Tier-3 risky actions when the user is away from the PC.
//! Fail-closed invariant: no reply, timeout, network error, or mismatched
//! `chat_id` always resolves to `false` (reject).

use serde_json::{json, Value};
use std::time::{Duration, Instant};

use crate::state::settings::AppSettings;

pub fn is_configured(settings: &AppSettings) -> bool {
    !settings.telegram_bot_token.trim().is_empty()
        && !settings.telegram_chat_id.trim().is_empty()
        && settings.telegram_chat_id.trim().parse::<i64>().is_ok()
}

/// Parse an approval decision from a Telegram message text or callback_data
/// scoped to `step_id`.
pub fn parse_telegram_reply(text: &str, step_id: &str) -> Option<bool> {
    let trimmed = text.trim();
    if let Some(rest) = trimmed.strip_prefix("approve:") {
        return (rest == step_id).then_some(true);
    }
    if let Some(rest) = trimmed.strip_prefix("reject:") {
        return (rest == step_id).then_some(false);
    }

    let lower = trimmed.to_lowercase();
    match lower.as_str() {
        "yes" | "y" | "approve" | "/approve" | "ok" | "confirm" => Some(true),
        "no" | "n" | "reject" | "/reject" | "deny" | "cancel" | "stop" => Some(false),
        _ => None,
    }
}

/// Check whether a Telegram update originates from the authorized `chat_id`.
pub fn update_matches_chat_id(update: &Value, expected_chat_id: i64) -> Option<(i64, String)> {
    if let Some(cb) = update.get("callback_query") {
        let chat_id = cb["message"]["chat"]["id"].as_i64()?;
        if chat_id == expected_chat_id {
            let data = cb["data"].as_str().unwrap_or("").to_string();
            let update_id = update["update_id"].as_i64().unwrap_or(0);
            return Some((update_id, data));
        }
        return None;
    }
    if let Some(msg) = update.get("message") {
        let chat_id = msg["chat"]["id"].as_i64()?;
        if chat_id == expected_chat_id {
            let text = msg["text"].as_str().unwrap_or("").to_string();
            let update_id = update["update_id"].as_i64().unwrap_or(0);
            return Some((update_id, text));
        }
    }
    None
}

/// Send an approval prompt to the configured Telegram `chat_id` and wait up
/// to `timeout_secs` for an explicit Approve/Reject reply.
/// Returns `Ok(false)` on timeout or rejection (fail-closed).
pub async fn request_approval(
    token: &str,
    chat_id_str: &str,
    execution_id: &str,
    step_id: &str,
    tool_name: &str,
    intent: &str,
    timeout_secs: u64,
) -> Result<bool, String> {
    let expected_chat_id: i64 = chat_id_str
        .trim()
        .parse()
        .map_err(|_| "Invalid telegram_chat_id".to_string())?;
    let token = token.trim();
    if token.is_empty() {
        return Ok(false);
    }

    let client = crate::utils::shared_http_client();
    let api_base = format!("https://api.telegram.org/bot{token}");

    // Drain any stale updates first so old messages cannot auto-approve.
    let mut offset: i64 = 0;
    if let Ok(resp) = client
        .get(format!("{api_base}/getUpdates?timeout=0&limit=100"))
        .timeout(Duration::from_secs(5))
        .send()
        .await
    {
        if let Ok(body) = resp.json::<Value>().await {
            if let Some(arr) = body["result"].as_array() {
                if let Some(last_id) = arr.last().and_then(|u| u["update_id"].as_i64()) {
                    offset = last_id + 1;
                }
            }
        }
    }

    let prompt_text = format!(
        "Dex Approval Required (Tier 3)\nTool: {tool_name}\nAction: {intent}\nRun: {execution_id}\n\nTap Approve or Reject (no reply = Reject)."
    );
    let send_body = json!({
        "chat_id": expected_chat_id,
        "text": prompt_text,
        "reply_markup": {
            "inline_keyboard": [[
                { "text": "Approve", "callback_data": format!("approve:{step_id}") },
                { "text": "Reject", "callback_data": format!("reject:{step_id}") }
            ]]
        }
    });

    let send_resp = client
        .post(format!("{api_base}/sendMessage"))
        .json(&send_body)
        .timeout(Duration::from_secs(10))
        .send()
        .await
        .map_err(|e| format!("Telegram sendMessage failed: {e}"))?;

    if !send_resp.status().is_success() {
        return Err(format!(
            "Telegram sendMessage returned HTTP {}",
            send_resp.status()
        ));
    }

    let deadline = Instant::now() + Duration::from_secs(timeout_secs.max(5));
    while Instant::now() < deadline {
        let resp = client
            .get(format!(
                "{api_base}/getUpdates?offset={offset}&timeout=4"
            ))
            .timeout(Duration::from_secs(8))
            .send()
            .await;

        if let Ok(r) = resp {
            if let Ok(body) = r.json::<Value>().await {
                if let Some(updates) = body["result"].as_array() {
                    for upd in updates {
                        if let Some(uid) = upd["update_id"].as_i64() {
                            offset = offset.max(uid + 1);
                        }
                        if let Some((_, text)) = update_matches_chat_id(upd, expected_chat_id) {
                            if let Some(decision) = parse_telegram_reply(&text, step_id) {
                                return Ok(decision);
                            }
                        }
                    }
                }
            }
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }

    // Timeout -> fail closed
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn telegram_chat_id_and_reply_validation() {
        let update_wrong_chat = json!({
            "update_id": 10,
            "message": { "chat": { "id": 999999 }, "text": "yes" }
        });
        assert!(update_matches_chat_id(&update_wrong_chat, 123456).is_none());

        let update_right_chat = json!({
            "update_id": 11,
            "callback_query": {
                "message": { "chat": { "id": 123456 } },
                "data": "approve:step_1"
            }
        });
        let matched = update_matches_chat_id(&update_right_chat, 123456).unwrap();
        assert_eq!(matched.0, 11);
        assert_eq!(parse_telegram_reply(&matched.1, "step_1"), Some(true));
        assert_eq!(parse_telegram_reply(&matched.1, "other_step"), None);
        assert_eq!(parse_telegram_reply("reject:step_1", "step_1"), Some(false));
        assert_eq!(parse_telegram_reply("/approve", "step_1"), Some(true));
        assert_eq!(parse_telegram_reply("no", "step_1"), Some(false));
    }
}
