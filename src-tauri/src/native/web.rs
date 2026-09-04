//! Web search, URL scraping, and Autonomous Deep Research Engine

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
    let items = search_duckduckgo_structured(query).await?;
    if items.is_empty() {
        Ok(format!("No search results found for: {query}"))
    } else {
        let formatted: Vec<String> = items
            .into_iter()
            .map(|item| format!("### [{}]({})\n{}", item.title, item.url, item.snippet))
            .collect();
        Ok(formatted.join("\n\n"))
    }
}

pub async fn search_duckduckgo_structured(query: &str) -> Result<Vec<SearchResultItem>, String> {
    if query.trim().is_empty() {
        return Err("Query cannot be empty".into());
    }

    let url = format!("https://html.duckduckgo.com/html/?q={}", urlencoding(query));
    let client = reqwest::Client::builder()
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0.0.0 Safari/537.36")
        .timeout(std::time::Duration::from_secs(10))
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

    // Parse DuckDuckGo html results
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

    // Fallback parser if class names differed
    if results.is_empty() {
        for part in html.split("class=\"result__snippet\"") {
            if let Some(snippet_end) = part.find("</a>") {
                let raw_snippet = &part[..snippet_end];
                let clean = clean_html(raw_snippet);
                if !clean.is_empty() && clean.len() > 15 {
                    results.push(SearchResultItem {
                        title: query.to_string(),
                        url: format!("https://duckduckgo.com/?q={}", urlencoding(query)),
                        snippet: clean,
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
    let client = reqwest::Client::builder()
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0.0.0 Safari/537.36")
        .timeout(std::time::Duration::from_secs(12))
        .build()
        .map_err(|e| format!("Failed to build HTTP client: {e}"))?;

    let text = client
        .get(url)
        .send()
        .await
        .map_err(|e| format!("Failed to fetch URL {url}: {e}"))?
        .text()
        .await
        .map_err(|e| format!("Failed to read text from {url}: {e}"))?;

    let clean = clean_html_article(&text);
    let truncated = if clean.len() > 5000 {
        format!("{}...\n[Truncated]", &clean[..5000])
    } else {
        clean
    };
    Ok(truncated)
}

/// Autonomous Deep Research Loop
pub async fn deep_research_topic(topic: &str) -> Result<DeepResearchResult, String> {
    let start_time = Instant::now();
    let search_results = search_duckduckgo_structured(topic).await?;

    if search_results.is_empty() {
        return Err(format!("No search information found for '{topic}'"));
    }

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
        if item.url.starts_with("http") && !item.url.contains("duckduckgo.com") {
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
            "You are Jarvis/Dex, an elite autonomous research intelligence.\n\
             Synthesize the gathered live web research data into an exhaustive, highly structured intelligence report.\n\
             Format your response in Markdown with:\n\
             # Research Dossier: <Topic>\n\
             ## Executive Summary (2 sentences max, concise and authoritative for spoken voice feedback)\n\
             ## Key Findings\n\
             ## Deep Technical & Strategic Analysis\n\
             ## Verified Sources & References\n";

        let user_prompt = format!(
            "Research Query: {}\n\nGathered Live Web Information:\n{}",
            topic, combined_research_data
        );

        match llm.complete_chat(system_prompt, &user_prompt).await {
            Ok(report) => {
                let spoken = extract_executive_summary(&report, topic);
                (spoken, report)
            }
            Err(e) => {
                let fallback_report = format!(
                    "# Research Report: {}\n\n{}\n\n*(Note: LLM synthesis error: {})*",
                    topic, combined_research_data, e
                );
                (format!("I gathered {} sources on {topic}.", sources.len()), fallback_report)
            }
        }
    } else {
        let raw_report = format!("# Research: {}\n\n{}", topic, combined_research_data);
        (format!("Gathered {} web sources for {topic}.", sources.len()), raw_report)
    };

    let duration_ms = start_time.elapsed().as_millis() as u64;

    // Save report to disk in local workspace or Documents/Dex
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
    // Strip scripts, styles, navigations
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
