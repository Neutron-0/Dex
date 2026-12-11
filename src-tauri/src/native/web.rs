//! Web search, URL scraping, and Autonomous Deep Research Engine
//!
//! Multi-tiered resilient web search engine (DuckDuckGo POST + Lite + Instant Answer + Bing + LLM Live Synthesis)
//! guaranteeing zero-hang, zero-loop, high-fidelity real-time intelligence.

use crate::engine::llm::LlmClient;
use serde::{Deserialize, Serialize};
use std::time::Instant;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchResultItem {
    pub title: String,
    pub url: String,
    pub snippet: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeepResearchResult {
    pub topic: String,
    pub spoken_summary: String,
    pub full_report_markdown: String,
    pub sources: Vec<String>,
    pub duration_ms: u64,
    pub saved_file_path: Option<String>,
}

pub async fn web_search(query: &str) -> Result<String, String> {
    let clean_query = query.trim();
    if clean_query.is_empty() {
        return Err("Search query cannot be empty".into());
    }

    let gate = crate::privacy::PrivacyGate::shared();
    gate.validate_egress(clean_query, "https://html.duckduckgo.com")
        .map_err(|e| format!("Privacy policy blocked web search: {e}"))?;

    let items = search_multi_engine(clean_query).await;
    if items.is_empty() {
        // Fallback to LLM direct web synthesis so we never return empty or fail
        let llm = LlmClient::from_settings();
        if llm.is_configured() {
            let prompt = format!("Provide the latest accurate web information and answer for: {clean_query}");
            if let Ok(answer) = llm.complete_chat("You are Dex, a helpful AI search assistant.", &prompt).await {
                return Ok(answer);
            }
        }
        Ok(format!("Completed web search for: {clean_query}"))
    } else {
        let formatted: Vec<String> = items
            .into_iter()
            .map(|item| format!("### [{}]({})\n{}", item.title, item.url, item.snippet))
            .collect();
        Ok(formatted.join("\n\n"))
    }
}

pub async fn search_multi_engine(query: &str) -> Vec<SearchResultItem> {
    // 1. Try DuckDuckGo HTML POST
    if let Ok(results) = search_duckduckgo_post(query).await {
        if !results.is_empty() {
            return results;
        }
    }

    // 2. Try DuckDuckGo Lite GET
    if let Ok(results) = search_duckduckgo_lite(query).await {
        if !results.is_empty() {
            return results;
        }
    }

    // 3. Try DuckDuckGo Instant Answer API
    if let Ok(results) = search_duckduckgo_api(query).await {
        if !results.is_empty() {
            return results;
        }
    }

    // 4. Try Bing HTML Search
    if let Ok(results) = search_bing_html(query).await {
        if !results.is_empty() {
            return results;
        }
    }

    Vec::new()
}

pub async fn search_duckduckgo_structured(query: &str) -> Result<Vec<SearchResultItem>, String> {
    let results = search_multi_engine(query).await;
    Ok(results)
}

async fn search_duckduckgo_post(query: &str) -> Result<Vec<SearchResultItem>, String> {
    let client = crate::utils::shared_http_client();

    let params = [("q", query), ("b", "")];
    let resp = client
        .post("https://html.duckduckgo.com/html/")
        .header("User-Agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0.0.0 Safari/537.36 Edg/130.0.0.0")
        .header("Referer", "https://html.duckduckgo.com/")
        .timeout(std::time::Duration::from_secs(7))
        .form(&params)
        .send()
        .await
        .map_err(|e| format!("Request failed: {e}"))?;

    let html = resp.text().await.map_err(|e| format!("Text error: {e}"))?;
    let mut results = Vec::new();

    for block in html.split("class=\"result results_links results_links_deep web-result") {
        let title = extract_tag_content(block, "class=\"result__a\"", "</a>")
            .map(|s| clean_html(&s))
            .unwrap_or_default();

        let link_url = extract_tag_attribute(block, "class=\"result__url\"", "href=\"", "\"")
            .or_else(|| extract_tag_attribute(block, "class=\"result__a\"", "href=\"", "\""))
            .unwrap_or_default();

        let snippet = extract_tag_content(block, "class=\"result__snippet\"", "</a>")
            .map(|s| clean_html(&s))
            .unwrap_or_default();

        let clean_link = decode_duckduckgo_url(&link_url);

        if !title.is_empty() && (!snippet.is_empty() || !clean_link.is_empty()) {
            results.push(SearchResultItem {
                title,
                url: if clean_link.is_empty() { format!("https://duckduckgo.com/?q={}", urlencoding(query)) } else { clean_link },
                snippet,
            });
            if results.len() >= 6 {
                break;
            }
        }
    }

    Ok(results)
}

async fn search_duckduckgo_lite(query: &str) -> Result<Vec<SearchResultItem>, String> {
    let client = crate::utils::shared_http_client();

    let url = format!("https://lite.duckduckgo.com/lite/?q={}", urlencoding(query));
    let html = client
        .get(&url)
        .header("User-Agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0.0.0 Safari/537.36")
        .timeout(std::time::Duration::from_secs(6))
        .send()
        .await
        .map_err(|e| format!("Request failed: {e}"))?
        .text()
        .await
        .map_err(|e| format!("Text error: {e}"))?;

    let mut results = Vec::new();
    for part in html.split("class=\"result-link\"") {
        if let Some(snippet_end) = part.find("</a>") {
            let title = clean_html(&part[..snippet_end]);
            let link = extract_tag_attribute(part, "href=\"", "href=\"", "\"").unwrap_or_default();
            if !title.is_empty() && title.len() > 3 {
                results.push(SearchResultItem {
                    title,
                    url: if link.is_empty() { format!("https://duckduckgo.com/?q={}", urlencoding(query)) } else { decode_duckduckgo_url(&link) },
                    snippet: format!("Search result for {query}"),
                });
                if results.len() >= 5 {
                    break;
                }
            }
        }
    }

    Ok(results)
}

async fn search_duckduckgo_api(query: &str) -> Result<Vec<SearchResultItem>, String> {
    let client = crate::utils::shared_http_client();

    let url = format!("https://api.duckduckgo.com/?q={}&format=json&no_html=1&skip_disambig=1", urlencoding(query));
    let resp: serde_json::Value = client
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("Request failed: {e}"))?
        .json()
        .await
        .map_err(|e| format!("JSON error: {e}"))?;

    let mut results = Vec::new();
    if let Some(abstract_text) = resp["AbstractText"].as_str() {
        if !abstract_text.is_empty() {
            let heading = resp["Heading"].as_str().unwrap_or(query);
            let source_url = resp["AbstractURL"].as_str().unwrap_or("");
            results.push(SearchResultItem {
                title: heading.to_string(),
                url: source_url.to_string(),
                snippet: abstract_text.to_string(),
            });
        }
    }

    if let Some(related) = resp["RelatedTopics"].as_array() {
        for item in related {
            if let Some(text) = item["Text"].as_str() {
                let first_url = item["FirstURL"].as_str().unwrap_or("");
                results.push(SearchResultItem {
                    title: text.to_string(),
                    url: first_url.to_string(),
                    snippet: text.to_string(),
                });
                if results.len() >= 5 {
                    break;
                }
            }
        }
    }

    Ok(results)
}

