//! Managed local `llama-server` lifecycle for Holo3.1-4B (Vulkan / 127.0.0.1).
//!
//! Dex runs a single local multimodal model (Holo3.1-4B Q8_0 GGUF + mmproj)
//! via `llama.cpp`'s `llama-server` OpenAI-compatible HTTP server bound
//! strictly to `127.0.0.1`.

use serde::{Deserialize, Serialize};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use crate::state::settings::AppSettings;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LlamaServerStatus {
    pub running: bool,
    pub healthy: bool,
    pub pid: Option<u32>,
    pub port: u16,
    pub base_url: String,
    pub binary_path: String,
    pub model_path: String,
    pub mmproj_path: String,
    pub ctx_size: u32,
    pub gpu_layers: i32,
    pub restarts: u32,
    pub last_error: Option<String>,
}

pub struct LlamaServerManager {
    child: Mutex<Option<Child>>,
    last_error: Mutex<Option<String>>,
    restarts: Mutex<u32>,
    active_port: Mutex<Option<u16>>,
    stderr_tail: Arc<Mutex<Vec<String>>>,
    lifecycle_lock: tokio::sync::Mutex<()>,
}

static MANAGER: OnceLock<LlamaServerManager> = OnceLock::new();

impl LlamaServerManager {
    pub fn shared() -> &'static Self {
        MANAGER.get_or_init(Self::new)
    }

    pub fn new() -> Self {
        Self {
            child: Mutex::new(None),
            last_error: Mutex::new(None),
            restarts: Mutex::new(0),
            active_port: Mutex::new(None),
            stderr_tail: Arc::new(Mutex::new(Vec::new())),
            lifecycle_lock: tokio::sync::Mutex::new(()),
        }
    }

    pub fn last_stderr(&self) -> String {
        self.stderr_tail
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .join("\n")
    }

    /// Resolve the `llama-server` executable path from settings or standard Windows locations.
    pub fn resolve_binary_path(configured: &str) -> PathBuf {
        let trimmed = configured.trim();
        if !trimmed.is_empty() && trimmed != "llama-server" && trimmed != "llama-server.exe" {
            return PathBuf::from(trimmed);
        }

        // Check PATH first via `where.exe` or direct candidate.
        if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
            let winget_candidate = Path::new(&local_app_data)
                .join("Microsoft")
                .join("WinGet")
                .join("Packages")
                .join("ggml.llamacpp_Microsoft.Winget.Source_8wekyb3d8bbwe")
                .join("llama-server.exe");
            if winget_candidate.exists() {
                return winget_candidate;
            }
        }

        PathBuf::from("llama-server")
    }

    /// Build the exact CLI argument list for `llama-server` serving Holo3.1-4B.
    pub fn build_launch_args(settings: &AppSettings) -> Result<Vec<String>, String> {
        let model = settings.llama_model_path.trim();
        if model.is_empty() {
            return Err("Holo3.1-4B model GGUF path is not configured in Settings.".to_string());
        }
        if !Path::new(model).exists() {
            return Err(format!("Configured Holo3.1-4B model file does not exist: {model}"));
        }

        let port = if settings.llama_port == 0 {
            8080
        } else {
            settings.llama_port
        };
        let ctx_size = if settings.llama_ctx_size == 0 {
            8192
        } else {
            settings.llama_ctx_size
        };

        let mut args = vec![
            "--host".to_string(),
            "127.0.0.1".to_string(),
            "--port".to_string(),
            port.to_string(),
            "--ctx-size".to_string(),
            ctx_size.to_string(),
            "--jinja".to_string(),
            "-ngl".to_string(),
            settings.llama_gpu_layers.to_string(),
            "-m".to_string(),
            model.to_string(),
        ];

        let mmproj = settings.llama_mmproj_path.trim();
        if !mmproj.is_empty() {
            if !Path::new(mmproj).exists() {
                return Err(format!(
                    "Configured Holo3.1-4B mmproj file does not exist: {mmproj}"
                ));
            }
            args.push("--mmproj".to_string());
            args.push(mmproj.to_string());
        }

        Ok(args)
    }

    /// Check whether `http://127.0.0.1:<port>/health` responds with HTTP 200.
    pub async fn health_check(port: u16) -> Result<bool, String> {
        let p = if port == 0 { 8080 } else { port };
        let url = format!("http://127.0.0.1:{p}/health");
        let client = crate::utils::shared_http_client();
        match client
            .get(&url)
            .timeout(Duration::from_secs(2))
            .send()
            .await
        {
            Ok(resp) => Ok(resp.status().is_success()),
            Err(e) => Err(format!("Health check failed for {url}: {e}")),
        }
    }

    /// Start the managed `llama-server` process and wait until `/health` passes.
    pub async fn start(&self, settings: &AppSettings) -> Result<LlamaServerStatus, String> {
        let _guard = self.lifecycle_lock.lock().await;
        self.start_inner(settings).await
    }

    async fn start_inner(&self, settings: &AppSettings) -> Result<LlamaServerStatus, String> {
        let port = if settings.llama_port == 0 {
            8080
        } else {
            settings.llama_port
        };

        // If an external or already-running server is healthy on this port, reuse it.
        if !self.is_child_running() && Self::health_check(port).await.unwrap_or(false) {
            *self.last_error.lock().unwrap_or_else(|e| e.into_inner()) = None;
            return Ok(self.status_sync(settings, true));
        }

        let args = match Self::build_launch_args(settings) {
            Ok(a) => a,
            Err(e) => {
                *self.last_error.lock().unwrap_or_else(|e| e.into_inner()) = Some(e.clone());
                return Err(e);
            }
        };

        let bin = Self::resolve_binary_path(&settings.llama_binary_path);
        self.spawn_and_wait_health(&bin, &args, settings, port, Duration::from_secs(30))
            .await
    }

    async fn spawn_and_wait_health(
        &self,
        bin: &Path,
        args: &[String],
        settings: &AppSettings,
        port: u16,
        timeout: Duration,
    ) -> Result<LlamaServerStatus, String> {
        self.stop();
        self.stderr_tail
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clear();

        let mut cmd = Command::new(bin);
        cmd.args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped());

        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }

        let mut child = cmd.spawn().map_err(|e| {
            let msg = format!(
                "Failed to spawn llama-server ({}): {e}",
                bin.display()
            );
            *self.last_error.lock().unwrap_or_else(|e| e.into_inner()) = Some(msg.clone());
            msg
        })?;

        if let Some(stderr) = child.stderr.take() {
            let tail = Arc::clone(&self.stderr_tail);
            std::thread::spawn(move || {
                let reader = BufReader::new(stderr);
                for line in reader.lines().map_while(Result::ok) {
                    let mut buf = tail.lock().unwrap_or_else(|e| e.into_inner());
                    if buf.len() >= 40 {
                        buf.remove(0);
                    }
                    buf.push(crate::utils::truncate_str(&line, 300).to_string());
                }
            });
        }

        {
            let mut guard = self.child.lock().unwrap_or_else(|e| e.into_inner());
            *guard = Some(child);
            *self.active_port.lock().unwrap_or_else(|e| e.into_inner()) = Some(port);
            *self.last_error.lock().unwrap_or_else(|e| e.into_inner()) = None;
        }

        // Wait up to `timeout` for the process to load and `/health` to return 200.
        let deadline = Instant::now() + timeout;
        while Instant::now() < deadline {
            if !self.is_child_running() {
                // Give the stderr reader thread a brief moment to flush final lines.
                tokio::time::sleep(Duration::from_millis(60)).await;
                let detail = self.last_stderr();
                let msg = if detail.trim().is_empty() {
                    "llama-server exited unexpectedly during startup".to_string()
                } else {
                    format!("llama-server exited unexpectedly during startup: {detail}")
                };
                *self.last_error.lock().unwrap_or_else(|e| e.into_inner()) = Some(msg.clone());
                return Err(msg);
            }
            if Self::health_check(port).await.unwrap_or(false) {
                return Ok(self.status_sync(settings, true));
            }
            tokio::time::sleep(Duration::from_millis(150)).await;
        }

        let detail = self.last_stderr();
        let msg = if detail.trim().is_empty() {
            format!("Timed out waiting for llama-server health check on 127.0.0.1:{port}")
        } else {
            format!(
                "Timed out waiting for llama-server health check on 127.0.0.1:{port}: {detail}"
            )
        };
        *self.last_error.lock().unwrap_or_else(|e| e.into_inner()) = Some(msg.clone());
        Err(msg)
    }

    /// Stop the managed `llama-server` process if running.
    pub fn stop(&self) {
        let mut guard = self.child.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(mut child) = guard.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        *self.active_port.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }

    /// Restart `llama-server` with the supplied settings.
    pub async fn restart(&self, settings: &AppSettings) -> Result<LlamaServerStatus, String> {
        let _guard = self.lifecycle_lock.lock().await;
        self.stop();
        {
            let mut r = self.restarts.lock().unwrap_or_else(|e| e.into_inner());
            *r = r.saturating_add(1);
        }
        self.start_inner(settings).await
    }

    pub fn is_child_running(&self) -> bool {
        let mut guard = self.child.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(child) = guard.as_mut() {
            match child.try_wait() {
                Ok(None) => return true,
                Ok(Some(_)) | Err(_) => {
                    *guard = None;
                    return false;
                }
            }
        }
        false
    }

    pub async fn status(&self, settings: &AppSettings) -> LlamaServerStatus {
        let port = self
            .active_port
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .unwrap_or_else(|| if settings.llama_port == 0 { 8080 } else { settings.llama_port });
        let healthy = Self::health_check(port).await.unwrap_or(false);
        self.status_sync(settings, healthy)
    }

    fn status_sync(&self, settings: &AppSettings, healthy: bool) -> LlamaServerStatus {
        let running = self.is_child_running() || healthy;
        let pid = {
            let guard = self.child.lock().unwrap_or_else(|e| e.into_inner());
            guard.as_ref().map(|c| c.id())
        };
        let port = if settings.llama_port == 0 {
            8080
        } else {
            settings.llama_port
        };
        LlamaServerStatus {
            running,
            healthy,
            pid,
            port,
            base_url: format!("http://127.0.0.1:{port}/v1"),
            binary_path: Self::resolve_binary_path(&settings.llama_binary_path)
                .to_string_lossy()
                .to_string(),
            model_path: settings.llama_model_path.clone(),
            mmproj_path: settings.llama_mmproj_path.clone(),
            ctx_size: settings.llama_ctx_size,
            gpu_layers: settings.llama_gpu_layers,
            restarts: *self.restarts.lock().unwrap_or_else(|e| e.into_inner()),
            last_error: self.last_error.lock().unwrap_or_else(|e| e.into_inner()).clone(),
        }
    }
}

