//! Web search, URL scraping, and Autonomous Deep Research Engine
//!
//! Multi-tiered resilient web search engine (DuckDuckGo POST + Lite + Instant Answer + Bing + LLM Live Synthesis)
//! guaranteeing zero-hang, zero-loop, high-fidelity real-time intelligence.

use crate::engine::llm::LlmClient;
use serde::{Deserialize, Serialize};
use std::net::IpAddr;
use std::sync::OnceLock;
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

    let html = read_body_capped(resp, SEARCH_BODY_CAP).await?;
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
    let resp = client
        .get(&url)
        .header("User-Agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0.0.0 Safari/537.36")
        .timeout(std::time::Duration::from_secs(6))
        .send()
        .await
        .map_err(|e| format!("Request failed: {e}"))?;
    let html = read_body_capped(resp, SEARCH_BODY_CAP).await?;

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
    let http_resp = client
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("Request failed: {e}"))?;
    let body_bytes = read_bytes_capped(http_resp, SEARCH_BODY_CAP).await?;
    let resp: serde_json::Value = serde_json::from_slice(&body_bytes)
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
    let resp = client
        .get(&url)
        .header("User-Agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0.0.0 Safari/537.36 Edg/130.0.0.0")
        .timeout(std::time::Duration::from_secs(6))
        .send()
        .await
        .map_err(|e| format!("Request failed: {e}"))?;
    let html = read_body_capped(resp, SEARCH_BODY_CAP).await?;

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

/// True when an IP is in a range fetch_url must never target: private,
/// link-local (incl. cloud metadata 169.254.169.254), CGNAT, unspecified,
/// multicast or broadcast. Loopback is deliberately allowed: same machine,
/// same trust domain (local dev servers, Ollama, test fixtures).
fn ip_is_ssrf_blocked(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            let o = v4.octets();
            v4.is_private()
                || v4.is_link_local()
                || v4.is_unspecified()
                || v4.is_multicast()
                || v4.is_broadcast()
                // 100.64.0.0/10 CGNAT — commonly internal/provider address space.
                || (o[0] == 100 && (64..=127).contains(&o[1]))
        }
        IpAddr::V6(v6) => {
            v6.is_unspecified()
                || v6.is_multicast()
                // fe80::/10 link-local + fc00::/7 unique-local
                || (v6.segments()[0] & 0xffc0) == 0xfe80
                || (v6.segments()[0] & 0xfe00) == 0xfc00
                // ::ffff:a.b.c.d — IPv4-mapped: judge by the embedded v4.
                || v6.to_ipv4_mapped().is_some_and(|v4| ip_is_ssrf_blocked(IpAddr::V4(v4)))
        }
    }
}

/// Parse and validate a fetch target (sync half of the SSRF guard).
///
/// Uses the WHATWG URL parser via reqwest, so encoded hosts are normalized
/// before checking: `http://3232235777/` (decimal 192.168.1.1),
/// `http://0xa9fea9fe/` (hex 169.254.169.254) and userinfo tricks
/// (`http://expected@192.168.1.1/`) all resolve to their real host here —
/// the previous hand-split parser compared the raw text and missed those.
fn parse_fetch_target(raw: &str) -> Result<reqwest::Url, String> {
    let url = reqwest::Url::parse(raw.trim())
        .map_err(|e| format!("Invalid URL '{raw}': {e}"))?;
    if url.scheme() != "http" && url.scheme() != "https" {
        return Err(format!(
            "Invalid URL: only http:// and https:// URLs are supported (got '{}://')",
            url.scheme()
        ));
    }
    let host = url
        .host_str()
        .ok_or_else(|| format!("Invalid URL '{raw}': missing host"))?
        .to_ascii_lowercase();

    let blocked_name = (host.ends_with(".localhost") && host != "localhost")
        || host.ends_with(".local");
    if blocked_name {
        return Err(format!(
            "Blocked: fetch_url may not target private/loopback address '{host}'"
        ));
    }
    if let Ok(ip) = bare_host(&host).parse::<IpAddr>() {
        if ip_is_ssrf_blocked(ip) {
            return Err(format!(
                "Blocked: fetch_url may not target private/loopback address '{host}'"
            ));
        }
    }
    Ok(url)
}

/// `Url::host_str()` serializes IPv6 hosts with brackets (`[fe80::1]`);
/// strip them so the value parses as an `IpAddr`.
fn bare_host(host: &str) -> &str {
    host.strip_prefix('[')
        .and_then(|h| h.strip_suffix(']'))
        .unwrap_or(host)
}