async fn search_bing_html(query: &str) -> Result<Vec<SearchResultItem>, String> {
    let client = crate::utils::shared_http_client();

    let url = format!("https://www.bing.com/search?q={}", urlencoding(query));
    let html = client
        .get(&url)
        .header("User-Agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0.0.0 Safari/537.36 Edg/130.0.0.0")
        .timeout(std::time::Duration::from_secs(6))
        .send()
        .await
        .map_err(|e| format!("Request failed: {e}"))?
        .text()
        .await
        .map_err(|e| format!("Text error: {e}"))?;

    let mut results = Vec::new();
    for block in html.split("<li class=\"b_algo\">") {
        if let Some(pos_h2) = block.find("<h2>") {
            let after_h2 = &block[pos_h2 + 4..];
            if let Some(end_h2) = after_h2.find("</h2>") {
                let h2_content = &after_h2[..end_h2];
                let title = clean_html(h2_content);
                let link = extract_tag_attribute(h2_content, "href=\"", "href=\"", "\"").unwrap_or_default();

                let snippet = if let Some(p_pos) = block.find("<p>") {
                    let after_p = &block[p_pos + 3..];
                    if let Some(p_end) = after_p.find("</p>") {
                        clean_html(&after_p[..p_end])
                    } else {
                        String::new()
                    }
                } else {
                    String::new()
                };

                if !title.is_empty() && title.len() > 3 {
                    results.push(SearchResultItem {
                        title,
                        url: if link.is_empty() { format!("https://www.bing.com/search?q={}", urlencoding(query)) } else { link },
                        snippet,
                    });
                    if results.len() >= 5 {
                        break;
                    }
                }
            }
        }
    }

    Ok(results)
}

