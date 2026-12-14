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
            // A public endpoint redirecting INTO the LAN/loopback is an
            // SSRF hop regardless of cloud-egress settings: block redirect
            // targets (previous non-empty) that resolve to local hosts.
            // The initial request itself is unaffected (direct local
            // providers like Ollama still work).
            if !attempt.previous().is_empty() && url_host_is_private(&next_url) {
                return attempt.error(std::io::Error::new(
                    std::io::ErrorKind::PermissionDenied,
                    format!("Redirect to local/private host '{next_url}' blocked"),
                ));
            }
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

/// Drain an async reader into a shared buffer, retaining at most `cap`
/// bytes while counting every byte seen in `total`. Surplus bytes are
/// discarded so the writer never blocks on a full pipe, but memory stays
/// bounded by `cap` regardless of how much the writer produces.
pub async fn drain_capped<R: tokio::io::AsyncRead + Unpin>(
    mut reader: R,
    buf: std::sync::Arc<std::sync::Mutex<Vec<u8>>>,
    total: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    cap: usize,
) {
    use std::sync::atomic::Ordering;
    use tokio::io::AsyncReadExt;
    let mut chunk = [0u8; 8192];
    loop {
        match reader.read(&mut chunk).await {
            Ok(0) | Err(_) => break,
            Ok(n) => {
                total.fetch_add(n, Ordering::Relaxed);
                let mut guard = buf.lock().unwrap_or_else(|e| e.into_inner());
                if guard.len() < cap {
                    let take = (cap - guard.len()).min(n);
                    guard.extend_from_slice(&chunk[..take]);
                }
            }
        }
    }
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

/// Find `needle` inside `haystack` case-insensitively, returning byte ranges
/// `(start, end)` that are valid indices into the ORIGINAL haystack.
///
/// Lowercasing a whole string first and reusing its byte indices on the
/// original panics when a character's lowercase expands/contracts
/// (e.g. 'İ' → 'i̇', Kelvin sign → 'k'). This matches on per-char lowercase
/// expansions mapped back to original byte boundaries instead.
pub fn find_case_insensitive(haystack: &str, needle: &str) -> Option<(usize, usize)> {
    if needle.is_empty() {
        return Some((0, 0));
    }
    let mut hay: Vec<(char, usize, usize)> = Vec::new();
    for (b, c) in haystack.char_indices() {
        let e = b + c.len_utf8();
        for lc in c.to_lowercase() {
            hay.push((lc, b, e));
        }
    }
    let needle_lower: Vec<char> = needle.chars().flat_map(|c| c.to_lowercase()).collect();
    if needle_lower.is_empty() || needle_lower.len() > hay.len() {
        return None;
    }
    for i in 0..=(hay.len() - needle_lower.len()) {
        if hay[i..i + needle_lower.len()]
            .iter()
            .zip(&needle_lower)
            .all(|((h, _, _), n)| h == n)
        {
            return Some((hay[i].1, hay[i + needle_lower.len() - 1].2));
        }
    }
    None
}

/// True when the URL's host is a loopback/private/link-local IP literal,
/// `localhost`, or a `.local`/`.lan`/`.internal` name.
fn url_host_is_private(destination: &str) -> bool {
    if is_local_url(destination) {
        return true;
    }
    let trimmed = destination.trim();
    let after_scheme = match trimmed.split_once("://") {
        Some((_, rest)) => rest,
        None => return false,
    };
    let authority = after_scheme.split(['/', '?', '#']).next().unwrap_or("");
    let host_port = authority.rsplit('@').next().unwrap_or(authority);
    let host = host_port
        .trim_start_matches('[')
        .split(']')
        .next()
        .unwrap_or("")
        .split(':')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    if host == "localhost" || host.ends_with(".local") || host.ends_with(".lan") || host.ends_with(".internal") {
        return true;
    }
    match host.parse::<std::net::IpAddr>() {
        Ok(std::net::IpAddr::V4(v4)) => {
            v4.is_private() || v4.is_loopback() || v4.is_link_local() || v4.is_unspecified()
        }
        Ok(std::net::IpAddr::V6(v6)) => v6.is_loopback() || v6.is_unspecified() || v6.is_unique_local(),
        Err(_) => false,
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

/// Atomically write text to `path` (temp file in the same directory +
/// sync + rename): a crash or power loss mid-write leaves either the old
/// or the new file, never a truncated one. The temp name is per-process
/// unique so concurrent writers cannot collide.
pub fn write_atomic(path: &std::path::Path, contents: &str) -> Result<(), String> {
    use std::io::Write;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create directory {}: {e}", parent.display()))?;
    }
    let tmp_name = format!(
        ".{}.tmp{}",
        path.file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "file".to_string()),
        std::process::id()
    );
    let tmp_path = path
        .parent()
        .map(|p| p.join(&tmp_name))
        .unwrap_or_else(|| std::path::PathBuf::from(&tmp_name));
    {
        let mut f = std::fs::File::create(&tmp_path)
            .map_err(|e| format!("Failed to write {}: {e}", path.display()))?;
        f.write_all(contents.as_bytes())
            .and_then(|_| f.sync_all())
            .map_err(|e| format!("Failed to write {}: {e}", path.display()))?;
    }
    std::fs::rename(&tmp_path, path)
        .map_err(|e| format!("Failed to write {}: {e}", path.display()))
}

/// Spawn a loopback HTTP server that serves `response` to every
/// connection inside a bounded time window.
///
/// A single-accept server was flaky under load: a retried request (or a
/// delayed accept) hit a closed port and failed an otherwise healthy test
/// suite. This helper keeps serving until the window closes.
#[cfg(test)]
pub(crate) fn spawn_test_http_server(response: String) -> u16 {
    use std::io::{Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind loopback listener");
    let port = listener.local_addr().expect("listener local address").port();
    std::thread::spawn(move || {
        let _ = listener.set_nonblocking(true);
        let deadline = std::time::Instant::now() + Duration::from_secs(30);
        while std::time::Instant::now() < deadline {
            match listener.accept() {
                Ok((mut stream, _)) => {
                    let _ = stream.set_nonblocking(false);
                    let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
                    let mut buf = [0u8; 8192];
                    let _ = stream.read(&mut buf);
                    // Force Connection: close so reqwest never pools this
                    // socket for a second request (reuse after our close
                    // raced as "error sending request" under parallel load).
                    let wire = response.replacen("\r\n\r\n", "\r\nConnection: close\r\n\r\n", 1);
                    let _ = stream.write_all(wire.as_bytes());
                    let _ = stream.flush();
                }
                Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(5));
                }
                Err(_) => break,
            }
        }
    });
    port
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

    #[test]
    fn find_case_insensitive_unicode_expansion() {
        // 'İ' (U+0130) lowercases to two chars; indices must stay valid
        // in the original string instead of panicking mid-char.
        let s = "\u{130}stanbul Final Answer: done";
        let (start, end) = find_case_insensitive(s, "final answer:").expect("marker");
        assert_eq!(&s[start..end], "Final Answer:");
        assert_eq!(s[end..].trim(), "done");

        let s2 = "a\u{212a}b ACTION: thing"; // Kelvin sign before marker
        let (start, end) = find_case_insensitive(s2, "action:").expect("marker");
        assert_eq!(&s2[start..end], "ACTION:");

        assert_eq!(find_case_insensitive("hello", "HELLO"), Some((0, 5)));
        assert_eq!(find_case_insensitive("hello", "bye"), None);
        assert_eq!(find_case_insensitive("hello", ""), Some((0, 0)));
    }
}