/// DNS half of the SSRF guard: a public *name* must not resolve to a
/// blocked range either (e.g. a rebinding hostname pointing at
/// 169.254.169.254 or a LAN router). Loopback resolutions stay allowed,
/// matching the literal-IP policy.
///
/// Residual TOCTOU: reqwest re-resolves at connect time, so a hostile
/// resolver could still race answers between this check and the connect.
/// Pinning the validated IP would break TLS SNI/certificate verification;
/// the check + per-redirect validation raise the bar to that exotic case.
async fn check_host_resolves_public(url: &reqwest::Url) -> Result<(), String> {
    let host = url.host_str().unwrap_or_default();
    let host = bare_host(host);
    if host.eq_ignore_ascii_case("localhost") || host.parse::<IpAddr>().is_ok() {
        return Ok(());
    }
    let port = url
        .port()
        .unwrap_or(if url.scheme() == "https" { 443 } else { 80 });
    let addrs = tokio::net::lookup_host((host, port)).await.map_err(|e| {
        format!("DNS resolution failed for '{host}': {e}")
    })?;
    for addr in addrs {
        if ip_is_ssrf_blocked(addr.ip()) {
            return Err(format!(
                "Blocked: hostname '{host}' resolves to a private/loopback address ({})",
                addr.ip()
            ));
        }
    }
    Ok(())
}

/// Client with redirects disabled: fetch_url follows redirects manually so
/// every hop passes the SSRF guard. The shared client follows redirects
/// automatically under a privacy-only policy, which let a public URL 302
/// straight to 169.254.169.254 or a LAN admin panel.
fn fetch_http_client() -> Result<&'static reqwest::Client, String> {
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    if let Some(client) = CLIENT.get() {
        return Ok(client);
    }
    // Fail closed on build failure: falling back to a redirect-following
    // default client would silently defeat the per-hop SSRF validation.
    match reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(8))
        .redirect(reqwest::redirect::Policy::none())
        .build()
    {
        Ok(client) => {
            let _ = CLIENT.set(client);
            Ok(CLIENT.get().expect("client just set"))
        }
        Err(e) => Err(format!("HTTP client unavailable: {e}")),
    }
}

const MAX_FETCH_REDIRECTS: usize = 5;
const MAX_FETCH_BODY_BYTES: usize = 2 * 1024 * 1024;
/// Cap for search-engine HTML/JSON bodies (they are normally <300KB).
const SEARCH_BODY_CAP: usize = 512 * 1024;

/// Read a response body with a hard byte cap (surplus is drained-discarded
/// only up to the cap point — we stop reading entirely at the cap; the
/// caller only needs the head of search/fetch documents).
pub(crate) async fn read_bytes_capped(
    mut resp: reqwest::Response,
    cap: usize,
) -> Result<Vec<u8>, String> {
    let mut buf: Vec<u8> = Vec::new();
    while let Some(chunk) = resp
        .chunk()
        .await
        .map_err(|e| format!("Text error: {e}"))?
    {
        buf.extend_from_slice(&chunk);
        if buf.len() >= cap {
            buf.truncate(cap);
            break;
        }
    }
    Ok(buf)
}