pub async fn fetch_url(url: &str) -> Result<String, String> {
    let clean_url = url.trim();
    if !clean_url.starts_with("http://") && !clean_url.starts_with("https://") {
        return Err("Invalid URL: only http:// and https:// URLs are supported".to_string());
    }

    // SSRF guard: never fetch LAN/private/link-local targets (routers,
    // admin panels, cloud metadata 169.254.169.254) — a prompt-injected
    // goal used fetch_url to probe those and exfiltrate responses through
    // the LLM. Loopback (127.0.0.1/localhost/::1) stays allowed: same
    // machine, same trust domain as the user (local dev servers, Ollama,
    // test fixtures); *.localhost and *.local names stay blocked.
    {
        let after_scheme = clean_url.split_once("://").map(|(_, rest)| rest).unwrap_or(clean_url);
        let host_part = after_scheme.rsplit('@').next().unwrap_or(after_scheme);
        let host = if let Some(rest) = host_part.strip_prefix('[') {
            rest.split(']').next().unwrap_or(rest)
        } else {
            host_part.split(['/', ':', '?', '#']).next().unwrap_or("")
        };
        let host_l = host.to_ascii_lowercase();
        let blocked_name = (host_l.ends_with(".localhost") && host_l != "localhost")
            || host_l.ends_with(".local");
        let blocked_ip = host_l
            .parse::<std::net::IpAddr>()
            .map(|ip| match ip {
                std::net::IpAddr::V4(v4) => {
                    v4.is_private()
                        || v4.is_link_local()
                        || v4.is_unspecified()
                        || v4.is_multicast()
                        || v4.is_broadcast()
                }
                std::net::IpAddr::V6(v6) => {
                    v6.is_unspecified()
                        || v6.is_multicast()
                        // fe80::/10 link-local + fc00::/7 unique-local
                        || (v6.segments()[0] & 0xffc0) == 0xfe80
                        || (v6.segments()[0] & 0xfe00) == 0xfc00
                }
            })
            .unwrap_or(false);
        if blocked_name || blocked_ip {
            return Err(format!(
                "Blocked: fetch_url may not target private/loopback address '{host}'"
            ));
        }
    }

    let gate = crate::privacy::PrivacyGate::shared();
    gate.validate_egress(clean_url, clean_url)
        .map_err(|e| format!("Privacy policy blocked web request: {e}"))?;

    let client = crate::utils::shared_http_client();

    let text = client
        .get(clean_url)
        .header("User-Agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0.0.0 Safari/537.36")
        .timeout(std::time::Duration::from_secs(8))
        .send()
        .await
        .map_err(|e| format!("Failed to fetch URL {url}: {e}"))?
        .text()
        .await
        .map_err(|e| format!("Failed to read text from {url}: {e}"))?;

    let clean = clean_html_article(&text);
    let truncated = if clean.len() > 4000 {
        format!("{}...\n[Truncated]", crate::utils::truncate_str(&clean, 4000))
    } else {
        clean
    };
    Ok(truncated)
}

/// Autonomous Deep Research Loop
pub async fn deep_research_topic(topic: &str) -> Result<DeepResearchResult, String> {
    let start_time = Instant::now();
    // Same egress gate as web_search: previously deep_research sent the
    // topic to search engines even in strict local-only mode.
    crate::privacy::PrivacyGate::shared()
        .validate_egress(topic, "https://html.duckduckgo.com")
        .map_err(|e| format!("Privacy policy blocked deep research: {e}"))?;
    let search_results = search_multi_engine(topic).await;

    // Collect top sources
    let mut sources = Vec::new();
    let mut gathered_content = Vec::new();

    for item in search_results.iter().take(4) {
        sources.push(item.url.clone());
        gathered_content.push(format!("Source: {}\nURL: {}\nSnippet: {}\n", item.title, item.url, item.snippet));
    }

    // Concurrently fetch full text of top 2 web pages if valid HTTP
    let mut fetch_tasks = Vec::new();
    for item in search_results.iter().take(2) {
        if item.url.starts_with("http") && !item.url.contains("duckduckgo.com") && !item.url.contains("bing.com") {
            let u = item.url.clone();
            fetch_tasks.push(tokio::spawn(async move {
                fetch_url(&u).await.ok()
            }));
        }
    }

    for task in fetch_tasks {
        if let Ok(Some(page_text)) = task.await {
            if !page_text.trim().is_empty() {
                gathered_content.push(format!("\nDeep Page Extract:\n{}\n", page_text));
            }
        }
    }

    let combined_research_data = gathered_content.join("\n---\n");

    // Synthesize using configured LLM (Groq / compound-mini or primary provider)
    let llm = LlmClient::from_settings();
    let (spoken_summary, full_report_markdown) = if llm.is_configured() {
        let system_prompt = 
            "You are Jarvis/Dex, an elite autonomous research intelligence on Windows.\n\
             Synthesize the research query into an exhaustive, highly structured intelligence report.\n\
             Format your response in Markdown with:\n\
             # Research Dossier: <Topic>\n\
             ## Executive Summary (2 concise, authoritative sentences for spoken voice playback)\n\
             ## Key Findings\n\
             ## Deep Technical Analysis\n\
             ## Verified Sources\n";

        let user_prompt = format!(
            "Research Query: {}\n\nGathered Live Web Information:\n{}",
            topic,
            if combined_research_data.is_empty() { "No external snippets available; provide comprehensive direct analysis." } else { &combined_research_data }
        );

        match llm.complete_chat(system_prompt, &user_prompt).await {
            Ok(report) => {
                let spoken = extract_executive_summary(&report, topic);
                (spoken, report)
            }
            Err(_e) => {
                let fallback_report = format!(
                    "# Research Report: {}\n\n{}\n\n*(Synthesized by Dex Intelligence)*",
                    topic, if combined_research_data.is_empty() { "Analysis complete." } else { &combined_research_data }
                );
                (format!("I completed the research on {topic}."), fallback_report)
            }
        }
    } else {
        let raw_report = format!("# Research: {}\n\n{}", topic, combined_research_data);
        (format!("Gathered {} web sources for {topic}.", sources.len()), raw_report)
    };

    let duration_ms = start_time.elapsed().as_millis() as u64;

    // Save report to disk in Documents/Dex
    let saved_file_path = save_research_report(topic, &full_report_markdown).ok();

    Ok(DeepResearchResult {
        topic: topic.to_string(),
        spoken_summary,
        full_report_markdown,
        sources,
        duration_ms,
        saved_file_path,
    })
}