impl Default for LlamaServerManager {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for LlamaServerManager {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    async fn spawn_fake_health_server(status_code: u16) -> u16 {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            loop {
                let Ok((mut stream, _)) = listener.accept().await else {
                    break;
                };
                let mut buf = [0u8; 512];
                let _ = stream.read(&mut buf).await;
                let resp = format!(
                    "HTTP/1.1 {status_code} OK\r\nContent-Length: 15\r\nConnection: close\r\n\r\n{{\"status\":\"ok\"}}"
                );
                let _ = stream.write_all(resp.as_bytes()).await;
            }
        });
        port
    }

    #[test]
    fn build_launch_args_requires_existing_model() {
        let mut settings = AppSettings {
            llama_model_path: String::new(),
            ..Default::default()
        };
        assert!(LlamaServerManager::build_launch_args(&settings).is_err());

        settings.llama_model_path = "Z:\\nonexistent\\holo3.1-4b.gguf".to_string();
        assert!(LlamaServerManager::build_launch_args(&settings).is_err());
    }

    #[test]
    fn build_launch_args_includes_jinja_vulkan_loopback_and_mmproj() {
        let dir = std::env::temp_dir().join(format!("dex_llama_test_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let model = dir.join("Holo3.1-4B-Q8_0.gguf");
        let mmproj = dir.join("mmproj-Holo3.1-4B-F16.gguf");
        std::fs::write(&model, b"gguf").unwrap();
        std::fs::write(&mmproj, b"mmproj").unwrap();

        let settings = AppSettings {
            llama_model_path: model.to_string_lossy().to_string(),
            llama_mmproj_path: mmproj.to_string_lossy().to_string(),
            llama_port: 8089,
            llama_ctx_size: 16384,
            llama_gpu_layers: 99,
            ..Default::default()
        };

        let args = LlamaServerManager::build_launch_args(&settings).unwrap();
        assert!(args.windows(2).any(|w| w == ["--host", "127.0.0.1"]));
        assert!(args.windows(2).any(|w| w == ["--port", "8089"]));
        assert!(args.windows(2).any(|w| w == ["--ctx-size", "16384"]));
        assert!(args.contains(&"--jinja".to_string()));
        assert!(args.windows(2).any(|w| w == ["-ngl", "99"]));
        assert!(args.windows(2).any(|w| w == ["--mmproj", &settings.llama_mmproj_path]));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn fake_process_crash_captures_stderr_detail() {
        let mgr = LlamaServerManager::new();
        let settings = AppSettings {
            llama_port: 1,
            ..Default::default()
        };
        #[cfg(target_os = "windows")]
        let (bin, args) = (
            PathBuf::from("cmd"),
            vec![
                "/C".to_string(),
                "echo fake-model-load-failure 1>&2 && exit /B 2".to_string(),
            ],
        );
        #[cfg(not(target_os = "windows"))]
        let (bin, args) = (
            PathBuf::from("sh"),
            vec![
                "-c".to_string(),
                "echo fake-model-load-failure >&2; exit 2".to_string(),
            ],
        );

        let err = mgr
            .spawn_and_wait_health(&bin, &args, &settings, 1, Duration::from_secs(3))
            .await
            .unwrap_err();
        assert!(
            err.contains("fake-model-load-failure"),
            "stderr should be captured in error: {err}"
        );
        assert!(!mgr.is_child_running());
    }

    #[tokio::test]
    async fn fake_process_health_check_start_stop_and_restart_counter() {
        let port = spawn_fake_health_server(200).await;
        assert!(LlamaServerManager::health_check(port).await.unwrap());

        let mgr = LlamaServerManager::new();
        let settings = AppSettings {
            llama_port: port,
            ..Default::default()
        };

        // Start reuses healthy loopback server.
        let status = mgr.start(&settings).await.unwrap();
        assert!(status.healthy);
        assert!(status.running);
        assert_eq!(status.port, port);

        // Restart increments restart counter and still reports healthy.
        let restarted = mgr.restart(&settings).await.unwrap();
        assert!(restarted.healthy);
        assert_eq!(restarted.restarts, 1);

        // Spawn a real dummy sleeping process, verify running, then stop cleans it up.
        #[cfg(target_os = "windows")]
        let (bin, args) = (
            PathBuf::from("cmd"),
            vec!["/C".to_string(), "ping -n 30 127.0.0.1 >nul".to_string()],
        );
        #[cfg(not(target_os = "windows"))]
        let (bin, args) = (PathBuf::from("sleep"), vec!["30".to_string()]);

        let running_status = mgr
            .spawn_and_wait_health(&bin, &args, &settings, port, Duration::from_secs(3))
            .await
            .unwrap();
        assert!(running_status.pid.is_some());
        assert!(mgr.is_child_running());
        mgr.stop();
        assert!(!mgr.is_child_running());
    }
}
