//! Shared Utility Helpers
//!
//! Provides UTF-8 safe string truncation, strict local-host URL parsing,
//! and a pooled shared HTTP client.

use std::sync::OnceLock;
use std::time::Duration;

static SHARED_HTTP_CLIENT: OnceLock<reqwest::Client> = OnceLock::new();

/// Returns a process-wide pooled `reqwest::Client` for connection/TLS reuse.
/// Enforces `PrivacyGate` on HTTP redirects so local-only mode cannot be bypassed via 302 redirects.
pub fn shared_http_client() -> &'static reqwest::Client {
    SHARED_HTTP_CLIENT.get_or_init(|| {
        let redirect_policy = reqwest::redirect::Policy::custom(|attempt| {
            let next_url = attempt.url().as_str().to_string();
            if !is_local_url(&next_url) {
                let policy = crate::privacy::PrivacyGate::shared().get_policy();
                if policy.local_only_mode || !policy.allow_cloud_egress {
                    return attempt.error(std::io::Error::new(
                        std::io::ErrorKind::PermissionDenied,
                        format!("Redirect to '{next_url}' blocked by privacy policy"),
                    ));
                }
            }
            if attempt.previous().len() >= 5 {
                attempt.stop()
            } else {
                attempt.follow()
            }
        });

        reqwest::Client::builder()
            .timeout(Duration::from_secs(45))
            .pool_max_idle_per_host(8)
            .redirect(redirect_policy)
            .build()
            .unwrap_or_else(|_| reqwest::Client::new())
    })
}

/// Safely truncate a string slice at a UTF-8 character boundary <= `max_bytes`.
pub fn truncate_str(s: &str, max_bytes: usize) -> &str {
    if s.len() <= max_bytes {
        return s;
    }
    let mut end = max_bytes;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}

/// Safely truncate a string and append `...` if it exceeded `max_bytes`.
pub fn truncate_with_ellipsis(s: &str, max_bytes: usize) -> String {
    if s.len() <= max_bytes {
        s.to_string()
    } else {
        format!("{}...", truncate_str(s, max_bytes))
    }
}

/// Strictly determine whether a destination URL targets the local loopback interface or IPC.
///
/// Rejects bypasses like `https://localhost.evil.com` or `https://evil.com/?q=127.0.0.1`.
pub fn is_local_url(destination: &str) -> bool {
    let trimmed = destination.trim();
    if trimmed.is_empty() {
        return false;
    }

    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("ipc://") {
        return true;
    }

    // Strip scheme if present (e.g. "http://", "https://", "ws://", "wss://")
    let after_scheme = if let Some((_, rest)) = lower.split_once("://") {
        rest
    } else {
        return false;
    };

    // Authority is everything before the first '/', '?', or '#'
    let authority = after_scheme
        .split(['/', '?', '#'])
        .next()
        .unwrap_or("");

    // Strip optional userinfo (`user:pass@host`)
    let host_port = authority.rsplit('@').next().unwrap_or(authority);

    // Handle bracketed IPv6 `[::1]:port`
    let host = if host_port.starts_with('[') {
        if let Some(end_bracket) = host_port.find(']') {
            &host_port[..=end_bracket]
        } else {
            return false;
        }
    } else {
        // Strip optional `:port`
        host_port.split(':').next().unwrap_or("")
    };

    matches!(
        host,
        "localhost" | "localhost." | "127.0.0.1" | "[::1]" | "::1" | "[::ffff:127.0.0.1]"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_truncate_str_utf8_safety() {
        let s = "Hello 🚀 World"; // 🚀 is 4 bytes at indices 6..10
        assert_eq!(truncate_str(s, 7), "Hello ");
        assert_eq!(truncate_str(s, 10), "Hello 🚀");
        assert_eq!(truncate_str(s, 100), s);
    }

    #[test]
    fn test_is_local_url_strict() {
        assert!(is_local_url("http://localhost:11434/v1"));
        assert!(is_local_url("http://127.0.0.1:8000/api/decide"));
        assert!(is_local_url("https://[::1]:8443/api"));
        assert!(is_local_url("ipc://localhost"));

        assert!(!is_local_url("https://localhost.evil.com/v1"));
        assert!(!is_local_url("https://evil.com/?redirect=localhost"));
        assert!(!is_local_url("https://evil.com/127.0.0.1"));
        assert!(!is_local_url("https://api.groq.com/openai/v1"));
        assert!(!is_local_url("not-a-url"));
    }
}
