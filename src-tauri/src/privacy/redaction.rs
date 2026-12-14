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
    // Dex local-bridge tokens: "dex_" + 32 hex chars (the exact format the
    // bridge mints and persists on disk). Without this the redactor missed
    // a full-access credential and could classify it as Public, letting it
    // reach a cloud provider.
    let is_dex_bridge_token = clean.len() == 36
        && clean.starts_with("dex_")
        && clean[4..].chars().all(|c| c.is_ascii_hexdigit());
    is_jwt
        || is_dex_bridge_token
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

fn is_token_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '-' || c == '_'
}

/// Byte spans of secret-looking material anywhere in `input`, including
/// delimiter-embedded forms the old whitespace splitter missed:
/// `{"api_key":"sk-…"}`, `API_KEY=sk-…`, `postgres://user:pass@host`,
/// `token: dex_…`. Marker matches must start at a token boundary so
/// benign words containing a marker substring (`task-…`) don't trip it.
fn find_secret_spans(input: &str) -> Vec<(usize, usize)> {
    let mut spans: Vec<(usize, usize)> = Vec::new();
    let boundary_before = |idx: usize| -> bool {
        idx == 0
            || !input[..idx]
                .chars()
                .next_back()
                .map(is_token_char)
                .unwrap_or(false)
    };
    let run_end = |start: usize| -> usize {
        let mut end = start;
        for (off, ch) in input[start..].char_indices() {
            if is_token_char(ch) || ch == '.' {
                end = start + off + ch.len_utf8();
            } else {
                break;
            }
        }
        end
    };

    // Known key prefixes (marker, minimum total token length).
    const MARKERS: &[(&str, usize)] = &[
        ("sk-ant-", 20),
        ("github_pat_", 30),
        ("gsk_", 20),
        ("ghp_", 20),
        ("gho_", 20),
        ("sk-", 20),
        ("AIza", 24),
        ("AKIA", 20),
        ("nvapi-", 20),
        ("xoxb-", 15),
        ("xoxp-", 15),
        ("xoxa-", 15),
        ("xoxr-", 15),
        ("xoxs-", 15),
    ];
    for (marker, min_len) in MARKERS {
        for (start, _) in input.match_indices(marker) {
            if !boundary_before(start) {
                continue;
            }
            let end = run_end(start);
            // Trim trailing dots/hyphens that are sentence punctuation.
            let end = input[start..end]
                .trim_end_matches(['.', '-'])
                .len()
                + start;
            if end - start >= *min_len {
                spans.push((start, end));
            }
        }
    }

    // Dex bridge tokens: "dex_" + 32 hex chars at a token boundary.
    for (start, _) in input.match_indices("dex_") {
        if !boundary_before(start) {
            continue;
        }
        let rest = &input[start + 4..];
        let hex_len = rest.chars().take_while(|c| c.is_ascii_hexdigit()).count();
        if hex_len >= 32 {
            spans.push((start, start + 4 + 32));
        }
    }

    // JWTs: eyJ… with at least two dot separators over >= 30 chars.
    for (start, _) in input.match_indices("eyJ") {
        if !boundary_before(start) {
            continue;
        }
        let end = run_end(start);
        let tok = &input[start..end];
        if tok.len() >= 30 && tok.matches('.').count() >= 2 {
            spans.push((start, end));
        }
    }

    // `key=value` / `"key": "value"` assignments with credential-ish keys.
    // ASCII-lowercasing preserves byte offsets, so spans map back 1:1.
    let lower = input.to_ascii_lowercase();
    const ASSIGN_KEYS: &[&str] = &[
        "password",
        "passwd",
        "client_secret",
        "api_key",
        "apikey",
        "api-key",
        "access_token",
        "auth_token",
        "secret_key",
        "secret",
    ];
    for key in ASSIGN_KEYS {
        for (kstart, _) in lower.match_indices(key) {
            let mut i = kstart + key.len();
            let bytes = lower.as_bytes();
            // Skip optional quote, whitespace, then '=' or ':', then
            // whitespace and an optional opening quote.
            while i < bytes.len() && (bytes[i] == b'"' || bytes[i] == b' ' || bytes[i] == b'\t') {
                i += 1;
            }
            if i >= bytes.len() || (bytes[i] != b'=' && bytes[i] != b':') {
                continue;
            }
            i += 1;
            while i < bytes.len() && (bytes[i] == b' ' || bytes[i] == b'\t' || bytes[i] == b'"' || bytes[i] == b'\'') {
                i += 1;
            }
            let vstart = i;
            while i < bytes.len() {
                let c = bytes[i] as char;
                if c.is_whitespace() || matches!(c, '"' | '\'' | ',' | '}' | ']' | ')' | ';') {
                    break;
                }
                i += 1;
            }
            if i - vstart >= 8 {
                spans.push((vstart, i));
            }
        }
    }

    // Bearer credentials anywhere: `Bearer <token-inside-delimiters>`.
    for (bstart, _) in lower.match_indices("bearer") {
        let mut i = bstart + 6;
        let bytes = lower.as_bytes();
        while i < bytes.len() && (bytes[i] == b' ' || bytes[i] == b'\t' || bytes[i] == b'"' || bytes[i] == b'\'') {
            i += 1;
        }
        let vstart = i;
        while i < bytes.len() && is_token_char(bytes[i] as char) {
            i += 1;
        }
        if i - vstart >= 20 {
            spans.push((vstart, i));
        }
    }

    // URL passwords: scheme://user:password@host
    for (start, _) in input.match_indices("://") {
        let auth_start = start + 3;
        let auth_end = input[auth_start..]
            .find(|c: char| c == '/' || c == '?' || c == '#' || c.is_whitespace())
            .map(|off| auth_start + off)
            .unwrap_or(input.len());
        let authority = &input[auth_start..auth_end];
        if let Some(at) = authority.rfind('@') {
            if let Some(colon) = authority[..at].find(':') {
                let pw_start = auth_start + colon + 1;
                let pw_end = auth_start + at;
                if pw_end - pw_start >= 4 {
                    spans.push((pw_start, pw_end));
                }
            }
        }
    }

    spans.sort_unstable();
    spans.dedup();
    spans
}