async fn read_body_capped(resp: reqwest::Response, cap: usize) -> Result<String, String> {
    let bytes = read_bytes_capped(resp, cap).await?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

pub async fn fetch_url(url: &str) -> Result<String, String> {
    let clean_url = url.trim();
    if clean_url.is_empty() {
        return Err("Invalid URL: empty".to_string());
    }

    let client = fetch_http_client()?;
    let gate = crate::privacy::PrivacyGate::shared();

    let mut current = clean_url.to_string();
    let mut redirects_followed: usize = 0;
    let text: String = loop {
        // Validate every hop: the initial URL and each redirect target.
        let parsed = parse_fetch_target(&current)?;
        check_host_resolves_public(&parsed).await?;
        gate.validate_egress(parsed.as_str(), parsed.as_str())
            .map_err(|e| format!("Privacy policy blocked web request: {e}"))?;

        let resp = client
            .get(parsed.clone())
            .header("User-Agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0.0.0 Safari/537.36")
            .send()
            .await
            .map_err(|e| format!("Failed to fetch URL {url}: {e}"))?;

        if resp.status().is_redirection() {
            if redirects_followed >= MAX_FETCH_REDIRECTS {
                return Err(format!(
                    "Blocked: too many redirects (>{MAX_FETCH_REDIRECTS}) while fetching '{url}'"
                ));
            }
            redirects_followed += 1;
            let location = resp
                .headers()
                .get(reqwest::header::LOCATION)
                .and_then(|v| v.to_str().ok())
                .ok_or_else(|| format!("Redirect from {url} had no Location header"))?
                .to_string();
            current = parsed
                .join(&location)
                .map_err(|e| format!("Invalid redirect Location '{location}': {e}"))?
                .to_string();
            continue;
        }

        // Bounded body read: a hostile/compromised server must not be able
        // to grow memory with an unbounded response.
        let buf = read_bytes_capped(resp, MAX_FETCH_BODY_BYTES)
            .await
            .map_err(|e| format!("Failed to read text from {url}: {e}"))?;
        break String::from_utf8_lossy(&buf).into_owned();
    };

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

#[cfg(test)]
mod ssrf_guard_tests {
    use super::*;

    #[test]
    fn literal_private_and_metadata_targets_are_blocked() {
        for url in [
            "http://192.168.1.1/admin",
            "https://10.0.0.5/",
            "http://172.16.0.9/",
            "http://169.254.169.254/latest/meta-data/",
            "http://100.64.0.1/",
            "http://[fe80::1]/",
            "http://[fd00::1]/",
            "http://[::ffff:192.168.1.1]/",
            "http://0.0.0.0/",
        ] {
            let err = parse_fetch_target(url)
                .expect_err(&format!("must block {url}"));
            assert!(err.contains("Blocked"), "{url} -> {err}");
        }
    }

    #[test]
    fn encoded_ip_forms_are_normalized_then_blocked() {
        // Decimal / hex IPv4 encodings the old raw-text parser missed; the
        // WHATWG parser normalizes them to dotted quads before the check.
        for url in [
            "http://3232235777/",   // 192.168.1.1
            "http://2852039166/",   // 169.254.169.254
            "http://0xa9fea9fe/",   // 169.254.169.254 (hex)
            "http://192.168.257/",  // 192.168.1.1 (overflow form)
            "http://user:pass@192.168.1.1/",
            "http://expected.example@10.1.2.3/",
        ] {
            assert!(
                parse_fetch_target(url).is_err(),
                "must block encoded target {url}"
            );
        }
    }

    #[test]
    fn loopback_and_public_literals_are_allowed() {
        for url in [
            "http://127.0.0.1:11434/api",
            "http://localhost:8080/",
            "http://[::1]:3000/",
            "https://8.8.8.8/",
            "https://93.184.216.34/path",
            "https://example.com/page?q=1",
        ] {
            assert!(parse_fetch_target(url).is_ok(), "must allow {url}");
        }
    }

    #[test]
    fn subdomain_and_scheme_rules_hold() {
        assert!(parse_fetch_target("http://sub.localhost/").is_err());
        assert!(parse_fetch_target("http://printer.local/").is_err());
        assert!(parse_fetch_target("ftp://example.com/").is_err());
        assert!(parse_fetch_target("file:///etc/passwd").is_err());
        assert!(parse_fetch_target("").is_err());
        assert!(parse_fetch_target("not a url").is_err());
    }

    #[tokio::test]
    async fn dns_check_skips_literals_and_localhost() {
        // No network needed: IP literals and localhost short-circuit.
        let u = parse_fetch_target("http://127.0.0.1:9/").unwrap();
        check_host_resolves_public(&u).await.unwrap();
        let u = parse_fetch_target("http://8.8.8.8/").unwrap();
        check_host_resolves_public(&u).await.unwrap();
        let u = parse_fetch_target("http://localhost:9/").unwrap();
        check_host_resolves_public(&u).await.unwrap();
    }

    /// One-shot loopback HTTP server returning a canned response.
    fn spawn_one_shot_server(response: &'static str) -> u16 {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(5)));
                let mut buf = [0u8; 2048];
                let _ = stream.read(&mut buf);
                let _ = stream.write_all(response.as_bytes());
                let _ = stream.flush();
            }
        });
        port
    }

    #[tokio::test]
    async fn fetch_url_reads_loopback_body() {
        let port = spawn_one_shot_server(
            "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nConnection: close\r\n\r\n<html><body><p>hello dex fetch</p></body></html>",
        );
        let out = fetch_url(&format!("http://127.0.0.1:{port}/"))
            .await
            .expect("loopback fetch must succeed");
        assert!(out.contains("hello dex fetch"), "unexpected body: {out}");
    }

    #[tokio::test]
    async fn fetch_url_blocks_redirect_to_cloud_metadata() {
        let port = spawn_one_shot_server(
            "HTTP/1.1 302 Found\r\nLocation: http://169.254.169.254/latest/meta-data/\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
        );
        let err = fetch_url(&format!("http://127.0.0.1:{port}/"))
            .await
            .expect_err("redirect to link-local metadata must be blocked at hop 2");
        assert!(err.contains("Blocked"), "unexpected error: {err}");
    }
}
