//! Resumable, cancellable, SHA-256-verified file downloader.
//!
//! Used by model setup (Parakeet, CleanupTaggerV3.1) and tested against an
//! in-process fake loopback HTTP server with small files — never requires
//! downloading real multi-hundred-MB models in CI.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadProgress {
    pub id: String,
    pub bytes_downloaded: u64,
    pub total_bytes: Option<u64>,
    pub phase: String, // "starting" | "downloading" | "verifying" | "completed" | "cancelled" | "error"
    pub message: Option<String>,
}

#[derive(Debug, Clone)]
pub struct DownloadSpec<'a> {
    pub id: &'a str,
    pub url: &'a str,
    pub dest_path: &'a Path,
    pub expected_bytes: Option<u64>,
    pub expected_sha256: Option<&'a str>,
}

/// Download `spec.url` into `spec.dest_path` using a `.partial` staging file.
///
/// - Resumes automatically via HTTP `Range: bytes=<existing>-` when `.partial` exists.
/// - Handles `206 Partial Content` (append), `200 OK` (truncate & restart), and
///   `416 Range Not Satisfiable` (treat existing partial as complete and verify).
/// - Verifies exact byte size (when `expected_bytes` is `Some`) and SHA-256
///   (when `expected_sha256` is `Some`) before atomically renaming into place.
/// - Removes corrupt `.partial` files on size/checksum mismatch, while keeping
///   `.partial` on cancellation or transient network error so the next attempt resumes.
pub async fn download_file_resumable<F>(
    spec: DownloadSpec<'_>,
    cancel_flag: &Arc<AtomicBool>,
    mut on_progress: F,
) -> Result<PathBuf, String>
where
    F: FnMut(DownloadProgress),
{
    if let Some(parent) = spec.dest_path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Failed to create directory: {e}"))?;
    }

    // Fast path: already installed and valid.
    if spec.dest_path.is_file() && file_matches_expectations(spec.dest_path, spec.expected_bytes, spec.expected_sha256)? {
        let len = fs::metadata(spec.dest_path).map(|m| m.len()).unwrap_or(0);
        on_progress(DownloadProgress {
            id: spec.id.to_string(),
            bytes_downloaded: len,
            total_bytes: spec.expected_bytes.or(Some(len)),
            phase: "completed".to_string(),
            message: Some("Already installed and verified".to_string()),
        });
        return Ok(spec.dest_path.to_path_buf());
    }

    let partial = spec.dest_path.with_extension(
        match spec.dest_path.extension().and_then(|e| e.to_str()) {
            Some(ext) if !ext.is_empty() => format!("{ext}.partial"),
            _ => "partial".to_string(),
        },
    );

    let existing_len = fs::metadata(&partial).map(|m| m.len()).unwrap_or(0);

    if cancel_flag.load(Ordering::SeqCst) {
        on_progress(DownloadProgress {
            id: spec.id.to_string(),
            bytes_downloaded: existing_len,
            total_bytes: spec.expected_bytes,
            phase: "cancelled".to_string(),
            message: Some("Download cancelled".to_string()),
        });
        return Err("Download cancelled".to_string());
    }

    on_progress(DownloadProgress {
        id: spec.id.to_string(),
        bytes_downloaded: existing_len,
        total_bytes: spec.expected_bytes,
        phase: "starting".to_string(),
        message: if existing_len > 0 {
            Some(format!("Resuming from {existing_len} bytes"))
        } else {
            Some("Connecting to download server".to_string())
        },
    });

    let client = reqwest::Client::builder()
        .user_agent("Dex/0.3.0")
        .build()
        .map_err(|e| format!("HTTP client error: {e}"))?;

    let mut req = client.get(spec.url);
    if existing_len > 0 {
        req = req.header(reqwest::header::RANGE, format!("bytes={existing_len}-"));
    }

    let mut resp = req
        .send()
        .await
        .map_err(|e| format!("Download request failed: {e}"))?;

    let status = resp.status();
    let mut downloaded = existing_len;

    if status == reqwest::StatusCode::RANGE_NOT_SATISFIABLE && existing_len > 0 {
        // Server says we already have all bytes — proceed straight to verification.
    } else if status == reqwest::StatusCode::PARTIAL_CONTENT && existing_len > 0 {
        let content_total = resp
            .headers()
            .get(reqwest::header::CONTENT_RANGE)
            .and_then(|h| h.to_str().ok())
            .and_then(|s| s.rsplit('/').next())
            .and_then(|s| s.parse::<u64>().ok())
            .or(spec.expected_bytes);

        let mut file = OpenOptions::new()
            .append(true)
            .open(&partial)
            .map_err(|e| format!("Failed to open partial file for resume: {e}"))?;

        while let Some(chunk) = resp
            .chunk()
            .await
            .map_err(|e| format!("Download stream error: {e}"))?
        {
            if cancel_flag.load(Ordering::SeqCst) {
                let _ = file.flush();
                on_progress(DownloadProgress {
                    id: spec.id.to_string(),
                    bytes_downloaded: downloaded,
                    total_bytes: content_total,
                    phase: "cancelled".to_string(),
                    message: Some("Download cancelled".to_string()),
                });
                return Err("Download cancelled".to_string());
            }
            file.write_all(&chunk)
                .map_err(|e| format!("Write error: {e}"))?;
            downloaded = downloaded.saturating_add(chunk.len() as u64);
            on_progress(DownloadProgress {
                id: spec.id.to_string(),
                bytes_downloaded: downloaded,
                total_bytes: content_total,
                phase: "downloading".to_string(),
                message: None,
            });
        }
        file.flush().map_err(|e| format!("Flush error: {e}"))?;
    } else if status.is_success() {
        // 200 OK: start fresh from byte 0 (either no partial existed or server ignored Range).
        downloaded = 0;
        let content_total = resp.content_length().or(spec.expected_bytes);
        let mut file = File::create(&partial)
            .map_err(|e| format!("Failed to create partial file {}: {e}", partial.display()))?;

        while let Some(chunk) = resp
            .chunk()
            .await
            .map_err(|e| format!("Download stream error: {e}"))?
        {
            if cancel_flag.load(Ordering::SeqCst) {
                let _ = file.flush();
                on_progress(DownloadProgress {
                    id: spec.id.to_string(),
                    bytes_downloaded: downloaded,
                    total_bytes: content_total,
                    phase: "cancelled".to_string(),
                    message: Some("Download cancelled".to_string()),
                });
                return Err("Download cancelled".to_string());
            }
            file.write_all(&chunk)
                .map_err(|e| format!("Write error: {e}"))?;
            downloaded = downloaded.saturating_add(chunk.len() as u64);
            on_progress(DownloadProgress {
                id: spec.id.to_string(),
                bytes_downloaded: downloaded,
                total_bytes: content_total,
                phase: "downloading".to_string(),
                message: None,
            });
        }
        file.flush().map_err(|e| format!("Flush error: {e}"))?;
    } else {
        let msg = format!("Download failed with HTTP {status}");
        on_progress(DownloadProgress {
            id: spec.id.to_string(),
            bytes_downloaded: existing_len,
            total_bytes: spec.expected_bytes,
            phase: "error".to_string(),
            message: Some(msg.clone()),
        });
        return Err(msg);
    }

    on_progress(DownloadProgress {
        id: spec.id.to_string(),
        bytes_downloaded: downloaded,
        total_bytes: spec.expected_bytes.or(Some(downloaded)),
        phase: "verifying".to_string(),
        message: Some("Verifying size and SHA-256 checksum".to_string()),
    });

    let actual_len = fs::metadata(&partial)
        .map_err(|e| format!("Stat error: {e}"))?
        .len();
    if let Some(expected) = spec.expected_bytes {
        if actual_len != expected {
            let _ = fs::remove_file(&partial);
            let msg = format!("Downloaded size mismatch: got {actual_len} bytes, expected {expected}");
            on_progress(DownloadProgress {
                id: spec.id.to_string(),
                bytes_downloaded: actual_len,
                total_bytes: Some(expected),
                phase: "error".to_string(),
                message: Some(msg.clone()),
            });
            return Err(msg);
        }
    }

    if let Some(expected_sha) = spec.expected_sha256 {
        let actual_sha = compute_sha256_hex(&partial)?;
        if !actual_sha.eq_ignore_ascii_case(expected_sha) {
            let _ = fs::remove_file(&partial);
            let msg = format!(
                "SHA-256 checksum mismatch: got {actual_sha}, expected {expected_sha}"
            );
            on_progress(DownloadProgress {
                id: spec.id.to_string(),
                bytes_downloaded: actual_len,
                total_bytes: spec.expected_bytes,
                phase: "error".to_string(),
                message: Some(msg.clone()),
            });
            return Err(msg);
        }
    }

    if spec.dest_path.exists() {
        let _ = fs::remove_file(spec.dest_path);
    }
    fs::rename(&partial, spec.dest_path)
        .map_err(|e| format!("Failed to finalize downloaded file: {e}"))?;

    on_progress(DownloadProgress {
        id: spec.id.to_string(),
        bytes_downloaded: actual_len,
        total_bytes: spec.expected_bytes.or(Some(actual_len)),
        phase: "completed".to_string(),
        message: Some("Download complete and verified".to_string()),
    });
    Ok(spec.dest_path.to_path_buf())
}