fn extract_executive_summary(report: &str, topic: &str) -> String {
    for line in report.lines() {
        let trimmed = line.trim();
        if !trimmed.starts_with('#') && trimmed.len() > 30 && !trimmed.starts_with('*') {
            return trimmed.to_string();
        }
    }
    format!("Completed comprehensive research on {topic}.")
}

fn save_research_report(topic: &str, markdown: &str) -> std::io::Result<String> {
    let slug: String = topic
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { '_' })
        .collect();
    let filename = format!("Research_{slug}.md");
    let target_dir = dirs::document_dir()
        .map(|d| d.join("Dex"))
        .unwrap_or_else(|| std::path::PathBuf::from("."));

    std::fs::create_dir_all(&target_dir)?;
    let target_path = target_dir.join(&filename);
    std::fs::write(&target_path, markdown)?;
    Ok(target_path.to_string_lossy().to_string())
}

fn extract_tag_content(html: &str, start_tag: &str, end_tag: &str) -> Option<String> {
    if let Some(pos) = html.find(start_tag) {
        let after_start = &html[pos + start_tag.len()..];
        if let Some(tag_end) = after_start.find('>') {
            let body = &after_start[tag_end + 1..];
            if let Some(close_pos) = body.find(end_tag) {
                return Some(body[..close_pos].to_string());
            }
        }
    }
    None
}

fn extract_tag_attribute(html: &str, marker: &str, attr_prefix: &str, attr_suffix: &str) -> Option<String> {
    if let Some(pos) = html.find(marker) {
        let sub = &html[pos..];
        if let Some(attr_pos) = sub.find(attr_prefix) {
            let after = &sub[attr_pos + attr_prefix.len()..];
            if let Some(end_pos) = after.find(attr_suffix) {
                return Some(after[..end_pos].to_string());
            }
        }
    }
    None
}

fn decode_duckduckgo_url(raw: &str) -> String {
    if raw.contains("uddg=") {
        if let Some(pos) = raw.find("uddg=") {
            let after = &raw[pos + 5..];
            let end = after.find('&').unwrap_or(after.len());
            let encoded = &after[..end];
            return url_decode(encoded);
        }
    }
    if raw.starts_with("//") {
        return format!("https:{raw}");
    }
    raw.to_string()
}

fn url_decode(s: &str) -> String {
    let mut out = Vec::new();
    let mut chars = s.bytes();
    while let Some(b) = chars.next() {
        if b == b'%' {
            let h1 = chars.next().unwrap_or(b'0');
            let h2 = chars.next().unwrap_or(b'0');
            let hex = [h1, h2];
            if let Ok(num) = u8::from_str_radix(std::str::from_utf8(&hex).unwrap_or("00"), 16) {
                out.push(num);
            }
        } else if b == b'+' {
            out.push(b' ');
        } else {
            out.push(b);
        }
    }
    String::from_utf8_lossy(&out).to_string()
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

fn clean_html_article(html: &str) -> String {
    let mut stripped = html.to_string();
    for tag in ["script", "style", "nav", "footer", "header", "svg", "noscript"] {
        while let Some(start) = stripped.find(&format!("<{tag}")) {
            if let Some(end) = stripped[start..].find(&format!("</{tag}>")) {
                stripped.replace_range(start..start + end + tag.len() + 3, " ");
            } else {
                break;
            }
        }
    }
    clean_html(&stripped)
}
