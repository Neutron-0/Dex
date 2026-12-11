//! Zero-Dependency Secret Detection & Data Redaction Engine
//!
//! Scans payloads, logs, prompts, and diagnostics for API keys, private keys,
//! tokens, and credentials, redacting them before transmission or persistence.

use super::types::DataSensitivity;

pub struct SecretRedactor;

fn is_secret_token(clean: &str) -> bool {
    // JWT: base64url header almost always starts with eyJ and the token has
    // three dot-separated segments.
    let is_jwt = clean.starts_with("eyJ")
        && clean.len() >= 30
        && clean.matches('.').count() >= 2;
    is_jwt
        || (clean.starts_with("sk-") && clean.len() >= 20)
        || (clean.starts_with("sk-ant-") && clean.len() >= 20)
        || (clean.starts_with("gsk_") && clean.len() >= 20)
        || (clean.starts_with("ghp_") && clean.len() >= 20)
        || (clean.starts_with("gho_") && clean.len() >= 20)
        || (clean.starts_with("github_pat_") && clean.len() >= 30)
        || (clean.starts_with("AIza") && clean.len() >= 24)
        || (clean.starts_with("AKIA") && clean.len() >= 20)
        || (clean.starts_with("nvapi-") && clean.len() >= 20)
        || ((clean.starts_with("xoxb-")
            || clean.starts_with("xoxp-")
            || clean.starts_with("xoxa-")
            || clean.starts_with("xoxr-")
            || clean.starts_with("xoxs-"))
            && clean.len() >= 15)
}

impl SecretRedactor {
    /// Detect if any secret or private credential pattern exists in the input string
    pub fn contains_secrets(input: &str) -> bool {
        // 1. Private keys
        if input.contains("PRIVATE KEY") || input.contains("BEGIN RSA") || input.contains("BEGIN OPENSSH") {
            return true;
        }

        // 2. Token prefixes & Bearer tokens (UTF-8 safe, no mismatched byte-index slicing)
        let mut prev_was_bearer = false;
        for word in input.split_whitespace() {
            let clean = word.trim_matches(|c: char| !c.is_alphanumeric() && c != '-' && c != '_');
            if is_secret_token(clean) {
                return true;
            }
            if prev_was_bearer {
                let token = word.trim_matches(|c: char| c == '"' || c == '\'' || c == ',');
                if token.len() >= 20 {
                    return true;
                }
            }
            prev_was_bearer = word.eq_ignore_ascii_case("bearer");
        }

        false
    }

    /// Redact all detected secrets, replacing them with `[REDACTED_SECRET]`
    pub fn redact(input: &str) -> String {
        // Check for private key blocks
        if input.contains("PRIVATE KEY") || input.contains("BEGIN RSA") || input.contains("BEGIN OPENSSH") {
            return "[REDACTED_PRIVATE_KEY_BLOCK]".to_string();
        }

        let mut words: Vec<String> = Vec::new();
        let mut prev_was_bearer = false;

        for raw_word in input.split_whitespace() {
            let clean = raw_word.trim_matches(|c: char| !c.is_alphanumeric() && c != '-' && c != '_');
            let bearer_token = prev_was_bearer
                && raw_word
                    .trim_matches(|c: char| c == '"' || c == '\'' || c == ',')
                    .len()
                    >= 20;

            if is_secret_token(clean) || bearer_token {
                words.push("[REDACTED_SECRET]".to_string());
            } else {
                words.push(raw_word.to_string());
            }
            prev_was_bearer = raw_word.eq_ignore_ascii_case("bearer");
        }

        words.join(" ")
    }

    /// Classify data sensitivity based on content analysis
    pub fn classify_sensitivity(input: &str) -> DataSensitivity {
        if Self::contains_secrets(input) {
            return DataSensitivity::Secret;
        }

        let lower = input.to_lowercase();
        if lower.contains("confidential") || lower.contains("restricted") {
            DataSensitivity::Restricted
        } else if lower.contains("password") || lower.contains("token") || lower.contains("credential") {
            DataSensitivity::Confidential
        } else if lower.contains("internal") || lower.contains("system_info") {
            DataSensitivity::Internal
        } else {
            DataSensitivity::Public
        }
    }
}