impl SecretRedactor {
    /// Detect if any secret or private credential pattern exists in the input string
    pub fn contains_secrets(input: &str) -> bool {
        // 1. Private keys
        if input.contains("PRIVATE KEY") || input.contains("BEGIN RSA") || input.contains("BEGIN OPENSSH") {
            return true;
        }

        // 2. Delimiter-embedded secrets (JSON values, KEY=val, URL
        // passwords) — checked against the raw input, not just words.
        if !find_secret_spans(input).is_empty() {
            return true;
        }

        // 3. Token prefixes & Bearer tokens (UTF-8 safe, no mismatched byte-index slicing)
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

        // First pass: replace delimiter-embedded secret spans in place so
        // JSON structure / KEY= prefixes survive but values do not.
        let spans = find_secret_spans(input);
        let without_spans: String = if spans.is_empty() {
            input.to_string()
        } else {
            let mut out = String::with_capacity(input.len());
            let mut cursor = 0usize;
            for (start, end) in spans {
                if start < cursor {
                    continue; // overlapping span already replaced
                }
                out.push_str(&input[cursor..start]);
                out.push_str("[REDACTED_SECRET]");
                cursor = end;
            }
            out.push_str(&input[cursor..]);
            out
        };

        let mut words: Vec<String> = Vec::new();
        let mut prev_was_bearer = false;

        for raw_word in without_spans.split_whitespace() {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dex_bridge_tokens_are_treated_as_secrets() {
        let token = "dex_0123456789abcdef0123456789abcdef";
        assert!(
            SecretRedactor::contains_secrets(token),
            "a bridge token must never be classified as non-secret"
        );
        assert_eq!(
            SecretRedactor::classify_sensitivity(token),
            DataSensitivity::Secret
        );
        let redacted = SecretRedactor::redact(token);
        assert!(
            !redacted.contains("0123456789abcdef"),
            "the token value must not survive redaction: {redacted}"
        );
        // A near-miss (wrong length / non-hex) is not a bridge token.
        assert!(!SecretRedactor::contains_secrets("dex_zzzz"));
        assert!(!SecretRedactor::contains_secrets("dex_short"));
    }

    #[test]
    fn delimiter_embedded_secrets_are_detected_and_redacted() {
        // Built dynamically so the repo secret scanner doesn't flag the
        // (obviously fake) test dummy as a real credential.
        let groq_json = format!("{{\"api_key\":\"gsk_{}\"}}", "0123456789abcdefghijklmnop");
        let cases = [
            groq_json.as_str(),
            "API_KEY=sk-0123456789abcdefghij",
            "token: dex_0123456789abcdef0123456789abcdef",
            "DATABASE_URL=postgres://user:hunter2pass@db.internal:5432/app",
            "password=hunter2pass",
            "{\"Authorization\":\"Bearer abcdef0123456789ABCDEF0123\"}",
        ];
        for case in cases {
            assert!(
                SecretRedactor::contains_secrets(case),
                "must detect embedded secret in {case:?}"
            );
            let redacted = SecretRedactor::redact(case);
            for secret_fragment in ["gsk_0123", "sk-0123", "dex_0123", "hunter2pass", "abcdef0123456789"] {
                assert!(
                    !redacted.contains(secret_fragment),
                    "redaction must remove {secret_fragment:?} from {case:?}, got {redacted:?}"
                );
            }
        }
    }

    #[test]
    fn benign_lookalikes_are_not_secrets() {
        for benign in [
            "task-12345678901234567890 complete",
            "token count is 42",
            "the password policy requires twelve characters",
            "see https://example.com/docs/token-guide for details",
        ] {
            assert!(
                !SecretRedactor::contains_secrets(benign),
                "benign text {benign:?} must not be flagged"
            );
        }
    }
}