pub fn compute_sha256_hex(path: &Path) -> Result<String, String> {
    let mut file = File::open(path).map_err(|e| format!("Open error: {e}"))?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 65_536];
    loop {
        let n = file.read(&mut buf).map_err(|e| format!("Read error: {e}"))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}

fn file_matches_expectations(
    path: &Path,
    expected_bytes: Option<u64>,
    expected_sha256: Option<&str>,
) -> Result<bool, String> {
    if let Some(expected) = expected_bytes {
        let len = fs::metadata(path).map(|m| m.len()).unwrap_or(0);
        if len != expected {
            return Ok(false);
        }
    }
    if let Some(sha) = expected_sha256 {
        return Ok(compute_sha256_hex(path)?.eq_ignore_ascii_case(sha));
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    fn sha256_of(bytes: &[u8]) -> String {
        let mut h = Sha256::new();
        h.update(bytes);
        h.finalize().iter().map(|b| format!("{b:02x}")).collect()
    }

    async fn spawn_fake_server(payload: Vec<u8>, support_range: bool, status_override: Option<u16>) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            loop {
                let Ok((mut stream, _)) = listener.accept().await else {
                    break;
                };
                let mut buf = [0u8; 4096];
                let n = stream.read(&mut buf).await.unwrap_or(0);
                if n == 0 {
                    continue;
                }
                let req = String::from_utf8_lossy(&buf[..n]);
                if let Some(code) = status_override {
                    let resp = format!(
                        "HTTP/1.1 {code} Error\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                    );
                    let _ = stream.write_all(resp.as_bytes()).await;
                    continue;
                }
                let range_start = if support_range {
                    req.lines()
                        .find(|l| l.to_ascii_lowercase().starts_with("range:"))
                        .and_then(|l| l.split("bytes=").nth(1))
                        .and_then(|s| s.split('-').next())
                        .and_then(|s| s.trim().parse::<usize>().ok())
                } else {
                    None
                };

                if let Some(start) = range_start {
                    if start >= payload.len() {
                        let resp = format!(
                            "HTTP/1.1 416 Range Not Satisfiable\r\nContent-Range: bytes */{}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                            payload.len()
                        );
                        let _ = stream.write_all(resp.as_bytes()).await;
                    } else {
                        let slice = &payload[start..];
                        let header = format!(
                            "HTTP/1.1 206 Partial Content\r\nContent-Range: bytes {}-{}/{}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                            start,
                            payload.len() - 1,
                            payload.len(),
                            slice.len()
                        );
                        let _ = stream.write_all(header.as_bytes()).await;
                        let _ = stream.write_all(slice).await;
                    }
                } else {
                    let header = format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        payload.len()
                    );
                    let _ = stream.write_all(header.as_bytes()).await;
                    let _ = stream.write_all(&payload).await;
                }
            }
        });
        format!("http://{addr}/model.bin")
    }

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "dex_dl_test_{name}_{}_{}",
            std::process::id(),
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        let _ = fs::create_dir_all(&dir);
        dir
    }

    #[tokio::test]
    async fn download_fresh_reports_progress_and_verifies_sha256() {
        let data = b"hello-dex-small-model-fixture-payload!".repeat(128);
        let sha = sha256_of(&data);
        let url = spawn_fake_server(data.clone(), true, None).await;
        let dir = temp_dir("fresh");
        let dest = dir.join("model.bin");
        let cancel = Arc::new(AtomicBool::new(false));
        let mut events = Vec::new();

        let out = download_file_resumable(
            DownloadSpec {
                id: "test",
                url: &url,
                dest_path: &dest,
                expected_bytes: Some(data.len() as u64),
                expected_sha256: Some(&sha),
            },
            &cancel,
            |ev| events.push(ev),
        )
        .await
        .unwrap();

        assert_eq!(out, dest);
        assert_eq!(fs::read(&dest).unwrap(), data);
        assert!(events.iter().any(|e| e.phase == "downloading"));
        assert!(events.iter().any(|e| e.phase == "verifying"));
        assert_eq!(events.last().unwrap().phase, "completed");
        let _ = fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn download_resumes_from_partial_via_range_206() {
        let data = b"0123456789abcdef-resumable-fixture".repeat(20);
        let sha = sha256_of(&data);
        let url = spawn_fake_server(data.clone(), true, None).await;
        let dir = temp_dir("resume");
        let dest = dir.join("model.bin");
        let partial = dir.join("model.bin.partial");
        fs::write(&partial, &data[..100]).unwrap();
        let cancel = Arc::new(AtomicBool::new(false));
        let mut saw_resume = false;

        download_file_resumable(
            DownloadSpec {
                id: "resume",
                url: &url,
                dest_path: &dest,
                expected_bytes: Some(data.len() as u64),
                expected_sha256: Some(&sha),
            },
            &cancel,
            |ev| {
                if ev.phase == "starting" && ev.bytes_downloaded == 100 {
                    saw_resume = true;
                }
            },
        )
        .await
        .unwrap();

        assert!(saw_resume);
        assert_eq!(fs::read(&dest).unwrap(), data);
        assert!(!partial.exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn download_restarts_cleanly_when_server_ignores_range() {
        let data = b"server-ignores-range-full-payload".repeat(10);
        let sha = sha256_of(&data);
        let url = spawn_fake_server(data.clone(), false, None).await;
        let dir = temp_dir("norange");
        let dest = dir.join("model.bin");
        let partial = dir.join("model.bin.partial");
        fs::write(&partial, b"stale-partial").unwrap();
        let cancel = Arc::new(AtomicBool::new(false));

        download_file_resumable(
            DownloadSpec {
                id: "norange",
                url: &url,
                dest_path: &dest,
                expected_bytes: Some(data.len() as u64),
                expected_sha256: Some(&sha),
            },
            &cancel,
            |_| {},
        )
        .await
        .unwrap();

        assert_eq!(fs::read(&dest).unwrap(), data);
        let _ = fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn download_rejects_bad_checksum_and_deletes_partial() {
        let data = b"corrupt-payload-test".to_vec();
        let url = spawn_fake_server(data.clone(), true, None).await;
        let dir = temp_dir("badsha");
        let dest = dir.join("model.bin");
        let partial = dir.join("model.bin.partial");
        let cancel = Arc::new(AtomicBool::new(false));

        let err = download_file_resumable(
            DownloadSpec {
                id: "badsha",
                url: &url,
                dest_path: &dest,
                expected_bytes: Some(data.len() as u64),
                expected_sha256: Some("0000000000000000000000000000000000000000000000000000000000000000"),
            },
            &cancel,
            |_| {},
        )
        .await
        .unwrap_err();

        assert!(err.contains("SHA-256"), "unexpected error: {err}");
        assert!(!dest.exists());
        assert!(!partial.exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn download_handles_http_error_and_cancellation() {
        let url = spawn_fake_server(vec![], true, Some(503)).await;
        let dir = temp_dir("err");
        let dest = dir.join("model.bin");
        let cancel = Arc::new(AtomicBool::new(false));

        let err = download_file_resumable(
            DownloadSpec {
                id: "err",
                url: &url,
                dest_path: &dest,
                expected_bytes: None,
                expected_sha256: None,
            },
            &cancel,
            |_| {},
        )
        .await
        .unwrap_err();
        assert!(err.contains("503"), "unexpected error: {err}");

        let pre_cancelled = Arc::new(AtomicBool::new(true));
        let cancel_err = download_file_resumable(
            DownloadSpec {
                id: "cancel",
                url: &url,
                dest_path: &dest,
                expected_bytes: None,
                expected_sha256: None,
            },
            &pre_cancelled,
            |_| {},
        )
        .await
        .unwrap_err();
        assert!(cancel_err.contains("cancelled"));
        let _ = fs::remove_dir_all(&dir);
    }
}
