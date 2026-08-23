//! Live web search and URL article/documentation reader.

use serde::{Deserialize, Serialize};
use std::time::Duration;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchResult {
    pub title: String,
    pub link: String,
    pub snippet: String,
}

fn encode_query(s: &str) -> String {
    let mut encoded = String::new();
    for b in s.as_bytes() {
        match *b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                encoded.push(*b as char);
            }
            b' ' => encoded.push('+'),
            _ => encoded.push_str(&format!("%{:02X}", b)),
        }
    }
    encoded
}

/// Search the web using DuckDuckGo and return formatted top results.
pub async fn web_search(query: &str) -> Result<String, String> {
    let q = query.trim();
    if q.is_empty() {
        return Err("Search query cannot be empty".to_string());
    }

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36")
        .build()
        .map_err(|e| format!("Client build error: {e}"))?;

    // First try DuckDuckGo Instant Answer API
    let api_url = format!("https://api.duckduckgo.com/?q={}&format=json&no_html=1&skip_disambig=1", encode_query(q));
    if let Ok(resp) = client.get(&api_url).send().await {
        if let Ok(val) = resp.json::<serde_json::Value>().await {
            let mut results = Vec::new();
            if let Some(abstract_text) = val["AbstractText"].as_str() {
                if !abstract_text.is_empty() {
                    let source = val["AbstractSource"].as_str().unwrap_or("DuckDuckGo");
                    let url = val["AbstractURL"].as_str().unwrap_or("");
                    results.push(format!("• [{source}] {abstract_text} ({url})"));
                }
            }
            if let Some(related) = val["RelatedTopics"].as_array() {
                for item in related.iter().take(4) {
                    if let Some(text) = item["Text"].as_str() {
                        let url = item["FirstURL"].as_str().unwrap_or("");
                        results.push(format!("• {text} ({url})"));
                    }
                }
            }
            if !results.is_empty() {
                return Ok(format!("Search results for '{q}':\n\n{}", results.join("\n\n")));
            }
        }
    }

    // Fallback: DuckDuckGo HTML search
    let html_url = format!("https://html.duckduckgo.com/html/?q={}", encode_query(q));
    let resp = client.get(&html_url).send().await.map_err(|e| format!("Web search failed: {e}"))?;
    let body = resp.text().await.map_err(|e| format!("Failed to read search body: {e}"))?;

    let parsed = extract_duckduckgo_results(&body);
    if parsed.is_empty() {
        Ok(format!("No web search results found for '{q}'."))
    } else {
        let formatted: Vec<String> = parsed
            .into_iter()
            .take(5)
            .map(|r| format!("• **{}**\n  Link: {}\n  {}", r.title, r.link, r.snippet))
            .collect();
        Ok(format!("Search results for '{q}':\n\n{}", formatted.join("\n\n")))
    }
}

/// Fetch URL and extract clean readable text.
pub async fn fetch_url(url: &str) -> Result<String, String> {
    let u = url.trim();
    if u.is_empty() {
        return Err("URL cannot be empty".to_string());
    }

    let target_url = if !u.starts_with("http://") && !u.starts_with("https://") {
        format!("https://{u}")
    } else {
        u.to_string()
    };

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(12))
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36")
        .build()
        .map_err(|e| format!("Client error: {e}"))?;

    let resp = client.get(&target_url).send().await.map_err(|e| format!("Failed to fetch URL: {e}"))?;
    let content_type = resp.headers().get("content-type").and_then(|v| v.to_str().ok()).unwrap_or("");
    let is_json = content_type.contains("json");

    let text = resp.text().await.map_err(|e| format!("Failed to read body: {e}"))?;

    if is_json {
        let formatted: String = text.chars().take(6000).collect();
        return Ok(formatted);
    }

    let clean = clean_html_to_text(&text);
    let truncated: String = clean.chars().take(6000).collect();
    if clean.len() > 6000 {
        Ok(format!("{truncated}\n\n[... Truncated for length ...]"))
    } else {
        Ok(truncated)
    }
}

fn extract_duckduckgo_results(html: &str) -> Vec<SearchResult> {
    let mut results = Vec::new();
    let parts: Vec<&str> = html.split("class=\"result__body\"").collect();
    for part in parts.iter().skip(1).take(5) {
        let title = extract_tag_content(part, "class=\"result__snippet\"");
        let link_raw = extract_attr_content(part, "class=\"result__url\"", "href");
        let snippet = extract_tag_content(part, "class=\"result__snippet\"");
        
        let title_clean = clean_html_to_text(&title);
        let snippet_clean = clean_html_to_text(&snippet);
        
        if !title_clean.is_empty() || !snippet_clean.is_empty() {
            results.push(SearchResult {
                title: if title_clean.is_empty() { "Web Result".into() } else { title_clean },
                link: link_raw,
                snippet: snippet_clean,
            });
        }
    }
    results
}

fn extract_tag_content(html: &str, marker: &str) -> String {
    if let Some(pos) = html.find(marker) {
        let rest = &html[pos..];
        if let Some(start) = rest.find('>') {
            let inner = &rest[start + 1..];
            if let Some(end) = inner.find("</") {
                return inner[..end].to_string();
            }
        }
    }
    String::new()
}

fn extract_attr_content(html: &str, marker: &str, attr: &str) -> String {
    if let Some(pos) = html.find(marker) {
        let rest = &html[pos..];
        let search_attr = format!("{attr}=\"");
        if let Some(start) = rest.find(&search_attr) {
            let after = &rest[start + search_attr.len()..];
            if let Some(end) = after.find('"') {
                return after[..end].to_string();
            }
        }
    }
    String::new()
}

/// Convert HTML markup to clean human-readable text.
pub fn clean_html_to_text(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut in_tag = false;
    let mut in_script = false;
    let mut in_style = false;
    let mut tag_buf = String::new();

    let chars: Vec<char> = html.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '<' {
            in_tag = true;
            tag_buf.clear();
        } else if c == '>' {
            in_tag = false;
            let tag_lower = tag_buf.to_lowercase();
            if tag_lower.starts_with("script") {
                in_script = true;
            } else if tag_lower.starts_with("/script") {
                in_script = false;
            } else if tag_lower.starts_with("style") {
                in_style = true;
            } else if tag_lower.starts_with("/style") {
                in_style = false;
            } else if tag_lower == "p" || tag_lower == "br" || tag_lower == "div" || tag_lower == "/p" || tag_lower == "h1" || tag_lower == "h2" || tag_lower == "h3" {
                out.push('\n');
            }
        } else if in_tag {
            tag_buf.push(c);
        } else if !in_script && !in_style {
            out.push(c);
        }
        i += 1;
    }

    // Decode standard HTML entities
    let decoded = out
        .replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'");

    // Collapse multiple blank lines
    let mut clean_lines = Vec::new();
    for line in decoded.lines() {
        let trimmed = line.trim();
        if !trimmed.is_empty() {
            clean_lines.push(trimmed);
        }
    }
    clean_lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clean_html_removes_tags_and_scripts() {
        let html = "<html><head><style>body { color: red; }</style></head><body><h1>Title</h1><script>alert(1);</script><p>Hello &amp; welcome!</p></body></html>";
        let text = clean_html_to_text(html);
        assert!(text.contains("Title"));
        assert!(text.contains("Hello & welcome!"));
        assert!(!text.contains("alert(1)"));
        assert!(!text.contains("color: red"));
    }
}
