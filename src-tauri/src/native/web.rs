//! Web search and URL scraping

pub async fn web_search(query: &str) -> Result<String, String> {
    if query.trim().is_empty() {
        return Err("Query cannot be empty".into());
    }

    let url = format!("https://html.duckduckgo.com/html/?q={}", urlencoding(query));
    let client = reqwest::Client::builder()
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64)")
        .build()
        .map_err(|e| format!("Failed to build HTTP client: {e}"))?;

    let html = client
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("Search request failed: {e}"))?
        .text()
        .await
        .map_err(|e| format!("Failed to read response: {e}"))?;

    let mut results = Vec::new();
    for part in html.split("class=\"result__snippet\"") {
        if let Some(snippet_end) = part.find("</a>") {
            let raw_snippet = &part[..snippet_end];
            let clean = clean_html(raw_snippet);
            if !clean.is_empty() && clean.len() > 15 {
                results.push(clean);
                if results.len() >= 5 {
                    break;
                }
            }
        }
    }

    if results.is_empty() {
        Ok(format!("No search results found for: {query}"))
    } else {
        Ok(results.join("\n\n"))
    }
}

pub async fn fetch_url(url: &str) -> Result<String, String> {
    let client = reqwest::Client::builder()
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64)")
        .build()
        .map_err(|e| format!("Failed to build HTTP client: {e}"))?;

    let text = client
        .get(url)
        .send()
        .await
        .map_err(|e| format!("Failed to fetch URL: {e}"))?
        .text()
        .await
        .map_err(|e| format!("Failed to read text: {e}"))?;

    let clean = clean_html(&text);
    let truncated = if clean.len() > 4000 {
        format!("{}...\n[Truncated]", &clean[..4000])
    } else {
        clean
    };
    Ok(truncated)
}

fn urlencoding(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

fn clean_html(html: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    for c in html.chars() {
        if c == '<' {
            in_tag = true;
        } else if c == '>' {
            in_tag = false;
        } else if !in_tag {
            out.push(c);
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}
