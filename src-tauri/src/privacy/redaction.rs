//! Zero-Dependency Secret Detection & Data Redaction Engine
//!
//! Scans payloads, logs, prompts, and diagnostics for API keys, private keys,
//! tokens, and credentials, redacting them before transmission or persistence.

use super::types::DataSensitivity;

pub struct SecretRedactor;

impl SecretRedactor {
    /// Detect if any secret or private credential pattern exists in the input string
    pub fn contains_secrets(input: &str) -> bool {
        // 1. Private keys
        if input.contains("PRIVATE KEY") || input.contains("BEGIN RSA") || input.contains("BEGIN OPENSSH") {
            return true;
        }

        // 2. Token prefixes
        let words: Vec<&str> = input.split_whitespace().collect();
        for word in &words {
            let clean = word.trim_matches(|c: char| !c.is_alphanumeric() && c != '-' && c != '_');
            // OpenAI & Anthropic API keys (sk-...)
            if (clean.starts_with("sk-") || clean.starts_with("sk-ant-")) && clean.len() >= 20 {
                return true;
            }
            // GitHub personal access tokens (ghp_...)
            if clean.starts_with("ghp_") && clean.len() >= 20 {
                return true;
            }
            if clean.starts_with("github_pat_") && clean.len() >= 30 {
                return true;
            }
        }

        // 3. Bearer tokens
        let lower = input.to_lowercase();
        if let Some(pos) = lower.find("bearer ") {
            let rest = &input[pos + 7..].trim_start();
            let token = rest.split(|c: char| c.is_whitespace() || c == '"' || c == '\'').next().unwrap_or("");
            if token.len() >= 20 {
                return true;
            }
        }

        false
    }

    /// Redact all detected secrets, replacing them with `[REDACTED_SECRET]`
    pub fn redact(input: &str) -> String {
        let mut words: Vec<String> = Vec::new();

        // Check for private key blocks
        if input.contains("PRIVATE KEY") {
            return "[REDACTED_PRIVATE_KEY_BLOCK]".to_string();
        }

        for raw_word in input.split_whitespace() {
            let clean = raw_word.trim_matches(|c: char| !c.is_alphanumeric() && c != '-' && c != '_');

            if (clean.starts_with("sk-") || clean.starts_with("sk-ant-")) && clean.len() >= 20 {
                words.push("[REDACTED_SECRET]".to_string());
            } else if clean.starts_with("ghp_") && clean.len() >= 20 {
                words.push("[REDACTED_SECRET]".to_string());
            } else if clean.starts_with("github_pat_") && clean.len() >= 30 {
                words.push("[REDACTED_SECRET]".to_string());
            } else {
                words.push(raw_word.to_string());
            }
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
